# Scheduled LLM Parameter Advisor & Shadow-Diff Workflow

RataHQ separates **trust computation** (deterministic, exact/certified, governed)
from **parameter analysis** (periodic review of fairness, calibration, and
attack resistance). An LLM or automated analyst may run on a regular schedule to
inspect aggregate health metrics and propose parameter adjustments, **never** to
silently mutate live parameters.

This workflow enforces the platform's founding boundaries:

- **No PII leaves the ledger:** `AreaHealthSnapshot` contains only aggregate
  counts, canonical parameter digests, chain sink fractions, band/abstention
  distributions, and synthetic adversarial simulation results. Raw member
  handles and subject identifiers are never emitted.
- **No silent auto-mutation:** `ShadowDiffReport` always carries
  `governance_gate.auto_apply_permitted = false` and
  `governance_gate.requires_governor_signature = true`. Live overrides only take
  effect when a continuity governor signs a `ratahq-trust-release/1` artifact.
- **Fail-closed parameter admission:** Every proposed `TrustParameterSet` is
  validated by `TrustParameterSet::validate` against the §3 bounds of
  [`docs/plans/2026-11-10-trust-math-v2.md`](plans/2026-11-10-trust-math-v2.md).
  Out-of-bounds values, mismatched `base_parameter_digest`, or unknown fields
  are refused with exit code `1` (or `3` on malformed JSON).
- **Adversarial regression detection:** `evaluate_parameter_proposal` runs the
  6-scenario deterministic adversarial suite under both the base and proposed
  parameters and flags `adversarial_regression_detected: true` if any scenario
  that passed under the base parameters fails under the proposal.

See [`knowledge/trust/evidence-flow-trust.md`](../knowledge/trust/evidence-flow-trust.md)
for the meaning of trust opinions and abstentions, and
[`docs/governance.md`](governance.md) for the broader governance model.

## End-to-end loop

```text
1. Export aggregate health        ratahq-cli trust-health --input area-request.json > health.json
2. (Optional) Standalone sim      ratahq-cli trust-simulate [--params params.json] > sim.json
3. Scheduled LLM analysis         LLM reads health.json -> emits proposal.json (ratahq-trust-proposal/1)
4. Deterministic shadow-diff      ratahq-cli trust-shadow-diff --input area-request.json --proposal proposal.json > diff.json
5. Human governor decision        Governor reviews diff.json -> signs ratahq-trust-release/1 (or rejects)
```

## CLI subcommands

All three subcommands live in `ratahq-cli` (the offline operator tool) and grant
no authority, store no state, and publish nothing. Output is pretty-printed
deterministic JSON.

| Command | Purpose |
| --- | --- |
| `ratahq-cli trust-health --input <file>` | Computes a PII-free `AreaHealthSnapshot` (`ratahq-trust-health/1`) for an `AreaRequest`, including chain sinks, fairness distributions, and the 6-scenario adversarial baseline. |
| `ratahq-cli trust-simulate [--params <file>]` | Runs the 6-scenario adversarial & fairness suite against a `TrustParameterSet` JSON file, or against `ratahq-trust-defaults/1` when `--params` is omitted. |
| `ratahq-cli trust-shadow-diff --input <file> --proposal <file>` | Validates a `TrustParameterProposal` (`ratahq-trust-proposal/1`), checks `base_parameter_digest`, runs both base and proposed parameters on the same `AreaRequest`, and emits `ShadowDiffReport` (`ratahq-trust-shadow-diff/1`). Exits non-zero on invalid parameters or digest mismatch. |

Exit codes follow standard `ratahq-cli` conventions: `0` success, `1` engine
refusal (`refused: ...`), `2` usage error, `3` I/O or JSON error.

## Wire schemas & concrete examples

### 1. `AreaHealthSnapshot` (`ratahq-trust-health/1`)

Emitted by `ratahq-cli trust-health --input area-request.json`:

