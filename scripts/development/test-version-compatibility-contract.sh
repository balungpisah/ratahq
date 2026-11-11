#!/usr/bin/env bash
set -Eeuo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
subject=$repo/scripts/development/rehearse-version-compatibility.sh
test_root=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-version-contract.XXXXXX")
trap 'rm -rf -- "$test_root"' EXIT HUP INT TERM

! grep -E 'deploy/development/runtime|chmod[[:space:]]+64[0-7]|chmod[[:space:]]+75[0-7]' "$subject" >/dev/null \
  || { echo 'VERSION_COMPATIBILITY_TEST_REFUSED: deployment fixture source or broad permission found' >&2; exit 1; }
self_test_output=$(bash "$subject" --self-test)
grep -Fx 'VERSION_COMPATIBILITY_SELF_TEST_OK' <<<"$self_test_output" >/dev/null
! grep -F 'VERSION_COMPATIBILITY_OK' <<<"$self_test_output" >/dev/null

if RATAHQ_TEST_INJECT_CLEANUP_FAILURE=1 bash "$subject" --self-test >"$test_root/injected.log" 2>&1; then
  echo 'VERSION_COMPATIBILITY_TEST_REFUSED: injected cleanup failure exited zero' >&2
  exit 1
fi
grep -F 'VERSION_COMPATIBILITY_CLEANUP_FAILED' "$test_root/injected.log" >/dev/null
! grep -F 'VERSION_COMPATIBILITY_OK' "$test_root/injected.log" >/dev/null

mkdir "$test_root/bin"
cat >"$test_root/bin/docker" <<'EOF'
#!/usr/bin/env bash
set -eu
echo "$*" >>"$MOCK_DOCKER_CALLS"
if [[ ${1:-} == inspect ]]; then
  echo 'mock inspect control-plane failure' >&2
  exit 70
fi
if [[ ${1:-} == container && ${2:-} == ls ]]; then
  [[ ${MOCK_LIST_FAILURE:-0} != 1 ]] || { echo 'mock list control-plane failure' >&2; exit 71; }
  [[ -e $MOCK_DOCKER_PRESENT ]] && echo mock-owned-container
  exit 0
fi
if [[ ${1:-} == rm ]]; then
  [[ ${MOCK_RM_FAILURE:-0} != 1 ]] || { echo 'mock rm failure' >&2; exit 72; }
  rm -f "$MOCK_DOCKER_PRESENT"
  exit 0
fi
echo "unexpected mock docker call: $*" >&2
exit 73
EOF
chmod +x "$test_root/bin/docker"
export MOCK_DOCKER_CALLS="$test_root/docker.calls" MOCK_DOCKER_PRESENT="$test_root/present"

if PATH="$test_root/bin:$PATH" MOCK_LIST_FAILURE=1 RATAHQ_TEST_TRACK_CONTAINER=mock-owned-container \
    bash "$subject" --self-test >"$test_root/list-failure.log" 2>&1; then
  echo 'VERSION_COMPATIBILITY_TEST_REFUSED: inventory failure exited zero' >&2
  exit 1
fi
grep -F 'residue=UNKNOWN:container:mock-owned-container inventory-query-failed' "$test_root/list-failure.log" >/dev/null

touch "$MOCK_DOCKER_PRESENT"
if PATH="$test_root/bin:$PATH" MOCK_RM_FAILURE=1 RATAHQ_TEST_TRACK_CONTAINER=mock-owned-container \
    bash "$subject" --self-test >"$test_root/rm-failure.log" 2>&1; then
  echo 'VERSION_COMPATIBILITY_TEST_REFUSED: removal failure exited zero' >&2
  exit 1
fi
grep -F 'residue=container:mock-owned-container removal-failed' "$test_root/rm-failure.log" >/dev/null

touch "$MOCK_DOCKER_PRESENT"
PATH="$test_root/bin:$PATH" RATAHQ_TEST_TRACK_CONTAINER=mock-owned-container bash "$subject" --self-test \
  >"$test_root/mock-success.log" 2>&1
[[ ! -e $MOCK_DOCKER_PRESENT ]]
grep -Fx 'VERSION_COMPATIBILITY_SELF_TEST_OK' "$test_root/mock-success.log" >/dev/null
! grep -q '^inspect ' "$MOCK_DOCKER_CALLS"

# Exercise the persisted-format comparison against synthetic base revisions. A git stub
# materializes each base tree carrying FIXTURE_SEALED_FORMAT; no git objects are written.
mkdir "$test_root/format-bin"
cat >"$test_root/format-bin/docker" <<'EOF'
#!/usr/bin/env bash
set -eu
if [[ ${1:-} == info ]]; then exit 0; fi
if [[ ${1:-} == image && ${2:-} == inspect ]]; then exit 0; fi
if [[ ${1:-} == container && ${2:-} == ls ]]; then exit 0; fi
if [[ ${1:-} == network && ${2:-} == ls ]]; then exit 0; fi
if [[ ${1:-} == volume && ${2:-} == ls ]]; then exit 0; fi
if [[ ${1:-} == image && ${2:-} == ls ]]; then exit 0; fi
echo "unexpected mock docker call: $*" >&2
exit 73
EOF
cat >"$test_root/format-bin/cargo" <<'EOF'
#!/usr/bin/env bash
echo FIXTURE_FORMAT_GATE_PASSED >&2
exit 75
EOF
chmod +x "$test_root/format-bin/docker" "$test_root/format-bin/cargo"

