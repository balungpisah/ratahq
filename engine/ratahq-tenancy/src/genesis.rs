//! The tenancy-owned part of epoch-one genesis.
//!
//! This module owns one deliberately small transition: install the exact first management
//! tenant/application pair into an empty registry and retain an immutable disposition proving
//! which attempt, complete plan, and durable publication revision were accepted. It does not
//! model or mint the private local `GenesisCapability`, and it does not persist the aggregate.
//! The owning service must match its startup approval, consume that capability, atomically
//! persist this registry, and cross-check the recorded publication revision against the store.

use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    domain::{
        ApplicationId, ApplicationLifecycleState, AttemptId, CredentialReference, TenantId,
        TenantKind, UnixSeconds, validate_identifier,
    },
    error::TenancyError,
    record::{ApplicationRecord, TenantRecord},
};

/// Domain separator and schema version for the canonical complete-plan digest.
pub const GENESIS_REGISTRY_PLAN_DIGEST_DOMAIN: &str = "ratahq:tenancy:genesis-registry-plan:v1";

macro_rules! genesis_identifier {
    ($(#[$doc:meta])* $name:ident, $field:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, TenancyError> {
                let value = value.into();
                validate_identifier($field, &value)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

genesis_identifier!(
    /// The exact deployment namespace authorized for one epoch-one registry plan.
    GenesisDeploymentId,
    "genesis_deployment_id"
);
genesis_identifier!(
    /// The unique identity of the non-repeatable genesis ceremony.
    GenesisIdentity,
    "genesis_identity"
);

/// A validated SHA-256 digest of one complete [`GenesisRegistryPlan`].
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct GenesisPlanDigest(String);

impl GenesisPlanDigest {
    pub fn from_canonical_sha256(value: impl Into<String>) -> Result<Self, TenancyError> {
        let value = value.into();
        let digest =
            value
                .strip_prefix("sha256:")
                .ok_or_else(|| TenancyError::GenesisPlanMalformed {
                    detail: "plan digest must start with 'sha256:'".to_owned(),
                })?;
        if digest.len() != 64
            || !digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
        {
            return Err(TenancyError::GenesisPlanMalformed {
                detail: "plan digest must contain exactly 64 lowercase hexadecimal digits"
                    .to_owned(),
            });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for GenesisPlanDigest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::from_canonical_sha256(value).map_err(serde::de::Error::custom)
    }
}

/// The durable store revision at which the completed genesis registry was first published.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct GenesisPublicationRevision(u64);

impl GenesisPublicationRevision {
    pub fn new(revision: u64) -> Result<Self, TenancyError> {
        if revision == 0 {
            return Err(TenancyError::GenesisPublicationRevisionInvalid { revision });
        }
        Ok(Self(revision))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl<'de> Deserialize<'de> for GenesisPublicationRevision {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let revision = u64::deserialize(deserializer)?;
        Self::new(revision).map_err(serde::de::Error::custom)
    }
}

/// The complete tenancy-owned portion of the approved epoch-one plan.
///
/// Fields are private so a plan cannot become malformed after construction. Serialization is
/// deterministic: nested collections are ordered and the wire shape has a fixed field order.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(into = "GenesisRegistryPlanWire")]
pub struct GenesisRegistryPlan {
    deployment: GenesisDeploymentId,
    genesis: GenesisIdentity,
    tenant: TenantRecord,
    application: ApplicationRecord,
    initial_credential: CredentialReference,
    credential_expires_at: Option<UnixSeconds>,
    expires_at: UnixSeconds,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct GenesisRegistryPlanWire {
    deployment: GenesisDeploymentId,
    genesis: GenesisIdentity,
    tenant: TenantRecord,
    application: ApplicationRecord,
    initial_credential: CredentialReference,
    credential_expires_at: Option<UnixSeconds>,
    expires_at: UnixSeconds,
}

impl From<GenesisRegistryPlan> for GenesisRegistryPlanWire {
    fn from(plan: GenesisRegistryPlan) -> Self {
        Self {
            deployment: plan.deployment,
            genesis: plan.genesis,
            tenant: plan.tenant,
            application: plan.application,
            initial_credential: plan.initial_credential,
            credential_expires_at: plan.credential_expires_at,
            expires_at: plan.expires_at,
        }
    }
}

impl TryFrom<GenesisRegistryPlanWire> for GenesisRegistryPlan {
    type Error = TenancyError;

    fn try_from(wire: GenesisRegistryPlanWire) -> Result<Self, Self::Error> {
        Self::new(
            wire.deployment,
            wire.genesis,
            wire.tenant,
            wire.application,
            wire.initial_credential,
            wire.credential_expires_at,
            wire.expires_at,
        )
    }
}

impl<'de> Deserialize<'de> for GenesisRegistryPlan {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = GenesisRegistryPlanWire::deserialize(deserializer)?;
        Self::try_from(wire).map_err(serde::de::Error::custom)
    }
}

impl GenesisRegistryPlan {
    pub fn new(
        deployment: GenesisDeploymentId,
        genesis: GenesisIdentity,
        tenant: TenantRecord,
        application: ApplicationRecord,
        initial_credential: CredentialReference,
        credential_expires_at: Option<UnixSeconds>,
        expires_at: UnixSeconds,
    ) -> Result<Self, TenancyError> {
        if tenant.kind() != TenantKind::Ordinary {
            return Err(TenancyError::GenesisPlanMalformed {
                detail: "the management tenant must be an ordinary tenant, not a singleton"
                    .to_owned(),
            });
        }
        if application.owning_tenant() != tenant.tenant() {
            return Err(TenancyError::GenesisPlanMalformed {
                detail: format!(
                    "management application {} names tenant {}, not planned tenant {}",
                    application.application(),
                    application.owning_tenant(),
                    tenant.tenant()
                ),
            });
        }
        if application.lifecycle_state() != ApplicationLifecycleState::Proposed {
            return Err(TenancyError::GenesisPlanMalformed {
                detail: format!(
                    "management application must begin proposed, not {}",
                    application.lifecycle_state()
                ),
            });
        }
        if application.predecessor().is_some() {
            return Err(TenancyError::GenesisPlanMalformed {
                detail: "the epoch-one management application cannot have a predecessor".to_owned(),
            });
        }
        if application.credential_references().len() != 1
            || !application
                .credential_references()
                .contains(&initial_credential)
        {
            return Err(TenancyError::GenesisPlanMalformed {
                detail: "the management application must declare exactly its planned initial credential reference"
                    .to_owned(),
            });
        }
        if tenant.accountable_operator() != application.verified_operator() {
            return Err(TenancyError::GenesisPlanMalformed {
                detail: "tenant and management application must name the same accountable operator"
                    .to_owned(),
            });
        }
        if expires_at <= tenant.created_at() {
            return Err(TenancyError::GenesisPlanMalformed {
                detail: format!(
                    "plan expiry {expires_at} must be after tenant creation at {}",
                    tenant.created_at()
                ),
            });
        }
        Ok(Self {
            deployment,
            genesis,
            tenant,
            application,
            initial_credential,
            credential_expires_at,
            expires_at,
        })
    }

    pub fn deployment(&self) -> &GenesisDeploymentId {
        &self.deployment
    }

    pub fn genesis(&self) -> &GenesisIdentity {
        &self.genesis
    }

    pub fn tenant(&self) -> &TenantRecord {
        &self.tenant
    }

    pub fn application(&self) -> &ApplicationRecord {
        &self.application
    }

    /// The reference to the initial epoch, never credential material.
    pub fn initial_credential(&self) -> &CredentialReference {
        &self.initial_credential
    }

    pub fn credential_expires_at(&self) -> Option<UnixSeconds> {
        self.credential_expires_at
    }

    pub fn expires_at(&self) -> UnixSeconds {
        self.expires_at
    }

    /// Digest the complete plan under a versioned tenancy-specific domain.
    pub fn canonical_digest(&self) -> Result<GenesisPlanDigest, TenancyError> {
        let bytes =
            serde_json::to_vec(self).map_err(|error| TenancyError::RecordSerialization {
                reason: error.to_string(),
            })?;
        let mut hasher = Sha256::new();
        hasher.update((GENESIS_REGISTRY_PLAN_DIGEST_DOMAIN.len() as u64).to_be_bytes());
        hasher.update(GENESIS_REGISTRY_PLAN_DIGEST_DOMAIN.as_bytes());
        hasher.update((bytes.len() as u64).to_be_bytes());
        hasher.update(bytes);
        GenesisPlanDigest::from_canonical_sha256(format!("sha256:{:x}", hasher.finalize()))
    }
}

/// The typed input to the tenancy-owned atomic genesis transition.
pub struct GenesisRegistryRequest {
    pub plan: GenesisRegistryPlan,
    pub attempt: AttemptId,
    /// The nonzero durable store revision reserved for the first genesis publication.
    pub publication_revision: GenesisPublicationRevision,
    /// Digest supplied by the already-validated epoch-one artifact. It must match the complete
    /// local plan; the registry does not claim to validate that artifact or its capability.
    pub expected_plan_digest: GenesisPlanDigest,
    /// Caller-supplied evaluation time. The crate samples no wall clock and makes no claim that
    /// this value is trusted; the owning service must obtain it from its validated context.
    pub now: UnixSeconds,
}

/// Immutable evidence that this registry consumed its one genesis transition.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "GenesisDispositionWire", into = "GenesisDispositionWire")]
pub struct GenesisDisposition {
    attempt: AttemptId,
    publication_revision: GenesisPublicationRevision,
    plan_digest: GenesisPlanDigest,
    plan: GenesisRegistryPlan,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct GenesisDispositionWire {
    attempt: AttemptId,
    publication_revision: GenesisPublicationRevision,
    plan_digest: GenesisPlanDigest,
    plan: GenesisRegistryPlan,
}

impl From<GenesisDisposition> for GenesisDispositionWire {
    fn from(disposition: GenesisDisposition) -> Self {
        Self {
            attempt: disposition.attempt,
            publication_revision: disposition.publication_revision,
            plan_digest: disposition.plan_digest,
            plan: disposition.plan,
        }
    }
}

impl TryFrom<GenesisDispositionWire> for GenesisDisposition {
    type Error = TenancyError;

    fn try_from(wire: GenesisDispositionWire) -> Result<Self, Self::Error> {
        let actual = wire.plan.canonical_digest()?;
        if wire.plan_digest != actual {
            return Err(TenancyError::RestoreRevalidationFailed {
                detail: format!(
                    "genesis disposition records plan digest {} but its complete plan digests to {}",
                    wire.plan_digest.as_str(),
                    actual.as_str()
                ),
            });
        }
        Ok(Self {
            attempt: wire.attempt,
            publication_revision: wire.publication_revision,
            plan_digest: wire.plan_digest,
            plan: wire.plan,
        })
    }
}

impl GenesisDisposition {
    pub(crate) fn complete(
        attempt: AttemptId,
        publication_revision: GenesisPublicationRevision,
        plan_digest: GenesisPlanDigest,
        plan: GenesisRegistryPlan,
    ) -> Self {
        Self {
            attempt,
            publication_revision,
            plan_digest,
            plan,
        }
    }

    pub fn attempt(&self) -> &AttemptId {
        &self.attempt
    }

    pub fn publication_revision(&self) -> GenesisPublicationRevision {
        self.publication_revision
    }

    pub fn plan_digest(&self) -> &GenesisPlanDigest {
        &self.plan_digest
    }

    pub fn plan(&self) -> &GenesisRegistryPlan {
        &self.plan
    }

    pub fn receipt(&self) -> GenesisOwnerReceipt {
        GenesisOwnerReceipt {
            attempt: self.attempt.clone(),
            publication_revision: self.publication_revision,
            plan_digest: self.plan_digest.clone(),
            deployment: self.plan.deployment().clone(),
            genesis: self.plan.genesis().clone(),
            tenant: self.plan.tenant().tenant().clone(),
            application: self.plan.application().application().clone(),
        }
    }
}

/// Stable, secret-free result of the one successful tenancy transition.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct GenesisOwnerReceipt {
    attempt: AttemptId,
    publication_revision: GenesisPublicationRevision,
    plan_digest: GenesisPlanDigest,
    deployment: GenesisDeploymentId,
    genesis: GenesisIdentity,
    tenant: TenantId,
    application: ApplicationId,
}

impl GenesisOwnerReceipt {
    pub fn attempt(&self) -> &AttemptId {
        &self.attempt
    }

    pub fn publication_revision(&self) -> GenesisPublicationRevision {
        self.publication_revision
    }

    pub fn plan_digest(&self) -> &GenesisPlanDigest {
        &self.plan_digest
    }

    pub fn deployment(&self) -> &GenesisDeploymentId {
        &self.deployment
    }

    pub fn genesis(&self) -> &GenesisIdentity {
        &self.genesis
    }

    pub fn tenant(&self) -> &TenantId {
        &self.tenant
    }

    pub fn application(&self) -> &ApplicationId {
        &self.application
    }
}

/// Snapshot-persistent eligibility state. `LegacyIneligible` records an ordinary mutation made
/// without this new genesis seam, preserving current callers without falsely claiming genesis.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "state", content = "disposition")]
pub(crate) enum GenesisRegistryState {
    #[default]
    NeverAttempted,
    Completed(Box<GenesisDisposition>),
    LegacyIneligible,
}

impl GenesisRegistryState {
    pub(crate) fn requires_genesis(&self) -> bool {
        matches!(self, Self::NeverAttempted)
    }

    pub(crate) fn disposition(&self) -> Option<&GenesisDisposition> {
        match self {
            Self::Completed(disposition) => Some(disposition),
            Self::NeverAttempted | Self::LegacyIneligible => None,
        }
    }

    pub(crate) fn note_ordinary_mutation(&mut self) {
        if matches!(self, Self::NeverAttempted) {
            *self = Self::LegacyIneligible;
        }
    }
}
