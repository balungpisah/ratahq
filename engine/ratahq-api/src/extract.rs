//! Extraction: the operator-token gate, and JSON/query decoding that reports failures in
//! the same problem shape as everything else.

use axum::{
    Json,
    extract::{FromRequest, FromRequestParts, Query, Request, rejection::JsonRejection},
    http::{HeaderName, StatusCode, header, header::AUTHORIZATION, request::Parts},
};
use ratahq_store::Store;
use serde::de::DeserializeOwned;

use crate::{AppState, error::ApiError};

/// Proof that the caller presented the operator token. Constructed only by this extractor,
/// so a handler that names it cannot be reached without the gate having run.
#[derive(Clone, Copy, Debug)]
pub struct OperatorAuth;

/// The one canonical consequential-request key. It is transport metadata rather than part of a
/// domain-shaped JSON body, and duplicate header lines are refused rather than coalesced.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    pub fn into_inner(self) -> String {
        self.0
    }
}

/// Current contribution participation epoch, carried as transport ceremony so Raya's native
/// record body remains byte-for-byte its own vocabulary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExpectedParticipationEpoch(u64);

impl ExpectedParticipationEpoch {
    pub fn into_inner(self) -> u64 {
        self.0
    }
}

/// Opaque grant chosen in an owner-controlled disclosure ceremony. It is transport metadata,
/// distinct from Raya's `entitlement` claim field (why a speaker may make the claim).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnerPresentationGrantId(String);

impl OwnerPresentationGrantId {
    pub fn into_inner(self) -> String {
        self.0
    }
}

impl<S> FromRequestParts<S> for OwnerPresentationGrantId
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let name = HeaderName::from_static("owner-presentation-grant-id");
        let values = parts.headers.get_all(&name);
        let mut iter = values.iter();
        let value = iter.next().ok_or_else(|| ApiError::MalformedRequest {
            reason: "Owner-Presentation-Grant-Id header is required".to_owned(),
        })?;
        if iter.next().is_some() {
            return Err(ApiError::MalformedRequest {
                reason: "Owner-Presentation-Grant-Id header must appear exactly once".to_owned(),
            });
        }
        let value = value.to_str().map_err(|_| ApiError::MalformedRequest {
            reason: "Owner-Presentation-Grant-Id header is not valid ASCII".to_owned(),
        })?;
        if ratahq_service::validate_idempotency_key(value).is_err() {
            return Err(ApiError::MalformedRequest {
                reason: "Owner-Presentation-Grant-Id must be 22..128 URL-safe opaque characters"
                    .to_owned(),
            });
        }
        Ok(Self(value.to_owned()))
    }
}

impl<S> FromRequestParts<S> for ExpectedParticipationEpoch
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let name = HeaderName::from_static("expected-participation-epoch");
        let values = parts.headers.get_all(&name);
        let mut iter = values.iter();
        let value = iter.next().ok_or_else(|| ApiError::MalformedRequest {
            reason: "Expected-Participation-Epoch header is required".to_owned(),
        })?;
        if iter.next().is_some() {
            return Err(ApiError::MalformedRequest {
                reason: "Expected-Participation-Epoch header must appear exactly once".to_owned(),
            });
        }
        let value = value.to_str().map_err(|_| ApiError::MalformedRequest {
            reason: "Expected-Participation-Epoch header is not valid ASCII".to_owned(),
        })?;
        let epoch = value
            .parse::<u64>()
            .map_err(|_| ApiError::MalformedRequest {
                reason: "Expected-Participation-Epoch must be a positive uint64".to_owned(),
            })?;
        if epoch == 0 {
            return Err(ApiError::MalformedRequest {
                reason: "Expected-Participation-Epoch must be a positive uint64".to_owned(),
            });
        }
        Ok(Self(epoch))
    }
}

