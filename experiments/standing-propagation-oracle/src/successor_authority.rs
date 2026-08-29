//! Signed, single-use authority boundary for a descriptive held-out successor run.
//!
//! This module authenticates and consumes authority. It deliberately has no seed-reading,
//! world-generation, mechanism, calibration, or reporting API.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(target_os = "linux")]
use std::os::fd::AsRawFd;
#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[allow(dead_code)]
pub const SIGNED_AUTHORIZATION_SCHEMA_V4: &str =
    "ratahq.standing-successor-signed-authorization.v4";
#[allow(dead_code)]
pub const SIGNATURE_DOMAIN_V4: &str = "ratahq/standing-successor/v4/held-out-authorization";
pub const SIGNED_AUTHORIZATION_SCHEMA: &str = "ratahq.standing-successor-signed-authorization.v5";
pub const SIGNATURE_DOMAIN: &str = "ratahq/standing-successor/v5/held-out-authorization";
const AUTHORIZATION_JSON_MAX_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedAuthorizationClaims {
    pub schema_version: String,
    pub signature_domain: String,
    pub preregistration_fixture_sha256: String,
    pub frozen_implementation_commit: String,
    pub review_target_commit: String,
    pub tracked_review_report_sha256: String,
    pub canonical_heldout_cell_set_sha256: String,
    pub seed_commitment_sha256: String,
    pub ledger_namespace_sha256: String,
    pub authority_policy_sha256: String,
    pub run_nonce_sha256: String,
    pub issued_at_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
    pub max_runs: u32,
    pub descriptive_only: bool,
    pub production_authorized: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedAuthorization {
    pub claims: SignedAuthorizationClaims,
    pub signature_hex: String,
}

impl SignedAuthorization {
    pub fn from_json(bytes: &[u8]) -> Result<Self, AuthorityError> {
        if bytes.len() > AUTHORIZATION_JSON_MAX_BYTES {
            return Err(AuthorityError::AuthorizationTooLarge);
        }
        let mut deserializer = serde_json::Deserializer::from_slice(bytes);
        let authorization = Self::deserialize(&mut deserializer)
            .map_err(|_| AuthorityError::MalformedAuthorization)?;
        deserializer
            .end()
            .map_err(|_| AuthorityError::MalformedAuthorization)?;
        Ok(authorization)
    }

    pub fn canonical_claims_bytes(&self) -> Result<Vec<u8>, AuthorityError> {
        serde_json::to_vec(&self.claims).map_err(|_| AuthorityError::MalformedAuthorization)
    }
}

pub struct TrustedAuthorityConfig {
    verification_key: [u8; 32],
    preregistration_fixture_sha256: String,
    frozen_implementation_commit: String,
    review_target_commit: String,
    tracked_review_report_sha256: String,
    canonical_heldout_cell_set_sha256: String,
    seed_commitment_sha256: String,
    authority_policy_sha256: String,
    max_validity_window_seconds: u64,
    max_ledger_entries: usize,
    ledger: LedgerDirectory,
}

struct LedgerDirectory {
    canonical_path: PathBuf,
    namespace_sha256: String,
    handle: File,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
}

impl TrustedAuthorityConfig {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        verification_key_hex: &str,
        preregistration_fixture_sha256: &str,
        frozen_implementation_commit: &str,
        review_target_commit: &str,
        tracked_review_report_sha256: &str,
        canonical_heldout_cell_set_sha256: &str,
        seed_commitment_sha256: &str,
        authority_policy_sha256: &str,
        ledger_directory: &Path,
        max_validity_window_seconds: u64,
        max_ledger_entries: usize,
    ) -> Result<Self, AuthorityError> {
        if !is_lower_hex(preregistration_fixture_sha256, 64)
            || !is_lower_hex(frozen_implementation_commit, 40)
            || !is_lower_hex(review_target_commit, 40)
            || !is_lower_hex(tracked_review_report_sha256, 64)
            || !is_lower_hex(canonical_heldout_cell_set_sha256, 64)
            || !is_lower_hex(seed_commitment_sha256, 64)
            || !is_lower_hex(authority_policy_sha256, 64)
            || max_validity_window_seconds == 0
            || max_ledger_entries == 0
        {
            return Err(AuthorityError::InvalidTrustedConfig);
        }
        let verification_key =
            decode_array::<32>(verification_key_hex).ok_or(AuthorityError::InvalidTrustedConfig)?;
        VerifyingKey::from_bytes(&verification_key)
            .map_err(|_| AuthorityError::InvalidTrustedConfig)?;
        let ledger = LedgerDirectory::open(ledger_directory)?;
        Ok(Self {
            verification_key,
            preregistration_fixture_sha256: preregistration_fixture_sha256.to_owned(),
            frozen_implementation_commit: frozen_implementation_commit.to_owned(),
            review_target_commit: review_target_commit.to_owned(),
            tracked_review_report_sha256: tracked_review_report_sha256.to_owned(),
            canonical_heldout_cell_set_sha256: canonical_heldout_cell_set_sha256.to_owned(),
            seed_commitment_sha256: seed_commitment_sha256.to_owned(),
            authority_policy_sha256: authority_policy_sha256.to_owned(),
            max_validity_window_seconds,
            max_ledger_entries,
            ledger,
        })
    }

    #[allow(dead_code)]
    pub(crate) fn ledger_namespace_sha256(&self) -> &str {
        &self.ledger.namespace_sha256
    }
}

