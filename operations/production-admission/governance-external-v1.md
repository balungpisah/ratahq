# Production admission governance contract

Status: optional external schema-1 contract; not an approval. The active AI route is documented in `governance.md`.

This contract governs the exact candidate described in
`admission-decision.external-v1.json.example`. It must be copied into an external, access-controlled
decision system, completed with real evidence, and signed by accountable people through the
organization's approved signature mechanism. Do not put live identities, credentials, private
keys, recovery shares, bootstrap content, or database URLs in this repository.

**Proof boundary.** Repository authorship, repository history, JSON text, typed names, or
template completion cannot prove reviewer independence, key custody, a witnessed act, or a
signature. `UNASSIGNED` is mandatory for every human and signature field in repository
templates. A production claim requires externally verifiable identities, organizational
authority, signatures, timestamps, and evidence receipts. A self-review, an unsigned review,
an expired review, or any unresolved binding mismatch fails closed.

## 1. Common packet and immutable candidate binding

Open one admission packet ID in the decision system. Before either review begins, freeze and
record all of the following with lowercase SHA-256 digests (or an immutable OCI digest where
specified):

- source repository and commit; candidate/version; workflow run and builder identity;
- OCI image repository and `sha256` digest, SBOM digest, provenance-attestation digest,
  signature-verification receipt digest, and vulnerability-report digest;
- production JSON config digest, with secret references but no secret values;
- ordered migration manifest digest and each migration identifier/content digest;
- deployment/ingress/observability manifest-set digest;
- genesis-plan, management-bootstrap, and custody-bundle digests (never their protected
  contents); and
- an evidence-index digest whose immutable entries identify each gate command, result,
  timestamp, environment, issuer, and artifact digest, plus environment deployment, TLS,
  time-health, paging, encrypted-backup restore, restart, isolation, and redaction evidence.

The packet must identify the target environment, database/schema, issuer origin, admission
window, and change ticket. Canonicalization used to compute every file or set digest must be
stated. A digest mismatch, mutable evidence URL without an immutable receipt, changed migration
order, image/tag substitution, config change, or evidence-index change invalidates reviews and
the decision. Tags and filenames are not artifact identities.

## 2. Independent reviews

Security and privacy reviews are separate records and separate decisions. For each, record:

1. a stable review ID, review version, packet ID, exact candidate bindings, start/completion
   time, `valid_from`, `expires_at`, and status (`approved`, `approved-with-residual-risk`, or
   `rejected`);
2. reviewer legal identity, organization, role/title, contact reference, competence basis,
   engagement reference, and signature; and the reviewer's explicit declarations that they
   did not author or approve the reviewed implementation, do not report to its delivery owner,
   have no contingent compensation or material conflict, controlled their own methods and
   conclusion, and have disclosed every remaining conflict;
3. accountable review-sponsor identity/signature, evidence supplied and independently
   obtained, methods used, exclusions, assumptions, sampling limits, and inaccessible evidence;
4. a bounded scope matrix marking every required topic `examined`, `not-applicable` with
   rationale, or `not-examined` (which prevents approval); and
5. every finding and observation in a stable finding ledger.

### Security minimum scope

Threat model and trust boundaries; authentication/assertion replay; authorization, epochs and
management lifecycle; tenant/application isolation and non-enumeration; genesis/bootstrap and
sealed-state integrity; custody and rotation; PostgreSQL least privilege, migrations and
commit ambiguity; API/input/idempotency bounds; dependency, SBOM, image, provenance and
signature scans; TLS, ingress and secret delivery; logs/metrics redaction; time health;
backup/restore and restart; incident containment/revocation; and rollback/refusal behavior.

### Privacy minimum scope

Data inventory and classification; purposes and lawful basis; collection/data minimization;
tenant boundaries; submitted evidence and derived manifests; identifiers, logs, metrics and
request IDs; retention/deletion for operations, assertions, tokens, backups and protected
inputs; access and role separation; disclosure/processors and transfer boundaries; data-subject
request handling where applicable; incident/breach handling; restore copies; redaction; and
the privacy effect of contextual abstention and non-enumerating refusals.

### Findings and residual risk

Finding IDs are immutable and review-prefixed (for example `SEC-2026-001` or
`PRI-2026-001`); never renumber, delete, or reuse them. Each entry records severity, affected
binding/scope, evidence, description, exploit/privacy impact, owner, required action, due date,
and state. Allowed dispositions are `remediated-verified`, `accepted-residual-risk`,
`not-applicable`, or `open-blocking`. Remediation requires independent retest evidence and the
reviewer's signed verification. `not-applicable` requires reviewer rationale.

Residual-risk acceptance is finding-specific and records the remaining risk, affected people
and systems, likelihood/impact, compensating controls, monitoring, expiry, revocation criteria,
and an authorized risk owner's identity, authority basis, timestamp, and signature. A reviewer
cannot accept business risk. Critical/high findings, privacy-law noncompliance, missing
evidence, `open-blocking` findings, or expired acceptance block admission unless an external
policy explicitly authorizes that exact exception and its signed exception receipt is bound.

### Expiry and re-review triggers

