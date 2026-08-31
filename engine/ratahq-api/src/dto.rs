//! Version-one wire shapes that are independent of domain orchestration.
//!
//! Domain commands and outcomes remain service types. Every request is decoded into an adapter-
//! owned wire value and is explicitly converted into the owning service's command. The committed
//! OpenAPI/JSON Schema bundle is authoritative; serde derives are implementation checks, not the
//! public contract.

use std::fmt;

use axum::{
    body::Body,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use ratahq_engine::{
    AnchorDesignation, DisplayAnnex, Observation, SignedControlReceipt, SubjectId,
};
use ratahq_service::{
    ClientLifecycleAction, ClientLifecycleCommand, ConsumerSubmissionCommand,
    ManagementOnboardingCommand, SnapshotInput,
};

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(try_from = "TokenRequestWire")]
pub struct TokenRequest {
    pub client_id: String,
    pub client_assertion_type: String,
    pub client_assertion: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TokenRequestWire {
    client_id: String,
    client_assertion_type: String,
    client_assertion: String,
}

impl TryFrom<TokenRequestWire> for TokenRequest {
    type Error = String;

    fn try_from(value: TokenRequestWire) -> Result<Self, Self::Error> {
        ratahq_service::validate_consumer_identifier(&value.client_id)
            .map_err(|_| "client_id is not a canonical consumer identifier".to_owned())?;
        if value.client_assertion_type != ratahq_service::client_auth::CLIENT_ASSERTION_TYPE {
            return Err("client_assertion_type is unsupported".to_owned());
        }
        if value.client_assertion.is_empty() || value.client_assertion.chars().count() > 8_192 {
            return Err("client_assertion must contain 1 through 8192 characters".to_owned());
        }
        Ok(Self {
            client_id: value.client_id,
            client_assertion_type: value.client_assertion_type,
            client_assertion: value.client_assertion,
        })
    }
}

impl fmt::Debug for TokenRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TokenRequest")
            .field("client_id", &self.client_id)
            .field("client_assertion_type", &self.client_assertion_type)
            .field("client_assertion", &"[REDACTED]")
            .finish()
    }
}

#[derive(Clone, Eq, PartialEq, Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_at: u64,
    pub scope: Vec<String>,
}

/// Public onboarding JSON. The idempotency key is deliberately absent: consequential request
/// identity is carried only by the `Idempotency-Key` header.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ManagementOnboardingRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub application_id: String,
}

impl ManagementOnboardingRequest {
    pub fn into_command(self, idempotency_key: String) -> ManagementOnboardingCommand {
        ManagementOnboardingCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            application_id: self.application_id,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "action", rename_all = "kebab-case")]
pub enum ClientLifecycleActionRequest {
    RotateKey {
        #[serde(deserialize_with = "consumer_identifier::deserialize")]
        key_id: String,
        #[serde(with = "ed25519_public_key")]
        verifying_key: [u8; 32],
    },
    DisableAuthority,
}

mod consumer_identifier {
    use serde::{Deserialize, Deserializer, de::Error as _};

    pub fn deserialize<'de, D>(deserializer: D) -> Result<String, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        ratahq_service::validate_consumer_identifier(&value)
            .map_err(|_| D::Error::custom("identifier is not canonical"))?;
        Ok(value)
    }
}

mod ed25519_public_key {
    use serde::{Deserialize, Deserializer, Serializer, de::Error as _};

    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

    pub fn serialize<S>(value: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut encoded = String::with_capacity(43);
        for chunk in value.chunks(3) {
            let word = (u32::from(chunk[0]) << 16)
                | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
                | u32::from(*chunk.get(2).unwrap_or(&0));
            encoded.push(char::from(ALPHABET[((word >> 18) & 63) as usize]));
            encoded.push(char::from(ALPHABET[((word >> 12) & 63) as usize]));
            if chunk.len() > 1 {
                encoded.push(char::from(ALPHABET[((word >> 6) & 63) as usize]));
            }
            if chunk.len() > 2 {
                encoded.push(char::from(ALPHABET[(word & 63) as usize]));
            }
        }
        serializer.serialize_str(&encoded)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[u8; 32], D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = String::deserialize(deserializer)?;
        if encoded.len() != 43 || encoded.as_bytes()[42] == b'=' {
            return Err(D::Error::custom(
                "verifying_key must be 43 unpadded base64url characters",
            ));
        }
        let mut sextets = [0_u8; 43];
        for (slot, byte) in sextets.iter_mut().zip(encoded.bytes()) {
            *slot = ALPHABET
                .iter()
                .position(|candidate| *candidate == byte)
                .and_then(|index| u8::try_from(index).ok())
                .ok_or_else(|| D::Error::custom("verifying_key is not canonical base64url"))?;
        }
        if sextets[42] & 0b11 != 0 {
            return Err(D::Error::custom(
                "verifying_key has noncanonical base64url tail bits",
            ));
        }
        let mut decoded = [0_u8; 32];
        let mut output = 0;
        for group in sextets.chunks(4) {
            let word = (u32::from(group[0]) << 18)
                | (u32::from(group[1]) << 12)
                | (u32::from(*group.get(2).unwrap_or(&0)) << 6)
                | u32::from(*group.get(3).unwrap_or(&0));
            for shift in [16, 8, 0] {
                if output < decoded.len() {
                    decoded[output] = ((word >> shift) & 0xff) as u8;
                    output += 1;
                }
            }
        }
        Ok(decoded)
    }
}

