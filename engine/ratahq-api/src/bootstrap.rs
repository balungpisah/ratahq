//! Offline local runtime initialization.
//!
//! Initialization owns a brand-new directory, writes only the canonical bootstrap files, and
//! publishes no network service. Generated approval references record local operator bootstrap
//! intent; they are not evidence of independent governance or custody.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    fs::{self, DirBuilder, File, OpenOptions},
    io::Write,
    net::SocketAddr,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::SigningKey;
use ratahq_engine::{
    AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
    EvidenceEpochId, FirstPartyControlRoster, IssuerId, OperatorPrincipal, PolicyScopeId,
    SubjectId,
};
use ratahq_service::{
    ApplicationActivationDecision, ApprovedConsumerPackage, InitialManagementAuthority,
    client_auth::{RegisteredWorkloadClient, RetentionPolicy, WorkloadGrant},
};
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, AssuranceTierId,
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
use serde::Serialize;

use crate::hex;
use crate::runtime_config::{
    AdjudicatorBootstrap, BootstrapReferences, CustodyBundle, FileReference, GenesisReference,
    ManagementBootstrap, PUBLIC_AUDIENCE, RuntimeConfigFile, canonical_public_origin,
};

pub(crate) const DEFAULT_LISTEN_ADDRESS: &str = "127.0.0.1:8791";
pub(crate) const CONTAINER_LISTEN_ADDRESS: &str = "0.0.0.0:8791";
pub(crate) const CONTAINER_CUSTODY_PATH: &str = "/run/secrets/ratahq/custody.json";
pub(crate) const CONTAINER_GENESIS_PATH: &str = "/run/config/ratahq/genesis-plan.json";
pub(crate) const CONTAINER_MANAGEMENT_BOOTSTRAP_PATH: &str =
    "/run/secrets/ratahq/management-bootstrap.json";

pub(crate) const CONTAINER_REMOVALS_PATH: &str = "/var/lib/ratahq/removals/removals.jsonl";

const REMOVALS_DIRECTORY: &str = "removals";
const REMOVALS_FILE: &str = "removals.jsonl";
const RUNTIME_FILE: &str = "runtime.json";
const GENESIS_FILE: &str = "genesis-plan.json";
const MANAGEMENT_BOOTSTRAP_FILE: &str = "management-bootstrap.json";
const CUSTODY_FILE: &str = "custody.json";
const MANAGER_CREDENTIAL_FILE: &str = "manager-credential.json";
const DEMO_CREDENTIAL_FILE: &str = "demo-credential.json";
const ADJUDICATOR_CREDENTIAL_FILE: &str = "adjudicator-credential.json";
const SUMMARY_FILE: &str = "bootstrap-summary.json";
const OPERATOR_ID: &str = "operator-local-bootstrap";
const TENANT_ID: &str = "tenant-local-demo";
const MANAGEMENT_APPLICATION_ID: &str = "application-local-management";
const MANAGEMENT_CLIENT_ID: &str = "client-local-management";
const MANAGEMENT_KEY_ID: &str = "key-local-management";
const MANAGEMENT_CREDENTIAL_REFERENCE: &str = "credential-local-management";
const ADJUDICATOR_CLIENT_ID: &str = "client-local-adjudicator";
const ADJUDICATOR_KEY_ID: &str = "key-local-adjudicator";
const ADJUDICATOR_WORKLOAD_ID: &str = "workload-local-adjudicator";
/// Upper bound on `init --adjudicators N`.
pub(crate) const MAX_BOOTSTRAP_ADJUDICATORS: u8 = 5;

/// Names of the `ordinal`-th bootstrap adjudicator (1-based). The first keeps the Phase A
/// names exactly; later ones add `-N`. Every client id is in the reserved adjudicator namespace.
struct AdjudicatorNames {
    client_id: String,
    key_id: String,
    workload_id: String,
    credential_file: String,
}

