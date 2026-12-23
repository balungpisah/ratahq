//! Fail-closed process configuration for the production consumer binary.
//!
//! Configuration contains references, never live signing material. Referenced bytes are
//! bounded and SHA-256 checked before deserialization. Errors name the rejected field but do
//! not echo file contents, database URLs, key bytes, or parser input.

use std::{
    env, fmt,
    fs::File,
    io::{Read, Take},
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use ratahq_api::security::ProblemTypeBase;
use ratahq_engine::{AdmissionPolicySet, FirstPartyControlRoster, OperatorPrincipal};
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    ApplicationActivationDecision, ApprovedConsumerPackage, InitialAdjudicationAuthority,
    InitialManagementAuthority, LocalGenesisApproval, ServiceConfig,
    client_auth::{RegisteredWorkloadClient, RetentionPolicy, WorkloadGrant},
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_tenancy::{
    GenesisRegistryPlan,
    domain::AttemptId,
    record::{ApplicationRecordWire, TenantRecordWire},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const CONFIG_MAX_BYTES: u64 = 32 * 1024;
const CUSTODY_MAX_BYTES: u64 = 32 * 1024;
const GENESIS_MAX_BYTES: u64 = 1024 * 1024;
const BOOTSTRAP_MAX_BYTES: u64 = 1024 * 1024;
const DATABASE_URL_MAX_BYTES: usize = 4096;
const MAX_REQUEST_BYTES: usize = 1024 * 1024;
const MAX_APPROVED_ONBOARDING_PACKAGES: usize = 256;
const MAX_SHUTDOWN_SECONDS: u64 = 120;
pub(crate) const PUBLIC_AUDIENCE: &str = "ratahq-consumer-api";

#[derive(Debug)]
pub(crate) struct RuntimeConfigError {
    detail: &'static str,
}

impl RuntimeConfigError {
    fn new(detail: &'static str) -> Self {
        Self { detail }
    }
}

impl fmt::Display for RuntimeConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.detail)
    }
}

impl std::error::Error for RuntimeConfigError {}

