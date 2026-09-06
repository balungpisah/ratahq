-- RataHQ store schema.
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

-- Complete sealed service state is the sole operator revision authority. The revision is
-- the row's version, not the content's: identical writes still advance it. The adapter
-- compares under SERIALIZABLE and refuses stale expectations without any row or journal
-- change. Typed genesis publishes revision 1, and accepted writes advance by exactly one.
-- Revisions are assigned inside the same transaction, never by a PostgreSQL sequence.
-- PostgreSQL has no unsigned integer: BIGINT holds 1..i64::MAX, a subset of Rust's u64.
-- The adapter uses checked conversion and refuses exhaustion instead of wrapping.
CREATE TABLE service_snapshots (
    operator_principal TEXT PRIMARY KEY CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    snapshot_bytes BYTEA NOT NULL CHECK (octet_length(snapshot_bytes) BETWEEN 1 AND 536870912),
    snapshot_sha256 TEXT NOT NULL CHECK (snapshot_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    revision BIGINT NOT NULL CHECK (revision > 0)
);

CREATE TABLE contribution_records (
    operator_principal TEXT NOT NULL CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    sequence BIGINT NOT NULL CHECK (sequence > 0),
    kind TEXT NOT NULL CHECK (kind IN ('claim', 'event')),
    record_key TEXT NOT NULL CHECK (octet_length(record_key) BETWEEN 1 AND 1024),
    scope_key TEXT NOT NULL CHECK (octet_length(scope_key) BETWEEN 1 AND 1024),
    record_bytes BYTEA NOT NULL CHECK (octet_length(record_bytes) BETWEEN 1 AND 1048576),
    record_sha256 TEXT NOT NULL CHECK (record_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    chain_sha256 TEXT NOT NULL CHECK (chain_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    projection_grant_id TEXT CHECK (octet_length(projection_grant_id) BETWEEN 1 AND 512),
    projection_purpose TEXT CHECK (projection_purpose IN ('living_record', 'standing_evidence', 'safety')),
    projection_recipient TEXT CHECK (octet_length(projection_recipient) BETWEEN 1 AND 512),
    projection_consent_start NUMERIC(20, 0) CHECK (projection_consent_start BETWEEN 0 AND 18446744073709551615),
    projection_consent_end NUMERIC(20, 0) CHECK (projection_consent_end BETWEEN 0 AND 18446744073709551615),
    projection_activity_at NUMERIC(20, 0) CHECK (projection_activity_at BETWEEN 0 AND 18446744073709551615),
    projection_confidential BOOLEAN,
    projection_signal_type TEXT CHECK (octet_length(projection_signal_type) BETWEEN 1 AND 256),
    projection_state TEXT CHECK (projection_state IN ('active', 'disputed', 'ineligible')),
    CHECK (projection_consent_start <= projection_consent_end),
    CHECK (
        (kind = 'claim' AND
         projection_grant_id IS NOT NULL AND projection_purpose IS NOT NULL AND
         projection_recipient IS NOT NULL AND projection_consent_start IS NOT NULL AND
         projection_consent_end IS NOT NULL AND projection_activity_at IS NOT NULL AND
         projection_confidential IS NOT NULL AND projection_signal_type IS NOT NULL AND
         projection_state IS NOT NULL)
        OR
        (kind = 'event' AND
         projection_grant_id IS NULL AND projection_purpose IS NULL AND
         projection_recipient IS NULL AND projection_consent_start IS NULL AND
         projection_consent_end IS NULL AND projection_activity_at IS NULL AND
         projection_confidential IS NULL AND projection_signal_type IS NULL AND
         projection_state IS NULL)
    ),
    PRIMARY KEY (operator_principal, sequence)
);
CREATE INDEX contribution_records_by_key ON contribution_records (operator_principal, kind, record_key, sequence);
-- First-admission lookup runs on every typed-claim write; do not scan or sort the subject's rows.
CREATE INDEX contribution_records_by_scope_sequence ON contribution_records (operator_principal, kind, scope_key, sequence);

-- Derived current selection index; the immutable payload/history stays in contribution_records.
-- The append transaction replaces these fields and pointer together with each new claim version.
-- The primary key supports bounded Rust-order pages without including payloads or wide metadata.
CREATE TABLE contribution_projection_current (
    operator_principal TEXT NOT NULL CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    scope_key TEXT NOT NULL CHECK (octet_length(scope_key) BETWEEN 1 AND 1024),
    record_key TEXT COLLATE "C" NOT NULL CHECK (octet_length(record_key) BETWEEN 1 AND 1024),
    sequence BIGINT NOT NULL CHECK (sequence > 0),
    projection_grant_id TEXT NOT NULL CHECK (octet_length(projection_grant_id) BETWEEN 1 AND 512),
    projection_purpose TEXT NOT NULL CHECK (projection_purpose IN ('living_record', 'standing_evidence', 'safety')),
    projection_recipient TEXT NOT NULL CHECK (octet_length(projection_recipient) BETWEEN 1 AND 512),
    projection_consent_start NUMERIC(20, 0) NOT NULL CHECK (projection_consent_start BETWEEN 0 AND 18446744073709551615),
    projection_consent_end NUMERIC(20, 0) NOT NULL CHECK (projection_consent_end BETWEEN 0 AND 18446744073709551615),
    projection_activity_at NUMERIC(20, 0) NOT NULL CHECK (projection_activity_at BETWEEN 0 AND 18446744073709551615),
    projection_confidential BOOLEAN NOT NULL,
    projection_signal_type TEXT NOT NULL CHECK (octet_length(projection_signal_type) BETWEEN 1 AND 256),
    projection_state TEXT NOT NULL CHECK (projection_state IN ('active', 'disputed', 'ineligible')),
    CHECK (projection_consent_start <= projection_consent_end),
    PRIMARY KEY (operator_principal, scope_key, record_key),
    FOREIGN KEY (operator_principal, sequence) REFERENCES contribution_records (operator_principal, sequence)
);

CREATE TABLE operations (
    operator_principal TEXT NOT NULL CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    client_id TEXT NOT NULL CHECK (octet_length(client_id) BETWEEN 1 AND 512),
    application_id TEXT NOT NULL CHECK (octet_length(application_id) BETWEEN 1 AND 512),
    tenant_id TEXT NOT NULL CHECK (octet_length(tenant_id) BETWEEN 1 AND 512),
    api_major TEXT NOT NULL CHECK (octet_length(api_major) BETWEEN 1 AND 512),
    operation_kind TEXT NOT NULL CHECK (octet_length(operation_kind) BETWEEN 1 AND 512),
    idempotency_key TEXT NOT NULL CHECK (octet_length(idempotency_key) BETWEEN 1 AND 512),
    operation_id TEXT NOT NULL CHECK (octet_length(operation_id) BETWEEN 1 AND 512),
    semantic_fingerprint_sha256 TEXT NOT NULL
        CHECK (semantic_fingerprint_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    created_at_unix_seconds BIGINT NOT NULL CHECK (created_at_unix_seconds > 0),
    result_bytes BYTEA NOT NULL CHECK (octet_length(result_bytes) BETWEEN 1 AND 16777216),
    result_sha256 TEXT NOT NULL CHECK (result_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    PRIMARY KEY (
        operator_principal, client_id, application_id, tenant_id, api_major,
        operation_kind, idempotency_key
    )
);

CREATE INDEX operations_retention_idx
    ON operations (operator_principal, created_at_unix_seconds);

CREATE UNIQUE INDEX operations_by_id ON operations (operator_principal, operation_id);

-- Contextual Passport v2 evidence persistence.
--
-- Evidence records and transitions are stored as opaque bytea with a detached digest
-- witness, exactly like sealed service snapshots: schema, lifecycle, and authority are
-- the owning service's judgement, made before storage. The store's judgements are the
-- identities and bounds enforced here. Erasure replaces the content payload with a
-- non-reconstructing tombstone; identity, delivery binding, and the original content
-- digest survive, because invalidation safety needs them.
CREATE TABLE evidence_records (
    record_kind TEXT NOT NULL CHECK (octet_length(record_kind) BETWEEN 1 AND 512),
    record_id TEXT NOT NULL CHECK (octet_length(record_id) BETWEEN 1 AND 512),
    tenant_id TEXT NOT NULL CHECK (octet_length(tenant_id) BETWEEN 1 AND 512),
    key_epoch BIGINT NOT NULL CHECK (key_epoch >= 0),
    idempotency_key TEXT NOT NULL CHECK (octet_length(idempotency_key) BETWEEN 1 AND 512),
    record_sha256 TEXT NOT NULL CHECK (record_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    -- This store-global identity starts at zero; every novel lifecycle transition advances
    -- it once, atomically with transition, delivery, and journal persistence. It is neither
    -- an operator snapshot revision nor tenant-partitioned. Native BIGINT shares the
    -- in-memory adapter's 0..i64::MAX ceiling on the hot row-lockable CAS path.
    lifecycle_revision BIGINT NOT NULL DEFAULT 0 CHECK (lifecycle_revision >= 0),
    -- Exactly one payload form holds: content while available, tombstone once erased.
    record_bytes BYTEA NULL
        CHECK (record_bytes IS NULL OR octet_length(record_bytes) BETWEEN 1 AND 1048576),
    tombstone_bytes BYTEA NULL
        CHECK (tombstone_bytes IS NULL OR octet_length(tombstone_bytes) BETWEEN 1 AND 16384),
    -- The tombstone carries its own detached digest witness, exactly like `record_sha256`
    -- does for available content, so a corrupted tombstone is caught on read. It is present
    -- if and only if the tombstone bytes are: a witness with no tombstone, or a tombstone
    -- with no witness, is a corrupt row the CHECK refuses at the schema.
    tombstone_sha256 TEXT NULL CHECK (tombstone_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    PRIMARY KEY (record_kind, record_id),
    CHECK ((record_bytes IS NULL) <> (tombstone_bytes IS NULL)),
    CHECK ((tombstone_bytes IS NULL) = (tombstone_sha256 IS NULL))
);

CREATE TABLE evidence_transitions (
    transition_id TEXT PRIMARY KEY CHECK (octet_length(transition_id) BETWEEN 1 AND 512),
    target_kind TEXT NOT NULL CHECK (octet_length(target_kind) BETWEEN 1 AND 512),
    target_id TEXT NOT NULL CHECK (octet_length(target_id) BETWEEN 1 AND 512),
    tenant_id TEXT NOT NULL CHECK (octet_length(tenant_id) BETWEEN 1 AND 512),
    key_epoch BIGINT NOT NULL CHECK (key_epoch >= 0),
    idempotency_key TEXT NOT NULL CHECK (octet_length(idempotency_key) BETWEEN 1 AND 512),
    transition_sha256 TEXT NOT NULL CHECK (transition_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    transition_bytes BYTEA NOT NULL
        CHECK (octet_length(transition_bytes) BETWEEN 1 AND 1048576)
);

-- One delivery identity binds to exactly one content digest. Bindings survive erasure:
-- they exist for invalidation safety, not for content.
CREATE TABLE evidence_deliveries (
    tenant_id TEXT NOT NULL CHECK (octet_length(tenant_id) BETWEEN 1 AND 512),
    key_epoch BIGINT NOT NULL CHECK (key_epoch >= 0),
    idempotency_key TEXT NOT NULL CHECK (octet_length(idempotency_key) BETWEEN 1 AND 512),
    bound_sha256 TEXT NOT NULL CHECK (bound_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    PRIMARY KEY (tenant_id, key_epoch, idempotency_key)
);

-- One tenant's canonical-continuity roster: current state replaced whole, history in the
-- journal. The bytes are opaque; roster versioning is the owning service's judgement. The
-- governor signature is stored alongside them so `open` can re-verify it, and `revision` is
-- the compare-and-set fence the publisher writes against, starting at 1.
CREATE TABLE continuity_rosters (
    tenant_id TEXT PRIMARY KEY CHECK (octet_length(tenant_id) BETWEEN 1 AND 512),
    roster_bytes BYTEA NOT NULL CHECK (octet_length(roster_bytes) BETWEEN 1 AND 134217728),
    roster_sha256 TEXT NOT NULL CHECK (roster_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    roster_signature TEXT NOT NULL CHECK (roster_signature ~ '^[0-9a-f]{128}$'),
    revision BIGINT NOT NULL DEFAULT 1 CHECK (revision > 0)
);
