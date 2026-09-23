#!/usr/bin/env bash
set -Eeuo pipefail

remote=${1-}
local_port=${2:-18791}
# 8791 is RataHQ management; 8890 is the opt-in operator console (compose.operator.yaml), which
# shares the RataHQ container's network namespace and therefore its address.
remote_port=${3:-8791}
if [[ -z $remote || ! $local_port =~ ^[0-9]+$ ]] || ((local_port < 1024 || local_port > 65535)) ||
    [[ $remote_port != 8791 && $remote_port != 8890 ]]; then
    printf 'usage: %s <user@development-host> [local-port] [8791|8890]\n' "$0" >&2
    exit 2
fi

ssh_options=(-o ExitOnForwardFailure=yes)
if [[ -n ${RATAHQ_SSH_IDENTITY:-} ]]; then
    ssh_options+=(-o IdentitiesOnly=yes -i "$RATAHQ_SSH_IDENTITY")
fi

container_ip=$(ssh "${ssh_options[@]}" "$remote" \
    "docker inspect sabrang-development-ratahq-1 --format '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}'")
if [[ ! $container_ip =~ ^([0-9]{1,3}\.){3}[0-9]{1,3}$ ]]; then
    printf 'RATAHQ_MANAGEMENT_TUNNEL_REFUSED: runtime container has no exact private IPv4 address\n' >&2
    exit 1
fi
IFS=. read -r a b c d <<<"$container_ip"
for octet in "$a" "$b" "$c" "$d"; do
    if ((octet > 255)); then
        printf 'RATAHQ_MANAGEMENT_TUNNEL_REFUSED: runtime container address is invalid\n' >&2
        exit 1
    fi
done

if [[ $remote_port == 8890 ]]; then
    printf 'RataHQ operator console tunnel: http://127.0.0.1:%s/operator (Ctrl-C to close)\n' "$local_port" >&2
else
    printf 'RataHQ management tunnel: http://127.0.0.1:%s (Ctrl-C to close)\n' "$local_port" >&2
fi
exec ssh "${ssh_options[@]}" -N \
    -L "127.0.0.1:${local_port}:${container_ip}:${remote_port}" "$remote"
