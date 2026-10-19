//! Extraction: the operator-token gate, and JSON/query decoding that reports failures in
//! the same problem shape as everything else.

use std::collections::BTreeSet;

use axum::{
    Json,
    extract::{FromRequest, FromRequestParts, Path, Query, Request, rejection::JsonRejection},
    http::{HeaderName, StatusCode, header, header::AUTHORIZATION, request::Parts},
};
use ratahq_store::Store;
use serde::de::DeserializeOwned;
use subtle::ConstantTimeEq;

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

/// Current contribution participation epoch, carried as transport metadata separately
/// from the consumer's claim payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExpectedParticipationEpoch(u64);

impl ExpectedParticipationEpoch {
    pub fn into_inner(self) -> u64 {
        self.0
    }
}

/// Opaque grant chosen in an owner-controlled disclosure ceremony. It is transport metadata,
/// distinct from the claim's `entitlement` field (why a speaker may make the claim).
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

impl<S> axum::extract::OptionalFromRequestParts<S> for OwnerPresentationGrantId
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> Result<Option<Self>, Self::Rejection> {
        if !parts.headers.contains_key("owner-presentation-grant-id") {
            return Ok(None);
        }
        <Self as FromRequestParts<S>>::from_request_parts(parts, state)
            .await
            .map(Some)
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

/// Compare two byte strings with `subtle::ConstantTimeEq`.
///
/// Length mismatch returns false immediately: presented-token length is already visible at
/// parse. The selected stack forbids a hand-written comparison loop, so this extractor uses
/// the same maintained primitive as `ratahq-authn`. That is not a claim that a timing oracle
/// was observed here.
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.ct_eq(right).into()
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

/// Longest caller-derived rejection text echoed into a problem detail. Serde and axum rejection
/// text quotes caller input (an unknown key, a path segment); echoed unbounded, a large key made
/// the problem body exceed the response projection limit and turned a 400 into a 500.
const MAX_REJECTION_DETAIL_BYTES: usize = 200;

/// Truncate caller-influenced rejection text on a character boundary.
fn bounded_detail(mut text: String) -> String {
    if text.len() > MAX_REJECTION_DETAIL_BYTES {
        let mut end = MAX_REJECTION_DETAIL_BYTES;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str("...");
    }
    text
}

fn map_json_rejection(rejection: JsonRejection) -> ApiError {
    match rejection.status() {
        StatusCode::UNSUPPORTED_MEDIA_TYPE => ApiError::UnsupportedMediaType,
        StatusCode::PAYLOAD_TOO_LARGE => ApiError::PayloadTooLarge,
        _ => ApiError::MalformedRequest {
            reason: bounded_detail(rejection.body_text()),
        },
    }
}

/// `Query<T>` with the same problem envelope as JSON bodies.
///
/// Duplicate query keys are refused after percent-decoding the key. Last-wins and first-wins
/// coalescing are not used: `purpose=a&purpose=b` and `purpose=a&pur%70ose=b` are both
/// `malformed-request`. Invalid percent-encoding is refused before serde sees the string.
#[derive(Debug)]
pub struct ApiQuery<T>(pub T);

impl<T, S> FromRequestParts<S> for ApiQuery<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        validate_query_string(parts.uri.query())?;
        let Query(value) =
            Query::<T>::from_request_parts(parts, state)
                .await
                .map_err(|rejection| ApiError::MalformedRequest {
                    reason: bounded_detail(rejection.body_text()),
                })?;
        Ok(Self(value))
    }
}

/// `Path<T>` whose rejection is this crate's problem body rather than axum's plain-text
/// rejection. Invalid percent-encoding or non-UTF-8 in a path segment (`%FF`) is a
/// `malformed-request` inside the typed envelope, with the request ID, like every other refusal.
#[derive(Debug)]
pub struct ApiPath<T>(pub T);

impl<T, S> FromRequestParts<S> for ApiPath<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Path(value) =
            Path::<T>::from_request_parts(parts, state)
                .await
                .map_err(|rejection| ApiError::MalformedRequest {
                    reason: bounded_detail(rejection.body_text()),
                })?;
        Ok(Self(value))
    }
}

fn malformed_query(reason: impl Into<String>) -> ApiError {
    ApiError::MalformedRequest {
        reason: reason.into(),
    }
}

/// Refuse non-ASCII, invalid `%` sequences, empty keys, and duplicate keys (decoded).
pub(crate) fn validate_query_string(query: Option<&str>) -> Result<(), ApiError> {
    let Some(query) = query else {
        return Ok(());
    };
    if query.is_empty() {
        return Ok(());
    }
    if !query.is_ascii() {
        return Err(malformed_query(
            "query string is not valid percent-encoding".to_owned(),
        ));
    }
    let mut seen = BTreeSet::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            return Err(malformed_query("query field is missing a name".to_owned()));
        }
        let (raw_key, raw_value) = pair
            .split_once('=')
            .map_or((pair, None), |(key, value)| (key, Some(value)));
        if raw_key.is_empty() {
            return Err(malformed_query("query field is missing a name".to_owned()));
        }
        let key = decode_form_component(raw_key)?;
        if let Some(value) = raw_value {
            decode_form_component(value)?;
        }
        if !seen.insert(key.clone()) {
            return Err(malformed_query(bounded_detail(format!(
                "query field {key} must appear exactly once"
            ))));
        }
    }
    Ok(())
}

