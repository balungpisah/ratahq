#![allow(clippy::unwrap_used)]

use super::*;
use crate::{
    domain::{
        AssuranceTierId, OperatorReference, QuotaProfileId, ResidencyProfileId, TransitionReason,
    },
    record::{
        ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire, QuotaProfileWire,
        TenantRecordWire,
    },
};

const ADMIN: RegistryRole = RegistryRole::TenantApplicationAdministrator;

fn app(name: &str) -> ApplicationId {
    ApplicationId::new(name).unwrap()
}

fn tenant_id(name: &str) -> TenantId {
    TenantId::new(name).unwrap()
}

fn cred(name: &str) -> CredentialReference {
    CredentialReference::new(name).unwrap()
}

fn attempt(name: &str) -> AttemptId {
    AttemptId::new(name).unwrap()
}

fn display() -> DisplayMetadata {
    DisplayMetadata::new(DisplayMetadataWire {
        display_name: "An application".to_owned(),
        description: String::new(),
    })
    .unwrap()
}

fn quota() -> QuotaProfile {
    let mut ceilings = BTreeMap::new();
    for class in QuotaClass::ALL {
        ceilings.insert(class, 100);
    }
    QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new("standard").unwrap(),
        ceilings,
    })
    .unwrap()
}

fn tenant(name: &str, kind: TenantKind) -> TenantRecord {
    TenantRecord::new(TenantRecordWire {
        tenant: tenant_id(name),
        kind,
        display: display(),
        accountable_operator: OperatorReference::new("operator-one").unwrap(),
        created_at: UnixSeconds(1_000),
    })
    .unwrap()
}

fn record(application: &str, owning: &str) -> ApplicationRecord {
    record_with(application, owning, Environment::Production, None)
}

fn record_with(
    application: &str,
    owning: &str,
    environment: Environment,
    predecessor: Option<ApplicationId>,
) -> ApplicationRecord {
    let mut capabilities = BTreeSet::new();
    capabilities.insert(IntegrationCapabilityId::new("submit-claim").unwrap());
    ApplicationRecord::new(ApplicationRecordWire {
        application: app(application),
        owning_tenant: tenant_id(owning),
        environment,
        display: display(),
        verified_operator: OperatorReference::new("operator-one").unwrap(),
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: capabilities,
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: quota(),
        residency_profile: ResidencyProfileId::new("eu").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::new(),
        predecessor,
    })
    .unwrap()
}

fn registration(
    application: &str,
    owning: &str,
    credential: &str,
    attempt_name: &str,
) -> RegisterApplication {
    RegisterApplication {
        record: record(application, owning),
        attempt: attempt(attempt_name),
        credential: cred(credential),
        credential_expires_at: None,
        now: UnixSeconds(2_000),
        actor_role: ADMIN,
    }
}

fn registry_after_genesis() -> ApplicationRegistry {
    let mut registry = ApplicationRegistry::new();
    let mut application: ApplicationRecordWire =
        record("management-application", "management-tenant").into();
    application
        .credential_references
        .insert(cred("management-credential"));
    let plan = crate::GenesisRegistryPlan::new(
        crate::GenesisDeploymentId::new("test-deployment").unwrap(),
        crate::GenesisIdentity::new("test-genesis").unwrap(),
        tenant("management-tenant", TenantKind::Ordinary),
        ApplicationRecord::new(application).unwrap(),
        cred("management-credential"),
        None,
        UnixSeconds(10_000),
    )
    .unwrap();
    registry
        .stage_genesis_registry(GenesisRegistryRequest {
            expected_plan_digest: plan.canonical_digest().unwrap(),
            plan,
            attempt: attempt("management-genesis"),
            publication_revision: crate::GenesisPublicationRevision::new(1).unwrap(),
            now: UnixSeconds(1_000),
        })
        .unwrap();
    registry
}

/// A completed genesis plus one ordinary tenant and one registered application.
fn registry_with_one_application() -> ApplicationRegistry {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(tenant("tenant-one", TenantKind::Ordinary), ADMIN)
        .unwrap();
    registry
        .register_application(registration(
            "app-one",
            "tenant-one",
            "cred-one",
            "attempt-1",
        ))
        .unwrap();
    registry
}

fn transition_to(
    registry: &mut ApplicationRegistry,
    application: &str,
    to: ApplicationLifecycleState,
    approvals: RecordedApprovals,
    at: u64,
) -> Result<(), TenancyError> {
    registry.transition(TransitionApplication {
        application: app(application),
        to,
        reason: TransitionReason::new("routine").unwrap(),
        approvals,
        actor_role: ADMIN,
        now: UnixSeconds(at),
        reactivation_credential: None,
        reactivation_rotation_window: None,
    })
}

fn two_approvals() -> RecordedApprovals {
    RecordedApprovals::new(vec![
        crate::domain::ApprovalReference::new("approver-a").unwrap(),
        crate::domain::ApprovalReference::new("approver-b").unwrap(),
    ])
    .unwrap()
}

/// Drive an application all the way to active.
fn activate(registry: &mut ApplicationRegistry, application: &str, from: u64) {
    transition_to(
        registry,
        application,
        ApplicationLifecycleState::InReview,
        RecordedApprovals::none(),
        from,
    )
    .unwrap();
    transition_to(
        registry,
        application,
        ApplicationLifecycleState::Active,
        two_approvals(),
        from + 1,
    )
    .unwrap();
}

#[test]
fn an_application_registers_under_exactly_one_owning_tenant() {
    let registry = registry_with_one_application();
    let record = registry.application(&app("app-one")).unwrap();
    assert_eq!(record.owning_tenant(), &tenant_id("tenant-one"));
    assert_eq!(
        registry.lifecycle_state(&app("app-one")),
        Some(ApplicationLifecycleState::Proposed)
    );
}

#[test]
fn a_registered_application_can_never_be_moved_to_a_different_tenant() {
    let mut registry = registry_with_one_application();
    registry
        .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
        .unwrap();

    let error = registry
        .register_application(registration(
            "app-one",
            "tenant-two",
            "cred-two",
            "attempt-2",
        ))
        .unwrap_err();

    assert!(
        matches!(
            error,
            TenancyError::ApplicationTenantImmutable { ref owning_tenant, ref attempted_tenant, .. }
                if owning_tenant == &tenant_id("tenant-one")
                    && attempted_tenant == &tenant_id("tenant-two")
        ),
        "{error:?}"
    );
    assert_eq!(
        registry
            .application(&app("app-one"))
            .unwrap()
            .owning_tenant(),
        &tenant_id("tenant-one"),
        "the refused registration must not have moved the application"
    );
}

#[test]
fn a_tombstoned_identifier_is_never_reassigned() {
    let mut registry = registry_with_one_application();
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Decommissioning,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap();
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Tombstoned,
        RecordedApprovals::none(),
        3_001,
    )
    .unwrap();

    assert!(registry.is_reserved(&app("app-one")));
    assert!(
        registry.application(&app("app-one")).is_none(),
        "configuration is deleted; only the reservation remains"
    );

    let error = registry
        .register_application(registration(
            "app-one",
            "tenant-one",
            "cred-fresh",
            "attempt-9",
        ))
        .unwrap_err();
    assert!(
        matches!(error, TenancyError::IdentifierReserved { .. }),
        "{error:?}"
    );
}

#[test]
fn a_system_created_singleton_tenant_owns_exactly_one_application() {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(
            tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
            ADMIN,
        )
        .unwrap();
    registry
        .register_application(registration(
            "app-solo",
            "tenant-solo",
            "cred-solo",
            "attempt-1",
        ))
        .unwrap();

    let error = registry
        .register_application(registration(
            "app-second",
            "tenant-solo",
            "cred-second",
            "attempt-2",
        ))
        .unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::SingletonTenantAlreadyOwnsAnApplication { ref existing, .. }
                if existing == &app("app-solo")
        ),
        "{error:?}"
    );
}

#[test]
fn an_ordinary_tenant_may_own_more_than_one_application() {
    let mut registry = registry_with_one_application();
    registry
        .register_application(registration(
            "app-two",
            "tenant-one",
            "cred-two",
            "attempt-2",
        ))
        .unwrap();
    assert_eq!(registry.application_count(), 3);
}

