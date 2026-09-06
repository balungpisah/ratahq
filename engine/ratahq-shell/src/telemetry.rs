//! One JSON line per event on stderr. Field values are bounded and
//! flat; bodies, tokens, assertions, and secrets are never logged.

use serde_json::Value;
use std::io::Write as _;
#[cfg(test)]
use std::sync::{Mutex, OnceLock};

const MAX_FIELD_CHARS: usize = 256;

#[cfg(test)]
static TEST_LOGS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

#[derive(Clone, Copy)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

pub fn log(level: Level, event: &'static str, fields: &[(&'static str, Value)]) {
    let mut object = serde_json::Map::new();
    object.insert(
        "ts".to_owned(),
        Value::from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0.0, |d| d.as_secs_f64()),
        ),
    );
    object.insert("level".to_owned(), Value::from(level.label()));
    object.insert("event".to_owned(), Value::from(event));
    for (name, value) in fields {
        object.insert((*name).to_owned(), bound(value));
    }
    let line = Value::Object(object).to_string();
    #[cfg(test)]
    {
        let mut lines = TEST_LOGS
            .get_or_init(|| Mutex::new(Vec::new()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        lines.push(line.clone());
    }
    let stderr = std::io::stderr();
    let mut handle = stderr.lock();
    let _ = handle.write_all(line.as_bytes());
    let _ = handle.write_all(b"\n");
}

fn bound(value: &Value) -> Value {
    match value {
        Value::String(text) if text.chars().count() > MAX_FIELD_CHARS => {
            let mut truncated: String = text.chars().take(MAX_FIELD_CHARS).collect();
            truncated.push_str("...[truncated]");
            Value::String(truncated)
        }
        Value::Array(_) | Value::Object(_) => Value::String("[unsupported]".to_owned()),
        other => other.clone(),
    }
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