impl AdjudicatorNames {
    fn for_ordinal(ordinal: u8) -> Self {
        if ordinal == 1 {
            return Self {
                client_id: ADJUDICATOR_CLIENT_ID.to_owned(),
                key_id: ADJUDICATOR_KEY_ID.to_owned(),
                workload_id: ADJUDICATOR_WORKLOAD_ID.to_owned(),
                credential_file: ADJUDICATOR_CREDENTIAL_FILE.to_owned(),
            };
        }
        Self {
            client_id: format!("{ADJUDICATOR_CLIENT_ID}-{ordinal}"),
            key_id: format!("{ADJUDICATOR_KEY_ID}-{ordinal}"),
            workload_id: format!("{ADJUDICATOR_WORKLOAD_ID}-{ordinal}"),
            credential_file: format!("adjudicator-{ordinal}-credential.json"),
        }
    }
}
const DEMO_APPLICATION_ID: &str = "application-local-demo";
const DEMO_CLIENT_ID: &str = "client-local-demo";
const DEMO_KEY_ID: &str = "key-local-demo";
const DEMO_CREDENTIAL_REFERENCE: &str = "credential-local-demo";
const DEMO_SUBJECT: &str = "subject-demo-alex";
const DEMO_CONTROLLER: &str = "controller-demo-alex";
const DEMO_OWNER_PRESENTATION_GRANT: &str = "owner-grant-local-demo";
const DEMO_PURPOSE: &str = "living_record";
const DEMO_RECIPIENT: &str = "context-local-demo";
const DEMO_CONTEXT: &str = "context-local-demo";
const YEAR_SECONDS: u64 = 365 * 24 * 60 * 60;
const DAY_SECONDS: u64 = 24 * 60 * 60;

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct InitOptions {
    pub(crate) directory: PathBuf,
    pub(crate) public_origin: String,
    pub(crate) listen_address: Option<String>,
    pub(crate) container_paths: bool,
    /// How many separately accountable identity adjudicator clients to provision (0 by
    /// default: a deployment gains identity adjudication authority only when asked).
    /// Dual-control merge and split need at least two.
    pub(crate) adjudicators: u8,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapSummary {
    summary_version: u8,
    bootstrap_authority: &'static str,
    independent_governance_approval: bool,
    directory: PathBuf,
    public_origin: String,
    token_audience: String,
    management_tenant_id: &'static str,
    management_application_id: &'static str,
    management_client_id: &'static str,
    management_key_id: &'static str,
    demo_application_id: &'static str,
    demo_client_id: &'static str,
    demo_key_id: &'static str,
    expected_participation_epoch: u64,
    owner_presentation_grant_id: &'static str,
    demo_subject: &'static str,
    demo_purpose: &'static str,
    demo_recipient: &'static str,
    demo_context_ref: &'static str,
    demo_period_starts_at_unix_seconds: u64,
    demo_period_ends_at_unix_seconds: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    adjudicator_client_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    adjudicator_key_id: Option<String>,
    /// Every adjudicator client id, when more than one is provisioned.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    adjudicator_client_ids: Vec<String>,
    files: BootstrapFiles,
}

#[derive(Clone, Debug, Serialize)]
struct BootstrapFiles {
    runtime: &'static str,
    genesis_plan: &'static str,
    management_bootstrap: &'static str,
    custody: &'static str,
    manager_credential: &'static str,
    demo_credential: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    adjudicator_credential: Option<&'static str>,
    bootstrap_summary: &'static str,
}

#[derive(Debug)]
pub(crate) struct BootstrapError {
    detail: &'static str,
}

impl BootstrapError {
    fn new(detail: &'static str) -> Self {
        Self { detail }
    }
}

impl fmt::Display for BootstrapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.detail)
    }
}

impl std::error::Error for BootstrapError {}

/// The consumer credential file written for a bootstrap workload. Field order is the
/// on-disk order the consumer client loads; the seed is a secret, so no `Debug`.
#[derive(Serialize)]
struct BootstrapCredential {
    client_id: String,
    key_id: String,
    seed: String,
}

/// Generate a fresh workload credential and its Ed25519 verifying key.
fn generate_bootstrap_credential(
    client_id: &str,
    key_id: &str,
) -> Result<(BootstrapCredential, [u8; 32]), BootstrapError> {
    let failed = || BootstrapError::new("credential generation failed");
    if !ratahq_contract::valid_consumer_identifier(client_id)
        || !ratahq_contract::valid_consumer_identifier(key_id)
    {
        return Err(failed());
    }
    let mut seed = [0_u8; 32];
    getrandom::fill(&mut seed).map_err(|_| failed())?;
    let verifying_key = SigningKey::from_bytes(&seed).verifying_key().to_bytes();
    let credential = BootstrapCredential {
        client_id: client_id.to_owned(),
        key_id: key_id.to_owned(),
        seed: URL_SAFE_NO_PAD.encode(seed),
    };
    Ok((credential, verifying_key))
}

