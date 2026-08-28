#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checker="$repo_dir/scripts/check_standing_propagation_decision.py"
source_bundle="$repo_dir/knowledge"
mutation_count=0

expect_failure() {
  local label="$1"
  local relative="$2"
  local pattern="$3"
  local replacement="$4"
  local fixture
  fixture="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-standing-mutation.XXXXXX")"
  cp -R "$source_bundle" "$fixture/knowledge"
  python3 - "$fixture/knowledge/$relative" "$pattern" "$replacement" <<'PY'
from pathlib import Path
import sys

path = Path(sys.argv[1])
old = sys.argv[2]
new = sys.argv[3]
text = path.read_text(encoding="utf-8")
if old not in text:
    raise SystemExit(f"mutation pattern missing in {path}: {old}")
path.write_text(text.replace(old, new, 1), encoding="utf-8")
PY
  if python3 "$checker" "$fixture/knowledge" --check all >/dev/null 2>&1; then
    echo "mutation unexpectedly passed: $label" >&2
    rm -rf "$fixture"
    exit 1
  fi
  rm -rf "$fixture"
  mutation_count=$((mutation_count + 1))
}

python3 "$checker" "$source_bundle" --check all >/dev/null

expect_failure "31-record accounting" \
  "references/standing-propagation-arxiv-search-ledger-2026-08-28.md" \
  "Unique deterministic-client records after within- and cross-screen deduplication: 31" \
  "Unique deterministic-client records after within- and cross-screen deduplication: many"
expect_failure "37-source accounting" \
  "references/standing-propagation-arxiv-search-ledger-2026-08-28.md" \
  "verified source inventory is 37 unique records" \
  "verified source inventory is an unknown number of records"
expect_failure "isolated read removed" \
  "prior-art/standing-propagation-selection-research.md" \
  '"mechanism":"Measures reciprocity in peer-review reputation networks' \
  '"mechanism_removed":"Measures reciprocity in peer-review reputation networks'
expect_failure "read-level split weakened" \
  "prior-art/standing-propagation-selection-research.md" \
  "Two reads reached full text and five remained abstract-only" \
  "Several reads reached mixed evidence levels"
expect_failure "required family disposition removed" \
  "prior-art/standing-propagation-selection-research.md" \
  "| No propagation | **First-class possible winner.**" \
  "| Propagation-only | Not evaluated."
expect_failure "runner-up disposition removed" \
  "prior-art/standing-propagation-selection-research.md" \
  "Plain PPR/EigenTrust lost" \
  "Plain PPR/EigenTrust notes"
expect_failure "single experiment renamed" \
  "trust/standing-propagation-method-selection.md" \
  "selects exactly one propagation path" \
  "lists several propagation paths"
expect_failure "production fallback weakened" \
  "trust/standing-propagation-method-selection.md" \
  "only authorized production-target disposition is direct evidence/no propagation" \
  "authorized production target is propagation"
expect_failure "implemented production surface invented" \
  "trust/standing-propagation-method-selection.md" \
  "target-state constraint, not a claim that a production surface exists" \
  "currently serving production behavior"
expect_failure "bounded inventory overstated as literature complete" \
  "references/standing-propagation-arxiv-search-ledger-2026-08-28.md" \
  "neither claims complete literature coverage" \
  "claims complete literature coverage"
expect_failure "threat evidence merged into algorithm ranking" \
  "prior-art/standing-propagation-selection-research.md" \
  "### Threat and monitoring evidence — not algorithm-ranked" \
  "### Algorithm-candidate ranking"

expect_failure "snapshot-only input removed" \
  "trust/standing-propagation-computation-contract.md" \
  "The snapshot, not a live ledger query, is the complete computation input." \
  "A live ledger query may supplement the snapshot."
expect_failure "Common mode enabled" \
  "trust/standing-propagation-computation-contract.md" \
  'No current `ContextualTypedLipschiTrust-Exp-1` Common release exists.' \
  "A current Common release exists."
