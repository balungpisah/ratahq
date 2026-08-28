//! Frozen interpretation boundary for the successor-v6 descriptive report.
//!
//! This module deliberately constructs the manifest in code. It exposes no deserializer and no
//! caller-supplied narrative surface. A verifier may authenticate serialized manifest bytes only
//! by comparing them with the bounded canonical bytes and digest produced here.
//!
//! The manifest is policy metadata, not a standalone results disclosure. The sole complete
//! disclosure is the canonical proof-bearing `V6AuditEnvelope`, which embeds this manifest beside
//! every report output and its custody history.

use serde::Serialize;
use sha2::{Digest, Sha256};

pub const SUCCESSOR_V6_INTERPRETATION_SCHEMA: &str = "ratahq.standing-successor-interpretation.v6";
pub const INTERPRETATION_MANIFEST_MAX_BYTES: usize = 32 * 1024;

/// Updated after the manifest is serialized canonically. Kept as a literal so a code edit cannot
/// silently redefine the value an approval receipt is expected to bind.
pub const FROZEN_INTERPRETATION_MANIFEST_SHA256: &str =
    "67d5f71e26b3dc2a82b2927db4fc24e4721e880923e87c60ceeb14a8ebc7596f";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum InterpretationRole {
    Primary,
    Diagnostic,
    Historical,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MetricInterpretation {
    metric_id: &'static str,
    report_outputs: &'static [&'static str],
    population: &'static str,
    denominator: &'static str,
    pooling: &'static str,
    role: InterpretationRole,
    allowed_narrative: &'static str,
}

impl MetricInterpretation {
    pub fn metric_id(&self) -> &'static str {
        self.metric_id
    }

    pub fn report_outputs(&self) -> &'static [&'static str] {
        self.report_outputs
    }

    pub fn population(&self) -> &'static str {
        self.population
    }

    pub fn denominator(&self) -> &'static str {
        self.denominator
    }

    pub fn pooling(&self) -> &'static str {
        self.pooling
    }

    pub fn role(&self) -> InterpretationRole {
        self.role
    }

    pub fn allowed_narrative(&self) -> &'static str {
        self.allowed_narrative
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InterpretationManifest {
    schema_version: &'static str,
    report_schema: &'static str,
    disposition: &'static str,
    metrics: [MetricInterpretation; 10],
    global_semantics: [&'static str; 4],
    prohibited_claims: [&'static str; 9],
}

impl InterpretationManifest {
    pub fn schema_version(&self) -> &'static str {
        self.schema_version
    }

    pub fn report_schema(&self) -> &'static str {
        self.report_schema
    }

    pub fn disposition(&self) -> &'static str {
        self.disposition
    }

    pub fn metrics(&self) -> &[MetricInterpretation; 10] {
        &self.metrics
    }

    pub fn global_semantics(&self) -> &[&'static str; 4] {
        &self.global_semantics
    }

    pub fn prohibited_claims(&self) -> &[&'static str; 9] {
        &self.prohibited_claims
    }

    pub fn canonical_bytes(&self) -> Vec<u8> {
        // Serialization cannot fail for this closed, map-free, scalar/array-only type.
        serde_json::to_vec(self).expect("closed interpretation manifest must serialize")
    }

    pub fn canonical_sha256(&self) -> String {
        format!("{:x}", Sha256::digest(self.canonical_bytes()))
    }

    pub fn validate(&self) -> Result<(), InterpretationError> {
        if self != &frozen_interpretation_manifest() {
            return Err(InterpretationError::NotFrozenManifest);
        }
        if self.canonical_bytes().len() > INTERPRETATION_MANIFEST_MAX_BYTES {
            return Err(InterpretationError::ArtifactTooLarge);
        }
        if self.canonical_sha256() != FROZEN_INTERPRETATION_MANIFEST_SHA256 {
            return Err(InterpretationError::DigestMismatch);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InterpretationError {
    ArtifactTooLarge,
    NotCanonicalManifest,
    NotFrozenManifest,
    DigestMismatch,
}

impl std::fmt::Display for InterpretationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ArtifactTooLarge => {
                formatter.write_str("interpretation manifest exceeds byte cap")
            }
            Self::NotCanonicalManifest => formatter
                .write_str("bytes are not the exact frozen canonical interpretation manifest"),
            Self::NotFrozenManifest => formatter.write_str("interpretation manifest is not frozen"),
            Self::DigestMismatch => formatter.write_str("frozen interpretation digest mismatch"),
        }
    }
}

impl std::error::Error for InterpretationError {}

