# Evidence intake and live trust opinions — promotion decision

Date: 2026-11-10. Status: decided by the owner; recorded at `6741f80`. Statements below that cite
`a6a15d6` concern code `6741f80` did not change (evidence persistence, PostgreSQL reads, sealed
state).

This is the dated successor that
[`audit/2026-09-05/remediation/CANDIDATE-PROMOTION-DECISION.md`](../../audit/2026-09-05/remediation/CANDIDATE-PROMOTION-DECISION.md)
(2026-09-07, "RETAIN quarantine") requires before any of its rows is promoted. It replaces that
file's disposition for one row, **DurableEvidenceLedger (v2 evidence)**, and records a surface that
file did not name, live trust opinions. It does not re-decide the Phase 4/5 reliability-derivation
row or the room-moderation stewardship row.

Decision log: [`docs/plans/2026-11-10-codebase-untangling-pass-2.md`](../plans/2026-11-10-codebase-untangling-pass-2.md)
("Owner decisions for this pass"). Designs: [`2026-11-10-platform-trust-api.md`](../plans/2026-11-10-platform-trust-api.md)
and [`2026-11-10-trust-math-v2.md`](../plans/2026-11-10-trust-math-v2.md). Knowledge cards:
[evidence-flow trust](../../knowledge/trust/evidence-flow-trust.md) and
[live trust risk acceptance](../../knowledge/trust/live-trust-risk-acceptance-2026-11-10.md).

## What was promoted

| Route (under `/api/v1`) | What it does | Landed |
| --- | --- | --- |
| `POST /evidence/records` | one signed evidence record of the seven kinds (`event`, `assessment`, `outcome`, `resolution`, `boundary-action`, `safety-report`, `portable-claim`) into the tenant's durable evidence ledger | `46d3333`, review fixes `876ac2b` |
| `POST /evidence/transitions` | one signed lifecycle transition (`correction`, `withdrawal`, `dispute`, `appeal`, `revocation`, `erasure`, `re-entry`) | same |
| `POST /passport/trust-opinion` | a read: what this application's evidence says about one member in one context, from the community or a personal view | `6ba8f3c`, view-state caching `876ac2b` |

Both evidence routes take a `trust-submit` workload bearer and an `Idempotency-Key` header that
must equal the signed wire's own delivery key. They are the only public HTTP reach into the
evidence ledger. The Rust client and its CLI (`submit-evidence-record`,
`submit-evidence-transition`, `sign-evidence-record`, `sign-evidence-transition`) and the Elixir
SDK (`Session.submit_evidence_record/2`, `Session.submit_evidence_transition/2`) sign and send
evidence (`6cdbe8a`). No client has a trust-opinion function yet; the route is called directly.
The contract is [`api/production-consumer-v1/README.md`](../../api/production-consumer-v1/README.md)
("Platform evidence intake", "Live trust opinions").

## On whose decision

The owner approved, on 2026-11-10, a public route for platforms to submit the inputs of the
reliability calculation, recorded in the plan as replacing "the 2026-09-07 retain-quarantine
disposition for the evidence ledger once its named residual (EVIDENCE-UNBOUNDED-LIST) is cleared
by R4". The same day the owner decided the calculation is live, in these words:

> "it suppose to be 'live' right ? whats the uuse of offline calculation ? hence we choose rust to
> be able to calculate those chains or other algorithm quickly and correctly so we can serve more
> people"

> "we put algorithm to a good use, record and calculate network of people give trust to each
> other from small signals."

