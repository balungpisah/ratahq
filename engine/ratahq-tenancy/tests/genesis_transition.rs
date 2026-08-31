#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{Signer, SigningKey};
use ratahq_tenancy::{
    ApplicationRegistry, GenesisDeploymentId, GenesisIdentity, GenesisPlanDigest,
    GenesisPublicationRevision, GenesisRegistryPlan, GenesisRegistryRequest, ResolutionOutcome,
    TenancyError,
    credential::CredentialLedger,
    domain::{
        ApplicationId, ApplicationLifecycleState, AssuranceTierId, AttemptId, ConsequenceClass,
        CredentialReference, Environment, IntegrationCapabilityId, OperatorReference,
        PolicyVersion, QuotaClass, QuotaProfileId, RegistryRole, ResidencyProfileId, TenantId,
        TenantKind, TransitionReason, UnixSeconds,
    },
    lifecycle::RecordedApprovals,
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, QuotaProfileWire, TenantRecord, TenantRecordWire,
    },
    registry::{RegisterApplication, TransitionApplication},
    snapshot::{
        REGISTRY_SNAPSHOT_SIGNING_DOMAIN, RegistrySnapshotSigner, RegistrySnapshotVerifyingKey,
        SealedRegistrySnapshot,
    },
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const ADMIN: RegistryRole = RegistryRole::TenantApplicationAdministrator;
const SIGNING_SECRET: [u8; 32] = [71; 32];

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
        predecessor: None,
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

fn signer() -> RegistrySnapshotSigner {
    RegistrySnapshotSigner::from_custody_secret(SIGNING_SECRET)
}

fn verifying() -> RegistrySnapshotVerifyingKey {
    RegistrySnapshotVerifyingKey::from_configured_hex(&signer().verification_key_hex()).unwrap()
}

fn sign_document(document: Value) -> SealedRegistrySnapshot {
    let snapshot = serde_json::to_vec(&document).unwrap();
    let digest = format!("sha256:{:x}", Sha256::digest(&snapshot));
    let snapshot_hex = snapshot
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let mut message = Vec::new();
    for field in [
        REGISTRY_SNAPSHOT_SIGNING_DOMAIN,
        digest.as_str(),
        snapshot_hex.as_str(),
    ] {
        message.extend_from_slice(&(field.len() as u64).to_be_bytes());
        message.extend_from_slice(field.as_bytes());
    }
    let signature = SigningKey::from_bytes(&SIGNING_SECRET).sign(&message);
    let signature_hex = signature
        .to_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    SealedRegistrySnapshot {
        snapshot,
        signature_hex,
    }
}

fn document(sealed: &SealedRegistrySnapshot) -> Value {
    serde_json::from_slice(&sealed.snapshot).unwrap()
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
        Ok(ResolutionOutcome::Suspended { application })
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
fn genesis_requirement_distinguishes_fresh_completed_and_legacy_state() {
    let seal_key = signer();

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

    let mut legacy = ApplicationRegistry::new();
    legacy
        .register_tenant(management_tenant("legacy-tenant", "Legacy"), ADMIN)
        .unwrap();
    let mut legacy_document = document(&legacy.seal(&seal_key).unwrap());
    legacy_document.as_object_mut().unwrap().remove("genesis");
    let mut restored_legacy =
        ApplicationRegistry::restore_sealed(&sign_document(legacy_document), &verifying()).unwrap();
    assert!(!restored_legacy.requires_genesis());
    assert!(restored_legacy.genesis_disposition().is_none());
    assert!(matches!(
        restored_legacy.stage_genesis_registry(request(
            plan("Management"),
            "requirement-legacy-reopen-attempt",
            UnixSeconds(2_000),
        )),
        Err(TenancyError::GenesisPermanentlyIneligible)
    ));
}

#[test]
fn genesis_publication_revision_is_immutable_and_restorable() {
    assert!(matches!(
        GenesisPublicationRevision::new(0),
        Err(TenancyError::GenesisPublicationRevisionInvalid { revision: 0 })
    ));

    let seal_key = signer();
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
    let committed = registry.seal(&seal_key).unwrap();

    let replay = registry
        .stage_genesis_registry(request_at_revision(
            original_plan.clone(),
            "revision-attempt",
            UnixSeconds(9_000),
            7,
        ))
        .unwrap();
    assert_eq!(replay, receipt);
    assert_eq!(registry.seal(&seal_key).unwrap(), committed);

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
    assert_eq!(registry.seal(&seal_key).unwrap(), committed);

    let mut restored = ApplicationRegistry::restore_sealed(&committed, &verifying()).unwrap();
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

    let mut zero_revision = document(&committed);
    zero_revision["genesis"]["disposition"]["publication_revision"] = json!(0);
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&sign_document(zero_revision), &verifying()),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));

    let mut missing_revision = document(&committed);
    missing_revision["genesis"]["disposition"]
        .as_object_mut()
        .unwrap()
        .remove("publication_revision");
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&sign_document(missing_revision), &verifying()),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));
}

