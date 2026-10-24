#![allow(clippy::print_stderr)]

use std::{
    future::Future,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Poll, Wake, Waker},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

static NEXT_TRACE: AtomicU64 = AtomicU64::new(1);

fn unix_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}
fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// Shared event timing for service, PostgreSQL, and API phases.
pub struct Timing {
    event: &'static str,
    trace: Option<u64>,
    kind: &'static str,
    started: Instant,
    last: Instant,
    unix_seconds: f64,
    phases: Vec<(&'static str, f64)>,
}
impl Timing {
    pub fn start(kind: &'static str) -> Self {
        let started = Instant::now();
        Self {
            event: "write-profile",
            trace: None,
            kind,
            started,
            last: started,
            unix_seconds: unix_seconds(),
            phases: Vec::new(),
        }
    }
    pub fn api(kind: &'static str) -> Self {
        let mut timing = Self::start(kind);
        timing.event = "api-profile";
        timing.trace = Some(NEXT_TRACE.fetch_add(1, Ordering::Relaxed));
        timing
    }
    pub fn mark(&mut self, phase: &'static str) {
        let now = Instant::now();
        self.phases.push((phase, ms(now.duration_since(self.last))));
        self.last = now;
    }
    pub fn observer(&self) -> Observer {
        Observer { trace: self.trace }
    }
    pub async fn observe<F: Future>(&mut self, phase: &'static str, future: F) -> F::Output {
        let output = future.await;
        self.mark(phase);
        output
    }
    fn event(&self) -> serde_json::Value {
        let mut value = serde_json::json!({
            "event": self.event, "kind": self.kind,
            "unix_seconds": self.unix_seconds,
            "duration_ms": ms(self.started.elapsed()), "phases": self.phases,
        });
        if let Some(trace) = self.trace {
            value["trace"] = trace.into();
        }
        value
    }
}
impl Drop for Timing {
    fn drop(&mut self) {
        self.mark("finish");
        let line = self.event().to_string();
        eprintln!("{line}");
    }
}

/// A copyable trace handle that can follow an owned mutation task.
#[derive(Clone, Copy)]
pub struct Observer {
    trace: Option<u64>,
}
impl Observer {
    pub async fn observe<F: Future>(self, kind: &'static str, future: F) -> F::Output {
        observed(kind, self.trace.unwrap_or(0), future).await
    }
}

struct WakeState {
    origin: Instant,
    first: AtomicU64,
}
struct ForwardWake {
    state: Arc<WakeState>,
    parent: Waker,
}
impl Wake for ForwardWake {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        let ns = self
            .state
            .origin
            .elapsed()
            .as_nanos()
            .min((u64::MAX - 1) as u128) as u64
            + 1;
        let _ = self
            .state
            .first
            .compare_exchange(0, ns, Ordering::AcqRel, Ordering::Relaxed);
        self.parent.wake_by_ref();
    }
}

