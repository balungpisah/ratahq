#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};

use ratahq_state::RowChange;
use ratahq_tenancy::{
    ApplicationRegistry, GenesisDeploymentId, GenesisIdentity, GenesisPlanDigest,
    GenesisPublicationRevision, GenesisRegistryPlan, GenesisRegistryRequest, ResolutionOutcome,
    TenancyError,
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, AssuranceTierId, AttemptId,
        ConsequenceClass, CredentialReference, Environment, IntegrationCapabilityId,
        OperatorReference, PolicyVersion, QuotaClass, QuotaProfileId, RegistryRole,
        ResidencyProfileId, TenantId, TenantKind, TransitionReason, UnixSeconds,
    },
    lifecycle::RecordedApprovals,
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, QuotaProfileWire, TenantRecord, TenantRecordWire,
    },
    registry::{
        APPLICATION_ROWS, CREDENTIAL_ROWS, META_ROWS, RegisterApplication, RegistryLoader,
        TENANT_ROWS, TransitionApplication,
    },
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const ADMIN: RegistryRole = RegistryRole::TenantApplicationAdministrator;

fn display(name: &str) -> DisplayMetadata {
    DisplayMetadata::new(DisplayMetadataWire {
        display_name: name.to_owned(),
        description: "epoch-one management control plane".to_owned(),
    })
    .unwrap()
}

fn quota() -> QuotaProfile {
    let ceilings = QuotaClass::ALL
        .into_iter()
        .map(|class| (class, 1))
        .collect::<BTreeMap<_, _>>();
    QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new("genesis-minimum").unwrap(),
        ceilings,
    })
    .unwrap()
}

fn management_tenant(name: &str, display_name: &str) -> TenantRecord {
    TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new(name).unwrap(),
        kind: TenantKind::Ordinary,
        display: display(display_name),
        accountable_operator: OperatorReference::new("nominated-operator").unwrap(),
        created_at: UnixSeconds(1_000),
    })
    .unwrap()
}

fn management_application(
    name: &str,
    tenant: &str,
    display_name: &str,
    state: ApplicationLifecycleState,
    credential: Option<&str>,
) -> ApplicationRecord {
    let capabilities =
        BTreeSet::from([IntegrationCapabilityId::new("control-registration").unwrap()]);
    let credential_references = credential
        .into_iter()
        .map(|reference| CredentialReference::new(reference).unwrap())
        .collect();
    ApplicationRecord::new(ApplicationRecordWire {
        application: ApplicationId::new(name).unwrap(),
        owning_tenant: TenantId::new(tenant).unwrap(),
        environment: Environment::Production,
        display: display(display_name),
        verified_operator: OperatorReference::new("nominated-operator").unwrap(),
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: capabilities,
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: quota(),
        residency_profile: ResidencyProfileId::new("genesis-residency").unwrap(),
        assurance_tier: AssuranceTierId::new("genesis-assurance").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: state,
        credential_references,
    })
    .unwrap()
}

fn plan(display_name: &str) -> GenesisRegistryPlan {
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new("production-deployment").unwrap(),
        GenesisIdentity::new("epoch-one-genesis").unwrap(),
        management_tenant("management-tenant", display_name),
        management_application(
            "management-application",
            "management-tenant",
            display_name,
            ApplicationLifecycleState::Proposed,
            Some("genesis-credential"),
        ),
        CredentialReference::new("genesis-credential").unwrap(),
        Some(UnixSeconds(4_500)),
        UnixSeconds(5_000),
    )
    .unwrap()
}

fn request(plan: GenesisRegistryPlan, attempt: &str, now: UnixSeconds) -> GenesisRegistryRequest {
    request_at_revision(plan, attempt, now, 1)
}

fn request_at_revision(
    plan: GenesisRegistryPlan,
    attempt: &str,
    now: UnixSeconds,
    publication_revision: u64,
) -> GenesisRegistryRequest {
    let expected_plan_digest = plan.canonical_digest().unwrap();
    GenesisRegistryRequest {
        plan,
        attempt: AttemptId::new(attempt).unwrap(),
        publication_revision: GenesisPublicationRevision::new(publication_revision).unwrap(),
        expected_plan_digest,
        now,
    }
}

