# Raya fixture response-field inventory

This is a human-readable summary of the response data in the fixture set. The JSON Schemas and fixture JSON are authoritative; the checker does not parse this prose as contract proof.

| Surface | Response fields |
|---|---|
| typed-claim admission | `result.operation_id`, `result.claim_id`, `result.participation_epoch`, `result.state` |
| lifecycle admission | `result.operation_id`, `result.event_id`, `result.claim_id`, `result.participation_epoch`, `result.state` |
| dispute-state read | `claim_id`, `participation_epoch`, `state`, `lifecycle_event_ids[]` |
| owner-presented projection | `subject`, `owner_presentation_grant_id`, `purpose`, `recipient`, `period.starts_at_unix_seconds`, `period.ends_at_unix_seconds`, `signals[].claim`, `signals[].state`, `signals[].finalized`, `counts_by_type.<signal_type>.active`, `.disputed`, `next_cursor`, `coverage_states[]` |

Operation response fixtures compare every contract field other than the opaque 64-hex `operation_id`, which is checked by its schema. GET response fixtures are compared exactly as parsed JSON. The Passport fixture has no top-level derived person score; contextual `value` and `incentive_context` content inside a signal remains platform-owned JSON.
