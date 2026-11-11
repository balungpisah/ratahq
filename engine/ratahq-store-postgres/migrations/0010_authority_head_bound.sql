-- The service_snapshots row now holds only the signed authority head (format 11), which
-- ratahq_store::MAX_AUTHORITY_HEAD_BYTES bounds at 4,096 bytes; authority rows hold the
-- state. The column keeps its 0001 bound for rows written before this migration.
-- NOT VALID: existing rows are not scanned, so the ALTER takes no table scan; every later
-- INSERT and UPDATE is checked.
ALTER TABLE service_snapshots
    ADD CONSTRAINT service_snapshots_authority_head_bytes
    CHECK (octet_length(snapshot_bytes) <= 4096) NOT VALID;
