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

## 4. Zero configuration by default (amended 2026-11-10, owner's instruction)

The owner's rule: "the counting is Ratahq domain, the data feeding is platforms. so they can just
directly use it without additional config." The first build required an operator-signed release in
the server configuration and a restart before any answer; that is wrong for the product.

- **RataHQ owns the counting rules.** A built-in default parameter set, versioned
  (`ratahq-trust-defaults/1`), is used whenever no release is configured for the (application,
  context). The lineage of every answer names the parameter digest and whether it is the default.
- **The platform speaks as itself.** Every application has a reserved **platform handle**, derived
  deterministically from its tenant and application ids — no provisioning step, no identity record
  (it is not a person). A workload may name its own platform handle as the ACTOR of evidence it
  submits (never as a subject, never another application's). Through it the platform states what it
  knows first-hand: "this member completed these orders", "this member is staff", "this assessment
  was confirmed by the outcome".
- **Defaults for governance.** With no release: the only anchor is the application's platform handle
  (one anchor group, quorum 1), and the only verifier is the platform handle. The community view is
  therefore "what this platform knows and what the members it relies on say". A platform that never
  speaks as itself gets, for the community view, the typed abstention `no-platform-attestation`
  (nothing seeds it) — never a guess, and never a uniform seed over all accounts (that would hand
  weight to fake accounts). The personal view needs no anchor and works from the first signal.
- **In the engine's terms** the platform handle is a member with its own budget key and the budget
  class of an independent principal; it is never a target and never appears as a referee's path
  endpoint in an explanation other than as "the platform".
- **A release stays possible and optional**: other anchors, verifiers or parameters for an
  (application, context). Setting it without an operator and without a restart (a platform-facing
  route) is a follow-up; the operator-signed catalog entry keeps working meanwhile.

**Default parameter set `ratahq-trust-defaults/1`** (first values; untuned — tuning is a hardening
item, and a change is a new version, never an edit):

| Parameter | Value |
| --- | --- |
| restart `ρ` | 1/4 |
| decay `δ` | 1 |
| depth `D` | 3 |
| prior weight `W`, base rate `β0` | 2, 1/2 |
| judge prior `q0`, weight `Wq` | 1/4, 2 |
| class weights | outcome-verified 1, activity-attested 3/4, vouch 1/2, hearsay 1/8, interaction 1/20 |
| endorsement weight | 1/2 |
| time decay | retention 17/18 per 30 days for every class and for endorsements (half-life about one year); interaction 3/4 per 30 days |
| pair cap `K` | 5 |
| budgets | independent 1, common-control 1/2, provisional 1/4 |
| clip cap `C` | 1 |
| quorum | 1 |
| publication floor `M_min` | 1/4 |
| bands | weak from 1/2, moderate from 3, strong from 10 |
| lower tail `τ` | 1/10 |
| decimal places | 4 |

**The platform handle in the evidence rules.**
- An assessment with meaning `observation` whose actor is the platform handle is the platform's own
  first-hand knowledge of an outcome: it maps to `outcome-verified` directly.
- The platform handle may author both an outcome and the resolution that names it (the ledger's
  "resolver differs from the outcome's author" rule exists to stop members validating themselves;
  the platform is the declared authority in its own application). It never resolves its own
  assessments.
- The platform handle is admitted only as an actor, only for its own application, and only on
  workload submissions.
- A platform learns its handle from `GET /api/v1/evidence/platform-handle`; the derivation is
  documented so clients can also compute it.

**Two prerequisites the first zero-configuration build still had, removed by the next wave (6e).**
- *Per-tenant evidence custody.* The server configuration had to carry an attestation secret and a
  governor seed for each tenant before any evidence or trust route worked. Now, when a tenant has no
  explicit entry, its attestation secret and governor signing key are derived from the service's
  custody master secret with the tenant id in the derivation label (one HKDF-style derivation per
  purpose). An explicit configuration entry still wins. Nothing else changes about what those keys
  protect; the residual "keys live in this process's memory" is unchanged.
- *Established roster entries.* A member counted as a source, or could be a personal viewer, only
  with an established continuity-roster entry published by the operator. Now a currently admitted
  member with NO roster entry is a source with its own budget key and the `provisional` budget class
  (default budget 1/4): it counts, with less outgoing reliance, until the roster says more. Identity
  already guarantees one membership per person per application, which is the base protection; the
  roster adds knowledge of common control on top. A roster entry that says something other than
  established (contested, unknown by declaration) keeps its current meaning. `viewer-control-unknown`
  then applies only to a viewer whose roster entry declares unknown control.

## 4a. Governed release (optional override)

Trust is computed for an (application, area) only when the tenant's governor has signed a release:
`ratahq-trust-release/1` — tenant, application, context id, the full `TrustParameterSet`, the anchor
list (membership handle, anchor group, raw weight), the optional verifier list (membership handles
whose resolutions count; the anchors when absent), effective and expiry times. It lives in the
contextual evidence catalog beside the reliability parameter sets and room policies, is verified
with the same governor keys, and is admitted at start. When a release IS configured and is expired, not yet
effective, or names an anchor or verifier that is not an active established member, the route
answers with the typed abstention `release-unavailable` (a broken override is not silently replaced
by the defaults). When NO release is configured, the defaults of section 4 apply.

## 5. Serving opinions

**Route.** `POST /api/v1/passport/trust-opinion` (workload bearer token, projection scope).
Request: target `subject` (membership handle), `context_id`, `view` (`community` | `personal`),
`viewer` (membership handle; required for `personal`), the owner-presentation grant coordinates the
passport projection uses (grant id, purpose, recipient, period), `explain` (bool).

**Authorization.** The same rule as the passport projection: the target presented a grant to this
recipient for this purpose and period; it is checked at prepare and again before release. For a
personal view the viewer must be an active member of the requesting application.

**Computation and cache.** One `AreaGraph<Interval64>` and its community view per
(tenant, application, area, evidence journal head, release digest, decay bucket, latest record
expiry reached), built once on the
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

`disputed_excluded` counts disputed, unexpired records about the answer's subject only.

**Expiry (owner decision, 2026-12-24).** A record counts while the serving time is before its
`expires_at`, in both views, for referral edges, platform attestations, verification and borrowed
evidence alike. When everything has expired the answer abstains; it is not a low value.

## 5a. Member enrolment by the platform (owner decision, 2026-11-10)

Found late: a member could be created only by the operator's offline tool. The identity ceremony
for a first verified login (`create_or_bind_from_login`) exists but nothing in the service calls
it; a sign-in works only for a membership the operator provisioned and invited. A platform could
not add its own users, so "zero configuration" covered trust settings and not members.

The owner's model: one human is one RataHQ person; a person's accounts on different platforms are
connected only if the person wants to be recognised as one person. Owner decision (option A): a
platform MAY add a user and send signals about that user before the person signs in to RataHQ.

**Step 1 (this wave).**
- `POST /api/v1/memberships` — workload bearer token, `Idempotency-Key`; body: the platform's own
  stable id for the user (`account_ref`). RataHQ creates a provisional person with an opaque subject
  id, its membership in the calling application, and a binding to the application account, and
  returns the membership handle. The same `account_ref` always returns the same handle. An
  application can enrol only into itself, never binds into an existing person, never reactivates.
- The member starts **unclaimed**: known to RataHQ only through this platform. Its signals count at
  once inside that platform (provisional budget). Nothing about an unclaimed member leaves the
  platform: no cross-platform source grant can name it.
- A member stays unclaimed until the person claims it (section 5b). No path in this wave produces
  **claimed**. A sign-in through the platform's own login provider — including the existing
  invitation path, which a platform can run for its own members — gives the person a session inside
  that platform and nothing else: it never makes the member claimed and never opens cross-platform
  use. An enrolled member is refused as a cross-application source whatever login bindings it holds.
- `GET /api/v1/memberships/{handle}` — the member's state (`unclaimed` | `claimed`, lifecycle) for
  the owning application only.
- The operator tool keeps working; it and the route use one service function.
- Until authority rows are the persisted authority (R8 phase 5), enrolment is bounded by the sealed
  composite's budget (a few thousand members); the route refuses with the existing capacity problem
  beyond it. After the flip there is no population ceiling.

## 5b. Claim by the person, and account connection (owner direction, 2026-11-10; NOT designed in detail, NOT built)

**Withdrawn.** The first draft of 5a let the platform's own login provider prove a claim (a verified
login whose subject equals the enrolled `account_ref`). A dishonest platform can fabricate that
login, and a claim must later carry the person's consent across platforms. That draft is withdrawn;
`create_or_bind_from_login` stays without a production caller.

