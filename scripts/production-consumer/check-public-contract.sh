#!/usr/bin/env bash
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED
CONTRACT="$REPO_ROOT/api/production-consumer-v1"

python3 "$REPO_ROOT/scripts/check_public_contract.py" "$CONTRACT" || exit 1

(cd "$REPO_ROOT" && shasum -a 256 -c api/production-consumer-v1/SHA256SUMS >/dev/null) \
  || fail 'contract artifact checksum mismatch'

printf 'PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK\n'
