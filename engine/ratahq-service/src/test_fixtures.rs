//! Shared in-crate fixtures for the write-path profile harness and the staging oracle.
//!
//! Adapted from `tests/consumer_restart_replay.rs`, with the production retention bounds from
//! `ratahq-api`'s bootstrap so sealed client authority grows the way a serving instance does.

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{Signer, SigningKey};
use ratahq_authn::{
    AssuranceCatalog, AssuranceProfile, AssuranceProfileId, FactorClass, ProviderNamespaceId,
    ProviderRouteRegistry, StepUpBoundary,
};
use ratahq_engine::{
    AdmissionPolicySet, AnchorDesignation, AssertedControl, AuthorityGroup, AuthorityGroupId,
    AuthorityPolicy, ControlReceiptContent, ControllerId, DisplayAnnex, EvidenceEpochId,
    FirstPartyControlRoster, IssuerId, Observation, OperatorPrincipal, PolicyScopeId, Rational,
    SignedControlReceipt, SnapshotEpoch, SubjectId,
};
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, AssuranceTierId, AttemptId,
        ConsequenceClass, CredentialReference, Environment, IntegrationCapabilityId,
        OperatorReference, PolicyVersion, QuotaClass, QuotaProfileId, ResidencyProfileId, TenantId,
        TenantKind, TransitionReason, UnixSeconds,
    },
    lifecycle::RecordedApprovals,
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, QuotaProfileWire, TenantRecord, TenantRecordWire,
    },
};

use crate::{
    AffectedParties, ApplicationActivationDecision, ApprovedConsumerPackage,
    ConsumerSubmissionCommand, ContributionClaimEnvelope, ContributionClaimType,
    ContributionEvidenceKind, ContributionOrigin, ContributionPeriod, ContributionPurpose,
    ContributionSensitivity, InitialManagementAuthority, LocalGenesisApproval, RetentionPolicy,
    ServiceConfig, SnapshotInput, TestimonyVantage, TypedContributionClaim,
    client_auth::{RegisteredWorkloadClient, WorkloadGrant},
    custody::CustodyMaterial,
    service::InstanceId,
};

pub(crate) const OPERATOR: &str = "operator-write-path";
pub(crate) const ATTEMPT: &str = "attempt-write-path";
pub(crate) const NOW: u64 = 2_000;
pub(crate) const MANAGEMENT_CLIENT: &str = "client-management-write-path";
pub(crate) const MANAGEMENT_KEY: &str = "management-write-path-key";
pub(crate) const MANAGEMENT_SEED: u8 = 21;
pub(crate) const CONSUMER_CLIENT: &str = "client-consumer-write-path";
pub(crate) const CONSUMER_KEY: &str = "consumer-write-path-key";
pub(crate) const CONSUMER_SEED: u8 = 22;
pub(crate) const CONSUMER_APPLICATION: &str = "application-consumer-write-path";

pub(crate) fn signing_key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn quota(profile: &str, ceiling: u64) -> QuotaProfile {
    QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new(profile).unwrap(),
        ceilings: QuotaClass::ALL
            .into_iter()
            .map(|class| (class, ceiling))
            .collect(),
    })
    .unwrap()
}

fn management_tenant() -> TenantRecordWire {
    TenantRecordWire {
        tenant: TenantId::new("tenant-management").unwrap(),
        kind: TenantKind::Ordinary,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Management tenant".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        accountable_operator: OperatorReference::new("operator-custodian").unwrap(),
        created_at: UnixSeconds(1_000),
    }
}

pub(crate) fn plan() -> GenesisRegistryPlan {
    let credential = CredentialReference::new("credential-management-v1").unwrap();
    let tenant = TenantRecord::new(management_tenant()).unwrap();
    let application = ApplicationRecord::new(ApplicationRecordWire {
        application: ApplicationId::new("application-management").unwrap(),
        owning_tenant: TenantId::new("tenant-management").unwrap(),
        environment: Environment::Production,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Management application".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        verified_operator: OperatorReference::new("operator-custodian").unwrap(),
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: BTreeSet::from([
            IntegrationCapabilityId::new("registry-admin").unwrap()
        ]),
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: quota("quota-standard", 100),
        residency_profile: ResidencyProfileId::new("global").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([credential.clone()]),
        predecessor: None,
    })
    .unwrap();
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new("deployment-write-path").unwrap(),
        GenesisIdentity::new("identity-write-path").unwrap(),
        tenant,
        application,
        credential,
        None,
        UnixSeconds(10_000),
    )
    .unwrap()
}

