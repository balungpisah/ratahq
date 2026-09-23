#!/usr/bin/env python3
"""Refuse a firewall posture that exposes the application edge to the public internet.

Two layers are checked, because either alone has already failed once.

Cloud firewall (`--firewall`, Hetzner `hcloud`). On 2026-09-07 the live `sabrang-development`
firewall carried three rules opening tcp/80, tcp/443 and udp/443 to `0.0.0.0/0` and `::/0` while
four documents said the edge answered only on the private network. RataHQ answered `/readyz` to a
probe from an unrelated mobile network. Terraform state knew nothing about those rules. This mode
reads the live firewall and fails closed when any inbound rule admits a wildcard source, or opens
a port the deployment contract does not declare.

Host firewall (`--host`, run as root on the deployment host). The Contabo host publishes Caddy on
0.0.0.0:80/443 and [::]:80/443 with ufw inactive and INPUT accepting everything; only the
provider's cloud firewall, which no repository file describes, kept the edge private.
`apply-edge-firewall.sh` installs the RATAHQ-EDGE chain from an allowlist. This mode reads the
live iptables/ip6tables rules and refuses unless that chain is hooked first in INPUT and
DOCKER-USER (and DOCKER-USER first in FORWARD), filters only the public interface, ends every edge
port in DROP, and admits no source outside the allowlist. It also refuses any other Docker port
published on a non-loopback address, since nothing filters it.

External probe (`--expect-closed HOST`, run from a machine NOT on the allowlist, e.g. an operator
workstation). Refuses if HOST accepts a TCP connection on 80 or 443.

Usage:
  python3 scripts/development/check-firewall-posture.py --self-test
  python3 scripts/development/check-firewall-posture.py --firewall sabrang-development
  sudo python3 scripts/development/check-firewall-posture.py --host \\
      [--allowlist /etc/ratahq/edge-allowlist] [--interface eth0]
  python3 scripts/development/check-firewall-posture.py --expect-closed 154.26.135.242
"""

from __future__ import annotations

import argparse
import ipaddress
import json
import re
import shlex
import socket
import subprocess
import sys

WILDCARD_SOURCES = {"0.0.0.0/0", "::/0"}
# The only inbound port the deployment contract declares. The application edge is reached
# over the private network (10.42.1.20), which a public firewall does not filter at all.
ALLOWED_PORTS = {"22"}

CHAIN = "RATAHQ-EDGE"
EDGE_PORTS = (("tcp", "80"), ("tcp", "443"), ("udp", "443"))
DEFAULT_ALLOWLIST = "/etc/ratahq/edge-allowlist"


def refusals(rules: list[dict]) -> list[str]:
    found: list[str] = []
    for rule in rules:
        if rule.get("direction") != "in":
            continue
        port = str(rule.get("port") or "")
        sources = set(rule.get("source_ips") or [])
        protocol = rule.get("protocol")
        wildcard = sources & WILDCARD_SOURCES
        if wildcard:
            found.append(
                f"{protocol}/{port} is open to {sorted(wildcard)} — the edge must answer "
                f"only on the private network"
            )
        elif port not in ALLOWED_PORTS:
            found.append(
                f"{protocol}/{port} is open to {sorted(sources)} — the deployment contract "
                f"declares only {sorted(ALLOWED_PORTS)}"
            )
    return found


# --------------------------------------------------------------------------------------------
# Host mode
# --------------------------------------------------------------------------------------------


def parse_allowlist(text: str) -> tuple[set, list[str]]:
    """Same rules as apply-edge-firewall.sh: exact networks, no wildcard/loopback/link-local."""
    networks: set = set()
    problems: list[str] = []
    for number, raw in enumerate(text.splitlines(), 1):
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        try:
            network = ipaddress.ip_network(line, strict=True)
        except ValueError as error:
            problems.append(f"allowlist line {number}: {line!r} is invalid ({error})")
            continue
        if network.prefixlen == 0:
            problems.append(f"allowlist line {number}: {line!r} admits every source")
            continue
        networks.add(network)
    return networks, problems


def chain_rules(save: str, chain: str) -> list[list[str]]:
    """Rules appended to `chain` in `iptables-save` output, as token lists after `-A chain`."""
    rules = []
    for line in save.splitlines():
        if line.startswith(f"-A {chain} "):
            rules.append(shlex.split(line)[2:])
    return rules


def chain_exists(save: str, chain: str) -> bool:
    return any(line.startswith(f":{chain} ") for line in save.splitlines())


