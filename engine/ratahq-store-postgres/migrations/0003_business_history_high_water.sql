-- Cursor positions must remain monotonic after bounded retention deletes every visible
-- business-history row for an operator.  This row carries no business payload and therefore
-- does not weaken history erasure or retention.
CREATE TABLE business_history_high_water (
    operator_principal TEXT PRIMARY KEY
        CHECK (octet_length(operator_principal) BETWEEN 1 AND 512),
    event_position BIGINT NOT NULL CHECK (event_position >= 0)
);

-- Seed the fence for schemas that already contain migration-0002 history rows.  A new schema
-- simply has no rows here and initializes its first operator lazily in the write transaction.
INSERT INTO business_history_high_water (operator_principal, event_position)
SELECT operator_principal, MAX(event_position)
FROM business_history
GROUP BY operator_principal
ON CONFLICT (operator_principal) DO NOTHING;
