#!/usr/bin/env bash
# Behavioural test for apply-edge-firewall.sh and check-firewall-posture.py --host.
#
# Runs in a disposable privileged ubuntu:24.04 container (the host's distribution and iptables
# 1.8.x nft backend) with its own network namespace, so nothing on this machine is touched. It
# simulates the development host:
#   pub0  public interface; netns "client" holds an allowlisted source (10.99.0.2, fd99::2) and an
#         unlisted one (10.99.0.3, fd99::3)
#   ctr0  a Docker bridge; netns "caddy" (10.98.0.2) receives DNATed IPv4 80/443, the path that
#         only DOCKER-USER sees
#   host  a [::]:443 listener, the IPv6 docker-proxy path that only INPUT sees
# and proves: baseline open; allowlisted open and unlisted dropped on both paths; container and
# host egress replies untouched; a second apply is byte-identical; dry run touches nothing;
# missing, world-writable, wildcard and over-wide (/1) allowlists fail closed; a misspelt
# interface is refused with no rule changed; --remove restores the baseline; the host posture
# check accepts the applied rules and refuses drift, including a blanket RETURN or a multiport
# ACCEPT injected after the interface exemption in either family, and the wrong interface.
# Open policy (RATAHQ_EDGE_POLICY=open in /etc/ratahq/edge-firewall.env, or --policy): from an
# allowlist install it removes every chain and jump, run as the unit runs it and without an
# allowlist file, and the unlisted client connects; it is idempotent; the posture check accepts it
# and refuses leftover chains or hooks and extra public ports; --expect-open passes, --expect-closed
# refuses; an invalid policy changes nothing; switching back to allowlist restores filtering.
#
# Requires Docker and network access for apt inside the container.
# Prints EDGE_FIREWALL_TEST_OK.
set -Eeuo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
command -v docker >/dev/null || { echo 'EDGE_FIREWALL_TEST_REFUSED: docker is required' >&2; exit 1; }
if docker run --rm -i --privileged -v "$root:/repo:ro" ubuntu:24.04 bash -s <<'INNER'
set -u
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq </dev/null >/dev/null && apt-get install -y -qq iptables iproute2 python3 curl </dev/null >/dev/null || { echo "APT_FAILED"; exit 9; }
APPLY=/repo/scripts/development/apply-edge-firewall.sh
CHECK=/repo/scripts/development/check-firewall-posture.py
pass=0; fail=0
ok() { echo "PASS: $*"; pass=$((pass+1)); }
bad() { echo "FAIL: $*"; fail=$((fail+1)); }
expect() { # expect <open|closed> <desc> <cmd...>
    local want=$1 desc=$2; shift 2
    if timeout 4 "$@" >/dev/null 2>&1; then got=open; else got=closed; fi
    [[ $got == "$want" ]] && ok "$desc ($got)" || bad "$desc (want $want, got $got)"
}

