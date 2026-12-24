//! Governed contextual-evidence serving configuration.
//!
//! The derivation routes (`derive_passport_reliability`, `project_room_moderation`,
//! `trust_opinion`) never accept caller-supplied authority: the parameter set, room declaration,
//! moderation policy, trust releases, vocabulary packs, mapping sets, and trusted signer keys all
//! come from this operator-owned catalog, established once at startup and rebuilt identically on
//! restore. Anything a request names but the catalog does not admit is refused, not defaulted.
//!
//! Custody holds the secrets (ledger attestation, per-tenant continuity-governor seeds, the
//! evidence master that tenants without an explicit entry derive both from); this module holds
//! only the public governed material plus the per-request admission helpers that apply
//! `now`-sensitive lifecycle windows.
use std::collections::BTreeMap;
use std::sync::Arc;

use ed25519_dalek::SigningKey;
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::{Deserialize, Serialize};

use crate::{
    consumer::{ReliabilityDerivationServingRequest, RoomModerationServingRequest},
    context_contracts::{
        ContextId, MappingSet, MappingSetId, MappingSetWire, RoomContextDeclaration,
        RoomContextDeclarationWire, RoomId, VocabularyPack, VocabularyPackId, VocabularyPackWire,
    },
    custody::ServiceCustody,
    error::ServiceError,
    evidence_contracts::MembershipHandle,
    evidence_persistence::EvidenceKeyRegistry,
    reliability_derivation::{PassportDerivationParameterSet, ReliabilityDerivationInput},
    room_moderation_projection::{
        RoomInfluenceGrouping, RoomModerationPolicy, check_snapshot_admissibility,
    },
    trust_opinion::{DEFAULT_CACHED_AREAS, MAX_CACHED_AREAS, TrustAreaCache},
    trust_release::{AdmittedTrustRelease, TrustGovernance, TrustRelease, trust_defaults},
};

/// One evidence signer identity trusted for ledger ingestion, expressed as public material.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustedEvidenceSigner {
    pub tenant_id: TenantId,
    pub actor_handle: MembershipHandle,
    /// Lowercase hex ed25519 verifying key (64 characters).
    pub verifying_key_hex: String,
}

/// One derivation parameter set scoped to exactly one application. The set itself carries
/// no application coordinate; scoping here is what makes selection workload-bound.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScopedParameterSet {
    pub application_id: ApplicationId,
    pub parameters: PassportDerivationParameterSet,
}

/// One served room: the declaration wire plus its admitted moderation policy. The policy's
/// `application_id`/`room_id` content must match the declaration wire's.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomServingConfig {
    pub declaration: RoomContextDeclarationWire,
    pub policy: RoomModerationPolicy,
}

/// The operator-owned governed material for the served derivation boundary.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContextualEvidenceCatalog {
    /// Evidence signers whose keys are trusted for ledger verification.
    #[serde(default)]
    pub trusted_signers: Vec<TrustedEvidenceSigner>,
    /// Derivation parameter sets, at most one per application.
    #[serde(default)]
    pub parameter_sets: Vec<ScopedParameterSet>,
    /// Served rooms: declaration wire plus admitted policy per room.
    #[serde(default)]
    pub rooms: Vec<RoomServingConfig>,
    /// Vocabulary pack wires; admitted per request under the request's `now`.
    #[serde(default)]
    pub vocabulary_packs: Vec<VocabularyPackWire>,
    /// Mapping set wires; admitted per request against the admitted packs.
    #[serde(default)]
    pub mapping_sets: Vec<MappingSetWire>,
    /// Governor-signed trust releases, at most one per (tenant, application, context). Optional:
    /// a scope without one is served under the built-in defaults.
    #[serde(default)]
    pub trust_releases: Vec<TrustRelease>,
    /// Area graphs this instance keeps, `1..=MAX_CACHED_AREAS`; absent means
    /// `DEFAULT_CACHED_AREAS` (8). Each entry holds one area's mapped evidence, its graph, the
    /// community chain run and up to `MAX_MEMOIZED_COMMUNITY_OPINIONS` memoized opinions: about
    /// 0.75 KB per admitted evidence atom of the area (about 1.5 GB at 2,000,000 atoms, the
    /// measurement of `docs/plans/2026-11-10-platform-trust-api.md` §6), so size the bound to
    /// the largest areas served, not to their number. A runtime knob, not governed material.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trust_area_cache_entries: Option<usize>,
}

