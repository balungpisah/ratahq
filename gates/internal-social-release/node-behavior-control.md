# Integration gates: behavior and control

- [x] BC1: All scenario treatments consume the same control/lifecycle semantics and no fixture-only control shortcut can authorize candidate credit.
  EVIDENCE: every gameplay control map passes through signed synthetic source-owner histories and production `CanonicalControlAuthority`; 45 candidate executions bind their authority-history digest. Unknown/revoked/deleted control refuses and fresh re-entry requires a newer signed epoch.
- [x] BC2: The development selector reruns against the completed scenario/control suite and either freezes a passing candidate or retains no-propagation.
  EVIDENCE: 48 structures × 4 confidence policies selected `social-r1of2-d1-l4-trim2--confidence-n4-delta1of20`; 22/22 matched candidate scenario outcomes pass the development harm ceiling. This development freeze never activates production.
- [x] BC3: Behavioral and control regressions pass together with direct-evidence preservation.
  EVIDENCE: gameplay, population, scenario-treatment, social-selection, two-channel, full oracle, engine/service/API, public-contract, and process-journey gates pass; direct development rows remain pinned to `a01c7a4fb60a6ff5c31a0b9bdfa0e3f1706a1af30e3553f136994ecdc9a84b9b`.
