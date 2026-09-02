# Gates: production-admission operations preparation

Scope: Supply complete, fillable operating agreements and procedures. Documents are preparation, not proof that people accepted roles or performed ceremonies.

- [x] O1: On-call ownership, escalation, incident command, and public/private status communication have explicit roles, severity rules, timers, handoffs, and evidence fields.
  CHECK: python3 scripts/production-admission/check_documents.py --operations
  EXPECT: PRODUCTION_OPERATIONS_DOCUMENTS_OK
  EVIDENCE: The checked operations agreement defines eleven primary/alternate roles, SEV-1 through SEV-4 timers, automatic escalation, synchronous handoff, incident command, private-channel controls, public-status authority, and a retained evidence header.

- [x] O2: Access review, secret rotation, break-glass, and bootstrap/manager-key transfer define inventories, dual control, revocation, rehearsal, reconciliation, and retained evidence.
  CHECK: python3 scripts/production-admission/check_documents.py --operations
  EXPECT: PRODUCTION_OPERATIONS_DOCUMENTS_OK
  EVIDENCE: The checked agreement specifies access/secret inventory fields and cadences, dual-controlled rotation and break-glass, a five-step bootstrap/manager transfer, abort/rollback constraints, reconciliation, technical rehearsal, retention, expiry, and re-review.

- [x] O3: The operations pack explicitly refuses production admission while accountable holders, channels, schedules, and drill evidence remain unassigned.
  CHECK: python3 scripts/production-admission/check_documents.py --operations
  EXPECT: PRODUCTION_OPERATIONS_DOCUMENTS_OK
  EVIDENCE: `role-roster.json.example` is machine-checked as `TEMPLATE_NOT_ADMISSION_EVIDENCE`/`NOT_ADMITTED`, requires all eleven primary and alternate roles, and leaves every human/channel/evidence field `UNASSIGNED`; the checker reports `PRODUCTION_OPERATIONS_DOCUMENTS_OK`.