/// The lifetime upper bound. Tombstoning clears the current-ownership entry, which used to
/// reopen the cardinality check and let a second application be installed over the
/// tenant's lifetime. The registry now remembers the tenancy happened and refuses forever.
#[test]
fn a_singleton_tenant_refuses_a_second_application_even_after_the_first_is_tombstoned() {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(
            tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
            ADMIN,
        )
        .unwrap();
    registry
        .register_application(registration(
            "app-solo",
            "tenant-solo",
            "cred-solo",
            "attempt-1",
        ))
        .unwrap();
    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        transition_to(&mut registry, "app-solo", to, RecordedApprovals::none(), at).unwrap();
    }

    let error = registry
        .register_application(registration(
            "app-second",
            "tenant-solo",
            "cred-second",
            "attempt-2",
        ))
        .unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::SingletonTenantAlreadyHeldItsApplication { ref held, .. }
                if held == &app("app-solo")
        ),
        "{error:?}"
    );
}

/// The lower bound, first direction: a snapshot is durable state, and sealing refuses
/// while a singleton tenant still awaits its one application.
#[test]
fn sealing_refuses_while_a_singleton_tenant_still_awaits_its_application() {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(
            tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
            ADMIN,
        )
        .unwrap();

    assert_eq!(
        registry.singleton_tenants_without_an_application(),
        vec![tenant_id("tenant-solo")],
        "the tenant exists; its application does not yet"
    );
    let error = registry.seal(&signer()).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::SingletonTenantAwaitingApplication { ref tenant }
                if tenant == &tenant_id("tenant-solo")
        ),
        "{error:?}"
    );
}

/// The lower bound, second direction: once the application is registered the transient is
/// over and sealing proceeds. A tombstoned application also ends it — the tenant held its
/// application, and the lifetime upper bound forbids a second.
#[test]
fn sealing_succeeds_once_the_singleton_tenants_application_is_registered() {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(
            tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
            ADMIN,
        )
        .unwrap();
    registry
        .register_application(registration(
            "app-solo",
            "tenant-solo",
            "cred-solo",
            "attempt-1",
        ))
        .unwrap();
    assert!(
        registry
            .singleton_tenants_without_an_application()
            .is_empty(),
        "the application arrived; nothing is waiting"
    );

    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer));
    assert!(
        restored.is_ok(),
        "the registry must not produce a snapshot it cannot restore: {:?}",
        restored.err()
    );
}

#[test]
fn registering_into_an_unknown_tenant_refuses() {
    let mut registry = registry_after_genesis();
    let error = registry
        .register_application(registration("app-one", "tenant-ghost", "cred-one", "a-1"))
        .unwrap_err();
    assert!(
        matches!(error, TenancyError::TenantNotFound { .. }),
        "{error:?}"
    );
}

#[test]
fn a_repeated_attempt_with_the_same_content_replays_instead_of_conflicting() {
    let mut registry = registry_with_one_application();
    let replayed = registry
        .register_application(registration(
            "app-one",
            "tenant-one",
            "cred-one",
            "attempt-1",
        ))
        .unwrap();
    assert_eq!(replayed, app("app-one"));
    assert_eq!(
        registry.application_count(),
        2,
        "replay creates nothing new"
    );
}

#[test]
fn the_same_attempt_with_different_content_refuses_rather_than_replaying() {
    let mut registry = registry_with_one_application();
    registry
        .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
        .unwrap();
    let error = registry
        .register_application(registration(
            "app-other",
            "tenant-two",
            "cred-other",
            "attempt-1",
        ))
        .unwrap_err();
    assert!(
        matches!(error, TenancyError::AttemptDigestMismatch { .. }),
        "{error:?}"
    );
}

#[test]
fn a_credential_reference_already_bound_elsewhere_leaves_no_half_registered_application() {
    let mut registry = registry_with_one_application();
    let error = registry
        .register_application(registration(
            "app-two",
            "tenant-one",
            "cred-one",
            "attempt-2",
        ))
        .unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::CredentialSharedAcrossApplications { .. }
        ),
        "{error:?}"
    );
    assert!(
        registry.application(&app("app-two")).is_none(),
        "the refused registration must have installed nothing"
    );
    assert!(registry.lifecycle_state(&app("app-two")).is_none());
    assert_eq!(registry.application_count(), 2);
}

#[test]
fn only_a_registry_administrator_may_register() {
    let mut registry = registry_after_genesis();
    for role in [
        RegistryRole::CommunityAuthority,
        RegistryRole::RecipientRelyingParty,
        RegistryRole::Payer,
        RegistryRole::ConstitutionalAuthority,
        RegistryRole::IntegrationServiceAccount,
    ] {
        let mut request = registration("app-one", "tenant-one", "cred-one", "attempt-1");
        request.actor_role = role;
        let error = registry.register_application(request).unwrap_err();
        assert!(
            matches!(error, TenancyError::RoleNotCompetent { presented, .. } if presented == role),
            "{role:?}: {error:?}"
        );
    }
}

#[test]
fn reactivation_mints_a_real_credential_epoch_rather_than_trusting_the_caller() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();

    // Without a credential reference there is nothing to mint, so the transition refuses.
    let error = transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Active,
        two_approvals(),
        3_020,
    )
    .unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::ReactivationRequiresNewCredentialEpoch { .. }
        ),
        "{error:?}"
    );
    assert_eq!(
        registry.lifecycle_state(&app("app-one")),
        Some(ApplicationLifecycleState::Suspended),
        "the refused reactivation must not have changed state"
    );

    registry
        .transition(TransitionApplication {
            application: app("app-one"),
            to: ApplicationLifecycleState::Active,
            reason: TransitionReason::new("reviewed").unwrap(),
            approvals: two_approvals(),
            actor_role: ADMIN,
            now: UnixSeconds(3_030),
            reactivation_credential: Some(cred("cred-rotated")),
            reactivation_rotation_window: None,
        })
        .unwrap();
    assert_eq!(
        registry.lifecycle_state(&app("app-one")),
        Some(ApplicationLifecycleState::Active)
    );
}

#[test]
fn an_active_application_resolves_and_reports_its_owning_tenant() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    let outcome = registry
        .resolve_application(
            &cred("cred-one"),
            Environment::Production,
            UnixSeconds(4_000),
        )
        .unwrap();
    match outcome {
        ResolutionOutcome::Resolved(context) => {
            assert_eq!(context.application(), &app("app-one"));
            assert_eq!(context.owning_tenant(), &tenant_id("tenant-one"));
            assert_eq!(context.credential_epoch(), CredentialEpoch(1));
            assert_eq!(context.quota_ceiling(QuotaClass::Mutation), 100);
        }
        other => panic!("expected Resolved, got {other:?}"),
    }
}

