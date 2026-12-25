//! The return of an account over HTTP: the person's public calls, the adjudicators' routes and
//! what every caller learns from a refusal.

use std::collections::BTreeSet;

use super::{
    person_controls::{enrol as enrol_member, signed_id_token, signed_in_to_ratahq},
    recovery::{
        ADJUDICATOR_A, ADJUDICATOR_B, adjudicate, adjudicator_token, enrol as enrol_codes,
        install_adjudicators,
    },
    *,
};
use crate::test_support::exported;

const WAIT: u64 = ratahq_identity::account_return::RETURN_WAIT_SECONDS;
const RETURN_COOKIE: &str = "__Host-ratahq-subject-return";
const DANA: &str = "subject-dana";
/// The provider account that dana comes back with.
const NEW: &str = "idp-sub-dana-new";
const REQUEST: &str = "/api/v1/subject/returns/request";
const REQUEST_CODE: &str = "/api/v1/subject/returns/request-code";
const COMPLETE: &str = "/api/v1/subject/returns/complete";
const OBJECT: &str = "/api/v1/subject/returns/object";
const PROPOSALS: &str = "/api/v1/management/identity/return-proposals";

struct Returning {
    world: World,
    /// Dana's RataHQ session from before.
    session: String,
    first: String,
    second: String,
}

type Answer = (StatusCode, HeaderMap, Value);

/// Dana has a RataHQ account, and there are two adjudicators.
async fn dana() -> Returning {
    let world = ratahq_world().await;
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    let list = std::env::temp_dir().join(format!(
        "ratahq-returns-http-{}",
        u64::from_le_bytes(random)
    ));
    {
        let mut service = world.service.lock().await;
        service.create_removals(&list).unwrap();
        service.settle_removals(&list).await.unwrap();
    }
    std::fs::remove_file(&list).ok();
    install_adjudicators(&world).await;
    let session = signed_in_to_ratahq(&world).await;
    let mut returning = Returning {
        world,
        session,
        first: String::new(),
        second: String::new(),
    };
    returning.tokens().await;
    returning
}

