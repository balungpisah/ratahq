use std::{env, fs, process::ExitCode};

use ratahq_standing_propagation_oracle::{Manifest, execute};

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
    let bytes = fs::read(input)?;
    let manifest: Manifest = serde_json::from_slice(&bytes)?;
    let envelope = execute(&manifest)?;
    println!("{}", serde_json::to_string_pretty(&envelope)?);
    Ok(())
}
