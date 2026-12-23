# Codebase untangling, pass 2 — 2026-11-10

Status: closed. This file is a decision log, last updated on 2026-11-11; its wave table does not
show later work. [Architecture](../architecture.md) describes the code as it is.

Pass 1 (`2026-11-10-codebase-untangling.md`, D1–D14) was structural only and landed in `c70cb53`.
Pass 2 goes deeper, with the owner's stated priority: calculation completeness, correctness and
performance for a large trust ledger of people.

## Owner decisions for this pass (2026-11-10)

- Comments: yes — remove comments that only restate the code.
- Tests: yes — remove tests that would not catch a real bug; fix the ones that fail without one.
- Clean cut authorized "on everything necessary": sealed formats, store schema (new migrations),
  public contract and gate pins may change where the redesign needs it. No customers exist; the dev
  host is re-initialised, not migrated.
- Algorithm choice delegated: "use markov chain, or any algorithm u see fit"; the vision is the one in
  `knowledge/vision/` and `knowledge/trust/`.
- Product framing (owner, same day): RataHQ is offered to interactive platforms (social, chat, …) to
  track their members; a platform feeds signals, RataHQ calculates, and the result is a passport that
  helps one member decide how far to trust another member.
- Approved (owner, same day): **platforms get a public route to submit the inputs of the reliability
  calculation** (assessments, outcomes, resolutions and the other evidence kinds). Today only the
  operator's offline tool can submit them, so a platform can ask for a reliability derivation but
  cannot feed it. This replaces the 2026-09-07 retain-quarantine disposition for the evidence ledger
  once its named residual (EVIDENCE-UNBOUNDED-LIST) is cleared by R4. A dated successor record is
  written with the wave that lands it.
- **Commit and push authorized (owner, same day):** "u may do commit, push or anything anytime. i
  authorize u to do that." Practice for this pass: commit on `main` per verified wave; push when the
  full workspace gate is green, so CI and the alarm workflow never see a half-landed wave.
- **Live propagation — operator risk acceptance (owner, same day).** The lead told the owner that the
  operator record of 2026-08-30 chose "no propagation", that two falsification campaigns rejected the
  candidate (coverage, aggregate non-harm, worst-cell harm; captured-anchor gain exactly 1/16 in the
  pinned fixture), and that going live needs a written risk acceptance. The owner answered: "it
  suppose to be 'live' right ? whats the uuse of offline calculation ? hence we choose rust to be able
  to calculate those chains or other algorithm quickly and correctly so we can serve more people" and
  "we put algorithm to a good use, record and calculate network of people give trust to each other
  from small signals." This is the new dated written record the first-party engine register requires:
  the operator accepts bounded, exactly attributable anchor/insider influence in exchange for a live
  contextual orientation. The knowledge card that records it lands with wave 6 (R15).

- **Members (owner, same day).** "in Ratahq one person human person is one user. their account on
  other platform should be connected if user wants to be recognized as one person in ratahq." Asked
  whether a platform may add a user and send signals about that user before the person signs in, the
  owner chose option A: yes; the member is "unclaimed" until the person signs in, its signals count
  only inside that platform with the smaller budget, and moving trust to another platform always
  needs the person's claim and grant. Design: `2026-11-10-platform-trust-api.md` section 5a.
- **Order of work (owner, same day):** first make the main engine foundation work and prove it; do
  hardening after that; use published research on attack patterns then ("w dont start from scratch").
  Lead reading: defences that are part of the shape of the math stay in the foundation (seed-rooted
  chain, budgets, earned referral, copies count once, quorum) because adding them later changes every
  result. Tuning, adversarial simulation at scale, literature review and extra defences are the
  hardening phase and are not in this pass.

## Baseline

`bash scripts/production-consumer/workspace-gate.sh` on clean `c70cb53`: exit 0,
`PRODUCTION_CONSUMER_WORKSPACE_OK`, 49 targets, 1,533 passed, 0 failed, 0 ignored.

## What the vision requires of the calculation (read from the knowledge bundle)

- The ledger stores scoped assertions and lifecycle events. No number is a person's trust balance
  (founding laws 2, 9, 14). Standing is a derived, contextual, explainable view.
