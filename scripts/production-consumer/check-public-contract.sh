#!/usr/bin/env bash
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
CONTRACT="$REPO_ROOT/api/production-consumer-v1"

fail() { printf 'PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: %s\n' "$*" >&2; exit 1; }

python3 "$REPO_ROOT/scripts/check_public_contract.py" "$CONTRACT" || exit 1

(cd "$REPO_ROOT" && shasum -a 256 -c api/production-consumer-v1/SHA256SUMS >/dev/null) \
  || fail 'contract artifact checksum mismatch'

printf 'PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK\n'