impl LedgerDirectory {
    fn open(path: &Path) -> Result<Self, AuthorityError> {
        let path_metadata =
            fs::symlink_metadata(path).map_err(|_| AuthorityError::LedgerRefused)?;
        if path_metadata.file_type().is_symlink() || !path_metadata.is_dir() {
            return Err(AuthorityError::LedgerRefused);
        }
        let canonical_path = fs::canonicalize(path).map_err(|_| AuthorityError::LedgerRefused)?;
        let canonical_text = canonical_path
            .to_str()
            .ok_or(AuthorityError::InvalidTrustedConfig)?;
        let handle = File::open(&canonical_path).map_err(|_| AuthorityError::LedgerRefused)?;
        let handle_metadata = handle
            .metadata()
            .map_err(|_| AuthorityError::LedgerRefused)?;
        if !handle_metadata.is_dir() {
            return Err(AuthorityError::LedgerRefused);
        }
        #[cfg(unix)]
        if path_metadata.dev() != handle_metadata.dev()
            || path_metadata.ino() != handle_metadata.ino()
        {
            return Err(AuthorityError::LedgerRefused);
        }
        Ok(Self {
            namespace_sha256: sha256_hex(canonical_text.as_bytes()),
            canonical_path,
            #[cfg(unix)]
            device: handle_metadata.dev(),
            #[cfg(unix)]
            inode: handle_metadata.ino(),
            handle,
        })
    }

    fn validate_bound_identity(&self) -> Result<(), AuthorityError> {
        let path_metadata = fs::symlink_metadata(&self.canonical_path)
            .map_err(|_| AuthorityError::LedgerRefused)?;
        if path_metadata.file_type().is_symlink() || !path_metadata.is_dir() {
            return Err(AuthorityError::LedgerRefused);
        }
        #[cfg(unix)]
        if path_metadata.dev() != self.device || path_metadata.ino() != self.inode {
            return Err(AuthorityError::LedgerRefused);
        }
        Ok(())
    }

    /// Linux resolves children below the already-open directory descriptor. Other supported
    /// platforms retain the stable handle and compare directory identity immediately before and
    /// after mutation; same-user or privileged namespace replacement remains outside this local
    /// ledger's threat model and requires an OS-backed service for stronger rollback resistance.
    fn operation_path(&self) -> PathBuf {
        #[cfg(target_os = "linux")]
        {
            return PathBuf::from(format!("/proc/self/fd/{}", self.handle.as_raw_fd()));
        }
        #[cfg(not(target_os = "linux"))]
        self.canonical_path.clone()
    }
}