ip netns add client; ip netns add caddy
ip link add pub0 type veth peer name pubc; ip link set pubc netns client
ip link add ctr0 type veth peer name ctrc; ip link set ctrc netns caddy
ip addr add 10.99.0.1/24 dev pub0; ip -6 addr add fd99::1/64 dev pub0 nodad; ip link set pub0 up
ip addr add 10.98.0.1/24 dev ctr0; ip link set ctr0 up
ip netns exec client sh -c 'ip addr add 10.99.0.2/24 dev pubc; ip addr add 10.99.0.3/24 dev pubc; ip -6 addr add fd99::2/64 dev pubc nodad; ip -6 addr add fd99::3/64 dev pubc nodad; ip link set pubc up; ip link set lo up'
ip netns exec caddy sh -c 'ip addr add 10.98.0.2/24 dev ctrc; ip link set ctrc up; ip link set lo up; ip route add default via 10.98.0.1'
sysctl -qw net.ipv4.ip_forward=1
# Docker-like plumbing.
iptables -N DOCKER-USER; iptables -P FORWARD DROP
iptables -A FORWARD -j DOCKER-USER; iptables -A FORWARD -j ACCEPT
ip6tables -N DOCKER-USER; ip6tables -A FORWARD -j DOCKER-USER
iptables -t nat -A PREROUTING -i pub0 -p tcp -m multiport --dports 80,443 -j DNAT --to-destination 10.98.0.2
iptables -t nat -A POSTROUTING -s 10.98.0.0/24 -o pub0 -j MASQUERADE
# Listeners: caddy (IPv4 DNAT target), host IPv6 "docker-proxy", client "remote HTTPS" for egress.
ip netns exec caddy python3 -m http.server 443 --bind 0.0.0.0 </dev/null >/dev/null 2>&1 &
ip netns exec caddy python3 -m http.server 80 --bind 0.0.0.0 </dev/null >/dev/null 2>&1 &
python3 -m http.server 443 --bind :: </dev/null >/dev/null 2>&1 &
ip netns exec client python3 -m http.server 443 --bind 0.0.0.0 </dev/null >/dev/null 2>&1 &
sleep 2
cl() { ip netns exec client "$@"; }
probe_all() {
    expect "$1" "v4 allowed 10.99.0.2 -> :443 (DNAT/DOCKER-USER)" ip netns exec client curl -s --interface 10.99.0.2 http://10.99.0.1:443/
    expect "$1" "v4 allowed 10.99.0.2 -> :80 (DNAT/DOCKER-USER)" ip netns exec client curl -s --interface 10.99.0.2 http://10.99.0.1:80/
    expect "$2" "v4 unlisted 10.99.0.3 -> :443" ip netns exec client curl -s --interface 10.99.0.3 http://10.99.0.1:443/
    expect "$2" "v4 unlisted 10.99.0.3 -> :80" ip netns exec client curl -s --interface 10.99.0.3 http://10.99.0.1:80/
    expect "$1" "v6 allowed fd99::2 -> [::]:443 (INPUT)" ip netns exec client curl -s --interface fd99::2 "http://[fd99::1]:443/"
    expect "$2" "v6 unlisted fd99::3 -> [::]:443" ip netns exec client curl -s --interface fd99::3 "http://[fd99::1]:443/"
    expect open "container egress to remote :443 (reply direction untouched)" ip netns exec caddy curl -s http://10.99.0.3:443/
    expect open "host egress to remote :443" curl -s http://10.99.0.3:443/
}
echo "== baseline, no rules"; probe_all open open

mkdir -p /etc/ratahq; printf '10.99.0.2\nfd99::2  # site-a\n' >/etc/ratahq/edge-allowlist; chmod 0644 /etc/ratahq/edge-allowlist
cat >/usr/local/bin/docker <<'EOF'
#!/bin/sh
echo "0.0.0.0:80->80/tcp, [::]:80->80/tcp, 0.0.0.0:443->443/tcp, [::]:443->443/tcp, 0.0.0.0:443->443/udp, [::]:443->443/udp"
EOF
chmod +x /usr/local/bin/docker

echo "== dry run"; bash "$APPLY" --dry-run --interface pub0 | tail -3; echo "dry_run_exit=${PIPESTATUS[0]}"
iptables -S RATAHQ-EDGE >/dev/null 2>&1 && bad "dry run touched the kernel" || ok "dry run touched nothing"
echo "== apply #1"; bash "$APPLY" --interface pub0; echo "apply1_exit=$?"
first=$(iptables-save -t filter | grep -v '^#'; ip6tables-save -t filter | grep -v '^#')
echo "== apply #2 (idempotent)"; bash "$APPLY" --interface pub0; echo "apply2_exit=$?"
second=$(iptables-save -t filter | grep -v '^#'; ip6tables-save -t filter | grep -v '^#')
[[ $first == "$second" ]] && ok "second apply leaves identical rules" || { bad "rules changed on second apply"; diff <(echo "$first") <(echo "$second"); }
[[ $(iptables -S INPUT | grep -c RATAHQ-EDGE) == 1 && $(iptables -S DOCKER-USER | grep -c RATAHQ-EDGE) == 1 && $(ip6tables -S INPUT | grep -c RATAHQ-EDGE) == 1 && $(ip6tables -S DOCKER-USER | grep -c RATAHQ-EDGE) == 1 ]] \
    && ok "exactly one jump per hook" || bad "jump count wrong"