impl ContextualEvidenceCatalog {
    /// True when nothing governed is configured. Combined with absent evidence custody this
    /// leaves the boundary unestablished entirely (`None`).
    pub fn is_empty(&self) -> bool {
        self.trusted_signers.is_empty()
            && self.parameter_sets.is_empty()
            && self.rooms.is_empty()
            && self.vocabulary_packs.is_empty()
            && self.mapping_sets.is_empty()
            && self.trust_releases.is_empty()
    }
}

/// The established serving configuration. Built once in `RataHqService::start`; deliberately not serialized because it is operator config, not state.
pub struct ContextualEvidence {
    /// Signer/governor/attestation material for opening an authenticated ledger view.
    keys: EvidenceKeyRegistry,
    cut_cache: crate::evidence_persistence::DerivationCutCache,
    /// Admitted parameter set per application.
    parameter_sets: BTreeMap<ApplicationId, PassportDerivationParameterSet>,
    /// Served rooms keyed by (application, room): wire plus admitted policy.
    rooms: BTreeMap<(ApplicationId, RoomId), (RoomContextDeclarationWire, RoomModerationPolicy)>,
    /// Raw pack wires; admitted per request because admission windows are `now`-sensitive.
    vocabulary_packs: Vec<VocabularyPackWire>,
    /// Raw mapping set wires; admitted per request against the admitted packs.
    mapping_sets: Vec<MappingSetWire>,
    trust_releases: BTreeMap<(TenantId, ApplicationId, ContextId), Arc<AdmittedTrustRelease>>,
    trust_areas: TrustAreaCache,
}

fn decode_verifying_key(hex_value: &str) -> Result<[u8; 32], ServiceError> {
    let bytes = hex::decode(hex_value).map_err(|_| ServiceError::StartRefused {
        detail: "a trusted evidence signer verifying key is not hex".to_owned(),
    })?;
    bytes.try_into().map_err(|_| ServiceError::StartRefused {
        detail: "a trusted evidence signer verifying key is not 32 bytes".to_owned(),
    })
}