/// A capability created only after signature, identity, time, cap, and durable-consumption checks.
///
/// It intentionally implements neither `Clone`, `Debug`, nor any serialization trait.
#[allow(dead_code)]
pub struct ConsumedHeldOutPermit {
    authorization_digest_sha256: String,
    verification_key_sha256: String,
    preregistration_fixture_sha256: String,
    frozen_implementation_commit: String,
    review_target_commit: String,
    tracked_review_report_sha256: String,
    canonical_heldout_cell_set_sha256: String,
    seed_commitment_sha256: String,
    ledger_namespace_sha256: String,
    authority_policy_sha256: String,
    run_nonce_sha256: String,
    issued_at_unix_seconds: u64,
    expires_at_unix_seconds: u64,
}

impl ConsumedHeldOutPermit {
    /// Opens the only active session represented by this consumed authority.
    ///
    /// The permit is moved into the call and the session borrow cannot escape the callback. This
    /// makes one durable consumption correspond to one process-local run session rather than an
    /// indefinitely reusable bearer object.
    pub fn enter<R>(self, operation: impl FnOnce(&ActiveHeldOutSession) -> R) -> R {
        let session = ActiveHeldOutSession { permit: self };
        operation(&session)
    }
}

/// A non-cloneable, non-serializable borrow scoped to one held-out run.
pub struct ActiveHeldOutSession {
    permit: ConsumedHeldOutPermit,
}

#[allow(dead_code)]
impl ActiveHeldOutSession {
    pub fn authorization_digest_sha256(&self) -> &str {
        &self.permit.authorization_digest_sha256
    }

    pub fn seed_commitment_sha256(&self) -> &str {
        &self.permit.seed_commitment_sha256
    }

    pub(crate) fn ledger_namespace_sha256(&self) -> &str {
        &self.permit.ledger_namespace_sha256
    }

