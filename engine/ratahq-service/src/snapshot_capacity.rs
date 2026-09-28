//! Runtime authority budget, distinct from PostgreSQL's bytea capacity.
//!
//! Counting writes borrow each authority's canonical serialization and stop at the
//! budget before allocating candidate JSON/signing buffers. The reserve is available
//! only to explicit recovery commands, never normal admission.

use std::io::{self, Write};

use crate::ServiceError;

/// Ordinary mutations may publish at most this many canonical authority bytes.
pub const NORMAL_AUTHORITY_BYTES: usize = 4 * 1024 * 1024;
/// Base64 plus the composite envelope must also fit the store's encoded budget.
pub const MAX_AUTHORITY_BYTES: usize = ratahq_store::MAX_REGISTRY_SNAPSHOT_BYTES;

pub(crate) fn refused(limit: usize) -> ServiceError {
    ServiceError::PersistenceFailed {
        detail: format!(
            "authority snapshot exceeds the runtime capacity budget ({limit} bytes); growth refused before publication"
        ),
    }
}

pub(crate) struct Budget {
    used: usize,
    limit: usize,
}

impl Budget {
    pub(crate) fn new(limit: usize) -> Self {
        Self { used: 0, limit }
    }
    pub(crate) fn used(&self) -> usize {
        self.used
    }
}

impl Write for Budget {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.limit - self.used {
            return Err(io::Error::other(
                "authority snapshot runtime capacity exceeded",
            ));
        }
        self.used += bytes.len();
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
