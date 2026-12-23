---
type: Operations Model
title: Standing successor v6 external operator handbook
description: Role-by-role instructions for external approver, campaign custodian, executor and witness organizations, naming the exact schemas, signature domains, single-use lifecycle, returned bytes and offline audit-envelope verification.
tags:
  - operations
  - standing
  - successor
  - custody
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Standing successor v6 external operator handbook

> **Historical, 2026-12-24.** The code, fixtures, commands and evidence files this card names were removed from the repository together with the rejected candidate. They remain in git history up to commit `e7e885c`. No command below can be run from a current checkout.

For successor reviewer eligibility, see the [AI technical review policy](standing-successor-ai-review-policy.md). That explicit v7 amendment allows a repository-owner-delegated AI review with disclosed assurance limits. This handbook describes the original v6 wire contracts; the amendment does not relabel AI evidence as an independent v6 signature.

The standing successor v6 protocol splits one falsification campaign across four separately administered roles: an **approver**, a **campaign custodian**, an **executor**, and a set of **checkpoint witnesses**. This card is the implementation handbook for an organization asked to run one of those roles. Everything below is derived from the verification-only surfaces in `experiments/standing-propagation-oracle/src/successor_v6_custody.rs`, `successor_v6_execution.rs`, `successor_v6_trust_anchor.rs`, `successor_v6_audit.rs`, `successor_v6_publication.rs`, `successor_v6_run.rs`, the frozen pins in `replacement_preregistration_v6.rs` plus `fixtures/falsification-pilot-v6.preregistration.json`, and the open/closed evidence rows in `gates/standing-successor-v6/`.

RataHQ's repository deliberately contains no production custodian, no signer, no transport, no local-ledger fallback and no executor. It contains verifiers. An operator therefore implements a service; the repository only decides whether that service's signed output is acceptable.

## What this protocol does not establish

Read this section before the role sections, because several gates are open and an operator must not represent them as closed.

- **Independence is self-asserted.** The countersigned trust-anchor candidate in `successor_v6_trust_anchor.rs` proves only that each declared Ed25519 key signed the same payload digest under its own declared role and organization identifier. Its single administrative-independence status is `UnverifiedSelfAssertion`, and the candidate cannot be converted into a custody policy. Common control between two "independent" organizations is outside what any signature can detect.
- **Execution evidence is unverified at this boundary.** The lease and terminal records in `successor_v6_execution.rs` are parsed as bounded canonical structure only. Attestation evaluation, key custody and terminal authentication belong to a separately administered provider that this crate does not contain and does not verify. The frozen pin records this as `unverified-until-external-provider-authority`.
- **No production authority is created.** The frozen preregistration pins `production_authorized=false`, `candidate_advancement_authorized=false`, disposition `rejected`, `no_propagation_status: retained`, and an exact-target review status of `pending`. A committed campaign is a descriptive synthetic falsification artifact. It selects no propagation method and authorizes no live standing computation.
- **Singleton enforcement is not yet proven.** Gate C2 remains open: the retained witness `stored_claim_evidence_replays_into_two_live_process_capabilities` shows that identical signed claim bytes can initialize fresh internal trackers and mint more than one live in-process capability. The custodian's append-only campaign record — not the verifying library — is what makes a claim single-use.
- **Freshness is relative to the witnesses you are given.** A stale checkpoint supplied consistently by every witness is outside the protocol's detectable view.
- **The published conformance vectors are test material.** `experiments/standing-propagation-oracle/fixtures/standing-successor-v6-conformance-vectors.json` publishes its own private key seeds. It is a conformance target, never a credential.

## Shared cryptographic conventions

Every role uses the same three primitives, and a byte deviation in any of them is a refusal rather than a warning.

- **Canonical JSON.** Each signed object has one canonical encoding: minified UTF-8 JSON, no insignificant whitespace, fields in declaration order, no unknown fields. Parsers re-serialize what they decoded and compare byte-for-byte, so a parse-equivalent but byte-different encoding refuses with `Malformed`. Receipts and approvals also pass a lexical preflight that caps depth (16), entries per container (16), string length (8 KiB) and scalar length (512 bytes) before any typed decoding.
- **Domain-separated Ed25519.** Every signature is `Ed25519(signature_domain_ascii || 0x00 || canonical_claims_json_bytes)`, verified with strict verification. The one exception is the witness cosignature, described under the witness role.
- **SHA-256 lowercase hex.** Every digest field is exactly 64 lowercase hex characters; commits are 40. `0` × 64 is the reserved zero digest used for "no predecessor".

