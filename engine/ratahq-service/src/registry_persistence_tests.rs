//! Registry persistence tests that must reach the crate-private consumer seams.
//!
//! The public-surface half of this suite lives in
//! `tests/registry_persistence.rs`; the tests here drive
//! `registry_consumer_tenant_registration` and `registry_consumer_transition`
//! directly inside commits because no public maintenance or session door
//! remains to mutate the registry post-genesis.

#![allow(clippy::unwrap_used)]

use ratahq_tenancy::domain::ApprovalReference;

use crate::registry_persistence_fixture::*;

fn activate_and_suspend(service: &mut RataHqService) -> Result<(), ServiceError> {
    for (to, approvals, at) in [
        (
            ApplicationLifecycleState::InReview,
            RecordedApprovals::none(),
            3_000,
        ),
        (
            ApplicationLifecycleState::Active,
            RecordedApprovals::new(vec![
                ApprovalReference::new("approver-a").unwrap(),
                ApprovalReference::new("approver-b").unwrap(),
            ])
            .unwrap(),
            3_001,
        ),
        (
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_002,
        ),
    ] {
        service.registry_consumer_transition(TransitionApplication {
            application: ApplicationId::new(APPLICATION).unwrap(),
            to,
            reason: TransitionReason::new("routine").unwrap(),
            approvals,
            actor_role: RegistryRole::TenantApplicationAdministrator,
            now: TenancySeconds(at),
        })?;
    }
    Ok(())
}

/// Register the second tenant through a commit on a service started over the same store,
/// which is what lets the durable revision advance a second time here.
async fn advance_with_second_tenant(store: &TestStore) -> SnapshotRevision {
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .commit(|service| service.registry_consumer_tenant_registration(second_tenant_record()))
        .await
        .unwrap();
    service.revision().unwrap()
}

/// A suspension outlives the process that recorded it, and the application keeps its owner.
#[tokio::test]
async fn a_suspended_application_is_still_suspended_after_a_restart() {
    let store = TestStore::default();
    let application = ApplicationId::new(APPLICATION).unwrap();

    let owner = {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
        service.commit(activate_and_suspend).await.unwrap();
        let registry = service.service().registry();
        registry
            .application(&application)
            .unwrap()
            .owning_tenant()
            .clone()
    };

    let restarted = PersistedService::start(config(), store).await.unwrap();
    let registry = restarted.service().registry();
    assert_eq!(
        registry.lifecycle_state(&application),
        Some(ApplicationLifecycleState::Suspended)
    );
    assert_eq!(
        registry.application(&application).unwrap().owning_tenant(),
        &owner
    );
}

#[tokio::test]
async fn a_fenced_write_is_not_retried_because_retrying_is_the_clobber() {
    let store = TestStore::default();
    let mut genesis = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut genesis).await;
    drop(genesis);
    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    first
        .commit(|service| service.registry_consumer_tenant_registration(second_tenant_record()))
        .await
        .unwrap();
    let calls_before = store.put_calls();

    second.commit(|_| Ok(())).await.unwrap_err();

    assert_eq!(
        store.put_calls() - calls_before,
        1,
        "a conflict must cost exactly one attempt; retrying would overwrite the other writer"
    );
}

/// A fenced write is a conflict on its own evidence.
///
/// The store's fence is what protects state; this arm is what makes the refusal *accurate*.
/// With the store unreadable, a service that fell through to observation would report
/// `PersistenceUnobservable` — "I cannot tell" — when the store already told it exactly what
/// happened.
#[tokio::test]
async fn a_fenced_write_is_reported_as_a_conflict_without_needing_to_observe_the_store() {
    let store = TestStore::default();
    let mut genesis = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut genesis).await;
    drop(genesis);
    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    first
        .commit(|service| service.registry_consumer_tenant_registration(second_tenant_record()))
        .await
        .unwrap();
    store.set_fault(Fault::BlindObservationOnly);

    let error = second.commit(|_| Ok(())).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceConflict { .. }),
        "the fence already answered the question; the refusal must not claim ignorance: {error:?}"
    );
}

/// The reported divergence: a multi-effect closure whose first effect succeeds and whose second
/// refuses. The whole closure must leave nothing behind — otherwise the NEXT successful commit
/// seals and persists an effect from a command that reported failure.
#[tokio::test]
async fn a_multi_effect_command_that_refuses_leaves_nothing_for_a_later_commit_to_persist() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    genesis_service(&mut service).await;
    let error = service
        .commit(|service| {
            // First effect succeeds.
            service.registry_consumer_tenant_registration(second_tenant_record())?;
            // Second refuses: the same tenant, again.
            service.registry_consumer_tenant_registration(second_tenant_record())?;
            Ok(())
        })
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            ServiceError::Tenancy(ratahq_tenancy::TenancyError::TenantAlreadyExists { .. })
        ),
        "{error:?}"
    );
    assert!(
        !service.is_poisoned(),
        "a refused command is not a write failure"
    );
    assert_eq!(
        service.service().registry().tenant_count(),
        1,
        "the succeeded-then-refused effect must have been rolled back"
    );

    // The decisive part: a later successful commit must not carry the refused work into
    // durable state.
    service.commit(|_| Ok(())).await.unwrap();
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.service().registry().tenant_count(),
        1,
        "an effect from a refused command must never become durable"
    );
}

