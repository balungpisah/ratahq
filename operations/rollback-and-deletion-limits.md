# Rollback and deletion limits (development host)

Threat-model decision for the authorized development environment (Contabo `vmi2681319`).

Retired 2026-09-13, deleted 2026-09-16: the Hetzner host `sabrang-dev-01`
(`cx23`) and its provider snapshots. The Hetzner-specific rows below are kept
as history; the live posture has no provider-side copies.

## Whole-database rollback

**Out of scope.** PERSIST-09 already states that no whole-database rollback resistance is
inferred from HMAC/MAC over entries. CLOSE-07 must keep that exclusion. A restored
`pg_dump` is the supported recovery path (`scripts/development/rehearse-restore.sh`); it
does not detect or prevent an attacker rolling the entire cluster to an older snapshot.

There are no provider-side whole-disk copies on the current host: Contabo
snapshots are not enabled on `vmi2681319`. Disaster recovery uses only the
encrypted logical backup + image + runtime digest triad from the host backup
manifest, rehearsed via `scripts/development/rehearse-restore.sh`.

## Physical deletion / effective erasure

What production-class storage on this host actually does:

| Store | What a successful application erasure does | What still remains |
| --- | --- | --- |
| PostgreSQL volume on the guest | Logical row/tombstone behaviour only | Bytes on the guest disk until overwritten; no volume snapshots exist (no provider backups) |
| `/opt/sabrang/backups/*.dump.age` | Nothing; backups are independent | Ciphertext retained 14 days by `backup-postgres.sh`, then deleted from this directory. Deletion is unlink, not secure erase. Off-site sync is **not** configured (`OFFSITE_SYNC_REFUSED`) |
| Age identity | N/A (off-host) | Operator laptop copy until that file is destroyed |
| Contabo snapshots | N/A | None exist; if ever enabled, they are whole-disk copies outside the integrity boundary |
| Discarded guest blocks | N/A | May remain on the physical disk after `DROP`/`DELETE` until the volume is destroyed |
| Hetzner server backups (retired host) | N/A | Were provider copies until deleted with the snapshots on 2026-09-16 |

In-repo PERSIST-04 tombstone authentication is not a claim that provider storage or
logical backups forget. Effective erasure on this host requires: application erasure,
expiry/deletion of age ciphertext, and eventually destroying the volume (plus deleting
any provider snapshots, of which none currently exist). Residual copies after those steps are undeclared.

Do not infer GDPR-grade erasure from `DELETE` or from a passing restore rehearsal.
