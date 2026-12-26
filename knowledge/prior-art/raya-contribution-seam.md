---
type: Prior Art
title: raya contribution seam
description: Historical worked adapter for the Raya consumer platform — native acts mapped to signal_type/category, scoped claim envelopes and lifecycle events, and the lossless owner-presented Passport with F1–F8 fixtures; Raya's presentation policy remained downstream.
tags:
  - prior-art
  - applications
  - raya
  - passport
  - contribution
status: stable
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: consumer_testimony
---

**Status: HISTORICAL RECORD — NON-NORMATIVE.** Moved from `knowledge/applications/` to
`knowledge/prior-art/` on 2026-10-19 when RataHQ removed all platform-specific active
requirements in favor of one RataHQ-owned consumer contract. This card records the first
consumer's adapter into the platform-neutral wire as it stood on 2026-09-05: useful as a
worked example and as dated evidence, not a conformance requirement, a preferred-consumer
profile, or a description of any current fixture corpus (the `fixtures/raya/` package it
cites was retired with this move). Raya was one platform mapping its native acts into the
common contract; consumers map their own domains the same way.

**Status: PLATFORM ADAPTER CONTRACT, updated 2026-09-05.** Opened as an alignment contract on 2026-09-04. The public contract authority is RataHQ's `api/production-consumer-v1/openapi.json` and `api/production-consumer-v1/schemas/*.json`; this card explains Raya's mapping into it. Raya's counterpart is `knowledge/architecture/contribution-seam.md`; changes here do not establish that the other repository has shipped them. The dated log preserves earlier agreements, including contracts since retired. This card does not decide what any page looks like.

# 0. What this is for

raya records what people do together in a room: entrusting, doing, accounting, accepting. RataHQ keeps a platform-neutral ledger of scoped assertions with no score of a person. The shared spine is no whole-person number, silence is not a negative, witness is not testimony, consent comes first, volume is not quality, and popularity is not trust. Raya's rule that speech is withdrawn rather than edited is its own policy; the ledger supports the lifecycle of other platforms too. This card records the original twelve integration gaps and the current mapping and Passport contract.

The product intent behind it, in the operator's words: **add a contribution signal beside popularity**, so that people online have more to go on about each other than attention. Both bundles refuse popularity as trust (RataHQ `vision/problem.md`, `rating/rating-principles.md`; raya `product/discovery.md`, `build/trust-acts.md` §9). This card is how the refusal becomes a positive signal.

# 1. The contribution unit

**In Raya's contribution model, one closed amanah loop is one contribution.** Entrusted (a Mandate `accept`), executed (witnessed `co_work`), accounted (an LPJ delivered), accepted (pengesahan by somebody other than the author). It is a sentence with receipts in reach: *bendahara tiga periode, setiap LPJ diterima*. This is Raya's contextual unit, not a restriction on the signals other platforms may record.

In RataHQ's vocabulary the unit is **two claims, kept separate** (`evidence/collective-contribution.md`): a **role claim** (this person held this role in this group for this period, from the Mandate) and a **reviewed outcome** (the LPJ was examined and accepted under the room's declared rule, from the Assent or the pengesahan act). The group outcome, the process, and the person's relationship to it stay three things. No percentages are invented to split a team result.

# 2. The mapping table — every raya act to one RataHQ claim

This is Raya's adapter policy, not an exhaustive ledger ontology. Evidence kinds follow RataHQ's `evidence/evidence-kinds.md`. `authority: app` identifies a platform observation; `authority: human` identifies a human assertion supplied by that platform. The HTTP workload authenticates the platform; a human actor in the body is not independently proved identity.

