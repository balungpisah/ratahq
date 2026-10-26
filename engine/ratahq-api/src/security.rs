//! Response hardening for the supported consumer router.

use std::{
    collections::BTreeSet,
    net::Ipv6Addr,
    sync::atomic::{AtomicU64, Ordering},
};

use axum::{
    body::{Body, to_bytes},
    extract::Request,
    http::{HeaderName, HeaderValue, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};

/// Distinguishes fallback identifiers; used only if the operating-system CSPRNG is unavailable.
static FALLBACK_REQUEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// A random 64-bit correlation identifier. It is random rather than sequential so an
/// unauthenticated caller cannot read the process's traffic volume from it.
fn next_request_id() -> String {
    format!("rqh-{:016x}", request_id_value(getrandom::u64().ok()))
}

/// The identifier is correlation metadata, not a credential, so an RNG failure does not refuse
/// the response (token issuance already fails closed on the same failure). The fallback is
/// never the raw counter: counter and wall-clock nanoseconds are hashed, so identifiers stay
/// unique and carry no visible sequence. Recovering the count would take a caller who knows
/// the process clock to the nanosecond.
fn request_id_value(random: Option<u64>) -> u64 {
    if let Some(value) = random {
        return value;
    }
    let sequence = FALLBACK_REQUEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let digest = Sha256::new()
        .chain_update(b"ratahq-request-id-fallback-v1")
        .chain_update(sequence.to_be_bytes())
        .chain_update(nanos.to_be_bytes())
        .finalize();
    let mut value = [0_u8; 8];
    value.copy_from_slice(&digest[..8]);
    u64::from_be_bytes(value)
}

/// Validated governed issuer used to construct stable HTTPS problem type identifiers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProblemTypeBase(String);

impl ProblemTypeBase {
    pub fn from_public_issuer(value: &str) -> Result<Self, &'static str> {
        if value.len() > 255 || !value.starts_with("https://") {
            return Err("consumer public issuer is invalid");
        }
        let authority = value
            .strip_prefix("https://")
            .and_then(|rest| rest.strip_suffix('/').or(Some(rest)))
            .ok_or("consumer public issuer is invalid")?;
        if authority.is_empty()
            || authority.contains(['/', '?', '#', '@'])
            || authority.chars().any(char::is_whitespace)
            || !valid_https_authority(authority)
        {
            return Err("consumer public issuer is invalid");
        }
        Ok(Self(format!("https://{authority}/problems/v1")))
    }

    pub fn problem_type(&self, code: &str) -> String {
        format!("{}/{code}", self.0)
    }
}

fn valid_https_authority(authority: &str) -> bool {
    let (host, port) = if authority.starts_with('[') {
        let Some(end) = authority.find(']') else {
            return false;
        };
        let host = &authority[..=end];
        let suffix = &authority[end + 1..];
        let port = if suffix.is_empty() {
            None
        } else {
            let Some(port) = suffix.strip_prefix(':') else {
                return false;
            };
            Some(port)
        };
        if host[1..host.len() - 1].parse::<Ipv6Addr>().is_err() {
            return false;
        }
        (host, port)
    } else {
        let mut split = authority.rsplitn(2, ':');
        let last = split.next().unwrap_or_default();
        match split.next() {
            Some(host) => (host, Some(last)),
            None => (last, None),
        }
    };
    let host_valid = host.starts_with('[')
        || (host.len() <= 253
            && !host.starts_with('.')
            && !host.ends_with('.')
            && host.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label.bytes().all(|byte| {
                        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
                    })
            }));
    host_valid
        && port.is_none_or(|port| {
            !port.is_empty()
                && port.bytes().all(|byte| byte.is_ascii_digit())
                && port.parse::<u16>().is_ok_and(|port| port != 0)
        })
}

