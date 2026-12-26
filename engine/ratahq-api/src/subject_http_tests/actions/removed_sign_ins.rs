//! A sign-in that a person removed, after a restore from a backup from before that.

use super::{
    recovery::{ADJUDICATOR_A, adjudicator_token, install_adjudicators},
    *,
};

const FIRST: &str = "idp-sub-bob";
const SECOND: &str = "idp-sub-bob-second";

/// Bob's account with the sign-in [`FIRST`], a list of removals, and his session.
async fn bob() -> (World, std::path::PathBuf, String) {
    let world = world().await;
    install_adjudicators(&world).await;
    let (_, invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &invitation).await;
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    let directory =
        std::env::temp_dir().join(format!("ratahq-sign-ins-{}", u64::from_le_bytes(random)));
    std::fs::create_dir(&directory).unwrap();
    let list = directory.join("removals.jsonl");
    {
        let mut service = world.service.lock().await;
        service.create_removals(&list).unwrap();
        service.settle_removals(&list).await.unwrap();
    }
    (world, list, cookie)
}

async fn add(world: &World, cookie: &str, sign_in: &str) -> String {
    let cookie = step_up(world, cookie, "link").await;
    link_with(world, &cookie, sign_in).await.1.unwrap()
}

/// The session of `by` removes the one other sign-in.
async fn remove_other(world: &World, by: &str, key: &str) {
    let (status, body) = try_to_remove_other(world, by, key).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

async fn try_to_remove_other(world: &World, by: &str, key: &str) -> (StatusCode, Value) {
    world.idp.set_subject(by);
    let cookie = login_from(world, APP, [198, 51, 100, 1]).await.1.unwrap();
    let cookie = step_up(world, &cookie, "unlink").await;
    let (_, listed) = bindings(world, &cookie).await;
    let entries = listed["bindings"].as_array().unwrap();
    let mut others = entries
        .iter()
        .filter(|entry| entry["current_session"] == false);
    let other = others.next().unwrap();
    assert!(others.next().is_none());
    let removal = json!({
        "binding_ref": other["binding_ref"],
        "acknowledged_consequence": other["unlink_consequence"],
    });
    let path = "/api/v1/subject/bindings/unlink";
    let (status, _, body) = post_action(world, path, &cookie, key, Some(removal)).await;
    (status, body)
}

/// Of each of the two that signs in: whether each sign-in it sees is the session's own, and
/// whether it is one that was removed.
async fn who_signs_in(world: &World) -> Vec<(&'static str, Vec<(bool, bool)>)> {
    let mut found = Vec::new();
    for sign_in in [FIRST, SECOND] {
        world.idp.set_subject(sign_in);
        if let Some(cookie) = login_from(world, APP, [198, 51, 100, 2]).await.1 {
            let (_, listed) = bindings(world, &cookie).await;
            let mut entries: Vec<_> = listed["bindings"]
                .as_array()
                .unwrap()
                .iter()
                .map(|entry| {
                    let is = |field: &str| entry[field].as_bool().unwrap();
                    (is("current_session"), is("removed_before_restore"))
                })
                .collect();
            entries.sort();
            found.push((sign_in, entries));
        }
    }
    found
}

/// What the adjudicators see of Bob.
async fn seen_by_adjudicators(world: &World) -> Value {
    let token = adjudicator_token(world, ADJUDICATOR_A).await;
    let path = "/api/v1/management/identity/persons/subject-bob";
    let (_, _, view) = send(
        &world.app,
        request("GET", path, Body::empty(), Some(&token)),
    )
    .await;
    view["removed_sign_ins_open"].clone()
}

fn entries(list: &std::path::Path) -> Vec<String> {
    let text = std::fs::read_to_string(list).unwrap();
    assert!(!text.contains(FIRST));
    text.lines()
        .skip(1)
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .map(|line| line["removal"]["kind"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn a_restore_closes_a_removed_sign_in_again() {
    let (world, list, cookie) = bob().await;
    add(&world, &cookie, SECOND).await;
    let older = world.store.detached_copy_for_test();
    let both = [
        (FIRST, vec![(false, false), (true, false)]),
        (SECOND, vec![(false, false), (true, false)]),
    ];
    assert_eq!(who_signs_in(&world).await, both);

    remove_other(&world, FIRST, "remove-second").await;
    let one = [(FIRST, vec![(true, false)])];
    assert_eq!(who_signs_in(&world).await, one);
    assert_eq!(entries(&list), ["sign-in-removed"]);

    let (world, settled) = served_from(world, older.detached_copy_for_test(), Some(&list)).await;
    assert_eq!(
        (settled.sign_ins_closed, settled.sign_ins_left_open),
        (1, 0)
    );
    assert_eq!(who_signs_in(&world).await, one);

    // He adds it once more: the list says so, and the backup keeps it from now on.
    world.idp.set_subject(FIRST);
    let cookie = login_from(&world, APP, [198, 51, 100, 3]).await.1.unwrap();
    add(&world, &cookie, SECOND).await;
    assert_eq!(entries(&list), ["sign-in-removed", "sign-in-back"]);
    let (world, settled) = served_from(world, older.detached_copy_for_test(), Some(&list)).await;
    assert_eq!(
        (settled.sign_ins_closed, settled.sign_ins_left_open),
        (0, 0)
    );
    assert_eq!(who_signs_in(&world).await, both);

    // And removes it again.
    remove_other(&world, FIRST, "remove-second-again").await;
    let (world, settled) = served_from(world, older, Some(&list)).await;
    assert_eq!(
        (settled.sign_ins_closed, settled.sign_ins_left_open),
        (1, 0)
    );
    assert_eq!(who_signs_in(&world).await, one);
    std::fs::remove_dir_all(list.parent().unwrap()).unwrap();
}

#[tokio::test]
async fn the_only_sign_in_of_an_older_backup_stays_open_and_everybody_is_told() {
    let (world, list, cookie) = bob().await;
    let older = world.store.detached_copy_for_test();
    add(&world, &cookie, SECOND).await;
    remove_other(&world, SECOND, "remove-first").await;
    assert_eq!(who_signs_in(&world).await, [(SECOND, vec![(true, false)])]);
    assert_eq!(seen_by_adjudicators(&world).await, 0);

    // The backup has nothing but the first one.
    let (world, settled) = served_from(world, older, Some(&list)).await;
    assert_eq!(
        (settled.sign_ins_closed, settled.sign_ins_left_open),
        (0, 1)
    );
    assert_eq!(who_signs_in(&world).await, [(FIRST, vec![(true, true)])]);
    assert_eq!(seen_by_adjudicators(&world).await, 1);
    // A start that changes nothing writes nothing and says the same.
    let store = world.store.detached_copy_for_test();
    let revision = world.service.lock().await.revision();
    let (world, settled) = served_from(world, store, Some(&list)).await;
    assert_eq!(
        (settled.sign_ins_closed, settled.sign_ins_left_open),
        (0, 1)
    );
    assert_eq!(settled.appended, 0);
    assert_eq!(world.service.lock().await.revision(), revision);

    // Once he has the other one again, he can remove it, or the next start closes it.
    world.idp.set_subject(FIRST);
    let cookie = login_from(&world, APP, [198, 51, 100, 4]).await.1.unwrap();
    add(&world, &cookie, SECOND).await;
    let waiting = world.store.detached_copy_for_test();
    remove_other(&world, SECOND, "remove-first-again").await;
    let one = [(SECOND, vec![(true, false)])];
    assert_eq!(who_signs_in(&world).await, one);
    assert_eq!(seen_by_adjudicators(&world).await, 0);
    let (world, settled) = served_from(world, waiting, Some(&list)).await;
    assert_eq!(
        (settled.sign_ins_closed, settled.sign_ins_left_open),
        (1, 0)
    );
    assert_eq!(who_signs_in(&world).await, one);
    std::fs::remove_dir_all(list.parent().unwrap()).unwrap();
}

/// A removal that the list could not take in stops the process, and the next start lists it.
#[tokio::test]
async fn a_removed_sign_in_that_is_not_listed_stops_the_service() {
    let (world, list, cookie) = bob().await;
    add(&world, &cookie, SECOND).await;
    let older = world.store.detached_copy_for_test();
    let whole = std::fs::read(&list).unwrap();
    std::fs::write(&list, b"").unwrap();
    let (status, _) = try_to_remove_other(&world, FIRST, "remove-unlisted").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let health = world.service.lock().await.health();
    assert_eq!(health.status(), ratahq_service::PersistenceStatus::Poisoned);

    std::fs::write(&list, whole).unwrap();
    let store = world.store.clone();
    let (world, settled) = served_from(world, store, Some(&list)).await;
    assert_eq!((settled.listed, settled.appended), (1, 1));
    let (world, settled) = served_from(world, older, Some(&list)).await;
    assert_eq!(settled.sign_ins_closed, 1);
    assert_eq!(who_signs_in(&world).await, [(FIRST, vec![(true, false)])]);
    std::fs::remove_dir_all(list.parent().unwrap()).unwrap();
}
