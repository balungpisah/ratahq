//! Extractors whose rejections are shell problem bodies carrying the minted request id.
//!
//! axum's `Path` and `Bytes` extractors reject before a handler runs, with plain-text bodies
//! and no request id. These wrappers produce the same closed-vocabulary problem body every
//! handler produces, using the id `observe` installed, so body, header, and log agree for
//! body-limit and path-encoding refusals too.

use axum::{
    body::Bytes,
    extract::{FromRequest, FromRequestParts, Path, Query, Request},
    http::{StatusCode, request::Parts},
    response::Response,
};
use serde::de::DeserializeOwned;

use crate::{error::problem_response, request_id::RequestId};

const MAX_QUERY_BYTES: usize = 8 * 1024;

/// `Path<T>` with a shell problem rejection.
#[derive(Debug)]
pub struct ShellPath<T>(pub T);

impl<T, S> FromRequestParts<S> for ShellPath<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let request_id = RequestId::from_extensions(&parts.extensions);
        match Path::<T>::from_request_parts(parts, state).await {
            Ok(Path(value)) => Ok(Self(value)),
            Err(_) => Err(problem_response(
                StatusCode::BAD_REQUEST,
                "malformed-request",
                "path segment is not valid".to_owned(),
                request_id.as_str(),
            )),
        }
    }
}

/// `Query<T>` with a strict total byte bound and a shell problem rejection.
#[derive(Debug)]
pub struct ShellQuery<T>(pub T);

impl<T, S> FromRequestParts<S> for ShellQuery<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let request_id = RequestId::from_extensions(&parts.extensions);
        if parts
            .uri
            .query()
            .is_some_and(|query| query.len() > MAX_QUERY_BYTES)
        {
            return Err(problem_response(
                StatusCode::BAD_REQUEST,
                "malformed-request",
                "query exceeds the configured limit".to_owned(),
                request_id.as_str(),
            ));
        }
        match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(value)) => Ok(Self(value)),
            Err(_) => Err(problem_response(
                StatusCode::BAD_REQUEST,
                "malformed-request",
                "query is not the declared shape".to_owned(),
                request_id.as_str(),
            )),
        }
    }
}

/// `Bytes` with a shell problem rejection: the configured body limit is `payload-too-large`,
/// any other buffering failure is `malformed-request`.
#[derive(Debug)]
pub struct ShellBody(pub Bytes);

impl<S> FromRequest<S> for ShellBody
where
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let request_id = RequestId::from_extensions(request.extensions());
        match Bytes::from_request(request, state).await {
            Ok(bytes) => Ok(Self(bytes)),
            Err(rejection) if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE => {
                Err(problem_response(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "payload-too-large",
                    "request body exceeds the configured limit".to_owned(),
                    request_id.as_str(),
                ))
            }
            Err(_) => Err(problem_response(
                StatusCode::BAD_REQUEST,
                "malformed-request",
                "request body could not be read".to_owned(),
                request_id.as_str(),
            )),
        }
    }
}
