# Codebase untangling — 2026-11-10

Status: completed structural refactor; follow-up verification recorded below.
This is a refactor of the working
tree, including the existing recovery work, rather than a change to the public
contract or historical evidence. The user selected structural changes only;
comment pruning and test pruning are excluded.

## Baseline and coverage

The starting tree contains uncommitted recovery changes. A separate copy of all
Git-visible files and their hashes was captured before editing. The review
covers the Rust workspace, Elixir SDK, browser scripts, executable gates,
deployment/CI tooling, and the separate research oracle. The crate graph is
acyclic. Generated local search summaries and append-only historical evidence
are not implementation sources.

Before refactoring:

- The public contract gate passes.
- All 1,053 Rust library tests pass with all features.
- The shell's 215 unit/integration tests and all 51 Elixir tests pass.
- All 72 PostgreSQL adapter semantics tests pass against isolated PostgreSQL 18.6.
- Workspace Clippy passes. The full verification entry point stops at existing
  formatting differences in the recovery work.

The requested huacnlee Cargo fork, release `0.102.0-9` (Cargo `1.101.0`), is
installed and selected explicitly for subsequent checks. Rust remains pinned
at `1.97.1`. Local macOS checks disable profile stripping through environment
variables because the pinned compiler's LLVM can emit a dylib that macOS
rejects; this does not change repository profiles or release settings.

## Decisions and problem inventory

Locations below refer to the starting tree. Each decision records the shared
cause before its manifestations. Completion and verification are recorded
after implementation.

### D1. Give canonical identifier syntax a dependency-free owner

Keep each domain's public newtypes, constructor error types, serialization and
error wording. Share only the byte grammar and its bound in a small stable
crate, below both domain and HTTP-contract crates.

- Hidden link: `ratahq-engine/src/domain.rs`,
  `ratahq-identity/src/domain.rs`, and `ratahq-tenancy/src/domain.rs` each own
  the same canonical identifier predicate and 128-byte limit.
- Hidden link: `ratahq-contract/src/lib.rs:69` repeats that grammar for consumer
  identifiers. A syntax change currently requires coordinated edits without
  a dependency expressing the relationship.
- Retained: identity's and tenancy's identifier newtypes have different public
  error types. Re-exporting one as the other would change constructor and
  deserialization failures, so this refactor does not do so.

### D2. Make identity's existing transaction boundary explicit

Use one private working-copy transaction helper for commands that already
clone, mutate and install the aggregate. Keep command-specific preflight
checks and commands that do not need a working copy unchanged.

- Hidden link: `register.rs`, `register_merge.rs`, `register_recovery.rs`,
  `register_invitations.rs`, and `register_routes.rs` repeat the clone / mutate
  / install convention. Failure atomicity depends on every caller preserving
  the same sequence.
- Surplus: tenancy's `registry_validation.rs:8` returns its application argument
  through `replay_identifier((), application)`; the caller can return it directly.

### D3. Derive roster dispositions without rebuilding an authority object

Share the pure derivation over borrowed operator/entry data. Keep authenticated
installation and active-lifecycle checks at their current boundary.

- Needless link: `ratahq-engine/src/roster.rs:155` constructs and clones an entire
  `FirstPartyControlRoster` only to invoke its derivation from an already
  authenticated snapshot.

### D4. Give service staging one implementation of first-touch backup

Keep the four sealed components and their serialized formats intact. Put the
copy-on-write backup rule behind a private helper and keep staging operations
together, with explicit install/rollback order.

- Hidden link: `ratahq-service/src/service.rs:346` repeats first-touch backup,
  dirty tracking and `Arc::make_mut` for identity, registry, client authority
  and owner grants.
- Hidden link: the rollback, staged-component exchange and installation paths
  at `service.rs:1065` onward manually coordinate those components with pending
  contribution records. Any extraction must preserve the point at which those
  pending records are discarded and the distinction between unchanged and
  replaced components.

### D5. Keep HTTP admission policy with route registration

Give the API one constructor for its shared state defaults, and associate the
read/write capacity class with each registered route rather than a separate
list of POST read paths.

- Hidden link: `ratahq-api/src/consumer.rs:267`, `:297` and `:364` repeat the
  same state initialization for owned, shared and test construction.
- Hidden link: `consumer.rs:1220` separately recognizes history and projection
  POST paths as reads. A new route can otherwise use the wrong capacity pool
  even though its handler is registered correctly.
