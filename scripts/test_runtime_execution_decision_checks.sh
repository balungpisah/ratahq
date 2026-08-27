#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checker="$repo_dir/scripts/check_runtime_execution_decision.py"
source_bundle="$repo_dir/knowledge"

expect_failure() {
  local label="$1"
  local pattern="$2"
  local replacement="$3"
  local relative="$4"
  local fixture
  fixture="$(mktemp -d)"
  cp -R "$source_bundle" "$fixture/knowledge"
  perl -0pi -e "s/\Q$pattern\E/$replacement/g" "$fixture/knowledge/$relative"
  if python3 "$checker" "$fixture/knowledge" --check all >/dev/null 2>&1; then
    echo "mutation unexpectedly passed: $label" >&2
    rm -rf "$fixture"
    exit 1
  fi
  rm -rf "$fixture"
}

python3 "$checker" "$source_bundle" --check all >/dev/null

expect_failure "runtime swap" \
  "Tokio 1.x as the one asynchronous runtime" \
  "Smol as the one asynchronous runtime" \
  "architecture/runtime-http-and-worker-execution-decision.md"
expect_failure "HTTP framework swap" \
  "Axum over Tower as the initial HTTP adapter" \
  "Actix Web as the initial HTTP adapter" \
  "architecture/runtime-http-and-worker-execution-decision.md"
expect_failure "detached tasks allowed" \
  'A dropped `JoinHandle`' \
  'A dropped task handle' \
  "architecture/runtime-http-and-worker-execution-decision.md"
expect_failure "authoritative timeout allowed" \
  "Generic Tower timeout or retry middleware is prohibited around authoritative mutations" \
  "Generic Tower timeout and retry middleware is recommended around authoritative mutations" \
  "architecture/runtime-http-and-worker-execution-decision.md"
expect_failure "disconnect becomes rollback" \
  "No client disconnect treated as cancellation, rejection, rollback" \
  "Client disconnect is treated as cancellation and rollback" \
  "architecture/runtime-http-and-worker-execution-decision.md"
expect_failure "unbounded queues allowed" \
  "No unbounded MPSC channel" \
  "Unbounded MPSC channels are permitted" \
  "architecture/runtime-http-and-worker-execution-decision.md"
expect_failure "blocking caveat removed" \
  'started `spawn_blocking` job cannot be aborted' \
  '`spawn_blocking` work is always abortable' \
  "architecture/runtime-http-and-worker-execution-decision.md"
expect_failure "research total changed" \
  "39 unique verified arXiv records" \
  "many verified arXiv records" \
  "prior-art/runtime-and-service-execution-research.md"
expect_failure "ledger truncated" \
  '`1510.05218`' \
  '`missing-final-candidate`' \
  "references/runtime-arxiv-search-ledger-2026-08-28.md"
expect_failure "deprecated runtime restored" \
  "discontinued in favor of Smol" \
  "preferred over Smol" \
  "architecture/runtime-http-and-worker-execution-decision.md"
expect_failure "policy integration removed" \
  "selects Tokio 1.x as the one async runtime" \
  "mentions Tokio as a possible runtime" \
  "architecture/technology-selection-and-polyglot-policy.md"

echo RUNTIME_EXECUTION_CHECK_TESTS_OK
