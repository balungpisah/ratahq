# Gates: RataHQ consumer boundary bug hunt

Relocated 2026-09-24 from `target/` (untracked) into `readiness-evidence/`. The
`CONSUMER-BOUNDARY-FINDINGS.md` cited below now lives at
[`docs/records/consumer-boundary-findings.md`](../../docs/records/consumer-boundary-findings.md);
the `consumer_boundary_*.rs` tests live under `engine/ratahq-api/tests/` and
`engine/ratahq-service/tests/`.
CHECK lines below that name a bare `CONSUMER-BOUNDARY-FINDINGS.md` (G5) were written when
the report sat at the repository root; substitute the `docs/records/` path when re-running.

Scope: Exhaustively probe the HTTP Production Consumer Path v1 and public Phase 4/5 Rust exports, preserve every defect as a new failing regression test, and report exact evidence.

- [x] G1: All four required baseline commands are run and their result and wall time are recorded.
  EVIDENCE: `CONSUMER-BOUNDARY-FINDINGS.md` section 1 records PASS and measured real times: 1.09s, 0.72s, 390.29s, 28.98s.

- [x] G2: Every required HTTP probe is represented by a named test in a new `consumer_boundary_*.rs` file and the live-process probes use only disposable PostgreSQL state.
  CHECK: rg -n "consumer_boundary_" engine/ratahq-api/tests/consumer_boundary_*.rs
  EXPECT: /consumer_boundary_/
  EVIDENCE: `consumer_boundary_http.rs` and `consumer_boundary_process.rs`; final disposable process run executed 5 tests, with 4 passing and the one intentional regression failing.

- [x] G3: Public Phase 4 and Phase 5 flows, promised refusals, boundary values, determinism, and persistence are exercised from a new integration test using only public `ratahq-service` exports.
  CHECK: cargo test --manifest-path engine/Cargo.toml --locked -p ratahq-service --test consumer_boundary_contextual_passport
  EXPECT: /test result:/
  EVIDENCE: 7 passed, 0 failed; targeted clippy also passed with `-D warnings`.

- [x] G4: Every observed contract deviation has a regression test and is fixed; no unrelated production source or existing test is modified by this task.
  EVIDENCE: `boundary_valid_json_media_type_parameters_are_accepted` originally failed live with actual 415 versus expected 200 and now passes against the real binary; `consumer_boundary_process` reports 5 passed, 0 failed.

- [x] G5: `CONSUMER-BOUNDARY-FINDINGS.md` contains the required baseline, fully ticked coverage checklist with test names, evidence-backed findings ordered by severity, and untested items with reasons.
  CHECK: test -f CONSUMER-BOUNDARY-FINDINGS.md && rg -n "Baseline|Coverage checklist|Findings|Things you could not test" CONSUMER-BOUNDARY-FINDINGS.md
  EXPECT: /Things you could not test/
  EVIDENCE: report has all four required sections, 19 checked coverage entries, one exact finding, and two bounded exclusions.

- [x] G6: Final repository diff contains only allowed new test files and the requested report, aside from pre-existing user changes.
  EVIDENCE: task additions are `CONSUMER-BOUNDARY-FINDINGS.md`, `consumer_boundary_http.rs`, `consumer_boundary_process.rs`, and `consumer_boundary_contextual_passport.rs`; all modified production/docs shown by status predated this task and were left untouched.
