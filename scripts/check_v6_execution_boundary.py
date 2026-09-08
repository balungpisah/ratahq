#!/usr/bin/env python3
"""Static security-boundary checks for the provider-neutral v6 wire module."""

from __future__ import annotations

import re
from pathlib import Path

from _gate_common import repo_root


ROOT = repo_root()
SOURCE_PATH = (
    ROOT
    / "experiments"
    / "standing-propagation-oracle"
    / "src"
    / "successor_v6_execution.rs"
)
LIB_PATH = ROOT / "experiments" / "standing-propagation-oracle" / "src" / "lib.rs"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(f"V6_EXECUTION_BOUNDARY_REFUSED: {message}")


source = SOURCE_PATH.read_text(encoding="utf-8")
lib_source = LIB_PATH.read_text(encoding="utf-8")

require(
    lib_source.count("pub mod successor_v6_execution;") == 1,
    "library export is absent or duplicated",
)

for declaration in (
    "pub struct UnverifiedExecutionLease",
    "pub struct UnverifiedExecutionTerminal",
    "pub enum ExecutionTerminalState",
    "pub enum ExecutionBoundaryError",
):
    require(declaration in source, f"missing {declaration}")

for field in (
    "campaign_digest_sha256",
    "campaign_epoch",
    "lease_digest_sha256",
    "executor_measurement_sha256",
    "attestation_format",
    "attestation_evidence_sha256",
    "hpke_x25519_public_key_hex",
    "challenge_ed25519_public_key_hex",
    "issued_at_unix_seconds",
    "expires_at_unix_seconds",
    "job_identity_sha256",
):
    require(field in source, f"job identity omits {field}")

require(source.count("pub fn parse_bounded(") == 2, "only the two bounded parsers may decode")
require(source.count("pub fn canonical_bytes(") == 2, "both wrappers must expose canonical bytes")
require("#[serde(deny_unknown_fields)]" in source, "strict wire decoding is absent")
require("EXECUTION_LEASE_MAX_BYTES" in source, "lease byte cap is absent")
require("EXECUTION_TERMINAL_MAX_BYTES" in source, "terminal byte cap is absent")
require("self.campaign_epoch != 0" in source, "zero campaign epochs are not refused")
require(
    "self.hpke_x25519_public_key_hex != self.challenge_ed25519_public_key_hex" in source,
    "public-key role reuse is not refused",
)
require(
    "self.issued_at_unix_seconds < self.expires_at_unix_seconds" in source,
    "invalid validity intervals are not refused",
)

lower_source = source.lower()
for forbidden in ("seed", "master_seed", "match_seed", "secret"):
    require(forbidden not in lower_source, f"forbidden private-material token: {forbidden}")

for forbidden_pattern, reason in (
    (r"\bpub\s+fn\s+(?:new|new_unchecked|from_parts|from_raw)\b", "public constructor"),
    (r"\bpub\s+trait\b", "caller-implemented authority trait"),
    (r"\bpub\s+(?:struct|enum|type)\s+Verified\w*", "verified public type"),
    (r"\bpub\s+fn\s+verify\w*", "verification-claiming public method"),
    (r"\b(?:std::net|TcpStream|UdpSocket|UnixStream|reqwest|hyper)::?", "network transport"),
    (r"\b(?:std::process::Command|tokio::process|async_process)\b", "local process execution"),
    (r"\b(?:std::fs|File|OpenOptions|read_to_string|write_all)\b", "local file authority"),
    (r"\b(?:SigningKey|Signer|sign\s*\()", "terminal signing"),
):
    require(re.search(forbidden_pattern, source) is None, f"module contains {reason}")

for wrapper in ("UnverifiedExecutionLease", "UnverifiedExecutionTerminal"):
    match = re.search(rf"pub struct {wrapper}\s*\{{(?P<body>.*?)\n\}}", source, re.DOTALL)
    require(match is not None, f"cannot inspect {wrapper}")
    require(
        re.search(r"^\s*pub(?:\([^)]*\))?\s+\w+\s*:", match.group("body"), re.MULTILINE)
        is None,
        f"{wrapper} exposes unchecked public fields",
    )

print("V6_EXECUTION_BOUNDARY_OK")
