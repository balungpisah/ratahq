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

/// Owner-presented grants live inside the sealed client authority, but their bytes are
/// accounted against this reserved partition rather than the shared authority limit in
/// [`NORMAL_AUTHORITY_BYTES`]. Every capacity admission charges the ordinary components to
/// `limit` and the grant partition to this constant, so a full grant partition can never
/// starve ordinary authority writes and ordinary growth can never crowd out the reserve.
/// The partition deliberately does not spend the whole band between the ordinary limit and
/// the sealed publication bound: the remainder stays available to explicit recovery
/// commands, so a saturated partition leaves the reserve intact (the const assertion below
/// proves ordinary plus a full partition still seals under [`MAX_AUTHORITY_BYTES`]).
/// Admission of one grant also refuses when the owning tenant would exceed
/// [`MAX_OWNER_GRANT_TENANT_BYTES`], the `(tenant, application)` scope would exceed
/// [`MAX_OWNER_GRANT_APPLICATION_BYTES`], or the whole partition would exceed this bound; no
/// live grant is ever evicted.
pub const OWNER_GRANT_PARTITION_BYTES: usize = 1024 * 1024;

// A saturated grant partition plus a full ordinary budget still seals under the
// publication bound; the leftover band remains the recovery reserve.
const _: () = assert!(NORMAL_AUTHORITY_BYTES + OWNER_GRANT_PARTITION_BYTES < MAX_AUTHORITY_BYTES);

/// Byte ceiling for the retained owner-presented grants of one tenant — half the reserved
/// partition, so a single tenant cannot deny grants for every other tenant. Restore
/// validation enforces the same bound.
pub const MAX_OWNER_GRANT_TENANT_BYTES: usize = 512 * 1024;

/// Byte ceiling for the retained owner-presented grants of one `(tenant, application)`
/// scope — a quarter of the reserved partition, so a single application cannot deny grants
/// for every other application in its tenant. Restore validation enforces the same bound,
/// so a tampered snapshot is refused instead of silently inheriting more space than
/// admission could have granted.
pub const MAX_OWNER_GRANT_APPLICATION_BYTES: usize = 256 * 1024;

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
    /// Charge serialized framing bytes that accompany a separately measured payload — for
    /// example the `,"owner_presentation_grants":` member the client-authority view omits
    /// while its map payload is charged to the partition budget. Same refusal as `write`.
    pub(crate) fn charge(&mut self, bytes: usize) -> io::Result<()> {
        if bytes > self.limit - self.used {
            return Err(io::Error::other(
                "authority snapshot runtime capacity exceeded",
            ));
        }
        self.used += bytes;
        Ok(())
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
