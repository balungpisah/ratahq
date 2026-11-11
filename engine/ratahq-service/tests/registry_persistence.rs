//! The durable boundary: does a registry actually survive a restart, and what happens when the
//! write fails?
//!
//! These tests restart the service for real — a fresh `PersistedService` over the same store —
//! rather than asserting on a seal/restore round trip in memory. A round trip proves the bytes
//! are reversible; only a restart proves the loop is wired.
//!
//! Everything here exercises the public surface only; tests that must reach the crate-private
//! consumer seams live in `src/registry_persistence_tests.rs` over the same fixture.

#![allow(clippy::unwrap_used)]

use ratahq_service as service_api;

#[path = "common/registry_persistence_fixture.rs"]
pub mod fixture;

use fixture::*;

#[tokio::test]
async fn an_authority_row_mismatch_is_a_conflict_without_retry_and_poisons() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut service).await;
    let calls_before = store.put_calls();
    store.set_fault(Fault::AuthorityRecordRefused);
    let error = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceConflict { .. }),
        "{error:?}"
    );
    assert_eq!(store.put_calls(), calls_before + 1);
    assert!(service.is_poisoned());
    assert_eq!(service.revision(), Some(SnapshotRevision(1)));
    assert_eq!(service.service().registry().tenant_count(), 1);
}

#[tokio::test]
async fn a_registered_application_and_its_owning_tenant_survive_a_restart() {
    let store = TestStore::default();

    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }

    // A genuinely new service over the same store.
    let restarted = PersistedService::start(config(), store).await.unwrap();
    let record = restarted
        .service()
        .registry()
        .application(&ApplicationId::new(APPLICATION).unwrap())
        .unwrap();
    assert_eq!(record.owning_tenant().as_str(), TENANT);
    assert_eq!(restarted.service().registry().tenant_count(), 1);
}

#[tokio::test]
async fn a_first_run_against_an_empty_store_starts_with_an_empty_registry() {
    let service = PersistedService::start(config(), TestStore::default())
        .await
        .unwrap();
    assert_eq!(service.service().registry().application_count(), 0);
    assert!(!service.is_poisoned());
}

#[tokio::test]
async fn a_failed_durable_write_poisons_the_service_rather_than_serving_divergent_state() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    store.start_failing();
    let error = genesis_result(&mut service).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceFailed { .. }),
        "{error:?}"
    );
    assert!(service.is_poisoned());

    // The candidate stayed detached even though the instance must stop.
    assert_eq!(service.service().registry().tenant_count(), 0);

    let next = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(matches!(next, ServiceError::Poisoned), "{next:?}");
}

/// An adapter-proven pre-commit failure needs no readback and no in-process retry: nothing can
/// have landed, so it is refused as retryable after one attempt and does not poison.
#[tokio::test]
async fn a_write_the_store_proves_never_committed_is_retryable_after_one_attempt() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut service).await;
    let calls_before = store.put_calls();

    store.set_fault(Fault::NotCommitted);
    let error = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceRetryable { .. }),
        "{error:?}"
    );
    assert_eq!(store.put_calls(), calls_before + 1, "no in-process retry");
    assert!(!service.is_poisoned());
    assert_eq!(service.revision(), Some(SnapshotRevision(1)));
    assert_eq!(service.service().registry().tenant_count(), 1);

    store.set_fault(Fault::None);
    service.commit(|_| Ok(())).await.unwrap();
    assert_eq!(service.revision(), Some(SnapshotRevision(2)));
}

/// A readback that saw the write absent does not settle an attempt whose COMMIT may have been
/// sent: that commit can still land later. So a proven pre-commit failure on a LATER attempt is
/// not proof for the whole write; it stays ambiguous and poisons rather than reporting
/// retryable while durable truth may move under the checkpoint.
#[tokio::test]
async fn a_pre_commit_failure_after_an_unknown_commit_outcome_still_poisons() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut service).await;

    store.set_fault(Fault::FailThenNotCommitted);
    let error = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceUnobservable { .. }),
        "{error:?}"
    );
    assert!(service.is_poisoned());
    assert_eq!(service.revision(), Some(SnapshotRevision(1)));
}

