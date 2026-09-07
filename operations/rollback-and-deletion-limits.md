# Rollback and deletion limits (development host)

Threat-model decision for the authorized development environment (`sabrang-dev-01`, Hetzner `cx23`).

## Whole-database rollback

**Out of scope.** PERSIST-09 already states that no whole-database rollback resistance is
inferred from HMAC/MAC over entries. CLOSE-07 must keep that exclusion. A restored
`pg_dump` is the supported recovery path (`scripts/development/rehearse-restore.sh`); it
does not detect or prevent an attacker rolling the entire cluster to an older snapshot.

Hetzner Cloud server backups (enabled, window `06-10`) are a provider-side whole-disk
copy. Using them as a silent rollback of application state is **not** an integrity
control. If they are used for disaster recovery, treat the result as untrusted until the
encrypted logical backup + image + runtime digest triad from the host backup manifest
rehearses successfully.

## Physical deletion / effective erasure

What production-class storage on this host actually does:

| Store | What a successful application erasure does | What still remains |
| --- | --- | --- |
| PostgreSQL volume on the guest | Logical row/tombstone behaviour only | Bytes on unencrypted `ext4` until overwritten; volume snapshots if Hetzner backups captured that disk |
| `/opt/sabrang/backups/*.dump.age` | Nothing; backups are independent | Ciphertext retained 14 days by `backup-postgres.sh`, then deleted from this directory. Deletion is unlink, not secure erase. Off-site sync is **not** configured (`OFFSITE_SYNC_REFUSED`) |
| Age identity | N/A (off-host) | Operator laptop copy until that file is destroyed |
| Hetzner server backups | N/A | Provider copies until an operator deletes them in the Hetzner console |
| Discarded guest blocks | N/A | May remain on the physical disk after `DROP`/`DELETE` until the volume is destroyed |

In-repo PERSIST-04 tombstone authentication is not a claim that Hetzner storage or
logical backups forget. Effective erasure on this host requires: application erasure,
expiry/deletion of age ciphertext, deletion of Hetzner server backups, and eventually
destroying the volume. Residual copies after those steps are undeclared.

Do not infer GDPR-grade erasure from `DELETE` or from a passing restore rehearsal.