pub(crate) fn initialize(options: InitOptions) -> Result<BootstrapSummary, BootstrapError> {
    // All caller-controlled values and filesystem prerequisites are checked before randomness is
    // requested or a directory is created. Invalid invocations therefore cannot consume or write
    // credential material.
    #[cfg(not(unix))]
    return Err(BootstrapError::new(
        "owner-only bootstrap permissions require a Unix platform",
    ));

    let public_origin = canonical_public_origin(&options.public_origin)
        .map_err(|_| BootstrapError::new("public origin must be a valid HTTPS origin"))?;
    let default_listen = if options.container_paths {
        CONTAINER_LISTEN_ADDRESS
    } else {
        DEFAULT_LISTEN_ADDRESS
    };
    let listen_address = options
        .listen_address
        .as_deref()
        .unwrap_or(default_listen)
        .parse::<SocketAddr>()
        .map_err(|_| BootstrapError::new("listen address is invalid"))?;
    let directory = prepare_new_directory(&options.directory)?;
    if directory.to_str().is_none() {
        return Err(BootstrapError::new("bootstrap directory path is invalid"));
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| BootstrapError::new("system clock is before the Unix epoch"))?
        .as_secs();
    let times = BootstrapTimes::new(now)?;
    let suffix = random_hex::<16>()?;
    let (manager_credential, manager_public) =
        generate_bootstrap_credential(MANAGEMENT_CLIENT_ID, MANAGEMENT_KEY_ID)
            .map_err(|_| BootstrapError::new("management credential generation failed"))?;
    let (demo_credential, demo_public) = loop {
        let (credential, public) = generate_bootstrap_credential(DEMO_CLIENT_ID, DEMO_KEY_ID)
            .map_err(|_| BootstrapError::new("demo credential generation failed"))?;
        if public != manager_public {
            break (credential, public);
        }
    };
    if options.adjudicators > MAX_BOOTSTRAP_ADJUDICATORS {
        return Err(BootstrapError::new("too many adjudicators requested"));
    }
    let mut taken_keys = vec![manager_public, demo_public];
    let mut adjudicators = Vec::new();
    for ordinal in 1..=options.adjudicators {
        let names = AdjudicatorNames::for_ordinal(ordinal);
        let (credential, public) = loop {
            let (credential, public) =
                generate_bootstrap_credential(&names.client_id, &names.key_id)
                    .map_err(|_| BootstrapError::new("adjudicator credential generation failed"))?;
            if !taken_keys.contains(&public) {
                break (credential, public);
            }
        };
        taken_keys.push(public);
        adjudicators.push((names, credential, public));
    }

    let operator = domain(OperatorPrincipal::new(OPERATOR_ID))?;
    let tenant_wire = tenant_wire(times.tenant_created_at)?;
    let management_application_wire = application_wire(
        MANAGEMENT_APPLICATION_ID,
        MANAGEMENT_CREDENTIAL_REFERENCE,
        ratahq_service::MANAGEMENT_SCOPE,
        "Local management application",
    )?;
    let demo_application_wire = application_wire(
        DEMO_APPLICATION_ID,
        DEMO_CREDENTIAL_REFERENCE,
        ratahq_service::SUBMISSION_SCOPE,
        "Local demo application",
    )?;

    let genesis_plan = domain(GenesisRegistryPlan::new(
        domain(GenesisDeploymentId::new(format!("deployment-{suffix}")))?,
        domain(GenesisIdentity::new(format!("genesis-{suffix}")))?,
        domain(TenantRecord::new(tenant_wire.clone()))?,
        domain(ApplicationRecord::new(management_application_wire.clone()))?,
        domain(CredentialReference::new(MANAGEMENT_CREDENTIAL_REFERENCE))?,
        Some(UnixSeconds(times.credential_expires_at)),
        UnixSeconds(times.genesis_expires_at),
    ))?;

    let token_audience = format!("{public_origin}/api/v1/token");
    let management_registration = registration(
        MANAGEMENT_CLIENT_ID,
        MANAGEMENT_KEY_ID,
        manager_public,
        MANAGEMENT_APPLICATION_ID,
        MANAGEMENT_CREDENTIAL_REFERENCE,
        &token_audience,
        "workload-local-management",
    );
    let management_grant = grant(
        MANAGEMENT_CLIENT_ID,
        MANAGEMENT_APPLICATION_ID,
        "workload-local-management",
        "consumer-management",
        ratahq_service::MANAGEMENT_SCOPE,
        times.credential_expires_at,
    );
    let demo_registration = registration(
        DEMO_CLIENT_ID,
        DEMO_KEY_ID,
        demo_public,
        DEMO_APPLICATION_ID,
        DEMO_CREDENTIAL_REFERENCE,
        &token_audience,
        "workload-local-demo",
    );
    let demo_grant = grant(
        DEMO_CLIENT_ID,
        DEMO_APPLICATION_ID,
        "workload-local-demo",
        "consumer-trust",
        ratahq_service::SUBMISSION_SCOPE,
        times.credential_expires_at,
    );
    let initial_authority = InitialManagementAuthority {
        registration: management_registration,
        grant: management_grant,
        approved_packages: vec![ApprovedConsumerPackage {
            tenant_template: tenant_wire,
            application_template: demo_application_wire,
            registration: demo_registration,
            grant: demo_grant,
            roster: roster(&operator)?,
            admission_policies: admission_policies(&operator, &demo_public)?,
            activation: activation("demo", &suffix, times.activation_at)?,
            application_registration_at: times.application_registration_at,
            application_credential_expires_at: times.credential_expires_at,
        }],
        management_activation: activation("management", &suffix, times.activation_at)?,
        retention_policy: RetentionPolicy {
            idempotency_max_age_seconds: 24 * 60 * 60,
            idempotency_max_future_skew_seconds: 60,
            replay_horizon_seconds: 24 * 60 * 60 + 60,
            max_live_assertions_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT,
            max_live_tokens_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT,
        },
    };

    let [
        history_cursor_secret,
        state_binding,
        handle_derivation_key,
        evidence_attestation,
        evidence_governor_seed,
        evidence_master,
        authority_integrity,
    ] = random_distinct_secrets::<7>()?;
    let custody = CustodyBundle {
        history_cursor_secret: hex::encode(&history_cursor_secret),
        state_binding: hex::encode(&state_binding),
        handle_derivation_key: hex::encode(&handle_derivation_key),
        evidence: Some(crate::runtime_config::EvidenceCustodyBundle {
            attestation_secret: Some(hex::encode(&evidence_attestation)),
            continuity_governor_signing_seeds: vec![crate::runtime_config::TenantSeed {
                tenant_id: TENANT_ID.to_owned(),
                seed: hex::encode(&evidence_governor_seed),
            }],
        }),
        evidence_master: Some(hex::encode(&evidence_master)),
        authority_integrity: Some(hex::encode(&authority_integrity)),
        provider_client_secrets: Vec::new(),
    };
    let genesis_bytes = json_bytes(&genesis_plan)?;
    let mut management_bootstrap = ManagementBootstrap::from(&initial_authority);
    // The adjudicator shares the management application's registry credential so it resolves
    // as serving, but it is its own client, key and workload with only the
    // identity-adjudication scope. Management cannot rotate or disable it.
    let mut entries = adjudicators
        .iter()
        .map(|(names, _, public)| AdjudicatorBootstrap {
            registration: registration(
                &names.client_id,
                &names.key_id,
                *public,
                MANAGEMENT_APPLICATION_ID,
                MANAGEMENT_CREDENTIAL_REFERENCE,
                &token_audience,
                &names.workload_id,
            ),
            grant: grant(
                &names.client_id,
                MANAGEMENT_APPLICATION_ID,
                &names.workload_id,
                "identity-adjudication",
                ratahq_service::ADJUDICATION_SCOPE,
                times.credential_expires_at,
            ),
        });
    // The first adjudicator keeps the Phase A single-entry form; further ones are a list.
    management_bootstrap.adjudicator = entries.next();
    management_bootstrap.adjudicators = entries.collect();
    let management_bytes = json_bytes(&management_bootstrap)?;
    let custody_bytes = json_bytes(&custody)?;
    let manager_credential_bytes = json_bytes(&manager_credential)?;
    let demo_credential_bytes = json_bytes(&demo_credential)?;
    let adjudicator_credential_files = adjudicators
        .iter()
        .map(|(names, credential, _)| Ok((names.credential_file.clone(), json_bytes(credential)?)))
        .collect::<Result<Vec<_>, BootstrapError>>()?;
    let attempt = domain(ratahq_tenancy::domain::AttemptId::new(format!(
        "attempt-{suffix}"
    )))?;
    let (custody_path, genesis_path, management_path) = if options.container_paths {
        (
            PathBuf::from(CONTAINER_CUSTODY_PATH),
            PathBuf::from(CONTAINER_GENESIS_PATH),
            PathBuf::from(CONTAINER_MANAGEMENT_BOOTSTRAP_PATH),
        )
    } else {
        (
            directory.join(CUSTODY_FILE),
            directory.join(GENESIS_FILE),
            directory.join(MANAGEMENT_BOOTSTRAP_FILE),
        )
    };
    let removals_path = if options.container_paths {
        PathBuf::from(CONTAINER_REMOVALS_PATH)
    } else {
        directory.join(REMOVALS_DIRECTORY).join(REMOVALS_FILE)
    };
    let runtime = RuntimeConfigFile::for_local_bootstrap(
        listen_address,
        public_origin.clone(),
        OPERATOR_ID.to_owned(),
        format!("instance-{suffix}"),
        BootstrapReferences {
            custody_bundle: FileReference::pinned(custody_path, &custody_bytes),
            genesis_plan: GenesisReference::pinned(genesis_path, &genesis_bytes, attempt),
            management_bootstrap: FileReference::pinned(management_path, &management_bytes),
        },
        removals_path,
    );
    let runtime_bytes = json_bytes(&runtime)?;
    let summary = BootstrapSummary {
        summary_version: 1,
        bootstrap_authority: "local-operator-configuration",
        independent_governance_approval: false,
        directory: directory.clone(),
        public_origin,
        token_audience,
        management_tenant_id: TENANT_ID,
        management_application_id: MANAGEMENT_APPLICATION_ID,
        management_client_id: MANAGEMENT_CLIENT_ID,
        management_key_id: MANAGEMENT_KEY_ID,
        demo_application_id: DEMO_APPLICATION_ID,
        demo_client_id: DEMO_CLIENT_ID,
        demo_key_id: DEMO_KEY_ID,
        expected_participation_epoch: 1,
        owner_presentation_grant_id: DEMO_OWNER_PRESENTATION_GRANT,
        demo_subject: DEMO_SUBJECT,
        demo_purpose: DEMO_PURPOSE,
        demo_recipient: DEMO_RECIPIENT,
        demo_context_ref: DEMO_CONTEXT,
        demo_period_starts_at_unix_seconds: times.demo_period_starts_at,
        demo_period_ends_at_unix_seconds: times.demo_period_ends_at,
        adjudicator_client_id: adjudicators
            .first()
            .map(|(names, ..)| names.client_id.clone()),
        adjudicator_key_id: adjudicators.first().map(|(names, ..)| names.key_id.clone()),
        adjudicator_client_ids: if adjudicators.len() > 1 {
            adjudicators
                .iter()
                .map(|(names, ..)| names.client_id.clone())
                .collect()
        } else {
            Vec::new()
        },
        files: BootstrapFiles {
            runtime: RUNTIME_FILE,
            genesis_plan: GENESIS_FILE,
            management_bootstrap: MANAGEMENT_BOOTSTRAP_FILE,
            custody: CUSTODY_FILE,
            manager_credential: MANAGER_CREDENTIAL_FILE,
            demo_credential: DEMO_CREDENTIAL_FILE,
            adjudicator_credential: (!adjudicators.is_empty())
                .then_some(ADJUDICATOR_CREDENTIAL_FILE),
            bootstrap_summary: SUMMARY_FILE,
        },
    };
    let summary_bytes = json_bytes(&summary)?;

    let mut owned = OwnedDirectory::create(directory, &suffix)?;
    for (name, bytes) in [
        (RUNTIME_FILE, runtime_bytes),
        (GENESIS_FILE, genesis_bytes),
        (MANAGEMENT_BOOTSTRAP_FILE, management_bytes),
        (CUSTODY_FILE, custody_bytes),
        (MANAGER_CREDENTIAL_FILE, manager_credential_bytes),
        (DEMO_CREDENTIAL_FILE, demo_credential_bytes),
        (SUMMARY_FILE, summary_bytes),
    ] {
        owned.write_private(name, &bytes)?;
    }
    for (name, bytes) in adjudicator_credential_files {
        owned.write_private(&name, &bytes)?;
    }
    owned.create_removals_directory()?;
    owned.finish()?;
    Ok(summary)
}

