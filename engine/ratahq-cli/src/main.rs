//! Thin entry point: process arguments in, [`ratahq_cli::run`] does the work, exit code
//! out. Everything testable lives in the library so tests never spawn a process.

use std::{io, process};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut output = io::stdout();
    let mut errors = io::stderr();
    let code = ratahq_cli::run(&args, &mut input, &mut output, &mut errors);
    process::exit(code);
}
