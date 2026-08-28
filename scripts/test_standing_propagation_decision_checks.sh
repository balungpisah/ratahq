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
  'Adding copies, aliases, memberships, source nodes or routes cannot increase the dependency total above `m_d`;' \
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
expect_failure "raw semantic state coordinate collapsed to principal" \
  "trust/standing-propagation-computation-contract.md" \
  'RawSemanticStateCoordinate = (semantic_node_class, node_id, node_version, participation_epoch_or_not_applicable, source_person_provenance_epoch_or_not_applicable, lifecycle_epoch, proposition_domain_scope_digest, semantic_authority_digest)' \
  'RawSemanticStateCoordinate = CanonicalInfluencePrincipalKey'
expect_failure "default state coordinate changed to principal" \
  "trust/standing-propagation-computation-contract.md" \
  'The default `ComputationalStateCoordinate` is exactly the raw semantic state coordinate.' \
  'The default `ComputationalStateCoordinate` is the canonical principal key.'
expect_failure "representational certificate made optional" \
  "trust/standing-propagation-computation-contract.md" \
  'The only permitted collapse is an explicit `RepresentationalEquivalenceCertificate`' \
  "Objects under one principal collapse without a certificate"
expect_failure "missing equivalence proof defaults to collapse" \
  "trust/standing-propagation-computation-contract.md" \
  "In the absence of this exact proof, no collapse occurs." \
  "In the absence of proof, principal-controlled objects collapse."
expect_failure "presentation alias admitted as graph source" \
  "trust/standing-propagation-computation-contract.md" \
  'It creates no graph node, edge, seed, eligible source, influence principal, incoming coordinate, outgoing row or budget.' \
  "It creates a graph node, eligible source, influence principal and outgoing row."
expect_failure "principal key allowed to own incoming state" \
  "trust/standing-propagation-computation-contract.md" \
  "own accountable outgoing influence allocation only" \
  "own incoming state and row identity"
expect_failure "distinct-object no-splice fixture removed" \
  "trust/standing-propagation-computation-contract.md" \
  '`principal-distinct-object-no-splice`' \
  '`principal-object-splice-allowed`'
expect_failure "distinct-object target zero weakened" \
  "trust/standing-propagation-computation-contract.md" \
  'every depth has `x_t=0`' \
  'depth two may have `x_t=1/8`'
expect_failure "successor participation creates another human budget" \
  "trust/standing-propagation-computation-contract.md" \
  'Successive `ParticipationEpochId` values and historical source-person epochs never create new influence principals or budgets' \
  'Each successive `ParticipationEpochId` creates a new influence principal and budget'
expect_failure "historical person epoch used as principal epoch" \
  "trust/standing-propagation-computation-contract.md" \
  "Using a source's historical person epoch as the principal-key epoch is a conflict and makes the snapshot unusable." \
  "A source's historical person epoch defines a separate principal-key epoch."
expect_failure "successor-epoch fixture removed" \
  "trust/standing-propagation-computation-contract.md" \
  '`principal-successor-participation-epochs`' \
  '`principal-current-epoch-only`'
expect_failure "successor-epoch split mutation no longer rejected" \
  "trust/standing-propagation-computation-contract.md" \
  "split one \`SubjectId\`'s human principal or budget by \`ParticipationEpochId\` or a stale artifact-local person epoch" \
  "permit one SubjectId to receive a budget per ParticipationEpochId"
expect_failure "global governed-state schema nested" \
  "trust/standing-parameter-registry.md" \
  'family_values: ExhaustiveMap<ParameterFamily, GovernedState<PayloadFor<ParameterFamily>>>' \
  'family_values: ExhaustiveMap<ParameterFamily, GovernedState<GovernedState<PayloadFor<ParameterFamily>>>>'
expect_failure "payload table reintroduces governed wrapper" \
  "trust/standing-parameter-registry.md" \
  '`DigestRef<RecipientRootPolicy>`; authorized recipient roots' \
  '`GovernedState<DigestRef<RecipientRootPolicy>>`; authorized recipient roots'
expect_failure "one discriminator per family weakened" \
  "trust/standing-parameter-registry.md" \
  "Each serialized family cell contains exactly one governed-state discriminator" \
  "Each serialized family cell may contain nested or missing state discriminators"