#[derive(Clone, Copy)]
struct BootstrapTimes {
    tenant_created_at: u64,
    application_registration_at: u64,
    activation_at: u64,
    genesis_expires_at: u64,
    credential_expires_at: u64,
    demo_period_starts_at: u64,
    demo_period_ends_at: u64,
}

impl BootstrapTimes {
    fn new(now: u64) -> Result<Self, BootstrapError> {
        Ok(Self {
            tenant_created_at: now
                .checked_sub(60)
                .ok_or_else(|| BootstrapError::new("system clock is invalid"))?,
            application_registration_at: now
                .checked_sub(30)
                .ok_or_else(|| BootstrapError::new("system clock is invalid"))?,
            activation_at: now
                .checked_sub(20)
                .ok_or_else(|| BootstrapError::new("system clock is invalid"))?,
            genesis_expires_at: now
                .checked_add(YEAR_SECONDS)
                .ok_or_else(|| BootstrapError::new("system clock is invalid"))?,
            credential_expires_at: now
                .checked_add(YEAR_SECONDS)
                .ok_or_else(|| BootstrapError::new("system clock is invalid"))?,
            demo_period_starts_at: now.saturating_sub(DAY_SECONDS),
            demo_period_ends_at: now
                .checked_add(YEAR_SECONDS)
                .ok_or_else(|| BootstrapError::new("system clock is invalid"))?,
        })
    }
}

