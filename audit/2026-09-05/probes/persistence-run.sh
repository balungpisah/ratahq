#!/usr/bin/env bash
set -euo pipefail
# Runs defect witnesses against an isolated copy; no application source is changed.
audit_dir="$(cd "$(dirname "$0")" && pwd)"
repository="$(cd "$audit_dir/../../.." && pwd)"
probe_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-persistence-audit.XXXXXX")"
printf 'Isolated audit workspace: %s\n' "$probe_root"
rsync -a --exclude target "$repository/engine/" "$probe_root/engine/"
git -C "$probe_root/engine" apply "$audit_dir/persistence-witnesses.patch"
cd "$probe_root/engine"
cargo test -p ratahq-service audit_ -- --nocapture
