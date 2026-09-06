#!/usr/bin/env bash
# Authenticated local probe for contextual-orientation abstention.
#
# Exports Prometheus textfile samples:
#   ratahq_contextual_probe_abstained{instance="..."} 1|0
#   ratahq_contextual_probe_last_run_unix_seconds{instance="..."} <unix time of the last decision>
# Labels never include credentials, subjects, tokens, or URLs.
#
# Usage:
#   contextual-abstention-probe.sh --fixture FILE [--textfile PATH]
#   contextual-abstention-probe.sh --url URL --token-file PATH [--textfile PATH]
set -Eeuo pipefail

fixture=
url=
token_file=
textfile=
instance=local
while [[ $# -gt 0 ]]; do
    case $1 in
        --fixture) fixture=$2; shift 2 ;;
        --url) url=$2; shift 2 ;;
        --token-file) token_file=$2; shift 2 ;;
        --textfile) textfile=$2; shift 2 ;;
        --instance) instance=$2; shift 2 ;;
        *) printf 'CONTEXTUAL_PROBE_REFUSED: unknown argument %s\n' "$1" >&2; exit 2 ;;
    esac
done

refuse() { printf 'CONTEXTUAL_PROBE_REFUSED: %s\n' "$1" >&2; exit 1; }

[[ $instance =~ ^[a-zA-Z0-9._-]+$ ]] || refuse "instance label must be a safe metric identifier"

body=
if [[ -n $fixture ]]; then
    [[ -s $fixture ]] || refuse "fixture missing"
    body=$(cat "$fixture")
elif [[ -n $url ]]; then
    [[ -s ${token_file:-} ]] || refuse "--url requires --token-file"
    token=$(tr -d '[:space:]' <"$token_file")
    [[ -n $token ]] || refuse "empty token"
    body=$(curl --silent --show-error --fail --max-time 10 \
        --header "Authorization: Bearer ${token}" \
        --header "Accept: application/json" \
        "$url") || refuse "probe request failed"
else
    refuse "need --fixture or --url"
fi

tmp=$(mktemp)
trap 'rm -f -- "$tmp"' EXIT
printf '%s' "$body" >"$tmp"
python3 - "$tmp" "$instance" "${textfile:-}" <<'PY'
import json, sys, time
raw_path, instance, textfile = sys.argv[1], sys.argv[2], sys.argv[3]
raw = open(raw_path, encoding="utf-8").read()
try:
    payload = json.loads(raw)
except json.JSONDecodeError as error:
    raise SystemExit(f"CONTEXTUAL_PROBE_REFUSED: body is not JSON: {error}") from error

# Exact contract path, not a substring search: the trust result's contextual-orientation
# channel must carry an `abstained` outcome whose reason is the current public contract.
# Any other shape (missing channel, available outcome, another reason, an unrelated nested
# object that merely mentions the reason string) is a violation, so the metric is 0.
result = payload.get("result") if isinstance(payload, dict) else None
if not isinstance(result, dict):
    result = payload if isinstance(payload, dict) else {}
channel = result.get("contextual_orientation")
outcome = channel.get("outcome") if isinstance(channel, dict) else None
abstained = int(
    isinstance(outcome, dict)
    and outcome.get("status") == "abstained"
    and outcome.get("reason") == "propagation-not-authorized"
)
now = int(time.time())
sample = (
    "# HELP ratahq_contextual_probe_abstained 1 if the current contract abstains, 0 on violation\n"
    "# TYPE ratahq_contextual_probe_abstained gauge\n"
    f'ratahq_contextual_probe_abstained{{instance="{instance}"}} {abstained}\n'
    "# HELP ratahq_contextual_probe_last_run_unix_seconds when this probe last completed a decision\n"
    "# TYPE ratahq_contextual_probe_last_run_unix_seconds gauge\n"
    f'ratahq_contextual_probe_last_run_unix_seconds{{instance="{instance}"}} {now}\n'
)
if textfile:
    open(textfile, "w", encoding="utf-8").write(sample)
else:
    sys.stdout.write(sample)
sys.exit(0 if abstained == 1 else 1)
PY