#[test]
fn each_lifecycle_state_resolves_to_its_own_outcome() {
    use ApplicationLifecycleState as State;
    let mut registry = registry_with_one_application();
    let resolve = |registry: &ApplicationRegistry| {
        registry.resolve_application(
            &cred("cred-one"),
            Environment::Production,
            UnixSeconds(4_000),
        )
    };
    assert!(matches!(
        resolve(&registry),
        Ok(ResolutionOutcome::NotYetServing { .. })
    ));
    transition_to(
        &mut registry,
        "app-one",
        State::InReview,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap();
    assert!(matches!(
        resolve(&registry),
        Ok(ResolutionOutcome::NotYetServing { .. })
    ));
    transition_to(
        &mut registry,
        "app-one",
        State::Active,
        two_approvals(),
        3_001,
    )
    .unwrap();
    assert!(matches!(
        resolve(&registry),
        Ok(ResolutionOutcome::Resolved(_))
    ));
    transition_to(
        &mut registry,
        "app-one",
        State::Restricted,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();
    assert!(matches!(
        resolve(&registry),
        Ok(ResolutionOutcome::Restricted(_))
    ));
    // Suspension revokes the active epoch, so rotate first: the original credential is
    // still inside its overlap window and keeps answering for the application.
    registry
        .credentials
        .mint(MintRequest {
            application: app("app-one"),
            environment: Environment::Production,
            reference: cred("cred-two"),
            created_at: UnixSeconds(3_015),
            expires_at: None,
            rotation_window: Some(
                RotationWindow::declare(UnixSeconds(3_015), UnixSeconds(9_000)).unwrap(),
            ),
        })
        .unwrap();
    transition_to(
        &mut registry,
        "app-one",
        State::Suspended,
        RecordedApprovals::none(),
        3_020,
    )
    .unwrap();
    assert!(matches!(
        resolve(&registry),
        Ok(ResolutionOutcome::Suspended { .. })
    ));
    transition_to(
        &mut registry,
        "app-one",
        State::Decommissioning,
        RecordedApprovals::none(),
        3_030,
    )
    .unwrap();
    assert!(matches!(
        resolve(&registry),
        Ok(ResolutionOutcome::Retiring { .. })
    ));
    transition_to(
        &mut registry,
        "app-one",
        State::Tombstoned,
        RecordedApprovals::none(),
        3_040,
    )
    .unwrap();
    assert!(matches!(
        resolve(&registry),
        Ok(ResolutionOutcome::Tombstoned { .. })
    ));
}

#[test]
fn a_tombstoned_identifier_counts_against_the_lifetime_application_capacity() {
    // Genesis holds the first identifier.
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(tenant("tenant-one", TenantKind::Ordinary), ADMIN)
        .unwrap();
    for index in 1..MAX_APPLICATION_IDENTIFIERS {
        registry
            .register_application(registration(
                &format!("app-{index}"),
                "tenant-one",
                &format!("cred-{index}"),
                &format!("attempt-{index}"),
            ))
            .unwrap();
    }
    // A retired identifier stays reserved, and so keeps counting.
    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        transition_to(&mut registry, "app-1", to, RecordedApprovals::none(), at).unwrap();
    }
    assert_eq!(
        registry.application_count(),
        MAX_APPLICATION_IDENTIFIERS - 1
    );
    let error = registry
        .register_application(registration(
            "app-overflow",
            "tenant-one",
            "cred-overflow",
            "attempt-overflow",
        ))
        .unwrap_err();
    assert_eq!(
        error,
        TenancyError::RegistryCapacityExhausted {
            what: "application identifiers",
            limit: MAX_APPLICATION_IDENTIFIERS,
        }
    );
    assert!(registry.application(&app("app-overflow")).is_none());
    assert!(!registry.attempts.contains_key(&attempt("attempt-overflow")));
    assert_eq!(
        registry.credentials.application_count(),
        MAX_APPLICATION_IDENTIFIERS
    );
    // A registry at capacity is an ordinary sealed state.
    let sealed = registry.seal(&signer()).unwrap();
    ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer())).unwrap();
}

#[test]
fn the_attempt_digest_bytes_are_pinned() {
    // Computed independently: sha256 over each field as a u64 big-endian length then its
    // bytes. The digests sit in sealed registries, so their bytes must never drift.
    assert_eq!(
        digest_of(["register-application", "app-one", "tenant-one"]),
        "sha256:4a44e00381d20d0fa7f99a6210d282bef1e4000606bc925d8edf3d3565f7b529"
    );
}

#[test]
fn an_application_registered_in_one_environment_never_resolves_for_another() {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(tenant("tenant-one", TenantKind::Ordinary), ADMIN)
        .unwrap();
    registry
        .register_application(RegisterApplication {
            record: record_with("app-staging", "tenant-one", Environment::Staging, None),
            attempt: attempt("attempt-1"),
            credential: cred("cred-staging"),
            credential_expires_at: None,
            now: UnixSeconds(2_000),
            actor_role: ADMIN,
        })
        .unwrap();
    activate(&mut registry, "app-staging", 3_000);

    let error = registry
        .resolve_application(
            &cred("cred-staging"),
            Environment::Production,
            UnixSeconds(4_000),
        )
        .unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::EnvironmentMismatch { registered, attempted, .. }
                if registered == Environment::Staging && attempted == Environment::Production
        ),
        "{error:?}"
    );
}

#[test]
fn an_unbound_credential_reference_resolves_to_nothing() {
    let registry = registry_with_one_application();
    let error = registry
        .resolve_application(
            &cred("cred-never-issued"),
            Environment::Production,
            UnixSeconds(4_000),
        )
        .unwrap_err();
    assert!(
        matches!(error, TenancyError::CredentialReferenceUnknown { ref reference }
            if reference == "cred-never-issued"),
        "an unbound reference must not be reported against an invented application: {error:?}"
    );
}

#[test]
fn a_successor_requires_a_retired_predecessor() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);

    let error = registry
        .register_successor(
            app("app-one"),
            RegisterApplication {
                record: record_with(
                    "app-successor",
                    "tenant-one",
                    Environment::Production,
                    Some(app("app-one")),
                ),
                attempt: attempt("attempt-succ"),
                credential: cred("cred-successor"),
                credential_expires_at: None,
                now: UnixSeconds(5_000),
                actor_role: ADMIN,
            },
        )
        .unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::SuccessorRequiresRetiredPredecessor { state, .. }
                if state == ApplicationLifecycleState::Active
        ),
        "{error:?}"
    );
}

#[test]
fn a_tenant_change_registers_a_successor_under_the_new_tenant_and_leaves_the_old_owner_intact() {
    let mut registry = registry_with_one_application();
    registry
        .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
        .unwrap();
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Decommissioning,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap();

    let successor = registry
        .register_successor(
            app("app-one"),
            RegisterApplication {
                record: record_with(
                    "app-successor",
                    "tenant-two",
                    Environment::Production,
                    Some(app("app-one")),
                ),
                attempt: attempt("attempt-succ"),
                credential: cred("cred-successor"),
                credential_expires_at: None,
                now: UnixSeconds(5_000),
                actor_role: ADMIN,
            },
        )
        .unwrap();

    assert_eq!(successor, app("app-successor"));
    assert_eq!(
        registry
            .application(&app("app-successor"))
            .unwrap()
            .owning_tenant(),
        &tenant_id("tenant-two")
    );
    assert_eq!(
        registry
            .application(&app("app-one"))
            .unwrap()
            .owning_tenant(),
        &tenant_id("tenant-one"),
        "the predecessor's ownership is untouched; it was never moved"
    );
}

#[test]
fn a_successor_may_not_reuse_the_predecessors_identifier() {
    let mut registry = registry_with_one_application();
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Decommissioning,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap();

    let error = registry
        .register_successor(
            app("app-one"),
            RegisterApplication {
                record: record_with(
                    "app-one",
                    "tenant-one",
                    Environment::Production,
                    Some(app("app-one")),
                ),
                attempt: attempt("attempt-succ"),
                credential: cred("cred-successor"),
                credential_expires_at: None,
                now: UnixSeconds(5_000),
                actor_role: ADMIN,
            },
        )
        .unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::SuccessorMustNotReusePredecessorMaterial { what, .. }
                if what == "identifier"
        ),
        "{error:?}"
    );
}

#[test]
fn a_successor_that_does_not_name_its_predecessor_is_refused() {
    let mut registry = registry_with_one_application();
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Decommissioning,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap();

    let error = registry
        .register_successor(
            app("app-one"),
            RegisterApplication {
                record: record_with("app-successor", "tenant-one", Environment::Production, None),
                attempt: attempt("attempt-succ"),
                credential: cred("cred-successor"),
                credential_expires_at: None,
                now: UnixSeconds(5_000),
                actor_role: ADMIN,
            },
        )
        .unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::SuccessorMustNotReusePredecessorMaterial { what, .. }
                if what.contains("provenance")
        ),
        "{error:?}"
    );
}

#[test]
fn a_successor_may_not_reuse_the_predecessors_credential_reference() {
    let mut registry = registry_with_one_application();
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Decommissioning,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap();

    let error = registry
        .register_successor(
            app("app-one"),
            RegisterApplication {
                record: record_with(
                    "app-successor",
                    "tenant-one",
                    Environment::Production,
                    Some(app("app-one")),
                ),
                attempt: attempt("attempt-succ"),
                credential: cred("cred-one"),
                credential_expires_at: None,
                now: UnixSeconds(5_000),
                actor_role: ADMIN,
            },
        )
        .unwrap_err();
    // The succession guard itself must refuse, not the credential ledger downstream. The
    // earlier version asserted the ledger's error, so it would have passed with the
    // succession guard deleted — and that guard is what still applies once the predecessor
    // is tombstoned and its record is gone.
    assert!(
        matches!(
            error,
            TenancyError::SuccessorMustNotReusePredecessorMaterial { what, .. }
                if what.contains("credential reference")
        ),
        "{error:?}"
    );
}