```json
{
  "schema_version": "ratahq-trust-health/1",
  "area_id": "area-community-help",
  "parameter_digest": "sha256:...",
  "parameters": {
    "restart": "1/4",
    "decay": "1",
    "depth": 3,
    "prior_weight": "2",
    "base_rate": "1/2",
    "judge_prior": "1/4",
    "judge_prior_weight": "2",
    "class_weights": {
      "outcome-verified": "1",
      "activity-attested": "3/4",
      "vouch": "1/2",
      "hearsay": "1/8",
      "interaction": "1/20"
    },
    "endorsement_weight": "1/2",
    "time_decay": {
      "outcome-verified": { "kind": "retention", "retention": "17/18", "bucket_seconds": 2592000 },
      "activity-attested": { "kind": "retention", "retention": "17/18", "bucket_seconds": 2592000 },
      "vouch": { "kind": "retention", "retention": "17/18", "bucket_seconds": 2592000 },
      "hearsay": { "kind": "retention", "retention": "17/18", "bucket_seconds": 2592000 },
      "interaction": { "kind": "retention", "retention": "3/4", "bucket_seconds": 2592000 }
    },
    "endorsement_decay": { "kind": "retention", "retention": "17/18", "bucket_seconds": 2592000 },
    "area_mapping": [],
    "pair_cap": "5",
    "budgets": { "independent": "1", "common_control": "1/2", "provisional": "1/4" },
    "clip_cap": "1",
    "anchor_quorum": 1,
    "publication_floor": "1/4",
    "bands": { "weak": "1/2", "moderate": "3", "strong": "10" },
    "lower_tail": "1/10",
    "decimal_places": 4,
    "quantile_series_terms": 4096,
    "ceilings": { "members": 200000, "atoms": 2000000, "edges": 2000000, "seed_groups": 64 }
  },
  "graph_summary": {
    "member_count": 42,
    "active_source_count": 19,
    "target_count": 15,
    "atom_count": 128,
    "edge_count": 37,
    "exclusion_counts": { "atoms": {}, "endorsements": {}, "judgements": {} }
  },
  "chain_sinks": {
    "distance_sink": "0.0000",
    "row_sink": "0.1842",
    "clip_sink": "0.0000",
    "surviving_mass": "0.8158",
    "max_member_mass": "0.2500"
  },
  "fairness_metrics": {
    "band_distribution": { "weak": 6, "moderate": 4, "strong": 1 },
    "abstention_counts": { "insufficient-evidence": 3, "no-evidence": 1 },
    "published_target_count": 11,
    "abstained_target_count": 4,
    "judge_corroborated_total": 18,
    "judge_contradicted_total": 2
  },
  "adversarial_baseline": {
    "parameter_digest": "sha256:...",
    "all_bounds_held": true,
    "fairness_score_summary": "...",
    "scenarios": []
  },
  "parameter_bounds_summary": {
    "depth": "1..=6",
    "restart": "2^-16 <= restart < 1",
    "decay": "0 < decay <= 1",
    "prior_weight": ">= 2^-16",
    "base_rate": "0 < base_rate < 1",
    "judge_prior": "0 < judge_prior < 1",
    "judge_prior_weight": ">= 2^-16",
    "class_weights": "each in [0, 1], non-increasing from outcome-verified to interaction",
    "endorsement_weight": "0 <= endorsement_weight <= 1",
    "pair_cap": "0 < pair_cap <= 1048576",
    "budgets": "each in (0, 1]",
    "clip_cap": "0 < clip_cap <= 1 and clip_cap >= restart * max_seed_share",
    "anchor_quorum": ">= 1",
    "publication_floor": ">= 0",
    "bands": "0 < weak <= moderate <= strong",
    "lower_tail": "1/20 or 1/10",
    "decimal_places": "2..=9",
    "quantile_series_terms": "1..=65536"
  }
}
```

### 2. `TrustParameterProposal` (`ratahq-trust-proposal/1`)

Emitted by the scheduled LLM analyst after inspecting `AreaHealthSnapshot`:

```json
{
  "schema_version": "ratahq-trust-proposal/1",
  "proposal_id": "prop-2026-12-06-clip-cap-tighten",
  "advisor_identity": "llm-scheduled-analyst",
  "created_at_unix_seconds": 1796562000,
  "base_parameter_digest": "sha256:...",
  "proposed_parameters": { "...": "full TrustParameterSet JSON with exact rational strings" },
  "observed_anomalies": [
    "max_member_mass reached 0.4200 with zero clip_sink under default clip_cap = 1"
  ],
  "rationale": "Tighten clip_cap from 1 to 1/2 to bound single-hub dominance while preserving honest newcomer publication.",
  "expected_fairness_impact": "Zero band downgrades for honest newcomers; slight reduction in hub concentration.",
  "expected_security_impact": "Caps unilateral standing accumulation at any intermediate hub.",
  "risk_notes": [
    "Requires clip_cap >= restart * max_seed_share; verify community anchor weights before signing."
  ]
}
```

