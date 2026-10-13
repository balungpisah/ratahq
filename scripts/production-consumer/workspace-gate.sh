#!/usr/bin/env bash
# Locked whole-workspace verification with every real-PostgreSQL path enabled.
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
RATAHQ_PROCESS_GATE_MODE=workspace exec "$SCRIPT_DIR/process-journey.sh"