#[derive(Default)]
struct Counters {
    polls: u64,
    unnotified_polls: u64,
    busy: Duration,
    pending: Duration,
    ready: Duration,
    first_poll_delay: Duration,
    last_end: Option<Instant>,
}
struct Observed<F: Future> {
    future: Pin<Box<F>>,
    kind: &'static str,
    trace: u64,
    unix: f64,
    wake: Arc<WakeState>,
    counts: Counters,
    completed: bool,
}
impl<F: Future> Future for Observed<F> {
    type Output = F::Output;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let begin = Instant::now();
        let notified = this.wake.first.swap(0, Ordering::AcqRel);
        if let Some(end) = this.counts.last_end {
            if notified == 0 {
                // An enclosing future can cause a poll without a child wake.
                this.counts.unnotified_polls += 1;
                this.counts.pending += begin - end;
            } else {
                // A self-wake during a poll is ready only after that poll ends.
                let ready_at = (this.wake.origin + Duration::from_nanos(notified - 1))
                    .max(end)
                    .min(begin);
                this.counts.pending += ready_at - end;
                this.counts.ready += begin - ready_at;
            }
        } else {
            this.counts.first_poll_delay = begin - this.wake.origin;
        }
        let waker = Waker::from(Arc::new(ForwardWake {
            state: Arc::clone(&this.wake),
            parent: cx.waker().clone(),
        }));
        let value = this.future.as_mut().poll(&mut Context::from_waker(&waker));
        let end = Instant::now();
        this.counts.polls += 1;
        this.counts.busy += end - begin;
        this.counts.last_end = Some(end);
        this.completed = value.is_ready();
        value
    }
}
impl<F: Future> Drop for Observed<F> {
    fn drop(&mut self) {
        let c = &self.counts;
        // Formatting Value directly streams JSON tokens to unbuffered stderr.
        // Build the complete line before taking stderr's lock.
        let line = serde_json::json!({"event":"api-profile","kind":self.kind,
            "trace":self.trace,"unix_seconds":self.unix,
            "duration_ms":ms(self.wake.origin.elapsed()),"completed":self.completed,
            "polls":c.polls,"unnotified_polls":c.unnotified_polls,
            "poll_ms":ms(c.busy),"pending_ms":ms(c.pending),"ready_delay_ms":ms(c.ready),
            "first_poll_delay_ms":ms(c.first_poll_delay)})
        .to_string();
        eprintln!("{line}");
    }
}
fn observed<F: Future>(kind: &'static str, trace: u64, future: F) -> Observed<F> {
    Observed {
        future: Box::pin(future),
        kind,
        trace,
        unix: unix_seconds(),
        wake: Arc::new(WakeState {
            origin: Instant::now(),
            first: AtomicU64::new(0),
        }),
        counts: Counters::default(),
        completed: false,
    }
}
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn preserves_write_and_api_event_shapes() {
        for api in [false, true] {
            let mut timing = if api {
                Timing::api("mutation-handler")
            } else {
                Timing::start("typed-claim")
            };
            timing.mark("prepare");
            timing.mark("finish");
            let event = timing.event();
            let mut keys: Vec<_> = event
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort();
            let mut expected = vec!["duration_ms", "event", "kind", "phases", "unix_seconds"];
            if api {
                expected.push("trace");
            }
            expected.sort();
            assert_eq!(keys, expected);
            assert_eq!(
                event["event"],
                if api { "api-profile" } else { "write-profile" }
            );
            assert_eq!(event["phases"][0][0], "prepare");
            assert_eq!(event["phases"][1][0], "finish");
            assert!(event["duration_ms"].as_f64().unwrap() >= 0.0);
            assert!(event["unix_seconds"].as_f64().unwrap() > 0.0);
            if api {
                assert!(event["trace"].as_u64().unwrap() > 0);
            }
        }
    }

    #[test]
    fn separates_inactive_wait_from_ready_queue_delay_and_accounts_elapsed_time() {
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut first = true;
        let mut future = observed(
            "mutation-execute",
            0,
            std::future::poll_fn(move |_| {
                if first {
                    first = false;
                    Poll::Pending
                } else {
                    Poll::Ready(42)
                }
            }),
        );
        assert!(Pin::new(&mut future).poll(&mut cx).is_pending());
        std::thread::sleep(Duration::from_millis(12));
        let wake = ForwardWake {
            state: Arc::clone(&future.wake),
            parent: waker.clone(),
        };
        Arc::new(wake).wake();
        std::thread::sleep(Duration::from_millis(12));
        assert_eq!(Pin::new(&mut future).poll(&mut cx), Poll::Ready(42));
        assert!(future.counts.pending >= Duration::from_millis(10));
        assert!(future.counts.ready >= Duration::from_millis(10));
        assert_eq!(future.counts.unnotified_polls, 0);
        let accounted = future.counts.first_poll_delay
            + future.counts.busy
            + future.counts.pending
            + future.counts.ready;
        assert_eq!(
            accounted,
            future.counts.last_end.unwrap() - future.wake.origin
        );
    }
    #[test]
    fn retains_parent_polls_without_fabricating_a_wake() {
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut future = observed("mutation-lock", 0, std::future::pending::<()>());
        assert!(Pin::new(&mut future).poll(&mut cx).is_pending());
        assert!(Pin::new(&mut future).poll(&mut cx).is_pending());
        assert_eq!(future.counts.unnotified_polls, 1);
        assert_eq!(future.counts.ready, Duration::ZERO);
    }
}
#[derive(Default)]
pub struct Samples(Vec<Duration>);

impl Samples {
    pub fn push(&mut self, value: Duration) {
        self.0.push(value);
    }
    pub fn median_us(&self) -> f64 {
        let mut values = self.0.clone();
        values.sort();
        values
            .get(values.len() / 2)
            .map_or(0.0, |value| value.as_secs_f64() * 1e6)
    }
}
