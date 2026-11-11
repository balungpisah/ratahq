//! Row, change-capture, bound and fast-path tests of the client authority (R8 phase 2c). The
//! command wrapper's oracle (`client_auth_rows`) additionally checks every command of the
//! whole crate suite.

#![allow(clippy::unwrap_used)]

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::Signer;
use ratahq_state::RowChange;
use sha2::{Digest, Sha256};

use super::rows::RowSet;
use super::*;
use crate::test_fixtures::{
    CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED, MANAGEMENT_CLIENT, MANAGEMENT_KEY,
    MANAGEMENT_SEED, NOW, signing_key,
};

async fn rich_authority() -> ClientAuthAuthority {
    super::rows_fixture::rich_service()
        .await
        .service()
        .core
        .client_authority()
        .clone()
}

/// The whole client-authority state in its canonical sorted-key JSON, for byte equality.
fn sealed_bytes(authority: &ClientAuthAuthority) -> Vec<u8> {
    serde_json::to_vec(&authority.snapshot()).unwrap()
}

/// A signed assertion issued at `iat`, valid for 120 seconds.
fn assertion_at(client: &str, kid: &str, seed: u8, jti: &str, iat: u64) -> String {
    let header = format!(r#"{{"alg":"EdDSA","kid":"{kid}","typ":"JWT"}}"#);
    let claims = format!(
        r#"{{"iss":"{client}","sub":"{client}","aud":"https://api.ratahq.test/v1/token","iat":{iat},"exp":{},"jti":"{jti}"}}"#,
        iat + 120
    );
    let input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header),
        URL_SAFE_NO_PAD.encode(claims)
    );
    let signature = signing_key(seed).sign(input.as_bytes());
    format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
}

fn entropy(index: u64) -> TokenEntropy {
    let mut bytes = [0xC3_u8; 32];
    bytes[..8].copy_from_slice(&index.to_le_bytes());
    TokenEntropy::from_csprng(bytes).unwrap()
}

/// One token exchange as the service stages it: authentication, then issuance.
fn exchange(
    authority: &mut ClientAuthAuthority,
    (client, kid, seed): (&str, &str, u8),
    jti: &str,
    index: u64,
    now: u64,
) -> Result<TokenOutcome, ClientAuthError> {
    let jwt = assertion_at(client, kid, seed, jti, now);
    let authenticated = authority.authenticate_registered(
        ClientAssertionRequest {
            client_id: client,
            client_assertion_type: CLIENT_ASSERTION_TYPE,
            client_assertion: &jwt,
        },
        now,
    )?;
    authority.issue_registered_token(&authenticated, entropy(index), now)
}

fn apply_changes(model: &mut RowSet, live: &mut ClientAuthAuthority, base: &ClientAuthAuthority) {
    let (rows, tokens) = model;
    live.take_changes(
        base,
        |row| {
            let key = (row.collection, row.key.clone());
            if row.value.is_some() {
                rows.insert(key, row);
            } else {
                assert!(rows.remove(&key).is_some(), "deleted an absent row {key:?}");
            }
        },
        |token| {
            if token.value.is_some() {
                assert!(
                    tokens.insert(token.verifier.clone(), token).is_none(),
                    "a token row is never replaced"
                );
            } else {
                assert!(
                    tokens.remove(&token.verifier).is_some(),
                    "deleted an absent token"
                );
            }
        },
    )
    .unwrap();
}