#[test]
fn suspension_revokes_the_live_credential_so_it_stops_authenticating() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    assert!(matches!(
        registry
            .resolve_application(
                &cred("cred-one"),
                Environment::Production,
                UnixSeconds(4_000)
            )
            .unwrap(),
        ResolutionOutcome::Resolved(_)
    ));

    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();

    let error = registry
        .resolve_application(
            &cred("cred-one"),
            Environment::Production,
            UnixSeconds(4_000),
        )
        .unwrap_err();
    assert!(
        matches!(error, TenancyError::NoActiveCredential { .. }),
        "a suspended application's credential must stop authenticating: {error:?}"
    );
}

#[test]
fn a_credential_revoked_by_suspension_never_authenticates_again_after_reactivation() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();
    registry
        .transition(TransitionApplication {
            application: app("app-one"),
            to: ApplicationLifecycleState::Active,
            reason: TransitionReason::new("reviewed").unwrap(),
            approvals: two_approvals(),
            actor_role: ADMIN,
            now: UnixSeconds(3_030),
            reactivation_credential: Some(cred("cred-rotated")),
            reactivation_rotation_window: None,
        })
        .unwrap();

    assert!(
        registry
            .resolve_application(
                &cred("cred-one"),
                Environment::Production,
                UnixSeconds(4_000)
            )
            .is_err(),
        "the pre-suspension credential is revoked, and revocation is final"
    );
    assert!(matches!(
        registry
            .resolve_application(
                &cred("cred-rotated"),
                Environment::Production,
                UnixSeconds(4_000)
            )
            .unwrap(),
        ResolutionOutcome::Resolved(_)
    ));
}

#[test]
fn transitioning_an_unknown_application_refuses() {
    let mut registry = registry_after_genesis();
    let error = transition_to(
        &mut registry,
        "app-ghost",
        ApplicationLifecycleState::InReview,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap_err();
    assert!(
        matches!(error, TenancyError::ApplicationNotFound { .. }),
        "{error:?}"
    );
}

// -- sealing ---------------------------------------------------------------------

fn signer() -> crate::snapshot::RegistrySnapshotSigner {
    crate::snapshot::RegistrySnapshotSigner::from_custody_secret([7u8; 32])
}

fn verifying(
    signer: &crate::snapshot::RegistrySnapshotSigner,
) -> crate::snapshot::RegistrySnapshotVerifyingKey {
    crate::snapshot::RegistrySnapshotVerifyingKey::from_configured_hex(
        &signer.verification_key_hex(),
    )
    .unwrap()
}

/// The headline guarantee the readiness row needs: a tombstone is not a runtime convenience.
#[test]
fn tombstones_survive_restore_and_a_restored_registry_still_refuses_to_reassign_them() {
    let mut registry = registry_with_one_application();
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Decommissioning,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap();
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Tombstoned,
        RecordedApprovals::none(),
        3_001,
    )
    .unwrap();

    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let mut restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();

    assert!(restored.is_reserved(&app("app-one")));
    let error = restored
        .register_application(registration(
            "app-one",
            "tenant-one",
            "cred-fresh",
            "attempt-after-restore",
        ))
        .unwrap_err();
    assert!(
        matches!(error, TenancyError::IdentifierReserved { .. }),
        "a restored tombstone must still reserve its identifier: {error:?}"
    );
}

#[test]
fn a_sealed_registry_round_trips_its_records_and_owning_tenants() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();

    assert_eq!(restored.application_count(), registry.application_count());
    assert_eq!(restored.tenant_count(), registry.tenant_count());
    assert_eq!(
        restored
            .application(&app("app-one"))
            .unwrap()
            .owning_tenant(),
        &tenant_id("tenant-one")
    );
    assert_eq!(
        restored.lifecycle_state(&app("app-one")),
        Some(ApplicationLifecycleState::Active)
    );
    // Sealing is deterministic, so a restored registry re-seals to the same bytes.
    assert_eq!(restored.seal(&signer).unwrap(), sealed);
}

#[test]
fn a_restored_registry_still_authenticates_the_credential_it_was_sealed_with() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();

    assert!(matches!(
        restored
            .resolve_application(
                &cred("cred-one"),
                Environment::Production,
                UnixSeconds(4_000)
            )
            .unwrap(),
        ResolutionOutcome::Resolved(_)
    ));
}

#[test]
fn a_tampered_sealed_registry_refuses() {
    let registry = registry_with_one_application();
    let signer = signer();
    let mut sealed = registry.seal(&signer).unwrap();
    sealed.snapshot[10] ^= 0x01;
    let error = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap_err();
    assert!(
        matches!(error, TenancyError::SnapshotSignatureInvalid { .. }),
        "{error:?}"
    );
}

#[test]
fn a_sealed_registry_signed_by_a_different_key_refuses() {
    let registry = registry_with_one_application();
    let sealed = registry.seal(&signer()).unwrap();
    let foreign = crate::snapshot::RegistrySnapshotSigner::from_custody_secret([8u8; 32]);
    let error = ApplicationRegistry::restore_sealed(&sealed, &verifying(&foreign)).unwrap_err();
    assert!(
        matches!(error, TenancyError::SnapshotSignatureInvalid { .. }),
        "{error:?}"
    );
}

#[test]
fn a_sealed_registry_with_no_signature_refuses_before_verification() {
    let registry = registry_with_one_application();
    let mut sealed = registry.seal(&signer()).unwrap();
    sealed.signature_hex = String::new();
    let error = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer())).unwrap_err();
    assert!(
        matches!(error, TenancyError::SnapshotSignatureInvalid { ref detail } if detail.contains("missing")),
        "{error:?}"
    );
}

/// A correctly signed but internally impossible snapshot. Signature alone is not enough.
#[test]
fn a_correctly_signed_snapshot_whose_application_names_an_absent_tenant_refuses() {
    let registry = registry_with_one_application();
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();

    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    document["tenants"]
        .as_object_mut()
        .unwrap()
        .remove("tenant-one");
    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };

    let error = ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("owning tenant")
        ),
        "{error:?}"
    );
}

/// A map key that disagrees with the record it holds is the immutable-owner rule undone:
/// two keys can then name one application under two different tenants.
/// A forged former owner restores and then defeats the same-tenant successor check, which
/// reads exactly this map. Checking only that the key is present was not enough.
#[test]
fn a_correctly_signed_snapshot_with_a_forged_former_tenant_refuses() {
    let mut registry = registry_with_one_application();
    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
    }
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();

    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    document["tombstoned_tenant"]["app-one"] = serde_json::json!("tenant-invented");
    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };

    let error = ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("does not hold")
        ),
        "{error:?}"
    );
}

/// A serving application with every epoch revoked is not reachable: only suspension
/// revokes, and suspension is not a serving state.
#[test]
fn a_correctly_signed_snapshot_with_a_serving_application_and_no_active_credential_refuses() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();

    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    for epoch in document["credentials"]["epochs"]["app-one"]
        .as_object_mut()
        .into_iter()
        .flat_map(|epochs| epochs.values_mut())
    {
        epoch["state"] = serde_json::json!("revoked");
    }
    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };

    let error = ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("no active credential")
        ),
        "{error:?}"
    );
}

#[test]
fn a_correctly_signed_snapshot_whose_map_key_disagrees_with_its_record_refuses() {
    let registry = registry_with_one_application();
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();

    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    // Move the record under a different key, leaving the record naming `app-one`.
    let record = document["applications"]["app-one"].clone();
    document["applications"]
        .as_object_mut()
        .unwrap()
        .remove("app-one");
    document["applications"]["app-alias"] = record;
    // The history is made consistent with the alias key, so the ONLY thing wrong with this
    // snapshot is that the application record disagrees with the key holding it. Leaving
    // the history inconsistent too would let the history check catch this, and the record
    // key guard would go untested.
    let mut history = document["histories"]["app-one"].clone();
    history["application"] = serde_json::json!("app-alias");
    for transition in history["transitions"].as_array_mut().into_iter().flatten() {
        transition["application"] = serde_json::json!("app-alias");
    }
    document["histories"]
        .as_object_mut()
        .unwrap()
        .remove("app-one");
    document["histories"]["app-alias"] = history;

    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };

    let error = ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("naming") || detail.contains("belongs to")
        ),
        "{error:?}"
    );
}