/// R8 phase 5: the older state is the signed head of revision 1, presented over the store's
/// current rows once the store has moved to revision 2. Start-up refuses it by the freshness
/// equality (`head-revision`), and the newer durable state stays what a clean start loads.
#[tokio::test]
async fn an_older_sealed_state_refuses_once_the_store_revision_has_moved_on() {
    let store = TestStore::default();
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();

    // The head at revision 1.
    let older = {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
        store.authority_view(&operator).await.head.unwrap()
    };

    // The store moves to revision 2 with newer content.
    assert_eq!(
        advance_with_second_tenant(&store).await,
        SnapshotRevision(2)
    );

    let mut presented = store.authority_view(&operator).await;
    let current = presented.head.clone().unwrap();
    presented.head = Some(StoredServiceSnapshot {
        snapshot: older.snapshot.clone(),
        revision: current.revision,
    });
    store.present(Some(presented));
    let error = PersistedService::start(config(), store.clone())
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            ServiceError::AuthorityRowsRefused {
                check: "head-revision",
                ..
            }
        ),
        "a head behind the store's revision must refuse: {error:?}"
    );

    // The refusal left the newer durable state untouched.
    store.present(None);
    let after = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(after.service().registry().tenant_count(), 2);
}

#[tokio::test]
async fn probe_a_refused_commands_effects_never_become_durable() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    genesis_service(&mut service).await;

    // The attack: an ordinary post-genesis command that mutates and then refuses.
    let _ = service
        .commit(|service| {
            service.registry_consumer_tenant_registration(second_tenant_record())?;
            Err::<(), _>(ServiceError::ConsumerRefused {
                code: "injected-refusal",
                detail: "refused after mutating".to_owned(),
            })
        })
        .await;

    assert_eq!(
        service.service().registry().tenant_count(),
        1,
        "the refused command's effect must be rolled back in memory"
    );

    // The decisive readout: a later successful commit must carry nothing of it into durable
    // state.
    service.commit(|_| Ok(())).await.unwrap();
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.service().registry().tenant_count(),
        1,
        "an effect from a refused command must never become durable"
    );
}

/// A complete OLDER head must never become what the system resolves once the store has moved
/// on (R8 phase 5: the head and rows replace the sealed composite).
///
/// The probe runs the attack twice, each over the store's current rows: the older head as-is
/// against the newer current revision, and the same head with its revision field rewritten to
/// the current one — the form that only fails because the revision is INSIDE the signed head.
/// Outcomes are ignored; the probe asserts what any started service HOLDS and what the durable
/// store still resolves — never which error came back.
#[tokio::test]
async fn probe_an_older_sealed_state_never_resolves_over_the_newer_durable_state() {
    let store = TestStore::default();
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();

    // Revision 1: one tenant and its application, under its signed head.
    let older = {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
        store.authority_view(&operator).await.head.unwrap()
    };

    // Revision 2: a second tenant becomes the newer durable content.
    assert_eq!(
        advance_with_second_tenant(&store).await,
        SnapshotRevision(2)
    );
    let current = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap()
        .revision;

    // The attack: present the older head — as-is, and with its revision rewritten to the
    // store's current one — over the current rows.
    let mut rewritten: serde_json::Value =
        serde_json::from_slice(&older.snapshot.snapshot_bytes).unwrap();
    rewritten["revision"] = serde_json::json!(current.0);
    let rewritten = serde_json::to_vec(&rewritten).unwrap();
    let rows = store.authority_view(&operator).await;
    for head_bytes in [rewritten, older.snapshot.snapshot_bytes.clone()] {
        let mut presented = rows.clone();
        presented.head = Some(StoredServiceSnapshot {
            snapshot: ratahq_store::SealedServiceSnapshot {
                snapshot_bytes: head_bytes,
            },
            revision: current,
        });
        store.present(Some(presented));
        if let Ok(restored) = PersistedService::start(config(), store.clone()).await {
            assert_eq!(
                restored.service().registry().tenant_count(),
                2,
                "an older head must never be what a start resolves: the store holds two \
                 tenants, this started service would serve a different registry"
            );
        }
    }
    store.present(None);

    // And the durable state still resolves the NEWER content, whatever the attack returned.
    let after = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        after.service().registry().tenant_count(),
        2,
        "the newer tenant must still be what the durable registry holds"
    );
    assert_eq!(
        after.revision(),
        Some(SnapshotRevision(2)),
        "the store must still be at the revision the older state tried to supersede"
    );
    assert!(
        after
            .service()
            .registry()
            .application(&ApplicationId::new(APPLICATION).unwrap())
            .is_some(),
        "the newer registry still holds the application the older seal also named"
    );
}