**Direction (owner: "what if we use oauth connection? similar social media account, google and so
on").** The person signs in to RataHQ itself through an independent OpenID Connect provider (Google
and similar); RataHQ is the relying party, the platform is not in the path. A claim needs two proofs
in one ceremony:

1. the platform starts a link for one of its enrolled members ("this session is my user X") and
   hands the person a single-use, short-lived link;
2. the person, signed in to RataHQ through the independent provider, accepts it.

Neither side can claim alone. Account connection is the same ceremony twice: one RataHQ person who
accepts a link from platform A and a link from platform B has two memberships, one budget, and the
person's own grants decide what one platform may read about the other. A platform never learns of a
connection unless the person presents it. No separate merge request exists.

**Facts of the code that the design must start from** (read 2026-11-10):
- A provider route belongs to exactly one application (`ProviderRoute { application, tenant, … }`,
  `engine/ratahq-identity/src/provider_route.rs`); a verified login is "for" that application. A
  RataHQ-level sign-in that belongs to no platform does not exist.
- `redeem_invitation` (`register_invitations.rs`) already links a verified login into exactly one
  invited membership and consumes the invitation; it refuses a login for another application and a
  principal that is already bound elsewhere. It is the closest existing ceremony to step 2.
- `create_or_bind` never binds into an existing person; `join_application` adds an existing person
  to a further application and refuses while the pair holds a membership. An enrolled, unclaimed
  membership belongs to a placeholder person; attaching it to an existing person is therefore a
  move or a merge, and the merge and repair commands are adjudicator-only today.
