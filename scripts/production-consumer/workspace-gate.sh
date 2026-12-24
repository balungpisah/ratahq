#!/usr/bin/env bash
# Locked whole-workspace tests with every real-PostgreSQL path enabled. Formatting and clippy
# belong to scripts/verify.sh.
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
RATAHQ_PROCESS_GATE_MODE=workspace exec "$SCRIPT_DIR/process-journey.sh"
