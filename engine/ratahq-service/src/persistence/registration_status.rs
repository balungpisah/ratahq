//! Applicant registration-status proofs.
//!
//! A status check is deliberately a small capability domain of its own.  The downloaded
//! credential proves possession of the applicant's original Ed25519 seed, but it is never
//! exchanged for a workload token and it never reaches a command authorizer.  The service keeps
//! only a digest of the random challenge, verifies the proof against the filed public key, and
//! consumes the challenge in the store after all cryptographic checks have passed.
//!
//! The store persists nonce digests as `sha256:<lowercase hex>`.  The browser proof carries the
//! same digest as unpadded base64url because that is the natural JSON/JWT representation.  The
//! conversion is performed here at the boundary; no raw nonce is written to durable state.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, VerifyingKey};
use ratahq_store::{RegistrationArchiveRecord, StatusChallengeRecord, Store};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::PersistedService;
use crate::{ServiceError, client_auth::validate_consumer_identifier};

/// The exact header type reserved for applicant status proofs.  It is intentionally different
/// from the workload assertion type and is checked before the signature is accepted.
pub const REGISTRATION_STATUS_PROOF_TYPE: &str = "ratahq-registration-status+jwt";

/// The exact audience reserved for status proofs.  This is a proof audience, not a token
/// endpoint audience and cannot be used to obtain a workload bearer.
pub const REGISTRATION_STATUS_PROOF_AUDIENCE: &str = "ratahq-registration-status";

/// Challenges live for two minutes.  The store repeats this upper bound on every write and read.
pub const REGISTRATION_STATUS_CHALLENGE_TTL_SECONDS: u64 = 120;

const STATUS_PROOF_MAX_BYTES: usize = 16 * 1024;
const STATUS_PROOF_MAX_FUTURE_SKEW_SECONDS: u64 = 30;
const STATUS_PROOF_MAX_LIFETIME_SECONDS: u64 = REGISTRATION_STATUS_CHALLENGE_TTL_SECONDS;
const STATUS_ID_MAX_BYTES: usize = 256;

/// Public response from status-challenge issuance.  It contains the one raw nonce only while it
/// is in flight to the applicant; the service stores only its digest.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationStatusChallengeView {
    pub challenge_id: String,
    pub nonce: String,
    pub expires_at_unix_seconds: u64,
    pub proof_audience: String,
    pub proof_type: String,
}

/// Public status projection.  It intentionally contains registration metadata and approval
/// coordinates only; it has no seed, assertion, token, or claim/evidence bytes.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationStatusView {
    pub request_id: String,
    pub application_id: String,
    pub status: String,
    pub filed_at_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
    pub reason: Option<String>,
    pub approved_client_id: Option<String>,
    pub approved_workload_id: Option<String>,
    pub tenant_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusProofHeader {
    alg: String,
    typ: String,
    kid: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusProofClaims {
    iss: String,
    sub: String,
    aud: String,
    iat: u64,
    exp: u64,
    #[serde(default)]
    jti: Option<String>,
    challenge_id: String,
    nonce_digest: String,
    key_id: String,
    verifying_key: String,
}

fn status_refusal(detail: impl Into<String>) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "registration-status-invalid",
        detail: detail.into(),
    }
}

fn durable_read_error(error: ratahq_store::StoreError) -> ServiceError {
    ServiceError::DurableStateUnreadable {
        detail: error.to_string(),
    }
}

fn durable_write_error(error: ratahq_store::StoreError) -> ServiceError {
    ServiceError::PersistenceFailed {
        detail: format!("registration status challenge could not be persisted: {error}"),
    }
}

fn random_bytes<const N: usize>() -> Result<[u8; N], ServiceError> {
    // Use the operating-system CSPRNG via `getrandom::fill` rather than blocking file I/O on
    // `/dev/urandom` inside async tasks. No byte from this function is ever included in a log or
    // error string.
    let mut bytes = [0_u8; N];
    getrandom::fill(&mut bytes).map_err(|error| ServiceError::StartRefused {
        detail: format!("operating-system randomness is unavailable: {error}"),
    })?;
    if bytes.iter().all(|byte| *byte == 0) {
        return Err(ServiceError::StartRefused {
            detail: "operating-system randomness returned an all-zero challenge".to_owned(),
        });
    }
    Ok(bytes)
}