#[test]
fn a_correctly_signed_snapshot_listing_one_application_as_both_live_and_tombstoned_refuses() {
    let registry = registry_with_one_application();
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();

    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    document["tombstones"] = serde_json::json!(["app-one"]);
    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };

    let error = ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("both live and tombstoned")
        ),
        "{error:?}"
    );
}

#[test]
fn a_correctly_signed_snapshot_whose_singleton_tenant_owns_two_applications_refuses() {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(
            tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
            ADMIN,
        )
        .unwrap();
    registry
        .register_application(registration(
            "app-solo",
            "tenant-solo",
            "cred-solo",
            "attempt-1",
        ))
        .unwrap();

    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();

    // Clone the one application under a second identifier, still owned by the singleton.
    let mut second = document["applications"]["app-solo"].clone();
    second["application"] = serde_json::json!("app-second");
    document["applications"]["app-second"] = second;
    let mut history = document["histories"]["app-solo"].clone();
    history["application"] = serde_json::json!("app-second");
    for transition in history["transitions"].as_array_mut().into_iter().flatten() {
        transition["application"] = serde_json::json!("app-second");
    }
    document["histories"]["app-second"] = history;

    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };

    let error = ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("singleton")
        ),
        "{error:?}"
    );
}

/// The lifetime shape: a document claiming a singleton tenant held one application while
/// it owns a different one describes two applications over one lifetime — unreachable
/// through registration, which refuses a second application for a tenant that ever held
/// one. Restore refuses it.
#[test]
fn a_correctly_signed_snapshot_claiming_a_singleton_tenant_held_two_applications_refuses() {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(
            tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
            ADMIN,
        )
        .unwrap();
    registry
        .register_application(registration(
            "app-solo",
            "tenant-solo",
            "cred-solo",
            "attempt-1",
        ))
        .unwrap();

    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();

    // The tenant owns app-solo now; claim it ALSO held a different application earlier.
    document["singleton_ever_owned"] = serde_json::json!({ "tenant-solo": "app-other" });

    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };

    let error = ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("two applications over one lifetime")
        ),
        "{error:?}"
    );
}

/// A signed snapshot must include its lifetime ledger, even when that ledger is empty.
#[test]
fn a_snapshot_without_the_singleton_lifetime_field_refuses() {
    let registry = registry_with_one_application();
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    document
        .as_object_mut()
        .unwrap()
        .remove("singleton_ever_owned");
    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));
}

// -- refused commands must plant nothing ---------------------------------------

/// A suspended application, ready for a reactivation attempt.
fn suspended_registry() -> ApplicationRegistry {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();
    registry
}

fn reactivate(
    registry: &mut ApplicationRegistry,
    role: RegistryRole,
    approvals: RecordedApprovals,
    credential: &str,
    at: u64,
) -> Result<(), TenancyError> {
    registry.transition(TransitionApplication {
        application: app("app-one"),
        to: ApplicationLifecycleState::Active,
        reason: TransitionReason::new("reviewed").unwrap(),
        approvals,
        actor_role: role,
        now: UnixSeconds(at),
        reactivation_credential: Some(cred(credential)),
        reactivation_rotation_window: None,
    })
}

/// The reported attack, through the ordinary typed path: an administrator whose approvals
/// are insufficient. No role forgery is needed to reach it.
#[test]
fn a_reactivation_refused_for_missing_approvals_plants_no_credential() {
    let mut registry = suspended_registry();

    let error = reactivate(
        &mut registry,
        ADMIN,
        RecordedApprovals::none(),
        "cred-planted",
        3_020,
    )
    .unwrap_err();
    assert!(
        matches!(error, TenancyError::TransitionRequiresApprovals { .. }),
        "{error:?}"
    );

    // The refused attempt must have minted nothing. If it had, a later legitimate
    // reactivation would rotate the planted reference out through a window in which it
    // authenticates.
    assert!(
        registry
            .resolve_application(
                &cred("cred-planted"),
                Environment::Production,
                UnixSeconds(4_000)
            )
            .is_err(),
        "a refused reactivation must leave no credential behind"
    );
}

#[test]
fn a_reactivation_refused_for_an_incompetent_role_plants_no_credential() {
    let mut registry = suspended_registry();

    let error = reactivate(
        &mut registry,
        RegistryRole::Payer,
        two_approvals(),
        "cred-planted",
        3_020,
    )
    .unwrap_err();
    assert!(
        matches!(error, TenancyError::RoleNotCompetent { .. }),
        "{error:?}"
    );
    assert!(
        registry
            .resolve_application(
                &cred("cred-planted"),
                Environment::Production,
                UnixSeconds(4_000)
            )
            .is_err()
    );
}

/// The end-to-end shape of the original attack: plant, then let a legitimate reactivation
/// detonate it. With the mint gated, the planted reference never exists to be rotated out.
#[test]
fn a_credential_from_a_refused_reactivation_never_becomes_usable_later() {
    let mut registry = suspended_registry();
    let _ = reactivate(
        &mut registry,
        ADMIN,
        RecordedApprovals::none(),
        "cred-planted",
        3_020,
    );

    // A legitimate reactivation now happens.
    reactivate(
        &mut registry,
        ADMIN,
        two_approvals(),
        "cred-legitimate",
        3_030,
    )
    .unwrap();
    assert_eq!(
        registry.lifecycle_state(&app("app-one")),
        Some(ApplicationLifecycleState::Active)
    );

    // The legitimate credential works; the planted one was never minted.
    assert!(matches!(
        registry
            .resolve_application(
                &cred("cred-legitimate"),
                Environment::Production,
                UnixSeconds(4_000)
            )
            .unwrap(),
        ResolutionOutcome::Resolved(_)
    ));
    assert!(
        registry
            .resolve_application(
                &cred("cred-planted"),
                Environment::Production,
                UnixSeconds(4_000)
            )
            .is_err(),
        "the planted reference must not authenticate during the rotation window"
    );
}

/// Tombstoning a singleton tenant's application used to leave its ownership entry behind,
/// producing a signed snapshot the registry's own restore refuses.
#[test]
fn tombstoning_a_singleton_tenants_application_leaves_a_restorable_snapshot() {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(
            tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
            ADMIN,
        )
        .unwrap();
    registry
        .register_application(registration(
            "app-solo",
            "tenant-solo",
            "cred-solo",
            "attempt-1",
        ))
        .unwrap();

    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        registry
            .transition(TransitionApplication {
                application: app("app-solo"),
                to,
                reason: TransitionReason::new("routine").unwrap(),
                approvals: RecordedApprovals::none(),
                actor_role: ADMIN,
                now: UnixSeconds(at),
                reactivation_credential: None,
                reactivation_rotation_window: None,
            })
            .unwrap();
    }

    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer));
    assert!(
        restored.is_ok(),
        "the registry must not produce a snapshot it cannot restore: {:?}",
        restored.err()
    );
    assert!(restored.unwrap().is_reserved(&app("app-solo")));
}

/// Every state an application can legally reach, sealed and restored at each step.
///
/// Finding 8 was a legal sequence producing a snapshot the registry's own restore rejected.
/// Restore now also enforces record/history lifecycle agreement, which is a second chance
/// for the same class of bug — so this walks the whole lifecycle rather than reasoning
/// about it.
#[test]
fn every_reachable_lifecycle_state_seals_into_a_restorable_snapshot() {
    let signer = signer();
    let mut registry = registry_with_one_application();

    let steps: Vec<(ApplicationLifecycleState, RecordedApprovals, u64)> = vec![
        (
            ApplicationLifecycleState::InReview,
            RecordedApprovals::none(),
            3_000,
        ),
        (ApplicationLifecycleState::Active, two_approvals(), 3_001),
        (
            ApplicationLifecycleState::Restricted,
            RecordedApprovals::none(),
            3_002,
        ),
        (ApplicationLifecycleState::Active, two_approvals(), 3_003),
        (
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_004,
        ),
        (
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_006,
        ),
        (
            ApplicationLifecycleState::Tombstoned,
            RecordedApprovals::none(),
            3_007,
        ),
    ];

    // The starting state must round trip too.
    ApplicationRegistry::restore_sealed(&registry.seal(&signer).unwrap(), &verifying(&signer))
        .unwrap();

    for (to, approvals, at) in steps {
        transition_to(&mut registry, "app-one", to, approvals, at).unwrap();
        let sealed = registry.seal(&signer).unwrap();
        let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer));
        assert!(
            restored.is_ok(),
            "state {to} sealed into a snapshot restore rejects: {:?}",
            restored.err()
        );
        let restored = restored.unwrap();
        assert_eq!(
            restored.lifecycle_state(&app("app-one")),
            Some(to),
            "state {to} did not survive the round trip"
        );
    }
}

