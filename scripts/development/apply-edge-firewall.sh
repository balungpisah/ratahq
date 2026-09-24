#!/usr/bin/env bash
# Host-side edge policy for the development edge (tcp/80, tcp/443, udp/443).
#
# Policy: RATAHQ_EDGE_POLICY=open|allowlist, from `--policy`, else the environment, else the last
# `RATAHQ_EDGE_POLICY=` line of /etc/ratahq/edge-firewall.env (the unit's EnvironmentFile), else
# allowlist (an empty value counts as unset). Any other value is refused before a rule changes
# (exit 2).
#   allowlist  install the RATAHQ-EDGE chain described below (the behaviour before 2026-09-24).
#   open       the owner decision of 2026-09-24: the edge answers the internet and authentication
#              is the boundary. Delete the RATAHQ-EDGE jumps and chains in both families if
#              present (exactly what --remove deletes), change nothing else, print
#              EDGE_FIREWALL_OPEN_OK. The allowlist file is not read and need not exist, so the
#              unit, which always passes --allowlist, runs unchanged. Idempotent.
#
# compose.yaml publishes Caddy on 0.0.0.0:80/443 and [::]:80/443. On the Contabo host ufw is
# inactive and INPUT accepts everything, so without this script only the provider's cloud firewall
# keeps the edge off the internet. This script makes the host enforce the same boundary itself.
#
# It owns one chain per family, RATAHQ-EDGE, and hooks it first in:
#   - DOCKER-USER (FORWARD): IPv4 edge traffic is DNATed to the Caddy container and never reaches
#     INPUT; DOCKER-USER is the chain Docker reserves for exactly this filtering.
#   - INPUT: IPv6 edge traffic is answered by docker-proxy on the host ([::]:80/443), not DNATed.
# Rules match only packets arriving on the public interface, in the ORIGINAL conntrack direction,
# whose original destination port is 80/443. Replies to the host's or containers' own outbound
# HTTPS (Alertmanager to Telegram, image pulls) are REPLY direction and are never touched, and
# container-to-container traffic on the Docker bridges never matches the interface.
#
# Allowlist: one IPv4/IPv6 address or CIDR per line, `#` comments allowed. Default path
# /etc/ratahq/edge-allowlist (root-owned, not group/world-writable). Wildcards (0.0.0.0/0, ::/0)
# are refused, and so is any prefix wider than /8 for IPv4 or /32 for IPv6 (0.0.0.0/1 plus
# 128.0.0.0/1 is the whole internet), and loopback, link-local and multicast networks. Fail
# closed: if the file is missing or invalid the script still installs the chain with no allowed
# source (the edge is closed to the public interface) and exits 1.
#
# The interface must exist (`ip link show dev IFACE`); otherwise the script refuses before
# changing any rule, since a typo would exempt every real packet and leave the edge open.
#
# Rollback: `systemctl disable --now ratahq-edge-firewall.service` FIRST, then `--remove`. The unit
# is enabled and WantedBy docker.service, so `--remove` alone is undone at the next Docker restart
# or reboot.
#
# Idempotent: the chain is rebuilt atomically with iptables-restore --noflush on every run and the
# jumps are inserted only when absent. Safe to run twice.
#
# Usage (root):
#   apply-edge-firewall.sh [--policy open|allowlist] [--allowlist FILE] [--interface IFACE] [--dry-run]
#   apply-edge-firewall.sh --remove        # rollback: delete the jumps and the chains
# --dry-run prints the exact rules and jumps (allowlist) or what would be deleted (open) without
# touching the kernel (no root needed).
# The interface defaults to $RATAHQ_EDGE_INTERFACE, then the IPv4 default-route interface.
#
# Markers: EDGE_FIREWALL_OK, EDGE_FIREWALL_OPEN_OK, EDGE_FIREWALL_DRY_RUN, EDGE_FIREWALL_REMOVED,
# EDGE_FIREWALL_REFUSED.
# Verify with: scripts/development/check-firewall-posture.py --host [--allowlist FILE]
set -Eeuo pipefail
umask 077

