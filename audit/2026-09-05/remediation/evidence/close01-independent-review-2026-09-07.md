# CLOSE-01 independent review (2026-09-07)

Reviewer: Claude Opus 5 session `01Aws5A8qCapPqtDFVPzKAa5`, acting at owner direction.
Scope: the CLOSE-01 handoff at `CLOSE-01-HANDOFF.md`, items 1-7.

## G1 — reviewer identity

PASS. This session implemented none of the 2026-09-07 remaining-work tree: not SEC-03,
not T02, not T08 isolation, not the CLOSE-05 host drills, not the 1.3.1 retain decision.
It began by reading `CLOSE-01-HANDOFF.md` and held no prior context on this repository.
It is not the author of any file it reviews below.

Method: every gate CHECK was re-executed here rather than read from recorded EVIDENCE, and
the two mechanism tickets (SEC-03, T02) were additionally challenged by mutation and by a
live run. Green named tests were not accepted as semantic proof.

## Handoff item 1 — SEC-03 recovery credential/attempt binding

VERIFIED.

Replayed independently: `python3 audit/2026-09-05/check_regression.py engine ratahq-authn SEC-03`
→ `REGRESSION_PASSED: SEC-03: 6 executed`.

Passing-after is not sufficient, so the guards were challenged by mutation. Three
invariants were broken one at a time in tracked source and the suite re-run; each mutation
was reverted with `git checkout --` and the tree confirmed clean.

| Mutation | Site | Result |
| --- | --- | --- |
| UV asserted regardless of the admitted assertion (`user_verification = true`) | `engine/ratahq-authn/src/recovery.rs:469` | CAUGHT — `remediation_sec_03_presence_only_passkey_never_satisfies_uv_required_profile` failed |
| Subject-binding equality check deleted from the owner test | `engine/ratahq-authn/src/session.rs` `consume_recovery_passkey_challenge` | CAUGHT — `remediation_sec_03_rejects_foreign_unknown_and_stale_recovery_passkeys` failed |
| Consumed-ceremony ledger dropped from the sealed snapshot restore | `engine/ratahq-authn/src/session.rs:1138` | CAUGHT — `remediation_sec_03_consumes_a_provider_ceremony_across_attempts_and_restore` failed |

Three of three. The assertions are load-bearing, not decorative.

Alternate paths challenged:

- The proof type cannot be forged. `VerifiedProviderAssertion` (`provider.rs:464`) has no
  public constructor, no `Deserialize`, is deliberately not `Clone`, and is consumed by
  value when it mints a fact. The only mint path is `ProviderRoute::accept`. The test
  fixture that constructs one is `#[cfg(test)]`-gated (`provider.rs:615`).
- Refusals do not half-advance state. The foreign, unknown, foreign-application and stale
  cases each also assert `attempt.state().tag() == "opened"`, and the foreign case asserts
  `binding_family_epoch` is unchanged.
- The foreign-credential case carries a positive control: the same credential is then used
  successfully by its rightful owner, so the refusal is binding-specific and not a blanket
  failure.
- Replay resistance survives a real seal/`restore_sealed` round trip, not just an in-memory
  reuse. `consumed_recovery_passkey_ceremonies` is carried in the snapshot wire
  (`session.rs:1154`).

The four ledger REVIEW residuals named for SEC-03 (independent enrollment bound to
subject+attempt, durable ceremony consumption across attempts, foreign credential with
matching context, re-admission into another attempt) are each covered by a named test whose
failure I induced. SEC-03 is independently closed.

## Handoff item 2 — T02 real Caddy→API→shell journey

VERIFIED.

I ran the real chain myself: `bash scripts/development/check-real-edge-journey.sh`, exit 0.
This is not the mock `DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK` sentinel, which lives in a
different script (`scripts/development/check-edge-route-contract.py:552`) and was not used.

