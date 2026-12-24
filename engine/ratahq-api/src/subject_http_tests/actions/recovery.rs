//! Recovery codes, attempts, quarantine, contest and adjudicated completion over HTTP
//! (`docs/plans/end-person-authentication.md` §6, P4 acceptance).

use ratahq_service::{
    InitialAdjudicationAuthority,
    client_auth::{RegisteredWorkloadClient, WorkloadGrant},
};

use super::*;
use crate::test_support::{TOKEN_AUDIENCE, exported, signing_key};

const QUARANTINE: u64 = ratahq_identity::recovery::RECOVERY_QUARANTINE_SECONDS;
const ADJUDICATOR_A: (&str, &str, u8) = ("client-http-adjudicator-a", "adjudicator-a-key", 21);
const ADJUDICATOR_B: (&str, &str, u8) = ("client-http-adjudicator-b", "adjudicator-b-key", 22);

fn adjudicator_authority(
    (client, key, seed): (&str, &str, u8),
    at: u64,
) -> InitialAdjudicationAuthority {
    let workload = format!("workload-{client}");
    InitialAdjudicationAuthority {
        registration: RegisteredWorkloadClient {
            client_id: client.to_owned(),
            token_endpoint_audience: TOKEN_AUDIENCE.to_owned(),
            key_id: key.to_owned(),
            verifying_key: signing_key(seed).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: workload.clone(),
            application_id: MANAGEMENT_APPLICATION.to_owned(),
            tenant_id: TENANT.to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-http-management".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: client.to_owned(),
            workload_id: workload,
            application_id: MANAGEMENT_APPLICATION.to_owned(),
            tenant_id: TENANT.to_owned(),
            environment: "production".to_owned(),
            audience: "ratahq-consumer-api".to_owned(),
            purpose: "identity-adjudication".to_owned(),
            scopes: vec![ratahq_service::ADJUDICATION_SCOPE.to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            // Outlives the 72 h quarantine these tests sit out.
            expires_at: at + QUARANTINE + 86_400,
        },
    }
}

/// Install two independent adjudicators.
async fn install_adjudicators(world: &World) {
    let at = world.clock.load(Ordering::SeqCst);
    world
        .service
        .lock()
        .await
        .commit(move |owner| {
            owner.reconcile_adjudication_authorities(vec![
                adjudicator_authority(ADJUDICATOR_A, at),
                adjudicator_authority(ADJUDICATOR_B, at),
            ])
        })
        .await
        .unwrap();
}

async fn adjudicator_token(world: &World, (client, key, seed): (&str, &str, u8)) -> String {
    let at = world.clock.load(Ordering::SeqCst);
    let body = json!({
        "client_id": client,
        "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        "client_assertion": assertion(client, key, seed, at, 120),
    });
    let (status, _, response) = send(
        &world.app,
        request("POST", "/api/v1/token", body.to_string(), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    response["access_token"].as_str().unwrap().to_owned()
}

async fn adjudicate(
    world: &World,
    token: &str,
    subject: &str,
    verb: &str,
    key: &str,
) -> (StatusCode, Value) {
    let at = world.clock.load(Ordering::SeqCst);
    let (status, _, body) = send(
        &world.app,
        command_request(
            &format!("/api/v1/management/identity/persons/{subject}/{verb}"),
            json!({"created_at_unix_seconds": at, "reason_class": "recovery-review"}),
            token,
            &format!("{key:_<28}"),
        ),
    )
    .await;
    (status, body)
}

/// Enrol codes from an ordinary session: the rotated cookie and the shown codes.
async fn enrol(world: &World, cookie: &str, key: &str) -> (String, Vec<String>) {
    let cookie = step_up(world, cookie, "recovery-codes").await;
    let (status, headers, body) = post_action(
        world,
        "/api/v1/subject/recovery-codes",
        cookie.as_str(),
        key,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let codes: Vec<String> = body["result"]["codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|code| code.as_str().unwrap().to_owned())
        .collect();
    (set_cookie_value(&headers, SESSION).unwrap(), codes)
}

async fn attempt(
    world: &World,
    application: &str,
    code: &str,
    peer: [u8; 4],
) -> (StatusCode, HeaderMap, Value) {
    let mut start = request(
        "POST",
        "/api/v1/subject/recovery/attempts",
        json!({"application": application, "code": code}).to_string(),
        None,
    );
    start
        .extensions_mut()
        .insert(PeerAddress(std::net::SocketAddr::from((peer, 40_000))));
    send(&world.app, start).await
}

#[tokio::test]
async fn recovery_codes_need_a_step_up_and_are_shown_once() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    assert_problem(
        &post_action(
            &world,
            "/api/v1/subject/recovery-codes",
            &cookie,
            "codes-plain",
            None,
        )
        .await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    let stepped = step_up(&world, &cookie, "recovery-codes").await;
    let csrf = csrf_of(&world, &stepped).await;
    let (status, headers, body) = subject_call(
        &world,
        "POST",
        "/api/v1/subject/recovery-codes",
        &stepped,
        Some(&csrf),
        Some("codes-once"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let codes = body["result"]["codes"].as_array().unwrap();
    assert_eq!(
        codes.len(),
        ratahq_identity::recovery::RECOVERY_CODES_PER_SET
    );
    assert!(
        codes
            .iter()
            .all(|code| code.as_str().unwrap().starts_with("rc1_"))
    );
    // The step-up was consumed: the session rotated.
    assert_eq!(session(&world, &stepped).await.0, StatusCode::UNAUTHORIZED);
    let rotated = set_cookie_value(&headers, SESSION).unwrap();
    // An exact replay returns the receipt and never the codes again.
    let csrf = csrf_of(&world, &rotated).await;
    let (status, _, replay) = subject_call(
        &world,
        "POST",
        "/api/v1/subject/recovery-codes",
        &rotated,
        Some(&csrf),
        Some("codes-once"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{replay}");
    assert!(replay["result"].get("codes").is_none(), "{replay}");
    let enrolled = history(&world, "subject-recovery-codes-enrolled").await;
    assert_eq!(enrolled.len(), 1);
    assert_eq!(enrolled[0]["target"]["resource_id"], bob_handle);
    let text = all_history(&world).await.to_string();
    for code in codes {
        let code = code.as_str().unwrap();
        assert!(
            !text.contains(code) && !text.contains(&code[27..]),
            "{code}"
        );
    }
    assert!(!text.contains("subject-bob"));
}

/// New codes asked for again after the replay horizon are refused by the retained history, and
/// that refusal keeps the session and its step-up.
#[tokio::test]
async fn codes_asked_for_again_after_their_replay_horizon_are_refused_and_keep_the_session() {
    const REPLAY_HORIZON: u64 = 7 * 24 * 60 * 60;
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    enrol(&world, &cookie, "codes-repeated").await;

    advance(&world, REPLAY_HORIZON + 301);
    let cookie = login(&world, APP).await.1.unwrap();
    let cookie = step_up(&world, &cookie, "recovery-codes").await;
    assert_problem(
        &post_action(
            &world,
            "/api/v1/subject/recovery-codes",
            &cookie,
            "codes-repeated",
            None,
        )
        .await,
        StatusCode::CONFLICT,
        "idempotency-conflict",
    );
    let (status, view) = session(&world, &cookie).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["step_up_action"], "recovery-codes");
}

#[tokio::test]
async fn a_recovery_attempt_the_store_did_not_take_is_not_called_a_wrong_code() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    let (_, codes) = enrol(&world, &cookie, "codes-conflict").await;
    // Another writer moves the stored state on, so this service's next write is refused.
    let at = world.clock.load(Ordering::SeqCst);
    let mut other = PersistedService::start(config(at), world.store.clone())
        .await
        .unwrap();
    provision(&mut other, APP, "subject-dave", at).await;

    let (status, _, answer) = attempt(&world, APP, &codes[0], [203, 0, 113, 9]).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{answer}");
}

#[tokio::test]
async fn a_code_begins_recovery_revokes_every_session_and_works_once() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    let (_, other) = login_from(&world, APP, [198, 51, 100, 90]).await;
    let other = other.unwrap();
    let (cookie, codes) = enrol(&world, &cookie, "codes-begin").await;
    let at = world.clock.load(Ordering::SeqCst);
    let (status, headers, begun) = attempt(&world, APP, &codes[2], [203, 0, 113, 1]).await;
    assert_eq!(status, StatusCode::OK, "{begun}");
    assert_eq!(begun["quarantine_until_unix_seconds"], at + QUARANTINE);
    // Every old session of the person is revoked.
    assert_eq!(session(&world, &cookie).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(session(&world, &other).await.0, StatusCode::UNAUTHORIZED);
    let recovery = set_cookie_value(&headers, SESSION).unwrap();
    let (status, view) = session(&world, &recovery).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["class"], "rights-recovery");
    assert_eq!(view["recovery_code_session"], true);
    assert_eq!(
        view["recovery"]["quarantine_until_unix_seconds"],
        at + QUARANTINE
    );
    assert_eq!(view["membership_handle"], bob_handle);
    // Read-only: the record reads, nothing else.
    assert_eq!(record(&world, &recovery).await.0, StatusCode::OK);
    assert_problem(
        &leave(&world, &recovery, "recovery-leave").await,
        StatusCode::FORBIDDEN,
        "subject-session-class-insufficient",
    );
    // The set is consumed: neither that code nor any other of it begins anything again.
    for code in [&codes[2], &codes[5]] {
        let (status, _, body) = attempt(&world, APP, code, [203, 0, 113, 2]).await;
        assert_eq!(
            (status, body["code"].as_str()),
            (StatusCode::UNAUTHORIZED, Some("invalid-token"))
        );
    }
    let begun = history(&world, "subject-recovery-begun").await;
    assert_eq!(begun.len(), 1);
    assert_eq!(begun[0]["target"]["resource_id"], bob_handle);
    assert!(
        !all_history(&world)
            .await
            .to_string()
            .contains("subject-bob")
    );
}

#[tokio::test]
async fn recovery_attempts_are_rate_limited_and_never_say_why_they_failed() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    let (_, codes) = enrol(&world, &cookie, "codes-limit").await;
    let lookup = &codes[0][4..26];
    let wrong_secret = format!("rc1_{lookup}_{}", "A".repeat(22));
    let unknown = format!("rc1_{}_{}", "B".repeat(22), "A".repeat(22));
    // Malformed, unknown, wrong secret and wrong application: one refusal, same body.
    let mut bodies = Vec::new();
    for (application, code, peer) in [
        (APP, "rc1_short", [192, 0, 2, 1]),
        (APP, unknown.as_str(), [192, 0, 2, 2]),
        (APP, wrong_secret.as_str(), [192, 0, 2, 3]),
        (MANAGEMENT_APPLICATION, codes[0].as_str(), [192, 0, 2, 4]),
    ] {
        let (status, _, body) = attempt(&world, application, code, peer).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
        bodies.push((body["code"].clone(), body["detail"].clone()));
    }
    assert!(
        bodies.windows(2).all(|pair| pair[0] == pair[1]),
        "{bodies:?}"
    );
    let limited = exported("ratahq_subject_rate_limited_total");
    // Per membership: wrong guesses from rotating addresses exhaust bob's budget, after which
    // even his real code is refused, identically.
    for index in 0..4 {
        let (status, _, _) = attempt(&world, APP, &wrong_secret, [198, 18, 0, index]).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let (status, _, body) = attempt(&world, APP, &codes[1], [198, 18, 1, 1]).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("invalid-token"))
    );
    let (_, view) = session(&world, &signed_in_again(&world).await).await;
    assert_eq!(view["class"], "ordinary", "the person is untouched");
    let after_membership = exported("ratahq_subject_rate_limited_total");
    assert!(after_membership > limited);
    // Per client address: one address soon stops being served at all.
    let mut statuses = Vec::new();
    for _ in 0..(crate::consumer::SUBJECT_RECOVERY_ATTEMPTS_BURST_PER_PEER + 1) {
        statuses.push(attempt(&world, APP, &unknown, [192, 0, 2, 99]).await.0);
    }
    assert_eq!(
        statuses.last(),
        Some(&StatusCode::SERVICE_UNAVAILABLE),
        "{statuses:?}"
    );
    assert!(exported("ratahq_subject_rate_limited_total") > after_membership);
}

/// A fresh ordinary sign-in of bob's from its own address.
async fn signed_in_again(world: &World) -> String {
    let (outcome, cookie) = login_from(world, APP, [198, 51, 100, 91]).await;
    assert_eq!(outcome, "/me?signin=ok");
    cookie.unwrap()
}

#[tokio::test]
async fn a_still_working_sign_in_contests_the_recovery_which_then_never_completes() {
    let world = world().await;
    install_adjudicators(&world).await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    let (_, codes) = enrol(&world, &cookie, "codes-contest").await;
    let (_, headers, _) = attempt(&world, APP, &codes[0], [203, 0, 113, 10]).await;
    let recovery = set_cookie_value(&headers, SESSION).unwrap();
    // The recovery-code session cannot contest its own recovery.
    assert_problem(
        &post_action(
            &world,
            "/api/v1/subject/recovery/contest",
            &recovery,
            "contest-self",
            None,
        )
        .await,
        StatusCode::FORBIDDEN,
        "subject-session-class-insufficient",
    );
    // Bob's provider account still works: a rights sign-in shows the pending recovery.
    let (outcome, signed) = login_from(&world, APP, [198, 51, 100, 92]).await;
    assert_eq!(outcome, "/me?signin=ok");
    let signed = signed.unwrap();
    let (_, view) = session(&world, &signed).await;
    assert_eq!(view["class"], "rights-recovery");
    assert_eq!(view["recovery"]["contested"], false);
    let (status, _, contested) = post_action(
        &world,
        "/api/v1/subject/recovery/contest",
        &signed,
        "contest-it",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{contested}");
    assert_eq!(contested["result"]["state"], "contested");
    assert_eq!(session(&world, &recovery).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(history(&world, "subject-recovery-contested").await.len(), 1);
    // Control is back: an ordinary sign-in works again.
    let (_, view) = session(&world, &signed_in_again(&world).await).await;
    assert_eq!(view["class"], "ordinary");
    // A contested recovery never completes, even after the quarantine.
    advance(&world, QUARANTINE);
    let token = adjudicator_token(&world, ADJUDICATOR_B).await;
    let (status, body) = adjudicate(
        &world,
        &token,
        "subject-bob",
        "recovery/complete",
        "complete-contested",
    )
    .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("subject-recovery-contested"))
    );
}

#[tokio::test]
async fn a_compromised_person_recovers_end_to_end_through_a_code_and_another_adjudicator() {
    let world = world().await;
    install_adjudicators(&world).await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    let (_, codes) = enrol(&world, &cookie, "codes-e2e").await;
    // Adjudicator A records the compromise: every binding quarantined, no sign-in at all.
    let token_a = adjudicator_token(&world, ADJUDICATOR_A).await;
    let (status, body) = adjudicate(
        &world,
        &token_a,
        "subject-bob",
        "compromise",
        "compromise-bob",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(session(&world, &cookie).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(
        login_from(&world, APP, [198, 51, 100, 93]).await,
        (FAILED.to_owned(), None)
    );
    // The person begins recovery with a code; no provider account is needed.
    let (status, headers, begun) = attempt(&world, APP, &codes[0], [203, 0, 113, 20]).await;
    assert_eq!(status, StatusCode::OK, "{begun}");
    let recovery = set_cookie_value(&headers, SESSION).unwrap();
    assert_eq!(
        session(&world, &recovery).await.1["class"],
        "rights-recovery"
    );
    // Too early, then the compromise recorder, then a different adjudicator.
    let token_b = adjudicator_token(&world, ADJUDICATOR_B).await;
    let (status, body) = adjudicate(
        &world,
        &token_b,
        "subject-bob",
        "recovery/complete",
        "complete-early",
    )
    .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (
            StatusCode::CONFLICT,
            Some("subject-recovery-quarantine-active")
        )
    );
    advance(&world, QUARANTINE);
    let token_a = adjudicator_token(&world, ADJUDICATOR_A).await;
    let (status, body) = adjudicate(
        &world,
        &token_a,
        "subject-bob",
        "recovery/complete",
        "complete-by-a",
    )
    .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (
            StatusCode::CONFLICT,
            Some("identity-recovery-adjudicator-conflict")
        )
    );
    let token_b = adjudicator_token(&world, ADJUDICATOR_B).await;
    let (status, body) = adjudicate(
        &world,
        &token_b,
        "subject-bob",
        "recovery/complete",
        "complete-by-b",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["result"]["control"], "controlled");
    // The management credential of this fixture expired during the quarantine; read the
    // tenant history straight from the store instead.
    let completed = tenant_history_from_store(
        &world,
        ratahq_store::BusinessEventKind::IdentityRecoveryCompleted,
    )
    .await;
    assert_eq!(completed.len(), 1);
    assert!(
        !serde_json::to_string(&completed)
            .unwrap()
            .contains("subject-bob")
    );
    // The person relinks a new provider account (provisioning re-issues an invitation) and,
    // once an adjudicator reactivates the suspended membership, signs in normally again.
    let at = world.clock.load(Ordering::SeqCst);
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).unwrap();
    let secret = ratahq_identity::InvitationSecret::from_csprng_bytes(bytes);
    let shown = secret.expose_once();
    let application = ratahq_identity::domain::ApplicationId::new(APP).unwrap();
    let handle: ratahq_identity::MembershipHandle =
        serde_json::from_value(json!(bob_handle)).unwrap();
    world
        .service
        .lock()
        .await
        .commit(move |owner| {
            let membership = owner
                .identity()
                .membership_by_handle(&application, &handle)
                .unwrap()
                .membership_id
                .to_string();
            owner.issue_identity_invitation(&membership, &secret, at)
        })
        .await
        .unwrap();
    world.idp.set_subject("idp-sub-bob-recovered");
    assert_eq!(redeem(&world, APP, &shown).await, "/me?signin=redeemed");
    let application = ratahq_identity::domain::ApplicationId::new(APP).unwrap();
    let handle: ratahq_identity::MembershipHandle =
        serde_json::from_value(json!(bob_handle)).unwrap();
    world
        .service
        .lock()
        .await
        .commit(move |owner| {
            let membership = owner
                .identity()
                .membership_by_handle(&application, &handle)
                .unwrap()
                .membership_id
                .to_string();
            owner.transition_identity_membership(
                &membership,
                ratahq_identity::MembershipTransition::Reactivate,
                "post-recovery",
            )
        })
        .await
        .unwrap();
    let (outcome, normal) = login_from(&world, APP, [198, 51, 100, 94]).await;
    assert_eq!(outcome, "/me?signin=ok");
    let (_, view) = session(&world, &normal.unwrap()).await;
    assert_eq!(view["class"], "ordinary");
    assert_eq!(view["membership_handle"], bob_handle);
    let everything = serde_json::to_string(&tenant_history_all_from_store(&world).await).unwrap();
    for code in &codes {
        assert!(!everything.contains(code.as_str()));
    }
    assert!(!everything.contains("subject-bob"));
}

async fn tenant_history_query(
    world: &World,
    kind: Option<ratahq_store::BusinessEventKind>,
) -> Vec<ratahq_store::BusinessHistoryEvent> {
    use ratahq_store::ServiceStateStore as _;
    world
        .store
        .business_history(
            &ratahq_engine::OperatorPrincipal::new(crate::test_support::OPERATOR).unwrap(),
            &ratahq_store::BusinessHistoryQuery {
                scope: ratahq_store::HistoryScope::Tenant {
                    tenant_id: TENANT.to_owned(),
                },
                cursor_position: None,
                upper_revision: None,
                limit: 200,
                kind,
                state: None,
                from_unix_seconds: None,
                to_unix_seconds: None,
                identifier: None,
                retention_before_unix_seconds: 0,
            },
        )
        .await
        .unwrap()
        .events
}

async fn tenant_history_from_store(
    world: &World,
    kind: ratahq_store::BusinessEventKind,
) -> Vec<ratahq_store::BusinessHistoryEvent> {
    tenant_history_query(world, Some(kind)).await
}

async fn tenant_history_all_from_store(world: &World) -> Vec<ratahq_store::BusinessHistoryEvent> {
    tenant_history_query(world, None).await
}

#[tokio::test]
async fn only_a_fresh_sign_in_after_completed_recovery_can_replace_the_old_passkeys() {
    use ratahq_test_idp::passkey::SoftwarePasskey;
    let world = ratahq_world().await;
    install_adjudicators(&world).await;
    let cookie = person_controls::signed_in_to_ratahq(&world).await;
    let (cookie, codes) = enrol(&world, &cookie, "codes-before-passkey").await;
    let cookie = step_up(&world, &cookie, "add-passkey").await;
    let (old, _) = passkeys::added(
        &world,
        &cookie,
        "Original",
        "original",
        &mut SoftwarePasskey::new(SITE, 1),
    )
    .await;
    let (status, headers, begun) =
        attempt(&world, MANAGEMENT_APPLICATION, &codes[0], [203, 0, 113, 13]).await;
    assert_eq!(status, StatusCode::OK, "{begun}");
    let recovery = set_cookie_value(&headers, SESSION).unwrap();
    assert_eq!(session(&world, &old).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(
        session(&world, &recovery).await.1["class"],
        "rights-recovery"
    );
    let list = "/api/v1/subject/passkeys";
    assert_eq!(
        subject_call(&world, "GET", list, &recovery, None, None, None)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    advance(&world, 3600);
    assert_eq!(session(&world, &recovery).await.0, StatusCode::UNAUTHORIZED);
    let ended = || async {
        world
            .service
            .lock()
            .await
            .service()
            .identity()
            .events()
            .iter()
            .filter(|event| {
                matches!(
                    event.kind,
                    ratahq_identity::IdentityEventKind::PasskeysEnded
                )
            })
            .count()
    };
    assert_eq!(ended().await, 0);
    advance(&world, QUARANTINE - 3600);
    let token = adjudicator_token(&world, ADJUDICATOR_A).await;
    let (status, result) = adjudicate(
        &world,
        &token,
        "subject-dana",
        "recovery/complete",
        "complete-recovery",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(ended().await, 1);
    let (_, cookie) = login(&world, MANAGEMENT_APPLICATION).await;
    let cookie = cookie.unwrap();
    let (status, _, view) = subject_call(&world, "GET", list, &cookie, None, None, None).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(
        view,
        json!({"passkeys":[], "replacement_after_recovery":true})
    );
    let cookie = step_up(&world, &cookie, "add-passkey").await;
    let (cookie, _) = passkeys::added(
        &world,
        &cookie,
        "New device",
        "replacement",
        &mut SoftwarePasskey::new(SITE, 2),
    )
    .await;
    let (_, _, view) = subject_call(&world, "GET", list, &cookie, None, None, None).await;
    assert_eq!(view["replacement_after_recovery"], false);
    assert_eq!(view["passkeys"][0]["passkey"], "passkey-2");
    let (status, refusal) = begin_bound(
        &world,
        "/api/v1/subject/step-up",
        &cookie,
        json!({"route":ROUTE,"action":"add-passkey"}),
    )
    .await
    .unwrap_err();
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refusal["code"], "passkey-refused");
}
