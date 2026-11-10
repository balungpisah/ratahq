//! One JSON line per event on stderr, through the shared `ratahq-telemetry` format. Field
//! values are bounded and flat; bodies, tokens, assertions, and secrets are never logged.

use serde_json::Value;
#[cfg(test)]
use std::sync::{Mutex, OnceLock};

pub use ratahq_telemetry::log::Level;

#[cfg(test)]
static TEST_LOGS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

pub fn log(level: Level, event: &'static str, fields: &[(&'static str, Value)]) {
    let line = ratahq_telemetry::log::render(level, event, fields);
    #[cfg(test)]
    {
        let mut lines = TEST_LOGS
            .get_or_init(|| Mutex::new(Vec::new()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        lines.push(line.clone());
    }
    ratahq_telemetry::log::emit(&line);
}

#[cfg(test)]
pub(crate) fn captured_log_lines() -> Vec<String> {
    TEST_LOGS
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_else(|poisoned| poisoned.into_inner().clone())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use serde_json::json;

    #[test]
    fn remediation_sec_13_nested_log_values_do_not_serialize_secrets() {
        let marker = "sec13-nested-object-secret-must-not-appear";
        log(
            Level::Info,
            "sec13-nested",
            &[("payload", json!({"token": marker}))],
        );
        let line = captured_log_lines()
            .into_iter()
            .rev()
            .find(|line| line.contains("sec13-nested"))
            .unwrap();
        assert!(line.contains("[unsupported]"));
        assert!(!line.contains(marker));
    }
}
