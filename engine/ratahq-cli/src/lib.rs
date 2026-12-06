//! The offline operator tool for the RataHQ first-party engine.
//!
//! This crate is a file adapter and nothing else. It reads JSON files (or stdin), calls the
//! decided algorithms of [`ratahq_engine`], and writes their serde forms back out. Artifact
//! bookkeeping remains intact under an `attribution` or `scores` field; the adapter adds an
//! explicit manifest-binding disposition and the artifact's quarantine facts. Engine refusals
//! are passed through verbatim rather than rephrased.
//!
//! What this tool is not:
//!
//! - it grants no authority. Nothing here designates an anchor, admits evidence, or
//!   authorizes execution; a manifest it prints still carries
//!   `execution_authorization: withheld`, exactly as the engine emits it;
//! - it executes no mechanism manifest. An `ExecutionArtifact` is an input to be read, never
//!   an output. `trust` evaluates the evidence-flow computation of
//!   `docs/plans/2026-11-10-trust-math-v2.md` over one self-contained request document and
//!   prints the result; it publishes nothing and stores nothing;
//! - it is not the storage or service layer. Persistence lives in `ratahq-store` /
//!   `ratahq-store-postgres` and the network surface in `ratahq-api`; this tool touches
//!   neither, so local manifest custody or authenticity is not established by this CLI.
//!
//! Everything is fail-closed, including argument handling: an unknown command, an unknown
//! flag, a flag given twice, a flag missing its value, or two inputs both asking to read
//! stdin all refuse rather than being guessed at. A switch (a flag without a value) is
//! accepted only by the commands that list it, at most once and never with `=value`.
//!
//! Exit codes: `0` success, `1` an engine refusal (`refused: <engine message>` on stderr),
//! `2` a usage error (`usage error: <message>` on stderr, followed by the usage text), and
//! `3` an I/O or JSON failure (`error: <message>` on stderr).

use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
};

use ratahq_engine::{
    AnchorRelativeScores, AttributionSet, ControlDispositionSet, EngineError, ExecutionArtifact,
    FirstPartyControlRoster, MechanismManifest, ObservationSnapshot, Rational, SubjectId,
    TrustError, anchor_relative_scores, attribute, revoke_anchor,
    trust::{
        advisor::{TrustParameterProposal, analyze_area_health, evaluate_parameter_proposal},
        number::Interval64,
        parameters::TrustParameterSet,
        request::{AreaRequest, Arithmetic, assess},
        simulate::{default_trust_parameter_set, run_adversarial_suite},
    },
    verify_residue_free,
};
use serde::{Serialize, de::DeserializeOwned};

mod commands;
use commands::Command;

type Flags = BTreeMap<&'static str, String>;

pub const EXIT_SUCCESS: i32 = 0;
pub const EXIT_REFUSED: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_FAULT: i32 = 3;

/// Referees listed per target by `trust --explain`.
pub const TRUST_EXPLAINED_REFEREES: usize = 10;

/// The operator-facing usage text, printed by `help` and alongside any usage error.
pub const USAGE: &str = "\
ratahq-cli - offline operator tool for the RataHQ first-party engine

It grants no authority: it reads JSON files and prints what the engine computes from
them. Storage and the service surface are separate crates.

usage:
  ratahq-cli roster-dispositions --roster <file> --subjects <comma-list>
  ratahq-cli manifest --snapshot <file> --roster <file>
  ratahq-cli attribute --artifact <file> [--manifest <file>]
  ratahq-cli scores --artifact <file> [--manifest <file>]
  ratahq-cli revoke --snapshot <file> --subject <id>
  ratahq-cli residue --artifact <file> --group <anchor-group>
  ratahq-cli verify-manifest --manifest <file>
  ratahq-cli trust --input <file> [--exact] [--explain]
  ratahq-cli trust-health --input <file>
  ratahq-cli trust-simulate [--params <file>]
  ratahq-cli trust-shadow-diff --input <file> --proposal <file>
  ratahq-cli help

