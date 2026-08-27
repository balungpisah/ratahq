# Gates: security, privacy, data governance, compliance, and incidents

Scope: Production-readiness obligations for protecting people, evidence, credentials, systems, and accountable operation.

- [x] S1: Security architecture covers assets, actors, trust zones, threat modeling, least privilege, isolation, secure defaults, vulnerability management, penetration testing, and accepted residual risk.
  CHECK: test -f knowledge/operations/security-and-privacy-engineering.md && rg -n 'Assets|Trust zones|least privilege|secure default|vulnerabilit|penetration|residual risk' knowledge/operations/security-and-privacy-engineering.md
  EXPECT: Security architecture and evidence obligations are explicit.
  EVIDENCE: Parent replay: `S1_OK`; security assets, zones, isolation, secure defaults, testing, and residual-risk evidence are explicit.

- [x] S2: Cryptographic custody covers secrets, keys, signing, encryption, rotation, revocation, hardware-backed options, backup, break-glass use, and algorithm migration without claiming cryptography solves trust.
  CHECK: test -f knowledge/operations/cryptographic-key-and-secret-custody.md && rg -n 'secret|key|sign|encrypt|rotation|revocation|hardware|backup|break-glass|algorithm migration' knowledge/operations/cryptographic-key-and-secret-custody.md
  EXPECT: Key and secret lifecycle is complete.
  EVIDENCE: Parent replay: `S2_OK`; secret and key lifecycle, break-glass, backup, revocation, rotation, and algorithm migration are explicit.

- [x] S3: Data governance covers classification, minimization, provenance, integrity, residency, retention, erasure, legal hold, backups, restore, export, portability, deletion verification, and derived-data propagation.
  CHECK: test -f knowledge/operations/data-governance-residency-and-lifecycle.md && rg -n 'classification|minimization|provenance|integrity|residency|retention|erasure|legal hold|backup|restore|export|portability|deletion' knowledge/operations/data-governance-residency-and-lifecycle.md
  EXPECT: Data lifecycle and jurisdictional controls are explicit.
  EVIDENCE: Parent replay: `S3_OK`; classification through derived-data deletion and restore verification are explicit.

- [x] S4: Audit evidence is tamper-evident, privacy-bounded, access-controlled, retention-governed, time-synchronized, exportable, and tied to actor and policy versions.
  CHECK: test -f knowledge/operations/audit-evidence-and-accountability.md && rg -n 'tamper|privacy|access|retention|time|export|actor|policy version' knowledge/operations/audit-evidence-and-accountability.md
  EXPECT: Audit evidence is useful without becoming an ambient dossier.
  EVIDENCE: Parent replay: `S4_OK`; privacy-bounded tamper evidence, time, actor/policy binding, retention, access, and export are explicit.

- [x] S5: Abuse, fraud, safety, incident response, breach notification, forensics, containment, recovery, postmortem, and affected-person remedy have owned procedures and anti-abuse limits.
  CHECK: test -f knowledge/operations/abuse-safety-and-incident-response.md && rg -n 'abuse|fraud|incident|breach|forensic|contain|recover|postmortem|remedy|reporting abuse' knowledge/operations/abuse-safety-and-incident-response.md
  EXPECT: Prevention, response, and abuse-of-process constraints are explicit.
  EVIDENCE: Parent replay: `S5_OK`; abuse safeguards, incident response, forensics, recovery, postmortem, and remedy are explicit.

- [x] S6: Compliance readiness separates jurisdiction-specific legal advice from system evidence and covers privacy rights, accessibility, records, contracts, subprocessors, cross-border transfer, and scheduled review.
  CHECK: test -f knowledge/operations/compliance-accessibility-and-assurance.md && rg -n 'jurisdiction|legal advice|privacy rights|accessibility|record|contract|subprocessor|cross-border|review' knowledge/operations/compliance-accessibility-and-assurance.md
  EXPECT: Compliance evidence and nonclaim boundaries are explicit.
  EVIDENCE: Parent replay: `S6_OK`; applicability/counsel boundaries, privacy rights, accessibility, contracts, subprocessors, transfers, and review are explicit.