#[tokio::test]
async fn rows_then_loader_equals_restore() {
    let authority = rich_authority().await;
    let (rows, tokens) = authority.row_set();
    let collections: BTreeSet<&str> = rows.keys().map(|(collection, _)| *collection).collect();
    // Every client-authority collection the fixture exercises, and its tokens. Proposals are
    // checked by the oracle on every proposal command of `proposal_tests`.
    for collection in [
        META_ROWS,
        REGISTRATION_ROWS,
        GRANT_ROWS,
        APPLICATION_AUTHORITY_ROWS,
        ONBOARDING_PACKAGE_ROWS,
        CONSUMED_ONBOARDING_PACKAGE_ROWS,
        REGISTRATION_APPROVED_ROWS,
        ADJUDICATION_CLIENT_ROWS,
        RETIRED_ADJUDICATOR_KEY_ROWS,
        REGISTRATION_REQUEST_ROWS,
        ASSERTION_REPLAY_ROWS,
    ] {
        assert!(collections.contains(collection), "no {collection} row");
    }
    assert_eq!(tokens.len(), 6);
    assert!(rows.values().all(|row| (row.collection == REGISTRATION_ROWS
        || row.collection == GRANT_ROWS)
        == row.tenant.is_some()));

    // Rows in reverse order load the same authority.
    let mut loader = ClientAuthLoader::new(authority.head_scalars());
    for row in rows.values().rev() {
        loader.accept(row).unwrap();
    }
    for token in tokens.values().rev() {
        loader.accept_token(token).unwrap();
    }
    let loaded = loader.finish().unwrap();
    let restored = ClientAuthAuthority::restore(authority.snapshot()).unwrap();
    assert!(loaded == restored);
    assert_eq!(loaded.indexes, restored.indexes);
    assert_eq!(sealed_bytes(&loaded), sealed_bytes(&authority));
    // A loaded authority is a base: it holds no touched keys, so it reports no changes.
    let mut probe = loaded.clone();
    let (mut rows_changed, mut tokens_changed) = (0, 0);
    probe
        .take_changes(&loaded, |_| rows_changed += 1, |_| tokens_changed += 1)
        .unwrap();
    assert_eq!((rows_changed, tokens_changed), (0, 0));
    // The head scalars are not rows: dropping them changes the loaded clock and chain only.
    assert!(!rows.keys().any(|(_, key)| key.contains("clock")));
    assert_eq!(loaded.head_scalars(), authority.head_scalars());
}