expect_failure "recipient mode enabled" \
  "trust/standing-propagation-computation-contract.md" \
  "No current person-facing release exists." \
  "A current person-facing release exists."
expect_failure "dependency budget weakened" \
  "trust/standing-propagation-computation-contract.md" \
  'Adding copies, aliases, memberships, source nodes or routes cannot increase the dependency total above `m_d`.' \
  "Adding routes may increase the dependency total."
expect_failure "row-substochastic formula weakened" \
  "trust/standing-propagation-computation-contract.md" \
  '`P_kl = W_kl`' \
  '`P_kl = W_kl / Σ_j W_kj`'
expect_failure "external mode scope removed" \
  "trust/standing-propagation-computation-contract.md" \
  'immutable external `ModeScope` discriminator' \
  "mutable standing mode parameter"
expect_failure "cross-mode schema refusal weakened" \
  "trust/standing-propagation-computation-contract.md" \
  "cross-mode set or successor is schema-invalid before graph construction" \
  "cross-mode set can be selected at runtime"
expect_failure "principal transform removed" \
  "trust/standing-propagation-computation-contract.md" \
  'non-tunable pre-`W` transform' \
  "optional principal transform"
expect_failure "principal transform order changed" \
  "trust/standing-propagation-computation-contract.md" \
  'influence-key resolution, dependency collapse, dependency-class discount, canonical-budget allocation, and only then `W`/transition construction' \
  'dependency collapse, transition construction, and optional principal allocation'
expect_failure "unknown primary control guessed independent" \
  "trust/standing-propagation-computation-contract.md" \
  '`unknown-or-unavailable(reason_class)`' \
  '`unknown-assume-independent(reason_class)`'
expect_failure "principal total budget weakened" \
  "trust/standing-propagation-computation-contract.md" \
  '`Σ_{i:q} p_i ≤ B_q ≤ 1`' \
  '`p_i ≤ B_q per node`'
expect_failure "alias membership fixture removed" \
  "trust/standing-propagation-computation-contract.md" \
  '`principal-alias-membership-fanout-N`' \
  '`principal-fanout-optional`'
expect_failure "recipient transition policy removed" \
  "trust/standing-propagation-computation-contract.md" \
  '`direct_experience_transition_policy_ref`' \
  '`recipient_static_mix_only`'
expect_failure "recipient transition sink removed" \
  "trust/standing-propagation-computation-contract.md" \
  '`direct-experience-transition` sink' \
  "renormalized portable mass"
expect_failure "recipient transition monotonicity weakened" \
  "trust/standing-parameter-registry.md" \
  'Portable propagated mass and `β` must never increase' \
  "Portable propagated mass may increase"
expect_failure "mode reintroduced as parameter family" \
  "trust/standing-parameter-registry.md" \
  "Standing mode is not one of the governed families below" \
  "Standing mode is a governed parameter family below"
expect_failure "clipping removed" \
  "trust/standing-propagation-computation-contract.md" \
  '`x^(k) = clip_C(y^(k))`' \
  '`x^(k) = y^(k)`'
expect_failure "conservation removed" \
  "trust/standing-propagation-computation-contract.md" \
  "exact conservation check" \
  "approximate conservation hint"
expect_failure "hard depth removed" \
  "trust/standing-propagation-computation-contract.md" \
  'It never executes beyond `D`.' \
  "It may execute beyond D."
expect_failure "positive-only boundary weakened" \
  "trust/standing-propagation-computation-contract.md" \
  "None becomes an edge weight, negative seed, subtractive mass, clip input or normalization term." \
  "Adverse material may become negative walk mass."
expect_failure "full-rebuild equivalence weakened" \
  "trust/standing-propagation-computation-contract.md" \
  "The semantic equivalence tolerance is zero." \
  "Semantic divergence may be averaged."
expect_failure "parameter family removed" \
  "trust/standing-parameter-registry.md" \
  '| `node_clip_cap` |' \
  '| `node_cap_removed` |'