/// The contract's other half: when the write fails ambiguously AND the store cannot be read
/// back, this instance cannot tell whether the change landed. It poisons, refuses every later
/// command, and never installs the candidate; only a restart settles durable truth.
#[tokio::test]
async fn a_truly_ambiguous_commit_still_poisons_the_service() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut service).await;

    store.set_fault(Fault::FailAndBlindObservation);
    let error = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceUnobservable { .. }),
        "{error:?}"
    );
    assert!(service.is_poisoned());
    assert_eq!(
        service.health().status(),
        ratahq_service::PersistenceStatus::Poisoned
    );
    assert_eq!(service.revision(), Some(SnapshotRevision(1)));

    // Recovery of the store does not un-poison the instance.
    store.set_fault(Fault::None);
    let next = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(matches!(next, ServiceError::Poisoned), "{next:?}");
}

#[tokio::test]
async fn a_poisoned_services_lost_work_is_gone_after_the_restart_that_clears_it() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        store.start_failing();
        genesis_result(&mut service).await.unwrap_err();
        assert_eq!(service.service().registry().tenant_count(), 0);
    }

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert!(!restarted.is_poisoned());
    assert_eq!(
        restarted.service().registry().tenant_count(),
        0,
        "the write never landed, so the restart must not resurrect it"
    );
}

#[tokio::test]
async fn a_command_that_refuses_writes_nothing_and_does_not_poison() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    let error = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(matches!(error, ServiceError::GenesisRequired), "{error:?}");
    assert!(!service.is_poisoned());
    assert!(
        store
            .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
            .await
            .unwrap()
            .is_none(),
        "a refused command must leave no durable trace"
    );
}

/// Starting empty because durable state looked wrong would free every tombstoned identifier for
/// reuse. It refuses instead.
#[tokio::test]
async fn durable_state_that_does_not_verify_refuses_at_start_rather_than_starting_empty() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }

    // The rows are authenticated under the `authority_integrity` secret (the registry-snapshot
    // secret retired in R8 phase 6). A deployment configured with another integrity secret
    // cannot verify them.
    let mut foreign = config();
    foreign.custody.authority_integrity = Some([0xb7; 32]);
    let error = PersistedService::start(foreign, store.clone())
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            ServiceError::AuthorityRowsRefused {
                check: "row-mac",
                ..
            }
        ),
        "{error:?}"
    );

    // And a tampered registry row, which is the same refusal from the other direction.
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let mut tampered = store.authority_view(&operator).await;
    let row = tampered
        .entities
        .iter_mut()
        .find(|row| row.collection.starts_with("tenancy/"))
        .unwrap();
    row.value_bytes[0] ^= 0x01;
    store.present(Some(tampered));

    let error = PersistedService::start(config(), store.clone())
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            ServiceError::AuthorityRowsRefused {
                check: "row-mac",
                ..
            }
        ),
        "{error:?}"
    );
    // Refusing installed nothing: the untouched rows still start.
    store.present(None);
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.service().registry().tenant_count(), 1);
}

#[tokio::test]
async fn a_write_that_commits_and_then_reports_failure_is_recognised_as_success() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    store.set_fault(Fault::CommitThenReportFailure);
    genesis_service(&mut service).await;

    assert!(
        !service.is_poisoned(),
        "a committed change must not poison the service"
    );

    // And it really is durable: a restart finds it.
    store.set_fault(Fault::None);
    drop(service);
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.service().registry().tenant_count(), 1);
}

