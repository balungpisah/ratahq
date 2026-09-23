#!/usr/bin/env bash
# Compares a host's DEPLOYED-REVISION (from record-deployment.sh) with this repository: every
# recorded deployment file must be byte-identical to the file at the recorded commit.
#
# Usage, on a workstation with the repository:
#   ssh <host> cat /opt/sabrang/ratahq/DEPLOYED-REVISION > deployed-revision.txt
#   scripts/development/verify-deployment-record.sh deployed-revision.txt
# Markers: DEPLOYMENT_RECORD_MATCHES, DEPLOYMENT_RECORD_REFUSED.
set -Eeuo pipefail

record=${1:?usage: verify-deployment-record.sh DEPLOYED-REVISION}
repo=$(cd "$(dirname "$0")/../.." && pwd)
refuse() { printf 'DEPLOYMENT_RECORD_REFUSED: %s\n' "$*" >&2; exit 1; }
sha256() { if command -v sha256sum >/dev/null; then sha256sum | cut -d' ' -f1; else shasum -a 256 | cut -d' ' -f1; fi; }

revision=$(sed -n 's/^revision=//p' "$record")
[[ $revision =~ ^[0-9a-f]{40}$ ]] || refuse "record has no revision= line"
git -C "$repo" cat-file -e "$revision^{commit}" 2>/dev/null || refuse "commit $revision is not in this repository (fetch it)"

drift=0
while IFS='=' read -r key recorded; do
    path=${key#file.}
    path=${path%.sha256}
    if [[ $recorded == absent ]]; then
        if git -C "$repo" cat-file -e "$revision:$path" 2>/dev/null; then
            printf '  MISSING %s (present at %s, absent on the host)\n' "$path" "${revision:0:12}"
            drift=1
        fi
        continue
    fi
    if ! expected=$(git -C "$repo" show "$revision:$path" 2>/dev/null | sha256); then
        expected=absent
    fi
    if [[ $expected == "$recorded" ]]; then
        printf '  same    %s\n' "$path"
    else
        printf '  DRIFT   %s (host %s, commit %s)\n' "$path" "${recorded:0:12}" "${expected:0:12}"
        drift=1
    fi
done < <(grep '^file\..*\.sha256=' "$record")

grep -E '^container\..*\.(state|image_ref|image_id)=' "$record" | sed 's/^/  /'
[[ $drift == 0 ]] || refuse "the host's deployment files differ from $revision"
printf 'DEPLOYMENT_RECORD_MATCHES: %s\n' "$revision"