impl ContextualEvidence {
    /// Establish the boundary from custody secrets and the public catalog.
    ///
    /// Returns `None` when neither custody nor catalog configure the boundary: the derivation
    /// routes then refuse as unconfigured. Any configured-but-invalid material refuses
    /// startup rather than degrading to an implicit authority.
    pub fn establish(
        custody: &ServiceCustody,
        catalog: &ContextualEvidenceCatalog,
    ) -> Result<Option<Self>, ServiceError> {
        let custody_configured = custody.evidence_attestation().is_some()
            || !custody.evidence_governors().is_empty()
            || custody.evidence_master().is_some();
        if !custody_configured && catalog.is_empty() {
            return Ok(None);
        }

        let mut keys = EvidenceKeyRegistry::new();
        if let Some(secret) = custody.evidence_attestation() {
            keys.establish_attestation_secret(secret).map_err(|error| {
                ServiceError::StartRefused {
                    detail: format!("evidence attestation secret refused: {error}"),
                }
            })?;
        }
        if let Some(master) = custody.evidence_master() {
            keys.establish_derivation_master(master).map_err(|error| {
                ServiceError::StartRefused {
                    detail: format!("evidence master secret refused: {error}"),
                }
            })?;
        }
        for (tenant_id, governor) in custody.evidence_governors() {
            keys.establish_continuity_governor(
                tenant_id.clone(),
                governor.verifying_key().to_bytes(),
            )
            .map_err(|error| ServiceError::StartRefused {
                detail: format!("evidence continuity governor refused: {error}"),
            })?;
        }
        for signer in &catalog.trusted_signers {
            keys.establish_signer(
                signer.tenant_id.clone(),
                signer.actor_handle.clone(),
                decode_verifying_key(&signer.verifying_key_hex)?,
            )
            .map_err(|error| ServiceError::StartRefused {
                detail: format!("trusted evidence signer refused: {error}"),
            })?;
        }

        let mut parameter_sets = BTreeMap::new();
        for scoped in &catalog.parameter_sets {
            let parameters = PassportDerivationParameterSet::admit(scoped.parameters.clone())
                .map_err(|error| ServiceError::StartRefused {
                    detail: format!("derivation parameter set refused: {error}"),
                })?;
            if parameter_sets
                .insert(scoped.application_id.clone(), parameters)
                .is_some()
            {
                return Err(ServiceError::StartRefused {
                    detail: format!(
                        "application {} holds two derivation parameter sets",
                        scoped.application_id.as_str()
                    ),
                });
            }
        }

        let mut rooms = BTreeMap::new();
        for room in &catalog.rooms {
            let policy = RoomModerationPolicy::admit(room.policy.clone()).map_err(|error| {
                ServiceError::StartRefused {
                    detail: format!("room moderation policy refused: {error}"),
                }
            })?;
            if policy.content.application_id != room.declaration.application_id
                || policy.content.room_id != room.declaration.room_id
            {
                return Err(ServiceError::StartRefused {
                    detail: "room moderation policy does not match its served room declaration"
                        .to_owned(),
                });
            }
            if rooms
                .insert(
                    (
                        room.declaration.application_id.clone(),
                        room.declaration.room_id.clone(),
                    ),
                    (room.declaration.clone(), policy),
                )
                .is_some()
            {
                return Err(ServiceError::StartRefused {
                    detail: format!(
                        "room {} is configured twice under application {}",
                        room.declaration.room_id.as_str(),
                        room.declaration.application_id.as_str()
                    ),
                });
            }
        }

        let cached_areas = catalog
            .trust_area_cache_entries
            .unwrap_or(DEFAULT_CACHED_AREAS);
        if !(1..=MAX_CACHED_AREAS).contains(&cached_areas) {
            return Err(ServiceError::StartRefused {
                detail: format!(
                    "trust_area_cache_entries must be between 1 and {MAX_CACHED_AREAS}"
                ),
            });
        }
        trust_defaults().map_err(|error| ServiceError::StartRefused {
            detail: format!("the built-in trust parameter set refused: {error}"),
        })?;
        let mut trust_releases = BTreeMap::new();
        for release in &catalog.trust_releases {
            let admitted =
                AdmittedTrustRelease::admit(release.clone(), &keys).map_err(|error| {
                    ServiceError::StartRefused {
                        detail: format!("trust release refused: {error}"),
                    }
                })?;
            let content = &admitted.release.content;
            let scope = (
                content.tenant_id.clone(),
                content.application_id.clone(),
                content.context_id.clone(),
            );
            if trust_releases.insert(scope, Arc::new(admitted)).is_some() {
                return Err(ServiceError::StartRefused {
                    detail: format!(
                        "context {} holds two trust releases under application {}",
                        release.content.context_id.as_str(),
                        release.content.application_id.as_str()
                    ),
                });
            }
        }

        Ok(Some(Self {
            keys,
            cut_cache: Default::default(),
            parameter_sets,
            rooms,
            vocabulary_packs: catalog.vocabulary_packs.clone(),
            mapping_sets: catalog.mapping_sets.clone(),
            trust_releases,
            trust_areas: TrustAreaCache::with_capacity(cached_areas),
        }))
    }

    /// The signer, governor, and attestation material ledger handles open with.
    pub(crate) fn keys(&self) -> &EvidenceKeyRegistry {
        &self.keys
    }

    /// Admit every configured vocabulary pack at `now`. Stale or malformed wires drop out;
    /// anything that needs one fails precisely at the point of use.
    fn admit_packs(&self, now: u64) -> BTreeMap<(VocabularyPackId, u64), VocabularyPack> {
        self.vocabulary_packs
            .iter()
            .filter_map(|wire| {
                VocabularyPack::admit(wire.clone(), now)
                    .ok()
                    .map(|pack| ((pack.wire().pack_id.clone(), pack.wire().version), pack))
            })
            .collect()
    }

    /// Admit every configured mapping set at `now` against the admitted packs.
    fn admit_sets(
        &self,
        packs: &BTreeMap<(VocabularyPackId, u64), VocabularyPack>,
        now: u64,
    ) -> BTreeMap<(MappingSetId, u64), MappingSet> {
        self.mapping_sets
            .iter()
            .filter_map(|wire| {
                let source = packs.get(&(wire.source_pack_id.clone(), wire.source_pack_version))?;
                let target = packs.get(&(wire.target_pack_id.clone(), wire.target_pack_version))?;
                MappingSet::admit(wire.clone(), source, target, now)
                    .ok()
                    .map(|set| ((set.wire().mapping_set_id.clone(), set.wire().version), set))
            })
            .collect()
    }

