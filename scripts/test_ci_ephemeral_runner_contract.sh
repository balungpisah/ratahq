#!/bin/sh
# Contract test for RataHQ's per-run disposable runner lifecycle.
# Runs unprivileged: every refusal below must trigger before the root check.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
BOOT="$REPO/operations/ci/bootstrap-ratahq-ephemeral-runner.sh"
CLEAN="$REPO/operations/ci/cleanup-ratahq-ephemeral-runner.sh"
PINS="$REPO/operations/ci/hot-cache-pins.json"
URL=https://github.com/sabrang-mdp/ratahq

# The tool cache program is repository-owned (operations/ci/tool_cache.py)
# and installed on the CI host as /usr/local/sbin/ratahq-ci-tool-cache.
TOOL=${SABRANG_CI_TOOL_CACHE:-$REPO/operations/ci/tool_cache.py}
[ -n "$TOOL" ] || { echo "RATAHQ_EPHEMERAL_CONTRACT_REFUSED: set SABRANG_CI_TOOL_CACHE to the tool cache program" >&2; exit 1; }

TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-ephemeral.XXXXXX")
TEST_ROOT=$(CDPATH= cd -- "$TEST_ROOT" && pwd -P)
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM

# 1. Both lifecycle scripts exist, execute, and parse.
[ -x "$BOOT" ] && [ -x "$CLEAN" ]
bash -n "$BOOT"
bash -n "$CLEAN"
echo RATAHQ_EPHEMERAL_SCRIPTS_OK

# 2. Neither script names a Rakan path. "Rakan path" here means Rakan's cache
# namespace and Rakan's control/script paths, which must never be consumed.
# The protected co-tenant host paths (/opt/actions-runner-rakan,
# /home/rakan-ci) ARE named as refusal targets, mirroring Rakan's
# PROTECTED_RATAHQ_ROOT, and that distinction is pinned below.
if grep -En 'sabrang-ci/rakan|/root/rakan|rakan-shared-host|bootstrap-rakan|cleanup-rakan|dryrun-rakan|hot-cache-lib|ops/ci|sabrang-mdp/rakan|(^|[^A-Z_])(RUNNER_ARCHIVE_SOURCE|OTP_ARCHIVE_SOURCE|RUSTUP_INIT_SOURCE|RUST_TOOLCHAIN_CACHE_SOURCE|RUNNER_TOOL_CACHE_SOURCE)' "$BOOT" "$CLEAN" > "$TEST_ROOT/rakan.out" 2>&1; then
    echo "Rakan path named by lifecycle script:" >&2
    cat "$TEST_ROOT/rakan.out" >&2
    exit 1
fi
grep -Fq '/opt/actions-runner-rakan' "$BOOT" && grep -Fq '/home/rakan-ci' "$BOOT"
grep -Fq '/opt/actions-runner-rakan' "$CLEAN" && grep -Fq '/home/rakan-ci' "$CLEAN"
echo RATAHQ_EPHEMERAL_NO_RAKAN_PATH_OK

# 3. Wrong RUNNER_URL is refused (functional, unprivileged).
if STAMP=unittest3 RUNNER_URL=https://github.com/sabrang-mdp/rakan bash "$BOOT" > "$TEST_ROOT/url.out" 2>&1; then exit 1; fi
grep -Fq 'RUNNER_URL must be exactly' "$TEST_ROOT/url.out"
if STAMP=unittest3 RUNNER_URL=https://github.com/sabrang-mdp/ratahq-fork bash "$BOOT" > "$TEST_ROOT/url2.out" 2>&1; then exit 1; fi
grep -Fq 'RUNNER_URL must be exactly' "$TEST_ROOT/url2.out"
if STAMP=unittest3 env -u RUNNER_URL bash "$BOOT" > "$TEST_ROOT/url3.out" 2>&1; then exit 1; fi
grep -Fq 'RUNNER_URL must be exactly' "$TEST_ROOT/url3.out"
echo RATAHQ_EPHEMERAL_URL_REFUSAL_OK

# 4. Protected paths are refused (functional, unprivileged), on both scripts.
i=0
for target in 'RUNNER_ROOT=/opt/actions-runner-rakan' \
    'RUNNER_HOME=/home/rakan-ci' \
    'RUNNER_ROOT=/opt/actions-runner-ratahq' \
    'RUNNER_ROOT=/opt/actions-runner-ratahq/sub' \
    'RUNNER_ROOT=/opt/ephemeral-2' \
    'RUNNER_ROOT=/opt/ephemeral-2/_work' \
    'RUNNER_ROOT=/var/cache/sabrang-ci' \
    'RUNNER_ROOT=/var/cache/sabrang-ci/ratahq'; do
    i=$((i + 1))
    if STAMP=unittest4 RUNNER_URL="$URL" env "$target" bash "$BOOT" > "$TEST_ROOT/prot-boot-$i.out" 2>&1; then
        echo "bootstrap accepted protected target: $target" >&2; exit 1
    fi
    grep -Fq 'refusing protected path' "$TEST_ROOT/prot-boot-$i.out"
    if STAMP=unittest4 env "$target" bash "$CLEAN" > "$TEST_ROOT/prot-clean-$i.out" 2>&1; then
        echo "cleanup accepted protected target: $target" >&2; exit 1
    fi
    grep -Fq 'refusing protected path' "$TEST_ROOT/prot-clean-$i.out"
