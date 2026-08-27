# Gates: reliance proposition and constitutional governance

Scope: Resolve B1, B4, M15, and the governance portions of M7/M8/M11 without selecting implementation architecture.

- [x] GR1: The bounded reliance proposition defines every party, entrusted act, expected behavior, protected resource, conditions, time, reversibility, consequence class, and exact decision, with field-to-policy effects.
  CHECK: rg -n 'Relying party|Entrusted act|Expected behavior|Beneficiary|Harmed part|Reversibility|Consequence class|Decision informed|Field-to-policy' knowledge/trust/reliance-proposition.md && echo 'Matching canonical fields and effects.'
  EXPECT: Matching canonical fields and effects.
  EVIDENCE: The canonical and field-to-policy tables now include a like-unit maximum tolerated residual influence or justified `not applicable`. Common access declares subject-presentation, viewer admission, per-target grants, finite scale, target selection, copying, and remedy. Material/high derivations pass a Common-removal dependency counterfactual rather than merely avoiding serialized import. The reliance shape checker passes.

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
  EVIDENCE: Purpose profiles and the edge contract carry the complete proposition, including residual-influence tolerance, before evidence or graph work. The edge contract forbids directory/bulk Common access and requires Common independence before any material filter. Decision rights assign subject grant, viewer admission, risk-policy tolerance, model-risk evaluation, operator comparison, independent review, and refusal.

- [x] GR6: Four-pass reread finds no circular authority, job-only reliance model, or hidden architecture choice.
  EVIDENCE: The renewed audit traced proposition→class/access/tolerance→derivation→recipient and replayed FR-B1–B3. It verified that policy and evaluation authorities are separated, subject disclosure does not become computation authority, and Common-removal review cannot authorize itself. Measure choice, numeric thresholds, grant technology, graph/formula, and stack remain open. The mutual-aid and S34 journeys are nonemployment cases; OKF/link and diff checks pass.
