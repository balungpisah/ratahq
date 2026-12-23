#!/bin/sh
set -eu

# Line-coverage gate for the engine workspace (lib targets).
#
# Integration targets that need a live database or a bound socket are covered by
# their own gates (the production-consumer scoped gates and the verification jobs
# that provision them); this gate owns the lib line-coverage number so an untested
# module fails loudly instead of sitting quietly uncovered.
#
# Threshold via COVERAGE_MIN_LINES (default 80): raise it when the measured number
# climbs, never lower it to make red green. Calibrate from the job output after any
# change that moves many lines (new crate, generated code, DB-gated lib code).

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repository_root/engine"

min_lines="${COVERAGE_MIN_LINES:-80}"

if ! cargo llvm-cov --version >/dev/null 2>&1; then
  cargo install --locked --version 0.9.4 cargo-llvm-cov
fi
rustup component add llvm-tools-preview

rm -f coverage.lcov
cargo llvm-cov --locked --workspace --lib \
  --lcov --output-path coverage.lcov \
  --fail-under-lines "$min_lines"

echo COVERAGE_OK