done
if STAMP='../evil' RUNNER_URL="$URL" bash "$BOOT" > "$TEST_ROOT/stamp.out" 2>&1; then exit 1; fi
grep -Fq 'STAMP must begin alphanumerically' "$TEST_ROOT/stamp.out"
if STAMP='../evil' bash "$CLEAN" > "$TEST_ROOT/stamp2.out" 2>&1; then exit 1; fi
grep -Fq 'STAMP must begin alphanumerically' "$TEST_ROOT/stamp2.out"
if env -u STAMP bash "$CLEAN" > "$TEST_ROOT/stamp3.out" 2>&1; then exit 1; fi
grep -Fq 'STAMP is required' "$TEST_ROOT/stamp3.out"
echo RATAHQ_EPHEMERAL_PROTECTED_PATH_OK

# 5. A fully valid invocation still refuses without root (root gate exists).
if STAMP=unittest5 RUNNER_URL="$URL" RUNNER_TOKEN=never-used SABRANG_CI_TOOL_CACHE="$TOOL" bash "$BOOT" > "$TEST_ROOT/root.out" 2>&1; then exit 1; fi
grep -Fq 'run as root' "$TEST_ROOT/root.out"
if STAMP=unittest5 bash "$CLEAN" > "$TEST_ROOT/root2.out" 2>&1; then exit 1; fi
grep -Fq 'run as root' "$TEST_ROOT/root2.out"
echo RATAHQ_EPHEMERAL_ROOT_GATE_OK

# 6. The decided per-run model is pinned in the script text.
grep -Fq 'useradd --system' "$BOOT"
grep -Fq -- '--groups docker' "$BOOT"
grep -Fq 'must not be a sudo member' "$BOOT"
grep -Fq -- '--ephemeral' "$BOOT"
grep -Fq -- '--disableupdate' "$BOOT"
grep -Fq -- '--labels' "$BOOT"
grep -Fq 'sabrang-ci-ephemeral' "$BOOT"
grep -Fq 'svc.sh install' "$BOOT"
grep -Fq 'svc.sh start' "$BOOT"
grep -Fq 'NoNewPrivileges=true' "$BOOT"
grep -Fq 'RATAHQ_EPHEMERAL_RUNNER_OK' "$BOOT"
grep -Fq -- '--strict' "$BOOT"
grep -Fq 'seed-runner-hot-cache.sh' "$BOOT"
grep -Fq 'resolve --repo ratahq' "$BOOT"
grep -Fq 'RATAHQ_RUSTUP_INIT_SOURCE' "$BOOT"
grep -Fq 'pgrep -u' "$CLEAN"
grep -Fq 'userdel --remove' "$CLEAN"
grep -Fq 'disable --now' "$CLEAN"
grep -Fq 'RATAHQ_EPHEMERAL_CLEANUP_OK' "$CLEAN"
echo RATAHQ_EPHEMERAL_MODEL_PINNED_OK

# 7. DRYRUN=1 stops before config.sh (ordering: the dry-run early exit sits
# above the registration call in main).
dryrun_line=$(grep -n 'DRYRUN == 1' "$BOOT" | head -1 | cut -d: -f1)
config_line=$(grep -n '^  configure_runner$' "$BOOT" | head -1 | cut -d: -f1)
[ -n "$dryrun_line" ] && [ -n "$config_line" ] && [ "$dryrun_line" -lt "$config_line" ]
grep -Fq 'RATAHQ_EPHEMERAL_DRYRUN_CLEANUP_OK' "$BOOT"
echo RATAHQ_EPHEMERAL_DRYRUN_ORDER_OK

# 8. The bootstrap rustup-init constants stay in lockstep with the pins file.
python3 - "$BOOT" "$PINS" <<'PY'
import json, re, sys
text = open(sys.argv[1], encoding="utf-8").read()
pins = json.load(open(sys.argv[2], encoding="utf-8"))
by_name = {e["name"]: e for e in pins["entries"]}
entry = by_name["rustup-init"]
version = re.search(r"^readonly RUSTUP_INIT_VERSION=(\S+)$", text, re.M).group(1)
sha = re.search(r"^readonly RUSTUP_INIT_SHA256=([0-9a-f]{64})$", text, re.M).group(1)
assert entry["version"] == version, (entry["version"], version)
assert entry["sha256"] == sha
assert entry["kind"] == "file" and entry["export_as"] == "RATAHQ_RUSTUP_INIT_SOURCE"
assert entry["source"].startswith("https://static.rust-lang.org/")
print("RATAHQ_EPHEMERAL_RUSTUP_PIN_OK")
PY