- A workload with the submission scope can already issue an invitation for any of its own
  memberships (`issue_workload_invitation`) and have it redeemed through its own login provider. A
  verified-login binding made through an application's route is therefore the platform's word, not
  the person's: the claim of this section must rest on a binding from the RataHQ-level provider.
- Proof classes: `ProviderAssertion`, `ApplicationCredential`, `RecoveryChallenge`,
  `InvitationRedemption` (`domain.rs`). Provider subjects are stored hashed.

**Open design questions (answer them in the design, then independent review before code):**
- Where the RataHQ-level provider configuration lives (operator custody; one-time operator set-up of
  an OAuth client at each provider) and how its routes differ from application routes.
- The move of an enrolled membership from its placeholder person to the signed-in person: which
  identity command, which fences, what happens to evidence already recorded under the handle (the
  handle must not change), what the adjudicator's duplicate review sees.
- What a claimed person may do that an unclaimed member cannot (self-view, dispute, leave, grants as
  a cross-platform source), and what the platform is told (`claimed` only, never the other
  memberships). *(Answered in part on 2026-12-23: see
  [person control decisions](../../knowledge/passport/person-control-decisions-2026-12-23.md). Decided, not built.)*
- Limits to state honestly: one provider account is not one human; uniqueness stays the job of the
  counting rules (provisional budget, earned referral) and later stronger proofs (hardening).

## 6. Not in the foundation (hardening list)

- Incremental authenticated tenant view and paged store reads (wave 3); graph build time and memory
  (3.6 s and 1.5 GB at 200,000 members / 2,000,000 atoms, single-threaded, string ids).
- Hearsay and endorsement on the wire; evidence from other platforms; person-level continuity
  across platforms in the trust graph.
- Faster certified lower bound for lopsided evidence; caching by posterior shape.
- Parameter tuning, adversarial simulation at scale, literature review of Sybil defences.