Byte caps: approval 32 KiB, custody receipt 32 KiB, checkpoint evidence 64 KiB, at most 16 witnesses.

## The campaign identity

A campaign is identified by its **campaign digest**: `sha256(canonical approval claims bytes)`. It is not chosen by anyone. It falls out of the approver's signed content, which means the approver alone fixes the campaign identity, and any change to the reviewed lineage produces a different campaign that shares no state with the old one.

The approval binds an eleven-field `CampaignLineage`: `preregistration_fixture_sha256`, `frozen_implementation_commit`, `review_target_commit`, `tracked_review_report_sha256`, `canonical_heldout_cell_set_sha256`, `seed_commitment_sha256`, `match_seed_commitment_manifest_sha256`, `interpretation_manifest_sha256`, `approver_key_sha256`, `custodian_key_sha256`, `witness_policy_sha256`. The last three make the trust topology part of the campaign identity: a different approver key, custodian key, witness set or witness quorum is a different campaign.

`witness_policy_sha256` is `sha256(serde_json::to_vec(&(quorum, sorted_witness_key_sha256_list)))`, where each entry is `sha256(witness_ed25519_public_key_bytes)` and the list is sorted lexicographically.

## Role: approver

**What you administer.** One Ed25519 signing key, held offline, used exactly once per campaign. You publish the corresponding verification key; its `sha256` appears in the lineage as `approver_key_sha256`. You also hold the review report whose digest you are attesting.

**What you sign.** One approval receipt.

- Schema ID: `ratahq.standing-successor-v6.approval.v1` (field `schema_version`)
- Signature domain: `ratahq/standing-successor/v6/review-approval` (field `signature_domain`, and the domain prefix of the signed message)

Claims: `schema_version`, `signature_domain`, `lineage` (the eleven fields above, in that order), `verdict`, `unresolved_blockers`, `unresolved_majors`. The wire object is `{"claims": {...}, "signature_hex": "..."}` with a 128-hex-character detached signature over the canonical claims bytes.

**What is accepted.** Verification refuses unless `verdict` is exactly `APPROVE`, `unresolved_blockers` is `0`, `unresolved_majors` is `0`, the schema and domain strings match verbatim, and the lineage equals the verifier's expected lineage field for field. There is no partial approval, no conditional approval and no approval-with-caveats encoding; a refusal is expressed by not producing an accepted receipt.

**What you return.** The canonical approval-receipt JSON bytes. Downstream, `PreparedV6AuditPayload::assemble` hashes the exact bytes you returned and refuses if they are not byte-identical to the bytes verification consumed, so re-encoding your own receipt before transmission breaks the campaign.

**What you must not do.** Do not sign an approval for a lineage you did not review at the named `review_target_commit`. Do not sign two approvals for one review with different lineages; each is a separate campaign and the custodian will treat them as unrelated. Gate C1 stays open until real independently administered identities are pinned, so an approval today is a mechanism demonstration.

## Role: campaign custodian

You are the load-bearing role. The single-use guarantee is your service's property, not a library invariant.

**What you administer.** One Ed25519 signing key that signs both custody receipts and log checkpoints, and one durable append-only campaign log keyed by campaign digest. Your verification key's `sha256` appears in the lineage as `custodian_key_sha256`. The frozen pin describes your service as an `independently-administered-append-only-campaign-log`.

**The lifecycle and the single-use rule.** The pinned rule is `campaign-global-open-claimed-then-committed-or-burned`:

```
open --claim (sequence 1)--> claimed --commit  (sequence 2)--> committed
                                     \--burn   (sequence 2)--> burned
```

- A campaign digest with no record is `open`.
- Exactly one claim may be recorded. A second claim for the same campaign digest refuses with `AlreadyClaimed` **regardless of the nonce**. The claim nonce is bound into the receipt so the terminal transition can be tied to it; it is not a way to obtain a second claim.
- Exactly one terminal transition may be recorded. Replaying the *identical* terminal request (same state, same envelope digest) must return the previously recorded receipt and checkpoint verbatim — this is what makes an ambiguous commit response recoverable. A *different* terminal request refuses with `RecoveryConflict`.
- A terminal transition requested at or after the claim's `expires_at_unix_seconds` refuses on time.

**What you sign — custody receipts.**

