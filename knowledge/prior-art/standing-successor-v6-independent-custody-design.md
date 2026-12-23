---
type: Prior Art
title: Standing successor v6 independent custody and seed-release design
description: An isolated read-only architecture audit of exact target 677e3fa rejects seed delivery to the operator and specifies the independent execution, external custody and frozen trust boundary that v6 needs.
tags:
  - standing
  - custody
  - authorization
  - transparency
  - review
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing successor v6 independent custody and seed-release design

> **Historical, 2026-12-24.** The code, fixtures, commands and evidence files this card names were removed from the repository together with the rejected candidate. They remain in git history up to commit `e7e885c`. No command below can be run from a current checkout.

## Boundary

This card records an **isolated read-only architecture audit** of exact target
`677e3fa`. The audit created no credential, key, receipt, nonce, signature, world,
coordinate or authorization, executed no held-out experiment, and read no protected
seed or private-key material. It is a design input to a future exact-target review,
**not** that review, and it approves nothing. No algorithm is claimed to have been
found or approved. V6 remains pre-result and unauthorized.

## Verdict

**The current repository boundary cannot support genuinely independent custody.**
The protocol code is sound in places the gates already credit it for, but every root
of trust it needs is a value the repository operator supplies, and the secret it
needs is a file the repository operator owns.

## Three load-bearing findings

1. **Every trust anchor is caller-selected.** `TrustedCustodyPolicy::new`
   (`experiments/standing-propagation-oracle/src/successor_v6_custody.rs`) is public
   and accepts `approver_key_hex`, `custodian_key_hex`, `witness_key_hexes`,
   `witness_quorum`, `expected_lineage` and `max_claim_seconds` as arguments. Its
   internal checks are real — duplicate keys refuse, and the lineage must agree with
   the key digests — but they validate a set the caller assembled. No constant in the
   crate pins one byte of an external identity. `replacement_preregistration_v5.rs`
   froze `V5_AUTHORITY_VERIFICATION_KEY_HEX`; v6 has no equivalent. This is C1 and
   V6R-BLK-01, stated correctly.

2. **The seed is an operator-held file.** `TrackedSeedPlan::verify_runtime_secret`
   (`successor_world.rs:295`) is public and accepts the 64-hex master seed as an
   ordinary string; under v5 that string came from a caller-supplied
   `HeldOutRunPaths.seed_file`. The commitment check proves the string is the right
   seed and says nothing about how many times it has been used. When the party that
   runs the experiment also holds the seed bytes, "exactly one campaign" is a promise
   about that party's own filesystem, and a filesystem is rollback-able by its owner.
   This is the finding that refused v5 and it is untouched in v6.

3. **The claim replay in V6R-BLK-02 is real and reachable at this commit.**
   `CheckpointTracker::bootstrap` is public and rebuilds a tracker from genesis
   evidence any number of times; `verify_claim` borrows `&VerifiedApproval` rather
   than consuming it and derives liveness solely from `issued_at`/`expires_at` inside
   caller-supplied signed bytes. Replaying the stored genesis, claim receipt and claim
   checkpoint into a fresh tracker mints a second live `VerifiedClaim` with a fresh
   monotonic deadline. `VerifiedClaim` implements neither `Clone` nor `Serialize`, and
   that does not help: the **bytes** are the bearer artifact. Non-`Clone` Rust types
   are not a campaign-global singleton mechanism.

## Correction: one encrypted delivery is not one execution

The first relayed design proposed releasing the seed over HPKE to an ephemeral X25519
key inside the repository operator's process. That does **not** meet C2.