fn tenant_wire(created_at: u64) -> Result<TenantRecordWire, BootstrapError> {
    Ok(TenantRecordWire {
        tenant: domain(TenantId::new(TENANT_ID))?,
        kind: TenantKind::Ordinary,
        display: domain(DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Local demo tenant".to_owned(),
            description: "Operator-created local bootstrap tenant".to_owned(),
        }))?,
        accountable_operator: domain(OperatorReference::new(OPERATOR_ID))?,
        created_at: UnixSeconds(created_at),
    })
}

fn application_wire(
    application_id: &str,
    credential_reference: &str,
    capability: &str,
    display_name: &str,
) -> Result<ApplicationRecordWire, BootstrapError> {
    Ok(ApplicationRecordWire {
        application: domain(ApplicationId::new(application_id))?,
        owning_tenant: domain(TenantId::new(TENANT_ID))?,
        environment: Environment::Development,
        display: domain(DisplayMetadata::new(DisplayMetadataWire {
            display_name: display_name.to_owned(),
            description: "Operator-created local bootstrap application".to_owned(),
        }))?,
        verified_operator: domain(OperatorReference::new(OPERATOR_ID))?,
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: BTreeSet::from([domain(IntegrationCapabilityId::new(capability))?]),
        consequence_ceiling: ConsequenceClass::Informational,
        quota_profile: quota_profile()?,
        residency_profile: domain(ResidencyProfileId::new("local-development"))?,
        assurance_tier: domain(AssuranceTierId::new("tier-local-demo"))?,
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([domain(CredentialReference::new(
            credential_reference,
        ))?]),
        predecessor: None,
    })
}

