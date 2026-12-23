//! The requests the integration documents tell a reader to send, against the real router.
//!
//! `scripts/production-consumer/documented-examples/check.py` runs every documented example and
//! refuses when `documented-requests.jsonl` is not what they send.
#![allow(clippy::unwrap_used)]

use std::sync::atomic::AtomicU64;

use serde_json::Value;

use super::*;
use crate::test_support::{PUBLIC_ISSUER, initialized_service_at, send};

const NOW: u64 = 1_800_000_000;

async fn answer(app: &Router, recorded: &Value) -> (StatusCode, Value) {
    let mut request = axum::http::Request::builder()
        .method(recorded["method"].as_str().unwrap())
        .uri(recorded["target"].as_str().unwrap());
    for (name, value) in recorded["headers"].as_object().unwrap() {
        request = request.header(name, value.as_str().unwrap());
    }
    let body = match &recorded["body"] {
        Value::Null => axum::body::Body::empty(),
        body => axum::body::Body::from(body.to_string()),
    };
    let (status, _, body) = send(app, request.body(body).unwrap()).await;
    (status, body)
}

/// The examples' credentials are made up, so a request the server can read is refused as
/// unauthenticated, and one it cannot read as malformed.
#[tokio::test]
async fn every_documented_request_is_well_formed() {
    let state = ConsumerAppState::for_test(
        initialized_service_at(NOW).await,
        PUBLIC_ISSUER,
        Arc::new(AtomicU64::new(NOW)),
        Duration::from_secs(1),
    )
    .unwrap();
    let app = consumer_router(state);
    let mut opinions = 0;
    for line in include_str!("documented-requests.jsonl").lines() {
        let mut recorded: Value = serde_json::from_str(line).unwrap();
        let (status, body) = answer(&app, &recorded).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{line}\n{body}");
        if recorded["target"] == "/api/v1/passport/trust-opinion" {
            opinions += 1;
            let request = recorded["body"].as_object_mut().unwrap();
            let period = request.remove("period").unwrap();
            for (bound, value) in period.as_object().unwrap() {
                request.insert(format!("period_{bound}"), value.clone());
            }
            let (status, body) = answer(&app, &recorded).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        }
    }
    assert!(opinions > 0);
}