- Preserve GET/HEAD handling, unknown-route behavior, middleware ordering,
  mutation supervision, permit lifetimes and timeout behavior.

### D6. Reuse existing owners of history syntax and business-event names

Use the contract's raw management-history grammar at the API boundary and one
normalizer for shell/client JSON history filters. Give Rust business-event
variants and wire spellings one shared definition while retaining the store's
public re-export and independent schema conformance checks.

- Hidden link: API management history decodes `ApiQuery` while the shell and
  Rust client separately use `validate_management_history_query`; the direct
  API can bypass parts of the same declared grammar.
- Hidden link: shell `consumer.rs:123` and client `lib.rs:1882` separately
  validate and assemble the same JSON history selection.
- Hidden link: the store's `BusinessEventKind` enum and `as_str` table repeat
  the contract's `BUSINESS_EVENT_KINDS`. New recovery events required edits to
  both in the starting tree.

### D7. Share endpoint construction while keeping authentication separate

Extract private endpoint builders and role-specific implementation modules
behind the existing Rust client types. Use the same HTTP-client construction
policy for workload calls and unauthenticated readiness probes.

- Hidden link: `AssertionBearer` (`lib.rs:698`) and `ConsumerClient`
  (`lib.rs:1173`) duplicate typed-claim, lifecycle, dispute, projection and
  history endpoint construction/validation.
- Needless link: unrelated workload, management, identity and transport changes
  all accumulate in `ratahq-consumer-client/src/lib.rs`. Git history shows the
  identity console and approved-consumer work repeatedly expanding it.
- Hidden link: client `build_http_client` (`lib.rs:944`) and shell
  `app::readiness_client` (`app.rs:338`) independently assemble the same
  no-proxy, no-redirect and private-root policy.
- Preserve single-use assertion exchange, cached-bearer retry behavior, error
  variants, readiness's separate permit and the existing public client API.

### D8. Give shell wire helpers a neutral owner

Move genuinely shared idempotency/response helpers out of the demo workflow.
Share browser cryptographic encoding/random generation where the operation is
identical, retaining page-specific request handling and user flows.

- Needless link: join/consumer/operator helpers depend on `demo` for transport
  operations that are unrelated to the demo workflow.
- Hidden link: join and demo duplicate idempotency validation/generation.
  Their header-echo policies differ and must remain explicit at the caller.
- Special case: `static/consumer.js:388` has a timestamp/counter fallback for
  idempotency keys, while join uses cryptographic random bytes. The shared
  generator must always use a CSPRNG, removing that fallback and its counter.
- Preserve role gates before parsing, the disabled-adjudicator 404 before
  operator authentication, and permit acquisition after local validation.

### D9. Keep CLI command identity and accepted flags together

Use one command definition to resolve command names and flag contracts, with
typed dispatch. Preserve the CLI's help text, errors, exit codes and public
command spellings.

- Hidden link: the consumer CLI repeats command identity independently in
  dispatch and `contract()` (`main.rs:108`, `:336`). A new command can update
  parsing without updating dispatch. A typed command table makes dispatch
  exhaustive. The existing help text remains independent public documentation,
  preserving its exact wording and examples.

### D10. Share executable gate command tracing

Move the identical bounded subprocess runner to `_gate_common.py`, passing
each caller's trace explicitly. Keep per-gate output caching and failure
messages with the gate that owns them.

- Hidden link: phase 4 `run()` (`check_contextual_passport_v2_phase4.py:96`) and
  phase 5 `run()` (`check_contextual_passport_v2_phase5.py:50`) repeat the same
  timeout, environment defaults, output capture and optional trace-file logic.
- Retained: per-gate service-result caches and historical gate entry points
  have independent lifetimes and evidence roles.

### D11. Put store contracts and reference behavior with their domains

Separate contribution, history/service-state and evidence contract sections
and reference implementations behind the existing root exports. Keep one
shared in-memory state, lock and journal. Give scope matching and pure stored
evidence witness checks a shared owner in the store contract.

- Needless link: `ratahq-store/src/lib.rs` combines all four domain traits,
  their records and validators; `memory.rs` combines their implementations.
  Related types, validation and adapter behavior have no navigable domain seam.
- Hidden link: memory `memory.rs:285` and PostgreSQL
  `business_history.rs:98` repeat the same workload/tenant scope matching.