expect_failure "22-family schema fixture made partial" \
  "trust/standing-parameter-registry.md" \
  'for each of all 22 families, one valid `selected(T)` record' \
  'for a sample of families, one valid selected record'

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
  "atomic source node, canonical influence principal, primary budget/control dispositions and keys, every required control dimension, dependency identity/class, edge type and semantic path" \
  "atomic source node, primary budget/control dispositions and keys, every required control dimension, dependency identity/class, edge type and semantic path"
expect_failure "protected group representation removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  '`known-protected(opaque_snapshot_group_ref)`' \
  '`known-protected(public_person_id)`'
expect_failure "unknown mandatory grouping allowed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  'any applicable depth-positive `unknown` makes that metric `unknown`' \
  "unknown groupings are assumed independent"
expect_failure "clipped trace lineage removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "every positive incoming tagged posting—whether anchor-origin or depth-positive—is scaled by the exact common clip factor" \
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
expect_failure "anchor-origin atom assigned source principal" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  'has no `SourceHop` and therefore no source-node, canonical-principal, controller, application, tenant, issuer, funding, appointment or dependency attribution' \
  "inherits the anchor node as source, principal, controller and dependency"
expect_failure "terminal ledger partition weakened" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  'The origin classes are disjoint and exhaustive, so every ledger must satisfy the exact identity `full_total(L) = anchor_origin_depth_zero(L) + depth_positive_attributed(L)`, equivalently `F_L = A_L + D_L`, without double counting.' \
  'The origin classes may overlap, so `F_L` may differ from `A_L + D_L`.'
expect_failure "depth-positive group-by reconciles to full total" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  'must sum exactly to `D_L`; then `q_x=C_x(L)/D_L`' \
  'must sum exactly to `F_L`; then `q_x=C_x(L)/F_L`'
expect_failure "anchor grouping uses full denominator" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  'Anchor grouping uses `A_L`; source/principal/control/dependency and path/edge concentration use `D_L`; full output/sink distribution and conservation use `F_L`.' \
  'Every grouping uses `F_L` as one shared denominator.'
expect_failure "anchor-only ledger invents principal" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  "it does not acquire an anchor-as-source principal or controller" \
  "it assigns the anchor node as its source principal and controller"
expect_failure "per-ledger denominator kinds removed" \
  "operations/propagation-observability-and-attack-monitoring.md" \
  'one denominator kind from `full-terminal(F_L)`, `anchor-origin-depth-zero(A_L)`, or `depth-positive-attributed(D_L)`' \
  "one global denominator shared by every ledger and query"
expect_failure "simulator assigns anchor source principal" \
  "trust/standing-simulator-and-falsification.md" \
  "assign the anchor an undeclared source principal/controller" \
  "assign the anchor node as a source principal/controller"
expect_failure "simulator allows denominator reuse" \
  "trust/standing-simulator-and-falsification.md" \
  "one ledger's denominator cannot be reused by another query" \
  "one output denominator may be reused by every sink query"
expect_failure "SP-22 removed" \
  "trust/standing-propagation-stress-scenarios.md" \
  "## SP-22 — Anchor-origin and depth-positive denominator partition" \
  "## Denominator scenario removed"
expect_failure "SP-22 substitutes full for depth-positive denominator" \
  "trust/standing-propagation-stress-scenarios.md" \
  'Source-node, canonical-principal, dependency and every mandatory control/application/tenant/issuer/funding/appointment `C_x`, top-`k` and HHI group only equal-hop depth-positive attribution and use `D_L`.' \
  'Source-node, canonical-principal, dependency and every mandatory control/application/tenant/issuer/funding/appointment concentration uses `F_L`.'
expect_failure "SP-22 allows invented anchor principal" \
  "trust/standing-propagation-stress-scenarios.md" \
  "attach the anchor node or any invented principal/controller/dependency to a depth-zero atom" \
  "attach the anchor node as principal/controller/dependency to every depth-zero atom"
expect_failure "SP-22 reuses node denominator for sink" \
  "trust/standing-propagation-stress-scenarios.md" \
  "reuse the output-node HHI denominator for the clip-sink query" \
  "share the output-node HHI denominator with every clip-sink query"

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
  "The trace is not causal responsibility" \
  "The trace establishes causal responsibility"
