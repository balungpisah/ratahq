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
    record_with(application, owning, Environment::Production)
}

fn record_with(application: &str, owning: &str, environment: Environment) -> ApplicationRecord {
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

pub(super) fn registry_after_genesis() -> ApplicationRegistry {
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

/// The lower bound, first direction: the committed rows are durable state, and the commit
/// capture refuses while a singleton tenant still awaits its one application. (The sealed
/// snapshot that used to enforce this is gone; the check moved to
/// [`ApplicationRegistry::check_committable`], which both commit captures run first.)
#[test]
fn sealing_refuses_while_a_singleton_tenant_still_awaits_its_application() {
    let base = registry_after_genesis();
    let mut registry = base.clone();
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
    let awaiting = |error: TenancyError| {
        assert!(
            matches!(
                error,
                TenancyError::SingletonTenantAwaitingApplication { ref tenant }
                    if tenant == &tenant_id("tenant-solo")
            ),
            "{error:?}"
        );
    };
    let mut emitted = 0;
    awaiting(registry.take_changes(&base, |_| emitted += 1).unwrap_err());
    awaiting(registry.rows(|_| emitted += 1).unwrap_err());
    assert_eq!(emitted, 0, "a refused commit capture emits no row");
    // The refusal drained nothing: once the application arrives the same capture commits
    // the tenant with it.
    registry
        .register_application(registration(
            "app-solo",
            "tenant-solo",
            "cred-solo",
            "attempt-1",
        ))
        .unwrap();
    let mut changes = Vec::new();
    registry
        .take_changes(&base, |change| changes.push(change))
        .unwrap();
    assert!(
        changes
            .iter()
            .any(|change| change.collection == TENANT_ROWS && change.key == "tenant-solo"),
        "{changes:?}"
    );
}

/// The write side of the genesis disposition: a pre-genesis registry commits only while it is
/// completely empty, as the loader requires.
#[test]
fn a_commit_refuses_a_pre_genesis_registry_that_holds_anything() {
    let base = ApplicationRegistry::new();
    let mut rows = Vec::new();
    base.rows(|row| rows.push(row)).unwrap();
    assert!(rows.is_empty());
    let mut registry = base.clone();
    registry
        .attempts
        .insert(attempt("attempt-early"), "digest".to_owned());
    assert_eq!(
        registry.take_changes(&base, |_| {}).unwrap_err(),
        TenancyError::GenesisRequired
    );
    assert_eq!(
        registry.rows(|_| {}).unwrap_err(),
        TenancyError::GenesisRequired
    );
}

/// The lower bound, second direction: once the application is registered the transient is
/// over and the commit capture proceeds.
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

    let restored = reload(&registry);
    assert!(
        restored.is_ok(),
        "the registry must not commit rows it cannot load: {:?}",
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
        State::Suspended,
        RecordedApprovals::none(),
        3_020,
    )
    .unwrap();
    assert!(matches!(
        resolve(&registry),
        Ok(ResolutionOutcome::Suspended { .. })
    ));
}

#[test]
fn the_attempt_digest_bytes_are_pinned() {
    // Computed independently: sha256 over each field as a u64 big-endian length then its
    // bytes. The digests sit in stored attempt rows, so their bytes must never drift.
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
            record: record_with("app-staging", "tenant-one", Environment::Staging),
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

/// Suspension refuses through the lifecycle state. The credential keeps its reference and
/// expiry, so reactivation makes the same credential serve again and moves no expiry.
#[test]
fn a_suspended_application_stops_resolving_and_the_same_credential_resolves_after_reactivation() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    let credential = |registry: &ApplicationRegistry| {
        registry
            .credentials
            .credential(&app("app-one"))
            .cloned()
            .unwrap()
    };
    let resolve = |registry: &ApplicationRegistry| {
        registry
            .resolve_application(
                &cred("cred-one"),
                Environment::Production,
                UnixSeconds(4_000),
            )
            .unwrap()
    };
    let before = credential(&registry);
    assert!(matches!(resolve(&registry), ResolutionOutcome::Resolved(_)));

    for (to, at) in [
        (ApplicationLifecycleState::Suspended, 3_010),
        (ApplicationLifecycleState::Active, 3_020),
        (ApplicationLifecycleState::Suspended, 3_030),
    ] {
        transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
        let registry = reload(&registry).unwrap();
        assert_eq!(credential(&registry), before, "{to}");
        match resolve(&registry) {
            ResolutionOutcome::Resolved(_) => assert_eq!(to, ApplicationLifecycleState::Active),
            ResolutionOutcome::Suspended { application } => {
                assert_eq!(to, ApplicationLifecycleState::Suspended);
                assert_eq!(application, app("app-one"));
            }
            other => panic!("{to}: {other:?}"),
        }
    }
}

/// A suspended application can be renewed before its access ends, and stays suspended. An
/// application that was never active, or whose access has ended, cannot.
#[test]
fn a_suspended_application_is_renewed_before_its_access_ends_and_stays_suspended() {
    let mut registry = registry_after_genesis();
    registry
        .register_tenant(tenant("tenant-one", TenantKind::Ordinary), ADMIN)
        .unwrap();
    registry
        .register_application(RegisterApplication {
            credential_expires_at: Some(UnixSeconds(5_000)),
            ..registration("app-one", "tenant-one", "cred-one", "attempt-1")
        })
        .unwrap();
    let renew = |registry: &mut ApplicationRegistry, now: u64, until: u64| {
        registry.renew_credential(&app("app-one"), UnixSeconds(now), UnixSeconds(until))
    };
    assert!(matches!(
        renew(&mut registry, 2_000, 9_000),
        Err(TenancyError::CredentialExpiryInvalid { .. })
    ));
    activate(&mut registry, "app-one", 3_000);
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();

    renew(&mut registry, 4_000, 9_000).unwrap();
    let mut registry = reload(&registry).unwrap();
    assert_eq!(
        registry.credential_expiry(&app("app-one")),
        Some(UnixSeconds(9_000))
    );
    assert!(matches!(
        registry
            .resolve_application(
                &cred("cred-one"),
                Environment::Production,
                UnixSeconds(6_000)
            )
            .unwrap(),
        ResolutionOutcome::Suspended { .. }
    ));
    assert!(matches!(
        renew(&mut registry, 9_001, 20_000),
        Err(TenancyError::NoActiveCredential { .. })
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

// -- persistence -----------------------------------------------------------------
//
// The sealed snapshot is gone: a commit writes rows ([`ApplicationRegistry::rows`],
// [`ApplicationRegistry::take_changes_with_base`]) and a restart loads them through
// [`RegistryLoader`]. Round trips below go through those. The forgery tests edit the
// registry's serialized whole-state document instead of individual rows, so a forgery can
// reach any collection; the edited document then runs through [`ApplicationRegistry::validated`], the cross-record checks the
// loader's `finish` runs.

/// The registry's serialized whole-state document, decoded only by these tests.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RegistryDocument {
    tenants: BTreeMap<TenantId, TenantRecord>,
    applications: BTreeMap<ApplicationId, ApplicationRecord>,
    histories: BTreeMap<ApplicationId, LifecycleHistory>,
    credentials: BTreeMap<ApplicationId, ApplicationCredential>,
    attempts: BTreeMap<AttemptId, String>,
    singleton_owner: BTreeMap<TenantId, ApplicationId>,
    genesis: GenesisRegistryState,
}

/// The document of a registry a commit accepts: [`ApplicationRegistry::check_committable`]
/// passes first.
fn committed_document(registry: &ApplicationRegistry) -> serde_json::Value {
    registry.check_committable().unwrap();
    serde_json::to_value(registry).unwrap()
}

/// A (possibly forged) document through the loader's cross-record checks.
fn restore_document(document: &serde_json::Value) -> Result<ApplicationRegistry, TenancyError> {
    let RegistryDocument {
        tenants,
        applications,
        histories,
        credentials,
        attempts,
        singleton_owner,
        genesis,
    } = serde_json::from_value(document.clone()).map_err(|error| {
        TenancyError::RestoreRevalidationFailed {
            detail: error.to_string(),
        }
    })?;
    ApplicationRegistry::validated(ApplicationRegistry {
        tenants: cow_map(tenants),
        applications: cow_map(applications),
        histories: cow_map(histories),
        credentials: CredentialLedger::from_credentials(cow_map(credentials))?,
        attempts: cow_map(attempts),
        singleton_owner: cow_map(singleton_owner),
        genesis,
    })
}

/// The registry's commit rows loaded back through [`RegistryLoader`], as a restart does.
fn reload(registry: &ApplicationRegistry) -> Result<ApplicationRegistry, TenancyError> {
    let mut rows = Vec::new();
    registry.rows(|row| rows.push(row))?;
    let mut loader = RegistryLoader::new();
    for row in &rows {
        loader.accept(row)?;
    }
    loader.finish()
}

/// An identifier stays taken after a restart, by its own tenant and by any other.
#[test]
fn a_restored_registry_still_refuses_to_register_an_identifier_again() {
    let mut registry = registry_with_one_application();
    registry
        .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
        .unwrap();
    let mut restored = reload(&registry).unwrap();

    let again = restored
        .register_application(registration(
            "app-one",
            "tenant-one",
            "cred-two",
            "attempt-2",
        ))
        .unwrap_err();
    assert!(
        matches!(again, TenancyError::ApplicationAlreadyExists { .. }),
        "{again:?}"
    );
    let moved = restored
        .register_application(registration(
            "app-one",
            "tenant-two",
            "cred-two",
            "attempt-2",
        ))
        .unwrap_err();
    assert!(
        matches!(moved, TenancyError::ApplicationTenantImmutable { .. }),
        "{moved:?}"
    );
}

#[test]
fn a_sealed_registry_round_trips_its_records_and_owning_tenants() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    let restored = reload(&registry).unwrap();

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
    // The loaded registry is the live one, and so writes the same rows.
    assert!(restored == registry);
}

#[test]
fn a_restored_registry_still_authenticates_the_credential_it_was_sealed_with() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    let restored = reload(&registry).unwrap();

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

/// An internally impossible registry: the cross-record checks refuse it.
#[test]
fn a_correctly_signed_snapshot_whose_application_names_an_absent_tenant_refuses() {
    let registry = registry_with_one_application();

    let mut document = committed_document(&registry);
    document["tenants"]
        .as_object_mut()
        .unwrap()
        .remove("tenant-one");

    let error = restore_document(&document).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("owning tenant")
        ),
        "{error:?}"
    );
}