fn challenge_id(bytes: &[u8; 24]) -> String {
    format!("ch_{}", URL_SAFE_NO_PAD.encode(bytes))
}

fn nonce_digest_hex(nonce: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(nonce))
}

fn decode_segment(segment: &str) -> Result<Vec<u8>, ServiceError> {
    if segment.is_empty() || segment.contains('=') || segment.len() % 4 == 1 {
        return Err(status_refusal("status proof encoding is invalid"));
    }
    URL_SAFE_NO_PAD
        .decode(segment)
        .map_err(|_| status_refusal("status proof encoding is invalid"))
}

fn parse_proof(
    proof: &str,
) -> Result<(StatusProofHeader, StatusProofClaims, String, String), ServiceError> {
    if proof.is_empty() || proof.len() > STATUS_PROOF_MAX_BYTES {
        return Err(status_refusal("status proof is invalid"));
    }
    let mut segments = proof.split('.');
    let encoded_header = segments
        .next()
        .ok_or_else(|| status_refusal("status proof is invalid"))?;
    let encoded_claims = segments
        .next()
        .ok_or_else(|| status_refusal("status proof is invalid"))?;
    let encoded_signature = segments
        .next()
        .ok_or_else(|| status_refusal("status proof is invalid"))?;
    if segments.next().is_some()
        || encoded_header.is_empty()
        || encoded_claims.is_empty()
        || encoded_signature.is_empty()
    {
        return Err(status_refusal("status proof is invalid"));
    }
    let header_bytes = decode_segment(encoded_header)?;
    let claims_bytes = decode_segment(encoded_claims)?;
    let header: StatusProofHeader = serde_json::from_slice(&header_bytes)
        .map_err(|_| status_refusal("status proof header is invalid"))?;
    let claims: StatusProofClaims = serde_json::from_slice(&claims_bytes)
        .map_err(|_| status_refusal("status proof claims are invalid"))?;
    Ok((
        header,
        claims,
        format!("{encoded_header}.{encoded_claims}"),
        encoded_signature.to_owned(),
    ))
}

fn base64_digest_to_hex(value: &str) -> Result<String, ServiceError> {
    let decoded = decode_segment(value)?;
    if decoded.len() != 32 {
        return Err(status_refusal("status proof nonce digest is invalid"));
    }
    Ok(format!("sha256:{}", hex::encode(decoded)))
}

