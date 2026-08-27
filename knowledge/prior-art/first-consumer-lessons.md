---
type: Experience Report
title: First-consumer lessons
description: Eight integration collisions become either enduring conceptual laws or explicitly deferred implementation lessons without promoting Grid's remedies into a specification.
tags:
  - prior-art
  - consumer-experience
  - contracts
  - operability
status: stable
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: consumer_testimony
---

# First-consumer lessons

The [source report](../references/grid-first-consumer.txt) is preserved verbatim. This concept interprets it for RataHQ. “Observation” below means an event the verifier directly reported, not an independently reproduced result. “Interpretation” is the verifier's diagnosis. “Disposition” is RataHQ's present decision.

## The eight collision groups

| Group | Direct observation in the testimony | Verifier interpretation or proposed remedy | RataHQ disposition |
| --- | --- | --- | --- |
| 1. Refusal detail | Validation arrived one error at a time; a terminal `statement_rejected` hid its cause from the wire, CLI, and log. | Return all safe shape errors, document deliberately opaque policy refusals, and retain the true cause in operator logs. | **Conceptual law:** refusals must be stable, actionable at the caller's permitted level, explicit about deliberate opacity, and diagnosable by authorized operators. Exact error schema and disclosure policy are deferred to implementation design. |
| 2. Truthful contract | The served schema flattened record kinds into nullable fields while requiredness lived in Rust types. | Publish a discriminated union so the contract alone describes each kind. | **Conceptual law:** the public contract, not source code, is authoritative about accepted shapes and constraints. OpenAPI and `oneOf` are deferred mechanisms. |
| 3. One vocabulary | HTTP and CLI required different spellings for one authority kind. | Pin one spelling across every interface. | **Conceptual law:** one public concept has one canonical public name and meaning across surfaces. Serialization conventions remain deferred. |
| 4. Executable coverage | Only a human-key expert-voucher pair had a working example; the attempted app-key participation pair could not be staged. | Exercise every record-kind × authority-kind pair in CI or document it as forbidden with a reason. | **Deferred implementation lesson:** every supported compatibility combination needs executable proof; every unsupported combination needs a documented policy decision. The final kind and authority matrices are not yet selected. |
| 5. Credential lifecycle | An expired bearer was self-identifying, but recovery required re-minting fixtures and restarting a service whose tokens loaded at boot. | Preserve the typed expiry refusal, show expiry beside minted credentials, and rotate credentials without restart. | **Conceptual law:** credential state and expiry must be legible and recoverable without silent death. Token format, rotation protocol, and reload mechanism are deferred. |
| 6. Sandbox seeding | One admitted person required a CLI source build, an external signer, and a long demo script. | Offer one API-only command that seeds multiple admitted people across both authority kinds. | **Deferred implementation lesson:** a clean-environment consumer journey must be short, documented, deterministic, and independent of private build knowledge. Command shape and fixture architecture remain open. |
| 7. Honesty gaps | Auth errors lacked request IDs; the contract endpoint required auth; required bindings existed only in code. | Correlate every response, make the contract retrievable before auth, and include all bindings in it. | **Conceptual law:** consumer-visible behavior and prerequisites must be inspectable and correlatable, including failure paths. Endpoint exposure and observability technology are deferred. |
| 8. Missing hinges | The tested version lacked correction and per-domain projection, while sealed inventory, root rotation, and batch activation had no usable ceremony. | Decide correction, rotation, projection, and activation semantics before genesis rather than retrofitting them. | **Conceptual law:** every durable surface must declare how correction, supersession, projection, authority change, and operational activation work—or explicitly declare and justify immutability. Concrete ceremonies are deferred. |

All eight groups therefore survive the rebuild: groups 1, 2, 3, 5, 7, and 8 establish conceptual laws, while groups 4 and 6 are explicitly deferred implementation lessons. Mechanism details are also deferred wherever a conceptual-law row proposes a particular API or operational form. None silently becomes a fixed endpoint or stack choice.

## The five verified-good groups

The verifier also identified five properties worth preserving:

1. canonical signing made the committed meaning externally knowable;
2. byte-identical retry made ambiguous outcomes converge on the original receipt;
3. stable typed refusals supported honest consumer state machines on an append-only history;
4. deterministic fixtures made development runs reproducible;
5. distinct signals, capture-only writes, read-time standing, refusal of self-signals, and a closed ladder carried product meaning.

RataHQ does not accept that bundle wholesale. Canonical committed meaning, idempotent convergence, stable refusal semantics, deterministic development journeys, distinct evidence classes, and derivation rather than mutable self-awarded standing are retained as properties. The exact two-round-trip ceremony, ledger, fixture tooling, self-signal policy, standing formula, and ladder are reopened or deferred in the [inheritance register](inheritance-register.md).

## Stranger acceptance principle

The report's acceptance test becomes a principle, not a literal frozen scenario: a consumer with only the public contract, legitimate authority, and documented setup path must be able to exercise every supported evidence path and understand every refusal to the extent policy permits. No consumer should need unpublished source knowledge or the original author's help to discover the system's real contract.