/// Consumer response hardening also resolves the environment-governed HTTPS problem type. The
/// error adapter emits `about:blank` internally so no invented deployment hostname can escape.
pub async fn harden_consumer_response(
    axum::extract::State(problem_base): axum::extract::State<ProblemTypeBase>,
    request: Request,
    next: Next,
) -> Response {
    let request_id = next_request_id();
    let response = next.run(request).await;
    let is_problem = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| value == "application/problem+json");
    let mut response = if is_problem {
        let (mut parts, body) = response.into_parts();
        parts.headers.remove(header::CONTENT_LENGTH);
        match to_bytes(body, 64 * 1024).await {
            Ok(bytes) => match serde_json::from_slice::<serde_json::Value>(&bytes) {
                Ok(mut value) => {
                    if valid_internal_problem(&value, parts.status) {
                        let code = value["code"].as_str().unwrap_or("serialization");
                        value["type"] = serde_json::Value::String(problem_base.problem_type(code));
                        if let Some(object) = value.as_object_mut() {
                            object.insert(
                                "request_id".to_owned(),
                                serde_json::Value::String(request_id.clone()),
                            );
                        }
                    } else {
                        return hardened_internal_problem(&problem_base, &request_id);
                    }
                    Response::from_parts(parts, Body::from(value.to_string()))
                }
                Err(_) => internal_problem(&problem_base, &request_id),
            },
            Err(_) => internal_problem(&problem_base, &request_id),
        }
    } else {
        response
    };
    harden_headers(&mut response, &request_id);
    response
}

fn hardened_internal_problem(problem_base: &ProblemTypeBase, request_id: &str) -> Response {
    let mut response = internal_problem(problem_base, request_id);
    harden_headers(&mut response, request_id);
    response
}

fn valid_internal_problem(
    value: &serde_json::Value,
    response_status: axum::http::StatusCode,
) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    let keys = object.keys().map(String::as_str).collect::<BTreeSet<_>>();
    let expected = BTreeSet::from(["type", "title", "status", "code", "detail"]);
    let Some(code) = object.get("code").and_then(serde_json::Value::as_str) else {
        return false;
    };
    keys == expected
        && object.get("type").and_then(serde_json::Value::as_str) == Some("about:blank")
        && object
            .get("title")
            .is_some_and(serde_json::Value::is_string)
        && object.get("status").and_then(serde_json::Value::as_u64)
            == Some(u64::from(response_status.as_u16()))
        && object
            .get("detail")
            .is_some_and(serde_json::Value::is_string)
        && crate::consumer::consumer_problem_status(code) == Some(response_status)
}

fn internal_problem(problem_base: &ProblemTypeBase, request_id: &str) -> Response {
    (
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        [(header::CONTENT_TYPE, "application/problem+json")],
        serde_json::json!({
            "type": problem_base.problem_type("serialization"),
            "title": "Internal Server Error",
            "status": 500,
            "code": "serialization",
            "detail": "problem response serialization failed",
            "request_id": request_id
        })
        .to_string(),
    )
        .into_response()
}