    /// Resolve the governed pieces for one reliability derivation request.
    ///
    /// The caller's key names context coordinates only; the pack/set digests, the cutoff,
    /// and the parameter set all come from governed material. `tenant`/`application` are the
    /// authorized workload's coordinates — never request fields.
    pub(crate) fn derivation_parts(
        &self,
        tenant: &TenantId,
        application: &ApplicationId,
        request: ReliabilityDerivationServingRequest,
        custody: &ServiceCustody,
        now: u64,
    ) -> Result<DerivationServingParts, ServiceError> {
        let ReliabilityDerivationServingRequest {
            key,
            declarations,
            mapping_hops,
        } = request;
        let packs = self.admit_packs(now);
        let sets = self.admit_sets(&packs, now);
        let pack = packs
            .get(&(key.vocabulary_pack_id.clone(), key.vocabulary_pack_version))
            .ok_or_else(|| catalog_refused("vocabulary pack"))?;
        let set = sets
            .get(&(key.mapping_set_id.clone(), key.mapping_set_version))
            .ok_or_else(|| catalog_refused("mapping set"))?;
        let parameters = self
            .parameter_sets
            .get(application)
            .cloned()
            .ok_or_else(|| unconfigured("derivation parameter set"))?;
        let governor = custody
            .evidence_governor(tenant)
            .ok_or_else(|| unconfigured("evidence continuity governor"))?;
        let mapping_lineage = crate::reliability_derivation::MappingLineage {
            mapping_set_id: key.mapping_set_id.clone(),
            mapping_set_version: key.mapping_set_version,
            mapping_set_digest: set.fingerprint().map_err(catalog_error)?,
            mapping_hops,
        };
        let input = ReliabilityDerivationInput {
            key,
            declarations,
            mapping_lineage,
            vocabulary_pack_digest: pack.fingerprint().map_err(catalog_error)?,
            calculation_cutoff_unix_seconds: now,
        };
        Ok(DerivationServingParts {
            parameters,
            input,
            keys: self.keys.clone(),
            cut_cache: self.cut_cache.clone(),
            governor,
        })
    }

    /// Resolve the governed room for one moderation-projection request.
    ///
    /// Refuses a grouping that names a tenant, application, or room other than the authorized
    /// workload's — an early, explicit authorization boundary ahead of the engine's own
    /// opaque grouping checks.
    pub(crate) fn room_parts(
        &self,
        tenant: &TenantId,
        application: &ApplicationId,
        request: RoomModerationServingRequest,
        custody: &ServiceCustody,
        now: u64,
    ) -> Result<RoomServingParts, ServiceError> {
        let RoomModerationServingRequest {
            room_id,
            grouping,
            input,
        } = request;
        if grouping.content.tenant_id != *tenant
            || grouping.content.application_id != *application
            || grouping.content.room_id != room_id
        {
            return Err(ServiceError::ConsumerRefused {
                code: "request-refused",
                detail: "influence grouping does not match the authorized workload and room"
                    .to_owned(),
            });
        }
        let (declaration_wire, policy) = self
            .rooms
            .get(&(application.clone(), room_id))
            .cloned()
            .ok_or_else(|| unconfigured("served room"))?;
        // A08: every supplied snapshot must carry this application's governed parameter set
        // exactly — forged ceilings or relaxed bounds refuse here, at the earliest boundary
        // check, before any durable work (D07).
        let parameters = self
            .parameter_sets
            .get(application)
            .cloned()
            .ok_or_else(|| unconfigured("derivation parameter set"))?;
        check_snapshot_admissibility(&declaration_wire, &parameters, &input).map_err(|error| {
            ServiceError::ConsumerRefused {
                code: "projection-refused",
                detail: format!("{error}"),
            }
        })?;
        let governor = custody
            .evidence_governor(tenant)
            .ok_or_else(|| unconfigured("evidence continuity governor"))?;
        let packs = self.admit_packs(now);
        let sets = self.admit_sets(&packs, now);
        let room = RoomContextDeclaration::admit(declaration_wire, &packs, &sets, now)
            .map_err(catalog_error)?;
        Ok(RoomServingParts {
            room,
            policy,
            parameters,
            grouping,
            input,
            keys: self.keys.clone(),
            cut_cache: self.cut_cache.clone(),
            governor,
        })
    }
}