def option(tokens: list[str], name: str) -> str | None:
    for index, token in enumerate(tokens[:-1]):
        if token == name:
            return tokens[index + 1]
    return None


def is_jump_only(tokens: list[str], target: str) -> bool:
    return tokens == ["-j", target]


def host_family_refusals(family: int, save: str, allowed: set, interface: str) -> list[str]:
    tool = "iptables" if family == 4 else "ip6tables"
    found: list[str] = []
    if not chain_exists(save, CHAIN):
        return [f"{tool}: chain {CHAIN} does not exist; run apply-edge-firewall.sh"]

    input_rules = chain_rules(save, "INPUT")
    if not input_rules or not is_jump_only(input_rules[0], CHAIN):
        found.append(f"{tool}: INPUT does not jump to {CHAIN} as its first rule")

    if chain_exists(save, "DOCKER-USER"):
        user_rules = chain_rules(save, "DOCKER-USER")
        if not user_rules or not is_jump_only(user_rules[0], CHAIN):
            found.append(f"{tool}: DOCKER-USER does not jump to {CHAIN} as its first rule")
        forward_rules = chain_rules(save, "FORWARD")
        if family == 4 and (not forward_rules or not is_jump_only(forward_rules[0], "DOCKER-USER")):
            found.append(f"{tool}: FORWARD does not jump to DOCKER-USER as its first rule")
    elif family == 4:
        found.append(f"{tool}: DOCKER-USER does not exist; Docker is not filtering through iptables")

    rules = chain_rules(save, CHAIN)
    exemption = ["!", "-i", interface, "-j", "RETURN"]
    if rules and rules[0] == exemption:
        rules = rules[1:]
    else:
        found.append(
            f"{tool}: {CHAIN} does not begin by exempting every interface except {interface}"
        )

    for protocol, port in EDGE_PORTS:
        dropped = False
        for tokens in rules:
            if option(tokens, "--ctorigdstport") != port or option(tokens, "-p") != protocol:
                continue
            if option(tokens, "--ctdir") != "ORIGINAL":
                found.append(f"{tool}: {protocol}/{port} rule does not match the ORIGINAL direction")
            target = option(tokens, "-j")
            if target == "DROP" and option(tokens, "-s") is None:
                dropped = True
                break
            if target == "RETURN":
                source = option(tokens, "-s")
                if source is None:
                    found.append(f"{tool}: {protocol}/{port} is returned for every source")
                    continue
                network = ipaddress.ip_network(source, strict=False)
                if network.prefixlen == 0:
                    found.append(f"{tool}: {protocol}/{port} is open to {source}")
                elif network not in allowed:
                    found.append(f"{tool}: {protocol}/{port} admits {source}, which is not on the allowlist")
            else:
                found.append(f"{tool}: {protocol}/{port} has an unexpected rule {' '.join(tokens)!r}")
        if not dropped:
            found.append(f"{tool}: {protocol}/{port} never reaches a DROP for unlisted sources")
    return found


PUBLISHED = re.compile(r"^(?P<host>\[?[0-9a-fA-F.:]*\]?):(?P<port>\d+)->\d+/(?P<proto>tcp|udp)$")


def published_refusals(ports_lines: list[str]) -> list[str]:
    """Docker `{{.Ports}}` strings; any non-loopback binding other than the edge is unfiltered."""
    found = []
    for line in ports_lines:
        for item in (part.strip() for part in line.split(",")):
            match = PUBLISHED.match(item)
            if not match:
                continue
            host = match["host"].strip("[]")
            if host and ipaddress.ip_address(host).is_loopback:
                continue
            if (match["proto"], match["port"]) not in EDGE_PORTS:
                found.append(f"docker publishes {item}, which the edge allowlist does not filter")
    return found


def default_interface() -> str | None:
    try:
        output = subprocess.check_output(["ip", "-4", "route", "show", "default"], text=True)
    except (OSError, subprocess.CalledProcessError):
        return None
    tokens = output.split()
    return tokens[tokens.index("dev") + 1] if "dev" in tokens[:-1] else None


