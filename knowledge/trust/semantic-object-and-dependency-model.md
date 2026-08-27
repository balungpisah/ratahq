---
type: Model
title: Semantic object and dependency model
description: Distinct semantic objects and dependency identities keep occurrences, evidence, authority, policy, and derived conclusions from inheriting one another's meaning or multiplying through copies.
tags:
  - trust
  - semantics
  - dependency
  - lifecycle
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Semantic object and dependency model

RataHQ's knowledge foundation distinguishes what happened, what a source perceived, what an actor asserted, what was preserved, what an authority issued, and what an interpreter later concluded. One record may contain several of these facets, but each facet keeps a distinct semantic identity and dependency role. A storage envelope, signature, export, or graph representation never changes one object class into another.

## Object classes

| Object class | Semantic role | May directly depend on | Lifecycle boundary |
| --- | --- | --- | --- |
| **Event** | A bounded occurrence or state change in the world or a system. An event reference identifies the occurrence; it is not itself proof that the event happened as described. | Earlier events or declared conditions when causally relevant. | A later correction can repair the Event reference or attribution, but an issuer cannot revoke the historical occurrence. |
| **Observation** | What a named observer perceived inside a declared observation boundary, at a time, under known attribution and access limits. | Event references, sensor or app context, and observation conditions. | Correction can change the observation record; source compromise can suspend its eligibility; neither action silently edits the event. |
| **Claim** | A proposition asserted by a claimant about a subject, event, state, or relationship for a scope and purpose. | Observations, artifacts, testimony, other claims, or no external support when honestly labeled self-declaration. | Withdrawal changes the claimant's present endorsement; correction or supersession changes the effective proposition; dispute qualifies rather than automatically negates it. |
| **Artifact** | A preserved work product, record, document, dataset, or other inspectable item. Possession and integrity do not establish authorship, meaning, quality, or truth. | Events and production context where known. | Replacement or deletion changes availability; it does not by itself revoke claims that cited the artifact, which instead become stale, unsupported, or review-required according to their dependency contract. |
| **Credential** | An issuer-controlled package that authenticates one or more scoped claims, their subject, and issuance status. | Packaged claims, issuer authority, identity binding, and referenced evidence. | Credential revocation ends the issuer's current warrant for the package; it does not erase an event, observation, artifact, or independent assessment described within it. |
| **Assessment** | A bounded judgment authored by an accountable interpreter against a named question and method. | Claims, observations, artifacts, credentials, policies, mappings, and other disclosed inputs. | Input or method change makes the assessment stale or review-required; correction or withdrawal belongs to the assessor and does not rewrite its inputs. See [bounded substantive assessment](bounded-substantive-assessment.md). |
| **Trust assertion** | A special Claim that grants, limits, cautions against, or withdraws reliance in a named relationship, domain, purpose, and time. It is not evidence that its conclusion is true merely because it is authenticated. | The asserter's authority, observations, claims, assessments, or an explicitly declared basis. | Withdrawal or revocation removes its current reliance effect within the asserter's authority; the supporting evidence retains its own lifecycle. |
| **Policy event** | A governed adoption, amendment, suspension, exception, or retirement of a rule that controls admission, routing, derivation, disclosure, or explanation. | A mandate, accountable decision process, policy version, and affected scope. | Its effective period changes what derivations are eligible; it does not retroactively make earlier inputs true or false. |
| **Mapping** | A directional, versioned, attributable semantic relation between concepts, with purpose limits and explicit allowed and prohibited uses. | Source and target vocabulary versions, mapping evidence, approver authority, and review state. | Suspension, incompatibility, or replacement closes the affected route and makes dependent outputs stale; it does not alter the source concepts. See [semantic path composition](../ontology/semantic-path-composition.md). |
| **Derivation** | A reproducible output whose acyclic phase lineage records precommitted selection authority, realized eligibility, precommitted execution authority, and the observed run under a declared method, policy set, and time boundary. | Any eligible objects above plus the exact selection, included/excluded/gap, method and other dependency identities and versions used. | A changed material dependency invalidates the affected phase and creates a new four-phase derivation or an unavailable result; it never silently overwrites the old output. |

The generic term **evidence** describes an object's authorized use in support of a question. It is a role, not an additional object class: an Observation, Artifact, Claim, or Credential becomes evidence only for the interpretation that cites it and only within that object's authority and limits.

## Identity and dependency direction

