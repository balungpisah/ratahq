#![allow(clippy::expect_used)]

use super::*;
use crate::test_support::{PUBLIC_ISSUER, exchange_token, initialized_service_at, request, send};
use std::sync::atomic::AtomicU64;

#[tokio::test]
async fn management_history_enforces_the_shared_query_grammar_at_the_http_boundary() {
    const NOW: u64 = 1_800_000_000;
    let state = ConsumerAppState::for_test(
        initialized_service_at(NOW).await,
        PUBLIC_ISSUER,
        Arc::new(AtomicU64::new(NOW)),
        Duration::from_secs(1),
    )
    .expect("history fixture");
    let app = consumer_router(state);
    let token = exchange_token(&app, NOW).await;

    for query in [
        "",
        "limit=1",
        "kind=claim-submitted&state=active&query=a%2Fb+c",
    ] {
        let path = format!("/api/v1/management/history?{query}");
        let (status, _, body) = send(&app, request("GET", &path, "", Some(&token))).await;
        assert_eq!(status, StatusCode::OK, "{query}: {body}");
    }

    let invalid = [
        "state=".to_owned(),
        "query=".to_owned(),
        "state=a%00b".to_owned(),
        "query=a%0Ab".to_owned(),
        "state=active&state=active".to_owned(),
        "query=x&%71uery=y".to_owned(),
        "unknown=x".to_owned(),
        "from=2&to=1".to_owned(),
        "limit=0".to_owned(),
        "limit=201".to_owned(),
        format!("state={}", "x".repeat(513)),
        format!("query={}", "x".repeat(513)),
        format!("cursor={}", "x".repeat(4097)),
    ];
    for query in invalid {
        let path = format!("/api/v1/management/history?{query}");
        let (status, _, body) = send(&app, request("GET", &path, "", Some(&token))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
        assert_eq!(body["code"], "malformed-request", "{query}: {body}");
    }

    let (status, _, body) = send(
        &app,
        request("GET", "/api/v1/management/history?state=", "", None),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["code"], "invalid-token");
}