iptables -S RATAHQ-EDGE
probe_all open closed
echo "== posture (host)"; python3 "$CHECK" --host --interface pub0; posture=$?; echo "posture_exit=$posture"
[[ $posture == 0 ]] && ok "posture OK on applied rules" || bad "posture refused applied rules"
echo "== posture with a narrower allowlist (applied rules admit a source no longer listed)"
printf '10.99.0.2\n' >/tmp/narrow; python3 "$CHECK" --host --interface pub0 --allowlist /tmp/narrow; [[ $? == 1 ]] && ok "posture refuses unlisted fd99::2" || bad "posture accepted unlisted source"
echo "== posture with ufw-like ACCEPT inserted before the jump"
iptables -I INPUT 1 -p tcp --dport 443 -j ACCEPT; python3 "$CHECK" --host --interface pub0 >/dev/null 2>&1; [[ $? == 1 ]] && ok "posture refuses a rule ahead of the jump" || bad "posture missed the earlier ACCEPT"
iptables -D INPUT -p tcp --dport 443 -j ACCEPT
for cmd in iptables ip6tables; do
    echo "== posture with a blanket RETURN after the exemption ($cmd)"
    "$cmd" -I RATAHQ-EDGE 2 -j RETURN; python3 "$CHECK" --host --interface pub0 >/dev/null 2>&1; [[ $? == 1 ]] && ok "posture refuses a blanket RETURN ($cmd)" || bad "posture missed a blanket RETURN ($cmd)"
    "$cmd" -D RATAHQ-EDGE 2
    echo "== posture with a multiport ACCEPT after the exemption ($cmd)"
    "$cmd" -I RATAHQ-EDGE 2 -p tcp -m multiport --dports 80,443 -j ACCEPT; python3 "$CHECK" --host --interface pub0 >/dev/null 2>&1; [[ $? == 1 ]] && ok "posture refuses a multiport ACCEPT ($cmd)" || bad "posture missed a multiport ACCEPT ($cmd)"
    "$cmd" -D RATAHQ-EDGE 2
done
python3 "$CHECK" --host --interface pub0 >/dev/null 2>&1; [[ $? == 0 ]] && ok "posture OK again after removing the injected rules" || bad "injected rules not cleaned up"
echo "== posture against a different public interface"
python3 "$CHECK" --host --interface ctr0 >/dev/null 2>&1; [[ $? == 1 ]] && ok "posture refuses a chain filtering another interface" || bad "posture accepted the wrong interface"
echo "== apply refuses a misspelt interface and changes nothing"
before=$(iptables-save -t filter | grep -v '^#'; ip6tables-save -t filter | grep -v '^#')
bash "$APPLY" --interface pub9; typo_exit=$?
after=$(iptables-save -t filter | grep -v '^#'; ip6tables-save -t filter | grep -v '^#')
[[ $typo_exit == 1 && $before == "$after" ]] && ok "unknown interface refused, rules unchanged" || bad "unknown interface: exit $typo_exit, rules changed=$([[ $before == "$after" ]] && echo no || echo yes)"
echo "== apply refuses a /1 allowlist entry"
cp /etc/ratahq/edge-allowlist /tmp/saved-allowlist-1; printf '0.0.0.0/1\n128.0.0.0/1\n' >>/etc/ratahq/edge-allowlist
bash "$APPLY" --interface pub0; [[ $? == 1 ]] && ok "/1 entries refused" || bad "/1 entries accepted"
expect closed "/1 refusal left the edge closed to 10.99.0.3" ip netns exec client curl -s --interface 10.99.0.3 http://10.99.0.1:443/
cp /tmp/saved-allowlist-1 /etc/ratahq/edge-allowlist; chmod 0644 /etc/ratahq/edge-allowlist
bash "$APPLY" --interface pub0 >/dev/null
echo "== apply fails closed without an allowlist"
mv /etc/ratahq/edge-allowlist /tmp/saved-allowlist
bash "$APPLY" --interface pub0; missing_exit=$?; echo "missing_allowlist_exit=$missing_exit"
[[ $missing_exit == 1 ]] && ok "missing allowlist exits 1" || bad "missing allowlist exit $missing_exit"
probe_all closed closed
ip netns exec client python3 "$CHECK" --expect-open 10.99.0.1 fd99::1 --timeout 2 >/dev/null 2>&1; eo=$?
[[ $eo == 1 ]] && ok "--expect-open refuses a closed edge" || bad "--expect-open on a closed edge exit $eo"
echo "== apply refuses a world-writable allowlist (and stays closed)"
cp /tmp/saved-allowlist /etc/ratahq/edge-allowlist; chmod 0666 /etc/ratahq/edge-allowlist
bash "$APPLY" --interface pub0; [[ $? == 1 ]] && ok "world-writable allowlist refused" || bad "world-writable allowlist accepted"
echo "== apply refuses a wildcard"
chmod 0644 /etc/ratahq/edge-allowlist; printf '0.0.0.0/0\n' >>/etc/ratahq/edge-allowlist
bash "$APPLY" --interface pub0; [[ $? == 1 ]] && ok "wildcard refused" || bad "wildcard accepted"
expect closed "wildcard refusal left the edge closed to 10.99.0.3" ip netns exec client curl -s --interface 10.99.0.3 http://10.99.0.1:443/
cp /tmp/saved-allowlist /etc/ratahq/edge-allowlist; chmod 0644 /etc/ratahq/edge-allowlist
bash "$APPLY" --interface pub0 >/dev/null; probe_all open closed

