# Rollback and deletion limits (development host)

Threat-model decision for the authorized development environment. The operator keeps the details
of a particular host.

## Whole-database rollback

**Out of scope.** PERSIST-09 already states that no whole-database rollback resistance is
inferred from HMAC/MAC over entries. CLOSE-07 must keep that exclusion. A restored
`pg_dump` is the supported recovery path (`scripts/development/rehearse-restore.sh`); it
does not detect or prevent an attacker rolling the entire cluster to an older snapshot.

## Physical deletion / effective erasure

| Store | What a successful application erasure does | What still remains |
| --- | --- | --- |
| PostgreSQL volume | Logical row/tombstone behaviour only | Bytes on the disk until overwritten or the volume is destroyed |
| Encrypted backups | Nothing; backups are independent | Ciphertext until its retention ends (`backup-postgres.sh`). Deletion is unlink, not secure erase |
| Provider snapshots or backups, if a host has any | Nothing | Whole-disk copies outside the integrity boundary, until deleted at the provider |

In-repo PERSIST-04 tombstone authentication is not a claim that provider storage or
logical backups forget. Effective erasure requires application erasure, expiry or deletion of
every backup, and eventually destroying the volume and any provider copies. Residual copies after
those steps are undeclared.

Do not infer GDPR-grade erasure from `DELETE` or from a passing restore rehearsal.
