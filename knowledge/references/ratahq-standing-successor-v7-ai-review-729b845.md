# Standing Successor v7 — AI Technical Review (729b845)

Review policy SHA-256: `b52709329b853f1b4d6da05d85a2079271e156a948f9bbe454d0c87663494551`
Reviewed commit: `729b845aa009ba8e10b836099f0f1fee7e7a4afc`
Reviewer: `Devin-CLI SWE-2`
Scope: `synthetic-campaign-technical-review-only`
Verdict: **APPROVE**
Unresolved Blockers: **0**
Unresolved Majors: **0**

AI review delegated by the repository owner; organizational independence and exclusive reviewer key custody are not claimed.

This review audited the successor campaign protocol implementation under
`experiments/standing-propagation-oracle/`: the custody state machine, the
owning run path, the offline audit recomputation, the execution wire and
publication layer, seed concealment, and the prior v6 review's claimed
repairs. Method: direct source inspection of every named module plus
re-execution of the oracle contract suite (`cargo test` in the oracle
workspace, all green at the reviewed commit) and the aggregate gate
(`scripts/test_all_gates.sh`, `ALL_CURRENT_GATES_OK`).

The first review pass ran against `ab4a44d6c7ebc747d7ebdbb52e827ee3b9ffc61b`
and produced one unresolved Minor and four Notes. That commit then received
the repair described under V7R-MIN-01 and the seam documentation described
under V7R-NOTE-01 and V7R-NOTE-04, landing as the reviewed commit above;
all findings below reflect the code as it now stands.

## Preregistration

`replacement_preregistration_v6.rs` plus
`fixtures/falsification-pilot-v6.preregistration.json` freeze every locally
determinable identity: schema versions, signature domains, byte caps, the
held-out cell census, the interpretation manifest digest, and the literal
orchestration order string
`external-payload-digest-commit->verify-terminal->finalize-proof-bearing-envelope->local-replica`.
`validate_external_absence` refuses any fixture that fills an external
identity slot (approver key, custodian key, witness keys, custody
endpoint), so the fixture cannot launder pre-seeded external trust. The
policy's `predecessor_preregistration_sha256` binding makes fixture
substitution detectable. Census construction validates exactly 20 cells
per split — five families by four replicates — and refuses duplicate
family/replicate coordinates (`successor_runner.rs`, `validate_census`).

## Custody and replay

`successor_v6_custody.rs` is the strongest part of the protocol.
`CampaignLineage` serializes but deliberately has no `Deserialize` — it can
only be produced by `TrustedCustodyPolicy::new` (crate-private), which
enforces quorum ≥ 2, ≤ 16 witnesses, quorum ≤ witness count, nonzero claim
lifetime, and pairwise-distinct approver/custodian/witness keys. Witness
policy digests sort key IDs before hashing, so policy identity is
order-independent.

`verify_approval` requires exact lineage equality, the `APPROVE` verdict,
and zero unresolved Blockers/Majors before yielding a non-serializable
`VerifiedApproval`. Custody receipts carry explicit `Claimed`,
`Committed`, `Burned` states; `verify_claim` enforces sequence one, zero
prior receipt, valid nonce, no envelope digest, a signed claim interval
containing the sampled time, and checkpoint advancement through the
tracker. `verify_terminal` requires sequence two, the correct prior
receipt digest and nonce, an envelope digest iff `Committed`, none iff
`Burned`. Checkpoint advancement enforces sequential tree size, prior
checkpoint linkage, exact root extension, the custodian signature, and
witness quorum under `verify_strict` Ed25519 (rejects non-canonical S and
small-order points). All wire surfaces pass a lexical preflight and exact
field caps before serde allocation. `verify_committed_history` performs
the full check with no wall-clock dependence, which is what makes expired
claims auditable; `verify_recovered_committed_history` re-verifies the
complete chain before advancing a recovery tracker.

## Owning transaction

`successor_v6_run.rs::run_claimed_campaign` orders the transaction
correctly: parse and verify the approval receipt, bootstrap the genesis
checkpoint, parse the claim receipt and claim checkpoint, run
`verify_claim` — and only then verify the runtime seed secret against its
commitment. Custody precedes seed access structurally, not by convention.
Training worlds generate first; liveness is re-checked before held-out
generation and again before analysis, so expiry between phases refuses at
the next seam rather than mid-unit. Held-out worlds are produced only
through the crate-private `generate_claimed_campaign_heldout_world`, which
re-binds the live claim, campaign digest, preregistration digest, frozen
implementation commit, held-out cell-set digest, and seed commitment
against the approved lineage — no caller-controlled field can substitute
any of them. The `after_training` test hook exists only to simulate
expiry between phases and is not reachable in the production path.