/// Registration binds the credential with the application, so an application without one is not
/// reachable.
#[test]
fn a_correctly_signed_snapshot_with_an_application_without_a_credential_refuses() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);

    let mut document = committed_document(&registry);
    document["credentials"]
        .as_object_mut()
        .unwrap()
        .remove("app-one")
        .unwrap();

    let error = restore_document(&document).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("holds no credential")
        ),
        "{error:?}"
    );
}

#[test]
fn a_correctly_signed_snapshot_whose_map_key_disagrees_with_its_record_refuses() {
    let registry = registry_with_one_application();

    let mut document = committed_document(&registry);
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

    let error = restore_document(&document).unwrap_err();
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

    let mut document = committed_document(&registry);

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
    let mut credential = document["credentials"]["app-solo"].clone();
    credential["application"] = serde_json::json!("app-second");
    credential["reference"] = serde_json::json!("cred-second");
    document["credentials"]["app-second"] = credential;

    let error = restore_document(&document).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("singleton")
        ),
        "{error:?}"
    );
}

/// A document whose singleton ownership names an application other than the one the tenant owns
/// is unreachable through registration. Restore refuses it.
#[test]
fn a_correctly_signed_snapshot_naming_another_owner_for_a_singleton_tenant_refuses() {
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

    let mut document = committed_document(&registry);

    document["singleton_owner"] = serde_json::json!({ "tenant-solo": "app-other" });

    let error = restore_document(&document).unwrap_err();
    assert!(
        matches!(
            error,
            TenancyError::RestoreRevalidationFailed { ref detail }
                if detail.contains("disagrees with the applications it owns")
        ),
        "{error:?}"
    );
}