### 3. `ShadowDiffReport` (`ratahq-trust-shadow-diff/1`)

Emitted by `ratahq-cli trust-shadow-diff --input area-request.json --proposal proposal.json`:

```json
{
  "schema_version": "ratahq-trust-shadow-diff/1",
  "proposal_id": "prop-2026-12-06-clip-cap-tighten",
  "base_parameter_digest": "sha256:...",
  "proposed_parameter_digest": "sha256:...",
  "base_health": { "...": "AreaHealthSnapshot under current parameters" },
  "proposed_health": { "...": "AreaHealthSnapshot under proposed parameters" },
  "subject_impact": {
    "total_targets": 15,
    "unchanged_band_count": 10,
    "upgraded_band_count": 1,
    "downgraded_band_count": 0,
    "newly_published_count": 1,
    "newly_abstained_count": 0,
    "band_transitions": {
      "abstained->weak": 1
    },
    "max_expected_shift": "0.0125",
    "max_lower_bound_shift": "0.0080"
  },
  "adversarial_regression_detected": false,
  "governance_gate": {
    "requires_governor_signature": true,
    "target_artifact": "ratahq-trust-release/1",
    "auto_apply_permitted": false
  }
}
```

## Sample scheduled cron / agent workflow

Run weekly from a read-only operator job (no signing key on the job host):

```bash
#!/usr/bin/env bash
set -euo pipefail

AREA_REQ="/var/lib/ratahq/exports/area-request.json"
WORKDIR="/var/lib/ratahq/advisor/$(date -u +%Y-%m-%d)"
mkdir -p "${WORKDIR}"

# 1. Produce PII-free aggregate health snapshot
ratahq-cli trust-health --input "${AREA_REQ}" > "${WORKDIR}/health.json"

# 2. Invoke your LLM analyst with health.json ONLY (never raw area-request.json)
#    to produce ${WORKDIR}/proposal.json conforming to ratahq-trust-proposal/1.
#    If the analyst recommends no change, stop here.
if [ ! -f "${WORKDIR}/proposal.json" ]; then
  echo "No parameter change proposed."
  exit 0
fi

# 3. Run deterministic shadow-diff (fails closed if out-of-bounds or stale base digest)
ratahq-cli trust-shadow-diff \
  --input "${AREA_REQ}" \
  --proposal "${WORKDIR}/proposal.json" \
  > "${WORKDIR}/shadow-diff.json"

# 4. Block promotion review if any adversarial scenario regressed
if jq -e '.adversarial_regression_detected == true' "${WORKDIR}/shadow-diff.json" >/dev/null; then
  echo "BLOCKED: adversarial regression detected in ${WORKDIR}/shadow-diff.json" >&2
  exit 1
fi

# 5. Hand off ${WORKDIR}/shadow-diff.json and ${WORKDIR}/proposal.json to the
#    human continuity governor for review and offline ratahq-trust-release/1 signing.
echo "Ready for governor review: ${WORKDIR}/shadow-diff.json"
```

## Safety invariants checklist

1. **Zero PII in LLM input:** Only `health.json` (`AreaHealthSnapshot`) is sent
   to the LLM. `area-request.json` stays inside the operator boundary.
2. **Exact arithmetic only:** Every numeric parameter in
   `TrustParameterProposal.proposed_parameters` is an exact rational string
   (e.g. `"1/4"`, `"17/18"`) or bounded integer; `ratahq-engine` performs zero
   floating-point arithmetic.
3. **Stale-proposal refusal:** If live parameters changed after `health.json`
   was generated, `base_parameter_digest` no longer matches and
   `trust-shadow-diff` refuses with exit code `1`.
4. **Abstention preservation:** Abstentions (`no-evidence`,
   `insufficient-evidence`, `no-reachable-referee`, `target-unknown`,
   `resource-budget-exceeded`, `arithmetic-unavailable`) are tracked separately
   and never collapsed into `0` or treated as distrust.
5. **Governor-signed promotion only:** `ratahq-cli` never writes a live release
   and never holds signing custody. Only a governor-signed
   `ratahq-trust-release/1` activates new parameters.
