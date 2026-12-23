//! The readiness journey of `docs/readiness.md`, walked end to end with two made-up products.
//!
//! The page names the steps, `docs/readiness-journey.json` says what each one must do today,
//! and this test prints the resulting table. A step's status changes only together with both.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    path::Path,
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::Signer as _;
use ratahq_service::{
    ASSESSMENT_SCHEMA, AssessmentContent, AssessmentDirection, AssessmentId, AssessmentMeaning,
    AssessmentWire, ContextId, EvidenceContextRef, EvidenceCustodyMaterial, EvidenceEnvelope,
    EvidenceIdempotencyKey, EvidenceRecordRequest, EvidenceRetentionPolicy, MembershipHandle,
    ObservationOpportunityId, PortabilityDefault, ProvenanceChannel, RecordAuthorityDeclaration,
    RegisteredPurposeId, SubmittedEvidenceRecord, SubmittedProtectedReference, SubmittedProvenance,
    UpstreamFactId, VisibilityDefault, VocabularyPackId,
};
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};

use super::*;
use crate::test_support::{MANAGEMENT_CLIENT, initialized_service_with_config_at, signing_key};

const PAGE: &str = include_str!("../../../../../docs/readiness.md");
const CONTRACT: &str = include_str!("../../../../../api/production-consumer-v1/openapi.json");
const MANIFEST: &str = include_str!("../../../../../docs/readiness-journey.json");
const ALERTS: &str = include_str!("../../../../../deploy/observability/alerts.yaml");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    /// Every published operation, as last compared with the steps. A new one may let a step be
    /// attempted, so it is refused until somebody has looked.
    #[serde(default)]
    reviewed_operations: BTreeSet<String>,
    steps: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    step: String,
    #[serde(default)]
    needs: BTreeSet<String>,
    /// Only on a step that also needs a check outside this test: `never`, or the date of the
    /// check, with its `record` in `docs/records`.
    last_check: Option<String>,
    record: Option<String>,
    #[serde(flatten)]
    expected: Expected,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
enum Expected {
    Ready,
    /// Attempted; `today` is the exact refusal it must give.
    NotReady {
        today: String,
    },
    /// Nothing exists yet that a person or product could try.
    NotBuilt,
    /// Cannot be attempted before step `because_of` is ready.
    NotReached {
        because_of: String,
    },
    /// This test cannot prove it.
    ManualCheck,
}

impl Entry {
    /// Whether the check outside this test is done. A step without one has nothing to do.
    fn checked(&self) -> Result<bool, String> {
        let wrong = || {
            Err(format!(
                "step {}: a check is `never`, or a date with its record in docs/records",
                self.step
            ))
        };
        match (self.last_check.as_deref(), self.record.as_deref()) {
            (None, None) if !matches!(self.expected, Expected::ManualCheck) => Ok(true),
            (Some("never"), None) => Ok(false),
            (Some(date), Some(record)) if is_date(date) && record.starts_with("docs/records/") => {
                let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
                if root.join(record).is_file() {
                    Ok(true)
                } else {
                    wrong()
                }
            }
            _ => wrong(),
        }
    }

    fn needs(&self) -> String {
        self.needs.iter().cloned().collect::<Vec<_>>().join(" ")
    }
}

/// `YYYY-MM-DD`.
fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let number = |part: &str, digits: usize| {
        (part.len() == digits && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<u32>().ok())
            .flatten()
    };
    let [year, month, day] = parts[..] else {
        return false;
    };
    number(year, 4).is_some()
        && number(month, 2).is_some_and(|month| (1..=12).contains(&month))
        && number(day, 2).is_some_and(|day| (1..=31).contains(&day))
}

/// Operations published since the steps were last compared with the contract, or removed.
fn unreviewed(contract: &str, manifest: &Manifest) -> Vec<String> {
    let contract: Value = serde_json::from_str(contract).unwrap();
    let published: BTreeSet<String> = contract["paths"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|path| path.as_object().unwrap().values())
        .filter_map(|operation| Some(operation["operationId"].as_str()?.to_owned()))
        .collect();
    published
        .symmetric_difference(&manifest.reviewed_operations)
        .cloned()
        .collect()
}

/// What a step did when it was attempted.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Seen {
    Works,
    Refused(String),
}

/// One row of the page's tables: number, name, whether its label is only "Working", and the
/// bugs and gaps it depends on.
struct Row<'a> {
    step: &'a str,
    name: &'a str,
    working: bool,
    needs: BTreeSet<String>,
}

