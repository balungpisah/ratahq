-- Durable end-person (subject) sessions (docs/plans/end-person-authentication.md §3, P2).
-- Rows are keyed by an HMAC-SHA-256 verifier of the raw cookie handle under a service custody
-- key; the raw handle never reaches this table. `anchor` is the identity register's
-- tamper-evident session anchor, revalidated against current identity state at every use.
CREATE TABLE subject_sessions (
    operator_principal TEXT NOT NULL CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    verifier TEXT NOT NULL CHECK (verifier ~ '^[0-9a-f]{64}$'),
    verifier_key_version SMALLINT NOT NULL CHECK (verifier_key_version > 0),
    family TEXT NOT NULL CHECK (octet_length(family) BETWEEN 1 AND 512),
    application_id TEXT NOT NULL CHECK (octet_length(application_id) BETWEEN 1 AND 512),
    class TEXT NOT NULL CHECK (octet_length(class) BETWEEN 1 AND 64),
    anchor BYTEA NOT NULL CHECK (octet_length(anchor) BETWEEN 1 AND 4096),
    issued_at_unix_seconds BIGINT NOT NULL CHECK (issued_at_unix_seconds >= 0),
    last_used_at_unix_seconds BIGINT NOT NULL CHECK (last_used_at_unix_seconds >= issued_at_unix_seconds),
    idle_timeout_seconds BIGINT NOT NULL CHECK (idle_timeout_seconds > 0),
    absolute_expires_at_unix_seconds BIGINT NOT NULL CHECK (absolute_expires_at_unix_seconds > issued_at_unix_seconds),
    revoked_at_unix_seconds BIGINT NULL,
    revocation_reason TEXT NULL CHECK (revocation_reason IS NULL OR octet_length(revocation_reason) BETWEEN 1 AND 128),
    PRIMARY KEY (operator_principal, verifier),
    CHECK ((revoked_at_unix_seconds IS NULL) = (revocation_reason IS NULL))
);

CREATE INDEX subject_sessions_family
    ON subject_sessions (operator_principal, family);
CREATE INDEX subject_sessions_expiry
    ON subject_sessions (operator_principal, absolute_expires_at_unix_seconds);
