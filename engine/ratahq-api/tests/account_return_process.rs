//! The return of an account through the built `ratahq-api`, over HTTP, on real PostgreSQL. The
//! process restarts for the wait, with a clock that is 72 hours ahead. Run by
//! `scripts/production-consumer/process-journey.sh`.
//!
//! The sign-in route of RataHQ itself and the person who used it before are written into the
//! database first, because no command and no request creates them yet.
#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "process_support/mod.rs"]
mod support;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use ed25519_dalek::Signer;
use ratahq_engine::OperatorPrincipal;
use ratahq_identity::{HandleDerivationKey, account_return::RETURN_WAIT_SECONDS};
use ratahq_service::{
    ADJUDICATION_SCOPE, ContextualEvidenceCatalog, IdentityMembershipProvisioning,
    PersistedService, RegisterProviderRouteCommand, ServiceConfig,
    client_auth::{AuthorizedWorkload, CLIENT_ASSERTION_TYPE},
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store_postgres::PostgresStore;
use ratahq_test_idp::TestIdp;
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use support::{
    Fixture, JOURNEY_LOCK, PUBLIC_AUDIENCE, PUBLIC_ISSUER, base64url, jwt, request, sha256,
    signing_key,
};

const DAY: u64 = 86_400;
const ROUTE: &str = "primary";
const PROVIDER_CLIENT: &str = "ratahq-return-journey";
const SESSION: &str = "__Host-ratahq-subject";
const LOGIN: &str = "__Host-ratahq-subject-login";
const RETURN: &str = "__Host-ratahq-subject-return";
const PERSON: &str = "subject-dana";
const OLD: &str = "provider-account-dana-old";
const NEW: &str = "provider-account-dana-new";
const FIRST: (&str, u8) = ("client-return-adjudicator-a", 31);
const SECOND: (&str, u8) = ("client-return-adjudicator-b", 32);
const IDENTITY: &str = "/api/v1/management/identity";

/// Moves the wall clock of one process; the monotonic clock stays as it is.
const CLOCK_SHIM: &str = r#"
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdlib.h>
#include <time.h>
int clock_gettime(clockid_t id, struct timespec *at) {
    static int (*real)(clockid_t, struct timespec *);
    if (!real) real = (int (*)(clockid_t, struct timespec *))dlsym(RTLD_NEXT, "clock_gettime");
    int result = real(id, at);
    const char *ahead = getenv("RETURN_JOURNEY_SECONDS_AHEAD");
    if (result == 0 && id == CLOCK_REALTIME && ahead) at->tv_sec += atol(ahead);
    return result;
}
"#;

struct Journey {
    fixture: Fixture,
    http: reqwest::Client,
    idp: TestIdp,
    ahead: Arc<AtomicU64>,
    shim: PathBuf,
    log: PathBuf,
    calls: AtomicU64,
}

fn real_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn build_shim(root: &Path) -> PathBuf {
    let source = root.join("clock.c");
    let shim = root.join("clock.so");
    fs::write(&source, CLOCK_SHIM).unwrap();
    let status = Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .arg(&shim)
        .arg(&source)
        .arg("-ldl")
        .status()
        .expect("cc builds the clock of this journey");
    assert!(status.success());
    shim
}

/// Two adjudicators, whose access outlives the wait.
fn install_adjudicators(fixture: &Fixture) {
    let path = fixture.root.join("management-bootstrap.json");
    let mut bootstrap: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let ends = json!(fixture.now + 60 * DAY);
    bootstrap["grant"]["expires_at"] = ends.clone();
    bootstrap["adjudicators"] = [FIRST, SECOND]
        .into_iter()
        .map(|(client, seed)| {
            let mut registration = bootstrap["registration"].clone();
            registration["client_id"] = json!(client);
            registration["key_id"] = json!(format!("{client}-key"));
            registration["verifying_key"] = json!(signing_key(seed).verifying_key().to_bytes());
            registration["workload_id"] = json!(format!("workload-{client}"));
            let mut grant = bootstrap["grant"].clone();
            grant["client_id"] = json!(client);
            grant["workload_id"] = json!(format!("workload-{client}"));
            grant["purpose"] = json!("identity-adjudication");
            grant["scopes"] = json!([ADJUDICATION_SCOPE]);
            grant["expires_at"] = ends.clone();
            json!({"registration": registration, "grant": grant})
        })
        .collect();
    let bytes = serde_json::to_vec(&bootstrap).unwrap();
    fs::write(&path, &bytes).unwrap();
    // They use the credential of the management application, which the genesis plan sets.
    let path = fixture.root.join("genesis-plan.json");
    let plan = fs::read_to_string(&path).unwrap();
    let field = "\"credential_expires_at\":";
    let hour = format!("{field}{}", fixture.now + 3_600);
    assert!(plan.contains(&hour));
    let plan = plan.replace(&hour, &format!("{field}{ends}"));
    fs::write(&path, &plan).unwrap();
    fixture.edit_config(|config| {
        config["management_bootstrap"]["sha256"] = json!(sha256(&bytes));
        config["genesis_plan"]["sha256"] = json!(sha256(plan.as_bytes()));
    });
}

/// The sign-in route of RataHQ itself, and the person who signed up through it.
async fn write_person(fixture: &Fixture, idp: &TestIdp) {
    let names = &fixture.names;
    let store = PostgresStore::connect_runtime(&fixture.database_url)
        .await
        .unwrap();
    let mut service = PersistedService::start(
        ServiceConfig {
            operator: OperatorPrincipal::new(names.operator.clone()).unwrap(),
            instance_id: InstanceId::new(format!("instance-{}", names.suffix)).unwrap(),
            local_genesis_approval: None,
            handle_key: HandleDerivationKey::new(format!("handle-key-fixture-{}", names.suffix))
                .unwrap(),
            custody: CustodyMaterial {
                history_cursor_secret: [4; 32],
                state_binding: [5; 32],
                evidence: ratahq_service::EvidenceCustodyMaterial::default(),
                authority_integrity: Some([0xa1; 32]),
                provider_client_secrets: Vec::new(),
            },
            contextual_evidence: ContextualEvidenceCatalog::default(),
        },
        store,
    )
    .await
    .unwrap();
    let list = fixture.root.join("removals.jsonl");
    service.begin_removals(&list).unwrap();
    service.settle_removals(&list).await.unwrap();

    let at = real_now();
    let manager = AuthorizedWorkload {
        client_id: names.management_client.clone(),
        workload_id: format!("management-workload-{}", names.suffix),
        application_id: names.management_application.clone(),
        tenant_id: names.tenant.clone(),
        environment: "production".to_owned(),
        audience: PUBLIC_AUDIENCE.to_owned(),
        purpose: "consumer-management".to_owned(),
        scope: "management-onboard".to_owned(),
    };
    // An application is known to the register from its first account on.
    let first = IdentityMembershipProvisioning {
        application: names.management_application.clone(),
        tenant: names.tenant.clone(),
        subject: "subject-first".to_owned(),
        participation_epoch: "epoch-first".to_owned(),
        account_user: "user-first".to_owned(),
    };
    service
        .commit(move |owner| owner.provision_identity_membership(first))
        .await
        .unwrap();
    let route: RegisterProviderRouteCommand = serde_json::from_value(json!({
        "idempotency_key": "return-journey-route-key",
        "created_at_unix_seconds": at,
        "application": names.management_application,
        "route": ROUTE,
        "issuer": idp.issuer(),
        "client_id": PROVIDER_CLIENT,
        "redirect_uri": format!("{PUBLIC_ISSUER}/api/v1/subject/login/callback"),
        "authorization_endpoint": idp.authorization_endpoint(),
        "token_endpoint": idp.token_endpoint(),
        "namespace_scope_kind": "application",
        "namespace_version": "v1",
        "keys": [idp.pinned_key()],
    }))
    .unwrap();
    service
        .commit(move |owner| owner.register_core_provider_route_for_test(&manager, &route))
        .await
        .unwrap();

    let nonce = "nonce-0123456789abcdef";
    let part = |value: Value| base64url(value.to_string().as_bytes());
    let input = format!(
        "{}.{}",
        part(json!({"alg": "EdDSA", "kid": "test-idp-key-1"})),
        part(json!({
            "iss": idp.issuer(), "aud": PROVIDER_CLIENT, "sub": OLD,
            "iat": at, "exp": at + 300, "auth_time": at, "nonce": nonce,
        }))
    );
    let signature = signing_key(41).sign(input.as_bytes());
    let id_token = format!("{input}.{}", base64url(&signature.to_bytes()));
    let application = names.management_application.clone();
    service
        .commit(move |owner| {
            owner.sign_up_through_core_route_for_test(
                (&application, ROUTE),
                PERSON,
                (&id_token, nonce),
                at,
            )
        })
        .await
        .unwrap();
}

struct Answer {
    status: StatusCode,
    headers: header::HeaderMap,
    body: Value,
}

impl Answer {
    #[track_caller]
    fn ok(self) -> Self {
        assert_eq!(self.status, StatusCode::OK, "{}", self.body);
        self
    }

    fn cookie(&self, name: &str) -> Option<String> {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|cookie| cookie.to_str().unwrap().split(';').next())
            .filter_map(|pair| pair.split_once('='))
            .find(|(found, value)| *found == name && !value.is_empty())
            .map(|(_, value)| value.to_owned())
    }
}