    pub(crate) fn authority_policy_sha256(&self) -> &str {
        &self.permit.authority_policy_sha256
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn authorizes_run(
        &self,
        preregistration_fixture_sha256: &str,
        frozen_implementation_commit: &str,
        review_target_commit: &str,
        tracked_review_report_sha256: &str,
        canonical_heldout_cell_set_sha256: &str,
        seed_commitment_sha256: &str,
    ) -> bool {
        self.is_live()
            && self.permit.preregistration_fixture_sha256 == preregistration_fixture_sha256
            && self.permit.frozen_implementation_commit == frozen_implementation_commit
            && self.permit.review_target_commit == review_target_commit
            && self.permit.tracked_review_report_sha256 == tracked_review_report_sha256
            && self.permit.canonical_heldout_cell_set_sha256 == canonical_heldout_cell_set_sha256
            && self.permit.seed_commitment_sha256 == seed_commitment_sha256
    }

    pub(crate) fn authorizes_seed_commitment(&self, seed_commitment_sha256: &str) -> bool {
        self.is_live() && self.permit.seed_commitment_sha256 == seed_commitment_sha256
    }

    /// Rechecks expiry and the complete identity needed before held-out seed derivation.
    pub fn authorizes_world(
        &self,
        preregistration_fixture_sha256: &str,
        frozen_implementation_commit: &str,
        canonical_heldout_cell_set_sha256: &str,
        seed_commitment_sha256: &str,
    ) -> bool {
        self.is_live()
            && self.permit.preregistration_fixture_sha256 == preregistration_fixture_sha256
            && self.permit.frozen_implementation_commit == frozen_implementation_commit
            && self.permit.canonical_heldout_cell_set_sha256 == canonical_heldout_cell_set_sha256
            && self.permit.seed_commitment_sha256 == seed_commitment_sha256
    }

    /// Rechecks the expiry and exact execution/report identities at a lower held-out seam.
    pub fn authorizes_execution(
        &self,
        preregistration_fixture_sha256: &str,
        frozen_implementation_commit: &str,
        canonical_heldout_cell_set_sha256: &str,
    ) -> bool {
        self.is_live()
            && self.permit.preregistration_fixture_sha256 == preregistration_fixture_sha256
            && self.permit.frozen_implementation_commit == frozen_implementation_commit
            && self.permit.canonical_heldout_cell_set_sha256 == canonical_heldout_cell_set_sha256
    }

    pub(crate) fn run_nonce_sha256(&self) -> &str {
        &self.permit.run_nonce_sha256
    }

    pub(crate) fn verification_key_sha256(&self) -> &str {
        &self.permit.verification_key_sha256
    }

    pub(crate) fn validity_interval(&self) -> (u64, u64) {
        (
            self.permit.issued_at_unix_seconds,
            self.permit.expires_at_unix_seconds,
        )
    }

    fn is_live(&self) -> bool {
        current_unix_seconds().is_ok_and(|now| {
            now >= self.permit.issued_at_unix_seconds && now < self.permit.expires_at_unix_seconds
        })
    }
}

#[derive(Debug, Error, Eq, PartialEq)]
pub enum AuthorityError {
    #[error("signed authorization exceeds the exact byte cap")]
    AuthorizationTooLarge,
    #[error("malformed signed authorization")]
    MalformedAuthorization,
    #[error("invalid trusted authority configuration")]
    InvalidTrustedConfig,
    #[error("authorization signature refused")]
    SignatureRefused,
    #[error("authorization identity or disposition refused")]
    IdentityRefused,
    #[error("authorization validity interval refused")]
    TimeRefused,
    #[error("consumption ledger refused")]
    LedgerRefused,
    #[error("authorization nonce is already consumed")]
    AlreadyConsumed,
    #[error("consumption ledger capacity reached")]
    LedgerCapacityReached,
    #[error("durable authorization consumption failed")]
    ConsumptionFailed,
}

pub(crate) fn verify_and_consume(
    authorization: &SignedAuthorization,
    trusted: &TrustedAuthorityConfig,
) -> Result<ConsumedHeldOutPermit, AuthorityError> {
    verify_and_consume_at(authorization, trusted, current_unix_seconds()?)
}

fn verify_and_consume_at(
    authorization: &SignedAuthorization,
    trusted: &TrustedAuthorityConfig,
    now_unix_seconds: u64,
) -> Result<ConsumedHeldOutPermit, AuthorityError> {
    let canonical_authorization =
        serde_json::to_vec(authorization).map_err(|_| AuthorityError::MalformedAuthorization)?;
    if canonical_authorization.len() > AUTHORIZATION_JSON_MAX_BYTES {
        return Err(AuthorityError::AuthorizationTooLarge);
    }
    let claims = &authorization.claims;
    validate_claims(claims, trusted, now_unix_seconds)?;
    let claims_bytes = authorization.canonical_claims_bytes()?;
    let signature_bytes =
        decode_array::<64>(&authorization.signature_hex).ok_or(AuthorityError::SignatureRefused)?;
    let signature = Signature::from_bytes(&signature_bytes);
    let key = VerifyingKey::from_bytes(&trusted.verification_key)
        .map_err(|_| AuthorityError::InvalidTrustedConfig)?;
    key.verify_strict(&claims_bytes, &signature)
        .map_err(|_| AuthorityError::SignatureRefused)?;

    trusted.ledger.validate_bound_identity()?;
    let operation_directory = trusted.ledger.operation_path();
    let entry_count = fs::read_dir(&operation_directory)
        .map_err(|_| AuthorityError::LedgerRefused)?
        .try_fold(0usize, |count, entry| {
            entry
                .map(|_| count.saturating_add(1))
                .map_err(|_| AuthorityError::LedgerRefused)
        })?;
    if entry_count >= trusted.max_ledger_entries {
        return Err(AuthorityError::LedgerCapacityReached);
    }

    // A validated lowercase hexadecimal nonce cannot contain a separator; therefore this join is
    // exactly one child named by the nonce and cannot escape or alias the ledger directory.
    let marker_path = operation_directory.join(&claims.run_nonce_sha256);
    let authorization_digest_sha256 = sha256_hex(&canonical_authorization);
    let mut marker = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&marker_path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(AuthorityError::AlreadyConsumed);
        }
        Err(_) => return Err(AuthorityError::ConsumptionFailed),
    };

    // Once create_new succeeds every later failure leaves the marker in place: authority fails
    // closed and cannot be retried after an uncertain durability outcome.
    marker
        .write_all(authorization_digest_sha256.as_bytes())
        .and_then(|()| marker.sync_all())
        .map_err(|_| AuthorityError::ConsumptionFailed)?;
    trusted
        .ledger
        .handle
        .sync_all()
        .map_err(|_| AuthorityError::ConsumptionFailed)?;
    trusted.ledger.validate_bound_identity()?;

    Ok(ConsumedHeldOutPermit {
        authorization_digest_sha256,
        verification_key_sha256: sha256_hex(&trusted.verification_key),
        preregistration_fixture_sha256: claims.preregistration_fixture_sha256.clone(),
        frozen_implementation_commit: claims.frozen_implementation_commit.clone(),
        review_target_commit: claims.review_target_commit.clone(),
        tracked_review_report_sha256: claims.tracked_review_report_sha256.clone(),
        canonical_heldout_cell_set_sha256: claims.canonical_heldout_cell_set_sha256.clone(),
        seed_commitment_sha256: claims.seed_commitment_sha256.clone(),
        ledger_namespace_sha256: claims.ledger_namespace_sha256.clone(),
        authority_policy_sha256: claims.authority_policy_sha256.clone(),
        run_nonce_sha256: claims.run_nonce_sha256.clone(),
        issued_at_unix_seconds: claims.issued_at_unix_seconds,
        expires_at_unix_seconds: claims.expires_at_unix_seconds,
    })
}

