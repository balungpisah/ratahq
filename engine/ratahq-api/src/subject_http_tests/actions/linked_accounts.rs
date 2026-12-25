//! What a person does from their RataHQ sign-in with an account they linked: see it, open its
//! record, give and take back permissions, contest a claim, leave it and unlink it.

use ratahq_test_idp::passkey::SoftwarePasskey;

use super::{
    passkeys::{confirmed, confirmed_for, confirmed_link, start},
    person_controls::{accept, claim_token, enrol, ready_to_link},
    *,
};

type Answer = (StatusCode, HeaderMap, Value);

const MEMBER: &str = "idp-sub-member";
const ACCOUNTS: &str = "/api/v1/subject/accounts";
const LEAVE: &str = "/api/v1/subject/memberships/current/leave";
const CLOSE: &str = "/api/v1/subject/memberships/current/close-departure";
const UNDECIDED: &str = "subject-linked-accounts-undecided";

/// A person signed in to RataHQ and the account they linked, which they had opened with the
/// product's own sign-in before.
struct Linked {
    handle: String,
    cookie: String,
    phone: SoftwarePasskey,
}

/// The account `member` of the product with a sign-in of its own, not linked yet.
async fn product_account(world: &World) -> String {
    let member = enrol(world, "member-to-claim", "enrol-claim").await;
    let handle = member["membership_handle"].as_str().unwrap().to_owned();
    let at = world.clock.load(Ordering::SeqCst);
    let (status, invitation, invited) =
        issue_invitation(&world.app, &world.consumer, &handle, "member", at).await;
    assert_eq!(status, StatusCode::OK, "{invited}");
    world.idp.set_subject(MEMBER);
    signed_in(world, APP, &invitation.unwrap()).await;
    handle
}

async fn linked(world: &World) -> Linked {
    let handle = product_account(world).await;
    link(world, handle).await
}

async fn link(world: &World, handle: String) -> Linked {
    let token = claim_token(world, &handle, "claim-link").await;
    let (cookie, phone) = ready_to_link(world, &token).await;
    let answer = accept(world, &cookie, "claim-by-person", &token).await;
    let cookie = next(&answer);
    Linked {
        handle,
        cookie,
        phone,
    }
}

/// The session that follows a command which used up its confirmation.
fn next((status, headers, body): &Answer) -> String {
    assert_eq!(*status, StatusCode::OK, "{body}");
    set_cookie_value(headers, SESSION).unwrap()
}

async fn get(world: &World, path: &str, cookie: &str) -> Answer {
    subject_call(world, "GET", path, cookie, None, None, None).await
}

async fn accounts(world: &World, cookie: &str) -> Vec<Value> {
    let (status, _, body) = get(world, ACCOUNTS, cookie).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["accounts"].as_array().unwrap().clone()
}