Every semantic object has an identity stable enough to distinguish the object from its encodings and copies. A dependency points from a dependent object to the exact upstream object and version whose meaning it uses. The dependency records its role—such as observes, supports, contradicts, packages, interprets, governs, maps, or derives—and whether the upstream object is material to eligibility, conclusion, uncertainty, or explanation.

Semantic identity is not file identity. Copying one Observation into two exports, wrapping one Claim in several Credentials, or quoting one Artifact in several Assessments does not create independent evidence. Consumers group those paths by canonical upstream dependency identity and controlling source before reasoning about corroboration. Agreement increases independence only when separately attributable observation or judgment exists; different formats and signatures alone do not.

An object may have several facets without collapsing them. An app record can be an Artifact containing an Observation and a Claim about account attribution. A Credential can package that Claim. A reviewer can author an Assessment of the artifact. Each facet receives its own actor, authority, dependency, uncertainty, and lifecycle state.

## Derivation provenance includes design choices

A Derivation's dependency identity is not limited to serialized runtime inputs. When a policy forbids one output from shaping another, its versioned **design-selection lineage** begins before candidate generation and is itself sealed before substantive protected eligibility selection. The immutable `EligibilitySelectionSpecification` references that precommitment and fixes candidate families/universe, selection objectives, evaluation data, comparisons and tuning bounds, stopping/tie-break rules, material manual-choice rules, actor exposure, approval and precommitment timing. The immutable `EligibilitySnapshotRecord` then records the realized eligible/excluded dependency identities, gaps and observed revisions/watermarks. Only afterward does an immutable `DerivationSpecification` freeze the exact snapshot, method/configuration/randomness before graph/output execution, followed by a separately immutable `DerivationRunRecord` recording what was executed and produced. This four-phase lineage is a provenance facet of the Derivation and its governing Policy events, not an eleventh evidence class and not a claim about the subject.

For the specialized Common boundary, [Common independence and design-selection lineage](common-independence-and-design-lineage.md) treats relevant Common information as a causal dependency when it influenced candidate generation, method or configuration choice, validation criteria, stopping, or approval—even if no Common artifact remains at runtime. Removing a runtime file cannot remove a completed design dependency. Conversely, shared independently public source objects or coincidentally equal results do not create dependency when a precommitted Common-blind lineage establishes independent selection.

Every independence claim therefore states both its runtime dependency counterfactual and its development/selection counterfactual. A missing, materially exposed, indeterminate, or post-candidate-observation precommitment makes selection unavailable before a usable snapshot can exist. Later discovery of design dependence invalidates the selection specification, its snapshot, every linked derivation specification/run/result and dependent publication: suspend the version, preserve audit and contest, notify authorized recipients as required, and create a genuinely new four-phase derivation under independent authority.

## Lifecycle propagation

Lifecycle effects travel only through declared dependencies and never by semantic contagion:

1. An upstream lifecycle event first changes that object's effective state within the event's authority and scope.
2. A dependent object is then classified as unaffected, qualified, stale, suspended, unavailable, or requiring re-derivation according to the dependency role.
3. The dependent object's author remains responsible for correction or replacement; RataHQ does not rewrite their conclusion on their behalf.
4. A derivation using a materially changed dependency is superseded by a new derivation or marked unavailable. Historical outputs remain addressable only as retention and authorization allow.
5. Notice and contest follow the affected object's own policy. One issuer's revocation cannot revoke another observer's record, while a shared compromised dependency can qualify many downstream objects at once.

Examples make the boundary concrete. Revoking a Credential can invalidate the credential's issuance status while leaving a separately witnessed Event intact. Correcting an Observation can make all Assessments that materially used it stale without declaring those assessors dishonest. Suspending a Mapping closes each dependent semantic route and requires affected Derivations to be reconsidered. Retiring a Policy event ends future authority but does not transform formerly authorized decisions into source facts.

## Graph projection rule

The [typed trust graph](typed-trust-graph.md) may represent selected objects and dependencies as nodes or edges, but graph shape is an implementation-facing view, not the semantic source of truth. Eligibility is evaluated from object class, dependency role, source identity, authority, lifecycle, purpose, visibility, and semantic path. A method may omit representational detail only when its manifest proves that the omitted distinction cannot change eligibility, independence, conclusion, uncertainty, contest, or lifecycle behavior.

This model selects no schema language, database, event protocol, credential format, identifier technology, or implementation language.
