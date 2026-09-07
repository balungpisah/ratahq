#!/usr/bin/env python3
"""Refuse a Hetzner firewall that exposes the application edge to the public internet.

Four documents state the development edge answers only on the private cloud network:
`deploy/hetzner/README.md`, `deploy/development/README.md`,
`deploy/development/consumer-host-setup.md` and the `deploy/development/Caddyfile` header.
`deploy/hetzner/main.tf` declares exactly one inbound rule, SSH from `admin_cidrs`.

On 2026-09-07 the live `sabrang-development` firewall carried three further rules opening
tcp/80, tcp/443 and udp/443 to `0.0.0.0/0` and `::/0`. RataHQ answered `/readyz` to a probe
from an unrelated mobile network, and the retired `/api/v1/trust/operations` route answered
401 rather than being absent. Terraform state knew nothing about those rules, so `tofu apply`
would have deleted them and taken the edge down instead of reporting the drift.

Nothing in the repository could have caught that. This check reads the live firewall and
fails closed when any inbound rule admits a wildcard source, or opens a port the deployment
contract does not declare.

Usage:
  python3 scripts/development/check-firewall-posture.py --self-test
  python3 scripts/development/check-firewall-posture.py --firewall sabrang-development
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys

WILDCARD_SOURCES = {"0.0.0.0/0", "::/0"}
# The only inbound port the deployment contract declares. The application edge is reached
# over the private network (10.42.1.20), which a public firewall does not filter at all.
ALLOWED_PORTS = {"22"}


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


def self_test() -> int:
    exposed = [
        {"direction": "in", "protocol": "tcp", "port": "22", "source_ips": ["187.15.101.209/32"]},
        {"direction": "in", "protocol": "tcp", "port": "443", "source_ips": ["0.0.0.0/0", "::/0"]},
    ]
    clean = [
        {"direction": "in", "protocol": "tcp", "port": "22", "source_ips": ["187.15.101.209/32"]},
    ]
    if not refusals(exposed):
        print("SELF_TEST_FAILED: a wildcard 443 rule must be refused", file=sys.stderr)
        return 1
    if refusals(clean):
        print("SELF_TEST_FAILED: admin-only SSH must be accepted", file=sys.stderr)
        return 1
    print("SELF_TEST_OK")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--firewall", default="sabrang-development")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()

    if args.self_test:
        return self_test()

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