#[tokio::test]
async fn the_loader_refuses_rows_no_live_state_could_produce() {
    let authority = rich_authority().await;
    let (rows, tokens) = authority.row_set();
    let load = |rows: Vec<RowChange>, tokens: Vec<TokenRowChange>| {
        let mut loader = ClientAuthLoader::new(authority.head_scalars());
        for row in &rows {
            loader.accept(row)?;
        }
        for token in &tokens {
            loader.accept_token(token)?;
        }
        loader.finish().map(|_| ())
    };
    let all_rows = || rows.values().cloned().collect::<Vec<_>>();
    let all_tokens = || tokens.values().cloned().collect::<Vec<_>>();
    assert_eq!(load(all_rows(), all_tokens()), Ok(()));
    let refused = |detail: &str, outcome: Result<(), AuthorityRowRefused>| {
        let refusal = outcome.unwrap_err();
        assert!(refusal.detail.contains(detail), "{detail}: {refusal}");
    };

    let mut unknown = all_rows();
    unknown.push(RowChange {
        collection: "client/unknown",
        ..unknown[0].clone()
    });
    refused("does not belong", load(unknown, all_tokens()));

    let mut twice = all_rows();
    twice.push(twice[1].clone());
    refused("presented twice", load(twice, all_tokens()));

    let mut tokens_twice = all_tokens();
    tokens_twice.push(tokens_twice[0].clone());
    refused("presented twice", load(all_rows(), tokens_twice));

    let mut undecodable = all_rows();
    undecodable[1].value = Some(b"{\"client_id\":".to_vec());
    refused("does not decode", load(undecodable, all_tokens()));

    let mut deletion = all_rows();
    deletion[1].value = None;
    refused("is a deletion", load(deletion, all_tokens()));

    let registration = |rows: &mut Vec<RowChange>| {
        rows.iter_mut()
            .find(|row| row.collection == REGISTRATION_ROWS)
            .unwrap()
            .clone()
    };
    let mut renamed = all_rows();
    let mut moved = registration(&mut renamed);
    renamed.retain(|row| row != &moved);
    moved.key = "client-elsewhere".to_owned();
    renamed.push(moved);
    refused("holds content naming", load(renamed, all_tokens()));

    let mut retenanted = all_rows();
    for row in &mut retenanted {
        if row.collection == GRANT_ROWS {
            row.tenant = Some("tenant-other".to_owned());
            break;
        }
    }
    refused("carries tenant", load(retenanted, all_tokens()));

    let mut mislabelled = all_tokens();
    mislabelled[0].expires_at_unix_seconds += 1;
    refused("its content names", load(all_rows(), mislabelled));

    // Replay entries and tokens must name a registered client.
    let stranger = "client-never-registered";
    let mut orphan_replay = all_rows();
    orphan_replay.push(RowChange {
        collection: ASSERTION_REPLAY_ROWS,
        key: "f".repeat(64),
        tenant: None,
        value: Some(
            format!(r#"{{"client_id":"{stranger}","expires_at":{}}}"#, NOW + 60).into_bytes(),
        ),
    });
    refused(
        ClientAuthError::InvalidOperation.code(),
        load(orphan_replay, all_tokens()),
    );
    let mut orphan_token = all_tokens();
    let mut record: serde_json::Value =
        serde_json::from_slice(orphan_token[0].value.as_deref().unwrap()).unwrap();
    record["client_id"] = stranger.into();
    orphan_token.push(TokenRowChange {
        verifier: "e".repeat(64),
        client_id: stranger.to_owned(),
        expires_at_unix_seconds: orphan_token[0].expires_at_unix_seconds,
        value: Some(serde_json::to_vec(&record).unwrap()),
    });
    refused(
        ClientAuthError::InvalidToken.code(),
        load(all_rows(), orphan_token),
    );
}

/// Base rows plus every change set equal the new rows, over long random command sequences.
#[tokio::test]
async fn base_rows_and_change_sets_track_rows_over_random_commands() {
    let mut live = rich_authority().await;
    // The fixture's live tokens and replay entries expire inside the walk below.
    let mut model = live.row_set();
    let mut base = live.clone();
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move |bound: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % bound
    };
    let mut now = NOW;
    let mut clients: Vec<(String, String, u8)> = vec![
        (
            MANAGEMENT_CLIENT.to_owned(),
            MANAGEMENT_KEY.to_owned(),
            MANAGEMENT_SEED,
        ),
        (
            CONSUMER_CLIENT.to_owned(),
            CONSUMER_KEY.to_owned(),
            CONSUMER_SEED,
        ),
        (
            "client-application-rows-a".to_owned(),
            "application-rows-a-key-2".to_owned(),
            64,
        ),
    ];
    let mut jtis = 0_u64;
    let mut refused = 0_usize;
    for step in 0..400_u64 {
        now += next(4);
        let pick = next(clients.len() as u64) as usize;
        let outcome = match next(10) {
            0..=4 => {
                jtis += 1;
                let (client, kid, seed) = &clients[pick];
                exchange(
                    &mut live,
                    (client.as_str(), kid.as_str(), *seed),
                    &format!("model-{jtis}"),
                    jtis,
                    now,
                )
                .map(|_| ())
            }
            5 => {
                // A replayed assertion refuses and changes nothing.
                let (client, kid, seed) = &clients[pick];
                let jwt = assertion_at(client, kid, *seed, &format!("model-{jtis}"), now);
                live.authenticate_registered(
                    ClientAssertionRequest {
                        client_id: client,
                        client_assertion_type: CLIENT_ASSERTION_TYPE,
                        client_assertion: &jwt,
                    },
                    now,
                )
                .map(|_| ())
            }
            6 => {
                let (client, _, _) = clients[pick].clone();
                let registration = live.registration(&client).unwrap().clone();
                let grant_epoch = live.grant(&client).unwrap().grant_epoch;
                let new_seed = 100 + (step % 100) as u8;
                let key_id = format!("model-key-{step}");
                let rotated = live.rotate_registered_key(
                    &LifecycleExpectation {
                        client_id: client.clone(),
                        tenant_id: registration.tenant_id.clone(),
                        expected_client_epoch: registration.client_epoch,
                        expected_key_epoch: registration.key_epoch,
                        expected_grant_epoch: grant_epoch,
                    },
                    key_id.clone(),
                    signing_key(new_seed).verifying_key().to_bytes(),
                );
                if rotated.is_ok() {
                    clients[pick] = (client, key_id, new_seed);
                }
                rotated.map(|_| ())
            }
            7 => {
                let index = live.registration_requests().count();
                let request = StoredRegistrationRequest {
                    request_id: format!("model-request-{step}"),
                    application_id: format!("application-model-{step}"),
                    key_id: "model-key".to_owned(),
                    verifying_key: signing_key(7).verifying_key().to_bytes(),
                    contact: "model@example.test".to_owned(),
                    subjects: vec![format!("subject-{index}")],
                    filed_by_client_id: CONSUMER_CLIENT.to_owned(),
                    filed_at_unix_seconds: now,
                    decision: None,
                };
                live.insert_registration_request(request)
            }
            8 => {
                let pending: Option<String> = live
                    .registration_requests()
                    .find(|request| request.decision.is_none())
                    .map(|request| request.request_id.clone());
                match pending {
                    Some(request_id) => live.decide_registration_request(
                        &request_id,
                        StoredRegistrationDecision {
                            approved: false,
                            decided_by_client_id: MANAGEMENT_CLIENT.to_owned(),
                            decided_at_unix_seconds: now,
                            operation_id: format!("operation-{step}"),
                            reason: Some("model refusal".to_owned()),
                            approved_client_id: None,
                            approved_workload_id: None,
                            tenant_id: None,
                        },
                    ),
                    None => live.observe_service_time(now),
                }
            }
            _ => {
                // Jumps past the assertion lifetime expire replay entries, and over a few the
                // token lifetime too; the grants stay valid until 3,000.
                if next(3) == 0 && now < 2_700 {
                    now += 130;
                }
                live.prune_lapsed_registration_requests(now);
                live.observe_service_time(now)
            }
        };
        refused += usize::from(outcome.is_err());
        apply_changes(&mut model, &mut live, &base);
        assert!(model == live.row_set(), "rows drifted at step {step}");
        base = live.clone();
    }
    assert!(refused > 0 && refused < 300, "{refused} refusals");
}

