-- Design section 12, F4: every operation receipt records the service revision of the commit
-- that wrote it, so start-up can refuse a receipt above the verified head (a head and its rows
-- rolled back while a newer receipt stayed). The store stamps the column inside the commit
-- transaction; it is not part of the receipt's result bytes.
--
-- Rows written before this migration carry no revision. They take the largest representable
-- value, which is above every head, so a store that still holds one refuses start-up
-- (`operation-revision`) instead of trusting a receipt it cannot place; such a store needs
-- re-initialisation. A constant default is a catalog-only change in PostgreSQL 11 and later:
-- no table rewrite. The default is then dropped, so every later INSERT must state the revision.
ALTER TABLE operations
    ADD COLUMN service_revision BIGINT NOT NULL DEFAULT 9223372036854775807
        CONSTRAINT operations_service_revision_positive CHECK (service_revision > 0);
ALTER TABLE operations ALTER COLUMN service_revision DROP DEFAULT;

-- The probe's "highest receipt revision of one operator" is one backward index step.
CREATE INDEX operations_revision_idx ON operations (operator_principal, service_revision);
