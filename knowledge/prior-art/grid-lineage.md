---
type: Prior Art
title: Grid lineage
description: Grid is an early, consumer-tested source of prior art whose useful laws inform RataHQ without making its 0.4.0 mechanisms the new specification.
tags:
  - prior-art
  - grid
  - provenance
  - interoperability
status: stable
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: consumer_testimony
---

# Grid lineage

Grid 0.4.0 is prior art and an early iteration, not RataHQ's specification. Its value is unusually concrete: Raya exercised a real write path, and the build verifier recorded where that path held and where a consumer collided with it. The preserved [first-consumer report](../references/grid-first-consumer.txt) is testimony from that integration. It is neither a neutral requirements document nor independent proof of every conclusion it draws.

## What the testimony directly reports

These are direct observations **reported by the verifier**, not facts independently reproduced in this bundle:

- a challenge endpoint returned canonical statement bytes, a nonce, and an expiry, after which the client signed those bytes and submitted an origin presentation;
- retrying the byte-identical record and presentation after an ambiguous commit returned the original receipt through an exact durable lookup;
- expected refusals were stable typed codes rather than server errors;
- seeded development fixtures reproduced the same keys from the same seed;
- the tested domain refused self-signals, stored captured facts, derived standing at read time, and used a closed rung ladder;
- validation exposed problems serially and ultimately collapsed distinct causes into `statement_rejected`, including in the server log;
- the served record contract flattened record kinds into a nullable object, while stricter requirements lived in Rust source;
- public vocabulary differed between the HTTP wire and the CLI;
- the repository demonstrated a human-key expert voucher, but the verifier found no working app-key participation path and observed the same refusal through `gridctl`;
- an expired fixture token required both re-minting and a service restart because tokens loaded at boot;
- admitting one sandbox person required building the CLI, connecting an external signer, and running a long demo script;
- authentication errors lacked request identifiers, the OpenAPI contract required authentication, and some required bindings existed only in code;
- Grid had no correction lifecycle for resolved verification, no per-domain verification projection, and no stated ceremonies for unsealing inventory, rotating authority roots, or activating batches without restart.

The report demonstrates that these collisions occurred in one integration context. It does not establish their frequency across all consumers, the only possible cause, or the unique remedy. Grid's separate domain-pack lineage—including its ESCO-first direction and embedded ISCO-08 hierarchy—is documented in [ESCO and domain routing](esco-grid-lineage.md) because it was not the main subject of the consumer report.

## What the verifier interpreted

The verifier interpreted exact canonical signing, byte-identical retry, typed refusals, deterministic fixtures, and the capture/derive split as sound laws. They further interpreted the observed failures as symptoms of an author-centric interface: Grid's internals knew facts that its contract, diagnostics, and runnable examples did not make legible to a stranger.

Those interpretations are credible design evidence because they arose during end-to-end use, but RataHQ must still test them against its own purpose, evidence model, consent duties, and threat model. In particular, the old closed rung ladder and self-signal rule are mechanisms that need re-evaluation; they do not become laws merely because the integration valued them.

## What the verifier proposed

The report proposes richer shape errors, documented opacity for policy refusals, true internal log variants, discriminated contract unions, one public spelling, executable kind-by-authority examples, live credential rotation, self-describing expiry, one-command API seeding, request identifiers on every response, an unauthenticated contract endpoint, complete binding documentation, and explicit correction, projection, rotation, and activation ceremonies.

These are proposed remedies, not observations. Their intent is retained in [first-consumer lessons](first-consumer-lessons.md); concrete API forms remain deferred until architecture. The [inheritance register](inheritance-register.md) records which Grid ideas RataHQ inherits, reopens, defers, or rejects.

## Lineage boundary

RataHQ may reuse a Grid mechanism only after showing that it serves the [founding laws](../vision/founding-laws.md). A familiar endpoint, Rust type, ladder, signature envelope, or storage rule has no authority by ancestry alone. Conversely, abandoning an implementation does not excuse losing the consumer-tested property it protected.
