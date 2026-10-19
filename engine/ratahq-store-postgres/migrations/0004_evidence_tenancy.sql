-- Evidence identities are tenant partitions, not store-global names: the same
-- (record_kind, record_id) or transition_id under two tenants is an independent row with an
-- independent lifecycle revision. `tenant_id` columns already exist from 0001; this
-- migration makes them part of the primary keys and backfills the journal events so the
-- stored evidence stream can be filtered per tenant without losing the global sequence.

ALTER TABLE evidence_records DROP CONSTRAINT evidence_records_pkey;
ALTER TABLE evidence_records
    ADD PRIMARY KEY (tenant_id, record_kind, record_id);

-- Re-home the lifecycle-revision comment: it was written when the record identity was
-- store-global. The revision is local to the (tenant_id, record_kind, record_id) partition.
COMMENT ON COLUMN evidence_records.lifecycle_revision IS
    'Per-partition lifecycle revision, starts at zero; every novel transition under the same '
    'tenant advances it once, atomically with transition, delivery, and journal persistence. '
    'It is neither an operator snapshot revision nor a store-global counter.';

ALTER TABLE evidence_transitions DROP CONSTRAINT evidence_transitions_pkey;
ALTER TABLE evidence_transitions
    ADD PRIMARY KEY (tenant_id, transition_id);

-- Backfill tenant_id into the serialized evidence events. Pre-migration record and
-- transition identities were globally unique, so the state tables resolve each event's
-- partition unambiguously; erased records retain their tenant_id through the tombstone.
UPDATE journal AS entry
SET event = jsonb_set(entry.event, '{tenant_id}', to_jsonb(record.tenant_id), true)
FROM evidence_records AS record
WHERE entry.event->>'kind' = 'evidence-record-stored'
  AND record.record_kind = entry.event->>'record_kind'
  AND record.record_id = entry.event->>'record_id';

UPDATE journal AS entry
SET event = jsonb_set(entry.event, '{tenant_id}', to_jsonb(transition.tenant_id), true)
FROM evidence_transitions AS transition
WHERE entry.event->>'kind' = 'evidence-transition-stored'
  AND transition.transition_id = entry.event->>'transition_id';

UPDATE journal AS entry
SET event = jsonb_set(entry.event, '{tenant_id}', to_jsonb(transition.tenant_id), true)
FROM evidence_transitions AS transition
WHERE entry.event->>'kind' = 'evidence-record-erased'
  AND transition.transition_id = entry.event->>'erasure_transition_id';

-- A backfilled event that matched no state row keeps no tenant_id and fails this check;
-- new evidence events always carry their partition.
ALTER TABLE journal ADD CONSTRAINT journal_evidence_events_carry_tenant CHECK (
    event->>'kind' NOT IN
        ('evidence-record-stored', 'evidence-transition-stored', 'evidence-record-erased')
    OR octet_length(event->>'tenant_id') BETWEEN 1 AND 512
);
