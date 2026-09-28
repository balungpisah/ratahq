-- Durable committed business history. Rows contain typed summaries only; raw claim,
-- evidence, assertion, token, and seed material is intentionally absent.
CREATE TABLE business_history (
    operator_principal TEXT NOT NULL CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    event_position BIGINT NOT NULL CHECK (event_position > 0),
    event_id TEXT NOT NULL CHECK (octet_length(event_id) BETWEEN 1 AND 512),
    schema_version SMALLINT NOT NULL CHECK (schema_version = 1),
    scope_kind TEXT NOT NULL CHECK (scope_kind IN ('workload', 'tenant')),
    scope_client_id TEXT NULL CHECK (scope_client_id IS NULL OR octet_length(scope_client_id) BETWEEN 1 AND 512),
    scope_application_id TEXT NULL CHECK (scope_application_id IS NULL OR octet_length(scope_application_id) BETWEEN 1 AND 512),
    scope_tenant_id TEXT NOT NULL CHECK (octet_length(scope_tenant_id) BETWEEN 1 AND 512),
    actor_client_id TEXT NOT NULL CHECK (octet_length(actor_client_id) BETWEEN 1 AND 512),
    event_kind TEXT NOT NULL CHECK (octet_length(event_kind) BETWEEN 1 AND 128),
    target_type TEXT NOT NULL CHECK (octet_length(target_type) BETWEEN 1 AND 512),
    target_id TEXT NOT NULL CHECK (octet_length(target_id) BETWEEN 1 AND 512),
    target_secondary_id TEXT NULL CHECK (target_secondary_id IS NULL OR octet_length(target_secondary_id) BETWEEN 1 AND 512),
    operation_id TEXT NULL CHECK (operation_id IS NULL OR octet_length(operation_id) BETWEEN 1 AND 512),
    recorded_at_unix_seconds BIGINT NOT NULL CHECK (recorded_at_unix_seconds > 0),
    result_state TEXT NOT NULL CHECK (octet_length(result_state) BETWEEN 1 AND 512),
    summary JSONB NOT NULL,
    service_revision BIGINT NOT NULL CHECK (service_revision >= 0),
    event JSONB NOT NULL,
    PRIMARY KEY (operator_principal, event_position),
    CHECK ((scope_kind = 'tenant' AND scope_client_id IS NULL AND scope_application_id IS NULL)
        OR (scope_kind = 'workload' AND scope_client_id IS NOT NULL AND scope_application_id IS NOT NULL))
);

CREATE UNIQUE INDEX business_history_event_id
    ON business_history (operator_principal, event_id);
CREATE INDEX business_history_scope_position
    ON business_history (operator_principal, scope_tenant_id, event_position);
CREATE INDEX business_history_revision_position
    ON business_history (operator_principal, service_revision, event_position);
CREATE INDEX business_history_time
    ON business_history (operator_principal, recorded_at_unix_seconds, event_position);

CREATE TABLE registration_archives (
    operator_principal TEXT NOT NULL CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    request_id TEXT NOT NULL CHECK (octet_length(request_id) BETWEEN 1 AND 512),
    application_id TEXT NOT NULL CHECK (octet_length(application_id) BETWEEN 1 AND 512),
    key_id TEXT NOT NULL CHECK (octet_length(key_id) BETWEEN 1 AND 512),
    verifying_key BYTEA NOT NULL CHECK (octet_length(verifying_key) = 32),
    scope_tenant_id TEXT NULL CHECK (scope_tenant_id IS NULL OR octet_length(scope_tenant_id) BETWEEN 1 AND 512),
    filed_at_unix_seconds BIGINT NOT NULL CHECK (filed_at_unix_seconds > 0),
    pending_expires_at_unix_seconds BIGINT NOT NULL CHECK (pending_expires_at_unix_seconds >= filed_at_unix_seconds),
    retention_deadline_unix_seconds BIGINT NOT NULL CHECK (retention_deadline_unix_seconds >= filed_at_unix_seconds),
    archive JSONB NOT NULL,
    PRIMARY KEY (operator_principal, request_id)
);
CREATE INDEX registration_archives_identity
    ON registration_archives (operator_principal, application_id, key_id, verifying_key, filed_at_unix_seconds);
CREATE INDEX registration_archives_retention
    ON registration_archives (operator_principal, retention_deadline_unix_seconds, request_id);

CREATE TABLE status_challenges (
    operator_principal TEXT NOT NULL CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    challenge_id TEXT NOT NULL CHECK (octet_length(challenge_id) BETWEEN 1 AND 512),
    application_id TEXT NOT NULL CHECK (octet_length(application_id) BETWEEN 1 AND 512),
    key_id TEXT NOT NULL CHECK (octet_length(key_id) BETWEEN 1 AND 512),
    verifying_key BYTEA NOT NULL CHECK (octet_length(verifying_key) = 32),
    nonce_digest TEXT NOT NULL CHECK (nonce_digest ~ '^sha256:[0-9a-f]{64}$'),
    issued_at_unix_seconds BIGINT NOT NULL CHECK (issued_at_unix_seconds > 0),
    expires_at_unix_seconds BIGINT NOT NULL CHECK (expires_at_unix_seconds >= issued_at_unix_seconds),
    CHECK (expires_at_unix_seconds - issued_at_unix_seconds <= 120),
    PRIMARY KEY (operator_principal, challenge_id)
);
CREATE INDEX status_challenges_expiry ON status_challenges (operator_principal, expires_at_unix_seconds);
