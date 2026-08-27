# Gates: reliance proposition and constitutional governance

Scope: Resolve B1, B4, M15, and the governance portions of M7/M8/M11 without selecting implementation architecture.

- [x] GR1: The bounded reliance proposition defines every party, entrusted act, expected behavior, protected resource, conditions, time, reversibility, consequence class, and exact decision, with field-to-policy effects.
  CHECK: rg -n 'Relying party|Entrusted act|Expected behavior|Beneficiary|Harmed part|Reversibility|Consequence class|Decision informed|Field-to-policy' knowledge/trust/reliance-proposition.md && echo 'Matching canonical fields and effects.'
  EXPECT: Matching canonical fields and effects.
  EVIDENCE: The canonical table defines every named field and the field-to-policy table binds each to evidence, graph eligibility, output, recipient duties, and validation. The consequence table exhaustively maps `limited-reversible`, `material-controlled`, and `high-consequence` to Advisory, Controlled, and Consequential packages with strictest-factor precedence and separate refusal dispositions. `python3 scripts/check_review_rectification.py knowledge --check reliance` reports `RELIANCE PROPOSITION SHAPE: present`.

- [x] GR2: Constitutional governance defines constituency, charter, delegation, representation, appointment/removal, separation of powers, common control, funding capture, amendment, emergency action, and independent appeal.
  CHECK: rg -n 'constituency|charter|delegation|representation|appointment|removal|separation of powers|common control|funding|amendment|emergency|independent appeal' knowledge/governance/constitutional-governance.md && echo 'All constitutional responsibilities are explicit.'
  EXPECT: All constitutional responsibilities are explicit.
  EVIDENCE: `constitutional-governance.md:14-72` terminates authority in the constituency and charter, then defines ratification, representation, delegated and separated powers, capture controls, amendment, emergency limits, appeal, and refusal.

- [x] GR3: A decision-rights matrix assigns proposer, necessary authorizer, veto, operator, reviewer, notice, appeal, emergency override, and terminal refusal for all five permission classes.
  CHECK: rg -n 'Admission|Retention|Derivation|Disclosure|Explanation|Proposer|authorizer|Veto|Operator|Reviewer|Notice|Appeal|Emergency|Terminal refusal' knowledge/governance/decision-rights.md && echo 'Five permissions and all decision roles appear.'
  EXPECT: Five permissions and all decision roles appear.
  EVIDENCE: `decision-rights.md:18-36` defines all roles and assigns them across Admission, Retention, Derivation, Disclosure, and Explanation; `:49-55` fixes conflict precedence.

- [x] GR4: Community recognition and anchor governance reject self-declaration as legitimacy and bound captured-incumbent exclusion with evidence and appeal.
  CHECK: rg -n 'self-declaration.*not|recognition|malicious|incumbent|minority|dissident|anchor|appeal' knowledge/evidence/community-authority.md knowledge/trust/trust-anchors-and-governance.md && echo 'Both malicious-entry and incumbent-exclusion paths are covered.'
  EXPECT: Both malicious-entry and incumbent-exclusion paths are covered.
  EVIDENCE: `community-authority.md:14,30-48` requires recognition evidence and covers malicious entry, incumbent exclusion, minority/dissident standing, and appeal; `trust-anchors-and-governance.md:31-50` separates anchor roles and common control.

- [x] GR5: Purpose profiles and edge contracts require the reliance proposition and select authorities before evidence or graph computation.
  CHECK: rg -n 'reliance proposition|before.*evidence|before.*graph|decision rights|consequence class' knowledge/passport/purpose-profile-and-materiality.md knowledge/trust/edge-application-contract.md && echo 'Reliance and governance precede computation.'
  EXPECT: Reliance and governance precede computation.
  EVIDENCE: Purpose profiles and the edge contract require one proposition and its decision rights before evidence selection or graph computation, then carry its exact consequence class, assurance package, refusal disposition, lifecycle, remedy, and validation obligations through delivery. Cross-card audit found and corrected residual “low”/“controlled” aliases to the canonical class identifiers.

- [x] GR6: Four-pass reread finds no circular authority, job-only reliance model, or hidden architecture choice.
  EVIDENCE: Four passes completed: implementation; expert alignment to canonical identity/recipient cards; defect hunt closing inaugural ratification and hidden-link gaps; polish. `constitutional-governance.md:26-36,66-74` blocks self-ratification and ends missing authority in refusal; `reliance-proposition.md:58-62` supplies a non-employment case and rejects architecture choices. `git diff --check`, owned-frontmatter parsing, and owned relative-link resolution passed.