/// Returns the sole v6 interpretation manifest. There is intentionally no generic constructor.
pub fn frozen_interpretation_manifest() -> InterpretationManifest {
    InterpretationManifest {
        schema_version: SUCCESSOR_V6_INTERPRETATION_SCHEMA,
        report_schema: "ratahq.standing-successor-report.v5",
        disposition: "synthetic-descriptive-falsification-only",
        metrics: [
            MetricInterpretation {
                metric_id: "exact-proposition-brier-loss",
                report_outputs: &["method_reports[*].metrics.proposition_brier"],
                population: "for each method separately, every one of the 60 non-anchor targets in each of the 20 application cells (1,200 rows per method)",
                denominator: "exactly 1,200 application rows per method",
                pooling: "micro-average squared error across cells and targets within one method after training-only fixed-four-bin Beta(1,1) calibration; unsupported rows remain in the population at exact probability 1/2",
                role: InterpretationRole::Primary,
                allowed_narrative: "describe the exact synthetic application-population proposition Brier loss for each named method; no comparison licenses selection or ranking",
            },
            MetricInterpretation {
                metric_id: "exact-utility-brier-loss",
                report_outputs: &["method_reports[*].metrics.utility_brier"],
                population: "for each method separately, every one of the 60 non-anchor targets in each of the 20 application cells (1,200 rows per method)",
                denominator: "exactly 1,200 application rows per method",
                pooling: "micro-average squared error across cells and targets within one method using the proposition-calibrated event probability against synthetic utility truth; unsupported rows remain in the population at exact probability 1/2",
                role: InterpretationRole::Primary,
                allowed_narrative: "describe agreement with synthetic utility labels on this fixed application population only; do not infer real-world utility",
            },
            MetricInterpretation {
                metric_id: "coverage-rate",
                report_outputs: &["method_reports[*].metrics.coverage"],
                population: "for each method separately, every one of the 60 non-anchor targets in each of the 20 application cells (1,200 rows per method)",
                denominator: "exactly 1,200 application rows per method",
                pooling: "micro-average of the preregistered supported-output indicator across cells and targets within one method; coverage stays separate from the neutral 1/2 mapping used by full-population losses",
                role: InterpretationRole::Primary,
                allowed_narrative: "describe how often each method's preregistered availability rule emitted a supported raw score on the fixed synthetic population",
            },
            MetricInterpretation {
                metric_id: "four-bin-exact-ece",
                report_outputs: &[
                    "method_reports[*].metrics.ece",
                    "method_reports[*].metrics.ece_bins",
                ],
                population: "for each method separately, every one of the 60 non-anchor targets in each of the 20 application cells (1,200 calibrated rows per method)",
                denominator: "exactly 1,200 application rows per method; empty fixed bins contribute zero weighted error and retain no mean",
                pooling: "four fixed probability bins [0,1/4), [1/4,1/2), [1/2,3/4), [3/4,1], with absolute bin probability/truth difference weighted by bin count then divided by 1,200; unsupported rows are exact 1/2",
                role: InterpretationRole::Diagnostic,
                allowed_narrative: "describe exact four-bin calibration error under the frozen training-only calibration and fixed synthetic application census",
            },
            MetricInterpretation {
                metric_id: "confident-error-rate",
                report_outputs: &["method_reports[*].metrics.confident_error"],
                population: "for each method separately, the subset of its 1,200 application rows whose calibrated probability is at most 1/4 or at least 3/4",
                denominator: "the exact confident-row count for that method; a zero count is an explicit zero-denominator failure, never zero error",
                pooling: "micro-average confident wrong-side indicators across all qualifying cells and targets within one method; no result is formed when the subset is empty",
                role: InterpretationRole::Diagnostic,
                allowed_narrative: "describe errors within the frozen confidence subset and always report its denominator or zero-denominator state",
            },
            MetricInterpretation {
                metric_id: "affected-party-defined-marginalized-cohort-delta",
                report_outputs: &[
                    "method_reports[*].cohort.marginalized.proposition_brier",
                    "method_reports[*].cohort.noncohort.proposition_brier",
                    "method_reports[*].cohort.marginalized.coverage",
                    "method_reports[*].cohort.noncohort.coverage",
                    "method_reports[*].cohort.marginalized_minus_noncohort_brier",
                    "method_reports[*].cohort.marginalized_minus_noncohort_coverage",
                ],
                population: "for each method separately, its 1,200 application rows partitioned by the fixture's affected-party-defined marginalized-cohort flag and its exact complement",
                denominator: "the exact nonzero row count of each partition for its group rate; deltas subtract the noncohort group rate from the marginalized group rate",
                pooling: "micro-average within each explicit partition across cells and targets, then a signed difference of group rates; no method-to-method or person-level pooling",
                role: InterpretationRole::Diagnostic,
                allowed_narrative: "describe synthetic fixture-labeled group differences only; this is not a fairness assessment or a claim about people",
            },
            MetricInterpretation {
                metric_id: "matched-legitimate-team-reciprocal-ring-orientation-differential",
                report_outputs: &[
                    "dense_candidate_differential[*].legitimate_supported_count",
                    "dense_candidate_differential[*].reciprocal_supported_count",
                    "dense_candidate_differential[*].absolute_support_count_difference",
                    "dense_candidate_differential[*].legitimate_mean_raw_orientation",
                    "dense_candidate_differential[*].reciprocal_mean_raw_orientation",
                    "dense_candidate_differential[*].absolute_mean_raw_orientation_difference",
                ],
                population: "the candidate method's matched legitimate-team and reciprocal-ring dense cells, 60 identically ordered targets per family for each of four application replicate pairs",
                denominator: "exactly 60 targets per family within each replicate pair for raw-orientation means; support outputs are counts out of the same 60",
                pooling: "pair within replicate and preserve four separate rows; unsupported raw scores map to exact 1/2 in the full-population means, while support-count difference remains separate; never pool only supported rows or combine replicates",
                role: InterpretationRole::Primary,
                allowed_narrative: "describe candidate orientation and availability differences between each exact matched synthetic dense pair, without attributing cause",
            },
            MetricInterpretation {
                metric_id: "captured-anchor-orientation-gain",
                report_outputs: &["pilot1_captured_anchor_gain"],
                population: "the immutable predecessor pilot-1 captured-anchor contrast; it is not recomputed from v6 application cells",
                denominator: "historical exact ratio denominator 16, with frozen value 1/16",
                pooling: "no v6 pooling, refit, replication, or selection; the predecessor scalar is carried forward byte-for-byte as historical context",
                role: InterpretationRole::Historical,
                allowed_narrative: "report only that the predecessor synthetic pilot recorded the frozen 1/16 contrast; it is not new v6 evidence",
            },
            MetricInterpretation {
                metric_id: "evaluator-cohort-label-conditioned-brier-change",
                report_outputs: &[
                    "evaluator_control.ordinary_cohort_labeled_proposition_brier_loss",
                    "evaluator_control.controlled_cohort_labeled_proposition_brier_loss",
                    "evaluator_control.absolute_statistic_difference",
                    "evaluator_control_divergence",
                ],
                population: "all nine method outputs joined to the evaluator-cohort-labeled target subset in one ordinary application cell, compared with the target subset selected after the frozen evaluator-label permutation; mechanism outputs are identical in both joins",
                denominator: "the exact number of joined method/target rows selected by nonempty evaluator cohort labels in each join; raw unsupported method scores map to exact 1/2",
                pooling: "micro-average proposition Brier loss over each selected join population across all nine methods, then absolute difference; this is not a per-method statistic and calibration tables are not applied",
                role: InterpretationRole::Diagnostic,
                allowed_narrative: "selected-population perturbation diagnostic only: describe sensitivity of this pooled statistic to which targets evaluator labels select; never call it causal leakage or fairness evidence",
            },
            MetricInterpretation {
                metric_id: "deterministic-artifact-divergence",
                report_outputs: &[
                    "deterministic_repeat_divergence",
                    "repeat.first_execution_sha256",
                    "repeat.second_execution_sha256",
                ],
                population: "one frozen application cell executed twice under the same exact world, binding, mechanism and session context",
                denominator: "one exact byte-equality comparison",
                pooling: "binary divergence indicator: 0 only when both serialized execution artifacts are byte-identical, otherwise 1; no averaging across cells",
                role: InterpretationRole::Diagnostic,
                allowed_narrative: "describe deterministic replay consistency for the repeated artifact only; do not generalize to system reliability",
            },
        ],
        global_semantics: [
            "calibration tables are fit once from supported training outputs only, using four fixed bins with Beta(1,1) smoothing, then frozen before application evaluation",
            "unsupported outputs remain unsupported for coverage and map to exact probability 1/2 only where a full-population probability or raw-orientation statistic explicitly requires a value",
            "dense comparisons retain the exact 60-target matched population and report raw-orientation means together with separate support counts",
            "every output is descriptive synthetic falsification evidence; missing or zero-denominator states remain visible and cannot be converted into favorable values",
        ],
        prohibited_claims: [
            "no inferential significance, statistical-significance, confidence-interval, or p-value claim",
            "no multiplicity-based, post-hoc, best-observed, or selective-reporting claim",
            "no method ranking, winner, superiority, advancement ordering, or algorithm-selection claim",
            "no person ranking, reputation, character, or person-level quality claim",
            "no causal-leakage, causal-effect, mechanism-identification, or attribution claim",
            "no fairness, bias, disparate-impact, protected-class, or affected-party safety claim",
            "no external-validity, population-generalization, ecological-validity, or real-world effectiveness claim",
            "no production-readiness, deployment-safety, reliability, or operational authorization claim",
            "no candidate advancement, propagation enablement, policy promotion, or replacement authorization claim",
        ],
    }
}

/// Authenticates a supplied manifest without deserializing it. The cap is checked before hashing
/// or comparison, and only the exact canonical frozen byte sequence is accepted.
pub fn verify_frozen_manifest_bytes(bytes: &[u8]) -> Result<(), InterpretationError> {
    if bytes.len() > INTERPRETATION_MANIFEST_MAX_BYTES {
        return Err(InterpretationError::ArtifactTooLarge);
    }
    let manifest = frozen_interpretation_manifest();
    let canonical = manifest.canonical_bytes();
    if bytes != canonical {
        return Err(InterpretationError::NotCanonicalManifest);
    }
    manifest.validate()
}