Sentinels printed by my run, in order: `T02_TYPED_REFUSAL_OK`, `T02_TOKEN_EXCHANGE_OK`,
`T02_CLAIM_SUBMIT_OK`, `T02_LIFECYCLE_SUBMIT_OK`, `T02_GRANT_BOUND_PROJECTION_OK`,
`T02_DISPUTE_QUERY_OK`, `T02_SHELL_SUBMIT_OK`, `T02_SHELL_DISPUTE_QUERY_OK`,
`T02_ENCODED_IDENTIFIERS_OK`, `REAL_EDGE_JOURNEY_OK`, `EDGE_DENIALS_OK`; with
`DEVELOPMENT_EDGE_POLICY_OK` and `SHELL_EDGE_POLICY_OK` on stderr.

Disposable project `ratahq-t02-402fa80b` ran real `postgres:17-bookworm`,
`caddy:2.10-alpine`, `ratahq:t02-journey` and `ratahq-shell:t02-journey` containers. Before
running I confirmed teardown is scoped: `assert_owned_project` refuses any project name not
matching `ratahq-t02-*`, `down` is bound to `-p "$project"`, and the script re-checks the
protected names afterwards. After the run, no `t02` container remained and `app-db-1`,
`sabrang-rakan-postgres-1` and `rakan-consumer-openbao-7cca77244254` were all still up.

Handoff concern about identifiers, resolved: the probe today does use
`example://member/alex` (`check-real-edge-journey.py:31-33`), not the `raya://` form in the
2026-09-07 record. This is documentation drift, not a defect. G4 asserts that *encoded*
identifiers survive both edges under the colon-kept / slash-`%2F` rule; my run proved that
rule with the opaque identifiers now in the script. The `raya://` fixtures still exist under
`api/production-consumer-v1/fixtures/raya/`. No claim is weakened. The 2026-09-07 gate text
already discloses the substitution.

## Handoff item 3 — T08 runner isolation

VERIFIED, with one residual named below.

All six T08 CHECKs re-executed here: `HETZNER_VERIFICATION`, `SIGNING_HOSTED`,
`CI_OFF_APP_NET`, `SELF_TEST_OK` + `BASE_SHA_ISOLATION`, `T08_CLOSED`, `DOC_HETZNER`.

Read semantically rather than by string match:

- `app-network-isolation` is a real gate, not a parallel job. All four other jobs in
  `.github/workflows/verification.yml` declare `needs: app-network-isolation`, so untrusted
  head code cannot execute before the isolation check.
- The isolation job checks out `pull_request.base.sha` with `persist-credentials: false`, so
  a pull request cannot edit the script that judges it.
- `deploy/hetzner/main.tf` attaches only `hcloud_server.development` to `10.42.1.0/24`.
  There is no `hcloud_server_network` for the CI server.
- `check-ci-app-network-isolation.py` fails closed on both conditions: a local `10.42.1.`
  address, and reachability of `10.42.1.20` on 443/5432.
- `release-image.yml` signing stays on `ubuntu-24.04`, with an in-file comment forbidding a
  move to `sabrang-ci-01`.

Image publication was correctly excluded. `operations/ci-runner-isolation.md` states this
repository does not publish images and that the unused release workflow is not a T08 gate.

RESIDUAL (not a reopen): `sabrang-ci-01` is a persistent self-hosted runner. Verification
jobs from successive untrusted pull requests share one filesystem and toolchain, so an
earlier pull request could in principle poison the interpreter that a later run's base-SHA
isolation script executes. T08's stated scope is persistence into *signing* and reach into
the *application network*; both hold. Cross-pull-request persistence *within verification* is
outside that scope and is not currently named in `ci-runner-isolation.md`. Recommend adding
it to the residual list there.

## Handoff item 4 — CLOSE-05 host evidence

ACCEPTED as recorded. `CLOSE05_CLOSED` reproduced. Leaf 1.5.7 G3 correctly separates the
authorized `sabrang-dev-01` / cx23 host evidence from local M1 Pro packing measurements, and
`CLOSE-05-operational-evidence.md` names the authorized host.

I did not re-run the host drills. This reviewer has no authorization for real-environment
work on `sabrang-dev-01`, and re-running them here would produce local measurements of
exactly the kind G3 forbids citing. PERSIST-07 remains open, as the handoff states, and
`[ ] PERSIST-07` in the ledger confirms it.

