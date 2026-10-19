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
DOCKER-USER (and DOCKER-USER first in FORWARD), and its rules are exactly the shapes the apply
script generates: the exemption for every interface except the public one (the `--interface`
given, else the IPv4 default-route interface), then per edge port the allow rules for allowlisted
sources and one DROP, then the final RETURN. Any other rule in the chain, however harmless it
looks, is refused: a single `-j RETURN` or `-j ACCEPT` ahead of a DROP reopens the edge. It also
refuses any other Docker port published on a non-loopback address, since nothing filters it.

Edge policy. `--host` checks the policy named by `--policy`, else RATAHQ_EDGE_POLICY in the
environment, else the last `RATAHQ_EDGE_POLICY=` line of /etc/ratahq/edge-firewall.env (the same
file and rules apply-edge-firewall.sh uses), else `allowlist`. Under `open` (owner decision of
2026-09-24: the edge answers the internet and authentication is the boundary) it refuses any
RATAHQ-EDGE chain or any jump to it in either family, since a half-removed allowlist is neither
policy, still refuses any other Docker port published on a public address, and prints
`EDGE_FIREWALL_POSTURE_OK policy=open`. The allowlist file is not read under `open`.

External probes, run from a machine off the host. Give every public address of the host, IPv4
and IPv6: the two families are filtered by different hooks. A probe that cannot be attempted (no
route, e.g. no IPv6 on the vantage point) is inconclusive and exits 2, never a pass.
  `--expect-closed HOST [HOST ...]` (allowlist policy; run from a machine NOT on the allowlist).
  Refuses (exit 1) if any HOST accepts a TCP connection on 80 or 443; prints EDGE_CLOSED_OK.
  It is not meaningful under the open policy, where the edge is expected to answer.
  `--expect-open HOST [HOST ...]` (open policy; run from any machine). Refuses (exit 1) unless
  every HOST accepts a TCP connection on 443; prints EDGE_OPEN_OK.

Usage:
  python3 scripts/development/check-firewall-posture.py --self-test
  python3 scripts/development/check-firewall-posture.py --firewall sabrang-development
  sudo python3 scripts/development/check-firewall-posture.py --host [--policy open|allowlist] \\
      [--allowlist /etc/ratahq/edge-allowlist] [--interface eth0]
  python3 scripts/development/check-firewall-posture.py --expect-closed 154.26.135.242 \\
      2407:3640:2268:1319::1
  python3 scripts/development/check-firewall-posture.py --expect-open 154.26.135.242 \\
      2407:3640:2268:1319::1
