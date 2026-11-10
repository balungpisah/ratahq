//! Thin binary: OS arguments in, [`ratahq_cli::run`] out, exit code through.
//!
//! Arguments are taken as `OsString` and converted explicitly: an argument that is not
//! valid Unicode is a usage refusal (exit 2), never a panic.

use std::io::{Write, stderr, stdin, stdout};
use std::process;

fn main() {
    let mut arguments = Vec::new();
    for argument in std::env::args_os().skip(1) {
        match argument.into_string() {
            Ok(argument) => arguments.push(argument),
            Err(raw) => {
                let _ = writeln!(
                    stderr(),
                    "usage error: argument {raw:?} is not valid Unicode"
                );
                process::exit(ratahq_cli::EXIT_USAGE);
            }
        }
    }
    let code = ratahq_cli::run(
        &arguments,
        &mut stdin().lock(),
        &mut stdout().lock(),
        &mut stderr().lock(),
    );
    process::exit(code);
}
