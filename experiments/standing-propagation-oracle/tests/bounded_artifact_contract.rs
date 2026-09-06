use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Deserialize;

#[path = "../src/bounded_artifact.rs"]
mod bounded_artifact;

use bounded_artifact::*;

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct StrictArtifact {
    value: String,
}

fn temp_path(label: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "ratahq-bounded-artifact-{}-{nonce}-{label}",
        std::process::id()
    ))
}

#[test]
fn frozen_artifact_caps_are_exact_and_class_specific() {
    assert_eq!(ArtifactClass::Authorization.byte_cap(), 65_536);
    assert_eq!(ArtifactClass::Seed.byte_cap(), 65);
    assert_eq!(ArtifactClass::Preregistration.byte_cap(), 524_288);
    assert_eq!(ArtifactClass::World.byte_cap(), 2_097_152);
    assert_eq!(ArtifactClass::Execution.byte_cap(), 134_217_728);
    assert_eq!(ArtifactClass::Report.byte_cap(), 134_217_728);
}

#[test]
fn byte_loader_accepts_exact_cap_and_refuses_cap_plus_one_before_json_decode() {
    let cap = AUTHORIZATION_JSON_MAX_BYTES;
    let prefix = br#"{"value":"ok"}"#;
    let mut exact = prefix.to_vec();
    exact.resize(cap, b' ');
    assert_eq!(
        parse_bounded_json::<StrictArtifact>(&exact, ArtifactClass::Authorization).unwrap(),
        StrictArtifact { value: "ok".into() }
    );

    let mut oversized = vec![b'!'; cap + 1];
    oversized[0] = b'{';
    assert!(matches!(
        parse_bounded_json::<StrictArtifact>(&oversized, ArtifactClass::Authorization),
        Err(BoundedArtifactError::TooLarge { .. })
    ));
}

#[test]
fn remediation_research_05_raw_authority_and_seed_loaders_refuse_oversize() {
    let directory = temp_path("raw-bounds");
    fs::create_dir(&directory).unwrap();

    let exact_seed = directory.join("seed-exact");
    fs::write(&exact_seed, vec![b's'; SEED_FILE_MAX_BYTES]).unwrap();
    assert_eq!(
        load_bounded_bytes(&exact_seed, ArtifactClass::Seed).unwrap(),
        vec![b's'; SEED_FILE_MAX_BYTES]
    );
    let oversized_seed = directory.join("seed-oversized");
    fs::write(&oversized_seed, vec![b's'; SEED_FILE_MAX_BYTES + 1]).unwrap();
    assert!(matches!(
        load_bounded_bytes(&oversized_seed, ArtifactClass::Seed),
        Err(BoundedArtifactError::TooLarge {
            class: ArtifactClass::Seed,
            cap: SEED_FILE_MAX_BYTES
        })
    ));

    let oversized_authority = directory.join("authority-oversized");
    fs::write(
        &oversized_authority,
        vec![b'!'; AUTHORIZATION_JSON_MAX_BYTES + 1],
    )
    .unwrap();
    assert!(matches!(
        load_bounded_bytes(&oversized_authority, ArtifactClass::Authorization),
        Err(BoundedArtifactError::TooLarge {
            class: ArtifactClass::Authorization,
            cap: AUTHORIZATION_JSON_MAX_BYTES
        })
    ));

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn strict_decode_refuses_trailing_json_and_unknown_fields() {
    assert!(
        parse_bounded_json::<StrictArtifact>(
            br#"{"value":"ok"} {"value":"second"}"#,
            ArtifactClass::Authorization,
        )
        .is_err()
    );
    assert!(
        parse_bounded_json::<StrictArtifact>(
            br#"{"value":"ok","unknown":true}"#,
            ArtifactClass::Authorization,
        )
        .is_err()
    );
}

#[test]
fn file_loader_accepts_regular_file_and_refuses_directory_and_symlink() {
    let directory = temp_path("dir");
    fs::create_dir(&directory).unwrap();
    let artifact = directory.join("artifact.json");
    fs::write(&artifact, br#"{"value":"ok"}"#).unwrap();
    assert_eq!(
        load_bounded_json::<StrictArtifact>(&artifact, ArtifactClass::Authorization).unwrap(),
        StrictArtifact { value: "ok".into() }
    );

    let exact_cap = directory.join("exact-cap.json");
    let mut exact_bytes = br#"{"value":"ok"}"#.to_vec();
    exact_bytes.resize(AUTHORIZATION_JSON_MAX_BYTES, b' ');
    fs::write(&exact_cap, exact_bytes).unwrap();
    assert!(load_bounded_json::<StrictArtifact>(&exact_cap, ArtifactClass::Authorization).is_ok());

    let cap_plus_one = directory.join("cap-plus-one.json");
    fs::write(&cap_plus_one, vec![b'!'; AUTHORIZATION_JSON_MAX_BYTES + 1]).unwrap();
    assert!(matches!(
        load_bounded_json::<StrictArtifact>(&cap_plus_one, ArtifactClass::Authorization),
        Err(BoundedArtifactError::TooLarge { .. })
    ));
    assert!(matches!(
        load_bounded_json::<StrictArtifact>(&directory, ArtifactClass::Authorization),
        Err(BoundedArtifactError::NotRegularFile)
    ));

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let link = directory.join("artifact-link.json");
        symlink(&artifact, &link).unwrap();
        assert!(matches!(
            load_bounded_json::<StrictArtifact>(&link, ArtifactClass::Authorization),
            Err(BoundedArtifactError::Symlink)
        ));
    }

    fs::remove_dir_all(directory).unwrap();
}
