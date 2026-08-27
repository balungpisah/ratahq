# Gates: reliance proposition and constitutional governance

Scope: Resolve B1, B4, M15, and the governance portions of M7/M8/M11 without selecting implementation architecture.

- [x] GR1: The bounded reliance proposition defines every party, entrusted act, expected behavior, protected resource, conditions, time, reversibility, consequence class, and exact decision, with field-to-policy effects.
  CHECK: rg -n 'Relying party|Entrusted act|Expected behavior|Beneficiary|Harmed part|Reversibility|Consequence class|Decision informed|Field-to-policy' knowledge/trust/reliance-proposition.md && echo 'Matching canonical fields and effects.'
  EXPECT: Matching canonical fields and effects.
  EVIDENCE: The canonical and field-to-policy tables bind every field to evidence, graph eligibility, output, recipient duty, and validation. The consequence table maps the three classes to their assurance packages with strictest-factor and anti-splitting rules. The Common-view class now declares its complete system surface; every access names and authenticates a relying party, and material shortlisting is refused before selection. `python3 scripts/check_review_rectification.py knowledge --check reliance` reports `RELIANCE PROPOSITION SHAPE: present`.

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
  EVIDENCE: Purpose profiles and the edge contract require one proposition and its decision rights before evidence selection or graph computation, then carry consequence, assurance, refusal, lifecycle, remedy, and validation through delivery. The edge contract additionally forbids Common standing from deciding who receives a recipient proposition and classifies the complete selection effect before filtering.

- [x] GR6: Four-pass reread finds no circular authority, job-only reliance model, or hidden architecture choice.
  EVIDENCE: The renewed four-pass audit traced proposition→classification→authority→recipient access, replayed IR-B1 and IR-M1, checked the mutual-aid non-employment example, and searched for architecture-readiness overclaim. Authority terminates in chartered roles and refusal; re-entry renews the same five permissions; no mechanism, stack, or formula is selected. `git diff --check` and the full OKF/link checker pass.
