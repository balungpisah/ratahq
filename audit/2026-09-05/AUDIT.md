# Critical-codebase audit — 2026-09-05

## Verdict and handoff

**Do not treat this working tree as cleared for critical use.** The audit found reproducible lifecycle and verification defects plus source-established security, persistence, numeric and integration defects. Passing existing tests does not discharge them. This is a whole-codebase engineering review with explicit coverage limits, not a guarantee that every defect has been found.

Start implementation from **[REMEDIATION-GATES.md](REMEDIATION-GATES.md)**. It contains 65 finding/risk/assurance packets and 7 cross-cutting closure gates; all 72 are open. Each packet names an owner, dependencies, minimal repair direction and acceptance requirements. Detailed source anchors, counterexamples, exposure qualifications and full regression matrices live in the linked reports. The separate [audit delivery ledger](GATES.md) records completion of this review, not repairs.

No application code was fixed. The unlazy method drove independent review leaves, coverage records, adversarial challenge, reproducible evidence and a separate never-auto-waived remediation ledger.

## Fix order

| Wave | Mechanisms / gate IDs | Why first |
| --- | --- | --- |
| 1 — current runtime and release boundary | PERSIST-01/02, SEC-04, T01/02; validate T08 external controls | Finality restores invalidated credit; poisoned operation reads use stale authority; queued requests use pre-wait time; admission evidence is not verified; proxy routes are stale; privileged CI isolation is unproven. |
| 2 — internal authority and recovery | SEC-01/02/03/10, IDTEN-01/02/03/05 | Incomplete signed validity, noncomposing revocation counters, UV promotion, wrong delegation parent lineage, partial lifecycle mutation and restart coherence. Keep unused paths unpromoted. |
| 3 — candidate durability and mathematics | PERSIST-03/04/05/08/09; MATH-01 through MATH-09 | Replay corruption, erasure authorization, incomplete manifests, prospective-trial chronology, independence/coverage, numeric guarantees and context expiry. Candidate status is not permission to claim correctness. |
| 4 — reliability/operations/research | Remaining P2 tickets, CUSTODY and RESEARCH packets | SDK retries, readiness, backups, truthful gates, scoped research input and custody lifecycle. No protected experiments are authorized. |
| 5 — coherent simplification and release evidence | MATH-10, PERSIST-10, SEC-RISK-03, RESEARCH-07, remaining P3; CLOSE-01…07 | Consolidate proven mechanisms after behavioral fixes; independently verify the result and explicitly decide remaining risk. |

Some P1 findings concern internal or quarantined paths. They are not all publicly reachable vulnerabilities and priorities are not CVSS scores. T08 is a configuration-supported risk requiring external evidence, not an observed compromise.

## Scope and snapshot

Repository: `/Users/laptopdp/Developer/sabrang/ratahq`.
Base HEAD: `294c4724462ac0d54a7b25e5b5a1e112a37dc86b`.
Snapshot: working-tree contents, including pre-existing dirty deployment work. Inventory: 851 files, of which 203 Rust files contain 140,668 lines. These are physical inventory counts, not executable statements or semantic coverage percentages.

Pre-existing modifications: `.dockerignore`, `Dockerfile`, `deploy/development/Caddyfile`, `deploy/development/README.md`, `deploy/development/compose.yaml`, `engine/ratahq-shell/README.md`; pre-existing untracked `scripts/development/check-shell-edge-policy.sh`. They were inspected, not reverted or repaired. Audit writes are confined to this directory and a four-line pointer added above the existing root `GATES.md`; historical root ledgers remain intact. The snapshot hashes and [final verification](verification-summary.json) allow change detection.

The Rust implementation review spans the 12 engine crates and separate research crate, including source-only review of quarantined execution. Tests were inspected fully in several leaves and selectively in others; fixtures/docs/scripts received structural inventory and risk-directed semantic review. **Not every test, historical document or script body received an exhaustive line-by-line semantic review.** Do not convert the source inventory count into such a claim.

