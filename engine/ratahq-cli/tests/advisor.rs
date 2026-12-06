//! End-to-end CLI integration tests for `trust-health`, `trust-simulate`, and `trust-shadow-diff`.
#![allow(clippy::unwrap_used)]

use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use pretty_assertions::assert_eq;
use ratahq_cli::{EXIT_REFUSED, EXIT_SUCCESS, EXIT_USAGE, USAGE, run};
use serde_json::{Value, json};

const WORKED_VECTOR: &str = include_str!("fixtures/trust-worked-vector.json");

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn cli(args: &[&str], stdin: &str) -> Run {
    let owned: Vec<String> = args.iter().map(|value| (*value).to_owned()).collect();
    let mut input = stdin.as_bytes();
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = run(&owned, &mut input, &mut stdout, &mut stderr);
    Run {
        code,
        stdout: String::from_utf8(stdout).unwrap(),
        stderr: String::from_utf8(stderr).unwrap(),
    }
}

struct TempFile {
    path: PathBuf,
}

impl TempFile {
    fn new(name: &str, contents: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "ratahq-cli-advisor-{}-{id}-{name}.json",
            std::process::id()
        ));
        fs::write(&path, contents).unwrap();
        Self { path }
    }

    fn as_str(&self) -> &str {
        self.path.to_str().unwrap()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[test]
fn trust_health_emits_pii_free_snapshot_json() {
    let mut request: Value = serde_json::from_str(WORKED_VECTOR).unwrap();
    // Use distinctive member handles so we can assert none leak into the serialized health output.
    request["evidence"]["members"][0]["id"] = "pii-anchor-member-alpha".into();
    request["evidence"]["members"][1]["id"] = "pii-referee-member-beta".into();
    request["evidence"]["members"][2]["id"] = "pii-target-member-gamma".into();
    for atom in request["evidence"]["atoms"].as_array_mut().unwrap() {
        for field in ["source", "target"] {
            let mapped = match atom[field].as_str().unwrap() {
                "A" => "pii-anchor-member-alpha",
                "R" => "pii-referee-member-beta",
                "T" => "pii-target-member-gamma",
                other => other,
            };
            atom[field] = mapped.into();
        }
    }
    for judgement in request["evidence"]["judgements"].as_array_mut().unwrap() {
        if judgement["assessor"] == "R" {
            judgement["assessor"] = "pii-referee-member-beta".into();
        }
    }
    request["view"]["viewer"] = "pii-anchor-member-alpha".into();
    request["targets"] = json!([
        "pii-target-member-gamma",
        "pii-referee-member-beta",
        "pii-unknown-delta"
    ]);

    let input_json = serde_json::to_string(&request).unwrap();
    let run = cli(&["trust-health", "--input", "-"], &input_json);
    assert_eq!(run.code, EXIT_SUCCESS, "{}", run.stderr);
    for secret in [
        "pii-anchor-member-alpha",
        "pii-referee-member-beta",
        "pii-target-member-gamma",
        "pii-unknown-delta",
    ] {
        assert!(
            !run.stdout.contains(secret),
            "raw member id {secret} leaked in trust-health output"
        );
    }

    let snapshot: Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(snapshot["schema_version"], "ratahq-trust-health/1");
    assert_eq!(snapshot["area_id"], "area-c");
    assert!(
        snapshot["parameter_digest"]
            .as_str()
            .unwrap()
            .starts_with("sha256:")
    );
    assert_eq!(snapshot["graph_summary"]["member_count"], 3);
    assert_eq!(snapshot["graph_summary"]["target_count"], 3);
    assert_eq!(snapshot["graph_summary"]["atom_count"], 6);
    assert_eq!(snapshot["fairness_metrics"]["judge_corroborated_total"], 3);
    assert_eq!(snapshot["fairness_metrics"]["judge_contradicted_total"], 1);
    assert_eq!(
        snapshot["adversarial_baseline"]["scenarios"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
}

#[test]
fn trust_simulate_defaults_to_builtin_parameters_and_accepts_custom_params() {
    let default_run_a = cli(&["trust-simulate"], "");
    assert_eq!(default_run_a.code, EXIT_SUCCESS, "{}", default_run_a.stderr);
    let default_run_b = cli(&["trust-simulate"], "");
    assert_eq!(default_run_a.stdout, default_run_b.stdout);

    let report: Value = serde_json::from_str(&default_run_a.stdout).unwrap();
    assert_eq!(report["all_bounds_held"], true);
    assert_eq!(report["scenarios"].as_array().unwrap().len(), 6);

    let request: Value = serde_json::from_str(WORKED_VECTOR).unwrap();
    let custom_params = serde_json::to_string(&request["parameters"]).unwrap();
    let custom_run = cli(&["trust-simulate", "--params", "-"], &custom_params);
    assert_eq!(custom_run.code, EXIT_SUCCESS, "{}", custom_run.stderr);
    let custom_report: Value = serde_json::from_str(&custom_run.stdout).unwrap();
    assert_eq!(custom_report["scenarios"].as_array().unwrap().len(), 6);

    let mut invalid_params = request["parameters"].clone();
    invalid_params["depth"] = 99.into();
    let invalid_json = serde_json::to_string(&invalid_params).unwrap();
    let refused = cli(&["trust-simulate", "--params", "-"], &invalid_json);
    assert_eq!(refused.code, EXIT_REFUSED);
    assert_eq!(refused.stdout, "");
    assert!(
        refused.stderr.starts_with("refused: "),
        "{}",
        refused.stderr
    );
}

#[test]
fn trust_shadow_diff_evaluates_valid_proposal_and_refuses_invalid_or_stale_ones() {
    let health_run = cli(&["trust-health", "--input", "-"], WORKED_VECTOR);
    assert_eq!(health_run.code, EXIT_SUCCESS, "{}", health_run.stderr);
    let health: Value = serde_json::from_str(&health_run.stdout).unwrap();
    let base_digest = health["parameter_digest"].as_str().unwrap().to_owned();

    let request_file = TempFile::new("request", WORKED_VECTOR);
    let request: Value = serde_json::from_str(WORKED_VECTOR).unwrap();
    let mut proposed_params = request["parameters"].clone();
    proposed_params["bands"]["moderate"] = "1/2".into();

    let proposal = json!({
        "schema_version": "ratahq-trust-proposal/1",
        "proposal_id": "prop-cli-001",
        "advisor_identity": "llm-scheduled-analyst",
        "created_at_unix_seconds": 1796562000_u64,
        "base_parameter_digest": base_digest,
        "proposed_parameters": proposed_params,
        "observed_anomalies": ["moderate threshold high for worked vector"],
        "rationale": "Lower moderate band threshold from 2 to 1/2",
        "expected_fairness_impact": "Target T upgrades from weak to moderate",
        "expected_security_impact": "No attack bound changed",
        "risk_notes": ["Human governor signature required before rollout"]
    });
    let proposal_json = serde_json::to_string(&proposal).unwrap();

    let diff_run = cli(
        &[
            "trust-shadow-diff",
            "--input",
            request_file.as_str(),
            "--proposal",
            "-",
        ],
        &proposal_json,
    );
    assert_eq!(diff_run.code, EXIT_SUCCESS, "{}", diff_run.stderr);
    let diff: Value = serde_json::from_str(&diff_run.stdout).unwrap();
    assert_eq!(diff["schema_version"], "ratahq-trust-shadow-diff/1");
    assert_eq!(diff["proposal_id"], "prop-cli-001");
    assert_eq!(diff["base_parameter_digest"], base_digest);
    assert_ne!(
        diff["base_parameter_digest"],
        diff["proposed_parameter_digest"]
    );
    assert_eq!(diff["subject_impact"]["total_targets"], 3);
    assert_eq!(diff["subject_impact"]["upgraded_band_count"], 1);
    assert_eq!(
        diff["subject_impact"]["band_transitions"]["weak->moderate"],
        1
    );
    assert_eq!(diff["governance_gate"]["requires_governor_signature"], true);
    assert_eq!(diff["governance_gate"]["auto_apply_permitted"], false);
    assert_eq!(
        diff["governance_gate"]["target_artifact"],
        "ratahq-trust-release/1"
    );

    // Stale base_parameter_digest must be refused fail-closed.
    let mut stale = proposal.clone();
    stale["base_parameter_digest"] =
        "sha256:0000000000000000000000000000000000000000000000000000000000000000".into();
    let stale_run = cli(
        &[
            "trust-shadow-diff",
            "--input",
            request_file.as_str(),
            "--proposal",
            "-",
        ],
        &serde_json::to_string(&stale).unwrap(),
    );
    assert_eq!(stale_run.code, EXIT_REFUSED);
    assert_eq!(stale_run.stdout, "");
    assert!(
        stale_run.stderr.contains("base_parameter_digest"),
        "{}",
        stale_run.stderr
    );

    // Out-of-bounds proposed_parameters must be refused fail-closed.
    let mut out_of_bounds = proposal;
    out_of_bounds["proposed_parameters"]["depth"] = 7.into();
    let oob_run = cli(
        &[
            "trust-shadow-diff",
            "--input",
            request_file.as_str(),
            "--proposal",
            "-",
        ],
        &serde_json::to_string(&out_of_bounds).unwrap(),
    );
    assert_eq!(oob_run.code, EXIT_REFUSED);
    assert_eq!(oob_run.stdout, "");
    assert!(
        oob_run.stderr.starts_with("refused: "),
        "{}",
        oob_run.stderr
    );
}

#[test]
fn advisor_commands_validate_usage_and_appear_in_help() {
    for (args, expected) in [
        (vec!["trust-health"], "missing required flag --input"),
        (
            vec!["trust-shadow-diff", "--input", "-"],
            "missing required flag --proposal",
        ),
        (
            vec!["trust-shadow-diff", "--input", "-", "--proposal", "-"],
            "at most one input may be read from stdin",
        ),
    ] {
        let run = cli(&args, WORKED_VECTOR);
        assert_eq!(run.code, EXIT_USAGE, "{args:?}");
        assert!(
            run.stderr.contains(expected),
            "expected {expected:?} in {:?}",
            run.stderr
        );
    }

    assert!(USAGE.contains("ratahq-cli trust-health --input <file>"));
    assert!(USAGE.contains("ratahq-cli trust-simulate [--params <file>]"));
    assert!(USAGE.contains("ratahq-cli trust-shadow-diff --input <file> --proposal <file>"));
}