// The sealed registry snapshot is gone: a commit writes the registry's rows and a restart
// loads them through `RegistryLoader`. Forgeries below edit stored rows.

/// The registry's commit rows.
fn rows_of(registry: &ApplicationRegistry) -> Vec<RowChange> {
    let mut rows = Vec::new();
    registry.rows(|row| rows.push(row)).unwrap();
    rows
}

/// Load rows as a restart does.
fn load(rows: &[RowChange]) -> Result<ApplicationRegistry, TenancyError> {
    let mut loader = RegistryLoader::new();
    for row in rows {
        loader.accept(row)?;
    }
    loader.finish()
}

/// The whole serialized state: what a refused command must leave byte-identical.
fn state(registry: &ApplicationRegistry) -> Vec<u8> {
    serde_json::to_vec(registry).unwrap()
}

/// `rows` with the value of the one row under `collection` and `key` edited in place.
fn patched(
    rows: &[RowChange],
    collection: &str,
    key: &str,
    patch: impl FnOnce(&mut Value),
) -> Vec<RowChange> {
    let mut rows = rows.to_vec();
    let row = rows
        .iter_mut()
        .find(|row| row.collection == collection && row.key == key)
        .unwrap();
    let mut value: Value = serde_json::from_slice(row.value.as_deref().unwrap()).unwrap();
    patch(&mut value);
    row.value = Some(serde_json::to_vec(&value).unwrap());
    rows
}

/// `rows` without any row of `collection`.
fn without(rows: &[RowChange], collection: &str) -> Vec<RowChange> {
    rows.iter()
        .filter(|row| row.collection != collection)
        .cloned()
        .collect()
}

fn activate_management(registry: &mut ApplicationRegistry) {
    let approvals = RecordedApprovals::new(vec![
        ApprovalReference::new("approver-a").unwrap(),
        ApprovalReference::new("approver-b").unwrap(),
    ])
    .unwrap();
    for (to, approvals, at) in [
        (
            ApplicationLifecycleState::InReview,
            RecordedApprovals::none(),
            2_001,
        ),
        (ApplicationLifecycleState::Active, approvals, 2_002),
    ] {
        registry
            .transition(TransitionApplication {
                application: ApplicationId::new("management-application").unwrap(),
                to,
                reason: TransitionReason::new("management-review").unwrap(),
                approvals,
                actor_role: ADMIN,
                now: UnixSeconds(at),
            })
            .unwrap();
    }
}

fn refused(outcome: Result<ApplicationRegistry, TenancyError>) -> bool {
    matches!(outcome, Err(TenancyError::RestoreRevalidationFailed { .. }))
}