- Schema ID: `ratahq.standing-successor-v6.custody-receipt.v1`
- Signature domain: `ratahq/standing-successor/v6/custody-transition`

Claims, in order: `schema_version`, `signature_domain`, `campaign_digest_sha256`, `approval_receipt_sha256`, `sequence`, `state`, `prior_state_receipt_sha256`, `claim_nonce_sha256`, `envelope_sha256`, `issued_at_unix_seconds`, `expires_at_unix_seconds`. `state` is the string `CLAIMED`, `COMMITTED` or `BURNED`.

For the claim receipt: `sequence` is `1`, `state` is `CLAIMED`, `prior_state_receipt_sha256` is the zero digest, `envelope_sha256` is `null`, and `expires_at_unix_seconds - issued_at_unix_seconds` must be non-zero and within the verifier's `max_claim_seconds`.

For the terminal receipt: `sequence` is `2`, `prior_state_receipt_sha256` is `sha256` of the canonical claim-receipt JSON, `claim_nonce_sha256` and `expires_at_unix_seconds` are copied unchanged from the claim, and `issued_at_unix_seconds` lies at or after the claim's issue time and strictly before its expiry. `COMMITTED` carries a 64-hex `envelope_sha256`; `BURNED` carries `null`. `COMMITTED` without a payload digest, or `BURNED` with one, refuses.

**What you sign — checkpoints.**

- Schema ID: `ratahq.standing-successor-v6.checkpoint.v1`
- Signature domain: `ratahq/standing-successor/v6/log-checkpoint`

Claims, in order: `schema_version`, `signature_domain`, `campaign_digest_sha256`, `tree_size`, `root_sha256`, `prior_checkpoint_sha256`. The log is a hash chain, not a Merkle tree:

- Genesis: `tree_size = 0`, `prior_checkpoint_sha256` = zero digest, and `root_sha256 = sha256("ratahq/standing-successor/v6/log-genesis\0" + campaign_digest_hex)`.
- Each extension: `tree_size` increments by exactly one, `prior_checkpoint_sha256` is `sha256` of the previous canonical **signed-checkpoint object** (the `{"claims":…,"signature_hex":…}` object, excluding the witness array), and `root_sha256 = sha256("ratahq/standing-successor/v6/log-extension\0" + previous_root_hex + "\0" + receipt_digest_hex)` where `receipt_digest_hex` is `sha256` of the canonical receipt JSON just appended.

So a complete campaign has three checkpoints: genesis (size 0), the claim checkpoint (size 1) and the terminal checkpoint (size 2). A stale, forked or rolled-back checkpoint refuses with `CheckpointRefused`.

**What you return.** Two byte strings per transition: the canonical custody-receipt JSON, and the canonical checkpoint-evidence JSON `{"checkpoint": {"claims": {...}, "signature_hex": "..."}, "witness_signatures": [...]}`. You are responsible for collecting witness cosignatures before returning the evidence; an evidence blob below quorum refuses with `WitnessQuorumRefused`.

**What you must not do.** Do not mutate a recorded receipt, re-sign an existing sequence number, or serve a checkpoint whose `tree_size` does not match your durable log. Do not accept a campaign digest you cannot tie to an approval receipt you were given. Gate C4 stays open until an operator-owned fallback is provably absent end to end, so your service failing must be observable as a refusal, never as a local shortcut.

## Role: checkpoint witness

**What you administer.** One Ed25519 signing key. Your verification key's `sha256` is one entry in the sorted list inside `witness_policy_sha256`. A minimum of two witnesses is enforced by the verifier and at least three declared witnesses by the trust-anchor candidate; the default quorum is two. Your key must be distinct from the approver key, the custodian key and every other witness key.

**What you sign.** Not a JSON object. You sign the *ASCII hexadecimal digest string* of the custodian's signed checkpoint:

- Signature domain: `ratahq/standing-successor/v6/checkpoint-witness`
- Message: `"ratahq/standing-successor/v6/checkpoint-witness" || 0x00 || signed_checkpoint_sha256_lowercase_hex_ascii`

where `signed_checkpoint_sha256` is `sha256` over the canonical signed-checkpoint object excluding the witness array. Signing the raw claims bytes instead of the hex digest string is the most likely conformance failure; the published vectors let you detect it immediately.

