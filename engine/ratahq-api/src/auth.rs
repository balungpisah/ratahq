//! Authentication-shaped HTTP extraction only.
//!
//! This module deliberately does not validate access tokens. It extracts one bounded opaque
//! bearer value and leaves every authentication and authorization decision to the owning
//! service. Keeping the token private prevents accidental serialization or debug logging.

use std::fmt;

use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};

use crate::error::ApiError;

/// A generous transport bound for the opaque token. The issuing service currently emits a much
/// smaller token; this cap prevents an unbounded header without coupling HTTP to token internals.
pub const MAX_BEARER_TOKEN_BYTES: usize = 1024;

#[derive(Clone, Eq, PartialEq)]
pub struct BearerToken(String);

impl BearerToken {
    pub fn expose_to_service(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for BearerToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("BearerToken([REDACTED])")
    }
}

impl<S> FromRequestParts<S> for BearerToken
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        if parts.headers.get_all(AUTHORIZATION).iter().count() != 1 {
            return Err(ApiError::InvalidAccessToken);
        }
        let value = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or(ApiError::InvalidAccessToken)?;
        let (scheme, token) = value.split_once(' ').ok_or(ApiError::InvalidAccessToken)?;
        if !scheme.eq_ignore_ascii_case("Bearer")
            || token.is_empty()
            || token.len() > MAX_BEARER_TOKEN_BYTES
            || token.bytes().any(|byte| byte.is_ascii_whitespace())
        {
            return Err(ApiError::InvalidAccessToken);
        }
        Ok(Self(token.to_owned()))
    }
}