/// A stored singleton row must name the application the tenant owns.
#[test]
fn a_singleton_row_without_its_owner_refuses() {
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
    let mut rows = Vec::new();
    registry.rows(|row| rows.push(row)).unwrap();
    let singleton = rows
        .iter_mut()
        .find(|row| row.collection == SINGLETON_ROWS && row.key == "tenant-solo")
        .unwrap();
    let mut value: serde_json::Value =
        serde_json::from_slice(singleton.value.as_deref().unwrap()).unwrap();
    value.as_object_mut().unwrap().remove("owner").unwrap();
    singleton.value = Some(serde_json::to_vec(&value).unwrap());
    let mut loader = RegistryLoader::new();
    let refused = rows.iter().try_for_each(|row| loader.accept(row));
    assert!(
        matches!(
            refused,
            Err(TenancyError::RestoreRevalidationFailed { ref detail })
                if detail.contains("owner")
        ),
        "{refused:?}"
    );
}

/// Every state an application can legally reach, committed to rows and loaded at each step.
///
/// Finding 8 was a legal sequence producing a snapshot the registry's own restore rejected.
/// Restore now also enforces record/history lifecycle agreement, which is a second chance
/// for the same class of bug — so this walks the whole lifecycle rather than reasoning
/// about it.
#[test]
fn every_reachable_lifecycle_state_seals_into_a_restorable_snapshot() {
    let mut registry = registry_with_one_application();

    let steps: Vec<(ApplicationLifecycleState, RecordedApprovals, u64)> = vec![
        (
            ApplicationLifecycleState::InReview,
            RecordedApprovals::none(),
            3_000,
        ),
        (ApplicationLifecycleState::Active, two_approvals(), 3_001),
        (
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_004,
        ),
        (
            ApplicationLifecycleState::Active,
            RecordedApprovals::none(),
            3_005,
        ),
    ];

    // The starting state must round trip too.
    reload(&registry).unwrap();

    for (to, approvals, at) in steps {
        transition_to(&mut registry, "app-one", to, approvals, at).unwrap();
        let restored = reload(&registry);
        assert!(
            restored.is_ok(),
            "state {to} committed rows the loader rejects: {:?}",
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
// absence probes: the loader's cross-record checks construct a fresh registry, so the
// forbidden state's absence IS "no registry exists", and they assert that absence through the
// call's outcome without ever reading the error's identity. The singleton-lifetime probe does
// the same for its commit half: a refused commit capture produces no rows, and Err IS that
// absence.
// `scripts/falsify_guards.py` reruns them with guards disabled: a probe that stays green
// under a mutation proves the mutated line does not carry the guarantee, whatever its error
// message claims. Error variants are error-message contracts and are proved by the ordinary
// tests above, not here.

/// The same attack while the application is suspended.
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

/// Everything except the record's own `application` field is aliased consistently — the
/// history and the credential — so the record/key disagreement
/// is the ONLY defect, and the guard that compares them is the only line that can refuse.
///
/// Absence probe: the forbidden state's absence IS "no registry exists", read from the
/// call's outcome; which error refused is never read.
#[test]
fn probe_a_snapshot_with_a_disagreeing_map_key_never_becomes_a_registry() {
    let registry = registry_with_one_application();

    let mut document = committed_document(&registry);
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
    let mut credential = document["credentials"]
        .as_object_mut()
        .unwrap()
        .remove("app-one")
        .unwrap();
    credential["application"] = serde_json::json!("app-alias");
    document["credentials"]["app-alias"] = credential;

    assert!(
        restore_document(&document).is_err(),
        "a snapshot whose map key disagrees with its record must not become a registry"
    );
}

/// Absence probe: the forbidden state's absence IS "no registry exists", read from the
/// call's outcome; which error refused is never read.
#[test]
fn probe_a_snapshot_with_an_application_without_a_credential_never_becomes_a_registry() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);

    let mut document = committed_document(&registry);
    document["credentials"]
        .as_object_mut()
        .unwrap()
        .remove("app-one")
        .unwrap();

    assert!(
        restore_document(&document).is_err(),
        "an application without a credential must not restore"
    );
}

/// The singleton "exactly one application" bound, attacked on all three enforcement
/// points in one probe.
///
/// Upper bound, over the tenant's lifetime: suspend the singleton's application and
/// attempt a second registration under it. The registry must still hold exactly the
/// original application — resolvable, as suspended — and no record for the second.
///
/// Restart bound, the same upper bound across the persistence boundary: commit the
/// suspended state to rows, load a fresh registry from them, and attempt the
/// second registration AGAIN against the restored registry. The refusal must come from
/// the persisted ownership row, not from anything still in memory: the restored
/// registry must hold no second application and still resolve exactly the original.
///
/// Lower bound, at the persistence boundary: a singleton tenant that never received its
/// application must yield no committed rows at all. This half is an absence probe: a
/// refused commit capture emits nothing, so reading the call's Err IS asserting the rows'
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
    activate(&mut registry, "app-solo", 3_000);
    transition_to(
        &mut registry,
        "app-solo",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();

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
            Ok(ResolutionOutcome::Suspended { application })
                if application == app("app-solo")
        ),
        "the registry must still resolve exactly the original application"
    );

    // Attack the restart bound: the ownership must outlive commit/load. Load a fresh
    // registry from the committed rows and repeat the attack against it; only the
    // persisted record can refuse there, because nothing else carried over.
    let mut restarted = reload(&registry).unwrap();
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
            Ok(ResolutionOutcome::Suspended { application })
                if application == app("app-solo")
        ),
        "the restarted registry must still resolve exactly the original application"
    );

    // Attack the lower bound: a singleton tenant that never received its application.
    let base = registry_after_genesis();
    let mut awaiting = base.clone();
    awaiting
        .register_tenant(
            tenant("tenant-lonely", TenantKind::SystemCreatedSingleton),
            ADMIN,
        )
        .unwrap();
    assert!(
        awaiting.take_changes(&base, |_| {}).is_err() && awaiting.rows(|_| {}).is_err(),
        "no rows may be committed while a singleton tenant still awaits its one application"
    );
}

