-- Reserve once, preserve caller order and report the first conflicting event.
-- A conflict refuses the whole surrounding transaction, including this range
-- reservation and any nonconflicting rows inserted before or after it.
WITH reserved AS (
    INSERT INTO business_history_high_water (operator_principal, event_position)
    SELECT $1, position + $2 FROM (
        SELECT COALESCE(MAX(event_position), 0) AS position
        FROM business_history WHERE operator_principal = $1) AS initial
    WHERE position <= $3
    ON CONFLICT (operator_principal) DO UPDATE
    SET event_position = business_history_high_water.event_position + $2
    WHERE business_history_high_water.event_position <= $3
    RETURNING event_position - $2 AS high_water
), macs AS (
    SELECT ordinal, history_mac
    FROM unnest($5::bytea[]) WITH ORDINALITY AS source(history_mac, ordinal)
), input AS MATERIALIZED (
    SELECT source.ordinal, reserved.high_water + source.ordinal AS position,
        source.value || jsonb_build_object('event_position', reserved.high_water + source.ordinal) AS event,
        macs.history_mac
    FROM jsonb_array_elements($4::jsonb) WITH ORDINALITY AS source(value, ordinal)
    JOIN macs ON macs.ordinal = source.ordinal
    CROSS JOIN reserved
), inserted AS (
    INSERT INTO business_history
        (operator_principal, event_position, event_id, schema_version,
         scope_kind, scope_client_id, scope_application_id, scope_tenant_id,
         actor_client_id, event_kind, target_type, target_id, target_secondary_id,
         operation_id, recorded_at_unix_seconds, result_state, summary, service_revision, event,
         history_mac)
    SELECT $1, position, event->>'event_id', (event->>'schema_version')::smallint,
        event#>>'{scope,kind}', event#>>'{scope,client_id}', event#>>'{scope,application_id}',
        event#>>'{scope,tenant_id}', event->>'actor_client_id', event->>'kind',
        event#>>'{target,resource_type}', event#>>'{target,resource_id}', event#>>'{target,secondary_id}',
        event->>'operation_id', (event->>'recorded_at_unix_seconds')::bigint,
        event->>'result_state', event->'summary', (event->>'service_revision')::bigint, event,
        history_mac
    FROM input ORDER BY ordinal
    ON CONFLICT (operator_principal, event_id) DO NOTHING
    RETURNING event_position
)
SELECT (SELECT high_water FROM reserved) AS high_water,
    (SELECT event->>'event_id' FROM input
     WHERE NOT EXISTS (SELECT 1 FROM inserted WHERE event_position = input.position)
     ORDER BY ordinal LIMIT 1) AS conflicting_event
