use std::{env, fs, process::ExitCode};

use ratahq_standing_propagation_oracle::preregistration::Preregistration;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("standing-preregister: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args().skip(1);
    let path = arguments
        .next()
        .ok_or("usage: standing-preregister <preregistration.json>")?;
    if arguments.next().is_some() {
        return Err("usage: standing-preregister <preregistration.json>".into());
    }
    let preregistration: Preregistration = serde_json::from_slice(&fs::read(path)?)?;
    println!("{}", preregistration.canonical_sha256()?);
    Ok(())
}
