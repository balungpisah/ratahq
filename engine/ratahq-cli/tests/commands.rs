//! End-to-end command tests. They call the library directly rather than spawning the
//! binary, and assert exact values on tiny fixtures: a three-subject roster and snapshot,
//! and a hand-built execution artifact mirroring the engine's own execution fixture.
#![allow(clippy::unwrap_used)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

use pretty_assertions::assert_eq;
use ratahq_cli::{EXIT_FAULT, EXIT_REFUSED, EXIT_SUCCESS, EXIT_USAGE, USAGE, run};
use ratahq_engine::{EngineError, ExecutionArtifact, MechanismManifest, ObservationSnapshot};
use serde_json::{Value, json};

// --------------------------------------------------------------------------
// Harness.
// --------------------------------------------------------------------------

/// One completed run: exit code plus both streams, captured in memory.
struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Run {
    /// The stdout parsed as JSON. Panics if the run did not succeed, so a failing
    /// assertion names the refusal rather than a parse error.
    fn json(&self) -> Value {
        assert_eq!(self.code, EXIT_SUCCESS, "stderr: {}", self.stderr);
        serde_json::from_str(&self.stdout).unwrap()
    }
}

fn cli(args: &[&str]) -> Run {
    cli_with_stdin(args, "")
}

fn cli_with_stdin(args: &[&str], stdin: &str) -> Run {
    let owned: Vec<String> = args.iter().map(|value| (*value).to_owned()).collect();
    let mut input = stdin.as_bytes();
    let mut stdout: Vec<u8> = Vec::new();
    let mut stderr: Vec<u8> = Vec::new();
    let code = run(&owned, &mut input, &mut stdout, &mut stderr);
    Run {
        code,
        stdout: String::from_utf8(stdout).unwrap(),
        stderr: String::from_utf8(stderr).unwrap(),
    }
}

/// A scratch directory unique to one test, cleaned up by [`Fixtures::drop`].
struct Fixtures {
    directory: PathBuf,
}

impl Fixtures {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "ratahq-cli-{}-{label}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).unwrap();
        Self { directory }
    }

    fn write(&self, name: &str, contents: &str) -> String {
        let path = self.directory.join(name);
        fs::write(&path, contents).unwrap();
        path_string(&path)
    }

    fn roster(&self) -> String {
        self.write("roster.json", ROSTER)
    }

    fn snapshot(&self) -> String {
        self.write("snapshot.json", SNAPSHOT)
    }

    fn artifact(&self) -> String {
        self.write("artifact.json", ARTIFACT)
    }

    fn manifest_and_bound_artifact(&self) -> (String, String) {
        let snapshot = self.snapshot();
        let roster = self.roster();
        let built = cli(&["manifest", "--snapshot", &snapshot, "--roster", &roster]);
        assert_eq!(built.code, EXIT_SUCCESS, "stderr: {}", built.stderr);
        let digest = built.json()["mechanism_sha256"]
            .as_str()
            .unwrap()
            .to_owned();
        let manifest = self.write("manifest.json", &built.stdout);
        let mut artifact: ExecutionArtifact = serde_json::from_str(ARTIFACT).unwrap();
        artifact.manifest_sha256 = digest;
        let artifact = self.write(
            "bound-artifact.json",
            &serde_json::to_string_pretty(&artifact).unwrap(),
        );
        (manifest, artifact)
    }
}

impl Drop for Fixtures {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn path_string(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

// --------------------------------------------------------------------------
// Fixtures. Deliberately tiny and hand-written in the engine types' serde forms.
// --------------------------------------------------------------------------

const ROSTER: &str = r#"{
  "operator_principal": "operator-principal",
  "entries": {
    "person-00": "controller-a",
    "person-01": "controller-b",
    "person-02": "controller-b"
  }
}"#;

const SNAPSHOT: &str = r#"{
  "consumer_id": "consumer-00",
  "snapshot_epoch": "epoch-01",
  "subjects": ["person-00", "person-01", "person-02"],
  "anchors": [
    { "subject": "person-00", "raw_weight": "1" },
    { "subject": "person-01", "raw_weight": "1" }
  ],
  "observations": [
    {
      "source": "person-00",
      "target": "person-02",
      "dependency": "review.00.02",
      "affirmative": 3,
      "adverse": 1
    },
    {
      "source": "person-01",
      "target": "person-02",
      "dependency": "review.01.02",
      "affirmative": 1,
      "adverse": 1
    }
  ],
  "display": { "subject_labels": { "person-00": "Anchor Zero" } }
}"#;