commands:
  roster-dispositions  derive control dispositions for exactly the named subjects
  manifest             build the mechanism manifest for a snapshot under a roster
  attribute            decompose terminals; optionally verify against a supplied manifest
  scores               report scores; optionally verify against a supplied manifest
  revoke               withdraw one anchor designation, printing the revoked snapshot
  residue              audit an executed artifact for traces of a revoked anchor group;
                       a group naming no subject the artifact knows is refused
  verify-manifest      recompute a manifest's digest, compare it to the declared one,
                       and check its content against the engine's construction rules
  trust                assess the request's targets in one area from one view: opinions
                       (published decimals or typed abstentions), with --explain the top
                       10 referees per target; --exact computes in exact rationals instead
                       of the production Interval64 enclosures. An inadmissible parameter
                       set is a refusal (exit 1)
  trust-health         emit a PII-free AreaHealthSnapshot JSON (graph summary, chain sinks,
                       fairness metrics, and adversarial baseline) for one area request
  trust-simulate       run the 6-scenario adversarial and fairness simulation suite against
                       a parameter set (defaults to ratahq-trust-defaults/1 when --params
                       is omitted)
  trust-shadow-diff    validate a TrustParameterProposal against an area request and emit a
                       deterministic ShadowDiffReport JSON; refuses on invalid parameters
                       or base_parameter_digest mismatch (exit 1)

Any <file> may be \"-\" to read that input from stdin; at most one input may do so.
Artifact outputs always include `manifest_binding.status`: `unverified` without
`--manifest`, or `verified` only after engine binding verification against the supplied
manifest. The standalone CLI does not authenticate manifest custody or provenance.
Artifact outputs also retain `publication_state` and `production_authorized`; accepted
artifacts remain quarantined internal experiments and cannot claim production authority.
Output is pretty-printed JSON.

exit codes:
  0 success
  1 engine refusal (stderr: refused: <message>)
  2 usage error (stderr: usage error: <message>)
  3 I/O or JSON failure (stderr: error: <message>)
";

/// Why a run did not produce output. Each variant maps to exactly one exit code and one
/// stderr prefix, so the operator-facing vocabulary is fixed in one place.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Failure {
    /// The command line could not be understood. The usage text is printed with it.
    Usage(String),
    /// The engine refused. The string is the engine error's own `Display`, verbatim.
    Refused(String),
    /// An input could not be read or parsed.
    Fault(String),
}

impl From<EngineError> for Failure {
    fn from(error: EngineError) -> Self {
        Self::Refused(error.to_string())
    }
}

impl From<TrustError> for Failure {
    fn from(error: TrustError) -> Self {
        Self::Refused(error.to_string())
    }
}

/// Run one command line. Nothing here touches the process environment, so tests exercise
/// the whole tool in-process rather than by spawning it.
///
/// `args` excludes the program name. `stdin` is read only by an input given as `-`.
pub fn run<R: Read, O: Write, E: Write>(
    args: &[String],
    stdin: &mut R,
    stdout: &mut O,
    stderr: &mut E,
) -> i32 {
    match dispatch(args, stdin) {
        Ok(output) => match stdout.write_all(output.as_bytes()) {
            Ok(()) => EXIT_SUCCESS,
            Err(error) => {
                let _ = writeln!(stderr, "error: {error}");
                EXIT_FAULT
            }
        },
        Err(Failure::Usage(message)) => {
            let _ = writeln!(stderr, "usage error: {message}");
            let _ = write!(stderr, "{USAGE}");
            EXIT_USAGE
        }
        Err(Failure::Refused(message)) => {
            let _ = writeln!(stderr, "refused: {message}");
            EXIT_REFUSED
        }
        Err(Failure::Fault(message)) => {
            let _ = writeln!(stderr, "error: {message}");
            EXIT_FAULT
        }
    }
}