fn validate_claims(
    claims: &SignedAuthorizationClaims,
    trusted: &TrustedAuthorityConfig,
    now: u64,
) -> Result<(), AuthorityError> {
    if claims.schema_version != SIGNED_AUTHORIZATION_SCHEMA
        || claims.signature_domain != SIGNATURE_DOMAIN
        || claims.preregistration_fixture_sha256 != trusted.preregistration_fixture_sha256
        || claims.frozen_implementation_commit != trusted.frozen_implementation_commit
        || claims.review_target_commit != trusted.review_target_commit
        || claims.tracked_review_report_sha256 != trusted.tracked_review_report_sha256
        || claims.canonical_heldout_cell_set_sha256 != trusted.canonical_heldout_cell_set_sha256
        || claims.seed_commitment_sha256 != trusted.seed_commitment_sha256
        || claims.ledger_namespace_sha256 != trusted.ledger.namespace_sha256
        || claims.authority_policy_sha256 != trusted.authority_policy_sha256
        || !is_lower_hex(&claims.run_nonce_sha256, 64)
        || claims.max_runs != 1
        || !claims.descriptive_only
        || claims.production_authorized
    {
        return Err(AuthorityError::IdentityRefused);
    }
    let window = claims
        .expires_at_unix_seconds
        .checked_sub(claims.issued_at_unix_seconds)
        .ok_or(AuthorityError::TimeRefused)?;
    if window == 0
        || window > trusted.max_validity_window_seconds
        || now < claims.issued_at_unix_seconds
        || now >= claims.expires_at_unix_seconds
    {
        return Err(AuthorityError::TimeRefused);
    }
    Ok(())
}