## Handoff item 5 — quarantine actually enforced

VERIFIED IN FACT. One defect in the enforcement machinery, below.

`CANDIDATE-PROMOTION-DECISION.md` disposes all three surfaces as RETAIN with no promote row.
Each claimed enforcement was checked against source, not against the decision file:

| Claim | Independent check | Result |
| --- | --- | --- |
| Public consumer emits `PropagationNotAuthorized` | `consumer.rs:658` enum, `:1268` emit | Present |
| Phase 5 requires that branch | `check_contextual_passport_v2_phase5.py:112` | Present |
| `DurableEvidenceLedger` not on public HTTP | grep `engine/ratahq-api/src/` | Absent — correct |
| No production HTTP stewardship scores | grep `room_moderation` in `engine/ratahq-api/src/` | Absent — correct |
| Stewardship bonus stays zero | `room_moderation_projection.rs:872` `stewardship_bonus_ceiling: Rational::zero()` | Confirmed |
| Room projection outside production contract | `ROOM_MODERATION_PROJECTION_SCHEMA` absent from `consumer.rs` | Confirmed |

### FINDING 1 (material, new) — a required quarantine guard was deleted and its gate was red — NOW FIXED

`python3 scripts/check_contextual_passport_v2_phase5.py --service` **fails today**, exit 1:

```
CPV2_PHASE4_REFUSED: required test did not execute successfully:
room_moderation_projection::tests::production_contract_remains_outside_projection_module
```

188 service tests pass and 0 fail. The refusal is because the required test no longer
exists, not because it fails.