fn restore_error_detail(error: TenancyError) -> String {
    match error {
        TenancyError::RestoreRevalidationFailed { detail } => detail,
        other => panic!("expected restore revalidation, got {other:?}"),
    }
}

/// Commit vs load mismatch: a singleton tenant with no application
/// is legal in memory but cannot be committed. The loader must refuse the same state
/// when it arrives as stored rows: a tenant row for the singleton and no singleton row.
#[test]
fn remediation_idten_05_restore_refuses_unfulfilled_singleton() {
    let registry = registry_with_one_application();
    let mut rows = Vec::new();
    registry.rows(|row| rows.push(row)).unwrap();
    rows.push(ratahq_state::RowChange {
        collection: TENANT_ROWS,
        key: "tenant-awaiting".to_owned(),
        tenant: Some("tenant-awaiting".to_owned()),
        value: Some(
            serde_json::to_vec(&tenant(
                "tenant-awaiting",
                TenantKind::SystemCreatedSingleton,
            ))
            .unwrap(),
        ),
    });
    let mut loader = RegistryLoader::new();
    for row in &rows {
        loader.accept(row).unwrap();
    }
    let error = loader.finish().unwrap_err();
    let detail = restore_error_detail(error);
    assert!(
        detail.contains("tenant-awaiting")
            && (detail.contains("no application") || detail.contains("await")),
        "{detail}"
    );
}

#[test]
fn remediation_idten_05_reactivation_round_trip() {
    let mut registry = registry_with_one_application();
    activate(&mut registry, "app-one", 3_000);
    for (to, at) in [
        (ApplicationLifecycleState::Suspended, 3_010),
        (ApplicationLifecycleState::Active, 3_030),
    ] {
        transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
    }
    let restored = reload(&registry).unwrap();
    assert_eq!(
        restored.lifecycle_state(&app("app-one")),
        Some(ApplicationLifecycleState::Active)
    );
    assert!(restored == registry);
    assert!(matches!(
        restored
            .resolve_application(
                &cred("cred-one"),
                Environment::Production,
                UnixSeconds(4_000),
            )
            .unwrap(),
        ResolutionOutcome::Resolved(_)
    ));
}

mod rows;