fn verify_proof(
    proof: &str,
    challenge: &StatusChallengeRecord,
    now: u64,
) -> Result<(), ServiceError> {
    let (header, claims, signing_input, encoded_signature) = parse_proof(proof)?;
    if header.alg != "EdDSA"
        || header.typ != REGISTRATION_STATUS_PROOF_TYPE
        || header.kid != challenge.key_id
    {
        return Err(status_refusal(
            "status proof header does not match the challenge",
        ));
    }
    if claims.challenge_id != challenge.challenge_id
        || claims.key_id != challenge.key_id
        || claims.nonce_digest.is_empty()
        || base64_digest_to_hex(&claims.nonce_digest)? != challenge.nonce_digest
    {
        return Err(status_refusal("status proof does not match the challenge"));
    }
    let expected_client_id = format!("client-{}", challenge.application_id);
    if claims.iss != expected_client_id
        || claims.sub != expected_client_id
        || claims.aud != REGISTRATION_STATUS_PROOF_AUDIENCE
    {
        return Err(status_refusal(
            "status proof identity or audience is invalid",
        ));
    }
    if claims.jti.as_deref().is_some_and(|jti| {
        jti.is_empty() || jti.len() > STATUS_ID_MAX_BYTES || jti.chars().any(char::is_control)
    }) {
        return Err(status_refusal("status proof identifier is invalid"));
    }
    if claims.exp <= now
        || claims.exp <= claims.iat
        || claims.exp.saturating_sub(claims.iat) > STATUS_PROOF_MAX_LIFETIME_SECONDS
        || claims.iat > now.saturating_add(STATUS_PROOF_MAX_FUTURE_SKEW_SECONDS)
        || now.saturating_sub(claims.iat) > STATUS_PROOF_MAX_LIFETIME_SECONDS
        || claims.iat
            < challenge
                .issued_at_unix_seconds
                .saturating_sub(STATUS_PROOF_MAX_FUTURE_SKEW_SECONDS)
        || claims.exp > challenge.expires_at_unix_seconds
    {
        return Err(status_refusal("status proof time window is invalid"));
    }
    let supplied_key = decode_segment(&claims.verifying_key)?;
    if supplied_key.as_slice() != challenge.verifying_key {
        return Err(status_refusal("status proof key binding is invalid"));
    }
    let verifying_key = VerifyingKey::from_bytes(&challenge.verifying_key)
        .map_err(|_| status_refusal("filed verifying key is invalid"))?;
    let signature_bytes = decode_segment(&encoded_signature)?;
    let signature = Signature::from_slice(&signature_bytes)
        .map_err(|_| status_refusal("status proof signature is invalid"))?;
    verifying_key
        .verify_strict(signing_input.as_bytes(), &signature)
        .map_err(|_| status_refusal("status proof signature is invalid"))
}

fn status_view(archive: &RegistrationArchiveRecord, now: u64) -> RegistrationStatusView {
    let decision = archive.decision.as_ref();
    let status = match decision.map(|decision| decision.status.as_str()) {
        Some("approved") => "approved",
        Some("refused") => "refused",
        _ if now >= archive.pending_expires_at_unix_seconds => "expired",
        _ => "pending",
    };
    RegistrationStatusView {
        request_id: archive.request_id.clone(),
        application_id: archive.application_id.clone(),
        status: status.to_owned(),
        filed_at_unix_seconds: archive.filed_at_unix_seconds,
        expires_at_unix_seconds: archive.pending_expires_at_unix_seconds,
        reason: decision.and_then(|decision| decision.reason.clone()),
        approved_client_id: decision.and_then(|decision| decision.approved_client_id.clone()),
        approved_workload_id: decision.and_then(|decision| decision.approved_workload_id.clone()),
        tenant_id: decision.and_then(|decision| decision.tenant_id.clone()),
    }
}

fn latest_archive(
    archives: Vec<RegistrationArchiveRecord>,
    now: u64,
) -> Option<RegistrationArchiveRecord> {
    archives
        .into_iter()
        .filter(|archive| {
            // Retention is independent of the operation replay horizon.  The status endpoint
            // cannot resurrect an archive beyond its configured deadline.
            now < archive.retention_deadline_unix_seconds
        })
        .max_by(|left, right| {
            (left.filed_at_unix_seconds, &left.request_id)
                .cmp(&(right.filed_at_unix_seconds, &right.request_id))
        })
}

/// Cloneable, lock-free authority for applicant registration-status challenges and proofs.
///
/// Because status challenges and archive lookups depend only on the durable store, the operator
/// principal, and the persistence health status, they can run without borrowing [`crate::RataHqService`]
/// or holding the single-writer service mutex.
pub struct RegistrationStatusAuthority<S: Store> {
    store: std::sync::Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    health: super::PersistenceHealth,
}

impl<S: Store> Clone for RegistrationStatusAuthority<S> {
    fn clone(&self) -> Self {
        Self {
            store: std::sync::Arc::clone(&self.store),
            operator: self.operator.clone(),
            health: self.health.clone(),
        }
    }
}

impl<S: Store> std::fmt::Debug for RegistrationStatusAuthority<S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RegistrationStatusAuthority")
            .field("operator", &self.operator)
            .field("health", &self.health.status())
            .finish_non_exhaustive()
    }
}