/// The same-tenant check used to read the predecessor's live record, so tombstoning — the
/// exact stage the credential check was moved to survive — silently switched it off.
#[test]
fn a_same_tenant_succession_is_refused_even_after_the_predecessor_is_tombstoned() {
    let mut registry = registry_with_one_application();
    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
    }
    assert!(
        registry.application(&app("app-one")).is_none(),
        "record is gone"
    );

    let error = registry
        .register_successor(
            app("app-one"),
            RegisterApplication {
                record: record_with(
                    "app-successor",
                    "tenant-one",
                    Environment::Production,
                    Some(app("app-one")),
                ),
                attempt: attempt("attempt-succ"),
                credential: cred("cred-successor"),
                credential_expires_at: None,
                now: UnixSeconds(5_000),
                actor_role: ADMIN,
            },
        )
        .unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::SuccessorMustNotReusePredecessorMaterial { what, .. }
                if what.contains("owning tenant")
        ),
        "{error:?}"
    );
}

/// Succession has checks; ordinary registration must not be a way around them.
#[test]
fn ordinary_registration_refuses_a_record_carrying_a_provenance_link() {
    let mut registry = registry_with_one_application();
    let mut request = registration("app-two", "tenant-one", "cred-two", "attempt-2");
    request.record = record_with(
        "app-two",
        "tenant-one",
        Environment::Production,
        Some(app("app-one")),
    );

    let error = registry.register_application(request).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RecordMalformed {
                field: "predecessor",
                ..
            }
        ),
        "a caller must not claim provenance while skipping succession: {error:?}"
    );
}

#[test]
fn registering_a_duplicate_tenant_refuses() {
    let mut registry = registry_with_one_application();
    let error = registry
        .register_tenant(tenant("tenant-one", TenantKind::Ordinary), ADMIN)
        .unwrap_err();
    assert!(
        matches!(error, TenancyError::TenantAlreadyExists { .. }),
        "{error:?}"
    );
}

// -- guarantee probes ------------------------------------------------------------------
//
// Each probe performs a forbidden act and then asserts the resulting state — never WHICH
// error came back. Most probes read domain state directly. The restore probes below are
// absence probes: `restore_sealed` constructs a fresh registry, so the forbidden state's
// absence IS "no registry exists", and they assert that absence through the call's outcome
// without ever reading the error's identity. The singleton-lifetime probe does the same for
// its seal half: a refused seal produces no snapshot, and Err IS that absence.
// `scripts/falsify_guards.py` reruns them with guards disabled: a probe that stays green
// under a mutation proves the mutated line does not carry the guarantee, whatever its error
// message claims. Error variants are error-message contracts and are proved by the ordinary
// tests above, not here.

/// The same attack after a suspension, which revokes the live credential.
///
/// The unsuspended probe below is refused by the credential ledger even with both
/// ownership guards gone, which made those guards look individually redundant. They are
/// not: revoke the credential first and the ledger has nothing to object to, so the two
/// guards are all that stand between the identifier and a new owner.
#[test]
fn probe_a_move_attempt_after_suspension_leaves_the_original_tenant() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();
    registry
        .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
        .unwrap();

    // The attack. Its outcome is ignored; only the state afterwards matters.
    let _ = registry.register_application(registration(
        "app-one",
        "tenant-two",
        "cred-fresh",
        "attempt-move",
    ));

    assert_eq!(
        registry
            .application(&app("app-one"))
            .unwrap()
            .owning_tenant(),
        &tenant_id("tenant-one"),
        "a suspended application must still belong to the tenant that registered it"
    );
}

#[test]
fn probe_a_move_attempt_leaves_the_application_with_its_original_tenant() {
    let mut registry = registry_with_one_application();
    registry
        .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
        .unwrap();

    // The attack: re-register app-one under tenant-two. The outcome is deliberately
    // ignored; only the state afterwards matters.
    let _ = registry.register_application(registration(
        "app-one",
        "tenant-two",
        "cred-two",
        "attempt-2",
    ));

    assert_eq!(
        registry
            .application(&app("app-one"))
            .unwrap()
            .owning_tenant(),
        &tenant_id("tenant-one"),
        "the application must still belong to the tenant that registered it"
    );
}

/// The lifecycle detour through Suspended is load-bearing: suspension revokes the old
/// credential epoch, so the re-registration's mint has no active epoch to stumble over and
/// only the tombstone reservation stands between the identifier and reassignment.
#[test]
fn probe_a_reregistration_attempt_leaves_a_tombstoned_identifier_unassigned() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    for (to, at) in [
        (ApplicationLifecycleState::Suspended, 3_010),
        (ApplicationLifecycleState::Decommissioning, 3_020),
        (ApplicationLifecycleState::Tombstoned, 3_021),
    ] {
        transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
    }

    let _ = registry.register_application(registration(
        "app-one",
        "tenant-one",
        "cred-fresh",
        "attempt-9",
    ));

    assert!(
        registry.application(&app("app-one")).is_none(),
        "a tombstoned identifier must hold no record"
    );
    assert!(registry.is_reserved(&app("app-one")));
}

#[test]
fn probe_a_presuspension_credential_never_serves_again() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();

    // The attack: a reactivation that declares a rotation window. If suspension had not
    // revoked the old epoch, the mint would rotate it out and it would keep serving
    // through the window.
    let _ = registry.transition(TransitionApplication {
        application: app("app-one"),
        to: ApplicationLifecycleState::Active,
        reason: TransitionReason::new("reviewed").unwrap(),
        approvals: two_approvals(),
        actor_role: ADMIN,
        now: UnixSeconds(3_030),
        reactivation_credential: Some(cred("cred-rotated")),
        reactivation_rotation_window: Some(
            crate::credential::RotationWindow::declare(UnixSeconds(3_000), UnixSeconds(4_000))
                .unwrap(),
        ),
    });

    assert!(
        !matches!(
            registry.resolve_application(
                &cred("cred-one"),
                Environment::Production,
                UnixSeconds(3_040)
            ),
            Ok(ResolutionOutcome::Resolved(_) | ResolutionOutcome::Restricted(_))
        ),
        "the pre-suspension credential must never serve traffic again"
    );
}

#[test]
fn probe_a_tombstoned_predecessor_gets_no_same_tenant_successor() {
    let mut registry = registry_with_one_application();
    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
    }

    let _ = registry.register_successor(
        app("app-one"),
        RegisterApplication {
            record: record_with(
                "app-successor",
                "tenant-one",
                Environment::Production,
                Some(app("app-one")),
            ),
            attempt: attempt("attempt-succ"),
            credential: cred("cred-successor"),
            credential_expires_at: None,
            now: UnixSeconds(5_000),
            actor_role: ADMIN,
        },
    );

    assert!(
        registry.application(&app("app-successor")).is_none(),
        "a successor under the predecessor's own tenant must not exist"
    );
}

#[test]
fn probe_ordinary_registration_installs_no_record_with_a_provenance_link() {
    let mut registry = registry_with_one_application();
    let mut request = registration("app-two", "tenant-one", "cred-two", "attempt-2");
    request.record = record_with(
        "app-two",
        "tenant-one",
        Environment::Production,
        Some(app("app-one")),
    );

    let _ = registry.register_application(request);

    assert!(
        registry.application(&app("app-two")).is_none(),
        "a record carrying an unvalidated provenance link must not be installed"
    );
}

