#!/usr/bin/env bash
# Locked whole-workspace verification with every real-PostgreSQL path enabled.
set -Eeuo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RATAHQ_PROCESS_GATE_MODE=workspace exec "$SCRIPT_DIR/process-journey.sh"
