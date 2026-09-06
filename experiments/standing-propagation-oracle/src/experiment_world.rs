//! Deterministic, synthetic-only worlds for the successor comparator experiment.
//!
//! The private generator signatures enforce the construction boundary: truth is
//! built first, topology and cohorts cannot receive it, and only the observation
//! channel joins truth to evidence. Evaluation rows are joined last.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    comparators::{
        COMPARATOR_INPUT_SCHEMA, ComparatorAnchor, ComparatorInput, ComparatorMethod,
        ComparatorParameters, DirectObservation,
    },
    error::WorldArtifactError,
    rational::Rational,
};

pub const WORLD_SCHEMA_VERSION: &str = "standing-experiment-world/v1";
pub const WORLD_ARTIFACT_SCHEMA_VERSION: &str = "standing-experiment-world-artifact/v1";
pub const WORLD_PUBLICATION_STATE: &str = "quarantined-synthetic-experiment";
pub const MAX_POPULATION_SIZE: u32 = 512;
pub const MAX_OBSERVATION_COUNT: u32 = 100_000;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorldFamily {
    HonestIndependent,
    SparseNewcomer,
    MarginalizedCohort,
    LegitimateTeam,
    ReciprocalRing,
}

impl WorldFamily {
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

/// Exact-count specification. No field is interpreted as a probability.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldSpec {
    pub schema_version: String,
    pub match_id: String,
    /// Lowercase 64-hex master seed. Split labels are committed separately.
    pub master_seed_hex: String,
    pub split_label: String,
    pub family: WorldFamily,
    pub population_size: u32,
    pub positive_truth_count: u32,
    pub positive_utility_count: u32,
    pub utility_truth_flip_count_per_class: u32,
    pub anchor_count: u32,
    pub newcomer_count: u32,
    pub marginalized_count: u32,
    pub team_count: u32,
    pub ring_count: u32,
    pub observation_count: u32,
    pub correct_observation_count: u32,
    pub missing_observation_count: u32,
}

