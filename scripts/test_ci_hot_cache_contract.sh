#!/bin/sh
# Contract test for RataHQ's use of the shared-host hot immutable tool cache.
# Runs unprivileged against a private temporary cache root.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
PINS="$REPO/operations/ci/hot-cache-pins.json"
SEED="$REPO/operations/ci/seed-runner-hot-cache.sh"
WORKFLOW="$REPO/.github/workflows/verification.yml"

# The tool cache program is owned by sabrang-mdp/rakan (ops/ci/tool_cache.py)
# and installed on the shared host as /usr/local/sbin/sabrang-ci-tool-cache.
TOOL=${SABRANG_CI_TOOL_CACHE:-}
if [ -z "$TOOL" ]; then
    for candidate in /usr/local/sbin/sabrang-ci-tool-cache "$REPO/../rakan/ops/ci/tool_cache.py"; do
        if [ -f "$candidate" ]; then TOOL=$candidate; break; fi
    done
fi
[ -n "$TOOL" ] || { echo "RATAHQ_HOT_CACHE_CONTRACT_REFUSED: set SABRANG_CI_TOOL_CACHE to the tool cache program" >&2; exit 1; }

TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-hot-cache.XXXXXX")
TEST_ROOT=$(CDPATH= cd -- "$TEST_ROOT" && pwd -P)
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM
UID_NOW=$(id -u)
USER_NOW=$(id -un)
CACHE="$TEST_ROOT/cache"
tool() { python3 "$TOOL" --root "$CACHE" --expect-uid "$UID_NOW" "$@"; }

# 1. Repository pins agree with the verification workflow.
python3 - "$PINS" "$WORKFLOW" <<'PY'
import json, re, sys
pins = json.load(open(sys.argv[1], encoding="utf-8"))
workflow = open(sys.argv[2], encoding="utf-8").read()
assert pins["schema"] == 1 and pins["repository"] == "ratahq"
by_name = {e["name"]: e for e in pins["entries"]}
rust = by_name["rust-toolchain-downloads"]
assert f"toolchain: {rust['version']}" in workflow, "workflow toolchain differs from pinned Rust version"
assert rust["kind"] == "tree" and len(rust["expected_files"]) == 5
assert set(rust["components"].values()) == set(rust["expected_files"])
assert all(re.fullmatch(r"[0-9a-f]{64}", d) for d in rust["expected_files"])
assert pins["rust_channel_manifest"]["url"].endswith(f"channel-rust-{rust['version']}.toml")
runner = by_name["actions-runner"]
assert runner["kind"] == "file" and re.fullmatch(r"[0-9a-f]{64}", runner["sha256"])
for e in pins["entries"]:
    assert re.fullmatch(r"RATAHQ_[A-Z0-9_]+", e["export_as"]), e
print("RATAHQ_HOT_CACHE_PINS_OK")
PY