/// The fixture's registered clients, each bounded at `per_client` tokens and replay entries.
async fn bounded_authority(per_client: usize) -> ClientAuthAuthority {
    let mut state = rich_authority().await.snapshot();
    let policy = state.retention_policy.as_mut().unwrap();
    policy.max_live_assertions_per_client = per_client;
    policy.max_live_tokens_per_client = per_client;
    ClientAuthAuthority::restore(state).unwrap()
}

#[tokio::test]
async fn each_client_is_bounded_alone_and_a_noisy_one_leaves_the_others_admitted() {
    let mut authority = bounded_authority(3).await;
    let management = (MANAGEMENT_CLIENT, MANAGEMENT_KEY, MANAGEMENT_SEED);
    let consumer = (CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED);
    // The fixture left management with two live tokens and replay entries; one more each.
    exchange(&mut authority, management, "noisy-1", 1, NOW).unwrap();
    let before = authority.clone();
    assert_eq!(
        exchange(&mut authority, management, "noisy-2", 2, NOW),
        Err(ClientAuthError::ReplayCapacity)
    );
    assert!(authority == before, "a refused exchange wrote state");
    // The consumer holds one of each, so it is admitted twice more.
    exchange(&mut authority, consumer, "quiet-1", 3, NOW).unwrap();
    exchange(&mut authority, consumer, "quiet-2", 4, NOW).unwrap();
    assert_eq!(
        exchange(&mut authority, consumer, "quiet-3", 5, NOW),
        Err(ClientAuthError::ReplayCapacity)
    );
    // Restore rebuilds the counts from the entries.
    let mut restored = ClientAuthAuthority::restore(authority.snapshot()).unwrap();
    assert_eq!(restored.indexes, authority.indexes);
    assert_eq!(
        exchange(&mut restored, management, "noisy-3", 6, NOW),
        Err(ClientAuthError::ReplayCapacity)
    );
    // Once its assertions expire, the bound is the token bound.
    assert_eq!(
        exchange(&mut restored, management, "noisy-4", 7, NOW + 130),
        Err(ClientAuthError::TokenCapacity)
    );
    // And once its tokens expire, the client is admitted again.
    exchange(&mut restored, management, "noisy-5", 8, NOW + 601).unwrap();
}

