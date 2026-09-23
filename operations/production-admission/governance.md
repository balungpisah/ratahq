# Production admission: owner-delegated AI review

Status: active admission policy; the repository's candidate is **NOT_ADMITTED**.

The repository owner has authorized production release through a disclosed AI reviewer.
Schema 2 of the admission packet selects `owner-delegated-ai`. External reviewers,
external approval signatures, external custody organizations, and external witnesses are
**optional assurance**. An AI reviewer can approve security, privacy, and the final production
admission decision. It may work in the owner's workspace and may have contributed to the code;
it must disclose that common control and any other conflicts. No separate organization or
AI-exclusive signing key is required.

The exact [policy](review-policy.json) is hash-pinned by the verifier. This policy supersedes
requirements for independent release reviewers and external admission signatures in the
production-readiness, deployment, and supply-chain cards for `production-ratahq-core` releases.
Operational evidence and unresolved defects remain release conditions.

**Proof boundary.** Repository history and hashes cannot prove reviewer independence, legal
identity, exclusive key custody, or that an observation actually occurred. V2 is an owner-controlled
approval system: the owner controls the policy, reports, evidence, and verifier. The checker
validates bindings, findings, coverage, and evidence availability; the AI reviewer must examine
the contents and judge their adequacy. Never describe a v2 decision as independent certification.

## 1. Candidate and evidence binding

Copy [evidence.json](evidence.json) to an access-controlled release evidence directory. Freeze the
source commit, OCI `sha256` image digest, and environment. Record the exact policy SHA-256. Keep
config, ordered migrations, deployment, SBOM, provenance, scan, bootstrap and key-inventory
digests in the engineering and custody evidence. Changed artifacts or bindings require renewed
reviews. Actual deployment must compare the packet with its intended target.

The 22-control inventory contains six preparation controls, thirteen required release controls,
and three optional external-assurance controls. Required controls include signed-image
verification, real ingress/TLS and secret-delivery checks, clock observations, alert delivery,
encrypted backup restore, assigned operators, escalation channels, access/break-glass drills,
governed key custody, a custody ceremony record, and three AI review reports. Image signing is
still required; an external approval signer is optional. Custody and observation may be performed
by the operator's organization. External participants are not required.

Each verified control records `artifact_sha256`, `observed_at`, `expires_at`, `environment`,
`issuer`, `immutable_uri`, `verification`, `source_commit`, and `image_digest`. Artifacts are local
regular files inside the supplied evidence root. Download remote evidence before verification.
Expiry must follow observation; observations cannot be future-dated and evidence cannot be
expired. A hash alone does not prove an issuer's claim. The review must inspect raw results.

## 2. AI security and privacy reviews

Use [security-review.json.example](security-review.json.example) and
[privacy-review.json.example](privacy-review.json.example). These are structured review reports,
hashed directly into the evidence packet. They begin at `REFUSE` with unexamined coverage.
The same AI agent may perform both reviews and the final admission review. Record its actual
identity/model/session reference, delegated authority, conflicts, and limitations. Set
organizational independence and exclusive key custody to `not-claimed`.

### Security minimum scope

Trust boundaries; authentication and replay; authorization and management; tenant isolation;
cryptographic custody; supply chain and configuration; ingress and input bounds; logging and
redaction; time health; restore and restart; incident response and rollback. The template contains
the exact topic IDs checked by the verifier.

### Privacy minimum scope

Data inventory and purpose; minimization and tenant boundaries; identifiers, logs and metrics;
retention and deletion; access and disclosure; processors and regions; rights and incidents;
restore and redaction. Record limitations and unresolved applicable obligations in the findings.

Each coverage topic is `examined` or `not-applicable`, with a substantive rationale and references
to retained check evidence. `not-examined` blocks approval. Each check records `id`, `command`,
`outcome`, `immutable_uri`, and `artifact_sha256`. Recorded commands are evidence descriptions;
the verifier never executes commands found in a report. Actual commands and observations must be
reproduced or inspected by the reviewer. Every registered check must pass.

Maintain a **stable finding ledger**. Each finding has `id`, `severity` (`Blocker`, `Major`, `Minor`,
or `Note`), `status` (`resolved` or `unresolved`), `description`, `evidence` (including file:line or
artifact references), and `resolution` (null while unresolved; retest evidence when resolved).
Do not omit findings to obtain approval. The verifier derives unresolved counts from the ledger.
`APPROVE` requires zero unresolved Blockers and Majors. Residual-risk acceptance for lesser
findings belongs to the owner and must be documented; it cannot waive a Blocker or Major.