impl<S: Store> RegistrationStatusAuthority<S> {
    pub(crate) fn new(
        store: std::sync::Arc<S>,
        operator: ratahq_engine::OperatorPrincipal,
        health: super::PersistenceHealth,
    ) -> Self {
        Self {
            store,
            operator,
            health,
        }
    }

    fn ensure_not_poisoned(&self) -> Result<(), ServiceError> {
        if self.health.status() == super::PersistenceStatus::Poisoned {
            return Err(ServiceError::Poisoned);
        }
        Ok(())
    }

    /// Issue one public applicant-status challenge.  The response is deliberately identical in
    /// shape for a valid unknown identity, a known identity, and a known identity with a wrong
    /// key.  Only the later proof check can discover whether the identity has an archive.
    pub async fn issue_challenge(
        &self,
        application_id: &str,
        key_id: &str,
        verifying_key: [u8; 32],
        now: u64,
    ) -> Result<RegistrationStatusChallengeView, ServiceError> {
        self.ensure_not_poisoned()?;
        if validate_consumer_identifier(application_id).is_err()
            || validate_consumer_identifier(key_id).is_err()
            || VerifyingKey::from_bytes(&verifying_key).is_err()
            || now == 0
        {
            return Err(status_refusal("status challenge identity is invalid"));
        }
        let nonce = random_bytes::<32>()?;
        let challenge_random = random_bytes::<24>()?;
        let challenge = StatusChallengeRecord {
            operator_principal: self.operator.as_str().to_owned(),
            challenge_id: challenge_id(&challenge_random),
            application_id: application_id.to_owned(),
            key_id: key_id.to_owned(),
            verifying_key,
            nonce_digest: nonce_digest_hex(&nonce),
            issued_at_unix_seconds: now,
            expires_at_unix_seconds: now.saturating_add(REGISTRATION_STATUS_CHALLENGE_TTL_SECONDS),
        };
        self.store
            .put_status_challenge(&self.operator, &challenge)
            .await
            .map_err(durable_write_error)?;
        Ok(RegistrationStatusChallengeView {
            challenge_id: challenge.challenge_id,
            nonce: URL_SAFE_NO_PAD.encode(nonce),
            expires_at_unix_seconds: challenge.expires_at_unix_seconds,
            proof_audience: REGISTRATION_STATUS_PROOF_AUDIENCE.to_owned(),
            proof_type: REGISTRATION_STATUS_PROOF_TYPE.to_owned(),
        })
    }

    /// Verify and consume one applicant status proof, then return the latest durable archive for
    /// the identity bound by that proof.  Invalid proofs never consume the challenge; concurrent
    /// valid proofs race at the store's atomic consume and only one can observe a status.
    pub async fn check_status(
        &self,
        challenge_id: &str,
        proof: &str,
        now: u64,
    ) -> Result<Option<RegistrationStatusView>, ServiceError> {
        self.ensure_not_poisoned()?;
        if challenge_id.is_empty()
            || challenge_id.len() > STATUS_ID_MAX_BYTES
            || challenge_id.chars().any(char::is_control)
        {
            return Err(status_refusal("status challenge is invalid"));
        }
        let challenge = self
            .store
            .get_status_challenge(&self.operator, challenge_id)
            .await
            .map_err(durable_read_error)?;
        let Some(challenge) = challenge else {
            return Err(status_refusal(
                "status challenge is invalid or already consumed",
            ));
        };
        verify_proof(proof, &challenge, now)?;
        let consumed = self
            .store
            .consume_status_challenge(&self.operator, challenge_id, now)
            .await
            .map_err(durable_write_error)?;
        let Some(consumed) = consumed else {
            return Err(status_refusal(
                "status challenge is invalid or already consumed",
            ));
        };
        let archives = self
            .store
            .registration_archives(
                &self.operator,
                &consumed.application_id,
                &consumed.key_id,
                &consumed.verifying_key,
            )
            .await
            .map_err(durable_read_error)?;
        Ok(latest_archive(archives, now)
            .as_ref()
            .map(|archive| status_view(archive, now)))
    }
}

