use std::{env, process::ExitCode};

use ratahq_standing_propagation_oracle::{
    Manifest,
    bounded_artifact::{ArtifactClass, load_bounded_json},
    execute,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("standing-oracle: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args().skip(1);
    let input = arguments
        .next()
        .ok_or("usage: standing-oracle <synthetic-manifest.json>")?;
    if arguments.next().is_some() {
        return Err("usage: standing-oracle <synthetic-manifest.json>".into());
    }
    let manifest: Manifest = load_bounded_json(&input, ArtifactClass::Manifest)?;
    let envelope = execute(&manifest)?;
    println!("{}", serde_json::to_string_pretty(&envelope)?);
    Ok(())
}