fn quota_profile() -> Result<QuotaProfile, BootstrapError> {
    domain(QuotaProfile::new(QuotaProfileWire {
        profile: domain(QuotaProfileId::new("quota-local-demo"))?,
        ceilings: QuotaClass::ALL
            .into_iter()
            .map(|class| (class, 1_000))
            .collect(),
    }))
}

fn registration(
    client_id: &str,
    key_id: &str,
    verifying_key: [u8; 32],
    application_id: &str,
    credential_reference: &str,
    token_audience: &str,
    workload_id: &str,
) -> RegisteredWorkloadClient {
    RegisteredWorkloadClient {
        client_id: client_id.to_owned(),
        token_endpoint_audience: token_audience.to_owned(),
        key_id: key_id.to_owned(),
        verifying_key,
        enabled: true,
        client_epoch: 1,
        key_epoch: 1,
        workload_id: workload_id.to_owned(),
        application_id: application_id.to_owned(),
        tenant_id: TENANT_ID.to_owned(),
        environment: "development".to_owned(),
        credential_reference: credential_reference.to_owned(),
    }
}

fn grant(
    client_id: &str,
    application_id: &str,
    workload_id: &str,
    purpose: &str,
    scope: &str,
    expires_at: u64,
) -> WorkloadGrant {
    WorkloadGrant {
        client_id: client_id.to_owned(),
        workload_id: workload_id.to_owned(),
        application_id: application_id.to_owned(),
        tenant_id: TENANT_ID.to_owned(),
        environment: "development".to_owned(),
        audience: PUBLIC_AUDIENCE.to_owned(),
        purpose: purpose.to_owned(),
        scopes: vec![scope.to_owned()],
        mandate_epoch: 1,
        grant_epoch: 1,
        policy_root_epoch: 1,
        expires_at,
    }
}

