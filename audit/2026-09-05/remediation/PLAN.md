# Plan: 2026-09-05 audit remediation

Depth: tree 4   Mode: orchestrated
Budget note: 65 packets plus 7 closure gates. Driver dispatches disjoint crate leaves; parent re-runs CHECK commands. Application owner and live-CI probes remain explicitly residual if unauthorized.

## Contract

Frozen before fan-out. Leaves must not invent a competing decision.

### Interfaces

- Regression tests use prefix `remediation_<ticket_with_underscores>` (example: `remediation_persist_01`). The runner `python3 audit/2026-09-05/check_regression.py` refuses zero/ignored tests.
- No new public production HTTP API merely to expose private state. Test through existing owners, crate-private helpers, or `#[cfg(test)]` seams.
- Signed/persisted format changes require an explicit version bump and fail-closed restore of the previous incomplete schema. Do not silently accept old security-relevant bytes.
- Keep Phase 4/5 reliability and room projection **quarantined**. Fixing a candidate does not activate it.
- Do not run held-out research, production deploy, real credentials, or live CI runner probes.
- Preserve unrelated dirty working-tree files. T02/T07 own the already-dirty deploy/docs paths listed below.

### Decided mechanism contracts

1. **PERSIST-01 / finality.** `Final` means “finalized while Active” and remains eligible. Finality from any inactive substantive state keeps that inactive state, sets an orthogonal required `finalized: bool`, and stays excluded from owner-presented active credit (a finalized dispute remains visible as disputed). Finalized records refuse further lifecycle events. `state: Final` is only ever written together with `finalized: true`; a stored record that says otherwise fails startup validation. There is no legacy interpretation of older records: a ledger written before this format is refused at startup and a roll of such a release starts a fresh ledger. Supersession still requires a distinct admitted replacement; original and replacement cannot both regain credit after the original is superseded/finalized.
2. **PERSIST-02 / poison.** Every business read on `PersistedService`, including `get_consumer_operation`, checks poison before credential resolution or store access. Diagnostic `service()` remains readable when poisoned. Poison is stored as `Arc<AtomicBool>` with `poison_flag()` for lock-free readiness (SEC-05).
3. **SEC-04.** Sample the trusted clock **after** obtaining the service lock, immediately before the protected operation. Receipt/created-at metadata may retain client-supplied times where the domain already does; authorization/expiry/rollback use post-lock time.
4. **SEC-05.** Readiness uses `poison_flag()`, database, clock, and `accepting`. It must not `try_lock()` the work mutex. Saturation stays a separate work-endpoint concern.
5. **SEC-01.** Bump `PROVIDER_ASSERTION_SCHEMA_VERSION` to `ratahq-provider-assertion/2`. Canonical signing bytes include identity fields plus `authenticated_at`, `assertion_expiry`, `user_presence`, `user_verification`, and `verification_outcome`. v1 is refused. Outcome remains **informational for admission** (a signed `NotVerified` still fails the dedicated verification check) but **integrity-bound** (tampering invalidates the signature). Update `a_valid_signature_admits_regardless_of_outcome_enum` to that contract.
6. **SEC-02.** Session claims and authentication facts record **both** family epochs at mint. Verification succeeds only if `claim.application_epoch >= live.application_epoch` **and** `claim.binding_epoch >= live.binding_epoch`. Stop using `max` as the sole cut. Bump session-claim schema to `ratahq-session-claim/2` and fact schema accordingly. Exhaustion fail-closes rather than saturating a successful cut. v1 session claims refuse restore/verify.
7. **SEC-03.** Challenged recovery markers retain verified UV, subject, attempt, application, and expiry. Never infer UV from `AdditionalPasskey`. Presence-only cannot satisfy a UV-required profile.
8. **SEC-10.** Delegation resolution walks each candidate’s **declared `parent` lineage**, accumulating that path’s obligations. Do not pick the lexically first live grant to the actor. If multiple complete paths exist, choose the unique named parent of the presented child grant; if that parent is dead, do not substitute a sibling. When evaluating actor eligibility without a specific child grant, try complete paths and do not let an invalid first candidate mask a later valid complete path. Prohibitions and `MAX_DELEGATION_DEPTH` still win.
9. **SEC-09.** Every grant/revoke/restore mutation advances a delegation-authority generation included in the decision-cache key (in addition to policy/revocation/context epochs).
10. **SEC-11.** `replace_route` (or equivalent) removes the previous fingerprint for that stable route identity. Additive register remains explicit. Documented replacement must make the old fingerprint unusable for issuance.
11. **SEC-06.** Onboarding semantic fingerprint **excludes** client receipt `created_at_unix_seconds`, or the SDK persists a prepared request with a stable timestamp. Changed semantic fields still conflict. Typed-claim/lifecycle fingerprints stay as they are.
12. **MATH-01.** `verify_binding` checks exact normalized weights vs manifest, hop continuity/origin/terminal for node **and** sink atoms, control disposition vs manifest, and budget-sink nonnegativity plus declared conservation. Do **not** invent a global mass=1 rule.
13. **MATH-02.** Trial declaration commits protocol/assessment identity, context, outcome **type**, dependency, interpretation, and censoring/maturity rules — **not** future outcome/resolution content digests. Later authenticated outcome/resolution bind to that immutable registration. Version the declaration schema.
14. **MATH-03.** Collapse transitive declared authority dependencies and known common-control groups before counting independent support. Unknown independence abstains. Reciprocal/principal caps are per declared partition, not a single unreachable `source_control_groups.len()>1` accident.
15. **MATH-04.** Coverage numerator and denominator use the same deduplicated eligible-trial unit, protocol-filtered, order-independent maturity.
16. **MATH-05.** Do not claim enclosure from uncertified f64 bisection. Prefer certified/closed-form brackets (`Beta(a,1)` / `Beta(1,b)` with an independent high-precision oracle and outward rounding of a remainder bound). General incomplete-beta: refuse `ArithmeticUnavailable` unless a remainder/error bound is actually proven. Include the preserved tiny upper-bound counterexample as a regression. Wilson: independent references and explicit error limits, or narrow the published guarantee.
17. **MATH-06 / RESEARCH-01.** Never emit a successful rational that `FromStr` cannot parse. Guard every derived output with `is_encodable` (engine) or the research equivalent. Typed refusal, no silent rounding. Coordinate digit cap, do not merge wire formats.
18. **MATH-07.** Re-validate each referenced mapping’s window at descriptor/room use. Room lifetime ⊆ mapping ∩ set ∩ pack windows.
19. **MATH-08.** Relation grouping keys are pack-id + pack-version + concept-id endpoints, then unordered for symmetric incompatibility.
20. **MATH-09.** Stewardship eligibility requires authenticated source/context/cutoff linkage, or emit no affirmative eligibility while bonus remains zero. Consumed records appear in lineage. Keep numeric bonus/ceiling at zero.
21. **MATH-10.** Refuse or remove inert options (`LeaveOneSourceOut` as distinct behavior, unused fallback/count/drift fields) via versioned schema. Rename baseline-distance so it is not “calibration”. Bind source/build digest where replay is promised.
22. **MATH-11.** Public `UnifiedEvidenceLedger` enforces immutable scoped record identity and monotonic lifecycle. Duplicate delivery does not reset Active. Coordinate with durable store: store remains the live HTTP fence.
23. **PERSIST-03.** Evidence writes compare-and-swap an expected per-record (or ledger) lifecycle revision atomically with transition/delivery/journal. Uncertain commits poison/reconcile. Same contract on memory and PostgreSQL adapters.
24. **PERSIST-04.** Effective erasure (lifecycle Erased or pending-cleanup) denies inspection/derivation immediately. Retries complete physical cleanup or report pending/failure — never false success with live content.
25. **PERSIST-05.** Manifest binds payload discriminator and tombstone coordinates/digest. Pre-tombstone manifests go stale after completion.
26. **PERSIST-06.** Shared continuity-signature shape: exactly 128 lowercase hex, validated before either adapter write.
27. **PERSIST-08.** **Honest store-global ledger.** Types, names, and docs must not promise tenant isolation. Tests prove identical local IDs collide/are global. Shared-tenant v2 promotion remains unauthorized.
28. **PERSIST-09.** Bind service-stamped authority/provenance/retention/ingestion time into attestation, or document that those fields are outside the integrity threat model and tests match the narrowed claim. Prefer binding (fail closed on metadata tamper) for the candidate evidence path.
29. **T01.** Verifier cannot print `ADMITTED` from fabricated/stale/demoted/unbound evidence. Freeze mandatory control IDs ignoring caller `release_required`. Validate expiry against an injectable clock. Bind candidate/environment. If a trusted receipt verifier is not available, this tool must not claim admission — schema-valid ≠ ADMITTED.
30. **T02.** Development Caddy, edge checks, and shell README match **current** contribution/passport/demo routes. Do not resurrect `/api/v1/trust/*`. Keep management/metrics denied at the public edge.
31. **T06.** No failure-name allowlist. Missing/ignored tests and missing DB fail closed.
32. **T08.** YAML labels may express separate PR vs signing routing; labels are not protected runner groups and **live runner isolation cannot be proven here**. Implement repo-owned workflow hardening; keep the gate open until authorized group-access, ephemeral-cleanup, persistence, network and credential probes pass.
33. **IDTEN-03.** One exhaustion policy: producers refuse the advance that would publish unrestorable MAX, **or** restore admits exhausted MAX and later commands refuse without mutation. Choose the latter only if seal validates restart. Prefer **reserve ceiling at producer** so every successful seal restores. Update tests that currently require installing MAX then checking next refusal.
34. **IDTEN-05.** Share publication/restore validators for membership tenant, reactivation epoch chronology, singleton fulfillment, and non-self/different-tenant successor. Valid signatures with one isolated semantic inconsistency refuse.
35. **SEC-RISK-01.** Unkeyed subject-handle hash must not claim non-correlation against dictionary subject IDs. Either keyed derivation or narrowed threat-model text plus tests of the stated model.
36. **SEC-RISK-02.** `HandleDerivationKey` is a redacted secret type: no Debug/Serialize of raw key, entropy check, logs omit key. Restore/signing ≠ encryption; document the custody boundary.
37. **RT-01.** Correct the “ceiling-minus-one leaves a future rotation” claim. Exhausted policy version refuses next activation; namespace migration is a new versioned authority, not lowering the same u64 ceiling.
38. **RESEARCH-08.** Keep enforced quarantine and `advancement=false`. Closing this ticket is a documented retain-quarantine decision, not model certification.
39. **CLOSE-01/04/06.** Independent of implementing authors: parent re-runs checks; a fresh review agent inspects assertions after leaves land.
40. **CLOSE-05/07/T08 live probes.** Residual unless the user authorizes real-environment work. Local disposable backup/restore drills for T03–T05 **are** in scope.

