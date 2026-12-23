# Continuation plan — untangling pass 2, trust ledger foundation

Written 2026-11-10 at the close of the first session. A new session starts here. Read this file
first, then only the documents it names for the step you take.

| Document | What it holds |
| --- | --- |
| `2026-11-10-codebase-untangling-pass-2.md` | Decision log: owner decisions (exact words), lead decisions, redesign R1–R15, wave table, evidence log |
| `2026-11-10-untangling-pass-2-inventory.md` | The ~250 problems by slice (A–H), with the pin map (slice H, P1–P10) |
| `2026-11-10-trust-math-v2.md` | The trust calculation (specification, attack bounds, known limits) |
| `2026-11-10-platform-trust-api.md` | Evidence routes, zero configuration, trust opinions, members (5a), claim direction (5b) |
| `2026-11-10-authority-rows-design.md` | Scale: authority state as rows (R8), phases 0–7, section 12 = cryptographic review amendments |

## 1. State at the close

- `main` holds everything that is finished. The last full gate and the push are recorded in section
  7 of this file.
- **Proven end to end** (real binary, real PostgreSQL, `bash scripts/production-consumer/process-journey.sh`,
  six named tests): a platform joins, signals arrive on `/api/v1/evidence/*`, trust opinions come
  back live from `/api/v1/passport/trust-opinion`, with no trust configuration, no roster and no
  per-tenant secret. Each number equals a hand-built engine run.
- **Not true yet, do not claim it:**
  - A platform cannot add its own members. Only the operator's offline tool creates a member. The
    end-to-end tests use that tool. (Step A.)
  - The population is still bounded by the sealed composite (a few thousand people). The row
    protection runs only as an in-memory shadow. (Steps B–D.)
  - A person cannot claim an account or connect accounts across platforms in a way a platform
    cannot fake. (Step E.)
  - `EVIDENCE-UNBOUNDED-LIST` is open while the evidence routes are live. (Step F.)

### Unfinished work that is saved

| Branch | Worktree | Holds | State |
| --- | --- | --- | --- |
| `r8-4` (local only, base `2957b28`) | `.claude/worktrees/r8-4` | R8 phase 4. `dc136fd`: exact per-verifier token deletes in the store contract (finished by its worker, conformance updated, **not gated by the lead**). `1e819dd`: `wip(r8-4)` dual write, start-up cross-check, bootstrap, part of review items R1–R6 — **compiles according to the worker, no test was ever run** | paused; continue in step B |

Wave 6f (members) produced **no code**: its worker only read and designed. Its design is in step A.

Three older unmerged branches are not part of this work and were left alone:
`experiment/control-evidence-and-first-party-roster`, `mix32-before-snapshot`,
`tenancy-and-owning-service`.

## 2. Order of the remaining work

Do the steps in this order. Each step ends with its "done when" commands green, a merge into
`main`, the worktree and branch removed, and a line in the evidence log of the decision log.

### Step A — a platform adds its own members (wave 6f)

Owner decision A (decision log, "Members"): a platform may add a user and send signals about that
user before the person signs in. Design: `2026-11-10-platform-trust-api.md` section 5a. Do this
before step B: it is smaller, and `r8-4` then merges on top of it.

Build (choices already made by reading the code; confirm each while building):

1. **Identity** (`engine/ratahq-identity`):
   - `ProofClass::ApplicationDeclaration` (token `application-declaration`): "declared by the
     application", never a verified class.
   - A sealed `EnrolmentCapability` (tenant, application, actor, origin operator | workload) minted
     only at the bootstrap boundary (`capability.rs`), and one command
     `IdentityRegister::enrol_application_account(&EnrolmentCapability, account_user, subject, participation_epoch)`
     that runs exactly the steps operator provisioning runs today, in the same order with the same
     reason strings (`run_create_or_bind` with `CeremonyBranch::CreateProvisionalPerson`,
     `activate_participation_epoch`, `canonicalize_person`, `transition_membership` Activate). The
     application comes from the capability, never from the request. It refuses another tenant or
     application, a subject that already has a person, a reserved key. Run it as
     `self.preflighted(|r| r.transact(|w| …))` like `register_merge.rs`.
   - Reads: `account_membership(application, account_user)` (the non-terminal membership holding
     that account key) and `membership_claim(&MembershipId)`.