Re-review is immediate after a source/image/environment, config, migration, evidence, material
vulnerability, custody, data-purpose, retention, or threat-model change. Every report's observation
and expiry must match its evidence entry. Extending the entry alone does not extend a review.

## 3. Bootstrap, manager, and custody-key ceremony

The operator must retain actual records for bootstrap authority, manager authority, and service
custody keys. Local custody is permitted. The AI reviewer checks redacted evidence and does not
claim to hold keys or witness an act it did not observe.

- **Approver:** the repository owner's delegated AI reviewer may approve the recorded plan and
  evaluate completion; a separate external approver is optional.
- **Custodian:** the named operator controls material, storage, permissions, inventory and backups.
- **Executor:** a named operator runs supported tooling and records results.
- **Witness:** an external witness is optional; record `not-witnessed` when absent.

Record role combinations and common control honestly. Operational dual control specified by the
custody mechanism remains required, but participants may be internal. Keep the event ledger for
**generation:** mechanism and public fingerprints; **transfer:** encrypted handoff and integrity;
**backup/recovery:** encrypted inventory and restore; **activation:** candidate binding and readiness;
**revocation:** authority and old-key refusal; **destruction:** copies and inventory reconciliation;
and **abort:** failed step, containment and disposition. Record inapplicable lifecycle events with
rationale. Never include secret values, recovery shares, bootstrap content or private keys.
Unsupported transitions, exposure, failed recovery, or missing required custody evidence block
admission. An aborted attempt cannot be edited into success.

## 4. AI release admission

Use [admission-decision.json.example](admission-decision.json.example) for the final AI review. Its
coverage must examine engineering evidence, operational ownership, key custody, both technical
reviews, rollback/rollout, and the production-readiness checklist's applicability and evidence.
Admission coverage cannot be marked inapplicable. All thirteen required controls must be
`verified`; changing `release_required` cannot waive one. The decision is fail-closed.

Security and privacy reports bind the evidence index of the ten operational controls. The final
admission report also binds both review artifacts (twelve controls). The final report excludes
itself from its index to avoid circular hashes. Index rows contain the control ID and all nine
evidence fields, sorted by control ID, serialized as sorted-key minified JSON with ASCII escaping
(`ensure_ascii=True`), no trailing newline, and UTF-8 encoding, then SHA-256 hashed. This is
distinct from the v1 signed receipt. To obtain the index after validating the
available evidence, run the checker with `--print-ai-evidence-index review` or `admission`.

Complete the reports in this order: operational evidence, security/privacy reviews, final
admission review. Set each report's `evidence_index_sha256`, hash the completed report, and attach
it as the corresponding verified control. Keep the packet `NOT_ADMITTED` during assembly. Once
the final review approves, set `admission_status` to `ADMITTED` and use the release gate:

```sh
python3 scripts/production-admission/check_evidence_packet.py /release-evidence/evidence.json \
  --artifact-root /release-evidence --require-admitted \
  --expected-source-commit "$RELEASE_COMMIT" \
  --expected-image-digest "$RELEASE_IMAGE_DIGEST" \
  --expected-environment "$RELEASE_ENVIRONMENT"
```

The expected values come from the deployment's selected target. Release mode uses the current
clock and refuses the offline `--now` and `--self-test` options. A preparation-only packet,
target mismatch, missing/expired evidence, report mutation, unresolved Blocker/Major, incomplete
coverage, or failed check refuses the release. Ordinary schema validation can succeed for
`NOT_ADMITTED`; deployment must use `--require-admitted` and check its exit status. The verifier
does not deploy anything. Preserve the validated packet and report hashes with the deployment
receipt. The decision covers only the identified core release and environment; it does not enable
experimental standing propagation, ratify a scientific claim, or replace capability-specific
runtime authorization.

## 5. Optional external assurance and legacy v1

The three `governance.independent-*-review` / `governance.signed-admission` controls are optional
in v2 and may remain pending. Optional entries promoted to verified must still contain valid,
current, candidate-bound evidence. Retain outside review or witness receipts when available.

The [external v1 contract](governance-external-v1.md) and
[v1 decision template](admission-decision.external-v1.json.example) remain available for a release
that chooses the stronger external route. Schema 1 still requires all its original controls and
an externally verifiable Ed25519 receipt with an injected trusted public key. V1 signatures are
not v2 approvals. The standing-propagation v6/v7 campaign policies are separate scientific
protocols and do not grant production admission.
