//! Extraction: the operator-token gate, and JSON/query decoding that reports failures in
//! the same problem shape as everything else.

use axum::{
    Json,
    extract::{FromRequest, FromRequestParts, Query, Request, rejection::JsonRejection},
    http::{header::AUTHORIZATION, request::Parts},
};
use ratahq_store::Store;
use serde::de::DeserializeOwned;

use crate::{AppState, error::ApiError};

/// Proof that the caller presented the operator token. Constructed only by this extractor,
/// so a handler that names it cannot be reached without the gate having run.
#[derive(Clone, Copy, Debug)]
pub struct OperatorAuth;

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
        let Json(value) =
            Json::<T>::from_request(request, state)
                .await
                .map_err(|rejection: JsonRejection| ApiError::MalformedRequest {
                    reason: rejection.body_text(),
                })?;
        Ok(Self(value))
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
