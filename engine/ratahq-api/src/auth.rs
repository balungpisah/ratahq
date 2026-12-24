//! Authentication-shaped HTTP extraction only.
//!
//! This module deliberately does not validate access tokens. It extracts one bounded opaque
//! bearer value and leaves every authentication and authorization decision to the owning
//! service. Keeping the token private prevents accidental serialization or debug logging.

use std::fmt;

use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, header::AUTHORIZATION, request::Parts},
};

use crate::error::ApiError;

/// A generous transport bound for the opaque token. The issuing service currently emits a much
/// smaller token; this cap prevents an unbounded header without coupling HTTP to token internals.
pub const MAX_BEARER_TOKEN_BYTES: usize = 1024;

#[derive(Clone, Eq, PartialEq)]
pub struct BearerToken(String);

impl BearerToken {
    /// The one bounded opaque bearer value of a request.
    pub(crate) fn from_headers(headers: &HeaderMap) -> Result<Self, ApiError> {
        if headers.get_all(AUTHORIZATION).iter().count() != 1 {
            return Err(ApiError::InvalidAccessToken);
        }
        let value = headers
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
        Self::from_headers(&parts.headers)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::http::Request;

    use super::*;

    async fn extract(headers: Vec<(&'static str, String)>) -> Result<BearerToken, ApiError> {
        let mut builder = Request::builder();
        for (name, value) in headers {
            builder = builder.header(name, value);
        }
        let (mut parts, _) = builder.body(()).unwrap().into_parts();
        BearerToken::from_request_parts(&mut parts, &()).await
    }

    #[tokio::test]
    async fn well_formed_bearer_token_is_extracted_opaquely() {
        let token = extract(vec![(
            "authorization",
            "Bearer opaque-token-value".to_owned(),
        )])
        .await
        .unwrap();
        assert_eq!(token.expose_to_service(), "opaque-token-value");
        assert_eq!(token.clone().expose_to_service(), token.expose_to_service());
    }

    #[tokio::test]
    async fn scheme_match_is_case_insensitive() {
        let token = extract(vec![(
            "authorization",
            "bearer opaque-token-value".to_owned(),
        )])
        .await
        .unwrap();
        assert_eq!(token.expose_to_service(), "opaque-token-value");
    }

    #[tokio::test]
    async fn missing_header_is_refused() {
        assert_eq!(extract(vec![]).await, Err(ApiError::InvalidAccessToken));
    }

    #[tokio::test]
    async fn repeated_authorization_headers_are_refused() {
        assert_eq!(
            extract(vec![
                ("authorization", "Bearer first".to_owned()),
                ("authorization", "Bearer second".to_owned()),
            ])
            .await,
            Err(ApiError::InvalidAccessToken)
        );
    }

    #[tokio::test]
    async fn wrong_scheme_is_refused() {
        assert_eq!(
            extract(vec![(
                "authorization",
                "Basic opaque-token-value".to_owned()
            )])
            .await,
            Err(ApiError::InvalidAccessToken)
        );
    }

    #[tokio::test]
    async fn header_without_a_token_is_refused() {
        assert_eq!(
            extract(vec![("authorization", "Bearer".to_owned())]).await,
            Err(ApiError::InvalidAccessToken)
        );
        assert_eq!(
            extract(vec![("authorization", "Bearer ".to_owned())]).await,
            Err(ApiError::InvalidAccessToken)
        );
    }

    #[tokio::test]
    async fn token_with_inner_whitespace_is_refused() {
        assert_eq!(
            extract(vec![("authorization", "Bearer first second".to_owned())]).await,
            Err(ApiError::InvalidAccessToken)
        );
        assert_eq!(
            extract(vec![("authorization", "Bearer trailing\t".to_owned())]).await,
            Err(ApiError::InvalidAccessToken)
        );
    }

    #[tokio::test]
    async fn token_at_the_bound_is_accepted_and_one_byte_over_is_refused() {
        let at_bound = format!("Bearer {}", "t".repeat(MAX_BEARER_TOKEN_BYTES));
        let token = extract(vec![("authorization", at_bound)]).await.unwrap();
        assert_eq!(token.expose_to_service().len(), MAX_BEARER_TOKEN_BYTES);
        let over_bound = format!("Bearer {}", "t".repeat(MAX_BEARER_TOKEN_BYTES + 1));
        assert_eq!(
            extract(vec![("authorization", over_bound)]).await,
            Err(ApiError::InvalidAccessToken)
        );
    }

    #[tokio::test]
    async fn non_ascii_header_value_is_refused() {
        assert_eq!(
            extract(vec![("authorization", "Bearer t\u{e9}ken".to_owned())]).await,
            Err(ApiError::InvalidAccessToken)
        );
    }

    #[test]
    fn debug_never_prints_the_token() {
        let token = BearerToken("opaque-token-value".to_owned());
        let debug = format!("{token:?}");
        assert_eq!(debug, "BearerToken([REDACTED])");
        assert!(!debug.contains("opaque-token-value"));
    }
}