impl ContextualEvidence {
    /// The governed pieces one trust opinion needs: the release configured for this workload
    /// and context, else the built-in defaults with the application's platform handle as the
    /// one anchor and verifier. A configured release's window and anchors are checked by the
    /// caller.
    pub(crate) fn trust_parts(
        &self,
        tenant: &TenantId,
        application: &ApplicationId,
        context: &ContextId,
        custody: &ServiceCustody,
    ) -> Result<TrustServingParts, ServiceError> {
        let platform = crate::evidence_contracts::platform_handle_of(tenant, application);
        let governance =
            match self
                .trust_releases
                .get(&(tenant.clone(), application.clone(), context.clone()))
            {
                Some(release) => TrustGovernance::Release(Arc::clone(release)),
                None => TrustGovernance::defaults(platform.clone()).map_err(|error| {
                    ServiceError::DurableStateUnreadable {
                        detail: format!("the built-in trust parameter set refused: {error}"),
                    }
                })?,
            };
        Ok(TrustServingParts {
            tenant: tenant.clone(),
            application: application.clone(),
            context: context.clone(),
            platform,
            governance: Arc::new(governance),
            keys: self.keys.clone(),
            cut_cache: self.cut_cache.clone(),
            areas: self.trust_areas.clone(),
            governor: custody.evidence_governor(tenant),
        })
    }
}

#[cfg(test)]
impl ContextualEvidence {
    pub(crate) fn trust_area_builds(&self) -> u64 {
        self.trust_areas.builds()
    }

    pub(crate) fn trust_area_keys(&self) -> Vec<crate::trust_opinion::AreaKey> {
        self.trust_areas.cached_keys()
    }

    pub(crate) fn trust_community_runs(&self) -> u64 {
        self.trust_areas.community_runs()
    }
}

/// The governed pieces a detached trust-opinion fetch needs.
pub(crate) struct TrustServingParts {
    pub tenant: TenantId,
    pub application: ApplicationId,
    pub context: ContextId,
    /// The application's platform handle (`ratahq_contract::platform_handle`).
    pub platform: MembershipHandle,
    pub governance: Arc<TrustGovernance>,
    pub keys: EvidenceKeyRegistry,
    pub cut_cache: crate::evidence_persistence::DerivationCutCache,
    pub areas: TrustAreaCache,
    /// `None` when custody holds neither a governor seed for the tenant nor the evidence master:
    /// the cut cannot be sealed.
    pub governor: Option<Arc<SigningKey>>,
}

/// The governed pieces a detached reliability fetch needs: nothing caller-supplied beyond the
/// key/declarations the workload is authorized to request.
pub(crate) struct DerivationServingParts {
    pub parameters: PassportDerivationParameterSet,
    pub input: ReliabilityDerivationInput,
    pub keys: EvidenceKeyRegistry,
    pub cut_cache: crate::evidence_persistence::DerivationCutCache,
    pub governor: Arc<SigningKey>,
}

/// The governed pieces a detached room-moderation fetch needs.
pub(crate) struct RoomServingParts {
    pub room: RoomContextDeclaration,
    pub policy: RoomModerationPolicy,
    /// The governed parameter set every supplied snapshot was admitted against.
    pub parameters: PassportDerivationParameterSet,
    pub grouping: RoomInfluenceGrouping,
    pub input: crate::room_moderation_projection::RoomModerationProjectionInput,
    pub keys: EvidenceKeyRegistry,
    pub cut_cache: crate::evidence_persistence::DerivationCutCache,
    pub governor: Arc<SigningKey>,
}

fn catalog_refused(artifact: &'static str) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "context-catalog-refused",
        detail: format!("the governed catalog does not admit the requested {artifact}"),
    }
}

fn catalog_error(error: crate::context_contracts::ContextContractError) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "context-catalog-refused",
        detail: format!("governed context catalog refused: {error}"),
    }
}

fn unconfigured(artifact: &'static str) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "contextual-evidence-unconfigured",
        detail: format!("no governed {artifact} is configured for this workload"),
    }
}
