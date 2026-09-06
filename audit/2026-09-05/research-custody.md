# Research custody, replay, and analysis audit

Date: 2026-09-05. Audit only; no application modifications or research execution.

## Coverage and conclusion

Fully read 25 assigned implementation files (15,496 lines, including inline tests) and all 14 matching integration-contract suites (4,726 lines): 39 files / 20,222 lines. The exact file/range ledger is `coverage-research-custody.txt`. Also inspected relevant `src/lib.rs` exports. No tests, held-out ceremonies, protected research, exploit demonstrations, or external custodian operations were run. Findings below are source-derived; test assertions were inspected, not observed passing.

Three actionable defects concern crash durability and claim/commit lifecycle handling. Their current exposure is experimental research software, not an identified deployed public authorization service. V5's deliberate execution quarantine remains intact. V6 has meaningful verification primitives but does not itself establish an independent production executor or custodian.

All source paths below are relative to `experiments/standing-propagation-oracle/`. Priority P2 means a material correctness/assurance issue in the scoped experimental path; it is not a claim of observed compromise or data loss.

## Findings

### CUSTODY-01 — Consumption marker is not directory-durable before outcome access (P2)

**Evidence:** `src/two_channel_synthetic_execution.rs:170` promises persisted consumption before seed access; `:202` exclusively creates the marker; `:213–215` writes and synchronizes its file; `:217–218` immediately constructs the capability and executes the selected campaign. No parent-directory synchronization occurs. The actual CLI calls this path at `src/bin/standing-two-channel-heldout.rs:80–97`.

**Trigger and impact:** On a filesystem where syncing a newly created file does not also guarantee persistence of its parent-directory entry, an OS crash or power loss after campaign access can lose the marker. A fresh custody object using the same inputs/path can then execute again. This is not a claim that ordinary process exit loses the marker. Exclusive creation handles concurrent cooperative attempts while the entry exists, but is not sufficient evidence for crash-persistent single use.

**Exposure/assumptions:** Internal synthetic research CLI; the operator controls the seed, authority document and marker path. This mechanism never establishes globally unique execution against an operator who chooses a different path or reseals elsewhere.

**Minimal remediation:** Open a stable parent directory, exclusively create the marker relative to it, write and sync the file, then sync that directory before permitting campaign access. Refuse on any durability failure and retain consumed state/marker. Document filesystem and OS durability assumptions. Reuse the descriptor-oriented publication pattern where appropriate rather than introducing a second ad hoc transaction helper.

**Future regression criteria:** With a test-only filesystem/campaign seam, assert `create-new → write → file-sync → directory-sync → campaign`; directory-sync failure must yield zero campaign invocations. A fresh object/process must refuse an existing durable marker. Validate power-loss behavior only with disposable storage and synthetic callbacks if a crash-durability claim is retained. Existing reviewed tests exercise in-memory single consumption/tampering but do not cover this durable filesystem ordering.

### CUSTODY-02 — Valid commit response arriving after expiry drops the recoverable payload (P2)

**Evidence:** `src/successor_v6_publication.rs:188–220` takes both prepared payload and claim by value. It returns a `PendingCommit` only for `CustodianCallError::Ambiguous` (`:205–208`). After an `Ok` response, a fresh clock read (`:212`) and `verify_terminal` (`:213–220`) can fail. `src/successor_v6_custody.rs:894` requires the claim to still be live at response verification. The prepared payload is opaque (`src/successor_v6_audit.rs:83–90`) and is then dropped rather than returned. In contrast, `PendingCommit::recover` explicitly supports historical verification after expiry (`src/successor_v6_publication.rs:240–283`).

**Trigger and impact:** The custodian commits legitimately before expiry, but network/scheduler delay delivers the successful receipt after expiry. Terminal verification refuses the now-expired live claim and consumes the only prepared payload in this API. A post-dispatch clock-read failure has the same ownership-loss shape. The external campaign can be committed while the caller has neither a finalized audit nor a recoverable pending payload. This is availability/recovery loss, not a reason to accept an invalid or late-issued commit.

**Exposure:** Prospective v6 integration, with crate-private owning execution/preparation paths; no deployed external custodian was verified. Source proves the error/ownership path, not an observed incident.

**Minimal remediation:** Preserve prepared state through every uncertain post-dispatch failure. Route a valid delayed response through historical committed-chain verification, or return a recoverable pending object retaining payload/evidence. Keep signatures, lineage, payload digest, checkpoint chain, and original commit-issue interval checks intact. Do not simply remove expiry validation from live execution authority.

**Future regression criteria:** A fake custodian commits at `expires−1` and returns at `expires+1`: finalize the identical prepared payload or recover it after expiry, with one external commit and no rerun. A receipt issued at/after expiry must still refuse. A clock failure after dispatch must preserve recovery state. Reviewed inline v6-run tests cover ordinary commit and explicitly ambiguous recovery; `tests/successor_v6_custody_contract.rs:255–311` covers historical recovery after expiry, but neither establishes the delayed-success publication behavior.

