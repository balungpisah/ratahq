-- Authority as rows (docs/plans/2026-11-10-authority-rows-design.md, section 3). The head stays
-- in service_snapshots, whose revision is the per-operator fence. Rows are opaque to the store:
-- the service MACs every row, so these checks bound sizes and shapes only. Keys use the "C"
-- collation so keyset pages run in byte order whatever the database default is.
CREATE TABLE authority_entities (
    operator_principal TEXT NOT NULL CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    collection TEXT COLLATE "C" NOT NULL CHECK (octet_length(collection) BETWEEN 1 AND 128),
    entity_key TEXT COLLATE "C" NOT NULL CHECK (octet_length(entity_key) BETWEEN 1 AND 1024),
    tenant_id TEXT NULL CHECK (tenant_id IS NULL OR octet_length(tenant_id) BETWEEN 1 AND 512),
    schema_version SMALLINT NOT NULL CHECK (schema_version > 0),
    written_revision BIGINT NOT NULL CHECK (written_revision > 0),
    value_bytes BYTEA NOT NULL CHECK (octet_length(value_bytes) BETWEEN 1 AND 1048576),
    row_mac BYTEA NOT NULL CHECK (octet_length(row_mac) = 32),
    PRIMARY KEY (operator_principal, collection, entity_key)
);

-- Token rows sit outside the authority digest (design section 6) and are never updated.
CREATE TABLE authority_tokens (
    operator_principal TEXT NOT NULL CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    verifier TEXT COLLATE "C" NOT NULL CHECK (verifier ~ '^[0-9a-f]{64}$'),
    client_id TEXT NOT NULL CHECK (octet_length(client_id) BETWEEN 1 AND 512),
    expires_at_unix_seconds BIGINT NOT NULL CHECK (expires_at_unix_seconds >= 0),
    issued_revision BIGINT NOT NULL CHECK (issued_revision > 0),
    value_bytes BYTEA NOT NULL CHECK (octet_length(value_bytes) BETWEEN 1 AND 8192),
    row_mac BYTEA NOT NULL CHECK (octet_length(row_mac) = 32),
    PRIMARY KEY (operator_principal, verifier)
);

CREATE INDEX authority_tokens_expiry
    ON authority_tokens (operator_principal, expires_at_unix_seconds);
