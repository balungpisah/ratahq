//! `ratahq-cli trust`: the worked vector of `docs/plans/2026-11-10-trust-math-v2.md` §9 end to
//! end through the tool, and its refusals.
#![allow(clippy::unwrap_used)]

use pretty_assertions::assert_eq;
use ratahq_cli::{EXIT_FAULT, EXIT_REFUSED, EXIT_SUCCESS, EXIT_USAGE, USAGE, run};
use serde_json::Value;

const REQUEST: &str = include_str!("fixtures/trust-worked-vector.json");
const EXACT_GOLDEN: &str = include_str!("fixtures/trust-worked-vector.exact.golden.json");
const INTERVAL_GOLDEN: &str = include_str!("fixtures/trust-worked-vector.interval64.golden.json");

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

fn request_with(edit: impl Fn(&mut Value)) -> String {
    let mut request: Value = serde_json::from_str(REQUEST).unwrap();
    edit(&mut request);
    serde_json::to_string(&request).unwrap()
}

#[test]
fn the_worked_vector_prints_the_specified_opinion_in_exact_arithmetic() {
    let run = cli(&["trust", "--input", "-", "--exact", "--explain"], REQUEST);
    assert_eq!(run.code, EXIT_SUCCESS, "{}", run.stderr);
    assert_eq!(run.stdout, EXACT_GOLDEN);
    // The golden output holds the §9 values: E = 9/16, M = 2/3 (down), U = 3/4, g_R = 1/6.
    let output: Value = serde_json::from_str(&run.stdout).unwrap();
    let t = &output["opinions"][0];
    assert_eq!(t["target"], "T");
    assert_eq!(t["values"]["expected"], "0.5625");
    assert_eq!(t["values"]["evidence"], "0.6666");
    assert_eq!(t["values"]["uncertainty"], "0.7500");
    assert_eq!(t["values"]["favourable"], "0.5000");
    assert_eq!(t["values"]["unfavourable"], "0.1667");
    assert_eq!(output["explanations"][0]["referees"][0]["member"], "R");
    assert_eq!(
        output["explanations"][0]["referees"][0]["referee_weight"],
        "0.1666"
    );
    assert_eq!(output["opinions"][2]["abstentions"][0], "target-unknown");
    assert!(output["explanations"][2].is_null());
}

#[test]
fn the_default_arithmetic_is_interval64_and_rounds_toward_less_trust() {
    let run = cli(&["trust", "--explain", "--input", "-"], REQUEST);
    assert_eq!(run.code, EXIT_SUCCESS, "{}", run.stderr);
    assert_eq!(run.stdout, INTERVAL_GOLDEN);
    let output: Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(output["arithmetic"], "interval64");
    let values = &output["opinions"][0]["values"];
    assert_eq!(values["expected"], "0.5624");
    assert_eq!(values["uncertainty"], "0.7501");
    // Without --explain there is no explanations field at all.
    let plain = cli(&["trust", "--input", "-"], REQUEST);
    let output: Value = serde_json::from_str(&plain.stdout).unwrap();
    assert!(output.get("explanations").is_none());
}

#[test]
fn an_inadmissible_parameter_set_is_a_refusal() {
    for (edit, message) in [
        (
            request_with(|request| request["parameters"]["lower_tail"] = "1/4".into()),
            "refused: trust parameter set refused: lower_tail 1/4 is neither 1/20 nor 1/10\n",
        ),
        (
            request_with(|request| {
                request["parameters"]["class_weights"]["hearsay"] = "1".into();
                request["parameters"]["class_weights"]["vouch"] = "1/2".into();
            }),
            "refused: trust parameter set refused: class weight Hearsay 1 exceeds the stronger \
             class Vouch 1/2\n",
        ),
        (
            request_with(|request| request["parameters"]["decimal_places"] = 12.into()),
            "refused: trust parameter set refused: decimal_places 12 is outside 2..=9\n",
        ),
        (
            request_with(|request| request["parameters"]["restart"] = "1".into()),
            "refused: trust parameter set refused: trust chain input refused: restart 1 is \
             outside (0, 1)\n",
        ),
    ] {
        let run = cli(&["trust", "--input", "-"], &edit);
        assert_eq!(run.code, EXIT_REFUSED);
        assert_eq!(run.stdout, "");
        assert_eq!(run.stderr, message);
    }
    // The clip cap below the viewer's restart mass is the seed-dependent bound of §3.
    let low_cap = request_with(|request| request["parameters"]["clip_cap"] = "1/4".into());
    let run = cli(&["trust", "--input", "-"], &low_cap);
    assert_eq!(run.code, EXIT_REFUSED);
    assert!(run.stderr.contains("below seed"), "{}", run.stderr);
    // So is an inconsistent population.
    let unknown_viewer = request_with(|request| request["view"]["viewer"] = "stranger".into());
    let run = cli(&["trust", "--input", "-"], &unknown_viewer);
    assert_eq!(run.code, EXIT_REFUSED);
    assert_eq!(
        run.stderr,
        "refused: trust input refused: viewer stranger is not a member\n"
    );
}

#[test]
fn a_resource_ceiling_answers_every_target_with_an_abstention() {
    let tight = request_with(|request| request["parameters"]["ceilings"]["atoms"] = 3.into());
    let run = cli(&["trust", "--input", "-"], &tight);
    assert_eq!(run.code, EXIT_SUCCESS, "{}", run.stderr);
    let output: Value = serde_json::from_str(&run.stdout).unwrap();
    assert!(output["exclusions"].is_null());
    for opinion in output["opinions"].as_array().unwrap() {
        assert_eq!(opinion["abstentions"][0], "resource-budget-exceeded");
        assert!(opinion["values"].is_null());
    }
}

#[test]
fn malformed_requests_and_arguments_fail_with_their_own_exit_codes() {
    let unknown_field = request_with(|request| request["shadow"] = 1.into());
    let run = cli(&["trust", "--input", "-"], &unknown_field);
    assert_eq!(run.code, EXIT_FAULT);
    assert!(
        run.stderr
            .starts_with("error: stdin: unknown field `shadow`"),
        "{}",
        run.stderr
    );
    let bad_class = request_with(|request| {
        request["evidence"]["atoms"][0]["class"] = "reinstate".into();
    });
    assert_eq!(cli(&["trust", "--input", "-"], &bad_class).code, EXIT_FAULT);

    for (line, expected) in [
        (vec!["trust"], "missing required flag --input"),
        (
            vec!["trust", "--input", "-", "--exact", "--exact"],
            "flag --exact given more than once",
        ),
        (
            vec!["trust", "--input", "-", "--exact=yes"],
            "unknown flag --exact",
        ),
        (
            vec!["attribute", "--artifact", "-", "--explain"],
            "unknown flag --explain",
        ),
        (
            vec!["trust", "--input", "--exact"],
            "flag --input requires a value",
        ),
    ] {
        let run = cli(&line, REQUEST);
        assert_eq!(run.code, EXIT_USAGE, "{line:?}");
        assert_eq!(
            run.stderr,
            format!("usage error: {expected}\n{USAGE}"),
            "{line:?}"
        );
    }
    assert!(USAGE.contains("ratahq-cli trust --input <file> [--exact] [--explain]"));
}