fn rows(page: &str) -> Vec<Row<'_>> {
    page.lines()
        .filter_map(|line| {
            let mut cells = line.strip_prefix("| ")?.split(" | ");
            let (step, name, today) = (cells.next()?, cells.next()?, cells.next()?);
            let needs = cells.nth(1).unwrap_or_default();
            step.starts_with(|first: char| first.is_ascii_digit())
                .then_some(Row {
                    step,
                    name,
                    working: today.starts_with("Working")
                        && !["**Gap", "**Unclear", "**In progress"]
                            .iter()
                            .any(|label| today.contains(label)),
                    needs: needs
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .filter(|word| {
                            word.strip_prefix(['B', 'M', 'N']).is_some_and(|number| {
                                !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
                            })
                        })
                        .map(str::to_owned)
                        .collect(),
                })
        })
        .collect()
}

/// The printed table, or every reason the journey no longer matches the page and the manifest.
fn judge(page: &str, manifest: &Manifest, seen: &BTreeMap<&str, Seen>) -> Result<String, String> {
    let rows = rows(page);
    let mut wrong = Vec::new();
    let named: Vec<&str> = rows.iter().map(|row| row.step).collect();
    let listed: Vec<&str> = manifest.steps.iter().map(|e| e.step.as_str()).collect();
    if named != listed || named.is_empty() {
        return Err(format!(
            "docs/readiness.md lists steps {named:?} but the manifest lists {listed:?}"
        ));
    }
    let ready: BTreeSet<&str> = manifest
        .steps
        .iter()
        .filter(|entry| matches!(entry.expected, Expected::Ready))
        .map(|entry| entry.step.as_str())
        .collect();
    let mut body = String::new();
    let mut done = 0;
    for (row, entry) in rows.iter().zip(&manifest.steps) {
        let step = row.step;
        let attempted = seen.get(step);
        let checked = match entry.checked() {
            Ok(checked) => checked,
            Err(reason) => {
                wrong.push(reason);
                continue;
            }
        };
        let manual = matches!(entry.expected, Expected::ManualCheck);
        if !ready.contains(step) && row.needs != entry.needs {
            wrong.push(format!(
                "step {step} depends on {:?} in docs/readiness.md but on {:?} in the manifest",
                row.needs, entry.needs
            ));
        }
        if row.working != (ready.contains(step) || manual && checked) {
            wrong.push(format!(
                "step {step}: the label in docs/readiness.md and the manifest disagree"
            ));
        }
        let last_check = entry.last_check.as_deref().unwrap_or_default();
        let result = match (&entry.expected, attempted) {
            (Expected::Ready, Some(Seen::Works)) => {
                done += usize::from(checked);
                if checked {
                    "ready".to_owned()
                } else {
                    format!("works in this test, needs a manual check (last: {last_check})")
                }
            }
            (Expected::Ready, other) => {
                wrong.push(format!("step {step} is marked ready but gave {other:?}"));
                continue;
            }
            (Expected::NotReady { today }, Some(Seen::Refused(refusal))) if today == refusal => {
                format!("not ready, {}: {today}", entry.needs())
            }
            (Expected::NotReady { .. }, Some(Seen::Works)) => {
                wrong.push(format!("step {step} now works, mark it ready"));
                continue;
            }
            (Expected::NotReady { today }, other) => {
                wrong.push(format!(
                    "step {step} fails in a new way: expected {today:?}, got {other:?}"
                ));
                continue;
            }
            (Expected::NotBuilt, None) => format!("not built, {}", entry.needs()),
            (Expected::NotReached { because_of }, None) => {
                if !named.contains(&because_of.as_str()) || ready.contains(because_of.as_str()) {
                    wrong.push(format!(
                        "step {step} is no longer behind step {because_of}: attempt it"
                    ));
                }
                format!("not reached, because of step {because_of}")
            }
            (Expected::ManualCheck, None) => {
                done += usize::from(checked);
                format!("needs a manual check (last: {last_check})")
            }
            (_, Some(attempt)) => {
                wrong.push(format!(
                    "step {step} was attempted ({attempt:?}) but the manifest says it is not"
                ));
                continue;
            }
        };
        let _ = writeln!(body, "| {step} | {} | {result} |", row.name);
    }
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    let total = rows.len();
    let headline = if done == total { "READY" } else { "NOT READY" };
    Ok(format!(
        "{headline}: {done} of {total}\n\n| Step | What must be true | Result |\n|---|---|---|\n{body}"
    ))
}

/// A made-up product that registers itself.
struct Product {
    application: &'static str,
    key_id: &'static str,
    seed: u8,
}

const TOKO: Product = Product {
    application: "application-tokocontoh",
    key_id: "tokocontoh-key",
    seed: 61,
};
const ANTAR: Product = Product {
    application: "application-antarcontoh",
    key_id: "antarcontoh-key",
    seed: 62,
};
const AREA: &str = "context-selling";
const FACTS: usize = 3;

impl Product {
    fn client(&self) -> String {
        format!("client-{}", self.application)
    }

    /// Exchange this product's key for a token.
    async fn token(&self, world: &World) -> Result<String, String> {
        client_token(world, &self.client(), self.key_id, self.seed).await
    }
}

