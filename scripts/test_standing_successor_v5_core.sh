#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
crate_manifest="$repo_dir/experiments/standing-propagation-oracle/Cargo.toml"
fixture="$repo_dir/experiments/standing-propagation-oracle/fixtures/falsification-pilot-v5.preregistration.json"
gate_check="$repo_dir/scripts/check_gate_status.py"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-successor-v5-core.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cd "$repo_dir"
python3 "$gate_check" --status \
  gates/standing-successor-v5/leaf-sealed-authority.md \
  gates/standing-successor-v5/leaf-seed-computation.md \
  gates/standing-successor-v5/leaf-report-control.md >"$test_root/leaves.out"
grep -Fq 'ALL MET (12 met)' "$test_root/leaves.out"

cargo fmt --check --manifest-path "$crate_manifest"
cargo clippy --locked --manifest-path "$crate_manifest" --all-targets -- -D warnings
cargo test --release --locked --manifest-path "$crate_manifest" \
  --test successor_authority_contract \
  --test bounded_artifact_contract \
  --test successor_world_contract \
  --test candidate_world_adapter_contract \
  --test successor_runner_contract \
  --test successor_v4_preregistration_contract \
  --test successor_v5_preregistration_contract

digests="$(cargo run --quiet --locked --manifest-path "$crate_manifest" --bin standing-successor-v5-preregister)"
grep -Fq 'e04a58b8a471f589bf7e1a7892aa0a85770c96831fc1385de875d2d74508fb5e' <<<"$digests"
grep -Fq '13fb5c9b48b955334c57e115ce56d3a841ffe10fda7f0378a88069132b044b68' <<<"$digests"
test "$(shasum -a 256 "$fixture" | awk '{print $1}')" = \
  'e04a58b8a471f589bf7e1a7892aa0a85770c96831fc1385de875d2d74508fb5e'

# The preregistration run must not write outside the repository. Resolve the data directory
# the way the tool would, so this assertion means something on a machine that is not the one
# it was written on: a hardcoded home path is simply absent elsewhere and passes vacuously.
ratahq_data_dir="${XDG_DATA_HOME:-$HOME/.local/share}/ratahq"
test ! -e "$ratahq_data_dir/standing-successor-v5-ledger"
test "$(find "$ratahq_data_dir" -maxdepth 1 -type f -name 'standing-successor-v5-*' -print 2>/dev/null || true)" = ""
git diff --check

echo ALL_STANDING_SUCCESSOR_V5_CORE_GATES_OK