## Offline audit

`successor_v6_audit.rs` satisfies the read-only audit requirement.
`V6AuditEnvelope::parse_bounded` runs lexical preflight and exact wire caps
before serde materializes anything (the V6R-MAJ-05 repair). `verify_custody`
re-verifies the approval, genesis, claim, and commit receipts plus all
three checkpoints, then re-binds the committed payload digest and full
lineage — a swapped payload cannot borrow a valid custody chain.
`verify_exact_recomputation` rebuilds training and held-out bundles from
the committed package, restores committed audit provenance through the
verified authority and match-seed manifest, recomputes the frozen repeat
cell and the evaluator-cohort permutation control, and validates the
report against all of it. It accepts no seed and derives none; it yields
`VerifiedAuditAuthority`, which carries no execution capability. The
canonical disclosure artifact is the proof-bearing envelope itself
(`canonical_bytes`), satisfying V6R-MIN-02.

## Wire, publication, and trust anchor

`successor_v6_execution.rs` is seed-free by construction — no seed or
secret field exists anywhere in the module — and names its untrusted
products `UnverifiedExecutionLease`/`UnverifiedExecutionTerminal` rather
than implying authority. `commit_prepared_payload` accepts only the typed
`PreparedV6AuditPayload` produced by the owning path (V6R-BLK-04): no
arbitrary bytes can be committed under the campaign singleton. Ambiguous
or refused custodian responses return `PendingCommit`, which retains
payload ownership and never re-issues `commit` — recovery goes through
`recover_commit` queries whose evidence must survive complete historical
re-verification before the forked response tracker is adopted
(V6R-MAJ-01/03). A commit receipt issued at or after claim expiry is
refused outright in `verify_delayed_history`. Publication stages bytes
under inode-bound names with no-follow opens, verifies the relative bytes,
then renames — `publish_committed_envelope` accepts only a proof-bearing
committed envelope, so no final-looking artifact can exist before external
authority (V6R-MAJ-04, V6R-MIN-01).

## Concealment

`TrackedSeedPlan` stores only the master-seed commitment.
`verify_runtime_secret` is `pub(crate)`: it demands exactly 64 lowercase
hex, hashes the supplied secret, and compares to the commitment before
materializing `VerifiedRuntimeSeed` — a type with no `Clone`, no
`Serialize`, redacted `Debug`, and zeroizing `Drop`. Public
`derive_match_seed_hex` and `generate_nonheldout_world` both refuse
held-out coordinates unconditionally. The only held-out derivation path
is crate-private and additionally requires a live `VerifiedClaim` plus
exact lineage equality, so possessing a seed capability alone cannot mint
held-out worlds. `MatchSeedCommitmentManifest` binds exactly the four
held-out replicate commitments in canonical order, and `verify_world`
compares generated seeds against it (V6R-BLK-05 repair). Concealment
before claim is therefore enforced by capability construction, not by
convention — but see V7R-NOTE-01: who the seed is concealed *from* is an
external fact this crate cannot prove.

## Prior repair verification

Each prior finding from the three isolated v6 reviews (consolidated in
`knowledge/prior-art/standing-successor-v6-review-reconciliation.md`) was
checked against mechanism, not just test presence:

