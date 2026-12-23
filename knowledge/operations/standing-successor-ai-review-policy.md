---
type: Operations Model
title: Standing successor AI technical review policy
description: The v7 review amendment permits a disclosed AI reviewer delegated by the repository owner, with immutable exact-target evidence and retained custody and execution requirements.
tags:
  - operations
  - standing
  - successor
  - review
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing successor AI technical review policy

> **Historical, 2026-12-24.** The code, fixtures, commands and evidence files this card names were removed from the repository together with the rejected candidate. They remain in git history up to commit `e7e885c`. No command below can be run from a current checkout.

The repository owner requested this amendment on 2026-09-23 to make an AI agent eligible to perform and approve the technical review. Under the v7 review rule, a disclosed AI reviewer such as OpenAI Codex may satisfy the technical-review gate. The reviewer does not need an organization identity, endpoint, or exclusively controlled signing key. The owner delegates the review and accepts that reviewer identity and independence are not externally authenticated.

This amendment changes reviewer eligibility and review evidence. It does not change a scientific verdict or waive an unresolved finding. A review passes only with an explicit `APPROVE` and zero unresolved Blockers and Majors. An AI reviewer must report defects even when they prevent approval. Editing this rule is not itself an approving review.

## Version and authority

For the owner's subsequent production-release request, the [production AI admission policy](production-ai-admission-policy.md)
permits AI release approval with optional external assurance. This scientific campaign review policy
has a separate scope and does not block core production releases with propagation disabled.

The machine-readable rule is `experiments/standing-propagation-oracle/fixtures/standing-successor-v7.review-policy.json`. Its SHA-256 is `b52709329b853f1b4d6da05d85a2079271e156a948f9bbe454d0c87663494551`. It names the predecessor implementation and pins the existing v6 preregistration bytes without editing them. The checker pins this exact policy digest. A later policy change needs a new freeze and review.

This is the review portion of a successor protocol, not a claim that a complete v7 campaign executor exists. The frozen v6 approval schema, signature domains, fixtures, past refusals, and held-out result history retain their original meaning. V7 review evidence cannot be submitted as a v6 signed approval receipt. The v6 campaign gate does not become satisfied retroactively.

The review gate accepts a report tied to exact Git commits and its SHA-256. It requires no AI signature. Those bindings detect artifact substitution relative to the declared commits; they do not prove who authored the report or establish organizational independence. The repository owner can control the repository and review invocation, and this reduced assurance is intentional and disclosed. A signature made using an operator-controlled key must never be described as an exclusively AI-controlled or externally independent credential.

## Required evidence

First freeze the policy and checker in a commit. Review an exact commit containing those same bytes. Record the completed report in a later descendant commit under `knowledge/references/`. The report may approve or refuse. Record its findings in the evidence file without dropping unresolved entries.

The evidence schema is `ratahq.standing-successor-v7.review-evidence.v1`. The default evidence path is `standing-successor-v7-review-evidence.json`; that file is created only after a real review. The required fields are:

| Field | Required value |
|---|---|
| `schema_version` | The v7 evidence schema above |
| `review_policy_sha256` | The exact policy digest above |
| `policy_commit` | Full lowercase commit containing the frozen rule and checker |
| `review_target_commit` | Full lowercase exact reviewed commit, equal to or descended from `policy_commit` |
| `review_artifact_commit` | Later descendant commit containing the report bytes |
| `report_path` | Normalized Markdown path under `knowledge/references/` |
| `report_sha256` | SHA-256 of the report blob at `review_artifact_commit` |
| `reviewer` | `kind: ai-agent`, a short system `identity`, `authority: repository-owner-delegated`, and both `organizational_independence` and `exclusive_key_custody` set to `not-claimed` |
| `verdict` | `APPROVE` or `REFUSE`; only `APPROVE` can pass |
| `unresolved_blockers`, `unresolved_majors` | Integer counts derived from the findings; both must be zero to pass |
| `findings` | Ordered objects with `id` and `status`; IDs use `V7R-BLK-01`, `V7R-MAJ-01`, `V7R-MIN-01`, or `V7R-NOTE-01` patterns, and status is `unresolved` or `resolved` |
| `scope` | `synthetic-campaign-technical-review-only` |
| `authority_from_review_alone` | `seed_access`, `campaign_execution`, `candidate_advancement`, and `production`, all `false` |

The report must contain one exact declaration each for `Review policy SHA-256:`, `Reviewed commit:`, `Reviewer:`, and `Scope:`, with values in Markdown backticks. It must contain `Verdict:`, `Unresolved Blockers:`, and `Unresolved Majors:`, with values in Markdown bold. Finding headings have the form `### V7R-BLK-01 | unresolved`. The evidence register and report headings must agree in order, identity, severity, and status. Each substantive finding must include file and line evidence and reproducible checks or a stated verification limitation.

The report must contain this exact disclosure on its own line:

AI review delegated by the repository owner; organizational independence and exclusive reviewer key custody are not claimed.

The required level-two report sections are `Preregistration`, `Custody and replay`, `Owning transaction`, `Offline audit`, `Wire, publication, and trust anchor`, `Concealment`, `Prior repair verification`, and `Limitations and conflicts`. The last section must disclose whether the AI participated in changes being reviewed. These are review coverage requirements; a parser cannot establish the correctness or completeness of the reasoning inside them.

## Executable gate

Validate the policy implementation without asserting that a review occurred:

```sh
python3 scripts/check_standing_successor_ai_review.py --policy-only
python3 scripts/test_standing_successor_ai_review.py
```

Evaluate an actual completed review:

```sh
python3 scripts/check_standing_successor_ai_review.py standing-successor-v7-review-evidence.json
```

Only the latter command can emit `STANDING_SUCCESSOR_AI_TECHNICAL_REVIEW_APPROVED`. A missing report, missing evidence, refused verdict, unresolved Blocker or Major, altered policy/checker, malformed identity, inflated authority, or mismatched commit/digest refuses. Reads are bounded before JSON decoding or report-blob allocation, duplicate JSON fields refuse, and JSON depth is capped. The tests use disposable synthetic repositories and never constitute campaign review evidence.

The aggregate repository check executes the policy validation and its mutation tests. It does not require an unperformed campaign review to pass ordinary development checks. The actual review gate is recorded separately in `gates/standing-successor-v7/leaf-ai-review.md`.

## Campaign prerequisites retained

Independent seed custody and execution, witnessed checkpoints, campaign-global single use, complete signed campaign lineage, concealed held-out data until authorized release, and exact offline recomputation remain campaign requirements. V6R-BLK-01 and V6R-BLK-02 cannot be closed merely by declaring an AI reviewer eligible.

A future executable successor must explicitly bind this policy digest and verified review evidence into its new campaign lineage, freeze its participant identities and authority rules, and receive exact-target review before seed release. The review checker creates no custody policy, live claim, approval signature, seed-access token, or execution capability. Production, deployment, person-facing output, candidate advancement, and claims of propagation efficacy require their own evidence and authorization.

See the [v6 operator handbook](standing-successor-v6-external-operator-handbook.md) for the existing custody contracts and the [v6 review reconciliation](../prior-art/standing-successor-v6-review-reconciliation.md) for retained findings.
