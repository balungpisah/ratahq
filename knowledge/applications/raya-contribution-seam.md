---
type: Application
title: raya contribution seam
description: The alignment contract with raya, the first edge application — one contribution unit (a closed amanah loop as a role claim plus a reviewed outcome), the act-to-claim mapping table, how raya fills the fifteen-field claim envelope, twelve gaps each with an owner on either side, the lifecycle word map, six coverage states, purpose-bound consent, raya's rating form offered as the candidate form, and eight fixtures both repos must pass.
tags:
  - applications
  - raya
  - passport
  - contribution
  - alignment
status: draft
normative_stability: mixed
mechanism_maturity: candidate
evidence_level: reasoned
---

**Status: ALIGNMENT CONTRACT, opened 2026-09-04.** The same body lives in two bundles: raya at `knowledge/architecture/contribution-seam.md` and RataHQ at `knowledge/applications/raya-contribution-seam.md`. It is the **meeting point** for two parallel builds. Either side may propose a change; a change lands in both copies with a line in §9, or it did not happen. This card decides shapes and words. It does not decide what any page looks like.

# 0. What this is for

raya records what people do together in a room: entrusting, doing, accounting, accepting. RataHQ keeps a ledger of scoped assertions with no score of a person. The two already agree on the spine — no whole-person number, silence is not a negative, witness is not testimony, speech is withdrawn and never edited, consent comes first, volume is not quality, popularity is not trust. This card names the twelve places where they still do not meet, gives each an owner, and fixes the shapes both sides build toward so that when both are done, one fixture set passes end to end.

The product intent behind it, in the operator's words: **add a contribution signal beside popularity**, so that people online have more to go on about each other than attention. Both bundles refuse popularity as trust (RataHQ `vision/problem.md`, `rating/rating-principles.md`; raya `product/discovery.md`, `build/trust-acts.md` §9). This card is how the refusal becomes a positive signal.

# 1. The contribution unit

**One closed amanah loop is one contribution.** Entrusted (a Mandate `accept`), executed (witnessed `co_work`), accounted (an LPJ delivered), accepted (pengesahan by somebody other than the author). It is never a count. It is a sentence with receipts in reach: *bendahara tiga periode, setiap LPJ diterima*.

In RataHQ's vocabulary the unit is **two claims, kept separate** (`evidence/collective-contribution.md`): a **role claim** (this person held this role in this group for this period, from the Mandate) and a **reviewed outcome** (the LPJ was examined and accepted under the room's declared rule, from the Assent or the pengesahan act). The group outcome, the process, and the person's relationship to it stay three things. No percentages are invented to split a team result.

# 2. The mapping table — every raya act to one RataHQ claim

