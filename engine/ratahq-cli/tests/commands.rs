//! End-to-end tests of argument, input and output handling. They call the library directly
//! rather than spawning the binary.
#![allow(clippy::unwrap_used)]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

use pretty_assertions::assert_eq;
use ratahq_cli::{EXIT_FAULT, EXIT_SUCCESS, EXIT_USAGE, USAGE, run};

const REQUEST: &str = include_str!("fixtures/trust-worked-vector.json");

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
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
}

impl Drop for Fixtures {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn path_string(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

#[test]
fn help_and_no_arguments_both_print_the_usage_text() {
    for args in [&[][..], &["help"][..]] {
        let run = cli(args);
        assert_eq!(run.code, EXIT_SUCCESS);
        assert_eq!(run.stdout, USAGE);
    }
    for command in [
        "trust ",
        "trust-health",
        "trust-simulate",
        "trust-shadow-diff",
    ] {
        assert!(USAGE.contains(command), "usage omits {command}");
    }
}

#[test]
fn a_dash_reads_stdin_and_output_is_pretty_printed_json_with_one_newline() {
    let run = cli_with_stdin(&["trust", "--input", "-"], REQUEST);
    assert_eq!(run.code, EXIT_SUCCESS, "{}", run.stderr);
    assert!(run.stdout.starts_with("{\n  \""), "{}", run.stdout);
    assert!(run.stdout.ends_with("}\n"));
    assert!(!run.stdout.ends_with("}\n\n"));
}

#[test]
fn two_stdin_inputs_are_a_usage_error() {
    let run = cli_with_stdin(
        &["trust-shadow-diff", "--input", "-", "--proposal", "-"],
        REQUEST,
    );
    assert_eq!(run.code, EXIT_USAGE);
    assert!(
        run.stderr
            .starts_with("usage error: at most one input may be read from stdin\n"),
        "{}",
        run.stderr
    );
}

#[test]
fn usage_errors_exit_two_and_print_the_usage_text() {
    let cases: Vec<(Vec<&str>, &str)> = vec![
        (vec!["propagate"], "unknown command propagate"),
        (vec!["trust", "--imput", "x.json"], "unknown flag --imput"),
        (vec!["trust", "--input"], "flag --input requires a value"),
        (
            vec!["trust-shadow-diff", "--input", "a.json"],
            "missing required flag --proposal",
        ),
        (
            vec!["trust", "--input", "a.json", "--input", "b.json"],
            "flag --input given more than once",
        ),
        (vec!["trust", "a.json"], "unexpected argument a.json"),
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

#[test]
fn a_missing_file_exits_three() {
    let fixtures = Fixtures::new("missing");
    let path = path_string(&fixtures.directory.join("absent.json"));
    let run = cli(&["trust", "--input", &path]);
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
    let run = cli(&["trust", "--input", &path]);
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
    let path = fixtures.write("no-request.json", "{\"members\":[]}");
    let run = cli(&["trust", "--input", &path]);
    assert_eq!(run.code, EXIT_FAULT);
    assert!(run.stderr.starts_with("error: "), "{}", run.stderr);
}

#[test]
fn malformed_stdin_exits_three_and_names_stdin() {
    let run = cli_with_stdin(&["trust", "--input", "-"], "[]");
    assert_eq!(run.code, EXIT_FAULT);
    assert!(run.stderr.starts_with("error: stdin: "), "{}", run.stderr);
}
