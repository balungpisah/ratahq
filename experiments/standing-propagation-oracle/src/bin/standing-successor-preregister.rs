use std::env;

use ratahq_standing_propagation_oracle::{
    bounded_artifact::{ArtifactClass, load_bounded_json},
    successor_preregistration::SuccessorPreregistration,
};

fn main() {
    if let Err(error) = emit_digest() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn emit_digest() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args().skip(1);
    let preregistration = match arguments.next() {
        Some(path) => load_bounded_json(&path, ArtifactClass::Preregistration)?,
        None => SuccessorPreregistration::from_frozen_fixture()?,
    };
    if arguments.next().is_some() {
        return Err("usage: standing-successor-preregister [preregistration.json]".into());
    }
    preregistration.validate()?;
    println!("{}", preregistration.canonical_sha256()?);
    Ok(())
}
