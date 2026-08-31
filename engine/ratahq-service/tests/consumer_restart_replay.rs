#![allow(clippy::unwrap_used)]

use ed25519_dalek::{Signer, SigningKey};
use std::{
    collections::{BTreeMap, BTreeSet},
    future::{Future, pending},
    sync::Arc,
    sync::atomic::{AtomicBool, Ordering},
    task::{Context, Poll, Waker},
};

use ratahq_authn::{
    AssuranceCatalog, AssuranceProfile, AssuranceProfileId, FactorClass, ProviderNamespaceId,
    ProviderRouteRegistry, StepUpBoundary,
};
use ratahq_engine::{
    AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
    EvidenceEpochId, ExecutionArtifact, FirstPartyControlRoster, IssuerId, MechanismManifest,
    ObservationSnapshot, OperatorPrincipal, PolicyScopeId, SubjectId,
};
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    ApplicationActivationDecision, ApprovedConsumerPackage, InitialManagementAuthority,
    LocalGenesisApproval, ManagementOnboardingCommand, PersistedService, RetentionPolicy,
    ServiceConfig, ServiceError,
    client_auth::{
        CLIENT_ASSERTION_TYPE, ClientAssertionRequest, RegisteredWorkloadClient, TokenEntropy,
        WorkloadGrant,
    },
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store::{
    AtomicServiceOperationOutcome, InMemoryStore, JournalRecord, OperationKey, OperationRecord,
    SealedRegistrySnapshot, SealedServiceSnapshot, SnapshotRevision, Store, StoreError,
    StoredRegistrySnapshot, StoredServiceSnapshot,
};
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

const OPERATOR: &str = "operator-complete-state";
const ATTEMPT: &str = "attempt-complete-state";

#[derive(Clone, Default)]
struct SharedStore {
    inner: Arc<InMemoryStore>,
    block_service_put: Arc<AtomicBool>,
    fail_after_service_put: Arc<AtomicBool>,
}

impl Store for SharedStore {
    async fn put_roster(&self, value: &FirstPartyControlRoster) -> Result<(), StoreError> {
        self.inner.put_roster(value).await
    }
    async fn get_roster(
        &self,
        key: &OperatorPrincipal,
    ) -> Result<Option<FirstPartyControlRoster>, StoreError> {
        self.inner.get_roster(key).await
    }
    async fn put_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedRegistrySnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        self.inner
            .put_registry_snapshot(operator, snapshot, expected)
            .await
    }
    async fn get_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredRegistrySnapshot>, StoreError> {
        self.inner.get_registry_snapshot(operator).await
    }
    async fn put_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        if self.block_service_put.load(Ordering::SeqCst) {
            pending::<()>().await;
        }
        let revision = self
            .inner
            .put_service_snapshot(operator, snapshot, expected)
            .await?;
        if self.fail_after_service_put.swap(false, Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected lost complete-state acknowledgement".to_owned(),
            });
        }
        Ok(revision)
    }
    async fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        self.inner.get_service_snapshot(operator).await
    }
    async fn put_service_snapshot_and_operation(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: SnapshotRevision,
        operation: &OperationRecord,
        prune_before_unix_seconds: u64,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        if self.block_service_put.load(Ordering::SeqCst) {
            pending::<()>().await;
        }
        let outcome = self
            .inner
            .put_service_snapshot_and_operation(
                operator,
                snapshot,
                expected,
                operation,
                prune_before_unix_seconds,
            )
            .await?;
        if self.fail_after_service_put.swap(false, Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected lost atomic acknowledgement".to_owned(),
            });
        }
        Ok(outcome)
    }
    async fn get_operation(
        &self,
        operator: &OperatorPrincipal,
        key: &OperationKey,
    ) -> Result<Option<OperationRecord>, StoreError> {
        self.inner.get_operation(operator, key).await
    }
    async fn put_snapshot(&self, value: &ObservationSnapshot) -> Result<(), StoreError> {
        self.inner.put_snapshot(value).await
    }
    async fn get_snapshot(
        &self,
        consumer: &str,
        epoch: &str,
    ) -> Result<Option<ObservationSnapshot>, StoreError> {
        self.inner.get_snapshot(consumer, epoch).await
    }
    async fn put_manifest(&self, value: &MechanismManifest) -> Result<(), StoreError> {
        self.inner.put_manifest(value).await
    }
    async fn get_manifest(&self, digest: &str) -> Result<Option<MechanismManifest>, StoreError> {
        self.inner.get_manifest(digest).await
    }
    async fn put_artifact(&self, value: &ExecutionArtifact) -> Result<String, StoreError> {
        self.inner.put_artifact(value).await
    }
    async fn get_artifact(&self, digest: &str) -> Result<Option<ExecutionArtifact>, StoreError> {
        self.inner.get_artifact(digest).await
    }
    async fn journal(&self, after: u64, limit: usize) -> Result<Vec<JournalRecord>, StoreError> {
        self.inner.journal(after, limit).await
    }
}