#[tokio::test]
async fn a_transient_write_failure_is_retried_rather_than_poisoning() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    store.set_fault(Fault::FailTimes(1));
    genesis_service(&mut service).await;

    assert!(!service.is_poisoned());
    assert!(
        store.put_calls() >= 2,
        "the first attempt failed, so a second must have been made"
    );
}

/// When observation says the change is absent, the refusal is allowed to claim that.
#[tokio::test]
async fn a_confirmed_absent_change_refuses_with_the_variant_that_proves_absence() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    store.set_fault(Fault::FailWithoutCommitting);
    let error = genesis_result(&mut service).await.unwrap_err();

    assert!(
        matches!(error, ServiceError::PersistenceFailed { .. }),
        "{error:?}"
    );
    assert!(service.is_poisoned());
    assert_eq!(
        store.put_calls(),
        ratahq_service::persistence::MAX_WRITE_ATTEMPTS,
        "every attempt must be spent before giving up"
    );
}

/// When the store cannot be read back, the refusal must NOT claim the change is absent.
#[tokio::test]
async fn an_unobservable_store_refuses_with_a_variant_that_claims_nothing() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    store.set_fault(Fault::FailAndBlindObservation);
    let error = genesis_result(&mut service).await.unwrap_err();

    assert!(
        matches!(error, ServiceError::PersistenceUnobservable { .. }),
        "a refusal that cannot prove absence must say so: {error:?}"
    );
    assert!(service.is_poisoned());
}

// ---------------------------------------------------------------------------
// The fence. `&mut self` serializes commits within ONE service value; it says nothing about a
// second service against the same operator row.
// ---------------------------------------------------------------------------

/// Two services submitting the exact same genesis treat the durable bytes as idempotent.
#[tokio::test]
async fn an_overlapping_exact_genesis_observes_the_same_durable_publication() {
    let store = TestStore::default();

    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    // Both started from the same durable state — the overlapping-restart shape.
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    genesis_service(&mut first).await;
    assert_eq!(first.revision(), Some(ratahq_store::SnapshotRevision(1)));

    let receipt = genesis_result(&mut second).await.unwrap();
    assert_eq!(receipt.publication_revision(), SnapshotRevision(1));
    assert!(!second.is_poisoned());
    assert_eq!(second.service().registry().application_count(), 1);

    // The first writer's state is intact and still at its own revision.
    let durable = store
        .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(durable.revision, ratahq_store::SnapshotRevision(1));

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.service().registry().application_count(),
        1,
        "the fenced writer must not have removed the first writer's application"
    );
}

#[tokio::test]
async fn each_successful_commit_advances_the_durable_revision() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    assert_eq!(service.revision(), None);
    genesis_service(&mut service).await;
    assert_eq!(service.revision(), Some(ratahq_store::SnapshotRevision(1)));

    // Identical content still advances: the fence tracks writes, not changes.
    service.commit(|_| Ok(())).await.unwrap();
    assert_eq!(service.revision(), Some(ratahq_store::SnapshotRevision(2)));

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.revision(),
        Some(ratahq_store::SnapshotRevision(2)),
        "a restart resumes at the durable revision, so its next write is fenced correctly"
    );
}

// ---------------------------------------------------------------------------
// The bypass doors, closed.
// ---------------------------------------------------------------------------

/// Typed genesis is idempotent only for the exact committed attempt and plan.
#[tokio::test]
async fn genesis_is_exactly_idempotent_and_refuses_a_second_attempt() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    let first = genesis_result(&mut service).await.unwrap();
    let retry = genesis_result(&mut service).await.unwrap();
    assert_eq!(retry, first);

    let error = service
        .genesis(
            genesis_plan(),
            AttemptId::new("attempt-genesis-other").unwrap(),
            TenancySeconds(2_000),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(error, ServiceError::GenesisApprovalMismatch),
        "a second attempt must not reopen genesis: {error:?}"
    );

    // The ordinary pipeline still works — closing the door does not close the service.
    assert!(service.commit(|_| Ok(())).await.is_ok());
}

