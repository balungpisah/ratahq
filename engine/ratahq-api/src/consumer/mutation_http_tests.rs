//! Real endpoint regressions using the read-concurrency fixture's full Store adapter.
use super::*;
use crate::consumer::{MAX_CONCURRENT_TOKEN_EXCHANGES, MAX_IN_FLIGHT_REQUESTS};
use crate::test_support::MANAGEMENT_CLIENT;

async fn mutation_fixture() -> (ConsumerAppState<GatedStore>, Arc<ReadGate>) {
    let gate = Arc::new(ReadGate::new());
    let service = initialized_service_with_store_at(
        NOW,
        GatedStore {
            inner: InMemoryStore::new(),
            gate: gate.clone(),
        },
    )
    .await;
    let state = ConsumerAppState::for_test(
        service,
        PUBLIC_ISSUER,
        Arc::new(AtomicU64::new(NOW)),
        SERVICE_LOCK_WAIT,
    )
    .unwrap();
    (state, gate)
}

fn onboarding(token: &str) -> axum::http::Request<Body> {
    command_request(
        "/api/v1/management/applications",
        json!({"created_at_unix_seconds": NOW, "application_id": "application-http-consumer"}),
        token,
        "mutation-cancellation-replay",
    )
}

#[tokio::test]
async fn canceled_http_response_commits_once_and_replays_exact_receipt() {
    let (state, gate) = mutation_fixture().await;
    let app = consumer_router(state.clone());
    let token = exchange_token(&app, NOW).await;
    let before = gate.writes.load(Ordering::SeqCst);
    gate.gate_writes.store(true, Ordering::SeqCst);
    let caller = tokio::spawn({
        let app = app.clone();
        let token = token.clone();
        async move { send(&app, onboarding(&token)).await }
    });
    gate.wait_for_reads(1).await;
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    assert_eq!(
        state.in_flight_permits().available_permits(),
        MAX_IN_FLIGHT_REQUESTS - 1
    );
    assert!(state.shared_service().try_lock().is_err());
    gate.gate_writes.store(false, Ordering::SeqCst);
    gate.release.add_permits(1);
    let owner = tokio::time::timeout(DEADLINE, state.shared_service().lock())
        .await
        .unwrap();
    assert!(!owner.is_poisoned());
    drop(owner);
    let (status, _, first) = send(&app, onboarding(&token)).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let (status, _, replay) = send(&app, onboarding(&token)).await;
    assert_eq!(status, StatusCode::OK, "{replay}");
    assert_eq!(first, replay);
    assert_eq!(gate.writes.load(Ordering::SeqCst), before + 1);
    state.drain_mutations().await;
    assert_eq!(
        state.in_flight_permits().available_permits(),
        MAX_IN_FLIGHT_REQUESTS
    );
}

#[tokio::test]
async fn http_request_timeout_during_commit_does_not_poison_service() {
    let (state, gate) = mutation_fixture().await;
    let app = consumer_router(state.clone());
    let token = exchange_token(&app, NOW).await;
    let app = consumer_router(
        state
            .clone()
            .with_request_timeout(Duration::from_millis(100)),
    );
    gate.gate_writes.store(true, Ordering::SeqCst);
    let caller = tokio::spawn({
        let app = app.clone();
        let token = token.clone();
        async move { send(&app, onboarding(&token)).await }
    });
    gate.wait_for_reads(1).await;
    let (status, _, body) = caller.await.unwrap();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["code"], "dependency-unavailable");
    assert!(state.shared_service().try_lock().is_err());
    gate.gate_writes.store(false, Ordering::SeqCst);
    gate.release.add_permits(1);
    let owner = tokio::time::timeout(DEADLINE, state.shared_service().lock())
        .await
        .unwrap();
    assert!(!owner.is_poisoned());
    drop(owner);
    let (status, _, body) = send(&app, onboarding(&token)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    state.drain_mutations().await;
}

#[tokio::test]
async fn actual_mutation_deadline_during_commit_poison_fences_service() {
    let (state, gate) = mutation_fixture().await;
    let app = consumer_router(state.clone());
    let token = exchange_token(&app, NOW).await;
    let state = state.with_mutation_timeout(Duration::from_millis(100));
    let app = consumer_router(state.clone());
    gate.gate_writes.store(true, Ordering::SeqCst);
    let caller = tokio::spawn({
        let app = app.clone();
        async move { send(&app, onboarding(&token)).await }
    });
    gate.wait_for_reads(1).await;
    let (status, _, body) = caller.await.unwrap();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(state.shared_service().lock().await.is_poisoned());
    assert!(!state.mutations_healthy());
    state.drain_mutations().await;
}

#[tokio::test]
async fn lost_token_response_retains_issuance_permit_until_store_settles() {
    let (state, gate) = mutation_fixture().await;
    let app = consumer_router(state.clone());
    gate.gate_writes.store(true, Ordering::SeqCst);
    let caller = tokio::spawn(async move {
        send(&app, request("POST", "/api/v1/token", json!({
            "client_id": MANAGEMENT_CLIENT,
            "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
            "client_assertion": assertion(MANAGEMENT_CLIENT, "management-http-key", 11, NOW, 120),
        }).to_string(), None)).await
    });
    gate.wait_for_reads(1).await;
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    assert_eq!(
        state.token_exchange_permits().available_permits(),
        MAX_CONCURRENT_TOKEN_EXCHANGES - 1
    );
    gate.release.add_permits(1);
    state.drain_mutations().await;
    assert!(!state.shared_service().lock().await.is_poisoned());
    assert_eq!(
        state.token_exchange_permits().available_permits(),
        MAX_CONCURRENT_TOKEN_EXCHANGES
    );
}

#[tokio::test]
async fn canceled_shutdown_drain_poisons_in_progress_real_commit() {
    let (state, gate) = mutation_fixture().await;
    let app = consumer_router(state.clone());
    let token = exchange_token(&app, NOW).await;
    let before = gate.writes.load(Ordering::SeqCst);
    gate.gate_writes.store(true, Ordering::SeqCst);
    let caller = tokio::spawn(async move { send(&app, onboarding(&token)).await });
    gate.wait_for_reads(1).await;
    let mut drain = Box::pin(state.drain_mutations());
    assert!(std::future::poll_fn(|cx| Poll::Ready(drain.as_mut().poll(cx).is_pending())).await);
    drop(drain);
    let (status, _, _) = caller.await.unwrap();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(state.shared_service().lock().await.is_poisoned());
    // A second drain cannot reopen admissions or resurrect the aborted commit.
    state.drain_mutations().await;
    assert_eq!(gate.writes.load(Ordering::SeqCst), before);
}
