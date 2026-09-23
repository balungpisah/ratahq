---
type: Operations Model
title: Production AI admission policy
description: Owner-delegated AI review may approve core production releases with bound operational evidence; external assurance is optional.
tags:
  - operations
  - production
  - review
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Production AI admission policy

On 2026-09-23 the repository owner authorized changing production admission so AI review can
approve a release and external assurance is optional. The active packet schema is version 2,
profile `owner-delegated-ai`. The executable policy is
`operations/production-admission/review-policy.json`, SHA-256
`b5bc8b3112306191253a02e87eff417f54be28bcc72751c4929a6242b753eb1d`.

## Review authority

A disclosed AI agent may perform security review, privacy review, and the final admission review.
It may operate in the owner's workspace and may have contributed to implementation, provided
those conflicts are recorded. An independent organization, external approval signature,
external custodian, external witness, and an exclusively AI-controlled key are optional.
The report must declare that organizational independence and exclusive key custody are not claimed.
This rule supersedes external-review and external-signature requirements in the core production
release procedure. The owner retains responsibility for real operational assignments and evidence.

The owner controls policy, evidence, reports, and verifier. SHA-256 binds artifact bytes; it does
not authenticate their author or prove observations. The AI must examine actual evidence and
record limits. Approval requires zero unresolved Blockers and Majors; a rule amendment itself is
not an approving review. The stronger external v1 profile remains available with its signature
requirements and its own packet schema.

## Required release evidence

The thirteen required controls comprise ten operational evidence controls and three AI reports.
The operational controls cover signed images, ingress/TLS, clocks, alerts, encrypted restore,
assigned operators, escalation, access/break-glass drills, governed keys, and custody ceremonies.
External participants are optional; actual key handling and mechanism-required internal dual
control remain operational duties. The [readiness checklist](production-readiness-checklist.md)
still requires applicability decisions, current evidence and rollback readiness.

Reports identify the source commit, image digest, target environment, policy hash, reviewer,
observation/expiry, scope coverage, hashed check outputs, limitations, findings and verdict.
Security/privacy reports bind the ten operational controls; the final admission report also
binds both reviews. Its own bytes are excluded from its evidence index to avoid a circular hash.
Required controls cannot be demoted. Future or expired evidence, changed bindings, missing
artifacts, failed checks, incomplete scope or serious unresolved findings refuse admission.

## Executable checks

`scripts/production-admission/check_evidence_packet.py` validates both profiles. Production
deployment uses `--require-admitted` with `--expected-source-commit`, `--expected-image-digest`,
and `--expected-environment` from the deployment's intended target. Preparation validation can
succeed with `NOT_ADMITTED`; it never authorizes deployment. The procedure and three unapproved
report templates live under `operations/production-admission/`.

`scripts/production-admission/test_ai_admission.py` tests an entirely fictional complete AI packet
without external keys and adversarial policy, target, evidence, finding, coverage, expiry and
parser mutations. The existing v1 tests still verify its required Ed25519 receipt. Both suites
run in the aggregate gates. JSON bytes and nesting are capped before parsing; duplicate fields,
nonregular files and symlinks refuse.

## Scope

The policy admits the exact core release and environment only after review and operational
evidence pass. It does not activate experimental propagation, certify that propagation works,
replace application authorization, or turn local test output into production observations.
The [standing successor review policy](standing-successor-ai-review-policy.md) and frozen v6
campaign remain separate scientific contracts. Their external campaign requirements do not
prevent release of the core with propagation disabled.

The current production packet remains `NOT_ADMITTED` with no source/image/environment selected,
no operational release evidence attached, and no completed production AI review. The policy
removes the external-party dependency; completing a release still requires those concrete inputs.
