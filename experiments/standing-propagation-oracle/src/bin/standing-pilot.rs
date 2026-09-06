use std::{env, process::ExitCode};

use ratahq_standing_propagation_oracle::{
    bounded_artifact::{ArtifactClass, load_bounded_json},
    pilot::run_pilot,
    preregistration::Preregistration,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("standing-pilot: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args().skip(1);
    let path = arguments.next().ok_or(
        "usage: standing-pilot <preregistration.json> <preregistration-commit> <implementation-commit>",
    )?;
    let preregistration_commit = arguments.next().ok_or(
        "usage: standing-pilot <preregistration.json> <preregistration-commit> <implementation-commit>",
    )?;
    let implementation_commit = arguments.next().ok_or(
        "usage: standing-pilot <preregistration.json> <preregistration-commit> <implementation-commit>",
    )?;
    if arguments.next().is_some() {
        return Err(
            "usage: standing-pilot <preregistration.json> <preregistration-commit> <implementation-commit>"
                .into(),
        );
    }
    let preregistration: Preregistration =
        load_bounded_json(&path, ArtifactClass::Preregistration)?;
    let report = run_pilot(
        &preregistration,
        &preregistration_commit,
        &implementation_commit,
    )?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