fn decode_form_component(raw: &str) -> Result<String, ApiError> {
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                decoded.push(b' ');
                index += 1;
            }
            b'%' => {
                let high = bytes.get(index + 1).copied().and_then(hex_nibble);
                let low = bytes.get(index + 2).copied().and_then(hex_nibble);
                let (Some(high), Some(low)) = (high, low) else {
                    return Err(malformed_query(
                        "query string is not valid percent-encoding".to_owned(),
                    ));
                };
                decoded.push((high << 4) | low);
                index += 3;
            }
            byte => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(decoded)
        .map_err(|_| malformed_query("query string is not valid percent-encoding".to_owned()))
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod query_string_tests {
    use super::validate_query_string;

    #[test]
    fn duplicate_query_keys_are_refused_after_percent_decoding() {
        assert!(validate_query_string(None).is_ok());
        assert!(validate_query_string(Some("")).is_ok());
        assert!(validate_query_string(Some("purpose=living_record&recipient=room-one")).is_ok());
        assert!(validate_query_string(Some("purpose=living_record&purpose=safety")).is_err());
        assert!(
            validate_query_string(Some("purpose=living_record&purpose=living_record")).is_err()
        );
        assert!(validate_query_string(Some("purpose=living_record&pur%70ose=safety")).is_err());
        assert!(validate_query_string(Some("period_starts_at_unix_seconds=%zz")).is_err());
        assert!(validate_query_string(Some("purpose=%")).is_err());
        assert!(validate_query_string(Some("=missing-name")).is_err());
        assert!(validate_query_string(Some("purpose=living_record&")).is_err());
    }
}

#[cfg(test)]
mod operator_token_compare_tests {
    use super::constant_time_eq;

    #[test]
    fn remediation_sec_risk_03_operator_token_compare_is_exact_equality() {
        assert!(constant_time_eq(
            b"secret-token-value",
            b"secret-token-value"
        ));
        assert!(!constant_time_eq(
            b"secret-token-value",
            b"secret-token-valuf"
        ));
        assert!(!constant_time_eq(b"short", b"much-longer-value"));
        assert!(constant_time_eq(&[], &[]));
        assert!(!constant_time_eq(&[], b"x"));
    }
}

#[cfg(test)]
mod bounded_detail_tests {
    use super::{MAX_REJECTION_DETAIL_BYTES, bounded_detail};

    #[test]
    fn rejection_detail_is_truncated_on_a_character_boundary() {
        assert_eq!(bounded_detail("short".to_owned()), "short");
        let exact = "a".repeat(MAX_REJECTION_DETAIL_BYTES);
        assert_eq!(bounded_detail(exact.clone()), exact);
        // A three-byte character straddling the limit is dropped whole.
        let straddling = format!("{}\u{4e2d}tail", "a".repeat(MAX_REJECTION_DETAIL_BYTES - 1));
        let bounded = bounded_detail(straddling);
        assert_eq!(
            bounded,
            format!("{}...", "a".repeat(MAX_REJECTION_DETAIL_BYTES - 1))
        );
        assert!(bounded_detail("x".repeat(100_000)).len() <= MAX_REJECTION_DETAIL_BYTES + 3);
    }
}

#[cfg(test)]
mod optional_grant_tests {
    use super::{ApiError, OwnerPresentationGrantId};
    use axum::{
        extract::OptionalFromRequestParts,
        http::{HeaderValue, Request},
    };

    async fn extract(
        values: &[&'static str],
    ) -> Result<Option<OwnerPresentationGrantId>, ApiError> {
        let (mut parts, ()) = Request::new(()).into_parts();
        for value in values {
            parts.headers.append(
                "owner-presentation-grant-id",
                HeaderValue::from_static(value),
            );
        }
        <OwnerPresentationGrantId as OptionalFromRequestParts<()>>::from_request_parts(
            &mut parts,
            &(),
        )
        .await
    }

    #[tokio::test]
    async fn optional_grant_distinguishes_absence_from_invalid_or_duplicate_headers() {
        const GRANT: &str = "owner-grant-extractor-0001";
        assert!(matches!(extract(&[]).await, Ok(None)));
        assert!(matches!(
            extract(&[GRANT]).await,
            Ok(Some(grant)) if grant.0 == GRANT
        ));
        for values in [
            &["short"][..],
            &["owner.grant.extractor.0001"][..],
            &[GRANT, GRANT][..],
        ] {
            assert!(matches!(
                extract(values).await,
                Err(ApiError::MalformedRequest { .. })
            ));
        }
    }
}
