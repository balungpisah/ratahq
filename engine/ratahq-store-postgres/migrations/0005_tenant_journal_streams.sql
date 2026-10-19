-- Tenant-scoped evidence streams inside the global journal. Evidence record, transition,
-- erasure, and continuity-roster events already carry their `tenant_id` in the event
-- payload (enforced by `journal_evidence_events_carry_tenant` and the roster path); this
-- migration projects that partition into columns and assigns each tenant-scoped event a
-- per-tenant sequence in commit order. The tenant sequence is the bounded evidence
-- coordinate: a tenant's seals, rebuilds, and staleness probes fence on its own stream's
-- high water instead of the store-global journal high water, so a routine commit
-- elsewhere — another tenant's writes or a non-evidence event — neither invalidates this
-- tenant's sealed manifests nor forces a full-journal scan to read its history.

ALTER TABLE journal
    ADD COLUMN tenant_id TEXT,
    ADD COLUMN tenant_sequence BIGINT;

-- Backfill every tenant-scoped event: the partition comes from the payload the writer
-- already sealed, the tenant sequence is that event's rank inside its own partition by
-- global commit order. Non-tenant events stay NULL on both columns.
UPDATE journal AS entry
SET tenant_id = ranked.tenant_id,
    tenant_sequence = ranked.tenant_sequence
FROM (
    SELECT "sequence",
           event->>'tenant_id' AS tenant_id,
           ROW_NUMBER() OVER (
               PARTITION BY event->>'tenant_id'
               ORDER BY "sequence"
           ) AS tenant_sequence
    FROM journal
    WHERE event->>'kind' IN (
        'evidence-record-stored',
        'evidence-transition-stored',
        'evidence-record-erased',
        'continuity-roster-replaced'
    )
) AS ranked
WHERE entry."sequence" = ranked."sequence";

-- The coordinate pair is written together or not at all, exactly the tenant kinds carry
-- one, and a stamped column always agrees with the sealed payload — a row whose column
-- disagrees with its event is refused outright rather than silently trusted.
ALTER TABLE journal
    ADD CONSTRAINT journal_tenant_coordinates_paired CHECK (
        (tenant_id IS NULL) = (tenant_sequence IS NULL)
    ),
    ADD CONSTRAINT journal_tenant_coordinates_on_tenant_events CHECK (
        (tenant_sequence IS NOT NULL) = (event->>'kind' IN (
            'evidence-record-stored',
            'evidence-transition-stored',
            'evidence-record-erased',
            'continuity-roster-replaced'
        ))
    ),
    ADD CONSTRAINT journal_tenant_column_matches_event CHECK (
        tenant_id IS NULL
        OR tenant_id = event->>'tenant_id'
    );

-- One tenant sequence exactly once per tenant. The same index serves the filtered
-- high-water probes (COUNT/MAX over tenant_id) and paged stream reads
-- (tenant_id + tenant_sequence ordering), so neither grows with the global journal.
CREATE UNIQUE INDEX journal_tenant_sequence
    ON journal (tenant_id, tenant_sequence)
    WHERE tenant_id IS NOT NULL;

COMMENT ON COLUMN journal.tenant_id IS
    'Partition of a tenant-scoped event, mirroring event->>''tenant_id''; NULL on '
    'store-global events. Written with tenant_sequence in the same statement as the '
    'journal append.';
COMMENT ON COLUMN journal.tenant_sequence IS
    'Gapless per-tenant position of a tenant-scoped event in commit order, assigned '
    'transactionally as COALESCE(MAX(tenant_sequence), 0) + 1 over the same tenant_id. '
    'Two equal high waters for one tenant attest to the identical tenant history.';
