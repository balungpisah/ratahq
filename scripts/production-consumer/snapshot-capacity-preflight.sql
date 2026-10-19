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
           (CASE WHEN json_typeof(authority.value -> 'owner_presentation_grants') = 'object'
                 THEN octet_length(',"owner_presentation_grants":')
                    + octet_length((authority.value -> 'owner_presentation_grants')::text)
                 ELSE 0 END)
           + (CASE WHEN json_typeof(authority.value -> 'owner_grant_consent_revisions') = 'object'
                   THEN octet_length(',"owner_grant_consent_revisions":')
                      + octet_length((authority.value -> 'owner_grant_consent_revisions')::text)
                   ELSE 0 END) AS grant_partition_bytes
    FROM envelope
    CROSS JOIN LATERAL (
        SELECT sum(octet_length(decode(component #>> '{}', 'base64')))
                   FILTER (WHERE jsonb_typeof(component) = 'string') AS authority_bytes,
               count(*) FILTER (WHERE jsonb_typeof(component) = 'string') AS component_count
        FROM (VALUES (wire #> '{identity,snapshot}'),
                     (wire #> '{sessions,snapshot}'),
                     (wire #> '{decisions,snapshot}'),
                     (wire #> '{directory,snapshot}'),
                     (wire #> '{registry,snapshot}'),
                     (wire -> 'client_authority')) AS parts(component)
    ) AS sizes
    CROSS JOIN LATERAL (
        -- Keep JSON's original compact serialization: jsonb adds whitespace and
        -- would overcharge the grant partition when subtracting it from authority.
        SELECT nullif(convert_from(decode(wire ->> 'client_authority', 'base64'), 'UTF8'), '')
                   ::json AS value
    ) AS authority
)
SELECT json_build_object(
    'snapshot_rows', count(*),
    'largest_encoded_bytes', coalesce(max(encoded_bytes), 0),
    'largest_authority_bytes', coalesce(max(authority_bytes), 0),
    'largest_ordinary_authority_bytes', coalesce(max(authority_bytes - grant_partition_bytes), 0),
    'largest_grant_partition_bytes', coalesce(max(grant_partition_bytes), 0),
    'encoded_limit_refusals', count(*) FILTER (WHERE encoded_bytes > 8388608),
    'format_refusals', count(*) FILTER (WHERE encoded_bytes <= 8388608 AND
        (format_version IS DISTINCT FROM '8'::jsonb OR component_count <> 6)),
    'authority_limit_refusals', count(*) FILTER (WHERE authority_bytes > 6288381),
    'ordinary_write_capacity_refusals',
        count(*) FILTER (WHERE authority_bytes - grant_partition_bytes > 4194304),
    'owner_grant_partition_refusals', count(*) FILTER (WHERE grant_partition_bytes > 1048576)
)
FROM measured;
ROLLBACK;