impl<S: Store> PersistedService<S> {
    /// Return a cloneable, lock-free handle for applicant registration-status challenges and
    /// status checks.
    pub fn registration_status_authority(&self) -> RegistrationStatusAuthority<S> {
        RegistrationStatusAuthority::new(
            std::sync::Arc::clone(&self.store),
            self.operator.clone(),
            self.health.clone(),
        )
    }

    /// Issue one public applicant-status challenge.  The response is deliberately identical in
    /// shape for a valid unknown identity, a known identity, and a known identity with a wrong
    /// key.  Only the later proof check can discover whether the identity has an archive.
    pub async fn registration_status_challenge(
        &self,
        application_id: &str,
        key_id: &str,
        verifying_key: [u8; 32],
        now: u64,
    ) -> Result<RegistrationStatusChallengeView, ServiceError> {
        self.registration_status_authority()
            .issue_challenge(application_id, key_id, verifying_key, now)
            .await
    }

    /// Verify and consume one applicant status proof, then return the latest durable archive for
    /// the identity bound by that proof.  Invalid proofs never consume the challenge; concurrent
    /// valid proofs race at the store's atomic consume and only one can observe a status.
    pub async fn registration_status(
        &self,
        challenge_id: &str,
        proof: &str,
        now: u64,
    ) -> Result<Option<RegistrationStatusView>, ServiceError> {
        self.registration_status_authority()
            .check_status(challenge_id, proof, now)
            .await
    }

    /// Alias used by API adapters that name the operation after its public route.
    pub async fn issue_registration_status_challenge(
        &self,
        application_id: &str,
        key_id: &str,
        verifying_key: [u8; 32],
        now: u64,
    ) -> Result<RegistrationStatusChallengeView, ServiceError> {
        self.registration_status_authority()
            .issue_challenge(application_id, key_id, verifying_key, now)
            .await
    }