/// The digest the artifact binds. It is a well-formed placeholder, exactly as the engine's
/// own execution fixture uses: the artifact boundary requires a canonical digest shape, not
/// a digest this crate can compute.
const ARTIFACT_MANIFEST_DIGEST: &str =
    "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

const ARTIFACT: &str = r#"{
  "schema_version": "ratahq-execution-artifact/1",
  "manifest_sha256": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "publication_state": "quarantined-internal-experiment",
  "production_authorized": false,
  "anchor_vector": {
    "anchor-group:person-00": "1/2",
    "anchor-group:person-01": "1/2"
  },
  "nodes": [
    {
      "subject": "person-02",
      "value": "1/8",
      "atoms": [
        {
          "mass": "1/8",
          "anchor_group": "anchor-group:person-00",
          "hops": [
            {
              "source": "person-00",
              "target": "person-02",
              "influence_principal": "principal:person-00",
              "control_disposition": { "state": "known-independent" },
              "budget_key": "principal:person-00",
              "source_participation_epoch": "participation.person-00",
              "source_person_provenance_epoch": "provenance.person-00",
              "dependency": "review.00.02"
            }
          ]
        }
      ]
    }
  ],
  "sinks": [],
  "principal_budget_sinks": []
}"#;

/// The single trace atom, as it is echoed back inside attribution output.
fn atom_json() -> Value {
    json!({
        "mass": "1/8",
        "anchor_group": "anchor-group:person-00",
        "hops": [{
            "source": "person-00",
            "target": "person-02",
            "influence_principal": "principal:person-00",
            "control_disposition": { "state": "known-independent" },
            "budget_key": "principal:person-00",
            "source_participation_epoch": "participation.person-00",
            "source_person_provenance_epoch": "provenance.person-00",
            "dependency": "review.00.02"
        }]
    })
}

fn binding_json(status: &str, basis: &str, manifest_sha256: &str) -> Value {
    json!({
        "status": status,
        "basis": basis,
        "manifest_sha256": manifest_sha256,
        "manifest_authentication": "not-established-by-standalone-cli"
    })
}

// --------------------------------------------------------------------------
// Happy paths, one per command.
// --------------------------------------------------------------------------

#[test]
fn roster_dispositions_prints_the_exact_disposition_set() {
    let fixtures = Fixtures::new("dispositions");
    let roster = fixtures.roster();
    // person-01 and person-02 share controller-b, so both are under common control;
    // person-00 holds its controller alone and stays independent.
    let run = cli(&[
        "roster-dispositions",
        "--roster",
        &roster,
        "--subjects",
        "person-02,person-00,person-01",
    ]);
    assert_eq!(
        run.json(),
        json!({
            "operator_principal": "operator-principal",
            "subjects": [
                {
                    "subject": "person-00",
                    "disposition": { "state": "known-independent" },
                    "influence_principal": "principal:person-00",
                    "budget_key": "principal:person-00",
                    "budget_class": "human"
                },
                {
                    "subject": "person-01",
                    "disposition": {
                        "state": "known-common-control",
                        "control_group": "control-group:operator-principal:controller-b"
                    },
                    "influence_principal": "principal:person-01",
                    "budget_key": "control-group:operator-principal:controller-b",
                    "budget_class": "common-control"
                },
                {
                    "subject": "person-02",
                    "disposition": {
                        "state": "known-common-control",
                        "control_group": "control-group:operator-principal:controller-b"
                    },
                    "influence_principal": "principal:person-02",
                    "budget_key": "control-group:operator-principal:controller-b",
                    "budget_class": "common-control"
                }
            ]
        })
    );
    assert!(run.stderr.is_empty());
}