fn dispatch<R: Read>(args: &[String], stdin: &mut R) -> Result<String, Failure> {
    let Some(command) = args.first() else {
        return Ok(USAGE.to_owned());
    };
    let rest = &args[1..];
    let command = Command::parse(command)
        .ok_or_else(|| Failure::Usage(format!("unknown command {command}")))?;
    if command == Command::Help
        && let Some(extra) = rest.first()
    {
        return Err(Failure::Usage(format!("help takes no arguments: {extra}")));
    }
    let (rest, switches) = take_switches(rest, command.switches())?;
    let flags = parse_flags(&rest, command.flags())?;
    let mut inputs = Inputs::new(stdin);
    match command {
        Command::Help => Ok(USAGE.to_owned()),
        Command::RosterDispositions => roster_dispositions(&flags, &mut inputs),
        Command::Manifest => manifest(&flags, &mut inputs),
        Command::Attribute => attribute_command(&flags, &mut inputs),
        Command::Scores => scores(&flags, &mut inputs),
        Command::Revoke => revoke(&flags, &mut inputs),
        Command::Residue => residue(&flags, &mut inputs),
        Command::VerifyManifest => verify_manifest(&flags, &mut inputs),
        Command::Trust => trust(&flags, &switches, &mut inputs),
        Command::TrustHealth => trust_health(&flags, &mut inputs),
        Command::TrustSimulate => trust_simulate(&flags, &mut inputs),
        Command::TrustShadowDiff => trust_shadow_diff(&flags, &mut inputs),
    }
}

// --------------------------------------------------------------------------
// Commands. Each reads its inputs, invokes the applicable engine boundaries, and prints.
// Artifact commands may invoke binding verification before intact bookkeeping derivation.

fn roster_dispositions<R: Read>(
    flags: &Flags,
    inputs: &mut Inputs<'_, R>,
) -> Result<String, Failure> {
    let roster_path = require(flags, "roster")?;
    let subjects = subject_list(require(flags, "subjects")?)?;
    let roster: FirstPartyControlRoster = inputs.read_json(roster_path)?;
    let set: ControlDispositionSet = roster.dispositions(&subjects)?;
    emit(&set)
}

fn manifest<R: Read>(flags: &Flags, inputs: &mut Inputs<'_, R>) -> Result<String, Failure> {
    let snapshot_path = require(flags, "snapshot")?;
    let roster_path = require(flags, "roster")?;
    let snapshot: ObservationSnapshot = inputs.read_json(snapshot_path)?;
    let roster: FirstPartyControlRoster = inputs.read_json(roster_path)?;
    let manifest: MechanismManifest = snapshot.to_mechanism_manifest(&roster)?;
    emit(&manifest)
}

fn attribute_command<R: Read>(
    flags: &Flags,
    inputs: &mut Inputs<'_, R>,
) -> Result<String, Failure> {
    let artifact: ExecutionArtifact = inputs.read_json(require(flags, "artifact")?)?;
    let manifest_binding =
        manifest_binding(&artifact, flags.get("manifest").map(String::as_str), inputs)?;
    let attribution: AttributionSet = attribute(&artifact)?;
    emit(&AttributionOutput {
        manifest_binding,
        publication_state: &artifact.publication_state,
        production_authorized: artifact.production_authorized,
        attribution,
    })
}

fn scores<R: Read>(flags: &Flags, inputs: &mut Inputs<'_, R>) -> Result<String, Failure> {
    let artifact: ExecutionArtifact = inputs.read_json(require(flags, "artifact")?)?;
    let manifest_binding =
        manifest_binding(&artifact, flags.get("manifest").map(String::as_str), inputs)?;
    let scores: AnchorRelativeScores = anchor_relative_scores(&artifact)?;
    emit(&ScoresOutput {
        manifest_binding,
        publication_state: &artifact.publication_state,
        production_authorized: artifact.production_authorized,
        scores,
    })
}

fn revoke<R: Read>(flags: &Flags, inputs: &mut Inputs<'_, R>) -> Result<String, Failure> {
    let snapshot_path = require(flags, "snapshot")?;
    let subject = SubjectId::new(require(flags, "subject")?)?;
    let snapshot: ObservationSnapshot = inputs.read_json(snapshot_path)?;
    let revoked = revoke_anchor(&snapshot, &subject)?;
    emit(&revoked)
}