### Data ownership (no two leaves share a file)

| Leaf | Owns (exclusive) | Tickets |
| --- | --- | --- |
| persist-consumer | `engine/ratahq-service/src/consumer.rs`, `persistence.rs`, `error.rs` (only if poison/API error needed), `tests/consumer_service_journey.rs`, `tests/consumer_restart_replay.rs` | PERSIST-01, PERSIST-02 |
| api | `engine/ratahq-api/**` | SEC-04, SEC-05, SEC-12 |
| client | `engine/ratahq-consumer-client/**` | SEC-06, SEC-07, SEC-08 |
| shell | `engine/ratahq-shell/src/**` (not README; tooling owns README) | SEC-13 |
| authn | `engine/ratahq-authn/**` | SEC-01, SEC-02, SEC-03, SEC-11, SEC-RISK-01 |
| authz | `engine/ratahq-authz/**` | SEC-09, SEC-10, RT-01 |
| engine-math | `engine/ratahq-engine/**` | MATH-01 |
| store | `engine/ratahq-store/src/lib.rs`, `memory.rs`; `engine/ratahq-store-postgres/**` | PERSIST-06 |
| evidence | `engine/ratahq-service/src/evidence_persistence.rs`, `evidence_contracts.rs`; postgres evidence tests if any under service | PERSIST-03,04,05,08,09, MATH-11 |
| reliability | `engine/ratahq-service/src/reliability_derivation.rs` | MATH-02,03,04,05,06 (reliability outputs), MATH-09, MATH-10 |
| context-room | `engine/ratahq-service/src/context_contracts.rs`, `room_moderation_projection.rs` | MATH-07, MATH-08, MATH-06 room outputs |
| identity | `engine/ratahq-identity/**` | IDTEN-01,02,03, IDTEN-05 identity, SEC-RISK-02 |
| tenancy | `engine/ratahq-tenancy/**` | IDTEN-04, IDTEN-05 tenancy |
| research-compute | `experiments/standing-propagation-oracle/src/**` except custody-owned files below | RESEARCH-01..07 |
| research-custody | `experiments/standing-propagation-oracle/src/successor*.rs`, `replacement*.rs`, `two_channel*.rs`, `bounded_artifact.rs`, `bin/standing-two-channel-heldout.rs` and matching tests | CUSTODY-01..03, RESEARCH-05 if those files hold the bounds |
| tooling-edge | `deploy/development/**`, `scripts/development/check-edge-policy.sh`, `check-shell-edge-policy.sh`, `engine/ratahq-shell/README.md` | T02, T07 |
| tooling-admit | `scripts/production-admission/**`, related tests | T01 |
| tooling-gates | `scripts/check_contextual_passport_v2_phase4.py`, phase5 equivalent, workspace gate scripts named in T06 | T06, T09 |
| tooling-backup | `scripts/development/backup-postgres.sh`, `rehearse-restore.sh` and their tests | T03, T04, T05 |
| tooling-ops | `.github/workflows/**`, observability probe, falsification worktree scripts, T10/T11 sources | T08, T10, T11 |
| service-maintain | `engine/ratahq-service/src/service.rs`, `lib.rs` comments only as needed | PERSIST-10 |
| persist-capacity | after store+service correctness: capacity comments/tests in owned files then | PERSIST-07 |
| quality-primitives | after behavioral security: duplicated comparison/encoding only in files not owned by open leaves | SEC-RISK-03 |

