# Platform trust API — evidence intake and live trust opinions (design)

Date: 2026-11-10. Status: design for waves 5 and 6 of
`2026-11-10-codebase-untangling-pass-2.md`. Math: `2026-11-10-trust-math-v2.md`.

Goal, in the owner's words: platforms feed small signals about their members; RataHQ calculates;
a member gets help to decide how far to trust another member. Order of work: the foundation first
(a platform can send evidence and read a live trust opinion, proven end to end), hardening after.

## 1. What exists and what is missing

- Platforms can submit typed claims and read the passport projection (records and counts).
- The evidence ledger (`DurableEvidenceLedger`) holds the richer records the trust math needs —
  interaction events, assessments, outcomes, resolutions, portable claims — signed, authenticated,
  with lifecycle. Only the operator's offline tool can write to it.
- The engine can compute trust opinions (`ratahq_engine::trust`) from neutral inputs. Nothing in
  the service calls it.

Missing: (a) a public route to submit evidence, (b) the mapping from evidence records to the
engine's inputs, (c) a governed release (anchors and parameters) per platform and area, (d) a route
that serves opinions, (e) the same in the clients.

## 2. Evidence intake (wave 5)

**Routes** (under `/api/v1`, workload bearer token, submission scope, `Idempotency-Key` header):

- `POST /evidence/records` — one signed evidence record of any of the seven kinds.
- `POST /evidence/transitions` — one signed lifecycle transition (correction, withdrawal, dispute,
  appeal, revocation, erasure, re-entry).

**Who may submit what.** The authenticated workload's tenant and application must equal the
record envelope's. The record's `actor_handle` must be an active membership of that application
(same admission as claim submission). A platform cannot write evidence into another platform's
scope.

**Who signs.** The platform signs the evidence with the Ed25519 key it already registered for
workload authentication; the service verifies against that client's registered verifying key from
client authority (current, not revoked), and the stored entry names the signing key id. Operator
configured trusted signers keep working for the offline tool. One signing-message definition for
both.

**How it is stored.** Through one service function used by both the route and the operator tool:
authorize against the published read authority (no global writer lock), then take that tenant's
ledger handle (one in-process handle per tenant, behind an async mutex) and call
`DurableEvidenceLedger::admit` / `submit_transition`. Evidence admission is NOT wrapped in the
sealed-state commit: it has its own idempotency (delivery key) and its own atomic store write, and
must not pay the cost of the service snapshot.

**Answers.** `200` with `{ "result": { record reference, content digest, outcome:
"accepted" | "duplicate-delivery", ingestion time } }`. Refusals are typed problems from the closed
registry; evidence-specific refusals get registered codes (contract admission failure, signature
refused, foreign scope, lifecycle transition forbidden, capacity). No refusal reveals whether a
record of another platform exists.

**Contract.** `api/production-consumer-v1`: OpenAPI paths, request/response schemas, positive and
negative fixtures, problem types, checksums. Rust client and `ratahq-consumer` CLI commands; Elixir
SDK functions. The evidence wire schemas already exist as Rust types; their JSON Schemas are
published from the same shapes.

**Decision record.** This replaces the 2026-09-07 retain-quarantine disposition for the evidence
ledger. The named residual EVIDENCE-UNBOUNDED-LIST (full-tenant reads) is real and is the first
hardening item (wave 3 of the pass: incremental authenticated view and paged store reads). Until
then the capacity is stated honestly and the store's statement timeout fails closed.

## 3. Evidence → engine inputs (wave 6)

One module in the service maps authenticated ledger records (from the tenant's derivation cut) to
`ratahq_engine::trust` inputs, for one application and one area (`context_id`):

| Ledger record | Engine input |
| --- | --- |
| Assessment, meaning `observation`, lifecycle active | atom `activity-attested`, polarity from direction, source = actor, target = subject, dependency = upstream fact |
| …the same assessment with **counting** resolutions that all corroborate | atom class raised to `outcome-verified`; one corroborated judgement record for the actor |
| …with counting resolutions that all **contradict** | no functional atom (counted as excluded: contradicted); one contradicted judgement record for the actor |
| …with counting resolutions of mixed bearing | unverified: stays `activity-attested`, no judgement record (counted: verification-contested) |
| Assessment, meaning `inferred-capability` or `collaboration-willingness` | atom `vouch` |
| Portable claim | atom `vouch`, favourable |
| Typed interaction event | atom `interaction`, favourable |
| Safety report, boundary action | not an input (restricted purpose / personal); counted as excluded |
| Disputed, corrected, withdrawn, revoked, erased records | not an input; disputed ones are counted and reported separately |

**Who may verify (amended 2026-11-10 after independent review).** Verification is governance, like
anchors. A resolution *counts* only when its actor is one of the release's **verifiers** (when the
release names none, its anchors), is neither the assessment's author nor its subject nor in the
control group of either, and the outcome it names is active, in the same application and context,
about the same subject as the assessment, and — if it names an assessment — names this one.
`inconclusive` resolutions and resolutions by anyone else have no effect on trust. Without this rule
the assessed member, or any account with no weight, could refute an honest report and debit its
author.

