-- Contextual Passport v2 evidence persistence. Additive: no existing table is rewritten.
--
-- Evidence records and transitions are stored as opaque bytea with a detached digest
-- witness, exactly like sealed registry snapshots: schema, lifecycle, and authority are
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
-- the compare-and-set fence the publisher writes against (see 0003).
CREATE TABLE continuity_rosters (
    tenant_id TEXT PRIMARY KEY CHECK (octet_length(tenant_id) BETWEEN 1 AND 512),
    roster_bytes BYTEA NOT NULL CHECK (octet_length(roster_bytes) BETWEEN 1 AND 134217728),
    roster_sha256 TEXT NOT NULL CHECK (roster_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    roster_signature TEXT NOT NULL CHECK (roster_signature ~ '^[0-9a-f]{128}$'),
    revision BIGINT NOT NULL DEFAULT 1 CHECK (revision > 0)
);
