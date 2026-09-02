# Gates: production-admission governance preparation

Scope: Supply review, custody, and admission contracts while keeping independent decisions outside repository-owner control.

- [x] G1: Independent security and privacy reviews have bounded scopes, required evidence, reviewer-independence declarations, finding dispositions, expiry, and signatures.
  CHECK: python3 scripts/production-admission/check_documents.py --governance
  EXPECT: PRODUCTION_GOVERNANCE_DOCUMENTS_OK
  EVIDENCE: The checked governance contract separately bounds security and privacy scope, exact candidate/evidence bindings, reviewer identity/competence/independence, stable findings and residual-risk disposition, expiry, re-review triggers, and external signatures.

- [x] G2: The custody ceremony separates approval, custody, execution, and witness roles and records generation, transfer, backup, activation, revocation, destruction, and abort outcomes.
  CHECK: python3 scripts/production-admission/check_documents.py --governance
  EXPECT: PRODUCTION_GOVERNANCE_DOCUMENTS_OK
  EVIDENCE: The contract and machine-checked decision template define distinct approver, custodian, executor and witness roles plus complete event ledgers for bootstrap authority, manager authority and service custody keys; every ceremony remains `not-run`.

- [x] G3: The signed production-admission decision is fail-closed, exact-artifact-bound, expiring, and impossible to satisfy with repository-authored templates alone.
  CHECK: python3 scripts/production-admission/check_documents.py --governance
  EXPECT: PRODUCTION_GOVERNANCE_DOCUMENTS_OK
  EVIDENCE: The checked template binds source/image/SBOM/provenance/signature/scan/config/migration/deployment/genesis/bootstrap/custody/evidence digests, keeps all prerequisites false, requires four accountable external signatures, and is fixed to `draft-not-admitted`, `admitted: false`, and `decision: reject`; the checker reports `PRODUCTION_GOVERNANCE_DOCUMENTS_OK`.