snap() { iptables-save -t filter | grep -v '^#'; ip6tables-save -t filter | grep -v '^#'; }
no_edge() { ! iptables -S RATAHQ-EDGE >/dev/null 2>&1 && ! ip6tables -S RATAHQ-EDGE >/dev/null 2>&1 && ! snap | grep -q -- 'RATAHQ-EDGE'; }
posture_is() { # posture_is <exit> <desc> <args...>
    local want=$1 desc=$2; shift 2
    python3 "$CHECK" --host "$@" >/dev/null 2>&1; local got=$?
    [[ $got == "$want" ]] && ok "$desc (exit $got)" || bad "$desc (want exit $want, got $got)"
}
unit_apply() { RATAHQ_EDGE_INTERFACE=pub0 bash "$APPLY" --allowlist /etc/ratahq/edge-allowlist "$@"; }
ENVF=/etc/ratahq/edge-firewall.env
echo "== open policy: dry run from an allowlist install touches nothing"
printf 'RATAHQ_EDGE_INTERFACE=pub0\nRATAHQ_EDGE_POLICY=open\n' >$ENVF
before=$(snap); out=$(unit_apply --dry-run 2>&1); dry=$?; echo "$out" | tail -2
[[ $dry == 0 && $out == *"EDGE_FIREWALL_DRY_RUN: interface=pub0 policy=open"* && $out == *"is present and would be deleted"* && $before == "$(snap)" ]] \
    && ok "open dry run lists the removal and changes nothing" || bad "open dry run (exit $dry)"