fn plan() -> GenesisRegistryPlan {
    let credential = CredentialReference::new("credential-management-v1").unwrap();
    let tenant = TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new("tenant-management").unwrap(),
        kind: TenantKind::Ordinary,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Management tenant".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        accountable_operator: OperatorReference::new("operator-custodian").unwrap(),
        created_at: UnixSeconds(1_000),
    })
    .unwrap();
    let quota = QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new("quota-standard").unwrap(),
        ceilings: QuotaClass::ALL
            .into_iter()
            .map(|class| (class, 100))
            .collect(),
    })
    .unwrap();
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
        quota_profile: quota,
        residency_profile: ResidencyProfileId::new("global").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([credential.clone()]),
        predecessor: None,
    })
    .unwrap();
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new("deployment-complete-state").unwrap(),
        GenesisIdentity::new("identity-complete-state").unwrap(),
        tenant,
        application,
        credential,
        None,
        UnixSeconds(10_000),
    )
    .unwrap()
}

fn config() -> ServiceConfig {
    let profile = AssuranceProfileId::new("assurance.passkey.v1").unwrap();
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-complete-state").unwrap(),
        control_scope: (
            ratahq_authz::TenantId::new("tenant-control").unwrap(),
            ratahq_authz::ApplicationId::new("application-control").unwrap(),
        ),
        local_genesis_approval: Some(
            LocalGenesisApproval::new(AttemptId::new(ATTEMPT).unwrap(), &plan()).unwrap(),
        ),
        handle_key: HandleDerivationKey::new("complete-state-handle-key").unwrap(),
        custody: CustodyMaterial {
            identity_snapshot: [1; 32],
            authn_snapshot: [2; 32],
            authz_snapshot: [3; 32],
            session_signing: [4; 32],
            directory_snapshot: [5; 32],
            registry_snapshot: [6; 32],
            session_signing_key_id: "session-key.v1".to_owned(),
        },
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

fn signing_key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn initial_management_authority() -> InitialManagementAuthority {
    let subject = SubjectId::new("subject-restart").unwrap();
    let issuer = IssuerId::new("issuer-restart").unwrap();
    let issuer_key: String = signing_key(31)
        .verifying_key()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let policies = AdmissionPolicySet::new(BTreeMap::from([(
        subject.clone(),
        AuthorityPolicy::new(
            OperatorPrincipal::new(OPERATOR).unwrap(),
            subject.clone(),
            EvidenceEpochId::new("evidence-restart").unwrap(),
            PolicyScopeId::new("policy-restart").unwrap(),
            BTreeMap::from([(
                AuthorityGroupId::new("group-restart").unwrap(),
                AuthorityGroup {
                    members: BTreeMap::from([(issuer, issuer_key)]),
                },
            )]),
            1,
        )
        .unwrap(),
    )]))
    .unwrap();
    let quota = QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new("quota-consumer").unwrap(),
        ceilings: QuotaClass::ALL
            .into_iter()
            .map(|class| (class, 50))
            .collect(),
    })
    .unwrap();
    let template = ApplicationRecordWire {
        application: ApplicationId::new("application-consumer-restart").unwrap(),
        owning_tenant: TenantId::new("tenant-management").unwrap(),
        environment: Environment::Production,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Restart consumer".to_owned(),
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
        quota_profile: quota,
        residency_profile: ResidencyProfileId::new("global").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([CredentialReference::new(
            "credential-consumer-restart",
        )
        .unwrap()]),
        predecessor: None,
    };
    InitialManagementAuthority {
        registration: RegisteredWorkloadClient {
            client_id: "client-management-restart".to_owned(),
            token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
            key_id: "management-restart-key".to_owned(),
            verifying_key: signing_key(21).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: "workload-management-restart".to_owned(),
            application_id: "application-management".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-management-v1".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: "client-management-restart".to_owned(),
            workload_id: "workload-management-restart".to_owned(),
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
            tenant_template: TenantRecordWire {
                tenant: TenantId::new("tenant-management").unwrap(),
                kind: TenantKind::Ordinary,
                display: DisplayMetadata::new(DisplayMetadataWire {
                    display_name: "Management tenant".to_owned(),
                    description: String::new(),
                })
                .unwrap(),
                accountable_operator: OperatorReference::new("operator-custodian").unwrap(),
                created_at: UnixSeconds(1_000),
            },
            application_template: template,
            registration: RegisteredWorkloadClient {
                client_id: "client-consumer-restart".to_owned(),
                token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
                key_id: "consumer-restart-key".to_owned(),
                verifying_key: signing_key(22).verifying_key().to_bytes(),
                enabled: true,
                client_epoch: 1,
                key_epoch: 1,
                workload_id: "workload-consumer-restart".to_owned(),
                application_id: "application-consumer-restart".to_owned(),
                tenant_id: "tenant-management".to_owned(),
                environment: "production".to_owned(),
                credential_reference: "credential-consumer-restart".to_owned(),
            },
            grant: WorkloadGrant {
                client_id: "client-consumer-restart".to_owned(),
                workload_id: "workload-consumer-restart".to_owned(),
                application_id: "application-consumer-restart".to_owned(),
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
                entries: BTreeMap::from([(
                    subject,
                    ControllerId::new("controller-restart").unwrap(),
                )]),
            },
            admission_policies: policies,
            activation: ApplicationActivationDecision {
                approvals: RecordedApprovals::new([
                    ApprovalReference::new("restart-consumer-approval-one").unwrap(),
                    ApprovalReference::new("restart-consumer-approval-two").unwrap(),
                ])
                .unwrap(),
                reason: TransitionReason::new("reviewed-restart-package").unwrap(),
                effective_at: 1_998,
            },
            application_registration_at: 1_997,
            application_credential_expires_at: 3_000,
        }],
        management_activation: ApplicationActivationDecision {
            approvals: RecordedApprovals::new([
                ApprovalReference::new("restart-management-approval-one").unwrap(),
                ApprovalReference::new("restart-management-approval-two").unwrap(),
            ])
            .unwrap(),
            reason: TransitionReason::new("reviewed-restart-management").unwrap(),
            effective_at: 1_900,
        },
        retention_policy: RetentionPolicy {
            idempotency_max_age_seconds: 600,
            idempotency_max_future_skew_seconds: 10,
            replay_horizon_seconds: 610,
            max_operations: 128,
            max_assertion_replays: 128,
            max_tokens: 128,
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

fn management_assertion() -> String {
    let header = base64url(br#"{"alg":"EdDSA","kid":"management-restart-key","typ":"JWT"}"#);
    let claims = base64url(br#"{"iss":"client-management-restart","sub":"client-management-restart","aud":"https://api.ratahq.test/v1/token","iat":2000,"exp":2120,"jti":"restart-jti"}"#);
    let input = format!("{header}.{claims}");
    let signature = signing_key(21).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

async fn initialized(store: SharedStore) -> PersistedService<SharedStore> {
    let mut service = PersistedService::start(config(), store).await.unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();
    service
}

#[tokio::test]
async fn complete_service_state_is_atomic_and_durable() {
    let store = SharedStore::default();
    let mut service = initialized(store.clone()).await;
    service
        .commit(|service| {
            service.install_initial_management_authority(initial_management_authority())
        })
        .await
        .unwrap();
    let assertion = management_assertion();
    let token = service
        .commit(|service| {
            service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: "client-management-restart",
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([44; 32]).unwrap(),
                2_000,
            )
        })
        .await
        .unwrap()
        .access_token;

    let stored = store
        .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.revision, SnapshotRevision(3));
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(3)));
    assert_eq!(restarted.service().registry().tenant_count(), 1);
    assert_eq!(restarted.service().registry().application_count(), 1);
    restarted
        .commit(|service| {
            service.install_initial_management_authority(initial_management_authority())
        })
        .await
        .unwrap();
    let exact_revision = restarted.revision();
    let mut substituted = initial_management_authority();
    substituted.grant.purpose = "substituted-purpose".to_owned();
    assert!(matches!(
        restarted
            .commit(|service| service.install_initial_management_authority(substituted))
            .await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "management-bootstrap-mismatch"
    ));
    assert_eq!(restarted.revision(), exact_revision);
    assert!(matches!(
        restarted.commit(|service| service.exchange_client_assertion(
            ClientAssertionRequest {
                client_id: "client-management-restart",
                client_assertion_type: CLIENT_ASSERTION_TYPE,
                client_assertion: &assertion,
            },
            TokenEntropy::from_csprng([45; 32]).unwrap(),
            2_000,
        )).await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "client_assertion_replayed"
    ));
    store.fail_after_service_put.store(true, Ordering::SeqCst);
    restarted
        .commit(|service| {
            service.onboard_workload(
                &token,
                ManagementOnboardingCommand {
                    idempotency_key: "restart-onboard-key-0001".to_owned(),
                    created_at_unix_seconds: 2_000,
                    application_id: "application-consumer-restart".to_owned(),
                },
                2_000,
            )
        })
        .await
        .unwrap();
    assert_eq!(restarted.service().registry().application_count(), 2);
}