fn roster(operator: &OperatorPrincipal) -> Result<FirstPartyControlRoster, BootstrapError> {
    Ok(FirstPartyControlRoster {
        operator_principal: operator.clone(),
        entries: BTreeMap::from([(
            domain(SubjectId::new(DEMO_SUBJECT))?,
            domain(ControllerId::new(DEMO_CONTROLLER))?,
        )]),
    })
}

fn admission_policies(
    operator: &OperatorPrincipal,
    verifying_key: &[u8; 32],
) -> Result<AdmissionPolicySet, BootstrapError> {
    let subject = domain(SubjectId::new(DEMO_SUBJECT))?;
    let issuer = domain(IssuerId::new("issuer-local-demo"))?;
    let group = domain(AuthorityGroupId::new("authority-local-demo"))?;
    let policy = domain(AuthorityPolicy::new(
        operator.clone(),
        subject.clone(),
        domain(EvidenceEpochId::new("evidence-local-demo-v1"))?,
        domain(PolicyScopeId::new("policy-local-demo-v1"))?,
        BTreeMap::from([(
            group,
            AuthorityGroup {
                members: BTreeMap::from([(issuer, hex::encode(verifying_key))]),
            },
        )]),
        1,
    ))?;
    domain(AdmissionPolicySet::new(BTreeMap::from([(subject, policy)])))
}

fn activation(
    target: &str,
    suffix: &str,
    effective_at: u64,
) -> Result<ApplicationActivationDecision, BootstrapError> {
    // The state machine requires two distinct references. Both names explicitly identify local
    // bootstrap records from this one operator; they do not purport to be independent reviewers.
    let approvals = domain(RecordedApprovals::new([
        domain(ApprovalReference::new(format!(
            "local-bootstrap-{target}-{suffix}-record-a"
        )))?,
        domain(ApprovalReference::new(format!(
            "local-bootstrap-{target}-{suffix}-record-b"
        )))?,
    ]))?;
    Ok(ApplicationActivationDecision {
        approvals,
        reason: domain(TransitionReason::new("operator-local-bootstrap-activation"))?,
        effective_at,
    })
}

fn json_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, BootstrapError> {
    let mut bytes = serde_json::to_vec_pretty(value)
        .map_err(|_| BootstrapError::new("bootstrap JSON serialization failed"))?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn random_hex<const N: usize>() -> Result<String, BootstrapError> {
    let mut bytes = [0_u8; N];
    getrandom::fill(&mut bytes)
        .map_err(|_| BootstrapError::new("cryptographic random generation failed"))?;
    Ok(hex::encode(&bytes))
}

fn random_distinct_secrets<const N: usize>() -> Result<[[u8; 32]; N], BootstrapError> {
    let mut secrets = [[0_u8; 32]; N];
    for index in 0..N {
        loop {
            getrandom::fill(&mut secrets[index])
                .map_err(|_| BootstrapError::new("cryptographic random generation failed"))?;
            let repeated_byte = secrets[index].iter().all(|byte| *byte == secrets[index][0]);
            if !repeated_byte && !secrets[..index].contains(&secrets[index]) {
                break;
            }
        }
    }
    Ok(secrets)
}

fn domain<T, E>(result: Result<T, E>) -> Result<T, BootstrapError> {
    result.map_err(|_| BootstrapError::new("bootstrap domain configuration is invalid"))
}

fn prepare_new_directory(input: &Path) -> Result<PathBuf, BootstrapError> {
    if input.as_os_str().is_empty() {
        return Err(BootstrapError::new("bootstrap directory path is invalid"));
    }
    let absolute = if input.is_absolute() {
        input.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|_| BootstrapError::new("bootstrap directory path is invalid"))?
            .join(input)
    };
    let directory = normalize_absolute(&absolute)?;
    let parent = directory
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| BootstrapError::new("bootstrap directory path is invalid"))?;
    let parent_metadata = fs::symlink_metadata(parent)
        .map_err(|_| BootstrapError::new("bootstrap directory parent is not accessible"))?;
    if parent_metadata.file_type().is_symlink() {
        return Err(BootstrapError::new(
            "bootstrap directory path must not contain symlinks",
        ));
    }
    let file_name = directory
        .file_name()
        .ok_or_else(|| BootstrapError::new("bootstrap directory path is invalid"))?;
    let resolved_parent = fs::canonicalize(parent)
        .map_err(|_| BootstrapError::new("bootstrap directory parent is not accessible"))?;
    let directory = resolved_parent.join(file_name);
    if !parent_metadata.is_dir() {
        return Err(BootstrapError::new(
            "bootstrap directory parent is not a directory",
        ));
    }
    match fs::symlink_metadata(&directory) {
        Ok(_) => Err(BootstrapError::new("bootstrap directory already exists")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(directory),
        Err(_) => Err(BootstrapError::new(
            "bootstrap directory path could not be inspected",
        )),
    }
}

