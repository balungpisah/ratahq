#!/usr/bin/env bash
set -euo pipefail

python3 scripts/check_standing_successor_v3_review.py
python3 scripts/test_standing_successor_v3_review_checks.py
