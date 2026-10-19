# Codebase correctness sweep — 2026-09-30

Reviewed source: `927dd36477508b2c7dc5a0082af5058f807a56aa`. Two new issues reproduced against the current code.
Runtime source was not changed. Both probes use synthetic fixtures; PostgreSQL
verification uses disposable local containers. No deployed service was contacted.

## S01 — P1: registration management does not consistently enforce tenant scope

A manager can list and read registration requests filed by a workload in another
tenant, revealing contact details, subjects, and the public credential. It can also
persist a refusal of that foreign request. The approval branch correctly refuses
the same target with `registration-tenant-mismatch`.

Locations: `engine/ratahq-service/src/consumer.rs:1676` (target lookup),
`:1714` (refusal without tenant check), `:2068` (detail authorization), and
`:2085` (list authorization). The persistence wrappers at
`engine/ratahq-service/src/persistence.rs:932` route directly to these methods;
there is no additional tenant check in those wrappers.

Reproduction: start the existing two-tenant authority fixtures, onboard
`application-secondary` in `tenant-secondary`, and file an applicant request
using `client-secondary`. With the `client-management` token bound to
`tenant-management`, detail and pending-list reads return the foreign request;
approval returns `registration-tenant-mismatch`; refusal succeeds and commits
`decision: refused`. The [probe log](evidence/registration-probe.log) records the
successful counterexample. This requires a valid management-scoped token and a
multi-tenant service; it is not an unauthenticated public-edge bypass.

Fix direction: derive the request's filing tenant from service-owned authority,
check it against the manager before every decision branch (including convergent
re-decisions), and apply the same scope to detail/list reads. Add tests proving
foreign requests cannot be read or refused and that same-tenant behavior remains
valid. Keep any intentionally global startup onboarding privilege separate from
registration management.

## S02 — P2: PostgreSQL history search interprets literal identifiers as patterns

`engine/ratahq-store-postgres/src/lib.rs:2509` wraps the unescaped identifier
in percent signs. At `:2547`, SQL `LIKE` interprets `_`, `%`, and backslashes as
pattern syntax. The reference implementation at
`engine/ratahq-store/src/memory.rs:908` uses literal substring matching.
Underscores are accepted in contract identifiers and generated idempotency keys,
so an ordinary identifier search can include unrelated records. Tenant scope is
still enforced by the surrounding SQL.

Reproduction: write history events `ticket_1` and `ticketX1` to both adapters,
then use identical `BusinessHistoryQuery` inputs:

| Query | Reference rows | PostgreSQL rows |
| --- | ---: | ---: |
| `ticket_1` | 1 | 2 |
| `%` | 0 | 2 |
| backslash | 0 | 0 |

The [PostgreSQL probe log](evidence/history-probe.log) records these results
against PostgreSQL 18.6. No SQL injection is involved: the bug is the meaning of
the bound pattern.

Fix direction: use literal substring comparison, or escape all `LIKE` pattern
characters and declare the escape character explicitly. Add adapter parity cases
for underscores, percent signs, backslashes, and mixed Unicode identifiers.

## Verification and scope

- Elixir SDK: **36 passed**.
- Python script tests: **65 passed, 82 subtests passed**.
- Rust workspace with real PostgreSQL: **1,495 passed**, zero failed, ignored, or filtered tests across 46 targets. **Strict Clippy and formatting passed**; `PRODUCTION_CONSUMER_WORKSPACE_OK`. [Results](evidence/workspace-results.txt).
- Production documentation and contract aggregate: **passed**; `ALL_PRODUCTION_DOCUMENTATION_GATES_OK`. [Log](evidence/documentation-gates.log).

Source inspection concentrated on API admission/authentication, service token and
registration authority, write ownership/replay, contribution lifecycle and
projection checks, PostgreSQL reads, SDK transport/token caching, browser secret
handling, and deployment entrypoints. Existing audit records were checked for
context, but historical UX findings were not counted as new defects. This is a
risk-focused source sweep with broad automated verification, not a claim that
every code path or the deployed environment is defect-free. Research experiments were exercised by the documentation aggregate but were not
manually reviewed. External dependency vulnerability databases and live production
were not audited.

## Re-running the counterexamples

The saved Rust files contain extra tests using the repository's existing fixture
helpers. Copy the corresponding base suite plus the saved snippet into a temporary
integration target, run only `sweep_probe_`, then remove that target. Do not overwrite
an existing target. The commands are:

```sh
# S01: in-memory owning-service boundary, no database needed.
(
  set -e
  sweep_target=engine/ratahq-service/tests/sweep_registration_probe.rs
  (set -C; cat engine/ratahq-service/tests/consumer_service_journey.rs \
    audit/2026-09-30/codebase-sweep/registration-probe.rs > "$sweep_target")
  trap 'rm -f -- "$sweep_target"' EXIT
  cargo test --manifest-path engine/Cargo.toml --locked -p ratahq-service \
    --test sweep_registration_probe sweep_probe_ -- --nocapture
)

# S02: supply RATAHQ_TEST_DATABASE_URL pointing to disposable PostgreSQL.
(
  set -e
  sweep_target=engine/ratahq-store-postgres/tests/sweep_history_probe.rs
  (set -C; cat engine/ratahq-store-postgres/tests/postgres_semantics.rs \
    audit/2026-09-30/codebase-sweep/history-probe.rs > "$sweep_target")
  trap 'rm -f -- "$sweep_target"' EXIT
  cargo test --manifest-path engine/Cargo.toml --locked -p ratahq-store-postgres \
    --test sweep_history_probe sweep_probe_ -- --nocapture
)
```

The probes assert the current faulty outcomes to provide deterministic
counterexamples. A repaired implementation should make those assertions fail;
regression tests for the fix should assert the desired scoped/literal behavior.