#[test]
fn manifest_prints_the_engine_manifest_with_a_self_consistent_digest() {
    let fixtures = Fixtures::new("manifest");
    let (snapshot, roster) = (fixtures.snapshot(), fixtures.roster());
    let run = cli(&["manifest", "--snapshot", &snapshot, "--roster", &roster]);
    let printed = run.json();

    let mechanism = &printed["mechanism"];
    assert_eq!(mechanism["schema_version"], "ratahq-mechanism-manifest/1");
    assert_eq!(mechanism["consumer_id"], "consumer-00");
    assert_eq!(mechanism["snapshot_epoch"], "epoch-01");
    assert_eq!(mechanism["execution_authorization"], "withheld");
    // The 3:1 observation is support; the 1:1 observation is a counted tie exclusion.
    assert_eq!(mechanism["edges"].as_array().unwrap().len(), 1);
    assert_eq!(
        mechanism["edges"][0]["edge_id"],
        "edge:person-00:person-02:review.00.02"
    );
    assert_eq!(mechanism["edges"][0]["affirmative_strength"], "3/4");
    assert_eq!(mechanism["edges"][0]["budget_key"], "principal:person-00");
    assert_eq!(
        mechanism["exclusions"],
        json!({
            "canonical_observations": 2,
            "admitted": 1,
            "excluded_adverse_majority": 0,
            "excluded_tied": 1,
            "excluded_total": 1,
            "excluded": [{
                "observation": {
                    "source": "person-01",
                    "target": "person-02",
                    "dependency": "review.01.02",
                    "affirmative": 1,
                    "adverse": 1
                },
                "reason": "tied-not-support"
            }]
        })
    );
    assert_eq!(
        mechanism["anchors"],
        json!([
            {
                "subject": "person-00",
                "anchor_group": "anchor-group:person-00",
                "dependency_id": "anchor-dependency:person-00",
                "raw_weight": "1"
            },
            {
                "subject": "person-01",
                "anchor_group": "anchor-group:person-01",
                "dependency_id": "anchor-dependency:person-01",
                "raw_weight": "1"
            }
        ])
    );
    // Display metadata is carried outside the digested mechanism content.
    assert_eq!(
        printed["display"],
        json!({ "subject_labels": { "person-00": "Anchor Zero" } })
    );
    // The printed manifest verifies against its own bytes.
    let parsed: MechanismManifest = serde_json::from_str(&run.stdout).unwrap();
    parsed.verify_digest().unwrap();
}

#[test]
fn attribute_prints_exact_bookkeeping_with_explicit_binding_scope() {
    let fixtures = Fixtures::new("attribute");
    let (manifest, artifact) = fixtures.manifest_and_bound_artifact();
    let run = cli(&[
        "attribute",
        "--artifact",
        &artifact,
        "--manifest",
        &manifest,
    ]);
    let digest = run.json()["manifest_binding"]["manifest_sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        run.json(),
        json!({
            "manifest_binding": binding_json("verified", "supplied-manifest", &digest),
            "publication_state": "quarantined-internal-experiment",
            "production_authorized": false,
            "attribution": {
                "manifest_sha256": digest,
                "subjects": {
                    "person-02": {
                        "value": "1/8",
                        "contributions": {
                            "anchor-group:person-00": {
                                "total": "1/8",
                                "atoms": [atom_json()]
                            }
                        }
                    }
                },
                "sinks": {}
            }
        })
    );
}

