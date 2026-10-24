//! Opt-in attribution of PostgreSQL transaction boundaries, compiled out of ordinary builds.
//!
//! Build with `--cfg ratahq_write_path_profile`. Events contain only static
//! phase names and timings; never command/authority data.
#![allow(clippy::print_stderr)]

use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub(crate) struct PgTiming {
    kind: &'static str,
    started: Instant,
    last: Instant,
    unix_seconds: f64,
    phases: Vec<(&'static str, f64)>,
}

impl PgTiming {
    pub(crate) fn start(kind: &'static str) -> Self {
        let started = Instant::now();
        Self {
            kind,
            started,
            last: started,
            unix_seconds: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0.0, |value| value.as_secs_f64()),
            phases: Vec::new(),
        }
    }

    pub(crate) fn mark(&mut self, phase: &'static str) {
        let now = Instant::now();
        self.phases
            .push((phase, now.duration_since(self.last).as_secs_f64() * 1e3));
        self.last = now;
    }
}

impl Drop for PgTiming {
    fn drop(&mut self) {
        self.mark("finish");
        // Formatting Value directly streams JSON tokens to unbuffered stderr.
        // Build the complete line before taking stderr's lock.
        let line = serde_json::json!({
            "event": "write-profile", "kind": self.kind,
            "unix_seconds": self.unix_seconds,
            "duration_ms": self.started.elapsed().as_secs_f64() * 1e3,
            "phases": self.phases,
        })
        .to_string();
        eprintln!("{line}");
    }
}