**What you return.** One entry `{"witness_key_sha256": "...", "signature_hex": "..."}`. `witness_key_sha256` is `sha256` of your 32 verification-key bytes, not of the hex string. The custodian assembles these into `witness_signatures`. A duplicated `witness_key_sha256`, an unknown key, or a failed signature refuses the whole checkpoint with `WitnessQuorumRefused` — a bad cosignature is not skipped.

**What you must not do.** Do not cosign a checkpoint you have not independently retrieved, and do not cosign two different checkpoints at the same `tree_size` for the same campaign. Split-view detection is the reason you exist; the protocol cannot detect a stale view that every witness endorses.

## Role: executor

**What you administer.** An isolated execution environment plus its own key material: an X25519 HPKE public key and a distinct Ed25519 challenge public key. RataHQ parses your lease and terminal records but does not authenticate them.

**What you exchange.** Two bounded canonical records, each 16 KiB maximum, sharing one job identity.

- Lease schema ID: `ratahq.standing-successor-v6.execution-lease.v1`
- Terminal schema ID: `ratahq.standing-successor-v6.execution-terminal.v1`
- Job-identity schema ID: `ratahq.standing-successor-v6.execution-job-identity.v1`
- Job-identity digest domain: `ratahq/standing-successor/v6/execution-job-identity`

The job identity binds, in order: `schema_version`, `campaign_digest_sha256`, `campaign_epoch` (non-zero), `lease_digest_sha256`, `executor_measurement_sha256`, `attestation_format`, `attestation_evidence_sha256`, `hpke_x25519_public_key_hex`, `challenge_ed25519_public_key_hex`, `issued_at_unix_seconds`, `expires_at_unix_seconds`. The two public keys must differ, the interval must be strictly increasing, and `attestation_format` is a lowercase alphanumeric identifier of at most 128 bytes.

`job_identity_sha256` is `sha256(job_identity_digest_domain_ascii || 0x00 || canonical_job_identity_json)` — note this is a digest domain, not a signature domain. Both the lease and the terminal repeat the full job identity and its digest, and the terminal is accepted as belonging to the lease only when both the digest and every identity field match.

The terminal state is exactly one of two shapes: `"committed"` with a 64-hex `scientific_payload_sha256`, or `"burned"` with the field absent. Any other combination refuses.

**What you must not do.** Do not treat a parsed lease as a verified lease. Nothing in this boundary evaluates your attestation, and no repository type asserts that it did.

## The campaign, end to end

The owning path `successor_v6_run::run_claimed_campaign` fixes the order, and the frozen preregistration pins it verbatim:

1. Parse and verify the approval receipt against the trusted policy; this yields the campaign digest.
2. Bootstrap a checkpoint tracker from the genesis checkpoint for that campaign digest.
3. Parse and verify the claim receipt and claim checkpoint; the tracker advances to `tree_size = 1`.
4. Bind every scientific identity from the approved lineage, refusing any lineage that does not name the frozen v6 preregistration fixture digest and implementation baseline.
5. Only now verify the runtime seed against `seed_commitment_sha256`, then check the derived match-seed manifest against `match_seed_commitment_manifest_sha256`.
6. Execute exactly 20 training and 20 held-out cells, then analyze.
7. Recheck claim liveness against fresh wall time and the monotonic deadline, then assemble the prepared payload.
8. Ask the custodian to commit the payload digest, verify the terminal transition, finalize the proof-bearing envelope, and only afterwards write a local replica.

Steps 1–3 precede any seed byte by construction. Step 7 exists because generation is long: a claim that expired mid-run cannot be committed.

**Ambiguous commit.** If the commit call fails ambiguously, the caller holds a `PendingCommit` and retries `recover_commit`. Recovery reverifies the entire history from the approval receipt forward and requires the recorded commit to have occurred inside the original claim interval; it does not need a live claim. This is why custodian idempotency must be exact.

**Local files are never authority.** Publication opens directories with descriptor-relative no-follow operations, stages by exclusive per-process name, hard-links to the final name, verifies device/inode and full bytes, and fsyncs the directory. An existing identical file is a recovery; different bytes are a `Conflict`. The file is a replica of an externally committed envelope.

## Verifying the final audit envelope offline

The envelope schema ID is `ratahq.standing-successor-audit-envelope.v6`, capped at 64 MiB. Anyone can verify it with no seed, no network, no execution capability and no live claim, after the claim window has long expired.

