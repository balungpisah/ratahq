# Rollback and deletion limits (development host)

Threat-model decision for the authorized development environment.

## Whole-database rollback

**Out of scope.** PERSIST-09 already states that no whole-database rollback resistance is
inferred from HMAC/MAC over entries. CLOSE-07 must keep that exclusion. A restored
`pg_dump` is the supported recovery path (`scripts/development/rehearse-restore.sh`); it
does not detect or prevent an attacker rolling the entire cluster to an older snapshot.

A restore from an honest older backup no longer undoes a departure or an erasure when the
removals list is configured and its newest copy is used: the service applies them again before it
opens (`operations/production-consumer-v1.md`, "The removals list").

## Rolling back to an older release

After a renewal of access an older release stops working in part or entirely. See
[access renewal](production-consumer-v1.md#access-renewal) before you roll back.

## Physical deletion / effective erasure

| Store | What a successful application erasure does | What still remains |
| --- | --- | --- |
| PostgreSQL volume | Logical row/tombstone behaviour only | Bytes on the disk until overwritten or the volume is destroyed |
| Encrypted backups | Nothing; backups are independent | Ciphertext until its retention ends (`backup-postgres.sh`). Deletion is unlink, not secure erase |
| Removals list and its copies | An entry with the signed erasure: ids, digests, time and the reason its author wrote. Never the erased content | Kept as long as any older backup exists |
| Provider snapshots or backups, if a host has any | Nothing | Whole-disk copies outside the integrity boundary, until deleted at the provider |

In-repo PERSIST-04 tombstone authentication is not a claim that provider storage or
logical backups forget. Effective erasure requires application erasure, expiry or deletion of
every backup, and eventually destroying the volume and any provider copies. Residual copies after
those steps are undeclared.

Do not infer GDPR-grade erasure from `DELETE` or from a passing restore rehearsal.