/// R8 phase 6 removed the global token and replay caps: issuance refuses a client only at its
/// own per-client bound. Two clients each fill their own bound, the authority's total grows by
/// every token issued with no refusal, and each client is then refused alone.
#[tokio::test]
async fn issuance_refuses_only_at_the_per_client_bound_never_at_a_global_count() {
    let mut state = rich_authority().await.snapshot();
    let clients = [
        (MANAGEMENT_CLIENT, MANAGEMENT_KEY, MANAGEMENT_SEED),
        (CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED),
    ];
    let held = |state: &ClientAuthState, client: &str| {
        state
            .tokens
            .unordered_iter()
            .filter(|(_, token)| token.client_id == client)
            .count()
    };
    let bound = clients
        .iter()
        .map(|(client, _, _)| held(&state, client))
        .max()
        .unwrap()
        + 3;
    state
        .retention_policy
        .as_mut()
        .unwrap()
        .max_live_tokens_per_client = bound;
    let (tokens_before, replays_before) = (state.tokens.len(), state.replay.len());
    let mut authority = ClientAuthAuthority::restore(state).unwrap();
    let mut issued = 0_u64;
    for (client, key, seed) in clients {
        while authority.indexes.retained_tokens_of(client) < bound {
            issued += 1;
            exchange(
                &mut authority,
                (client, key, seed),
                &format!("no-global-cap-{issued}"),
                issued,
                NOW,
            )
            .unwrap();
        }
    }
    assert!(issued > 0);
    assert_eq!(
        authority.state.tokens.len(),
        tokens_before + issued as usize
    );
    assert_eq!(
        authority.state.replay.len(),
        replays_before + issued as usize
    );
    for (client, _, _) in clients {
        assert_eq!(held(&authority.state, client), bound, "{client}");
    }
    for (client, key, seed) in clients {
        issued += 1;
        assert_eq!(
            exchange(
                &mut authority,
                (client, key, seed),
                &format!("no-global-cap-{issued}"),
                issued,
                NOW,
            ),
            Err(ClientAuthError::TokenCapacity),
            "{client}"
        );
    }
}

/// A stored policy row written before R8 phase 6 names the retired `max_tokens` and
/// `max_assertion_replays`. The loader refuses it by name instead of ignoring the fields.
#[tokio::test]
async fn the_loader_refuses_a_stored_policy_naming_a_retired_field() {
    let authority = rich_authority().await;
    let (rows, _) = authority.row_set();
    let meta = rows
        .values()
        .find(|row| row.collection == META_ROWS)
        .unwrap()
        .clone();
    let current: serde_json::Value =
        serde_json::from_slice(meta.value.as_deref().unwrap()).unwrap();
    for retired in ["max_tokens", "max_assertion_replays"] {
        let mut stale = current.clone();
        stale["retention_policy"][retired] = serde_json::json!(1_024);
        let row = RowChange {
            value: Some(serde_json::to_vec(&stale).unwrap()),
            ..meta.clone()
        };
        let mut loader = ClientAuthLoader::new(authority.head_scalars());
        let refusal = loader.accept(&row).unwrap_err().to_string();
        assert!(
            refusal.contains(&format!("unknown field `{retired}`")),
            "{refusal}"
        );
    }
    let mut loader = ClientAuthLoader::new(authority.head_scalars());
    loader.accept(&meta).unwrap();
}

