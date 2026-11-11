//! Design section 8 replacements for the composite capacity tests (`snapshot_capacity_tests.rs`,
//! removed with the composite budgets in R8 phase 5): a command's durable cost is its own change
//! set, flat in the population, and a change set over the store's per-commit bounds is refused
//! before any write. Every property is structural (row counts and bytes), never wall-clock time.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use super::*;
use crate::{persistence::PersistedService, test_fixtures::*};
use ratahq_store::{
    AuthoritySnapshot, AuthoritySnapshotLimits, AuthoritySnapshotRead, EntityRow, InMemoryStore,
    MAX_ENTITY_WRITES_PER_COMMIT, ServiceStateStore,
};

async fn seeded() -> (PersistedService<InMemoryStore>, InMemoryStore) {
    let store = InMemoryStore::new();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            ratahq_tenancy::domain::UnixSeconds(NOW),
        )
        .await
        .unwrap();
    service
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await
        .unwrap();
    (service, store)
}

async fn token(
    service: &mut PersistedService<InMemoryStore>,
    client: &str,
    kid: &str,
    seed: u8,
    nonce: &str,
    entropy: u8,
) -> String {
    let jwt = assertion(client, kid, seed, nonce);
    service
        .exchange_client_assertion(
            crate::client_auth::ClientAssertionRequest {
                client_id: client,
                client_assertion_type: crate::client_auth::CLIENT_ASSERTION_TYPE,
                client_assertion: &jwt,
            },
            crate::client_auth::TokenEntropy::from_csprng([entropy; 32]).unwrap(),
            NOW,
        )
        .await
        .unwrap()
        .access_token
}