real_git=$(type -P git)
cat >"$test_root/format-bin/git" <<EOF
#!/usr/bin/env bash
# Dispatch stub: worktree add materializes a synthetic base tree carrying
# FIXTURE_SEALED_FORMAT without touching git objects; worktree list and every other git
# call delegate to the real binary.
set -eu
[[ \${1:-} == -C ]] || { echo "unexpected mock git call: \$*" >&2; exit 76; }
repo_arg=\$2; shift 2
if [[ \${1:-} == worktree && \${2:-} == add && \${3:-} == --detach ]]; then
  dir=\$4
  mkdir -p "\$dir/engine/ratahq-service/src" "\$dir/engine/ratahq-api/tests"
  # FIXTURE_SOURCE_KIND: rows (R8 phase 5 onward: starts from rows, persists the head),
  # dual-write (phase 4: head constant present, still persists the composite) or composite.
  case "\${FIXTURE_SOURCE_KIND:-rows}" in
    rows)
      printf 'pub(crate) fn verify_stored_head() {}\n' \\
        >"\$dir/engine/ratahq-service/src/authority_rows.rs"
      printf 'pub(crate) const AUTHORITY_HEAD_FORMAT_VERSION: u32 = %s;\n' "\$FIXTURE_SEALED_FORMAT" \\
        >"\$dir/engine/ratahq-service/src/authority_integrity.rs"
      printf 'const SEALED_SERVICE_STATE_FORMAT_VERSION: u32 = 10;\n' \\
        >"\$dir/engine/ratahq-service/src/service.rs"
      ;;
    dual-write)
      printf 'pub(crate) const AUTHORITY_HEAD_FORMAT_VERSION: u32 = 11;\n' \\
        >"\$dir/engine/ratahq-service/src/authority_integrity.rs"
      printf 'const SEALED_SERVICE_STATE_FORMAT_VERSION: u32 = %s;\n' "\$FIXTURE_SEALED_FORMAT" \\
        >"\$dir/engine/ratahq-service/src/service.rs"
      ;;
    composite)
      printf 'const SEALED_SERVICE_STATE_FORMAT_VERSION: u32 = %s;\n' "\$FIXTURE_SEALED_FORMAT" \\
        >"\$dir/engine/ratahq-service/src/service.rs"
      ;;
    *) echo "unknown FIXTURE_SOURCE_KIND" >&2; exit 77 ;;
  esac
  printf 'fn generate_synthetic_version_compatibility_fixture() {}\n' \\
    >"\$dir/engine/ratahq-api/tests/production_consumer_process.rs"
  exit 0
fi
exec "$real_git" -C "\$repo_arg" "\$@"
EOF
chmod +x "$test_root/format-bin/git"

# The current tree starts from authority rows, so it persists the signed head's format.
grep -Eq 'fn verify_stored_head[[:space:]]*\(' "$repo/engine/ratahq-service/src/authority_rows.rs"
current_format=$(grep -oE 'AUTHORITY_HEAD_FORMAT_VERSION: u32 = [0-9]+' \
  "$repo/engine/ratahq-service/src/authority_integrity.rs" | grep -oE '[0-9]+$')

# A base persisting any different format — the previous one (the 10 to 11 row cutover, from a
# composite base or the phase-4 dual write, whose head constant must not be mistaken for its
# persisted format) or a later one — must be refused with the fresh-ledger guidance rather
# than rehearsed.
for case in "composite:$((current_format - 1))" "dual-write:$((current_format - 1))" \
    "rows:$((current_format - 1))" "rows:$((current_format + 1))"; do
  kind=${case%%:*} base_format=${case#*:}
  if PATH="$test_root/format-bin:$PATH" RATAHQ_VERSION_BASE=fixture-base FIXTURE_SEALED_FORMAT=$base_format \
      FIXTURE_SOURCE_KIND=$kind bash "$subject" \
      >"$test_root/format-mismatch-$kind-$base_format.log" 2>&1; then
    echo "VERSION_COMPATIBILITY_TEST_REFUSED: $kind format $base_format mismatch exited zero" >&2
    exit 1
  fi
  grep -F "seals format $base_format but current seals $current_format" \
    "$test_root/format-mismatch-$kind-$base_format.log" >/dev/null
  grep -F 'fresh-ledger cutover (deploy/development/README.md)' \
    "$test_root/format-mismatch-$kind-$base_format.log" >/dev/null
  ! grep -F 'VERSION_COMPATIBILITY_OK' "$test_root/format-mismatch-$kind-$base_format.log" >/dev/null
done

# A rows base persisting the same format passes the comparison and proceeds into fixture
# generation.
if PATH="$test_root/format-bin:$PATH" RATAHQ_VERSION_BASE=fixture-base FIXTURE_SEALED_FORMAT=$current_format \
    FIXTURE_SOURCE_KIND=rows bash "$subject" \
    >"$test_root/format-match.log" 2>&1; then
  echo 'VERSION_COMPATIBILITY_TEST_REFUSED: format match unexpectedly exited zero' >&2
  exit 1
fi
! grep -F 'seals format' "$test_root/format-match.log" >/dev/null
grep -F 'FIXTURE_FORMAT_GATE_PASSED' "$test_root/format-match.log" >/dev/null

# Exercise the same inventory/removal/verification path against a real daemon when available.
if docker info >/dev/null 2>&1 && docker image inspect postgres:18.6-bookworm >/dev/null 2>&1; then
  live_name=ratahq-version-contract-live-$$
  docker create --name "$live_name" postgres:18.6-bookworm true >/dev/null
  RATAHQ_TEST_TRACK_CONTAINER="$live_name" bash "$subject" --self-test >"$test_root/live.log"
  ! docker container ls -a --format '{{.Names}}' | grep -Fx "$live_name" >/dev/null
  grep -Fx 'VERSION_COMPATIBILITY_SELF_TEST_OK' "$test_root/live.log" >/dev/null
fi
echo VERSION_COMPATIBILITY_CONTRACT_TEST_OK
