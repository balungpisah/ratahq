---
type: Prior Art
title: Standing successor v4 authority and provenance research
description: Bounded evidence for signed expiring capabilities, nonce replay defense, pipeline provenance and exact-artifact recomputation used in the v4 repair.
tags:
  - trust
  - standing
  - authorization
  - provenance
  - reproducibility
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: prior_art_supported
---

# Standing successor v4 authority and provenance research

## Search and read boundary

On 2026-08-28, four bounded web searches targeted arXiv capability authorization, nonce replay prevention, reproducible experiment commitments and pipeline provenance. Three sources were selected and read in isolation: one full-text/PDF search surface and two abstract pages. Current Rust implementation details were checked against primary library/platform documentation. This is a design search, not a systematic review.

| Source | Read level | Source-supported contribution | Does not establish |
| --- | --- | --- | --- |
| [Diskin et al., Distributed Deep Learning in Open Collaborations, arXiv:2106.10207v2](https://arxiv.org/abs/2106.10207) | full-text excerpt plus abstract | Their collaboration access design uses authorization-server signatures, expiration, request time and unique nonces with replay rejection. | It does not validate RataHQ's issuer, filesystem ledger, experiment protocol or trust model. |
| [Johnson et al., Pipeline Provenance for Analysis, Evaluation, Trust or Reproducibility, arXiv:2404.14378v1](https://arxiv.org/abs/2404.14378) | abstract-only | Capturing processing provenance supports reproducibility and trust in automated pipelines. | It does not specify cryptographic authorization or prove that hashes alone authenticate RataHQ rows. |
| [Lamb and Zacchiroli, Reproducible Builds: Increasing the Integrity of Software Supply Chains, arXiv:2104.06020v1](https://arxiv.org/abs/2104.06020) | abstract-only | Exact version designation and bit-for-bit reproducibility can relate generated artifacts back to reviewed source. | It does not prove empirical validity or replace recomputation of RataHQ metrics from bound inputs. |
| [ed25519-dalek 3 documentation](https://docs.rs/ed25519-dalek/latest/ed25519_dalek/) | API documentation | Public verification keys can verify signatures while signing keys remain external; byte serialization is supported. | Library correctness does not establish issuer governance or key custody independence. |
| [Rust `OpenOptions::create_new`](https://doc.rust-lang.org/std/fs/struct.OpenOptions.html) | standard-library documentation | `create_new(true)` gives an atomic create-if-absent primitive suitable for a local nonce-consumption marker. | Creation alone does not guarantee durability; file and parent directory synchronization are still required. |

## Selected v4 path

The selected path is a RataHQ synthesis:

1. freeze one Ed25519 verification key and one canonical signed-message domain in the v4 fixture;
2. sign exact fixture, implementation, reviewed target/report, canonical held-out cell-set digest, nonce and expiration;
3. verify with system time, never caller-supplied time;
4. atomically create and synchronize a nonce marker before opening the seed file;
5. return a noncloneable/nonserializable consumed permit required by every held-out world, mechanism, calibration and report entry point;
6. carry validated worlds alongside executions and deterministically recompute rows, calibration, metrics and report bytes; and
7. validate a serialized report only against those exact world-bearing inputs.

This synthesis directly targets V3R-BLK-01 through V3R-BLK-05. It is not claimed to be a generally secure distributed authorization service. The local ledger protects against accidental/replayed execution within the defined host and filesystem assumptions; it does not survive a malicious privileged operator who can roll back storage or extract the signing key.

## Rejected alternatives

- **Unsigned JSON plus hashes:** rejected because a caller can forge every field and recompute every hash.
- **Top-level refusal only:** rejected because lower-level public functions remain bypasses.
- **Caller-supplied time:** rejected because replay can select an earlier in-window timestamp.
- **Check-then-create nonce files:** rejected because concurrent callers race; the create-if-absent operation must be atomic.
- **Self-hashed execution/report validation:** rejected because internal consistency is not provenance; validity must be recomputed from bound worlds and rows.
- **Zero-knowledge compilation/provenance:** screened but rejected as disproportionate to this local synthetic experiment; reproducible source-bound recomputation is the smaller seam.

## First implementation and verification step

Implement the authority module and tests first, using a synthetic test key and Development-only seam probes. Prove signature substitution, stale/future time, wrong target/report/cell set, replay, concurrent consume, ledger cap and every unguarded held-out entry refuse. Only after that boundary closes may world-bearing recomputation and v4 preregistration be frozen. The real seed and any held-out coordinate remain outside every test.
