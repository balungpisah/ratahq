-- A new single claim in an existing authorization partition has no old counts
-- or memberships to subtract. Every write is gated on the same materialized
-- input. A missing partition, identity collision or prior projection produces
-- no changes, so the caller can use the general projection updater instead.
-- The surrounding serializable transaction holds this operator's snapshot lock.
-- Opt-in parity tests cross-check all derived rows, history, and journal against
-- the general updater in rollback-isolated savepoints before applying this path.
-- A NULL journal event ($4) is an authority commit, which journals nothing.
WITH fresh AS MATERIALIZED (
    SELECT record.*, partition.partition_id, partition.partition_no
    FROM contribution_records AS record
    JOIN contribution_projection_partitions AS partition
      ON partition.partition_id = contribution_partition_id(
          record.operator_principal, record.scope_key, record.projection_grant_id,
          record.projection_purpose, record.projection_recipient)
     AND (partition.operator_principal, partition.scope_key, partition.projection_grant_id,
          partition.projection_purpose, partition.projection_recipient) =
         (record.operator_principal, record.scope_key, record.projection_grant_id,
          record.projection_purpose, record.projection_recipient)
    WHERE record.operator_principal = $1 AND record.sequence = $2 AND record.kind = 'claim'
      AND NOT EXISTS (
          SELECT 1 FROM contribution_projection_current AS current
          WHERE current.operator_principal = record.operator_principal
            AND current.scope_key = record.scope_key AND current.record_key = record.record_key)
), nodes AS MATERIALIZED (
    SELECT partition_no, level::smallint AS node_level,
        div(projection_activity_at, power(16::numeric, level)) AS node_prefix,
        record_key, projection_signal_type AS signal_type,
        CASE WHEN projection_state = 'active' THEN 1::bigint ELSE 0::bigint END AS active,
        CASE WHEN projection_state = 'disputed' THEN 1::bigint ELSE 0::bigint END AS disputed
    FROM fresh CROSS JOIN generate_series(0, 16) AS level
    WHERE projection_state IN ('active', 'disputed')
      AND (NOT projection_confidential OR projection_purpose = 'safety')
), written_counts AS (
    INSERT INTO contribution_projection_counts
        (partition_no, node_level, node_prefix, signal_type, active, disputed)
    SELECT partition_no, node_level, node_prefix, signal_type, active, disputed FROM nodes
    ON CONFLICT (partition_no, node_level, node_prefix, signal_type) DO UPDATE
    SET active = contribution_projection_counts.active + EXCLUDED.active,
        disputed = contribution_projection_counts.disputed + EXCLUDED.disputed
), written_members AS (
    INSERT INTO contribution_projection_members
        (partition_no, node_level, node_prefix, record_key)
    SELECT partition_no, node_level, node_prefix, record_key FROM nodes
), written_current AS (
    INSERT INTO contribution_projection_current
        (partition_id, operator_principal, scope_key, record_key, sequence, projection_grant_id,
         projection_purpose, projection_recipient, projection_consent_start, projection_consent_end,
         projection_activity_at, projection_confidential, projection_signal_type, projection_state)
    SELECT partition_id, operator_principal, scope_key, record_key, sequence, projection_grant_id,
        projection_purpose, projection_recipient, projection_consent_start, projection_consent_end,
        projection_activity_at, projection_confidential, projection_signal_type, projection_state
    FROM fresh RETURNING 1
), purged_history AS (
    DELETE FROM business_history WHERE EXISTS (SELECT 1 FROM fresh) AND ctid IN (
        SELECT ctid FROM business_history WHERE operator_principal = $1
        AND recorded_at_unix_seconds < $5
        ORDER BY recorded_at_unix_seconds, event_position LIMIT $6)
), appended AS (
    INSERT INTO journal ("sequence", recorded_at_unix_seconds, event)
    SELECT (SELECT COALESCE(MAX("sequence"), 0) + 1 FROM journal), $3, $4 FROM fresh
    WHERE $4::jsonb IS NOT NULL
)
SELECT EXISTS (SELECT 1 FROM written_current)