`engine/ratahq-service/src/lib.rs` is a shared export surface. Leaves that need a new `pub use` ask the driver; driver applies the one-line export.

Research-custody vs research-compute: if a RESEARCH-05 bound lives in a custody file, custody leaf owns that repair; compute leaf does not touch it.

### Naming and conventions

- Rust 2024, `unsafe_code = "forbid"`, existing error types, no generic frameworks.
- rustfmt; introduce no new clippy warnings.
- Tests table-driven where the finding lists a matrix.
- Record migration/threat-model decisions in the leaf gates `EVIDENCE` line.

## Tree

- 1 Remediation .......... `audit/2026-09-05/remediation/GATES.md`
  - 1.1 Public runtime .......... `gates/node-runtime.md`
    - 1.1.1 persist-consumer ........ `gates/leaf-persist-consumer.md`
    - 1.1.2 api ..................... `gates/leaf-api.md` (after 1.1.1 poison_flag)
    - 1.1.3 client .................. `gates/leaf-client.md`
    - 1.1.4 shell ................... `gates/leaf-shell.md`
  - 1.2 Authn/authz .......... `gates/node-auth.md`
    - 1.2.1 authn ................... `gates/leaf-authn.md`
    - 1.2.2 authz ................... `gates/leaf-authz.md`
  - 1.3 Math/candidates .......... `gates/node-math.md`
    - 1.3.1 engine-math ............. `gates/leaf-engine-math.md`
    - 1.3.2 evidence ................ `gates/leaf-evidence.md`
    - 1.3.3 reliability ............. `gates/leaf-reliability.md`
    - 1.3.4 context-room ............ `gates/leaf-context-room.md`
  - 1.4 Identity/tenancy .......... `gates/node-identity.md`
    - 1.4.1 identity ................ `gates/leaf-identity.md`
    - 1.4.2 tenancy ................. `gates/leaf-tenancy.md`
  - 1.5 Research .......... `gates/node-research.md`
    - 1.5.1 research-compute ........ `gates/leaf-research-compute.md`
    - 1.5.2 research-custody ........ `gates/leaf-research-custody.md`
  - 1.6 Tooling .......... `gates/node-tooling.md`
    - 1.6.1 tooling-edge ............ `gates/leaf-tooling-edge.md`
    - 1.6.2 tooling-admit ........... `gates/leaf-tooling-admit.md`
    - 1.6.3 tooling-gates ........... `gates/leaf-tooling-gates.md`
    - 1.6.4 tooling-backup .......... `gates/leaf-tooling-backup.md`
    - 1.6.5 tooling-ops ............. `gates/leaf-tooling-ops.md`
  - 1.7 Maintainability/capacity after behavioral leaves
    - 1.7.1 service-maintain ........ `gates/leaf-service-maintain.md`
    - 1.7.2 persist-capacity ........ `gates/leaf-persist-capacity.md`
    - 1.7.3 quality-primitives ...... `gates/leaf-quality-primitives.md`
  - 1.8 Closure .......... `gates/node-closure.md`