def host_check(allowlist_path: str, interface: str | None) -> int:
    try:
        with open(allowlist_path, encoding="utf-8") as stream:
            allowed, problems = parse_allowlist(stream.read())
    except OSError as error:
        print(f"EDGE_FIREWALL_POSTURE_REFUSED: cannot read allowlist: {error}", file=sys.stderr)
        return 2
    interface = interface or default_interface()
    if not interface:
        print("EDGE_FIREWALL_POSTURE_REFUSED: cannot determine the public interface", file=sys.stderr)
        return 2
    found = list(problems)
    for family, tool in ((4, "iptables-save"), (6, "ip6tables-save")):
        try:
            save = subprocess.check_output([tool, "-t", "filter"], text=True, stderr=subprocess.PIPE)
        except (OSError, subprocess.CalledProcessError) as error:
            print(f"EDGE_FIREWALL_POSTURE_REFUSED: {tool} failed (root required): {error}", file=sys.stderr)
            return 2
        found += host_family_refusals(family, save, allowed, interface)
    try:
        ports = subprocess.check_output(["docker", "ps", "--format", "{{.Ports}}"], text=True)
    except (OSError, subprocess.CalledProcessError) as error:
        print(f"EDGE_FIREWALL_POSTURE_REFUSED: docker ps failed: {error}", file=sys.stderr)
        return 2
    found += published_refusals(ports.splitlines())
    print(f"  interface {interface}; allowlist {allowlist_path}: "
          f"{sorted(str(network) for network in allowed)}")
    if found:
        for line in found:
            print(f"EDGE_FIREWALL_POSTURE_REFUSED: {line}", file=sys.stderr)
        return 1
    print("EDGE_FIREWALL_POSTURE_OK")
    return 0


def expect_closed(host: str, timeout: float) -> int:
    opened = []
    for port in (80, 443):
        try:
            with socket.create_connection((host, port), timeout=timeout):
                opened.append(port)
        except OSError:
            pass
    if opened:
        print(
            f"EDGE_FIREWALL_POSTURE_REFUSED: {host} accepted TCP on {opened} from this "
            f"(non-allowlisted) vantage point",
            file=sys.stderr,
        )
        return 1
    print(f"EDGE_CLOSED_OK: {host} refused or dropped tcp/80 and tcp/443 from here")
    return 0


# --------------------------------------------------------------------------------------------
# Self-test
# --------------------------------------------------------------------------------------------

GOOD_V4 = """*filter
:INPUT ACCEPT [0:0]
:FORWARD DROP [0:0]
:DOCKER-USER - [0:0]
:RATAHQ-EDGE - [0:0]
-A INPUT -j RATAHQ-EDGE
-A FORWARD -j DOCKER-USER
-A FORWARD -j DOCKER-FORWARD
-A DOCKER-USER -j RATAHQ-EDGE
-A RATAHQ-EDGE ! -i eth0 -j RETURN
-A RATAHQ-EDGE -s 203.0.113.10/32 -p tcp -m conntrack --ctorigdstport 80 --ctdir ORIGINAL -m comment --comment "ratahq-edge allow" -j RETURN
-A RATAHQ-EDGE -p tcp -m conntrack --ctorigdstport 80 --ctdir ORIGINAL -m comment --comment "ratahq-edge deny" -j DROP
-A RATAHQ-EDGE -s 203.0.113.10/32 -p tcp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -m comment --comment "ratahq-edge allow" -j RETURN
-A RATAHQ-EDGE -p tcp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -m comment --comment "ratahq-edge deny" -j DROP
-A RATAHQ-EDGE -s 203.0.113.10/32 -p udp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -m comment --comment "ratahq-edge allow" -j RETURN
-A RATAHQ-EDGE -p udp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -m comment --comment "ratahq-edge deny" -j DROP
-A RATAHQ-EDGE -j RETURN
COMMIT
"""

GOOD_V6 = """*filter
:INPUT ACCEPT [0:0]
:RATAHQ-EDGE - [0:0]
-A INPUT -j RATAHQ-EDGE
-A RATAHQ-EDGE ! -i eth0 -j RETURN
-A RATAHQ-EDGE -p tcp -m conntrack --ctorigdstport 80 --ctdir ORIGINAL -j DROP
-A RATAHQ-EDGE -p tcp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -j DROP
-A RATAHQ-EDGE -p udp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -j DROP
-A RATAHQ-EDGE -j RETURN
COMMIT
"""