/// Validation refusal occurs before a candidate exists and does not poison a later valid call.
#[tokio::test]
async fn a_pre_stage_genesis_refusal_does_not_poison_the_instance() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    let error = service
        .genesis(
            genesis_plan(),
            AttemptId::new("attempt-genesis-durable").unwrap(),
            TenancySeconds(10_001),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            ServiceError::Tenancy(ratahq_tenancy::TenancyError::GenesisPlanExpired { .. })
        ),
        "{error:?}"
    );
    assert!(!service.is_poisoned());
    genesis_service(&mut service).await;
}

/// Genesis is a property of durable state, not of one object's history.
#[tokio::test]
async fn a_restart_does_not_reopen_genesis_over_committed_state() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }

    // A genuinely new process over the same durable state.
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(
        restarted.service().registry().tenant_count(),
        1,
        "the restart loaded the genesis state"
    );

    let error = restarted
        .genesis(
            genesis_plan(),
            AttemptId::new("attempt-after-restart").unwrap(),
            TenancySeconds(2_000),
        )
        .await
        .unwrap_err();

    assert!(
        matches!(error, ServiceError::GenesisApprovalMismatch),
        "a restart must not admit a second genesis: {error:?}"
    );
}

/// The typed genesis operation is open on genuinely empty durable state.
#[tokio::test]
async fn genesis_is_open_on_empty_durable_state() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store).await.unwrap();
    assert!(genesis_result(&mut service).await.is_ok());
}

// ---------------------------------------------------------------------------
// The freshness anchor: the signed authority head binds the store revision it was written at.
//
// Start-up is fresh when the store is reachable and the head's revision is current. These
// tests cover a current head loading, an unreachable store, a store with no head, and a
// commit attempted before any revision exists; a head whose revision is not the store's is
// `load_refuses_a_head_whose_revision_is_not_the_stores` in `authority_dual_write.rs`.
// ---------------------------------------------------------------------------

/// R8 phase 5: start-up is the restore. The stored head is fresh when its revision is the
/// store's current one, and the rows it seals load.
#[tokio::test]
async fn a_sealed_state_restores_when_its_revision_is_the_stores_current_one() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }

    let restored = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restored.revision(), Some(SnapshotRevision(1)));
    assert_eq!(restored.service().registry().tenant_count(), 1);
    assert_eq!(restored.service().registry().application_count(), 1);
}

/// An unreachable store cannot supply a current revision, so start-up refuses instead of
/// skipping the comparison. "Could not check" is never reported as "checked".
#[tokio::test]
async fn a_sealed_state_restore_refuses_when_the_store_cannot_be_read() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }

    store.set_fault(Fault::FailAndBlindObservation);
    let error = PersistedService::start(config(), store).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::DurableStateUnreadable { .. }),
        "an unreachable store must refuse the start, not skip the revision check: {error:?}"
    );
}

/// A store with no head has no current revision for any rows to match: authority rows from
/// another, seeded store presented without a head refuse the start.
#[tokio::test]
async fn a_sealed_state_restore_refuses_against_a_store_that_holds_nothing() {
    let store = TestStore::default();
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    // Rows from another, seeded store — same operator, so the load is attempted against the
    // head-less one.
    let seeded = TestStore::default();
    {
        let mut service = PersistedService::start(config(), seeded.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }
    let mut rows = seeded.authority_view(&operator).await;
    rows.head = None;
    store.present(Some(rows));

    let error = PersistedService::start(config(), store.clone())
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            ServiceError::AuthorityRowsRefused {
                check: "rows-without-snapshot",
                ..
            }
        ),
        "{error:?}"
    );
    store.present(None);
    assert!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .is_none()
    );
}

