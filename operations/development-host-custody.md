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
| Evidence attestation secret | Same operator. Not established as a named file on this host: the evidence store has zero records, and the running service does not load a separate attestation-secret file | Process memory only if later established; empty evidence tables on a fresh 2026-09-16 ledger |
| Age backup identity (decrypt) | Same operator, **off the host** | Operator laptop `~/.config/sabrang/ratahq-backup.agekey` (mode `0600`). The host holds only `age-recipient.txt` |
| Workload client seeds (manager, demo) | Same operator | `/opt/sabrang/ratahq/deploy/development/runtime/*-credential.json` (mode `0600`, uid `65532`) |

Do not copy decrypting identities onto `vmi2681319`. A backup that can be read from the host it protects is not a backup against losing that host.

## Encryption at rest

- The guest root filesystem is on the Contabo local disk (`/dev/sda1`, 145 GiB).
- No provider backups or snapshots are enabled on `vmi2681319`. Logical PostgreSQL backups on the host are age-x25519 ciphertext under `/opt/sabrang/backups/` (cron `17 3 * * *` UTC, 14-day retention). Plaintext dumps must not remain after the backup script exits.
- `Debug` redaction of `HandleDerivationKey` is not encryption at rest.

## Rotation

Scheduled rehearsal date: **2026-10-07**. Procedure:

1. Generate a new `HandleDerivationKey` and remaining custody secrets with the same `ratahq-api init` / custody constructors used at bootstrap; keep the old set until the new process is ready.
2. Write the new `custody.json` (mode `0400`, uid `65532`), restart `ratahq`, confirm `/readyz` and a token exchange.
3. For backups: add a second age recipient, take one encrypted backup, restore it with the new identity, then retire the old recipient. Never rotate to a key that cannot decrypt retained ciphertext still inside the 14-day window.
4. Record the date, operator, and restore rehearsal id. Do not commit secret material.

This sitting did not rotate live keys.