"""

from __future__ import annotations

import argparse
import contextlib
import errno
import io
import ipaddress
import json
import os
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
POLICY_ENV_FILE = "/etc/ratahq/edge-firewall.env"
POLICIES = ("open", "allowlist")
# Shortest prefix an allowlist entry may have (same as apply-edge-firewall.sh). Shorter ones are
# refused: 0.0.0.0/1 plus 128.0.0.0/1 is the whole internet without ever writing /0.
MIN_PREFIX = {4: 8, 6: 32}
ALLOW_COMMENT = "ratahq-edge allow"
DENY_COMMENT = "ratahq-edge deny"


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
    """Same rules as apply-edge-firewall.sh: exact networks; no wildcard, no prefix shorter than
    MIN_PREFIX, no loopback, link-local or multicast."""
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
        if network.prefixlen < MIN_PREFIX[network.version]:
            problems.append(
                f"allowlist line {number}: {line!r} is wider than "
                f"/{MIN_PREFIX[network.version]} (IPv{network.version})"
            )
            continue
        if network.is_loopback or network.is_link_local or network.is_multicast:
            problems.append(f"allowlist line {number}: {line!r} is not a consumer source address")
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

    # The chain must be exactly what apply-edge-firewall.sh renders, in order. Every rule that is
    # not one of those shapes is refused, whatever it matches: one `-j RETURN` or `-j ACCEPT`
    # ahead of a DROP reopens the edge.
    rules = chain_rules(save, CHAIN)
    exemption = ["!", "-i", interface, "-j", "RETURN"]
    if rules and rules[0] == exemption:
        rules = rules[1:]
    else:
        seen = " ".join(rules[0]) if rules else "nothing"
        found.append(
            f"{tool}: {CHAIN} does not begin by exempting every interface except {interface} "
            f"(the public interface); found {seen!r}"
        )
    for protocol, port in EDGE_PORTS:
        while rules and (source := allowed_source(rules[0], protocol, port)) is not None:
            if source is False or source not in allowed:
                found.append(
                    f"{tool}: {protocol}/{port} admits {rules[0][1]}, which is not on the allowlist"
                )
            rules = rules[1:]
        deny = edge_rule(protocol, port, DENY_COMMENT, "DROP")
        if rules and rules[0] == deny:
            rules = rules[1:]
            continue
        found.append(f"{tool}: {protocol}/{port} never reaches a DROP for unlisted sources")
        if deny in rules:
            # Report what stands between the allow rules and this port's DROP, then carry on.
            index = rules.index(deny)
            found += [f"{tool}: {CHAIN} has an unexpected rule {' '.join(t)!r}" for t in rules[:index]]
            rules = rules[index + 1 :]
    if rules and rules[0] == ["-j", "RETURN"]:
        rules = rules[1:]
    else:
        found.append(f"{tool}: {CHAIN} does not end with the final RETURN")
    found += [f"{tool}: {CHAIN} has an unexpected rule {' '.join(t)!r}" for t in rules]
    return found


def edge_rule(protocol: str, port: str, comment: str, target: str) -> list[str]:
    """One edge-port rule as iptables-save prints what apply-edge-firewall.sh renders."""
    return [
        "-p", protocol, "-m", "conntrack", "--ctorigdstport", port, "--ctdir", "ORIGINAL",
        "-m", "comment", "--comment", comment, "-j", target,
    ]


def allowed_source(tokens: list[str], protocol: str, port: str):
    """The source network of an exact allow rule for this port; False for an allow rule whose
    source does not parse; None when the rule is not an allow rule for this port at all."""
    if len(tokens) < 2 or tokens[0] != "-s":
        return None
    if tokens[2:] != edge_rule(protocol, port, ALLOW_COMMENT, "RETURN"):
        return None
    try:
        return ipaddress.ip_network(tokens[1], strict=True)
    except ValueError:
        return False


PUBLISHED = re.compile(
    r"^(?P<host>\[?[0-9a-fA-F.:]*\]?):(?P<port>\d+)(?:-(?P<end>\d+))?"
    r"->\d+(?:-\d+)?/(?P<proto>tcp|udp|sctp)$"
)


def published_refusals(ports_lines: list[str]) -> list[str]:
    """Docker `{{.Ports}}` strings; any non-loopback binding other than the edge is unfiltered."""
    found = []
    for line in ports_lines:
        for item in (part.strip() for part in line.split(",")):
            if "->" not in item:
                continue  # exposed but not published, e.g. "8890/tcp" or "9000-9001/tcp"
            match = PUBLISHED.match(item)
            if not match:
                found.append(f"docker publishes {item!r} in a form this check does not understand")
                continue
            host = match["host"].strip("[]")
            if host and ipaddress.ip_address(host).is_loopback:
                continue
            start = int(match["port"])
            end = int(match["end"] or start)
            if any((match["proto"], str(port)) not in EDGE_PORTS for port in range(start, end + 1)):
                found.append(f"docker publishes {item}, which the edge allowlist does not filter")
    return found


def policy_from_env_text(text: str) -> str | None:
    """RATAHQ_EDGE_POLICY as apply-edge-firewall.sh reads it: the last assignment line wins,
    surrounding whitespace and one pair of quotes are stripped, and an empty value is unset."""
    value = None
    for line in text.splitlines():
        if re.match(r"^\s*RATAHQ_EDGE_POLICY=", line):
            value = line.split("=", 1)[1].strip()
            if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
                value = value[1:-1]
    return value or None


def open_family_refusals(family: int, save: str) -> list[str]:
    """Under the open policy nothing of the allowlist may be left: no chain, no jump to it."""
    tool = "iptables" if family == 4 else "ip6tables"
    found: list[str] = []
    if chain_exists(save, CHAIN):
        found.append(f"{tool}: chain {CHAIN} still exists under the open policy; run apply-edge-firewall.sh")
    for line in save.splitlines():
        if not line.startswith("-A "):
            continue
        tokens = shlex.split(line)
        if any(tokens[i] in ("-j", "-g") and tokens[i + 1] == CHAIN for i in range(len(tokens) - 1)):
            found.append(f"{tool}: {tokens[1]} still jumps to {CHAIN} under the open policy")
    return found


def host_findings(policy: str, saves: dict, allowed: set, interface: str, ports_lines: list[str]) -> list[str]:
    """Every refusal for one host snapshot: `saves` maps family (4, 6) to iptables-save output."""
    found: list[str] = []
    for family in (4, 6):
        if policy == "open":
            found += open_family_refusals(family, saves[family])
        else:
            found += host_family_refusals(family, saves[family], allowed, interface)
    return found + published_refusals(ports_lines)


def default_interface() -> str | None:
    try:
        output = subprocess.check_output(["ip", "-4", "route", "show", "default"], text=True)
    except (OSError, subprocess.CalledProcessError):
        return None
    tokens = output.split()
    return tokens[tokens.index("dev") + 1] if "dev" in tokens[:-1] else None


def resolve_policy(cli_policy: str | None) -> tuple[str, str] | None:
    """(policy, source) with the precedence of apply-edge-firewall.sh; None if unreadable."""
    if cli_policy:
        return cli_policy, "--policy"
    if os.environ.get("RATAHQ_EDGE_POLICY"):
        return os.environ["RATAHQ_EDGE_POLICY"], "environment"
    try:
        with open(POLICY_ENV_FILE, encoding="utf-8") as stream:
            value = policy_from_env_text(stream.read())
    except FileNotFoundError:
        value = None
    except OSError as error:
        print(f"EDGE_FIREWALL_POSTURE_REFUSED: cannot read {POLICY_ENV_FILE}: {error}", file=sys.stderr)
        return None
    if value:
        return value, POLICY_ENV_FILE
    return "allowlist", "default"


def host_check(allowlist_path: str, interface: str | None, cli_policy: str | None) -> int:
    resolved = resolve_policy(cli_policy)
    if resolved is None:
        return 2
    policy, source = resolved
    if policy not in POLICIES:
        print(f"EDGE_FIREWALL_POSTURE_REFUSED: RATAHQ_EDGE_POLICY={policy!r} (from {source}) is "
              f"neither open nor allowlist", file=sys.stderr)
        return 2
    allowed: set = set()
    problems: list[str] = []
    if policy == "allowlist":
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
    saves = {}
    for family, tool in ((4, "iptables-save"), (6, "ip6tables-save")):
        try:
            saves[family] = subprocess.check_output([tool, "-t", "filter"], text=True, stderr=subprocess.PIPE)
        except (OSError, subprocess.CalledProcessError) as error:
            print(f"EDGE_FIREWALL_POSTURE_REFUSED: {tool} failed (root required): {error}", file=sys.stderr)
            return 2
    try:
        ports = subprocess.check_output(["docker", "ps", "--format", "{{.Ports}}"], text=True)
    except (OSError, subprocess.CalledProcessError) as error:
        print(f"EDGE_FIREWALL_POSTURE_REFUSED: docker ps failed: {error}", file=sys.stderr)
        return 2
    found = problems + host_findings(policy, saves, allowed, interface or "", ports.splitlines())
    if policy == "open":
        print(f"  policy open (from {source}): no {CHAIN} chain or jump may exist")
    else:
        print(f"  policy allowlist (from {source}); interface {interface}; allowlist {allowlist_path}: "
              f"{sorted(str(network) for network in allowed)}")
    if found:
        for line in found:
            print(f"EDGE_FIREWALL_POSTURE_REFUSED: {line}", file=sys.stderr)
        return 1
    print(f"EDGE_FIREWALL_POSTURE_OK policy={policy}")
    return 0


# A connect failing with one of these never reached the host: it proves nothing about the edge.
UNTESTED_ERRNOS = {errno.ENETUNREACH, errno.EHOSTUNREACH, errno.EADDRNOTAVAIL, errno.EAFNOSUPPORT}


def expect_closed(hosts: list[str], timeout: float) -> int:
    opened: list[str] = []
    untested: list[str] = []
    for host in hosts:
        for port in (80, 443):
            target = f"[{host}]:{port}" if ":" in host else f"{host}:{port}"
            try:
                with socket.create_connection((host, port), timeout=timeout):
                    opened.append(target)
            except socket.gaierror as error:
                untested.append(f"{target} ({error})")
            except OSError as error:
                if error.errno in UNTESTED_ERRNOS:
                    untested.append(f"{target} ({error.strerror or error})")
    if opened:
        print(
            f"EDGE_FIREWALL_POSTURE_REFUSED: accepted TCP on {opened} from this "
            f"(non-allowlisted) vantage point",
            file=sys.stderr,
        )
        return 1
    if untested:
        print(
            f"EDGE_FIREWALL_POSTURE_INCONCLUSIVE: could not probe {untested} from here (no route); "
            f"use a vantage point with that address family",
            file=sys.stderr,
        )
        return 2
    print(f"EDGE_CLOSED_OK: {' '.join(hosts)} refused or dropped tcp/80 and tcp/443 from here")
    return 0


def expect_open(hosts: list[str], timeout: float, port: int = 443) -> int:
    """Open policy: every HOST must accept TCP on `port` (443) from this vantage point."""
    closed: list[str] = []
    untested: list[str] = []
    for host in hosts:
        target = f"[{host}]:{port}" if ":" in host else f"{host}:{port}"
        try:
            with socket.create_connection((host, port), timeout=timeout):
                pass
        except socket.gaierror as error:
            untested.append(f"{target} ({error})")
        except OSError as error:
            if error.errno in UNTESTED_ERRNOS:
                untested.append(f"{target} ({error.strerror or error})")
            else:
                closed.append(f"{target} ({error.strerror or error or 'timed out'})")
    if closed:
        print(
            f"EDGE_FIREWALL_POSTURE_REFUSED: tcp/{port} did not accept a connection on {closed} "
            f"from here; the open policy expects every address to answer",
            file=sys.stderr,
        )
        return 1
    if untested:
        print(
            f"EDGE_FIREWALL_POSTURE_INCONCLUSIVE: could not probe {untested} from here (no route); "
            f"use a vantage point with that address family",
            file=sys.stderr,
        )
        return 2
    print(f"EDGE_OPEN_OK: {' '.join(hosts)} accepted tcp/{port} from here")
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
-A RATAHQ-EDGE -s 2001:db8:10::/48 -p tcp -m conntrack --ctorigdstport 80 --ctdir ORIGINAL -m comment --comment "ratahq-edge allow" -j RETURN
-A RATAHQ-EDGE -p tcp -m conntrack --ctorigdstport 80 --ctdir ORIGINAL -m comment --comment "ratahq-edge deny" -j DROP
-A RATAHQ-EDGE -p tcp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -m comment --comment "ratahq-edge deny" -j DROP
-A RATAHQ-EDGE -p udp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -m comment --comment "ratahq-edge deny" -j DROP
-A RATAHQ-EDGE -j RETURN
COMMIT
"""