## Status log

- 2026-09-05 plan written, contract frozen; wave 1 dispatch of disjoint crate leaves
- 2026-09-05 driver also started T03–T05 backup/restore, T08 YAML routing (runner labels renamed; external group controls and live probes unverified), T10 probe+alerts, T11 falsify isolation
- 2026-09-05 tooling-admit (T01): ADMITTED unreachable from schema-only/fabricated/expired/demoted packets; Ed25519 test-key fixture admits only with injected pubkey. 17 tests OK; probe counterexamples refused.
- 2026-09-05 tooling-gates (T06/T09): removed workspace failure-name allowlist; Phase 4/5 parse counts and fail closed on missing/ignored tests and missing DB; one versioned scripts/requirements.txt installed by clean_environment_setup.sh; stale authz readiness prose names RataHqService mediation.
- 2026-09-05 parent verified MATH-01 (8 executed) and PERSIST-06 on ratahq-store-postgres (4 executed; postgres adapter writes skipped without RATAHQ_TEST_DATABASE_URL).
- 2026-09-05 parent re-replayed T01 (17 tests OK; probe has no COUNTEREXAMPLE ACCEPTED), T02/T07 (`DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK`, `DEVELOPMENT_COMPOSE_CONFIG_OK`), T06/T09 (`WORKSPACE_WAIVER_REFUSED`, `T06_WORKSPACE_GATES_OK`, `T09_CLEAN_ENVIRONMENT_OK`).
- 2026-09-05 parent re-replayed PERSIST-06 live SQL (postgres adapter CAS/conflict 2.25s) and ratahq-store (3 executed) plus rustfmt `FMT_OK`.
- 2026-09-05 persist-consumer landed `PersistedService::poison_flag() -> Arc<AtomicBool>` and poison-before-store on `get_consumer_operation`; api leaf dispatched.
- 2026-09-05 consumer-client compile E0382 fixed; isolated crate tests: 21 passed, `remediation_sec_08_delayed_old_401_cannot_erase_newer_token` failed (`Transport` / 5s HTTP timeout). Returned to client leaf.
- 2026-09-05 parent replayed api `REGRESSION_PASSED: SEC-04: 6`, `SEC-05: 3`, `SEC-12: 3` (`CARGO_TARGET_DIR=/tmp/ratahq-api-target`).
- 2026-09-05 parent replayed authz `REGRESSION_PASSED: SEC-10: 5`, `SEC-09: 5` (`CARGO_TARGET_DIR=/tmp/ratahq-authz-verify`).
- 2026-09-05 persist-consumer, client, identity, tenancy, authn, shell, store, api leaves self-reported complete; parent replaying their CHECK commands. Driver added `SUBJECT_BINDING_KEYED_DOMAIN` and `PROVIDER_ROUTE_IDENTITY_DOMAIN` to the service signing-domain inventory (16 constants).
- 2026-09-05 dispatched evidence, reliability, and context-room leaves (disjoint ratahq-service files; isolated CARGO_TARGET_DIR).
- 2026-09-05 identity leaf (IDTEN-01/02/03/05, SEC-RISK-02): clone+preflight composites; departure attach predicate + close fence; producer reserve-ceiling (refuse MAX); restore revalidate_tenant; HandleDerivationKey redacted secret type. Policy: every successful seal restores.
- 2026-09-05 parent replayed PERSIST-01/02, SEC-01/02/03/06/07/08/11/13, SEC-RISK-01/02, RT-01, IDTEN-01..05, T07/T10/T11.
- 2026-09-05 evidence and reliability leaves self-reported complete; parent replaying PERSIST-03..09/MATH-11 and MATH-02..10. Context-room self-reported MATH-07/08. Research-compute and research-custody self-reported; parent replaying RESEARCH-01..04 and CUSTODY-01..03.
- 2026-09-05 parent replayed MATH-02:3 MATH-03:4 MATH-04:2 MATH-05:2 MATH-06:4 MATH-07:4 MATH-08:1 MATH-09:2 MATH-10:1 MATH-11:2; PERSIST-03:2 PERSIST-04:1 PERSIST-05:1 PERSIST-08:1 PERSIST-09:1; RESEARCH-01..04 and CUSTODY-01. Dispatched PERSIST-07/10 and SEC-RISK-03 leaves.
- 2026-09-05 parent replayed PERSIST-10:10, PERSIST-07 store:8 service:2, SEC-RISK-03 service/api/shell 2 each.
- 2026-09-05 persist-capacity (PERSIST-07): generated nested-encoding model; derived registry cap from 512 MiB complete-service budget (not 4 GiB); store PERSIST-07 8 executed, service PERSIST-07 2 executed, PERSIST-06 3 executed; RSS/p95 unmeasured.