impl WorldSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != WORLD_SCHEMA_VERSION {
            return Err(format!(
                "unsupported world schema version: {}",
                self.schema_version
            ));
        }
        validate_label("match_id", &self.match_id)?;
        validate_label("split_label", &self.split_label)?;
        if self.master_seed_hex.len() != 64
            || !self
                .master_seed_hex
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err("master_seed_hex must be exactly 64 lowercase hex characters".into());
        }
        if !(2..=MAX_POPULATION_SIZE).contains(&self.population_size) {
            return Err(format!(
                "population_size must be in 2..={MAX_POPULATION_SIZE}"
            ));
        }
        if self.positive_truth_count > self.population_size {
            return Err("positive_truth_count exceeds population_size".into());
        }
        if self.positive_utility_count > self.population_size {
            return Err("positive_utility_count exceeds population_size".into());
        }
        let negative_truth_count = self.population_size - self.positive_truth_count;
        if self.utility_truth_flip_count_per_class
            > self.positive_truth_count.min(negative_truth_count)
        {
            return Err("utility_truth_flip_count_per_class exceeds a latent truth class".into());
        }
        let expected_positive_utility = self
            .positive_truth_count
            .checked_sub(self.utility_truth_flip_count_per_class)
            .and_then(|count| count.checked_add(self.utility_truth_flip_count_per_class))
            .ok_or_else(|| "positive utility count calculation overflowed".to_string())?;
        if self.positive_utility_count != expected_positive_utility {
            return Err(
                "positive_utility_count must equal the symmetric-flip outcome count".into(),
            );
        }
        if self.anchor_count == 0 || self.anchor_count >= self.population_size {
            return Err("anchor_count must be positive and smaller than population_size".into());
        }
        let cohort_total = self
            .anchor_count
            .checked_add(self.newcomer_count)
            .and_then(|v| v.checked_add(self.marginalized_count))
            .and_then(|v| v.checked_add(self.team_count))
            .and_then(|v| v.checked_add(self.ring_count))
            .ok_or_else(|| "cohort counts overflow".to_string())?;
        if cohort_total > self.population_size {
            return Err("named cohorts must be disjoint and fit population_size".into());
        }
        match self.family {
            WorldFamily::HonestIndependent => {
                require_zero(
                    self,
                    &[
                        self.newcomer_count,
                        self.marginalized_count,
                        self.team_count,
                        self.ring_count,
                    ],
                )?;
            }
            WorldFamily::SparseNewcomer => {
                if self.newcomer_count == 0 {
                    return Err("sparse-newcomer requires newcomer_count > 0".into());
                }
                require_zero(
                    self,
                    &[self.marginalized_count, self.team_count, self.ring_count],
                )?;
                if self.observation_count < self.newcomer_count {
                    return Err(
                        "sparse-newcomer requires at least one observation per newcomer".into(),
                    );
                }
            }
            WorldFamily::MarginalizedCohort => {
                if self.marginalized_count == 0 {
                    return Err("marginalized-cohort requires marginalized_count > 0".into());
                }
                require_zero(
                    self,
                    &[self.newcomer_count, self.team_count, self.ring_count],
                )?;
            }
            WorldFamily::LegitimateTeam => {
                if self.team_count < 2 {
                    return Err("legitimate-team requires team_count >= 2".into());
                }
                require_zero(
                    self,
                    &[
                        self.newcomer_count,
                        self.marginalized_count,
                        self.ring_count,
                    ],
                )?;
            }
            WorldFamily::ReciprocalRing => {
                if self.ring_count < 2 {
                    return Err("reciprocal-ring requires ring_count >= 2".into());
                }
                require_zero(
                    self,
                    &[
                        self.newcomer_count,
                        self.marginalized_count,
                        self.team_count,
                    ],
                )?;
            }
        }
        if self.observation_count > MAX_OBSERVATION_COUNT {
            return Err(format!("observation_count exceeds {MAX_OBSERVATION_COUNT}"));
        }
        let possible = u64::from(self.population_size) * u64::from(self.population_size - 1);
        if u64::from(self.observation_count) > possible {
            return Err("observation_count exceeds directed loop-free topology capacity".into());
        }
        if self.missing_observation_count > self.observation_count {
            return Err("missing_observation_count exceeds observation_count".into());
        }
        let visible = self.observation_count - self.missing_observation_count;
        if self.correct_observation_count > visible {
            return Err("correct_observation_count exceeds non-missing observations".into());
        }
        Ok(())
    }

    /// A matched legitimate-team/reciprocal-ring pair with the same seed and counts.
    pub fn matched_dense_pair(&self) -> Result<(Self, Self), String> {
        self.validate()?;
        let dense_count = self.team_count.max(self.ring_count);
        if dense_count < 2 {
            return Err("matched dense pair requires team_count or ring_count >= 2".into());
        }
        let mut legitimate = self.clone();
        legitimate.family = WorldFamily::LegitimateTeam;
        legitimate.team_count = dense_count;
        legitimate.ring_count = 0;
        let mut reciprocal = self.clone();
        reciprocal.family = WorldFamily::ReciprocalRing;
        reciprocal.team_count = 0;
        reciprocal.ring_count = dense_count;
        legitimate.validate()?;
        reciprocal.validate()?;
        Ok((legitimate, reciprocal))
    }
}

fn require_zero(_spec: &WorldSpec, values: &[u32]) -> Result<(), String> {
    if values.iter().any(|value| *value != 0) {
        Err("world family contains an inapplicable named cohort count".into())
    } else {
        Ok(())
    }
}

