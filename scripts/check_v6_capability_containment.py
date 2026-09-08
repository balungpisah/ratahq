#!/usr/bin/env python3
"""Static checks for the v6 and legacy live-capability API boundary."""

from __future__ import annotations

import re
from pathlib import Path

from _gate_common import repo_root


ROOT = repo_root()
SOURCE = ROOT / "experiments" / "standing-propagation-oracle" / "src"
CUSTODY_PATH = SOURCE / "successor_v6_custody.rs"
AUTHORITY_PATH = SOURCE / "successor_authority.rs"
WORLD_PATH = SOURCE / "successor_world.rs"
AUDIT_PATH = SOURCE / "successor_v6_audit.rs"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(f"V6_CAPABILITY_CONTAINMENT_REFUSED: {message}")


def declaration_visibility(source: str, name: str) -> str:
    match = re.search(
        rf"(?m)^\s*(?P<visibility>pub(?:\(crate\))?)\s+fn\s+{re.escape(name)}\s*\(",
        source,
    )
    require(match is not None, f"missing function {name}")
    return match.group("visibility")


def public_function_names(source: str) -> set[str]:
    return set(re.findall(r"(?m)^\s*pub\s+fn\s+(\w+)\s*\(", source))


custody = CUSTODY_PATH.read_text(encoding="utf-8")
authority = AUTHORITY_PATH.read_text(encoding="utf-8")
world = WORLD_PATH.read_text(encoding="utf-8")
audit = AUDIT_PATH.read_text(encoding="utf-8")

campaign_impl = custody[
    custody.index("impl CampaignLineage {") : custody.index(
        "impl From<CampaignLineageWire>"
    )
]
policy_impl = custody[
    custody.index("impl TrustedCustodyPolicy {") : custody.index(
        "/// Process-local proof that the frozen approval"
    )
]
tracker_impl = custody[
    custody.index("impl CheckpointTracker {") : custody.index(
        "/// Capability yielded only by a verified external claim"
    )
]
seed_plan_impl = world[
    world.index("impl TrackedSeedPlan {") : world.index("/// Runtime-only secret capability")
]

# Live trust roots and capability minting are internal implementation seams.
for source, name in (
    (campaign_impl, "new"),
    (policy_impl, "new"),
    (tracker_impl, "bootstrap"),
    (custody, "verify_claim"),
    (authority, "verify_and_consume"),
    (seed_plan_impl, "verify_runtime_secret"),
    (world, "generate_authorized_heldout_world"),
):
    require(
        declaration_visibility(source, name) == "pub(crate)",
        f"{name} must be crate-private",
    )

require(
    public_function_names(campaign_impl)
    == {
        "review_target_commit",
        "preregistration_fixture_sha256",
        "frozen_implementation_commit",
        "tracked_review_report_sha256",
        "canonical_heldout_cell_set_sha256",
        "seed_commitment_sha256",
        "match_seed_commitment_manifest_sha256",
        "interpretation_manifest_sha256",
    },
    "CampaignLineage public API contains a construction seam",
)
require(
    public_function_names(policy_impl) == {"verify_approval"},
    "TrustedCustodyPolicy public API contains a construction seam",
)
require(
    not public_function_names(tracker_impl),
    "CheckpointTracker public API contains a bootstrap seam",
)
require(
    public_function_names(seed_plan_impl) == {"validate"},
    "TrackedSeedPlan public API contains a plaintext-secret seam",
)

# The opaque types themselves may cross read-only interfaces, but their state stays private and
# generic construction cannot be recovered through common public constructor spellings.
for type_name in (
    "CampaignLineage",
    "TrustedCustodyPolicy",
    "CheckpointTracker",
    "VerifiedClaim",
):
    match = re.search(
        rf"pub struct {type_name}\s*\{{(?P<body>.*?)\n\}}", custody, re.DOTALL
    )
    require(match is not None, f"missing opaque type {type_name}")
    require(
        re.search(r"(?m)^\s*pub(?:\([^)]*\))?\s+\w+\s*:", match.group("body"))
        is None,
        f"{type_name} exposes caller-selected state",
    )

for forbidden in (
    r"(?m)^\s*pub\s+fn\s+(?:new_unchecked|from_parts|from_raw)\s*\(",
    r"impl\s+Deserialize[^\n]*CampaignLineage",
    r"impl\s+Deserialize[^\n]*VerifiedClaim",
):
    require(re.search(forbidden, custody) is None, "alternate public construction seam found")

# Signed wire parsing and historical verification remain deliberately public and read-only.
receipt_parser = "pub fn from_json(bytes: &[u8]) -> Result<Self, CustodyError>"
require(
    custody.count(receipt_parser) == 3,
    "approval, custody-receipt and checkpoint parsers must all remain public",
)
for declaration in (
    "pub fn verify_committed_history(",
    "pub fn verify_recovered_committed_history(",
):
    require(declaration in custody, f"historical custody API missing: {declaration}")
for declaration in (
    "pub fn parse_bounded(bytes: &[u8])",
    "pub fn verify_custody(",
    "pub fn verify_exact_recomputation(",
):
    require(declaration in audit, f"public audit API missing: {declaration}")

# The runner contract must reach the private held-out seam only by compiling the source as a
# module of its own test crate; the public library export is never widened for the test.
runner_contract = (
    ROOT
    / "experiments"
    / "standing-propagation-oracle"
    / "tests"
    / "successor_runner_contract.rs"
).read_text(encoding="utf-8")
require(
    '#[path = "../src/successor_world.rs"]\nmod successor_world_containment;' in runner_contract,
    "runner contract lacks its test-local private-world module",
)
require(
    "successor_world_containment::generate_authorized_heldout_world" in runner_contract,
    "runner contract does not exercise the crate-private held-out seam",
)

print("V6_CAPABILITY_CONTAINMENT_OK")
