# Gates: 1.5.5 Key custody

Scope: Who holds HandleDerivationKey and the evidence attestation secret; rotation; encryption at rest

Owned paths: CLOSE-05 residual "Key custody"; operations docs. Do not commit secrets. Requires owner.

- [x] G1: named holders for HandleDerivationKey and attestation secret
  EVIDENCE: operations/development-host-custody.md — HandleDerivationKey: sabrang-admin / OS user sabrang on sabrang-dev-01 in custody.json 0400 uid 65532; attestation secret not established (empty evidence store)

- [x] G2: rotation procedure exists and has been rehearsed once or scheduled with a date
  EVIDENCE: operations/development-host-custody.md rotation section; scheduled 2026-10-07; live keys not rotated this sitting

- [x] G3: encryption-at-rest location is named (not "redacted in Debug")
  EVIDENCE: unencrypted guest ext4 /dev/sda1; Hetzner server backups window 06-10; logical backups age-x25519 under /opt/sabrang/backups; decrypt identity off-host

- [x] G4: no secret material added to the git worktree
  CHECK: git -C ../../.. status --porcelain | python3 -c "import sys; t=sys.stdin.read(); print('SECRETS_STAGED' if any(x in t.lower() for x in ('.pem','credential.json','.env','agekey','custody.json')) else 'NO_SECRET_PATHS')"
  EXPECT: NO_SECRET_PATHS
  EVIDENCE: NO_SECRET_PATHS
