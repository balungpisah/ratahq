#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::test_support::{PUBLIC_ISSUER, initialized_service_at};
use std::{
    future::Future,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
};
use tokio::sync::Notify;

async fn state() -> ConsumerAppState<ratahq_store::InMemoryStore> {
    ConsumerAppState::for_test(
        initialized_service_at(1_700_000_000).await,
        PUBLIC_ISSUER,
        Arc::new(AtomicU64::new(1_700_000_000)),
        SERVICE_LOCK_WAIT,
    )
    .unwrap()
}

#[tokio::test]
async fn canceled_response_keeps_owned_commit_and_token_permit_alive() {
    let state = state().await;
    let started = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let committed = Arc::new(AtomicBool::new(false));
    let permit = Arc::clone(&state.token_exchanges)
        .acquire_owned()
        .await
        .unwrap();
    let caller = tokio::spawn({
        let state = state.clone();
        let started = started.clone();
        let release = release.clone();
        let committed = committed.clone();
        async move {
            state
                .run_mutation(move |service, _| {
                    Box::pin(async move {
                        let _permit = permit;
                        started.notify_one();
                        release.notified().await;
                        service
                            .commit(|_| Ok(()))
                            .await
                            .map_err(map_protected_error)?;
                        committed.store(true, Ordering::Release);
                        Ok(())
                    })
                })
                .await
        }
    });
    started.notified().await;
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    assert!(state.shared_service().try_lock().is_err());
    assert_eq!(
        state.token_exchanges.available_permits(),
        MAX_CONCURRENT_TOKEN_EXCHANGES - 1
    );
    release.notify_one();
    state.drain_mutations().await;
    assert!(committed.load(Ordering::Acquire));
    assert_eq!(
        state.token_exchanges.available_permits(),
        MAX_CONCURRENT_TOKEN_EXCHANGES
    );
    assert!(state.mutations_healthy());
}

#[tokio::test]
async fn request_patience_timeout_does_not_cancel_mutation() {
    let state = state().await;
    let started = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let committed = Arc::new(AtomicBool::new(false));
    let caller = tokio::spawn({
        let state = state.clone();
        let started = started.clone();
        let release = release.clone();
        let committed = committed.clone();
        async move {
            tokio::time::timeout(
                Duration::from_millis(100),
                state.run_mutation(move |service, _| {
                    Box::pin(async move {
                        started.notify_one();
                        release.notified().await;
                        service
                            .commit(|_| Ok(()))
                            .await
                            .map_err(map_protected_error)?;
                        committed.store(true, Ordering::Release);
                        Ok(())
                    })
                }),
            )
            .await
        }
    });
    started.notified().await;
    assert!(caller.await.unwrap().is_err());
    assert!(!committed.load(Ordering::Acquire));
    release.notify_one();
    state.drain_mutations().await;
    assert!(committed.load(Ordering::Acquire));
    assert!(state.mutations_healthy());
}

#[tokio::test]
async fn mutation_deadline_drops_owned_future_and_fences_admissions() {
    let state = state()
        .await
        .with_mutation_timeout(Duration::from_millis(10));
    let result = state
        .run_mutation(move |service, _| {
            Box::pin(async move {
                let _service = service;
                std::future::pending::<Result<(), ApiError>>().await
            })
        })
        .await;
    assert!(matches!(result, Err(ApiError::DependencyUnavailable)));
    assert!(!state.mutations_healthy());
    assert!(state.shared_service().try_lock().is_ok());
    assert!(
        state
            .run_mutation(|_, _| Box::pin(async { Ok(()) }))
            .await
            .is_err()
    );
    state.drain_mutations().await;
}

#[tokio::test]
async fn shutdown_drain_waits_for_write_and_fences_all_clones() {
    let state = state().await;
    let started = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let caller = tokio::spawn({
        let state = state.clone();
        let started = started.clone();
        let release = release.clone();
        async move {
            state
                .run_mutation(move |service, _| {
                    Box::pin(async move {
                        let _service = service;
                        started.notify_one();
                        release.notified().await;
                        Ok(())
                    })
                })
                .await
        }
    });
    started.notified().await;
    state.close_mutations();
    let clone = state.clone();
    assert!(
        clone
            .run_mutation(|_, _| Box::pin(async { Ok(()) }))
            .await
            .is_err()
    );
    let mut drain = Box::pin(state.drain_mutations());
    assert!(
        std::future::poll_fn(|cx| std::task::Poll::Ready(drain.as_mut().poll(cx).is_pending()))
            .await
    );
    release.notify_one();
    drain.await;
    caller.await.unwrap().unwrap();
    assert!(state.shared_service().try_lock().is_ok());
}

