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
  EVIDENCE: `knowledge/references/ratahq-standing-successor-v7-ai-review-729b845.md` (SHA-256 `723e4a34319d24d3d2f8739ded9b1939477888438cb578d8ea189820cb87bd74`, committed in `6171d419d924347b0b329074e599c7ec0d9c111d`) audits the v6 custody state machine, owning transaction, offline audit, wire/publication/trust anchor, concealment, and all prior V6R repairs against reviewed commit `729b845aa009ba8e10b836099f0f1fee7e7a4afc`. Verdict APPROVE with zero unresolved findings: the first pass's Minor (caller-supplied entry clock) was repaired by internal trusted-clock sampling, and its two boundary Notes are now documented at the enforcing seams; both remain recorded as retained external campaign requirements. The review is owner-delegated AI review; it grants no seed, execution, advancement, or production authority.
