---
type: Lifecycle Model
title: Projection lifecycle delivery
description: Projection modes and delivery states make freshness, acknowledgement, notice failure, downstream delegation, and stale-use liability explicit.
tags:
  - trust
  - lifecycle
  - delivery
status: draft
normative_stability: mixed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Projection lifecycle delivery

A lifecycle signal is not lifecycle convergence. RataHQ distinguishes what it emitted, what a recipient acknowledged, and what it can no longer control.

## Projection modes

| Mode | Contract | Permitted use |
| --- | --- | --- |
| **Live subscription** | The recipient reads a current projection through an authenticated channel and receives version changes while authorized. Loss of subscription or failed freshness makes later use stale. | Controlled or consequential reliance only when the reliance proposition's maximum refresh interval is met. |
| **Expiring artifact** | A portable artifact has a short, visible expiry and a required refresh location or procedure. | Use until expiry for the declared purpose; consequential use may require an online freshness check even before expiry after a material incident. |
| **Fixed historical snapshot** | The artifact states its exact ledger, graph, policy, vocabulary, method, and delivery time and receives no promise of automatic update. | Historical inspection for `limited-reversible` purposes only. It is not a current trust result and cannot satisfy a purpose that requires current validity. |
| **Mandatory online freshness check** | A current-status confirmation is required at the moment of use; failure returns unavailable rather than cached-valid. | Required where revocation, safety, or difficult-to-reverse harm makes stale use unacceptable. |

These modes are not visually interchangeable. A screenshot of a live projection becomes an uncontrolled fixed snapshot.

## State machine

A projection can move through:

`generated → delivered → acknowledged → used or transformed/delegated → update due → refreshed`

Material correction, revocation, erasure, mapping change, method change, source compromise, or permission withdrawal can instead produce:

`update due → notice delivered → acknowledged → refreshed, invalidated, or deleted`

Delivery can fail explicitly:

`update due → failed notice or unacknowledged → stale-unconfirmed → access suspended or artifact expired`

The manifest records each observed transition without inventing a transition it cannot see. “Sent” is not “delivered”; “delivered” is not “acknowledged”; “acknowledged” is not “complied.”

## Refresh and failure behavior

The reliance proposition's consequence class and resulting recipient assurance package set maximum age, incident-triggered refresh, acknowledgement deadline, and fail-open or fail-closed behavior. A Consequential package fails closed when freshness cannot be established. Advisory historical use may continue only with an unavoidable stale label and no claim of present validity.

Delegation creates a separately acknowledged downstream delivery. If any necessary recipient becomes unreachable, changes identity, or refuses an update, RataHQ stops future access and records notice failure. It cannot recall an uncontrolled copy, so the accountable recipient remains liable for stale use and downstream acts within its delegation.

## Stale-use liability and remedy

A recipient that uses an expired, invalidated, unacknowledged, or refresh-required projection outside its permitted mode violates the receipt contract. The response follows [recipient assurance and remedy](recipient-assurance-and-remedy.md). RataHQ preserves evidence of versions, delivery attempts, acknowledgement, and declared delegation subject to minimization and lawful retention.

No card may say recipients simply “receive” lifecycle notices without naming delivery and failure states. The [claim lifecycle](../evidence/claim-lifecycle.md) determines when an input changes; this card determines how that change reaches dependent projections and what happens when it does not.
