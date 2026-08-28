use std::{env, fs};

use ratahq_standing_propagation_oracle::successor_preregistration::SuccessorPreregistration;

fn main() {
    if let Err(error) = emit_digest() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn emit_digest() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args().skip(1);
    let bytes = match arguments.next() {
        Some(path) => fs::read(path)?,
        None => SuccessorPreregistration::frozen_fixture_bytes().to_vec(),
    };
    if arguments.next().is_some() {
        return Err("usage: standing-successor-preregister [preregistration.json]".into());
    }
    let preregistration: SuccessorPreregistration = serde_json::from_slice(&bytes)?;
    println!("{}", preregistration.canonical_sha256()?);
    Ok(())
}