#[test]
fn probe_a_refused_reactivation_binds_no_credential_reference() {
    let mut registry = suspended_registry();

    let _ = reactivate(
        &mut registry,
        ADMIN,
        RecordedApprovals::none(),
        "cred-planted",
        3_020,
    );

    assert_eq!(
        registry.lifecycle_state(&app("app-one")),
        Some(ApplicationLifecycleState::Suspended),
        "the refused reactivation must not have changed state"
    );
    // Direct ledger state — the same fact `resolve_application` would walk to — rather than
    // the resolution call's outcome: the planted reference must be bound to nothing.
    assert!(
        registry
            .credentials
            .binding(&cred("cred-planted"))
            .is_none(),
        "the planted reference must be bound to nothing"
    );
}

/// Absence probe: `restore_sealed` constructs a fresh registry, so the forbidden state's
/// absence IS "no registry exists". The probe reads that absence from the call's outcome
/// and never reads which error refused.
#[test]
fn probe_a_snapshot_signed_by_a_foreign_key_never_becomes_a_registry() {
    let registry = registry_with_one_application();
    let foreign = crate::snapshot::RegistrySnapshotSigner::from_custody_secret([9u8; 32]);
    let sealed = registry.seal(&foreign).unwrap();

    assert!(
        ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer())).is_err(),
        "bytes the configured key never signed must not become a live registry"
    );
}

/// Everything except the record's own `application` field is aliased consistently — the
/// history, the credential epochs, the reference bindings — so the record/key disagreement
/// is the ONLY defect, and the guard that compares them is the only line that can refuse.
///
/// Absence probe: the forbidden state's absence IS "no registry exists", read from the
/// call's outcome; which error refused is never read.
#[test]
fn probe_a_snapshot_with_a_disagreeing_map_key_never_becomes_a_registry() {
    let registry = registry_with_one_application();
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();

    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    let record = document["applications"]["app-one"].clone();
    document["applications"]
        .as_object_mut()
        .unwrap()
        .remove("app-one");
    document["applications"]["app-alias"] = record;
    let mut history = document["histories"]["app-one"].clone();
    history["application"] = serde_json::json!("app-alias");
    for transition in history["transitions"].as_array_mut().into_iter().flatten() {
        transition["application"] = serde_json::json!("app-alias");
    }
    document["histories"]
        .as_object_mut()
        .unwrap()
        .remove("app-one");
    document["histories"]["app-alias"] = history;
    let mut epochs = document["credentials"]["epochs"]["app-one"].clone();
    for epoch in epochs
        .as_object_mut()
        .into_iter()
        .flat_map(|map| map.values_mut())
    {
        epoch["application"] = serde_json::json!("app-alias");
    }
    document["credentials"]["epochs"]
        .as_object_mut()
        .unwrap()
        .remove("app-one");
    document["credentials"]["epochs"]["app-alias"] = epochs;
    for binding in document["credentials"]["bindings"]
        .as_object_mut()
        .into_iter()
        .flat_map(|map| map.values_mut())
    {
        if binding["application"] == serde_json::json!("app-one") {
            binding["application"] = serde_json::json!("app-alias");
        }
    }
    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };

    assert!(
        ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).is_err(),
        "a snapshot whose map key disagrees with its record must not become a registry"
    );
}

/// Absence probe: the forbidden state's absence IS "no registry exists", read from the
/// call's outcome; which error refused is never read.
#[test]
fn probe_a_snapshot_with_a_forged_former_tenant_never_becomes_a_registry() {
    let mut registry = registry_with_one_application();
    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
    }
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();

    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    document["tombstoned_tenant"]["app-one"] = serde_json::json!("tenant-invented");
    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };

    assert!(
        ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).is_err(),
        "a snapshot recording a former tenant it does not hold must not become a registry"
    );
}

/// Absence probe: the forbidden state's absence IS "no registry exists", read from the
/// call's outcome; which error refused is never read.
#[test]
fn probe_a_snapshot_with_a_serving_app_and_no_active_credential_never_becomes_a_registry() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();

    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    for epoch in document["credentials"]["epochs"]["app-one"]
        .as_object_mut()
        .into_iter()
        .flat_map(|epochs| epochs.values_mut())
    {
        epoch["state"] = serde_json::json!("revoked");
    }
    let bytes = serde_json::to_vec(&document).unwrap();
    let resealed = SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    };

    assert!(
        ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).is_err(),
        "a serving application with no active credential must not restore"
    );
}

/// The singleton "exactly one application" bound, attacked on all three enforcement
/// points in one probe.
///
/// Upper bound, over the tenant's lifetime: tombstone the singleton's application and
/// attempt a second registration under it. The registry must still hold exactly the
/// original application — resolvable, as tombstoned — and no record for the second.
///
/// Restart bound, the same upper bound across the persistence boundary: seal the
/// tombstoned state, rehydrate a fresh registry from the sealed bytes, and attempt the
/// second registration AGAIN against the restored registry. The refusal must come from
/// the persisted lifetime record, not from anything still in memory: the restored
/// registry must hold no second application and still resolve exactly the original.
///
/// Lower bound, at the persistence boundary: a singleton tenant that never received its
/// application must yield no snapshot at all. This half is an absence probe: a refused
/// seal constructs nothing, so reading the call's Err IS asserting the snapshot's
/// absence; which error refused is never read.
#[test]
fn probe_singleton_tenants_get_exactly_one_application_over_their_lifetime() {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(
            tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
            ADMIN,
        )
        .unwrap();
    registry
        .register_application(registration(
            "app-solo",
            "tenant-solo",
            "cred-solo",
            "attempt-1",
        ))
        .unwrap();
    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        transition_to(&mut registry, "app-solo", to, RecordedApprovals::none(), at).unwrap();
    }

    // Attack the upper bound: a second application over the tenant's lifetime. Its
    // outcome is ignored; only the state afterwards matters.
    let _ = registry.register_application(registration(
        "app-second",
        "tenant-solo",
        "cred-second",
        "attempt-2",
    ));

    assert!(
        registry.application(&app("app-second")).is_none(),
        "a second application must not be installed over the tenant's lifetime"
    );
    assert!(
        matches!(
            registry.resolve_application(
                &cred("cred-solo"),
                Environment::Production,
                UnixSeconds(4_000)
            ),
            Ok(ResolutionOutcome::Tombstoned { application })
                if application == app("app-solo")
        ),
        "the registry must still resolve exactly the original application"
    );

    // Attack the restart bound: the lifetime record must outlive seal/restore. Rehydrate
    // a fresh registry from the sealed bytes and repeat the attack against it; only the
    // persisted record can refuse there, because nothing else carried over.
    let sealed = registry.seal(&signer()).unwrap();
    let mut restarted =
        ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer())).unwrap();
    let _ = restarted.register_application(registration(
        "app-after-restart",
        "tenant-solo",
        "cred-after-restart",
        "attempt-3",
    ));

    assert!(
        restarted.application(&app("app-after-restart")).is_none(),
        "a second application must not be installed after a restart either"
    );
    assert!(
        matches!(
            restarted.resolve_application(
                &cred("cred-solo"),
                Environment::Production,
                UnixSeconds(4_000)
            ),
            Ok(ResolutionOutcome::Tombstoned { application })
                if application == app("app-solo")
        ),
        "the restarted registry must still resolve exactly the original application"
    );

    // Attack the lower bound: a singleton tenant that never received its application.
    let mut awaiting = registry_after_genesis();
    awaiting
        .register_tenant(
            tenant("tenant-lonely", TenantKind::SystemCreatedSingleton),
            ADMIN,
        )
        .unwrap();
    assert!(
        awaiting.seal(&signer()).is_err(),
        "no snapshot may exist while a singleton tenant still awaits its one application"
    );
}

fn reseal_document(
    signer: &crate::snapshot::RegistrySnapshotSigner,
    document: serde_json::Value,
) -> SealedRegistrySnapshot {
    let bytes = serde_json::to_vec(&document).unwrap();
    SealedRegistrySnapshot {
        signature_hex: signer.sign_snapshot(&bytes),
        snapshot: bytes,
    }
}

fn restore_error_detail(error: TenancyError) -> String {
    match error {
        TenancyError::RestoreRevalidationFailed { detail } => detail,
        other => panic!("expected restore revalidation, got {other:?}"),
    }
}