fn normalize_absolute(path: &Path) -> Result<PathBuf, BootstrapError> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return Err(BootstrapError::new("bootstrap directory path is invalid"));
                }
            }
            Component::Normal(value) => normalized.push(value),
        }
    }
    if !normalized.is_absolute() || normalized.file_name().is_none() {
        return Err(BootstrapError::new("bootstrap directory path is invalid"));
    }
    Ok(normalized)
}

struct OwnedDirectory {
    target: PathBuf,
    staging: PathBuf,
    files: Vec<PathBuf>,
    complete: bool,
}

impl OwnedDirectory {
    fn create(target: PathBuf, suffix: &str) -> Result<Self, BootstrapError> {
        let parent = target
            .parent()
            .ok_or_else(|| BootstrapError::new("bootstrap directory path is invalid"))?;
        let target_name = target
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| BootstrapError::new("bootstrap directory path is invalid"))?;
        let staging = parent.join(format!(".{target_name}.{suffix}.tmp"));
        create_private_directory(&target).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                BootstrapError::new("bootstrap directory already exists")
            } else {
                BootstrapError::new("bootstrap directory could not be created")
            }
        })?;
        if let Err(error) = create_private_directory(&staging) {
            let _ = fs::remove_dir(&target);
            return Err(if error.kind() == std::io::ErrorKind::AlreadyExists {
                BootstrapError::new("bootstrap staging directory already exists")
            } else {
                BootstrapError::new("bootstrap staging directory could not be created")
            });
        }
        Ok(Self {
            target,
            staging,
            files: Vec::with_capacity(7),
            complete: false,
        })
    }

    fn write_private(&mut self, name: &str, bytes: &[u8]) -> Result<(), BootstrapError> {
        let path = self.staging.join(name);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&path)
            .map_err(|_| BootstrapError::new("bootstrap file could not be created"))?;
        self.files.push(path);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o600))
                .map_err(|_| BootstrapError::new("bootstrap file permissions could not be set"))?;
        }
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| BootstrapError::new("bootstrap file could not be written"))
    }

    /// The first start creates the removals list in it.
    fn create_removals_directory(&self) -> Result<(), BootstrapError> {
        create_private_directory(&self.staging.join(REMOVALS_DIRECTORY))
            .map_err(|_| BootstrapError::new("bootstrap directory could not be created"))
    }

    fn finish(mut self) -> Result<(), BootstrapError> {
        File::open(&self.staging)
            .and_then(|directory| directory.sync_all())
            .map_err(|_| BootstrapError::new("bootstrap directory could not be synchronized"))?;
        let parent = self
            .target
            .parent()
            .ok_or_else(|| BootstrapError::new("bootstrap directory path is invalid"))?;
        File::open(parent)
            .and_then(|directory| directory.sync_all())
            .map_err(|_| BootstrapError::new("bootstrap directory could not be synchronized"))?;
        fs::rename(&self.staging, &self.target)
            .map_err(|_| BootstrapError::new("bootstrap directory could not be published"))?;
        self.complete = true;
        // The rename is already the atomic publication boundary. A best-effort parent sync makes
        // it durable where the host filesystem supports directory synchronization; failure after
        // publication cannot honestly be reported as a side-effect-free refusal.
        let _ = File::open(parent).and_then(|directory| directory.sync_all());
        Ok(())
    }
}

impl Drop for OwnedDirectory {
    fn drop(&mut self) {
        if self.complete {
            return;
        }
        for path in self.files.iter().rev() {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_dir(self.staging.join(REMOVALS_DIRECTORY));
        let _ = fs::remove_dir(&self.staging);
        let _ = fs::remove_dir(&self.target);
    }
}

fn create_private_directory(path: &Path) -> std::io::Result<()> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(error) = fs::set_permissions(path, fs::Permissions::from_mode(0o700)) {
            let _ = fs::remove_dir(path);
            return Err(error);
        }
    }
    Ok(())
}