expect_failure "index selection link removed" \
  "index.md" \
  "](trust/standing-propagation-method-selection.md)" \
  "](trust/selection-link-removed.md)"
expect_failure "review reconciliation index link removed" \
  "index.md" \
  "](prior-art/standing-propagation-cold-review-reconciliation.md)" \
  "](prior-art/reconciliation-link-removed.md)"
expect_failure "renewed reconciliation consumer link removed" \
  "trust/typed-trust-graph.md" \
  "standing-propagation-renewed-cold-review-reconciliation.md" \
  "standing-renewed-review-link-removed.md"
expect_failure "glossary raw semantic coordinate removed" \
  "vision/vocabulary.md" \
  "| **Raw semantic state coordinate** |" \
  "| **Principal state coordinate** |"
expect_failure "glossary representational certificate removed" \
  "vision/vocabulary.md" \
  "| **Representational equivalence certificate** |" \
  "| **Shared-principal collapse** |"
expect_failure "glossary governed parameter state removed" \
  "vision/vocabulary.md" \
  "| **Governed parameter state** |" \
  "| **Row-specific state wrapper** |"
expect_failure "glossary terminal ledger removed" \
  "vision/vocabulary.md" \
  "| **Terminal contribution ledger** |" \
  "| **Shared concentration denominator** |"
expect_failure "renewed reconciliation index link removed" \
  "index.md" \
  "](prior-art/standing-propagation-renewed-cold-review-reconciliation.md)" \
  "](prior-art/renewed-reconciliation-link-removed.md)"
expect_failure "renewed report index link removed" \
  "index.md" \
  "](references/ratahq-okf-0.2-standing-propagation-renewed-cold-review-46eaabb.md)" \
  "](references/renewed-report-link-removed.md)"
expect_failure "final reconciliation index link removed" \
  "index.md" \
  "](prior-art/standing-propagation-final-cold-review-reconciliation.md)" \
  "](prior-art/final-reconciliation-link-removed.md)"
expect_failure "final report index link removed" \
  "index.md" \
  "](references/ratahq-okf-0.2-standing-propagation-final-cold-review-33adfd9.md)" \
  "](references/final-report-link-removed.md)"
expect_failure "glossary conceptual-completion boundary removed" \
  "vision/vocabulary.md" \
  "| **Conceptual completion** |" \
  "| **Production completion** |"
expect_failure "glossary bounded-note downstream gate removed" \
  "vision/vocabulary.md" \
  "| **Bounded nonblocking evidence note** |" \
  "| **Dismissed evidence note** |"
expect_failure "log final reviewed-commit binding removed" \
  "log.md" \
  "33adfd913478701384a2f7e3e9d29e81c93679de" \
  "0000000000000000000000000000000000000000"
expect_failure "verbatim review bytes changed" \
  "references/ratahq-okf-0.2-standing-propagation-cold-review-7b7c1bc.md" \
  "Canonical-principal influence accounting is asserted" \
  "Canonical-principal accounting was always complete"
expect_failure "verbatim renewed review bytes changed" \
  "references/ratahq-okf-0.2-standing-propagation-renewed-cold-review-46eaabb.md" \
  "Principal-coordinate collapse invents typed paths" \
  "Principal-coordinate collapse was always impossible"
expect_failure "verbatim final review bytes changed" \
  "references/ratahq-okf-0.2-standing-propagation-final-cold-review-33adfd9.md" \
  "The research packet is bounded candidate-generation evidence" \
  "The research packet proves complete literature coverage"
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
expect_failure "renewed reconciliation semantic-state finding removed" \
  "prior-art/standing-propagation-renewed-cold-review-reconciliation.md" \
  "SP-MAJ-01 — Principal-coordinate collapse invents typed paths that are absent from the sealed graph" \
  "SP-MAJ-01 — Removed semantic-state finding"
expect_failure "renewed reconciliation denominator finding removed" \
  "prior-art/standing-propagation-renewed-cold-review-reconciliation.md" \
  "SP-MAJ-02 — Restart mass has contradictory mandatory concentration denominators" \
  "SP-MAJ-02 — Removed denominator finding"
