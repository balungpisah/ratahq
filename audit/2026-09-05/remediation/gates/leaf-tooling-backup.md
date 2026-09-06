# Gates: backup/restore

Scope: T03, T04, T05. Own backup and rehearse-restore scripts. Disposable local Docker/Postgres only.

- [x] G1: Metadata and dump share one snapshot; concurrent writers cannot desync counts.
  EVIDENCE: `scripts/development/backup-postgres.sh` holds `pg_export_snapshot`, counts with `SET TRANSACTION SNAPSHOT`, and `pg_dump --snapshot`. `bash scripts/development/test-backup-restore-contract.sh` printed `BACKUP_CONTRACT_OK`. Live concurrent-writer Docker drill still required for CLOSE-05.

- [x] G2: No persistent plaintext dump; collision-resistant atomic publication.
  EVIDENCE: Dump is piped through `tee`/`age`; ciphertext uses `.partial` then `mv`; backup ids include 8 random bytes; `flock` serializes runs. Structural contract test passed. Kill-the-encryptor live drill remains CLOSE-05.

- [x] G3: Restore verifies compatibility; cleanup failure reports target_destroyed=false.
  EVIDENCE: `rehearse-restore.sh` checks runtime.json and genesis-plan.json hashes before launch; `RATAHQ_RESTORE_INJECT_CLEANUP_FAILURE=1` writes `RESTORE_REHEARSAL_CLEANUP_FAILED` with `target_destroyed: false` and residue. Unauthenticated probe path is contribution, not retired trust. Full restore rehearsal against a real image remains CLOSE-05.