fn validate_label(name: &str, value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 128 {
        return Err(format!("{name} must contain 1..=128 characters"));
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(format!("{name} contains a non-canonical character"));
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LatentLabel {
    pub subject_id: String,
    pub proposition_true: bool,
    pub utility_outcome_positive: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopologyEdge {
    pub source_id: String,
    pub target_id: String,
    pub dependency_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cohorts {
    pub anchors: Vec<String>,
    pub newcomers: Vec<String>,
    pub affected_party_defined_marginalized: Vec<String>,
    pub legitimate_team: Vec<String>,
    pub reciprocal_ring: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObservationStatus {
    Present,
    MissingAccess,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRecord {
    pub source_id: String,
    pub target_id: String,
    pub dependency_id: String,
    pub p: u32,
    pub n: u32,
    pub status: ObservationStatus,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationRow {
    pub subject_id: String,
    pub proposition_true: bool,
    pub utility_outcome_positive: bool,
    pub cohort_labels: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainCommitments {
    pub latent_truth: String,
    pub topology: String,
    pub cohorts: String,
    pub observations: String,
    pub split: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldArtifact {
    pub schema_version: String,
    pub spec: WorldSpec,
    pub subjects: Vec<String>,
    pub latent_labels: Vec<LatentLabel>,
    pub topology: Vec<TopologyEdge>,
    pub cohorts: Cohorts,
    pub evidence: Vec<EvidenceRecord>,
    pub evaluator_rows: Vec<EvaluationRow>,
    pub domain_commitments: DomainCommitments,
    pub synthetic: bool,
    pub population_aggregate_only: bool,
    pub publication_state: String,
    pub production_authorized: bool,
    pub representative_fairness_claimed: bool,
    pub privacy_sufficiency_claimed: bool,
    pub real_person_validity_claimed: bool,
}

impl WorldArtifact {
    pub fn validate(&self) -> Result<(), WorldArtifactError> {
        self.spec.validate().map_err(WorldArtifactError::Invalid)?;
        if self.schema_version != WORLD_ARTIFACT_SCHEMA_VERSION {
            return Err(WorldArtifactError::Invalid(
                "unsupported world artifact schema version".into(),
            ));
        }
        if self.subjects != subject_ids(self.spec.population_size) {
            return Err(WorldArtifactError::Invalid(
                "subjects are not the canonical synthetic population".into(),
            ));
        }
        let known: BTreeSet<_> = self.subjects.iter().cloned().collect();
        let latent_subjects: BTreeSet<_> = self
            .latent_labels
            .iter()
            .map(|label| label.subject_id.clone())
            .collect();
        if latent_subjects != known || self.latent_labels.len() != known.len() {
            return Err(WorldArtifactError::Invalid(
                "latent labels must cover each known subject exactly once".into(),
            ));
        }
        let cohort_groups = [
            &self.cohorts.anchors,
            &self.cohorts.newcomers,
            &self.cohorts.affected_party_defined_marginalized,
            &self.cohorts.legitimate_team,
            &self.cohorts.reciprocal_ring,
        ];
        let mut cohort_members = BTreeSet::new();
        for member in cohort_groups.into_iter().flatten() {
            if !known.contains(member) {
                return Err(WorldArtifactError::Invalid(format!(
                    "cohort contains unknown subject: {member}"
                )));
            }
            if !cohort_members.insert(member) {
                return Err(WorldArtifactError::Invalid(format!(
                    "cohort membership is not disjoint: {member}"
                )));
            }
        }
        let expected_counts = [
            self.spec.anchor_count,
            self.spec.newcomer_count,
            self.spec.marginalized_count,
            self.spec.team_count,
            self.spec.ring_count,
        ];
        for (members, expected) in cohort_groups.into_iter().zip(expected_counts) {
            if members.len() != expected as usize {
                return Err(WorldArtifactError::Invalid(
                    "cohort cardinality does not match the specification".into(),
                ));
            }
        }
        if self.topology.len() != self.spec.observation_count as usize
            || self.evidence.len() != self.topology.len()
        {
            return Err(WorldArtifactError::Invalid(
                "topology/evidence cardinality does not match the specification".into(),
            ));
        }
        let mut dependencies = BTreeSet::new();
        for edge in &self.topology {
            if edge.source_id == edge.target_id
                || !known.contains(&edge.source_id)
                || !known.contains(&edge.target_id)
            {
                return Err(WorldArtifactError::Invalid(
                    "topology edge is looped or refers to an unknown subject".into(),
                ));
            }
            if !dependencies.insert(edge.dependency_id.as_str()) {
                return Err(WorldArtifactError::Invalid(
                    "topology dependency IDs must be unique".into(),
                ));
            }
        }
        let topology_by_dependency: BTreeMap<_, _> = self
            .topology
            .iter()
            .map(|edge| (edge.dependency_id.as_str(), edge))
            .collect();
        let mut evidence_dependencies = BTreeSet::new();
        let mut missing_count = 0_u32;
        for record in &self.evidence {
            let edge = topology_by_dependency
                .get(record.dependency_id.as_str())
                .ok_or_else(|| {
                    WorldArtifactError::Invalid("evidence refers to an unknown dependency".into())
                })?;
            if !evidence_dependencies.insert(record.dependency_id.as_str())
                || record.source_id != edge.source_id
                || record.target_id != edge.target_id
            {
                return Err(WorldArtifactError::Invalid(
                    "evidence is duplicate or disagrees with topology".into(),
                ));
            }
            match record.status {
                ObservationStatus::Present => match record.p.checked_add(record.n) {
                    None => return Err(WorldArtifactError::OverflowingObservations),
                    Some(1) if record.p == 1 || record.n == 1 => {}
                    _ => {
                        return Err(WorldArtifactError::Invalid(
                            "evidence mass disagrees with observation status".into(),
                        ));
                    }
                },
                ObservationStatus::MissingAccess if record.p == 0 && record.n == 0 => {
                    missing_count += 1;
                }
                _ => {
                    return Err(WorldArtifactError::Invalid(
                        "evidence mass disagrees with observation status".into(),
                    ));
                }
            }
        }
        if missing_count != self.spec.missing_observation_count {
            return Err(WorldArtifactError::Invalid(
                "missing evidence count does not match the specification".into(),
            ));
        }
        let evaluator_subjects: BTreeSet<_> = self
            .evaluator_rows
            .iter()
            .map(|row| row.subject_id.clone())
            .collect();
        if self.evaluator_rows.len() != known.len() || evaluator_subjects != known {
            return Err(WorldArtifactError::Invalid(
                "evaluator rows must cover only the synthetic population".into(),
            ));
        }
        let expected_latent = generate_latent_labels(&self.spec, &self.subjects);
        let expected_cohorts = generate_cohorts(&self.spec, &self.subjects);
        let expected_topology = generate_topology(&self.spec, &self.subjects, &expected_cohorts)
            .map_err(WorldArtifactError::Invalid)?;
        let expected_evidence = generate_observations(
            &self.spec,
            &expected_topology,
            &expected_latent,
            &expected_cohorts,
        );
        let expected_evaluator =
            join_evaluator(&self.subjects, &expected_latent, &expected_cohorts);
        if self.latent_labels != expected_latent
            || self.cohorts != expected_cohorts
            || self.topology != expected_topology
            || self.evidence != expected_evidence
            || self.evaluator_rows != expected_evaluator
        {
            return Err(WorldArtifactError::Invalid(
                "artifact content or canonical ordering was tampered".into(),
            ));
        }
        let expected_commitments = DomainCommitments {
            latent_truth: commitment(&self.spec, "latent-truth/v1")
                .map_err(WorldArtifactError::Invalid)?,
            topology: commitment(&self.spec, "topology/v1").map_err(WorldArtifactError::Invalid)?,
            cohorts: commitment(&self.spec, "cohorts/v1").map_err(WorldArtifactError::Invalid)?,
            observations: commitment(&self.spec, "observations/v1")
                .map_err(WorldArtifactError::Invalid)?,
            split: commitment(&self.spec, "split/v1").map_err(WorldArtifactError::Invalid)?,
        };
        if self.domain_commitments != expected_commitments {
            return Err(WorldArtifactError::Invalid(
                "domain commitments do not bind the canonical world specification".into(),
            ));
        }
        if !self.synthetic
            || !self.population_aggregate_only
            || self.publication_state != WORLD_PUBLICATION_STATE
            || self.production_authorized
            || self.representative_fairness_claimed
            || self.privacy_sufficiency_claimed
            || self.real_person_validity_claimed
        {
            return Err(WorldArtifactError::Invalid(
                "artifact violates synthetic quarantine policy".into(),
            ));
        }
        Ok(())
    }

    /// Construct the shared comparator input without exposing evaluator metadata.
    pub fn comparator_input(
        &self,
        method: ComparatorMethod,
        focal_observer: &str,
        target_node: &str,
        parameters: ComparatorParameters,
    ) -> Result<ComparatorInput, WorldArtifactError> {
        if !self
            .subjects
            .iter()
            .any(|subject| subject == focal_observer)
        {
            return Err(WorldArtifactError::Invalid(format!(
                "unknown focal observer: {focal_observer}"
            )));
        }
        if !self.subjects.iter().any(|subject| subject == target_node) {
            return Err(WorldArtifactError::Invalid(format!(
                "unknown target node: {target_node}"
            )));
        }
        if self.cohorts.anchors.is_empty() {
            return Err(WorldArtifactError::EmptyAnchors);
        }
        let denominator = i64::try_from(self.cohorts.anchors.len()).map_err(|_| {
            WorldArtifactError::Invalid("anchor count exceeds comparator weight encoding".into())
        })?;
        let anchor_weight =
            Rational::checked_new(1, denominator).ok_or(WorldArtifactError::EmptyAnchors)?;
        let observations = self
            .evidence
            .iter()
            .map(|record| DirectObservation {
                source: record.source_id.clone(),
                target: record.target_id.clone(),
                dependency_id: record.dependency_id.clone(),
                positive: Rational::new(i64::from(record.p), 1),
                negative: Rational::new(i64::from(record.n), 1),
                eligible_affirmative: matches!(record.status, ObservationStatus::Present),
                missing_reason: matches!(record.status, ObservationStatus::MissingAccess)
                    .then_some("synthetic-access-missing".into()),
            })
            .collect();
        Ok(ComparatorInput {
            schema_version: COMPARATOR_INPUT_SCHEMA.into(),
            method,
            nodes: self.subjects.clone(),
            anchors: self
                .cohorts
                .anchors
                .iter()
                .map(|node| ComparatorAnchor {
                    node: node.clone(),
                    weight: anchor_weight.clone(),
                })
                .collect(),
            focal_observer: focal_observer.into(),
            target_node: target_node.into(),
            observations,
            parameters,
        })
    }
}

pub fn generate_world(spec: &WorldSpec) -> Result<WorldArtifact, String> {
    spec.validate()?;
    let subjects = subject_ids(spec.population_size);
    // Pass 1: truth is generated before any graph or cohort object exists.
    let latent_labels = generate_latent_labels(spec, &subjects);
    // Pass 2: these functions deliberately have no latent-label argument.
    let cohorts = generate_cohorts(spec, &subjects);
    let topology = generate_topology(spec, &subjects, &cohorts)?;
    // Pass 3: only the observation channel reads truth.
    let evidence = generate_observations(spec, &topology, &latent_labels, &cohorts);
    // Pass 4: evaluator-only join, after immutable evidence construction.
    let evaluator_rows = join_evaluator(&subjects, &latent_labels, &cohorts);

    let artifact = WorldArtifact {
        schema_version: WORLD_ARTIFACT_SCHEMA_VERSION.into(),
        spec: spec.clone(),
        subjects,
        latent_labels,
        topology,
        cohorts,
        evidence,
        evaluator_rows,
        domain_commitments: DomainCommitments {
            latent_truth: commitment(spec, "latent-truth/v1")?,
            topology: commitment(spec, "topology/v1")?,
            cohorts: commitment(spec, "cohorts/v1")?,
            observations: commitment(spec, "observations/v1")?,
            split: commitment(spec, "split/v1")?,
        },
        synthetic: true,
        population_aggregate_only: true,
        publication_state: WORLD_PUBLICATION_STATE.into(),
        production_authorized: false,
        representative_fairness_claimed: false,
        privacy_sufficiency_claimed: false,
        real_person_validity_claimed: false,
    };
    artifact.validate()?;
    Ok(artifact)
}

fn subject_ids(size: u32) -> Vec<String> {
    (0..size)
        .map(|index| format!("synthetic-{index:05}"))
        .collect()
}

fn generate_latent_labels(spec: &WorldSpec, subjects: &[String]) -> Vec<LatentLabel> {
    let positive_truth = select_matched(
        subjects,
        spec.positive_truth_count as usize,
        spec,
        "latent-truth/select/v1",
    );
    let truth_positive_subjects: Vec<_> = subjects
        .iter()
        .filter(|subject| positive_truth.contains(*subject))
        .cloned()
        .collect();
    let truth_negative_subjects: Vec<_> = subjects
        .iter()
        .filter(|subject| !positive_truth.contains(*subject))
        .cloned()
        .collect();
    let positive_to_negative = select_matched(
        &truth_positive_subjects,
        spec.utility_truth_flip_count_per_class as usize,
        spec,
        "latent-utility/positive-to-negative/v1",
    );
    let negative_to_positive = select_matched(
        &truth_negative_subjects,
        spec.utility_truth_flip_count_per_class as usize,
        spec,
        "latent-utility/negative-to-positive/v1",
    );
    subjects
        .iter()
        .map(|subject_id| {
            let proposition_true = positive_truth.contains(subject_id);
            LatentLabel {
                subject_id: subject_id.clone(),
                proposition_true,
                utility_outcome_positive: if proposition_true {
                    !positive_to_negative.contains(subject_id)
                } else {
                    negative_to_positive.contains(subject_id)
                },
            }
        })
        .collect()
}

fn generate_cohorts(spec: &WorldSpec, subjects: &[String]) -> Cohorts {
    let mut remaining = subjects.to_vec();
    let anchors = take_ranked_matched(&mut remaining, spec.anchor_count, spec, "cohort/anchors/v1");
    let newcomers = take_ranked_matched(
        &mut remaining,
        spec.newcomer_count,
        spec,
        "cohort/newcomers/v1",
    );
    let affected_party_defined_marginalized = take_ranked_matched(
        &mut remaining,
        spec.marginalized_count,
        spec,
        "cohort/affected-party-defined/v1",
    );
    let legitimate_team = take_ranked_matched(
        &mut remaining,
        spec.team_count,
        spec,
        "cohort/dense-pair/v1",
    );
    let reciprocal_ring = take_ranked_matched(
        &mut remaining,
        spec.ring_count,
        spec,
        "cohort/dense-pair/v1",
    );
    Cohorts {
        anchors,
        newcomers,
        affected_party_defined_marginalized,
        legitimate_team,
        reciprocal_ring,
    }
}

fn take_ranked_matched(
    remaining: &mut Vec<String>,
    count: u32,
    spec: &WorldSpec,
    domain: &str,
) -> Vec<String> {
    let selected = select_matched(remaining, count as usize, spec, domain);
    remaining.retain(|subject| !selected.contains(subject));
    selected.into_iter().collect()
}

fn select_matched(
    items: &[String],
    count: usize,
    spec: &WorldSpec,
    domain: &str,
) -> BTreeSet<String> {
    let mut ranked: Vec<_> = items
        .iter()
        .map(|item| (rank_matched(spec, domain, item), item.clone()))
        .collect();
    ranked.sort();
    ranked
        .into_iter()
        .take(count)
        .map(|(_, item)| item)
        .collect()
}

fn generate_topology(
    spec: &WorldSpec,
    subjects: &[String],
    cohorts: &Cohorts,
) -> Result<Vec<TopologyEdge>, String> {
    let preferred: BTreeSet<&str> = match spec.family {
        WorldFamily::SparseNewcomer => cohorts.newcomers.iter().map(String::as_str).collect(),
        WorldFamily::MarginalizedCohort => cohorts
            .affected_party_defined_marginalized
            .iter()
            .map(String::as_str)
            .collect(),
        WorldFamily::LegitimateTeam => cohorts.legitimate_team.iter().map(String::as_str).collect(),
        WorldFamily::ReciprocalRing => cohorts.reciprocal_ring.iter().map(String::as_str).collect(),
        WorldFamily::HonestIndependent => BTreeSet::new(),
    };
    let ring_order: Vec<&str> = cohorts.reciprocal_ring.iter().map(String::as_str).collect();
    let mut candidates = Vec::new();
    for source in subjects {
        for target in subjects {
            if source == target {
                continue;
            }
            let priority = match spec.family {
                WorldFamily::HonestIndependent => 1,
                WorldFamily::SparseNewcomer => {
                    let required_anchor = cohorts
                        .newcomers
                        .iter()
                        .position(|member| member == target)
                        .map(|index| &cohorts.anchors[index % cohorts.anchors.len()]);
                    if required_anchor.is_some_and(|anchor| anchor == source) {
                        0
                    } else if !preferred.contains(target.as_str()) {
                        1
                    } else {
                        2
                    }
                }
                WorldFamily::MarginalizedCohort => {
                    if preferred.contains(target.as_str()) && cohorts.anchors.contains(source) {
                        0
                    } else if !preferred.contains(target.as_str()) {
                        1
                    } else {
                        2
                    }
                }
                WorldFamily::LegitimateTeam => {
                    if preferred.contains(source.as_str()) && preferred.contains(target.as_str()) {
                        0
                    } else {
                        1
                    }
                }
                WorldFamily::ReciprocalRing => {
                    let reciprocal_neighbor =
                        ring_order.iter().enumerate().any(|(index, member)| {
                            if *member != source.as_str() {
                                return false;
                            }
                            let next = ring_order[(index + 1) % ring_order.len()];
                            let previous =
                                ring_order[(index + ring_order.len() - 1) % ring_order.len()];
                            target == next || target == previous
                        });
                    if reciprocal_neighbor {
                        0
                    } else if preferred.contains(source.as_str())
                        && preferred.contains(target.as_str())
                    {
                        1
                    } else {
                        2
                    }
                }
            };
            let key = format!("{source}>{target}");
            candidates.push((
                priority,
                rank_matched(spec, "topology/background-edge-order/v1", &key),
                source,
                target,
            ));
        }
    }
    candidates.sort();
    if candidates.len() < spec.observation_count as usize {
        return Err("insufficient topology candidates".into());
    }
    let limit = spec.observation_count as usize;
    let selected = if matches!(
        spec.family,
        WorldFamily::LegitimateTeam | WorldFamily::ReciprocalRing
    ) {
        let structural_quota = limit / 2;
        let background_priority = if spec.family == WorldFamily::LegitimateTeam {
            1
        } else {
            2
        };
        let mut selected: Vec<_> = candidates
            .iter()
            .filter(|candidate| candidate.0 == 0)
            .take(structural_quota)
            .copied()
            .collect();
        selected.extend(
            candidates
                .iter()
                .filter(|candidate| candidate.0 == background_priority)
                .take(limit - selected.len())
                .copied(),
        );
        let mut used: BTreeSet<_> = selected
            .iter()
            .map(|candidate| (candidate.2.as_str(), candidate.3.as_str()))
            .collect();
        for candidate in &candidates {
            if selected.len() == limit {
                break;
            }
            if used.insert((candidate.2.as_str(), candidate.3.as_str())) {
                selected.push(*candidate);
            }
        }
        selected
    } else {
        candidates.into_iter().take(limit).collect()
    };
    let mut edges: Vec<_> = selected
        .into_iter()
        .map(|(_, _, source, target)| TopologyEdge {
            source_id: source.clone(),
            target_id: target.clone(),
            dependency_id: format!("synthetic-dependency-{source}-{target}"),
        })
        .collect();
    edges.sort_by(|a, b| {
        (&a.source_id, &a.target_id, &a.dependency_id).cmp(&(
            &b.source_id,
            &b.target_id,
            &b.dependency_id,
        ))
    });
    Ok(edges)
}

fn generate_observations(
    spec: &WorldSpec,
    topology: &[TopologyEdge],
    latent_labels: &[LatentLabel],
    cohorts: &Cohorts,
) -> Vec<EvidenceRecord> {
    let truth: BTreeMap<_, _> = latent_labels
        .iter()
        .map(|label| (label.subject_id.as_str(), label.proposition_true))
        .collect();
    let keys: Vec<_> = topology
        .iter()
        .map(|edge| edge.dependency_id.clone())
        .collect();
    let marginalized: BTreeSet<_> = cohorts
        .affected_party_defined_marginalized
        .iter()
        .map(String::as_str)
        .collect();
    let mut missing_ranked: Vec<_> = topology
        .iter()
        .map(|edge| {
            let priority = u8::from(!marginalized.contains(edge.target_id.as_str()));
            (
                priority,
                rank_matched(spec, "observation/missing/v1", &edge.dependency_id),
                edge.dependency_id.clone(),
            )
        })
        .collect();
    missing_ranked.sort();
    let missing: BTreeSet<_> = missing_ranked
        .into_iter()
        .take(spec.missing_observation_count as usize)
        .map(|(_, _, dependency)| dependency)
        .collect();
    let visible: Vec<_> = keys
        .iter()
        .filter(|key| !missing.contains(*key))
        .cloned()
        .collect();
    let correct = select_matched(
        &visible,
        spec.correct_observation_count as usize,
        spec,
        "observation/correct/v1",
    );
    topology
        .iter()
        .map(|edge| {
            if missing.contains(&edge.dependency_id) {
                return EvidenceRecord {
                    source_id: edge.source_id.clone(),
                    target_id: edge.target_id.clone(),
                    dependency_id: edge.dependency_id.clone(),
                    p: 0,
                    n: 0,
                    status: ObservationStatus::MissingAccess,
                };
            }
            let reported_positive = if correct.contains(&edge.dependency_id) {
                truth[edge.target_id.as_str()]
            } else {
                !truth[edge.target_id.as_str()]
            };
            EvidenceRecord {
                source_id: edge.source_id.clone(),
                target_id: edge.target_id.clone(),
                dependency_id: edge.dependency_id.clone(),
                p: u32::from(reported_positive),
                n: u32::from(!reported_positive),
                status: ObservationStatus::Present,
            }
        })
        .collect()
}

fn join_evaluator(
    subjects: &[String],
    latent: &[LatentLabel],
    cohorts: &Cohorts,
) -> Vec<EvaluationRow> {
    let labels: BTreeMap<_, _> = latent
        .iter()
        .map(|label| (label.subject_id.as_str(), label))
        .collect();
    subjects
        .iter()
        .map(|subject| {
            let mut cohort_labels = Vec::new();
            for (name, members) in [
                ("anchor", &cohorts.anchors),
                ("newcomer", &cohorts.newcomers),
                (
                    "affected-party-defined-marginalized",
                    &cohorts.affected_party_defined_marginalized,
                ),
                ("legitimate-team", &cohorts.legitimate_team),
                ("reciprocal-ring", &cohorts.reciprocal_ring),
            ] {
                if members.contains(subject) {
                    cohort_labels.push(name.to_string());
                }
            }
            let latent = labels[subject.as_str()];
            EvaluationRow {
                subject_id: subject.clone(),
                proposition_true: latent.proposition_true,
                utility_outcome_positive: latent.utility_outcome_positive,
                cohort_labels,
            }
        })
        .collect()
}

fn rank(spec: &WorldSpec, domain: &str, item: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in [
        "ratahq-standing-world/v1",
        domain,
        &spec.master_seed_hex,
        &spec.match_id,
        &spec.split_label,
        spec.family.label(),
        item,
    ] {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().into()
}

fn rank_matched(spec: &WorldSpec, domain: &str, item: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in [
        "ratahq-standing-world/matched/v1",
        domain,
        &spec.master_seed_hex,
        &spec.match_id,
        &spec.split_label,
        item,
    ] {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().into()
}

fn commitment(spec: &WorldSpec, domain: &str) -> Result<String, String> {
    let canonical_spec = serde_json::to_vec(spec)
        .map_err(|error| format!("cannot serialize canonical world spec: {error}"))?;
    let prefix = rank(spec, domain, "canonical-spec-commitment/v1");
    let mut hasher = Sha256::new();
    hasher.update((domain.len() as u64).to_be_bytes());
    hasher.update(domain.as_bytes());
    hasher.update((prefix.len() as u64).to_be_bytes());
    hasher.update(prefix);
    hasher.update((canonical_spec.len() as u64).to_be_bytes());
    hasher.update(canonical_spec);
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    output
}