| Finding | Repair claim | Verified at the reviewed commit |
|---|---|---|
| V6R-BLK-01 | No frozen owning entry | `run_claimed_campaign` + frozen fixture + trust-anchor schema exist; external identities still required at the boundary |
| V6R-BLK-02 | Replay mints two live claims | Mechanism confirmed present and witnessed by `stored_claim_evidence_replays_into_two_live_process_capabilities`; single-use is delegated to the external custody singleton — unresolved at system boundary, see V7R-NOTE-01 |
| V6R-BLK-03 | Commit/envelope/publish order | Typed prepared payload → external commit → proof-bearing envelope → local replica, in that order only |
| V6R-BLK-04 | Arbitrary bytes committable | `commit_prepared_payload` accepts only `PreparedV6AuditPayload` |
| V6R-BLK-05 | Seed commitment copied onto arbitrary match seeds | Manifest-bound `verify_world` + provenance restore through verified authority |
| V6R-MAJ-01 | Cleanup reported as rollback | `PendingCommit` retains ownership; ambiguity never claims rollback |
| V6R-MAJ-02 | Wall time sampled early | Fresh wall + monotonic samples at every seam (`ensure_currently_live`) |
| V6R-MAJ-03 | One-shot ambiguous recovery | `PendingCommit::recover` is resumable and never re-commits |
| V6R-MAJ-04 | Final-looking file before authority | Stage-then-publish; only proof-bearing envelopes publish |
| V6R-MAJ-05 | Caps after serde allocation | Lexical preflight + exact wire caps before decoding |
| V6R-MAJ-06 | No cross-platform recipe | Digest-pinned recipe + conformance vectors fixture |
| V6R-MIN-01 | Stage pathname poisoning | Inode-bound staging with replaced-path masquerade test |
| V6R-MIN-02 | Manifest alone is not disclosure | Proof-bearing envelope is the canonical artifact |

## Limitations and conflicts

This review can verify code-level mechanism and local test evidence. It
cannot and does not verify that real external organizations exist, hold
keys exclusively, operate independent custody, or refuse double-signing —
those are the retained campaign requirements and remain open operational
dependencies, exactly as the v6 gate records them. The approval this
review discharges is the repository's owner-delegated technical check; it
is not independent assurance and grants no authority over seed access,
campaign execution, candidate advancement, or production. Production
remains `NOT_ADMITTED`; the prior campaign's terminal rejection is
unchanged. This reviewer has no financial or organizational interest in
the outcome beyond being the repository owner's delegated tool — a
conflict the policy discloses rather than resolves.

## Findings

### V7R-MIN-01 | resolved

`run_claimed_campaign` previously accepted `now_unix_seconds` from its
caller for the initial `verify_claim`; a past-but-in-window timestamp
inflated the derived monotonic deadline (`Instant::now() + expires -
supplied_now`), so seam-level liveness checks could pass beyond real
expiry. Committable output was never at risk — `commit_prepared_payload`
and `verify_terminal` check the real clock and custodian-signed terminal
timestamps — but the parameter was inconsistent with the module's own
internal-sampling pattern. Repaired at the reviewed commit: the parameter
is removed, the entry samples `sample_trusted_unix_seconds` itself, and
tests steer that same clock through the existing `cfg(test)`-gated
`FakeUnixClock` — no separate injection surface remains.

### V7R-NOTE-01 | resolved

Identical signed claim bytes can mint multiple live `VerifiedClaim`
capabilities within one process (the witness test demonstrates it).
Campaign-global single-use is enforced solely by the external custody
singleton's state machine — a custodian that fails to refuse a second
claim for the same campaign digest defeats it. This cannot be closed by
code inside this crate; the resolution is that the requirement is now
stated at the enforcing seam (the `verify_claim` doc names the custodian's
compare-and-set as the single-use authority) in addition to the existing
gate C2 and custody-design records, so no executor implementer can read
the minting function without seeing where uniqueness actually lives.

### V7R-NOTE-02 | resolved

`verify_runtime_secret` commits `SHA-256(seed_hex_string_bytes)`, not
`SHA-256(raw_seed_bytes)`. Consistent with prior campaigns' commitment
semantics, but external custodians must commit the hex-encoding digest —
an interop requirement recorded here for the custodian-facing contract.

### V7R-NOTE-03 | resolved

Claim expiry is seam-boundary refusal, not interruption: a unit that
starts inside the window runs to completion. `max_claim_seconds` must
therefore be sized for the entire claimed transaction (training +
held-out + analysis), not per-phase — operator guidance for the custody
deployment.

### V7R-NOTE-04 | resolved

A single `CheckpointTracker` cannot detect custodian equivocation: a
custodian signing two different roots at the same tree size presents a
locally-valid chain to each observer. The mitigation is the independent
witness quorum refusing to double-sign — a property of the witness
organizations, not verifiable by this crate. Standard transparency-log
limitation. The tracker's doc comment now states this alongside the
pre-existing stale-anchor admission, so the blind spot is recorded at the
type an auditor interacts with rather than only in this report.