Each review expires no later than the organization's policy permits. Re-review is immediate,
regardless of date, after any candidate-binding change; new or reordered migration; dependency
or base-image change; material vulnerability; security/privacy incident; suspected key or
bootstrap exposure; authority/custody model or role change; data-purpose/category/retention,
processor, region, ingress/TLS, backup, logging, identity-provider, or threat-model change;
failed restore/restart/isolation/redaction control; finding evidence invalidation; or reviewer
independence/conflict challenge. The admission owner must record trigger evaluation and may not
self-waive a trigger.

## 3. Bootstrap, manager, and custody-key ceremony

Run a separately authorized ceremony for each key class: bootstrap authority, manager
authority, and service custody keys (`state_binding`, which signs the authority head; the
`authority_integrity` secret that keys the authority-row MACs and head tag; the
`history_cursor_secret`; the separate handle-derivation key; and the evidence secrets as
applicable). The composite-snapshot keys `identity_snapshot` and `registry_snapshot` are
retired and must not be generated or carried in a custody bundle.
One ceremony may share a session only if each class has
separate records, approvals, inventories, lifecycle outcomes, and abort decisions.

Four roles are mandatory and role assignments must be declared before access:

- **Approver:** authorizes purpose, algorithm/policy, participants, environment and activation.
- **Custodian:** controls key material, shares, storage tokens, sealed packages and backups.
- **Executor:** operates approved tooling and performs generation/import/activation/revocation.
- **Witness:** independently observes, reconciles the record, challenges deviations and signs.

No person may fill more than one of these roles in a ceremony. The approver may not handle key
material; the executor may not approve their own actions; a custodian may not unilaterally
reconstruct or activate; and the witness may not operate tooling or hold a share. Record
identity, organization, authority basis, role, independence/conflict declaration, attendance
times and signature for every participant. Enforce the external policy's quorum and dual
control. Observers have no authority.

The approved plan must state key purpose and identifier, algorithm/parameters, generation
boundary (HSM/KMS/offline device), non-exportability, owners, quorum, validity/rotation,
destinations, backup/recovery design, activation preconditions, revocation/destruction method,
communications, clean-room controls, commands/tool versions, expected public fingerprints,
rollback limitations, and abort criteria. Never record secret values, seed material, PINs,
shares, plaintext bootstrap packages, or unredacted command output.

Maintain an append-only event ledger with stable event IDs, sequence, planned/actual time,
actor role, witness, key class/ID, source/destination asset IDs, safe public fingerprint or
ciphertext digest, evidence receipt, outcome, deviation and signatures. It must include:

- **generation:** approved mechanism, entropy/attestation receipt, algorithm, public
  fingerprint, non-exportability result, and destruction of transient material;
- **transfer:** sender/receiver dual acknowledgement, sealed ciphertext/package digest,
  channel, source/destination custody, tamper checks, and deletion from staging;
- **backup/recovery:** encrypted backup asset IDs, independent custody locations, quorum,
  checksum, access policy, restore test, retention and inventory reconciliation;
- **activation:** exact candidate/config/bootstrap/custody bindings, preflight and public-key
  match, activation time/epoch, service readiness result, and previous-key state;
- **revocation:** trigger/authorization, provider/HSM status, authority epoch, ingress
  containment if needed, token/assertion consequences, completion evidence and propagation;
- **destruction:** approved assets and copies, method, HSM/KMS deletion evidence, backup/share
  reconciliation, executor/custodian attestations and witness verification; and
- **abort:** trigger, last successful step, material possibly exposed or created, containment,
  inventory, destruction/quarantine, service state, incident link, restart prohibition and
  fresh-approval requirement.

Any unplanned access, missing participant/quorum, fingerprint/digest mismatch, tool/command
deviation, evidence failure, suspected exposure, failed transfer/backup/activation, or inability
to account for every copy aborts the ceremony. Abort is a terminal recorded outcome for that
attempt; do not edit it into success. Reconcile all key/package/backup assets at close and have
all four roles sign the ceremony outcome externally.

## 4. Signed release admission

The admission decision is fail-closed. `admitted` may become true only when both current,
independent reviews approve the exact bindings; all findings have permitted, current
dispositions; every residual risk has valid authorized acceptance; all three ceremony records
completed successfully; production integration evidence is present; no re-review trigger is
open; and every required signer has verified the evidence-index digest.

At minimum, distinct accountable security, privacy, operations/custody, and release-authority
signers attest their domain and the complete binding. Signatures must be externally verifiable
and bind signer identity/organization/authority, decision ID, decision (`admit` or `reject`),
exact candidate and evidence-index digests, target environment, signed time, expiry, and
signature/receipt identifier. The release authority cannot also be the executor or sole
custodian for this release. Organization policy may require further separation.

The decision records `valid_from`, `expires_at`, a bounded deployment window, and a one-time or
bounded rollout scope. Missing/invalid signatures, `UNASSIGNED`, false prerequisites, expired
inputs, target drift, or contradictory decisions mean **not admitted**. Deployment must verify
the signed external record before migration and activation, then record the deployment receipt.
Any expiry or re-review trigger suspends further rollout and requires a new bound decision;
an incident may additionally require containment or revocation. Never infer admission from a
repository file, passing local gate, typed name, checked box, or completed example.
