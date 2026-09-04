# Raya fixture response-field inventory

This inventory is emitted verbatim by `scripts/check_raya_fixtures.py` so the seam contract can be amended once if its response vocabulary needs to become normative.

| Surface | Response fields |
|---|---|
| typed-claim admission | `result.operation_id`, `result.claim_id`, `result.participation_epoch`, `result.state` |
| lifecycle admission | `result.operation_id`, `result.event_id`, `result.claim_id`, `result.participation_epoch`, `result.state` |
| dispute-state read | `claim_id`, `participation_epoch`, `state`, `lifecycle_event_ids[]` |
| owner-presented projection | `subject`, `owner_presentation_grant_id`, `purpose`, `recipient`, `period.starts_at_unix_seconds`, `period.ends_at_unix_seconds`, `counts_by_domain.<domain>.affirmation`, `.attestation`, `.endorsement`, `.participation`, `coverage_states[]` |

Operation response fixtures use semantic comparison: every contract field other than the opaque 64-hex `operation_id` is exact, while `operation_id` is independently checked against its schema. GET response fixtures are compared exactly as parsed JSON. No fixture response carries a headline scalar.