- Two channels that never merge: admitted **direct evidence** (authoritative, production) and
  **contextual orientation** (propagated standing). Production disposition, decided by the operator on
  2026-08-30 and confirmed by two rejected falsification campaigns: direct evidence, no propagation;
  the contextual channel returns the typed abstention `propagation-not-authorized`.
- The propagation method is fully specified: `ContextualTypedLipschiTrust-Exp-1`, an exact-rational,
  positive-only, row-substochastic, clipped-restart Markov iteration with hard depth, explicit sinks,
  exact conservation and per-atom trace (`knowledge/trust/standing-propagation-computation-contract.md`).
- The direct-evidence reliability derivation is specified in
  `docs/records/contextual-passport-v2-phase-4-design.md`: Beta posterior, quantiles by deterministic
  bounded-iteration search, outward rounding to a frozen decimal grid, typed abstention.

## Lead decisions on the algorithm

1. **Direct-evidence channel gets complete arithmetic.** Today `certified_beta_quantile` handles only
   Beta(1,1), Beta(a,1), Beta(1,b); every mixed-evidence posterior abstains. The Phase 4 record asks for
   the general quantile. Method chosen: for 0<x<1,
   `I_x(a,b) = A / (A + C)` with `A = F(a+b,1;a+1;x)/a`, `C = F(a+b,1;b+1;1-x)/b`
   (from `B_x(a,b) = x^a (1-x)^b / a · ₂F₁(a+b,1;a+1;x)` and `B_x(a,b) + B_{1-x}(b,a) = B(a,b)`; the
   irrational factor `x^a (1-x)^b` cancels). Both series have positive rational terms with an
   elementary geometric tail bound, so partial sums give a certified enclosure in outward-rounded
   fixed-precision rational interval arithmetic. The quantile is found by bisection on the frozen
   decimal grid; a grid point that cannot be decided inside the iteration ceiling only widens the
   bracket (sound, conservative); a bracket wider than policy abstains as today.
2. **The engine computes the Markov chain it already checks.** `ratahq-engine` builds the mechanism
   manifest and validates/attributes/revokes over an execution artifact, but nothing in the engine
   executes: the executor lives only in the quarantined experiment oracle. Add
   `ratahq_engine::propagation::execute(manifest, parameters) -> ExecutionArtifact`, the exact
   clipped-restart iteration of the computation contract over the engine's own types, fail-closed on
   resource budgets, with `ratahq-cli execute`. The experiment oracle stays the independent reference:
   a cross-check test in the oracle crate compares both implementations.
3. **The door opens through governance, not through a code flag.** (Revised after the owner's risk
   acceptance above.) The passport's `contextual_orientation` channel stops being a constant
   abstention. It is computed live when — and only when — the tenant has an active, governor-signed
   standing release for the requested context: an anchor policy (law 7: anchors are governance) and a
   parameter set. Without one, or when control is unknown, the graph has no anchor-reachable mass for
   the subject, or a resource budget is exceeded, it returns a typed abstention. Abstention is never a
   low score.
