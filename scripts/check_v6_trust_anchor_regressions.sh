#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
manifest="$repository_root/experiments/standing-propagation-oracle/Cargo.toml"

cd "$repository_root"

python3 scripts/check_v6_trust_anchor_boundary.py
python3 scripts/check_v6_execution_boundary.py
python3 scripts/check_v6_capability_containment.py
cargo fmt --manifest-path "$manifest" --all -- --check
cargo clippy --locked --manifest-path "$manifest" --all-targets --all-features -- -D warnings
cargo test --locked --manifest-path "$manifest" \
  --test successor_v6_custody_contract \
  --test successor_v6_execution_contract \
  --test successor_v6_trust_anchor_contract
git diff --check

echo V6_TRUST_ANCHOR_REGRESSIONS_OK
