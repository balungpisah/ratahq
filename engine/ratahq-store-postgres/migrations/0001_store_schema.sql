-- RataHQ store schema, increment 1.
--
-- Reviewed SQL is a first-party source artifact under the authoritative persistence
-- decision: the schema is read here, not inferred from Rust structs. Objects are created
-- unqualified so that they land in the first schema of the connection's `search_path`;
-- the operator chooses that schema through the connection URL, and this file embeds no
-- database, schema, role, or grant of its own.
--
-- Shape notes, matching the `ratahq_store::Store` contract:
--
--   * `rosters` is current state. A put replaces the row whole (delete + insert inside one
--     serializable transaction); history lives in `journal`, never in an overwritten row.
--   * `snapshots`, `manifests`, and `artifacts` are immutable. There is no UPDATE path and
--     no DELETE path in the adapter, and deliberately no `ON CONFLICT DO UPDATE`: a second
--     put reads the existing row and either succeeds idempotently (identical content) or
--     refuses with a conflict (different content).
--   * `content` columns hold the exact serde form of the engine type. JSONB normalizes key
--     order and whitespace, so digests are never recomputed from the stored bytes: the
--     adapter deserializes into the engine type and re-derives the digest from that value.
--   * `content_sha256` is a stored integrity witness, not an identity for `rosters` and
--     `snapshots`. For `manifests` and `artifacts` the primary key IS the digest.

CREATE TABLE rosters (
    operator_principal TEXT PRIMARY KEY,
    content JSONB NOT NULL,
    content_sha256 TEXT NOT NULL CHECK (content_sha256 LIKE 'sha256:%')
);

CREATE TABLE snapshots (
    consumer_id TEXT NOT NULL,
    snapshot_epoch TEXT NOT NULL,
    content JSONB NOT NULL,
    content_sha256 TEXT NOT NULL CHECK (content_sha256 LIKE 'sha256:%'),
    PRIMARY KEY (consumer_id, snapshot_epoch)
);

CREATE TABLE manifests (
    mechanism_sha256 TEXT PRIMARY KEY CHECK (mechanism_sha256 LIKE 'sha256:%'),
    content JSONB NOT NULL
);

CREATE TABLE artifacts (
    artifact_sha256 TEXT PRIMARY KEY CHECK (artifact_sha256 LIKE 'sha256:%'),
    manifest_sha256 TEXT NOT NULL CHECK (manifest_sha256 LIKE 'sha256:%')
        REFERENCES manifests (mechanism_sha256),
    content JSONB NOT NULL
);

-- The journal sequence is gapless and starts at 1. It is deliberately NOT a PostgreSQL
-- sequence or identity column: sequences are allocation counters, they advance on rolled
-- back transactions and leave holes, which would break the contract's "gapless from 1"
-- reading rule. Instead every append computes `COALESCE(MAX(sequence), 0) + 1` inside the
-- same SERIALIZABLE transaction as the mutation it records.
--
-- Two concurrent appends therefore have a read-write conflict on the same predicate; SSI
-- aborts one with SQLSTATE 40001 and the adapter retries the whole attempt, which recomputes
-- the maximum. The primary key below is the backstop: if the conflict is instead reported as
-- a unique violation (23505), the adapter treats that as the same concurrency signal and
-- retries. Under no ordering can two committed rows share a sequence or skip one.
--
-- This is a correctness construction, not a throughput one: appends to this table are
-- serialized. Contention behavior under real load is unmeasured and is part of what the
-- persistence decision still requires evidence for.
CREATE TABLE journal (
    "sequence" BIGINT PRIMARY KEY CHECK ("sequence" > 0),
    recorded_at_unix_seconds BIGINT NOT NULL CHECK (recorded_at_unix_seconds >= 0),
    event JSONB NOT NULL
);
