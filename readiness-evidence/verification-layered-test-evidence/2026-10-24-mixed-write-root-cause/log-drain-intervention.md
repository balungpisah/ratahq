# Log-drain backpressure intervention — 2026-10-24

Status: prospective, before this measurement. No application source changes.

HTTP response consumption and structured stderr drainage currently run in
threads of the same Python process. Faster read cohorts can contend for its GIL.
The API writes structured telemetry synchronously, so a backed-up stderr pipe
could stall its executor even when the database is idle. This is a specific
measurement-induced backpressure hypothesis, not yet a demonstrated cause.

Use ordinary current20511 unchanged and the same Python HTTP clients, fixture,
workers and request count. Compare the normal bounded sanitized Python stderr
collector with an independent native cat process draining stderr to /dev/null,
in balanced normal/discard/discard/normal order for mix/8 and mix/32, 1,000
requests, analyzed256 seeds and fixed64 rows. All wire/replay/admission/restart/
preflight checks remain mandatory. Native discard is diagnostic only: it
intentionally loses stderr event evidence, so cannot replace an accepted
verification campaign or be adopted as the default benchmark logger. Numeric
non-200 wire diagnostics and harness errors remain retained. Capture stdout
normally; record discard explicitly. No raw stderr is written to disk.

A substantial repeatable tail change with only log drainage changed would
identify collector coupling. If so, implement a separate sanitizing collector
process retaining bounded evidence, and confirm in a fresh controlled campaign.
If not, retain that rejection and continue the independent native HTTP check.