CHAIN=RATAHQ-EDGE
ENV_FILE=/etc/ratahq/edge-firewall.env
allowlist=/etc/ratahq/edge-allowlist
interface=${RATAHQ_EDGE_INTERFACE:-}
# An empty value counts as unset, in the environment and in the env file alike.
policy=${RATAHQ_EDGE_POLICY:-}
policy_from=
[[ -z $policy ]] || policy_from=environment
mode=apply
while [[ $# -gt 0 ]]; do
    case $1 in
        --allowlist) allowlist=${2:?--allowlist needs a path}; shift 2 ;;
        --interface) interface=${2:?--interface needs a name}; shift 2 ;;
        --policy) policy=${2:?--policy needs open or allowlist}; policy_from=--policy; shift 2 ;;
        --dry-run) mode=dry-run; shift ;;
        --remove) mode=remove; shift ;;
        *) printf 'EDGE_FIREWALL_REFUSED: unknown argument %s\n' "$1" >&2; exit 2 ;;
    esac
done

refuse() { printf 'EDGE_FIREWALL_REFUSED: %s\n' "$*" >&2; exit 1; }

# The env file is read, never sourced: the last `RATAHQ_EDGE_POLICY=` line wins, surrounding
# whitespace and one pair of quotes are stripped, and anything else (a trailing comment included,
# which systemd would also keep in the value) makes the value invalid.
if [[ -z $policy_from && -e $ENV_FILE ]]; then
    [[ -r $ENV_FILE ]] || { printf 'EDGE_FIREWALL_REFUSED: cannot read %s; no rules were changed\n' "$ENV_FILE" >&2; exit 2; }
    line=$(grep -E '^[[:space:]]*RATAHQ_EDGE_POLICY=' "$ENV_FILE" | tail -n 1 || true)
    if [[ -n $line ]]; then
        policy=${line#*=}
        policy=${policy#"${policy%%[![:space:]]*}"}
        policy=${policy%"${policy##*[![:space:]]}"}
        if [[ $policy =~ ^\"(.*)\"$ || $policy =~ ^\'(.*)\'$ ]]; then policy=${BASH_REMATCH[1]}; fi
        [[ -z $policy ]] || policy_from=$ENV_FILE
    fi
fi
[[ -n $policy_from ]] || { policy=allowlist; policy_from=default; }
if [[ $mode != remove && $policy != open && $policy != allowlist ]]; then
    printf 'EDGE_FIREWALL_REFUSED: RATAHQ_EDGE_POLICY=%q (from %s) is neither open nor allowlist; no rules were changed\n' \
        "$policy" "$policy_from" >&2
    exit 2
fi

if [[ $mode != dry-run ]]; then
    [[ $(id -u) == 0 ]] || refuse "must run as root (use --dry-run to print the rules)"
    for tool in iptables ip6tables iptables-restore ip6tables-restore; do
        command -v "$tool" >/dev/null || refuse "missing $tool"
    done
fi

# Delete every copy of a jump, then (for apply) insert exactly one at position 1.
drop_jumps() {
    local cmd=$1 parent=$2
    "$cmd" -w -S "$parent" >/dev/null 2>&1 || return 0
    while "$cmd" -w -C "$parent" -j "$CHAIN" >/dev/null 2>&1; do
        "$cmd" -w -D "$parent" -j "$CHAIN"
    done
}

remove_all() {
    for cmd in iptables ip6tables; do
        drop_jumps "$cmd" DOCKER-USER
        drop_jumps "$cmd" INPUT
        if "$cmd" -w -S "$CHAIN" >/dev/null 2>&1; then
            "$cmd" -w -F "$CHAIN"
            "$cmd" -w -X "$CHAIN"
        fi
    done
}

if [[ $mode == remove ]]; then
    remove_all
    printf 'EDGE_FIREWALL_REMOVED: %s jumps and chains deleted; the edge is filtered only by the cloud firewall\n' "$CHAIN"
    if command -v systemctl >/dev/null && systemctl is-enabled --quiet ratahq-edge-firewall.service 2>/dev/null; then
        printf 'warning: ratahq-edge-firewall.service is still enabled and re-applies the chain at the next Docker restart or boot; run systemctl disable --now ratahq-edge-firewall.service\n' >&2
    fi
    exit 0
fi

if [[ -z $interface ]]; then
    interface=$(ip -4 route show default 2>/dev/null | awk '{for (i = 1; i < NF; i++) if ($i == "dev") {print $(i + 1); exit}}')
fi
# Open policy: delete what the allowlist policy installs and nothing else. The interface is only
# reported, so open mode depends neither on it nor on the allowlist file.
if [[ $policy == open ]]; then
    [[ -n $interface ]] || interface=unknown
    if [[ $mode == dry-run ]]; then
        printf '# policy open (from %s), interface %s: would delete in each family, when present:\n' "$policy_from" "$interface"
        for cmd in iptables ip6tables; do
            printf '#   %s -D DOCKER-USER -j %s ; %s -D INPUT -j %s ; %s -F %s ; %s -X %s\n' \
                "$cmd" "$CHAIN" "$cmd" "$CHAIN" "$cmd" "$CHAIN" "$cmd" "$CHAIN"
            if [[ $(id -u) == 0 ]] && command -v "$cmd" >/dev/null; then
                if "$cmd" -w -S "$CHAIN" >/dev/null 2>&1; then
                    printf '#   %s: %s is present and would be deleted\n' "$cmd" "$CHAIN"
                else
                    printf '#   %s: %s is absent\n' "$cmd" "$CHAIN"
                fi
            fi
        done
        printf 'EDGE_FIREWALL_DRY_RUN: interface=%s policy=open\n' "$interface"
        exit 0
    fi
    remove_all
    printf 'EDGE_FIREWALL_OPEN_OK: interface=%s policy=open\n' "$interface"
    exit 0
fi

[[ $interface =~ ^[A-Za-z0-9_.:-]{1,15}$ ]] || refuse "cannot determine the public interface; pass --interface"
# A misspelt interface would render `! -i <typo> -j RETURN`: every real packet is exempted, the
# edge stays open, and the run would still look successful. Refuse before touching any rule. (A
# dry run on a machine without iproute2, e.g. a workstation, skips the check and says so.)
if command -v ip >/dev/null; then
    ip link show dev "$interface" >/dev/null 2>&1 \
        || refuse "interface $interface does not exist on this host; no rules were changed"
elif [[ $mode != dry-run ]]; then
    refuse "missing ip (iproute2); cannot verify interface $interface"
else
    printf '# note: ip (iproute2) not found; interface %s was not verified\n' "$interface"
fi

# Validate the allowlist. Output: "4 <cidr>" / "6 <cidr>" lines, or a reason on failure.
allow_problem=
allowed=
if [[ ! -e $allowlist ]]; then
    allow_problem="allowlist $allowlist does not exist"
elif [[ $mode != dry-run ]] && ! owner_mode=$(stat -c '%u %a' -- "$allowlist" 2>/dev/null); then
    allow_problem="cannot stat $allowlist"
elif [[ $mode != dry-run && ${owner_mode%% *} != 0 ]]; then
    allow_problem="allowlist $allowlist is not owned by root"
elif [[ $mode != dry-run ]] && (( 8#${owner_mode##* } & 8#022 )); then
    allow_problem="allowlist $allowlist is group- or world-writable"
elif ! allowed=$(python3 - "$allowlist" <<'PY'
import ipaddress, sys
seen = []
for number, raw in enumerate(open(sys.argv[1], encoding="utf-8"), 1):
    line = raw.split("#", 1)[0].strip()
    if not line:
        continue
    try:
        network = ipaddress.ip_network(line, strict=True)
    except ValueError as error:
        sys.exit(f"line {number}: {line!r} is not an address or CIDR ({error})")
    if network.prefixlen == 0:
        sys.exit(f"line {number}: {line!r} admits every source")
    minimum = 8 if network.version == 4 else 32
    if network.prefixlen < minimum:
        sys.exit(f"line {number}: {line!r} is wider than /{minimum} (IPv{network.version})")
    if network.is_loopback or network.is_link_local or network.is_multicast:
        sys.exit(f"line {number}: {line!r} is not a consumer source address")
    if network not in seen:
        seen.append(network)
for network in seen:
    print(network.version, network.with_prefixlen)
PY
); then
    allow_problem="allowlist $allowlist is invalid: ${allowed:-see above}"
    allowed=
fi

render() {
    local family=$1 cidr proto port
    printf '*filter\n:%s - [0:0]\n-F %s\n' "$CHAIN" "$CHAIN"
    printf -- '-A %s ! -i %s -j RETURN\n' "$CHAIN" "$interface"
    for spec in tcp:80 tcp:443 udp:443; do
        proto=${spec%%:*}
        port=${spec##*:}
        while read -r version cidr; do
            [[ $version == "$family" ]] || continue
            printf -- '-A %s -p %s -s %s -m conntrack --ctorigdstport %s --ctdir ORIGINAL -m comment --comment "ratahq-edge allow" -j RETURN\n' \
                "$CHAIN" "$proto" "$cidr" "$port"
        done <<<"$allowed"
        printf -- '-A %s -p %s -m conntrack --ctorigdstport %s --ctdir ORIGINAL -m comment --comment "ratahq-edge deny" -j DROP\n' \
            "$CHAIN" "$proto" "$port"
    done
    printf -- '-A %s -j RETURN\nCOMMIT\n' "$CHAIN"
}

count() { grep -c "^$1 " <<<"$allowed" || true; }

if [[ $mode == dry-run ]]; then
    printf '# interface %s, allowlist %s\n' "$interface" "$allowlist"
    printf '# iptables-restore --noflush <<EOF\n'; render 4
    printf '# ip6tables-restore --noflush <<EOF\n'; render 6
    printf '# jumps (inserted at position 1 only when absent):\n'
    printf '#   iptables -I DOCKER-USER 1 -j %s ; iptables -I INPUT 1 -j %s\n' "$CHAIN" "$CHAIN"
    printf '#   ip6tables -I DOCKER-USER 1 -j %s (when the chain exists) ; ip6tables -I INPUT 1 -j %s\n' "$CHAIN" "$CHAIN"
    [[ -z $allow_problem ]] || refuse "$allow_problem (a real run would install the chain with no allowed source)"
    printf 'EDGE_FIREWALL_DRY_RUN: interface=%s ipv4_sources=%s ipv6_sources=%s policy=allowlist\n' "$interface" "$(count 4)" "$(count 6)"
    exit 0
fi

# Docker's iptables integration must be what forwards the edge; with the nftables firewall backend
# DOCKER-USER is never consulted and this script would protect nothing.
iptables -w -S FORWARD 2>/dev/null | grep -q -- '-j DOCKER-USER' \
    || refuse "FORWARD has no DOCKER-USER jump; Docker is not using iptables, so these rules would not filter the edge"

apply_family() {
    local family=$1 cmd restore
    if [[ $family == 4 ]]; then cmd=iptables; restore=iptables-restore; else cmd=ip6tables; restore=ip6tables-restore; fi
    "$cmd" -w -S "$CHAIN" >/dev/null 2>&1 || "$cmd" -w -N "$CHAIN"
    render "$family" | "$restore" -w --noflush
    # Hook INPUT first so the chain filters host-level listeners before any other INPUT rule.
    if ! "$cmd" -w -C INPUT -j "$CHAIN" >/dev/null 2>&1; then "$cmd" -w -I INPUT 1 -j "$CHAIN"; fi
    if "$cmd" -w -S DOCKER-USER >/dev/null 2>&1; then
        if ! "$cmd" -w -C DOCKER-USER -j "$CHAIN" >/dev/null 2>&1; then "$cmd" -w -I DOCKER-USER 1 -j "$CHAIN"; fi
    elif [[ $family == 4 ]]; then
        refuse "iptables has no DOCKER-USER chain"
    fi
}

apply_family 4
apply_family 6

if [[ -n $allow_problem ]]; then
    refuse "$allow_problem; installed $CHAIN with no allowed source, so the edge is closed on $interface"
fi
printf 'EDGE_FIREWALL_OK: interface=%s ipv4_sources=%s ipv6_sources=%s chain=%s policy=allowlist\n' \
    "$interface" "$(count 4)" "$(count 6)" "$CHAIN"
