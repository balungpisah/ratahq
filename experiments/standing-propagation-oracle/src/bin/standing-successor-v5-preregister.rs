use ratahq_standing_propagation_oracle::replacement_preregistration_v5::ReplacementPreregistrationV5;
use serde::Serialize;

#[derive(Serialize)]
struct FrozenDigests {
    fixture_bytes_sha256: String,
    canonical_heldout_cell_set_sha256: String,
}

fn main() {
    if let Err(error) = emit_digests() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn emit_digests() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().len() != 1 {
        return Err("usage: standing-successor-v5-preregister".into());
    }
    let preregistration = ReplacementPreregistrationV5::from_frozen_fixture()?;
    preregistration.validate()?;
    println!(
        "{}",
        serde_json::to_string_pretty(&FrozenDigests {
            fixture_bytes_sha256: ReplacementPreregistrationV5::frozen_fixture_sha256(),
            canonical_heldout_cell_set_sha256: preregistration
                .canonical_heldout_cell_set_sha256()?,
        })?
    );
    Ok(())
}