- 2026-09-05 pass 2 (continuation): full workspace gate first failed on the process fixture custody key (13 bytes < 16-byte floor from SEC-RISK-02); fixture lengthened, process journey OK. RESEARCH-05 implemented. Seven runtime-test-challenge gaps closed by `remediation_close_01_gap*` tests. Actions SHA-pinned (T08).
- 2026-09-05 pass 2: independent review by OpenAI Codex (areas A–D, saved under evidence/). Mechanism defects it found and this pass fixed: SEC-05 transient poison read by readiness; SEC-09 held permits unbound to generation/saturation; SEC-02 exhausted families minting; SEC-08 unbounded refresh wait; SEC-12/13 framework extractor rejections; PERSIST-09 public-key MAC; PERSIST-04 stale-handle erasure; PERSIST-07 poison-before-capacity; IDTEN-05 active epoch under suspension; CUSTODY-02 payload consumed on unverifiable answer; CUSTODY-03 assertion; RESEARCH-05 control-key cap; RESEARCH-06 comment-only closure; RESEARCH-07 no execution count; T06 zero-pass; T09 prerelease ordering + CI requirements; T10 substring probe + no execution age; T11 symlink escape; T01 probe independence; SEC-RISK-03 ownership check.
- 2026-09-05 pass 2: live backup/restore drill (`scripts/development/drill-backup-restore.sh`) found and fixed three `backup-postgres.sh` defects (snapshot id decoration, command tags in table list, lock inherited by the holder child) and passed end to end.
- 2026-09-05 pass 2: reopened after review with reasons: SEC-03, PERSIST-03, MATH-02/03/04/05/06/09/10. Pre-existing clippy failures in leaf test code fixed so the strict gate can run.
