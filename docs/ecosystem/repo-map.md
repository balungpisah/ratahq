# RataHQ repository map

What RataHQ is meant to be, what it does today, and where the two differ. This is an assessment only: no gap below has been fixed.

- **Commit mapped:** `f03127c9aea5e77ca1a9cd7b9fb4574510cbe31f` (`main`, 2026-12-07). Line numbers refer to it.
- **Mapped on:** 2026-12-23.
- **Status:** draft for the owner's review. It records findings and does not change any decision.
- **Method:** six independent reviews from different angles, then eight fresh reviewers who tried to disprove the findings, then a final audit of this page and of areas nobody had read closely. Gaps that did not survive are listed under [Refuted or narrowed](#refuted-or-narrowed).
- **Left out on purpose:** this repository is public. Private sibling products are not named or described, and findings that could help an attacker are only counted, as [`SECURITY.md`](../../SECURITY.md) requires. The owner has both separately.

Words used for evidence: **run** means reproduced with a test or script, in debug mode on the in-memory store unless stated. **Read** means traced in the code. **CI** means covered by the green [Verification run](https://github.com/balungpisah/ratahq/actions/runs/47755355759) on this commit, which includes PostgreSQL.

| Label | Meaning |
| --- | --- |
| Working | Built and checked |
| In progress | Intended and on a current plan, not finished |
| Gap | Promised but missing or wrong, and nobody is on it |
| Unclear | Intent is disputed or unknown, so the owner decides |

The working plan last changed on 11 November 2026, so "current" is uncertain for every item on it. This map calls planned work In progress unless a current document says it has already shipped. In that case it is a Gap.

Path shorthand: `service/` is `engine/ratahq-service/src/`, `http/` is `engine/ratahq-api/src/`, `identity/` is `engine/ratahq-identity/src/`, `web/` is `web/src/`, and `contract/` is `api/production-consumer-v1/`.

## The short version

1. **The core works.** A product can register, enrol its members, send signed evidence and get a real trust opinion about them. For a product's own evidence, the trust calculation matches its written specification.
2. **The main promise does not work yet.** Trust cannot follow an ordinary person from one product to another, because nobody can complete the claim that links their accounts.
3. **No sibling product uses RataHQ today.**
4. **The newest layer is the weakest.** Seven of the thirteen clear bugs below (B2, B4 to B7, B10 and B12) came with the changes of 6 December 2026. CI stayed green because nothing checks a page's request or the server's reply against the published contract.

## Purpose

**Author statements**

- "trust earned somewhere should help a person begin somewhere new", "without creating a universal score of human worth" (`README.md:9`).
- "a platform feeds signals, RataHQ calculates", giving "a passport that helps one member decide how far to trust another member" (`docs/plans/2026-11-10-codebase-untangling-pass-2.md:18-20`).
- "one person human person is one user. their account on other platform should be connected if user wants to be recognized as one person in ratahq" (same file, line 41).
- "the counting is Ratahq domain, the data feeding is platforms" (`docs/plans/2026-11-10-platform-trust-api.md:105`).

**In plain words (inference).** Products tell RataHQ small, signed facts about what happened between their members. RataHQ keeps them and answers one narrow question: in this area of activity, how far does the evidence support relying on this person? It says "I cannot tell" when it cannot. If the person agrees, that history can help them start somewhere new.

**Who it serves:** the platform developer first (`AGENTS.md:22-24`), then the person described, who "sees and contests their record" (`AGENTS.md:25`), the operator who runs it, and the member deciding about someone else.

**How the intent moved.** Research into spreading trust through a network was rejected in August and September 2026. The owner then launched live trust opinions on 10 November. The three-view passport, ratings and the four separate outputs have no recorded decision ending them, but nothing current builds them.

## Decisions already made

The continuation plan lists these under "Decisions that stand (do not reopen without the owner)" (`docs/plans/2026-11-10-continuation-plan.md:288-301`):

- "One human is one RataHQ person; accounts are connected only when the person wants it".
- A platform may add users before they sign in.
- "a claim is never proven by the platform alone". A sign-in through the platform's own provider "never opens cross-platform use".
- The calculation is live. Platforms feed data and need no configuration, and a signed release is optional.
- Sharing works inside a single tenant. This limit is "accepted and documented".

## What RataHQ owns

- The record of contribution evidence and its later corrections, disputes and withdrawals.
- The calculation of a trust opinion for one member, one context and one view.
- Built-in trust defaults, and governor-signed releases that override them.
- The person record that can link one human's memberships across applications.
- Presentation grants, which decide who may read an opinion.
- The versioned consumer contract in [`api/`](../../api/) and the client libraries in [`sdk/`](../../sdk/).

## What RataHQ should not do

Author statements:

- Produce a universal score, or present an opinion as a person's worth (`README.md:9`, `AGENTS.md`).
- Decide for the reader. Applications inform a relationship and do not rule on it (`knowledge/vision/founding-laws.md:83`, `knowledge/vision/product-boundary.md:32-46`).
- Act as a job board, router or ranking (`knowledge/applications/job-market.md:33,41`).
- Show "no answer" as zero or as distrust (`AGENTS.md`).
- Let a language model change live parameters (`docs/llm-parameter-advisor.md:5-27`).
- Let an operator act as the person (`docs/plans/end-person-authentication.md:8`).

Inference: RataHQ should not become a product's login, membership list, approval step, receipt store or audit log. An opinion may inform an approval and must never grant one.

## Links to the other products

**There is no working link today with any of the four sibling products, in either direction.** Code, dependencies, configuration, history, issues and pull requests were searched, using RataHQ's name and its vocabulary. Unfetched branches and live host settings were not checked.

| Product | RataHQ provides | RataHQ needs | Label |
| --- | --- | --- | --- |
| Elzoo | None today. A research draft describes a separate-service adapter, "turned OFF" for the pilot and frozen behind it | None today | Unclear: the draft states a decision, but no separate owner approval was found |
| Three private siblings | None today | None today | Unclear: no intended relationship is recorded |

Elzoo's draft (in Elzoo's own public repository, `docs/research/ai-orchestrated-org/03-societal-ecosystem-ratahq.md`) assumes RataHQ is harder to adopt than it is. It says a signed roster and release are required, that members outside a roster never count, and that the defaults are not shipped. All three are false at this commit (`service/trust_release.rs:293-357`, `service/trust_evidence.rs:75-79,294-299`; run). It drew at least part of this from RataHQ's own outdated page, listed as B13 below.

**Other clients.** The public [Jejak](https://github.com/balungpisah/jejak) project has the only real client code found. Its client made 20 calls that RataHQ's real handlers all accepted, in memory and on one machine (run). It defaults to its own local backend and has been quiet since 9 December.

### What a product would do to use RataHQ today

1. The operator starts RataHQ with its secrets in place.
2. The product creates an Ed25519 key and files a request at `/join`. The operator approves it.
3. The product gets a token, then enrols each member with `POST /api/v1/memberships`.
4. It gets its own platform handle and sends signed evidence with `POST /api/v1/evidence/records`.
5. It registers a grant with `POST /api/v1/passport/grants`.
6. It asks `POST /api/v1/passport/trust-opinion` and reads `abstentions` before any number.

**Working.** CI runs the real server process on PostgreSQL and requires a numeric opinion (`engine/ratahq-api/tests/production_consumer_process.rs:1058`). A newly self-registered product was also run in memory: one observation gave 0.6666 and three gave 0.7999.

Three limits apply. The opinion uses only that product's own evidence. The member takes no part, so consent is whatever the product declares. The product's access ends after a year (M4).

## Key ideas and rules

| Term | Meaning |
| --- | --- |
| Tenant, application | A tenant holds one or more applications. Evidence is read inside one application unless another is named and allowed |
| Membership handle | A member's identifier inside one application |
| Claim (of a membership) | The person's own confirmation that a membership is theirs. It needs the platform's link and the person's sign-in |
| Typed claim | A contribution record in the older record path. It never enters a trust opinion |
| Evidence record | A signed fact: an assessment, outcome, resolution, vouch or similar, tied to a context |
| Community, personal view | The answer from the platform's starting points, or from one named member's |
| Abstention | A typed reason why no value is given |
| Grant | Permission for a named reader and purpose, for a period |
| Trust release | Governor-signed settings that replace the built-in defaults |

| Rule | Verdict |
| --- | --- |
| No floating-point numbers. Served answers use certified interval bounds; exact fractions are the offline mode | Working: 195 engine tests run here, CI |
| The same input gives the same bytes, in any order | Working: CI |
| Rounding always goes toward less trust | Working: CI |
| Records are not rewritten; changes are added after them. Evidence changes are signed. Erasure removes the content and leaves a marker | Working: CI |
| An abstention is absent, never zero | Working: CI. No page breaks this (read) |
| A personal view never changes the community view | Working: CI |
| Self-evidence has no weight, and one control group has one budget | Working for local evidence: CI |
| Safety reports never affect trust | Working for safety reports: CI. See M3 for borrowed records |
| One application cannot read another's data | Working: CI, and four reviewers looked for a break and found none |
| A signature cannot be reused for another record kind | Working: run |
| One fact counts once | Working for local evidence, where a "fact" is the name the platform gives it. Not settled for borrowed evidence (M3) |
| Every cross-application use needs a claimed membership | Unclear: the plan requires it but leaves operator-added people open (`docs/plans/2026-11-10-continuation-plan.md:242-247`), and today they are allowed without a claim |

## Capabilities

| Capability | Label | Basis |
| --- | --- | --- |
| Tokens, registration, key rotation, tenant isolation | Working | CI |
| Enrolment, invitations, platform handle | Working | CI |
| Evidence records and changes to them | Working, except B3 | CI, run |
| Trust opinion from a product's own evidence | Working | CI, run |
| Trust opinion using another application's evidence | Unclear (M3) | Run |
| Linking a person across applications | Gap (M1) | Run |
| `/me`: sign in after a platform invitation, view, add or remove a sign-in method, leave, recover | Working | CI |
| `/me`: contest a typed claim | Working, with no test in the repository | Run |
| `/me`: see and withdraw grants | Gap (B2) | Run |
| Merging and splitting people by two adjudicators | Working on the server. The console buttons fail (B4) | CI, run |
| Operator console: registration decisions | Working for approval. Refusal fails if the reason is blank, although the page calls it optional | Run, read (`web/surfaces/operator/OperatorApp.tsx:540`, `service/consumer/registration.rs:759-763`) |
| Operator console: client and identity controls | Gap (B4) | Run |
| Rust, TypeScript, Python and Elixir clients | Working, except B5 and B11 | CI, run |
| Offline trust tools, simulator and parameter advisor | Working. Nothing exports a live area for them to read | CI, read |
| Crash, retry and restart safety | Working | CI, read |
| Tamper detection | Working. Rolling back the whole database is not detected, and this is declared | CI, read |
| Backup and restore on the current schema | Working for dump, restore and restart. The operator script has B8 | CI, read |
| Deployment of this commit | Unclear | The last recorded deployment is from 28 and 29 September 2026, before live trust opinions and the new pages |
| Room moderation checks that participants are still members | In progress | Read (`service/consumer/projection.rs:525-556`). Planned in `docs/plans/2026-11-10-codebase-untangling-pass-2.md:125-134` |
| Large-scale evidence loading (continuation plan, step F) | In progress | Changes are now incremental, but a cold start still reads the whole tenant |

## Ranked gaps: clear bugs

Fixing these does not change what RataHQ means. Confidence is high unless noted.

| ID | Gap and smallest example | Evidence | Impact |
| --- | --- | --- | --- |
| B1 | **CI now fails on every new commit, for two separate reasons.** First, `serde_json` 1.0.151 has three published advisories, so the dependency audit stops the job. Second, two later checks compare the stored admission evidence with today's date, and it expired on 22 December 2026 | `engine/Cargo.lock` and RUSTSEC-2026-0649, 0650 and 0659, all fixed by 1.0.157: seen in [CI for this map](https://github.com/balungpisah/ratahq/actions/runs/51251297270). `operations/production-admission/evidence.json`, `scripts/production-admission/check_evidence_packet.py:339`, `scripts/test_all_gates.sh:34-35`: run locally on unmodified `main`, not yet reached in CI | No fix can show a green result until both are settled. Whether the advisories can be triggered in RataHQ was not assessed. Refusing expired evidence at release is correct, but ordinary development should not depend on the date |
| B2 | People never see who can read about them. The `/me` grant list filters on `owner_grants.grants`, but rows are stored as `grants/grant`. With two live grants the page shows none, and its withdraw buttons come from that list | `service/consumer/grants.rs:633`, `service/owner_grants_rows.rs:12`. Run twice, independently. Correcting the one string fixed it | A person cannot see grants, or withdraw them from the page |
| B3 | Expired evidence can no longer be disputed, corrected, withdrawn or erased, but it still counts. A wrong record is locked in once it expires. Policy says "An expired claim may also be disputed" | `service/evidence_contracts.rs:1140-1144`, `knowledge/evidence/claim-lifecycle.md:60` (a draft policy). Run: five actions refused after expiry and accepted before | Any product can hit this. Whether expired records should count at all is M6 |
| B4 | Operator controls that cannot work. Suspend, resume and revoke are always refused, and "disable authority" is missing. Each client's key can be rotated only once, because the page always sends epoch 1. Complete recovery, Approve and Refuse always fail, because the page does not send the required reason | `web/surfaces/operator/OperatorApp.tsx:169-173,352-354,789,824,839`, `engine/ratahq-shell/src/operator.rs:502-533`, `engine/ratahq-shell/src/identity.rs:213,541`. Run through the page's buttons and the real shell with a stand-in API, except the second rotation (read) | An operator cannot cut off a client or finish a recovery from the console. The API still can. This worked before `53dd20f` |
| B5 | The documented trust-opinion request is always refused. The examples send flat period fields and the server needs a nested `period`. The agent-skill example then looks for `abstentions` in the wrong place | `sdk/typescript/README.md:36`, `sdk/python/README.md:35`, `engine/ratahq-shell/static/llms-full.txt:150`, `skills/ratahq/SKILL.md:119`, `web/surfaces/consumer/ConsumerApp.tsx:487`, `service/trust_opinion.rs:88-105`. Run | A new integrator's first trust request fails. The console shows the numbers only as raw JSON |
| B6 | The published contract and the server disagree. Explained answers can carry `is_platform`; memberships can be `operator-declared`; the record page returns `next_cursor`. The closed schemas forbid all three. Seven newer operations publish no field list | `service/trust_opinion.rs:193,202`, `service/consumer/memberships.rs:179-185`, `contract/schemas/membership-response.schema.json:15`. Run for the first two, read for the rest | A strict client rejects valid answers |
| B7 | The agent confirmation box never closes after Cancel or Approve, so the page stays covered until reload | `web/lib/agent-bridge.tsx:58`. Run | A person working with a browser agent is stuck |
| B8 | A backup can be saved with the wrong image name, or without its manifest. No alert rule covers a failed backup | `scripts/development/backup-postgres.sh:187`, `deploy/development/compose.yaml:146`. Read | Trouble at restore time |
| B9 | One custody guide tells the operator to rotate keys in a way that stops the service from starting. Old evidence keys can be registered only from tests | `operations/development-host-custody.md:30-39`, `service/custody.rs:436-470`. Run. No data is lost: restoring the old files recovers it | An outage, and no working rotation |
| B10 | Five evidence and trust counters always read zero, so five alerts can never fire | `http/telemetry.rs:328-346`, `deploy/observability/alerts.yaml:159-196`. Read | These five signals are blind. Other alerts work |
| B11 | The Elixir client sends an empty value as the text `"nil"`. Lifecycle events are then refused, and a typed claim could store the wrong text | `sdk/elixir/lib/ratahq_consumer/session.ex:876-878`. Run; storage was only read | Bad data from Elixir clients |
| B12 | A refused attempt to create a grant on `/me` signs the person out | `service/persistence/subject.rs`. Run | Confusing, no data harm |
| B13 | Current-looking documents describe the previous product. One says the trust defaults do not exist, another says receipts are not authenticated. Three gate scripts require the old wording, so documents and gates must change together. Part of the receipt warning is still true: the revision stamp is not protected | `knowledge/trust/evidence-flow-trust.md:137-151`, `docs/architecture.md:221-224`, `operations/production-consumer-v1.md:260-263,696`, `scripts/production-consumer/check-contract.sh:10`, `check-readiness.sh:29`, `audit-contract.sh:43,65,218`. Read. The gate wording is In progress (plan step G, wave 9); the other pages are a Gap | It has already misled one sibling's design |

**Smaller bugs:**

- Three of the four purpose choices on three pages are always refused (run).
- The operator's operations table shows no target and checks some rows on the wrong route (run).
- An adverse judgement endorsement is accepted and then ignored (run).
- Re-enrolling an operator-added member is recorded as `existing-unclaimed` (run).
- The TypeScript client rounds BigInt values above 2^53 after signing them, and the server refuses the result (run; the refusal was read).
- The version-compatibility rehearsal cannot pass for its default base (read).
- The parameter advisor's "yield" check compares fixed defaults instead of the candidate settings, so it always passes (`engine/ratahq-engine/src/trust/simulate.rs:997-1120`, run). No bad setting was shown to get through.
- Keep-alive is on although the runbook says it is off (read).

**Security-relevant findings, details withheld:** nine. The owner has them separately.

**The shared cause.** The contract gate promises that real responses are checked against the schemas, but its test reads only fixtures, and live tests remove `is_platform` first (`service/trust_opinion_scenario_tests.rs:764`). Web tests use invented replies. Two checks would have caught most of B4 to B6: validate every successful test response and every documented example against the contract, and press every button of the built pages against the real shell.

## Ranked gaps: changes to what RataHQ means

These need the owner's decision first.

| ID | Finding | Evidence | Label |
| --- | --- | --- | --- |
| M1 | **Nobody can claim their membership.** The README says the claim ships. Accepting one needs a RataHQ-level sign-in, and only a unit test can create that sign-in route. With the route added by hand, the ceremony completed | `README.md:25,107`, `service/persistence/subject.rs:1980`, `identity/register_enrolment.rs:180`. Run three times, independently | Gap. See the note below |
| M2 | **An operator can join a person to another application without asking them.** The approved exception was to end once invitations shipped, which they have. Re-running the same setup also re-adds someone who left. This is the only route to cross-application trust today, so closing it before M1 switches that off | `service/service.rs:484-490`, `docs/plans/end-person-authentication.md:361-368`. Run | Gap |
| M3 | **Another application's evidence is already live, ahead of the plan and the contract.** The server accepts a `sources` list that the contract does not publish. The plan lists this as later work that needs the claim first. Borrowed records follow looser rules than local ones, one old record can remove the whole answer, and only an explained answer shows that outside evidence was used | `service/trust_opinion.rs:97-101`, `contract/README.md:659`, `docs/plans/2026-11-10-continuation-plan.md:284-285`. Run. Only people an operator added to the source application can be affected | Unclear |
| M4 | **A self-registered product loses access after 365 days.** Rotating its key does not extend it and no renewal exists. A code comment shows the year was chosen on purpose, but no document tells the client | `service/consumer/registration.rs:46-48,487,545`. Run | Unclear |
| M5 | **Consent is what the platform declares.** After a person withdraws a grant, the platform can register it again at once. A platform can also enrol and rate someone who never joined, which a policy page rules out | `contract/README.md`, `knowledge/trust/nonparticipant-and-post-exit.md`. Run | Unclear |
| M6 | **Expired evidence keeps counting.** A code comment says this is intended. Draft policy says an expired record is "stale or invalid for the stated purpose" | `service/trust_evidence.rs:44-45`, `knowledge/evidence/claim-lifecycle.md:28`. Run | Unclear |
| M7 | **Two evidence meanings are live but unpublished:** hearsay and judgement endorsement. The plan lists both as later work, so the code is ahead of the contract. Adverse hearsay moved an answer from 0.5949 to 0.4234 | `service/evidence_contracts.rs:231-240`, `docs/plans/2026-11-10-continuation-plan.md:284`. Run | Unclear |
| M8 | **A dispute removes evidence at once.** The platform must sign it and may name any active member, and the contract publishes this rule. A policy page says filing alone should not invalidate a claim | `service/evidence_contracts.rs:1419-1424`, `contract/README.md:407-408`, `knowledge/evidence/dispute-due-process.md`. Run | Unclear |
| M9 | **Leaving does not erase typed claims.** Evidence records can be erased. The deletion method is openly undecided | `engine/ratahq-store-postgres/permissions.json:7`, `knowledge/passport/retention-erasure-and-exit.md:41`. Read | Unclear |
| M10 | **The four separate outputs are not offered separately.** The product gives one opinion with two views | `README.md:14`. Read; medium confidence | Unclear |
| M11 | **After a merge or split, evidence follows nobody.** A fact about a duplicate account does not reach the surviving person. After a split, the separated person starts with an empty handle and no route was found to reattach their history | `knowledge/architecture/identity-context-and-external-account-binding.md:110`. The merge was run; the split was read | Unclear |

**Unresolved disagreement on M1.** Reviewers split between Gap and In progress. The owner's direction and an ordered plan exist (`docs/plans/2026-11-10-continuation-plan.md:227-252`, step E). But plans last changed on 11 November, there is no open pull request, and the README says it has shipped. This map uses Gap. If step E is active, the work is In progress and only the README is wrong.

## Refuted or narrowed

- **"Clicking twice repeats an action"** was refuted by reading. The server blocks or absorbs every repeat.
- **"A page agent's own tools can approve their own request"** was refuted by a run. A script on the page can still press the button, so "non-bypassable" in `skills/ratahq/SKILL.md:247` is too strong.
- **"Two applications can collide on one idempotency key"** was refuted by reading.
- **"An expired record is permanent"** was narrowed. Its weight fades and new records can offset it.
- **"One good foreign record lowers trust"** was narrowed. It is how the fixed budget works, and local members do the same.
- **"The README falsely says the current code is admitted"** was narrowed. It says the opposite.

## Questions only the owner can answer

1. Which product should use RataHQ first, and what is its place among the others?
2. Elzoo's draft says to keep RataHQ separate, connect through an adapter, and leave it off in the pilot. Is that your decision?
3. Is step E, the person's claim, active? Who runs the RataHQ sign-in it needs?
4. Should another application's evidence count today? If so, must that application vouch for it, and may application-local records travel?
5. May an operator, or a platform, include a person who has not agreed? May a platform restore a grant the person withdrew?
6. Should a product's access expire after a year, and how is it renewed?
7. Should expired evidence count? Should a dispute remove evidence before anyone reviews it?
8. Should hearsay and judgement endorsement be published or refused?
9. When a person leaves, what must be erased?
10. Should the accepted one-tenant limit change?
11. Are the four separate outputs still the goal, or did the trust opinion replace them?
12. After two accounts are merged or split, should evidence follow the person, and who approves that?

## Suggested order for the next stage

Inference, for approval:

1. B1, because it blocks everything after it. Then B2 and B3, because they limit a person's control and are small.
2. The missing contract and page checks, then B4 to B7, so that the fixes stay fixed.
3. The withheld findings, then B8 to B13.
4. M1, then M2, then M3, after questions 3 to 5 are answered.

## Not checked

The last review round refined known findings and added small ones, but overturned none, so the rounds stopped there. These areas remain open:

- Any live host, its settings or what is deployed now.
- PostgreSQL under load or with simultaneous writers, beyond what CI covers.
- A real browser. Pages were run in a simulated one.
- Whether the default trust parameters are statistically good.
- Every dated audit item, and most architecture and passport cards beyond targeted reading.
- The Elixir test suite and web test suite locally. CI ran both.
