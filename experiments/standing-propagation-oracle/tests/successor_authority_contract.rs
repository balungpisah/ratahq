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

fn config_for(
    key: &SigningKey,
    capacity: usize,
    ledger: &std::path::Path,
) -> TrustedAuthorityConfig {
    try_config_for(key, capacity, ledger).unwrap()
}

fn try_config_for(
    key: &SigningKey,
    capacity: usize,
    ledger: &std::path::Path,
) -> Result<TrustedAuthorityConfig, AuthorityError> {
    TrustedAuthorityConfig::new(
        &hex(key.verifying_key().as_bytes()),
        &repeated(FIXTURE, 64),
        &repeated(IMPLEMENTATION, 40),
        &repeated(REVIEW_TARGET, 40),
        &repeated(REVIEW_REPORT, 64),
        &repeated(CELL_SET, 64),
        &repeated(SEED, 64),
        &repeated('8', 64),
        ledger,
        600,
        capacity,
    )
}

fn authorization(key: &SigningKey, ledger_namespace_sha256: &str) -> SignedAuthorization {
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
        ledger_namespace_sha256: ledger_namespace_sha256.to_owned(),
        authority_policy_sha256: repeated('8', 64),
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
    let ledger = directory();
    let trusted = config_for(&key, 8, &ledger);
    let authorization = authorization(&key, trusted.ledger_namespace_sha256());

    let permit = verify_and_consume(&authorization, &trusted).unwrap();
    permit.enter(|session| {
        assert!(session.authorizes_world(
            &repeated(FIXTURE, 64),
            &repeated(IMPLEMENTATION, 40),
            &repeated(CELL_SET, 64),
            &repeated(SEED, 64),
        ));
        assert!(!session.authorizes_world(
            &repeated('a', 64),
            &repeated(IMPLEMENTATION, 40),
            &repeated(CELL_SET, 64),
            &repeated(SEED, 64),
        ));
        assert_eq!(session.seed_commitment_sha256(), repeated(SEED, 64));
        assert_eq!(session.run_nonce_sha256(), repeated(NONCE, 64));
        assert_eq!(session.authority_policy_sha256(), repeated('8', 64));
        assert_eq!(
            session.ledger_namespace_sha256(),
            trusted.ledger_namespace_sha256()
        );
        assert_eq!(
            session.validity_interval(),
            (
                authorization.claims.issued_at_unix_seconds,
                authorization.claims.expires_at_unix_seconds,
            )
        );
        let marker = ledger.join(repeated(NONCE, 64));
        assert!(marker.is_file());
        assert_eq!(
            fs::read_to_string(marker).unwrap(),
            session.authorization_digest_sha256()
        );
    });
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn canonical_payload_denies_unknown_fields_and_tamper() {
    let key = SigningKey::from_bytes(&[12; 32]);
    let ledger = directory();
    let trusted = config_for(&key, 8, &ledger);
    let mut auth = authorization(&key, trusted.ledger_namespace_sha256());

    auth.claims.issued_at_unix_seconds -= 1;
    assert_eq!(
        refused(verify_and_consume(&auth, &trusted)),
        AuthorityError::SignatureRefused
    );

    let mut value =
        serde_json::to_value(authorization(&key, trusted.ledger_namespace_sha256())).unwrap();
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
    assert_eq!(
        SignedAuthorization::from_json(&vec![b' '; 65_537]).unwrap_err(),
        AuthorityError::AuthorizationTooLarge
    );
    let mut oversized_struct = authorization(&key, trusted.ledger_namespace_sha256());
    oversized_struct.signature_hex = "a".repeat(65_536);
    assert_eq!(
        refused(verify_and_consume(&oversized_struct, &trusted)),
        AuthorityError::AuthorizationTooLarge
    );
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn wrong_signature_or_trusted_key_refuses() {
    let signer = SigningKey::from_bytes(&[13; 32]);
    let wrong_key = SigningKey::from_bytes(&[14; 32]);
    let ledger = directory();
    let signer_config = config_for(&signer, 8, &ledger);
    let wrong_config = config_for(&wrong_key, 8, &ledger);
    let authorization = authorization(&signer, signer_config.ledger_namespace_sha256());
    assert_eq!(
        refused(verify_and_consume(&authorization, &wrong_config)),
        AuthorityError::SignatureRefused
    );
    let mut malformed = authorization;
    malformed.signature_hex.replace_range(0..2, "00");
    assert_eq!(
        refused(verify_and_consume(&malformed, &signer_config)),
        AuthorityError::SignatureRefused
    );
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn every_frozen_identity_substitution_refuses_even_when_resigned() {
    let key = SigningKey::from_bytes(&[15; 32]);
    let ledger = directory();
    let trusted = config_for(&key, 32, &ledger);
    let base = authorization(&key, trusted.ledger_namespace_sha256());

    for mutate in 0..8 {
        let mut candidate = base.clone();
        match mutate {
            0 => candidate.claims.preregistration_fixture_sha256 = repeated('a', 64),
            1 => candidate.claims.frozen_implementation_commit = repeated('a', 40),
            2 => candidate.claims.review_target_commit = repeated('a', 40),
            3 => candidate.claims.tracked_review_report_sha256 = repeated('a', 64),
            4 => candidate.claims.canonical_heldout_cell_set_sha256 = repeated('a', 64),
            5 => candidate.claims.seed_commitment_sha256 = repeated('a', 64),
            6 => candidate.claims.ledger_namespace_sha256 = repeated('a', 64),
            7 => candidate.claims.authority_policy_sha256 = repeated('a', 64),
            _ => unreachable!(),
        }
        resign(&key, &mut candidate);
        assert_eq!(
            refused(verify_and_consume(&candidate, &trusted)),
            AuthorityError::IdentityRefused
        );
    }
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn stable_ledger_handle_refuses_path_replacement() {
    let key = SigningKey::from_bytes(&[20; 32]);
    let ledger = directory();
    let trusted = config_for(&key, 8, &ledger);
    let authorization = authorization(&key, trusted.ledger_namespace_sha256());
    let displaced = ledger.with_extension("displaced");
    fs::rename(&ledger, &displaced).unwrap();
    fs::create_dir(&ledger).unwrap();

    assert_eq!(
        refused(verify_and_consume(&authorization, &trusted)),
        AuthorityError::LedgerRefused
    );
    assert!(!ledger.join(repeated(NONCE, 64)).exists());
    fs::remove_dir_all(ledger).unwrap();
    fs::remove_dir_all(displaced).unwrap();
}

#[test]
fn nonce_shape_single_run_and_nonproduction_disposition_are_mandatory() {
    let key = SigningKey::from_bytes(&[16; 32]);
    let ledger = directory();
    let trusted = config_for(&key, 16, &ledger);
    let base = authorization(&key, trusted.ledger_namespace_sha256());

    let mut mutations = Vec::new();
    let mut value = base.clone();
    value.claims.schema_version = "ratahq.standing-successor-signed-authorization.v6".into();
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
            refused(verify_and_consume(&candidate, &trusted)),
            AuthorityError::IdentityRefused
        );
    }
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn replay_and_concurrent_consumption_allow_exactly_one_success() {
    let key = SigningKey::from_bytes(&[17; 32]);
    let ledger = directory();
    let trusted = Arc::new(config_for(&key, 8, &ledger));
    let authorization = Arc::new(authorization(&key, trusted.ledger_namespace_sha256()));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let trusted = Arc::clone(&trusted);
        let authorization = Arc::clone(&authorization);
        handles.push(thread::spawn(move || {
            verify_and_consume(&authorization, &trusted)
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
        refused(verify_and_consume(&authorization, &trusted)),
        AuthorityError::AlreadyConsumed
    );
    fs::remove_dir_all(ledger).unwrap();
}

#[test]
fn ledger_must_preexist_be_real_and_remain_under_frozen_cap() {
    let key = SigningKey::from_bytes(&[18; 32]);
    let missing = std::env::temp_dir().join(format!(
        "ratahq-missing-ledger-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    assert!(matches!(
        try_config_for(&key, 1, &missing),
        Err(AuthorityError::LedgerRefused)
    ));

    let ledger = directory();
    let trusted = config_for(&key, 1, &ledger);
    let authorization = authorization(&key, trusted.ledger_namespace_sha256());
    fs::write(ledger.join(repeated('a', 64)), b"already-consumed").unwrap();
    assert_eq!(
        refused(verify_and_consume(&authorization, &trusted)),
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
    let target = directory();
    let link = target.with_extension("link");
    symlink(&target, &link).unwrap();
    assert!(matches!(
        try_config_for(&key, 8, &link),
        Err(AuthorityError::LedgerRefused)
    ));
    fs::remove_file(link).unwrap();
    fs::remove_dir_all(target).unwrap();
}