Evidence kinds are RataHQ's six exact names (`evidence/evidence-kinds.md`). Origin says whose key signs: **app** = raya as witness, **human** = the person's own key (raya's held-locally path until keys exist).

| raya act | RataHQ evidence kind | Claim type | Origin | Envelope fields raya fills |
|---|---|---|---|---|
| `co_work` (derived, never typed) | App-witnessed activity | participation | app | actor, subject, activity/context (kegiatan URI), witness = raya app id, observation boundary = "events inside this kegiatan", time (activity + observation), consent = subject's book open, evidence = the Marks/Board/lifecycle refs the fold used, known gaps = "off-app work not observed" |
| `appreciate` | Human testimony | affirmation | human | actor, subject, activity = the `about` URI, witness vantage = direct (the actor read the post), authority = "a member of the same room", time (claim), consent, contest path |
| `attest` | Human testimony | attestation | human | as appreciate, plus claim text, evidence URIs, **domain** (§4 gap 4), and assistance if declared (§4 gap 8) |
| `vouch` | Human testimony | expert_voucher | human | actor, subject, domain (ISCO-08 id + version), modifier, basis verbatim, stake (integer), authority = "voucher holds capacity in this domain", conflicts of interest if declared, consent, contest path |
| `verify` | Reviewed outcome | voucher_verification | app | actor = examiner, subject = the vouch event, outcome, basis, time; **Finality** on the vouch (§5) |
| `report_safety`, confirmed as a case | Human testimony, reviewed | safety_report | human | as attest, plus the case URI and the operator ruling as the reviewing authority; audience/purpose = `safety` |
| Mandate `accept` … `accounted` | **Role claim** (App-witnessed activity) | role | app | actor, subject, group boundary = room URI, role label, period (accept → ended), authority = the founding grant URI, time, consent |
| pengesahan by another (Assent `settle` or a person's accept) | **Reviewed outcome** | reviewed_outcome | app for the settle event; human for a person's accept | subject = the laporan/LPJ URI, reviewer = the assembly rule or the accepting person, criteria = the room's declared rule, conclusion = accepted or rejected, time, contest path |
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
| witness / source | app id for witnessed; the actor for testimony; **vantage** `direct \| hearsay \| opinion` on every human testimony | **new field on attest, appreciate, vouch** |
| authority | a fixed phrase per act (table in §2), or the grant URI where one exists | **new field, derived, not typed** |
| audience / purpose | `living_record`, `standing_evidence`, or `safety` | unchanged |
| evidence | the act's evidence URIs; `known_gaps` string | **`known_gaps` new, default "off-app work not observed"** |
| time | `activity_at`, `observed_at`, `claimed_at` | raya keeps one `at`; the three are derived: activity = the referenced event's time, observed = the fold time, claimed = the act's time |
| consent | `book_open_at` and the grant id | present by construction |
| contest | the `raya://orang/<slug>/amanah/case/<n>` path | present by construction |
| sensitivity | `safety` acts are `confidential`; everything else `member-visible` | derived |
| processing basis / jurisdiction | one constant per deployment | config |
| affected parties | the `about` target's author where the act is about a post | derived |
| accountable operator | raya's operator log URI | constant |

## 3.1 Raya-native wire adapter

The contribution endpoint accepts raya's echo record without renaming its keys. `raya_act`,
`rung`, `intended_use`, `authority`, `subject`, `actor`, `recorded_at`, `receipt`, `context_ref`,
`evidence`, `entitlement`, `vantage`, `known_gaps`, `contest_path`, `sensitivity`, and exactly one
of `claimed_at` or `observed_at` stay the public wire names. `role` plus ISO-8601
`period.from`/`period.to` realize a role claim; `claim` plus `outcome` realize a reviewed outcome.
`assistance` is optional on the wire because witnessed records omit it; when present it is
`none | none_declared | assistant | agent:<seat>` and non-`none` attribution is admitted only for
`attest` or `appreciate`.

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

# 4. The twelve gaps, each with an owner

| # | Gap | Owner | Shape it must reach |
|---|---|---|---|
| 1 | The wire does not exist: v1 serves token, onboarding, key lifecycle, one snapshot submit | **RataHQ** | endpoints for: submit typed claim (envelope), submit lifecycle event, read owner-presented passport projection, read dispute state. Same ceremony as today: idempotency key, expected epoch, closed problem registry, byte-identical retry |
| 2 | Submitted observations are `affirmative/adverse` counts per pair | **RataHQ** | counts become a derived view only; input is typed claims from §2. raya sends no adverse edge except a reviewed safety report |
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
`lifecycle_event_ids`. The owner-presented projection returns only `subject`,
`owner_presentation_grant_id`, `purpose`, `recipient`, `period.starts_at_unix_seconds`,
`period.ends_at_unix_seconds`, `counts_by_domain.<domain>.affirmation`,
`counts_by_domain.<domain>.attestation`, `counts_by_domain.<domain>.endorsement`,
`counts_by_domain.<domain>.participation`, and `coverage_states`. The four domain counts are the
derived view in gap 2, never a submission vocabulary, headline total, cross-domain rank, or
whole-person score. `coverage_states` uses only the six §6 names. Problem responses retain the
pre-existing closed production-consumer Problem fields and registry.

# 5. Lifecycle word map

RataHQ requires seven lifecycle semantics on every claim (`evidence/claim-lifecycle.md`). raya's acts map as follows; what has no word on one side is said so.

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

raya's passport surfaces draw RataHQ's six states by name (`passport/coverage-and-unobserved-contribution.md`): **observed activity**, **declared inactivity**, **not observed**, **not integrated**, **not disclosed**, **unknown**. The last four are never drawn as a fault. raya's four outage faces (building / remembered / unavailable / tombstone) remain the *network* answer and sit beside, not instead. "Belum ada lencana" stays neutral-hopeful and maps to **not observed**.

# 7. Consent shape

`grant_grid_consent` becomes `grant_grid_consent: purpose · recipient · period · domain?`. Before the act is written, the person sees a **preview**: the projection as the recipient will see it, the purpose, the named recipient, the period, the coverage and disclosure scope lines, and the recipient's duties in plain words. Authorization without that preview is invalid on the RataHQ side (`passport/person-controlled-disclosure.md`) and refused on the raya side. `withdraw_grid_consent` stops disclosure; it never recalls a delivered fact.

# 8. raya's rating form, offered upstream

RataHQ has not decided what a rating looks like. raya already draws one that obeys every upstream rule, and offers it as the candidate:

- **four counts per domain, never one number** — affirmation, attestation, endorsement, participation, each a list with receipts in reach;
- **categorical standing** — you hold an endorsement in a domain or you do not; no 73%;
- **growth against your own past only** — "two vouches last year, nine now", from dated mirrors;
- **the four-word glow** for monthly contribution — quiet / dim / warm / bright — which is a contribution weather word, not a trust score, and is never sorted on;
- **names, not numbers, in the flow** — "Siti dan 2 orang menandai membantu", never "12 helpful".

The evaluation criteria are RataHQ's own, including gaming pressure. The result is written upstream as a card, adopting or refuting.

# 9. Fixtures — the handshake

Both sides must pass these eight, end to end: raya emits through its adapter, RataHQ admits, raya reads the projection back with an owner-presented grant.

| # | Fixture | Expected |
|---|---|---|
| F1 | `co_work` from a closed kegiatan, two members, book open | admitted as participation; envelope complete |
| F2 | `appreciate` about a post, vantage direct | admitted as affirmation |
| F3 | `attest` with domain and one evidence URI, `assisted_by: assistant` | admitted with attribution recorded |
| F4 | `vouch` standard, basis verbatim, stake 2; then `verify: verified` | admitted; second claim marks Finality |
| F5 | Mandate `accounted` + Assent `settle` accepting the LPJ | role claim and reviewed outcome admitted as **two** claims |
| F6 | `file_case` then `rule: voided` on F4 | Dispute then Revocation; stake returned on raya side |
| F7 | `co_work` for a subject whose book is closed | **refused at raya**, never sent; RataHQ never sees it |
| F8 | passport read with purpose, recipient, period | projection returns the four counts per domain, coverage states, no headline number anywhere in the body |

Fixture files live at `api/production-consumer-v1/fixtures/raya/` in RataHQ and at `test/fixtures/contribution_seam/` in raya, byte-identical request bodies.

# 10. Status log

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
