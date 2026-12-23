---
type: Decision Record
title: First-party engine algorithm register
description: The decided algorithm set for a first-party trust engine, each entry backed by a closed experiment ledger, with the accepted limitations and the two decisions that remain deliberately open.
tags:
  - trust
  - standing
  - first-party
  - decision
  - experiment
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# First-party engine algorithm register

> **2026-11-10.** The paragraph "The propagation rule (decided 2026-08-30): no propagation" under *Decided by the operator* is superseded by the [live trust risk acceptance](live-trust-risk-acceptance-2026-11-10.md), the new written risk-acceptance record that paragraph requires. Its "the engine ships no propagation rule" no longer holds: the engine's `trust` module computes [evidence-flow trust](evidence-flow-trust.md), served live under governed releases. The decided algorithms and accepted limitations above that paragraph are unchanged.

> **2026-12-24. Superseded.** The five algorithms below (roster disposition, evidence admission, pipeline, attribution, revocation) have been deleted from the engine: no service route used them. [Evidence-flow trust](evidence-flow-trust.md) is the engine's trust computation, and the tenant's signed continuity roster decides common control. This page stays as the record of what was decided and why.

## Decision

The research phase for a first-party ("Level A") engine is closed. The engine
serves one operator running the system over its own population, with the
operator's identity system as the sole control authority. Each algorithm below
is decided, executable, and backed by a closed gate ledger with mutation
evidence. Building may start from these decisions; nothing else is decided.

## The decided algorithms

**Control disposition from a first-party roster.** The operator supplies a
complete roster mapping each subject to the operator's principal for its
controller. No entry is `UnknownOrUnavailable` and the run refuses; a
controller holding one subject is `KnownIndependent`; a controller holding
several shares one governed `common-control` budget while every subject keeps
its own influence principal. Evidence: `gates/standing-anchor-assurance/leaf-first-party-control-roster.md` (8/8).

**Evidence admission for third-party assertions.** Where control facts arrive
as receipts rather than a roster, admission derives the disposition from
verified receipts under an explicit authority policy: refuse a zero threshold,
refuse self-assertion and unauthorized issuers, bind subject, epoch and scope
exactly, collapse replay by content-derived digest, count configured authority
groups rather than issuers, treat conflict as `ProvisionalOrContested`, and
accept a single admissible common-control assertion. Evidence:
`gates/standing-anchor-assurance/leaf-control-evidence-admission.md` (9/9).

**Pipeline.** Snapshot to manifest to oracle as one deterministic chain.
Identical duplicates collapse; conflicting duplicates refuse; support requires
a strict affirmative majority, so a tie is not support; exclusion happens in
the adapter and is counted, because the oracle refuses ineligible edges;
display-only metadata is outside the mechanism digest and provably cannot move
manifest bytes, digest or output. Evidence:
`gates/standing-anchor-assurance/leaf-consumer-pipeline-attribution.md` (P1-P3).

**Attribution.** Every score decomposes exactly into per-anchor-group
contributions by summing the oracle's own terminal trace atoms. Conservation
is exact, every contribution carries complete hop receipts (source, control
disposition, budget key, epochs, dependency), and an insider anchor's
injection is read directly from the artifact rather than inferred. Evidence:
the same ledger (P4-P5).

**Revocation.** Revoking an anchor removes its influence with no residue: the
revoked run is digest-identical to a world that never designated the anchor.
Because anchor weights are normalized to sum one, revocation redistributes the
revoked share to survivors at exactly the normalization ratio. Evidence: the
same ledger (P6-P7).

## Accepted limitations, stated for the consumer

- Absolute scores are not comparable across revocation events: an untouched
  subject's value moves when an unrelated anchor is revoked. The remedy is to
  report anchor-relative scores (each group's contribution divided by its
  normalized restart weight), which are measured exactly revocation-invariant
  even under binding clips, because clipping acts on the operator rather than
  on per-anchor mass. Absolute values remain non-comparable; the
  anchor-relative vector is the consumer-facing stable score.
- The roster answers who controls a subject, never whether that controller is
  adversarial. A correctly declared single insider injects bounded, exactly
  attributable influence (`1/16` in the pinned fixture), identical with or
  without the roster.
- Configured authority groups, and roster completeness and truthfulness, are
  operator inputs. Nothing in the engine verifies them; hidden collusion and
  alias self-assertion are preserved as executable indistinguishable
  counterexamples.

## Decided by the operator

- **The propagation rule (decided 2026-08-30): no propagation.** The rejected
  pilot rule `captured-anchor gain must equal 0` stands. First-party control
  knowledge bounds the gain and makes it exactly attributable but cannot zero
  it, and the operator has decided to retain direct evidence/no propagation
  rather than accept bounded attributable insider injection. The decision is
  reversible only by a new written risk-acceptance record; until one exists,
  the engine ships no propagation rule and the readiness ledger carries the
  matching operator-approved applicability exception (expiry 2027-08-30 or
  propagation/rating launch, whichever first).

## Deliberately open
- **The production doors.** Non-synthetic input (`LawfulReplay`), any mode
  other than `InternalExperiment`, and `production_authorized` remain closed
  in the oracle. Opening them is engineering governed by the root ledgers, not
  research, and none of the experiments above weakens them.