fn residue<R: Read>(flags: &Flags, inputs: &mut Inputs<'_, R>) -> Result<String, Failure> {
    let artifact_path = require(flags, "artifact")?;
    let group = require(flags, "group")?.to_owned();
    let artifact: ExecutionArtifact = inputs.read_json(artifact_path)?;
    verify_residue_free(&artifact, &group)?;
    emit(&ResidueReport { residue_free: true })
}

fn verify_manifest<R: Read>(flags: &Flags, inputs: &mut Inputs<'_, R>) -> Result<String, Failure> {
    let manifest: MechanismManifest = inputs.read_json(require(flags, "manifest")?)?;
    manifest.verify_digest()?;
    manifest.validate_content()?;
    emit(&DigestReport {
        mechanism_sha256: manifest.mechanism_sha256,
    })
}

fn trust<R: Read>(
    flags: &Flags,
    switches: &[&'static str],
    inputs: &mut Inputs<'_, R>,
) -> Result<String, Failure> {
    let request: AreaRequest = inputs.read_json(require(flags, "input")?)?;
    let explain = switches
        .contains(&"explain")
        .then_some(TRUST_EXPLAINED_REFEREES);
    let assessment = if switches.contains(&"exact") {
        assess::<Rational>(&request, Arithmetic::Exact, explain)?
    } else {
        assess::<Interval64>(&request, Arithmetic::Interval64, explain)?
    };
    emit(&assessment)
}

fn trust_health<R: Read>(flags: &Flags, inputs: &mut Inputs<'_, R>) -> Result<String, Failure> {
    let request: AreaRequest = inputs.read_json(require(flags, "input")?)?;
    let snapshot = analyze_area_health(&request)?;
    emit(&snapshot)
}

fn trust_simulate<R: Read>(flags: &Flags, inputs: &mut Inputs<'_, R>) -> Result<String, Failure> {
    let parameter_set: TrustParameterSet = match flags.get("params") {
        Some(path) => inputs.read_json(path)?,
        None => default_trust_parameter_set(),
    };
    let parameters = parameter_set.validate()?;
    let report = run_adversarial_suite(&parameters)?;
    emit(&report)
}

fn trust_shadow_diff<R: Read>(
    flags: &Flags,
    inputs: &mut Inputs<'_, R>,
) -> Result<String, Failure> {
    let input_path = require(flags, "input")?;
    let proposal_path = require(flags, "proposal")?;
    let request: AreaRequest = inputs.read_json(input_path)?;
    let proposal: TrustParameterProposal = inputs.read_json(proposal_path)?;
    let report = evaluate_parameter_proposal(&request, &proposal)?;
    emit(&report)
}

fn manifest_binding<'artifact, R: Read>(
    artifact: &'artifact ExecutionArtifact,
    manifest_path: Option<&str>,
    inputs: &mut Inputs<'_, R>,
) -> Result<ManifestBindingDisposition<'artifact>, Failure> {
    let (status, basis) = match manifest_path {
        Some(path) => {
            let manifest: MechanismManifest = inputs.read_json(path)?;
            artifact.verify_binding(&manifest)?;
            ("verified", "supplied-manifest")
        }
        None => ("unverified", "standalone-structural-validation-only"),
    };
    Ok(ManifestBindingDisposition {
        status,
        basis,
        manifest_sha256: &artifact.manifest_sha256,
        manifest_authentication: "not-established-by-standalone-cli",
    })
}

/// Machine-readable scope of the binding claim made by an artifact command.
#[derive(Serialize)]
struct ManifestBindingDisposition<'a> {
    status: &'static str,
    basis: &'static str,
    manifest_sha256: &'a str,
    manifest_authentication: &'static str,
}

/// Attribution plus the validation scope and quarantine facts of its source artifact.
#[derive(Serialize)]
struct AttributionOutput<'a> {
    manifest_binding: ManifestBindingDisposition<'a>,
    publication_state: &'a str,
    production_authorized: bool,
    attribution: AttributionSet,
}

/// Scores plus the validation scope and quarantine facts of their source artifact.
#[derive(Serialize)]
struct ScoresOutput<'a> {
    manifest_binding: ManifestBindingDisposition<'a>,
    publication_state: &'a str,
    production_authorized: bool,
    scores: AnchorRelativeScores,
}

