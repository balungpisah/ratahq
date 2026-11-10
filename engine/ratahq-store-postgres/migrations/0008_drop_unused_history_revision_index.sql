-- No read orders or filters business history by (service_revision, event_position) alone:
-- list reads walk business_history_scope_position and filter the revision there, and detail
-- reads use business_history_event_id. The index only cost every history insert.
DROP INDEX business_history_revision_position;