### CUSTODY-03 — Claimed-operation seams do not enforce live claim expiry (P2)

**Evidence:** The owning run checks initial liveness at `src/successor_v6_run.rs:76`, then runs the whole training/held-out loop (`:129–157`) before its next fresh liveness check (`:159–163`); it checks again before assembly (`:180–182`). `src/successor_world.rs:936–985` describes a live-claim constructor, but checks lineage only before deriving a held-out match seed at `:974`. The claimed runner branch validates identity/provenance but not liveness (`src/successor_runner.rs:550–582`). Public `apply_claimed_campaign_calibration` similarly promises a live claim window but performs only split/lineage checks (`src/successor_analysis.rs:586–610`). A `VerifiedClaim` can expire while retained; its actual wall/monotonic check exists at `src/successor_v6_custody.rs:783–790`.

**Trigger and impact:** A long training step or scheduler pause crosses expiry, then the next held-out seed/world/runner operation begins with the stale claim. The outer post-loop check blocks a finished report, but cannot undo held-out outcome access that occurred after authority expired. An already-held stale claim also passes the calibration seam's own checks. This is a lifecycle authorization gap, not evidence that an unauthorized final report escaped.

**Exposure:** The world constructor/owning v6 execution remain internal prospective plumbing. Calibration is public but requires verified types. This does not demonstrate a way for an arbitrary external caller to manufacture a claim or bypass the intentionally disabled v5 path.

**Minimal remediation:** Centralize fresh-clock liveness validation at each claimed seed-generation, execution, and calibration entry before sensitive work; keep outer finalization checks. Make clock behavior privately injectable for deterministic tests. Clearly define whether the contract forbids starting new work after expiry or also requires cancellation of in-flight work; boundary checks alone cannot guarantee hard real-time interruption.

**Future regression criteria:** Advance a fake clock beyond expiry after training and before the next held-out operation; no next seed generation/runner access should begin. Each claimed seam must reject an expired retained handle independently. Historical read-only audit of a legitimately committed payload must remain valid after expiry.

## Positive controls, assumptions, and non-findings

- V5 public descriptive execution is intentionally fail-closed. Legacy local-ledger weaknesses are not reported as active execution bypasses; preserve quarantine until separately authorized and verified.
- V6 validates canonical receipt representations, domain-separated strict Ed25519 signatures, configured unique witness keys/quorum, sequences/prior roots/checkpoints, lineage, payload hashes and frozen interpretation. Verified claim fields are private and nonserialized. Historical audit authority is distinct from live execution capability.
- Those properties do not prove administrative independence, protected key custody, or globally single work execution. `tests/successor_v6_custody_contract.rs:177–219` explicitly demonstrates stored claim evidence producing two live process capabilities with fresh trackers. This is an acknowledged external-executor assurance boundary, not a newly discovered hidden replay defect. The reviewed source supplies no production signer/transport or independent executor evidence. Trust-anchor possession/self-assertion and execution-envelope types marked unverified are not promoted to attestation.
- The bounded artifact loader limits reads and checks a regular file/final symlink/inode binding. V6 publication uses stable directory descriptors, no-follow traversal, exclusive staging, no-clobber hard links, byte/inode checks and directory sync. No claim is made that these protect against a fully hostile OS or prove crash consistency on every filesystem. The simpler two-channel CLI writes result and interpretation separately after consuming the marker; partial-output failures have no reviewed recovery transaction.
- Analysis source uses exact calibration arithmetic, explicit unsupported/zero-confident states, separately reported coverage, and full-population Brier/ECE denominators. Cohort permutation is an evaluator control, not evidence of causality or real-world fairness. Synthetic method coherence does not establish empirical validity, statistical power, external generalization, or real-world truth labels. Rational serialization/arithmetic and legacy malformed-input findings belong to the computation leaf and are not duplicated here.
- Exact rerun/recomputation is the report-validity boundary; a structurally parsed/hash-matching artifact is not independently trustworthy research evidence. The passport's before/after direct-input hashes reuse the same immutable material: currently no mutation route was found, but this is weak evidence for future mutation regressions, not a present defect.

## Quality mapping and limits

For the parent audit's quality-factor organization, CUSTODY-01/02 primarily concern reliability; CUSTODY-03 concerns security/lifecycle correctness. Centralized transaction/liveness seams and recovery ownership also improve maintainability. Bounded reads and finite campaigns are useful performance safeguards, but no runtime profiling, resource-limit measurement, or fresh benchmark was performed. This leaf is not an ISO/IEC 5055 measurement or conformance assessment.

All assigned implementation and matching test source was read. Raw protected fixtures, external custody services, live ceremonies, signer independence, OS crash durability, actual test pass status, and deployment configuration were not independently verified. Inline/integration tests sometimes expose private modules under test configuration; that does not imply production public access. The final adversarial pass retained only the three evidenced findings above, narrowed current exposure, preserved intentional fail-closed behavior, and separated known external assumptions from implementation defects.
