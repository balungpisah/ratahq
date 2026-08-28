#[path = "../src/successor_authority.rs"]
mod successor_authority;

use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use ed25519_dalek::{Signer, SigningKey};
use successor_authority::{
    AuthorityError, ConsumedHeldOutPermit, SIGNATURE_DOMAIN, SIGNED_AUTHORIZATION_SCHEMA,
    SignedAuthorization, SignedAuthorizationClaims, TrustedAuthorityConfig, verify_and_consume,
};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

const FIXTURE: char = '1';
const IMPLEMENTATION: char = '2';
const REVIEW_TARGET: char = '3';
const REVIEW_REPORT: char = '4';
const CELL_SET: char = '5';
const SEED: char = '6';
const NONCE: char = '7';

fn repeated(character: char, count: usize) -> String {
    std::iter::repeat_n(character, count).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn directory() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "ratahq-successor-authority-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn config_for(key: &SigningKey, capacity: usize) -> TrustedAuthorityConfig {
    TrustedAuthorityConfig::new(
        &hex(key.verifying_key().as_bytes()),
        &repeated(FIXTURE, 64),
        &repeated(IMPLEMENTATION, 40),
        &repeated(REVIEW_TARGET, 40),
        &repeated(REVIEW_REPORT, 64),
        &repeated(CELL_SET, 64),
        &repeated(SEED, 64),
        600,
        capacity,
    )
    .unwrap()
}

fn authorization(key: &SigningKey) -> SignedAuthorization {
    let current = now();
    let claims = SignedAuthorizationClaims {
        schema_version: SIGNED_AUTHORIZATION_SCHEMA.to_owned(),
        signature_domain: SIGNATURE_DOMAIN.to_owned(),
        preregistration_fixture_sha256: repeated(FIXTURE, 64),
        frozen_implementation_commit: repeated(IMPLEMENTATION, 40),
        review_target_commit: repeated(REVIEW_TARGET, 40),
        tracked_review_report_sha256: repeated(REVIEW_REPORT, 64),
        canonical_heldout_cell_set_sha256: repeated(CELL_SET, 64),
        seed_commitment_sha256: repeated(SEED, 64),
        run_nonce_sha256: repeated(NONCE, 64),
        issued_at_unix_seconds: current.saturating_sub(10),
        expires_at_unix_seconds: current + 300,
        max_runs: 1,
        descriptive_only: true,
        production_authorized: false,
    };
    let bytes = serde_json::to_vec(&claims).unwrap();
    SignedAuthorization {
        claims,
        signature_hex: hex(&key.sign(&bytes).to_bytes()),
    }
}

fn resign(key: &SigningKey, authorization: &mut SignedAuthorization) {
    let bytes = authorization.canonical_claims_bytes().unwrap();
    authorization.signature_hex = hex(&key.sign(&bytes).to_bytes());
}

fn refused(result: Result<ConsumedHeldOutPermit, AuthorityError>) -> AuthorityError {
    match result {
        Ok(_) => panic!("authorization unexpectedly accepted"),
        Err(error) => error,
    }
}

