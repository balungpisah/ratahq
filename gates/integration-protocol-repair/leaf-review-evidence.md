# Gates: cold-review preservation and finding reconciliation

Scope: Preserve the exact rejected review, repair every actionable finding, and state research-reader evidence honestly.

- [x] R1: The 329-line rejected review of `b9a542c…` is preserved verbatim and bound to its exact commit and SHA-256.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check review
  EXPECT: /REJECTED INTEGRATION REVIEWS: exact artifacts reconciled/
  EVIDENCE: The repair checker verifies exact commit `b9a542c6e27ffdd468ac398b2468b723027e353f`, 329 lines, and SHA-256 `55d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103`; `cmp` against the original temporary artifact returned identical.

- [x] R2: Every finding in the `b9a542c…`, `3a7db4e…`, and `7f2351b…` rejected reviews maps to one explicit repair with authoritative current-card links and validation evidence.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check review
  EXPECT: /REJECTED INTEGRATION REVIEWS: exact artifacts reconciled/
  EVIDENCE: Three reconciliation registers contain one disposition table row per IP/FIP/RIR finding, including one disposition table row per IP-N01 through IP-N04 and all FIP/RIR notes. The checker verifies the registers' reviewed commits and every required row, current-authority link and stated validation obligation.

- [x] R3: IP-m01 narrows or preserves the six reader records at their real reproducibility level; no page-complete provenance is invented.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check review
  EXPECT: /REJECTED INTEGRATION REVIEWS: exact artifacts reconciled/
  EVIDENCE: Research and ledger label all six as agent-reported full-text/synthesis-only and explicitly disclose absent raw transcript, PDF digest and page-span evidence while retaining exact 38/38 accounting.

- [x] R4: Review notes and accepted non-findings are retained with explicit current dispositions rather than silently discarded.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check review
  EXPECT: /REJECTED INTEGRATION REVIEWS: exact artifacts reconciled/
  EVIDENCE: The final reconciliation retains one disposition row per RIR-N01 through RIR-N05 for the one-human ontology, immutable application ownership, sole Operation model, subjectless workload OAuth and ordinary event path; prior IP/FIP notes remain retained in their corresponding registers.

- [x] R5: Scenarios, checkers and destructive mutations make every repaired structural boundary executable as documentation evidence while independent review remains the semantic gate.
  CHECK: bash scripts/test_integration_protocol_repair_checks.sh
  EXPECT: /INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK/
  EVIDENCE: The checker reports reviewed declared-consumer inventories and explicitly says textual/structural alarms are not semantic proof. Its destructive suite passes 69 removal/additive contradiction mutations spanning all three rejected reviews. N6 remains the independent semantic gate.