async fn client_token(world: &World, client: &str, id: &str, seed: u8) -> Result<String, String> {
    let at = world.clock.load(Ordering::SeqCst);
    let body = json!({
        "client_id": client,
        "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        "client_assertion": assertion(client, id, seed, at, 120),
    });
    let start = request("POST", "/api/v1/token", body.to_string(), None);
    let answer = send(&world.app, start).await;
    match answer.2["access_token"].as_str() {
        Some(token) => Ok(token.to_owned()),
        None => Err(refusal(&answer)),
    }
}

fn refusal((status, _, body): &(StatusCode, HeaderMap, Value)) -> String {
    let code = body["code"].as_str().unwrap_or("no problem code");
    format!("{} {code}", status.as_u16())
}

fn seen(answer: &(StatusCode, HeaderMap, Value)) -> Seen {
    if answer.0.is_success() {
        Seen::Works
    } else {
        Seen::Refused(refusal(answer))
    }
}

async fn post(
    world: &World,
    token: &str,
    path: &str,
    key: &str,
    body: Value,
) -> (StatusCode, HeaderMap, Value) {
    let key = format!("journey-{key:_<24}");
    send(&world.app, command_request(path, body, token, &key)).await
}

async fn get(world: &World, token: &str, path: &str) -> (StatusCode, HeaderMap, Value) {
    send(&world.app, request("GET", path, Body::empty(), Some(token))).await
}

/// The deployment before any product exists: an operator, its approved registration desk, and
/// the test sign-in provider.
async fn deployment() -> World {
    let at = now();
    let clock = Arc::new(AtomicU64::new(at));
    let store = InMemoryStore::new();
    let mut settings = config(at);
    settings.custody.evidence = EvidenceCustodyMaterial {
        attestation_secret: None,
        governor_signing_seeds: Vec::new(),
        // As a new installation is set up: each tenant's keys derive from this one.
        master_secret: Some(std::array::from_fn(|index| index as u8 + 1)),
    };
    let mut service = initialized_service_with_config_at(at, store.clone(), settings).await;
    let ledger_clock = Arc::clone(&clock);
    service.set_evidence_clock(Arc::new(move || ledger_clock.load(Ordering::SeqCst)));
    let state = ConsumerAppState::for_test(
        service,
        PUBLIC_ISSUER,
        Arc::clone(&clock),
        Duration::from_secs(5),
    )
    .unwrap();
    let service = Arc::clone(state.shared_service());
    let app = consumer_router(state.clone());
    let idp_clock = Arc::clone(&clock);
    let idp = TestIdp::spawn(
        CLIENT,
        "idp-sub-sari",
        Arc::new(move || idp_clock.load(Ordering::SeqCst)),
    )
    .await
    .unwrap();
    let manager = exchange_token(&app, at).await;
    let consumer = consumer_token(&app, &manager, at).await;
    World {
        app,
        consumer,
        service,
        state,
        idp,
        clock,
        store,
        invitations: Vec::new(),
        manager,
    }
}