1. **Bounded parse.** `V6AuditEnvelope::parse_bounded` runs a lexical preflight (64 MiB total, depth 64, 2 MiB strings, 25 000 entries per container, 512-byte scalars, 1 000 000 structural tokens), then field-specific predecode caps of 64 KiB per embedded receipt and checkpoint, 32 KiB for the interpretation manifest, and an exact 20-element census for `training_bundles` and `heldout_bundles`, before strict typed decoding with no unknown fields and no trailing data.
2. **Recompute the two digests.** `committed_payload_sha256` is `sha256` of the canonical payload object, which deliberately excludes the commit proof so it is noncircular. `canonical_envelope_sha256` is `sha256` of the whole envelope with that field cleared.
3. **Reverify custody.** `verify_custody` re-parses the six embedded blobs — approval receipt, genesis checkpoint, claim receipt, claim checkpoint, commit receipt, commit checkpoint — and runs `verify_committed_history` against the trusted policy. Current wall time is intentionally irrelevant: the commit must have occurred inside the *signed* claim interval, but the artifact stays auditable forever. It then checks that the recovered authority's campaign digest and committed payload digest match the envelope, that the embedded lineage equals the approved lineage field for field, and that the interpretation manifest is the exact frozen canonical byte sequence.
4. **Recompute the science.** `verify_exact_recomputation` additionally rebuilds every execution, calibration, metric, control, repeat and census value from the committed package and requires byte-identical agreement with the embedded report. No seed is accepted or derived at this step.

A verifier that stops after step 3 has authenticated custody, not results.

## Conformance vectors

`experiments/standing-propagation-oracle/fixtures/standing-successor-v6-conformance-vectors.json` is a golden set for an implementation in any language. It contains, as JSON strings, one valid approval receipt, genesis checkpoint, claim receipt, claim checkpoint, commit receipt and commit checkpoint for a synthetic campaign (claim window 1000–1300, commit at 1100, nonce digest `a` × 64, committed envelope digest `b` × 64), together with the campaign digest, each artifact's `sha256`, and each checkpoint's separate chaining digest. It also publishes the protocol constants, the canonical-encoding and signature-message rules, and the deterministic key seeds `0b` × 32 (approver), `16` × 32 (custodian) and `21`/`2c`/`37` × 32 (witnesses) with their derived public keys.

The unit test `conformance_vectors_fixture_is_byte_exact` in `src/successor_v6_custody.rs` regenerates every artifact and asserts byte equality against the checked-in file, then re-verifies the checked-in bytes through `verify_committed_history`. The fixture cannot drift silently.

Every key in that file is published test material. It is not an approval, a custody authority, an execution authorization or a production credential, and it must not be read as granting any of them.

## Onboarding an organization

An organization joining a campaign publishes a trust-anchor candidate: schema `ratahq.standing-successor-v6.trust-anchor-candidate.v1` over payload schema `ratahq.standing-successor-v6.trust-anchor-candidate-payload.v1`, with payload digest domain `ratahq/standing-successor/v6/trust-anchor-candidate-payload` and proof domain `ratahq/standing-successor/v6/trust-anchor-candidate-proof`. The payload declares a non-zero epoch, ceremony and policy digests, distinct approver, custodian and executor participants, at least three witnesses ordered by organization identifier, and a quorum of at least two. Each participant declares an organization identifier, an HTTPS DNS host and port, a TLS SPKI digest and an Ed25519 verification key; organization identifiers, hosts, SPKI digests and keys must all be pairwise distinct, and weak keys refuse. Every role then signs `proof_domain || 0x00 || payload_sha256 || 0x00 || role || 0x00 || organization_id`, where `role` is one of `approver`, `custodian`, `executor`, `witness`.

A complete candidate proves key possession bound to a declared role and organization. It proves nothing about who actually controls those organizations, and it cannot construct a custody policy. Treat it as the package a genuinely independent set of organizations would later complete under review, alongside a fresh exact-target review that this repository cannot perform on itself.

## Technology-selection boundary

This handbook selects wire formats, signature domains, digest chaining, lifecycle semantics and refusal behavior. It does not select a key-management product, hardware security module, transport, log implementation, witness deployment topology, confidential-computing vendor, attestation format or hosting arrangement, and it does not authorize any propagation, standing computation or production use. Related operational obligations remain governed by the [cryptographic key and secret custody](cryptographic-key-and-secret-custody.md), [audit evidence and accountability](audit-evidence-and-accountability.md) and [method release and live tuning](method-release-and-live-tuning.md) contracts.