#[test]
fn genesis_refusals_are_atomic_and_exhaustive() {
    let seal_key = signer();

    let mut expired = ApplicationRegistry::new();
    let before = expired.seal(&seal_key).unwrap();
    assert!(matches!(
        expired.stage_genesis_registry(request(
            plan("Management"),
            "expired-attempt",
            UnixSeconds(5_001)
        )),
        Err(TenancyError::GenesisPlanExpired { .. })
    ));
    assert_eq!(expired.seal(&seal_key).unwrap(), before);

    let mut premature = ApplicationRegistry::new();
    let before = premature.seal(&seal_key).unwrap();
    assert!(matches!(
        premature.stage_genesis_registry(request(
            plan("Management"),
            "premature-attempt",
            UnixSeconds(999)
        )),
        Err(TenancyError::GenesisPlanMalformed { .. })
    ));
    assert_eq!(premature.seal(&seal_key).unwrap(), before);

    let mut expired_credential = ApplicationRegistry::new();
    let before = expired_credential.seal(&seal_key).unwrap();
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
    assert_eq!(expired_credential.seal(&seal_key).unwrap(), before);

    let mut mutated = ApplicationRegistry::new();
    let before = mutated.seal(&seal_key).unwrap();
    let original = plan("Management");
    let mut bad_request = request(original, "mutated-attempt", UnixSeconds(2_000));
    bad_request.expected_plan_digest =
        GenesisPlanDigest::from_canonical_sha256(format!("sha256:{}", "0".repeat(64))).unwrap();
    assert!(matches!(
        mutated.stage_genesis_registry(bad_request),
        Err(TenancyError::GenesisPlanDigestMismatch { .. })
    ));
    assert_eq!(mutated.seal(&seal_key).unwrap(), before);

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

    let mut partial = ApplicationRegistry::new();
    partial
        .register_tenant(management_tenant("existing-tenant", "Existing"), ADMIN)
        .unwrap();
    let before = partial.seal(&seal_key).unwrap();
    assert!(matches!(
        partial.stage_genesis_registry(request(
            plan("Management"),
            "partial-attempt",
            UnixSeconds(2_000)
        )),
        Err(TenancyError::GenesisPermanentlyIneligible)
    ));
    assert_eq!(partial.seal(&seal_key).unwrap(), before);

    let mut completed = ApplicationRegistry::new();
    let original_plan = plan("Management");
    let original_receipt = completed
        .stage_genesis_registry(request(
            original_plan.clone(),
            "committed-attempt",
            UnixSeconds(2_000),
        ))
        .unwrap();
    let committed = completed.seal(&seal_key).unwrap();

    let replay_receipt = completed
        .stage_genesis_registry(request(
            original_plan,
            "committed-attempt",
            UnixSeconds(9_000),
        ))
        .unwrap();
    assert_eq!(replay_receipt, original_receipt);
    assert_eq!(completed.seal(&seal_key).unwrap(), committed);

    assert!(matches!(
        completed.stage_genesis_registry(request(
            plan("Mutated management"),
            "committed-attempt",
            UnixSeconds(2_000)
        )),
        Err(TenancyError::GenesisPlanDigestMismatch { .. })
    ));
    assert_eq!(completed.seal(&seal_key).unwrap(), committed);

    assert!(matches!(
        completed.stage_genesis_registry(request(
            plan("Management"),
            "second-attempt",
            UnixSeconds(2_000)
        )),
        Err(TenancyError::GenesisAlreadyCompleted { .. })
    ));
    assert_eq!(completed.seal(&seal_key).unwrap(), committed);
}

