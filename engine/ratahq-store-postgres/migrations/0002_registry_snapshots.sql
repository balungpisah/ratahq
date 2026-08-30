-- RataHQ store schema, increment 2: sealed tenant-registry snapshots.
--
-- Control-plane state, not Level-A algorithm state. One row per operator principal holding
-- the sealed snapshot bytes and the detached signature that authenticates them. The
-- adapter stores and returns them together and reads neither: registry identifiers and
-- tombstones live inside the bytes, and only a holder of the verifying key may interpret
-- them.
--
--   * Current state, like `rosters`. A put replaces the row whole (delete + insert inside
--     one SERIALIZABLE transaction) and appends one `registry-snapshot-replaced` journal
--     event. History is in `journal`, never in an overwritten row.
--   * `snapshot_bytes` is BYTEA, not JSONB and not TEXT. The sealed payload is binary and
--     is signed byte-for-byte, so it must round trip unchanged. BYTEA is byte-transparent,
--     so the U+0000 restriction that forces `canonical_bytes` to refuse NUL in jsonb
--     records deliberately does NOT apply to this table: a NUL inside a signed payload is
--     ordinary data here.
--   * `snapshot_sha256` is a stored integrity witness over exactly those bytes, not an
--     identity; the operator principal is the identity.
--   * The CHECKs are the same refusal the contract states in Rust, restated at the schema
--     so an empty payload or an empty signature cannot exist even by another writer: a
--     snapshot that cannot be verified is not a snapshot.

CREATE TABLE registry_snapshots (
    operator_principal TEXT PRIMARY KEY,
    snapshot_bytes BYTEA NOT NULL CHECK (octet_length(snapshot_bytes) > 0),
    signature_hex TEXT NOT NULL CHECK (signature_hex <> ''),
    snapshot_sha256 TEXT NOT NULL CHECK (snapshot_sha256 LIKE 'sha256:%')
);
