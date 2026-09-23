#!/usr/bin/env bash
set -Eeuo pipefail

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
"$ROOT/scripts/production-admission/check-engineering.sh"
python3 "$ROOT/scripts/production-admission/check_documents.py" --operations
python3 "$ROOT/scripts/production-admission/check_documents.py" --governance
python3 "$ROOT/scripts/production-admission/check_evidence_packet.py" --self-test
python3 "$ROOT/scripts/production-admission/test_check_evidence_packet.py"
python3 "$ROOT/scripts/production-admission/test_ai_admission.py"
python3 "$ROOT/scripts/production-admission/check_evidence_packet.py" "$ROOT/operations/production-admission/evidence.json"
printf 'PRODUCTION_ADMISSION_PREPARATION_OK\n'
