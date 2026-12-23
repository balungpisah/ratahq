# Development-host key custody (Contabo `vmi2681319`)

This records who holds the secrets for the Contabo development host. It is not a
production-admission ceremony and it does not place secret values in the repository.

Retired 2026-09-13: the Hetzner host `sabrang-dev-01` was deleted with its
snapshots. Rebuilt 2026-09-16 on Contabo `vmi2681319` (`154.26.135.242`) with a
fresh ledger and fresh custody; pre-retirement material is gone.

## Holders

| Material | Holder | Location |
| --- | --- | --- |
| `HandleDerivationKey` | Accountable operator of Contabo instance `vmi2681319`, OS user `sabrang` | `/opt/sabrang/ratahq/deploy/development/runtime/custody.json` field `handle_derivation_key` (mode `0400`, uid `65532`) |
| `authority_integrity` | Same operator | `/opt/sabrang/ratahq/deploy/development/runtime/custody.json` field `authority_integrity` (mode `0400`, uid `65532`); mandatory MAC key for authority rows, operation receipts, and history records |
| `evidence_master` | Same operator | `/opt/sabrang/ratahq/deploy/development/runtime/custody.json` field `evidence_master` (mode `0400`, uid `65532`); root secret for per-tenant evidence attestation keys |
| `state_binding` | Same operator | `/opt/sabrang/ratahq/deploy/development/runtime/custody.json` field `state_binding` (mode `0400`, uid `65532`); Ed25519 signing seed for the durable authority head |
| `history_cursor_secret` | Same operator | `/opt/sabrang/ratahq/deploy/development/runtime/custody.json` field `history_cursor_secret` (mode `0400`, uid `65532`); HMAC key for opaque consumer history pagination cursors |
| Age backup identity (decrypt) | Same operator, **off the host** | Operator laptop `~/.config/sabrang/ratahq-backup.agekey` (mode `0600`). The host holds only `age-recipient.txt` |
| Workload client seeds (manager, demo) | Same operator | `/opt/sabrang/ratahq/deploy/development/runtime/*-credential.json` (mode `0600`, uid `65532`) |

Do not copy decrypting identities onto `vmi2681319`. A backup that can be read from the host it protects is not a backup against losing that host.

## Encryption at rest

- The guest root filesystem is on the Contabo local disk (`/dev/sda1`, 145 GiB).
- No provider backups or snapshots are enabled on `vmi2681319`. Logical PostgreSQL backups on the host are age-x25519 ciphertext under `/opt/sabrang/backups/` (cron `17 3 * * *` UTC, 14-day retention). Plaintext dumps must not remain after the backup script exits.
- `Debug` redaction of `HandleDerivationKey` is not encryption at rest.

## Rotation

Most custody secrets cannot be rotated in place. Stored rows are verified with the current secret
only, and the custody file has no field for an old one. A wrong secret loses no data: put the old
`custody.json` and its digest back and restart.

| Secret | Replacing it on a database that holds rows |
| --- | --- |
| `history_cursor_secret` | Works. Signs every person out of `/me` and invalidates history cursors |
| `state_binding` | The service refuses to start (`head-signature`) |
| `authority_integrity` | The service refuses to start (`row-mac`) |
| `handle_derivation_key` | The service refuses to start once identity rows exist |
| `evidence_master`, or an explicit evidence attestation secret or governor seed | Evidence already stored under it can no longer be opened |

### If a secret that cannot be rotated leaks

Stop and escalate to the owner. Do not edit `custody.json`, and do not restart with a new value:
no procedure here replaces these secrets and keeps the records. While the owner decides, withdraw
ingress; that is containment, not revocation. See "Rotation and revocation" in
[production-consumer-v1](production-consumer-v1.md). Supporting rotation needs a policy the owner
has not set.

### Rotate `history_cursor_secret`

1. Take a backup, and keep copies of `custody.json` and `runtime.json` until step 3 passes.
2. In `custody.json`, replace only `history_cursor_secret` with 64 new random hex characters
   (`openssl rand -hex 32`). Set `custody_bundle.sha256` in `runtime.json` to the SHA-256 of the
   new `custody.json`; without this the service refuses to start (`custody bundle digest
   mismatch`). Keep the owner and mode of both files.
3. Restart `ratahq`, then confirm `/readyz` and a token exchange. If either fails, restore both
   files and restart.

### Rotate the backup identity

Add a second age recipient, take one encrypted backup, restore it with the new identity, then
retire the old recipient. Keep the old identity until every backup made only for it has passed the
14-day window.

### Rotate a workload client key

Use the client lifecycle route, not the custody file: see "Rotation and revocation" in
[production-consumer-v1](production-consumer-v1.md).

Record the date, operator and, for backups, the restore rehearsal id. Never commit secret material.
The rehearsal once scheduled here for 2026-10-07 followed a procedure that could not work, and this
repository holds no record of it.