and set the order of work: foundation first and proven, hardening after ("w dont start from
scratch"). Later the same day the owner set who owns what:

> "the counting is Ratahq domain, the data feeding is platforms. so they can just directly use it
> without additional config."

The design was amended to match ([`2026-11-10-platform-trust-api.md`](../plans/2026-11-10-platform-trust-api.md)
§4 "Zero configuration by default" and §4a, `f84cda4`): built-in default parameters
`ratahq-trust-defaults/1`; each application's reserved platform handle as the default anchor and
default verifier; a release as an optional override; the abstention `no-platform-attestation` for a
community view that nothing seeds. **This is pending.** At `6741f80` the code still requires an
operator-signed release in the server's runtime configuration, admitted at a restart, before any
opinion is computed.

## The named residual is open

**EVIDENCE-UNBOUNDED-LIST is not cleared.** The 2026-09-07 file says a promotion decision must
clear its named residuals first, and the owner's approval of the route was worded the same way.
This promotion does not meet that condition: the routes landed before the hardening wave, on the
owner's later order of work (foundation first). State at `a6a15d6`:

- Narrowed: the PostgreSQL reads `list_evidence_records` / `list_evidence_transitions`
  (`engine/ratahq-store-postgres/src/evidence.rs`) are scoped `WHERE tenant_id = $1`, no longer
  store-global as the residual recorded on 2026-09-24.
- Still open: they `fetch_all` the tenant's complete history. A cold ledger open, and every new
  tenant journal head seen by the shared authenticated derivation cut
  (`open_authenticated_derivation_cut` in `engine/ratahq-service/src/evidence_persistence.rs`),
  reload and revalidate it whole. Memory and latency grow with the tenant's evidence history.
  The serving pool's `statement_timeout` (15 s, `engine/ratahq-store-postgres/src/connection.rs`)
  makes an oversized tenant fail closed; that is a refusal, not a fix.
- Scheduled: wave 3 of the pass (R4: one incremental authenticated view per tenant advanced by
  journal deltas, keyset-paged store reads). No capacity bound is stated or measured yet.

## Schema, migration and refusal note

- **Schemas**: `schemas/evidence-*.schema.json` (common, the seven record kinds, record and
  transition request/response) and `schemas/trust-opinion-request.schema.json` /
  `trust-opinion-response.schema.json`, with fixtures and `SHA256SUMS` in
  `api/production-consumer-v1/`.
- **Migration**: none for these routes. They use the evidence tables of migrations `0004` and
  `0005`. Migration `0009_authority_rows.sql` belongs to the separate authority-rows work.
- **Refusals**: seven registered evidence codes (`evidence-record-invalid`,
  `evidence-signature-refused`, `evidence-scope-refused`, `evidence-record-not-found`,
  `evidence-record-conflict`, `evidence-transition-forbidden`, `evidence-unavailable`), plus the
  existing `contextual-evidence-unconfigured`, `membership-not-admitted`,
  `owner-presentation-refused`, `idempotency-conflict` and `malformed-request`. A trust opinion
  without a serving release is not a refusal: `200` with the single abstention
  `release-unavailable` and no numbers.

## Trust model for platform-declared evidence

A platform is the authority for the evidence inside its own application. RataHQ records what the
platform declares, signed with the Ed25519 key the client registered for workload
authentication, verified against that client's currently registered key at its current key epoch
and re-checked once the write holds the tenant's ledger. Every submission's provenance channel is
`consumer-declaration`; every membership handle it names must be an Active member of its
application; every identifier lives in the application's namespace `<application_id>:`, so no
answer reveals whether another application's evidence exists; a workload can resolve or
transition only records its own application submitted, never an operator-signed one. The ledger's
actor rules keep the platform's own records consistent; they do not protect members from the
platform, which signs for every member it names.

At HEAD, trust opinions are computed only under a release the tenant's continuity governor signed
(`ratahq-trust-release/1`: parameters, anchors, optional verifiers, effective window; signed offline with `ratahq-api
trust-release sign`, installed in `contextual_evidence.trust_releases`, admitted at start), from the requesting
application's own Active evidence in the requested context, and are authorized exactly like the
passport projection. Under the pending zero-configuration design the platform is also its own
default root of trust and verifier. An opinion is per area and per view, never a universal score;
an abstention is not a low value.

## Independent reviews and what they changed

- **Trust math** (of `2756523`): every published number reproduced with a separate exact
  implementation, none wrong; three attack bounds of the first design broken. Corrected in
  `bb8c5f3`: a fact counts once at the weight of its most trusted reporter (before, zero-weight
  copies could shrink an honest report); referral uses only the source's own first-hand
  evidence, capped per polarity; the row budget scales by favourable evidence alone, so an
  unfavourable report raises nobody; the fake-account bound restated as what holds; parameter
  admission keeps production arithmetic in range; explanations withhold numbers with the values.
- **Evidence intake security** (of `46d3333`): changes requested; fixed in `876ac2b`. Delivery
  identity includes the application; every member a record names is admitted, not only the
  actor; workload submissions are `consumer-declaration` only and reach only their own
  application's workload records; stored entries (format `/3`) name the admitting authority — for
  a workload, client, key id, key epoch and verifying key inside the service MAC — and rebuild
  re-verifies the signature against it; `key_epoch` must equal the client's registered epoch and
  the key and enabled state are re-read under the tenant lock; a cold ledger open runs to
  completion in a supervised task.
- **Trust API** (of `6ba8f3c`): changes requested; the design was amended in `9efb3b6` (§3 of the
  design) and the code fixed in `6741f80`. A resolution counts only when its actor is one of the
  release's verifiers (the anchors when it names none), is neither the assessment's author nor its
  subject nor in either one's control group, and the outcome is Active, in the same application
  and context, about the same subject; verifiers that disagree leave the assessment unverified.
  Before, the assessed member or an account with no weight could refute an honest report and debit
  its author, and a second resolution by anyone could undo a verification. Evidence sources must
  be currently admitted members, and the set of non-admitted sources is part of the graph cache
  key; `disputed_excluded` counts disputes about the answer's subject only; a personal viewer
  without an established roster entry answers `viewer-control-unknown`; a release, anchor,
  verifier or decay bucket that changes during a read answers `release-unavailable`; trust work
  got its own two compute slots and a configurable cache (default 8 areas). Roster inference
  inside one tenant is stated in the contract and accepted for one tenant.

## Clean-cut consequences

The owner authorized a clean cut "on everything necessary"; no customers exist and the
development host is re-initialised, not migrated
([`operations/clean-cut-deployment.md`](../../operations/clean-cut-deployment.md)).

- Evidence persistence entries, transition entries, tombstones and state manifests are format
  `/3` (`ratahq-evidence-persistence-entry/3` and siblings). Older formats are refused by name, so
  an evidence ledger written before `876ac2b` on a development host does not open; re-initialise it.
- Sealed service-state formats will change again with the authority-rows work
  ([`2026-11-10-authority-rows-design.md`](../plans/2026-11-10-authority-rows-design.md): the
  composite snapshot becomes a signed head over rows). At `a6a15d6` the sealed composite (format
  10) is still the persisted authority.

## Observed while writing this record

The 2026-09-07 file's Phase 4/5 row names `ContextualAbstentionReason::PropagationNotAuthorized` as
the enforcement on the public consumer path. No such identifier exists under `engine/` at
`6741f80`; the contextual-orientation channel and `propagation-not-authorized` live only in the
experiment oracle (`experiments/standing-propagation-oracle/src/two_channel_passport.rs`). That row
is not re-decided here.

## What this does not do

- It does not clear EVIDENCE-UNBOUNDED-LIST, certify the trust model's usefulness for people, or
  claim production readiness.
- It does not promote the room-moderation stewardship bonus or open any production door of the
  experiment oracle.
- It does not admit evidence from other platforms into a trust graph.