/// Genesis, management authority and the onboarded consumer application.
async fn onboarded() -> (PersistedService<InMemoryStore>, InMemoryStore) {
    let (mut service, store) = seeded().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "cost-manager",
        81,
    )
    .await;
    service
        .onboard_workload(
            &manager,
            crate::ManagementOnboardingCommand {
                idempotency_key: "command-cost-onboard-consumer".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: CONSUMER_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    (service, store)
}

/// The store's complete authority for the fixture operator: head, entity rows, token rows.
async fn stored(store: &InMemoryStore) -> AuthoritySnapshot {
    match store
        .authority_snapshot(
            &config().operator,
            AuthoritySnapshotLimits {
                max_entity_rows: u64::MAX,
                max_token_rows: u64::MAX,
            },
        )
        .await
        .unwrap()
    {
        AuthoritySnapshotRead::Complete(snapshot) => snapshot,
        other => panic!("unbounded authority read refused: {other:?}"),
    }
}

/// What one commit wrote, read back from the store: entity rows written at its revision plus
/// entity keys it deleted, token rows issued at its revision plus token rows it deleted, and
/// the length of the head it published as `snapshot_bytes`.
#[derive(Debug, Eq, PartialEq)]
struct CommitCost {
    entity_writes: usize,
    token_writes: usize,
    head_bytes: usize,
}

fn cost(before: &AuthoritySnapshot, after: &AuthoritySnapshot) -> CommitCost {
    let head = after.head.as_ref().unwrap();
    let revision = head.revision;
    assert_eq!(
        before.head.as_ref().map(|head| head.revision.0 + 1),
        Some(revision.0),
        "exactly one commit lies between the two reads"
    );
    let kept: BTreeSet<_> = after.entities.iter().map(EntityRow::key).collect();
    let tokens: BTreeSet<_> = after.tokens.iter().map(|token| &token.verifier).collect();
    CommitCost {
        entity_writes: after
            .entities
            .iter()
            .filter(|row| row.written_revision == revision)
            .count()
            + before
                .entities
                .iter()
                .filter(|row| !kept.contains(&row.key()))
                .count(),
        token_writes: after
            .tokens
            .iter()
            .filter(|token| token.issued_revision == revision)
            .count()
            + before
                .tokens
                .iter()
                .filter(|token| !tokens.contains(&token.verifier))
                .count(),
        head_bytes: head.snapshot.snapshot_bytes.len(),
    }
}

fn add_members(owner: &mut RataHqService, start: usize, count: usize) -> Result<(), ServiceError> {
    for index in start..start + count {
        owner.provision_identity_membership(member(&format!("population-{index:05}")))?;
    }
    Ok(())
}

fn member(label: &str) -> crate::IdentityMembershipProvisioning {
    crate::IdentityMembershipProvisioning {
        application: CONSUMER_APPLICATION.to_owned(),
        tenant: "tenant-management".to_owned(),
        subject: format!("subject-{label}"),
        participation_epoch: format!("epoch-{label}"),
        account_user: format!("account-{label}"),
    }
}

/// The cost of two fixed commands at the current population: provisioning one membership and
/// one consumer token exchange.
async fn probe_costs(
    service: &mut PersistedService<InMemoryStore>,
    store: &InMemoryStore,
    round: u8,
) -> (CommitCost, CommitCost) {
    let before = stored(store).await;
    service
        .commit(|owner| owner.provision_identity_membership(member(&format!("probe-{round}"))))
        .await
        .unwrap();
    let provisioned = stored(store).await;
    let provision = cost(&before, &provisioned);
    token(
        service,
        CONSUMER_CLIENT,
        CONSUMER_KEY,
        CONSUMER_SEED,
        &format!("cost-consumer-{round}"),
        90 + round,
    )
    .await;
    let exchange = cost(&provisioned, &stored(store).await);
    (provision, exchange)
}

/// Design section 8 (replaces the composite budget tests) and section 9 "Write cost": one
/// command writes its own rows and a constant-size head. When the population grows tenfold the
/// same command writes the same number of entity and token rows, and the published
/// `snapshot_bytes` is the head alone — no full-state serialization reaches the store.
#[tokio::test]
async fn command_cost_is_flat_in_population() {
    let (mut service, store) = onboarded().await;
    service
        .commit(|owner| add_members(owner, 0, 30))
        .await
        .unwrap();
    let small_rows = stored(&store).await.entities.len();
    let (small_provision, small_exchange) = probe_costs(&mut service, &store, 1).await;

    service
        .commit(|owner| add_members(owner, 30, 300))
        .await
        .unwrap();
    let large_rows = stored(&store).await.entities.len();
    assert!(
        large_rows >= 5 * small_rows,
        "the population must have grown: {small_rows} -> {large_rows} entity rows"
    );
    let (large_provision, large_exchange) = probe_costs(&mut service, &store, 2).await;

    assert!(small_provision.entity_writes > 0);
    assert_eq!(small_provision.entity_writes, large_provision.entity_writes);
    assert_eq!(small_provision.token_writes, large_provision.token_writes);
    assert_eq!(small_exchange.entity_writes, large_exchange.entity_writes);
    assert_eq!(small_exchange.token_writes, large_exchange.token_writes);
    assert_eq!(large_exchange.token_writes, 1, "one issued token row");
    // The head is a fixed set of scalars; only the decimal width of the revision and the row
    // count may differ. A serialized population would add kilobytes per hundred members.
    for small in [&small_provision, &small_exchange] {
        for large in [&large_provision, &large_exchange] {
            assert!(
                large.head_bytes.abs_diff(small.head_bytes) <= 8,
                "head bytes {} -> {}",
                small.head_bytes,
                large.head_bytes
            );
        }
    }
    assert!(large_provision.head_bytes < 1_024);
}

/// Design section 8: the store's per-commit bound (`MAX_ENTITY_WRITES_PER_COMMIT`) surfaces in
/// the service as a refusal before the commit window opens. A command whose change set is
/// over it writes nothing, leaves live memory, the head bytes, the revision and the durable rows
/// exactly as they were, does not poison, and the next ordinary command and a restart both
/// proceed. This also carries the still-valid property of the removed
/// `excessive_growth_preserves_live_and_durable_authority_and_does_not_poison`.
#[tokio::test]
async fn check_authority_commit_bounds_are_refused() {
    let (mut service, store) = onboarded().await;
    // The rows 100 memberships write in one command, measured through the real command path
    // (rows shared by the batch count once); twice the bound's worth of memberships at that
    // marginal rate is over the bound by construction.
    let before = stored(&store).await;
    service
        .commit(|owner| add_members(owner, 0, 100))
        .await
        .unwrap();
    let batch = cost(&before, &stored(&store).await).entity_writes;
    assert!(batch >= 100, "{batch}");
    let over = 2 * MAX_ENTITY_WRITES_PER_COMMIT / (batch / 100);

    let durable_before = stored(&store).await;
    let live_before = service.state_fingerprint_for_test().unwrap();
    let revision = service.revision();
    let result = service.commit(|owner| add_members(owner, 100, over)).await;
    match result {
        Err(ServiceError::PersistenceFailed { detail }) => assert!(
            detail.contains(&format!(
                "at most {MAX_ENTITY_WRITES_PER_COMMIT} entity writes"
            )),
            "{detail}"
        ),
        other => panic!("an over-bound change set must be refused: {other:?}"),
    }
    assert!(!service.is_poisoned());
    assert_eq!(service.revision(), revision);
    assert_eq!(service.state_fingerprint_for_test().unwrap(), live_before);
    assert_eq!(stored(&store).await, durable_before);

    // Not poisoned: an ordinary command commits at the next revision, and a restart loads it.
    token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "after-bound-manager",
        82,
    )
    .await;
    let next = service.revision();
    assert_eq!(
        next.map(|next| next.0),
        revision.map(|revision| revision.0 + 1)
    );
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), next);
}