impl Journey {
    async fn prepare(suffix: &'static str) -> Self {
        let mut fixture = Fixture::prepare(suffix);
        install_adjudicators(&fixture);
        fixture.seed_identities();
        let ahead = Arc::new(AtomicU64::new(0));
        let provider_clock = Arc::clone(&ahead);
        let idp = TestIdp::spawn(
            PROVIDER_CLIENT,
            OLD,
            Arc::new(move || real_now() + provider_clock.load(Ordering::SeqCst)),
        )
        .await
        .unwrap();
        write_person(&fixture, &idp).await;
        let mut journey = Self {
            shim: build_shim(&fixture.root),
            log: fixture.root.join("process.log"),
            fixture,
            http: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .timeout(Duration::from_secs(30))
                .build()
                .unwrap(),
            idp,
            ahead,
            calls: AtomicU64::new(0),
        };
        journey.spawn();
        journey
    }

    fn now(&self) -> u64 {
        real_now() + self.ahead.load(Ordering::SeqCst)
    }

    /// Start `serve` with the clock of the journey, and keep what it logs.
    fn spawn(&mut self) {
        let log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)
            .unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
            .arg("serve")
            .env("RATAHQ_CONFIG_PATH", &self.fixture.config)
            .env("RATAHQ_DATABASE_URL", &self.fixture.database_url)
            .env("LD_PRELOAD", &self.shim)
            .env(
                "RETURN_JOURNEY_SECONDS_AHEAD",
                self.ahead.load(Ordering::SeqCst).to_string(),
            )
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap();
        self.fixture.child = Some(child);
        for _ in 0..200 {
            if request(&self.fixture.address, "GET", "/readyz", None, None)
                .is_ok_and(|response| response.status == 200)
            {
                return;
            }
            let ended = self.fixture.child.as_mut().unwrap().try_wait().unwrap();
            assert!(ended.is_none(), "{}", self.logged());
            thread::sleep(Duration::from_millis(50));
        }
        panic!("ratahq-api did not become ready: {}", self.logged());
    }

    fn logged(&self) -> String {
        fs::read_to_string(&self.log).unwrap()
    }

    /// The process ends, and starts again after the wait.
    fn wait_through(&mut self, seconds: u64) {
        self.fixture.stop();
        self.ahead.fetch_add(seconds, Ordering::SeqCst);
        self.spawn();
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        headers: &[(&str, String)],
        body: Option<Value>,
    ) -> Answer {
        let mut call = self
            .http
            .request(method, format!("http://{}{path}", self.fixture.address));
        for (name, value) in headers {
            call = call.header(*name, value);
        }
        if let Some(body) = body {
            call = call.json(&body);
        }
        let response = call.send().await.unwrap();
        Answer {
            status: response.status(),
            headers: response.headers().clone(),
            body: serde_json::from_slice(&response.bytes().await.unwrap()).unwrap_or_default(),
        }
    }

    fn next(&self) -> u64 {
        self.calls.fetch_add(1, Ordering::SeqCst)
    }

    async fn token(&self, (client, seed): (&str, u8)) -> String {
        let jti = format!("return-journey-jti-{:0>8}", self.next());
        let assertion = jwt(client, &format!("{client}-key"), seed, &jti, self.now());
        let answer = self
            .send(
                Method::POST,
                "/api/v1/token",
                &[],
                Some(json!({
                    "client_id": client,
                    "client_assertion_type": CLIENT_ASSERTION_TYPE,
                    "client_assertion": assertion,
                })),
            )
            .await
            .ok();
        answer.body["access_token"].as_str().unwrap().to_owned()
    }

    async fn read(&self, by: (&str, u8), path: &str) -> Value {
        let bearer = format!("Bearer {}", self.token(by).await);
        self.send(
            Method::GET,
            &format!("{IDENTITY}/{path}"),
            &[("authorization", bearer)],
            None,
        )
        .await
        .ok()
        .body
    }

    async fn decide(&self, by: (&str, u8), path: &str, more: Value) -> Answer {
        let mut body = json!({
            "created_at_unix_seconds": self.now(),
            "reason_class": "account-return",
        });
        body.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let headers = [
            ("authorization", format!("Bearer {}", self.token(by).await)),
            (
                "idempotency-key",
                format!("return-journey-key-{:0>8}", self.next()),
            ),
        ];
        self.send(
            Method::POST,
            &format!("{IDENTITY}/{path}"),
            &headers,
            Some(body),
        )
        .await
    }

    /// One sign-in at the provider as `account`, begun at `path`: where the browser ends up.
    async fn sign_in(
        &self,
        path: &str,
        account: &str,
        session: &[(&str, String)],
        body: Value,
    ) -> (String, Answer) {
        self.idp.set_subject(account);
        let begun = self
            .send(
                Method::POST,
                &format!("/api/v1/subject/{path}"),
                session,
                Some(body),
            )
            .await
            .ok();
        let target = self
            .idp
            .approve(begun.body["authorization_url"].as_str().unwrap())
            .unwrap();
        let mut cookies = format!("{LOGIN}={}", begun.cookie(LOGIN).unwrap());
        if let Some((_, own)) = session.iter().find(|(name, _)| *name == "cookie") {
            cookies = format!("{cookies}; {own}");
        }
        let answer = self
            .send(
                Method::GET,
                target.strip_prefix(PUBLIC_ISSUER).unwrap(),
                &[("cookie", cookies)],
                None,
            )
            .await;
        assert_eq!(answer.status, StatusCode::SEE_OTHER, "{}", answer.body);
        let outcome = answer.headers[header::LOCATION]
            .to_str()
            .unwrap()
            .to_owned();
        (outcome, answer)
    }

    fn core_route(&self) -> Value {
        json!({"application": self.fixture.names.management_application, "route": ROUTE})
    }

    async fn begin(&self, path: &str, account: &str) -> (String, Answer) {
        self.sign_in(path, account, &[], self.core_route()).await
    }

    async fn session(&self, cookie: &str) -> Answer {
        let cookie = ("cookie", format!("{SESSION}={cookie}"));
        self.send(Method::GET, "/api/v1/subject/session", &[cookie], None)
            .await
    }

    /// Lost access, two approvals and the notice: the return's id and the two codes.
    async fn told(&self) -> (String, String, String) {
        let (outcome, signed_in) = self.begin("login", OLD).await;
        assert_eq!(outcome, "/me?signin=ok");
        let before = signed_in.cookie(SESSION).unwrap();
        assert_eq!(self.session(&before).await.status, StatusCode::OK);

        let person = format!("persons/{PERSON}");
        self.decide(FIRST, &format!("{person}/compromise"), json!({}))
            .await
            .ok();
        assert_eq!(self.session(&before).await.status, StatusCode::UNAUTHORIZED);
        assert_eq!(self.begin("login", OLD).await.0, "/me?signin=failed");
        assert_eq!(
            self.read(FIRST, &format!("{person}/return")).await["ground"],
            "compromised"
        );

        let (outcome, asked) = self.begin("returns/request", NEW).await;
        assert_eq!(outcome, "/me?return=code");
        assert!(asked.cookie(SESSION).is_none());
        let browser = format!("{RETURN}={}", asked.cookie(RETURN).unwrap());
        let shown = self
            .send(
                Method::GET,
                "/api/v1/subject/returns/request-code",
                &[("cookie", browser)],
                None,
            )
            .await
            .ok();
        let code = shown.body["request_code"].as_str().unwrap().to_owned();

        // Whoever recorded the compromise may file, and may not approve.
        let filed = self
            .decide(
                FIRST,
                "return-proposals",
                json!({
                    "subject": PERSON,
                    "request_code": code,
                    "contact": "adjudicator-record",
                    "person_check": "known-in-person",
                }),
            )
            .await
            .ok();
        let id = filed.body["result"]["proposal"]["proposal_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let read = self.read(SECOND, &format!("return-proposals/{id}")).await;
        let approval = json!({
            "expected_payload_digest": read["payload_digest"],
            "request_code": code,
            "person_check": "video-with-document",
        });
        let approve = format!("return-proposals/{id}/approve");
        let alone = self.decide(FIRST, &approve, approval.clone()).await;
        assert!(alone.status.is_client_error(), "{}", alone.body);
        self.decide(SECOND, &approve, approval).await.ok();
        assert_eq!(self.view(&id).await["state"], "notice-due");

        let notice = self
            .decide(SECOND, &format!("returns/{id}/notice"), json!({}))
            .await
            .ok();
        let objection = notice.body["objection_code"].as_str().unwrap().to_owned();
        let recorded = self
            .decide(SECOND, &format!("returns/{id}/notice/recorded"), json!({}))
            .await
            .ok();
        assert_eq!(recorded.body["result"]["state"], "waiting");
        assert_eq!(
            self.begin("returns/complete", NEW).await.0,
            "/me?return=failed"
        );
        (id, code, objection)
    }

    async fn view(&self, id: &str) -> Value {
        self.read(SECOND, &format!("returns/{id}")).await
    }

    /// Nothing that the process logged gives away a person or a code.
    fn assert_a_quiet_log(&self, codes: &[&str]) {
        let logged = self.logged();
        assert!(logged.contains("http-request"), "{logged}");
        for secret in [PERSON, OLD, NEW].iter().chain(codes) {
            assert!(!logged.contains(secret), "{secret}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[allow(clippy::await_holding_lock)]
async fn process_returns_an_account_after_two_approvals_a_notice_and_the_wait() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut journey = Journey::prepare("ret").await;
    let (id, code, objection) = journey.told().await;

    journey.wait_through(RETURN_WAIT_SECONDS + 60);
    assert_eq!(journey.view(&id).await["state"], "ready");
    // The account it was asked for with, and no other.
    assert_eq!(
        journey.begin("returns/complete", OLD).await.0,
        "/me?return=failed"
    );
    let (outcome, back) = journey.begin("returns/complete", NEW).await;
    assert_eq!(outcome, "/me?return=ok");
    let session = back.cookie(SESSION).unwrap();
    let own = journey.session(&session).await.ok().body;
    assert_eq!(own["class"], "ordinary");
    assert_eq!(journey.view(&id).await["state"], "ended");

    // New recovery codes, after a separate confirmation.
    let headers = |session: &str, view: &Value| {
        [
            ("cookie", format!("{SESSION}={session}")),
            (
                "x-csrf-token",
                view["csrf_token"].as_str().unwrap().to_owned(),
            ),
        ]
    };
    let (outcome, confirmed) = journey
        .sign_in(
            "step-up",
            NEW,
            &headers(&session, &own),
            json!({"route": ROUTE, "action": "recovery-codes"}),
        )
        .await;
    assert_eq!(outcome, "/me?stepup=recovery-codes");
    let session = confirmed.cookie(SESSION).unwrap();
    let own = journey.session(&session).await.ok().body;
    let mut call = headers(&session, &own).to_vec();
    call.push(("idempotency-key", "return-journey-new-codes".to_owned()));
    let codes = journey
        .send(Method::POST, "/api/v1/subject/recovery-codes", &call, None)
        .await
        .ok();
    assert_eq!(codes.body["result"]["codes"].as_array().unwrap().len(), 10);

    // From now on the new sign-in works and the old one does not.
    assert_eq!(journey.begin("login", NEW).await.0, "/me?signin=ok");
    assert_eq!(journey.begin("login", OLD).await.0, "/me?signin=failed");
    journey.assert_a_quiet_log(&[&code, &objection]);
    journey.fixture.stop();
}

#[tokio::test(flavor = "multi_thread")]
#[allow(clippy::await_holding_lock)]
async fn process_stops_the_return_of_an_account_after_an_objection() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut journey = Journey::prepare("obj").await;
    let (id, code, objection) = journey.told().await;

    // No sign-in, only the code from the notice.
    let object = async |journey: &Journey| {
        journey
            .send(
                Method::POST,
                "/api/v1/subject/returns/object",
                &[],
                Some(json!({"objection_code": objection})),
            )
            .await
    };
    let stopped = object(&journey).await.ok();
    assert_eq!(stopped.body, json!({"state": "stopped"}));
    assert!(stopped.cookie(SESSION).is_none());
    let view = journey.view(&id).await;
    assert_eq!(view["state"], "stopped");
    assert_eq!(view["stopped"]["by"], "somebody-with-objection-code");

    journey.wait_through(RETURN_WAIT_SECONDS + 60);
    assert_eq!(journey.view(&id).await["state"], "stopped");
    let (outcome, refused) = journey.begin("returns/complete", NEW).await;
    assert_eq!(outcome, "/me?return=failed");
    assert!(refused.cookie(SESSION).is_none());
    for account in [OLD, NEW] {
        assert_eq!(journey.begin("login", account).await.0, "/me?signin=failed");
    }
    assert_eq!(object(&journey).await.status, StatusCode::UNAUTHORIZED);
    journey.assert_a_quiet_log(&[&code, &objection]);
    journey.fixture.stop();
}