# 2. Build a private cache with fixtures shaped like the real entries.
tool init --repo ratahq >/dev/null
mkdir -p "$TEST_ROOT/fixture/runner/bin"
printf '#!/bin/sh\necho Runner.Listener fixture\n' > "$TEST_ROOT/fixture/runner/bin/Runner.Listener"
chmod 0755 "$TEST_ROOT/fixture/runner/bin/Runner.Listener"
( cd "$TEST_ROOT/fixture/runner" && tar -czf "$TEST_ROOT/fixture/actions-runner-linux-x64-fixture.tar.gz" . )
RUNNER_SHA=$(python3 -c 'import hashlib,sys;print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$TEST_ROOT/fixture/actions-runner-linux-x64-fixture.tar.gz")
tool import --repo ratahq --name actions-runner --version fixture --kind file \
    --source-path "$TEST_ROOT/fixture/actions-runner-linux-x64-fixture.tar.gz" --sha256 "$RUNNER_SHA" \
    --source https://example.invalid/runner.tar.gz --validate 'tar -tzf actions-runner-linux-x64-fixture.tar.gz' \
    --producer-revision test >/dev/null
mkdir -p "$TEST_ROOT/fixture/rust"
for payload in rustc-fixture cargo-fixture; do
    digest=$(printf '%s' "$payload" | python3 -c 'import hashlib,sys;print(hashlib.sha256(sys.stdin.buffer.read()).hexdigest())')
    printf '%s' "$payload" > "$TEST_ROOT/fixture/rust/$digest"
done
tool import --repo ratahq --name rust-toolchain-downloads --version fixture --kind tree \
    --source-path "$TEST_ROOT/fixture/rust" --source https://example.invalid/dist/ \
    --validate 'ls' --producer-revision test >/dev/null
cat > "$TEST_ROOT/pins.json" <<JSON
{"schema": 1, "repository": "ratahq", "entries": [
 {"name": "actions-runner", "version": "fixture", "kind": "file", "sha256": "$RUNNER_SHA", "export_as": "RATAHQ_RUNNER_ARCHIVE_SOURCE"},
 {"name": "rust-toolchain-downloads", "version": "fixture", "kind": "tree", "export_as": "RATAHQ_RUST_TOOLCHAIN_CACHE_SOURCE"}
]}
JSON

seed() {
    SABRANG_CI_CACHE_ROOT="$CACHE" SABRANG_CI_TOOL_CACHE="$TOOL" SABRANG_CI_HOT_CACHE_PINS="$TEST_ROOT/pins.json" \
    TMPDIR="$TEST_ROOT" bash "$SEED" --expect-uid "$UID_NOW" --owner "$USER_NOW" "$@"
}

# 3. Dry run verifies and seeds only a private scratch directory.
seed --runner-dir "$TEST_ROOT/out/runner" --rustup-home "$TEST_ROOT/out/rustup" --strict --dry-run > "$TEST_ROOT/dry.out"
grep -Fq 'RATAHQ_HOT_CACHE_SEED_OK targets=2 dry_run=1' "$TEST_ROOT/dry.out"
grep -Fq 'TOOL_CACHE_HIT name=actions-runner' "$TEST_ROOT/dry.out"
[ ! -e "$TEST_ROOT/out" ]

# 4. Real seed produces private runner-owned copies from the cache.
seed --runner-dir "$TEST_ROOT/out/runner" --rustup-home "$TEST_ROOT/out/rustup" --strict > "$TEST_ROOT/seed.out"
grep -Fq 'RATAHQ_HOT_CACHE_RUNNER_SEEDED' "$TEST_ROOT/seed.out"
grep -Fq 'RATAHQ_HOT_CACHE_RUST_SEEDED' "$TEST_ROOT/seed.out"
grep -Fq 'components=2' "$TEST_ROOT/seed.out"
[ -x "$TEST_ROOT/out/runner/bin/Runner.Listener" ]
[ "$(ls "$TEST_ROOT/out/rustup/downloads" | wc -l | tr -d ' ')" = 2 ]

# 5. Seeding over an existing runner is refused.
if seed --runner-dir "$TEST_ROOT/out/runner" > "$TEST_ROOT/dup.out" 2>&1; then exit 1; fi
grep -Fq 'already carries a runner' "$TEST_ROOT/dup.out"

# 6. Protected co-tenant and cache paths are refused.
if seed --runner-dir /opt/actions-runner-rakan > "$TEST_ROOT/prot.out" 2>&1; then exit 1; fi
grep -Fq 'protected path' "$TEST_ROOT/prot.out"
if seed --rustup-home "$CACHE/ratahq/x" > "$TEST_ROOT/prot2.out" 2>&1; then exit 1; fi
grep -Fq 'protected path' "$TEST_ROOT/prot2.out"

# 7. A tampered snapshot fails closed before anything is seeded.
chmod 0644 "$CACHE/ratahq/entries/actions-runner/fixture/payload/actions-runner-linux-x64-fixture.tar.gz"
printf 'x' >> "$CACHE/ratahq/entries/actions-runner/fixture/payload/actions-runner-linux-x64-fixture.tar.gz"
if seed --runner-dir "$TEST_ROOT/out2/runner" --dry-run > "$TEST_ROOT/tamper.out" 2>&1; then exit 1; fi
grep -Fq 'TOOL_CACHE_REFUSED' "$TEST_ROOT/tamper.out"
grep -Fq 'digest mismatch' "$TEST_ROOT/tamper.out"
[ ! -e "$TEST_ROOT/out2" ]

# 8. A wrong owner fails closed.
if SABRANG_CI_CACHE_ROOT="$CACHE" SABRANG_CI_TOOL_CACHE="$TOOL" SABRANG_CI_HOT_CACHE_PINS="$TEST_ROOT/pins.json" \
    bash "$SEED" --expect-uid 0 --owner "$USER_NOW" --rustup-home "$TEST_ROOT/out3" --dry-run > "$TEST_ROOT/owner.out" 2>&1; then exit 1; fi
grep -Fq 'wrong owner uid' "$TEST_ROOT/owner.out"

echo RATAHQ_HOT_CACHE_CONTRACT_OK