impl<S> FromRequestParts<S> for IdempotencyKey
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let name = HeaderName::from_static("idempotency-key");
        let values = parts.headers.get_all(&name);
        let mut iter = values.iter();
        let value = iter.next().ok_or_else(|| ApiError::MalformedRequest {
            reason: "Idempotency-Key header is required".to_owned(),
        })?;
        if iter.next().is_some() {
            return Err(ApiError::MalformedRequest {
                reason: "Idempotency-Key header must appear exactly once".to_owned(),
            });
        }
        let value = value.to_str().map_err(|_| ApiError::MalformedRequest {
            reason: "Idempotency-Key header is not valid ASCII".to_owned(),
        })?;
        if ratahq_service::validate_idempotency_key(value).is_err() {
            return Err(ApiError::MalformedRequest {
                reason: "Idempotency-Key must be 22..128 URL-safe opaque characters".to_owned(),
            });
        }
        Ok(Self(value.to_owned()))
    }
}

/// Compare two byte strings without an early exit on the first differing byte.
///
/// Honest limit: this leaks the *length* of the presented token by returning immediately on
/// a length mismatch, exactly as a fixed-length digest comparison would not. That is
/// acceptable for a localhost operator token of at least 16 bytes and is not a claim about
/// the cryptographic stack this repository will eventually adopt.
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference: u8 = 0;
    for (a, b) in left.iter().zip(right.iter()) {
        difference |= a ^ b;
    }
    difference == 0
}

impl<S> FromRequestParts<AppState<S>> for OperatorAuth
where
    S: Store + 'static,
{
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState<S>,
    ) -> Result<Self, Self::Rejection> {
        let presented = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| {
                // RFC 7235: the auth scheme is case-insensitive; the token is not.
                let (scheme, token) = value.split_once(' ')?;
                scheme.eq_ignore_ascii_case("Bearer").then_some(token)
            })
            .ok_or(ApiError::Unauthorized)?;
        if constant_time_eq(presented.as_bytes(), state.operator_token().as_bytes()) {
            Ok(Self)
        } else {
            Err(ApiError::Unauthorized)
        }
    }
}

/// `Json<T>` whose rejection is this crate's problem body rather than plain text.
#[derive(Debug)]
pub struct ApiJson<T>(pub T);

impl<T, S> FromRequest<S> for ApiJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(request, state)
            .await
            .map_err(map_json_rejection)?;
        Ok(Self(value))
    }
}

/// Consumer JSON extraction accepts the `application/json` media type, including valid media-type
/// parameters, but no content-sniffed or structured-suffix alternative. Endpoint-specific
/// `DefaultBodyLimit` layers run before this extractor reads the body.
#[derive(Debug)]
pub struct StrictJson<T>(pub T);

impl<T, S> FromRequest<S> for StrictJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let content_type = request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .ok_or(ApiError::UnsupportedMediaType)?;
        let media_type = content_type
            .split_once(';')
            .map_or(content_type, |(media_type, _)| media_type)
            .trim();
        if !media_type.eq_ignore_ascii_case("application/json") {
            return Err(ApiError::UnsupportedMediaType);
        }
        let Json(value) = Json::<T>::from_request(request, state)
            .await
            .map_err(map_json_rejection)?;
        Ok(Self(value))
    }
}

fn map_json_rejection(rejection: JsonRejection) -> ApiError {
    match rejection.status() {
        StatusCode::UNSUPPORTED_MEDIA_TYPE => ApiError::UnsupportedMediaType,
        StatusCode::PAYLOAD_TOO_LARGE => ApiError::PayloadTooLarge,
        _ => ApiError::MalformedRequest {
            reason: rejection.body_text(),
        },
    }
}

/// `Query<T>` with the same treatment.
#[derive(Debug)]
pub struct ApiQuery<T>(pub T);

impl<T, S> FromRequestParts<S> for ApiQuery<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Query(value) =
            Query::<T>::from_request_parts(parts, state)
                .await
                .map_err(|rejection| ApiError::MalformedRequest {
                    reason: rejection.body_text(),
                })?;
        Ok(Self(value))
    }
}