- Hidden link: memory evidence checks (`memory.rs:430`) and PostgreSQL evidence
  decoding (`evidence.rs:60`) repeat digest/tombstone/witness predicates.
  Adapter-specific decoding and error context must remain separate.
- Needless link: the shared retention bound is named only for business history
  but also controls sessions, archives and challenges. Use a neutral name and
  preserve the existing public constant as an alias with the same value.

### D12. Give PostgreSQL record mappings and projection updates one owner

Keep atomic operations as orchestrators and move transaction-bound projection
updates beside their encoding and SQL. Reuse local decoders/binders where list,
detail and write paths consume the same row.

- Hidden link: contribution reads/decoding live in `contribution.rs`, while
  projection encoding/update logic and parity checks live in
  `service_operations.rs:302` onward.
- Hidden link: contribution token mappings are repeated between reads and bulk
  writes; qualified/unqualified row column lists repeat across queries.
- Hidden link: business-history list and detail repeat row decoding at
  `business_history.rs:300` and `:405`.
- Hidden link: registration archive binding repeats in `registration.rs:21`
  and `:198`; status challenge decoding repeats at `:362` and `:412`.
- Preserve fresh/general projection selection, SQL parameterization, one
  serializable transaction, retention ordering and ambiguous-commit handling.

### D13. Declare the current database role requirements once

Use one schema-owned capability manifest for current table/function grants,
consumed by runtime readiness and generated deployment/test setup. Keep
independent checks of effective privileges and the migration-ledger restriction.

- Hidden link: `connection.rs:14` owns a privilege matrix also maintained in
  the SQL deployment example, process gate, benchmark setup and readiness test
  fixtures. The phase 3 checker currently parses Rust source formatting to
  compare part of that matrix.
- Keep the benchmark's explicit subset, schema qualification, SELECT-only
  migration ledger and all function/column/ownership/role/MAINTAIN refusals.
- No migration, deployed database role or provisioning state is changed.
- Database and schema bootstrap policy stays with each environment. Only table
  and function capabilities are shared; the process fixture must still permit
  the separate login roles created by readiness tests.

### D14. Apply typed command dispatch to the offline operator CLI

Keep its public help and exit codes intact; put command names and accepted
flags in one definition consumed by exhaustive dispatch. Keep required-value
checks in the handlers, where they retain their existing order relative to
domain and file validation.

- Hidden link: `ratahq-cli/src/lib.rs:143` repeats command identity separately
  from each command's flag array (`:175` onward). This is the same parsing/
  dispatch seam as D9, without combining the two distinct CLIs.

## Deliberate boundaries and retained special cases

- Identity's immutable application-to-tenant map is a consumed provisioning
  snapshot. The supported seed sequence creates memberships before later
  application onboarding; a new live-registry requirement would break it.
- Raw artifact conservation, grouped attribution conservation and dense
  anchor-relative scoring establish different facts. They do not warrant an
  allocation-heavy universal decomposition or a wider revocation input check.
- Public OpenAPI/schema definitions, Caddy allowlists and executable surface
  checks protect different boundaries. Independent conformance evidence stays
  independent rather than being generated from the implementation it checks.
- Token, subject-login and protected-operation errors intentionally disclose
  different information. Their mappings remain distinct.
- One-time recovery-code delivery, non-enumerating recovery refusals and
  epoch-based session invalidation are part of the existing recovery contract.
  Proposed new recovery headers, replay protocols, outboxes and notification
  behavior are product changes, not accepted refactor work.
- PostgreSQL serialization/deadlock retry, uncertain-commit readback,
  authenticated publication waits and bounded connection/session timeouts
  preserve real concurrency and durability requirements.
- Browser pages have different authentication and response-classification
  requirements. A universal fetch middleware would conceal them.
- Cross-language assertion signing keeps its interoperability tests. The
  Elixir SDK and research oracle do not need new abstractions merely to match
  Rust implementation layout.
- No historical gates, migrations, recorded audits or readiness evidence are
  rewritten, and no behavioral regression tests are pruned.

## Completion evidence

D1–D4 are implemented. The shared identifier crate owns only syntax; domain
constructors and errors remain local. Identity commands use one private working
copy transaction, roster derivation borrows authenticated data, and service
components share first-touch copy-on-write backup logic.