| Area | Detailed report | Coverage record |
| --- | --- | --- |
| Exact engine/statistical/context contracts | [math.md](math.md) | [coverage-math.txt](coverage-math.txt) |
| API, authn/authz, SDK, shell, CLI | [security.md](security.md) | [coverage-security.txt](coverage-security.txt) |
| Stores, migrations, owning service | [persistence.md](persistence.md) | [coverage-persistence.txt](coverage-persistence.txt) |
| Identity/tenancy completion | [identity-tenancy.md](identity-tenancy.md) | [coverage-identity-tenancy.txt](coverage-identity-tenancy.txt) |
| Research computation | [research.md](research.md) | [coverage-research.txt](coverage-research.txt) |
| Research custody/replay | [research-custody.md](research-custody.md) | [coverage-research-custody.txt](coverage-research-custody.txt) |
| Runtime integration-test challenge | [runtime-test-challenge.md](runtime-test-challenge.md) | [coverage-runtime-tests.txt](coverage-runtime-tests.txt) |
| Delivery, scripts, operational coherence | [tooling.md](tooling.md) | [coverage-integration.txt](coverage-integration.txt) |

The earlier security coverage file is a first-wave record. Identity/tenancy and runtime-test supplementary records supersede its corresponding source/test remainders; other targeted/unread test tails remain explicit.

## Fresh verification — what actually ran

Commands and elapsed times are retained in `evidence/<name>.json`; stdout/stderr in the matching `.log`.

| Check | Observed result | Evidence |
| --- | --- | --- |
| Disposable PostgreSQL whole engine workspace | **902 passed, 0 failed, 0 ignored**; all targets/features, strict clippy and fmt pass | [workspace.log](evidence/workspace.log) |
| Six safe research contract suites | **50 passed**; not the entire research suite | [research-fast.log](evidence/research-fast.log) |
| Three isolated persistence defect witnesses | **3 passed**, proving bad behavior; not fixes | [persistence-witnesses.log](evidence/persistence-witnesses.log) |
| Root documentation / production documentation | pass | [documentation.log](evidence/documentation.log), [production-docs.log](evidence/production-docs.log) |
| Public API schema/contract and Raya fixtures | pass | [public-contract.log](evidence/public-contract.log), [raya-fixtures.log](evidence/raya-fixtures.log) |
| Rust advisories, engine and research | cargo-deny advisories pass; not a license or full ISO scan | [engine](evidence/dependencies-engine.log), [research](evidence/dependencies-research.log) |
| Tracked Python/shell/JSON syntax | 38 / 68 / 100 files; no syntax failures | [inventory.log](evidence/inventory.log) |
| Admission engineering | **FAIL**: empty shell credential Compose mount; T07 | [admission.log](evidence/admission.log) |
| Clean environment | **FAIL**: stdlib-only policy contradicts actual dependencies; T09 | [clean-environment.log](evidence/clean-environment.log) |
| Admission / test-waiver counterexamples | defective acceptance reproduced; T01/T06 | [admission probe](evidence/admission-counterexamples.log), [waiver probe](evidence/failure-waiver-counterexample.log) |
| Independent numerical witnesses | tiny Beta enclosure violation and output digit-growth reproduced; MATH-05/06 | [math-numeric.log](evidence/math-numeric.log) |
| Remediation runner missing-test check | correctly refuses Cargo's successful zero-test result | [regression-empty-refusal.log](evidence/regression-empty-refusal.log) |

The security/identity/research findings are primarily source-derived; no new security exploit program or held-out execution was performed. Persistence witnesses ran on a disposable engine copy, with the original application unchanged. Their assertions deliberately demonstrate defects: passing them is **not** remediation acceptance.

## Mathematics: supported conclusions and remaining limits

The exact engine's basic nonnegative accounting/conservation and inspected grouped-control transport contain meaningful safeguards. Research's inspected sub-stochastic recurrence has a contraction under its admitted positive-restart/bounded-weight assumptions; exact comparator examples and bounded paths are coherent. These positives coexist with broken artifact binding, encode/decode closure, statistical trial chronology and grouping/coverage semantics.

The Beta counterexample is a **tiny enclosure-guarantee violation**, not evidence of a large practical score error. Rounded float endpoints do not prove conservative bounds. More importantly, numerical accuracy cannot rescue a model that requires future resolution data in a precommitment or counts correlated trials as independent. Synthetic fixed probes cannot prove real-population calibration, fairness or privacy. CLOSE-04 and RESEARCH-08 keep arithmetic correctness and empirical validity separate.