/// The `residue` verdict. A refusal is the engine's residue or unknown-group error, never a
/// `false` here: the only honest positive answer is that no trace of a group the artifact
/// knows survives.
#[derive(Serialize)]
struct ResidueReport {
    residue_free: bool,
}

/// The `verify-manifest` verdict: the digest that was recomputed and matched, for content
/// that passed validation.
#[derive(Serialize)]
struct DigestReport {
    mechanism_sha256: String,
}

// --------------------------------------------------------------------------
// Input handling.
// --------------------------------------------------------------------------

/// The tool's input side. It owns the single readable stdin so that two inputs both given
/// as `-` refuse instead of silently handing the second one an exhausted stream.
struct Inputs<'a, R> {
    stdin: &'a mut R,
    stdin_consumed: bool,
}

impl<'a, R: Read> Inputs<'a, R> {
    fn new(stdin: &'a mut R) -> Self {
        Self {
            stdin,
            stdin_consumed: false,
        }
    }

    fn read(&mut self, path: &str) -> Result<String, Failure> {
        if path == "-" {
            if self.stdin_consumed {
                return Err(Failure::Usage(
                    "at most one input may be read from stdin".to_owned(),
                ));
            }
            self.stdin_consumed = true;
            let mut text = String::new();
            return self
                .stdin
                .read_to_string(&mut text)
                .map(|_| text)
                .map_err(|error| Failure::Fault(format!("stdin: {error}")));
        }
        fs::read_to_string(path).map_err(|error| Failure::Fault(format!("{path}: {error}")))
    }

    /// Read one input and parse it as the engine type's own serde form.
    fn read_json<T: DeserializeOwned>(&mut self, path: &str) -> Result<T, Failure> {
        let text = self.read(path)?;
        let label = if path == "-" { "stdin" } else { path };
        serde_json::from_str(&text).map_err(|error| Failure::Fault(format!("{label}: {error}")))
    }
}

/// Split a `--subjects` comma list into canonical subject identifiers. Nothing is trimmed
/// or skipped: an empty or non-canonical element is the engine's own identifier refusal.
fn subject_list(value: &str) -> Result<Vec<SubjectId>, Failure> {
    value
        .split(',')
        .map(|element| SubjectId::new(element).map_err(Failure::from))
        .collect()
}

fn emit<T: Serialize>(value: &T) -> Result<String, Failure> {
    serde_json::to_string_pretty(value)
        .map(|json| format!("{json}\n"))
        .map_err(|error| Failure::Fault(error.to_string()))
}

// --------------------------------------------------------------------------
// Argument parsing. std only: no CLI framework has a decision record here.
// --------------------------------------------------------------------------

/// Parse `--name value` / `--name=value` pairs against the exact flag set a command
/// accepts. Fail-closed throughout: an unknown flag, a bare positional argument, a
/// repeated flag, and a flag whose value is missing (or is itself another flag) all refuse
/// rather than being interpreted.
fn parse_flags(
    args: &[String],
    allowed: &[&'static str],
) -> Result<BTreeMap<&'static str, String>, Failure> {
    let mut found: BTreeMap<&'static str, String> = BTreeMap::new();
    let mut index = 0;
    while index < args.len() {
        let token = args[index].as_str();
        let Some(body) = token.strip_prefix("--") else {
            return Err(Failure::Usage(format!("unexpected argument {token}")));
        };
        let (name, inline) = match body.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (body, None),
        };
        let Some(flag) = allowed.iter().find(|candidate| **candidate == name) else {
            return Err(Failure::Usage(format!("unknown flag --{name}")));
        };
        let value = match inline {
            Some(value) => value,
            None => {
                let Some(next) = args.get(index + 1) else {
                    return Err(Failure::Usage(format!("flag --{name} requires a value")));
                };
                if next.starts_with("--") {
                    return Err(Failure::Usage(format!(
                        "flag --{name} requires a value, found {next}"
                    )));
                }
                index += 1;
                next.clone()
            }
        };
        if found.insert(flag, value).is_some() {
            return Err(Failure::Usage(format!(
                "flag --{name} given more than once"
            )));
        }
        index += 1;
    }
    Ok(found)
}