- It is still required at `scripts/check_contextual_passport_v2_phase5.py:38`.
- It ran green on 2026-09-05 (`audit/2026-09-05/evidence/workspace.log:1259`).
- `git log -S` shows it was added in `562eca0` and **deleted in `e21bb94`** ("make service
  commits O(1) in ledger size and close the remediation wave"), with no replacement.
- No current test in `room_moderation_projection.rs` asserts that `consumer.rs` omits
  `ROOM_MODERATION_PROJECTION_SCHEMA`.

Impact and bounds, stated honestly:

- The invariant itself still holds. I confirmed the schema is absent from `consumer.rs`,
  `room_moderation` is absent from `ratahq-api`, and the bonus ceiling is zero.
- No ledger ticket names this script as its CHECK, so no closed box is falsified by it.
  Leaf `leaf-context-room.md` G5's own CHECK is a separate one-liner that still passes; only
  its cited *supporting* test is gone.
- What is lost is the regression guard. Nothing now fails if a future change wires the room
  projection into the production consumer contract.
- Leaf 1.3.1 G3 recorded `PHASE5_INVARIANTS_OK` from a narrower Python import of
  `check_production_invariants`, which does not exercise the required-test list. That is why
  this was not caught in-tree.

Disposition, 2026-09-07, on owner instruction: **the guard was restored.**

`production_contract_remains_outside_projection_module` is back in
`engine/ratahq-service/src/room_moderation_projection.rs`, asserting the two quarantine
properties the gate depends on: `consumer.rs` keeps
`ContextualAbstentionReason::PropagationNotAuthorized`, and `consumer.rs` does not contain
`ROOM_MODERATION_PROJECTION_SCHEMA`.

The original test's third assertion pinned `PASSPORT_DERIVATION_PARAMETER_SCHEMA` to
`ratahq-passport-derivation-parameters/1`. That pin is deliberately **not** restored: the
constant is now `/3` (`reliability_derivation.rs:27`), and `leaf-context-room.md` pass 3
records that the quarantine test stopped pinning the reliability parameter schema once that
leaf moved it past `/1`. Restoring the pin would recreate a stale coupling, not a guard.

Verification of the restoration:

- `rustfmt --edition 2024 --check` on the file → clean.
- `cargo test -p ratahq-service --lib production_contract_remains_outside_projection_module`
  → 1 passed.
- `python3 scripts/check_contextual_passport_v2_phase5.py --service` → **exit 0**,
  `CPV2_PHASE5_SERVICE_OK`. It was exit 1 before.
- Mutation check: injecting the string `ratahq-room-moderation-projection/1` into
  `consumer.rs` made the restored test **fail**. The guard is load-bearing, not decorative.
  The mutation was reverted and `consumer.rs` confirmed unmodified.

Only `engine/ratahq-service/src/room_moderation_projection.rs` is changed. No test was
weakened or altered to pass; a deleted test was put back with one stale assertion dropped
for the reason recorded above.

## Handoff item 6 — MATH and PERSIST-03 still open

CONFIRMED OPEN, correctly. `[ ]` verified in `REMEDIATION-GATES.md` for MATH-02, MATH-03,
MATH-04, MATH-05, MATH-06, MATH-09, MATH-10, PERSIST-03 and PERSIST-07.

I do **not** independently close any Codex C reopen reason. They remain review questions.
The ledger's own framing is accurate: PERSIST-03's REVIEW block records that Codex C's cited
`evidence_contracts.rs:777` CAS assertion is now a field comment rather than a false claim
(confirmed — the honest framing at `:1171` says only the store *can* enforce the durable
fence), while keeping the box open because 1.3.1 retains the v2 evidence quarantine.
Correcting a false comment without promoting the candidate is the right move and is
explicitly permitted by the decision file.

Green `REGRESSION_PASSED` lines on these tickets are not certification, and none is treated
as such here.

## Handoff item 7 — coverage residuals

G3 SATISFIED by explicit acceptance.

`COVERAGE-RESIDUALS.md` names 22 tickets; `REGISTER_22`, `STILL_CLOSED` and
`REGISTER_FRAMED` all reproduced here, and every row carries both a named gap and a concrete
file/test to add if strengthened.

As independent reviewer I **explicitly accept all 22 as remaining WEAK**. They are coverage
strength items on tickets whose mechanism is closed. None of the 22 describes a failing
assertion or a false claim; each describes a case not yet driven. Accepting them does not
reopen any mechanism ticket, and strengthening any of them later is not required to close
CLOSE-01.

Note on wording: the register itself never uses the word "WEAK" — it says "strength items".
The 22 count is correct.

## CLOSE-01 ACCEPTANCE clause — the seven bounded assertion gaps

The handoff did not list this, but CLOSE-01's own ACCEPTANCE text requires resolving all
seven bounded assertion gaps in `audit/2026-09-05/runtime-test-challenge.md` "by isolated
tests or explicit independent coverage and narrower claims". I checked it separately.

RESOLVED, all seven. Six by isolated test, one by narrowed claim.

| Gap | Resolution | Verified here |
| --- | --- | --- |
| 1 — F7 proves absence, not upstream refusal propagation | Narrowed claim (the third permitted route). `raya_contribution_seam.rs:486-489` now states in-code that F7 is an absence-contract fixture, does not drive Raya's upstream refusal, and that the zero-sink-call property belongs to Raya's own seam. | Read; the comment matches the execution, no overclaim remains |
| 2 — duplicate Authorization used two invalid tokens | `remediation_close_01_gap2_duplicate_valid_bearers_are_refused_while_one_is_authorized` | Ran, passed. Confirmed it carries a positive control (single valid bearer → 404 `claim-not-found`, so it authenticated) before duplicating that same valid bearer → 401 `invalid-token`. Multiplicity is genuinely isolated, and the body is asserted not to leak the consumer. |
| 3 — typed-claim missing-epoch also omitted other headers | `remediation_close_01_gap3_typed_claim_missing_only_the_epoch_has_no_effect` | Ran, passed. Removes only the epoch header and additionally asserts no durable effect. |
| 4 — "exactly once" stopped at response identity | `remediation_close_01_gap4_parallel_replay_commits_exactly_one_durable_effect` | Ran, passed. Inspected: it reads durable `service.revision()` and `registry().application_count()` before and after, and calibrates against a sequential single-request delta. This reaches durable state, which is exactly what the gap said was missing. |
| 5 — journal cap never reached the cap | `remediation_close_01_gap5_journal_limit_cap_truncates_beyond_max` | Ran, passed |
| 6 — malformed path accepted any 400/401/404 | `remediation_close_01_gap6_malformed_paths_with_valid_credentials_have_exact_shapes` | Ran, passed |
| 7 — declared-depth not independently compared | `remediation_close_01_gap7_declared_depth_alone_is_compared` | Ran, passed |

Note on counting, per the ACCEPTANCE warning against counting recompiled tests as
independent evidence: `raya_contribution_seam.rs` includes `consumer_boundary_http.rs` as a
module, so gap 4 appears twice in a full run. There are six distinct gap tests, not seven.

RT-01, the P3 finding this same challenge file raised, was also re-run here:
`python3 audit/2026-09-05/check_regression.py engine ratahq-authz RT-01` →
`REGRESSION_PASSED: RT-01: 2 executed`, both exhaustion tests passing.

### FINDING 2 (minor, documentation) — RT-01 evidence count is wrong

The RT-01 ledger EVIDENCE line records `REGRESSION_PASSED: RT-01: 3 executed`. The
reproducible figure is **2**. Only two `remediation_rt_01_*` tests have ever existed; both
were introduced together in `e21bb94`, and `git grep` across the last eight commits shows 2
at every revision. The 2026-09-05 `workspace.log` contains no `remediation_rt_01` line at
all, so the cited parent replay predates the tests.

Not material: the ticket's CHECK/EXPECT is the bare `REGRESSION_PASSED: RT-01:` string with
no count, so the gate passes and the invariant is unaffected. Codex B's VERIFIED verdict
stands. Only the recorded number is wrong. Recommend correcting it to `2 executed`; I did
not edit the ledger EVIDENCE line, as that is the owner's record.

Also noted, without a finding: `audit/2026-09-05/remediation/PLAN.md:157` says "Seven
runtime-test-challenge gaps closed by `remediation_close_01_gap*` tests." Six were closed by
those tests; gap 1 was closed by a narrowed claim. The outcome is correct; only the sentence
is imprecise.

## Verdict

| Gate | Verdict |
| --- | --- |
| G1 reviewer identity | PASS |
| G2 SEC-03, T02, promoted 1.3 candidates reviewed | PASS — SEC-03 and T02 verified by mutation and live run; no promoted candidates exist (1.3.1 is RETAIN) |
| G3 coverage residuals tested or explicitly accepted | PASS — all 22 explicitly accepted as remaining WEAK |
| G4 CLOSE-01 ledger box checked | SIGNED 2026-09-07 on explicit owner instruction — see below |

G1, G2 and G3 are satisfied. The repaired invariants I was asked to challenge — SEC-03,
T02, T08 isolation, and the retain-quarantine enforcement — all hold under adversarial
inspection, and the two mechanism tickets survived deliberate mutation of their guards.

FINDING 1 is dispositioned: the guard was restored on owner instruction and
`check_contextual_passport_v2_phase5.py --service` now exits 0. FINDING 2 is minor and does
not affect any invariant. Nothing raised by this review is left open.

G4: the owner then instructed this reviewer to check the box, and it is checked. That
instruction is the owner's act under `CANDIDATE-PROMOTION-DECISION.md`; this reviewer
executed it rather than authored it. CLOSE-01 is closed.

What that closure does and does not mean. It means an independent reviewer challenged the
repaired invariants — by mutation, by a live run of the real edge chain, and by re-executing
every gate CHECK — and they held. It does **not** convert any quarantined candidate into a
production claim, and it does not close CLOSE-07.

## What this review does not do

- Does not re-run CLOSE-05 host drills; no real-environment authorization.
- Does not close PERSIST-03, PERSIST-07, MATH-02/03/04/05/06/09/10 or CLOSE-04.
- Does not certify RESEARCH-08 model validity.
- Does not promote any quarantined surface.
- Does not substitute for the CLOSE-07 owner release signature.