## ISO/IEC 5055 alignment — not certification

[ISO/IEC 5055:2021](https://www.iso.org/standard/80623.html) specifies source-code quality measures. [CISQ's explanation](https://www.it-cisq.org/standards/code-quality-standards/) identifies security, reliability, performance efficiency and maintainability, with system-level structural weaknesses across component boundaries. This audit uses those four factors as a qualitative organizing framework. It did **not** execute the complete standard's rule set, calculate a conforming density/sigma score or obtain independent certification.

| Factor | Audit mechanisms / representative packets | Required closure evidence |
| --- | --- | --- |
| Security | Signed authority/UV/revocation/lineage (SEC-01/02/03/04/10); stale poisoned reads (PERSIST-02); admission/CI trust (T01/T08); erasure and scoped metadata (PERSIST-04/08/09) | Negative authorization tests, exact canonical binding, atomic effect boundaries, independent trust/custody evidence. |
| Reliability | Lifecycle/replay/restore (PERSIST-01/03/05, IDTEN); format closure/numerics/context time (MATH); backup/cleanup (T03/05); custody late commits (CUSTODY) | State equality/round trips, interleavings and crash/fault injection, trustworthy clocks, independent numerical oracles. |
| Performance efficiency | Whole-state size/amplification (PERSIST-07); cache refresh (SEC-08); input/trace bounds (RESEARCH-05); discarded runs and repeated gates (RESEARCH-07/T06) | Derived capacity limits, bounded admission, measured RSS/latency/work counts on identified hardware. |
| Maintainability | Copied high-consequence invariants (PERSIST-10/SEC-RISK-03); inert/misnamed config (MATH-10); route/setup drift (T02/07/09); false gate assurance (T01/06/11) | Narrow private owners, one canonical contract, differential tests, truthful documentation and isolated verification. |

[ISO-MAPPING.md](ISO-MAPPING.md) maps every packet to factors. These are engineering mappings, not claims that a specific numbered ISO rule was formally assessed. CLOSE-06 requires a complete applicable rule-set assessment if formal conformity is wanted.

## What “remove AI slop” means here

Authorship cannot be inferred reliably from style. The audit targets observable defects: reassuring comments that exceed enforcement, historical green checklists disconnected from behavior, duplicated invariant implementations, inert configuration, discarded computation and cross-layer contract drift. It does not label long files, test unwraps, legitimate bounded-context separation or a missing preferred framework as defects.

Retain the good deep boundaries: owning service authority, strict workload JWT verification, adapter transactions/CAS, canonical snapshots, bounded loaders and typed refusals. Consolidate only repeated mechanisms that genuinely share invariants. Prefer private typed helpers over a new generic command framework or mass rewrite. Concrete simplification packets include PERSIST-10, MATH-10, SEC-RISK-03, RESEARCH-07 and T06/T09/T11.

## Limits and how the next agent should use this

No live deployment/runner/key-custody verification, production penetration test, load/soak/profile run, physical deletion proof, external backup/restore/failover drill, empirical model validation or protected research was performed. A Rust advisory pass excludes neither logic defects nor vulnerable deployed configuration. Correctly signed but incoherent restore cases assume a trusted/buggy producer or privileged signer, not arbitrary unsigned public input.

Use `node /Users/laptopdp/.agents/skills/unlazy/scripts/gate-check.mjs --status audit/2026-09-05/REMEDIATION-GATES.md` for a read-only status. Open remediation correctly returns nonzero. For execution after adding regressions, use `--timeout 3000` plus the filename; the installed checker has a positional-argument bug when invoked without a leading option. It also trusts recorded manual evidence, so a checked box is not a rerun. The audit does not modify the installed skill.

Do not mark a ticket done from an edit, a zero-test Cargo exit, unrelated green suites, a hash alone or a self-authored approval receipt. CLOSE-01 requires independent assertion review; CLOSE-07 leaves the ultimate critical-use decision with the accountable owner. Source hashes and line anchors must be refreshed if implementation starts from a later revision.
