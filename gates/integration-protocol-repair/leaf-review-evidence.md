# Gates: cold-review preservation and finding reconciliation

Scope: Preserve the exact rejected review, repair every actionable finding, and state research-reader evidence honestly.

- [x] R1: The 329-line rejected review of `b9a542c…` is preserved verbatim and bound to its exact commit and SHA-256.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check review
  EXPECT: /REJECTED INTEGRATION REVIEWS: exact artifacts reconciled/
  EVIDENCE: The repair checker verifies exact commit `b9a542c6e27ffdd468ac398b2468b723027e353f`, 329 lines, and SHA-256 `55d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103`; `cmp` against the original temporary artifact returned identical.

- [x] R2: IP-B01 and IP-M01 through IP-M06 each map to one explicit repair with authoritative current-card links and validation evidence, and the later `3a7db4e…` rejection is preserved and reconciled without hiding reopened defects.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check review
  EXPECT: /REJECTED INTEGRATION REVIEWS: exact artifacts reconciled/
  EVIDENCE: Both reconciliation registers contain exactly one disposition table row for every finding/note. The later register accepts FIP-B01, FIP-M01–M04 and FIP-m01–m03 while retaining all five strengths; exact-artifact and row checks pass.

- [x] R3: IP-m01 narrows or preserves the six reader records at their real reproducibility level; no page-complete provenance is invented.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check review
  EXPECT: /REJECTED INTEGRATION REVIEWS: exact artifacts reconciled/
  EVIDENCE: Research and ledger label all six as agent-reported full-text/synthesis-only and explicitly disclose absent raw transcript, PDF digest and page-span evidence while retaining exact 38/38 accounting.

- [x] R4: Review notes and accepted non-findings are retained with explicit current dispositions rather than silently discarded.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check review
  EXPECT: /REJECTED INTEGRATION REVIEWS: exact artifacts reconciled/
  EVIDENCE: The checker proves one disposition table row per IP-N01 through IP-N04 and FIP-N01 through FIP-N05. It does not overclaim one total textual occurrence.

- [x] R5: Scenarios, checkers and destructive mutations make every repaired structural boundary executable as documentation evidence while independent review remains the semantic gate.
  CHECK: bash scripts/test_integration_protocol_repair_checks.sh
  EXPECT: /INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK/
  EVIDENCE: The declared-consumer checker explicitly disclaims semantic proof and the expanded suite passes 45 destructive mutations covering every FIP blocker/major/minor, including additive contradictions in dependent cards.