#[tokio::test]
async fn pruning_removes_at_most_one_batch_per_commit_and_expired_tokens_still_refuse() {
    let mut authority = rich_authority().await;
    let template = authority
        .state
        .scan_tokens()
        .find(|(_, token)| token.client_id == CONSUMER_CLIENT)
        .map(|(_, token)| token.clone())
        .unwrap();
    let expiry = NOW + 50;
    for index in 0..(3 * PRUNE_BATCH as u64 + 5) {
        authority.insert_token(
            encode_hex(&Sha256::digest(index.to_le_bytes())),
            TokenRecord {
                expires_at: expiry,
                ..template.clone()
            },
        );
    }
    let token = exchange(
        &mut authority,
        (CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED),
        "prune-0",
        1,
        NOW,
    )
    .unwrap();
    let expired = |authority: &ClientAuthAuthority| {
        authority
            .state
            .scan_tokens()
            .filter(|(_, token)| token.expires_at <= expiry)
            .count()
    };
    let mut retained = expired(&authority);
    for (round, jti) in ["prune-1", "prune-2", "prune-3", "prune-4"]
        .iter()
        .enumerate()
    {
        let before = authority.clone();
        exchange(
            &mut authority,
            (CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED),
            jti,
            2 + round as u64,
            expiry + 1 + round as u64,
        )
        .unwrap();
        let (_, tokens) = authority.targeted_changes(&before);
        let deleted = tokens
            .values()
            .filter(|token| token.value.is_none())
            .count();
        assert!(deleted <= PRUNE_BATCH, "round {round} deleted {deleted}");
        assert_eq!(expired(&authority), retained - deleted);
        retained -= deleted;
    }
    assert_eq!(retained, 0);
    // A token that expired but is still retained is refused as expired.
    assert!(
        authority
            .state
            .token(&token_verifier(&token.access_token))
            .is_some()
    );
    assert_eq!(
        authority.authorize_registered_any_context(
            &token.access_token,
            "trust-submit",
            token.expires_at
        ),
        Err(ClientAuthError::TokenExpired)
    );
}

#[tokio::test]
async fn an_expired_assertion_jti_is_not_a_replay_even_before_it_is_pruned() {
    let mut authority = rich_authority().await;
    let consumer = (CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED);
    exchange(&mut authority, consumer, "reused-jti", 1, NOW).unwrap();
    assert_eq!(
        exchange(&mut authority, consumer, "reused-jti", 2, NOW + 1),
        Err(ClientAuthError::AssertionReplay)
    );
    // Fill the prune batch with older expired entries so the reused one is not pruned first.
    let template = ReplayRecord {
        client_id: MANAGEMENT_CLIENT.to_owned(),
        expires_at: NOW + 1,
    };
    for index in 0..PRUNE_BATCH as u64 {
        authority.insert_replay(
            encode_hex(&Sha256::digest(index.to_be_bytes())),
            template.clone(),
        );
    }
    exchange(&mut authority, consumer, "reused-jti", 3, NOW + 200).unwrap();
}

#[tokio::test]
async fn authorization_looks_up_its_token_without_walking_the_token_map() {
    let mut authority = rich_authority().await;
    let issued = exchange(
        &mut authority,
        (CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED),
        "fast-path",
        1,
        NOW,
    )
    .unwrap();
    let template = authority
        .state
        .scan_tokens()
        .find(|(_, token)| token.client_id == CONSUMER_CLIENT)
        .map(|(_, token)| token.clone())
        .unwrap();
    for index in 0..100_000_u64 {
        authority.insert_token(
            encode_hex(&Sha256::digest(index.to_le_bytes())),
            TokenRecord {
                expires_at: NOW + 500,
                ..template.clone()
            },
        );
    }
    assert!(authority.state.tokens.len() > 100_000);
    TOKEN_LOOKUPS.with(|count| count.set(0));
    TOKEN_SCANS.with(|count| count.set(0));
    let authorized = authority
        .authorize_registered_any_context(&issued.access_token, "trust-submit", NOW + 1)
        .unwrap();
    assert_eq!(authorized.client_id, CONSUMER_CLIENT);
    assert_eq!(TOKEN_SCANS.with(std::cell::Cell::get), 0);
    assert!(
        TOKEN_LOOKUPS.with(std::cell::Cell::get) <= 3,
        "{} lookups",
        TOKEN_LOOKUPS.with(std::cell::Cell::get)
    );
    // A refusal is as cheap.
    TOKEN_LOOKUPS.with(|count| count.set(0));
    assert_eq!(
        authority.authorize_registered_any_context(&format!("rt1_{}", "0".repeat(64)), "x", NOW),
        Err(ClientAuthError::InvalidToken)
    );
    assert_eq!(TOKEN_SCANS.with(std::cell::Cell::get), 0);
    assert!(TOKEN_LOOKUPS.with(std::cell::Cell::get) <= 1);
}
