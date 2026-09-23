# Standing successor v7 AI technical-review gates

This successor review policy permits a disclosed AI reviewer delegated by the repository owner. Its review evidence does not represent external organizational independence. The frozen v6 protocol and its unresolved custody requirements remain separately recorded.

- [x] R1: The versioned rule accepts a disclosed AI reviewer without a reviewer-owned organization, endpoint, or exclusive signing key; exact-target findings and custody requirements remain mandatory.
  CHECK: python3 scripts/check_standing_successor_ai_review.py --policy-only
  EXPECT: /STANDING_SUCCESSOR_AI_REVIEW_POLICY_VALID/
  EVIDENCE: `python3 scripts/check_standing_successor_ai_review.py --policy-only` emits `STANDING_SUCCESSOR_AI_REVIEW_POLICY_VALID` and explicitly reports that the review gate was not evaluated. The exact policy digest is pinned and the v6 fixture bytes match their predecessor digest.

- [x] R2: Executable evidence checks accept a valid AI review and refuse changed artifacts, unresolved findings, false independence assertions, authority inflation, unbounded input, and old-policy replay.
  CHECK: python3 scripts/test_standing_successor_ai_review.py
  EXPECT: /OK/
  EVIDENCE: Eight test cases pass in disposable Git repositories, covering positive AI eligibility without a key or organization, 25 identity/lineage/authority mutations, unresolved Blocker/Major counter and register erasure, report disclosure/verdict/scope changes, size/depth/duplicate/symlink refusals, oversized Git blobs, rule/checker freeze changes, and distinct policy-versus-review command outcomes. The real default review command refuses because no v7 review evidence exists.

- [x] R3: An actual exact-target AI review under the frozen v7 policy approves with zero unresolved Blockers and Majors, and its committed report and evidence pass verification.
  CHECK: python3 scripts/check_standing_successor_ai_review.py standing-successor-v7-review-evidence.json
  EXPECT: /STANDING_SUCCESSOR_AI_TECHNICAL_REVIEW_APPROVED/
  EVIDENCE: `knowledge/references/ratahq-standing-successor-v7-ai-review-ab4a44d.md` (SHA-256 `78d339a36f10119cc07780fc49cb8e787cccf2ffdc1b51edddaac375f83029a1`, committed in `2bb43da9cec5ff3c8262d01723e7fa817cd3a3b2`) audits the v6 custody state machine, owning transaction, offline audit, wire/publication/trust anchor, concealment, and all prior V6R repairs against reviewed commit `ab4a44d6c7ebc747d7ebdbb52e827ee3b9ffc61b`. Verdict APPROVE with zero unresolved Blockers/Majors; `standing-successor-v7-review-evidence.json` records one unresolved Minor (caller-supplied entry clock in `run_claimed_campaign`) and two unresolved Notes (external single-use delegation, custodian-equivocation detectability) that remain retained campaign requirements. The review is owner-delegated AI review; it grants no seed, execution, advancement, or production authority.