Evidence sources must be currently admitted members of the application; a departed member's records
are excluded and counted, and that member is never named in an explanation.

Members and control come from the governor-authenticated continuity roster: an established entry
gives the budget key and class; anything else is `unknown` (may be a target, never a source).
An area is a `context_id` of the record's envelope. `hearsay` atoms and judgement endorsements have
no ledger source yet; the engine supports them and the wire gains them in the hardening phase.

Scope of the first release: one platform's own evidence (the requesting application). Evidence from
other platforms of the same person enters later, discounted, through the owner-presented source
grant that the passport projection already uses.

## 4. Governed release

Trust is computed for an (application, area) only when the tenant's governor has signed a release:
`ratahq-trust-release/1` — tenant, application, context id, the full `TrustParameterSet`, the anchor
list (membership handle, anchor group, raw weight), the optional verifier list (membership handles
whose resolutions count; the anchors when absent), effective and expiry times. It lives in the
contextual evidence catalog beside the reliability parameter sets and room policies, is verified
with the same governor keys, and is admitted at start. No release, an expired release, or an anchor
that is not an active established member → the route answers with the typed abstention
`release-unavailable`; nothing is computed with defaults.

## 5. Serving opinions

**Route.** `POST /api/v1/passport/trust-opinion` (workload bearer token, projection scope).
Request: target `subject` (membership handle), `context_id`, `view` (`community` | `personal`),
`viewer` (membership handle; required for `personal`), the owner-presentation grant coordinates the
passport projection uses (grant id, purpose, recipient, period), `explain` (bool).

**Authorization.** The same rule as the passport projection: the target presented a grant to this
recipient for this purpose and period; it is checked at prepare and again before release. For a
personal view the viewer must be an active member of the requesting application.

**Computation and cache.** One `AreaGraph<Interval64>` and its community view per
(tenant, application, area, evidence journal head, release digest, decay bucket), built once on the
bounded blocking pool, single-flight, held in a bounded cache. A community opinion is a lookup plus
the last step. A personal view runs the sparse chain from the viewer on the same graph, on the
blocking pool, per request.

**Answer.** `{ "result": { view, area, favourable, unfavourable, expected, lower_bound,
uncertainty, band, contributing referees, abstentions[], lineage { method id
"ratahq-evidence-flow-trust/1", release digest, parameter digest, evidence journal head },
explanation? } }`. When an abstention withholds the values, the numeric fields are absent — never
zero. The answer is one part of the passport, separate from the direct-evidence projection; it is
never merged into one number with it.

**Proof that the foundation works.** A process-level test against the spawned binary and real
PostgreSQL: onboard a platform, provision members, sign a release, submit assessments, an outcome
and a resolution through the public route, then read a community and a personal opinion and compare
every number with the engine run offline (`ratahq-cli trust`) on the same inputs.

**What the answers reveal about the roster (known, accepted for one tenant).** One person or
controller has one budget, so answers depend on the tenant's continuity roster, and a platform can
infer facts of its own tenant's roster from them (for example that two members share a control
group). The roster is signed by that tenant's own governor. Nothing about another tenant can be
inferred. This is revisited before evidence from other platforms enters a graph.

`disputed_excluded` counts disputed records about the answer's subject only.

## 6. Not in the foundation (hardening list)

- Incremental authenticated tenant view and paged store reads (wave 3); graph build time and memory
  (3.6 s and 1.5 GB at 200,000 members / 2,000,000 atoms, single-threaded, string ids).
- Hearsay and endorsement on the wire; evidence from other platforms; person-level continuity
  across platforms in the trust graph.
- Faster certified lower bound for lopsided evidence; caching by posterior shape.
- Parameter tuning, adversarial simulation at scale, literature review of Sybil defences.
