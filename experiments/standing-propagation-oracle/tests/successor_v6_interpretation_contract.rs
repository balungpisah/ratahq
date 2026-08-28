#[path = "../src/successor_v6_interpretation.rs"]
mod successor_v6_interpretation;

use std::collections::BTreeSet;

use ratahq_standing_propagation_oracle::successor_runner::EVALUATOR_CONTROL_METRIC_ID;
use successor_v6_interpretation::{
    FROZEN_INTERPRETATION_MANIFEST_SHA256, INTERPRETATION_MANIFEST_MAX_BYTES, InterpretationError,
    InterpretationRole, frozen_interpretation_manifest, verify_frozen_manifest_bytes,
};

const RUNNER_SOURCE: &str = include_str!("../src/successor_runner.rs");
const ANALYSIS_SOURCE: &str = include_str!("../src/successor_analysis.rs");

fn runner_metric_ids() -> BTreeSet<String> {
    let start = RUNNER_SOURCE
        .find("const REPORT_METRIC_IDS:")
        .expect("runner metric census constant");
    let body = &RUNNER_SOURCE[start..];
    let end = body.find("];\n").expect("runner metric census terminator");
    body[..end]
        .lines()
        .skip(1)
        .filter_map(|line| {
            let token = line.trim().trim_end_matches(',');
            if token == "EVALUATOR_CONTROL_METRIC_ID" {
                Some(EVALUATOR_CONTROL_METRIC_ID.to_owned())
            } else {
                token
                    .strip_prefix('"')
                    .and_then(|value| value.strip_suffix('"'))
                    .map(str::to_owned)
            }
        })
        .collect()
}

#[test]
fn manifest_is_frozen_complete_and_matches_runner_metric_census() {
    let manifest = frozen_interpretation_manifest();
    manifest.validate().unwrap();
    assert_eq!(
        manifest.schema_version(),
        "ratahq.standing-successor-interpretation.v6"
    );
    assert_eq!(
        manifest.report_schema(),
        "ratahq.standing-successor-report.v5"
    );
    assert_eq!(
        manifest.disposition(),
        "synthetic-descriptive-falsification-only"
    );
    assert_eq!(manifest.metrics().len(), 10);
    let manifest_ids = manifest
        .metrics()
        .iter()
        .map(|metric| metric.metric_id().to_owned())
        .collect::<BTreeSet<_>>();
    assert_eq!(manifest_ids, runner_metric_ids());
    assert!(RUNNER_SOURCE.contains("const REPORT_METRIC_IDS: [&str; 10]"));
    assert_eq!(
        manifest.canonical_sha256(),
        FROZEN_INTERPRETATION_MANIFEST_SHA256
    );
}

#[test]
fn every_metric_has_population_denominator_pooling_role_and_real_report_output() {
    let manifest = frozen_interpretation_manifest();
    let mut primary = 0;
    let mut diagnostic = 0;
    let mut historical = 0;
    for metric in manifest.metrics() {
        assert!(!metric.population().trim().is_empty());
        assert!(!metric.denominator().trim().is_empty());
        assert!(!metric.pooling().trim().is_empty());
        assert!(!metric.allowed_narrative().trim().is_empty());
        assert!(!metric.report_outputs().is_empty());
        for path in metric.report_outputs() {
            for field in path.split('.').map(|part| part.trim_end_matches("[*]")) {
                assert!(
                    RUNNER_SOURCE.contains(&format!("pub {field}:"))
                        || ANALYSIS_SOURCE.contains(&format!("pub {field}:")),
                    "manifest output {path} has no report-product field {field}"
                );
            }
        }
        match metric.role() {
            InterpretationRole::Primary => primary += 1,
            InterpretationRole::Diagnostic => diagnostic += 1,
            InterpretationRole::Historical => historical += 1,
        }
    }
    assert_eq!((primary, diagnostic, historical), (4, 5, 1));
}

#[test]
fn narrative_boundary_is_exhaustive_and_preserves_narrow_control_semantics() {
    let manifest = frozen_interpretation_manifest();
    let prohibitions = manifest.prohibited_claims().join(" | ");
    for required in [
        "p-value",
        "multiplicity",
        "method ranking",
        "person ranking",
        "causal-leakage",
        "fairness",
        "external-validity",
        "production-readiness",
        "candidate advancement",
    ] {
        assert!(
            prohibitions.contains(required),
            "missing prohibition: {required}"
        );
    }
    let evaluator = manifest
        .metrics()
        .iter()
        .find(|metric| metric.metric_id() == "evaluator-cohort-label-conditioned-brier-change")
        .unwrap();
    assert_eq!(evaluator.role(), InterpretationRole::Diagnostic);
    assert!(
        evaluator
            .allowed_narrative()
            .contains("selected-population perturbation diagnostic only")
    );
    assert!(
        evaluator
            .allowed_narrative()
            .contains("never call it causal leakage")
    );
    let semantics = manifest.global_semantics().join(" | ");
    assert!(semantics.contains("training outputs only"));
    assert!(semantics.contains("exact probability 1/2"));
    assert!(semantics.contains("exact 60-target matched population"));
}

#[test]
fn canonical_bytes_accept_exactly_and_all_mutations_or_oversize_refuse() {
    let canonical = frozen_interpretation_manifest().canonical_bytes();
    verify_frozen_manifest_bytes(&canonical).unwrap();

    let mut changed = canonical.clone();
    let position = changed.iter().position(|byte| *byte == b'p').unwrap();
    changed[position] = b'P';
    assert_eq!(
        verify_frozen_manifest_bytes(&changed),
        Err(InterpretationError::NotCanonicalManifest)
    );

    let mut trailing = canonical;
    trailing.push(b'\n');
    assert_eq!(
        verify_frozen_manifest_bytes(&trailing),
        Err(InterpretationError::NotCanonicalManifest)
    );

    let oversize = vec![b' '; INTERPRETATION_MANIFEST_MAX_BYTES + 1];
    assert_eq!(
        verify_frozen_manifest_bytes(&oversize),
        Err(InterpretationError::ArtifactTooLarge)
    );
}

#[test]
fn module_exposes_no_deserialization_derive_or_generic_parser() {
    let source = include_str!("../src/successor_v6_interpretation.rs");
    assert!(!source.contains("Deserialize"));
    assert!(!source.contains("from_slice"));
    assert!(!source.contains("from_reader"));
}