async fn unlink_preview(world: &World, cookie: &str, handle: &str) -> Value {
    let (status, _, body) = get(world, &format!("{ACCOUNTS}/{handle}/unlink"), cookie).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn unlink(world: &World, cookie: &str, handle: &str, key: &str, seen: &Value) -> Answer {
    post_action(
        world,
        &format!("{ACCOUNTS}/{handle}/unlink"),
        cookie,
        key,
        Some(json!({"consequence": seen["consequence"]})),
    )
    .await
}

/// Look, confirm and unlink: the answer.
async fn unlinked(world: &World, person: &mut Linked, key: &str) -> Answer {
    let seen = unlink_preview(world, &person.cookie, &person.handle).await;
    let cookie = confirmed_for(
        world,
        &person.cookie,
        "unlink-account",
        &person.handle,
        &mut person.phone,
    )
    .await;
    let answer = unlink(world, &cookie, &person.handle, key, &seen).await;
    person.cookie = next(&answer);
    answer
}

fn permission(world: &World, grant: &str, recipient: &str, revision: u64) -> Value {
    let at = world.clock.load(Ordering::SeqCst);
    json!({
        "owner_presentation_grant_id": grant,
        "purpose": "living_record",
        "recipient": recipient,
        "period": {"starts_at_unix_seconds": at - 100, "ends_at_unix_seconds": at + 1_000},
        "expected_consent_revision": revision,
    })
}

fn about(account: &str, mut body: Value) -> Value {
    body["account"] = json!(account);
    body
}

const GRANTS: &str = "/api/v1/subject/grants";
const STEP_UP: (StatusCode, &str) = (StatusCode::UNAUTHORIZED, "subject-step-up-required");

#[tokio::test]
async fn a_linked_account_is_seen_and_controlled_from_ratahq() {
    let world = ratahq_world().await;
    let mut dana = linked(&world).await;
    let at = world.clock.load(Ordering::SeqCst);
    let handle = dana.handle.clone();
    submit(
        &world,
        claim(
            "claim-linked",
            &handle,
            at,
            ContributionSensitivity::MemberVisible,
        ),
    )
    .await;

    let held = accounts(&world, &dana.cookie).await;
    assert_eq!(held.len(), 2);
    let own = held
        .iter()
        .find(|account| account["current_session"] == true)
        .unwrap();
    assert_eq!(
        (&own["application"], &own["linked"]),
        (&json!(MANAGEMENT_APPLICATION), &json!(false))
    );
    let theirs = held
        .iter()
        .find(|account| account["membership_handle"] == handle.as_str())
        .unwrap();
    assert_eq!(
        *theirs,
        json!({
            "application": APP, "membership_handle": handle, "state": "active",
            "current_session": false, "linked": true, "linked_since_unix_seconds": at,
            "permissions": [], "permissions_elsewhere": [],
        })
    );

    // The record of another account opens after a confirmation that names it, and only it.
    let record_of = format!("/api/v1/subject/record?account={handle}");
    let refused = |answer: &Answer| assert_problem(answer, STEP_UP.0, STEP_UP.1);
    refused(&get(&world, &record_of, &dana.cookie).await);
    let own_handle = own["membership_handle"].as_str().unwrap().to_owned();
    dana.cookie = confirmed_for(
        &world,
        &dana.cookie,
        "create-grant",
        &handle,
        &mut dana.phone,
    )
    .await;
    refused(&get(&world, &record_of, &dana.cookie).await);
    dana.cookie = confirmed_for(
        &world,
        &dana.cookie,
        "open-account",
        &handle,
        &mut dana.phone,
    )
    .await;
    let (status, _, seen) = get(&world, &record_of, &dana.cookie).await;
    assert_eq!(status, StatusCode::OK, "{seen}");
    let shown = seen["memberships"].as_array().unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(
        shown[0]["projection"]["claims"][0]["claim_id"],
        "claim-linked"
    );
    let (_, _, seen) = get(&world, "/api/v1/subject/record", &dana.cookie).await;
    assert!(!seen.to_string().contains("claim-linked"), "{seen}");

    // An account of somebody else is refused as one that does not exist.
    let (bob, _) = world.invitations[0].clone();
    let foreign = get(
        &world,
        &format!("/api/v1/subject/grants?account={bob}"),
        &dana.cookie,
    )
    .await;
    assert_problem(&foreign, StatusCode::NOT_FOUND, "not-found");
    let nobody = "0".repeat(32);
    let unknown = get(
        &world,
        &format!("/api/v1/subject/grants?account={nobody}"),
        &dana.cookie,
    )
    .await;
    assert_eq!(
        (unknown.0, &unknown.2["detail"]),
        (foreign.0, &foreign.2["detail"])
    );

    // A permission is confirmed for the account it is on.
    let first = "grant-on-linked-account-01";
    let terms = about(&handle, permission(&world, first, "example://room/one", 0));
    dana.cookie = confirmed(&world, &dana.cookie, "create-grant", &mut dana.phone).await;
    refused(
        &post_action(
            &world,
            GRANTS,
            &dana.cookie,
            "grant-own",
            Some(terms.clone()),
        )
        .await,
    );
    dana.cookie = confirmed_for(
        &world,
        &dana.cookie,
        "create-grant",
        &handle,
        &mut dana.phone,
    )
    .await;
    let on_own = about(
        &own_handle,
        permission(&world, first, "example://room/one", 0),
    );
    refused(&post_action(&world, GRANTS, &dana.cookie, "grant-other", Some(on_own)).await);
    let given = post_action(&world, GRANTS, &dana.cookie, "grant-linked", Some(terms)).await;
    dana.cookie = next(&given);
    assert_eq!(given.2["result"]["subject"], handle);
    let held = accounts(&world, &dana.cookie).await;
    let theirs = held.iter().find(|a| a["linked"] == true).unwrap();
    assert_eq!(theirs["permissions"][0]["grant_id"], first);

    // Less permission and a contest need no confirmation, but name the account.
    let withdraw = format!("{GRANTS}/{first}/withdraw");
    let body = json!({"expected_consent_revision": 1});
    let elsewhere = post_action(
        &world,
        &withdraw,
        &dana.cookie,
        "take-own",
        Some(body.clone()),
    )
    .await;
    assert_ne!(elsewhere.0, StatusCode::OK, "{}", elsewhere.2);
    let body = about(&handle, body);
    let (status, _, taken) =
        post_action(&world, &withdraw, &dana.cookie, "take-linked", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    let contest = "/api/v1/subject/claims/claim-linked/contest";
    let elsewhere = post_action(
        &world,
        contest,
        &dana.cookie,
        "contest-own",
        Some(json!({})),
    )
    .await;
    assert_problem(&elsewhere, StatusCode::NOT_FOUND, "claim-not-found");
    let body = about(&handle, json!({"reason": "That was someone else."}));
    let (status, _, disputed) =
        post_action(&world, contest, &dana.cookie, "contest-linked", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{disputed}");
}

/// Before a link nobody permits the product to read through the account they link later.
#[tokio::test]
async fn a_permission_from_before_the_link_gives_the_product_nothing() {
    let world = ratahq_world().await;
    world.service.lock().await.publish_sharing_for_test();
    let handle = product_account(&world).await;
    let token = claim_token(&world, &handle, "claim-link").await;
    let (cookie, mut phone) = ready_to_link(&world, &token).await;
    let recipient = "example://room/one";
    let early = "grant-from-before-the-link";
    let late = "grant-from-after-the-link-1";

    let cookie = confirmed(&world, &cookie, "create-grant", &mut phone).await;
    let terms = permission(&world, early, recipient, 0);
    let given = post_action(&world, GRANTS, &cookie, "own-early", Some(terms)).await;
    world.clock.fetch_add(1, Ordering::SeqCst);
    let cookie = confirmed_link(&world, &next(&given), &token, &mut phone).await;
    let mut cookie = next(&accept(&world, &cookie, "claim-by-person", &token).await);
    world.clock.fetch_add(1, Ordering::SeqCst);

    // After the link the same permission exists on the linked account, for both names.
    for (revision, grant) in [early, late].into_iter().enumerate() {
        cookie = confirmed_for(&world, &cookie, "create-grant", &handle, &mut phone).await;
        let terms = permission(&world, grant, recipient, revision as u64);
        let terms = Some(about(&handle, terms));
        cookie = next(&post_action(&world, GRANTS, &cookie, grant, terms).await);
    }
    cookie = confirmed(&world, &cookie, "create-grant", &mut phone).await;
    let terms = permission(&world, late, recipient, 1);
    next(&post_action(&world, GRANTS, &cookie, "own-late", Some(terms)).await);

    let at = world.clock.load(Ordering::SeqCst);
    let read = async |grant: &str| {
        let path = format!(
            "/api/v1/passport/subjects/{handle}/projection\
             ?owner_presentation_grant_id={grant}&purpose=living_record\
             &recipient=example%3A%2F%2Froom%2Fone&sources={MANAGEMENT_APPLICATION}\
             &period_starts_at_unix_seconds={at}&period_ends_at_unix_seconds={at}"
        );
        let read = request("GET", &path, Body::empty(), Some(&world.consumer));
        send(&world.app, read).await
    };
    let refused = read(early).await;
    assert_problem(
        &refused,
        StatusCode::UNPROCESSABLE_ENTITY,
        "owner-presentation-refused",
    );
    let (status, _, body) = read(late).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn an_unlinked_account_stands_by_itself() {
    let world = ratahq_world().await;
    let mut dana = linked(&world).await;
    let handle = dana.handle.clone();
    for (key, account, recipient) in [
        ("given-on-linked", Some(&handle), "example://room/one"),
        ("given-to-product", None, APP),
        ("given-elsewhere", None, "example://room/one"),
    ] {
        let revision = u64::from(key == "given-elsewhere");
        let terms = permission(&world, &format!("{key:_<24}"), recipient, revision);
        let terms = match account {
            Some(account) => about(account, terms),
            None => terms,
        };
        dana.cookie = match account {
            Some(account) => {
                confirmed_for(
                    &world,
                    &dana.cookie,
                    "create-grant",
                    account,
                    &mut dana.phone,
                )
                .await
            }
            None => confirmed(&world, &dana.cookie, "create-grant", &mut dana.phone).await,
        };
        dana.cookie = next(&post_action(&world, GRANTS, &dana.cookie, key, Some(terms)).await);
    }

    let seen = unlink_preview(&world, &dana.cookie, &handle).await;
    assert_eq!(seen["application_sign_in_opens"], true);
    let ends: Vec<_> = seen["permissions_end"]
        .as_array()
        .unwrap()
        .iter()
        .map(|end| {
            (
                end["application"].as_str().unwrap(),
                end["permission"]["recipient"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        ends,
        [(APP, "example://room/one"), (MANAGEMENT_APPLICATION, APP)]
    );

    // Its own confirmation, and none for another action or without the account.
    let refused = unlink(&world, &dana.cookie, &handle, "unlink-plain", &seen).await;
    assert_problem(&refused, STEP_UP.0, STEP_UP.1);
    dana.cookie = confirmed_for(&world, &dana.cookie, "leave", &handle, &mut dana.phone).await;
    let refused = unlink(&world, &dana.cookie, &handle, "unlink-as-leave", &seen).await;
    assert_problem(&refused, STEP_UP.0, STEP_UP.1);
    let unnamed = start(&world, &dana.cookie, json!({"action": "unlink-account"})).await;
    assert_problem(&unnamed, StatusCode::BAD_REQUEST, "malformed-request");

    // What the person saw must still be so.
    dana.cookie = confirmed_for(
        &world,
        &dana.cookie,
        "unlink-account",
        &handle,
        &mut dana.phone,
    )
    .await;
    let withdraw = format!("{GRANTS}/{:_<24}/withdraw", "given-to-product");
    let body = json!({"expected_consent_revision": 2});
    let (status, _, taken) =
        post_action(&world, &withdraw, &dana.cookie, "take-back", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{taken}");
    let stale = unlink(&world, &dana.cookie, &handle, "unlink-stale", &seen).await;
    assert_problem(
        &stale,
        StatusCode::CONFLICT,
        "subject-confirmation-required",
    );
    let seen = unlink_preview(&world, &dana.cookie, &handle).await;
    let answer = unlink(&world, &dana.cookie, &handle, "unlink-seen", &seen).await;
    let used = std::mem::replace(&mut dana.cookie, next(&answer));
    assert_eq!(answer.2["result"]["state"], "unclaimed");
    assert_eq!(session(&world, &used).await.0, StatusCode::UNAUTHORIZED);
    // A lost answer is given again.
    let again = unlink(&world, &dana.cookie, &handle, "unlink-seen", &seen).await;
    assert_eq!(again.2, answer.2);

    // RataHQ knows only its own account, with the permission that did not name the product.
    let held = accounts(&world, &dana.cookie).await;
    assert_eq!(held.len(), 1);
    assert_eq!(held[0]["permissions"].as_array().unwrap().len(), 1);
    let gone = get(&world, &format!("{ACCOUNTS}/{handle}/unlink"), &dana.cookie).await;
    assert_problem(&gone, StatusCode::NOT_FOUND, "not-found");

    // The product's sign-in opens that account and shows nothing else.
    world.idp.set_subject(MEMBER);
    let (outcome, member) = login_from(&world, APP, [203, 0, 113, 9]).await;
    assert_eq!(outcome, "/me?signin=ok");
    let member = member.unwrap();
    let held = accounts(&world, &member).await;
    assert_eq!(
        held,
        [json!({
            "application": APP, "membership_handle": handle, "state": "active",
            "current_session": true, "linked": false, "permissions": [],
            "permissions_elsewhere": [],
        })]
    );
    assert_eq!(
        enrol(&world, "member-to-claim", "enrol-unlinked").await,
        json!({"membership_handle": handle, "state": "unclaimed", "created": false})
    );
}

#[tokio::test]
async fn a_products_session_never_learns_of_other_accounts() {
    let world = ratahq_world().await;
    let handle = product_account(&world).await;
    let (_, bob) = world.invitations[0].clone();
    world.idp.set_subject("idp-sub-bob");
    let bob = signed_in(&world, APP, &bob).await;
    assert_eq!(accounts(&world, &bob).await.len(), 1);
    let answers = async |world: &World| {
        let mut answers = Vec::new();
        for path in [
            format!("{ACCOUNTS}/{handle}/unlink"),
            format!("/api/v1/subject/record?account={handle}"),
            format!("/api/v1/subject/grants?account={handle}"),
        ] {
            let (status, _, mut body) = get(world, &path, &bob).await;
            assert_ne!(status, StatusCode::OK, "{body}");
            body.as_object_mut().unwrap().remove("request_id");
            answers.push((status, body));
        }
        for action in ["leave", "close-departure"] {
            let path = format!("{ACCOUNTS}/{handle}/{action}");
            let (status, _, mut body) = post_action(world, &path, &bob, action, None).await;
            assert_ne!(status, StatusCode::OK, "{body}");
            body.as_object_mut().unwrap().remove("request_id");
            answers.push((status, body));
        }
        answers
    };
    let before = answers(&world).await;
    let mut dana = link(&world, handle.clone()).await;
    assert_eq!(answers(&world).await, before);
    unlinked(&world, &mut dana, "unlink").await;
    assert_eq!(answers(&world).await, before);
}

#[tokio::test]
async fn leaving_ratahq_names_every_linked_account() {
    for choice in ["unlink", "leave"] {
        let world = ratahq_world().await;
        let mut dana = linked(&world).await;
        let handle = dana.handle.clone();
        dana.cookie = confirmed(&world, &dana.cookie, "leave", &mut dana.phone).await;
        let seen = unlink_preview(&world, &dana.cookie, &handle).await;
        let decision = json!({
            "membership_handle": handle, "decision": choice, "consequence": seen["consequence"],
        });
        let mut other = decision.clone();
        other["membership_handle"] = json!("0".repeat(32));
        for (key, body, names) in [
            ("leave-silent", None, handle.as_str()),
            ("leave-empty", Some(json!({"linked_accounts": []})), APP),
            (
                "leave-unknown",
                Some(json!({"linked_accounts": [decision, other]})),
                "00000000",
            ),
        ] {
            let refused = post_action(&world, LEAVE, &dana.cookie, key, body).await;
            assert_problem(&refused, StatusCode::CONFLICT, UNDECIDED);
            assert!(
                refused.2["detail"].as_str().unwrap().contains(names),
                "{}",
                refused.2
            );
        }
        if choice == "unlink" {
            let mut stale = decision.clone();
            stale["consequence"] = json!("another");
            let body = Some(json!({"linked_accounts": [stale]}));
            let refused = post_action(&world, LEAVE, &dana.cookie, "leave-stale", body).await;
            assert_problem(&refused, StatusCode::CONFLICT, UNDECIDED);
            assert!(refused.2["detail"].as_str().unwrap().contains(APP));
        }
        assert_eq!(accounts(&world, &dana.cookie).await.len(), 2);

        let body = Some(json!({"linked_accounts": [decision]}));
        let left = post_action(&world, LEAVE, &dana.cookie, "leave-decided", body).await;
        dana.cookie = next(&left);
        // The passkeys are gone with the leave, so the sign-in confirms its end.
        dana.cookie = step_up(&world, &dana.cookie, "leave").await;
        let (status, _, closed) =
            post_action(&world, CLOSE, &dana.cookie, "leave-finished", None).await;
        assert_eq!(status, StatusCode::OK, "{closed}");
        assert_eq!(
            session(&world, &dana.cookie).await.0,
            StatusCode::UNAUTHORIZED
        );

        // Nobody has an account left that they cannot open.
        world.idp.set_subject(MEMBER);
        let (_, member) = login_from(&world, APP, [203, 0, 113, 9]).await;
        assert_eq!(member.is_some(), choice == "unlink");
        let read = request(
            "GET",
            &format!("/api/v1/memberships/{handle}"),
            Body::empty(),
            Some(&world.consumer),
        );
        let (_, _, read) = send(&world.app, read).await;
        let still_open = read["result"]["lifecycle"] == "active";
        assert_eq!(still_open, choice == "unlink", "{read}");
    }
}

#[tokio::test]
async fn a_linked_account_is_left_from_ratahq() {
    let world = ratahq_world().await;
    let mut dana = linked(&world).await;
    let handle = dana.handle.clone();
    let of = |action: &str| format!("{ACCOUNTS}/{handle}/{action}");
    dana.cookie = confirmed(&world, &dana.cookie, "leave", &mut dana.phone).await;
    let refused = post_action(&world, &of("leave"), &dana.cookie, "leave-unnamed", None).await;
    assert_problem(&refused, STEP_UP.0, STEP_UP.1);
    dana.cookie = confirmed_for(&world, &dana.cookie, "leave", &handle, &mut dana.phone).await;
    // Nor does the confirmation for that account leave RataHQ.
    let refused = post_action(&world, LEAVE, &dana.cookie, "leave-ratahq", None).await;
    assert_problem(&refused, STEP_UP.0, STEP_UP.1);
    let left = post_action(&world, &of("leave"), &dana.cookie, "leave-linked", None).await;
    dana.cookie = next(&left);
    assert_eq!(left.2["result"]["membership_handle"], handle);
    let held = accounts(&world, &dana.cookie).await;
    let theirs = held
        .iter()
        .find(|a| a["membership_handle"] == handle.as_str())
        .unwrap();
    assert_eq!(theirs["state"], "leaving");

    dana.cookie = confirmed_for(&world, &dana.cookie, "leave", &handle, &mut dana.phone).await;
    let closed = post_action(&world, &of("close-departure"), &dana.cookie, "finish", None).await;
    dana.cookie = next(&closed);
    assert_eq!(closed.2["result"]["state"], "terminated");
    assert_eq!(accounts(&world, &dana.cookie).await.len(), 1);
    assert_eq!(session(&world, &dana.cookie).await.1["class"], "ordinary");
    // A repeated request gets its first receipt, also now that the account is closed.
    for (action, key, first) in [
        ("leave", "leave-linked", left),
        ("close-departure", "finish", closed),
    ] {
        let (status, _, again) = post_action(&world, &of(action), &dana.cookie, key, None).await;
        assert_eq!(
            (status, &again["result"]),
            (StatusCode::OK, &first.2["result"])
        );
    }
    let another = post_action(&world, &of("leave"), &dana.cookie, "leave-more", None).await;
    assert_problem(&another, StatusCode::NOT_FOUND, "not-found");
}

/// Nothing is permitted in advance: what the person allowed the product on their other accounts
/// ends when they leave it, as with an unlink. The list says so before.
#[tokio::test]
async fn permissions_for_the_product_end_when_its_linked_account_is_left() {
    for with_ratahq in [false, true] {
        let world = ratahq_world().await;
        let mut dana = linked(&world).await;
        let handle = dana.handle.clone();
        for (revision, (grant, recipient)) in [
            ("grant-for-the-product-01", APP),
            ("grant-for-somebody-else-1", "example://room/one"),
        ]
        .into_iter()
        .enumerate()
        {
            dana.cookie = confirmed(&world, &dana.cookie, "create-grant", &mut dana.phone).await;
            let terms = Some(permission(&world, grant, recipient, revision as u64));
            dana.cookie = next(&post_action(&world, GRANTS, &dana.cookie, grant, terms).await);
        }
        let held = accounts(&world, &dana.cookie).await;
        let (own, theirs) = if held[0]["linked"] == true {
            (&held[1], &held[0])
        } else {
            (&held[0], &held[1])
        };
        assert_eq!(own["permissions"].as_array().unwrap().len(), 2);
        assert_eq!(own["permissions_elsewhere"], json!([]));
        let named = theirs["permissions_elsewhere"].as_array().unwrap();
        assert_eq!(named.len(), 1, "{theirs}");
        assert_eq!(named[0]["application"], MANAGEMENT_APPLICATION);
        assert_eq!(
            named[0]["permission"]["grant_id"],
            "grant-for-the-product-01"
        );

        if with_ratahq {
            // The other account that is left at the same time does not matter here: what counts is
            // that the permission is over at once and not only with the end of the leave.
            dana.cookie = confirmed(&world, &dana.cookie, "leave", &mut dana.phone).await;
            let decided = json!({"linked_accounts": [
                {"membership_handle": handle, "decision": "leave"}
            ]});
            let left = post_action(&world, LEAVE, &dana.cookie, "leave-all", Some(decided)).await;
            dana.cookie = next(&left);
        } else {
            dana.cookie =
                confirmed_for(&world, &dana.cookie, "leave", &handle, &mut dana.phone).await;
            let path = format!("{ACCOUNTS}/{handle}/leave");
            dana.cookie = next(&post_action(&world, &path, &dana.cookie, "leave-one", None).await);
            let held = accounts(&world, &dana.cookie).await;
            let own = held.iter().find(|a| a["current_session"] == true).unwrap();
            assert_eq!(own["permissions"].as_array().unwrap().len(), 1);
        }
        let own = accounts(&world, &dana.cookie).await;
        let shown = serde_json::to_string(&own).unwrap();
        assert!(!shown.contains("grant-for-the-product-01"), "{shown}");
    }
}

/// The same holds after a restore from a copy of before the leave: the list repeats the leave and
/// ends the permission for the product with it, and no other one.
#[tokio::test]
async fn a_repeated_leave_of_a_linked_account_ends_the_permissions_for_its_product() {
    for steps in [&["leave"][..], &["leave", "close-departure"][..]] {
        let mut random = [0_u8; 8];
        getrandom::fill(&mut random).unwrap();
        let directory =
            std::env::temp_dir().join(format!("ratahq-left-{}", u64::from_le_bytes(random)));
        std::fs::create_dir(&directory).unwrap();
        let list = directory.join("removals.jsonl");
        let world = ratahq_world().await;
        {
            let mut service = world.service.lock().await;
            service.create_removals(&list).unwrap();
            service.settle_removals(&list).await.unwrap();
        }
        let mut dana = linked(&world).await;
        let handle = dana.handle.clone();
        for (revision, (grant, recipient)) in [
            ("grant-for-the-product-01", APP),
            ("grant-for-somebody-else-1", "example://room/one"),
        ]
        .into_iter()
        .enumerate()
        {
            dana.cookie = confirmed(&world, &dana.cookie, "create-grant", &mut dana.phone).await;
            let terms = Some(permission(&world, grant, recipient, revision as u64));
            dana.cookie = next(&post_action(&world, GRANTS, &dana.cookie, grant, terms).await);
        }
        let older = world.store.detached_copy_for_test();
        for step in steps {
            dana.cookie =
                confirmed_for(&world, &dana.cookie, "leave", &handle, &mut dana.phone).await;
            let path = format!("{ACCOUNTS}/{handle}/{step}");
            dana.cookie = next(&post_action(&world, &path, &dana.cookie, step, None).await);
        }
        let (world, settled) = served_from(world, older, Some(&list)).await;
        assert_eq!(settled.departures_applied, 1);
        world.idp.set_subject("idp-sub-dana");
        let (outcome, cookie) = login_from(&world, MANAGEMENT_APPLICATION, [203, 0, 113, 78]).await;
        assert_eq!(outcome, "/me?signin=ok");
        let shown = serde_json::to_string(&accounts(&world, &cookie.unwrap()).await).unwrap();
        assert!(!shown.contains("grant-for-the-product-01"), "{shown}");
        assert!(shown.contains("grant-for-somebody-else-1"), "{shown}");
        std::fs::remove_dir_all(&directory).unwrap();
    }
}

/// A permission covers the records of a period. A product can read those also after the period, so
/// the person keeps seeing the permission until they withdraw it.
#[tokio::test]
async fn a_permission_is_listed_as_long_as_the_product_can_read_with_it() {
    let world = ratahq_world().await;
    let mut dana = linked(&world).await;
    let handle = dana.handle.clone();
    let start = world.clock.load(Ordering::SeqCst);
    let grant = "grant-for-a-short-period-1";
    dana.cookie = confirmed_for(
        &world,
        &dana.cookie,
        "create-grant",
        &handle,
        &mut dana.phone,
    )
    .await;
    let mut terms = about(&handle, permission(&world, grant, "example://room/one", 0));
    terms["period"]["ends_at_unix_seconds"] = json!(start + 10);
    dana.cookie = next(&post_action(&world, GRANTS, &dana.cookie, "short", Some(terms)).await);
    world.clock.fetch_add(60, Ordering::SeqCst);
    let read = format!(
        "/api/v1/passport/subjects/{handle}/projection\
         ?owner_presentation_grant_id={grant}&purpose=living_record\
         &recipient=example%3A%2F%2Froom%2Fone\
         &period_starts_at_unix_seconds={start}&period_ends_at_unix_seconds={start}"
    );
    let read = request("GET", &read, Body::empty(), Some(&world.consumer));
    let (status, _, body) = send(&world.app, read).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let held = accounts(&world, &dana.cookie).await;
    let theirs = held.iter().find(|a| a["linked"] == true).unwrap();
    assert_eq!(theirs["permissions"][0]["grant_id"], grant);
    assert_eq!(
        unlink_preview(&world, &dana.cookie, &handle).await["permissions_end"][0]["permission"]["grant_id"],
        grant
    );
}

/// A page that is loaded again has to know which account a confirmation is for.
#[tokio::test]
async fn the_session_names_the_account_a_confirmation_is_for() {
    let world = ratahq_world().await;
    let handle = product_account(&world).await;
    let token = claim_token(&world, &handle, "claim-link").await;
    let (cookie, phone) = ready_to_link(&world, &token).await;
    // One for an account that the person has not linked yet does not name it.
    let (_, seen) = session(&world, &cookie).await;
    assert_eq!(seen["step_up_action"], "link-account");
    assert_eq!(seen.get("step_up_account"), None);
    let cookie = next(&accept(&world, &cookie, "claim-by-person", &token).await);
    let mut dana = Linked {
        handle: handle.clone(),
        cookie,
        phone,
    };
    dana.cookie = confirmed_for(&world, &dana.cookie, "leave", &handle, &mut dana.phone).await;
    let (_, seen) = session(&world, &dana.cookie).await;
    assert_eq!(seen["step_up_action"], "leave");
    assert_eq!(seen["step_up_account"], handle);
    dana.cookie = confirmed(&world, &dana.cookie, "leave", &mut dana.phone).await;
    let (_, seen) = session(&world, &dana.cookie).await;
    assert_eq!(seen["step_up_action"], "leave");
    assert_eq!(seen.get("step_up_account"), None);
}

/// What a client sends that names a JSON body and then has none.
struct EmptyOfUnknownLength;

impl http_body::Body for EmptyOfUnknownLength {
    type Data = axum::body::Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        std::task::Poll::Ready(None)
    }
}

#[tokio::test]
async fn a_leave_takes_an_empty_body_and_no_malformed_handle() {
    let world = ratahq_world().await;
    let mut dana = linked(&world).await;
    dana.cookie = confirmed(&world, &dana.cookie, "leave", &mut dana.phone).await;
    for malformed in ["z".repeat(30_000), "A".repeat(32), String::new()] {
        let body = json!({"linked_accounts": [
            {"membership_handle": malformed, "decision": "leave"}
        ]});
        let refused = post_action(&world, LEAVE, &dana.cookie, "leave-odd", Some(body)).await;
        assert_problem(&refused, StatusCode::BAD_REQUEST, "malformed-request");
        assert!(refused.2["detail"].as_str().unwrap().len() < 200);
    }
    let (_, bob) = world.invitations[0].clone();
    world.idp.set_subject("idp-sub-bob");
    let bob = signed_in(&world, APP, &bob).await;
    let bob = step_up(&world, &bob, "leave").await;
    let leave = Request::builder()
        .method("POST")
        .uri(LEAVE)
        .header(header::COOKIE, format!("{SESSION}={bob}"))
        .header("x-csrf-token", csrf_of(&world, &bob).await)
        .header("idempotency-key", format!("{:_<28}", "leave-empty"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::new(EmptyOfUnknownLength))
        .unwrap();
    let (status, _, left) = send(&world.app, leave).await;
    assert_eq!(status, StatusCode::OK, "{left}");
}

/// Two RataHQ sessions of one person act on the same account at once: one command counts, the other
/// is refused, and a restart shows the same.
#[tokio::test]
async fn two_sessions_at_once_unlink_or_leave_an_account_once() {
    for other in ["unlink", "leave"] {
        let world = ratahq_world().await;
        let mut dana = linked(&world).await;
        let handle = dana.handle.clone();
        world.idp.set_subject("idp-sub-dana");
        let (_, second) = login_from(&world, MANAGEMENT_APPLICATION, [203, 0, 113, 21]).await;
        let second = second.unwrap();
        let action = if other == "unlink" {
            "unlink-account"
        } else {
            "leave"
        };
        let second = confirmed_for(&world, &second, action, &handle, &mut dana.phone).await;
        let first = confirmed_for(
            &world,
            &dana.cookie,
            "unlink-account",
            &handle,
            &mut dana.phone,
        )
        .await;
        let seen = unlink_preview(&world, &first, &handle).await;
        let path = format!("{ACCOUNTS}/{handle}/{other}");
        let body = (other == "unlink").then(|| json!({"consequence": seen["consequence"]}));
        let (one, two) = tokio::join!(
            unlink(&world, &first, &handle, "at-once-first", &seen),
            post_action(&world, &path, &second, "at-once-second", body),
        );
        let done = [one.0, two.0].map(|status| status == StatusCode::OK);
        assert_eq!(
            done.iter().filter(|done| **done).count(),
            1,
            "{one:?} {two:?}"
        );
        let (unlinked, still) = if done[0] {
            (true, next(&one))
        } else {
            (other == "unlink", next(&two))
        };
        let expected = if unlinked { 1 } else { 2 };
        assert_eq!(accounts(&world, &still).await.len(), expected);

        let store = world.store.clone();
        let (world, _) = served_from(world, store, None).await;
        world.idp.set_subject(MEMBER);
        let (_, member) = login_from(&world, APP, [203, 0, 113, 22]).await;
        assert_eq!(member.is_some(), unlinked);
        world.idp.set_subject("idp-sub-dana");
        let (_, dana) = login_from(&world, MANAGEMENT_APPLICATION, [203, 0, 113, 23]).await;
        assert_eq!(accounts(&world, &dana.unwrap()).await.len(), expected);
    }
}

/// The last thing the person did with the account holds on every copy of the database.
#[tokio::test]
async fn an_older_copy_does_not_link_an_unlinked_account_again() {
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    let directory =
        std::env::temp_dir().join(format!("ratahq-unlink-{}", u64::from_le_bytes(random)));
    std::fs::create_dir(&directory).unwrap();
    let list = directory.join("removals.jsonl");
    let world = ratahq_world().await;
    {
        let mut service = world.service.lock().await;
        service.create_removals(&list).unwrap();
        service.settle_removals(&list).await.unwrap();
    }
    let handle = product_account(&world).await;
    let before = world.store.detached_copy_for_test();
    let mut dana = link(&world, handle).await;
    let during = world.store.detached_copy_for_test();
    unlinked(&world, &mut dana, "unlink").await;
    let text = std::fs::read_to_string(&list).unwrap();
    assert_eq!(
        text.lines().count(),
        3,
        "the header, the link and the unlink"
    );
    assert!(
        !text.contains("dana") && !text.contains(&dana.handle),
        "{text}"
    );

    let after = world.store.clone();
    let mut world = world;
    let mut peer = 10;
    for (copy, applied) in [(before, 1), (during, 1), (after, 0)] {
        for applied in [applied, 0] {
            let settled;
            (world, settled) = served_from(world, copy.clone(), Some(&list)).await;
            assert_eq!(
                (
                    settled.links_applied,
                    settled.unlinks_applied,
                    settled.appended
                ),
                (0, applied, 0)
            );
            world.idp.set_subject(MEMBER);
            peer += 1;
            let (outcome, member) = login_from(&world, APP, [203, 0, 113, peer]).await;
            assert_eq!(outcome, "/me?signin=ok");
            assert_eq!(accounts(&world, &member.unwrap()).await[0]["linked"], false);
        }
    }
    std::fs::remove_dir_all(&directory).unwrap();
}

/// A copy from before the link: only the person who linked the account links it again.
#[tokio::test]
async fn after_a_restore_only_the_same_person_links_the_account_again() {
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    let directory =
        std::env::temp_dir().join(format!("ratahq-relink-{}", u64::from_le_bytes(random)));
    std::fs::create_dir(&directory).unwrap();
    let list = directory.join("removals.jsonl");
    let world = ratahq_world().await;
    {
        let mut service = world.service.lock().await;
        service.create_removals(&list).unwrap();
        service.settle_removals(&list).await.unwrap();
    }
    let handle = product_account(&world).await;
    let first = claim_token(&world, &handle, "claim-link").await;
    let (cookie, mut phone) = ready_to_link(&world, &first).await;
    let older = world.store.detached_copy_for_test();
    next(&accept(&world, &cookie, "claim-by-person", &first).await);

    let (world, settled) = served_from(world, older, Some(&list)).await;
    assert_eq!(settled.links_applied, 1);
    // The confirmation in the copy named this account, and its person links it again.
    let token = claim_token(&world, &handle, "claim-link-again").await;
    let cookie = confirmed_link_again(&world, &token, &mut phone).await;
    let cookie = next(&accept(&world, &cookie, "claim-again", &token).await);
    assert_eq!(accounts(&world, &cookie).await.len(), 2);
    std::fs::remove_dir_all(&directory).unwrap();
}

async fn confirmed_link_again(world: &World, token: &Value, phone: &mut SoftwarePasskey) -> String {
    world.idp.set_subject("idp-sub-dana");
    let (outcome, cookie) = login_from(world, MANAGEMENT_APPLICATION, [203, 0, 113, 77]).await;
    assert_eq!(outcome, "/me?signin=ok");
    super::passkeys::confirmed_link(world, &cookie.unwrap(), token, phone).await
}