4. **What "live" serves.** Per the vision: never one number for a person. The channel stays separate
   from direct evidence and carries, for one subject in one context: the anchor-relative score vector
   (the register's revocation-stable consumer score), coverage, sinks, the exact manifest / method /
   parameter digests, and a path explanation on request. First mode: Common standing inside one
   tenant's population, read through the same owner-presented grant as the rest of the passport.
   Recipient-relative mode needs a direct-experience transition policy and is a later step.
5. **How it is fast and still exact.** Clipping scales every atom at a node by one factor, so the
   iteration is linear per anchor group once the factors are known: values and the per-anchor-group
   decomposition cost O(depth × edges × anchor groups) exact-rational steps, with no path enumeration.
   Path receipts are enumerated only for the one subject being explained, backwards from that subject,
   bounded by depth. One result per (tenant, context, evidence revision, release) is computed once on
   the bounded blocking pool, single-flight, and cached; a request is a lookup. Resource ceilings are
   explicit and fail closed.

## Redesign — root fixes above the problems they solve

Problem IDs refer to `2026-11-10-untangling-pass-2-inventory.md` (A engine, B derivation, C persistence,
D stores, E identity/tenancy, S service core, F2 api, G shell/client, H tests).

- **R1. Canonical encoding has one owner.** New dependency-light crate `ratahq-canonical`:
  domain-length-prefixed signing message, strict lowercase hex, `sha256:` digest string. Bytes
  unchanged. — E14, C11, A13, B15, F2-23, part of A6.
- **R2. The engine computes, and its guards are structural.** Executor (above); `Rational` refuses to
  serialise an unencodable value (A3, removes A2); one receipt classifier (A4, A9, A15); one
  `anchor_group_of` owner and a residue audit that refuses an unknown group (A1); manifest content and
  budget-sink binding validated at ingestion (A7, A8); closed `AdmissionReason` (A14); one identifier
  macro (A12); checked `Rational` constructors, no panicking `Div` (A11); bounded sums (A10);
  `ControlAuthorityRefused` (A17); test-only APIs leave production modules (A18); oracle calls the
  engine's signing message (A6); A16, A19, A21.
- **R3. Reliability arithmetic is complete and its pipeline exists once.** General certified quantile
  (B4); ledger entry points build a cut and call the `_from_cut` functions (B8, B9); precomputed
  per-application index, handle→control map and roster digest in the cut, snapshots admitted once (B2,
  B7, B19); one union-find, one flag table (B13, B14, B23); digests through R1 (B15); B16, B22, B24,
  B25, B26; `mapping_hops` verified, not trusted (B17); served and library paths agree on unknown
  control (B10); room participants admitted like reliability subjects (B11). B12 (degenerate
  dependency cap) is fixed if the Phase 4 record defines the budget; otherwise recorded.
- **R4. One authenticated tenant view, advanced by journal deltas.** The evidence ledger keeps one
  incremental authenticated view per tenant; cuts extend from the journal suffix, single-flight per
  tenant, bounded cache, computed on the bounded blocking pool; store listings are keyset-paged; the
  tenant high-water probe counts only above a verified floor. `evidence_persistence.rs` splits along
  reasons to change (keys / formats / authenticate / ledger / rebuild / cut / manifest-continuity),
  which gives one kind table (C8), one coordinate predicate (C9) and one unsigned-view rule (C10). —
  B1, B21, C3, C4, C7, C13, D1, D2.
- **R5. Evidence integrity is complete.** Roster freshness bound to the journaled `roster_sha256`
  (C5); delivery-binding count checked (C6); one weak-secret rule (C19); clocks fail closed (C23); C24.
- **R6. Identity facts live in state; lookups use derived indexes; a command copies what it
  touches.** New state fields replace decisions read from the trimmed event log (E2, E11, E6); one
  private `RegisterIndexes`, never serialised, rebuilt at restore, updated only at the four mutation
  points (E1, E3, E4, B6, F2-26); restore checks what commands maintain (E12); one admission predicate
  (E9); dead mint/bind paths removed (E10); merge types, restore view and tests move beside the code
  they belong to (E21); E20, E23, E24. Whole-aggregate double clone per command (E5) reduced to one.
- **R7. Tenancy rules have one definition.** One capacity definition (E7); one reactivation predicate
  (E8); one emptiness list (E13); exhaustive resolution outcomes (E16); E22. Client lookup by
  (tenant, application) (B20).
- **R8. Authority lives in rows; a write stores what it changed; no fixed population ceiling.**
  (Revised 2026-11-10 on the owner's instruction: "we need to be able to scale this. why do we have
  to have a limit anyway ?") Today identity, registry, client authority and owner grants are four
  sealed blobs inside one snapshot row, rewritten, re-hashed and re-signed on every write, with one
  shared 4 MiB budget. Every population ceiling in the system comes from that one choice: people and
  memberships (estimated ~7,000, not measured), 4,096 application identifiers ever, 1,024 workload
  clients ever, ~3,700 members per application that ever held a passport grant (estimate), ~1.7 token
  exchanges per second. None of these is a requirement.
  Redesign: each authority entity (person, membership, binding, reservation, recovery-code set,
  invitation, merge record, application, credential epoch, client registration, grant, token,
  owner-presentation grant, consent revision, …) is one row. A command produces a **change set**; the
  change set is (1) the undo record that makes a refused command leave no trace, (2) the update to the
  in-memory state and its derived indexes, and (3) the rows written in the same transaction as the
  operation receipt. Integrity: every row carries a MAC under the service custody key; one small
  signed header binds the revision and a keyed incremental set digest over all rows, so a row cannot
  be forged, dropped or rolled back alone. Start-up loads and verifies rows instead of decoding blobs.
  Ephemeral high-churn data (tokens, assertion replay) get their own table with expiry. The 4 MiB
  budget and the per-collection ceilings are deleted; capacity is the database's and the instance's
  memory, and is measured and stated.
  Second step, not in this pass: load entities on demand so memory stops growing with population.
  — C1, C2, S1, S3, S4, S21, E5 (remaining), E7 (the 4,096 ceiling), D25, D24, S23.
- **R9. Store contract says what adapters must do; both adapters run one conformance suite.** Required
  trait methods, test doubles delegate (D14); dead surface removed (D3 engine-artifact store and global
  gapless journal append, D12, D13, D27); one retention rule, one replay order, one outcome per case
  (D4, D5, D6, D7, D10, D11, D15, D16); paired memory/PostgreSQL tests move into
  `conformance::check_*` (D17, H6, H7); SQL rules as SQL functions in a new migration (D8, D22, D23);
  D19, D20, D21, D26.
- **R10. One command skeleton, one fingerprint rule, one error vocabulary.** `Command` trait: prepare
  (authenticate → validate → fingerprint), apply, `semantic_fingerprint` that excludes transport fields
  (S7, S8, S13, C14, C15, F2-17); exhaustive lifecycle table (S6); one eligibility mapping for passport
  and self-view (S5); owner-grant errors and invariant errors get their own variants (S10, S11, S24,
  F2-4); S9, S12, S14, S16–S20, S22, C17, C18, C21; subject reads leave the writer lock (C20, F2-2).
- **R11. One handler path per kind of request.** `run_mutation` owns the admission permit (F2-1);
  generic write and prepared-read helpers (F2-21); typed history filter owned by the contract (F2-3,
  G9); grant-id grammar owned by the contract (F2-7); F2-5, F2-6, F2-8, F2-9, F2-10, F2-11, F2-12,
  F2-13, F2-14, F2-15, F2-16, F2-18, F2-19, F2-20, F2-23–F2-28.
- **R12. The shell maps errors exhaustively and has one handler helper.** 128-bit keys from one
  generator (G1); exhaustive client-error mapping, no shell pre-validation copies (G2); limiter returns
  the real retry delay (G3); one read/write helper and one JSON parser (G4, G5); shared telemetry
  primitives and metric names (G6); G8, G10–G18, G20, G21; shared `ui.js` and `crypto.js` (G13).
- **R13. Tests check behaviour once.** Per-slice lists in the inventory. Live-pinned names are kept and
  made real, or retired through the sanctioned successor sections; duplicates and cannot-fail tests are
  removed; skip paths become failures (H3); shared fixtures behind a dev-only `test-support` feature
  (H5, H9, H10); gates run the workspace once (H1, H2, H16–H19).

- **R14. A platform can feed what it can ask for.** Evidence submission becomes an ordinary consumer
  command (same skeleton as R10: authenticated workload, `Idempotency-Key`, typed problems, business
  history) over the evidence ledger made scalable by R4, published in `api/production-consumer-v1`
  with schemas and fixtures, and exposed by the Rust client and the Elixir SDK. The operator CLI
  submits through the same service command instead of its own path.

- **R15. Small signals become a live, explainable standing.** One derivation path:
  authenticated tenant view (R4) → eligible affirmative member-to-member assessments as observations →
  `to_mechanism_manifest` with control from the governor-authenticated continuity roster → engine
  executor (R2) under the governed release → cached `StandingResult` → `contextual_orientation` in the
  passport projection and a standing explanation read. Anchor policy and standing parameter set are
  governor-signed catalog artifacts beside the existing reliability and room-moderation ones.
  Published in the public contract; Rust client and Elixir SDK expose it. A scaling example measures
  it and the capacity is stated in the docs.

## Deliberately retained (pass 2)

- Frozen experiment evidence: the oracle's own artifact model, own `Rational`, pinned digests.
- A23 (redundant digested manifest fields) — would change mechanism digests for no behaviour.
- B3, B5, B18 — snapshot freshness/declaration-size semantics are product contract questions.
- E15 — signing the hex of the whole snapshot; superseded by R8's component digests where it matters.
- E17, E18, C16, D9, D28, A24 — behaviour/product choices or unmeasured; recorded for the owner.
- A5 — admission has no production consumer; with R2 the engine pipeline uses it offline. Sealed
  roster/policy configuration stays.
- Pass 1's retained list still stands unless named above.

## Waves

Rules for every wave: one writer per crate; parallel only on disjoint dependency cones; no commits;
each wave ends with the owning crates' `cargo test`, `clippy -D warnings`, `fmt --check`; high-risk
slices get an independent review before the next wave builds on them; the full workspace gate runs
before the pass closes.

| Wave | Scope | Status |
| --- | --- | --- |
| 1A-i | `ratahq-canonical` (R1) + engine/cli clean-up (R2) | done `5fb841b` |
| 1B | shell, consumer-client, contract additions, browser JS (R12) | done `5fb841b` |
| 1A-ii | trust math: certified quantile, chain, signals, graph, opinions, explanations, CLI | done `5fb841b`, `2756523`, `bb8c5f3` (independent math review: three attack bounds corrected) |
| 2A | identity + tenancy (R6, R7) | done `7c87ba7`, `eb3b565` (independent review: legacy-state backfill added) |
| 2B | store + PostgreSQL internals and conformance (R9 non-surface part) | done `f0a5b88` |
| 5 | platform evidence intake (R14) | done `46d3333`, clients `6cdbe8a`; security-review fixes `876ac2b` |
| 6 | live trust opinions (R15) with end-to-end proof | done `6ba8f3c`; review fixes `6741f80`; zero configuration `35d83dc`, `372e3d7` |
| 6f | member enrolment by the platform (design `2026-11-10-platform-trust-api.md` section 5a) | not built: design only, in `2026-11-10-continuation-plan.md` step A |
| 6g | the person's claim by independent sign-in, account connection (section 5b) | not designed in detail; continuation plan step E |
| 7 | **scale** (R8, design `2026-11-10-authority-rows-design.md`): phase 0 `c9c5711`, phase 1 `deff440`, 2a `a6a15d6`, 2b `68ce622`, 2c `ed40501`, 3 integrity + in-process shadow `2957b28` done (independent code review: no blocker or major; six minor items go into phase 4); 4 dual write paused on branch `r8-4` (one commit `dc136fd` plus uncommitted work in `.claude/worktrees/r8-4`), resumes after 6f; 5 flip, 6 deletion, 7 capacity measurement pending | in progress |
| 3 | hardening: evidence ledger incremental authenticated view, paged store reads (R4, R5) | pending |
| 4 | derivations and reliability arithmetic on the engine's certified quantile (R3) | pending |
| 8 | service command skeleton (R10) + API (R11) | pending |
| 9 | integration tests, gates, comments sweep, docs, knowledge cards (R13) | pending |
| 10 | full gate, independent review, re-survey until nothing worth fixing, push | pending |

Order changed on the owner's instruction: foundation first (5, 6 and their end-to-end proof), then
hardening (3, 4, 7, 8, 9).

## Evidence log

(appended as waves land: commands, exits, counts)

- Wave 1, commit `5fb841b`: `cargo test` ratahq-canonical 6, ratahq-engine 135, ratahq-cli 6+26,
  ratahq-contract 15, ratahq-telemetry 6, ratahq-consumer-client 50+11, ratahq-shell 112+105; oracle
  suite 182 passed; `cargo check --workspace --all-targets` exit 0; `cargo fmt --all -- --check` exit 0;
  `python3 scripts/development/check-edge-route-contract.py` → `DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK`.
  Measured (release): chain on 200,000 members / 2,000,000 edges / 8 seed groups / depth 4 in 174–452 ms,
  359 MB peak. Quantile 4–120 ms for ordinary shapes at 64 bisection steps; lopsided edge shapes
  (quantile within ~1e-3 of 0 or 1) are slow (0.58 s for Beta(1,50)) — hardening item.
- Lead math revision after the owner's "do not downplay the math": trust math v2
  (`2026-11-10-trust-math-v2.md`) replaces the standing-mass design for production: the chain decides
  whose testimony counts (referral, earned from first-hand evidence and proven judgement); the last
  step aggregates favourable and unfavourable evidence into a Beta posterior with a certified lower
  bound. Owner answers: both personal and community views; unfavourable evidence counts at the last
  step. The older executor plan (ExecutionArtifact producer) is dropped as surplus.
- Foundation proven end to end (`6ba8f3c`): `process_proves_live_trust_opinions_match_an_independent_engine_run`
  against the spawned binary and real PostgreSQL; `process-journey.sh` →
  `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK` (five tests); `scripts/verify.sh` → `VERIFY_OK`.
- Independent reviews so far: identity wave (changes requested → fixed `eb3b565`); trust math (no wrong
  numbers; three attack bounds broken → corrected `bb8c5f3`); evidence intake (changes requested →
  fix wave 5c); authority-rows cryptography (construction sound against the paper; seven must-fix
  items adopted in the design, `d7d6d68`).
- `ratahq-state` measured (release, 1,000,000 entries): clone 10–14 ns versus 77 ms for a deep copy;
  clone + change one key + diff 3.0 µs.
- **Full gate and push (2026-11-10).** On `a6a15d6`: `bash scripts/production-consumer/workspace-gate.sh`
  → `PRODUCTION_CONSUMER_WORKSPACE_OK`, 56 targets, 1,850 passed, 0 failed, 0 ignored (baseline on
  `c70cb53`: 49 targets, 1,533 passed); `bash scripts/verify.sh` → `VERIFY_OK`; requirement-test-map
  check → `VERIFICATION_LAYERED_OK` (212 live names exist, 89 retired absent); phase 4/5 and journey
  pinned names all present. Pushed `c70cb53..a6a15d6` to `origin/main` (22 commits). The remote
  Verification workflow did not start: a run for `c70cb53` had been queued for 16 hours before the
  push, so the evidence for this push is the local gate run.
- Commits after the earlier log entries: `876ac2b` (security-review fixes for the evidence routes,
  owned view state, bucket-end evaluation), `68ce622` (tenancy on copy-on-write collections),
  `a6a15d6` (identity on copy-on-write collections; 1,000,000 persons = 4,016,388 rows, 3.6 GB,
  change capture 6–13 µs and clone 0.08 µs independent of population).
- **Second full gate and push (2026-11-10).** On `ed40501` (plus a docs-only commit):
  `workspace-gate.sh` → `PRODUCTION_CONSUMER_WORKSPACE_OK`, 56 targets, 1,922 passed, 0 failed, 0
  ignored; `VERIFICATION_LAYERED_OK`; `IDENTITY_LIFECYCLE_OK`. Pushed to `origin/main`. Contents since
  the first push: `6741f80` (governed verification and the other trust-route review fixes), `e2db5cc`
  (knowledge cards, decision record, architecture), `35d83dc` (zero configuration: built-in
  parameters `ratahq-trust-defaults/1`, platform handle as default anchor and verifier, second
  end-to-end proof), `ed40501` (R8 phase 2c: client authority and owner grants on copy-on-write
  collections; per-client token bounds; sealed client-authority version 13).
- Open, recorded for the owner: EVIDENCE-UNBOUNDED-LIST is still open while the evidence routes are
  live (decision record `docs/records/2026-11-10-evidence-intake-and-live-trust.md`); three gate
  scripts still require the string `propagation-not-authorized` in operations documents that are now
  false (`check-contract.sh:10`, `check-readiness.sh:29`, `audit-contract.sh:43,65,218`) — wave 9;
  the remote Verification workflow has not started since before the first push.
- **After the second push (2026-11-10).** `372e3d7` (wave 6e: per-tenant evidence custody derived
  from `evidence_master`; a member without a roster entry is `provisional`; journey gate six tests,
  `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK`), `99710b0` (AGENTS.md, derivation smoke), `2957b28` (R8
  phase 3: integrity module and in-process row shadow; service 448 lib + 134 integration, API 146
  lib + 90 others on the merged tree). Independent review of the integrity code at `2957b28`: all
  five pinned vectors and the RFC 4231 values recomputed from the specification and equal; no
  blocker or major finding; six minor items (F7 vector and label lists, F2 base-presence cross-check,
  shadow failures must not refuse start while it is not the authority, `verify_load` must consume
  owned pages, a guard against durable rows under the process-local key, eight load checks without
  a test of their own) are part of the phase 4 brief.
- **Members (found 2026-11-10).** A member could be created only by the operator's offline tool;
  `create_or_bind_from_login` had no production caller. Owner decision A recorded above; wave 6f
  builds `POST /api/v1/memberships`, `GET /api/v1/memberships/{handle}`, claim by sign-in and
  first-login creation. Account connection across platforms is step 2.
- **Third full gate and push; session 1 closed (2026-11-10).** On `a73d349`: `workspace-gate.sh` →
  `PRODUCTION_CONSUMER_WORKSPACE_OK`, 56 targets, 1,958 passed, 0 failed, 0 ignored. Pushed. Wave 6f
  produced no code (design only); R8 phase 4 is saved untested on local branch `r8-4`
  (`dc136fd`, `1e819dd`). The remaining work, in order, is in `2026-11-10-continuation-plan.md`.

- **Step A review decisions (2026-11-11, integration still pending).** Historical application
  declarations must survive unlink, merge and split without mapping an account to an unrelated
  person; the operator is not an exception. Cross-application source refusals use the same detail
  for absent, unconsented and application-declared members. New idempotency keys for an existing
  account retain durable receipts: otherwise a retry after departure could create a new person
  instead of replaying `created: false`. `membership-enrolled` records the completed command;
  history state distinguishes `created-unclaimed` and `existing-unclaimed`, while the membership
  response remains `unclaimed`. Exact replay emits no new event. Tests exercise replay after
  restart and departure, source refusal before and after platform-provider invitation redemption,
  an admitted operator-source control, and equal absent-source refusal text. This entry records
  design and focused evidence only; it is not the step A merge or full-gate admission.

- **Step A independent reviews (2026-11-11, integration branch).** Identity `659c154` has no
  blocker or major after advisor reproductions drove fixes for unlink, merge, split and later
  rejoin provenance. Worker reported 190 tests, clippy, fmt and trail green; advisor independently
  ran 24 enrolment/merge tests, all passed. Service/API `07620ce` has no blocker or major after
  independent worker review. Accepted limits: unresolved identity attribution fails closed;
  declared account keys cannot automatically enrol a new person after departure; one combined
  HTTP saturation test is absent, with separate typed-response and rollback/no-poison tests.
  The real-binary/PostgreSQL zero-configuration proof passed through route enrolment with
  `PRODUCTION_CONSUMER_NAMED_TEST_OK: process_proves_zero_configuration_trust_from_platform_and_member_signals`
  and `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK`. Full merged-tree admission remains pending.

- **Step A composed checks (2026-11-11).** Client `2a7e2e5` received independent worker review
  with no blocker or major. Stored-state repair `3460418` received advisor and independent
  review with no blocker or major: oversized stored bytes and decoded components retain
  `PersistenceFailed`; write admission retains retryable `registration-capacity-exhausted`.
  The original oversized-input assertion is restored. On the combined integration tree,
  all four scoped gates (contract, public-contract, surface, contract-audit) passed, as did
  the development edge contract and Markdown link checks. Identity lifecycle returned
  `IDENTITY_LIFECYCLE_OK`; shell tests passed. The full workspace/PostgreSQL gate is pending;
  this entry does not claim main admission.

- **Step A composed admission (2026-11-11).** On `11633cc`, the full workspace gate
  returned `PRODUCTION_CONSUMER_WORKSPACE_OK`: 56 targets, 1,979 passed, zero failed,
  zero ignored, followed by successful workspace clippy. The six named real-binary
  PostgreSQL journey tests returned `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK` on the
  composed tree before the shell-only exhaustive error mapping fix in `11633cc`;
  the full gate includes that fix. The scoped contract gates and identity lifecycle
  evidence above remain applicable. The independent contract/client review of
  `1915f98..11633cc` found no blocker or major issue. Step A is ready for main merge;
  the remaining continuation steps B–G are not admitted by this result.

- **R8 phase 5 admission (2026-11-11).** Candidate `265228f` passed independent
  startup, readback, and test reviews without blocker or major findings, then
  all six gates: verify, workspace, PostgreSQL, process journey, identity
  lifecycle, and layered verification. Merge `a7a84c1` has the same tree and
  passed the merged-main workspace gate. Authority rows and the signed
  format-11 head now provide durable authority; startup refuses old/headless
  state and requires the integrity secret. Token readback is confirmed before
  publication. Exact commits, log hashes, review limits, and the sandbox-only
  interrupted attempt are in
  [the phase 5 gate record](../records/2026-11-11-authority-row-cutover-gates.md).
  Phase 6 deletion and phase 7 measurement remain pending.
