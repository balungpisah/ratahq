#!/usr/bin/env python3
"""Refuse a CI runner that can see the application private network (T08).

Cloud public firewalls do not filter private-network traffic. A runner attached
to 10.42.1.0/24 could reach the application host at 10.42.1.20. Verification
must fail closed if that route exists, whichever provider runs the job.
"""

from __future__ import annotations

import argparse
import os
import socket
import subprocess
import sys

DEFAULT_APP_IP = "10.42.1.20"
DEFAULT_PREFIX = "10.42.1."
CONNECT_PORTS = (443, 5432)


def local_ipv4_addresses() -> list[str]:
    addrs: list[str] = []
    try:
        out = subprocess.check_output(
            ["ip", "-4", "-o", "addr", "show"],
            text=True,
            stderr=subprocess.DEVNULL,
        )
    except (FileNotFoundError, subprocess.CalledProcessError):
        try:
            out = subprocess.check_output(
                ["ifconfig"],
                text=True,
                stderr=subprocess.DEVNULL,
            )
        except (FileNotFoundError, subprocess.CalledProcessError):
            return addrs
        for token in out.split():
            if token.count(".") == 3 and not token.startswith("127."):
                candidate = token.split("/")[0]
                if all(part.isdigit() and int(part) <= 255 for part in candidate.split(".")):
                    addrs.append(candidate)
        return addrs
    for line in out.splitlines():
        parts = line.split()
        if "inet" not in parts:
            continue
        raw = parts[parts.index("inet") + 1]
        addrs.append(raw.split("/")[0])
    return addrs


def attached_to_application_network(addresses: list[str], prefix: str) -> bool:
    return any(addr.startswith(prefix) for addr in addresses)


def can_connect(ip: str, port: int, timeout: float) -> bool:
    try:
        with socket.create_connection((ip, port), timeout=timeout):
            return True
    except OSError:
        return False


def check(
    *,
    app_ip: str,
    prefix: str,
    addresses: list[str],
    timeout: float,
    probe_connect: bool,
) -> str:
    if attached_to_application_network(addresses, prefix):
        return "CI_ON_APPLICATION_NETWORK"
    if probe_connect:
        for port in CONNECT_PORTS:
            if can_connect(app_ip, port, timeout):
                return "CI_REACHED_APPLICATION_PRIVATE_IP"
    return "APPLICATION_NETWORK_UNREACHABLE"


def self_test() -> int:
    assert attached_to_application_network(["10.42.1.10"], DEFAULT_PREFIX)
    assert not attached_to_application_network(["192.168.1.10", "127.0.0.1"], DEFAULT_PREFIX)
    assert (
        check(
            app_ip=DEFAULT_APP_IP,
            prefix=DEFAULT_PREFIX,
            addresses=["10.42.1.10"],
            timeout=0.2,
            probe_connect=False,
        )
        == "CI_ON_APPLICATION_NETWORK"
    )
    assert (
        check(
            app_ip=DEFAULT_APP_IP,
            prefix=DEFAULT_PREFIX,
            addresses=["203.0.113.10"],
            timeout=0.2,
            probe_connect=False,
        )
        == "APPLICATION_NETWORK_UNREACHABLE"
    )
    print("SELF_TEST_OK")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    app_ip = os.environ.get("RATAHQ_APP_PRIVATE_IP", DEFAULT_APP_IP)
    prefix = os.environ.get("RATAHQ_APP_PRIVATE_PREFIX", DEFAULT_PREFIX)
    timeout = float(os.environ.get("RATAHQ_APP_PRIVATE_TIMEOUT", "2"))
    result = check(
        app_ip=app_ip,
        prefix=prefix,
        addresses=local_ipv4_addresses(),
        timeout=timeout,
        probe_connect=True,
    )
    print(result)
    return 0 if result == "APPLICATION_NETWORK_UNREACHABLE" else 1


if __name__ == "__main__":
    sys.exit(main())
