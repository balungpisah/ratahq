-- Phase 2A evidence keyset pagination and stored payload digests:
-- 1. Store 32-byte binary SHA-256 payload digests on `evidence_records` and
--    `evidence_transitions` so keyset-paginated readers and index-assisted probes can verify
--    stored witnesses without forcing full-table on-the-fly SQL `sha256(...)` scans.
-- 2. Add `"C"`-collation composite keyset indexes on `evidence_records`,
--    `evidence_transitions`, and `evidence_deliveries` so keyset pagination runs in
--    deterministic byte order matching the in-memory reference regardless of database locale.

ALTER TABLE evidence_records
    ADD COLUMN payload_sha256 BYTEA NULL
        CONSTRAINT evidence_records_payload_sha256_len
            CHECK (payload_sha256 IS NULL OR octet_length(payload_sha256) = 32);

UPDATE evidence_records
SET payload_sha256 = COALESCE(sha256(record_bytes), sha256(tombstone_bytes))
WHERE payload_sha256 IS NULL;

ALTER TABLE evidence_transitions
    ADD COLUMN payload_sha256 BYTEA NULL
        CONSTRAINT evidence_transitions_payload_sha256_len
            CHECK (payload_sha256 IS NULL OR octet_length(payload_sha256) = 32);

UPDATE evidence_transitions
SET payload_sha256 = sha256(transition_bytes)
WHERE payload_sha256 IS NULL;

CREATE INDEX evidence_records_tenant_keyset_idx
    ON evidence_records (tenant_id, record_kind COLLATE "C", record_id COLLATE "C");

CREATE INDEX evidence_transitions_tenant_keyset_idx
    ON evidence_transitions (tenant_id, transition_id COLLATE "C");

CREATE INDEX evidence_deliveries_tenant_keyset_idx
    ON evidence_deliveries (tenant_id, key_epoch, idempotency_key COLLATE "C");