| raya act | RataHQ evidence kind | Claim type | Origin | Envelope fields raya fills |
|---|---|---|---|---|
| `co_work` (derived, never typed) | App-witnessed activity | participation | app | actor, subject, activity/context (kegiatan URI), witness = raya app id, observation boundary = "events inside this kegiatan", time (activity + observation), consent = subject's book open, evidence = the Marks/Board/lifecycle refs the fold used, known gaps = "off-app work not observed" |
| `appreciate` | Human testimony | affirmation | human | actor, subject, activity = the `about` URI, witness vantage = direct (the actor read the post), authority = "a member of the same room", time (claim), consent, contest path |
| `attest` | Human testimony | attestation | human | as appreciate, plus claim text, evidence URIs, **domain** (§4 gap 4), and assistance if declared (§4 gap 8) |
| `vouch` | Human testimony | expert_voucher | human | actor, subject, versioned domain (Raya uses ISCO-08), modifier, basis verbatim, optional stake metadata, authority = "voucher holds capacity in this domain", conflicts of interest if declared, consent, contest path |
| `verify` | Reviewed outcome | voucher_verification | app | actor = examiner, subject = the vouch event, outcome, basis, time; **Finality** on the vouch (§5) |
| `report_safety`, confirmed as a case | Human testimony, reviewed | safety_report | human | as attest, plus the case URI and the operator ruling as the reviewing authority; audience/purpose = `safety` |
| Mandate `accept` … `accounted` | **Role claim** (App-witnessed activity) | role | app | actor, subject, group boundary = room URI, role label, period (accept → ended), authority = the founding grant URI, time, consent |
| pengesahan by another (Assent `settle` or a person's accept) | **Reviewed outcome** | reviewed_outcome | app for the settle event; human for a person's accept | subject = the person whose contribution is reviewed; LPJ/report in the claim and evidence; reviewer = the assembly rule or accepting person; explicit criteria, conclusion, time, contest path |
| self-signed accept | App-witnessed activity | acknowledgment | app | as co_work; **never** attestation, never reviewed outcome |
| Board `selesai-diklaim → selesai` confirmed by a holder | App-witnessed activity | task_completion | app | actor = doer, confirming holder named as witness of record, the item URI, the grant the holder acted under, time |
| Marks `fulfilled` confirmed | App-witnessed activity | fulfilment | app | as task_completion, with the occasion URI and the phase mode |
| Flow `complete` by a holder with conditions met | Reviewed outcome | reviewed_outcome | app | subject = the node's job, reviewer = the holder under its grant, criteria = `done_when`, conclusion, time — **only for kinds that opt in** (§4 gap 6) |
| Mandate `offer`, LPJ `delivery` alone, any self-signal, agent-member acts | — | **nothing** | — | deliberately silent, unchanged from `architecture/grid-seam.md` |

**Emission gate, unchanged:** nothing about a person leaves raya unless that person's Buku Amanah is open; holder-recorded facts wait the seven-day subject window; a contested mark is never dispatched; `withdraw_consent` cancels every queued item.

# 3. The claim envelope — who fills which of the fifteen

RataHQ's envelope (`evidence/authority-and-claims.md`) has fifteen fields. Each must be filled **or marked why it is unavailable**. raya fills them like this:

| Field | Source in raya | Note |
|---|---|---|
| actor | the log's actor URI | always present |
| subject | the act's subject URI | always present |
| protected origin attribution | the membership handle raya sends | never a name; RataHQ derives tenant/app from registration |
| activity / context | kegiatan, thread, post, or room URI | always present |
| witness / source | authenticated app attribution for witnessed activity; actor for human testimony with declared vantage | platform provenance is not truth certification |
| authority | a fixed phrase per act (table in §2), or the grant URI where one exists | **new field, derived, not typed** |
| audience / purpose | `living_record`, `standing_evidence`, or `safety` | unchanged |
| evidence | the act's evidence URIs; `known_gaps` string | **`known_gaps` new, default "off-app work not observed"** |
| time | `activity_at`, `observed_at`, `claimed_at` | raya keeps one `at`; the three are derived: activity = the referenced event's time, observed = the fold time, claimed = the act's time |
| consent | `book_open_at` and the grant id | present by construction |
| contest | the `raya://orang/<slug>/amanah/case/<n>` path | present by construction |
| sensitivity | `safety` acts are `confidential`; everything else `member-visible` | derived |
| processing basis / jurisdiction | platform-declared consent; jurisdiction explicitly unavailable when absent from the wire | no invented legal basis or location |
| affected parties | unavailable when not supplied by the platform wire | not guessed from the post author; see §3.1 |
| accountable operator | service-stamped from the authenticated tenant/application workload | not a caller-supplied Raya constant |

## 3.1 Raya adapter into the platform-neutral wire

Raya translates its native echo vocabulary **before** submission: native `raya_act` becomes a
platform-owned, versioned `signal_type`; native `rung` becomes the reusable `category`. RataHQ
accepts neither retired field name, even as an alias: the negative fixture
`typed-claim-request-retired-fields.json` is refused as `malformed-request`.

The exact mappings in `api/production-consumer-v1/fixtures/raya/F1`–`F8` are:

| Fixture | Raya native act (`raya_act`) | Platform `signal_type` | Raya classification (`rung`) → wire `category` |
|---|---|---|---|
| F1, both members | `co_work` | `collaboration:co-work/v1` | participation → `participation` |
| F2 | `appreciate` | `community:appreciation/v1` | affirmation → `affirmation` |
| F3 | `attest` | `collaboration:attestation/v1` | attestation → `attestation` |
| F4, vouch | `vouch` | `collaboration:expert-vouch/v1` | expert_voucher → `expert_voucher` |
| F4, verification | `verify` | `collaboration:voucher-verification/v1` | voucher_verification → `voucher_verification` |
| F5, role | `mandate_accounted` | `community:accounted-role/v1` | role → `role` |
| F5, LPJ acceptance | `accept_lpj` | `community:accountability-review/v1` | reviewed_outcome → `reviewed_outcome` |
| F5, separate Flow variant | `flow_outcome` | `collaboration:flow-outcome/v1` | reviewed_outcome → `reviewed_outcome` |
| F6 | `file_case`, then `rule: voided` | no new typed claim; `Dispute`, then `Revocation` lifecycle events on the seeded F4 vouch | not applicable |
| F7 | `co_work`, book closed | no request leaves Raya; the would-be mapping is F1 | not submitted |
| F8 | owner-presented Passport read | returns authorized claims with their original `signal_type` and `category`; no new signal type | not applicable |

F4 submits its verification claim separately from the `Finality` lifecycle event on the vouch.
The F2 fixture chooses `affirmation`; the same broad platform contract also supports `reaction`
for subjective responses. Signal types do not form a RataHQ-certified global registry, and these
Raya examples do not limit other platforms' categories or meanings.

The flat request retains `intended_use`, `authority`, `subject`, `actor`, `recorded_at`, `receipt`,
`context_ref`, `evidence`, `entitlement`, `vantage`, `known_gaps`, `contest_path`, `sensitivity`,
and exactly one of `claimed_at` or `observed_at`. `role` plus ISO-8601
`period.from`/`period.to` realize a role claim; `claim`, `outcome`, and explicit `criteria`
realize a reviewed outcome. `assistance` is optional attribution, not restricted to Raya's
attest/appreciate acts. Expert-vouch requires a stated `basis` and versioned `domain`; `stake`
is optional, not a validity requirement. Optional `value` and `incentive_context` preserve
context without producing an automatic score.

The adapter translates ISO-8601 instants to the ledger's Unix-second time fields, `receipt` to the
claim identifier, `context_ref` to activity context and presentation recipient, `entitlement` to
canonical claim authority (why the speaker may say this), and app/human authority to origin and
evidence kind. `entitlement` is never treated as a disclosure consent grant. A distinct opaque
owner grant identifier is required in the `Owner-Presentation-Grant-Id` request header and maps
to the canonical consent binding; it is validated separately against purpose, recipient, and
period when a passport projection is requested.
Raya does not send `affected_parties`; the canonical envelope records
`{"unavailable":"not derived at echo time"}` rather than guessing an empty list. The current
participation epoch remains command ceremony in the `Expected-Participation-Epoch` header, so it
does not alter raya's record body. Lifecycle submission uses the same header and a stable
`{"event": ...}` body containing only semantic event data. RataHQ assigns operation receipt time
when it receives the command; receipt time is neither supplied by Raya nor included in the
semantic idempotency fingerprint.

The authenticated public routes are:

| Method | Route under `/api/v1` | Ceremony |
|---|---|---|
| POST | `/token` | workload token exchange |
| POST | `/contribution/typed-claims` | `Idempotency-Key`, `Expected-Participation-Epoch`, `Owner-Presentation-Grant-Id`; flat claim body |
| POST | `/contribution/lifecycle-events` | `Idempotency-Key`, `Expected-Participation-Epoch`; body `{"event": {...}}` |
| GET | `/contribution/claims/{claim_id}/dispute-state` | authenticated claim-state read |
| GET | `/passport/subjects/{subject}/projection` | `owner_presentation_grant_id`, `purpose`, `recipient`, `period_starts_at_unix_seconds`, `period_ends_at_unix_seconds`; optional `sources`, `after_claim_id`, `limit` |

Claim references are percent-encoded as single path segments. Subjects are active,
application-scoped membership handles (32 lowercase hexadecimal characters) issued through
trusted identity provisioning. Workload authentication is not human consent.
Passport reads default to the authenticated tenant/application. Explicit `sources` may add
applications only with matching standalone grants registered by those sources for their own
active membership handles. Identity linkage is not an implicit cross-platform disclosure grant.
Pagination uses the emitted opaque cursor over complete tenant/application/claim keys.

# 4. Original integration gaps and current contract

The Raya-owned rows retain the original integration objectives, not fresh assertions about the
separate Raya repository's implementation state. The current RataHQ wire and response contract in
§3.1 and §4.1 supersedes the opening assumptions; dated implementation reports remain in §10.

| # | Gap | Owner | Shape it must reach |
|---|---|---|---|
| 1 | Typed contribution routes were missing at opening | **RataHQ** | delivered: the current authenticated routes and command ceremony are in §3.1 |
| 2 | Observations formerly entered as `affirmative/adverse` pair counts | **RataHQ** | retired: input is typed claims; Passport preserves lossless signals plus full-selection `counts_by_type` (§4.1), never pair-count admission |
| 3 | The envelope has fifteen fields; raya's acts carry seven | **raya** | §3 fields added: vantage, authority (derived), known_gaps, the three times (derived), sensitivity (derived), affected parties (derived) |
| 4 | `attest` has no domain | **raya** | `attest` gains `domain?` (ISCO-08 id); the open card `ideas/attest-domain-field.md` closes |
| 5 | The closed loop is never sent | **raya** | emit the role claim on Mandate `accounted` and the reviewed outcome on pengesahan by another (§2 rows 7–8) |
| 6 | Flow chains are silent | **raya, decision** | per-kind opt-in in the manifest's `grid{}` block, default silent; `pengadaan` is the first candidate |
| 7 | Lifecycle words do not match | **both** | the map in §5 |
| 8 | Assistance is not on the act | **raya** | `assisted_by?` on attest and appreciate: `none \| assistant \| agent:<seat>`; RataHQ carries it as attribution (`evidence/attribution-and-assistance.md`) |
| 9 | Six coverage states | **raya** | the passport surface draws RataHQ's six (§6), not raya's four outage faces |
| 10 | Consent is one blanket grant | **raya** | `grant_grid_consent` gains purpose, recipient, period; a preview page before yes (§7) |
| 11 | The rating form is an open question upstream | **RataHQ** | evaluate raya's form (§8) against `rating/rating-form-open-question.md`, all criteria; adopt or refute in writing |
| 12 | The contextual cold-start channel is rejected | **nobody** | raya never depended on it; discovery orders by nearness. No UI waits for it |

## 4.1 Closed response fields for the contribution wire

Successful command responses retain the existing top-level `result` wrapper. Typed-claim
admission returns only `result.operation_id`, `result.claim_id`,
`result.participation_epoch`, and `result.state`. Lifecycle-event admission returns only
`result.operation_id`, `result.event_id`, `result.claim_id`,
`result.participation_epoch`, and `result.state`. The identifiers are opaque lineage handles;
`participation_epoch` is the admitted subject-stream epoch; and `state` uses the lifecycle words
in §5. None is a rating or a whole-person number.

The dispute read returns only `claim_id`, `participation_epoch`, `state`, and
`lifecycle_event_ids`. The owner-presented Passport has exactly these top-level keys:
`subject`, `owner_presentation_grant_id`, `purpose`, `recipient`, `period`, `signals`,
`counts_by_type`, `next_cursor`, and `coverage_states`. `period` contains
`starts_at_unix_seconds` and `ends_at_unix_seconds`.

`signals` is a lossless page of `{claim, state, finalized}`: the typed claim, including its
envelope and contextual metadata, remains available rather than being reduced to a fixed set of
domain counters. `counts_by_type[signal_type] = {active, disputed}` describes the **full
authorized selection**, not just that page. Finalized-active claims contribute to `active`;
disputed signals remain visible, labelled, and contribute only to `disputed`, never active credit.
Withdrawn, revoked, corrected, superseded, and expired payloads are excluded. Confidential safety
remains restricted to its authorized safety purpose.

The query's subject, owner grant, purpose, recipient, and period bind the view. Its time window
must **overlap** each claim's consent period; it need not contain that period. The claim's activity
timestamp must lie inside its consent period. Pages are ordered by stable `claim_id`;
`limit` defaults to 50 and is bounded to 1–200. Invalid limits return HTTP 422
`owner-presentation-refused`. `next_cursor` is the last emitted claim ID when more eligible
records exist, otherwise null; pass it as `after_claim_id` to continue.

Neither `counts_by_type` nor the signals are a ranking, cross-domain total, or derived person
score. `counts_by_domain` is retired, not a compatibility field. `coverage_states` uses the §6
vocabulary without manufacturing declared inactivity or non-disclosure from missing records.
Returned data is only the authorized supported view, not proof of everything a person has done.
Problem responses retain the closed production-consumer Problem fields and registry.

# 5. Lifecycle word map

RataHQ requires seven lifecycle semantics on every claim (`evidence/claim-lifecycle.md`). raya's acts map as follows; what has no word on one side is said so.

> **2026-12-26.** Kept as it was written; two rows no longer hold. A disputed claim cannot be made final, so `rule: upheld` after `file_case` is refused as `lifecycle-transition-invalid`. And a person can dispute a claim that `verify` made final: final means only that the product itself no longer changes it.

| raya | RataHQ | Note |
|---|---|---|
| `withdraw_vouch` (reason required) | **Withdrawal** | does not assert the vouch was false |
| `file_case` | **Dispute** (filed by the subject) | append-only case |
| `rule: voided` | **Revocation**, reason `proven-false-stake-returned` | the one thing that returns a stake; RataHQ has no "void", revocation by the ruling authority is the nearest |
| `rule: upheld`, `rule_appeal` | **Finality** | terminal |
| `verify` | **Finality** on the vouch | terminal by raya law; RataHQ must not reopen it |
| *(none)* | **Correction** | raya refuses correction on speech by design; RataHQ receives none from raya. Facts (co_work refs) are re-emitted as a superseding claim instead |
| *(none)* | **Supersession** | raya re-emits a witnessed claim with `supersedes: <claim id>` when its fold inputs are corrected |
| *(none)* | **Expiry** | raya: "the mirror expires, the word does not". RataHQ may attach a review-need date to vouches; raya never treats it as decay |
| `withdraw_consent` | cancels queued items; for delivered claims: **Withdrawal of consent to disclose**, not withdrawal of the claim | delivered facts stand; disclosure stops |

# 6. Coverage states

The coverage vocabulary (`passport/coverage-and-unobserved-contribution.md`) names **observed activity**, **declared inactivity**, **not observed**, **not integrated**, **not disclosed**, and **unknown**. The returned Passport does not infer declared inactivity or non-disclosure from absent records. Raya's downstream surfaces must keep the authorized view distinct from a complete account of the person. Raya's four outage faces (building / remembered / unavailable / tombstone) remain its *network* presentation, beside rather than instead of coverage. Its "Belum ada lencana" is neutral-hopeful, not a negative judgment.

# 7. Consent shape

Raya's consent adapter maps `grant_grid_consent` to purpose, recipient, period, and optional domain scope. Its downstream policy requires a **preview** before consent: the projection as the recipient will see it, the purpose, named recipient, period, coverage and disclosure scope, and recipient duties in plain words (`passport/person-controlled-disclosure.md`). The API validates the owner-presented grant and its bindings; a successful API call is not proof that a platform displayed that preview. Withdrawal stops future authorized disclosure; it does not recall data already delivered to a recipient.

# 8. Raya's downstream presentation policy

These are Raya's proposed UI choices, **not the RataHQ response schema or a selected universal
rating form**. The [rating-form evaluation](./raya-rating-form-evaluation.md) treats the
receipt-first display as a constrained candidate, not validated product policy:

- **Raya-specific domain groupings** — its affirmation, attestation, endorsement, and participation lists are downstream selections with receipts in reach, not four fixed Passport fields; other signal types remain available in the lossless response;
- **categorical standing** — you hold an endorsement in a domain or you do not; no 73%;
- **growth against your own past only** — "two vouches last year, nine now", from dated mirrors;
- **the four-word glow** for monthly contribution — quiet / dim / warm / bright — which is a contribution weather word, not a trust score, and is never sorted on;
- **names, not numbers, in the flow** — "Siti dan 2 orang menandai membantu", never "12 helpful".

RataHQ supplies the contextual signals, not this presentation policy. Any downstream selection or weighting must declare its basis and limitations; the evaluation does not authorize a whole-person score or silently discard the other signal types.

# 9. Fixtures — the handshake

The RataHQ fixture corpus exercises these eight scenarios. It establishes local platform-contract behavior, not proof that a separately maintained Raya deployment has migrated its adapter.

| # | Fixture | Expected |
|---|---|---|
| F1 | `co_work` from a closed kegiatan, two members, book open | admitted as participation; envelope complete |
| F2 | `appreciate` about a post, vantage direct | admitted as affirmation |
| F3 | `attest` with domain and one evidence URI, `assisted_by: assistant` | admitted with attribution recorded |
| F4 | `vouch` with basis and optional stake 2; then `verify: verified` | vouch and verification admitted as separate typed claims; a separate lifecycle event marks the vouch Finality |
| F5 | Mandate `accounted` + LPJ acceptance by another; separate Flow variant | role and reviewed outcome admitted as **two** closed-loop claims; Flow outcome is a separately identified reviewed-outcome example |
| F6 | `file_case` then `rule: voided` on a seeded F4 vouch | Dispute then Revocation; any stake return is Raya-side policy |
| F7 | `co_work` for a subject whose book is closed | **refused at raya**, never sent; RataHQ never sees it |
| F8 | Passport read with owner grant, purpose, recipient, period | lossless `signals`, full-selection `counts_by_type`, `next_cursor`, coverage states and exact bindings from §4.1; no person score |

The canonical fixtures live at `api/production-consumer-v1/fixtures/raya/F1`–`F8`, with schemas
under `api/production-consumer-v1/schemas/` and examples in `api/production-consumer-v1/openapi.json`.
Raya's counterpart fixture location is `test/fixtures/contribution_seam/`; byte identity with
that separate repository is not established by this local verification.

# 10. Status log

The entries below are dated historical reports. Their present-tense wording describes the
contract at the time of each entry, not today's wire. The 2026-09-05 entry records the cutover;
§3.1 and §4.1 are the current contract.

- 2026-09-04 — opened by the operator after the Kapur Baru design lock. Twelve gaps named from a full read of both bundles. Owners assigned. Fixtures F1–F8 defined. No code on either side yet.
- 2026-09-04 — raya: gap 4 built on `seam/contribution` (`attest` gains `domain?`; discovery files it under its chapter; tests updated to the seam law).
- 2026-09-04 — raya: gap 5 built on `seam/contribution`. Two rungs `role` and `reviewed_outcome` (migration widens the outbox check); `role` on Mandate `account` (app), `reviewed_outcome` on `accept_lpj` by another (human), acknowledgment-as-participation on a self-signed accept; both held `unsupported:wire_not_served` until `contribution_claims: true`; lifecycle events now run the platform reactions. Assent-settle-only pengesahan not yet echoed on its own (named in the Grid seam card).
- 2026-09-04 — raya: gaps 3 and 8 built on `seam/contribution`. `vantage?` on every spoken act, `assisted_by?` on attest and appreciate; the echo record carries entitlement, vantage, assistance, known_gaps, contest_path, sensitivity, and claimed_at / observed_at. `affected_parties` is not yet derived at echo time (the `about` target's author needs a read the echo does not make); named here as the one §3 row still open on raya's side.
- 2026-09-04 — raya: gaps 9 and 10 built on `seam/contribution`. `Raya.Trust.Coverage` names the six states (declared inactivity never produced); `grant_grid_consent` takes purpose, recipient, until, domain?; the preview page `/orang/<slug>/amanah/izin` and the `/tindakan/izin-grid` route for grant and withdrawal. Gap 6 (Flow residue) is left as the operator's decision: a manifest `grid{"<key>.complete" => "reviewed_outcome"}` opt-in is the proposed shape, default silent.
- 2026-09-04 — RataHQ: §3.1 records the unavoidable raya-native-to-canonical wire translation. The public endpoint keeps raya's keys and ISO-8601 values, carries expected participation epoch in a header, accepts witnessed omission of assistance, and records absent affected parties as explicitly unavailable rather than empty.
- 2026-09-04 — raya: `flow_outcome` is the second closed reviewed-outcome wire form: app authority, holder as both subject and actor, node job as claim, and `completed` outcome. RataHQ admits it without weakening the distinct human `accept_lpj` + `accepted` form.
- 2026-09-04 — raya: gap 6 built on `seam/contribution` (operator said yes). A Flow `complete` echoes a witnessed `reviewed_outcome` (`raya_act: flow_outcome`, subject and actor the holder, claim the node's job, outcome `completed`) only for a kind whose manifest carries `grid{"<key>.complete" => "reviewed_outcome"}`; shipped Flow kinds stay silent. With this, every raya-side gap in §4 is built; the two named remainders are `affected_parties` in the envelope and the settle-only reviewed outcome.
- 2026-09-04 — RataHQ: corrected §3.1 after verifying Raya's Echo vocabulary: `entitlement` is speaker authority, not consent. Typed-claim submission therefore carries a distinct opaque `Owner-Presentation-Grant-Id` header; the unchanged Raya body never silently authorizes a passport projection, and F8 validates that grant separately against purpose, recipient, and period.
- 2026-09-04 — RataHQ: lifecycle command ceremony was corrected so static F4/F6 bodies do not expire with transport receipt time. `Expected-Participation-Epoch` is a required header, the body is only the stable semantic `event` wrapper, and RataHQ-owned receipt time is excluded from the replay fingerprint while retained operation creation time is reused for exact retries.
- 2026-09-04 — RataHQ: §4.1 closes the successful response-field vocabulary for typed-claim admission, lifecycle admission, dispute reads, and owner-presented projections. It names the four per-domain derived counts and forbids a headline total, cross-domain rank, or whole-person score.
- 2026-09-04 — raya: THE WIRE MEETING. `Raya.GridAdapter` rewritten for the v1 endpoints (assertion + token, three headers, lifecycle rows, projection bound to consent), `Raya.GridAdapter.Translation` carries the six translations the schema needs, `Raya.Trust.Vocabulary` turns withdraw/file_case/rule into lifecycle rows and makes verify two rows, `Raya.Trust.Book` mints `raya-owner-grant-<slug>-<seq>` at consent, and a claim about a subject without consent is held `consent_not_granted`. F1–F8 driven from raya's own acts through the adapter against a v1-shaped stub in `test/raya/seam_meeting_test.exs`. Open: raya sends no `stake` and no `criteria` on the wire (both optional upstream), and reads the epoch only from its own delivered receipts.
- 2026-09-04 — RataHQ live-service check: the assertion `aud` is the exact token endpoint, `<public_issuer>/api/v1/token` (`https://ratahq.internal/api/v1/token` in the current development registration), not the consumer base origin. Typed-claim and lifecycle admissions require equality with the subject's current participation epoch and do not advance it. `criteria` remains optional on Raya's wire because the adapter supplies `room-declared acceptance rule` for a reviewed outcome, but `stake` is required for `rung: expert_voucher`; a Raya vouch without it is refused. The published request schema currently understates that conditional runtime requirement and must be closed before a real F4 can pass.
- 2026-09-04 — raya: after the live-service check. The vouch echo carries `stake`; the assertion audience defaults to `<base_url>/api/v1/token` and is set explicitly in deployment; the onboarding ceremony is a raya runbook (`deploy/ratahq-onboarding.md`) and `scripts/ratahq_verifying_key.exs` prints the 43-character verifying key. `criteria` stays absent on raya's wire by RataHQ's own ruling. Remaining integration step: start RataHQ's development service and land F1.
- 2026-09-04 — F1 LANDED FOR REAL. RataHQ `ratahq-api` (development bootstrap, loopback 127.0.0.1:8791, disposable PostgreSQL) started from the repository's runtime artifacts; the preapproved `consumer-development` package activated with the manager credential (`operation_id 845272c1…`); raya's adapter, signing as `client-development` / `consumer-key` with audience `https://ratahq.internal/api/v1/token`, delivered one witnessed participation about `raya://orang/agusrahmat` (book opened and purpose-bound consent granted first; grant id `raya-owner-grant-agusrahmat-0002`) from raya's dev database in one round trip; RataHQ's dispute-state read for claim `raya://orang/agusrahmat/amanah/event/3` answers `{"participation_epoch":1,"state":"active","lifecycle_event_ids":[]}`. One finding: `ratahq-consumer get-dispute-state` refuses a claim id carrying a URI scheme ("invalid claim or subject identifier") although the service accepts it; the read above used a raw bearer. The consumer CLI's identifier rule is RataHQ's to relax or document.
- 2026-09-04 — RataHQ: resolved the F1 client finding. `ratahq-consumer` now treats claim and subject identifiers as the same bounded, non-empty, control-free UTF-8 references accepted by the service, including Raya URIs, and percent-encodes them as one path segment. Regression coverage uses the exact landed claim id `raya://orang/agusrahmat/amanah/event/3`; the identifier returned in the response remains byte-for-byte unchanged.
- 2026-09-05 — RataHQ cut over to the platform-neutral `signal_type`/`category` wire and now refuses the retired Raya field names. §3.1 records the fixture-backed Raya adapter mapping; §4.1 and F8 now describe lossless Passport signals, full-selection type counts, overlap consent and stable pagination instead of fixed domain counters. Main verified `python3 scripts/check_raya_fixtures.py --all` (RAYA_FIXTURES_OK: 8/8), the public-contract and contribution-authority checks (OK), and `cargo test -p ratahq-api --test raya_contribution_seam` (20 passed). A local stack launched with `scripts/development/local-stack.sh` demonstrated browser → shell BFF → Caddy with pinned TLS → API: capture active, Dispute, disputed state, and a visible disputed Passport signal with `{active: 0, disputed: 1}`. These are local RataHQ results, not a claim that Raya's separate deployment has completed its cutover.