/// File one product's registration and have the operator approve it.
async fn register(world: &World, product: &Product) {
    let at = world.clock.load(Ordering::SeqCst);
    let key = signing_key(product.seed).verifying_key().to_bytes();
    let name = product.application;
    let (status, _, filed) = post(
        world,
        &world.consumer,
        "/api/v1/registration-requests",
        &format!("file-{name}"),
        json!({
            "created_at_unix_seconds": at,
            "application_id": name,
            "key_id": product.key_id,
            "verifying_key": URL_SAFE_NO_PAD.encode(key),
            "contact": "owner@example.test",
            "subjects": [format!("{name}-owner")],
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{filed}");
    let id = filed["result"]["request_id"].as_str().unwrap();
    let (status, _, approved) = post(
        world,
        &world.manager,
        &format!("/api/v1/management/registration-requests/{id}/approve"),
        &format!("approve-{name}"),
        json!({"created_at_unix_seconds": at}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(approved["result"]["client_id"], product.client());
}

async fn enrol(world: &World, token: &str, account: &str) -> Value {
    let path = "/api/v1/memberships";
    let body = json!({"account_ref": account});
    let (status, _, answer) = post(world, token, path, account, body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer["result"].clone()
}

fn sha256(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// One fact TokoContoh observed about Sari, signed with TokoContoh's own key.
fn fact(number: usize, sari: &str, at: u64) -> (String, String, EvidenceRecordRequest) {
    let id = format!("{}:delivered-{number}", TOKO.application);
    let delivery = format!("journey_fact_{number:_>12}");
    let content = AssessmentContent {
        assessment_id: AssessmentId::new(&id).unwrap(),
        envelope: EvidenceEnvelope {
            tenant_id: TenantId::new(TENANT).unwrap(),
            application_id: ApplicationId::new(TOKO.application).unwrap(),
            actor_handle: MembershipHandle::new(ratahq_contract::platform_handle(
                TENANT,
                TOKO.application,
            ))
            .unwrap(),
            idempotency_key: EvidenceIdempotencyKey::new(&delivery).unwrap(),
            key_epoch: 1,
            contexts: BTreeSet::from([EvidenceContextRef {
                context_id: ContextId::new(AREA).unwrap(),
                vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
                vocabulary_pack_version: 1,
            }]),
            visibility: VisibilityDefault::PurposeBoundRecipient,
            portability: PortabilityDefault::PortablePassportEvidence,
            occurred_at: at - 60,
            expires_at: at + 86_400,
        },
        subject_handle: MembershipHandle::new(sari).unwrap(),
        meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        upstream_fact: UpstreamFactId::new(format!("{id}-order")).unwrap(),
    };
    let bytes = serde_json::to_vec(&content).unwrap();
    let signature = signing_key(TOKO.seed).sign(&bytes).to_bytes();
    let record = EvidenceRecordRequest {
        record: SubmittedEvidenceRecord::Assessment {
            wire: AssessmentWire {
                schema_version: ASSESSMENT_SCHEMA.to_owned(),
                content,
                signature_sha256: sha256(&signature),
                content_digest: sha256(&bytes),
            },
        },
        signature_hex: signature.iter().map(|byte| format!("{byte:02x}")).collect(),
        provenance: SubmittedProvenance {
            channel: ProvenanceChannel::ConsumerDeclaration,
            observation_opportunity_id: ObservationOpportunityId::new("order").unwrap(),
        },
        authority: RecordAuthorityDeclaration {
            purposes: BTreeSet::from([RegisteredPurposeId::new("moderation").unwrap()]),
            conflicts: BTreeSet::new(),
            independence_dependencies: BTreeSet::new(),
        },
        protected_references: vec![SubmittedProtectedReference {
            content_sha256: sha256(b"the order, kept by TokoContoh"),
        }],
        retention: EvidenceRetentionPolicy::RetainedUntilExpiry,
    };
    (id, delivery, record)
}

fn grant_id(product: &Product) -> String {
    format!("owner-grant-{}", product.application)
}

/// The product records the permission it holds for its own account of Sari.
async fn grant(world: &World, token: &str, product: &Product, handle: &str) {
    let at = world.clock.load(Ordering::SeqCst);
    let mut command = command_request(
        "/api/v1/passport/grants",
        json!({
            "subject": handle,
            "purpose": "standing_evidence",
            "recipient": product.application,
            "period_starts_at_unix_seconds": at - 1_000,
            "period_ends_at_unix_seconds": at + 1_000,
            "expected_consent_revision": 0,
        }),
        token,
        &format!("journey-grant-{}", product.application),
    );
    command.headers_mut().insert(
        "owner-presentation-grant-id",
        grant_id(product).parse().unwrap(),
    );
    let (status, _, body) = send(&world.app, command).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// The product asks for its opinion of Sari as a seller, optionally naming another product.
async fn opinion(
    world: &World,
    token: &str,
    product: &Product,
    handle: &str,
    other: Option<&Product>,
) -> (StatusCode, HeaderMap, Value) {
    let at = world.clock.load(Ordering::SeqCst);
    let mut body = json!({
        "subject": handle,
        "context_id": AREA,
        "view": "community",
        "owner_presentation_grant_id": grant_id(product),
        "purpose": "standing_evidence",
        "recipient": product.application,
        "period": {"starts_at_unix_seconds": at - 1_000, "ends_at_unix_seconds": at + 1_000},
        "explain": true,
    });
    if let Some(other) = other {
        body["sources"] = json!([other.application]);
    }
    let ask = request(
        "POST",
        "/api/v1/passport/trust-opinion",
        body.to_string(),
        Some(token),
    );
    send(&world.app, ask).await
}

/// Whether TokoContoh, and the operator, see that TokoContoh's access must be renewed.
async fn access_warnings(world: &World) -> (bool, bool) {
    let toko = TOKO.token(world).await.unwrap();
    let own = get(world, &toko, "/api/v1/access").await;
    let operator = exchange_token(&world.app, world.clock.load(Ordering::SeqCst)).await;
    let listed = get(world, &operator, "/api/v1/management/clients").await;
    let row = listed.2["clients"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["client_id"] == TOKO.client()))
        .unwrap_or_else(|| panic!("{}", listed.2));
    (
        own.2["result"]["renewal_due"].as_bool().unwrap(),
        row["renewal_due"].as_bool().unwrap(),
    )
}

/// The operator approves one more year for TokoContoh.
async fn renew(world: &World, key: &str) -> (StatusCode, HeaderMap, Value) {
    let at = world.clock.load(Ordering::SeqCst);
    let operator = exchange_token(&world.app, at).await;
    let path = format!("/api/v1/management/clients/{}/lifecycle", TOKO.client());
    let body = json!({
        "created_at_unix_seconds": at,
        "expected_client_epoch": 1,
        "expected_key_epoch": 1,
        "expected_grant_epoch": 1,
        "action": {"action": "renew-access"},
    });
    post(world, &operator, &path, &format!("renew-{key}"), body).await
}

/// The operator is warned about its own access, then renews it with the command on the server.
async fn renew_operator(world: &World) -> Result<(), String> {
    let at = world.clock.load(Ordering::SeqCst);
    let operator = client_token(world, MANAGEMENT_CLIENT, "management-http-key", 11).await?;
    let listed = get(world, &operator, "/api/v1/management/clients").await;
    let own = listed.2["clients"]
        .as_array()
        .and_then(|rows| {
            rows.iter()
                .find(|row| row["client_id"] == MANAGEMENT_CLIENT)
        })
        .unwrap_or_else(|| panic!("{}", listed.2));
    if own["renewal_due"] != true {
        return Err("the operator is not warned".to_owned());
    }
    let mut service = world.service.lock().await;
    let renewed = service.renew_operator_access(at).await;
    renewed.map(|_| ()).map_err(|refused| refused.to_string())
}

/// A sign-in to RataHQ itself, through no product, by whoever is at the provider now.
async fn ratahq_sign_in(world: &World) -> Seen {
    let body = json!({"application": "ratahq", "route": ROUTE});
    let answer = start_as(world, "/api/v1/subject/login", body, None, None).await;
    if answer.0 != StatusCode::OK {
        return Seen::Refused(refusal(&answer));
    }
    let binding = set_cookie_value(&answer.1, LOGIN).unwrap();
    let path = callback_path(world, answer.2["authorization_url"].as_str().unwrap());
    let (_, headers) = callback(world, &path, &[(LOGIN, &binding)]).await;
    match location(&headers).as_str() {
        "/me?signin=ok" => Seen::Works,
        other => Seen::Refused(other.to_owned()),
    }
}

/// What the published sign-in page asks a person to type before signing in.
async fn sign_in_page(world: &World) -> Seen {
    let mut asked = Vec::new();
    let mut offered = false;
    for path in ["/me", "/static/me.js"] {
        let page = send(&world.app, request("GET", path, Body::empty(), None)).await;
        assert_eq!(page.0, StatusCode::OK, "{path}");
        let text = page.2.as_str().unwrap().to_owned();
        offered |= text.contains("Sign in to RataHQ");
        for field in ["Application ID", "Provider route"] {
            if text.contains(field) {
                asked.push(field);
            }
        }
    }
    if asked.is_empty() {
        return if offered {
            Seen::Works
        } else {
            Seen::Refused("the page has no \"Sign in to RataHQ\" button".to_owned())
        };
    }
    Seen::Refused(format!("the page asks for: {}", asked.join(", ")))
}

/// Walk the journey once. Every assertion here is about a part that works today.
async fn walk() -> BTreeMap<&'static str, Seen> {
    let world = deployment().await;
    let mut steps = BTreeMap::new();

    // 1. Both products register, get tokens, and cannot read each other's members.
    register(&world, &TOKO).await;
    register(&world, &ANTAR).await;
    advance(&world, 11);
    let toko = TOKO.token(&world).await.unwrap();
    let antar = ANTAR.token(&world).await.unwrap();
    register_route(&world, TOKO.application, Some(world.idp.jwks_uri())).await;
    let courier = enrol(&world, &antar, "courier-7").await;
    let foreign = format!(
        "/api/v1/memberships/{}",
        courier["membership_handle"].as_str().unwrap()
    );
    let own = get(&world, &antar, &foreign).await;
    assert_eq!(own.0, StatusCode::OK, "{}", own.2);
    assert_eq!(
        refusal(&get(&world, &toko, &foreign).await),
        "422 membership-not-admitted"
    );
    steps.insert("1", Seen::Works);

    // 2. TokoContoh adds Sari's account with no RataHQ staff involved.
    let account = enrol(&world, &toko, "sari_88").await;
    assert_eq!(account["state"], "unclaimed");
    let sari = account["membership_handle"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/memberships/{sari}");
    assert_eq!(
        refusal(&get(&world, &antar, &path).await),
        "422 membership-not-admitted"
    );
    steps.insert("2", Seen::Works);

    // 3. No facts: "cannot tell", with no number. Then signed facts: a value with its
    // uncertainty and its sources.
    grant(&world, &toko, &TOKO, &sari).await;
    let (status, _, unknown) = opinion(&world, &toko, &TOKO, &sari, None).await;
    assert_eq!(status, StatusCode::OK, "{unknown}");
    assert_eq!(
        unknown["result"]["abstentions"],
        json!(["no-platform-attestation"])
    );
    assert!(unknown["result"].get("expected").is_none(), "{unknown}");
    let at = world.clock.load(Ordering::SeqCst);
    let mut facts = Vec::new();
    for number in 0..FACTS {
        let (id, delivery, record) = fact(number, &sari, at);
        let command = command_request(
            "/api/v1/evidence/records",
            serde_json::to_value(&record).unwrap(),
            &toko,
            &delivery,
        );
        let (status, _, body) = send(&world.app, command).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        facts.push(id);
    }
    let (status, _, known) = opinion(&world, &toko, &TOKO, &sari, None).await;
    assert_eq!(status, StatusCode::OK, "{known}");
    let known = &known["result"];
    assert_eq!(known["abstentions"], json!([]), "{known}");
    assert_eq!(known["area"], AREA);
    assert_eq!(known["distinct_dependencies"], FACTS);
    assert!(known["expected"].is_string() && known["uncertainty"].is_string());
    assert_eq!(
        known["explanation"]["referees"].as_array().unwrap().len(),
        1
    );
    steps.insert("3", Seen::Works);

    // 4. Sari, whom nobody prepared, signs in to RataHQ itself.
    let signed_up = ratahq_sign_in(&world).await;
    steps.insert("4", signed_up.clone());
    // 5. The page Sari would use for it.
    steps.insert("5", sign_in_page(&world).await);

    // Nobody linked these two accounts and Sari agreed to nothing, so AntarContoh must never
    // get TokoContoh's facts. Step 10 itself is behind the consent of step 9.
    let newcomer = enrol(&world, &antar, "sari-antar").await;
    let newcomer = newcomer["membership_handle"].as_str().unwrap();
    grant(&world, &antar, &ANTAR, newcomer).await;
    let borrowed = opinion(&world, &antar, &ANTAR, newcomer, Some(&TOKO)).await;
    assert_eq!(refusal(&borrowed), "422 owner-presentation-refused");

    // Sari can sign in through TokoContoh, by its invitation. The next steps use that page.
    let at = world.clock.load(Ordering::SeqCst);
    let (_, invitation, body) = issue_invitation(&world.app, &toko, &sari, "sari", at).await;
    let invitation = invitation.unwrap_or_else(|| panic!("{body}"));
    let cookie = signed_in(&world, TOKO.application, &invitation).await;

    // 11. Every fact counted in the opinion appears on Sari's page.
    let (status, page) = record(&world, &cookie).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    let page = page.to_string();
    let shown = facts.iter().filter(|id| page.contains(*id)).count();
    steps.insert(
        "11",
        if shown == facts.len() {
            Seen::Works
        } else {
            Seen::Refused(format!("the page shows {shown} of {FACTS} counted facts"))
        },
    );

    // 12. Sari disputes one of those facts.
    let path = format!("/api/v1/subject/claims/{}/contest", facts[0]);
    let body = Some(json!({"reason": "the courier lost it"}));
    let disputed = post_action(&world, &path, &cookie, "sari-disputes", body).await;
    steps.insert("12", seen(&disputed));

    // 14. Leaving TokoContoh works. Leaving RataHQ altogether needs a RataHQ account.
    let cookie = step_up(&world, &cookie, "leave").await;
    let (status, headers, left) = leave(&world, &cookie, "sari-leaves").await;
    assert_eq!(status, StatusCode::OK, "{left}");
    let departure = set_cookie_value(&headers, SESSION).unwrap();
    let departure = step_up(&world, &departure, "leave").await;
    let (status, _, closed) = close(&world, &departure, "sari-closes").await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!(closed["result"]["state"], "terminated");
    let after = session(&world, &departure).await;
    assert_eq!(after.0, StatusCode::UNAUTHORIZED, "{}", after.1);
    let refused = opinion(&world, &toko, &TOKO, &sari, None).await;
    assert_eq!(refusal(&refused), "422 membership-not-admitted");
    steps.insert(
        "14",
        Seen::Refused(match &signed_up {
            Seen::Works => "left TokoContoh; no way to leave RataHQ was tried".to_owned(),
            Seen::Refused(why) => format!("left TokoContoh; no RataHQ account to leave ({why})"),
        }),
    );

    // 17 and 21 use another TokoContoh customer, who can sign in before each change.
    let budi = enrol(&world, &toko, "budi_12").await;
    let budi = budi["membership_handle"].as_str().unwrap();
    let at = world.clock.load(Ordering::SeqCst);
    let (_, invitation, body) = issue_invitation(&world.app, &toko, budi, "budi", at).await;
    world.idp.set_subject("idp-sub-budi");
    let invitation = invitation.unwrap_or_else(|| panic!("{body}"));
    signed_in(&world, TOKO.application, &invitation).await;

    // 21. The provider stops answering, sign-in fails, and an alert names sign-in.
    world.idp.set_knobs(Knobs {
        token_error_status: Some(503),
        ..Knobs::default()
    });
    let peer = [198, 51, 100, 21];
    let (outcome, _) = login_from(&world, TOKO.application, peer).await;
    assert_eq!(outcome, FAILED);
    world.idp.set_knobs(Knobs::default());
    let alerts = ALERTS
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- alert: "));
    steps.insert(
        "21",
        if alerts
            .clone()
            .any(|name| name.contains("SignIn") || name.contains("Provider"))
        {
            // A name does not prove that the alert fires.
            Seen::Refused("an alert names sign-in: show here that it fires".to_owned())
        } else {
            Seen::Refused("sign-in failed and no alert names it".to_owned())
        },
    );

    // 17. The provider changes its signing key and nobody at RataHQ does anything.
    let (outcome, _) = login_from(&world, TOKO.application, peer).await;
    assert_eq!(outcome, "/me?signin=ok");
    let fetched = world.idp.jwks_requests();
    world.idp.rotate_key(99, "key-after-rotation");
    let (outcome, _) = login_from(&world, TOKO.application, peer).await;
    steps.insert(
        "17",
        if outcome == "/me?signin=ok" {
            assert_eq!(world.idp.jwks_requests(), fetched + 1);
            Seen::Works
        } else {
            Seen::Refused(outcome)
        },
    );

    // 18. TokoContoh's access carries on into its second year. Two months before the end both
    // sides are warned, and the operator's approval changes neither the key nor the token.
    let day = 24 * 60 * 60;
    advance(&world, 300 * day);
    assert_eq!(access_warnings(&world).await, (false, false));
    let early = renew(&world, "early").await;
    assert_eq!(refusal(&early), "422 access-renewal-refused");
    advance(&world, 10 * day);
    assert_eq!(access_warnings(&world).await, (true, true));
    let toko = TOKO.token(&world).await.unwrap();
    let (status, _, renewed) = renew(&world, "in-time").await;
    assert_eq!(status, StatusCode::OK, "{renewed}");
    let kept = get(&world, &toko, "/api/v1/access").await;
    assert_eq!(kept.0, StatusCode::OK, "{}", kept.2);
    assert_eq!(access_warnings(&world).await, (false, false));
    renew_operator(&world).await.unwrap();
    advance(&world, 56 * day);
    assert!(TOKO.token(&world).await.is_ok(), "the second year");
    // Access that nobody renewed still ends after its year.
    assert_eq!(ANTAR.token(&world).await.unwrap_err(), "401 invalid-client");
    // It carries on year after year: the operator's own access is renewed on the server, so
    // there is always an operator to approve TokoContoh's next year.
    advance(&world, 251 * day);
    let mut later_years = Seen::Works;
    for year in 2..=5 {
        assert_eq!(access_warnings(&world).await, (true, true), "year {year}");
        if let Err(why) = renew_operator(&world).await {
            later_years = Seen::Refused(format!("the operator's year {year}: {why}"));
            break;
        }
        let (status, _, renewed) = renew(&world, &format!("year-{year}")).await;
        assert_eq!(status, StatusCode::OK, "year {year}: {renewed}");
        assert_eq!(access_warnings(&world).await, (false, false), "year {year}");
        advance(&world, 310 * day);
    }
    steps.insert("18", later_years);
    steps
}

#[tokio::test]
async fn the_readiness_journey_matches_its_page_and_manifest() {
    let manifest: Manifest = serde_json::from_str(MANIFEST).unwrap();
    let new = unreviewed(CONTRACT, &manifest);
    assert!(
        new.is_empty(),
        "published operations changed: {new:?}. Decide whether a step can now be attempted, then \
         update reviewed_operations in docs/readiness-journey.json"
    );
    let steps = walk().await;
    match judge(PAGE, &manifest, &steps) {
        // The blank line keeps the table off the test runner's own output line.
        Ok(table) => println!("\n{table}"),
        Err(wrong) => panic!("the readiness journey changed:\n{wrong}"),
    }
}

mod rules {
    //! The rules of the table itself, on a two-step page.
    use super::*;

    const TWO: &str = "\
| 1 | First | Working | here | none | proof |
| 2 | Second | **Gap** | here | M1 | proof |
";

    fn judged(page: &str, second: Value, seen: &[(&'static str, Seen)]) -> Result<String, String> {
        let first = json!({"step": "1", "status": "ready"});
        let manifest = serde_json::from_value(json!({"steps": [first, second]})).unwrap();
        judge(page, &manifest, &seen.iter().cloned().collect())
    }

    fn refused(why: &str) -> Seen {
        Seen::Refused(why.to_owned())
    }

    fn gap() -> Value {
        json!({"step": "2", "status": "not-ready", "needs": ["M1"], "today": "no"})
    }

    #[test]
    fn a_table_with_a_gap_says_not_ready() {
        let table = judged(TWO, gap(), &[("1", Seen::Works), ("2", refused("no"))]).unwrap();
        assert!(table.starts_with("NOT READY: 1 of 2\n"), "{table}");
        assert!(table.contains("| 1 | First | ready |"), "{table}");
        assert!(
            table.contains("| 2 | Second | not ready, M1: no |"),
            "{table}"
        );
    }

    #[test]
    fn ready_is_said_only_when_every_step_is() {
        let page = TWO.replace("**Gap**", "Working");
        let second = json!({"step": "2", "status": "ready"});
        let both = [("1", Seen::Works), ("2", Seen::Works)];
        let table = judged(&page, second, &both).unwrap();
        assert!(table.starts_with("READY: 2 of 2\n"), "{table}");
        let manual = json!({"step": "2", "status": "manual-check", "needs": ["M1"],
            "last_check": "never"});
        let table = judged(TWO, manual, &[("1", Seen::Works)]).unwrap();
        assert!(table.starts_with("NOT READY: 1 of 2\n"), "{table}");
        assert!(
            table.contains("needs a manual check (last: never)"),
            "{table}"
        );
        let unchecked = json!({"step": "2", "status": "ready", "last_check": "never"});
        let table = judged(&page, unchecked, &both).unwrap();
        assert!(table.starts_with("NOT READY: 1 of 2\n"), "{table}");
        assert!(
            table.contains("works in this test, needs a manual check (last: never)"),
            "{table}"
        );
        let record = "docs/records/2026-11-10-evidence-intake-and-live-trust.md";
        let checked = json!({"step": "2", "status": "manual-check", "needs": ["M1"],
            "last_check": "2026-11-10", "record": record});
        let table = judged(&page, checked.clone(), &[("1", Seen::Works)]).unwrap();
        assert!(table.starts_with("READY: 2 of 2\n"), "{table}");
        let wrong = judged(TWO, checked, &[("1", Seen::Works)]).unwrap_err();
        assert!(wrong.contains("disagree"), "{wrong}");
    }

    #[test]
    fn every_change_in_a_step_is_refused() {
        let works = ("1", Seen::Works);
        let behind = |step: &str| json!({"step": "2", "status": "not-reached", "needs": ["M1"], "because_of": step});
        let check = |date: &str, record: &str| {
            json!({"step": "2", "status": "manual-check", "needs": ["M1"], "last_check": date,
                "record": record})
        };
        let unbuilt = json!({"step": "2", "status": "not-built", "needs": ["M1"]});
        let record = "docs/records/2026-11-10-evidence-intake-and-live-trust.md";
        for (second, seen, reason) in [
            (
                gap(),
                vec![("1", refused("x")), ("2", refused("no"))],
                "step 1 is marked ready but",
            ),
            (
                gap(),
                vec![works.clone(), ("2", Seen::Works)],
                "step 2 now works, mark it ready",
            ),
            (
                gap(),
                vec![works.clone(), ("2", refused("other"))],
                "step 2 fails in a new way",
            ),
            (gap(), vec![works.clone()], "step 2 fails in a new way"),
            (
                behind("1"),
                vec![works.clone()],
                "step 2 is no longer behind step 1",
            ),
            (
                behind("9"),
                vec![works.clone()],
                "step 2 is no longer behind step 9",
            ),
            (
                unbuilt,
                vec![works.clone(), ("2", Seen::Works)],
                "step 2 was attempted",
            ),
            (check("banana", record), vec![works.clone()], "a check is"),
            (
                check("2026-11-10", "docs/index.md"),
                vec![works.clone()],
                "a check is",
            ),
            (
                check("2026-11-10", "docs/records/absent.md"),
                vec![works.clone()],
                "a check is",
            ),
        ] {
            let wrong = judged(TWO, second, &seen).unwrap_err();
            assert!(wrong.contains(reason), "{reason}: {wrong}");
        }
    }

    #[test]
    fn a_new_operation_must_be_compared_with_the_steps() {
        let manifest =
            serde_json::from_value(json!({"steps": [], "reviewed_operations": ["a", "gone"]}))
                .unwrap();
        let contract = json!({"paths": {
            "/a": {"get": {"operationId": "a"}},
            "/b": {"delete": {"operationId": "b"}},
        }});
        assert_eq!(unreviewed(&contract.to_string(), &manifest), ["b", "gone"]);
    }

    #[test]
    fn the_page_and_the_manifest_cannot_drift() {
        let seen = [("1", Seen::Works), ("2", refused("no"))];
        let mut unnamed = gap();
        unnamed["needs"] = json!(["M2"]);
        for (page, second, reason) in [
            (
                format!("{TWO}| 3 | Third | Working | x |\n"),
                gap(),
                "lists steps",
            ),
            (TWO.replace("**Gap**", "Working"), gap(), "disagree"),
            (TWO.to_owned(), unnamed, "depends on"),
        ] {
            let wrong = judged(&page, second, &seen).unwrap_err();
            assert!(wrong.contains(reason), "{reason}: {wrong}");
        }
    }
}
