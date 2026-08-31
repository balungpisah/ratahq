-- Forward-only production-consumer persistence. Existing registry/genesis tables are not
-- rewritten: `service_snapshots` becomes the revision authority only after explicit cutover.

CREATE TABLE service_snapshots (
    operator_principal TEXT PRIMARY KEY CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    snapshot_bytes BYTEA NOT NULL CHECK (octet_length(snapshot_bytes) BETWEEN 1 AND 536870912),
    snapshot_sha256 TEXT NOT NULL CHECK (snapshot_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    revision BIGINT NOT NULL CHECK (revision > 0)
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
