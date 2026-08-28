#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
gate_check="/Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs"
crate_manifest="$repo_dir/experiments/standing-propagation-oracle/Cargo.toml"
fixture="experiments/standing-propagation-oracle/fixtures/falsification-pilot-v2.preregistration.json"
freeze_commit="89658b3797c4587da0fc0e6294c0e92ecfff7ab2"
canonical_sha="ae55ae1c60dc3be65a42bc57e65fec80bf3cb95115d88135eb3c9a9decb691ff"
raw_sha="c17fb8b096b85900123d710525da441b8ab359bfb6188bc3d441e2650f8c9f67"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-comparator-readiness.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cd "$repo_dir"

node "$gate_check" --status \
  gates/standing-comparator-readiness/leaf-research-contract.md \
  gates/standing-comparator-readiness/leaf-comparators.md \
  gates/standing-comparator-readiness/leaf-worlds-outcomes.md \
  gates/standing-comparator-readiness/leaf-candidate-adapter.md \
  gates/standing-comparator-readiness/leaf-successor-preregistration.md >"$test_root/leaves.out"
grep -Fq 'ALL MET (29 met)' "$test_root/leaves.out"

cargo fmt --check --manifest-path "$crate_manifest"
cargo clippy --manifest-path "$crate_manifest" --all-targets -- -D warnings
cargo test --locked --manifest-path "$crate_manifest" --quiet

test "$(cargo run --quiet --locked --manifest-path "$crate_manifest" --bin standing-successor-preregister)" = "$canonical_sha"
test "$(cargo run --quiet --locked --manifest-path "$crate_manifest" --bin standing-successor-preregister -- "$fixture")" = "$canonical_sha"
test "$(shasum -a 256 "$fixture" | awk '{print $1}')" = "$raw_sha"
git show "$freeze_commit:$fixture" >"$test_root/frozen.json"
cmp -s "$fixture" "$test_root/frozen.json"

test "$(rg -l 'ratahq\.standing-falsification-pilot-v2\.report|falsification-pilot-v2\.report' experiments knowledge gates || true)" = ""
test "$(rg -n 'production_authorized[^\n]*true' experiments/standing-propagation-oracle/src experiments/standing-propagation-oracle/fixtures || true)" = ""

python3 scripts/okf_lint.py knowledge --check-index-coverage >"$test_root/okf.out"
grep -Fq 'OKF 0.2 VALID' "$test_root/okf.out"
grep -Fq 'INDEX COVERAGE: complete' "$test_root/okf.out"
git diff --check

echo ALL_STANDING_COMPARATOR_READINESS_GATES_OK
