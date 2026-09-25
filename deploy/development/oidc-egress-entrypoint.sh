#!/bin/sh
# oidc-egress entrypoint: render a deny-by-default tinyproxy for IdP traffic.
#
# The operator console has no internet egress (backend is internal, and the
# console shares the API network namespace), so OIDC Discovery, token
# exchange, and JWKS fetch go through this proxy. It permits CONNECT only to
# port 443 of the exact hostnames in RATAHQ_OIDC_EGRESS_HOSTS (fnmatch
# literals, default-deny) and only from RATAHQ_OIDC_EGRESS_ALLOW client
# subnets. Tunneling is opaque bytes: the proxy never sees TLS content, so
# the OIDC client secret passes through undecryptable. Empty host list means
# deny everything; the proxy still runs, refusing all destinations.
set -eu

CONF_DIR=/run/tinyproxy
CONF=$CONF_DIR/tinyproxy.conf
FILTER=$CONF_DIR/filter

fail() {
    printf 'oidc-egress refused: %s\n' "$1" >&2
    exit 1
}

hosts=${RATAHQ_OIDC_EGRESS_HOSTS:-}
allow=${RATAHQ_OIDC_EGRESS_ALLOW:-172.16.0.0/12 10.0.0.0/8 192.168.0.0/16}
port=${RATAHQ_OIDC_EGRESS_PORT:-8888}

case "$port" in
    '' | *[!0-9]*) fail "port is not numeric: $port" ;;
esac
if [ "$port" -lt 1025 ] || [ "$port" -gt 65535 ]; then
    fail "port $port is outside 1025-65535 (unprivileged listener)"
fi

[ -n "$allow" ] || fail "client allowlist is empty"
for cidr in $allow; do
    case "$cidr" in
        *[!0-9./]*) fail "client entry is not a CIDR: $cidr" ;;
    esac
    printf '%s' "$cidr" | grep -Eq '^[0-9]{1,3}(\.[0-9]{1,3}){3}/[0-9]{1,2}$' \
        || fail "client entry is not a CIDR: $cidr"
done

# Hostnames are fnmatch literals: validation excludes every fnmatch
# metacharacter ([ ] * ? \) so each line matches exactly one name.
filter_lines=0
filter_body=''
for host in $hosts; do
    host=$(printf '%s' "$host" | tr 'A-Z' 'a-z')
    [ "${#host}" -le 253 ] || fail "hostname too long: $host"
    printf '%s' "$host" | grep -Eq '^[a-z0-9]+([.-][a-z0-9]+)*$' \
        || fail "hostname is not a bare DNS name: $host"
    case "$host" in
        *.*) ;;
        *) fail "hostname has no dot (bare names refused): $host" ;;
    esac
    case "$host" in
        *..*) fail "hostname has an empty label: $host" ;;
    esac
    filter_body="$filter_body$host
"
    filter_lines=$((filter_lines + 1))
done

mkdir -p "$CONF_DIR"
printf '%s' "$filter_body" >"$FILTER"
chmod 600 "$FILTER"

{
    # No User/Group directives: the image already runs as 65532:65532, and a
    # setuid attempt from an unprivileged process must not gate startup.
    printf 'Port %s\n' "$port"
    printf 'Listen 0.0.0.0\n'
    printf 'Timeout 30\n'
    printf 'MaxClients 16\n'
    printf 'LogLevel Error\n'
    printf 'Syslog Off\n'
    printf 'PidFile "%s/tinyproxy.pid"\n' "$CONF_DIR"
    for cidr in $allow; do
        printf 'Allow %s\n' "$cidr"
    done
    printf 'ConnectPort 443\n'
    printf 'Filter "%s"\n' "$FILTER"
    printf 'FilterType fnmatch\n'
    printf 'FilterDefaultDeny Yes\n'
    printf 'DisableViaHeader Yes\n'
    printf 'XTinyproxy No\n'
} >"$CONF"
chmod 600 "$CONF"

printf 'oidc-egress: %d destination(s) allowlisted on port %s\n' "$filter_lines" "$port" >&2
exec /usr/local/bin/tinyproxy -d -c "$CONF"