- X25519 in HPKE is a KEM key, not a digital-signature key. A recovery protocol cannot
  ask that key to "sign a challenge". It needs a separately bound signature key or a
  decryption/exporter-based proof. [RFC 9180](https://www.rfc-editor.org/rfc/rfc9180.html)
  also states that HPKE itself provides no replay prevention.
- More importantly, after any operator-controlled process decrypts the master seed, the
  operator can copy process memory, instrument the binary or run the derivation more than
  once. A unique release row proves one recorded recipient, not one scientific execution.
  Non-persistence by convention cannot establish a hostile-operator security property.

The release-to-local-runner construction is therefore retained only as a rejected
alternative. It can protect transport confidentiality but cannot close V6R-BLK-02.

## Selected design

Use an independently administered **execution authority**, not seed delivery to the
repository operator. The parties are approver `A`, custodian `C`, witnesses `W1..Wn`
(`n >= 3`, quorum `q >= 2`), execution authority `E`, and repository operator `O`.
`A`, `C`, `E`, and the witness domains must be administratively separate from `O`.

1. **The master seed never enters an operator-controlled process.** `O` submits the
   frozen campaign identity and receives status plus the final committed audit envelope,
   never seed bytes, match seeds or a reusable derivation capability.

2. **Execution occurs under an independently controlled boundary.** The minimum honest
   version is a separately administered executor whose operators accept responsibility
   for one execution. The stronger version uses a remotely attested confidential-compute
   workload. That workload generates distinct ephemeral X25519 HPKE and Ed25519 challenge
   keys; attestation binds both keys, the frozen executable measurement, configuration and
   campaign digest. `C` releases the seed only to that attested measurement. Remote
   attestation changes the trust boundary but does not eliminate hardware, firmware or
   side-channel risk.

3. **The singleton is a server-side transaction on campaign epoch.** One serializable
   compare-and-set performs `open -> executing`, inserts exactly one execution lease under
   `UNIQUE(campaign_digest, campaign_epoch)`, stores canonical evidence and appends the
   witnessed log leaf. Distinct requests, nonces, output paths, keys and machines collide
   on that identity. A new epoch requires new independent approval; it is never inferred
   from retry.

4. **The seed release and job identity are inseparable.** The ciphertext is bound as
   authenticated data to the campaign, epoch, lease, executor measurement and both
   ephemeral keys. Possession recovery uses the separately attested Ed25519 key and can
   return only the byte-identical ciphertext for the same execution job. It cannot create
   a second job or change the recipient measurement.

5. **Crash ambiguity burns rather than silently reruns.** If `E` may have decrypted the
   seed but cannot prove completion of the same attested job, `C` records `burned` and no
   replacement execution is authorized. Resumption is allowed only if the selected
   confidential-compute platform can attest restoration of the same sealed job state;
   otherwise retry means a new independently approved epoch.

6. **Commit precedes disclosure.** `E` assembles the typed scientific payload internally,
   commits its digest through `C`, attaches the signed/witnessed terminal proof, and only
   then releases the canonical proof-bearing envelope. `O` may publish a local replica but
   never creates authority.

7. **Split views are detected outside the custodian.** `E` fetches heads directly from at
   least `q` witnesses over independent DNS and TLS and requires agreement with `C`.
   Witnesses refuse non-forward heads, gossip and archive every checkpoint they cosign.

8. **The trust anchor is frozen and countersigned.** An additive v6 fixture pins `A`, `C`,
   `E` and witness keys, quorum, endpoints and TLS SPKI digests, genesis checkpoint,
   campaign epoch, lease bounds, canonical encoding, execution measurement/attestation
   policy, HPKE and signature suites, and policy text. Every independent party signs the
   fixture digest. `TrustedCustodyPolicy::frozen_v6()` becomes the sole public production
   constructor; the generic constructor remains test-only.

## Why this path

- A second nonce field cannot create campaign-global single-use; only a compare-and-set
  on one complete campaign identity can.
- A type that is not `Clone` constrains one process's use of one value and says nothing
  about a second process starting from the same bytes.
- A local lockfile, ledger or marker directory is owned by the adversary. Repository-local
  self-custody is invalid by definition, and v5 was refused for exactly this.
- Internal consistency within a caller-chosen key set is not independence.
- If a bearer receipt is sufficient to obtain the seed, it replays. Sealing to a key only
  narrows who can decrypt; preventing repeat execution additionally requires an execution
  boundary the repository operator does not control.

## Explicit limitations

- **The custodian and execution authority remain trusted for the one-run property.** A
  compromised custodian can release twice; a compromised non-confidential executor can
  copy the seed. A TEE narrows the executor trust assumption but introduces hardware,
  firmware, attestation-service and side-channel assumptions. Practical TEE failures such
  as [Foreshadow](https://www.usenix.org/conference/usenixsecurity18/presentation/bulck)
  prohibit treating attestation as mathematical proof.
- Quorum-wide collusion between the custodian and every witness stays outside the
  protocol's detectable view, exactly as C3 already states.
- The attested one-job release and burn-on-ambiguity protocol is this audit's own
  construction. The screened prior art supports transparency logs, witness cosigning,
  split-view gossip, durable authorization state and confidential execution shapes;
  **no cited paper proves exactly-once scientific execution**, and none validates RataHQ's
  algorithm, experimental design, protocol or eventual result.
- None of this makes a scientific result valid. It makes a custody claim auditable. The
  frozen interpretation manifest's prohibitions remain in force and unaffected.

## Screened evidence

Prior-art support is separated from this audit's inference throughout. These records
support the mechanism *shapes* only.

1. Cong Yue et al., "GlassDB: An Efficient Verifiable Ledger Database System Through
   Transparency," arXiv:2207.00944, 2023. <https://arxiv.org/abs/2207.00944>. Evidence
   level: system design and experimental evaluation. Relevant result: append-only history
   stays verifiable under a partly-untrusted maintainer, while transactional state still
   needs an explicit concurrency mechanism. Limitation: says nothing about whether any
   particular external deployment suits RataHQ. Already screened in the v6 custody research
   card; retained here because it is what separates the log from the compare-and-set.
2. Ewa Syta, Iulia Tamas, Dylan Visher, David Isaac Wolinsky, Philipp Jovanovic, Linus
   Gasser, Nicolas Gailly, Ismail Khoffi and Bryan Ford, "Keeping Authorities 'Honest or
   Bust' with Decentralized Witness Cosigning," arXiv:1503.08768, 2015 (revised 2016).
   <https://arxiv.org/abs/1503.08768>. Evidence level: protocol design with evaluation.
   Relevant result: requiring a diverse witness group to validate and publicly log every
   authoritative statement before a client accepts it forces an attacker to risk detection.
   Limitation: depends on some witnesses remaining uncompromised.
3. Rasmus Dahlberg, Tobias Pulls, Jonathan Vestin, Toke Høiland-Jørgensen and Andreas
   Kassler, "Aggregation-Based Certificate Transparency Gossip," arXiv:1806.08817, 2018
   (revised 2019). <https://arxiv.org/abs/1806.08817>. Evidence level: mechanism design
   with a measurement study. Relevant result: gossip between independent observers gives
   significant protection against split-viewing a transparency log. Limitations, which
   transfer directly: a realistic rather than universal threat model, effectiveness scaling
   with the number of independent observers, and no solution to the underlying trust problem.
4. Jinghan Xu, Longze Fan, Zeyuan Wang, Xinjin Li and Hankai Liu, "Beyond Single-Use
   Tokens: Durable Authorization State for Replay-Resistant LLM Agent Actions,"
   arXiv:2608.01710, 2026. <https://arxiv.org/abs/2608.01710>. Evidence level: system design.
   Relevant result: token identifiers alone cannot prevent semantic replay under retry and
   crash recovery; the repair is monotonic durable authorization state plus an idempotent
   sink, and a ledger without sink idempotency does not bound external effects. Limitation:
   does not cover releasing a secret exactly once, which is the part this design infers.
5. Dariia Porechna, "Threshold Authorization Without Threshold Signatures:
   Signature-Agnostic MPC Custody," arXiv:2607.08226, 2026.
   <https://arxiv.org/abs/2607.08226>. Evidence level: protocol design. Relevant result:
   member authentication can be separated from quorum authorization with the authorizing
   gate held in a vault module or HSM guarding master keys. Cited only as the deferred
   upgrade path if one custodian is judged too much trust; it multiplies the number of
   organizations that must exist before anything can run.
6. Richard Barnes et al., "Hybrid Public Key Encryption," RFC 9180, 2022.
   <https://www.rfc-editor.org/rfc/rfc9180.html>. Evidence level: cryptographic standard.
   Relevant result: HPKE encrypts to a KEM recipient and can export response keying
   material, but explicitly does not provide application replay prevention. Limitation:
   transport secrecy and key possession do not constrain how often decrypted plaintext is
   used by a recipient-controlled process.
7. Kai Huang et al., "SecFL: Confidential Federated Learning using TEEs,"
   arXiv:2110.00981, 2021. <https://arxiv.org/abs/2110.00981>. Evidence level: system
   design. Relevant result: remote attestation can bind confidential computation to an
   isolated workload before secrets are provisioned. Limitation: federated learning is not
   this experiment, and the design inherits its TEE trust assumptions.
8. Jo Van Bulck et al., "Foreshadow: Extracting the Keys to the Intel SGX Kingdom with
   Transient Out-of-Order Execution," USENIX Security 2018.
   <https://www.usenix.org/conference/usenixsecurity18/presentation/bulck>. Evidence level:
   demonstrated attack. Relevant result: practical microarchitectural attacks have broken
   TEE confidentiality and attestation assumptions. Limitation: this attacks SGX-era
   implementations, not every present or future confidential-compute platform.

## Repository changes this design requires

Named symbols, for the implementer. None of these were made by this audit.

- `successor_v6_custody.rs`: demote `TrustedCustodyPolicy::new` to test-only and add
  `frozen_v6()`; make `CheckpointTracker::bootstrap` crate-private and pin the expected
  genesis digest; **remove `verify_claim` from the public API**; add `Open` to
  `CustodyState`; add `executor_measurement_sha256`, distinct HPKE/signature key digests,
  `seed_release_sha256` and `lease_id_sha256` to `CustodyReceiptClaims`; add
  `campaign_epoch` to `CampaignLineage`; require the sequence-0 open leaf in
  `verify_committed_history`.
- `successor_world.rs`: demote `TrackedSeedPlan::verify_runtime_secret` to crate-private;
  retarget `generate_authorized_heldout_world` (line 836) from the v5 `ActiveHeldOutSession`
  to an execution-authority-only session; add a live v6 variant to
  `RuntimeWorldProvenance`. No public API may accept master-seed bytes.
- `successor_v6_audit.rs`: add a crate-private `PreparedV6AuditPayload::assemble` callable
  only from the owning v6 run module. This type currently has **no constructor at all**,
  which is the whole cause of P3.
- `successor_v6_publication.rs`: widen `IndependentCustodianClient` from commit-only to the
  custody/job operations plus direct witness fetch; make `commit_prepared_payload` callable
  only within the independent executor's owning transaction; give `PendingCommit` a burn
  path. The repository operator receives only terminal evidence and the canonical envelope.
- New: `replacement_preregistration_v6.rs` with the frozen anchor and the single public
  submission entry point, `successor_v6_execution.rs`, `successor_v6_run.rs`, and the v6
  fixture. Provider-specific attestation verification stays behind one narrow adapter.

## Blockers that no repository change can clear

1. A second organization willing to be the approver and hold its own key.
2. A third organization willing to run custody, operate an HSM and hold the seed.
3. **A new master seed generated inside that custodian's HSM.** Any seed that has ever
   existed as a plaintext file on the operator's machine is disqualified for one-time
   custody, because no one can prove no copy was taken.
4. An independent execution authority, or a selected confidential-compute provider and a
   separately administered executor, that the repository operator cannot inspect or replay.
5. Three witnesses in three administrative domains, with checkpoint retention commitments
   that outlive the experiment.
6. A recorded key ceremony with per-organization attestation of independence.
7. A fresh isolated exact-target review by someone who is neither the operator nor an
   author of the code.

If none of these can be obtained, the correct engineering outcome is to say so and stop,
not to build a more elaborate simulation of independence inside the repository. A
well-designed protocol run by one party against itself is still one party.

## First implementation step and verification plan

First select and document the independent execution boundary. Then land a provider-neutral
`successor_v6_execution.rs` containing bounded attestation, distinct HPKE/signature public
keys, execution-job identity and terminal-status types, while exposing no plaintext seed.
In the same change demote `TrustedCustodyPolicy::new` and
`TrackedSeedPlan::verify_runtime_secret` to crate-private and remove `verify_claim` from the
public API. This turns missing independence into a compile-time/runtime refusal and creates
no authority, key, receipt or result.

Verification must include: anchor countersignature and mutation refusal; alternate
verdict, blocker-count and lineage refusal; two claims differing in nonce, output path and
executor identity with exactly one success; concurrent claims yielding exactly one job row;
**replay of the stored genesis, claim receipt and claim checkpoint into a fresh tracker
refusing**; stale status-attestation refusal; mismatched measurement, wrong-key and
mutated-AAD seal-open failure; distinct KEM/signature-key enforcement; possession-gated and
exhausted same-job redelivery refusal; sibling-fork, rollback, duplicate-witness
and sub-quorum refusal; custodian-stale-head versus direct-witness-head refusal; idempotent
commit recovery and conflicting-digest refusal; commit-versus-reaper race determinism;
backwards-clock refusal under the monotonic deadline; post-expiry audit verifiability;
cap+1 bounded decoding; a `trybuild` suite proving no operator-facing public path constructs
a policy from caller input or accepts a seed string; and refusal before seed provisioning
when custody, witnesses, attestation or the independent executor is unreachable. Until the
external identities and an approving receipt exist, the only valid runtime outcome remains
refusal.
