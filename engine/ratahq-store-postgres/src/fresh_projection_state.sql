-- Test-only parity oracle: compare complete logical state, not row counts or checksums.
SELECT jsonb_build_object(
    'counts', (SELECT COALESCE(jsonb_agg(to_jsonb(rows) ORDER BY to_jsonb(rows)), '[]'::jsonb)
        FROM contribution_projection_counts AS rows
        JOIN contribution_projection_partitions AS partition USING (partition_no)
        WHERE partition.operator_principal = $1),
    'members', (SELECT COALESCE(jsonb_agg(to_jsonb(rows) ORDER BY to_jsonb(rows)), '[]'::jsonb)
        FROM contribution_projection_members AS rows
        JOIN contribution_projection_partitions AS partition USING (partition_no)
        WHERE partition.operator_principal = $1),
    'current', (SELECT COALESCE(jsonb_agg(to_jsonb(rows) ORDER BY to_jsonb(rows)), '[]'::jsonb)
        FROM contribution_projection_current AS rows WHERE operator_principal = $1),
    'partitions', (SELECT COALESCE(jsonb_agg(to_jsonb(rows) ORDER BY to_jsonb(rows)), '[]'::jsonb)
        FROM contribution_projection_partitions AS rows WHERE operator_principal = $1),
    'journal', (SELECT COALESCE(jsonb_agg(to_jsonb(rows) ORDER BY to_jsonb(rows)), '[]'::jsonb)
        FROM journal AS rows),
    'history', (SELECT COALESCE(jsonb_agg(to_jsonb(rows) ORDER BY to_jsonb(rows)), '[]'::jsonb)
        FROM business_history AS rows WHERE operator_principal = $1)
)
