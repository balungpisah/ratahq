-- R8 phase 6: the engine-artifact store and the store-global journal are retired.
--
-- No production path reads or writes rosters, observation snapshots, manifests or execution
-- artifacts, and no path appends a journal row without a tenant: authority commits journal
-- nothing (design lead decision 6) and every remaining journal event is a tenant evidence
-- event. The four tables are dropped with their rows, the tenant-less journal rows (the
-- retired roster, snapshot, manifest, artifact and legacy service-snapshot events) are
-- deleted, and the journal becomes the tenant evidence stream it already is: every row
-- carries its tenant and its tenant sequence.
--
-- Deleting the tenant-less rows leaves holes in the global "sequence" column. Nothing reads
-- that column as a gapless coordinate any more (tenant streams are verified on
-- tenant_sequence); new rows still take MAX + 1. Run with the service stopped: the DELETE and
-- the NOT NULL validation scan the journal under lock.
DROP TABLE artifacts;
DROP TABLE manifests;
DROP TABLE snapshots;
DROP TABLE rosters;

DELETE FROM journal WHERE tenant_id IS NULL;

ALTER TABLE journal
    ALTER COLUMN tenant_id SET NOT NULL,
    ALTER COLUMN tenant_sequence SET NOT NULL;
