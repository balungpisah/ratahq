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

# Exercise the same inventory/removal/verification path against a real daemon when available.
if docker info >/dev/null 2>&1 && docker image inspect postgres:18.6-bookworm >/dev/null 2>&1; then
  live_name=ratahq-version-contract-live-$$
  docker create --name "$live_name" postgres:18.6-bookworm true >/dev/null
  RATAHQ_TEST_TRACK_CONTAINER="$live_name" bash "$subject" --self-test >"$test_root/live.log"
  ! docker container ls -a --format '{{.Names}}' | grep -Fx "$live_name" >/dev/null
  grep -Fx 'VERSION_COMPATIBILITY_SELF_TEST_OK' "$test_root/live.log" >/dev/null
fi
echo VERSION_COMPATIBILITY_CONTRACT_TEST_OK