#[tokio::test]
async fn canceled_drain_aborts_tracked_write_and_keeps_stop_fence() {
    let state = state().await;
    let started = Arc::new(Notify::new());
    let caller = tokio::spawn({
        let state = state.clone();
        let started = started.clone();
        async move {
            state
                .run_mutation(move |service, _| {
                    Box::pin(async move {
                        let _service = service;
                        started.notify_one();
                        std::future::pending::<Result<(), ApiError>>().await
                    })
                })
                .await
        }
    });
    started.notified().await;
    let mut drain = Box::pin(state.drain_mutations());
    assert!(
        std::future::poll_fn(|cx| std::task::Poll::Ready(drain.as_mut().poll(cx).is_pending()))
            .await
    );
    drop(drain);
    assert!(caller.await.unwrap().is_err());
    assert!(state.shared_service().try_lock().is_ok());
    assert!(
        state
            .run_mutation(|_, _| Box::pin(async { Ok(()) }))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn pre_lock_cancellation_never_invokes_write() {
    let state = state().await;
    let held = state.shared_service().lock().await;
    let invoked = Arc::new(AtomicBool::new(false));
    let mut request = Box::pin(state.run_mutation({
        let invoked = invoked.clone();
        move |_, _| {
            Box::pin(async move {
                invoked.store(true, Ordering::Release);
                Ok(())
            })
        }
    }));
    assert!(
        std::future::poll_fn(|cx| std::task::Poll::Ready(request.as_mut().poll(cx).is_pending()))
            .await
    );
    drop(request);
    drop(held);
    state.drain_mutations().await;
    assert!(!invoked.load(Ordering::Acquire));
}

#[tokio::test]
async fn panic_is_observed_and_immediately_closes_admissions() {
    let state = state().await;
    let result: Result<(), ApiError> = state
        .run_mutation(|service, _| {
            Box::pin(async move {
                let _service = service;
                panic!("test mutation panic");
            })
        })
        .await;
    assert!(result.is_err());
    assert!(!state.mutations_healthy());
    assert!(
        state
            .run_mutation(|_, _| Box::pin(async { Ok(()) }))
            .await
            .is_err()
    );
    assert!(state.lock_for_authorized_now().await.is_err());
    state.drain_mutations().await; // Reaps and observes the JoinError, not a detached panic.
}

#[tokio::test]
async fn handoff_resamples_clock_when_owned_task_first_runs() {
    let state = state().await;
    let clock = state.test_unix_now.as_ref().unwrap();
    let mut request = Box::pin(state.run_mutation(|_, now| Box::pin(async move { Ok(now) })));
    // On this current-thread runtime the spawned task cannot run during this synchronous poll.
    assert!(
        std::future::poll_fn(|cx| std::task::Poll::Ready(request.as_mut().poll(cx).is_pending()))
            .await
    );
    clock.store(1_700_000_123, Ordering::SeqCst);
    assert_eq!(request.await.unwrap(), 1_700_000_123);
    state.drain_mutations().await;
}

// Blocking only in the test's destructor makes the future-drop / owner-unlock ordering
// observable deterministically on a multithread runtime rather than relying on race luck.
struct DropProbe<T> {
    borrowed_owner: Option<T>,
    entered: Arc<Notify>,
    release: Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
}

impl<T> Drop for DropProbe<T> {
    fn drop(&mut self) {
        drop(self.borrowed_owner.take());
        self.entered.notify_one();
        let (lock, wake) = &*self.release;
        let guard = lock.lock().unwrap();
        let _ = wake
            .wait_timeout_while(guard, Duration::from_secs(5), |released| !*released)
            .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn staging_failure_is_fenced_before_queued_read_or_write_can_acquire_owner() {
    for panic in [false, true] {
        let state = state()
            .await
            .with_mutation_timeout(Duration::from_millis(100));
        let dropping = Arc::new(Notify::new());
        let release = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let caller = tokio::spawn({
            let state = state.clone();
            let dropping = dropping.clone();
            let release = release.clone();
            async move {
                state
                    .run_mutation(move |service, _| {
                        Box::pin(async move {
                            let _probe = DropProbe {
                                borrowed_owner: Some(service),
                                entered: dropping,
                                release,
                            };
                            assert!(!panic, "injected staging panic before commit");
                            std::future::pending::<Result<(), ApiError>>().await
                        })
                    })
                    .await
            }
        });
        dropping.notified().await;
        // The inner future is being destroyed but has no power to release ownership.
        let owner_still_held = state.shared_service().try_lock().is_err();
        let mut read = Box::pin(state.lock_for_authorized_now());
        let read_pending =
            std::future::poll_fn(|cx| std::task::Poll::Ready(read.as_mut().poll(cx).is_pending()))
                .await;
        let mut write = Box::pin(state.run_mutation(|_, _| Box::pin(async { Ok(()) })));
        let write_pending =
            std::future::poll_fn(|cx| std::task::Poll::Ready(write.as_mut().poll(cx).is_pending()))
                .await;
        *release.0.lock().unwrap() = true;
        release.1.notify_all();
        assert!(owner_still_held && read_pending && write_pending);
        assert!(caller.await.unwrap().is_err());
        assert!(read.await.is_err());
        assert!(write.await.is_err());
        assert!(!state.mutations_healthy());
        assert!(
            !state.shared_service().lock().await.is_poisoned(),
            "no commit began: supervisor fence is essential"
        );
        state.drain_mutations().await;
    }
}

#[tokio::test]
async fn work_class_overload_reserves_other_class_without_weakening_global_bound() {
    use crate::test_support::{request, send};
    use axum::{body::Body, http::StatusCode};
    let state = state().await;
    let app = consumer_router(state.clone());
    let reads = state
        .read_capacity
        .acquire_many((MAX_IN_FLIGHT_REQUESTS / 2) as u32)
        .await
        .unwrap();
    let (status, _, _) = send(&app, request("GET", "/api/v1/unknown", Body::empty(), None)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let (status, _, _) = send(
        &app,
        request("POST", "/api/v1/unknown", Body::empty(), None),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    drop(reads);
    let writes = state
        .write_capacity
        .acquire_many((MAX_IN_FLIGHT_REQUESTS / 2) as u32)
        .await
        .unwrap();
    let (status, _, _) = send(
        &app,
        request("POST", "/api/v1/unknown", Body::empty(), None),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let (status, _, _) = send(&app, request("GET", "/api/v1/unknown", Body::empty(), None)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    drop(writes);
    let _global = state
        .in_flight
        .acquire_many(MAX_IN_FLIGHT_REQUESTS as u32)
        .await
        .unwrap();
    for method in ["GET", "POST"] {
        let (status, _, _) = send(
            &app,
            request(method, "/api/v1/unknown", Body::empty(), None),
        )
        .await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    }
}