2. **Service** (`engine/ratahq-service`): the create branch of `provision_identity_membership`
   (`service.rs`) moves onto the shared identity command (operator state and journal must stay
   byte-identical). New `consumer/memberships.rs` with `enrol_member` on the pattern of
   `consumer/subject_invitations.rs` (authenticate, validate, fingerprint, stage, commit, business
   history; `Idempotency-Key`; exact replay returns the receipt). Subject id from the service's
   CSPRNG as `enr-<32 lowercase hex>`; the workload origin refuses any other grammar. The account key
   is `ApplicationAccountRef(application, "local", account_ref, "v1")`, the key space the operator
   tool uses. Enrolment is idempotent on the account: an existing non-terminal membership answers
   `created: false` whatever the idempotency key.
3. **Unclaimed** (derived, never stored twice). An enrolled member is admitted inside its own
   application exactly like an operator member (`admit_membership_subject` needs an Active
   membership, a Canonical person and an Active epoch — so enrolment canonicalises, as the operator
   tool does).
   - **Rule (owner, 2026-11-10): a sign-in through the platform's own login provider never makes a
     member `claimed` and never opens cross-platform use.** That includes the existing invitation
     path: a platform can issue an invitation for its own member and redeem it through its own
     provider (`issue_workload_invitation`, `redeem_invitation`). Such a binding stays useful inside
     that platform (the person's session there) and proves nothing outside it.
   - In step A **no path produces `claimed`**. The `state` field of the two routes answers
     `unclaimed` for every enrolled member, whatever login bindings it holds; `claimed` is reserved
     for the ceremony of step E. Do not derive `claimed` from `ProviderAssertion` or
     `InvitationRedemption` bindings (the first draft did; it is wrong).
   - In the source loop of `prepare_passport_read` (`consumer/projection.rs`) refuse, with the
     existing `owner-presentation-refused`, every cross-application source whose membership holds a
     historical `ApplicationDeclaration` provenance — whether or not an application-route login
     is also bound. Unlinking, merging or splitting must not erase that provenance or associate
     the account with another person's unrelated membership.
     Test it both ways: enrolled only, and enrolled + invitation redeemed through the platform's
     provider; both must be refused.
   - Do **not** refuse operator-provisioned members without a login: existing tests select them as
     sources, and the operator is their authority. Step E decides their future.
4. **Routes** (`engine/ratahq-api/src/consumer.rs`): `POST /api/v1/memberships` →
   `{ "result": { "membership_handle", "state", "created" } }`; `GET /api/v1/memberships/{handle}` →
   state and lifecycle, own application only, unknown and foreign answer alike
   (`membership-not-admitted`); scope `SUBMISSION_SCOPE`; a platform handle is refused. Capacity
   refusal must be a typed retry-later problem, not a 500: `snapshot_capacity::refused` returns
   `ServiceError::PersistenceFailed` today — check `problem-types.json` for an existing capacity
   code and check whether that error poisons the wrapper.
5. **Contract, clients, edge**: OpenAPI, schemas, fixtures, README and getting-started ("add your
   users" is the first step after onboarding; say what unclaimed means; do not describe a claim),
   `SHA256SUMS`; Rust client + CLI; Elixir SDK; `deploy/development/Caddyfile`;
   `scripts/development/check-edge-route-contract.py`. Template: commits `35d83dc` and `f096ba3`.
6. **Proof**: `process_proves_zero_configuration_trust_from_platform_and_member_signals` creates its
   members through `POST /api/v1/memberships`, not the operator tool.

Confirmed while implementing: `BusinessEventKind` is defined in `ratahq-contract/src/history.rs`
and re-exported by `ratahq-store`; enrolment uses `membership-enrolled`.

Traps found while reading:
- A workload with the submission scope can already issue invitations for its own memberships
  (`issue_workload_invitation`) and redeem them through its own login provider. So "holds a
  verified-login binding" does **not** prove the person (see the rule in item 3).
- `complete_subject_login` (`persistence/subject.rs`) changes no identity state; a provider subject
  is stored only as a digest, so it cannot be compared with an `account_ref`.
- Two capacity checks exist (before staging and in the staged candidate).

Done when: every command of section 4 "per crate" for identity, contract, service, API, client,
shell; `bash scripts/readiness/identity_lifecycle.sh` → `IDENTITY_LIFECYCLE_OK`;
`cd sdk/elixir && mix test && mix format --check-formatted`;
`bash scripts/production-consumer/run-scoped-gates.sh contract public-contract surface contract-audit`;
`python3 scripts/development/check-edge-route-contract.py`;
`bash scripts/production-consumer/process-journey.sh` → six `PRODUCTION_CONSUMER_NAMED_TEST_OK`.
Risk: high (identity, authority). Independent review before merge.

### Step B — R8 phase 4: dual write (finish branch `r8-4`)

Goal: every service commit writes, in one store transaction, the legacy composite (still the
authority) **and** the entity rows, token rows and the signed row head. Every start loads the rows,
verifies them and requires them to equal the composite-restored state; any difference refuses the
start. Design: authority-rows sections 2–7 and 12.

Start: `git worktree add .claude/worktrees/r8-4 r8-4` if the worktree is gone; merge `main` into
`r8-4` (conflicts expected in `service.rs`, `persistence.rs`, API test doubles after step A); then
**run the tests first** — `1e819dd` was never tested:
`cd engine && CARGO_INCREMENTAL=0 cargo test -p ratahq-store -p ratahq-service --all-features`.

Choices already in the branch (worker's notes; verify them in the code):
- The signed row head lives in a reserved entity row, collection `authority/head`, key `-`, outside
  `n` and `D`, MACed under K_row, value = head bytes, `written_revision` = head revision; Insert
  first, Replace after. No migration. `AuthorityCommit.head` carries the legacy composite during
  this phase. Phase 5 then moves the head into `snapshot_bytes` and deletes the reserved row.
- Dual-write commits go through `commit_authority`.
- Token rows follow memory exactly: explicit per-verifier deletes (`token_deletes`), the purge by
  expiry is gone (`dc136fd`).
- Bootstrap (composite present, rows absent): ordinary commits that advance the revision, the
  composite resealed on each page, the head row only in the last page; rows without a head →
  bootstrap again; the start then cross-checks.
- `ServiceError::AuthorityRowsRefused { check, detail }` names the failed check.

Still to do or to verify (the worker's own list had every step unticked):
1. Store: conformance and PostgreSQL adapter for token deletes — committed in `dc136fd`; run
   `bash scripts/production-consumer/postgres-gate.sh`.
2. The `authority_integrity` secret is **required** when durable rows exist: rows present + secret
   absent → refuse the start; no rows + no secret → shadow only, no rows written.
3. Start-up cross-check: components, integrity state, witness index, token set and head scalars
   equal; refusal with the named check; the shadow continues from the verified load.
4. Ambiguous commit, exact replay (writes no rows), cancellation: the hand-written fault stores in
   `engine/ratahq-service/tests/` (`consumer_restart_replay.rs`, `genesis_bootstrap.rs`,
   `common/registry_persistence_fixture.rs`) must delegate the authority methods to their inner
   store, or dual write is not exercised.
5. Tests of the brief: load-back from the **store** after every commit (same sampling as the
   phase-3 oracle), tamper cases between runs, bootstrap and crash between bootstrap commits, a
   `postgres_semantics` test for atomicity under a concurrent writer.
6. The six items of the independent code review of phase 3 (`2957b28`; no blocker, no major):
   - **R1** F7 gaps: RFC 5869 A.2 vector in `custody.rs`; the five `*_KEY_INFO` labels and the
     wave-6e labels (`ratahq:evidence-custody-hkdf-salt:v1`, `…attestation-secret:v1`,
     `…continuity-governor-seed:v1`) and the subject-session / csrf / binding-ref labels in the
     workspace-wide distinctness test.
   - **R2** F2 exactness: carry "the base held this key" from change capture and refuse before
     staging when base presence and witness presence disagree (both directions, both tested). The
     branch does this only for client authority, owner grants and deletes; identity and tenancy
     remain.
   - **R3** While the shadow is not the authority (secret absent, no durable rows), a shadow failure
     must not refuse the start or a command: log once, disable the shadow. Fatal under the test
     oracle and when rows are durable. The worker found that the registry restore already enforces
     "singleton owner ⇒ `ever_owned`" (`registry.rs` near line 1475).
   - **R4** `verify_load` must consume owned rows page by page so the stop at `n + 1` happens while
     reading; test with a source that panics when asked for more.
   - **R5** Production code must make it impossible to write durable rows MACed under the
     process-local key (checked or type-level), with a test.
   - **R6** A negative test for each load check that has none (`RowsOutOfOrder`,
     `TokensOutOfOrder`, `UnsupportedSchemaVersion`, `UnknownCollection`, `WitnessCollision`,
     `RowShapeInvalid`, `TokenShapeInvalid`, duplicated token); pin the head **signature** message
     with an externally computed vector; count the oracle's "rows refuse and legacy restore
     refuses" escape and assert zero except in
     `the_shared_registration_tail_refuses_adjudication_authority_when_reached_directly` and
     `no_client_may_take_a_key_an_adjudicator_currently_holds`; a test for the strided (> 512 rows)
     oracle branch; redacting `Debug` for `WitnessUpdates` and `AuthorityChanges`.

Do not flip, do not delete: reads, restore authority, the composite format, budgets and ceilings
stay. No route changes behaviour.

Done when: section 4 "per crate" for store, store-postgres, service, API;
`python3 scripts/generate_postgres_capabilities.py --check`;
`bash scripts/production-consumer/postgres-gate.sh` → `PRODUCTION_CONSUMER_POSTGRES_OK`;
`bash scripts/production-consumer/process-journey.sh`; the full gate. Risk: high (custody,
irreversible data). Independent review of phases 3–4 together before merge.

### Step C — R8 phase 5 (flip) and phase 6 (deletion)

- Phase 5: the rows are the authority; the signed head moves into `snapshot_bytes`; the composite
  is no longer written or restored. Refuse the start when operation receipts or business history
  exceed the head revision (F4, not done). Rewrite the bodies of pinned tests that assert composite
  behaviour; keep the names (pin map).
- Phase 6: delete the legacy composite, its budgets and ceilings, the refusing trait defaults, every
  guard marked `// R8 phase 6 removes this guard`, the global journal (inventory D3) and D12–D14;
  put the per-client bounds of `engine/ratahq-api/src/bootstrap.rs` (set to 128 as a stop-gap) back
  to the defaults; update scripts and `docs/architecture.md`.
- Independent review of phase 5 before merge. Clean cut is authorised: no migration of old sealed
  state is owed; a development host starts fresh.

### Step D — R8 phase 7: measure

On a quiet machine: commands at 1,000,000 persons (the earlier timings were noisy), start-up load
time and memory, row counts. Write the measured limits into `docs/architecture.md` and the contract
README. State no capacity number that was not measured.

### Step E — the person's claim and account connection (wave 6g)

Owner direction: the person signs in to RataHQ through an independent provider (Google and
similar); a claim needs the platform's link **and** the person's sign-in. Start from
`2026-11-10-platform-trust-api.md` section 5b: it lists the facts of the code and the open design
questions. Order: write the design → independent review of the design → build → independent review
of the code. Facts that shape it: provider routes are per application; `redeem_invitation` is the
nearest ceremony but attaches a login to the membership's own person; moving an enrolled membership
to an existing person is a re-parenting that only the adjudicator merge (dual control,
`register_merge.rs`) does today, so a person-consented variant scoped to one enrolled, unclaimed
membership is needed; a membership handle does not change when its person changes.

Step E must also close the old paths, not only add the new one:
- `claimed` means exactly: the membership holds a live binding made by the RataHQ-level provider
  through the two-sided ceremony. Nothing else produces it.
- Every cross-platform use (a membership as a cross-application source, account connection, grants
  that let one platform read about another) requires `claimed`. A binding from an application's own
  route — direct login, link, or invitation redemption — never satisfies it.
- Decide what happens to operator-provisioned members as cross-application sources (today allowed
  without any person proof): either they also need the claim, or the exception is stated in the
  contract as "operator-declared, single tenant". Clean cut is authorised.
- Tests that must exist: an invitation redeemed through the platform's provider does not open
  cross-platform use; a forged platform login cannot complete the ceremony; the platform alone and
  the person alone each fail.

The owner must do one thing for a real deployment: register RataHQ as an OAuth client at each
provider (client id and secret). Tests use `engine/ratahq-test-idp`.

**Owner decisions, 2026-12-23** (decided, not built): passkeys from the start, one page for all
linked accounts, no product veto once the person agrees to share, an independent reviewer for
disputes, and erasure on leaving. See
[person control decisions](../../knowledge/passport/person-control-decisions-2026-12-23.md).

### Step F — hardening wave 3: the evidence store

Evidence ledger as an incremental authenticated tenant view, paged store reads, per-scope cache key
(redesign R4, R5). Closes `EVIDENCE-UNBOUNDED-LIST`. Until then every tenant write invalidates the
trust cache and a cold open reads the whole tenant.

### Step G — the remaining untangling waves

- **Wave 4**: the reliability derivation uses `ratahq_engine::beta::beta_quantile_bounds`
  (inventory B4) and the other R3 items.
- **Wave 8**: service command skeleton (R10), API handler clean-up (R11).
- **Wave 9**: integration-test clean-up per inventory slice H (duplicates, skip paths, shared
  fixtures); gate scripts (run the workspace once; `check-contract.sh:10`, `check-readiness.sh:29`,
  `audit-contract.sh:43,65,218` still require the string `propagation-not-authorized` in
  `operations/` documents that are now false — fix the documents and the checks together, and
  re-dispose the readiness checklist row); the comments sweep (owner chose: remove comments that
  only restate the code); remaining documents (the custody bundle documents do not mention
  `authority_integrity` or `evidence_master`: `deploy/development/README.md`,
  `operations/production-consumer-v1.md`; stale comment `staging_oracle_tests.rs:10`; docstring of
  `scripts/security/check_release_features.py`).
- **Wave 10**: full gate; independent review; re-survey with subagents for hidden links, needless
  links, surplus and special cases until nothing worth fixing is left; push; final report.

### Smaller follow-ups (any time after step A)

- [x] Trust-opinion functions in the Rust client and the Elixir SDK (step A:
  `get_trust_opinion` in both clients; no idempotency header on this read).
- A platform-facing settings route for the optional release (no operator in the path).
- The explanation should label the platform's own handle.
- Tuning of `ratahq-trust-defaults/1`; hearsay and endorsement on the wire; cross-platform evidence
  (needs step E and a new look at the roster-disclosure decision M1).
- Literature review of Sybil defences (owner: "we could always do online research later").

## 3. Decisions that stand (do not reopen without the owner)

- 2026-12-23: the five [person control decisions](../../knowledge/passport/person-control-decisions-2026-12-23.md).
- Clean cut is authorised everywhere; no customer exists. Commit and push are authorised; push when
  the full gate is green. Deploys and destructive host actions still need the owner's word.
- The calculation is live, not offline. Trust math v2 is the specification; older knowledge cards
  that disagree carry supersession notes.
- Zero configuration: the counting rules are RataHQ's (`ratahq-trust-defaults/1`); a platform only
  feeds data. A governor-signed release is an optional override.
- No population limit by design (R8). Foundation first, hardening after it is proven.
- One human is one RataHQ person; accounts are connected only when the person wants it; a platform
  may add users before they sign in (decision A); a claim is never proven by the platform alone:
  a sign-in through the platform's own provider (including the invitation path) never makes a
  member `claimed` and never opens cross-platform use.
- Accepted and documented: answers reveal a tenant's own roster partition (M1), single-tenant scope.

## 4. How to work (method that held up in session 1)

- **Roles.** The lead orchestrates and merges. `opus-worker` implements one slice; `opus-review`
  reviews high-risk work from the specification and the commit, never from the lead's summary.
- **Isolation.** One worktree per slice: `git worktree add .claude/worktrees/<name> -b <branch> HEAD`;
  the worker commits on its branch; the lead merges with `git merge --no-ff`, runs the tests on the
  merged tree, then `git worktree remove` and `git branch -d`. Do **not** use the Agent tool's
  `isolation: "worktree"`: it created worktrees at a stale commit. One writer per crate at a time.
- **Local Cargo and disk (owner correction, 2026-11-11).** Use
  [huacnlee/cargo](https://huacnlee.github.io/cargo/), already installed at
  `~/.cargo/bin/cargo`, for local builds. Its directory must precede Homebrew's rustup
  proxy on `PATH`; verify the fork marker in `cargo --version` before building.
  Agent shells may retain their startup `PATH`, so select it explicitly there. Remove
  `CARGO_TARGET_DIR` overrides and let the fork share and collect artifacts; do not
  `cargo clean` between worktrees. Keep `CARGO_INCREMENTAL=0` for this pass and disable
  fork auto-update during recorded gates (`CARGO_FORK_AUTO_UPDATE=0`). Check
  `df -h /System/Volumes/Data | tail -1` before a long build and stop under 14 GB.
  If space is short, remove only this pass's inactive legacy build artifacts, after
  confirming no build uses them. No capacity number is inferred from the tool's own benchmarks.
- **Rules for every worker brief:** edit only the owned paths; no new external dependency; the
  workspace forbids `unsafe` and denies `unwrap`/`expect` outside tests; preserve wire formats,
  problem codes and sealed bytes unless the brief orders the change, and list every behaviour change;
  never weaken or delete a test to get green; a pinned test name must keep existing (make a weak
  body real; report a pin that cannot survive, never edit the pin); `ratahq-identity/src` keeps
  ≥ 40 `#[test]`; a new check gets a test that fails without it; do not touch `audit/`, `gates/`,
  `readiness-evidence/`, `docs/records/`, shipped migrations; report real commands and exit codes.
- **Per crate, after a change** (from `engine/`):
  `cargo test -p <crate> --all-features`;
  `cargo clippy -p <crate> --all-targets --all-features -- -D warnings`;
  `cargo fmt -p <crate> -- --check`; `cargo check --workspace --all-targets`.
- **Gates.**
  - Full: `bash scripts/production-consumer/workspace-gate.sh` → `PRODUCTION_CONSUMER_WORKSPACE_OK`
    (Docker PostgreSQL, about 30 minutes, refuses ignored tests).
  - Journey: `bash scripts/production-consumer/process-journey.sh` →
    `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK`.
  - PostgreSQL: `bash scripts/production-consumer/postgres-gate.sh` → `PRODUCTION_CONSUMER_POSTGRES_OK`.
  - Others: `bash scripts/verify.sh` → `VERIFY_OK`; `bash scripts/readiness/identity_lifecycle.sh`;
    `bash scripts/readiness/verification_layered.sh` (212 live test names must exist, 89 retired
    must be absent); `bash scripts/test_production_docs.sh`; `python3 scripts/check_markdown_links.py`.
- **Shell statics** are `include_str!`: a shell edit needs `cargo build -p ratahq-shell` and a
  process restart.

## 5. For the owner

- The remote Verification workflow has not started since before the first push (runs queue on the
  CI host). Nobody touched the host. Every push in this pass rests on the local gate runs recorded
  in the decision log.
- A development host made before 2026-11-10 needs a fresh start (evidence entry format, client
  authority version 13, new custody secrets `evidence_master` and `authority_integrity`).
- `EVIDENCE-UNBOUNDED-LIST` is open while the evidence routes are live (step F).
- One set-up step is yours when step E is built: an OAuth client at Google (and other providers).

## 6. Risks to keep in view

- Until step A lands, `main` has no enrolled members and no `claimed` state, so the fake-claim path
  has nothing to open. It becomes a real hole only if step A ships a `claimed` derived from
  application-route logins: follow the rule in step A item 3.

- Step A makes workload enrolment assert "duplicate review complete" (the operator tool already
  does). Review whether an enrolled person should instead wait in a lighter state.
- The per-client token bound of 128 in `bootstrap.rs` is a stop-gap until phase 6.
- The phase-3 shadow can refuse a command or a start in production although it is not the authority
  (review item R3); it is fixed only on the unmerged branch `r8-4`.

## 7. Last gate and push

- Full gate on `a73d349` (2026-11-10): `bash scripts/production-consumer/workspace-gate.sh` →
  `PRODUCTION_CONSUMER_WORKSPACE_OK`, exit 0, 56 targets, 1,958 passed, 0 failed, 0 ignored.
- The commits after `a73d349` on `main` change only files under `docs/plans/`.
- Pushed to `origin/main` after that gate. `main` equals `origin/main`; the working tree is clean.
- Branch `r8-4` is local only. It was not pushed, because its last commit is untested.
- Journey gate last run on the merged tree of wave 6e (`372e3d7`): six named tests,
  `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK`. The journey script was not run again after the R8
  phase 3 merge; the full gate above ran `tests/production_consumer_process.rs` (7 passed, among
  them the two live-trust proofs).
