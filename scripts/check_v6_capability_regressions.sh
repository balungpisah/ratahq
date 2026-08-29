#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
manifest="$repository_root/experiments/standing-propagation-oracle/Cargo.toml"

cd "$repository_root"

python3 scripts/check_v6_capability_containment.py
cargo fmt --manifest-path "$manifest" --all -- --check
cargo clippy --locked --manifest-path "$manifest" --all-targets --all-features -- -D warnings
cargo doc --locked --manifest-path "$manifest" --no-deps

doc_root="$repository_root/experiments/standing-propagation-oracle/target/doc/ratahq_standing_propagation_oracle"
for forbidden_page in \
  "$doc_root/successor_v6_custody/fn.verify_claim.html" \
  "$doc_root/successor_authority/fn.verify_and_consume.html" \
  "$doc_root/successor_world/fn.generate_authorized_heldout_world.html"
do
  if [ -e "$forbidden_page" ]; then
    echo "V6_CAPABILITY_CONTAINMENT_REFUSED: private capability appears in public Rustdoc" >&2
    exit 1
  fi
done
for method_page in \
  "$doc_root/successor_v6_custody/struct.CampaignLineage.html:method.new" \
  "$doc_root/successor_v6_custody/struct.TrustedCustodyPolicy.html:method.new" \
  "$doc_root/successor_v6_custody/struct.CheckpointTracker.html:method.bootstrap" \
  "$doc_root/successor_world/struct.TrackedSeedPlan.html:method.verify_runtime_secret"
do
  page=${method_page%%:*}
  method=${method_page#*:}
  if grep -Fq "id=\"$method\"" "$page"; then
    echo "V6_CAPABILITY_CONTAINMENT_REFUSED: private method appears in public Rustdoc" >&2
    exit 1
  fi
done
cargo test --locked --manifest-path "$manifest" \
  --test successor_world_contract \
  --test successor_v5_preregistration_contract \
  --test successor_v6_custody_contract
cargo test --locked --manifest-path "$manifest" \
  --test successor_runner_contract \
  authorized_heldout_path_is_capability_typed_without_executing_a_coordinate
cargo test --locked --manifest-path "$manifest" --lib successor_v6_audit
cargo test --locked --manifest-path "$manifest" --lib successor_v6_publication
git diff --check

echo V6_CAPABILITY_REGRESSIONS_OK
