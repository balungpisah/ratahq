#!/usr/bin/env bash
# Rehearses the paging route end to end on the development host.
#
# Validates the untracked Alertmanager configuration, proves the Telegram bot token and chat id are
# accepted by the Telegram API, injects one uniquely identified synthetic page through the real
# Alertmanager on the private network, waits for the group to flush, and inspects Alertmanager's
# log for notification failures. The synthetic alert resolves itself two minutes later so the
# resolved notification is exercised too. The receipt on the responder's phone is the evidence
# this script cannot collect; record the rehearsal id it prints next to that receipt.
#
# Usage (on the host): scripts/development/check-paging.sh [--compose-dir DIR]
set -Eeuo pipefail

# Defaults to the Compose directory of this script's checkout.
compose_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/deploy/development
while [[ $# -gt 0 ]]; do
    case $1 in
        --compose-dir) compose_dir=$2; shift 2 ;;
        *) printf 'PAGING_REHEARSAL_REFUSED: unknown argument %s\n' "$1" >&2; exit 2 ;;
    esac
done

refuse() {
    printf 'PAGING_REHEARSAL_REFUSED: %s\n' "$1" >&2
    exit 1
}
for tool in docker curl jq; do
    command -v "$tool" >/dev/null || refuse "missing tool: $tool"
done
[[ -f $compose_dir/.env ]] || refuse "no .env in $compose_dir"
config_rel=$(sed -n 's/^ALERTMANAGER_CONFIG=//p' "$compose_dir/.env" | tail -1)
[[ -n $config_rel ]] || refuse "ALERTMANAGER_CONFIG is not set in .env; the repository receiver pages nobody"
config=$compose_dir/$config_rel
[[ -s $config ]] || refuse "configured receiver file $config_rel is missing"
[[ $(stat -c %a "$config") == 600 ]] || refuse "$config_rel must be mode 0600"
grep -Fq '<BOT_TOKEN>' "$config" && refuse "$config_rel still holds the placeholder bot token"
grep -Fq '<CHAT_ID>' "$config" && refuse "$config_rel still holds the placeholder chat id"

docker run --rm -v "$config:/etc/alertmanager/alertmanager.yaml:ro" --entrypoint amtool \
    prom/alertmanager:v0.28.1@sha256:27c475db5fb156cab31d5c18a4251ac7ed567746a2483ff264516437a39b15ba check-config /etc/alertmanager/alertmanager.yaml >/dev/null \
    || refuse "amtool rejected the receiver configuration"

token=$(sed -n "s/^[[:space:]-]*bot_token:[[:space:]]*'\{0,1\}\([^']*\)'\{0,1\}[[:space:]]*$/\1/p" "$config" | head -1)
chat_id=$(sed -n 's/^[[:space:]-]*chat_id:[[:space:]]*\(-\{0,1\}[0-9]\{1,\}\)[[:space:]]*$/\1/p' "$config" | head -1)
[[ -n $token && -n $chat_id ]] || refuse "could not read bot_token and chat_id from $config_rel"
me=$(curl --silent --show-error --max-time 10 "https://api.telegram.org/bot$token/getMe")
jq -e '.ok == true' <<<"$me" >/dev/null || refuse "Telegram rejected the bot token"
chat=$(curl --silent --show-error --max-time 10 "https://api.telegram.org/bot$token/getChat?chat_id=$chat_id")
jq -e '.ok == true' <<<"$chat" >/dev/null || refuse "Telegram rejected chat id $chat_id for bot @$(jq -r .result.username <<<"$me")"

compose() { docker compose --project-directory "$compose_dir" "$@"; }
compose ps --status running --format '{{.Service}}' | grep -qx alertmanager || refuse "alertmanager service is not running"
# Alertmanager is reachable only on the internal observability network (with Prometheus).
network=$(compose config --format json | jq -r .name)_observability
docker network inspect "$network" >/dev/null 2>&1 || refuse "observability network $network does not exist"

rehearsal_id=$(od -An -N6 -tx1 /dev/urandom | tr -d ' \n')
starts_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)
ends_at=$(date -u -d '+2 minutes' +%Y-%m-%dT%H:%M:%SZ)
payload=$(jq -n --arg id "$rehearsal_id" --arg s "$starts_at" --arg e "$ends_at" '[{
    labels: {alertname: "RataHQPagingRehearsal", severity: "page", instance: "rehearsal", rehearsal_id: $id},
    annotations: {summary: ("Paging rehearsal " + $id + ": confirm receipt, no action required; resolves itself in two minutes")},
    startsAt: $s, endsAt: $e
}]')
docker run --rm --network "$network" curlimages/curl:8.14.1 --silent --show-error --fail \
    --request POST --header 'Content-Type: application/json' --data "$payload" \
    http://alertmanager:9093/api/v2/alerts >/dev/null || refuse "Alertmanager refused the synthetic alert"

sleep 45
active=$(docker run --rm --network "$network" curlimages/curl:8.14.1 --silent --show-error \
    "http://alertmanager:9093/api/v2/alerts?filter=rehearsal_id%3D%22$rehearsal_id%22")
jq -e 'length == 1 and .[0].status.state == "active"' <<<"$active" >/dev/null || refuse "synthetic alert is not active in Alertmanager"
failures=$(compose logs --no-log-prefix --since 2m alertmanager 2>&1 | grep -Ei 'notify.*(fail|error)|level=error' || true)
if [[ -n $failures ]]; then
    printf '%s\n' "$failures" >&2
    refuse "Alertmanager logged notification failures after the synthetic page"
fi

printf 'PAGING_REHEARSAL_SENT rehearsal_id=%s bot=@%s chat=%s at=%s\n' \
    "$rehearsal_id" "$(jq -r .result.username <<<"$me")" "$chat_id" "$starts_at"
printf 'Confirm the page arrived on the responder device and record the rehearsal id with that receipt.\n'