/// Every sign-in of dana's is compromised.
async fn locked_out() -> Returning {
    let returning = dana().await;
    let (status, body) = adjudicate(
        &returning.world,
        &returning.first,
        DANA,
        "compromise",
        "dana-compromised",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    returning
}

impl Returning {
    async fn tokens(&mut self) {
        self.first = adjudicator_token(&self.world, ADJUDICATOR_A).await;
        self.second = adjudicator_token(&self.world, ADJUDICATOR_B).await;
    }

    async fn pass(&mut self, seconds: u64) {
        advance(&self.world, seconds);
        self.tokens().await;
        let at = self.world.clock.load(Ordering::SeqCst);
        self.world.manager = exchange_token(&self.world.app, at).await;
    }

    async fn get(&self, token: &str, path: &str) -> Answer {
        send(
            &self.world.app,
            request("GET", path, Body::empty(), Some(token)),
        )
        .await
    }

    async fn command(&self, token: &str, path: &str, key: &str, more: Value) -> Answer {
        let mut body = json!({
            "created_at_unix_seconds": self.world.clock.load(Ordering::SeqCst),
            "reason_class": "account-return",
        });
        for (field, value) in more.as_object().unwrap() {
            body[field] = value.clone();
        }
        send(
            &self.world.app,
            command_request(path, body, token, &format!("{key:_<28}")),
        )
        .await
    }

    /// A step with an approved return.
    async fn step(&self, token: &str, id: &str, step: &str, key: &str) -> Answer {
        let path = format!("/api/v1/management/identity/returns/{id}/{step}");
        self.command(token, &path, key, json!({})).await
    }

    async fn view(&self, id: &str) -> Value {
        let path = format!("/api/v1/management/identity/returns/{id}");
        let (status, _, body) = self.get(&self.first, &path).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    /// A sign-in at the provider as `sub` for `path`: where the browser ends up, and with what.
    async fn sign_in(&self, path: &str, sub: &str, peer: [u8; 4]) -> (String, HeaderMap) {
        self.world.idp.set_subject(sub);
        let (status, headers, response) = start_as(
            &self.world,
            path,
            json!({"application": MANAGEMENT_APPLICATION, "route": ROUTE}),
            Some(peer),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{response}");
        let url = response["authorization_url"].as_str().unwrap().to_owned();
        let binding = set_cookie_value(&headers, LOGIN).unwrap();
        let path = callback_path(&self.world, &url);
        let (status, headers) = callback(&self.world, &path, &[(LOGIN, &binding)]).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        (location(&headers), headers)
    }

    async fn shown_code(&self, browser: Option<&str>) -> Answer {
        let mut read = request("GET", REQUEST_CODE, Body::empty(), None);
        if let Some(browser) = browser {
            read.headers_mut().insert(
                header::COOKIE,
                format!("{RETURN_COOKIE}={browser}").parse().unwrap(),
            );
        }
        send(&self.world.app, read).await
    }

    async fn request_code(&self, sub: &str) -> String {
        let (outcome, headers) = self.sign_in(REQUEST, sub, [203, 0, 113, 40]).await;
        assert_eq!(outcome, "/me?return=code");
        assert!(set_cookie_value(&headers, SESSION).is_none());
        let browser = set_cookie_value(&headers, RETURN_COOKIE).unwrap();
        let (status, headers, body) = self.shown_code(Some(&browser)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        body["request_code"].as_str().unwrap().to_owned()
    }

    async fn file(&self, code: &str, more: Value) -> Answer {
        let mut body = json!({
            "subject": DANA,
            "request_code": code,
            "contact": "application-record",
            "person_check": "known-in-person",
        });
        for (field, value) in more.as_object().unwrap() {
            body[field] = value.clone();
        }
        self.command(&self.first, PROPOSALS, "return-filed", body)
            .await
    }

    async fn approve(&self, id: &str, code: &str, key: &str) -> Answer {
        let (_, _, read) = self.get(&self.second, &format!("{PROPOSALS}/{id}")).await;
        self.command(
            &self.second,
            &format!("{PROPOSALS}/{id}/approve"),
            key,
            json!({
                "expected_payload_digest": read["payload_digest"],
                "request_code": code,
                "person_check": "video-with-document",
            }),
        )
        .await
    }

    /// An approved return whose person has not been told yet.
    async fn approved(&self, more: Value) -> String {
        let code = self.request_code(NEW).await;
        let (status, _, filed) = self.file(&code, more).await;
        assert_eq!(status, StatusCode::OK, "{filed}");
        let id = filed["result"]["proposal"]["proposal_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let (status, _, approved) = self.approve(&id, &code, "return-approved").await;
        assert_eq!(status, StatusCode::OK, "{approved}");
        id
    }

    /// The person was told, with the objection code.
    async fn told(&self, id: &str) -> String {
        let (status, _, notice) = self.step(&self.second, id, "notice", "notice-made").await;
        assert_eq!(status, StatusCode::OK, "{notice}");
        let (status, _, recorded) = self
            .step(&self.second, id, "notice/recorded", "notice-recorded")
            .await;
        assert_eq!(status, StatusCode::OK, "{recorded}");
        assert_eq!(recorded["result"]["state"], "waiting");
        notice["objection_code"].as_str().unwrap().to_owned()
    }

    async fn object(&self, code: &str, peer: [u8; 4]) -> Answer {
        start_as(
            &self.world,
            OBJECT,
            json!({"objection_code": code}),
            Some(peer),
            None,
        )
        .await
    }
}

/// The whole of a refusal that a caller can look at, without the random id of the request.
fn seen((status, mut headers, mut body): Answer) -> (StatusCode, HeaderMap, Value) {
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["code"], "invalid-token");
    let id = headers.remove("x-request-id").unwrap();
    assert_eq!(body["request_id"].take(), id.to_str().unwrap());
    (status, headers, body)
}

#[tokio::test]
async fn a_person_who_lost_every_sign_in_comes_back_with_a_new_one() {
    let mut returning = locked_out().await;
    assert_eq!(
        session(&returning.world, &returning.session).await.0,
        StatusCode::UNAUTHORIZED
    );
    let candidate = format!("/api/v1/management/identity/persons/{DANA}/return");
    let (status, _, mut account) = returning.get(&returning.first, &candidate).await;
    assert_eq!(status, StatusCode::OK, "{account}");
    let named = account.as_object_mut().unwrap();
    for open in ["open_proposal_id", "open_return_id"] {
        assert_eq!(named.remove(open), Some(Value::Null));
    }
    assert_eq!(account["ground"], "compromised");
    assert_eq!(account["last_stopped"], Value::Null);

    let code = returning.request_code(NEW).await;
    let (status, _, filed) = returning.file(&code, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{filed}");
    let proposal = &filed["result"]["proposal"];
    assert_eq!(proposal["kind"], "return");
    assert!(!filed.to_string().contains(&code), "{filed}");
    let id = proposal["proposal_id"].as_str().unwrap().to_owned();
    let (status, _, read) = returning
        .get(&returning.second, &format!("{PROPOSALS}/{id}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["account"], account);
    assert!(!read.to_string().contains(&code), "{read}");
    // The second adjudicator needs the code that names the same provider account.
    let other = returning.request_code("idp-sub-somebody-else").await;
    assert_problem(
        &returning.approve(&id, &other, "approve-other").await,
        StatusCode::CONFLICT,
        "identity-return-request-code-mismatch",
    );
    let (status, _, approved) = returning.approve(&id, &code, "approve-return").await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(returning.view(&id).await["state"], "notice-due");

    // The notice, then the wait.
    assert_problem(
        &returning
            .step(&returning.second, &id, "notice/recorded", "told-too-early")
            .await,
        StatusCode::CONFLICT,
        "identity-return-notice-required",
    );
    let (status, headers, notice) = returning
        .step(&returning.second, &id, "notice", "notice-made")
        .await;
    assert_eq!(status, StatusCode::OK, "{notice}");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    let objection = notice["objection_code"].as_str().unwrap().to_owned();
    assert!(!notice["result"].to_string().contains("ob1_"));
    let at = returning.world.clock.load(Ordering::SeqCst);
    let (status, _, recorded) = returning
        .step(&returning.second, &id, "notice/recorded", "notice-recorded")
        .await;
    assert_eq!(status, StatusCode::OK, "{recorded}");
    let waiting = returning.view(&id).await;
    assert_eq!(waiting["state"], "waiting");
    assert_eq!(waiting["wait_until_unix_seconds"], at + WAIT);
    assert_eq!(waiting["proposed_by_client_id"], ADJUDICATOR_A.0);
    assert_eq!(waiting["approved_by_client_id"], ADJUDICATOR_B.0);
    assert_eq!(waiting["notice_recorded_by_client_id"], ADJUDICATOR_B.0);
    assert_eq!(waiting["code_shown_to"][ADJUDICATOR_B.0], at);

    let early = returning.sign_in(COMPLETE, NEW, [203, 0, 113, 41]).await;
    assert_eq!(early.0, "/me?return=failed");
    returning.pass(WAIT).await;
    let wrong = returning
        .sign_in(COMPLETE, "idp-sub-dana", [203, 0, 113, 42])
        .await;
    assert_eq!(wrong.0, "/me?return=failed");
    let (outcome, headers) = returning.sign_in(COMPLETE, NEW, [203, 0, 113, 43]).await;
    assert_eq!(outcome, "/me?return=ok");
    let cookie = set_cookie_value(&headers, SESSION).unwrap();
    let (status, view) = session(&returning.world, &cookie).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["class"], "ordinary");
    assert!(view.get("account_return").is_none());
    assert_eq!(view["account_returned"], true);
    assert_eq!(returning.view(&id).await["state"], "ended");
    let (_, codes) = enrol_codes(&returning.world, &cookie, "codes-after-return").await;
    assert_eq!(codes.len(), 10);
    returning.world.idp.set_subject(NEW);
    let (_, again) = login_from(&returning.world, MANAGEMENT_APPLICATION, [203, 0, 113, 44]).await;
    let (_, view) = session(&returning.world, &again.unwrap()).await;
    assert_eq!(view["class"], "ordinary");
    assert!(view.get("account_returned").is_none(), "{view}");

    let history = all_history(&returning.world).await.to_string();
    for kind in [
        "identity-return-notice-made",
        "identity-return-notice-recorded",
        "subject-return-completed",
    ] {
        assert!(history.contains(kind), "{kind}");
    }
    for secret in [DANA, NEW, code.as_str(), objection.as_str()] {
        assert!(!history.contains(secret), "{secret}");
    }
}

/// Whoever has the notice stops the return. After that, and for whatever other reason, the public
/// form says one thing only.
#[tokio::test]
async fn an_objection_stops_the_return_and_every_refusal_looks_the_same() {
    let mut returning = locked_out().await;
    let id = returning.approved(json!({})).await;
    let code = returning.told(&id).await;
    let refused = exported("ratahq_identity_return_objections_refused_total");
    let (status, headers, body) = returning.object(&code, [203, 0, 113, 50]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(body, json!({"state": "stopped"}));
    let view = returning.view(&id).await;
    assert_eq!(view["state"], "stopped");
    assert_eq!(view["stopped"]["by"], "somebody-with-objection-code");

    let used = seen(returning.object(&code, [203, 0, 113, 51]).await);
    // A code of the right form for a return that never was.
    let mut unknown = code.clone().into_bytes();
    unknown[8] = if unknown[8] == b'A' { b'B' } else { b'A' };
    let unknown = String::from_utf8(unknown).unwrap();
    for wrong in [unknown.as_str(), "ob1_", "x", "", &id, &"ob1_A".repeat(400)] {
        assert_eq!(
            seen(returning.object(wrong, [203, 0, 113, 52]).await),
            used,
            "{wrong}"
        );
    }
    // The limit of one address, too.
    for _ in 0..8 {
        assert_eq!(seen(returning.object("x", [203, 0, 113, 53]).await), used);
    }
    assert!(exported("ratahq_identity_return_objections_refused_total") >= refused + 7);
    // Nothing the stopped return left behind completes.
    returning.pass(WAIT).await;
    let late = returning.sign_in(COMPLETE, NEW, [203, 0, 113, 54]).await;
    assert_eq!(late.0, "/me?return=failed");
    assert!(set_cookie_value(&late.1, SESSION).is_none());
    let events = history(&returning.world, "identity-return-objected").await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["target"]["resource_id"], id);
}

/// An objection that the store did not take looks like any other refusal.
#[tokio::test]
async fn an_objection_the_store_did_not_take_looks_like_every_refusal() {
    let returning = locked_out().await;
    let id = returning.approved(json!({})).await;
    let code = returning.told(&id).await;
    let wrong = seen(returning.object("x", [203, 0, 113, 60]).await);
    let at = returning.world.clock.load(Ordering::SeqCst);
    let mut other = PersistedService::start(config(at), returning.world.store.clone())
        .await
        .unwrap();
    provision(&mut other, APP, "subject-dave", at).await;
    assert_eq!(
        seen(returning.object(&code, [203, 0, 113, 61]).await),
        wrong
    );
}

/// The two public sign-ins of a return, and the page with the request code, refuse in one way.
#[tokio::test]
async fn the_public_sign_ins_of_a_return_refuse_in_one_way() {
    let returning = locked_out().await;
    let start = async |path: &str, application: &str, route: &str, peer: u8| {
        start_as(
            &returning.world,
            path,
            json!({"application": application, "route": route}),
            Some([203, 0, 114, peer]),
            None,
        )
        .await
    };
    let unknown = seen(start(REQUEST, "no-such-application", ROUTE, 1).await);
    for path in [REQUEST, COMPLETE] {
        // A product's own sign-in never brings a RataHQ account back.
        assert_eq!(seen(start(path, APP, ROUTE, 2).await), unknown);
        assert_eq!(
            seen(start(path, MANAGEMENT_APPLICATION, "no-such-route", 3).await),
            unknown
        );
    }
    let mut last = None;
    for _ in 0..12 {
        last = Some(start(COMPLETE, MANAGEMENT_APPLICATION, ROUTE, 4).await);
    }
    assert_eq!(seen(last.unwrap()), unknown);

    let none = seen(returning.shown_code(None).await);
    assert_eq!(
        seen(returning.shown_code(Some("another-browser")).await),
        none
    );
    assert_eq!(none, unknown);
    let (_, headers) = returning.sign_in(REQUEST, NEW, [203, 0, 114, 5]).await;
    let browser = set_cookie_value(&headers, RETURN_COOKIE).unwrap();
    advance(&returning.world, 60 * 60);
    assert_eq!(seen(returning.shown_code(Some(&browser)).await), none);
    // A completion nobody approved, for an account that is known and for one that is not.
    for sub in ["idp-sub-dana", "idp-sub-nobody"] {
        let (outcome, headers) = returning.sign_in(COMPLETE, sub, [203, 0, 114, 6]).await;
        assert_eq!(outcome, "/me?return=failed");
        assert!(set_cookie_value(&headers, SESSION).is_none());
        assert!(set_cookie_value(&headers, RETURN_COOKIE).is_none());
    }
}

/// Only adjudicators reach the routes, and one of them alone finishes nothing.
#[tokio::test]
async fn the_return_routes_are_for_adjudicators_only() {
    let returning = locked_out().await;
    let id = returning.approved(json!({})).await;
    let returned = format!("/api/v1/management/identity/returns/{id}");
    let account = format!("/api/v1/management/identity/persons/{DANA}/return");
    let proposal = format!("{PROPOSALS}/{id}");
    for path in [&returned, &account, &proposal] {
        assert_problem(
            &returning.get(&returning.world.manager, path).await,
            StatusCode::FORBIDDEN,
            "access_token_scope_insufficient",
        );
    }
    let manager = returning.world.manager.clone();
    for step in ["notice", "notice/recorded", "stop"] {
        let answer = returning
            .step(&manager, &id, step, "not-for-managers")
            .await;
        assert_problem(
            &answer,
            StatusCode::FORBIDDEN,
            "access_token_scope_insufficient",
        );
        let unknown = returning
            .step(&returning.first, &"a".repeat(64), step, "unknown-return")
            .await;
        // To the notice belongs a look at the return first.
        let (status, code) = if step == "notice" {
            (StatusCode::NOT_FOUND, "identity-proposal-unknown")
        } else {
            (StatusCode::CONFLICT, "identity-return-closed")
        };
        assert_problem(&unknown, status, code);
    }
    assert_eq!(returning.view(&id).await["state"], "notice-due");
}

/// Before the approval the proposer takes the return back, or the other adjudicator refuses it.
#[tokio::test]
async fn a_filed_return_is_withdrawn_or_refused() {
    let returning = locked_out().await;
    let code = returning.request_code(NEW).await;
    for (decision, token, state) in [
        ("withdraw", &returning.first, "withdrawn"),
        ("refuse", &returning.second, "refused"),
    ] {
        let mut body = json!({"reason_class": decision});
        for (field, value) in [
            ("subject", DANA),
            ("request_code", &code),
            ("contact", "application-record"),
            ("person_check", "known-in-person"),
        ] {
            body[field] = json!(value);
        }
        let key = format!("filed-to-{decision}");
        let (status, _, filed) = returning
            .command(&returning.first, PROPOSALS, &key, body)
            .await;
        assert_eq!(status, StatusCode::OK, "{filed}");
        let id = filed["result"]["proposal"]["proposal_id"].as_str().unwrap();
        let path = format!("{PROPOSALS}/{id}/{decision}");
        let (status, _, decided) = returning.command(token, &path, decision, json!({})).await;
        assert_eq!(status, StatusCode::OK, "{decided}");
        assert_eq!(decided["result"]["proposal"]["state"], state);
        assert_eq!(
            returning.approve(id, &code, "too-late").await.0,
            StatusCode::CONFLICT
        );
    }
}

/// Each making of a notice is on record for good, so one return allows only so many.
#[tokio::test]
async fn the_notice_of_one_return_is_made_only_so_often() {
    let returning = locked_out().await;
    let id = returning.approved(json!({})).await;
    for number in 0..10 {
        let (status, _, body) = returning
            .step(&returning.first, &id, "notice", &format!("notice-{number}"))
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    assert_problem(
        &returning
            .step(&returning.second, &id, "notice", "notice-too-many")
            .await,
        StatusCode::TOO_MANY_REQUESTS,
        "identity-return-notice-limited",
    );
    let made = history(&returning.world, "identity-return-notice-made").await;
    assert_eq!(made.len(), 10);
    // The other steps go on.
    let (status, _, stopped) = returning
        .step(&returning.second, &id, "stop", "stop-return")
        .await;
    assert_eq!(status, StatusCode::OK, "{stopped}");
    assert_eq!(stopped["result"]["state"], "stopped");
    assert_problem(
        &returning
            .step(&returning.first, &id, "notice/recorded", "told-after-stop")
            .await,
        StatusCode::CONFLICT,
        "identity-return-closed",
    );
}

/// A product account of dana's, with its own sign-in there: it was a second person's, whom two
/// adjudicators merged into dana. An account that dana linked would have no such sign-in.
async fn with_product(returning: &Returning) -> (String, String) {
    let world = &returning.world;
    let people = async || -> BTreeSet<_> {
        let service = world.service.lock().await;
        service.service().identity().subjects().cloned().collect()
    };
    let before = people().await;
    let member = enrol_member(world, "dana-at-product", "enrol-dana").await;
    let other = (people().await.difference(&before).next().unwrap()).clone();
    let (status, invitation, invited) = issue_invitation(
        &world.app,
        &world.consumer,
        member["membership_handle"].as_str().unwrap(),
        "dana",
        world.clock.load(Ordering::SeqCst),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{invited}");
    world.idp.set_subject("idp-sub-dana-product");
    signed_in(world, APP, &invitation.unwrap()).await;
    let rows_with = async |collection: &str, field: &str, value: &str| -> Vec<String> {
        let service = world.service.lock().await;
        let mut keys = Vec::new();
        service
            .service()
            .identity()
            .rows(&mut |row| {
                let row_value: Option<Value> = row
                    .value
                    .as_deref()
                    .and_then(|bytes| serde_json::from_slice(bytes).ok());
                if row.collection == collection
                    && row_value.is_some_and(|row| row[field].as_str() == Some(value))
                {
                    keys.push(row.key.clone());
                }
            })
            .unwrap();
        keys
    };
    let held = rows_with("identity/membership", "subject", other.as_str()).await;
    let sign_ins = rows_with("identity/binding", "membership_id", &held[0]).await;
    let case = "case-dana-twice";
    let path = format!("/api/v1/management/identity/persons/{other}/resolution-cases");
    let body = json!({"case": case, "decision": "suspected-duplicate"});
    let (status, _, opened) = returning
        .command(&returning.first, &path, "open-case", body)
        .await;
    assert_eq!(status, StatusCode::OK, "{opened}");
    let path = "/api/v1/management/identity/merge-proposals";
    let body = json!({
        "case": case,
        "continuing": DANA,
        "duplicate": other.to_string(),
        "rebind": sign_ins,
    });
    let (status, _, filed) = returning
        .command(&returning.first, path, "propose-merge", body)
        .await;
    assert_eq!(status, StatusCode::OK, "{filed}");
    let id = filed["result"]["proposal"]["proposal_id"].as_str().unwrap();
    let path = format!("{path}/{id}/approve");
    let (status, _, merged) = returning
        .command(&returning.second, &path, "approve-merge", json!({}))
        .await;
    assert_eq!(status, StatusCode::OK, "{merged}");
    let (outcome, cookie) = login_from(world, APP, [198, 51, 100, 12]).await;
    assert_eq!(outcome, "/me?signin=ok");
    let cookie = cookie.unwrap();
    let (_, view) = session(world, &cookie).await;
    (
        view["membership_handle"].as_str().unwrap().to_owned(),
        cookie,
    )
}

/// A sign-in that still works sees the return and stops it.
#[tokio::test]
async fn a_working_sign_in_sees_the_return_and_stops_it() {
    let returning = dana().await;
    let (_, before) = with_product(&returning).await;
    let (id_token, nonce) = signed_id_token(&returning.world, "idp-sub-dana");
    let at = returning.world.clock.load(Ordering::SeqCst);
    returning
        .world
        .service
        .lock()
        .await
        .commit(move |owner| {
            owner.end_sign_in_for_test((MANAGEMENT_APPLICATION, ROUTE), (&id_token, nonce), at)
        })
        .await
        .unwrap();
    let id = returning.approved(json!({})).await;
    // The approval ends every session, and the sign-in goes on working.
    assert_eq!(
        session(&returning.world, &before).await.0,
        StatusCode::UNAUTHORIZED
    );
    returning.world.idp.set_subject("idp-sub-dana-product");
    let (outcome, product) = login_from(&returning.world, APP, [198, 51, 100, 13]).await;
    assert_eq!(outcome, "/me?signin=ok");
    let product = product.unwrap();
    let (_, view) = session(&returning.world, &product).await;
    assert_eq!(view["account_return"], json!({"state": "notice-due"}));
    returning.told(&id).await;
    let (_, view) = session(&returning.world, &product).await;
    assert_eq!(
        view["account_return"],
        json!({"state": "waiting", "wait_until_unix_seconds": at + WAIT})
    );
    let (status, _, contested) = post_action(
        &returning.world,
        "/api/v1/subject/recovery/contest",
        &product,
        "not-my-return",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{contested}");
    let view = returning.view(&id).await;
    assert_eq!(view["state"], "stopped");
    assert_eq!(view["stopped"]["by"], "sign-in");
    let (_, view) = session(&returning.world, &product).await;
    assert!(view.get("account_return").is_none(), "{view}");
}

/// Whoever had the account may have begun to leave. The returned person decides about it.
#[tokio::test]
async fn a_returned_person_decides_about_a_leave_begun_before() {
    for (decision, state, after) in [
        ("cancel", "cancelled", "active"),
        ("finish", "finished", "terminated"),
    ] {
        let mut returning = dana().await;
        let (handle, product) = with_product(&returning).await;
        returning.world.idp.set_subject("idp-sub-dana-product");
        let product = step_up(&returning.world, &product, "leave").await;
        let (status, _, left) = leave(&returning.world, &product, "a-thief-leaves").await;
        assert_eq!(status, StatusCode::OK, "{left}");
        let (status, body) = adjudicate(
            &returning.world,
            &returning.first,
            DANA,
            "compromise",
            "dana-compromised",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let account = format!("/api/v1/management/identity/persons/{DANA}/return");
        let (_, _, account) = returning.get(&returning.first, &account).await;
        let leaving = account["returnable"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["holds"] == json!(["leaving"]))
            .unwrap_or_else(|| panic!("{account}"));
        let id = returning
            .approved(json!({"memberships": [leaving["membership"]]}))
            .await;
        returning.told(&id).await;
        returning.pass(WAIT).await;
        let (outcome, headers) = returning.sign_in(COMPLETE, NEW, [203, 0, 113, 71]).await;
        assert_eq!(outcome, "/me?return=ok");
        let cookie = set_cookie_value(&headers, SESSION).unwrap();
        let open = async |cookie: &str| {
            subject_call(
                &returning.world,
                "GET",
                "/api/v1/subject/open-leaves",
                cookie,
                None,
                None,
                None,
            )
            .await
        };
        let (status, _, leaves) = open(&cookie).await;
        assert_eq!(status, StatusCode::OK, "{leaves}");
        assert_eq!(
            leaves,
            json!({"leaves": [{"application": APP, "membership_handle": handle}]})
        );
        let path = format!("/api/v1/subject/open-leaves/{handle}/decision");
        let decide = async |cookie: &str, key: &str| {
            post_action(
                &returning.world,
                &path,
                cookie,
                key,
                Some(json!({"decision": decision})),
            )
            .await
        };
        assert_problem(
            &decide(&cookie, "without-confirmation").await,
            StatusCode::UNAUTHORIZED,
            "subject-step-up-required",
        );
        let confirmed = step_up(&returning.world, &cookie, "leave").await;
        let answer = decide(&confirmed, "decided").await;
        assert_eq!(answer.0, StatusCode::OK, "{}", answer.2);
        assert_eq!(answer.2["result"]["state"], state);
        assert_eq!(answer.2["result"]["membership_state"], after);
        assert!(!answer.2.to_string().contains(DANA));
        let rotated = set_cookie_value(&answer.1, SESSION).unwrap();
        assert_eq!(
            session(&returning.world, &confirmed).await.0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(open(&rotated).await.2, json!({"leaves": []}));
    }
}

/// Whoever files second, or looks at the person, learns which proposal or return is in the way.
#[tokio::test]
async fn an_adjudicator_finds_the_open_proposal_and_the_open_return_of_a_person() {
    let returning = locked_out().await;
    let open = async || {
        let path = format!("/api/v1/management/identity/persons/{DANA}/return");
        let (status, _, body) = returning.get(&returning.second, &path).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        (
            body["open_proposal_id"].clone(),
            body["open_return_id"].clone(),
        )
    };
    assert_eq!(open().await, (Value::Null, Value::Null));
    let code = returning.request_code(NEW).await;
    let (_, _, filed) = returning.file(&code, json!({})).await;
    let id = filed["result"]["proposal"]["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(open().await, (json!(id), Value::Null));

    let second = async |key: &str| {
        let body = json!({"subject": DANA, "request_code": code, "contact": "application-record",
            "person_check": "known-in-person"});
        returning
            .command(&returning.second, PROPOSALS, key, body)
            .await
    };
    let refused = second("filed-second").await;
    assert_problem(
        &refused,
        StatusCode::UNPROCESSABLE_ENTITY,
        "identity-transition-refused",
    );
    assert!(refused.2.to_string().contains(&id), "{}", refused.2);

    let (status, _, approved) = returning.approve(&id, &code, "return-approved").await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(open().await, (Value::Null, json!(id)));
    let refused = second("filed-third").await;
    assert_eq!(refused.0, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.2);
    assert!(refused.2.to_string().contains(&id), "{}", refused.2);

    let (status, _, _) = returning
        .step(&returning.second, &id, "stop", "stopped")
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(open().await, (Value::Null, Value::Null));
}

/// The first sign-in fails with its own outcome, so that the page can say what to do. It is the
/// same for everybody: an account that is in use here, and a provider that refused.
#[tokio::test]
async fn a_failed_request_code_is_no_failed_return() {
    let returning = dana().await;
    let (outcome, headers) = returning
        .sign_in(REQUEST, "idp-sub-dana", [203, 0, 113, 95])
        .await;
    assert_eq!(outcome, "/me?return=no-code");
    assert!(set_cookie_value(&headers, RETURN_COOKIE).is_none());
    assert!(set_cookie_value(&headers, SESSION).is_none());
}
