# Gates: production-admission engineering preparation

Scope: Make every repository-owned engineering control executable without claiming evidence from CI, DNS, a real host, or a production backup.

- [x] E1: The development-host Compose stack loads Prometheus rules and routes Alertmanager notifications through an explicitly configured receiver.
  CHECK: scripts/production-admission/check-engineering.sh
  EXPECT: PRODUCTION_ADMISSION_ENGINEERING_OK
  EVIDENCE: 2026-09-02 the gate validated Compose, Prometheus, all alert rules, and Alertmanager with their pinned container tools and reported `PRODUCTION_ADMISSION_ENGINEERING_OK`. A real two-container startup reached healthy state, loaded 5 groups/16 rules, and reported one active Alertmanager; test containers were then removed. The retained development receiver explicitly does not page a human.

- [x] E2: A bounded evidence collector verifies a signed image record, public TLS/edge health, host clock health, alert delivery, and isolated encrypted-backup restoration inputs without exposing secrets.
  CHECK: python3 scripts/production-admission/check_evidence_packet.py --self-test
  EXPECT: PRODUCTION_ADMISSION_EVIDENCE_CHECKER_OK
  EVIDENCE: The engineering procedure defines bounded capture for all five external evidence classes. The checker accepts the complete control inventory and its mutation tests refuse unsupported admission and evidence-free verification before reporting `PRODUCTION_ADMISSION_EVIDENCE_CHECKER_OK`.

- [x] E3: Machine-readable admission state distinguishes prepared mechanisms from externally verified evidence and defaults every real-environment gate to pending.
  CHECK: python3 scripts/production-admission/check_evidence_packet.py operations/production-admission/evidence.json
  EXPECT: PRODUCTION_ADMISSION_STATUS: NOT_ADMITTED
  EVIDENCE: The 19-control ledger records four engineering mechanisms plus the operations/governance packs as prepared and all 13 external release controls as pending; validation reports `PRODUCTION_ADMISSION_STATUS: NOT_ADMITTED`.