pub(crate) struct LoadedRuntime {
    pub config_path: PathBuf,
    pub listen_address: SocketAddr,
    pub public_issuer: String,
    pub max_request_bytes: usize,
    pub shutdown_grace: Duration,
    pub database_url: String,
    pub service_config: ServiceConfig,
    pub genesis_plan: GenesisRegistryPlan,
    pub genesis_attempt: AttemptId,
    pub management_bootstrap: InitialManagementAuthority,
    /// The separately accountable identity adjudicators installed after management (empty
    /// when none is configured).
    pub adjudication_bootstrap: Vec<InitialAdjudicationAuthority>,
    /// The removals list, kept apart from the database backups. `None` only when the
    /// configuration set `development_without_removals_list`.
    pub removals_file: Option<PathBuf>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RuntimeConfigFile {
    pub(crate) config_version: u8,
    pub(crate) listen_address: String,
    pub(crate) public_issuer: String,
    pub(crate) public_audience: String,
    pub(crate) operator_id: String,
    pub(crate) instance_id: String,
    pub(crate) custody_bundle: FileReference,
    pub(crate) genesis_plan: GenesisReference,
    pub(crate) management_bootstrap: FileReference,
    pub(crate) max_request_bytes: usize,
    pub(crate) shutdown_grace_seconds: u64,
    /// The governed contextual-evidence serving catalog for the derivation routes. Absent
    /// or empty means those routes refuse as unconfigured; populated catalogs require the
    /// matching evidence custody below.
    #[serde(default)]
    pub(crate) contextual_evidence: ratahq_service::ContextualEvidenceCatalog,
    /// Absolute path of the removals list: every departure and erasure, applied again after a
    /// restore before the service opens. Its directory must be writable and must not be part of
    /// the database backups. Required unless the next field is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) removals_file: Option<PathBuf>,
    /// For a development setup without real people only: run without a removals list, so that a
    /// restore can undo a removal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) development_without_removals_list: bool,
}
pub(crate) struct BootstrapReferences {
    pub(crate) custody_bundle: FileReference,
    pub(crate) genesis_plan: GenesisReference,
    pub(crate) management_bootstrap: FileReference,
}

impl RuntimeConfigFile {
    pub(crate) fn for_local_bootstrap(
        listen_address: SocketAddr,
        public_issuer: String,
        operator_id: String,
        instance_id: String,
        references: BootstrapReferences,
        removals_file: PathBuf,
    ) -> Self {
        Self {
            config_version: 1,
            listen_address: listen_address.to_string(),
            public_issuer,
            public_audience: PUBLIC_AUDIENCE.to_owned(),
            operator_id,
            instance_id,
            custody_bundle: references.custody_bundle,
            genesis_plan: references.genesis_plan,
            management_bootstrap: references.management_bootstrap,
            max_request_bytes: MAX_REQUEST_BYTES,
            shutdown_grace_seconds: 10,
            contextual_evidence: ratahq_service::ContextualEvidenceCatalog::default(),
            removals_file: Some(removals_file),
            development_without_removals_list: false,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FileReference {
    pub(crate) path: PathBuf,
    pub(crate) sha256: String,
}

impl FileReference {
    pub(crate) fn pinned(path: PathBuf, bytes: &[u8]) -> Self {
        Self {
            path,
            sha256: sha256_hex(bytes),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GenesisReference {
    pub(crate) path: PathBuf,
    pub(crate) sha256: String,
    pub(crate) attempt: AttemptId,
}

impl GenesisReference {
    pub(crate) fn pinned(path: PathBuf, bytes: &[u8], attempt: AttemptId) -> Self {
        Self {
            path,
            sha256: sha256_hex(bytes),
            attempt,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CustodyBundle {
    pub(crate) history_cursor_secret: String,
    pub(crate) state_binding: String,
    pub(crate) handle_derivation_key: String,
    /// Optional evidence custody: the ledger attestation secret and per-tenant continuity
    /// governor seeds that seal derivation manifests.
    #[serde(default)]
    pub(crate) evidence: Option<EvidenceCustodyBundle>,
    /// Optional 64-hex evidence master secret: a tenant without an explicit entry in
    /// `evidence` derives its attestation secret and governor seed from it. `init` writes it.
    /// Absent together with `evidence`, the served evidence boundary is disabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) evidence_master: Option<String>,
    /// 64-hex authority-row integrity secret. `ratahq-api init` writes it. It is mandatory: the
    /// service refuses to start without it (`integrity-secret`).
    #[serde(default)]
    pub(crate) authority_integrity: Option<String>,
    /// Client secrets that sign-in providers issued, at most one per provider route.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) provider_client_secrets: Vec<ProviderClientSecretEntry>,
}

/// One provider client secret and exactly where it may be sent.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProviderClientSecretEntry {
    pub(crate) application: String,
    pub(crate) route: String,
    pub(crate) client_id: String,
    pub(crate) token_endpoint: String,
    pub(crate) client_secret: String,
}

/// Evidence custody: one service-held attestation secret plus per-tenant signing seeds for
/// the continuity governors that seal manifests and authenticate influence groupings.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EvidenceCustodyBundle {
    /// 64-hex secret that MAC-authenticates stored evidence rows.
    #[serde(default)]
    pub(crate) attestation_secret: Option<String>,
    /// Per-tenant continuity-governor seeds; at most one per tenant.
    #[serde(default)]
    pub(crate) continuity_governor_signing_seeds: Vec<TenantSeed>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TenantSeed {
    pub(crate) tenant_id: String,
    /// 64-hex 32-byte signing seed.
    pub(crate) seed: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ManagementBootstrap {
    pub(crate) registration: RegisteredWorkloadClient,
    pub(crate) grant: WorkloadGrant,
    pub(crate) approved_packages: Vec<ApprovedConsumerPackageWire>,
    pub(crate) management_activation: ApplicationActivationDecision,
    pub(crate) retention_policy: RetentionPolicy,
    /// Optional identity adjudicator client (`identity-adjudication` scope only). Absent unless
    /// the operator provisioned one; omitted from the file when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) adjudicator: Option<AdjudicatorBootstrap>,
    /// Further identity adjudicators, each its own client, key and lifecycle. Dual-control
    /// merge and split need at least two adjudicators in total. Omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) adjudicators: Vec<AdjudicatorBootstrap>,
}

/// The startup-installed identity adjudicator: one registration and its grant.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AdjudicatorBootstrap {
    pub(crate) registration: RegisteredWorkloadClient,
    pub(crate) grant: WorkloadGrant,
}

impl From<AdjudicatorBootstrap> for InitialAdjudicationAuthority {
    fn from(value: AdjudicatorBootstrap) -> Self {
        Self {
            registration: value.registration,
            grant: value.grant,
        }
    }
}

impl From<&InitialManagementAuthority> for ManagementBootstrap {
    fn from(value: &InitialManagementAuthority) -> Self {
        Self {
            registration: value.registration.clone(),
            grant: value.grant.clone(),
            approved_packages: value
                .approved_packages
                .iter()
                .map(ApprovedConsumerPackageWire::from)
                .collect(),
            management_activation: value.management_activation.clone(),
            retention_policy: value.retention_policy.clone(),
            adjudicator: None,
            adjudicators: Vec::new(),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApprovedConsumerPackageWire {
    pub(crate) tenant_template: TenantRecordWire,
    pub(crate) application_template: ApplicationRecordWire,
    pub(crate) registration: RegisteredWorkloadClient,
    pub(crate) grant: WorkloadGrant,
    pub(crate) roster: FirstPartyControlRoster,
    pub(crate) admission_policies: AdmissionPolicySet,
    pub(crate) activation: ApplicationActivationDecision,
    pub(crate) application_registration_at: u64,
    pub(crate) application_credential_expires_at: u64,
}

impl From<&ApprovedConsumerPackage> for ApprovedConsumerPackageWire {
    fn from(value: &ApprovedConsumerPackage) -> Self {
        Self {
            tenant_template: value.tenant_template.clone(),
            application_template: value.application_template.clone(),
            registration: value.registration.clone(),
            grant: value.grant.clone(),
            roster: value.roster.clone(),
            admission_policies: value.admission_policies.clone(),
            activation: value.activation.clone(),
            application_registration_at: value.application_registration_at,
            application_credential_expires_at: value.application_credential_expires_at,
        }
    }
}

impl From<ApprovedConsumerPackageWire> for ApprovedConsumerPackage {
    fn from(value: ApprovedConsumerPackageWire) -> Self {
        Self {
            tenant_template: value.tenant_template,
            application_template: value.application_template,
            registration: value.registration,
            grant: value.grant,
            roster: value.roster,
            admission_policies: value.admission_policies,
            activation: value.activation,
            application_registration_at: value.application_registration_at,
            application_credential_expires_at: value.application_credential_expires_at,
        }
    }
}

impl From<ManagementBootstrap> for InitialManagementAuthority {
    fn from(value: ManagementBootstrap) -> Self {
        Self {
            registration: value.registration,
            grant: value.grant,
            approved_packages: value
                .approved_packages
                .into_iter()
                .map(ApprovedConsumerPackage::from)
                .collect(),
            management_activation: value.management_activation,
            retention_policy: value.retention_policy,
        }
    }
}
pub(crate) fn canonical_public_origin(value: &str) -> Result<String, RuntimeConfigError> {
    let canonical = value.strip_suffix('/').unwrap_or(value);
    if canonical.ends_with('/') {
        return Err(RuntimeConfigError::new("public origin is invalid"));
    }
    ProblemTypeBase::from_public_issuer(canonical)
        .map_err(|_| RuntimeConfigError::new("public origin is invalid"))?;
    Ok(canonical.to_owned())
}

pub(crate) fn load_from_environment() -> Result<LoadedRuntime, RuntimeConfigError> {
    let config_path = env::var_os("RATAHQ_CONFIG_PATH")
        .map(PathBuf::from)
        .ok_or_else(|| RuntimeConfigError::new("RATAHQ_CONFIG_PATH is required"))?;
    if !config_path.is_absolute() {
        return Err(RuntimeConfigError::new(
            "RATAHQ_CONFIG_PATH must be an absolute path",
        ));
    }
    let database_url = database_url_from_environment()?;

    load(&config_path, database_url)
}

pub(crate) fn database_url_from_environment() -> Result<String, RuntimeConfigError> {
    let database_url = env::var("RATAHQ_DATABASE_URL")
        .map_err(|_| RuntimeConfigError::new("RATAHQ_DATABASE_URL is required"))?;
    if database_url.is_empty()
        || database_url.len() > DATABASE_URL_MAX_BYTES
        || database_url.chars().any(char::is_control)
    {
        return Err(RuntimeConfigError::new("RATAHQ_DATABASE_URL is invalid"));
    }

    Ok(database_url)
}

fn load(config_path: &Path, database_url: String) -> Result<LoadedRuntime, RuntimeConfigError> {
    let config_bytes = read_bounded(config_path, CONFIG_MAX_BYTES, "runtime config")?;
    let config: RuntimeConfigFile = parse_json(&config_bytes, "runtime config")?;
    validate_config(&config)?;

    let custody_bytes = read_verified(&config.custody_bundle, CUSTODY_MAX_BYTES, "custody bundle")?;
    let custody = parse_custody(&custody_bytes)?;
    let genesis_bytes = read_verified_genesis(&config.genesis_plan)?;
    let genesis_plan: GenesisRegistryPlan = parse_json(&genesis_bytes, "genesis plan")?;
    let bootstrap_bytes = read_verified(
        &config.management_bootstrap,
        BOOTSTRAP_MAX_BYTES,
        "management bootstrap",
    )?;
    let mut management: ManagementBootstrap = parse_json(&bootstrap_bytes, "management bootstrap")?;
    let adjudication_bootstrap: Vec<InitialAdjudicationAuthority> = management
        .adjudicator
        .take()
        .into_iter()
        .chain(std::mem::take(&mut management.adjudicators))
        .map(InitialAdjudicationAuthority::from)
        .collect();
    if management.approved_packages.is_empty()
        || management.approved_packages.len() > MAX_APPROVED_ONBOARDING_PACKAGES
    {
        return Err(RuntimeConfigError::new(
            "management bootstrap approved package bound is invalid",
        ));
    }

    let operator = OperatorPrincipal::new(config.operator_id)
        .map_err(|_| RuntimeConfigError::new("operator_id is invalid"))?;
    let instance_id = InstanceId::new(config.instance_id)
        .map_err(|_| RuntimeConfigError::new("instance_id is invalid"))?;
    let approval = LocalGenesisApproval::new(config.genesis_plan.attempt.clone(), &genesis_plan)
        .map_err(|_| RuntimeConfigError::new("genesis approval could not be fixed"))?;
    let handle_key = HandleDerivationKey::new(custody.handle_derivation_key)
        .map_err(|_| RuntimeConfigError::new("custody handle derivation key is invalid"))?;

    let evidence_master = custody
        .evidence_master
        .as_deref()
        .map(|hex| decode_secret(hex, "evidence master"))
        .transpose()?;
    let mut evidence_custody = match custody.evidence.as_ref() {
        Some(bundle) => {
            let attestation = bundle
                .attestation_secret
                .as_deref()
                .map(|hex| decode_secret(hex, "evidence attestation"))
                .transpose()?;
            let mut tenants = std::collections::BTreeSet::new();
            let mut seeds = Vec::with_capacity(bundle.continuity_governor_signing_seeds.len());
            for entry in &bundle.continuity_governor_signing_seeds {
                let tenant = ratahq_tenancy::domain::TenantId::new(entry.tenant_id.clone())
                    .map_err(|_| {
                        RuntimeConfigError::new("evidence custody tenant id is invalid")
                    })?;
                if !tenants.insert(tenant.clone()) {
                    return Err(RuntimeConfigError::new(
                        "evidence custody duplicates a tenant governor seed",
                    ));
                }
                seeds.push(ratahq_service::GovernorSeedMaterial {
                    tenant_id: tenant,
                    seed: decode_secret(&entry.seed, "evidence governor seed")?,
                });
            }
            ratahq_service::EvidenceCustodyMaterial {
                attestation_secret: attestation,
                governor_signing_seeds: seeds,
                master_secret: None,
            }
        }
        None => ratahq_service::EvidenceCustodyMaterial::default(),
    };
    evidence_custody.master_secret = evidence_master;

    let management_bootstrap = InitialManagementAuthority::from(management);
    let expected_token_audience = format!(
        "{}/api/v1/token",
        config.public_issuer.trim_end_matches('/')
    );
    if management_bootstrap.registration.token_endpoint_audience != expected_token_audience {
        return Err(RuntimeConfigError::new(
            "management bootstrap token audience does not match public issuer",
        ));
    }
    if management_bootstrap.grant.audience != config.public_audience {
        return Err(RuntimeConfigError::new(
            "management bootstrap grant audience does not match public audience",
        ));
    }
    if management_bootstrap
        .approved_packages
        .iter()
        .any(|package| {
            package.registration.token_endpoint_audience != expected_token_audience
                || package.grant.audience != config.public_audience
        })
    {
        return Err(RuntimeConfigError::new(
            "approved package audience does not match public configuration",
        ));
    }
    if management_bootstrap.registration.tenant_id != genesis_plan.tenant().tenant().as_str()
        || management_bootstrap.registration.application_id
            != genesis_plan.application().application().as_str()
    {
        return Err(RuntimeConfigError::new(
            "management bootstrap coordinates do not match genesis plan",
        ));
    }
    let mut adjudicator_ids = std::collections::BTreeSet::new();
    let mut adjudicator_keys = std::collections::BTreeSet::new();
    if adjudication_bootstrap.iter().any(|adjudicator| {
        !adjudicator_ids.insert(adjudicator.registration.client_id.clone())
            || !adjudicator_keys.insert(adjudicator.registration.verifying_key)
    }) {
        return Err(RuntimeConfigError::new(
            "adjudicator bootstrap entries must have distinct client ids and keys",
        ));
    }
    for adjudicator in &adjudication_bootstrap {
        if adjudicator.registration.token_endpoint_audience != expected_token_audience
            || adjudicator.grant.audience != config.public_audience
            || adjudicator.grant.scopes != [ratahq_service::ADJUDICATION_SCOPE]
            || adjudicator.registration.client_id == management_bootstrap.registration.client_id
            || adjudicator.registration.verifying_key
                == management_bootstrap.registration.verifying_key
            || management_bootstrap
                .approved_packages
                .iter()
                .any(|package| {
                    package.registration.verifying_key == adjudicator.registration.verifying_key
                        || package.registration.client_id == adjudicator.registration.client_id
                })
        {
            return Err(RuntimeConfigError::new(
                "adjudicator bootstrap must be a distinct client and key holding only identity-adjudication",
            ));
        }
    }

    Ok(LoadedRuntime {
        config_path: config_path.to_path_buf(),
        listen_address: config
            .listen_address
            .parse()
            .map_err(|_| RuntimeConfigError::new("listen_address is invalid"))?,
        public_issuer: config.public_issuer,
        max_request_bytes: config.max_request_bytes,
        removals_file: config.removals_file,
        shutdown_grace: Duration::from_secs(config.shutdown_grace_seconds),
        database_url,
        service_config: ServiceConfig {
            operator,
            instance_id,
            local_genesis_approval: Some(approval),
            handle_key,
            custody: CustodyMaterial {
                history_cursor_secret: decode_secret(
                    &custody.history_cursor_secret,
                    "history cursor secret",
                )?,
                state_binding: decode_secret(&custody.state_binding, "state binding")?,
                evidence: evidence_custody,
                authority_integrity: custody
                    .authority_integrity
                    .as_deref()
                    .map(|hex| decode_secret(hex, "authority integrity"))
                    .transpose()?,
                provider_client_secrets: custody
                    .provider_client_secrets
                    .into_iter()
                    .map(|entry| {
                        ratahq_service::ProviderClientSecret::new(
                            entry.application,
                            entry.route,
                            entry.client_id,
                            entry.token_endpoint,
                            entry.client_secret,
                        )
                        .map_err(|_| {
                            RuntimeConfigError::new("custody provider client secret is invalid")
                        })
                    })
                    .collect::<Result<_, _>>()?,
            },
            contextual_evidence: config.contextual_evidence,
        },
        genesis_plan,
        genesis_attempt: config.genesis_plan.attempt,
        management_bootstrap,
        adjudication_bootstrap,
    })
}

fn validate_config(config: &RuntimeConfigFile) -> Result<(), RuntimeConfigError> {
    if config.config_version != 1 {
        return Err(RuntimeConfigError::new("config_version is unsupported"));
    }
    if config.max_request_bytes == 0 || config.max_request_bytes > MAX_REQUEST_BYTES {
        return Err(RuntimeConfigError::new("max_request_bytes is invalid"));
    }
    if config.shutdown_grace_seconds == 0 || config.shutdown_grace_seconds > MAX_SHUTDOWN_SECONDS {
        return Err(RuntimeConfigError::new("shutdown_grace_seconds is invalid"));
    }
    ProblemTypeBase::from_public_issuer(&config.public_issuer)
        .map_err(|_| RuntimeConfigError::new("public_issuer is invalid"))?;
    if config.public_audience.is_empty()
        || config.public_audience.len() > 256
        || config.public_audience.chars().any(char::is_whitespace)
    {
        return Err(RuntimeConfigError::new("public_audience is invalid"));
    }
    check_reference(&config.custody_bundle, "custody bundle")?;
    check_reference(
        &FileReference {
            path: config.genesis_plan.path.clone(),
            sha256: config.genesis_plan.sha256.clone(),
        },
        "genesis plan",
    )?;
    check_reference(&config.management_bootstrap, "management bootstrap")?;
    match (
        &config.removals_file,
        config.development_without_removals_list,
    ) {
        (Some(path), false) if path.is_absolute() => Ok(()),
        (Some(_), false) => Err(RuntimeConfigError::new(
            "removals_file path must be absolute",
        )),
        (None, true) => Ok(()),
        (None, false) => Err(RuntimeConfigError::new("removals_file is required")),
        (Some(_), true) => Err(RuntimeConfigError::new(
            "removals_file and development_without_removals_list exclude each other",
        )),
    }
}

fn check_reference(
    reference: &FileReference,
    label: &'static str,
) -> Result<(), RuntimeConfigError> {
    if !reference.path.is_absolute() {
        return Err(RuntimeConfigError::new(match label {
            "custody bundle" => "custody bundle path must be absolute",
            "genesis plan" => "genesis plan path must be absolute",
            _ => "management bootstrap path must be absolute",
        }));
    }
    if reference.sha256.len() != 64
        || !reference
            .sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(RuntimeConfigError::new(match label {
            "custody bundle" => "custody bundle digest is invalid",
            "genesis plan" => "genesis plan digest is invalid",
            _ => "management bootstrap digest is invalid",
        }));
    }
    Ok(())
}

fn read_verified(
    reference: &FileReference,
    maximum: u64,
    label: &'static str,
) -> Result<Vec<u8>, RuntimeConfigError> {
    let bytes = read_bounded(&reference.path, maximum, label)?;
    if sha256_hex(&bytes) != reference.sha256 {
        return Err(RuntimeConfigError::new(match label {
            "custody bundle" => "custody bundle digest mismatch",
            _ => "management bootstrap digest mismatch",
        }));
    }
    Ok(bytes)
}

fn read_verified_genesis(reference: &GenesisReference) -> Result<Vec<u8>, RuntimeConfigError> {
    let bytes = read_bounded(&reference.path, GENESIS_MAX_BYTES, "genesis plan")?;
    if sha256_hex(&bytes) != reference.sha256 {
        return Err(RuntimeConfigError::new("genesis plan digest mismatch"));
    }
    Ok(bytes)
}

fn read_bounded(
    path: &Path,
    maximum: u64,
    label: &'static str,
) -> Result<Vec<u8>, RuntimeConfigError> {
    let file = File::open(path).map_err(|_| file_error(label))?;
    if file.metadata().map_err(|_| file_error(label))?.len() > maximum {
        return Err(size_error(label));
    }
    let mut bytes = Vec::new();
    let mut limited: Take<File> = file.take(maximum + 1);
    limited
        .read_to_end(&mut bytes)
        .map_err(|_| file_error(label))?;
    if bytes.len() as u64 > maximum {
        return Err(size_error(label));
    }
    Ok(bytes)
}

fn parse_json<T: for<'de> Deserialize<'de>>(
    bytes: &[u8],
    label: &'static str,
) -> Result<T, RuntimeConfigError> {
    serde_json::from_slice(bytes).map_err(|_| match label {
        "runtime config" => RuntimeConfigError::new("runtime config JSON is invalid"),
        "custody bundle" => RuntimeConfigError::new("custody bundle JSON is invalid"),
        "genesis plan" => RuntimeConfigError::new("genesis plan JSON is invalid"),
        _ => RuntimeConfigError::new("management bootstrap JSON is invalid"),
    })
}

/// The custody secrets the sealed composite needed. R8 phase 6 retired them; the bundle is
/// `deny_unknown_fields`, so a bundle that still names one is refused, by the secret's name
/// (never its value).
const RETIRED_CUSTODY_SECRETS: [(&str, &str); 2] = [
    (
        "identity_snapshot",
        "custody bundle names the retired identity_snapshot secret; remove it and repin the custody bundle digest",
    ),
    (
        "registry_snapshot",
        "custody bundle names the retired registry_snapshot secret; remove it and repin the custody bundle digest",
    ),
];

fn parse_custody(bytes: &[u8]) -> Result<CustodyBundle, RuntimeConfigError> {
    parse_json(bytes, "custody bundle").map_err(|invalid| {
        serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(bytes)
            .ok()
            .and_then(|fields| {
                RETIRED_CUSTODY_SECRETS
                    .iter()
                    .find(|(name, _)| fields.contains_key(*name))
            })
            .map_or(invalid, |(_, detail)| RuntimeConfigError::new(detail))
    })
}

fn file_error(label: &'static str) -> RuntimeConfigError {
    match label {
        "runtime config" => RuntimeConfigError::new("runtime config could not be read"),
        "custody bundle" => RuntimeConfigError::new("custody bundle could not be read"),
        "genesis plan" => RuntimeConfigError::new("genesis plan could not be read"),
        _ => RuntimeConfigError::new("management bootstrap could not be read"),
    }
}

fn size_error(label: &'static str) -> RuntimeConfigError {
    match label {
        "runtime config" => RuntimeConfigError::new("runtime config exceeds its size limit"),
        "custody bundle" => RuntimeConfigError::new("custody bundle exceeds its size limit"),
        "genesis plan" => RuntimeConfigError::new("genesis plan exceeds its size limit"),
        _ => RuntimeConfigError::new("management bootstrap exceeds its size limit"),
    }
}

fn decode_secret(value: &str, label: &'static str) -> Result<[u8; 32], RuntimeConfigError> {
    if value.len() != 64 {
        return Err(secret_error(label));
    }
    let mut output = [0_u8; 32];
    let (chunks, _) = value.as_bytes().as_chunks::<2>();
    for (index, pair) in chunks.iter().enumerate() {
        let high = decode_nibble(pair[0]).ok_or_else(|| secret_error(label))?;
        let low = decode_nibble(pair[1]).ok_or_else(|| secret_error(label))?;
        output[index] = (high << 4) | low;
    }
    Ok(output)
}

fn decode_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn secret_error(label: &'static str) -> RuntimeConfigError {
    match label {
        "authn snapshot" => RuntimeConfigError::new("authn snapshot key is invalid"),
        "authz snapshot" => RuntimeConfigError::new("authz snapshot key is invalid"),
        "session signing" => RuntimeConfigError::new("session signing key is invalid"),
        "directory snapshot" => RuntimeConfigError::new("directory snapshot key is invalid"),
        "evidence attestation" => RuntimeConfigError::new("evidence attestation key is invalid"),
        "evidence governor seed" => RuntimeConfigError::new("evidence governor seed is invalid"),
        "evidence master" => RuntimeConfigError::new("evidence master secret is invalid"),
        "authority integrity" => RuntimeConfigError::new("authority integrity key is invalid"),
        _ => RuntimeConfigError::new("custody secret is invalid"),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    crate::hex::encode(&Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn temporary_directory(label: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        env::temp_dir().join(format!(
            "ratahq-runtime-{label}-{}-{nonce}",
            std::process::id()
        ))
    }

    fn initialize(directory: &Path, with_adjudicator: bool) {
        initialize_with(directory, u8::from(with_adjudicator));
    }

    fn initialize_with(directory: &Path, adjudicators: u8) {
        crate::bootstrap::initialize(crate::bootstrap::InitOptions {
            directory: directory.to_path_buf(),
            public_origin: "https://api.local.test".to_owned(),
            listen_address: None,
            container_paths: false,
            adjudicators,
        })
        .unwrap();
    }

    #[test]
    fn init_with_adjudicator_loads_a_distinct_adjudication_only_principal() {
        let directory = temporary_directory("adjudicator");
        initialize(&directory, true);
        let loaded = load(
            &directory.join("runtime.json"),
            "postgres://unused.invalid/ratahq".to_owned(),
        )
        .unwrap();
        assert_eq!(loaded.adjudication_bootstrap.len(), 1);
        let adjudicator = loaded.adjudication_bootstrap[0].clone();
        assert_eq!(
            adjudicator.grant.scopes,
            vec![ratahq_service::ADJUDICATION_SCOPE.to_owned()]
        );
        let management = &loaded.management_bootstrap;
        assert_ne!(
            adjudicator.registration.client_id,
            management.registration.client_id
        );
        assert_ne!(
            adjudicator.registration.verifying_key,
            management.registration.verifying_key
        );
        assert!(
            !management
                .grant
                .scopes
                .iter()
                .chain(
                    management
                        .approved_packages
                        .iter()
                        .flat_map(|package| package.grant.scopes.iter())
                )
                .any(|scope| scope == ratahq_service::ADJUDICATION_SCOPE)
        );
        let credential: serde_json::Value = serde_json::from_slice(
            &std::fs::read(directory.join("adjudicator-credential.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(credential["client_id"], "client-local-adjudicator");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(directory.join("adjudicator-credential.json"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_configuration_names_a_removals_list_or_opts_out_for_development() {
        let directory = temporary_directory("removals");
        initialize(&directory, false);
        let path = directory.join("runtime.json");
        let original: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let load_with = |file: Option<&str>, opt_out: bool| {
            let mut runtime = original.clone();
            let fields = runtime.as_object_mut().unwrap();
            fields.remove("removals_file");
            if let Some(file) = file {
                fields.insert("removals_file".to_owned(), file.into());
            }
            if opt_out {
                fields.insert("development_without_removals_list".to_owned(), true.into());
            }
            std::fs::write(&path, serde_json::to_vec(&runtime).unwrap()).unwrap();
            load(&path, "postgres://unused.invalid/ratahq".to_owned())
                .map(|loaded| loaded.removals_file)
                .map_err(|error| error.to_string())
        };
        assert_eq!(load_with(Some("/list"), false), Ok(Some("/list".into())));
        assert_eq!(load_with(None, true), Ok(None));
        assert_eq!(
            load_with(None, false),
            Err("removals_file is required".to_owned())
        );
        assert!(load_with(Some("list"), false).is_err());
        assert!(load_with(Some("/list"), true).is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Rewrite the adjudicator entry of an initialized management bootstrap and repin it.
    fn patch_adjudicator(directory: &Path, patch: impl FnOnce(&mut serde_json::Value)) {
        let path = directory.join("management-bootstrap.json");
        let mut bootstrap: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        patch(&mut bootstrap);
        let bytes = serde_json::to_vec(&bootstrap).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let runtime_path = directory.join("runtime.json");
        let mut runtime: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&runtime_path).unwrap()).unwrap();
        runtime["management_bootstrap"]["sha256"] = serde_json::json!(sha256_hex(&bytes));
        std::fs::write(&runtime_path, serde_json::to_vec(&runtime).unwrap()).unwrap();
    }

    #[test]
    fn the_loader_refuses_an_adjudicator_reusing_another_clients_key_or_id() {
        type Patch = fn(&mut serde_json::Value);
        let cases: [(&str, Patch); 3] = [
            ("management key", |bootstrap| {
                bootstrap["adjudicator"]["registration"]["verifying_key"] =
                    bootstrap["registration"]["verifying_key"].clone();
            }),
            ("package key", |bootstrap| {
                bootstrap["adjudicator"]["registration"]["verifying_key"] =
                    bootstrap["approved_packages"][0]["registration"]["verifying_key"].clone();
            }),
            ("package client id", |bootstrap| {
                let id = bootstrap["approved_packages"][0]["registration"]["client_id"].clone();
                bootstrap["adjudicator"]["registration"]["client_id"] = id.clone();
                bootstrap["adjudicator"]["grant"]["client_id"] = id;
            }),
        ];
        for (label, patch) in cases {
            let directory = temporary_directory("adjudicator-reuse");
            initialize(&directory, true);
            // The unpatched bootstrap loads, so each refusal below is the patched reuse.
            assert!(
                load(
                    &directory.join("runtime.json"),
                    "postgres://unused.invalid/ratahq".to_owned()
                )
                .is_ok()
            );
            patch_adjudicator(&directory, patch);
            assert!(
                load(
                    &directory.join("runtime.json"),
                    "postgres://unused.invalid/ratahq".to_owned()
                )
                .is_err(),
                "{label}"
            );
            std::fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn init_with_two_adjudicators_loads_two_distinct_adjudication_only_principals() {
        let directory = temporary_directory("two-adjudicators");
        initialize_with(&directory, 2);
        let loaded = load(
            &directory.join("runtime.json"),
            "postgres://unused.invalid/ratahq".to_owned(),
        )
        .unwrap();
        assert_eq!(loaded.adjudication_bootstrap.len(), 2);
        let [first, second] = [
            &loaded.adjudication_bootstrap[0],
            &loaded.adjudication_bootstrap[1],
        ];
        // The first keeps the Phase A names exactly; the second is suffixed.
        assert_eq!(first.registration.client_id, "client-local-adjudicator");
        assert_eq!(second.registration.client_id, "client-local-adjudicator-2");
        assert_ne!(
            first.registration.verifying_key,
            second.registration.verifying_key
        );
        for adjudicator in [first, second] {
            assert_eq!(
                adjudicator.grant.scopes,
                vec![ratahq_service::ADJUDICATION_SCOPE.to_owned()]
            );
        }
        for file in [
            "adjudicator-credential.json",
            "adjudicator-2-credential.json",
        ] {
            assert!(directory.join(file).exists(), "{file}");
        }
        let bootstrap: serde_json::Value = serde_json::from_slice(
            &std::fs::read(directory.join("management-bootstrap.json")).unwrap(),
        )
        .unwrap();
        assert!(bootstrap["adjudicator"].is_object());
        assert_eq!(bootstrap["adjudicators"].as_array().unwrap().len(), 1);
        // Two configured adjudicators with one key refuse to load.
        patch_adjudicator(&directory, |bootstrap| {
            bootstrap["adjudicators"][0]["registration"]["verifying_key"] =
                bootstrap["adjudicator"]["registration"]["verifying_key"].clone();
        });
        assert!(
            load(
                &directory.join("runtime.json"),
                "postgres://unused.invalid/ratahq".to_owned()
            )
            .is_err()
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// Rewrite the custody bundle of an initialized directory and repin it.
    fn patch_custody(directory: &Path, patch: impl FnOnce(&mut serde_json::Value)) {
        let path = directory.join("custody.json");
        let mut custody: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        patch(&mut custody);
        let bytes = serde_json::to_vec(&custody).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let runtime_path = directory.join("runtime.json");
        let mut runtime: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&runtime_path).unwrap()).unwrap();
        runtime["custody_bundle"]["sha256"] = serde_json::json!(sha256_hex(&bytes));
        std::fs::write(&runtime_path, serde_json::to_vec(&runtime).unwrap()).unwrap();
    }

    #[test]
    fn the_loader_admits_provider_client_secrets_and_never_echoes_a_refused_one() {
        let directory = temporary_directory("provider-client-secret");
        initialize(&directory, false);
        let entry = |secret: &str| {
            serde_json::json!([{
                "application": "app-one",
                "route": "primary",
                "client_id": "client",
                "token_endpoint": "https://idp.example/token",
                "client_secret": secret,
            }])
        };
        let read = || {
            load(
                &directory.join("runtime.json"),
                "postgres://unused.invalid/ratahq".to_owned(),
            )
        };
        patch_custody(&directory, |custody| {
            custody["provider_client_secrets"] = entry("issued-by-the-provider");
        });
        let held = &read()
            .unwrap()
            .service_config
            .custody
            .provider_client_secrets;
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].expose(), b"issued-by-the-provider");
        patch_custody(&directory, |custody| {
            custody["provider_client_secrets"] = entry("has a space");
        });
        assert_eq!(
            read().err().unwrap().to_string(),
            "custody provider client secret is invalid"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// `init` writes the evidence master, so a tenant onboarded later has evidence custody
    /// with no explicit entry; the loader passes it to the service, and refuses a malformed or
    /// reused one.
    #[test]
    fn init_writes_an_evidence_master_that_the_loader_admits() {
        let directory = temporary_directory("evidence-master");
        initialize(&directory, false);
        let loaded = load(
            &directory.join("runtime.json"),
            "postgres://unused.invalid/ratahq".to_owned(),
        )
        .unwrap();
        let evidence = &loaded.service_config.custody.evidence;
        let master = evidence
            .master_secret
            .expect("init writes the evidence master");
        let onboarded = ratahq_tenancy::domain::TenantId::new("tenant-onboarded-later").unwrap();
        assert!(evidence.governor_seed(&onboarded).is_some());
        assert_ne!(Some(master), evidence.attestation_secret);
        ratahq_service::custody::ServiceCustody::establish(loaded.service_config.custody).unwrap();

        patch_custody(&directory, |custody| {
            custody["evidence_master"] = serde_json::json!("not-hex");
        });
        let refused = load(
            &directory.join("runtime.json"),
            "postgres://unused.invalid/ratahq".to_owned(),
        )
        .err()
        .unwrap();
        assert_eq!(refused.to_string(), "evidence master secret is invalid");

        patch_custody(&directory, |custody| {
            custody["evidence_master"] = custody["state_binding"].clone();
        });
        let reused = load(
            &directory.join("runtime.json"),
            "postgres://unused.invalid/ratahq".to_owned(),
        )
        .unwrap();
        assert!(
            ratahq_service::custody::ServiceCustody::establish(reused.service_config.custody)
                .is_err()
        );

        patch_custody(&directory, |custody| {
            custody.as_object_mut().unwrap().remove("evidence_master");
        });
        let without = load(
            &directory.join("runtime.json"),
            "postgres://unused.invalid/ratahq".to_owned(),
        )
        .unwrap();
        assert_eq!(without.service_config.custody.evidence.master_secret, None);
        assert!(
            without
                .service_config
                .custody
                .evidence
                .governor_seed(&onboarded)
                .is_none()
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// R8 phase 6 retired the two composite snapshot secrets. A custody bundle that still
    /// carries either is refused by the secret's name, never echoing its value; with both
    /// removed the same bundle loads and establishes custody.
    #[test]
    fn a_custody_bundle_naming_a_retired_snapshot_secret_is_refused_by_name() {
        let directory = temporary_directory("retired-custody-secret");
        initialize(&directory, false);
        let load_error = |directory: &Path| {
            load(
                &directory.join("runtime.json"),
                "postgres://unused.invalid/ratahq".to_owned(),
            )
            .err()
            .map(|error| error.to_string())
        };
        assert_eq!(load_error(&directory), None);
        let retired_value = "ab".repeat(32);
        for name in ["identity_snapshot", "registry_snapshot"] {
            patch_custody(&directory, |custody| {
                custody[name] = serde_json::json!(retired_value);
            });
            let detail = load_error(&directory).unwrap();
            assert_eq!(
                detail,
                format!(
                    "custody bundle names the retired {name} secret; remove it and repin the custody bundle digest"
                )
            );
            assert!(!detail.contains(&retired_value), "{detail}");
            patch_custody(&directory, |custody| {
                custody.as_object_mut().unwrap().remove(name);
            });
        }
        // Any other unknown member is still refused, as before, without naming a secret.
        patch_custody(&directory, |custody| {
            custody["unrelated_member"] = serde_json::json!(retired_value);
        });
        assert_eq!(
            load_error(&directory).unwrap(),
            "custody bundle JSON is invalid"
        );
        patch_custody(&directory, |custody| {
            custody.as_object_mut().unwrap().remove("unrelated_member");
        });
        let loaded = load(
            &directory.join("runtime.json"),
            "postgres://unused.invalid/ratahq".to_owned(),
        )
        .unwrap();
        ratahq_service::custody::ServiceCustody::establish(loaded.service_config.custody).unwrap();
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn default_init_provisions_no_adjudicator() {
        let directory = temporary_directory("no-adjudicator");
        initialize(&directory, false);
        let loaded = load(
            &directory.join("runtime.json"),
            "postgres://unused.invalid/ratahq".to_owned(),
        )
        .unwrap();
        assert!(loaded.adjudication_bootstrap.is_empty());
        assert!(!directory.join("adjudicator-credential.json").exists());
        let management =
            std::fs::read_to_string(directory.join("management-bootstrap.json")).unwrap();
        assert!(!management.contains("adjudicator"));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