expect_failure "three-state boundary removed" \
  "trust/standing-parameter-registry.md" \
  "Only three experimental starting choices exist here" \
  "Many production defaults exist here"
expect_failure "library default allowed" \
  "trust/standing-parameter-registry.md" \
  "library defaults, operator overrides" \
  "library defaults and operator overrides are allowed"

expect_failure "immutable method release weakened" \
  "operations/method-release-and-live-tuning.md" \
  'one exact immutable, signed `MethodRelease`' \
  "one mutable MethodRelease"
expect_failure "release lifecycle truncated" \
  "operations/method-release-and-live-tuning.md" \
  "draft → validation-candidate → independently-reviewed → approved → scheduled → active → suspended or superseded → retired" \
  "draft → active"
expect_failure "mid-run change allowed" \
  "operations/method-release-and-live-tuning.md" \
  "An admitted run never changes pair mid-run" \
  "An admitted run may change pair mid-run"
expect_failure "stale instance fail-closed removed" \
  "operations/method-release-and-live-tuning.md" \
  "Instance disagreement" \
  "Mixed instances are allowed"
expect_failure "targeted cohort allowed" \
  "operations/method-release-and-live-tuning.md" \
  "may not target or exclude a person, alias, community, tenant, application" \
  "may target a favorable tenant or application"
expect_failure "successor rollback removed" \
  "operations/method-release-and-live-tuning.md" \
  "Rollback is forward history" \
  "Rollback mutates history"
expect_failure "kill switch widening enabled" \
  "operations/method-release-and-live-tuning.md" \
  "It cannot add evidence or edges" \
  "It may add evidence or edges"
expect_failure "governance role removed" \
  "governance/standing-method-governance.md" \
  "**Independent model-risk and impact reviewer**" \
  "**Internal reviewer**"
expect_failure "role compression allowed" \
  "governance/standing-method-governance.md" \
  "No role may compress these steps into one" \
  "One admin may compress these steps"
expect_failure "secret admin path enabled" \
  "governance/standing-method-governance.md" \
  "There is no administrator path to write a score" \
  "An administrator may write a score"

expect_failure "identity budget monitoring removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "1, 10, 100, and 1,000" \
  "a few identity budgets"
expect_failure "sealed trace-only attribution removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "computed **only** by grouping the complete protected additive contribution trace bound to the run" \
  "computed from the outward explanation or a live identity query"
expect_failure "principal trace tag removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "source_node_id, canonical_influence_principal, common_control_group" \
  "source_node_id, common_control_group"
expect_failure "protected group representation removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  '`known-protected(opaque_snapshot_group_ref)`' \
  '`known-protected(public_person_id)`'
expect_failure "unknown mandatory grouping allowed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  'any applicable `unknown` makes that metric `unknown`' \
  "unknown groupings are assumed independent"
expect_failure "clipped trace lineage removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "every positive incoming tagged posting is scaled by the exact common clip factor" \
  "clipped contributions lose their source tags"
expect_failure "additive attribution called causal" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "additive accounting attribution**, not causation" \
  "additive attribution is causal responsibility"
expect_failure "newcomer monitoring removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "Newcomer and marginalized coverage" \
  "General coverage"
expect_failure "anomaly nonclaim weakened" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "never automatically a fact about a person" \
  "may automatically become a fact about a person"
expect_failure "false-positive monitoring removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "False-positive monitoring" \
  "Flag monitoring"
expect_failure "drift monitoring removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "Drift monitoring" \
  "Trend dashboard"
expect_failure "Bayesian comparator removed" \
  "trust/standing-simulator-and-falsification.md" \
  '| `BayesianDirect` |' \
  '| `BayesianRemoved` |'
expect_failure "four-pass procedure weakened" \
  "trust/standing-simulator-and-falsification.md" \
  "Pass D — adversarial audit" \
  "Pass D — optional notes"