#[test]
fn genesis_disposition_survives_and_revalidates_restore() {
    let seal_key = signer();
    let mut registry = ApplicationRegistry::new();
    let receipt = registry
        .stage_genesis_registry(request(
            plan("Management"),
            "restore-attempt",
            UnixSeconds(2_000),
        ))
        .unwrap();
    let sealed = registry.seal(&seal_key).unwrap();

    let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying()).unwrap();
    assert_eq!(restored.genesis_disposition().unwrap().receipt(), receipt);
    assert_eq!(restored.seal(&seal_key).unwrap(), sealed);

    let mut unsigned_forgery = sealed.clone();
    unsigned_forgery.snapshot.push(b' ');
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&unsigned_forgery, &verifying()),
        Err(TenancyError::SnapshotSignatureInvalid { .. })
    ));

    let mut forged_digest = document(&sealed);
    forged_digest["genesis"]["disposition"]["plan_digest"] =
        json!(format!("sha256:{}", "0".repeat(64)));
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&sign_document(forged_digest), &verifying()),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));

    let mut missing = document(&sealed);
    missing.as_object_mut().unwrap().remove("genesis");
    let mut restored_missing =
        ApplicationRegistry::restore_sealed(&sign_document(missing), &verifying()).unwrap();
    assert!(matches!(
        restored_missing.stage_genesis_registry(request(
            plan("Management"),
            "missing-disposition-reopen-attempt",
            UnixSeconds(2_000),
        )),
        Err(TenancyError::GenesisPermanentlyIneligible)
    ));

    let mut missing_initial_credential = document(&sealed);
    missing_initial_credential["credentials"] =
        serde_json::to_value(CredentialLedger::new()).unwrap();
    assert!(matches!(
        ApplicationRegistry::restore_sealed(
            &sign_document(missing_initial_credential),
            &verifying()
        ),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));

    let contradictory_plan = plan("Contradictory management");
    let contradictory_digest = contradictory_plan.canonical_digest().unwrap();
    let mut contradictory = document(&sealed);
    contradictory["genesis"]["disposition"]["plan"] =
        serde_json::to_value(contradictory_plan).unwrap();
    contradictory["genesis"]["disposition"]["plan_digest"] = json!(contradictory_digest.as_str());
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&sign_document(contradictory), &verifying()),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));

    let mut reopened = document(&sealed);
    reopened["genesis"] = json!({ "state": "never-attempted" });
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&sign_document(reopened), &verifying()),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));

    // A genuinely empty snapshot from before the genesis field existed remains safe: it can
    // restore only as empty-and-eligible, never by erasing a completed disposition.
    let empty = ApplicationRegistry::new().seal(&seal_key).unwrap();
    let mut pre_genesis = document(&empty);
    pre_genesis.as_object_mut().unwrap().remove("genesis");
    let mut restored_pre_genesis =
        ApplicationRegistry::restore_sealed(&sign_document(pre_genesis), &verifying()).unwrap();
    restored_pre_genesis
        .stage_genesis_registry(request(
            plan("Management"),
            "safe-pre-genesis-attempt",
            UnixSeconds(2_000),
        ))
        .unwrap();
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
        ("/application/predecessor", json!("prior-management-app")),
    ] {
        let mut invalid = base_value.clone();
        *invalid.pointer_mut(pointer).unwrap() = replacement;
        assert!(serde_json::from_value::<GenesisRegistryPlan>(invalid).is_err());
    }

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
fn genesis_restore_matrix_handles_legacy_partial_and_evolved_states() {
    let seal_key = signer();

    let empty = ApplicationRegistry::new().seal(&seal_key).unwrap();
    let mut legacy_empty = document(&empty);
    legacy_empty.as_object_mut().unwrap().remove("genesis");
    let legacy_empty = sign_document(legacy_empty);
    let restored_empty = ApplicationRegistry::restore_sealed(&legacy_empty, &verifying()).unwrap();
    assert!(restored_empty.genesis_disposition().is_none());

    let mut explicit_legacy_empty = document(&empty);
    explicit_legacy_empty["genesis"] = json!({ "state": "legacy-ineligible" });
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&sign_document(explicit_legacy_empty), &verifying()),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));

    let mut legacy_nonempty_registry = ApplicationRegistry::new();
    legacy_nonempty_registry
        .register_tenant(management_tenant("legacy-tenant", "Legacy"), ADMIN)
        .unwrap();
    let explicit_legacy_nonempty = legacy_nonempty_registry.seal(&seal_key).unwrap();
    ApplicationRegistry::restore_sealed(&explicit_legacy_nonempty, &verifying()).unwrap();

    let mut missing_legacy_disposition = document(&explicit_legacy_nonempty);
    missing_legacy_disposition
        .as_object_mut()
        .unwrap()
        .remove("genesis");
    let mut restored_legacy_nonempty = ApplicationRegistry::restore_sealed(
        &sign_document(missing_legacy_disposition),
        &verifying(),
    )
    .unwrap();
    assert!(matches!(
        restored_legacy_nonempty.stage_genesis_registry(request(
            plan("Management"),
            "legacy-reopen-attempt",
            UnixSeconds(2_000),
        )),
        Err(TenancyError::GenesisPermanentlyIneligible)
    ));
    let resealed_legacy_nonempty = document(&restored_legacy_nonempty.seal(&seal_key).unwrap());
    assert_eq!(
        resealed_legacy_nonempty["genesis"],
        json!({ "state": "legacy-ineligible" })
    );

    let mut never_attempted_nonempty = document(&explicit_legacy_nonempty);
    never_attempted_nonempty["genesis"] = json!({ "state": "never-attempted" });
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&sign_document(never_attempted_nonempty), &verifying()),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));

    let mut committed = ApplicationRegistry::new();
    committed
        .stage_genesis_registry(request(
            plan("Management"),
            "evolved-attempt",
            UnixSeconds(2_000),
        ))
        .unwrap();
    let committed_seal = committed.seal(&seal_key).unwrap();

    let mut absent_application = document(&committed_seal);
    absent_application["applications"] = json!({});
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&sign_document(absent_application), &verifying()),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));

    let mut mismatched_tenant = document(&committed_seal);
    mismatched_tenant["tenants"]["management-tenant"] =
        serde_json::to_value(management_tenant("management-tenant", "Mutated")).unwrap();
    assert!(matches!(
        ApplicationRegistry::restore_sealed(&sign_document(mismatched_tenant), &verifying()),
        Err(TenancyError::RestoreRevalidationFailed { .. })
    ));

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
    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        committed
            .transition(TransitionApplication {
                application: ApplicationId::new("management-application").unwrap(),
                to,
                reason: TransitionReason::new("management-succession").unwrap(),
                approvals: RecordedApprovals::none(),
                actor_role: ADMIN,
                now: UnixSeconds(at),
                reactivation_credential: None,
                reactivation_rotation_window: None,
            })
            .unwrap();
    }
    let evolved = committed.seal(&seal_key).unwrap();
    let restored_evolved = ApplicationRegistry::restore_sealed(&evolved, &verifying()).unwrap();
    assert!(restored_evolved.is_reserved(&ApplicationId::new("management-application").unwrap()));
    assert_eq!(restored_evolved.application_count(), 1);
    assert_eq!(
        restored_evolved
            .genesis_disposition()
            .unwrap()
            .attempt()
            .as_str(),
        "evolved-attempt"
    );
}