# 9. Strict cache resolution fails closed on a missing pin and resolves when
# complete (the semantics both scripts rely on: --strict everywhere).
UID_NOW=$(id -u)
CACHE="$TEST_ROOT/cache"
tool() { python3 "$TOOL" --root "$CACHE" --expect-uid "$UID_NOW" "$@"; }
tool init --repo ratahq >/dev/null
printf 'runner-payload' > "$TEST_ROOT/runner.bin"
RUNNER_SHA=$(python3 -c 'import hashlib,sys;print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$TEST_ROOT/runner.bin")
tool import --repo ratahq --name actions-runner --version fixture --kind file \
    --source-path "$TEST_ROOT/runner.bin" --sha256 "$RUNNER_SHA" \
    --source https://example.invalid/runner.tar.gz --validate 'ls' \
    --producer-revision test >/dev/null
cat > "$TEST_ROOT/pins.json" <<JSON
{"schema": 1, "repository": "ratahq", "entries": [
 {"name": "actions-runner", "version": "fixture", "kind": "file", "sha256": "$RUNNER_SHA", "export_as": "RATAHQ_RUNNER_ARCHIVE_SOURCE"},
 {"name": "rustup-init", "version": "fixture", "kind": "file", "sha256": "$RUNNER_SHA", "export_as": "RATAHQ_RUSTUP_INIT_SOURCE"}
]}
JSON
if tool resolve --repo ratahq --pins "$TEST_ROOT/pins.json" --strict > "$TEST_ROOT/strict-miss.out" 2>&1; then exit 1; fi
grep -Fq 'TOOL_CACHE_REFUSED' "$TEST_ROOT/strict-miss.out"
printf 'rustup-payload' > "$TEST_ROOT/rustup.bin"
RUSTUP_SHA=$(python3 -c 'import hashlib,sys;print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$TEST_ROOT/rustup.bin")
tool import --repo ratahq --name rustup-init --version fixture --kind file \
    --source-path "$TEST_ROOT/rustup.bin" --sha256 "$RUSTUP_SHA" \
    --source https://example.invalid/rustup-init --validate 'ls' \
    --producer-revision test >/dev/null
python3 - "$TEST_ROOT/pins.json" "$RUSTUP_SHA" <<'PY'
import json, sys
pins = json.load(open(sys.argv[1], encoding="utf-8"))
pins["entries"][1]["sha256"] = sys.argv[2]
json.dump(pins, open(sys.argv[1], "w", encoding="utf-8"))
PY
tool resolve --repo ratahq --pins "$TEST_ROOT/pins.json" --strict > "$TEST_ROOT/strict-hit.out" 2>&1
grep -Fq 'TOOL_CACHE_HIT name=actions-runner' "$TEST_ROOT/strict-hit.out"
grep -Fq 'TOOL_CACHE_HIT name=rustup-init' "$TEST_ROOT/strict-hit.out"
echo RATAHQ_EPHEMERAL_STRICT_CACHE_OK

# 7. CI tooling is self-contained: nothing reaches into another repository's
# checkout or the retired shared tool cache program.
if grep -RnE '\.\./rakan|sabrang-ci-tool-cache' "$REPO/operations/ci" "$REPO/.github/workflows" \
    "$REPO/scripts/test_ci_hot_cache_contract.sh" "$REPO/scripts/test_ci_ephemeral_runner_contract.sh" \
    | grep -v 'scripts/test_ci_ephemeral_runner_contract.sh:.*grep -RnE' > "$TEST_ROOT/foreign.out"; then
    echo "CI tooling depends on another repository:" >&2
    cat "$TEST_ROOT/foreign.out" >&2
    exit 1
fi
# The registration token never appears in a command line.
if grep -nE 'RUNNER_TOKEN=\$|--token[ =]\$' "$REPO/operations/ci/pool.sh"; then exit 1; fi
echo RATAHQ_EPHEMERAL_SELF_CONTAINED_OK

# 8. The controller never puts the GitHub token on a command line: the only place it forms an
# Authorization header is the curl config written to stdin, and curl reads --config -.
CONTROLLER="$REPO/operations/ci/runner-controller.sh"
bash -n "$CONTROLLER"
[ "$(grep -c 'Authorization: Bearer' "$CONTROLLER")" = 1 ]
grep -Fq "printf 'header = \"Authorization: Bearer %s\"\\n' \"\$token\"" "$CONTROLLER"
grep -Fq 'curl --config -' "$CONTROLLER"
if grep -nE -- '-H[ =]?"?Authorization|--token[ =]|-u [^ ]*:' "$CONTROLLER"; then exit 1; fi
# It refuses a token file that is not root-owned 0600 and never boots past its bound.
grep -Fq "== 0:600 ]]" "$CONTROLLER"
grep -Fq 'MAX_RUNNERS - active' "$CONTROLLER"
# It sweeps only labelled gate leftovers, and only past a fixed age.
grep -Fq 'readonly STALE_GATE_SECONDS=7200' "$CONTROLLER"
grep -Fq 'docker ps -aq --filter "label=$label"' "$CONTROLLER"
echo RATAHQ_EPHEMERAL_CONTROLLER_OK

echo RATAHQ_EPHEMERAL_RUNNER_CONTRACT_OK