fn plan_digest_with_domain(plan: &GenesisRegistryPlan, domain: &str) -> String {
    let bytes = serde_json::to_vec(plan).unwrap();
    let mut hasher = Sha256::new();
    hasher.update((domain.len() as u64).to_be_bytes());
    hasher.update(domain.as_bytes());
    hasher.update((bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
    format!("sha256:{:x}", hasher.finalize())
}

#[test]
fn genesis_installs_exact_management_pair() {
    let plan = plan("Management");
    let expected_digest = plan.canonical_digest().unwrap();
    let mut registry = ApplicationRegistry::new();

    let receipt = registry
        .stage_genesis_registry(request(plan, "genesis-attempt-one", UnixSeconds(2_000)))
        .unwrap();

    assert_eq!(registry.tenant_count(), 1);
    assert_eq!(registry.application_count(), 1);
    assert_eq!(receipt.attempt().as_str(), "genesis-attempt-one");
    assert_eq!(receipt.publication_revision().get(), 1);
    assert_eq!(receipt.plan_digest(), &expected_digest);
    assert_eq!(receipt.deployment().as_str(), "production-deployment");
    assert_eq!(receipt.genesis().as_str(), "epoch-one-genesis");
    assert_eq!(receipt.tenant().as_str(), "management-tenant");
    assert_eq!(receipt.application().as_str(), "management-application");
    assert_eq!(
        registry
            .application(&ApplicationId::new("management-application").unwrap())
            .unwrap()
            .owning_tenant(),
        &TenantId::new("management-tenant").unwrap()
    );
    assert!(matches!(
        registry.resolve_application(
            &CredentialReference::new("genesis-credential").unwrap(),
            Environment::Production,
            UnixSeconds(2_001)
        ),
        Ok(ResolutionOutcome::NotYetServing { application })
            if application.as_str() == "management-application"
    ));
    let disposition = registry.genesis_disposition().unwrap();
    assert_eq!(disposition.attempt(), receipt.attempt());
    assert_eq!(
        disposition.publication_revision(),
        receipt.publication_revision()
    );
    assert_eq!(disposition.plan_digest(), receipt.plan_digest());
    assert_eq!(disposition.receipt(), receipt);
}

#[test]
fn genesis_requirement_distinguishes_fresh_and_completed_state() {
    let fresh = ApplicationRegistry::new();
    assert!(fresh.requires_genesis());

    let mut completed = ApplicationRegistry::new();
    completed
        .stage_genesis_registry(request(
            plan("Management"),
            "requirement-completed-attempt",
            UnixSeconds(2_000),
        ))
        .unwrap();
    assert!(!completed.requires_genesis());

    let restored = load(&rows_of(&completed)).unwrap();
    assert!(!restored.requires_genesis());
    assert_eq!(
        restored.genesis_disposition(),
        completed.genesis_disposition()
    );
}

#[test]
fn genesis_publication_revision_is_immutable_and_restorable() {
    assert!(matches!(
        GenesisPublicationRevision::new(0),
        Err(TenancyError::GenesisPublicationRevisionInvalid { revision: 0 })
    ));

    let original_plan = plan("Management");
    let mut registry = ApplicationRegistry::new();
    let receipt = registry
        .stage_genesis_registry(request_at_revision(
            original_plan.clone(),
            "revision-attempt",
            UnixSeconds(2_000),
            7,
        ))
        .unwrap();
    assert_eq!(receipt.publication_revision().get(), 7);
    assert_eq!(
        registry
            .genesis_disposition()
            .unwrap()
            .publication_revision()
            .get(),
        7
    );
    let committed = rows_of(&registry);
    let committed_state = state(&registry);

    let replay = registry
        .stage_genesis_registry(request_at_revision(
            original_plan.clone(),
            "revision-attempt",
            UnixSeconds(9_000),
            7,
        ))
        .unwrap();
    assert_eq!(replay, receipt);
    assert_eq!(state(&registry), committed_state);

    assert!(matches!(
        registry.stage_genesis_registry(request_at_revision(
            original_plan.clone(),
            "revision-attempt",
            UnixSeconds(2_000),
            8,
        )),
        Err(TenancyError::GenesisPublicationRevisionMismatch {
            expected: 7,
            presented: 8,
        })
    ));
    assert_eq!(state(&registry), committed_state);

    let mut restored = load(&committed).unwrap();
    assert_eq!(
        restored
            .genesis_disposition()
            .unwrap()
            .publication_revision()
            .get(),
        7
    );
    assert_eq!(
        restored
            .stage_genesis_registry(request_at_revision(
                original_plan,
                "revision-attempt",
                UnixSeconds(9_000),
                7,
            ))
            .unwrap(),
        receipt
    );

    let zero_revision = patched(&committed, META_ROWS, "-", |genesis| {
        genesis["disposition"]["publication_revision"] = json!(0);
    });
    assert!(refused(load(&zero_revision)));

    let missing_revision = patched(&committed, META_ROWS, "-", |genesis| {
        genesis["disposition"]
            .as_object_mut()
            .unwrap()
            .remove("publication_revision");
    });
    assert!(refused(load(&missing_revision)));
}

#[test]
fn genesis_refusals_are_atomic_and_exhaustive() {
    let mut expired = ApplicationRegistry::new();
    let before = state(&expired);
    assert!(matches!(
        expired.stage_genesis_registry(request(
            plan("Management"),
            "expired-attempt",
            UnixSeconds(5_001)
        )),
        Err(TenancyError::GenesisPlanExpired { .. })
    ));
    assert_eq!(state(&expired), before);

    let mut premature = ApplicationRegistry::new();
    let before = state(&premature);
    assert!(matches!(
        premature.stage_genesis_registry(request(
            plan("Management"),
            "premature-attempt",
            UnixSeconds(999)
        )),
        Err(TenancyError::GenesisPlanMalformed { .. })
    ));
    assert_eq!(state(&premature), before);

    let mut expired_credential = ApplicationRegistry::new();
    let before = state(&expired_credential);
    let mut expired_credential_plan = serde_json::to_value(plan("Management")).unwrap();
    expired_credential_plan["credential_expires_at"] = json!(1_999);
    let expired_credential_plan =
        serde_json::from_value::<GenesisRegistryPlan>(expired_credential_plan).unwrap();
    assert!(matches!(
        expired_credential.stage_genesis_registry(request(
            expired_credential_plan,
            "expired-credential-attempt",
            UnixSeconds(2_000)
        )),
        Err(TenancyError::CredentialExpiryInvalid { .. })
    ));
    assert_eq!(state(&expired_credential), before);

    let mut mutated = ApplicationRegistry::new();
    let before = state(&mutated);
    let original = plan("Management");
    let mut bad_request = request(original, "mutated-attempt", UnixSeconds(2_000));
    bad_request.expected_plan_digest =
        GenesisPlanDigest::from_canonical_sha256(format!("sha256:{}", "0".repeat(64))).unwrap();
    assert!(matches!(
        mutated.stage_genesis_registry(bad_request),
        Err(TenancyError::GenesisPlanDigestMismatch { .. })
    ));
    assert_eq!(state(&mutated), before);

    let mismatched = GenesisRegistryPlan::new(
        GenesisDeploymentId::new("production-deployment").unwrap(),
        GenesisIdentity::new("epoch-one-genesis").unwrap(),
        management_tenant("management-tenant", "Management"),
        management_application(
            "management-application",
            "different-tenant",
            "Management",
            ApplicationLifecycleState::Proposed,
            Some("genesis-credential"),
        ),
        CredentialReference::new("genesis-credential").unwrap(),
        Some(UnixSeconds(4_500)),
        UnixSeconds(5_000),
    );
    assert!(matches!(
        mismatched,
        Err(TenancyError::GenesisPlanMalformed { .. })
    ));

    let malformed = GenesisRegistryPlan::new(
        GenesisDeploymentId::new("production-deployment").unwrap(),
        GenesisIdentity::new("epoch-one-genesis").unwrap(),
        management_tenant("management-tenant", "Management"),
        management_application(
            "management-application",
            "management-tenant",
            "Management",
            ApplicationLifecycleState::Active,
            Some("genesis-credential"),
        ),
        CredentialReference::new("genesis-credential").unwrap(),
        Some(UnixSeconds(4_500)),
        UnixSeconds(5_000),
    );
    assert!(matches!(
        malformed,
        Err(TenancyError::GenesisPlanMalformed { .. })
    ));

    let mut completed = ApplicationRegistry::new();
    let original_plan = plan("Management");
    let original_receipt = completed
        .stage_genesis_registry(request(
            original_plan.clone(),
            "committed-attempt",
            UnixSeconds(2_000),
        ))
        .unwrap();
    let committed = state(&completed);

    let replay_receipt = completed
        .stage_genesis_registry(request(
            original_plan,
            "committed-attempt",
            UnixSeconds(9_000),
        ))
        .unwrap();
    assert_eq!(replay_receipt, original_receipt);
    assert_eq!(state(&completed), committed);

    assert!(matches!(
        completed.stage_genesis_registry(request(
            plan("Mutated management"),
            "committed-attempt",
            UnixSeconds(2_000)
        )),
        Err(TenancyError::GenesisPlanDigestMismatch { .. })
    ));
    assert_eq!(state(&completed), committed);

    assert!(matches!(
        completed.stage_genesis_registry(request(
            plan("Management"),
            "second-attempt",
            UnixSeconds(2_000)
        )),
        Err(TenancyError::GenesisAlreadyCompleted { .. })
    ));
    assert_eq!(state(&completed), committed);
}

#[test]
fn genesis_disposition_survives_and_revalidates_restore() {
    let mut registry = ApplicationRegistry::new();
    let receipt = registry
        .stage_genesis_registry(request(
            plan("Management"),
            "restore-attempt",
            UnixSeconds(2_000),
        ))
        .unwrap();
    let rows = rows_of(&registry);

    let restored = load(&rows).unwrap();
    assert_eq!(restored.genesis_disposition().unwrap().receipt(), receipt);
    assert_eq!(rows_of(&restored), rows);

    let forged_digest = patched(&rows, META_ROWS, "-", |genesis| {
        genesis["disposition"]["plan_digest"] = json!(format!("sha256:{}", "0".repeat(64)));
    });
    assert!(refused(load(&forged_digest)));

    // No meta row: a non-empty registry that records no genesis.
    assert!(refused(load(&without(&rows, META_ROWS))));

    assert!(refused(load(&without(&rows, CREDENTIAL_ROWS))));

    let contradictory_plan = plan("Contradictory management");
    let contradictory_digest = contradictory_plan.canonical_digest().unwrap();
    let contradictory = patched(&rows, META_ROWS, "-", |genesis| {
        genesis["disposition"]["plan"] = serde_json::to_value(contradictory_plan).unwrap();
        genesis["disposition"]["plan_digest"] = json!(contradictory_digest.as_str());
    });
    assert!(refused(load(&contradictory)));

    let reopened = patched(&rows, META_ROWS, "-", |genesis| {
        *genesis = json!({ "state": "never-attempted" });
    });
    assert!(refused(load(&reopened)));
}

/// A renewal moves the live end of the operator's credential, not the recorded plan. A restore
/// accepts that later end, and nothing earlier or missing.
#[test]
fn a_renewed_genesis_credential_restores_and_a_shortened_one_does_not() {
    let mut registry = ApplicationRegistry::new();
    registry
        .stage_genesis_registry(request(
            plan("Management"),
            "renew-attempt",
            UnixSeconds(2_000),
        ))
        .unwrap();
    let application = ApplicationId::new("management-application").unwrap();
    activate_management(&mut registry);
    registry
        .renew_credential(&application, UnixSeconds(4_000), UnixSeconds(9_000))
        .unwrap();
    let rows = rows_of(&registry);
    let restored = load(&rows).unwrap();
    assert_eq!(
        restored.credential_expiry(&application),
        Some(UnixSeconds(9_000))
    );
    assert_eq!(
        restored
            .genesis_disposition()
            .unwrap()
            .plan()
            .credential_expires_at(),
        Some(UnixSeconds(4_500))
    );
    for end in [json!(4_499), Value::Null] {
        let changed = patched(&rows, CREDENTIAL_ROWS, application.as_str(), |credential| {
            credential["expires_at"] = end.clone();
        });
        assert!(refused(load(&changed)), "{end}");
    }
}

#[test]
fn genesis_digest_covers_every_plan_field_and_is_canonical() {
    let base = plan("Management");
    let base_digest = base.canonical_digest().unwrap();
    let base_value = serde_json::to_value(&base).unwrap();
    let mut mutations = Vec::<(&str, Value)>::new();

    for (name, pointer, replacement) in [
        (
            "deployment identity",
            "/deployment",
            json!("production-deployment-two"),
        ),
        (
            "genesis identity",
            "/genesis",
            json!("epoch-one-genesis-two"),
        ),
        ("credential expiry", "/credential_expires_at", json!(4_499)),
    ] {
        let mut changed = base_value.clone();
        *changed.pointer_mut(pointer).unwrap() = replacement;
        mutations.push((name, changed));
    }

    let mut changed_credential = base_value.clone();
    changed_credential["initial_credential"] = json!("genesis-credential-two");
    changed_credential["application"]["credential_references"] = json!(["genesis-credential-two"]);
    mutations.push(("initial credential binding", changed_credential));

    let mut renamed_tenant = base_value.clone();
    renamed_tenant["tenant"]["tenant"] = json!("management-tenant-two");
    renamed_tenant["application"]["owning_tenant"] = json!("management-tenant-two");
    mutations.push(("tenant and owning-tenant identity", renamed_tenant));

    for (name, pointer, replacement) in [
        (
            "tenant display name",
            "/tenant/display/display_name",
            json!("Management two"),
        ),
        (
            "tenant description",
            "/tenant/display/description",
            json!("changed tenant description"),
        ),
        ("tenant creation", "/tenant/created_at", json!(1_001)),
        (
            "application identity",
            "/application/application",
            json!("management-application-two"),
        ),
        ("environment", "/application/environment", json!("staging")),
        (
            "application display name",
            "/application/display/display_name",
            json!("Management app two"),
        ),
        (
            "application description",
            "/application/display/description",
            json!("changed app description"),
        ),
        (
            "accountable contacts",
            "/application/accountable_contacts",
            json!(["contact-one"]),
        ),
        (
            "declared endpoints",
            "/application/declared_endpoints",
            json!(["management-endpoint"]),
        ),
        (
            "declared capabilities",
            "/application/declared_capabilities",
            json!(["control-configuration"]),
        ),
        (
            "consequence ceiling",
            "/application/consequence_ceiling",
            json!("informational"),
        ),
        (
            "quota profile",
            "/application/quota_profile/profile",
            json!("genesis-minimum-two"),
        ),
        (
            "residency",
            "/application/residency_profile",
            json!("genesis-residency-two"),
        ),
        (
            "assurance",
            "/application/assurance_tier",
            json!("genesis-assurance-two"),
        ),
        (
            "policy version",
            "/application/effective_policy_version",
            json!(2),
        ),
        ("expiry", "/expires_at", json!(5_001)),
    ] {
        let mut changed = base_value.clone();
        *changed.pointer_mut(pointer).unwrap() = replacement;
        mutations.push((name, changed));
    }

    let mut renamed_operator = base_value.clone();
    renamed_operator["tenant"]["accountable_operator"] = json!("nominated-operator-two");
    renamed_operator["application"]["verified_operator"] = json!("nominated-operator-two");
    mutations.push(("accountable operator binding", renamed_operator));

    for class in QuotaClass::ALL {
        let mut changed = base_value.clone();
        let pointer = format!("/application/quota_profile/ceilings/{}", class.as_token());
        *changed.pointer_mut(&pointer).unwrap() = json!(2);
        mutations.push(("individual quota ceiling", changed));
    }

    assert_eq!(mutations.len(), 29, "the variable plan-leaf matrix changed");
    for (name, value) in mutations {
        let changed: GenesisRegistryPlan = serde_json::from_value(value).unwrap();
        assert_ne!(
            changed.canonical_digest().unwrap(),
            base_digest,
            "digest omitted {name}"
        );
    }

    // Fixed-shape leaves are covered by validation rather than admitted as alternate plans.
    for (pointer, replacement) in [
        ("/tenant/kind", json!("system-created-singleton")),
        ("/application/owning_tenant", json!("different-tenant")),
        ("/application/lifecycle_state", json!("active")),
        (
            "/application/credential_references",
            json!(["custody-slot"]),
        ),
    ] {
        let mut invalid = base_value.clone();
        *invalid.pointer_mut(pointer).unwrap() = replacement;
        assert!(serde_json::from_value::<GenesisRegistryPlan>(invalid).is_err());
    }
    let mut unknown_field = base_value.clone();
    unknown_field["application"]["predecessor"] = json!("prior-management-app");
    assert!(serde_json::from_value::<GenesisRegistryPlan>(unknown_field).is_err());

    let mut ordered = base_value.clone();
    ordered["application"]["accountable_contacts"] = json!(["contact-a", "contact-z"]);
    ordered["application"]["declared_endpoints"] = json!(["endpoint-a", "endpoint-z"]);
    ordered["application"]["declared_capabilities"] =
        json!(["control-configuration", "control-registration"]);
    let mut reversed = ordered.clone();
    reversed["application"]["accountable_contacts"] = json!(["contact-z", "contact-a"]);
    reversed["application"]["declared_endpoints"] = json!(["endpoint-z", "endpoint-a"]);
    reversed["application"]["declared_capabilities"] =
        json!(["control-registration", "control-configuration"]);
    let ordered_plan: GenesisRegistryPlan = serde_json::from_value(ordered).unwrap();
    let reversed_plan: GenesisRegistryPlan = serde_json::from_value(reversed).unwrap();
    assert_eq!(
        ordered_plan.canonical_digest().unwrap(),
        reversed_plan.canonical_digest().unwrap(),
        "set insertion order must not affect canonical plan identity"
    );

    assert_ne!(
        base_digest.as_str(),
        plan_digest_with_domain(&base, "ratahq:tenancy:genesis-registry-plan:v2"),
        "schema/domain versions must have disjoint digest identities"
    );
}

#[test]
fn genesis_restore_matrix_handles_fresh_completed_and_evolved_states() {
    let empty = rows_of(&ApplicationRegistry::new());
    assert!(empty.is_empty());
    let restored_empty = load(&empty).unwrap();
    assert!(restored_empty.requires_genesis());
    assert!(restored_empty.genesis_disposition().is_none());

    let mut committed = ApplicationRegistry::new();
    committed
        .stage_genesis_registry(request(
            plan("Management"),
            "evolved-attempt",
            UnixSeconds(2_000),
        ))
        .unwrap();
    let committed_rows = rows_of(&committed);
    let restored_committed = load(&committed_rows).unwrap();
    assert!(!restored_committed.requires_genesis());
    assert_eq!(
        restored_committed.genesis_disposition(),
        committed.genesis_disposition()
    );

    // Never attempted (no meta row) but not empty.
    assert!(refused(load(&without(&committed_rows, META_ROWS))));

    assert!(refused(load(&without(&committed_rows, APPLICATION_ROWS))));

    let mismatched_tenant = patched(
        &committed_rows,
        TENANT_ROWS,
        "management-tenant",
        |tenant| {
            *tenant =
                serde_json::to_value(management_tenant("management-tenant", "Mutated")).unwrap();
        },
    );
    assert!(refused(load(&mismatched_tenant)));

    committed
        .register_tenant(management_tenant("later-tenant", "Later"), ADMIN)
        .unwrap();
    committed
        .register_application(RegisterApplication {
            record: management_application(
                "later-application",
                "later-tenant",
                "Later",
                ApplicationLifecycleState::Proposed,
                None,
            ),
            attempt: AttemptId::new("later-registration").unwrap(),
            credential: CredentialReference::new("later-credential").unwrap(),
            credential_expires_at: None,
            now: UnixSeconds(2_500),
            actor_role: ADMIN,
        })
        .unwrap();
    let management = ApplicationId::new("management-application").unwrap();
    for (to, approvals, at) in [
        (
            ApplicationLifecycleState::InReview,
            RecordedApprovals::none(),
            3_000,
        ),
        (
            ApplicationLifecycleState::Active,
            RecordedApprovals::new(vec![
                ApprovalReference::new("approval-one").unwrap(),
                ApprovalReference::new("approval-two").unwrap(),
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
        committed
            .transition(TransitionApplication {
                application: management.clone(),
                to,
                reason: TransitionReason::new("management-change").unwrap(),
                approvals,
                actor_role: ADMIN,
                now: UnixSeconds(at),
            })
            .unwrap();
    }
    let restored_evolved = load(&rows_of(&committed)).unwrap();
    assert!(!restored_evolved.requires_genesis());
    assert_eq!(
        restored_evolved.lifecycle_state(&management),
        Some(ApplicationLifecycleState::Suspended)
    );
    assert_eq!(restored_evolved.application_count(), 2);
    assert_eq!(
        restored_evolved
            .genesis_disposition()
            .unwrap()
            .attempt()
            .as_str(),
        "evolved-attempt"
    );
}

#[test]
fn remediation_idten_05_genesis_round_trip() {
    let mut registry = ApplicationRegistry::new();
    registry
        .stage_genesis_registry(request(
            plan("Management"),
            "idten-05-genesis",
            UnixSeconds(2_000),
        ))
        .unwrap();
    let rows = rows_of(&registry);
    let restored = load(&rows).unwrap();
    assert_eq!(
        restored.genesis_disposition().unwrap().attempt().as_str(),
        "idten-05-genesis"
    );
    assert_eq!(rows_of(&restored), rows);
    assert_eq!(state(&restored), state(&registry));
}