# The Docker plumbing with the allowlist removed: what the open policy leaves behind.
OPEN_V4 = """*filter
:INPUT ACCEPT [0:0]
:FORWARD DROP [0:0]
:DOCKER-USER - [0:0]
-A FORWARD -j DOCKER-USER
-A FORWARD -j DOCKER-FORWARD
-A DOCKER-USER -j RETURN
COMMIT
"""

OPEN_V6 = """*filter
:INPUT ACCEPT [0:0]
:DOCKER-USER - [0:0]
-A FORWARD -j DOCKER-USER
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

    allowed, problems = parse_allowlist("203.0.113.10  # site-a\n\n2001:db8:10::/48\n")
    if problems or len(allowed) != 2:
        failures.append(f"an address and a /48 allowlist must parse: {problems}")
    if not parse_allowlist("0.0.0.0/0\n")[1] or not parse_allowlist("not-an-ip\n")[1]:
        failures.append("wildcard and malformed allowlist entries must be refused")
    for entry in ("::/0", "0.0.0.0/1", "128.0.0.0/1", "10.0.0.0/7", "2000::/3", "2001:db8::/31",
                  "127.0.0.1", "::1", "169.254.1.0/24", "fe80::/64", "224.0.0.1", "ff02::1"):
        if not parse_allowlist(f"{entry}\n")[1]:
            failures.append(f"allowlist entry {entry} must be refused")
    for entry in ("10.0.0.0/8", "2001:db8::/32", "198.51.100.7", "2407:3640:2268:1319::1"):
        if parse_allowlist(f"{entry}\n")[1]:
            failures.append(f"allowlist entry {entry} must be accepted")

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
        "v6 no drop": (6, GOOD_V6.replace('-A RATAHQ-EDGE -p udp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -m comment --comment "ratahq-edge deny" -j DROP\n', "")),
    }
    exempt = "-A RATAHQ-EDGE ! -i eth0 -j RETURN\n"
    blanket_return = exempt + "-A RATAHQ-EDGE -j RETURN\n"
    multiport_accept = exempt + "-A RATAHQ-EDGE -p tcp -m multiport --dports 80,443 -j ACCEPT\n"
    deny_443 = '-A RATAHQ-EDGE -p tcp -m conntrack --ctorigdstport 443 --ctdir ORIGINAL -m comment --comment "ratahq-edge deny" -j DROP\n'
    cases.update({
        "blanket RETURN after the exemption": (4, GOOD_V4.replace(exempt, blanket_return)),
        "multiport ACCEPT after the exemption": (4, GOOD_V4.replace(exempt, multiport_accept)),
        "v6 blanket RETURN after the exemption": (6, GOOD_V6.replace(exempt, blanket_return)),
        "v6 multiport ACCEPT after the exemption": (6, GOOD_V6.replace(exempt, multiport_accept)),
        "ACCEPT between allow and drop": (4, GOOD_V4.replace(deny_443, "-A RATAHQ-EDGE -s 198.51.100.0/24 -j ACCEPT\n" + deny_443)),
        "allow rule without ORIGINAL direction": (4, GOOD_V4.replace("-s 203.0.113.10/32 -p tcp -m conntrack --ctorigdstport 80 --ctdir ORIGINAL", "-s 203.0.113.10/32 -p tcp -m conntrack --ctorigdstport 80")),
        "rule after the final RETURN": (4, GOOD_V4.replace("-A RATAHQ-EDGE -j RETURN\nCOMMIT", "-A RATAHQ-EDGE -j RETURN\n-A RATAHQ-EDGE -j ACCEPT\nCOMMIT")),
        "missing final RETURN": (4, GOOD_V4.replace("-A RATAHQ-EDGE -j RETURN\nCOMMIT", "COMMIT")),
        "v6 missing INPUT jump": (6, GOOD_V6.replace("-A INPUT -j RATAHQ-EDGE\n", "")),
        "v6 INPUT jump not first": (6, GOOD_V6.replace("-A INPUT -j RATAHQ-EDGE\n", "-A INPUT -p tcp --dport 443 -j ACCEPT\n-A INPUT -j RATAHQ-EDGE\n")),
        "DOCKER-USER jump not first": (4, GOOD_V4.replace("-A DOCKER-USER -j RATAHQ-EDGE\n", "-A DOCKER-USER -j RETURN\n-A DOCKER-USER -j RATAHQ-EDGE\n")),
        "FORWARD does not start with DOCKER-USER": (4, GOOD_V4.replace("-A FORWARD -j DOCKER-USER\n", "-A FORWARD -j ACCEPT\n-A FORWARD -j DOCKER-USER\n")),
        "missing DOCKER-USER chain": (4, GOOD_V4.replace(":DOCKER-USER - [0:0]\n", "").replace("-A DOCKER-USER -j RATAHQ-EDGE\n", "")),
    })
    for name, (family, save) in cases.items():
        if save in (GOOD_V4, GOOD_V6):
            failures.append(f"self-test case did not alter the fixture: {name}")
        elif not host_family_refusals(family, save, allowed, "eth0"):
            failures.append(f"host posture must refuse: {name}")
    # The chain filters eth0; checked against a default-route interface of eth1 it is refused.
    if not host_family_refusals(4, GOOD_V4, allowed, "eth1"):
        failures.append("host posture must refuse a chain that filters another interface")

    if published_refusals(["0.0.0.0:80->80/tcp, [::]:80->80/tcp, 0.0.0.0:443->443/tcp, 0.0.0.0:443->443/udp", "127.0.0.1:5432->5432/tcp", ""]):
        failures.append("edge ports and loopback bindings must be accepted")
    if not published_refusals(["0.0.0.0:9090->9090/tcp"]) or not published_refusals(["[::]:8890->8890/tcp"]):
        failures.append("a public non-edge published port must be refused")
    for ranged in ("0.0.0.0:8000-8001->8000-8001/tcp", "[::]:442-443->442-443/tcp",
                   ":::9000-9001->9000-9001/udp", "0.0.0.0:weird->80/tcp"):
        if not published_refusals([ranged]):
            failures.append(f"a public port range or unparsable publish must be refused: {ranged}")
    if published_refusals(["127.0.0.1:8000-8001->8000-8001/tcp", "8890/tcp, 9000-9001/tcp"]):
        failures.append("loopback ranges and exposed-only ports must be accepted")

    # Open policy: nothing of the allowlist may be left, and no other public port may be published.
    edge_ports = ["0.0.0.0:80->80/tcp, [::]:80->80/tcp, 0.0.0.0:443->443/tcp, [::]:443->443/tcp, 0.0.0.0:443->443/udp", "127.0.0.1:5432->5432/tcp"]
    open_clean = {4: OPEN_V4, 6: OPEN_V6}
    if host_findings("open", open_clean, set(), "", edge_ports):
        failures.append(f"open policy must accept a host with no {CHAIN}: {host_findings('open', open_clean, set(), '', edge_ports)}")
    if not host_findings("allowlist", open_clean, allowed, "eth0", edge_ports):
        failures.append("allowlist policy must refuse a host with no chain")
    if host_findings("allowlist", {4: GOOD_V4, 6: GOOD_V6}, allowed, "eth0", edge_ports):
        failures.append("allowlist policy must accept the rendered rule set")
    if not host_findings("open", {4: GOOD_V4, 6: GOOD_V6}, set(), "", edge_ports):
        failures.append("open policy must refuse a full allowlist install")
    open_cases = {
        "leftover v4 INPUT hook and chain": {4: OPEN_V4.replace(":INPUT ACCEPT [0:0]\n", ":INPUT ACCEPT [0:0]\n:RATAHQ-EDGE - [0:0]\n-A INPUT -j RATAHQ-EDGE\n"), 6: OPEN_V6},
        "leftover v4 DOCKER-USER hook": {4: OPEN_V4.replace("-A DOCKER-USER -j RETURN\n", "-A DOCKER-USER -j RATAHQ-EDGE\n-A DOCKER-USER -j RETURN\n"), 6: OPEN_V6},
        "leftover v4 goto hook": {4: OPEN_V4.replace("-A DOCKER-USER -j RETURN\n", "-A DOCKER-USER -g RATAHQ-EDGE\n"), 6: OPEN_V6},
        "leftover v6 chain without hook": {4: OPEN_V4, 6: OPEN_V6.replace(":INPUT ACCEPT [0:0]\n", ":INPUT ACCEPT [0:0]\n:RATAHQ-EDGE - [0:0]\n")},
        "leftover v6 INPUT hook": {4: OPEN_V4, 6: OPEN_V6.replace("COMMIT", "-A INPUT -p tcp -j RATAHQ-EDGE\nCOMMIT")},
    }
    for name, saves in open_cases.items():
        if saves[4] == OPEN_V4 and saves[6] == OPEN_V6:
            failures.append(f"self-test case did not alter the fixture: open {name}")
        elif not host_findings("open", saves, set(), "", edge_ports):
            failures.append(f"open policy must refuse: {name}")
    if not host_findings("open", open_clean, set(), "", edge_ports + ["0.0.0.0:9090->9090/tcp"]):
        failures.append("open policy must refuse an extra public docker port")
    if not host_findings("open", open_clean, set(), "", ["[::]:8890->8890/tcp"]):
        failures.append("open policy must refuse an extra public IPv6 docker port")

    env_cases = {
        "": None, "# nothing\n": None, "RATAHQ_EDGE_POLICY=open\n": "open",
        "RATAHQ_EDGE_INTERFACE=eth0\n  RATAHQ_EDGE_POLICY = x\nRATAHQ_EDGE_POLICY=\"open\"\n": "open",
        "RATAHQ_EDGE_POLICY=open\nRATAHQ_EDGE_POLICY='allowlist'\n": "allowlist",
        "RATAHQ_EDGE_POLICY=\n": None, "#RATAHQ_EDGE_POLICY=open\n": None,
        "RATAHQ_EDGE_POLICY=open # opened\n": "open # opened",
    }
    for text, want in env_cases.items():
        if policy_from_env_text(text) != want:
            failures.append(f"env file {text!r} must give policy {want!r}, got {policy_from_env_text(text)!r}")

    # --expect-open against a local listener (open) and a port nothing listens on (closed).
    quiet = io.StringIO()
    with contextlib.redirect_stdout(quiet), contextlib.redirect_stderr(quiet):
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            listener.listen(4)
            port = listener.getsockname()[1]
            accepted = expect_open(["127.0.0.1"], 2.0, port)
        refused = expect_open(["127.0.0.1"], 2.0, port)
    if accepted != 0:
        failures.append(f"--expect-open must pass when the port accepts (exit {accepted})")
    if refused != 1:
        failures.append(f"--expect-open must refuse when the port does not accept (exit {refused})")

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
    parser.add_argument("--host", action="store_true", help="check this host's iptables edge policy")
    parser.add_argument("--policy", choices=POLICIES,
                        help=f"edge policy to check (default: RATAHQ_EDGE_POLICY, then {POLICY_ENV_FILE}, then allowlist)")
    parser.add_argument("--allowlist", default=DEFAULT_ALLOWLIST)
    parser.add_argument("--interface")
    parser.add_argument("--expect-closed", metavar="HOST", nargs="+",
                        help="allowlist policy: every public address of the host, IPv4 and IPv6")
    parser.add_argument("--expect-open", metavar="HOST", nargs="+",
                        help="open policy: every public address of the host, IPv4 and IPv6")
    parser.add_argument("--timeout", type=float, default=5.0)
    args = parser.parse_args()

    if args.self_test:
        return self_test()
    if args.host:
        return host_check(args.allowlist, args.interface, args.policy)
    if args.expect_closed:
        return expect_closed(args.expect_closed, args.timeout)
    if args.expect_open:
        return expect_open(args.expect_open, args.timeout)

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
