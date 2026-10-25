//! Shared JSON/byte integrity gates and PostgreSQL revision/error conversions.

use ratahq_store::{SnapshotRevision, StoreError, bytes_sha256, content_sha256};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

pub(crate) fn now_unix_seconds() -> Result<i64, StoreError> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| StoreError::Backend {
            reason: "system wall clock is before the Unix epoch".to_owned(),
        })?;
    i64::try_from(seconds).map_err(|_| StoreError::Backend {
        reason: "system wall clock is beyond the representable journal range".to_owned(),
    })
}

pub(crate) fn to_json<T: Serialize>(value: &T) -> Result<Value, StoreError> {
    serde_json::to_value(value).map_err(|error| StoreError::Serialization {
        reason: error.to_string(),
    })
}

pub(crate) fn from_json<T: DeserializeOwned>(content: Value, label: &str) -> Result<T, StoreError> {
    serde_json::from_value(content).map_err(|error| StoreError::Backend {
        reason: format!("stored {label} row does not deserialize: {error}"),
    })
}

/// Fail-closed read gate: a stored row whose content no longer re-derives to the digest it
/// was stored under is corruption, and corruption is reported, never returned.
pub(crate) fn verify_content_digest<T: Serialize>(
    value: &T,
    expected: &str,
    label: &str,
) -> Result<(), StoreError> {
    let recomputed = content_sha256(value)?;
    if recomputed == expected {
        Ok(())
    } else {
        Err(StoreError::Backend {
            reason: format!(
                "stored {label} row digest mismatch: expected {expected}, recomputed {recomputed}"
            ),
        })
    }
}

/// Fail-closed integrity gate for opaque `bytea` values. Unlike JSON records, these bytes
/// deliberately have no store-owned schema, but a digest witness still detects storage
/// corruption before the adapter returns them to the owning service.
pub(crate) fn verify_bytes_digest(
    bytes: &[u8],
    expected: &str,
    label: &str,
) -> Result<(), StoreError> {
    verify_recomputed_digest(&bytes_sha256(bytes), expected, label)
}

/// Compare a digest the database recomputed over stored bytes against the row's witness,
/// failing closed exactly like [`verify_bytes_digest`] without moving the bytes.
pub(crate) fn verify_recomputed_digest(
    recomputed: &str,
    expected: &str,
    label: &str,
) -> Result<(), StoreError> {
    if recomputed == expected {
        Ok(())
    } else {
        Err(StoreError::Backend {
            reason: format!(
                "stored {label} bytes digest mismatch: expected {expected}, recomputed {recomputed}"
            ),
        })
    }
}

/// Widen a stored `BIGINT` revision to the contract's `u64`.
///
/// The schema constrains the column to `> 0`, so this only fails on a row that was written
/// around the CHECK — corruption, which is reported rather than returned.
pub(crate) fn revision_from_row(stored: i64) -> Result<SnapshotRevision, StoreError> {
    u64::try_from(stored)
        .map(SnapshotRevision)
        .map_err(|_| StoreError::Backend {
            reason: format!("stored revision is non-positive: {stored}"),
        })
}

/// Narrow a revision the adapter is about to write down to the column's `BIGINT`.
///
/// Unreachable in practice — see `migrations/0001_schema.sql` — but a
/// revision that cannot be represented is a refusal to write, never a silently wrapped value.
pub(crate) fn revision_for_row(revision: SnapshotRevision) -> Result<i64, StoreError> {
    i64::try_from(revision.0).map_err(|_| StoreError::Backend {
        reason: format!("revision {revision} is beyond the representable column range"),
    })
}

pub(crate) fn read_failed(error: sqlx::Error) -> StoreError {
    StoreError::Backend {
        reason: format!("postgres read failed: {error}"),
    }
}
