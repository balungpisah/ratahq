#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::SigningKey;
use serde_json::Value;
use sha2::{Digest, Sha256};

const FILES: [&str; 7] = [
    "runtime.json",
    "genesis-plan.json",
    "management-bootstrap.json",
    "custody.json",
    "manager-credential.json",
    "demo-credential.json",
    "bootstrap-summary.json",
];

fn temporary_path_at(label: &str, nonce: u128) -> PathBuf {
    static PATH_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let counter = PATH_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "ratahq-bootstrap-{label}-{}-{nonce}-{counter}",
        std::process::id()
    ))
}

fn temporary_path(label: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    temporary_path_at(label, nonce)
}

#[test]
fn temporary_paths_stay_unique_at_the_same_clock_tick() {
    let fixed_nanos = 1_798_167_032_486_778_729;
    assert_ne!(
        temporary_path_at("same", fixed_nanos),
        temporary_path_at("same", fixed_nanos)
    );
}

fn init(directory: &Path, extra: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ratahq-api"));
    command
        .arg("init")
        .arg("--directory")
        .arg(directory)
        .arg("--public-origin")
        .arg("https://api.local.test/");
    command.args(extra).output().unwrap()
}

fn json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// The verifying key of a generated credential file, after checking its seed is exactly
/// 32 bytes of canonical unpadded base64url.
fn credential_verifying_key(value: &Value) -> [u8; 32] {
    let encoded = value["seed"].as_str().unwrap();
    assert_eq!(encoded.len(), 43);
    let mut seed = [0_u8; 32];
    assert_eq!(
        URL_SAFE_NO_PAD.decode_slice(encoded, &mut seed).unwrap(),
        32
    );
    assert_eq!(URL_SAFE_NO_PAD.encode(seed), encoded);
    SigningKey::from_bytes(&seed).verifying_key().to_bytes()
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut output, byte| {
            use std::fmt::Write as _;
            let _ = write!(output, "{byte:02x}");
            output
        })
}

#[test]
fn init_generates_loadable_pinned_private_state_and_never_overwrites_it() {
    let directory = temporary_path("complete");
    let first = init(&directory, &[]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );

    let names: BTreeSet<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        FILES
            .into_iter()
            .chain(["removals"])
            .map(str::to_owned)
            .collect()
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
            0o700
        );
        for name in FILES {
            assert_eq!(
                fs::metadata(directory.join(name))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600,
                "{name}"
            );
        }
    }

    let summary = json(&directory.join("bootstrap-summary.json"));
    let stdout_summary: Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(stdout_summary, summary);
    assert_eq!(summary["public_origin"], "https://api.local.test");
    assert_eq!(
        summary["token_audience"],
        "https://api.local.test/api/v1/token"
    );
    assert_eq!(
        summary["management_application_id"],
        "application-local-management"
    );
    assert_eq!(summary["demo_application_id"], "application-local-demo");
    assert_eq!(summary["demo_client_id"], "client-local-demo");
    assert_eq!(summary["demo_key_id"], "key-local-demo");
    assert_eq!(summary["expected_participation_epoch"], 1);
    assert_eq!(summary["independent_governance_approval"], false);

    let physical_directory = fs::canonicalize(&directory).unwrap();
    let runtime = json(&directory.join("runtime.json"));
    assert_eq!(runtime["listen_address"], "127.0.0.1:8791");
    assert_eq!(runtime["public_issuer"], "https://api.local.test");
    for (field, name) in [
        ("custody_bundle", "custody.json"),
        ("genesis_plan", "genesis-plan.json"),
        ("management_bootstrap", "management-bootstrap.json"),
    ] {
        let bytes = fs::read(directory.join(name)).unwrap();
        assert_eq!(
            runtime[field]["path"],
            Value::String(physical_directory.join(name).to_string_lossy().into_owned())
        );
        assert_eq!(runtime[field]["sha256"], Value::String(digest(&bytes)));
    }
    // The first start creates the removals list, so init leaves an empty directory for it.
    let removals = Path::new(runtime["removals_file"].as_str().unwrap());
    assert_eq!(
        removals,
        physical_directory.join("removals").join("removals.jsonl")
    );
    assert_eq!(fs::read_dir(removals.parent().unwrap()).unwrap().count(), 0);

    let management = json(&directory.join("management-bootstrap.json"));
    let manager_json = json(&directory.join("manager-credential.json"));
    let demo_json = json(&directory.join("demo-credential.json"));
    for (credential, client_id, key_id) in [
        (
            &manager_json,
            "client-local-management",
            "key-local-management",
        ),
        (&demo_json, "client-local-demo", "key-local-demo"),
    ] {
        let fields: BTreeSet<_> = credential.as_object().unwrap().keys().cloned().collect();
        assert_eq!(
            fields,
            ["client_id", "key_id", "seed"].map(str::to_owned).into()
        );
        assert_eq!(credential["client_id"], client_id);
        assert_eq!(credential["key_id"], key_id);
    }
    let manager_key = credential_verifying_key(&manager_json);
    let demo_key = credential_verifying_key(&demo_json);
    assert_eq!(
        management["registration"]["verifying_key"],
        serde_json::to_value(manager_key).unwrap()
    );
    assert_eq!(
        management["approved_packages"][0]["registration"]["verifying_key"],
        serde_json::to_value(demo_key).unwrap()
    );
    assert_ne!(manager_key, demo_key);

    let custody = json(&directory.join("custody.json"));
    let public_output = String::from_utf8(first.stdout).unwrap();
    assert!(!public_output.contains(manager_json["seed"].as_str().unwrap()));
    assert!(!public_output.contains(demo_json["seed"].as_str().unwrap()));
    for value in custody.as_object().unwrap().values() {
        if let Some(secret) = value.as_str() {
            assert!(!public_output.contains(secret));
        }
    }

    let before: BTreeMap<_, _> = FILES
        .into_iter()
        .map(|name| (name, fs::read(directory.join(name)).unwrap()))
        .collect();
    let repeated = init(&directory, &[]);
    assert!(!repeated.status.success());
    let after: BTreeMap<_, _> = FILES
        .into_iter()
        .map(|name| (name, fs::read(directory.join(name)).unwrap()))
        .collect();
    assert_eq!(before, after);

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn invalid_cli_origin_listen_and_path_have_no_state_effects() {
    let unknown_target = temporary_path("unknown-flag");
    let unknown = Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
        .args([
            "init",
            "--directory",
            unknown_target.to_str().unwrap(),
            "--public-origin",
            "https://api.local.test",
            "--unknown",
            "value",
        ])
        .output()
        .unwrap();
    assert!(!unknown.status.success());
    assert!(!unknown_target.exists());

    let origin_target = temporary_path("invalid-origin");
    let origin = Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
        .arg("init")
        .arg("--directory")
        .arg(&origin_target)
        .arg("--public-origin")
        .arg("http://api.local.test")
        .output()
        .unwrap();
    assert!(!origin.status.success());
    assert!(!origin_target.exists());

    let listen_target = temporary_path("invalid-listen");
    let listen = init(&listen_target, &["--listen", "localhost:8791"]);
    assert!(!listen.status.success());
    assert!(!listen_target.exists());

    let missing_parent = temporary_path("missing-parent");
    let nested_target = missing_parent.join("bootstrap");
    let path = init(&nested_target, &[]);
    assert!(!path.status.success());
    assert!(!missing_parent.exists());
}