#[tokio::test]
async fn concurrent_identical_operation_rehydrates_before_followup_command() {
    let store = SharedStore::default();
    let mut first = initialized(store.clone()).await;
    first
        .commit(|service| {
            service.install_initial_management_authority(initial_management_authority())
        })
        .await
        .unwrap();
    let assertion = management_assertion();
    let token = first
        .commit(|service| {
            service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: "client-management-restart",
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([77; 32]).unwrap(),
                2_000,
            )
        })
        .await
        .unwrap()
        .access_token;
    let mut overlapping = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let command = ManagementOnboardingCommand {
        idempotency_key: "concurrent-onboard-0001".to_owned(),
        created_at_unix_seconds: 2_000,
        application_id: "application-consumer-restart".to_owned(),
    };
    let original = first
        .commit(|service| service.onboard_workload(&token, command.clone(), 2_000))
        .await
        .unwrap();
    let replay = overlapping
        .commit(|service| service.onboard_workload(&token, command, 2_000))
        .await
        .unwrap();
    assert_eq!(original.result_bytes, replay.result_bytes);
    assert_eq!(overlapping.revision(), first.revision());
    overlapping.commit(|_| Ok(())).await.unwrap();
    assert!(!overlapping.is_poisoned());
}

#[tokio::test]
async fn restart_revalidates_complete_authority_and_refuses_bad_composites() {
    let store = SharedStore::default();
    let mut service = initialized(store.clone()).await;
    service.commit(|_| Ok(())).await.unwrap();
    let before_client_authority = service.seal_state().unwrap();
    service
        .commit(|service| {
            service.install_initial_management_authority(initial_management_authority())
        })
        .await
        .unwrap();
    let sealed = service.seal_state().unwrap();
    assert!(
        PersistedService::restore_sealed_state(config(), &store, &sealed)
            .await
            .is_ok()
    );

    let mut stale = sealed.clone();
    stale.revision = SnapshotRevision(2);
    assert!(matches!(
        PersistedService::restore_sealed_state(config(), &store, &stale).await,
        Err(ServiceError::StaleSealedState { .. })
    ));

    let mut spliced = sealed.clone();
    spliced.client_authority = before_client_authority.client_authority;
    assert!(matches!(
        PersistedService::restore_sealed_state(config(), &store, &spliced).await,
        Err(ServiceError::DirectorySignatureInvalid { .. })
    ));

    let mut corrupted_client = sealed.clone();
    corrupted_client.client_authority[0] ^= 1;
    assert!(matches!(
        PersistedService::restore_sealed_state(config(), &store, &corrupted_client).await,
        Err(ServiceError::DirectorySignatureInvalid { .. })
    ));

    let mut corrupted = sealed;
    corrupted.directory.snapshot[0] ^= 1;
    assert!(
        PersistedService::restore_sealed_state(config(), &store, &corrupted)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn refused_cancelled_and_ambiguous_commands_preserve_one_lineage() {
    let store = SharedStore::default();
    let mut first = initialized(store.clone()).await;

    let refusal = first
        .commit(|_| -> Result<(), ServiceError> {
            Err(ServiceError::StartRefused {
                detail: "injected refusal".to_owned(),
            })
        })
        .await;
    assert!(refusal.is_err());
    assert_eq!(first.revision(), Some(SnapshotRevision(1)));
    assert!(
        store
            .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
            .await
            .unwrap()
            .is_none()
    );

    store.block_service_put.store(true, Ordering::SeqCst);
    let mut cancelled = Box::pin(first.commit(|_| Ok(())));
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(
        cancelled.as_mut().poll(&mut context),
        Poll::Pending
    ));
    drop(cancelled);
    assert!(first.is_poisoned());
    assert_eq!(first.revision(), Some(SnapshotRevision(1)));
    assert!(
        store
            .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
            .await
            .unwrap()
            .is_none()
    );
    store.block_service_put.store(false, Ordering::SeqCst);

    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let mut overlapping = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    store.fail_after_service_put.store(true, Ordering::SeqCst);
    // The store commits and loses its acknowledgement; exact readback makes success truthful.
    first.commit(|_| Ok(())).await.unwrap();
    // The overlapping writer staged the exact same no-op state for the exact same revision.
    // Exact readback is therefore a truthful idempotent success, not a false acknowledgement.
    overlapping.commit(|_| Ok(())).await.unwrap();
    assert_eq!(overlapping.revision(), Some(SnapshotRevision(2)));
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(2)));
}
