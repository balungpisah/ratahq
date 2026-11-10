//! Runtime authority budget, distinct from PostgreSQL's bytea capacity.
//!
//! Counting writes borrow each authority's canonical serialization and stop at the
//! budget before allocating candidate JSON/signing buffers. The reserve is available
//! only to explicit recovery commands, never normal admission.

use std::io::{self, Write};

use crate::ServiceError;

/// Ordinary mutations may publish at most this many canonical bytes across the identity,
/// registry and client-authority components.
pub const NORMAL_AUTHORITY_BYTES: usize = 4 * 1024 * 1024;
/// Base64 plus the composite envelope must also fit the store's encoded budget.
pub const MAX_AUTHORITY_BYTES: usize = ratahq_store::MAX_REGISTRY_SNAPSHOT_BYTES;

/// Byte bound of the sealed owner-grant component — owner-presented grants and consent
/// revisions — which is budgeted independently of the ordinary components counted against
/// [`NORMAL_AUTHORITY_BYTES`]: a full owner-grant component can never starve ordinary
/// authority writes and ordinary growth can never crowd out grants. The component
/// deliberately does not spend the whole band between the ordinary limit and the sealed
/// publication bound: the remainder stays available to explicit recovery commands, so a
/// saturated component leaves the reserve intact (the const assertion below proves ordinary
/// plus a full component still seals under [`MAX_AUTHORITY_BYTES`]). Admission of one grant
/// also refuses when the owning tenant would exceed [`MAX_OWNER_GRANT_TENANT_BYTES`], the
/// `(tenant, application)` scope would exceed [`MAX_OWNER_GRANT_APPLICATION_BYTES`], or the
/// whole component would exceed this bound; no live grant is ever evicted.
pub const OWNER_GRANT_PARTITION_BYTES: usize = 1024 * 1024;

// A saturated owner-grant component plus a full ordinary budget still seals under the
// publication bound; the leftover band remains the recovery reserve.
const _: () = assert!(NORMAL_AUTHORITY_BYTES + OWNER_GRANT_PARTITION_BYTES < MAX_AUTHORITY_BYTES);

/// Byte ceiling for the retained owner-presented grants of one tenant — half the owner-grant
/// component, so a single tenant cannot deny grants for every other tenant. Restore
/// validation enforces the same bound.
pub const MAX_OWNER_GRANT_TENANT_BYTES: usize = 512 * 1024;

/// Byte ceiling for the retained owner-presented grants of one `(tenant, application)`
/// scope — a quarter of the owner-grant component, so a single application cannot deny grants
/// for every other application in its tenant. Restore validation enforces the same bound,
/// so a tampered snapshot is refused instead of silently inheriting more space than
/// admission could have granted.
pub const MAX_OWNER_GRANT_APPLICATION_BYTES: usize = 256 * 1024;

pub(crate) fn refused(limit: usize) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "registration-capacity-exhausted",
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