#[test]
fn explicit_listen_address_is_retained_in_runtime_configuration() {
    let directory = temporary_path("explicit-listen");
    let output = init(&directory, &["--listen", "127.0.0.1:9876"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        json(&directory.join("runtime.json"))["listen_address"],
        "127.0.0.1:9876"
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn container_paths_flag_pins_container_mounts_and_default_container_listen_address() {
    let directory = temporary_path("container-paths");
    let output = init(&directory, &["--container-paths"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let runtime = json(&directory.join("runtime.json"));
    assert_eq!(runtime["listen_address"], "0.0.0.0:8791");
    assert_eq!(
        runtime["custody_bundle"]["path"],
        "/run/secrets/ratahq/custody.json"
    );
    assert_eq!(
        runtime["genesis_plan"]["path"],
        "/run/config/ratahq/genesis-plan.json"
    );
    assert_eq!(
        runtime["management_bootstrap"]["path"],
        "/run/secrets/ratahq/management-bootstrap.json"
    );
    assert_eq!(
        runtime["removals_file"],
        "/var/lib/ratahq/removals/removals.jsonl"
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn help_and_invalid_commands_do_not_require_runtime_database_or_keys() {
    let unavailable_config = temporary_path("unavailable-config");
    let help = Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
        .arg("--help")
        .env("RATAHQ_CONFIG_PATH", &unavailable_config)
        .env("RATAHQ_DATABASE_URL", "postgres://secret.invalid/runtime")
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("ratahq-api init"));
    assert!(!String::from_utf8_lossy(&help.stderr).contains("secret.invalid"));

    let invalid = Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
        .arg("not-a-command")
        .env("RATAHQ_CONFIG_PATH", &unavailable_config)
        .env("RATAHQ_DATABASE_URL", "postgres://secret.invalid/runtime")
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(!String::from_utf8_lossy(&invalid.stderr).contains("secret.invalid"));
}

#[cfg(unix)]
#[test]
fn init_refuses_a_symlinked_parent_without_touching_its_destination() {
    use std::os::unix::fs::symlink;

    let root = temporary_path("symlink");
    let real_parent = root.join("real");
    let linked_parent = root.join("linked");
    fs::create_dir_all(&real_parent).unwrap();
    symlink(&real_parent, &linked_parent).unwrap();

    let output = init(&linked_parent.join("bootstrap"), &[]);
    assert!(!output.status.success());
    assert!(!real_parent.join("bootstrap").exists());

    fs::remove_file(linked_parent).unwrap();
    fs::remove_dir_all(root).unwrap();
}