echo "== open policy from the env file, as the unit runs it, with no allowlist file"
mv /etc/ratahq/edge-allowlist /tmp/saved-allowlist-open
out=$(unit_apply 2>&1); open_exit=$?; echo "$out"
[[ $open_exit == 0 && $out == "EDGE_FIREWALL_OPEN_OK: interface=pub0 policy=open" ]] && ok "open exits 0 with EDGE_FIREWALL_OPEN_OK" || bad "open exit $open_exit"
no_edge && ok "open removed every RATAHQ-EDGE chain and jump in both families" || { bad "RATAHQ-EDGE left behind"; snap | grep RATAHQ-EDGE; }
probe_all open open
first=$(snap); unit_apply >/dev/null 2>&1; again=$?
[[ $again == 0 && $first == "$(snap)" ]] && ok "second open run exits 0 and leaves identical rules" || bad "open not idempotent (exit $again)"
echo "== posture under the open policy"
out=$(python3 "$CHECK" --host 2>&1); rc=$?; echo "$out" | tail -1
[[ $rc == 0 && $out == *"EDGE_FIREWALL_POSTURE_OK policy=open"* ]] && ok "posture accepts open" || bad "posture refused open (exit $rc)"
posture_is 1 "posture --policy allowlist refuses an open host" --policy allowlist --allowlist /tmp/saved-allowlist-open --interface pub0
iptables -N RATAHQ-EDGE; iptables -I INPUT 1 -j RATAHQ-EDGE
posture_is 1 "open posture refuses a leftover v4 INPUT hook"
iptables -D INPUT -j RATAHQ-EDGE
posture_is 1 "open posture refuses a leftover v4 chain without a hook"
ip6tables -N RATAHQ-EDGE; ip6tables -I DOCKER-USER 1 -j RATAHQ-EDGE
posture_is 1 "open posture refuses a leftover v6 DOCKER-USER hook"
unit_apply >/dev/null 2>&1; rc=$?
[[ $rc == 0 ]] && no_edge && ok "open run clears a half-removed state" || bad "open run left a half-removed state (exit $rc)"
posture_is 0 "posture accepts open after the clean-up"
cp /usr/local/bin/docker /tmp/docker-edge-only
printf '#!/bin/sh\necho "0.0.0.0:443->443/tcp, [::]:443->443/tcp, 0.0.0.0:9090->9090/tcp"\n' >/usr/local/bin/docker
posture_is 1 "open posture refuses another public docker port"
cp /tmp/docker-edge-only /usr/local/bin/docker
ip netns exec client python3 "$CHECK" --expect-open 10.99.0.1 fd99::1 --timeout 3 >/dev/null 2>&1; rc=$?
[[ $rc == 0 ]] && ok "--expect-open passes on both families" || bad "--expect-open exit $rc"
ip netns exec client python3 "$CHECK" --expect-closed 10.99.0.1 fd99::1 --timeout 3 >/dev/null 2>&1; rc=$?
[[ $rc == 1 ]] && ok "--expect-closed refuses the open edge" || bad "--expect-closed on the open edge exit $rc"
ip netns exec client python3 "$CHECK" --expect-open 192.0.2.1 --timeout 3 >/dev/null 2>&1; rc=$?
[[ $rc == 2 ]] && ok "--expect-open with no route is inconclusive" || bad "--expect-open with no route exit $rc"
echo "== invalid policy changes nothing"
printf 'RATAHQ_EDGE_POLICY=opne\n' >$ENVF; before=$(snap)
bash "$APPLY" --interface pub0; rc=$?
[[ $rc == 2 && $before == "$(snap)" ]] && ok "invalid policy refused, rules unchanged" || bad "invalid policy exit $rc"
posture_is 2 "posture refuses an invalid policy"
echo "== switch back to allowlist through the env file"
mv /tmp/saved-allowlist-open /etc/ratahq/edge-allowlist
printf 'RATAHQ_EDGE_POLICY=allowlist\n' >$ENVF
out=$(bash "$APPLY" --interface pub0 2>&1); rc=$?; echo "$out"
[[ $rc == 0 && $out == EDGE_FIREWALL_OK:*policy=allowlist ]] && ok "allowlist restored (EDGE_FIREWALL_OK)" || bad "allowlist restore exit $rc"
probe_all open closed
posture_is 0 "posture accepts the restored allowlist" --interface pub0
posture_is 1 "posture --policy open refuses an allowlist install" --policy open
echo "== --policy open overrides the env file, and back"
bash "$APPLY" --policy open --interface pub0 >/dev/null; rc=$?
[[ $rc == 0 ]] && no_edge && ok "--policy open overrides RATAHQ_EDGE_POLICY=allowlist" || bad "--policy open exit $rc"
rm -f $ENVF
out=$(bash "$APPLY" --interface pub0 2>&1); rc=$?
[[ $rc == 0 && $out == EDGE_FIREWALL_OK:*policy=allowlist ]] && ok "no env file defaults to allowlist" || bad "default policy exit $rc: $out"
probe_all open closed
echo "== remove (rollback)"; bash "$APPLY" --remove; echo "remove_exit=$?"
iptables -S RATAHQ-EDGE >/dev/null 2>&1 && bad "chain survived remove" || ok "chain removed"
probe_all open open
python3 "$CHECK" --host --interface pub0 >/dev/null 2>&1; [[ $? == 1 ]] && ok "posture refuses after remove" || bad "posture accepted with no rules"
echo "RESULT pass=$pass fail=$fail"
[[ $fail == 0 ]] || exit 1
INNER
then
    printf 'EDGE_FIREWALL_TEST_OK\n'
else
    printf 'EDGE_FIREWALL_TEST_REFUSED: see the FAIL lines above\n' >&2
    exit 1
fi