/// Remove the switches `allowed` from `args`, returning the remaining arguments and the
/// switches found. A repeated switch refuses; anything else is left for [`parse_flags`], so a
/// switch a command does not accept, or one written `--switch=value`, is an unknown flag there.
fn take_switches(
    args: &[String],
    allowed: &'static [&'static str],
) -> Result<(Vec<String>, Vec<&'static str>), Failure> {
    let mut rest = Vec::with_capacity(args.len());
    let mut found: Vec<&'static str> = Vec::new();
    for argument in args {
        let switch = argument
            .strip_prefix("--")
            .and_then(|name| allowed.iter().find(|candidate| **candidate == name));
        match switch {
            Some(switch) if found.contains(switch) => {
                return Err(Failure::Usage(format!(
                    "flag --{switch} given more than once"
                )));
            }
            Some(switch) => found.push(switch),
            None => rest.push(argument.clone()),
        }
    }
    Ok((rest, found))
}

fn require<'a>(flags: &'a BTreeMap<&'static str, String>, name: &str) -> Result<&'a str, Failure> {
    flags
        .get(name)
        .map(String::as_str)
        .ok_or_else(|| Failure::Usage(format!("missing required flag --{name}")))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn flags_accept_both_spellings_of_a_value() {
        let parsed = parse_flags(
            &args(&["--roster", "r.json", "--subjects=a,b"]),
            &["roster", "subjects"],
        )
        .unwrap();
        assert_eq!(parsed.get("roster").map(String::as_str), Some("r.json"));
        assert_eq!(parsed.get("subjects").map(String::as_str), Some("a,b"));
    }

    #[test]
    fn flag_parsing_is_fail_closed() {
        let allowed = ["roster"];
        for (line, expected) in [
            (vec!["r.json"], "unexpected argument r.json"),
            (vec!["--ghost", "x"], "unknown flag --ghost"),
            (vec!["--roster"], "flag --roster requires a value"),
            (
                vec!["--roster", "--roster"],
                "flag --roster requires a value, found --roster",
            ),
            (
                vec!["--roster", "a", "--roster", "b"],
                "flag --roster given more than once",
            ),
        ] {
            assert_eq!(
                parse_flags(&args(&line), &allowed).unwrap_err(),
                Failure::Usage(expected.to_owned()),
                "{line:?}"
            );
        }
    }

    #[test]
    fn a_missing_required_flag_is_a_usage_error() {
        let empty = BTreeMap::new();
        assert_eq!(
            require(&empty, "roster").unwrap_err(),
            Failure::Usage("missing required flag --roster".to_owned())
        );
    }

    #[test]
    fn subject_lists_split_without_trimming_and_refuse_non_canonical_elements() {
        let parsed = subject_list("alice,bob").unwrap();
        assert_eq!(
            parsed.iter().map(SubjectId::as_str).collect::<Vec<_>>(),
            ["alice", "bob"]
        );
        assert_eq!(
            subject_list("alice, bob").unwrap_err(),
            Failure::Refused(
                EngineError::InvalidIdentifier {
                    field: "subject_id",
                    reason: "contains a non-canonical character".to_owned(),
                }
                .to_string()
            )
        );
        assert!(subject_list("").is_err());
    }

    #[test]
    fn an_engine_error_becomes_its_own_display_verbatim() {
        let error = EngineError::SubjectNotDesignatedAnchor {
            subject: "person-09".to_owned(),
        };
        assert_eq!(
            Failure::from(error.clone()),
            Failure::Refused(error.to_string())
        );
    }

    #[test]
    fn two_stdin_inputs_refuse_rather_than_reading_an_exhausted_stream() {
        let mut stdin = "{}".as_bytes();
        let mut inputs = Inputs::new(&mut stdin);
        assert_eq!(inputs.read("-").unwrap(), "{}");
        assert_eq!(
            inputs.read("-").unwrap_err(),
            Failure::Usage("at most one input may be read from stdin".to_owned())
        );
    }
}
