# Gates: 1.5.3 Production backup host

Scope: Encrypted backup + restore/cleanup on the deployment host with real age-identity custody

Owned paths: CLOSE-05 residual "Production backup host"; operational scripts only if a defect is found on that host. Requires authorization. Disposable Docker `BACKUP_RESTORE_DRILL_OK` is not this leaf.

- [x] G1: written authorization for the production-class host and custody material
  EVIDENCE: 2026-09-07 owner instruction to deal with CLOSE-05 residuals; host sabrang-dev-01; decrypt identity ~/.config/sabrang/ratahq-backup.agekey (off-host, not committed)

- [x] G2: encrypted backup created on that host; restore rehearsal matches snapshot; cleanup destroys owned resources
  EVIDENCE: cron plus sitting DEVELOPMENT_BACKUP_OK ratahq-20260907T061211Z-03015e604a69c799; restore of ratahq-20260907T031701Z printed RESTORE_REHEARSAL_OK rto=5s, target_destroyed true, residue [] (host-restore-rehearsal.json)

- [x] G3: SIGKILL leftover snapshot-session behavior is measured and documented for that host
  EVIDENCE: Pre-fix script wrote plaintext *.dump; SIGKILL left ratahq-20260907T061158Z.dump (shredded). Streaming script installed. SIGKILL after holder start left application_name=ratahq-backup-snapshot-holder-c66f929657f0368a active and a .dump.age.partial; holder terminated (sigkill-new-sessions.txt)

- [x] G4: no real customer dumps are left plaintext
  EVIDENCE: after streaming backup, glob ratahq-*.dump on /opt/sabrang/backups was empty; restore plaintext existed only in the rehearsal tmp and was shredded on EXIT