impl From<ClientLifecycleActionRequest> for ClientLifecycleAction {
    fn from(value: ClientLifecycleActionRequest) -> Self {
        match value {
            ClientLifecycleActionRequest::RotateKey {
                key_id,
                verifying_key,
            } => Self::RotateKey {
                key_id,
                verifying_key,
            },
            ClientLifecycleActionRequest::DisableAuthority => Self::DisableAuthority,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClientLifecycleRequest {
    pub created_at_unix_seconds: u64,
    pub expected_client_epoch: u64,
    pub expected_key_epoch: u64,
    pub expected_grant_epoch: u64,
    pub action: ClientLifecycleActionRequest,
}

impl ClientLifecycleRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        client_id: String,
    ) -> ClientLifecycleCommand {
        ClientLifecycleCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            client_id,
            expected_client_epoch: self.expected_client_epoch,
            expected_key_epoch: self.expected_key_epoch,
            expected_grant_epoch: self.expected_grant_epoch,
            action: self.action.into(),
        }
    }
}

/// Public snapshot JSON, kept distinct from the engine/service input even where its fields have
/// the same v1 representation. This prevents a future domain serde change from silently changing
/// the external API.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotRequest {
    pub snapshot_epoch: ratahq_engine::SnapshotEpoch,
    pub subjects: Vec<SubjectId>,
    pub anchors: Vec<AnchorDesignation>,
    pub observations: Vec<Observation>,
    #[serde(default)]
    pub display: DisplayAnnex,
}

impl From<SnapshotRequest> for SnapshotInput {
    fn from(value: SnapshotRequest) -> Self {
        Self {
            snapshot_epoch: value.snapshot_epoch,
            subjects: value.subjects,
            anchors: value.anchors,
            observations: value.observations,
            display: value.display,
        }
    }
}

/// Public trust-submission JSON. Authority coordinates and idempotency are not body fields.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConsumerSubmissionRequest {
    pub created_at_unix_seconds: u64,
    pub expected_grant_epoch: u64,
    pub snapshot: SnapshotRequest,
    pub evidence: Vec<SignedControlReceipt>,
}

impl ConsumerSubmissionRequest {
    pub fn into_command(self, idempotency_key: String) -> ConsumerSubmissionCommand {
        ConsumerSubmissionCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            expected_grant_epoch: self.expected_grant_epoch,
            snapshot: self.snapshot.into(),
            evidence: self.evidence,
        }
    }
}

impl fmt::Debug for TokenResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TokenResponse")
            .field("access_token", &"[REDACTED]")
            .field("token_type", &self.token_type)
            .field("expires_at", &self.expires_at)
            .field("scope", &self.scope)
            .finish()
    }
}

/// Public operation views expose the typed result once. The owning service keeps exact canonical
/// bytes for replay comparison; returning those bytes as a second JSON integer array would leak
/// an internal persistence representation and double large responses.
#[derive(Clone, Eq, PartialEq)]
pub struct CanonicalOperationResponse {
    body: Vec<u8>,
}

impl<T> From<ratahq_service::OperationView<T>> for CanonicalOperationResponse {
    fn from(value: ratahq_service::OperationView<T>) -> Self {
        let mut body = Vec::with_capacity(value.result_bytes.len().saturating_add(11));
        body.extend_from_slice(b"{\"result\":");
        body.extend_from_slice(&value.result_bytes);
        body.push(b'}');
        Self { body }
    }
}

impl fmt::Debug for CanonicalOperationResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CanonicalOperationResponse")
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

impl IntoResponse for CanonicalOperationResponse {
    fn into_response(self) -> Response {
        let mut response = Response::new(Body::from(self.body));
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        response
    }
}