fn current_unix_seconds() -> Result<u64, AuthorityError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| AuthorityError::TimeRefused)
        .map(|duration| duration.as_secs())
}

fn decode_array<const N: usize>(value: &str) -> Option<[u8; N]> {
    if !is_lower_hex(value, N * 2) {
        return None;
    }
    let mut bytes = [0u8; N];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        let high = hex_nibble(pair[0])?;
        let low = hex_nibble(pair[1])?;
        bytes[index] = (high << 4) | low;
    }
    Some(bytes)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn is_lower_hex(value: &str, expected_length: usize) -> bool {
    value.len() == expected_length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn setup() -> (
        SigningKey,
        TrustedAuthorityConfig,
        SignedAuthorization,
        std::path::PathBuf,
    ) {
        let signing_key = SigningKey::from_bytes(&[7u8; 32]);
        let key_hex = hex(signing_key.verifying_key().as_bytes());
        let directory = std::env::temp_dir().join(format!(
            "ratahq-authority-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&directory).unwrap();
        let trusted = TrustedAuthorityConfig::new(
            &key_hex,
            &"1".repeat(64),
            &"2".repeat(40),
            &"3".repeat(40),
            &"4".repeat(64),
            &"5".repeat(64),
            &"6".repeat(64),
            &"8".repeat(64),
            &directory,
            600,
            4,
        )
        .unwrap();
        let claims = SignedAuthorizationClaims {
            schema_version: SIGNED_AUTHORIZATION_SCHEMA.to_owned(),
            signature_domain: SIGNATURE_DOMAIN.to_owned(),
            preregistration_fixture_sha256: "1".repeat(64),
            frozen_implementation_commit: "2".repeat(40),
            review_target_commit: "3".repeat(40),
            tracked_review_report_sha256: "4".repeat(64),
            canonical_heldout_cell_set_sha256: "5".repeat(64),
            seed_commitment_sha256: "6".repeat(64),
            ledger_namespace_sha256: trusted.ledger_namespace_sha256().to_owned(),
            authority_policy_sha256: "8".repeat(64),
            run_nonce_sha256: "7".repeat(64),
            issued_at_unix_seconds: 1_000,
            expires_at_unix_seconds: 1_300,
            max_runs: 1,
            descriptive_only: true,
            production_authorized: false,
        };
        let bytes = serde_json::to_vec(&claims).unwrap();
        let authorization = SignedAuthorization {
            claims,
            signature_hex: hex(&signing_key.sign(&bytes).to_bytes()),
        };
        (signing_key, trusted, authorization, directory)
    }

    fn resign(signing_key: &SigningKey, authorization: &mut SignedAuthorization) {
        let bytes = authorization.canonical_claims_bytes().unwrap();
        authorization.signature_hex = hex(&signing_key.sign(&bytes).to_bytes());
    }

    fn refused(result: Result<ConsumedHeldOutPermit, AuthorityError>) -> AuthorityError {
        match result {
            Ok(_) => panic!("authorization unexpectedly accepted"),
            Err(error) => error,
        }
    }

    #[test]
    fn private_clock_rejects_future_expired_and_overlong_authority() {
        let (key, trusted, mut authorization, directory) = setup();
        assert_eq!(
            refused(verify_and_consume_at(&authorization, &trusted, 999)),
            AuthorityError::TimeRefused
        );
        assert_eq!(
            refused(verify_and_consume_at(&authorization, &trusted, 1_300)),
            AuthorityError::TimeRefused
        );
        authorization.claims.expires_at_unix_seconds = 1_601;
        resign(&key, &mut authorization);
        assert_eq!(
            refused(verify_and_consume_at(&authorization, &trusted, 1_100)),
            AuthorityError::TimeRefused
        );
        fs::remove_dir_all(directory).unwrap();
    }
}