expect_failure "strongest safe baseline rule removed" \
  "trust/standing-simulator-and-falsification.md" \
  "The strongest safe baseline wins each scoped comparison." \
  "The propagation candidate wins ties."
expect_failure "scenario removed" \
  "trust/standing-propagation-stress-scenarios.md" \
  "## SP-21 — Atomic attribution through dependency collapse and clipping" \
  "## Atomic attribution scenario removed"
expect_failure "trace scenario unknown control block removed" \
  "trust/standing-propagation-stress-scenarios.md" \
  'makes the mandatory controller concentration result `unknown` and blocks advancement' \
  "guesses every controller independent and advances"

expect_failure "historical supersession removed" \
  "trust/markov-propagation-hypothesis.md" \
  "Historical candidate, superseded for current experimentation" \
  "Current production candidate"
expect_failure "consumer link removed" \
  "architecture/derivation-view-and-rebuild.md" \
  "standing-propagation-computation-contract.md" \
  "standing-computation-link-removed.md"
expect_failure "consumer reconciliation link removed" \
  "trust/typed-trust-graph.md" \
  "standing-propagation-cold-review-reconciliation.md" \
  "standing-review-link-removed.md"
expect_failure "glossary method release removed" \
  "vision/vocabulary.md" \
  "| **Method release** |" \
  "| **Release concept removed** |"
expect_failure "glossary external mode removed" \
  "vision/vocabulary.md" \
  "| **Mode scope** |" \
  "| **Mode parameter** |"
expect_failure "glossary additive causal boundary removed" \
  "vision/vocabulary.md" \
  "it is not causal responsibility" \
  "it establishes causal responsibility"
expect_failure "index selection link removed" \
  "index.md" \
  "](trust/standing-propagation-method-selection.md)" \
  "](trust/selection-link-removed.md)"
expect_failure "review reconciliation index link removed" \
  "index.md" \
  "](prior-art/standing-propagation-cold-review-reconciliation.md)" \
  "](prior-art/reconciliation-link-removed.md)"
expect_failure "log review boundary removed" \
  "log.md" \
  "exact-commit cold review" \
  "documentation review is unnecessary"
expect_failure "verbatim review bytes changed" \
  "references/ratahq-okf-0.2-standing-propagation-cold-review-7b7c1bc.md" \
  "Canonical-principal influence accounting is asserted" \
  "Canonical-principal accounting was always complete"
expect_failure "reconciliation finding removed" \
  "prior-art/standing-propagation-cold-review-reconciliation.md" \
  "SP-MAJ-03 — Recipient direct-experience displacement is required but absent from parameter completeness" \
  "SP-MAJ-03 — Removed finding"
expect_failure "reconciliation accepted disposition weakened" \
  "prior-art/standing-propagation-cold-review-reconciliation.md" \
  '| **SP-MIN-01 — `standing_mode` is modeled both as an external invariant and as a governed parameter** | **Accepted — repaired.** |' \
  '| **SP-MIN-01 — `standing_mode` is modeled both as an external invariant and as a governed parameter** | **Rejected as inapplicable.** |'
expect_failure "reconciliation retained note weakened" \
  "prior-art/standing-propagation-cold-review-reconciliation.md" \
  "| **SP-NOTE-04 — Direct evidence/no propagation can win and empirical claims remain bounded** | **Retained — bounded finding.** |" \
  "| **SP-NOTE-04 — Direct evidence/no propagation can win and empirical claims remain bounded** | **Dismissed.** |"
expect_failure "production target changed to serving claim" \
  "trust/trust-model.md" \
  "The only authorized production-target disposition is direct evidence/no propagation, no implemented production surface is claimed" \
  "Production continues to serve direct evidence/no propagation"
expect_failure "nonimplementation boundary weakened" \
  "trust/standing-propagation-method-selection.md" \
  "not a service, dependency, schema, endpoint, deployment" \
  "authorizes a service, schema, endpoint and deployment"

echo "STANDING_PROPAGATION_DECISION_CHECK_TESTS_OK ($mutation_count mutations)"