/// No revision, no commit: a service that has neither read nor written a durable revision has
/// nothing to stage a revision after, and refuses rather than writing an anchor-less head.
#[tokio::test]
async fn a_seal_before_any_durable_revision_refuses_for_lack_of_an_anchor() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(service.revision(), None);
    let error = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(matches!(error, ServiceError::GenesisRequired), "{error:?}");
    assert!(
        store
            .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
            .await
            .unwrap()
            .is_none()
    );
}

// ---------------------------------------------------------------------------
// Guarantee probes.
//
// Each probe performs a forbidden act and then asserts the resulting state — never WHICH
// error came back. The probes here read domain state directly: what the service and the
// store HOLD after the attack, and what any restored service holds. Where a probe asserts
// that a forbidden object was never constructed (a restore that must produce no service),
// it reads that absence from the call's outcome — the outcome IS the absence — without ever
// reading the error's identity. `scripts/falsify_guards.py` reruns them with guards
// disabled; a probe that stays green under a mutation proves the mutated line does not
// carry the guarantee. Error variants are proved by the ordinary tests above, not here.
// ---------------------------------------------------------------------------

/// The bypass a restart must not admit is a DIFFERENT genesis, so the attack's plan names a
/// second tenant, application and credential: an overwrite under an identical plan would be
/// invisible to the probe's count assertions.
fn second_genesis_plan() -> GenesisRegistryPlan {
    let credential = CredentialReference::new("cred-durable-two").unwrap();
    let tenant = second_tenant_record();
    let mut wire: ApplicationRecordWire = application_record().into();
    wire.application = ApplicationId::new("app-durable-two").unwrap();
    wire.owning_tenant = tenant.tenant().clone();
    wire.credential_references = std::collections::BTreeSet::from([credential.clone()]);
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new("deployment-durable-two").unwrap(),
        GenesisIdentity::new("genesis-durable-two").unwrap(),
        tenant,
        ApplicationRecord::new(wire).unwrap(),
        credential,
        None,
        TenancySeconds(10_000),
    )
    .unwrap()
}

#[tokio::test]
async fn probe_a_restart_leaves_no_genesis_bypass_to_spend() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }

    // The attack: a genuinely new process over the same durable state submits another genesis
    // attempt — under a DIFFERENT plan, so a successful bypass installs a second tenant rather
    // than silently rewriting the one already there. Outcome ignored; only the state
    // afterwards matters.
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let _ = restarted
        .genesis(
            second_genesis_plan(),
            AttemptId::new("attempt-probe-second").unwrap(),
            TenancySeconds(2_000),
        )
        .await;

    let registry = restarted.service().registry();
    assert_eq!(
        registry.tenant_count(),
        1,
        "the restarted service must hold only the tenant from the real genesis"
    );
    let disposition = registry.genesis_disposition().unwrap();
    assert_eq!(
        disposition.attempt().as_str(),
        "attempt-genesis-durable",
        "the live disposition must still record the real genesis attempt"
    );
    assert_eq!(
        disposition.plan_digest().as_str(),
        genesis_plan().canonical_digest().unwrap().as_str(),
        "the live disposition must still record the real genesis plan"
    );

    // The durable publication stays the real one: still revision one, so the second attempt
    // replaced nothing on the store.
    let stored = store
        .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stored.revision,
        SnapshotRevision(1),
        "the second genesis attempt may not publish a new durable revision"
    );

    let after = PersistedService::start(config(), store).await.unwrap();
    let restored = after.service().registry();
    assert_eq!(
        restored.tenant_count(),
        1,
        "nothing from the second genesis attempt may be durable"
    );
    let disposition = restored.genesis_disposition().unwrap();
    assert_eq!(
        disposition.attempt().as_str(),
        "attempt-genesis-durable",
        "the durable disposition must still record the real genesis attempt"
    );
    assert_eq!(
        disposition.plan_digest().as_str(),
        genesis_plan().canonical_digest().unwrap().as_str(),
        "the durable disposition must still record the real genesis plan"
    );
}