#[test]
fn valid_signature_consumes_exact_nonce_and_returns_narrow_permit() {
    let key = SigningKey::from_bytes(&[11; 32]);
    let trusted = config_for(&key, 8);
    let authorization = authorization(&key);
    let ledger = directory();

    let permit = verify_and_consume(&authorization, &trusted, &ledger).unwrap();
    assert!(permit.authorizes(
        &repeated(FIXTURE, 64),
        &repeated(IMPLEMENTATION, 40),
        &repeated(CELL_SET, 64)
    ));
    assert!(!permit.authorizes(
        &repeated('a', 64),
        &repeated(IMPLEMENTATION, 40),
        &repeated(CELL_SET, 64)
    ));
    let marker = ledger.join(repeated(NONCE, 64));
    assert!(marker.is_file());
    assert_eq!(
        fs::read_to_string(marker).unwrap(),
        permit.authorization_digest_sha256()
    );
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn canonical_payload_denies_unknown_fields_and_tamper() {
    let key = SigningKey::from_bytes(&[12; 32]);
    let trusted = config_for(&key, 8);
    let mut auth = authorization(&key);
    let ledger = directory();

    auth.claims.issued_at_unix_seconds -= 1;
    assert_eq!(
        refused(verify_and_consume(&auth, &trusted, &ledger)),
        AuthorityError::SignatureRefused
    );

    let mut value = serde_json::to_value(authorization(&key)).unwrap();
    value
        .get_mut("claims")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .insert("unreviewed_extension".into(), serde_json::json!(true));
    assert_eq!(
        SignedAuthorization::from_json(&serde_json::to_vec(&value).unwrap()).unwrap_err(),
        AuthorityError::MalformedAuthorization
    );
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn wrong_signature_or_trusted_key_refuses() {
    let signer = SigningKey::from_bytes(&[13; 32]);
    let wrong_key = SigningKey::from_bytes(&[14; 32]);
    let authorization = authorization(&signer);
    let ledger = directory();
    assert_eq!(
        refused(verify_and_consume(
            &authorization,
            &config_for(&wrong_key, 8),
            &ledger,
        )),
        AuthorityError::SignatureRefused
    );
    let mut malformed = authorization;
    malformed.signature_hex.replace_range(0..2, "00");
    assert_eq!(
        refused(verify_and_consume(
            &malformed,
            &config_for(&signer, 8),
            &ledger,
        )),
        AuthorityError::SignatureRefused
    );
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn every_frozen_identity_substitution_refuses_even_when_resigned() {
    let key = SigningKey::from_bytes(&[15; 32]);
    let trusted = config_for(&key, 32);
    let base = authorization(&key);
    let ledger = directory();

    for mutate in 0..6 {
        let mut candidate = base.clone();
        match mutate {
            0 => candidate.claims.preregistration_fixture_sha256 = repeated('a', 64),
            1 => candidate.claims.frozen_implementation_commit = repeated('a', 40),
            2 => candidate.claims.review_target_commit = repeated('a', 40),
            3 => candidate.claims.tracked_review_report_sha256 = repeated('a', 64),
            4 => candidate.claims.canonical_heldout_cell_set_sha256 = repeated('a', 64),
            5 => candidate.claims.seed_commitment_sha256 = repeated('a', 64),
            _ => unreachable!(),
        }
        resign(&key, &mut candidate);
        assert_eq!(
            refused(verify_and_consume(&candidate, &trusted, &ledger)),
            AuthorityError::IdentityRefused
        );
    }
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn nonce_shape_single_run_and_nonproduction_disposition_are_mandatory() {
    let key = SigningKey::from_bytes(&[16; 32]);
    let trusted = config_for(&key, 16);
    let base = authorization(&key);
    let ledger = directory();

    let mut mutations = Vec::new();
    let mut value = base.clone();
    value.claims.schema_version = "ratahq.standing-successor-signed-authorization.v5".into();
    mutations.push(value);
    let mut value = base.clone();
    value.claims.signature_domain = "ratahq/standing-successor/v4/other-purpose".into();
    mutations.push(value);
    let mut value = base.clone();
    value.claims.run_nonce_sha256 = "../escape".into();
    mutations.push(value);
    let mut value = base.clone();
    value.claims.max_runs = 2;
    mutations.push(value);
    let mut value = base.clone();
    value.claims.descriptive_only = false;
    mutations.push(value);
    let mut value = base;
    value.claims.production_authorized = true;
    mutations.push(value);
    for mut candidate in mutations {
        resign(&key, &mut candidate);
        assert_eq!(
            refused(verify_and_consume(&candidate, &trusted, &ledger)),
            AuthorityError::IdentityRefused
        );
    }
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn replay_and_concurrent_consumption_allow_exactly_one_success() {
    let key = SigningKey::from_bytes(&[17; 32]);
    let trusted = Arc::new(config_for(&key, 8));
    let authorization = Arc::new(authorization(&key));
    let ledger = directory();
    let mut handles = Vec::new();
    for _ in 0..8 {
        let trusted = Arc::clone(&trusted);
        let authorization = Arc::clone(&authorization);
        let ledger = ledger.clone();
        handles.push(thread::spawn(move || {
            verify_and_consume(&authorization, &trusted, &ledger)
        }));
    }
    let results: Vec<_> = handles
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect();
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|result| matches!(result, Err(AuthorityError::AlreadyConsumed)))
            .count(),
        7
    );
    assert_eq!(
        refused(verify_and_consume(&authorization, &trusted, &ledger)),
        AuthorityError::AlreadyConsumed
    );
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn ledger_must_preexist_be_real_and_remain_under_frozen_cap() {
    let key = SigningKey::from_bytes(&[18; 32]);
    let authorization = authorization(&key);
    let missing = std::env::temp_dir().join(format!(
        "ratahq-missing-ledger-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    assert_eq!(
        refused(verify_and_consume(
            &authorization,
            &config_for(&key, 1),
            &missing,
        )),
        AuthorityError::LedgerRefused
    );

    let ledger = directory();
    fs::write(ledger.join(repeated('a', 64)), b"already-consumed").unwrap();
    assert_eq!(
        refused(verify_and_consume(
            &authorization,
            &config_for(&key, 1),
            &ledger,
        )),
        AuthorityError::LedgerCapacityReached
    );
    assert!(!ledger.join(repeated(NONCE, 64)).exists());
    fs::remove_dir_all(ledger).unwrap();
}

#[cfg(unix)]
#[test]
fn symlink_ledger_is_refused() {
    use std::os::unix::fs::symlink;

    let key = SigningKey::from_bytes(&[19; 32]);
    let authorization = authorization(&key);
    let target = directory();
    let link = target.with_extension("link");
    symlink(&target, &link).unwrap();
    assert_eq!(
        refused(verify_and_consume(
            &authorization,
            &config_for(&key, 8),
            &link,
        )),
        AuthorityError::LedgerRefused
    );
    fs::remove_file(link).unwrap();
    fs::remove_dir_all(target).unwrap();
}
