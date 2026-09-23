# Gates: production-admission preparation root

Scope: Complete repository-owned production preparation under the owner-delegated AI policy while preserving the truth of review and operational evidence.

- [x] R1: Engineering mechanisms and evidence collection are executable.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-admission/leaf-engineering.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay reports `ALL MET (3 met)` after configuration parsing, pinned-tool validation, live private-container startup, rule loading, evidence-ledger validation, and mutation controls.

- [x] R2: Operations agreements and procedures are complete templates with unresolved assignments visible.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-admission/leaf-operations.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay reports `ALL MET (3 met)` for on-call/escalation/communications and access/rotation/break-glass/custody preparation; all real holders, channels and drill evidence remain visibly unassigned.

- [x] R3: Governance permits AI production approval with optional external assurance and actual review/operating evidence still required.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-admission/leaf-governance.md
  EXPECT: /ALL MET/
  EVIDENCE: The governance leaf has four preparation gates covering the v2 policy, honest templates, operational custody and AI-only admission regressions. No actual production review or custody act is asserted.

- [x] R4: The aggregate preparation gate passes and reports NOT_ADMITTED until actual review and operational evidence are supplied.
  CHECK: scripts/production-admission/check-all.sh
  EXPECT: PRODUCTION_ADMISSION_PREPARATION_OK and PRODUCTION_ADMISSION_STATUS: NOT_ADMITTED
  EVIDENCE: The 2026-09-02 aggregate passed configuration validation and preparation. On 2026-09-23 all 32 admission tests, document checks and the full repository aggregate passed; the separate pinned Docker configuration replay was stopped after its Prometheus v3.5.0 image download stalled for twelve minutes, so no new pass is claimed for that replay. The repository template remains NOT_ADMITTED; deployment uses the separate `--require-admitted` gate.
