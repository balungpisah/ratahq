# History and applicant-status rollout

These changes require an additive backend rollout before the redesigned browser surfaces
are exposed. The browser must not advertise a capability whose deployed API is older than
the shell that serves it.

1. Take and verify a PostgreSQL backup using the existing production runbook. Preserve
   the current runtime configuration and deployment image digest. Restore into an
   isolated database and exercise service startup before treating the backup as usable.
2. Apply embedded migrations `0002_browser_remediation.sql` and
   `0003_business_history_high_water.sql` with the migration principal. The latter
   preserves pagination positions even after all retained events expire. Apply the
   accompanying exact least-privilege runtime grants. Do not use initialization as an
   upgrade path, truncate any table, or relax the runtime role to database owner.
3. Deploy the API and verify readiness, history append/read, registration filing and
   dedicated status proof on a synthetic application. Check a retry returns the original
   operation and produces no second business event.
4. Deploy the shell and edge allowlist together. Check public registration/status/console,
   private workbench, and operator authentication independently. Keep the API private;
   a public BFF status endpoint does not grant workload access.
5. Exercise a synthetic pending registration, approve it, check status with its original
   downloaded file, unlock the console and verify committed action history. Keep seeds
   out of logs, screenshots, browser storage, and history rows.

## Retention and history coverage

Business history defaults to 365 days and is independent of operation idempotency replay
retention. Set `RATAHQ_HISTORY_RETENTION_SECONDS` on the API process to a positive value no
greater than 315,360,000 seconds (10 years); an unset variable uses 31,536,000 seconds
(365 days), and an invalid value refuses service startup. The same validated setting controls
history and archive logical expiry; physical cleanup is bounded per commit.
Surviving receipts retain their original opaque operation IDs and exact replay results. New
operation IDs also bind canonical command meaning, so reuse of an expired receipt key does
not overwrite retained history. Reusing a still-retained key with changed meaning remains a
conflict. Clients should keep one random key per logical action and preserve it for retries.

Registration pending expiry and pending/active decision caps keep their existing meaning;
archived status does not extend a pending application's eligibility for approval.

Complete history begins when the new writer is enabled. Startup reconstructs supported
business actions from surviving operation receipts and recoverable registrations. Earlier actions that have already been
pruned cannot be reconstructed. Any recoverable record imported during an upgrade must
carry `sealed-state-backfill` provenance and its snapshot coverage revision; neither the interface nor operators should
interpret absence from pre-upgrade history as proof that an action never happened.

No claim text or evidence payload belongs in the history ledger. Authorized current-state
reads remain the source of those details, including their current erasure disposition.
A backup still contains retained history and archived registration contact information;
existing access and deletion controls apply to it.

## Rollback

The presentation layer can be rolled back independently while the new backend continues
to write history. After the new history writer is enabled, reverting to a backend that
omits these atomic writes creates an audit gap and is not a safe rollback. Keep a
compatible backend writer, or pause writes while deploying a corrected compatible build.
Do not drop the additive tables to make an old binary start. A backend rollback must also
preserve the status nonce consumption and registration archive guarantees.

## Operational distinction

Business history records committed domain changes. Failed requests, reads, logins,
network timings and process health belong to diagnostics. Browser Lock clears local
credential material and invalidates pending UI callbacks; it cannot cancel a server
transaction that has already committed. Unknown mutation outcomes are reconciled against
authorized durable history before a new logical action is created.