fn harden_headers(response: &mut Response, request_id: &str) {
    let headers = response.headers_mut();
    headers.remove(header::CONTENT_LENGTH);
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // A handler that serves a document (the `/me` page) sets its own, still strict, policy;
    // every other response gets the API's deny-all policy.
    let csp = HeaderName::from_static("content-security-policy");
    if !headers.contains_key(&csp) {
        headers.insert(
            csp,
            HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
        );
    }
    headers.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("no-referrer"),
    );
    if let Ok(value) = HeaderValue::from_str(request_id) {
        headers.insert(HeaderName::from_static("x-request-id"), value);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::{
        Router,
        http::{Request, StatusCode, header},
        middleware,
        routing::get,
    };
    use tower::ServiceExt;

    use super::*;

    #[test]
    fn governed_problem_base_accepts_only_a_bounded_https_origin() {
        assert!(ProblemTypeBase::from_public_issuer("https://api.ratahq.test").is_ok());
        assert!(ProblemTypeBase::from_public_issuer("https://api.ratahq.test:8443/").is_ok());
        assert!(ProblemTypeBase::from_public_issuer("https://[2001:db8::1]:8443").is_ok());
        for invalid in [
            "http://api.ratahq.test",
            "https://",
            "https://User@api.ratahq.test",
            "https://api.ratahq.test/path",
            "https://api.ratahq.test?x=1",
            "https://API.ratahq.test",
            "https://api..ratahq.test",
            "https://api.ratahq.test:0",
            "https://[:::]",
            "https://[1.2.3]",
            "https://[1::2::3]",
            "https://[::1]suffix",
        ] {
            assert!(
                ProblemTypeBase::from_public_issuer(invalid).is_err(),
                "{invalid}"
            );
        }
    }

    #[tokio::test]
    async fn consumer_problem_projection_is_closed_governed_and_length_safe() {
        let base = ProblemTypeBase::from_public_issuer("https://api.ratahq.test").unwrap();
        let app = Router::new()
            .route(
                "/",
                get(|| async {
                    crate::error::ApiError::MalformedRequest {
                        reason: "bad".to_owned(),
                    }
                }),
            )
            .layer(middleware::from_fn_with_state(
                base,
                harden_consumer_response,
            ));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/")
                    .header("x-problem-issuer", "https://caller.invalid")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
        let declared_length = response
            .headers()
            .get(header::CONTENT_LENGTH)
            .map(|value| value.to_str().unwrap().parse::<usize>().unwrap());
        let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        if let Some(declared_length) = declared_length {
            assert_eq!(declared_length, bytes.len());
        }
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            value["type"],
            "https://api.ratahq.test/problems/v1/malformed-request"
        );
        assert!(value.get("request_id").is_some());
        assert!(value.get("error").is_none());
        assert!(value.get("kind").is_none());
        assert!(!value.to_string().contains("caller.invalid"));
    }

    #[tokio::test]
    async fn request_ids_are_random_not_a_traffic_counter() {
        let app =
            Router::new()
                .route("/", get(|| async { "ok" }))
                .layer(middleware::from_fn_with_state(
                    ProblemTypeBase::from_public_issuer("https://api.ratahq.test").unwrap(),
                    harden_consumer_response,
                ));
        let mut ids = Vec::new();
        for _ in 0..16 {
            let response = app
                .clone()
                .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
                .await
                .unwrap();
            let id = response.headers()["x-request-id"]
                .to_str()
                .unwrap()
                .to_owned();
            assert!(id.len() == 20 && id.starts_with("rqh-"), "{id}");
            ids.push(u64::from_str_radix(&id[4..], 16).unwrap());
        }
        // A shared counter only ever increases, even when other requests interleave. Sixteen
        // random draws are all increasing with probability 1/16!.
        assert!(
            ids.windows(2).any(|pair| pair[1] < pair[0]),
            "request ids advance as a counter: {ids:?}"
        );
        let distinct = ids.iter().collect::<BTreeSet<_>>();
        assert_eq!(distinct.len(), ids.len());
    }

    #[test]
    fn request_id_fallback_without_the_rng_is_not_a_counter() {
        assert_eq!(request_id_value(Some(7)), 7);
        let ids = (0..64).map(|_| request_id_value(None)).collect::<Vec<_>>();
        assert!(
            ids.windows(2).any(|pair| pair[1] < pair[0]),
            "fallback ids advance as a counter: {ids:?}"
        );
        assert!(
            ids.windows(2)
                .all(|pair| pair[1] != pair[0].wrapping_add(1)),
            "fallback ids expose consecutive values: {ids:?}"
        );
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
    }

    #[tokio::test]
    async fn malformed_internal_problem_fails_closed() {
        let base = ProblemTypeBase::from_public_issuer("https://api.ratahq.test").unwrap();
        let legacy_shape = serde_json::json!({
            "type": "about:blank",
            "title": "Bad Request",
            "status": 400,
            "code": "malformed-request",
            "detail": "malformed request: bad",
            "error": "malformed request: bad",
            "kind": "malformed-request"
        })
        .to_string();
        let cases = [
            (
                StatusCode::IM_A_TEAPOT,
                "{\"code\":\"not-registered\"}".to_owned(),
            ),
            (StatusCode::BAD_REQUEST, legacy_shape),
        ];
        for (status, body) in cases {
            let app = Router::new()
                .route(
                    "/",
                    get(move || async move {
                        (
                            status,
                            [(header::CONTENT_TYPE, "application/problem+json")],
                            body,
                        )
                    }),
                )
                .layer(middleware::from_fn_with_state(
                    base.clone(),
                    harden_consumer_response,
                ));
            let response = app
                .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
            let value: serde_json::Value =
                serde_json::from_slice(&to_bytes(response.into_body(), 64 * 1024).await.unwrap())
                    .unwrap();
            assert_eq!(value["code"], "serialization");
            assert_eq!(
                value["type"],
                "https://api.ratahq.test/problems/v1/serialization"
            );
            assert!(value.get("error").is_none());
            assert!(value.get("kind").is_none());
        }
    }
}
