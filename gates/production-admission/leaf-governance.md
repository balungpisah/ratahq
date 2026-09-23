# Gates: production-admission governance preparation

Scope: Implement owner-delegated AI production admission with optional external assurance and current, bound operational evidence.

- [x] G1: AI security and privacy reviews have bounded scopes, retained evidence, disclosed common control, finding dispositions, and expiry.
  CHECK: python3 scripts/production-admission/check_documents.py --governance
  EXPECT: PRODUCTION_GOVERNANCE_DOCUMENTS_OK
  EVIDENCE: The v2 governance contract permits owner-delegated AI review. The policy digest, scope inventories and unapproved templates pass the document check; organizational independence and exclusive key custody are explicitly not claimed.

- [x] G2: Local custody records identify approval, custody and execution, disclose any absent external witness, and cover the full key lifecycle.
  CHECK: python3 scripts/production-admission/check_documents.py --governance
  EXPECT: PRODUCTION_GOVERNANCE_DOCUMENTS_OK
  EVIDENCE: The v2 contract permits internal custody and AI review with optional external witnesses, retaining actual lifecycle evidence and mechanism-required operational dual control. The stronger external v1 template remains available and unperformed.

- [x] G3: The AI admission decision is bound to the candidate and evidence, expiring, and cannot be satisfied by uncompleted templates.
  CHECK: python3 scripts/production-admission/check_documents.py --governance
  EXPECT: PRODUCTION_GOVERNANCE_DOCUMENTS_OK
  EVIDENCE: Three v2 report templates use REFUSE, null candidate/counts, unexamined scopes and no checks. The actual packet remains NOT_ADMITTED. The legacy external template still rejects and carries no identities or signatures.

- [x] G4: A complete AI-reviewed packet can pass without external signatures, while missing operational evidence, replayed reports, unresolved serious findings, and malformed artifacts refuse.
  CHECK: python3 scripts/production-admission/test_ai_admission.py
  EXPECT: /OK/
  EVIDENCE: Fifteen tests exercise the positive fictional AI admission and adversarial controls, target/policy/evidence mutation, coverage, findings, expiry, byte/depth caps and symlinks. All seventeen legacy admission tests also pass. Both suites are wired into aggregate checks.