D5–D6 are implemented. API constructors share defaults, and exceptional POST
read routes register their admission class beside their handlers. Actual HTTP
overload tests cover all four routes. Management history applies the shared
raw-query grammar, and browser/client history uses one normalizer. Business-event
variants and wire names have one contract definition, checked independently
against both public schemas.

D7–D9 and D14 are implemented. Assertion, workload, management and identity
operations have private client modules, with shared endpoint construction and
validation but separate authentication/retry flows. Shell wire and browser
cryptography helpers have neutral owners. Both CLIs use typed command tables;
public help and required-value validation order are preserved.

D10–D13 have shared subprocess tracing, domain store modules, PostgreSQL row
mappings/projection updates, and a schema-owned privilege manifest. The reference
adapter retains one state, mutex and journal. Generated SQL has a regeneration
command and drift check. Independent Phase 3 evidence privilege requirements
remain separately asserted; a temporary fixture confirmed that an expanded
manifest is refused even when its generated SQL agrees.

Focused checks passed with the requested Cargo fork: domain crates, the store,
service, both CLI suites, 12 contract tests, 21 API consumer tests, client/shell
checks and PostgreSQL compilation in normal and projection-parity configurations.
The public contract gate, all 51 Elixir tests, and 18 security-script tests pass.
The 14-crate dependency graph remains acyclic. No existing Rust test names were
removed. All 2,223 protected contract, migration and historical-evidence files
match the starting tree.

Independent reviews have cleared D1–D14. D13's first review
caught a weakened independent privilege-value check; it was restored and the
follow-up review cleared the scoped change. A separately observed, preexisting
absence of grant-option auditing is not changed by this refactor; adding that
refusal policy is outside these behavior-preserving changes. The full workspace
run also caught a coupling between deployment connection policy and test-role
setup. Sharing only the generated table/function capabilities restores each
environment's original database/schema policy. An independent follow-up review
cleared that correction; all four affected PostgreSQL tests now pass.

The PostgreSQL gate passes: 72 normal adapter tests, 73 projection-parity tests,
and the identity-proposal restart persistence test. Strict rustdoc found seven
links that needed crate-qualified targets after the store extraction; those
links are fixed and the documentation build passes.

The final `scripts/verify.sh` run passes, including workspace and oracle
formatting, Clippy, compilation, profiling builds, strict rustdoc, oracle tests,
security checks, and all current production-documentation gates.

The full workspace run found two recovery assertions that also fail in the
captured starting tree: `compromise_is_documented_and_recovery_is_not_exposed`
and `the_router_has_no_recovery_routes_even_for_the_adjudicator`, both in
`ratahq-api/tests/identity_adjudication_http.rs`. They still assert that recovery
is unavailable, while the starting tree already contains recovery routes. They
were initially left unchanged because test cleanup was excluded. The diagnostic
continuation uses Cargo's `--no-fail-fast`, with every test enabled: 49 test
targets complete with 1,531 passed, these two failed, and none ignored or
filtered out. All six required process/persistence tests execute, including
restart recovery and isolated backup/restore; no database path is skipped.
The workspace gate therefore remained nonzero solely for the two existing
recovery assertions. All 72 PostgreSQL semantics tests also pass inside this
corrected workspace environment.

At completion of the structural refactor, whitespace checks passed and all 2,223
protected files matched the starting tree. Temporary database processes and
containers were stopped. At that stage, changes were kept in the working tree
for review; no commit or deployment had been requested.

## Follow-up: recovery assertions

The user subsequently authorized fixing the two failures. Their replacements
check the four published recovery paths and their authentication contracts,
preserve the idempotency-header assertion for compromise and recovery completion,
and prove that an adjudicator has no recovery-begin route and cannot complete a
recovery before the subject starts it. Completion without that prerequisite is
`422 identity-transition-refused`; GET on that POST-only route is `405`.

The contract README's obsolete statement that recovery is unavailable now agrees
with its existing P4 section. Its checksum was updated; schemas, OpenAPI and
runtime behavior are unchanged. All 12 adjudication tests and the public-contract
gate pass. The standard workspace gate now passes with 1,533 tests across 49
targets, zero failures, and none ignored or filtered out. Its real PostgreSQL,
process, Clippy and formatting checks all complete with
`PRODUCTION_CONSUMER_WORKSPACE_OK`, using the requested Cargo fork. The gate's
temporary PostgreSQL container was cleaned up.
