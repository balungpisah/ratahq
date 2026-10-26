#!/bin/sh
# Single local entrypoint mirroring the CI `static-and-documentation` job
# (.github/workflows/verification.yml): Rust fmt/clippy/check plus the
# knowledge and production documentation gates. Run from anywhere:
#   bash scripts/verify.sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)

cd "$REPO"

python3 scripts/security/check_crypto_bigint_exposure.py
python3 scripts/security/check_release_features.py
python3 -m unittest discover -s scripts/security -p 'test_*.py'

cargo fmt --manifest-path engine/Cargo.toml --all -- --check
cargo clippy --manifest-path engine/Cargo.toml --workspace --all-targets --all-features -- -D warnings
cargo check --manifest-path engine/Cargo.toml --workspace --all-targets
env -u CARGO_ENCODED_RUSTFLAGS RUSTFLAGS="${RUSTFLAGS:-} --cfg ratahq_write_path_profile" \
  cargo test --manifest-path engine/Cargo.toml --release --locked -p ratahq-service --lib --no-run
env -u CARGO_ENCODED_RUSTFLAGS RUSTFLAGS="${RUSTFLAGS:-} --cfg ratahq_write_path_profile" \
  cargo test --manifest-path engine/Cargo.toml --release --locked -p ratahq-telemetry --lib

cargo fmt --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all -- --check
cargo clippy --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all-targets -- -D warnings
cargo check --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all-targets

RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path engine/Cargo.toml --no-deps --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --manifest-path experiments/standing-propagation-oracle/Cargo.toml

# test_production_docs.sh runs test_all_gates.sh and requires ALL_CURRENT_GATES_OK.
bash scripts/test_production_docs.sh

echo 'VERIFY_OK: static checks and documentation gates passed'