pub(crate) fn config() -> ServiceConfig {
    let profile = AssuranceProfileId::new("assurance.passkey.v1").unwrap();
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-write-path").unwrap(),
        control_scope: (
            ratahq_authz::TenantId::new("tenant-control").unwrap(),
            ratahq_authz::ApplicationId::new("application-control").unwrap(),
        ),
        local_genesis_approval: Some(
            LocalGenesisApproval::new(AttemptId::new(ATTEMPT).unwrap(), &plan()).unwrap(),
        ),
        handle_key: HandleDerivationKey::new("write-path-handle-key").unwrap(),
        custody: CustodyMaterial {
            identity_snapshot: [1; 32],
            authn_snapshot: [2; 32],
            authz_snapshot: [3; 32],
            session_signing: [4; 32],
            directory_snapshot: [5; 32],
            registry_snapshot: [6; 32],
            session_signing_key_id: "session-key.v1".to_owned(),
            evidence: crate::EvidenceCustodyMaterial::default(),
        },
        contextual_evidence: crate::ContextualEvidenceCatalog::default(),
        assurance_catalog: AssuranceCatalog::new(
            BTreeMap::from([(
                profile.clone(),
                AssuranceProfile {
                    profile: profile.clone(),
                    factor_class: FactorClass::Passkey,
                    permitted_provider_namespaces: BTreeSet::from([ProviderNamespaceId::new(
                        "namespace.first-party",
                    )
                    .unwrap()]),
                    requires_user_verification: true,
                    absolute_session_lifetime_seconds: 3_600,
                    idle_session_lifetime_seconds: 900,
                    rank: 10,
                    step_up_boundaries: BTreeSet::from([StepUpBoundary::Export]),
                },
            )]),
            profile,
        )
        .unwrap(),
        max_authentication_fact_age_seconds: 300,
        provider_routes: ProviderRouteRegistry::default(),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Admission policies for the two rostered subjects, issued by signing key 31.
fn admission_policies() -> AdmissionPolicySet {
    let issuer = IssuerId::new("issuer-control").unwrap();
    let group = AuthorityGroupId::new("authority-one").unwrap();
    let policies = ["alice", "bob"]
        .into_iter()
        .map(|subject| {
            let subject = SubjectId::new(subject).unwrap();
            let policy = AuthorityPolicy::new(
                OperatorPrincipal::new(OPERATOR).unwrap(),
                subject.clone(),
                EvidenceEpochId::new("evidence-v1").unwrap(),
                PolicyScopeId::new("policy-v1").unwrap(),
                BTreeMap::from([(
                    group.clone(),
                    AuthorityGroup {
                        members: BTreeMap::from([(
                            issuer.clone(),
                            hex(signing_key(31).verifying_key().as_bytes()),
                        )]),
                    },
                )]),
                1,
            )
            .unwrap();
            (subject, policy)
        })
        .collect();
    AdmissionPolicySet::new(policies).unwrap()
}

/// A control receipt for `subject`, signed by the admission policies' issuer.
pub(crate) fn evidence(subject: &str) -> SignedControlReceipt {
    let content = ControlReceiptContent {
        issuer: IssuerId::new("issuer-control").unwrap(),
        subject: SubjectId::new(subject).unwrap(),
        evidence_epoch: EvidenceEpochId::new("evidence-v1").unwrap(),
        policy_scope: PolicyScopeId::new("policy-v1").unwrap(),
        asserted_control: AssertedControl::Independent,
    };
    let signature = signing_key(31).sign(&content.signing_message());
    SignedControlReceipt {
        content,
        signature_hex: hex(&signature.to_bytes()),
    }
}

/// A two-subject trust submission with evidence for both subjects.
pub(crate) fn submission(key: &str) -> ConsumerSubmissionCommand {
    ConsumerSubmissionCommand {
        idempotency_key: format!("test_{key:_<22}"),
        created_at_unix_seconds: NOW,
        expected_grant_epoch: 1,
        snapshot: SnapshotInput {
            snapshot_epoch: SnapshotEpoch::new("snapshot-v1").unwrap(),
            subjects: vec![
                SubjectId::new("alice").unwrap(),
                SubjectId::new("bob").unwrap(),
            ],
            anchors: vec![AnchorDesignation {
                subject: SubjectId::new("alice").unwrap(),
                raw_weight: Rational::new(1, 1),
            }],
            observations: vec![Observation {
                source: SubjectId::new("alice").unwrap(),
                target: SubjectId::new("bob").unwrap(),
                dependency: ratahq_engine::DependencyId::new("dependency-one").unwrap(),
                affirmative: 3,
                adverse: 1,
            }],
            display: DisplayAnnex::default(),
        },
        evidence: vec![evidence("alice"), evidence("bob")],
    }
}

/// Production retention bounds (`ratahq-api` bootstrap): 10 000 assertion replays, 1 024 tokens.
pub(crate) fn initial_management_authority() -> InitialManagementAuthority {
    let policies = admission_policies();
    let template = ApplicationRecordWire {
        application: ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
        owning_tenant: TenantId::new("tenant-management").unwrap(),
        environment: Environment::Production,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Write-path consumer".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        verified_operator: OperatorReference::new("operator-custodian").unwrap(),
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: BTreeSet::from([
            IntegrationCapabilityId::new("trust-submit").unwrap()
        ]),
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: quota("quota-consumer", 50),
        residency_profile: ResidencyProfileId::new("global").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([CredentialReference::new(
            "credential-consumer-write-path",
        )
        .unwrap()]),
        predecessor: None,
    };
    InitialManagementAuthority {
        registration: RegisteredWorkloadClient {
            client_id: MANAGEMENT_CLIENT.to_owned(),
            token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
            key_id: MANAGEMENT_KEY.to_owned(),
            verifying_key: signing_key(MANAGEMENT_SEED).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: "workload-management-write-path".to_owned(),
            application_id: "application-management".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-management-v1".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: MANAGEMENT_CLIENT.to_owned(),
            workload_id: "workload-management-write-path".to_owned(),
            application_id: "application-management".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            audience: "ratahq-consumer-api".to_owned(),
            purpose: "consumer-management".to_owned(),
            scopes: vec!["management-onboard".to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: 3_000,
        },
        approved_packages: vec![ApprovedConsumerPackage {
            tenant_template: management_tenant(),
            application_template: template,
            registration: RegisteredWorkloadClient {
                client_id: CONSUMER_CLIENT.to_owned(),
                token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
                key_id: CONSUMER_KEY.to_owned(),
                verifying_key: signing_key(CONSUMER_SEED).verifying_key().to_bytes(),
                enabled: true,
                client_epoch: 1,
                key_epoch: 1,
                workload_id: "workload-consumer-write-path".to_owned(),
                application_id: CONSUMER_APPLICATION.to_owned(),
                tenant_id: "tenant-management".to_owned(),
                environment: "production".to_owned(),
                credential_reference: "credential-consumer-write-path".to_owned(),
            },
            grant: WorkloadGrant {
                client_id: CONSUMER_CLIENT.to_owned(),
                workload_id: "workload-consumer-write-path".to_owned(),
                application_id: CONSUMER_APPLICATION.to_owned(),
                tenant_id: "tenant-management".to_owned(),
                environment: "production".to_owned(),
                audience: "ratahq-consumer-api".to_owned(),
                purpose: "trust-computation".to_owned(),
                scopes: vec!["trust-submit".to_owned()],
                mandate_epoch: 1,
                grant_epoch: 1,
                policy_root_epoch: 1,
                expires_at: 3_000,
            },
            roster: FirstPartyControlRoster {
                operator_principal: OperatorPrincipal::new(OPERATOR).unwrap(),
                entries: BTreeMap::from([
                    (
                        SubjectId::new("alice").unwrap(),
                        ControllerId::new("alice-owner").unwrap(),
                    ),
                    (
                        SubjectId::new("bob").unwrap(),
                        ControllerId::new("bob-owner").unwrap(),
                    ),
                ]),
            },
            admission_policies: policies,
            activation: ApplicationActivationDecision {
                approvals: RecordedApprovals::new([
                    ApprovalReference::new("write-path-consumer-approval-one").unwrap(),
                    ApprovalReference::new("write-path-consumer-approval-two").unwrap(),
                ])
                .unwrap(),
                reason: TransitionReason::new("reviewed-write-path-package").unwrap(),
                effective_at: 1_998,
            },
            application_registration_at: 1_997,
            application_credential_expires_at: 3_000,
        }],
        management_activation: ApplicationActivationDecision {
            approvals: RecordedApprovals::new([
                ApprovalReference::new("write-path-management-approval-one").unwrap(),
                ApprovalReference::new("write-path-management-approval-two").unwrap(),
            ])
            .unwrap(),
            reason: TransitionReason::new("reviewed-write-path-management").unwrap(),
            effective_at: 1_900,
        },
        retention_policy: RetentionPolicy {
            idempotency_max_age_seconds: 600,
            idempotency_max_future_skew_seconds: 10,
            replay_horizon_seconds: 610,
            max_assertion_replays: 10_000,
            max_tokens: 1_024,
        },
    }
}

fn base64url(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let word = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        output.push(char::from(TABLE[((word >> 18) & 63) as usize]));
        output.push(char::from(TABLE[((word >> 12) & 63) as usize]));
        if chunk.len() > 1 {
            output.push(char::from(TABLE[((word >> 6) & 63) as usize]));
        }
        if chunk.len() > 2 {
            output.push(char::from(TABLE[(word & 63) as usize]));
        }
    }
    output
}

/// A signed client assertion for the token endpoint.
pub(crate) fn assertion(client: &str, kid: &str, seed: u8, jti: &str) -> String {
    let header = format!(r#"{{"alg":"EdDSA","kid":"{kid}","typ":"JWT"}}"#);
    let claims = format!(
        r#"{{"iss":"{client}","sub":"{client}","aud":"https://api.ratahq.test/v1/token","iat":{NOW},"exp":{},"jti":"{jti}"}}"#,
        NOW + 120
    );
    let input = format!(
        "{}.{}",
        base64url(header.as_bytes()),
        base64url(claims.as_bytes())
    );
    let signature = signing_key(seed).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

pub(crate) fn typed_claim(claim_id: &str, subject: &str) -> TypedContributionClaim {
    TypedContributionClaim {
        claim_id: claim_id.to_owned(),
        signal_type: "test:affirmation/v1".to_owned(),
        evidence_kind: ContributionEvidenceKind::HumanTestimony,
        category: ContributionClaimType::Affirmation,
        origin: ContributionOrigin::Human,
        envelope: ContributionClaimEnvelope {
            actor: "actor".to_owned(),
            subject: subject.to_owned(),
            protected_origin_attribution: "origin".to_owned(),
            activity_context: "context".to_owned(),
            witness_source: "source".to_owned(),
            vantage: Some(TestimonyVantage::Direct),
            authority: "authority".to_owned(),
            audience_purpose: ContributionPurpose::LivingRecord,
            evidence_uris: vec!["test://evidence/affirmation".to_owned()],
            known_gaps: "none".to_owned(),
            activity_at_unix_seconds: NOW - 10,
            observed_at_unix_seconds: NOW - 9,
            claimed_at_unix_seconds: NOW - 8,
            book_open_at_unix_seconds: NOW - 20,
            consent_grant_id: "grant".to_owned(),
            consent_recipient: "recipient".to_owned(),
            consent_period: ContributionPeriod {
                starts_at_unix_seconds: NOW - 100,
                ends_at_unix_seconds: NOW + 100,
            },
            contest_path: "contest".to_owned(),
            sensitivity: ContributionSensitivity::MemberVisible,
            processing_basis: "basis".to_owned(),
            jurisdiction: "jurisdiction".to_owned(),
            affected_parties: AffectedParties::Available(vec![]),
            accountable_operator: "operator".to_owned(),
        },
        domain: None,
        claim_text: None,
        basis: None,
        modifier: None,
        stake: None,
        outcome: None,
        criteria: None,
        role_label: None,
        period: None,
        assisted_by: None,
        supersedes: None,
        value: Some(serde_json::json!({"expression": "negative"})),
        incentive_context: None,
    }
}
