use std::{env, fs::OpenOptions, io::Write, path::Path};

use ratahq_standing_propagation_oracle::{
    bounded_artifact::{ArtifactClass, load_bounded_bytes, load_bounded_json},
    two_channel_passport::selected_synthetic_heldout_commitments,
    two_channel_preregistration::TwoChannelPreregistration,
    two_channel_synthetic_execution::SyntheticHeldoutCustody,
};
use serde::Serialize;

#[derive(Serialize)]
struct Commitments {
    canonical_cell_set_sha256: String,
    seed_commitment_sha256: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = env::args().collect::<Vec<_>>();
    match args.get(1).map(String::as_str) {
        Some("commitments") if args.len() == 3 => {
            let seed = read_seed(Path::new(&args[2]))?;
            let (canonical_cell_set_sha256, seed_commitment_sha256) =
                selected_synthetic_heldout_commitments(&seed)?;
            print_canonical(&Commitments {
                canonical_cell_set_sha256,
                seed_commitment_sha256,
            })?;
        }
        Some("preregister") if args.len() == 7 => {
            let report = canonical_file(Path::new(&args[3]), ArtifactClass::Report)?;
            let gameplay = canonical_file(Path::new(&args[4]), ArtifactClass::Report)?;
            let gameplay_envelope: serde_json::Value = serde_json::from_slice(&gameplay)?;
            let gameplay_digest = gameplay_envelope
                .get("report_sha256")
                .and_then(serde_json::Value::as_str)
                .ok_or("gameplay envelope lacks report_sha256")?;
            let seed = read_seed(Path::new(&args[5]))?;
            let (cell_set, seed_commitment) = selected_synthetic_heldout_commitments(&seed)?;
            let preregistration = TwoChannelPreregistration::from_canonical_envelopes(
                &args[2],
                &report,
                &gameplay,
                gameplay_digest,
                &cell_set,
                &seed_commitment,
            )?;
            write_new_canonical(Path::new(&args[6]), &preregistration)?;
        }
        Some("preflight") if args.len() == 8 => {
            let preregistration = read_preregistration(Path::new(&args[2]))?;
            let authority = load_bounded_bytes(&args[3], ArtifactClass::Authorization)?;
            let seed = read_seed(Path::new(&args[4]))?;
            let report = canonical_file(Path::new(&args[5]), ArtifactClass::Report)?;
            let gameplay = canonical_file(Path::new(&args[6]), ArtifactClass::Report)?;
            let gameplay_envelope: serde_json::Value = serde_json::from_slice(&gameplay)?;
            let gameplay_digest = gameplay_envelope
                .get("report_sha256")
                .and_then(serde_json::Value::as_str)
                .ok_or("gameplay envelope lacks report_sha256")?;
            let (cell_set, seed_commitment) = selected_synthetic_heldout_commitments(&seed)?;
            let expected = TwoChannelPreregistration::from_canonical_envelopes(
                &preregistration.implementation_commit,
                &report,
                &gameplay,
                gameplay_digest,
                &cell_set,
                &seed_commitment,
            )?;
            if preregistration != expected || authority.is_empty() || Path::new(&args[7]).exists() {
                return Err("held-out preflight refused".into());
            }
            print_canonical(&serde_json::json!({
                "schema_version": "ratahq.two-channel.synthetic-heldout-preflight.v1",
                "preregistration_sha256": preregistration.canonical_sha256()?,
                "consumption_marker_absent": true,
                "authority_present": true,
                "outcome_accessed": false,
                "ready_for_single_execution": true
            }))?;
        }
        Some("execute") if args.len() == 8 => {
            if Path::new(&args[5]).exists()
                || Path::new(&args[6]).exists()
                || Path::new(&args[7]).exists()
            {
                return Err("held-out execution output already exists".into());
            }
            let preregistration = read_preregistration(Path::new(&args[2]))?;
            let authority = load_bounded_bytes(&args[3], ArtifactClass::Authorization)?;
            let seed = read_seed(Path::new(&args[4]))?;
            let custody = SyntheticHeldoutCustody::seal(&preregistration, &authority, seed)?;
            let result = custody.execute_selected_campaign_once_durable(
                &preregistration,
                &authority,
                Path::new(&args[5]),
            )?;
            write_new_canonical(Path::new(&args[6]), &result)?;
            write_new_canonical(Path::new(&args[7]), &result.interpretation)?;
        }
        _ => {
            return Err(
                "usage: standing-two-channel-heldout commitments SEED | preregister COMMIT REPORT GAMEPLAY SEED OUTPUT | preflight PREREG AUTHORITY SEED REPORT GAMEPLAY MARKER | execute PREREG AUTHORITY SEED MARKER RESULT INTERPRETATION"
                    .into(),
            );
        }
    }
    Ok(())
}

fn read_seed(path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let value = String::from_utf8(load_bounded_bytes(path, ArtifactClass::Seed)?)?;
    let seed = value.trim_end_matches(['\r', '\n']);
    if seed.is_empty() {
        return Err("synthetic seed has invalid length".into());
    }
    Ok(seed.to_owned())
}

fn canonical_file(
    path: &Path,
    class: ArtifactClass,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let value: serde_json::Value = load_bounded_json(path, class)?;
    Ok(serde_json::to_vec(&value)?)
}

fn read_preregistration(
    path: &Path,
) -> Result<TwoChannelPreregistration, Box<dyn std::error::Error>> {
    let value: TwoChannelPreregistration = load_bounded_json(path, ArtifactClass::Preregistration)?;
    value.validate()?;
    Ok(value)
}

fn write_new_canonical(
    path: &Path,
    value: &impl Serialize,
) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = serde_json::to_vec(value)?;
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}

fn print_canonical(value: &impl Serialize) -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", serde_json::to_string(value)?);
    Ok(())
}
