#!/usr/bin/env bash
# Structural T03/T04/T05 contract checks that do not require a live database.
set -Eeuo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
backup=$root/scripts/development/backup-postgres.sh
restore=$root/scripts/development/rehearse-restore.sh
fail() { printf 'BACKUP_CONTRACT_REFUSED: %s\n' "$1" >&2; exit 1; }

grep -Fq 'pg_dump' "$backup" || fail "backup is not a dump"
grep -Fq -- '--snapshot=' "$backup" || fail "backup does not pin pg_dump to an exported snapshot"
grep -Fq 'SET TRANSACTION SNAPSHOT' "$backup" || fail "row counts are not taken on the dump snapshot"
if grep -E 'plain=.*\.dump"' "$backup" >/dev/null; then
    fail "backup still names a persistent plaintext dump path"
fi
grep -Fq 'age --encrypt' "$backup" || fail "backup does not encrypt"
grep -Fq '.partial' "$backup" || fail "backup does not isolate incomplete ciphertext"
grep -Fq 'flock' "$backup" || fail "backup does not serialize concurrent runs"
grep -Fq 'od -An -N8' "$backup" || fail "backup ids are not collision-resistant"

grep -Fq 'runtime_json_sha256' "$restore" || fail "restore does not check runtime compatibility"
grep -Fq 'genesis_plan_sha256' "$restore" || fail "restore does not check genesis compatibility"
grep -Fq 'RATAHQ_RESTORE_INJECT_CLEANUP_FAILURE' "$restore" || fail "restore has no cleanup-failure injection"
grep -Fq 'target_destroyed' "$restore" || fail "restore does not record destruction"
grep -Fq 'contribution/claims' "$restore" || fail "restore still probes the retired trust API"
if grep -n 'target_destroyed: true' "$restore" >/dev/null; then
    fail "restore still hard-codes target_destroyed true"
fi

# Injected cleanup failure must record residue and refuse success.
cd "$root"
python3 - <<'PY'
from pathlib import Path
text = Path("scripts/development/rehearse-restore.sh").read_text()
assert "write_record RESTORE_REHEARSAL_CLEANUP_FAILED false" in text
assert "target_destroyed: $destroyed" in text
print("BACKUP_CONTRACT_OK")
PY
