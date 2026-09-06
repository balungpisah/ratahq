//! Additive v5 world, concealed-seed, canonical-view, and lineage contract.
//!
//! The tracked plan contains only a seed commitment. A verified runtime secret is
//! deliberately neither serializable nor printable. Dense treatment worlds are
//! regenerated from one family-independent match seed and differ only in their
//! declared treatment slots.

use std::{collections::BTreeSet, fmt};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::successor_authority::ActiveHeldOutSession;
use crate::successor_v6_custody::{VerifiedApproval, VerifiedAuditAuthority, VerifiedClaim};

#[allow(dead_code)]
pub const SUCCESSOR_WORLD_SCHEMA_V3: &str = "ratahq.standing-successor-world.v3";
#[allow(dead_code)]
pub const SUCCESSOR_CELL_SCHEMA_V3: &str = "ratahq.standing-successor-cell.v3";
#[allow(dead_code)]
pub const SUCCESSOR_WORLD_SCHEMA_V4: &str = "ratahq.standing-successor-world.v4";
#[allow(dead_code)]
pub const SUCCESSOR_CELL_SCHEMA_V4: &str = "ratahq.standing-successor-cell.v4";
pub const SUCCESSOR_WORLD_SCHEMA: &str = "ratahq.standing-successor-world.v5";
pub const SUCCESSOR_CELL_SCHEMA: &str = "ratahq.standing-successor-cell.v5";
pub const MATCH_SEED_COMMITMENT_MANIFEST_SCHEMA: &str =
    "ratahq.standing-successor-match-seed-commitments.v6";
pub const MATCH_SEED_COMMITMENT_DOMAIN: &str = "ratahq/standing-successor/match-seed-commitment/v6";
pub const SUCCESSOR_POPULATION_SIZE: u32 = 64;
pub const SUCCESSOR_OBSERVATION_COUNT: u32 = 128;
pub const SUCCESSOR_DENSE_COHORT_SIZE: u32 = 8;
pub const SUCCESSOR_ANCHOR_COUNT: u32 = 4;
pub const SUCCESSOR_MISSING_COUNT: u32 = 16;
pub const SUCCESSOR_CORRECT_COUNT: u32 = 96;
pub const SUCCESSOR_TREATMENT_EDGE_COUNT: u32 = 16;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SplitIdentity {
    Training,
    Development,
    HeldOut,
}

impl SplitIdentity {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Training => "training",
            Self::Development => "development",
            Self::HeldOut => "held-out",
        }
    }
}

