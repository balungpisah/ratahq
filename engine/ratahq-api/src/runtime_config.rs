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
use ratahq_authn::{AssuranceCatalog, ProviderRoute, ProviderRouteRegistry};
use ratahq_engine::{AdmissionPolicySet, FirstPartyControlRoster, OperatorPrincipal};
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    ApplicationActivationDecision, ApprovedConsumerPackage, InitialManagementAuthority,
    LocalGenesisApproval, ServiceConfig,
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
const MAX_PROVIDER_ROUTES: usize = 128;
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
    pub(crate) assurance_catalog: AssuranceCatalog,
    pub(crate) max_authentication_fact_age_seconds: u64,
    pub(crate) provider_routes: Vec<ProviderRoute>,
    /// The governed contextual-evidence serving catalog for the derivation routes. Absent
    /// or empty means those routes refuse as unconfigured; populated catalogs require the
    /// matching evidence custody below.
    #[serde(default)]
    pub(crate) contextual_evidence: ratahq_service::ContextualEvidenceCatalog,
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
        assurance_catalog: AssuranceCatalog,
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
            assurance_catalog,
            max_authentication_fact_age_seconds: 300,
            provider_routes: Vec::new(),
            contextual_evidence: ratahq_service::ContextualEvidenceCatalog::default(),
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
    pub(crate) identity_snapshot: String,
    pub(crate) authn_snapshot: String,
    pub(crate) authz_snapshot: String,
    pub(crate) session_signing: String,
    pub(crate) directory_snapshot: String,
    pub(crate) registry_snapshot: String,
    pub(crate) session_signing_key_id: String,
    pub(crate) handle_derivation_key: String,
    /// Optional evidence custody: the ledger attestation secret and per-tenant continuity
    /// governor seeds that seal derivation manifests. Absent disables the served boundary.
    #[serde(default)]
    pub(crate) evidence: Option<EvidenceCustodyBundle>,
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
    let custody: CustodyBundle = parse_json(&custody_bytes, "custody bundle")?;
    let genesis_bytes = read_verified_genesis(&config.genesis_plan)?;
    let genesis_plan: GenesisRegistryPlan = parse_json(&genesis_bytes, "genesis plan")?;
    let bootstrap_bytes = read_verified(
        &config.management_bootstrap,
        BOOTSTRAP_MAX_BYTES,
        "management bootstrap",
    )?;
    let management: ManagementBootstrap = parse_json(&bootstrap_bytes, "management bootstrap")?;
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

    let control_tenant =
        ratahq_authz::TenantId::new(genesis_plan.tenant().tenant().as_str().to_owned())
            .map_err(|_| RuntimeConfigError::new("genesis control tenant is invalid"))?;
    let control_application = ratahq_authz::ApplicationId::new(
        genesis_plan.application().application().as_str().to_owned(),
    )
    .map_err(|_| RuntimeConfigError::new("genesis control application is invalid"))?;

    let mut provider_routes = ProviderRouteRegistry::new();
    for route in config.provider_routes {
        provider_routes.register(route);
    }

    let evidence_custody = match custody.evidence.as_ref() {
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
            }
        }
        None => ratahq_service::EvidenceCustodyMaterial::default(),
    };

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

    Ok(LoadedRuntime {
        config_path: config_path.to_path_buf(),
        listen_address: config
            .listen_address
            .parse()
            .map_err(|_| RuntimeConfigError::new("listen_address is invalid"))?,
        public_issuer: config.public_issuer,
        max_request_bytes: config.max_request_bytes,
        shutdown_grace: Duration::from_secs(config.shutdown_grace_seconds),
        database_url,
        service_config: ServiceConfig {
            operator,
            instance_id,
            control_scope: (control_tenant, control_application),
            local_genesis_approval: Some(approval),
            handle_key,
            custody: CustodyMaterial {
                identity_snapshot: decode_secret(&custody.identity_snapshot, "identity snapshot")?,
                authn_snapshot: decode_secret(&custody.authn_snapshot, "authn snapshot")?,
                authz_snapshot: decode_secret(&custody.authz_snapshot, "authz snapshot")?,
                session_signing: decode_secret(&custody.session_signing, "session signing")?,
                directory_snapshot: decode_secret(
                    &custody.directory_snapshot,
                    "directory snapshot",
                )?,
                registry_snapshot: decode_secret(&custody.registry_snapshot, "registry snapshot")?,
                session_signing_key_id: custody.session_signing_key_id,
                evidence: evidence_custody,
            },
            contextual_evidence: config.contextual_evidence,
            assurance_catalog: config.assurance_catalog,
            max_authentication_fact_age_seconds: config.max_authentication_fact_age_seconds,
            provider_routes,
        },
        genesis_plan,
        genesis_attempt: config.genesis_plan.attempt,
        management_bootstrap,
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
    if config.max_authentication_fact_age_seconds == 0 {
        return Err(RuntimeConfigError::new(
            "max_authentication_fact_age_seconds is invalid",
        ));
    }
    if config.provider_routes.len() > MAX_PROVIDER_ROUTES {
        return Err(RuntimeConfigError::new("provider_routes is too large"));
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
    Ok(())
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
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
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
        "identity snapshot" => RuntimeConfigError::new("identity snapshot key is invalid"),
        "authn snapshot" => RuntimeConfigError::new("authn snapshot key is invalid"),
        "authz snapshot" => RuntimeConfigError::new("authz snapshot key is invalid"),
        "session signing" => RuntimeConfigError::new("session signing key is invalid"),
        "directory snapshot" => RuntimeConfigError::new("directory snapshot key is invalid"),
        "registry snapshot" => RuntimeConfigError::new("registry snapshot key is invalid"),
        "evidence attestation" => RuntimeConfigError::new("evidence attestation key is invalid"),
        "evidence governor seed" => RuntimeConfigError::new("evidence governor seed is invalid"),
        _ => RuntimeConfigError::new("custody secret is invalid"),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    crate::hex::encode(&Sha256::digest(bytes))
}