/// Seal vs restore mismatch: a singleton tenant with no live owner and no lifetime
/// entry is legal in memory but cannot be sealed. Restore must refuse the same state
/// when it arrives as a correctly signed snapshot.
#[test]
fn remediation_idten_05_restore_refuses_unfulfilled_singleton() {
    let registry = registry_with_one_application();
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    document["tenants"]["tenant-awaiting"] = serde_json::to_value(tenant(
        "tenant-awaiting",
        TenantKind::SystemCreatedSingleton,
    ))
    .unwrap();
    let resealed = reseal_document(&signer, document);

    let error = ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
    let detail = restore_error_detail(error);
    assert!(
        detail.contains("tenant-awaiting")
            && (detail.contains("no application") || detail.contains("await")),
        "{detail}"
    );
}

#[test]
fn remediation_idten_05_restore_refuses_self_or_same_tenant_successor() {
    let signer = signer();

    let mut self_named = registry_with_one_application();
    transition_to(
        &mut self_named,
        "app-one",
        ApplicationLifecycleState::Decommissioning,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap();
    let sealed = self_named.seal(&signer).unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    document["applications"]["app-one"]["predecessor"] = serde_json::json!("app-one");
    let error = ApplicationRegistry::restore_sealed(
        &reseal_document(&signer, document),
        &verifying(&signer),
    )
    .unwrap_err();
    let detail = restore_error_detail(error);
    assert!(
        detail.contains("identifier") || detail.contains("app-one"),
        "{detail}"
    );

    let mut same_tenant = registry_with_one_application();
    same_tenant
        .register_application(registration(
            "app-two",
            "tenant-one",
            "cred-two",
            "attempt-2",
        ))
        .unwrap();
    transition_to(
        &mut same_tenant,
        "app-one",
        ApplicationLifecycleState::Decommissioning,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap();
    let sealed = same_tenant.seal(&signer).unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    document["applications"]["app-two"]["predecessor"] = serde_json::json!("app-one");
    let error = ApplicationRegistry::restore_sealed(
        &reseal_document(&signer, document),
        &verifying(&signer),
    )
    .unwrap_err();
    let detail = restore_error_detail(error);
    assert!(
        detail.contains("owning tenant") || detail.contains("tenant-one"),
        "{detail}"
    );
}

#[test]
fn remediation_idten_05_ordinary_terminal_round_trip() {
    let mut registry = registry_with_one_application();
    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
    }
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();
    assert!(restored.is_reserved(&app("app-one")));
    assert_eq!(restored.seal(&signer).unwrap(), sealed);
}

fn registry_after_reactivation() -> ApplicationRegistry {
    registry_after_reactivation_to(ApplicationLifecycleState::Active)
}

fn registry_after_reactivation_to(to: ApplicationLifecycleState) -> ApplicationRegistry {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();
    registry
        .transition(TransitionApplication {
            application: app("app-one"),
            to,
            reason: TransitionReason::new("reviewed").unwrap(),
            approvals: two_approvals(),
            actor_role: ADMIN,
            now: UnixSeconds(3_030),
            reactivation_credential: Some(cred("cred-rotated")),
            reactivation_rotation_window: None,
        })
        .unwrap();
    registry
}

fn last_reactivation_epoch_signal(document: &mut serde_json::Value) -> &mut serde_json::Value {
    document["histories"]["app-one"]["transitions"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap()
        .get_mut("credential_epoch")
        .unwrap()
}

/// Valid signature, one isolated inconsistency: the reactivation still names the original
/// epoch rather than the distinct mint that live publication recorded.
/// IDTEN-05 (independent review): suspend -> reactivate (epoch 2 minted) -> suspend again
/// (epoch 2 revoked). A validly signed snapshot that flips epoch 2 back to active while the
/// lifecycle stays suspended must be refused; the untouched snapshot round-trips.
#[test]
fn remediation_idten_05_restore_refuses_active_epoch_under_suspension() {
    let mut registry = registry_after_reactivation();
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_040,
    )
    .unwrap();
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    assert!(ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).is_ok());

    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    let epochs = document["credentials"]["epochs"]["app-one"]
        .as_object_mut()
        .unwrap();
    let highest = epochs.keys().max().cloned().unwrap();
    assert_eq!(epochs[&highest]["state"], serde_json::json!("revoked"));
    epochs.get_mut(&highest).unwrap()["state"] = serde_json::json!("active");
    let error = ApplicationRegistry::restore_sealed(
        &reseal_document(&signer, document),
        &verifying(&signer),
    )
    .unwrap_err();
    let detail = restore_error_detail(error);
    assert!(
        detail.contains("suspended") && detail.contains("active"),
        "{detail}"
    );
}

#[test]
fn remediation_idten_05_restore_refuses_reactivation_without_distinct_minted_epoch() {
    let registry = registry_after_reactivation();
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    *last_reactivation_epoch_signal(&mut document) = serde_json::json!({"new-epoch-minted": 1});
    let error = ApplicationRegistry::restore_sealed(
        &reseal_document(&signer, document),
        &verifying(&signer),
    )
    .unwrap_err();
    let detail = restore_error_detail(error);
    assert!(
        detail.contains("distinct") || detail.contains("created at") || detail.contains("epoch 1"),
        "{detail}"
    );
}

#[test]
fn remediation_idten_05_restore_refuses_unnamed_new_epoch_minted_signal() {
    let registry = registry_after_reactivation();
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
    *last_reactivation_epoch_signal(&mut document) = serde_json::json!("new-epoch-minted");
    assert!(
        ApplicationRegistry::restore_sealed(
            &reseal_document(&signer, document),
            &verifying(&signer),
        )
        .is_err(),
        "the previous incomplete unit token must not restore"
    );
}

#[test]
fn remediation_idten_05_reactivation_round_trip() {
    let signer = signer();
    for to in [
        ApplicationLifecycleState::Active,
        ApplicationLifecycleState::Restricted,
    ] {
        let registry = registry_after_reactivation_to(to);
        let sealed = registry.seal(&signer).unwrap();
        let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();
        assert_eq!(restored.lifecycle_state(&app("app-one")), Some(to));
        assert_eq!(restored.seal(&signer).unwrap(), sealed);
        let outcome = restored
            .resolve_application(
                &cred("cred-rotated"),
                Environment::Production,
                UnixSeconds(4_000),
            )
            .unwrap();
        match to {
            ApplicationLifecycleState::Active => {
                assert!(matches!(outcome, ResolutionOutcome::Resolved(_)));
            }
            ApplicationLifecycleState::Restricted => {
                assert!(matches!(outcome, ResolutionOutcome::Restricted(_)));
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn remediation_idten_05_valid_different_tenant_successor_round_trip() {
    let mut registry = registry_with_one_application();
    registry
        .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
        .unwrap();
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Decommissioning,
        RecordedApprovals::none(),
        3_000,
    )
    .unwrap();
    registry
        .register_successor(
            app("app-one"),
            RegisterApplication {
                record: record_with(
                    "app-successor",
                    "tenant-two",
                    Environment::Production,
                    Some(app("app-one")),
                ),
                attempt: attempt("attempt-succ"),
                credential: cred("cred-successor"),
                credential_expires_at: None,
                now: UnixSeconds(5_000),
                actor_role: ADMIN,
            },
        )
        .unwrap();
    let signer = signer();
    let sealed = registry.seal(&signer).unwrap();
    let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();
    assert_eq!(
        restored
            .application(&app("app-successor"))
            .unwrap()
            .owning_tenant(),
        &tenant_id("tenant-two")
    );
    assert_eq!(
        restored
            .application(&app("app-one"))
            .unwrap()
            .owning_tenant(),
        &tenant_id("tenant-one")
    );
    assert_eq!(restored.seal(&signer).unwrap(), sealed);

    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Tombstoned,
        RecordedApprovals::none(),
        3_001,
    )
    .unwrap();
    let sealed = registry.seal(&signer).unwrap();
    let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();
    assert!(restored.is_reserved(&app("app-one")));
    assert_eq!(
        restored
            .application(&app("app-successor"))
            .unwrap()
            .predecessor(),
        Some(&app("app-one"))
    );
    assert_eq!(restored.seal(&signer).unwrap(), sealed);
}

mod rows;
