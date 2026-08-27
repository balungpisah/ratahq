---
type: Vocabulary
title: Canonical product vocabulary
description: Canonical terms separate durable assertions, derived graph structure, contextual trust outputs, presentation, and use.
tags:
  - vision
  - vocabulary
  - contracts
status: stable
normative_stability: agreed
mechanism_maturity: unspecified
evidence_level: reasoned
---

# Canonical product vocabulary

| Term | Canonical meaning |
| --- | --- |
| **Subject ID** | The opaque, never-reassigned canonical RataHQ identifier for one actual human. One human is intended to have one canonical `SubjectId`; provisional candidates and suspected duplicates are governed uncertainty/repair, not legitimate personas. Exit, no membership, or payload erasure does not end the referent. |
| **Person continuity root** | The permanent internal `PersonContinuityRoot` keyed by `SubjectId`, with complete `provisional`, `canonical`, `superseded`, `refused`, and `retired` dispositions. It is distinct from control, participation, duplicate cases, and retained payload; a minimal continuity marker is data, not a whole-person status. |
| **Person control risk** | The Identity-owned current `PersonControlRisk` aggregate and non-reassigned `ControllerGrant` lineage. It determines whether each controller action class is enabled, restricted, suspended, recovery-held, or uncontrolled; it does not prove personhood, contribution, claim truth, or participation. |
| **Identity resolution case** | A separately keyed protected adjudication of suspected duplicate, merge, erroneous-merge split, disputed referent, or controller transfer. Its scoped interim decision may restrict an effect; suspicion is not person status, standing, or evidence of misconduct. |
| **Person data disposition** | A field/object-scoped authoritative retention or erasure fact. Retained, restricted, erasure-pending, minimized, and erased data states neither grant nor revoke controller/participation authority. Erased content cannot be reconstructed; newly supplied content is a new object/version. |
| **Participation epoch** | The Identity-owned authoritative period of participation keyed by internal `ParticipationEpochId` beneath one `SubjectId`. One human may have many historical epochs but at most one reserving/current epoch and one active epoch. Terminal epochs never reactivate; return creates a successor without reopening erased person payload or prior authority. |
| **Application membership** | The Identity-owned authoritative relationship between exactly one `SubjectId`, its exact `ParticipationEpochId`, and one `ApplicationId`. A human may have memberships in many applications through OAuth, direct signup, invitation, or migration; each membership remains application-scoped and follows the single normative lifecycle in the identity contract. Registry registration and immutable application ownership are inputs, never rival membership authority. |
| **Membership ID** | The opaque internal `MembershipId` of one application-membership aggregate. It is never disclosed to an application, reassigned, or made current again after terminal `terminated`, `superseded`, or `tombstoned` disposition. A post-terminal rejoin creates a successor ID. |
| **Application membership handle** | The sole application-visible human/member address. An unpredictable `ApplicationMembershipHandle` is exposed only when one application must address its own membership relation. It resolves only inside that `ApplicationId`, is not a cross-application or stable cross-membership join key, and grants no predecessor/successor authority. It is never reassigned or revived after its membership becomes terminal; every successor membership receives a new handle. There is no separate `SubjectHandle`. |
| **Presentation alias** | A name, pseudonym, role, or profile subordinate to one `SubjectId` and scoped to an application, community, recipient, or purpose. Alias linkage is protected and does not make the canonical ID public. |
| **External principal** | A provider- and namespace-scoped account-control identifier that may authenticate or bind an application membership. It is not a human identifier. One exact principal key may be reserved by at most one person and pair-reserving membership; actual resolution is further limited by the canonical-person predicate, participation, binding, membership, and application state. After terminal same-human rejoin, a fresh `BindingId` may reacquire the key while the predecessor remains terminal. |
| **Trust ledger** | The durable history of scoped claims, trust assertions, evidence references, authority, provenance, consent, and lifecycle events. It is not a balance of trust or a stored reputation score. |
| **Claim** | A scoped assertion by a claimant about a subject. Provenance supports origin and integrity, not truth. |
| **Trust assertion** | A claim that one actor, community, or institution places or withdraws bounded trust in a subject for a named domain, relationship, and time. “Vouch” and “endorsement” are application-language aliases. |
| **Typed trust graph** | A versioned derivation whose nodes and edges retain identity scope, claim type, domain, authority, direction, time, and lifecycle state. It is global within the same system but never semantically uniform. |
| **Trust anchor** | A governed source of initial trust mass or pretrust for a particular computation and domain. An anchor is a contestable policy choice, not an algorithmic fact. |
| **Bounded reliance proposition** | The canonical statement of relying party, subject, entrusted act, expected behavior, beneficiary and harmed parties, conditions, protected resource, time, reversibility, complete residual-influence tolerance set or justified whole-set `not applicable`, consequence class, and exact decision informed. It precedes evidence and graph selection. |
| **Design-selection lineage** | The versioned provenance of candidate generation, precommitment, actor exposure, method/configuration choice, tuning, validation, and approval. For a material/high derivation it must establish Common independence before runtime as well as at runtime. |
| **Residual-influence tolerance set** | The pre-result, complete set of every materially decision-relevant unresolved-control effect, each with its own measure, unit, scope, upper tolerance, evaluation ceiling, or independently reviewed immaterial/not-applicable disposition. The strictest material effect controls. |
| **Common standing** | A system-common, domain-specific cross-boundary orientation prior computed only from a public or otherwise common eligible input universe for a surface that remains `limited-reversible` at individual and system scale. It is delivered through an expiring subject-presented grant to one named authenticated Advisory viewer; enumeration, reverse search, bulk/account-gated publication, material shortlisting, and private hidden inputs are ineligible. |
| **Purpose-relative projection** | A private, proposition-specific derivation over authorized inputs. It may traverse the global graph but is not common standing and is not comparable across privacy views. |
| **Internal experiment** | A nondelivered research computation used to test candidate methods. It grants no authority for a real decision. |
| **Network standing** | The family name for explicitly noninterchangeable common-standing, purpose-relative, and internal experimental modes. It is never universal standing or a stored property of the person. |
| **Recipient-relative trust** | A projection from a named recipient's roots, purpose, and direct experience toward a subject in a named domain. It answers “why may this recipient begin with this prior?” |
| **Evidence sufficiency** | Whether the authorized evidence meets the public minimum to answer a bounded question. Insufficient means not answerable, not untrustworthy. |
| **Bounded substantive assessment** | A derived answer to an admissible evidence question, with named interpreter, method, conclusion, uncertainty, lifecycle, and contest. It is distinct from sufficiency and from its rating presentation. |
| **Trust projection** | A purpose-bound package of evidence, scope, derived outputs, explanation, uncertainty, and lifecycle status released to an authorized recipient. |
| **Passport** | A person-centered interface over authorized ledger material and projections. It is one application pattern, not the ledger itself and never implied complete. |
| **Rating** | An optional compact presentation of exactly one named derived output. It never creates the underlying assessment and cannot fuse outputs invisibly. |
| **Recipient** | The accountable party relying on a projection under declared duties. Software is a delivery surface, not the responsible recipient. |
| **Interpreting authority** | The accountable actor that selects an admissible question, applies a declared method, and authors a derived conclusion. A rating author is an interpreting authority for one rating. |
| **Edge application** | A product that consumes or contributes to the substrate for a bounded reliance proposition without changing the core laws. |
| **Vocabulary pack** | A versioned set of domain concepts and relations, with named stewardship and provenance, used to constrain semantic routing. |
| **Graph coverage** | The eligible nodes, edges, components, and anchor-connected reach represented by a graph view. |
| **Observation coverage** | The relevant activity, conditions, periods, and vantage points that admitted evidence could observe. |
| **Source integration status** | Whether relevant source records are connected, absent, unavailable, or known to exist outside integration. |
| **Disclosure scope** | The subject-authorized or independently authorized material classes and frame released for one projection. |
| **Profile satisfaction** | Whether supplied material satisfies the declared purpose profile under its named selection regime; it never means representative or person-complete by itself. |
| **Selection regime** | The rule describing whether evidence is subject-curated, frame-complete, rule-bound sampled, or illustrative and which conclusions that selection permits. |
| **Recipient assurance package** | The Advisory, Controlled, or Consequential bundle of technical, contractual, audit, and legal controls required by a proposition's governed consequence class. `Assurance-insufficient` and `categorically prohibited` are refusal dispositions, not stronger packages. |
| **Projection delivery mode** | Live subscription, expiring artifact, fixed historical snapshot, or mandatory online freshness check, with explicit notice-failure behavior. |

These terms describe conceptual responsibilities, not a selected architecture. In particular, “ledger” does not select blockchain, “graph” does not select a graph database, and “Markov” does not yet select a production formula. Concept readiness uses the independent axes in [status and readiness](status-and-readiness.md). See the [trust model](../trust/trust-model.md) and [semantic routing](../ontology/semantic-routing.md).