    /// Alias used by API adapters that name the operation after its public route.
    pub async fn check_registration_status(
        &self,
        challenge_id: &str,
        proof: &str,
        now: u64,
    ) -> Result<Option<RegistrationStatusView>, ServiceError> {
        self.registration_status_authority()
            .check_status(challenge_id, proof, now)
            .await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn proof(signing_key: &SigningKey, challenge: &StatusChallengeRecord, now: u64) -> String {
        let header = serde_json::json!({
            "alg": "EdDSA",
            "typ": REGISTRATION_STATUS_PROOF_TYPE,
            "kid": challenge.key_id,
        });
        let claims = serde_json::json!({
            "iss": format!("client-{}", challenge.application_id),
            "sub": format!("client-{}", challenge.application_id),
            "aud": REGISTRATION_STATUS_PROOF_AUDIENCE,
            "iat": now,
            "exp": now + 30,
            "jti": "jti-status-test",
            "challenge_id": challenge.challenge_id,
            "nonce_digest": URL_SAFE_NO_PAD.encode(hex::decode(challenge.nonce_digest.strip_prefix("sha256:").unwrap_or_default()).unwrap_or_default()),
            "key_id": challenge.key_id,
            "verifying_key": URL_SAFE_NO_PAD.encode(signing_key.verifying_key().to_bytes()),
        });
        let encoded_header =
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap_or_default());
        let encoded_claims =
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap_or_default());
        let input = format!("{encoded_header}.{encoded_claims}");
        let signature = signing_key.sign(input.as_bytes());
        format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
    }

    fn challenge(signing_key: &SigningKey) -> StatusChallengeRecord {
        let nonce = [7_u8; 32];
        StatusChallengeRecord {
            operator_principal: "operator-one".to_owned(),
            challenge_id: "ch_test".to_owned(),
            application_id: "application-one".to_owned(),
            key_id: "key-one".to_owned(),
            verifying_key: signing_key.verifying_key().to_bytes(),
            nonce_digest: nonce_digest_hex(&nonce),
            issued_at_unix_seconds: 100,
            expires_at_unix_seconds: 220,
        }
    }

    #[test]
    fn valid_proof_and_wire_digest_are_accepted() {
        let signing_key = SigningKey::from_bytes(&[3_u8; 32]);
        let challenge = challenge(&signing_key);
        let signed = proof(&signing_key, &challenge, 120);
        assert!(verify_proof(&signed, &challenge, 120).is_ok());
    }

    #[test]
    fn wrong_type_audience_key_and_expiry_are_rejected() {
        let signing_key = SigningKey::from_bytes(&[3_u8; 32]);
        let challenge = challenge(&signing_key);
        let signed = proof(&signing_key, &challenge, 120);
        let mut tampered = signed.split('.').map(str::to_owned).collect::<Vec<_>>();
        let mut header: serde_json::Value =
            serde_json::from_slice(&decode_segment(&tampered[0]).unwrap_or_default())
                .unwrap_or_default();
        header["typ"] = serde_json::Value::String("JWT".to_owned());
        tampered[0] = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap_or_default());
        assert!(verify_proof(&tampered.join("."), &challenge, 120).is_err());
        assert!(verify_proof(&signed, &challenge, 221).is_err());
    }

    #[test]
    fn wrong_algorithm_audience_nonce_and_key_binding_are_rejected() {
        let signing_key = SigningKey::from_bytes(&[3_u8; 32]);
        let challenge = challenge(&signing_key);
        let signed = proof(&signing_key, &challenge, 120);
        let mut segments = signed.split('.').map(str::to_owned).collect::<Vec<_>>();

        let mut header = serde_json::from_slice::<serde_json::Value>(
            &decode_segment(&segments[0]).unwrap_or_default(),
        )
        .unwrap_or_default();
        header["alg"] = serde_json::Value::String("none".to_owned());
        segments[0] = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap_or_default());
        assert!(verify_proof(&segments.join("."), &challenge, 120).is_err());

        let mut segments = signed.split('.').map(str::to_owned).collect::<Vec<_>>();
        let mut claims = serde_json::from_slice::<serde_json::Value>(
            &decode_segment(&segments[1]).unwrap_or_default(),
        )
        .unwrap_or_default();
        claims["aud"] = serde_json::Value::String("ratahq-workload-token".to_owned());
        segments[1] = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap_or_default());
        assert!(verify_proof(&segments.join("."), &challenge, 120).is_err());

        let mut segments = signed.split('.').map(str::to_owned).collect::<Vec<_>>();
        let mut claims = serde_json::from_slice::<serde_json::Value>(
            &decode_segment(&segments[1]).unwrap_or_default(),
        )
        .unwrap_or_default();
        claims["nonce_digest"] = URL_SAFE_NO_PAD.encode([8_u8; 32]).into();
        segments[1] = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap_or_default());
        assert!(verify_proof(&segments.join("."), &challenge, 120).is_err());

        let other_key = SigningKey::from_bytes(&[4_u8; 32]);
        let wrong_key_proof = proof(&other_key, &challenge, 120);
        assert!(verify_proof(&wrong_key_proof, &challenge, 120).is_err());
    }

    #[test]
    fn status_projection_derives_expiry_without_maintenance_prune() {
        let archive = RegistrationArchiveRecord {
            operator_principal: "operator-one".to_owned(),
            scope_tenant_id: Some("tenant-one".to_owned()),
            request_id: "request-one".to_owned(),
            application_id: "application-one".to_owned(),
            key_id: "key-one".to_owned(),
            verifying_key: [3_u8; 32],
            contact: "ops@example.test".to_owned(),
            subjects: vec!["subject-one".to_owned()],
            filed_at_unix_seconds: 100,
            pending_expires_at_unix_seconds: 200,
            retention_deadline_unix_seconds: 1_000,
            provenance: "atomic-operation".to_owned(),
            coverage_revision: 1,
            decision: None,
        };
        assert_eq!(status_view(&archive, 200).status, "expired");
        assert_eq!(status_view(&archive, 199).status, "pending");

        let mut decided = archive.clone();
        decided.decision = Some(ratahq_store::RegistrationArchiveDecision {
            status: "approved".to_owned(),
            decided_by_client_id: "operator-client".to_owned(),
            decided_at_unix_seconds: 150,
            operation_id: "operation-one".to_owned(),
            reason: None,
            approved_client_id: Some("client-application-one".to_owned()),
            approved_workload_id: Some("workload-one".to_owned()),
            tenant_id: Some("tenant-one".to_owned()),
        });
        assert_eq!(status_view(&decided, 200).status, "approved");
        if let Some(decision) = decided.decision.as_mut() {
            decision.status = "refused".to_owned();
        }
        assert_eq!(status_view(&decided, 200).status, "refused");
    }

    #[tokio::test]
    async fn authority_issues_challenge_consumes_valid_proof_and_refuses_when_poisoned() {
        use ratahq_engine::OperatorPrincipal;
        use ratahq_store::{InMemoryStore, ServiceStateStore};
        use std::sync::{
            Arc,
            atomic::{AtomicU8, Ordering},
        };

        let signing_key = SigningKey::from_bytes(&[3_u8; 32]);
        let verifying_key = signing_key.verifying_key().to_bytes();
        let operator = OperatorPrincipal::new("operator-one").expect("valid operator principal");
        let store = Arc::new(InMemoryStore::new());
        let health_state = Arc::new(AtomicU8::new(super::super::PersistenceStatus::Ready as u8));
        let health = super::super::PersistenceHealth(Arc::clone(&health_state));
        let authority =
            RegistrationStatusAuthority::new(Arc::clone(&store), operator.clone(), health).clone();

        let archive = RegistrationArchiveRecord {
            operator_principal: operator.as_str().to_owned(),
            scope_tenant_id: Some("tenant-one".to_owned()),
            request_id: "request-one".to_owned(),
            application_id: "application-one".to_owned(),
            key_id: "key-one".to_owned(),
            verifying_key,
            contact: "ops@example.test".to_owned(),
            subjects: vec!["subject-one".to_owned()],
            filed_at_unix_seconds: 100,
            pending_expires_at_unix_seconds: 200,
            retention_deadline_unix_seconds: 1_000,
            provenance: "atomic-operation".to_owned(),
            coverage_revision: 1,
            decision: None,
        };
        store
            .put_registration_archive(&operator, &archive)
            .await
            .expect("archive persists");

        let issued = authority
            .issue_challenge("application-one", "key-one", verifying_key, 110)
            .await
            .expect("challenge issues");
        let nonce_bytes = URL_SAFE_NO_PAD
            .decode(&issued.nonce)
            .expect("nonce decodes");
        let challenge_record = StatusChallengeRecord {
            operator_principal: operator.as_str().to_owned(),
            challenge_id: issued.challenge_id.clone(),
            application_id: "application-one".to_owned(),
            key_id: "key-one".to_owned(),
            verifying_key,
            nonce_digest: nonce_digest_hex(&nonce_bytes),
            issued_at_unix_seconds: 110,
            expires_at_unix_seconds: issued.expires_at_unix_seconds,
        };
        let signed_proof = proof(&signing_key, &challenge_record, 120);

        let status = authority
            .check_status(&issued.challenge_id, &signed_proof, 120)
            .await
            .expect("valid proof succeeds")
            .expect("archive found");
        assert_eq!(status.request_id, "request-one");
        assert_eq!(status.application_id, "application-one");
        assert_eq!(status.status, "pending");

        // Replay of a consumed challenge is refused.
        assert!(
            authority
                .check_status(&issued.challenge_id, &signed_proof, 120)
                .await
                .is_err()
        );

        // Poisoned health refuses both challenge issuance and status check.
        health_state.store(
            super::super::PersistenceStatus::Poisoned as u8,
            Ordering::SeqCst,
        );
        assert!(matches!(
            authority
                .issue_challenge("application-one", "key-one", verifying_key, 125)
                .await,
            Err(ServiceError::Poisoned)
        ));
        assert!(matches!(
            authority
                .check_status(&issued.challenge_id, &signed_proof, 125)
                .await,
            Err(ServiceError::Poisoned)
        ));
    }
}
