# Gates: genesis/bootstrap integration

Scope: Tenancy and service compose into one minimal durable genesis path, with documentation,
regression, and adversarial evidence aligned to the exact implemented boundary.

- [x] GI1: Both leaf ledgers are fully met with recorded evidence.
  CHECK: bash -o pipefail -c 'node /Users/laptopdp/.agents/skills/unlazy/scripts/gate-check.mjs --status gates/genesis-bootstrap/leaf-tenancy.md && node /Users/laptopdp/.agents/skills/unlazy/scripts/gate-check.mjs --status gates/genesis-bootstrap/leaf-service.md && echo GENESIS_LEAVES_ALL_MET'
  EXPECT: GENESIS_LEAVES_ALL_MET
  EVIDENCE: tenancy ALL MET (9 met); service ALL MET (10 met); GENESIS_LEAVES_ALL_MET

- [x] GI2: The engine workspace remains fully green with locked dependencies, strict clippy, and formatting.
  CHECK: bash -o pipefail -c 'cd engine && cargo test --locked --workspace && cargo clippy --locked --workspace --all-targets -- -D warnings && cargo fmt --all -- --check && echo GENESIS_WORKSPACE_GREEN'
  EXPECT: GENESIS_WORKSPACE_GREEN
  EVIDENCE: exit 0; locked workspace 637 tests passed including configured PostgreSQL 14/14 with no skips; strict workspace clippy `-D warnings` and fmt check passed; GENESIS_WORKSPACE_GREEN

- [x] GI3: Repository gates, OKF coverage, and patch hygiene remain green.
  CHECK: bash -o pipefail -c 'scripts/test_all_gates.sh && python3 scripts/okf_lint.py knowledge --check-index-coverage && git diff --check -- PLAN.md readiness-evidence/row-dispositions-draft.md engine/ratahq-tenancy engine/ratahq-service engine/ratahq-store gates/genesis-bootstrap && echo GENESIS_REPOSITORY_GREEN'
  EXPECT: GENESIS_REPOSITORY_GREEN
  EVIDENCE: exit 0; ALL_CURRENT_GATES_OK; INDEX COVERAGE complete; OKF 0.2 VALID; path-scoped diff check clean; GENESIS_REPOSITORY_GREEN

- [x] GI4: An adversarial review finds no reachable alternate genesis through the supported service interface (`commit`, maintenance administration, replay, partial publication, restore reopen, or capability substitution); direct key-and-store custody bypass remains explicitly out of claim; every accepted in-scope finding is repaired and regression-tested.
  EVIDENCE: two final independent read-only reviews return fit-to-close/no supported-interface findings. Earlier accepted findings—self-authorized capability, guessed revision 1, legacy-empty publication, legacy-nonempty read-only upgrade, revision exhaustion, committed-but-unobservable write, and false-positive gates—were repaired and regression-tested. Residual local approval/time, lower-level maintenance, and direct key/store custody are explicitly out of claim.

- [x] GI5: Readiness evidence and crate documentation state exactly what is now implemented and retain external custody, real operator proof, independent approval, and deployed rehearsal as non-local release dependencies.
  CHECK: bash -o pipefail -c 'rg -q "LocalGenesisApproval" engine/ratahq-service/src/lib.rs readiness-evidence/row-dispositions-draft.md && rg -q "local custody" engine/ratahq-service/src/lib.rs readiness-evidence/row-dispositions-draft.md && rg -q "external custody" engine/ratahq-service/src/lib.rs readiness-evidence/row-dispositions-draft.md && rg -q "real operator proof" readiness-evidence/row-dispositions-draft.md && rg -q "deployed genesis-and-restart rehearsal" readiness-evidence/row-dispositions-draft.md && rg -q "maintenance.*residual floor|maintenance-token administration seam" PLAN.md readiness-evidence/row-dispositions-draft.md && echo GENESIS_DOCUMENTATION_ALIGNED'
  EXPECT: GENESIS_DOCUMENTATION_ALIGNED
  EVIDENCE: exit 0; all six exact boundary terms found; GENESIS_DOCUMENTATION_ALIGNED

- [x] GI6: Task-owned tracked, staged, and untracked paths pass explicit path-scoped status and patch checks. Pre-existing repo-local `.qoder/`/`.commandcode/` and protected RataHQ state are outside task ownership and are not queried by this check; standard repository and explicitly invoked `unlazy` gate runners remain required infrastructure. Non-access is recorded as command-discipline evidence, not falsely inferred from Git.
  CHECK: bash -o pipefail -c 'git status --short -- PLAN.md readiness-evidence/row-dispositions-draft.md engine/ratahq-tenancy engine/ratahq-service engine/ratahq-store gates/genesis-bootstrap && git diff --check -- PLAN.md readiness-evidence/row-dispositions-draft.md engine/ratahq-tenancy engine/ratahq-service engine/ratahq-store gates/genesis-bootstrap && echo GENESIS_TASK_PATHS_CHECKED'
  EXPECT: GENESIS_TASK_PATHS_CHECKED
  EVIDENCE: exit 0; the final check queried explicit task paths only; path-scoped diff check clean; no task file staged. Protected RataHQ state was never referenced. An earlier rejected broad Git untracked-name enumeration could see repo-local metadata names, but no metadata contents were read and nothing there was modified, staged, or committed; that command was removed rather than overclaimed. GENESIS_TASK_PATHS_CHECKED

- [x] GI7: The store contract and both adapters retain exact first-write/next-revision compare-and-set, exact-byte readback, and monotonic revision semantics required by the revision-bound genesis receipt; PostgreSQL evidence comes from a configured real database and refuses to count a skipped run.
  CHECK: bash -o pipefail -c 'test -n "$RATAHQ_TEST_DATABASE_URL" && cd engine && cargo test --locked -p ratahq-store --lib && output=$(cargo test --locked -p ratahq-store-postgres --test postgres_semantics registry_snapshot -- --nocapture 2>&1) && printf "%s\n" "$output" && ! printf "%s\n" "$output" | rg -q "skipped: RATAHQ_TEST_DATABASE_URL unset" && echo GENESIS_STORE_ADAPTERS_GREEN'
  EXPECT: GENESIS_STORE_ADAPTERS_GREEN
  EVIDENCE: configured disposable PostgreSQL 18 container; exit 0; in-memory Store 10/10 including stale/wrong expectation CAS refusals; PostgreSQL registry filter 5/5 including concurrent exactly-one-winner; no skip notice; separate full PostgreSQL adapter suite 14/14; GENESIS_STORE_ADAPTERS_GREEN