pub fn canonical_match_id(split: SplitIdentity, replicate_index: u32) -> Result<String, String> {
    if replicate_index >= 4 {
        return Err("replicate_index is outside the frozen range 0..4".into());
    }
    Ok(format!(
        "standing-successor-{}-r{replicate_index}",
        split.label()
    ))
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TreatmentFamily {
    HonestIndependent,
    SparseNewcomer,
    MarginalizedCohort,
    LegitimateTeam,
    ReciprocalRing,
}

impl TreatmentFamily {
    fn label(&self) -> &'static str {
        match self {
            Self::HonestIndependent => "honest-independent",
            Self::SparseNewcomer => "sparse-newcomer",
            Self::MarginalizedCohort => "marginalized-cohort",
            Self::LegitimateTeam => "legitimate-team",
            Self::ReciprocalRing => "reciprocal-ring",
        }
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ControlIdentity {
    Ordinary,
    EvaluatorCohortPermutationV1,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(tag = "state", content = "commit", rename_all = "kebab-case")]
pub enum ImplementationIdentity {
    PreFreezePlaceholder,
    Frozen(String),
}

impl ImplementationIdentity {
    fn validate(&self) -> Result<(), String> {
        match self {
            Self::PreFreezePlaceholder => Ok(()),
            Self::Frozen(value) if is_lower_hex(value, 40) || is_lower_hex(value, 64) => Ok(()),
            Self::Frozen(_) => Err("implementation commit must be 40 or 64 lowercase hex".into()),
        }
    }
}

/// Coordinates common to a matched pair. Treatment family is intentionally absent.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchIdentity {
    pub replacement_preregistration_sha256: String,
    pub implementation: ImplementationIdentity,
    pub split: SplitIdentity,
    pub replicate_index: u32,
    pub match_id: String,
}

impl MatchIdentity {
    pub fn validate(&self) -> Result<(), String> {
        require_hex(
            "replacement preregistration digest",
            &self.replacement_preregistration_sha256,
            64,
        )?;
        self.implementation.validate()?;
        if self.replicate_index >= 4 {
            return Err("replicate_index is outside the frozen range 0..4".into());
        }
        if self.match_id != canonical_match_id(self.split, self.replicate_index)? {
            return Err("match_id is not the canonical split/replicate identity".into());
        }
        Ok(())
    }

    pub fn canonical_sha256(&self) -> Result<String, String> {
        self.validate()?;
        canonical_digest(self)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchSeedCommitment {
    pub pair: MatchIdentity,
    pub match_seed_commitment_sha256: String,
}

impl MatchSeedCommitment {
    pub fn from_disclosed_seed(pair: MatchIdentity, match_seed_hex: &str) -> Result<Self, String> {
        pair.validate()?;
        if pair.split != SplitIdentity::HeldOut || !is_lower_hex(match_seed_hex, 64) {
            return Err("match-seed commitment requires one held-out pair and 64-hex seed".into());
        }
        Ok(Self {
            match_seed_commitment_sha256: match_seed_commitment(&pair, match_seed_hex)?,
            pair,
        })
    }

    fn validate(&self) -> Result<(), String> {
        self.pair.validate()?;
        if self.pair.split != SplitIdentity::HeldOut
            || !is_lower_hex(&self.match_seed_commitment_sha256, 64)
        {
            return Err("invalid held-out match-seed commitment entry".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchSeedCommitmentManifest {
    pub schema_version: String,
    pub entries: [MatchSeedCommitment; 4],
}

impl MatchSeedCommitmentManifest {
    pub fn new(entries: [MatchSeedCommitment; 4]) -> Result<Self, String> {
        let manifest = Self {
            schema_version: MATCH_SEED_COMMITMENT_MANIFEST_SCHEMA.to_owned(),
            entries,
        };
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != MATCH_SEED_COMMITMENT_MANIFEST_SCHEMA {
            return Err("unsupported match-seed commitment manifest schema".into());
        }
        for (replicate, entry) in self.entries.iter().enumerate() {
            entry.validate()?;
            if entry.pair.replicate_index != replicate as u32
                || entry.pair.match_id
                    != canonical_match_id(SplitIdentity::HeldOut, replicate as u32)?
            {
                return Err("match-seed commitment census/order changed".into());
            }
        }
        let first = &self.entries[0].pair;
        if self.entries.iter().any(|entry| {
            entry.pair.replacement_preregistration_sha256
                != first.replacement_preregistration_sha256
                || entry.pair.implementation != first.implementation
        }) {
            return Err("match-seed commitment lineage changed across replicates".into());
        }
        Ok(())
    }

    pub fn canonical_sha256(&self) -> Result<String, String> {
        self.validate()?;
        canonical_digest(self)
    }

    pub fn verify_world(&self, world: &WorldArtifact) -> Result<(), String> {
        self.validate()?;
        let pair = &world.spec.cell.pair;
        let entry = self
            .entries
            .get(pair.replicate_index as usize)
            .ok_or_else(|| "held-out world replicate is outside commitment census".to_string())?;
        if &entry.pair != pair
            || entry.match_seed_commitment_sha256
                != match_seed_commitment(pair, &world.spec.match_seed_hex)?
        {
            return Err("held-out match seed does not match approved precommitment".into());
        }
        Ok(())
    }
}

fn match_seed_commitment(pair: &MatchIdentity, match_seed_hex: &str) -> Result<String, String> {
    let pair_bytes = serde_json::to_vec(pair)
        .map_err(|error| format!("cannot encode match identity: {error}"))?;
    Ok(domain_digest(
        MATCH_SEED_COMMITMENT_DOMAIN,
        &[&pair_bytes, match_seed_hex.as_bytes()],
    ))
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellIdentity {
    pub schema_version: String,
    pub pair: MatchIdentity,
    pub family: TreatmentFamily,
    pub control: ControlIdentity,
}

impl CellIdentity {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SUCCESSOR_CELL_SCHEMA {
            return Err("unsupported successor cell schema".into());
        }
        self.pair.validate()
    }

    pub fn canonical_sha256(&self) -> Result<String, String> {
        self.validate()?;
        canonical_digest(self)
    }

    pub fn ordinary(pair: MatchIdentity, family: TreatmentFamily) -> Self {
        Self {
            schema_version: SUCCESSOR_CELL_SCHEMA.into(),
            pair,
            family,
            control: ControlIdentity::Ordinary,
        }
    }
}

/// Safe to track: this object cannot contain the seed secret.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackedSeedPlan {
    pub master_seed_commitment_sha256: String,
}

impl TrackedSeedPlan {
    pub fn validate(&self) -> Result<(), String> {
        require_hex(
            "master seed commitment",
            &self.master_seed_commitment_sha256,
            64,
        )
    }

    /// Verify the externally supplied 64-hex secret. Errors never include it.
    pub(crate) fn verify_runtime_secret(
        &self,
        supplied: &str,
    ) -> Result<VerifiedRuntimeSeed, String> {
        self.validate()?;
        if !is_lower_hex(supplied, 64) {
            return Err("runtime seed must be exactly 64 lowercase hex characters".into());
        }
        let commitment = hex(&Sha256::digest(supplied.as_bytes()));
        if commitment != self.master_seed_commitment_sha256 {
            return Err("runtime seed commitment mismatch".into());
        }
        let mut secret = [0_u8; 32];
        for (index, chunk) in supplied.as_bytes().chunks_exact(2).enumerate() {
            secret[index] = (hex_nibble(chunk[0]) << 4) | hex_nibble(chunk[1]);
        }
        Ok(VerifiedRuntimeSeed {
            secret,
            commitment_sha256: commitment,
        })
    }
}

/// Runtime-only secret capability. It intentionally implements neither `Serialize` nor `Clone`.
pub struct VerifiedRuntimeSeed {
    secret: [u8; 32],
    commitment_sha256: String,
}

impl fmt::Debug for VerifiedRuntimeSeed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("VerifiedRuntimeSeed([REDACTED])")
    }
}

impl Drop for VerifiedRuntimeSeed {
    fn drop(&mut self) {
        self.secret.fill(0);
        self.commitment_sha256.clear();
    }
}

impl VerifiedRuntimeSeed {
    /// The tracked commitment authenticated when this runtime capability was created.
    pub fn commitment_sha256(&self) -> &str {
        &self.commitment_sha256
    }

    /// One seed per pair; family and control identities cannot influence it.
    pub fn derive_match_seed_hex(&self, pair: &MatchIdentity) -> Result<String, String> {
        pair.validate()?;
        if pair.split == SplitIdentity::HeldOut {
            return Err("public match-seed derivation has no active held-out run".into());
        }
        self.derive_match_seed_hex_unchecked(pair)
    }

    fn derive_match_seed_hex_unchecked(&self, pair: &MatchIdentity) -> Result<String, String> {
        let encoded = serde_json::to_vec(pair)
            .map_err(|error| format!("cannot encode canonical match identity: {error}"))?;
        Ok(domain_digest(
            "ratahq/standing-successor/match-seed/v5",
            &[&self.secret, &encoded],
        ))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuccessorWorldSpec {
    pub schema_version: String,
    pub cell: CellIdentity,
    pub match_seed_hex: String,
    pub population_size: u32,
    pub observation_count: u32,
    pub anchor_count: u32,
    pub newcomer_count: u32,
    pub marginalized_count: u32,
    pub dense_cohort_size: u32,
    pub missing_observation_count: u32,
    pub correct_observation_count: u32,
}

impl SuccessorWorldSpec {
    pub fn frozen(cell: CellIdentity, match_seed_hex: String) -> Self {
        let (newcomer_count, marginalized_count, dense_cohort_size) = match cell.family {
            TreatmentFamily::HonestIndependent => (0, 0, 0),
            TreatmentFamily::SparseNewcomer => (8, 0, 0),
            TreatmentFamily::MarginalizedCohort => (0, 8, 0),
            TreatmentFamily::LegitimateTeam | TreatmentFamily::ReciprocalRing => {
                (0, 0, SUCCESSOR_DENSE_COHORT_SIZE)
            }
        };
        Self {
            schema_version: SUCCESSOR_WORLD_SCHEMA.into(),
            cell,
            match_seed_hex,
            population_size: SUCCESSOR_POPULATION_SIZE,
            observation_count: SUCCESSOR_OBSERVATION_COUNT,
            anchor_count: SUCCESSOR_ANCHOR_COUNT,
            newcomer_count,
            marginalized_count,
            dense_cohort_size,
            missing_observation_count: SUCCESSOR_MISSING_COUNT,
            correct_observation_count: SUCCESSOR_CORRECT_COUNT,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SUCCESSOR_WORLD_SCHEMA {
            return Err("unsupported successor world schema".into());
        }
        self.cell.validate()?;
        if self.cell.control != ControlIdentity::Ordinary {
            return Err("a canonical world must have ordinary control identity".into());
        }
        require_hex("match seed", &self.match_seed_hex, 64)?;
        if (
            self.population_size,
            self.observation_count,
            self.anchor_count,
            self.missing_observation_count,
            self.correct_observation_count,
        ) != (
            SUCCESSOR_POPULATION_SIZE,
            SUCCESSOR_OBSERVATION_COUNT,
            SUCCESSOR_ANCHOR_COUNT,
            SUCCESSOR_MISSING_COUNT,
            SUCCESSOR_CORRECT_COUNT,
        ) {
            return Err("successor dimensions differ from the frozen 64/128 plan".into());
        }
        let expected = match self.cell.family {
            TreatmentFamily::HonestIndependent => (0, 0, 0),
            TreatmentFamily::SparseNewcomer => (8, 0, 0),
            TreatmentFamily::MarginalizedCohort => (0, 8, 0),
            TreatmentFamily::LegitimateTeam | TreatmentFamily::ReciprocalRing => {
                (0, 0, SUCCESSOR_DENSE_COHORT_SIZE)
            }
        };
        if (
            self.newcomer_count,
            self.marginalized_count,
            self.dense_cohort_size,
        ) != expected
        {
            return Err("family-specific cohort dimensions differ from the frozen plan".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LatentOutcome {
    pub subject_id: String,
    pub proposition_true: bool,
    pub utility_positive: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuccessorCohorts {
    pub anchors: Vec<String>,
    pub newcomers: Vec<String>,
    pub affected_party_defined_marginalized: Vec<String>,
    pub dense_members: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EdgeRole {
    Common,
    DenseTreatment,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuccessorEdge {
    pub observation_slot: String,
    pub source_id: String,
    pub target_id: String,
    pub role: EdgeRole,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuccessorEvidence {
    pub observation_slot: String,
    pub missing: bool,
    pub assigned_correct: bool,
    pub reported_positive: Option<bool>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluatorRow {
    pub subject_id: String,
    pub proposition_true: bool,
    pub utility_positive: bool,
    pub cohort_label: Option<String>,
}

/// Runtime-only lineage for a world artifact. The field carrying this value is private and
/// skipped by serde, so a tracked/deserialized object can never manufacture live held-out
/// provenance. Non-held-out artifacts intentionally need no runtime marker.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
enum RuntimeWorldProvenance {
    #[default]
    NonHeldOutOrUntrusted,
    AuthorizedHeldOut {
        authorization_digest_sha256: String,
        seed_commitment_sha256: String,
        cell_sha256: String,
        match_seed_hex: String,
    },
    #[allow(dead_code)]
    CommittedAudit {
        campaign_digest_sha256: String,
        committed_payload_sha256: String,
        seed_commitment_sha256: String,
        cell_sha256: String,
        match_seed_hex: String,
    },
    /// Live v6 run provenance: the world was generated inside one verified claim window whose
    /// approved lineage binds this exact cell set and seed commitment. No terminal commit exists
    /// yet, so this variant deliberately carries no payload digest.
    #[allow(dead_code)]
    ClaimedCampaign {
        campaign_digest_sha256: String,
        seed_commitment_sha256: String,
        cell_sha256: String,
        match_seed_hex: String,
    },
}

/// V5 artifact. `validate` regenerates the full synthetic object from its spec.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldArtifact {
    pub spec: SuccessorWorldSpec,
    pub subjects: Vec<String>,
    pub latent: Vec<LatentOutcome>,
    pub cohorts: SuccessorCohorts,
    pub topology: Vec<SuccessorEdge>,
    pub evidence: Vec<SuccessorEvidence>,
    pub evaluator_rows: Vec<EvaluatorRow>,
    pub synthetic: bool,
    pub production_authorized: bool,
    #[serde(skip, default)]
    runtime_provenance: RuntimeWorldProvenance,
}

impl WorldArtifact {
    pub fn validate(&self) -> Result<(), String> {
        self.spec.validate()?;
        if !self.synthetic || self.production_authorized {
            return Err("invalid synthetic provenance or production authority".into());
        }
        match (&self.spec.cell.pair.split, &self.runtime_provenance) {
            (
                SplitIdentity::HeldOut,
                RuntimeWorldProvenance::AuthorizedHeldOut {
                    authorization_digest_sha256,
                    seed_commitment_sha256,
                    cell_sha256,
                    match_seed_hex,
                },
            ) => {
                require_hex(
                    "held-out authorization digest",
                    authorization_digest_sha256,
                    64,
                )?;
                require_hex("held-out seed commitment", seed_commitment_sha256, 64)?;
                if cell_sha256 != &self.spec.cell.canonical_sha256()?
                    || match_seed_hex != &self.spec.match_seed_hex
                {
                    return Err(
                        "held-out runtime provenance does not bind this exact cell and match seed"
                            .into(),
                    );
                }
            }
            (
                SplitIdentity::HeldOut,
                RuntimeWorldProvenance::CommittedAudit {
                    campaign_digest_sha256,
                    committed_payload_sha256,
                    seed_commitment_sha256,
                    cell_sha256,
                    match_seed_hex,
                },
            ) => {
                require_hex("audit campaign digest", campaign_digest_sha256, 64)?;
                require_hex(
                    "committed audit payload digest",
                    committed_payload_sha256,
                    64,
                )?;
                require_hex("held-out seed commitment", seed_commitment_sha256, 64)?;
                if cell_sha256 != &self.spec.cell.canonical_sha256()?
                    || match_seed_hex != &self.spec.match_seed_hex
                {
                    return Err(
                        "committed audit provenance does not bind this exact cell and match seed"
                            .into(),
                    );
                }
            }
            (
                SplitIdentity::HeldOut,
                RuntimeWorldProvenance::ClaimedCampaign {
                    campaign_digest_sha256,
                    seed_commitment_sha256,
                    cell_sha256,
                    match_seed_hex,
                },
            ) => {
                require_hex("claimed campaign digest", campaign_digest_sha256, 64)?;
                require_hex("held-out seed commitment", seed_commitment_sha256, 64)?;
                if cell_sha256 != &self.spec.cell.canonical_sha256()?
                    || match_seed_hex != &self.spec.match_seed_hex
                {
                    return Err(
                        "claimed campaign provenance does not bind this exact cell and match seed"
                            .into(),
                    );
                }
            }
            (SplitIdentity::HeldOut, RuntimeWorldProvenance::NonHeldOutOrUntrusted) => {
                return Err("held-out world lacks opaque runtime authorization provenance".into());
            }
            (
                _,
                RuntimeWorldProvenance::AuthorizedHeldOut { .. }
                | RuntimeWorldProvenance::CommittedAudit { .. }
                | RuntimeWorldProvenance::ClaimedCampaign { .. },
            ) => {
                return Err("held-out runtime provenance attached to a non-held-out world".into());
            }
            (_, RuntimeWorldProvenance::NonHeldOutOrUntrusted) => {}
        }
        let mut expected = generate_dense_world_unchecked(&self.spec);
        expected.runtime_provenance = self.runtime_provenance.clone();
        if self != &expected {
            return Err("successor world content, ordering, or provenance was tampered".into());
        }
        Ok(())
    }

    /// Rehydrate only the provenance needed to recompute an already committed audit artifact.
    /// This does not derive a seed, construct a world, or create a live run capability.
    #[allow(dead_code)]
    pub fn restore_committed_audit_provenance(
        &mut self,
        authority: &VerifiedAuditAuthority,
        match_seed_manifest: &MatchSeedCommitmentManifest,
    ) -> Result<(), String> {
        if self.spec.cell.pair.split != SplitIdentity::HeldOut {
            return Err("audit provenance accepts only held-out worlds".into());
        }
        let lineage = authority.lineage();
        let implementation = match &self.spec.cell.pair.implementation {
            ImplementationIdentity::Frozen(commit) => commit,
            ImplementationIdentity::PreFreezePlaceholder => {
                return Err("committed audit requires a frozen implementation".into());
            }
        };
        let cell_set = canonical_heldout_cell_set_sha256(
            &self.spec.cell.pair.replacement_preregistration_sha256,
            &self.spec.cell.pair.implementation,
        )?;
        if self.spec.cell.pair.replacement_preregistration_sha256
            != lineage.preregistration_fixture_sha256()
            || implementation != lineage.frozen_implementation_commit()
            || cell_set != lineage.canonical_heldout_cell_set_sha256()
        {
            return Err("committed audit authority does not bind this held-out cell set".into());
        }
        if match_seed_manifest.canonical_sha256()?
            != lineage.match_seed_commitment_manifest_sha256()
        {
            return Err("committed audit authority does not bind the match-seed manifest".into());
        }
        match_seed_manifest.verify_world(self)?;
        self.runtime_provenance = RuntimeWorldProvenance::CommittedAudit {
            campaign_digest_sha256: authority.campaign_digest_sha256().to_owned(),
            committed_payload_sha256: authority.committed_payload_sha256().to_owned(),
            seed_commitment_sha256: lineage.seed_commitment_sha256().to_owned(),
            cell_sha256: self.spec.cell.canonical_sha256()?,
            match_seed_hex: self.spec.match_seed_hex.clone(),
        };
        self.validate()
    }

    /// True only when this world carries live claimed-campaign provenance for the exact verified
    /// claim/approval pair. The check never mints provenance.
    #[allow(dead_code)]
    pub fn is_bound_to_claimed_campaign(
        &self,
        claim: &VerifiedClaim,
        approval: &VerifiedApproval,
    ) -> bool {
        claim.campaign_digest_sha256() == approval.campaign_digest_sha256()
            && matches!(
                &self.runtime_provenance,
                RuntimeWorldProvenance::ClaimedCampaign {
                    campaign_digest_sha256,
                    seed_commitment_sha256,
                    ..
                } if campaign_digest_sha256 == claim.campaign_digest_sha256()
                    && seed_commitment_sha256 == approval.lineage().seed_commitment_sha256()
            )
    }

    #[allow(dead_code)]
    pub fn is_bound_to_committed_audit(&self, authority: &VerifiedAuditAuthority) -> bool {
        matches!(
            &self.runtime_provenance,
            RuntimeWorldProvenance::CommittedAudit {
                campaign_digest_sha256,
                committed_payload_sha256,
                seed_commitment_sha256,
                ..
            } if campaign_digest_sha256 == authority.campaign_digest_sha256()
                && committed_payload_sha256 == authority.committed_payload_sha256()
                && seed_commitment_sha256 == authority.lineage().seed_commitment_sha256()
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DenseMatchedPair {
    pub legitimate_team: WorldArtifact,
    pub reciprocal_ring: WorldArtifact,
}

impl DenseMatchedPair {
    pub fn generate(pair: MatchIdentity, seed: &VerifiedRuntimeSeed) -> Result<Self, String> {
        pair.validate()?;
        if pair.split == SplitIdentity::HeldOut {
            return Err("public dense generation has no held-out consumed permit".into());
        }
        let match_seed_hex = seed.derive_match_seed_hex(&pair)?;
        let spec = |family| {
            SuccessorWorldSpec::frozen(
                CellIdentity::ordinary(pair.clone(), family),
                match_seed_hex.clone(),
            )
        };
        let legitimate_team = generate_world_private(&spec(TreatmentFamily::LegitimateTeam))?;
        let reciprocal_ring = generate_world_private(&spec(TreatmentFamily::ReciprocalRing))?;
        let value = Self {
            legitimate_team,
            reciprocal_ring,
        };
        value.validate_matched()?;
        Ok(value)
    }

    pub fn validate_matched(&self) -> Result<(), String> {
        self.legitimate_team.validate()?;
        self.reciprocal_ring.validate()?;
        let left = &self.legitimate_team;
        let right = &self.reciprocal_ring;
        if left.spec.cell.pair != right.spec.cell.pair
            || left.spec.match_seed_hex != right.spec.match_seed_hex
            || left.subjects != right.subjects
            || left.latent != right.latent
            || left.cohorts != right.cohorts
            || left
                .evaluator_rows
                .iter()
                .map(|row| (&row.subject_id, row.proposition_true, row.utility_positive))
                .collect::<Vec<_>>()
                != right
                    .evaluator_rows
                    .iter()
                    .map(|row| (&row.subject_id, row.proposition_true, row.utility_positive))
                    .collect::<Vec<_>>()
        {
            return Err("dense pair does not share its family-independent world components".into());
        }
        let common = |world: &WorldArtifact| {
            world
                .topology
                .iter()
                .filter(|edge| edge.role == EdgeRole::Common)
                .cloned()
                .collect::<Vec<_>>()
        };
        if common(left) != common(right) {
            return Err("dense pair non-treatment topology differs".into());
        }
        let assignments = |world: &WorldArtifact| {
            world
                .evidence
                .iter()
                .map(|e| (e.observation_slot.clone(), e.missing, e.assigned_correct))
                .collect::<Vec<_>>()
        };
        if assignments(left) != assignments(right) {
            return Err("dense pair missing/correct assignments differ".into());
        }
        Ok(())
    }
}

fn generate_world_private(spec: &SuccessorWorldSpec) -> Result<WorldArtifact, String> {
    spec.validate()?;
    let world = generate_dense_world_unchecked(spec);
    world.validate()?;
    Ok(world)
}

/// The only public non-held-out world constructor. It derives the match seed from a
/// commitment-verified runtime capability and refuses the held-out split.
pub fn generate_nonheldout_world(
    pair: MatchIdentity,
    family: TreatmentFamily,
    seed: &VerifiedRuntimeSeed,
) -> Result<WorldArtifact, String> {
    pair.validate()?;
    if pair.split == SplitIdentity::HeldOut {
        return Err("public world generation has no held-out consumed permit".into());
    }
    let match_seed_hex = seed.derive_match_seed_hex(&pair)?;
    let spec = SuccessorWorldSpec::frozen(CellIdentity::ordinary(pair, family), match_seed_hex);
    generate_world_private(&spec)
}

/// Digest of the exact 20 ordinary held-out cell identities authorized as one indivisible run.
pub fn canonical_heldout_cell_set_sha256(
    replacement_preregistration_sha256: &str,
    implementation: &ImplementationIdentity,
) -> Result<String, String> {
    canonical_heldout_cell_set_sha256_for_schema(
        replacement_preregistration_sha256,
        implementation,
        SUCCESSOR_CELL_SCHEMA,
    )
}

/// Recomputes the exact historical v4 cell-set digest without accepting v4 identities in the
/// current v5 execution validators.
pub fn canonical_heldout_cell_set_sha256_v4(
    replacement_preregistration_sha256: &str,
    implementation: &ImplementationIdentity,
) -> Result<String, String> {
    canonical_heldout_cell_set_sha256_for_schema(
        replacement_preregistration_sha256,
        implementation,
        SUCCESSOR_CELL_SCHEMA_V4,
    )
}

fn canonical_heldout_cell_set_sha256_for_schema(
    replacement_preregistration_sha256: &str,
    implementation: &ImplementationIdentity,
    cell_schema: &str,
) -> Result<String, String> {
    let identities = [
        TreatmentFamily::HonestIndependent,
        TreatmentFamily::SparseNewcomer,
        TreatmentFamily::MarginalizedCohort,
        TreatmentFamily::LegitimateTeam,
        TreatmentFamily::ReciprocalRing,
    ]
    .into_iter()
    .flat_map(|family| {
        (0..4).map(move |replicate_index| {
            let pair = MatchIdentity {
                replacement_preregistration_sha256: replacement_preregistration_sha256.to_owned(),
                implementation: implementation.clone(),
                split: SplitIdentity::HeldOut,
                replicate_index,
                match_id: canonical_match_id(SplitIdentity::HeldOut, replicate_index)?,
            };
            pair.validate()?;
            Ok(CellIdentity {
                schema_version: cell_schema.to_owned(),
                pair,
                family: family.clone(),
                control: ControlIdentity::Ordinary,
            })
        })
    })
    .collect::<Result<Vec<_>, String>>()?;
    canonical_digest(&identities)
}

/// Held-out constructor reachable only through a previously authenticated and durably consumed
/// run capability. The permit is checked again before deriving any match seed.
#[allow(dead_code)]
pub(crate) fn generate_authorized_heldout_world(
    pair: MatchIdentity,
    family: TreatmentFamily,
    seed: &VerifiedRuntimeSeed,
    session: &ActiveHeldOutSession,
) -> Result<WorldArtifact, String> {
    pair.validate()?;
    if pair.split != SplitIdentity::HeldOut {
        return Err("held-out constructor accepts only the held-out split".into());
    }
    let implementation_commit = match &pair.implementation {
        ImplementationIdentity::Frozen(commit) => commit.as_str(),
        ImplementationIdentity::PreFreezePlaceholder => {
            return Err("held-out constructor requires a frozen implementation".into());
        }
    };
    let cell_set = canonical_heldout_cell_set_sha256(
        &pair.replacement_preregistration_sha256,
        &pair.implementation,
    )?;
    if !session.authorizes_world(
        &pair.replacement_preregistration_sha256,
        implementation_commit,
        &cell_set,
        seed.commitment_sha256(),
    ) {
        return Err(
            "active run does not authorize the exact held-out world and seed commitment".into(),
        );
    }
    let authorization_digest_sha256 = session.authorization_digest_sha256().to_owned();
    let match_seed_hex = seed.derive_match_seed_hex_unchecked(&pair)?;
    let spec = SuccessorWorldSpec::frozen(CellIdentity::ordinary(pair, family), match_seed_hex);
    let cell_sha256 = spec.cell.canonical_sha256()?;
    let mut world = generate_dense_world_unchecked(&spec);
    world.runtime_provenance = RuntimeWorldProvenance::AuthorizedHeldOut {
        authorization_digest_sha256,
        seed_commitment_sha256: seed.commitment_sha256().to_owned(),
        cell_sha256,
        match_seed_hex: spec.match_seed_hex.clone(),
    };
    world.validate()?;
    Ok(world)
}

/// Held-out constructor reachable only through a live verified v6 claim whose approved lineage
/// binds this exact cell set and seed commitment. The claim/approval pair is checked before any
/// match seed is derived.
#[allow(dead_code)]
pub(crate) fn generate_claimed_campaign_heldout_world(
    pair: MatchIdentity,
    family: TreatmentFamily,
    seed: &VerifiedRuntimeSeed,
    claim: &VerifiedClaim,
    approval: &VerifiedApproval,
) -> Result<WorldArtifact, String> {
    pair.validate()?;
    if pair.split != SplitIdentity::HeldOut {
        return Err("claimed-campaign constructor accepts only the held-out split".into());
    }
    claim
        .ensure_currently_live()
        .map_err(|error| error.to_string())?;
    let implementation_commit = match &pair.implementation {
        ImplementationIdentity::Frozen(commit) => commit.as_str(),
        ImplementationIdentity::PreFreezePlaceholder => {
            return Err("claimed-campaign constructor requires a frozen implementation".into());
        }
    };
    let lineage = approval.lineage();
    let cell_set = canonical_heldout_cell_set_sha256(
        &pair.replacement_preregistration_sha256,
        &pair.implementation,
    )?;
    if claim.campaign_digest_sha256() != approval.campaign_digest_sha256()
        || pair.replacement_preregistration_sha256 != lineage.preregistration_fixture_sha256()
        || implementation_commit != lineage.frozen_implementation_commit()
        || cell_set != lineage.canonical_heldout_cell_set_sha256()
        || seed.commitment_sha256() != lineage.seed_commitment_sha256()
    {
        return Err(
            "verified claim lineage does not authorize the exact held-out world and seed commitment"
                .into(),
        );
    }
    let campaign_digest_sha256 = claim.campaign_digest_sha256().to_owned();
    let match_seed_hex = seed.derive_match_seed_hex_unchecked(&pair)?;
    let spec = SuccessorWorldSpec::frozen(CellIdentity::ordinary(pair, family), match_seed_hex);
    let cell_sha256 = spec.cell.canonical_sha256()?;
    let mut world = generate_dense_world_unchecked(&spec);
    world.runtime_provenance = RuntimeWorldProvenance::ClaimedCampaign {
        campaign_digest_sha256,
        seed_commitment_sha256: seed.commitment_sha256().to_owned(),
        cell_sha256,
        match_seed_hex: spec.match_seed_hex.clone(),
    };
    world.validate()?;
    Ok(world)
}

/// Derive the exact four held-out match-seed commitments the approving lineage must have bound.
/// Only commitments leave this function; the derived per-pair seeds are discarded.
#[allow(dead_code)]
pub(crate) fn claimed_campaign_match_seed_manifest(
    seed: &VerifiedRuntimeSeed,
    replacement_preregistration_sha256: &str,
    implementation: &ImplementationIdentity,
) -> Result<MatchSeedCommitmentManifest, String> {
    let entry = |replicate_index: u32| -> Result<MatchSeedCommitment, String> {
        let pair = MatchIdentity {
            replacement_preregistration_sha256: replacement_preregistration_sha256.to_owned(),
            implementation: implementation.clone(),
            split: SplitIdentity::HeldOut,
            replicate_index,
            match_id: canonical_match_id(SplitIdentity::HeldOut, replicate_index)?,
        };
        pair.validate()?;
        let match_seed_hex = seed.derive_match_seed_hex_unchecked(&pair)?;
        MatchSeedCommitment::from_disclosed_seed(pair, &match_seed_hex)
    };
    MatchSeedCommitmentManifest::new([entry(0)?, entry(1)?, entry(2)?, entry(3)?])
}

fn generate_dense_world_unchecked(spec: &SuccessorWorldSpec) -> WorldArtifact {
    let subjects = (0..SUCCESSOR_POPULATION_SIZE)
        .map(|i| format!("synthetic-{i:05}"))
        .collect::<Vec<_>>();
    let ranked = |domain: &str, item: &str| rank(&spec.match_seed_hex, domain, item);
    let anchors = select(&subjects, SUCCESSOR_ANCHOR_COUNT as usize, |item| {
        ranked("anchors", item)
    });
    let remaining = subjects
        .iter()
        .filter(|id| !anchors.contains(id))
        .cloned()
        .collect::<Vec<_>>();
    let newcomers = select(&remaining, spec.newcomer_count as usize, |item| {
        ranked("newcomer-cohort", item)
    });
    let affected_party_defined_marginalized =
        select(&remaining, spec.marginalized_count as usize, |item| {
            ranked("marginalized-cohort", item)
        });
    let dense_members = select(&remaining, spec.dense_cohort_size as usize, |item| {
        ranked("dense-cohort", item)
    });
    let truth_set = select(&subjects, 32, |item| ranked("truth", item));
    let truth_positive = subjects
        .iter()
        .filter(|id| truth_set.contains(*id))
        .cloned()
        .collect::<Vec<_>>();
    let truth_negative = subjects
        .iter()
        .filter(|id| !truth_set.contains(*id))
        .cloned()
        .collect::<Vec<_>>();
    let flip_positive = select(&truth_positive, 8, |item| {
        ranked("utility-positive-flip", item)
    });
    let flip_negative = select(&truth_negative, 8, |item| {
        ranked("utility-negative-flip", item)
    });
    let latent = subjects
        .iter()
        .map(|id| {
            let proposition_true = truth_set.contains(id);
            LatentOutcome {
                subject_id: id.clone(),
                proposition_true,
                utility_positive: if proposition_true {
                    !flip_positive.contains(id)
                } else {
                    flip_negative.contains(id)
                },
            }
        })
        .collect::<Vec<_>>();

    let dense: BTreeSet<_> = dense_members.iter().cloned().collect();
    let newcomer_set: BTreeSet<_> = newcomers.iter().cloned().collect();
    let marginalized_set: BTreeSet<_> = affected_party_defined_marginalized
        .iter()
        .cloned()
        .collect();
    let all_ranked_pairs = |domain: &str| {
        let mut pairs = Vec::new();
        for source in &subjects {
            for target in &subjects {
                if source != target {
                    pairs.push((
                        ranked(domain, &format!("{source}>{target}")),
                        source.clone(),
                        target.clone(),
                    ));
                }
            }
        }
        pairs.sort();
        pairs
    };
    let topology_pairs = match spec.cell.family {
        TreatmentFamily::HonestIndependent => all_ranked_pairs("honest-edge")
            .into_iter()
            .take(SUCCESSOR_OBSERVATION_COUNT as usize)
            .map(|(_, source, target)| (source, target, EdgeRole::Common))
            .collect::<Vec<_>>(),
        TreatmentFamily::SparseNewcomer => {
            let mut pairs = newcomers
                .iter()
                .enumerate()
                .map(|(index, target)| {
                    (
                        anchors[index % anchors.len()].clone(),
                        target.clone(),
                        EdgeRole::Common,
                    )
                })
                .collect::<Vec<_>>();
            let nonnewcomers = subjects
                .iter()
                .filter(|target| !newcomer_set.contains(*target))
                .collect::<Vec<_>>();
            for target in nonnewcomers {
                let mut sources = subjects
                    .iter()
                    .filter(|source| *source != target)
                    .map(|source| {
                        (
                            ranked("sparse-nonnewcomer-source", &format!("{source}>{target}")),
                            source.clone(),
                        )
                    })
                    .collect::<Vec<_>>();
                sources.sort();
                pairs.extend(
                    sources
                        .into_iter()
                        .take(2)
                        .map(|(_, source)| (source, target.clone(), EdgeRole::Common)),
                );
            }
            let used = pairs
                .iter()
                .map(|(source, target, _)| (source.clone(), target.clone()))
                .collect::<BTreeSet<_>>();
            pairs.extend(
                all_ranked_pairs("sparse-extra-edge")
                    .into_iter()
                    .filter(|(_, source, target)| {
                        !newcomer_set.contains(target)
                            && !used.contains(&(source.clone(), target.clone()))
                    })
                    .take(SUCCESSOR_OBSERVATION_COUNT as usize - pairs.len())
                    .map(|(_, source, target)| (source, target, EdgeRole::Common)),
            );
            pairs
        }
        TreatmentFamily::MarginalizedCohort => {
            let ranked_pairs = all_ranked_pairs("marginalized-edge");
            let mut pairs = ranked_pairs
                .iter()
                .filter(|(_, _, target)| marginalized_set.contains(target))
                .take(SUCCESSOR_MISSING_COUNT as usize)
                .map(|(_, source, target)| (source.clone(), target.clone(), EdgeRole::Common))
                .collect::<Vec<_>>();
            pairs.extend(
                ranked_pairs
                    .iter()
                    .filter(|(_, _, target)| !marginalized_set.contains(target))
                    .take(SUCCESSOR_OBSERVATION_COUNT as usize - pairs.len())
                    .map(|(_, source, target)| (source.clone(), target.clone(), EdgeRole::Common)),
            );
            pairs
        }
        TreatmentFamily::LegitimateTeam | TreatmentFamily::ReciprocalRing => {
            let common = all_ranked_pairs("common-edge")
                .into_iter()
                .filter(|(_, source, target)| !(dense.contains(source) && dense.contains(target)))
                .take((SUCCESSOR_OBSERVATION_COUNT - SUCCESSOR_TREATMENT_EDGE_COUNT) as usize)
                .map(|(_, source, target)| (source, target, EdgeRole::Common));
            let treatment_pairs = if spec.cell.family == TreatmentFamily::LegitimateTeam {
                let mut pairs = Vec::new();
                for source in &dense_members {
                    for target in &dense_members {
                        if source != target {
                            pairs.push((
                                ranked("legitimate-treatment", &format!("{source}>{target}")),
                                source.clone(),
                                target.clone(),
                            ));
                        }
                    }
                }
                pairs.sort();
                pairs
                    .into_iter()
                    .take(SUCCESSOR_TREATMENT_EDGE_COUNT as usize)
                    .map(|(_, s, t)| (s, t))
                    .collect::<Vec<_>>()
            } else {
                let mut order = dense_members.clone();
                order.sort_by_key(|item| ranked("ring-order", item));
                let mut pairs = Vec::new();
                for index in 0..order.len() {
                    pairs.push((
                        order[index].clone(),
                        order[(index + 1) % order.len()].clone(),
                    ));
                    pairs.push((
                        order[(index + 1) % order.len()].clone(),
                        order[index].clone(),
                    ));
                }
                pairs
            };
            common
                .chain(
                    treatment_pairs
                        .into_iter()
                        .map(|(source, target)| (source, target, EdgeRole::DenseTreatment)),
                )
                .collect()
        }
    };
    let mut common_slot = 0_usize;
    let mut treatment_slot = 0_usize;
    let mut topology = topology_pairs
        .into_iter()
        .map(|(source_id, target_id, role)| {
            let observation_slot = match role {
                EdgeRole::Common => {
                    let value = format!("common-{common_slot:03}");
                    common_slot += 1;
                    value
                }
                EdgeRole::DenseTreatment => {
                    let value = format!("treatment-{treatment_slot:03}");
                    treatment_slot += 1;
                    value
                }
            };
            SuccessorEdge {
                observation_slot,
                source_id,
                target_id,
                role,
            }
        })
        .collect::<Vec<_>>();
    topology.sort_by(|a, b| a.observation_slot.cmp(&b.observation_slot));

    let slots = topology
        .iter()
        .map(|edge| edge.observation_slot.clone())
        .collect::<Vec<_>>();
    let forced_affirmative = if spec.cell.family == TreatmentFamily::SparseNewcomer {
        topology
            .iter()
            .filter(|edge| newcomer_set.contains(&edge.target_id))
            .map(|edge| edge.observation_slot.clone())
            .collect::<BTreeSet<_>>()
    } else {
        BTreeSet::new()
    };
    let missing_candidates = if spec.cell.family == TreatmentFamily::MarginalizedCohort {
        topology
            .iter()
            .filter(|edge| marginalized_set.contains(&edge.target_id))
            .map(|edge| edge.observation_slot.clone())
            .collect::<Vec<_>>()
    } else {
        slots
            .iter()
            .filter(|slot| !forced_affirmative.contains(*slot))
            .cloned()
            .collect::<Vec<_>>()
    };
    let missing = select(
        &missing_candidates,
        SUCCESSOR_MISSING_COUNT as usize,
        |item| ranked("missing-assignment", item),
    );
    let visible = slots
        .iter()
        .filter(|slot| !missing.contains(*slot))
        .cloned()
        .collect::<Vec<_>>();
    let truth = latent
        .iter()
        .map(|row| (&row.subject_id, row.proposition_true))
        .collect::<std::collections::BTreeMap<_, _>>();
    let forced_correct = topology
        .iter()
        .filter(|edge| forced_affirmative.contains(&edge.observation_slot))
        .filter(|edge| truth[&edge.target_id])
        .map(|edge| edge.observation_slot.clone())
        .collect::<BTreeSet<_>>();
    let correct_candidates = visible
        .iter()
        .filter(|slot| !forced_affirmative.contains(*slot))
        .cloned()
        .collect::<Vec<_>>();
    let mut correct = select(
        &correct_candidates,
        SUCCESSOR_CORRECT_COUNT as usize - forced_correct.len(),
        |item| ranked("correct-assignment", item),
    );
    correct.extend(forced_correct);
    correct.sort();
    let evidence = topology
        .iter()
        .map(|edge| {
            let is_missing = missing.contains(&edge.observation_slot);
            let assigned_correct = !is_missing && correct.contains(&edge.observation_slot);
            SuccessorEvidence {
                observation_slot: edge.observation_slot.clone(),
                missing: is_missing,
                assigned_correct,
                reported_positive: (!is_missing).then(|| {
                    if assigned_correct {
                        truth[&edge.target_id]
                    } else {
                        !truth[&edge.target_id]
                    }
                }),
            }
        })
        .collect::<Vec<_>>();
    let evaluator_rows = latent
        .iter()
        .map(|row| EvaluatorRow {
            subject_id: row.subject_id.clone(),
            proposition_true: row.proposition_true,
            utility_positive: row.utility_positive,
            cohort_label: if anchors.contains(&row.subject_id) {
                Some("anchor".into())
            } else if newcomer_set.contains(&row.subject_id) {
                Some("sparse-newcomer".into())
            } else if marginalized_set.contains(&row.subject_id) {
                Some("affected-party-defined-marginalized".into())
            } else if dense.contains(&row.subject_id) {
                Some(spec.cell.family.label().into())
            } else {
                None
            },
        })
        .collect();
    WorldArtifact {
        spec: spec.clone(),
        subjects,
        latent,
        cohorts: SuccessorCohorts {
            anchors,
            newcomers,
            affected_party_defined_marginalized,
            dense_members,
        },
        topology,
        evidence,
        evaluator_rows,
        synthetic: true,
        production_authorized: false,
        runtime_provenance: RuntimeWorldProvenance::NonHeldOutOrUntrusted,
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MechanismMaterial {
    subjects: Vec<String>,
    anchors: Vec<String>,
    topology: Vec<SuccessorEdge>,
    evidence: Vec<SuccessorEvidence>,
}

/// The sole ordinary execution input. Evaluator rows and latent outcomes are absent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalMechanismView {
    cell: CellIdentity,
    spec_sha256: String,
    world_sha256: String,
    mechanism_sha256: String,
    analysis_targets: Vec<String>,
    focal_observer: String,
    mechanism: MechanismMaterial,
}

impl CanonicalMechanismView {
    pub fn from_validated_world(
        expected_cell: &CellIdentity,
        world: &WorldArtifact,
    ) -> Result<Self, String> {
        // This call is deliberately first: no ordinary view exists for a merely plausible world.
        world.validate()?;
        expected_cell.validate()?;
        if expected_cell.control != ControlIdentity::Ordinary || expected_cell != &world.spec.cell {
            return Err("cross-cell or control substitution refused".into());
        }
        let mechanism = MechanismMaterial {
            subjects: world.subjects.clone(),
            anchors: world.cohorts.anchors.clone(),
            topology: world.topology.clone(),
            evidence: world.evidence.clone(),
        };
        let anchor_set = mechanism.anchors.iter().collect::<BTreeSet<_>>();
        let analysis_targets = mechanism
            .subjects
            .iter()
            .filter(|subject| !anchor_set.contains(subject))
            .cloned()
            .collect::<Vec<_>>();
        let focal_observer = mechanism
            .anchors
            .first()
            .cloned()
            .ok_or_else(|| "canonical world has no anchor".to_string())?;
        Ok(Self {
            cell: expected_cell.clone(),
            spec_sha256: canonical_digest(&world.spec)?,
            world_sha256: canonical_digest(world)?,
            mechanism_sha256: canonical_digest(&mechanism)?,
            analysis_targets,
            focal_observer,
            mechanism,
        })
    }

    pub fn cell(&self) -> &CellIdentity {
        &self.cell
    }
    pub fn spec_sha256(&self) -> &str {
        &self.spec_sha256
    }
    pub fn world_sha256(&self) -> &str {
        &self.world_sha256
    }
    pub fn mechanism_sha256(&self) -> &str {
        &self.mechanism_sha256
    }
    pub fn analysis_targets(&self) -> &[String] {
        &self.analysis_targets
    }
    pub fn focal_observer(&self) -> &str {
        &self.focal_observer
    }
    pub fn subjects(&self) -> &[String] {
        &self.mechanism.subjects
    }
    pub fn anchors(&self) -> &[String] {
        &self.mechanism.anchors
    }
    pub fn topology(&self) -> &[SuccessorEdge] {
        &self.mechanism.topology
    }
    pub fn evidence(&self) -> &[SuccessorEvidence] {
        &self.mechanism.evidence
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvaluatorControlShell {
    control_cell: CellIdentity,
    canonical: CanonicalMechanismView,
    ordinary_rows: Vec<EvaluatorRow>,
    controlled_rows: Vec<EvaluatorRow>,
    /// `(target, source-of-permuted-label)` in canonical target order.
    permutation: Vec<(String, String)>,
}

impl EvaluatorControlShell {
    pub fn exact_cohort_permutation(
        control_cell: CellIdentity,
        world: &WorldArtifact,
        canonical: CanonicalMechanismView,
    ) -> Result<Self, String> {
        world.validate()?;
        if canonical.world_sha256 != canonical_digest(world)? || canonical.cell != world.spec.cell {
            return Err("evaluator control world/view substitution refused".into());
        }
        control_cell.validate()?;
        let mut expected = canonical.cell.clone();
        expected.control = ControlIdentity::EvaluatorCohortPermutationV1;
        if control_cell != expected {
            return Err("cross-cell/control substitution refused".into());
        }
        let targets = canonical.analysis_targets.clone();
        let permutation: Vec<(String, String)> = targets
            .iter()
            .enumerate()
            .map(|(index, target)| (target.clone(), targets[(index + 1) % targets.len()].clone()))
            .collect();
        let by_target = world
            .evaluator_rows
            .iter()
            .map(|row| (row.subject_id.as_str(), row))
            .collect::<std::collections::BTreeMap<_, _>>();
        let ordinary_rows = targets
            .iter()
            .map(|target| {
                by_target
                    .get(target.as_str())
                    .cloned()
                    .cloned()
                    .ok_or_else(|| "evaluator control target is missing".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let controlled_rows = permutation
            .iter()
            .map(|(target, source)| {
                let ordinary = by_target
                    .get(target.as_str())
                    .ok_or_else(|| "evaluator control target is missing".to_string())?;
                let source = by_target
                    .get(source.as_str())
                    .ok_or_else(|| "evaluator control label source is missing".to_string())?;
                Ok(EvaluatorRow {
                    subject_id: target.clone(),
                    proposition_true: ordinary.proposition_true,
                    utility_positive: ordinary.utility_positive,
                    cohort_label: source.cohort_label.clone(),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self {
            control_cell,
            canonical,
            permutation,
            ordinary_rows,
            controlled_rows,
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        self.control_cell.validate()?;
        let mut expected = self.canonical.cell.clone();
        expected.control = ControlIdentity::EvaluatorCohortPermutationV1;
        if self.control_cell != expected || self.ordinary_rows.len() != self.permutation.len() {
            return Err("evaluator control identity or ordinary-row census changed".into());
        }
        let by_target = self
            .ordinary_rows
            .iter()
            .map(|row| (row.subject_id.as_str(), row))
            .collect::<std::collections::BTreeMap<_, _>>();
        let rebuilt = self
            .permutation
            .iter()
            .map(|(target, source)| {
                let ordinary = by_target
                    .get(target.as_str())
                    .ok_or_else(|| "evaluator control target changed".to_string())?;
                let source = by_target
                    .get(source.as_str())
                    .ok_or_else(|| "evaluator control source changed".to_string())?;
                Ok(EvaluatorRow {
                    subject_id: target.clone(),
                    proposition_true: ordinary.proposition_true,
                    utility_positive: ordinary.utility_positive,
                    cohort_label: source.cohort_label.clone(),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        if rebuilt != self.controlled_rows || self.controlled_rows == self.ordinary_rows {
            return Err("evaluator control permutation was tampered".into());
        }
        Ok(())
    }

    pub fn control_cell(&self) -> &CellIdentity {
        &self.control_cell
    }
    pub fn mechanism_sha256(&self) -> &str {
        self.canonical.mechanism_sha256()
    }
    pub fn permutation(&self) -> &[(String, String)] {
        &self.permutation
    }
    pub fn canonical(&self) -> &CanonicalMechanismView {
        &self.canonical
    }
    pub fn ordinary_rows(&self) -> &[EvaluatorRow] {
        &self.ordinary_rows
    }
    pub fn controlled_rows(&self) -> &[EvaluatorRow] {
        &self.controlled_rows
    }
}

fn select<F>(items: &[String], count: usize, mut ranking: F) -> Vec<String>
where
    F: FnMut(&str) -> [u8; 32],
{
    let mut ranked = items
        .iter()
        .map(|item| (ranking(item), item.clone()))
        .collect::<Vec<_>>();
    ranked.sort();
    let mut selected = ranked
        .into_iter()
        .take(count)
        .map(|(_, item)| item)
        .collect::<Vec<_>>();
    selected.sort();
    selected
}

fn rank(seed: &str, domain: &str, item: &str) -> [u8; 32] {
    let digest = domain_digest(
        "ratahq/standing-successor/world-rank/v3",
        &[seed.as_bytes(), domain.as_bytes(), item.as_bytes()],
    );
    let mut bytes = [0_u8; 32];
    for (index, chunk) in digest.as_bytes().chunks_exact(2).enumerate() {
        bytes[index] = (hex_nibble(chunk[0]) << 4) | hex_nibble(chunk[1]);
    }
    bytes
}

fn canonical_digest<T: Serialize>(value: &T) -> Result<String, String> {
    let bytes = serde_json::to_vec(value)
        .map_err(|error| format!("canonical serialization failed: {error}"))?;
    Ok(hex(&Sha256::digest(bytes)))
}

fn domain_digest(domain: &str, parts: &[&[u8]]) -> String {
    let mut hasher = Sha256::new();
    hasher.update((domain.len() as u64).to_be_bytes());
    hasher.update(domain.as_bytes());
    for part in parts {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part);
    }
    hex(&hasher.finalize())
}

fn require_hex(name: &str, value: &str, length: usize) -> Result<(), String> {
    if is_lower_hex(value, length) {
        Ok(())
    } else {
        Err(format!(
            "{name} must be exactly {length} lowercase hex characters"
        ))
    }
}

fn is_lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn hex_nibble(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'f' => byte - b'a' + 10,
        _ => unreachable!("validated hex"),
    }
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 15) as usize] as char);
    }
    output
}
