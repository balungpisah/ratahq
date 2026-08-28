use std::process::ExitCode;

use ratahq_standing_propagation_oracle::simulator::run_structural_suite;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("standing-simulate: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let report = run_structural_suite()?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