#[test]
fn scores_prints_exact_bookkeeping_with_explicit_binding_scope() {
    let fixtures = Fixtures::new("scores");
    let (manifest, artifact) = fixtures.manifest_and_bound_artifact();
    let run = cli(&["scores", "--artifact", &artifact, "--manifest", &manifest]);
    let digest = run.json()["manifest_binding"]["manifest_sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    // 1/8 of mass divided by the 1/2 normalized restart weight is exactly 1/4.
    assert_eq!(
        run.json(),
        json!({
            "manifest_binding": binding_json("verified", "supplied-manifest", &digest),
            "publication_state": "quarantined-internal-experiment",
            "production_authorized": false,
            "scores": {
                "manifest_sha256": digest,
                "anchor_vector": {
                    "anchor-group:person-00": "1/2",
                    "anchor-group:person-01": "1/2"
                },
                "scores": {
                    "person-02": {
                        "anchor-group:person-00": "1/4",
                        "anchor-group:person-01": "0"
                    }
                },
                "group_mass": {
                    "person-02": {
                        "anchor-group:person-00": "1/8",
                        "anchor-group:person-01": "0"
                    }
                }
            }
        })
    );
}

#[test]
fn standalone_artifact_bookkeeping_is_machine_readably_unverified() {
    let fixtures = Fixtures::new("standalone-unverified");
    let artifact = fixtures.artifact();
    for (command, output_key) in [("attribute", "attribution"), ("scores", "scores")] {
        let run = cli(&[command, "--artifact", &artifact]);
        let output = run.json();
        assert_eq!(
            output["manifest_binding"],
            binding_json(
                "unverified",
                "standalone-structural-validation-only",
                ARTIFACT_MANIFEST_DIGEST
            ),
            "{command}"
        );
        assert_eq!(
            output["publication_state"], "quarantined-internal-experiment",
            "{command}"
        );
        assert_eq!(output["production_authorized"], false, "{command}");
        assert_eq!(
            output[output_key]["manifest_sha256"], ARTIFACT_MANIFEST_DIGEST,
            "{command}"
        );
    }
}

#[test]
fn remediation_math_01c_forged_normalized_weights_are_never_reported_as_verified() {
    let fixtures = Fixtures::new("forged-weights");
    let (manifest, artifact) = fixtures.manifest_and_bound_artifact();
    let mut forged: Value = serde_json::from_str(&fs::read_to_string(&artifact).unwrap()).unwrap();
    forged["anchor_vector"]["anchor-group:person-00"] = json!("9/10");
    forged["anchor_vector"]["anchor-group:person-01"] = json!("1/10");
    let forged = fixtures.write(
        "forged-weights.json",
        &serde_json::to_string_pretty(&forged).unwrap(),
    );

    for command in ["attribute", "scores"] {
        let standalone = cli(&[command, "--artifact", &forged]);
        assert_eq!(
            standalone.json()["manifest_binding"]["status"],
            "unverified",
            "{command}"
        );

        let checked = cli(&[command, "--artifact", &forged, "--manifest", &manifest]);
        assert_eq!(checked.code, EXIT_REFUSED, "{command}");
        assert_eq!(checked.stdout, "", "{command}");
        assert_eq!(
            checked.stderr,
            format!(
                "refused: {}\n",
                EngineError::ArtifactRefused {
                    reason:
                        "artifact anchor vector weights do not match the manifest's normalized restart weights"
                            .to_owned()
                }
            ),
            "{command}"
        );
    }
}

#[test]
fn supplied_manifest_digest_mismatch_refuses_without_bookkeeping_output() {
    let fixtures = Fixtures::new("binding-digest-mismatch");
    let (manifest, _) = fixtures.manifest_and_bound_artifact();
    let artifact = fixtures.artifact();
    let checked_manifest: MechanismManifest =
        serde_json::from_str(&fs::read_to_string(&manifest).unwrap()).unwrap();
    let expected = EngineError::ArtifactRefused {
        reason: format!(
            "artifact binds manifest {ARTIFACT_MANIFEST_DIGEST} but was checked against {}",
            checked_manifest.mechanism_sha256
        ),
    };

    for command in ["attribute", "scores"] {
        let run = cli(&[command, "--artifact", &artifact, "--manifest", &manifest]);
        assert_eq!(run.code, EXIT_REFUSED, "{command}");
        assert_eq!(run.stdout, "", "{command}");
        assert_eq!(run.stderr, format!("refused: {expected}\n"), "{command}");
    }
}

#[test]
fn revoke_prints_the_snapshot_with_only_the_designation_removed() {
    let fixtures = Fixtures::new("revoke");
    let snapshot = fixtures.snapshot();
    let run = cli(&["revoke", "--snapshot", &snapshot, "--subject", "person-00"]);
    let printed = run.json();
    let original: Value = serde_json::from_str(SNAPSHOT).unwrap();

    assert_eq!(
        printed["anchors"],
        json!([{ "subject": "person-01", "raw_weight": "1" }])
    );
    // The population, the observations and the display annex are carried through verbatim:
    // revocation withdraws a designation, it does not delete a person.
    for field in [
        "consumer_id",
        "snapshot_epoch",
        "subjects",
        "observations",
        "display",
    ] {
        assert_eq!(printed[field], original[field], "{field}");
    }
    // What is printed is a snapshot the tool can read back.
    let _: ObservationSnapshot = serde_json::from_str(&run.stdout).unwrap();
}

#[test]
fn residue_reports_a_group_that_survives_nowhere() {
    let fixtures = Fixtures::new("residue-clean");
    let (snapshot, roster) = (fixtures.snapshot(), fixtures.roster());
    // Revoke person-01's designation and build the revoked world's manifest.
    let revoked = cli(&["revoke", "--snapshot", &snapshot, "--subject", "person-01"]);
    let revoked_snapshot = fixtures.write("revoked-snapshot.json", &revoked.json().to_string());
    let built = cli(&[
        "manifest",
        "--snapshot",
        &revoked_snapshot,
        "--roster",
        &roster,
    ]);
    let manifest = fixtures.write("revoked-manifest.json", &built.stdout);
    let digest = built.json()["mechanism_sha256"].clone();

    // An artifact executed from that manifest: person-00 is the only anchor, and the
    // ex-anchor person-01 is still an ordinary subject with a (zero) terminal.
    let mut artifact: Value = serde_json::from_str(ARTIFACT).unwrap();
    artifact["manifest_sha256"] = digest;
    artifact["anchor_vector"] = json!({ "anchor-group:person-00": "1" });
    artifact["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "subject": "person-01", "value": "0", "atoms": [] }));
    let artifact = fixtures.write("revoked-artifact.json", &artifact.to_string());

    // It binds to the revoked manifest, so it is a genuine revoked-world artifact ...
    let bound = cli(&[
        "attribute",
        "--artifact",
        &artifact,
        "--manifest",
        &manifest,
    ]);
    assert_eq!(bound.json()["manifest_binding"]["status"], "verified");

    // ... and the revoked group survives nowhere in it.
    let run = cli(&[
        "residue",
        "--artifact",
        &artifact,
        "--group",
        "anchor-group:person-01",
    ]);
    assert_eq!(run.json(), json!({ "residue_free": true }));
    assert_eq!(run.stdout, "{\n  \"residue_free\": true\n}\n");

    // The same audit is not vacuous: before the revocation the group was still there.
    let before = fixtures.artifact();
    let unrevoked = cli(&[
        "residue",
        "--artifact",
        &before,
        "--group",
        "anchor-group:person-01",
    ]);
    assert_eq!(unrevoked.code, EXIT_REFUSED);
}

#[test]
fn residue_refuses_a_group_the_artifact_never_heard_of() {
    let fixtures = Fixtures::new("residue-unknown");
    let artifact = fixtures.artifact();
    for group in [
        "anchor-group:person-09",
        "anchor-group:person-0",
        "person-02",
    ] {
        let run = cli(&["residue", "--artifact", &artifact, "--group", group]);
        assert_eq!(run.code, EXIT_REFUSED, "{group}");
        assert_eq!(run.stdout, "", "{group}");
        assert_eq!(
            run.stderr,
            format!(
                "refused: {}\n",
                EngineError::UnknownAnchorGroup {
                    group: group.to_owned()
                }
            ),
            "{group}"
        );
    }
}

#[test]
fn verify_manifest_refuses_forged_content_behind_a_resealed_digest() {
    let fixtures = Fixtures::new("verify-forged");
    let (snapshot, roster) = (fixtures.snapshot(), fixtures.roster());
    let built = cli(&["manifest", "--snapshot", &snapshot, "--roster", &roster]);
    let mut manifest: MechanismManifest = serde_json::from_str(&built.stdout).unwrap();
    manifest.mechanism.edges[0].affirmative_strength = "1".parse().unwrap();
    manifest.mechanism_sha256 =
        ratahq_canonical::sha256_digest(&manifest.mechanism_bytes().unwrap());
    manifest.verify_digest().unwrap();
    let path = fixtures.write(
        "forged.json",
        &serde_json::to_string_pretty(&manifest).unwrap(),
    );
    let run = cli(&["verify-manifest", "--manifest", &path]);
    assert_eq!(run.code, EXIT_REFUSED);
    assert_eq!(run.stdout, "");
    assert!(
        run.stderr
            .starts_with("refused: manifest content refused: "),
        "{}",
        run.stderr
    );
}

#[test]
fn verify_manifest_reports_the_digest_it_recomputed() {
    let fixtures = Fixtures::new("verify");
    let (snapshot, roster) = (fixtures.snapshot(), fixtures.roster());
    let built = cli(&["manifest", "--snapshot", &snapshot, "--roster", &roster]);
    assert_eq!(built.code, EXIT_SUCCESS);
    let manifest_path = fixtures.write("manifest.json", &built.stdout);

    let run = cli(&["verify-manifest", "--manifest", &manifest_path]);
    let declared = built.json()["mechanism_sha256"].clone();
    assert_eq!(run.json(), json!({ "mechanism_sha256": declared }));
}

#[test]
fn help_and_no_arguments_both_print_the_usage_text() {
    let empty = cli(&[]);
    assert_eq!(empty.code, EXIT_SUCCESS);
    assert_eq!(empty.stdout, USAGE);
    let helped = cli(&["help"]);
    assert_eq!(helped.code, EXIT_SUCCESS);
    assert_eq!(helped.stdout, USAGE);
    for command in [
        "roster-dispositions",
        "manifest",
        "attribute",
        "scores",
        "revoke",
        "residue",
        "verify-manifest",
    ] {
        assert!(USAGE.contains(command), "usage omits {command}");
    }
    assert!(
        helped
            .stdout
            .contains("attribute --artifact <file> [--manifest <file>]")
    );
    assert!(
        helped
            .stdout
            .contains("scores --artifact <file> [--manifest <file>]")
    );
    assert!(helped.stdout.contains("`unverified` without"));
    assert!(
        helped
            .stdout
            .contains("`verified` only after engine binding verification")
    );
    assert!(
        helped
            .stdout
            .contains("does not authenticate manifest custody or provenance")
    );
}

#[test]
fn output_is_pretty_printed_json_followed_by_one_newline() {
    let fixtures = Fixtures::new("pretty");
    let artifact = fixtures.artifact();
    let run = cli(&["attribute", "--artifact", &artifact]);
    assert!(run.stdout.starts_with("{\n  \""), "{}", run.stdout);
    assert!(run.stdout.ends_with("}\n"));
    assert!(!run.stdout.ends_with("}\n\n"));
}

// --------------------------------------------------------------------------
// stdin.
// --------------------------------------------------------------------------

#[test]
fn a_dash_reads_that_input_from_stdin() {
    let run = cli_with_stdin(&["attribute", "--artifact", "-"], ARTIFACT);
    let output = run.json();
    assert_eq!(
        output["manifest_binding"],
        binding_json(
            "unverified",
            "standalone-structural-validation-only",
            ARTIFACT_MANIFEST_DIGEST
        )
    );
    assert_eq!(
        output["attribution"]["manifest_sha256"],
        ARTIFACT_MANIFEST_DIGEST
    );
}

#[test]
fn one_of_two_inputs_may_come_from_stdin() {
    let fixtures = Fixtures::new("stdin-mixed");
    let roster = fixtures.roster();
    let run = cli_with_stdin(
        &["manifest", "--snapshot", "-", "--roster", &roster],
        SNAPSHOT,
    );
    assert_eq!(run.json()["mechanism"]["consumer_id"], "consumer-00");
}

#[test]
fn two_stdin_inputs_are_a_usage_error() {
    let run = cli_with_stdin(&["manifest", "--snapshot", "-", "--roster", "-"], SNAPSHOT);
    assert_eq!(run.code, EXIT_USAGE);
    assert!(
        run.stderr
            .starts_with("usage error: at most one input may be read from stdin\n"),
        "{}",
        run.stderr
    );
}

// --------------------------------------------------------------------------
// Exit code 2: usage errors.
// --------------------------------------------------------------------------

#[test]
fn usage_errors_exit_two_and_print_the_usage_text() {
    let fixtures = Fixtures::new("usage");
    let roster = fixtures.roster();
    let cases: Vec<(Vec<&str>, &str)> = vec![
        (vec!["propagate"], "unknown command propagate"),
        (
            vec!["attribute", "--artefact", "x.json"],
            "unknown flag --artefact",
        ),
        (
            vec!["attribute", "--artifact"],
            "flag --artifact requires a value",
        ),
        (
            vec!["roster-dispositions", "--roster", &roster],
            "missing required flag --subjects",
        ),
        (
            vec!["attribute", "--artifact", "a.json", "--artifact", "b.json"],
            "flag --artifact given more than once",
        ),
        (
            vec!["attribute", "artifact.json"],
            "unexpected argument artifact.json",
        ),
        (vec!["help", "me"], "help takes no arguments: me"),
    ];
    for (line, expected) in cases {
        let run = cli(&line);
        assert_eq!(run.code, EXIT_USAGE, "{line:?}");
        assert_eq!(run.stdout, "", "{line:?}");
        assert_eq!(
            run.stderr,
            format!("usage error: {expected}\n{USAGE}"),
            "{line:?}"
        );
    }
}

// --------------------------------------------------------------------------
// Exit code 1: engine refusals, printed verbatim.
// --------------------------------------------------------------------------

/// Every refusal path prints exactly the engine error's own `Display`, unrephrased.
#[test]
fn refusals_exit_one_and_match_the_engine_error_display_exactly() {
    let fixtures = Fixtures::new("refusals");
    let (snapshot, roster, artifact) =
        (fixtures.snapshot(), fixtures.roster(), fixtures.artifact());
    let partial_roster = fixtures.write(
        "partial-roster.json",
        r#"{"operator_principal":"operator-principal","entries":{"person-00":"controller-a"}}"#,
    );

    let cases: Vec<(Vec<&str>, EngineError)> = vec![
        (
            // Revoking a subject that holds no designation is never silently idempotent.
            vec!["revoke", "--snapshot", &snapshot, "--subject", "person-02"],
            EngineError::SubjectNotDesignatedAnchor {
                subject: "person-02".to_owned(),
            },
        ),
        (
            // An incomplete roster refuses the whole manifest, naming the missing subject.
            vec![
                "manifest",
                "--snapshot",
                &snapshot,
                "--roster",
                &partial_roster,
            ],
            EngineError::RosterIncomplete {
                subject: "person-01".to_owned(),
                reason_class: "first-party-roster-entry-absent",
            },
        ),
        (
            vec![
                "roster-dispositions",
                "--roster",
                &roster,
                "--subjects",
                "person-00,ghost",
            ],
            EngineError::RosterIncomplete {
                subject: "ghost".to_owned(),
                reason_class: "first-party-roster-entry-absent",
            },
        ),
        (
            // A group still named by the anchor vector is residue, not a warning.
            vec![
                "residue",
                "--artifact",
                &artifact,
                "--group",
                "anchor-group:person-01",
            ],
            EngineError::RevocationResidue {
                group: "anchor-group:person-01".to_owned(),
                location: "the anchor vector".to_owned(),
            },
        ),
        (
            vec!["revoke", "--snapshot", &snapshot, "--subject", "-bad-id"],
            EngineError::InvalidIdentifier {
                field: "subject_id",
                reason: "must start and end with an alphanumeric character".to_owned(),
            },
        ),
    ];
    for (line, error) in cases {
        let run = cli(&line);
        assert_eq!(run.code, EXIT_REFUSED, "{line:?}");
        assert_eq!(run.stdout, "", "{line:?}");
        assert_eq!(run.stderr, format!("refused: {error}\n"), "{line:?}");
    }
}

#[test]
fn revoking_the_last_anchor_refuses() {
    let fixtures = Fixtures::new("last-anchor");
    let snapshot = fixtures.snapshot();
    let once = cli(&["revoke", "--snapshot", &snapshot, "--subject", "person-00"]);
    let single_anchor = fixtures.write("revoked-once.json", &once.stdout);
    let run = cli(&[
        "revoke",
        "--snapshot",
        &single_anchor,
        "--subject",
        "person-01",
    ]);
    assert_eq!(run.code, EXIT_REFUSED);
    assert_eq!(
        run.stderr,
        format!(
            "refused: {}\n",
            EngineError::LastAnchorRevocation {
                subject: "person-01".to_owned()
            }
        )
    );
}

#[test]
fn a_tampered_manifest_digest_refuses() {
    let fixtures = Fixtures::new("tampered");
    let (snapshot, roster) = (fixtures.snapshot(), fixtures.roster());
    let built = cli(&["manifest", "--snapshot", &snapshot, "--roster", &roster]);
    let mut manifest: MechanismManifest = serde_json::from_str(&built.stdout).unwrap();
    let recomputed = manifest.mechanism_sha256.clone();
    let declared = format!("sha256:{}", "b".repeat(64));
    manifest.mechanism_sha256 = declared.clone();
    let path = fixtures.write(
        "tampered.json",
        &serde_json::to_string_pretty(&manifest).unwrap(),
    );

    let run = cli(&["verify-manifest", "--manifest", &path]);
    assert_eq!(run.code, EXIT_REFUSED);
    assert_eq!(
        run.stderr,
        format!(
            "refused: {}\n",
            EngineError::ManifestDigestMismatch {
                declared,
                recomputed,
            }
        )
    );
}

#[test]
fn an_artifact_claiming_production_authority_refuses() {
    let fixtures = Fixtures::new("authorized");
    let mut artifact: ExecutionArtifact = serde_json::from_str(ARTIFACT).unwrap();
    artifact.production_authorized = true;
    let path = fixtures.write(
        "authorized.json",
        &serde_json::to_string_pretty(&artifact).unwrap(),
    );
    for command in ["attribute", "scores"] {
        let run = cli(&[command, "--artifact", &path]);
        assert_eq!(run.code, EXIT_REFUSED, "{command}");
        assert_eq!(
            run.stderr,
            format!(
                "refused: {}\n",
                EngineError::ArtifactRefused {
                    reason: "artifact claims production authority".to_owned(),
                }
            ),
            "{command}"
        );
    }
}

// --------------------------------------------------------------------------
// Exit code 3: I/O and parse faults.
// --------------------------------------------------------------------------

#[test]
fn a_missing_file_exits_three() {
    let fixtures = Fixtures::new("missing");
    let path = path_string(&fixtures.directory.join("absent.json"));
    let run = cli(&["attribute", "--artifact", &path]);
    assert_eq!(run.code, EXIT_FAULT);
    assert_eq!(run.stdout, "");
    assert!(
        run.stderr.starts_with(&format!("error: {path}: ")),
        "{}",
        run.stderr
    );
}

#[test]
fn malformed_json_exits_three() {
    let fixtures = Fixtures::new("malformed");
    let path = fixtures.write("broken.json", "{ not json");
    let run = cli(&["attribute", "--artifact", &path]);
    assert_eq!(run.code, EXIT_FAULT);
    assert!(
        run.stderr.starts_with(&format!("error: {path}: ")),
        "{}",
        run.stderr
    );
}

#[test]
fn json_that_is_not_the_expected_engine_type_exits_three() {
    let fixtures = Fixtures::new("wrong-type");
    // A well-formed roster is not a well-formed artifact.
    let path = fixtures.write("roster-as-artifact.json", ROSTER);
    let run = cli(&["attribute", "--artifact", &path]);
    assert_eq!(run.code, EXIT_FAULT);
    assert!(run.stderr.starts_with("error: "), "{}", run.stderr);
}

#[test]
fn malformed_stdin_exits_three_and_names_stdin() {
    let run = cli_with_stdin(&["scores", "--artifact", "-"], "[]");
    assert_eq!(run.code, EXIT_FAULT);
    assert!(run.stderr.starts_with("error: stdin: "), "{}", run.stderr);
}
