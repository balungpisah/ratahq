-- Read-only upgrade check. Run with psql -X -v ON_ERROR_STOP=1 -f this-file.sql.
-- Outputs aggregate sizes only, never authority, credentials, or tenant identifiers.
-- A zero refusal count is a size/format prerequisite, not signature validation or admission.
BEGIN READ ONLY;
SET LOCAL statement_timeout = '15s';
SET LOCAL lock_timeout = '2s';
WITH envelope AS MATERIALIZED (
    SELECT octet_length(snapshot_bytes) AS encoded_bytes,
           CASE WHEN octet_length(snapshot_bytes) <= 8388608
                THEN convert_from(snapshot_bytes, 'UTF8')::jsonb END AS wire
    FROM service_snapshots
), measured AS (
    SELECT encoded_bytes, wire -> 'format_version' AS format_version,
           sizes.authority_bytes, sizes.component_count,
           coalesce(sizes.grant_partition_bytes, 0) AS grant_partition_bytes
    FROM envelope
    CROSS JOIN LATERAL (
        SELECT sum(octet_length(decode(component #>> '{}', 'base64')))
                   FILTER (WHERE jsonb_typeof(component) = 'string') AS authority_bytes,
               count(*) FILTER (WHERE jsonb_typeof(component) = 'string') AS component_count,
               -- The owner-grant component is budgeted separately from the ordinary three.
               sum(octet_length(decode(component #>> '{}', 'base64')))
                   FILTER (WHERE name = 'owner_grants' AND jsonb_typeof(component) = 'string')
                   AS grant_partition_bytes
        FROM (VALUES ('identity', wire #> '{identity,snapshot}'),
                     ('registry', wire #> '{registry,snapshot}'),
                     ('client_authority', wire -> 'client_authority'),
                     ('owner_grants', wire -> 'owner_grants')) AS parts(name, component)
    ) AS sizes
)
SELECT json_build_object(
    'snapshot_rows', count(*),
    'largest_encoded_bytes', coalesce(max(encoded_bytes), 0),
    'largest_authority_bytes', coalesce(max(authority_bytes), 0),
    'largest_ordinary_authority_bytes', coalesce(max(authority_bytes - grant_partition_bytes), 0),
    'largest_grant_partition_bytes', coalesce(max(grant_partition_bytes), 0),
    'encoded_limit_refusals', count(*) FILTER (WHERE encoded_bytes > 8388608),
    'format_refusals', count(*) FILTER (WHERE encoded_bytes <= 8388608 AND
        (format_version IS DISTINCT FROM '10'::jsonb OR component_count <> 4)),
    'authority_limit_refusals', count(*) FILTER (WHERE authority_bytes > 6288381),
    'ordinary_write_capacity_refusals',
        count(*) FILTER (WHERE authority_bytes - grant_partition_bytes > 4194304),
    'owner_grant_partition_refusals', count(*) FILTER (WHERE grant_partition_bytes > 1048576)
)
FROM measured;
ROLLBACK;