expect_failure "renewed reconciliation wrapper disposition weakened" \
  "prior-art/standing-propagation-renewed-cold-review-reconciliation.md" \
  "| **SP-MIN-01 — Four registry rows double-wrap their governed state type** | **Accepted — repaired.** |" \
  "| **SP-MIN-01 — Four registry rows double-wrap their governed state type** | **Rejected as inapplicable.** |"
expect_failure "renewed reconciliation retained note weakened" \
  "prior-art/standing-propagation-renewed-cold-review-reconciliation.md" \
  "| **SP-NOTE-04 — Direct evidence and no propagation remain legitimate winners; empirical claims remain bounded** | **Retained — bounded finding.** |" \
  "| **SP-NOTE-04 — Direct evidence and no propagation remain legitimate winners; empirical claims remain bounded** | **Dismissed.** |"
expect_failure "final reconciliation external path weakened" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  "/private/tmp/ratahq-stage11-coldreview-E7BQEa/ratahq-stage11-final-cold-review-33adfd9.md" \
  "/tmp/unknown-final-report.md"
expect_failure "final reconciliation line count weakened" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  '`362 lines`' \
  '`unknown lines`'
expect_failure "final reconciliation commit field removed" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  'Reconciliation commit: `0d3eec196986faea0d2bae83502830df1bf56e49`' \
  'Reconciliation commit: pending'
expect_failure "final reconciliation research Note removed" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  "| SP-NOTE-01 | The research packet is bounded candidate-generation evidence, not a complete literature review |" \
  "| SP-NOTE-01 | Complete literature coverage was proven |"
expect_failure "final reconciliation oracle Note removed" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  "| SP-NOTE-02 | The exact computation and fixtures are conceptual oracles, not implementation evidence |" \
  "| SP-NOTE-02 | The fixtures prove an implementation exists |"
expect_failure "final reconciliation behavioral Note removed" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  "| SP-NOTE-03 | Monitoring, attacks, fairness, privacy, and remedy are specified but not behaviorally validated |" \
  "| SP-NOTE-03 | Monitoring and safety are behaviorally validated |"
expect_failure "final reconciliation production Note removed" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  "| SP-NOTE-04 | Direct evidence and no propagation remain the required production boundary |" \
  "| SP-NOTE-04 | Experimental propagation is production authorized |"
expect_failure "final reconciliation retained disposition weakened" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  "**Retained — bounded nonblocking evidence note.**" \
  "**Dismissed.**"
expect_failure "final conceptual-only nonblocking boundary weakened" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  "All four are nonblocking only for Stage 11 conceptual completion and remain downstream gates" \
  "All four are permanently nonblocking"
expect_failure "final downstream evidence boundary weakened" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  "not implementation, integration, empirical usefulness, calibrated attack resistance, production monitoring, fairness, privacy, remedy effectiveness, person-facing propagation or deployment" \
  "evidence of implementation, validation and deployment"
expect_failure "final tracked I7/G80 boundary removed" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  "I7 and G80 close only after tracked evidence names the final full reconciliation commit" \
  "I7 and G80 close without tracked evidence"
expect_failure "final direct/no-propagation boundary weakened" \
  "prior-art/standing-propagation-final-cold-review-reconciliation.md" \
  "direct evidence/no propagation remains the only authorized production-target disposition" \
  "experimental propagation is production-authorized"
expect_failure "successor epoch consumer invariant weakened" \
  "trust/residual-influence-contract.md" \
  'a successor `ParticipationEpochId` for the same permanent `SubjectId` does not create another human principal budget' \
  "each successor epoch receives a new human principal budget"
expect_failure "production target changed to serving claim" \
  "trust/trust-model.md" \
  "The only authorized production-target disposition is direct evidence/no propagation, no implemented production surface is claimed" \
  "Production continues to serve direct evidence/no propagation"
expect_failure "nonimplementation boundary weakened" \
  "trust/standing-propagation-method-selection.md" \
  "not a service, dependency, schema, endpoint, deployment" \
  "authorizes a service, schema, endpoint and deployment"

echo "STANDING_PROPAGATION_DECISION_CHECK_TESTS_OK ($mutation_count mutations)"
