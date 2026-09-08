#!/usr/bin/env python3
"""Static checks for the v6 external trust-anchor candidate boundary."""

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
    / "successor_v6_trust_anchor.rs"
)
LIB_PATH = ROOT / "experiments" / "standing-propagation-oracle" / "src" / "lib.rs"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(f"V6_TRUST_ANCHOR_BOUNDARY_REFUSED: {message}")


source = SOURCE_PATH.read_text(encoding="utf-8")
lib_source = LIB_PATH.read_text(encoding="utf-8")

require(
    lib_source.count("pub mod successor_v6_trust_anchor;") == 1,
    "library export is absent or duplicated",
)

for declaration in (
    "pub struct UnverifiedTrustAnchorCandidate",
    "pub struct DeclaredTrustAnchorParticipant",
    "pub struct DeclaredTrustAnchorExecutor",
    "pub enum AdministrativeIndependenceStatus",
    "UnverifiedSelfAssertion",
    "pub enum TrustAnchorCandidateError",
):
    require(declaration in source, f"missing {declaration}")

for field in (
    "campaign_epoch",
    "ceremony_digest_sha256",
    "policy_digest_sha256",
    "approver",
    "custodian",
    "executor",
    "witnesses",
    "witness_quorum",
    "organization_id",
    "https_endpoint_dns_host",
    "https_endpoint_port",
    "tls_spki_sha256",
    "ed25519_verification_key_hex",
    "attestation_format",
    "attestation_root_sha256",
    "attestation_policy_sha256",
    "frozen_measurement_sha256",
    "payload_sha256",
    "signature_hex",
):
    require(field in source, f"candidate topology omits {field}")

require(
    source.count("pub fn parse_bounded(") == 1,
    "exactly one bounded public parser is required",
)
require(
    "TRUST_ANCHOR_CANDIDATE_MAX_BYTES" in source,
    "candidate byte cap is absent",
)
require(
    "TRUST_ANCHOR_MAX_WITNESSES" in source,
    "witness count cap is absent",
)
require(
    source.count("#[serde(deny_unknown_fields)]") >= 5,
    "strict nested wire decoding is absent",
)
require("if bytes != canonical" in source, "exact canonical-byte check is absent")
require("self.campaign_epoch == 0" in source, "zero campaign epochs are not refused")
require("self.witnesses.len() < 3" in source, "three-witness minimum is absent")
require("self.witness_quorum < 2" in source, "two-witness quorum minimum is absent")
require("self.witness_quorum > self.witnesses.len()" in source, "quorum upper bound is absent")
require(".windows(2)" in source, "canonical witness ordering is absent")
require(source.count("all_unique(") >= 4, "declared independence shape is incomplete")
require("proofs.len() != participants.len()" in source, "complete proof set is not enforced")
require("proof.role != role.as_str()" in source, "proof role binding is absent")
require(
    "proof.organization_id != participant.organization_id" in source,
    "proof organization binding is absent",
)
require("verify_strict(" in source, "strict Ed25519 proof checking is absent")
require("TRUST_ANCHOR_PAYLOAD_DIGEST_DOMAIN" in source, "payload digest domain is absent")
require("TRUST_ANCHOR_PROOF_DOMAIN" in source, "proof domain is absent")

for wrapper in (
    "UnverifiedTrustAnchorCandidate",
    "DeclaredTrustAnchorParticipant",
    "DeclaredTrustAnchorExecutor",
):
    match = re.search(rf"pub struct {wrapper}\s*\{{(?P<body>.*?)\n\}}", source, re.DOTALL)
    require(match is not None, f"cannot inspect {wrapper}")
    require(
        re.search(r"(?m)^\s*pub(?:\([^)]*\))?\s+\w+\s*:", match.group("body"))
        is None,
        f"{wrapper} exposes unchecked public fields",
    )

for public_type in (
    "DeclaredTrustAnchorParticipant",
    "DeclaredTrustAnchorExecutor",
    "UnverifiedTrustAnchorCandidate",
):
    preceding = source[: source.index(f"pub struct {public_type}")]
    derive = preceding[preceding.rfind("#[derive(") :]
    require("Deserialize" not in derive, f"{public_type} derives Deserialize")

status = re.search(
    r"pub enum AdministrativeIndependenceStatus\s*\{(?P<body>.*?)\n\}",
    source,
    re.DOTALL,
)
require(status is not None, "cannot inspect independence status")
require(
    status.group("body").strip() == "UnverifiedSelfAssertion,",
    "independence status contains an authority-claiming alternative",
)
require(
    "impl From<UnverifiedTrustAnchorCandidate" not in source,
    "candidate has a conversion escape",
)

lower_source = source.lower()
for forbidden in ("master_seed", "match_seed", "plaintext_seed", "secret_key"):
    require(forbidden not in lower_source, f"forbidden sensitive-material token: {forbidden}")

for forbidden_pattern, reason in (
    (r"\bSigningKey\b", "production signer key"),
    (r"\bSigner\b", "production signing capability"),
    (r"\bsign\s*\(", "production signing operation"),
    (r"\b(?:std::fs|File|OpenOptions|read_to_string|write_all)\b", "filesystem access"),
    (r"\b(?:std::net|TcpStream|UdpSocket|UnixStream|reqwest|hyper)\b", "network transport"),
    (r"\b(?:std::process::Command|tokio::process|async_process)\b", "process execution"),
    (r"\bpub\s+fn\s+(?:new|new_unchecked|from_parts|from_raw)\b", "public constructor"),
    (r"\bpub\s+trait\b", "caller-implemented authority trait"),
    (r"\bpub\s+fn\s+(?:authorize|run|execute|freeze|into_fixture)\w*\b", "operational public method"),
    (r"\bpub\s+(?:struct|enum|type)\s+(?:Trusted|Frozen|VerifiedIndependent)\w*", "authority-claiming public type"),
    (r"\bsuccessor_v6_(?:custody|execution|publication)\b", "bridge into a live v6 module"),
    (r"\bTrustedCustodyPolicy\b", "custody-policy construction bridge"),
):
    require(re.search(forbidden_pattern, source) is None, f"module contains {reason}")

print("V6_TRUST_ANCHOR_BOUNDARY_OK")