def self_test() -> int:
    exposed = [
        {"direction": "in", "protocol": "tcp", "port": "22", "source_ips": ["203.0.113.10/32"]},
        {"direction": "in", "protocol": "tcp", "port": "443", "source_ips": ["0.0.0.0/0", "::/0"]},
    ]
    clean = [
        {"direction": "in", "protocol": "tcp", "port": "22", "source_ips": ["203.0.113.10/32"]},
    ]
    failures: list[str] = []
    if not refusals(exposed):
        failures.append("a wildcard 443 rule must be refused")
    if refusals(clean):
        failures.append("admin-only SSH must be accepted")

    allowed, problems = parse_allowlist("203.0.113.10  # raya\n\n")
    if problems or len(allowed) != 1:
        failures.append(f"a single-address allowlist must parse: {problems}")
    if not parse_allowlist("0.0.0.0/0\n")[1] or not parse_allowlist("not-an-ip\n")[1]:
        failures.append("wildcard and malformed allowlist entries must be refused")

    good = host_family_refusals(4, GOOD_V4, allowed, "eth0") + host_family_refusals(6, GOOD_V6, allowed, "eth0")
    if good:
        failures.append(f"the rendered rule set must be accepted: {good}")
    cases = {
        "missing INPUT jump": (4, GOOD_V4.replace("-A INPUT -j RATAHQ-EDGE\n", "")),
        "INPUT jump not first": (4, GOOD_V4.replace("-A INPUT -j RATAHQ-EDGE\n", "-A INPUT -j ACCEPT\n-A INPUT -j RATAHQ-EDGE\n")),
        "missing DOCKER-USER jump": (4, GOOD_V4.replace("-A DOCKER-USER -j RATAHQ-EDGE\n", "")),
        "missing chain": (4, GOOD_V4.replace(":RATAHQ-EDGE - [0:0]\n", "")),
        "wrong interface": (4, GOOD_V4.replace("! -i eth0", "! -i eth1")),
        "unlisted source": (4, GOOD_V4.replace("-s 203.0.113.10/32 -p tcp -m conntrack --ctorigdstport 443", "-s 198.51.100.7/32 -p tcp -m conntrack --ctorigdstport 443")),
        "wildcard source": (4, GOOD_V4.replace("-s 203.0.113.10/32 -p udp", "-s 0.0.0.0/0 -p udp")),
        "no drop": (4, GOOD_V4.replace('-A RATAHQ-EDGE -p tcp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -m comment --comment "ratahq-edge deny" -j DROP\n', "")),
        "v6 no drop": (6, GOOD_V6.replace("-A RATAHQ-EDGE -p udp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -j DROP\n", "")),
    }
    for name, (family, save) in cases.items():
        if not host_family_refusals(family, save, allowed, "eth0"):
            failures.append(f"host posture must refuse: {name}")

    if published_refusals(["0.0.0.0:80->80/tcp, [::]:80->80/tcp, 0.0.0.0:443->443/tcp, 0.0.0.0:443->443/udp", "127.0.0.1:5432->5432/tcp", ""]):
        failures.append("edge ports and loopback bindings must be accepted")
    if not published_refusals(["0.0.0.0:9090->9090/tcp"]) or not published_refusals(["[::]:8890->8890/tcp"]):
        failures.append("a public non-edge published port must be refused")

    if failures:
        for failure in failures:
            print(f"SELF_TEST_FAILED: {failure}", file=sys.stderr)
        return 1
    print("SELF_TEST_OK")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--firewall", default="sabrang-development")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--host", action="store_true", help="check this host's iptables edge allowlist")
    parser.add_argument("--allowlist", default=DEFAULT_ALLOWLIST)
    parser.add_argument("--interface")
    parser.add_argument("--expect-closed", metavar="HOST")
    parser.add_argument("--timeout", type=float, default=5.0)
    args = parser.parse_args()

    if args.self_test:
        return self_test()
    if args.host:
        return host_check(args.allowlist, args.interface)
    if args.expect_closed:
        return expect_closed(args.expect_closed, args.timeout)

    try:
        raw = subprocess.check_output(
            ["hcloud", "firewall", "describe", args.firewall, "-o", "json"],
            text=True,
            stderr=subprocess.PIPE,
        )
    except FileNotFoundError:
        print("FIREWALL_POSTURE_REFUSED: the hcloud CLI is required", file=sys.stderr)
        return 2
    except subprocess.CalledProcessError as error:
        print(f"FIREWALL_POSTURE_REFUSED: {error.stderr.strip()}", file=sys.stderr)
        return 2

    rules = json.loads(raw).get("rules", [])
    found = refusals(rules)
    for rule in rules:
        if rule.get("direction") == "in":
            print(f"  in {rule.get('protocol')}/{rule.get('port')} {rule.get('source_ips')}")
    if found:
        for line in found:
            print(f"FIREWALL_POSTURE_REFUSED: {line}", file=sys.stderr)
        return 1
    print("FIREWALL_POSTURE_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
