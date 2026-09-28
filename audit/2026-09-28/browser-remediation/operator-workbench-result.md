# Operator/workbench leaf result

Implemented the operator/workbench frontend leaf in the owned static files.

## Operator

- Added navigation and panels for Registrations, Applications & clients, Business history, and Diagnostics.
- Added authoritative `/operator/clients` loading with enabled/key/epoch/source-safe display and explicit loading/empty/error states.
- Added scoped history filters, UTC range validation, default 50/max 200 page sizes, opaque cursor paging, upper-revision display, and typed detail reads through `/operator/history/{event_id}`.
- Registration decision checks use the typed registration request read and retain an application-to-request index after approval rows leave the pending queue.
- Registration queue loads on entry/resume, preserves refusal-reason drafts and active input focus, and distinguishes initial loading, empty, network, and HTTP refusal states.
- Activity uses a keyboard-focusable live-log wrapper around a real ordered list; operation action columns have an accessible heading.

## Workbench

- Added action-adjacent local feedback for Capture and Lifecycle, preserving operation/claim/event/state/epoch identifiers.
- Added copy/download controls for full request and response output.
- Preserved dirty editor drafts during template selection and successful claim-to-lifecycle handoff.
- Corrected lifecycle guidance and validation: Correction requires a null replacement; Supersession requires a replacement; all seven transition kinds are validated.
- Added current-UTC whole-day date controls with a useful 30-day default window, synchronized with the existing advanced Unix-second fields. Empty, reversed, invalid-calendar, and unsafe ranges fail locally and focus the relevant field.
- Reset all Passport cursor/history/status controls after invalid, protocol, network, or HTTP page failures, including failure while loading a later page; a stale cursor is never restored after reset.
- Blank numeric/date controls now fail locally instead of becoming Unix zero.

## Leaf checks

`node --check` passes for `operator.js` and `app.js`; HTML duplicate-ID, label-target, and JS-reference scans pass; `git diff --check` passes for owned files. Mocked GhostChrome `frontend-probes.py` passes B18 empty date, B19 failed third-page reset, Capture local feedback, Join filed redownload, and lifecycle validation probes.

The integrated Rust shell test is currently blocked by the parallel bridge/backend work: the typed client methods referenced by the existing bridge (`get_consumer_history`, status challenge/status, operator history/detail/clients) are not yet present in `ratahq-consumer-client`. That is an integration seam outside this leaf.
