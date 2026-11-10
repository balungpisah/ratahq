//! One JSON object per line on standard error. Field values are bounded and flat, so a log
//! line can never become a payload channel for bodies, tokens or nested secrets.

use std::{
    io::Write as _,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Map, Value};

const MAX_FIELD_CHARS: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

/// The line [`log`] writes, without the trailing newline: `ts`, `level`, `event`, then each
/// field through [`bound_value`].
pub fn render(level: Level, event: &'static str, fields: &[(&'static str, Value)]) -> String {
    let mut object = Map::new();
    object.insert(
        "ts".to_owned(),
        Value::from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0.0, |d| d.as_secs_f64()),
        ),
    );
    object.insert("level".to_owned(), Value::from(level.label()));
    object.insert("event".to_owned(), Value::from(event));
    for (name, value) in fields {
        object.insert((*name).to_owned(), bound_value(value));
    }
    Value::Object(object).to_string()
}

/// Write one rendered line to standard error under a single lock.
pub fn emit(line: &str) {
    let stderr = std::io::stderr();
    let mut handle = stderr.lock();
    let _ = handle.write_all(line.as_bytes());
    let _ = handle.write_all(b"\n");
}

pub fn log(level: Level, event: &'static str, fields: &[(&'static str, Value)]) {
    emit(&render(level, event, fields));
}

/// Strings longer than 256 characters are truncated with a visible marker; arrays and objects
/// are never serialised, so a nested secret cannot ride a log field.
pub fn bound_value(value: &Value) -> Value {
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
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use serde_json::json;

    #[test]
    fn rendered_lines_keep_their_field_order_and_bounds() {
        let long = "x".repeat(MAX_FIELD_CHARS + 1);
        let line = render(
            Level::Warn,
            "probe",
            &[
                ("text", json!(long)),
                ("nested", json!({"token": "secret"})),
                ("count", json!(3)),
            ],
        );
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["level"], "warn");
        assert_eq!(value["event"], "probe");
        assert!(value["ts"].as_f64().unwrap() > 0.0);
        assert_eq!(
            value["text"],
            format!("{}...[truncated]", "x".repeat(MAX_FIELD_CHARS))
        );
        assert_eq!(value["nested"], "[unsupported]");
        assert_eq!(value["count"], 3);
        assert!(!line.contains("secret"));
        assert!(!line.contains('\n'));
    }

    #[test]
    fn a_string_at_the_bound_is_kept_whole() {
        let exact = "é".repeat(MAX_FIELD_CHARS);
        assert_eq!(bound_value(&json!(exact)), json!(exact));
    }
}
