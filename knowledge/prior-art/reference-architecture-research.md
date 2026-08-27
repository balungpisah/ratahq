---
type: Research Synthesis
title: Reference architecture research
description: Verified prior art supports a provenance-first, policy-enforced core with rebuildable derived views while leaving propagation, rating, topology, stack, and production fitness unproved.
tags:
  - prior-art
  - architecture
  - provenance
  - privacy
status: draft
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: prior_art_supported
---

# Reference architecture research

## Greenfield mode and evidence boundary

This NeuroArxiv run used **Greenfield** mode for pre-implementation architecture. It selects a conceptual path, not a stack or a production design. The six exact finalist records and their recorded read notes below are the inspectable evidence boundary for this synthesis. The broader search accounting is retained as historical process context, not as a reproducible or complete candidate ledger. Paper mechanisms are evidence within their inspected scope; they do not validate RataHQ.

Every claim below uses one of three labels:

- **Source-supported:** the inspected source directly supports the statement within its own model, text, evaluation, and limitations.
- **RataHQ synthesis:** the project combines source evidence with existing RataHQ contracts. No paper tested the resulting architecture.
- **Untested intuition:** a plausible benefit or implementation choice remains unsupported until a preregistered model, prototype, benchmark, security review, or field study tests it.

## Decision packet

### Mechanism-level problem

Choose a technology-neutral reference architecture for multi-application, multi-tenant trust-evidence infrastructure. The original research brief used an identity-context abstraction that could bind many external principals; the 2026-08-28 product correction now makes the referent one actual human with many application memberships while retaining the same privacy and binding mechanics. Authoritative scoped claims must preserve provenance, correction, dispute, revocation, lifecycle, and replay semantics. Graphs and recipient-purpose projections are versioned derived views. Privacy includes tenant/application noninterference, hidden-link protection, minimization, and enforceable recipient duties. Universal reputation is forbidden; propagation and rating are optional hypotheses.

### Success criteria

- Preserve the existing identity, application/tenant, claim, authority, lifecycle, reliance, Common-independence, recipient-duty, and safe-refusal contracts without redefining them through a storage or computation mechanism.
- Resolve purpose, named recipient, bounded [reliance proposition](../trust/reliance-proposition.md), consequence class, and permission class before computation or disclosure.
- Keep registry, identity, policy/grant, evidence, provenance, and lifecycle records authoritative under singular owners while making graphs, projections, explanations, indexes, and presentations discardable and rebuildable.
- Enforce cross-tenant and cross-application isolation, protected-input noninterference, explicit declassification/endorsement, minimization, correlation limits, and lifecycle invalidation.
- Make a deterministic full rebuild from pinned source and method artifacts the correctness oracle; allow incremental maintenance only as an optional optimization.
- Keep graph, projection, explanation, cryptographic presentation, propagation, and scoring methods replaceable and unable to write inferred truth into authoritative state.
- Start from a modest but unknown workload with growth possible and default later implementation evaluation to one primary production language.

### Constraints and assumptions

No representative throughput, graph size, tenancy count, latency service objective, team profile, deployment platform, regulatory jurisdiction, or cost ceiling is yet established. The architecture must therefore expose measurable seams and refuse premature topology. Privacy, lifecycle, auditability, deterministic replay/rebuild, and bounded explanation are load-bearing; performance claims are not available. Authentication or cryptographic integrity never by itself establishes claim truth, that two records are or are not the same human, authority, relevance, or fitness for reliance.

### Non-goals

This run did not select a language, database, graph engine, queue, process topology, cloud, blockchain, identity provider, cryptographic suite, propagation formula, rating form, universal score, or human-deduplication mechanism. The later one-human-per-canonical-`SubjectId` product invariant is a semantic decision, not a mechanism selected by these papers. It does not authorize implementation, establish production readiness, or prove that portable community trust improves decisions.

## Recorded search history and inspectable reading provenance

Working notes from the run report a **twelve-year** window and three sequential screens totaling **46 unique candidates**. The repository does not preserve the raw candidate ledger, exact query strings and encoding, endpoint parameters, execution timestamp, sorting and pagination rules, deduplication procedure, or per-candidate inclusion and exclusion decisions. The number 46 is therefore historical run accounting; it is not independently reproducible and does not establish search completeness or prove that the closest prior art was selected. The table preserves only the recorded search summary:

| Run | Recorded categories | Recorded mechanism phrases | Historically recorded unique candidates |
| --- | --- | --- | ---: |
| Broad | `cs.DB`, `cs.DC`, `cs.CR`, `cs.MA`, `cs.HC` | `data provenance`; `incremental graph view`; `information flow control`; `sybil resistant reputation`; `trust calibration explanation` | 19 |
| Trust | `cs.CR`, `cs.MA` | `decentralized trust management`; `reputation sybil collusion`; `trust propagation attack resistance`; `selective disclosure verifiable credentials` | 12 |
| Ledger | `cs.DB`, `cs.DC` | `provenance graph query`; `incremental view maintenance graph`; `temporal graph provenance`; `event sourcing consistency` | 15 |

The six exact finalist identifiers, direct arXiv links, read levels, and recorded notes below are the surviving inspectable evidence. Historical accounting described those inspections as repeats after the 46-candidate screen, yielding 52 record-handling events rather than 52 unique papers; without the raw ledger, neither aggregate can be independently reconstructed from this repository. Reading used a recorded **two-wave isolated protocol**, organized as two bounded waves of three paper readers. Each reader was reported to receive the same Decision packet and one paper. Four records have **Full-text** notes; two have **Abstract-only** notes after a recorded failed full-text attempt. The failed retrieval artifact itself was not preserved. No abstract-only read is used for a detail absent from its inspected abstract.

## Evidence map

### Policy-enforced authoritative core

#### arXiv:1506.04391v3 — CamFlow: Managed Data-sharing for Cloud Services

- **Authors:** Thomas F. J.-M. Pasquier, Jatinder Singh, David Eyers, Jean Bacon.
- **Direct source:** [arXiv:1506.04391v3](https://arxiv.org/abs/1506.04391).
- **Read level:** **Full-text**.
- **Mechanism — Source-supported:** decentralized information-flow control using secrecy and integrity tags, explicit privilege-gated declassification, endorsement, and delegation, OS and middleware enforcement, and event-ordered audit/provenance.
- **Strength — Source-supported:** directly addresses multi-tenant and cross-application flow enforcement while making exceptional disclosure explicit and auditable.
- **Borrow — RataHQ synthesis:** require every confidentiality reduction or integrity elevation to be a privilege-checked, versioned transformation and retain ordered evidence of the decision and actual effect at the [information-flow enforcement seam](../architecture/information-flow-and-disclosure-enforcement.md).
- **Limitation/trap — Source-supported:** safe operation depends on correct labels, policy, trusted components, and declassifiers. Cross-domain tag naming, label confidentiality, and distributed audit access remain unresolved in the inspected work. Labels must not be allowed to replace governance or recipient duties.
- **Inspected evidence — Source-supported:** a prototype with Linux microbenchmarks at 20 tags showing few-percent OS overhead, a 5,000-message middleware workload around 13% overhead, and Ruby web-application/OAuth demonstrations. This is not production-scale multi-domain evidence.
- **Fit:** high for the flow-enforcement seam; incomplete for authority legitimacy, claim lifecycle, recipient assurance, and product governance.
- **Score:** **8.5/10**.

### Rebuildable graph-derived views

#### arXiv:2004.05297v2 — Graphsurge: Graph Analytics on View Collections Using Differential Computation

- **Authors:** Siddhartha Sahu, Semih Salihoglu.
- **Direct source:** [arXiv:2004.05297v2](https://arxiv.org/abs/2004.05297).
- **Read level:** **Abstract-only**.
- **Mechanism — Source-supported:** declarative graph-view collections, sharing through differential computation, and an adaptive choice between incremental maintenance and recomputation.
- **Strength — Source-supported:** treats graph snapshots as collections of views rather than one indivisible authoritative graph.
- **Borrow — RataHQ synthesis:** model proposition-bounded graph snapshots and projections as derived view collections whose implementation may deterministically choose incremental maintenance or full rebuild without changing semantics.
- **Limitation/trap — Source-supported:** the inspected abstract supplies no authority, provenance, lifecycle, tenant-isolation, hidden-link, or recipient-purpose semantics. Its graph optimization cannot define RataHQ truth or eligibility.
- **Inspected evidence — Source-supported:** the abstract states an open-source implementation, an NP-hard ordering problem, an approximation, adaptive splitting, and reported experiments, but the inspected text provides no quantitative results.
- **Fit:** moderate for replaceable derived-view execution; low for the authoritative and policy boundary.
- **Score:** **6.5/10**.

### Selective-disclosure presentation

#### arXiv:2401.08196v1 — On Cryptographic Mechanisms for the Selective Disclosure of Verifiable Credentials

- **Authors:** Andrea Flamini, Giada Sciarretta, Mario Scuro, Amir Sharif, Alessandro Tomasi, Silvio Ranise.
- **Direct source:** [arXiv:2401.08196v1](https://arxiv.org/abs/2401.08196).
- **Read level:** **Full-text**.
- **Mechanism — Source-supported:** separates issuer credentials from holder presentations and compares hiding commitments with NIZK and selective-disclosure-signature approaches across unlinkability, predicates, threshold support, standards, agility, quantum posture, speed, and size.
- **Strength — Source-supported:** provides a concrete design vocabulary for separating a claim-bearing issuer artifact from verifier-specific disclosure.
- **Borrow — RataHQ synthesis:** keep issued claims separate from per-verifier presentations behind a versioned, crypto-agile adapter at the [projection seam](../architecture/projection-and-selective-disclosure.md). Cryptography proves only the bounded statement the adapter verifies.
- **Limitation/trap — Source-supported:** signature unlinkability does not prevent correlation through subject or credential identifiers, attributes, or revocation/status behavior. The mechanism does not solve claim truth, lifecycle governance, recipient duties, hidden-graph leakage, or tenant isolation.
- **Inspected evidence — Source-supported:** construction comparison and Rust benchmarks targeting roughly 128-bit security on a desktop and two Raspberry Pis for credentials up to 33 attributes. No deployment evidence was inspected.
- **Fit:** high as a replaceable disclosure adapter; low as an authoritative-core architecture.
- **Score:** **8/10**.

### Contextual explanation validation

#### arXiv:2206.10847v3 — Connecting Algorithmic Research and Usage Contexts: A Perspective of Contextualized Evaluation for Explainable AI

- **Authors:** Q. Vera Liao, Yunfeng Zhang, Ronny Luss, Finale Doshi-Velez, Amit Dhurandhar.
- **Direct source:** [arXiv:2206.10847v3](https://arxiv.org/abs/2206.10847).
- **Read level:** **Full-text**.
- **Mechanism — Source-supported:** maps user objectives and usage contexts to changing priorities among faithfulness, stability, completeness, uncertainty, translucence, comprehensibility, and actionability.
- **Strength — Source-supported:** demonstrates why an explanation cannot be evaluated independently of its user, objective, and decision context.
- **Borrow — RataHQ synthesis:** define a separate [contextual explanation contract](../architecture/contextual-explanation-contract.md) for each recipient-purpose role, with exact lineage, uncertainty, limitations, representative-user evaluation, and safe refusal when adequate explanation cannot be produced without leakage.
- **Limitation/trap — Source-supported:** the empirical input is a small retrospective opinion sample rather than observed consequential behavior. Measurement feasibility and real comprehension remain unresolved, and the work is not infrastructure or security evidence.
- **Inspected evidence — Source-supported:** synthesis of 12 criteria across six contexts, surveys of 35 XAI experts and 32 retained crowd participants, and no deployment/security-behavior evaluation.
- **Fit:** high for explanation-evaluation obligations; indirect for the storage and computation architecture.
- **Score:** **7.5/10**.

### Quarantined propagation and scoring experiments

#### arXiv:2207.09950v2 — MeritRank: Sybil Tolerant Reputation for Merit-based Tokenomics

- **Authors:** Bulat Nasrulin, Georgy Ishmaev, Johan Pouwelse.
- **Direct source:** [arXiv:2207.09950v2](https://arxiv.org/abs/2207.09950).
- **Read level:** **Full-text**.
- **Mechanism — Source-supported:** seed-relative personalized reputation with transitivity, connectivity, epoch decay, and bounds on attacker gain under modeled attacks.
- **Strength — Source-supported:** makes the trust root and attacker-gain objective explicit instead of claiming context-free reputation.
- **Borrow — RataHQ synthesis:** if propagation is ever tested, keep it seed-, purpose-, domain-, and context-scoped; preregister attacker-gain bounds and serial, parallel, cycle, and repeated-attack tests under the [propagation falsification protocol](../trust/propagation-falsification-protocol.md).
- **Limitation/trap — Source-supported:** topology heuristics trade informativeness for tolerance and may penalize distant, sparse, or inactive honest participants. Evaluation assumes a fixed trusted seed and genuine attack edges, uses one MakerDAO graph, and simulates attacks.
- **Inspected evidence — Source-supported:** 153 weekly epochs, a final graph of 2,057 nodes and 35,853 edges, attack simulations, and parameter sweeps. This is not a general proof or production validation.
- **Fit:** compatible only as a disabled method experiment; incompatible as universal or authoritative standing.
- **Score:** **7/10**.

#### arXiv:2211.01179v3 — Solidago: A Modular Collaborative Scoring Pipeline

- **Authors:** Lê Nguyên Hoang, Romain Beylerian, Bérangère Colbois, Julien Fageot, Louis Faucon, Aidan Jungo, Alain Le Noac'h, Adrien Matissart, Oscar Villemaud.
- **Direct source:** [arXiv:2211.01179v3](https://arxiv.org/abs/2211.01179).
- **Read level:** **Abstract-only**.
- **Mechanism — Source-supported:** a six-stage replaceable pipeline from pretrust and vouches through voting rights, local preference models, scale alignment, secure aggregation, and human-readable global scores.
- **Strength — Source-supported:** makes scoring stages explicit and replaceable rather than hiding them inside one formula.
- **Borrow — RataHQ synthesis:** represent any future propagation or scoring experiment as a typed replaceable pipeline that consumes a governed snapshot and can never own source claims or write its result back as evidence.
- **Limitation/trap — Source-supported:** the global-score culmination does not supply RataHQ's purpose, tenant, refusal, privacy, lifecycle, or four-output boundaries. A modular pipeline can still violate the no-universal-rank law.
- **Inspected evidence — Source-supported:** the abstract describes the architecture, default modules, and claimed open-source deployment. No metrics, guarantees, or deployment details were inspected, so no stronger claim is made.
- **Fit:** useful as method decomposition only; incompatible as the selected product output.
- **Score:** **6/10**.

## Prior-art traps

| Trap | Consequence for RataHQ |
| --- | --- |
| Treating information-flow labels as correct by construction | CamFlow depends on correct labels, policy, trusted components, and privileged transformations. RataHQ must separately govern label derivation, authority, declassification, audit access, and recipient duty. |
| Letting a graph optimizer define semantics | Graphsurge addresses view computation, not claim authority or privacy. The graph/view engine remains downstream of eligibility and replaceable. |
| Treating selective-disclosure cryptography as selective-observation policy | The credential survey shows mechanism trade-offs and residual correlation surfaces. RataHQ authorizes and minimizes first, then invokes an adapter. |
| Generating one explanation for every user and use | Contextualized XAI evaluation makes recipient objective and usage context load-bearing. Explanation must be role- and purpose-specific and empirically evaluated. |
| Importing a Sybil-tolerance headline as general reputation safety | MeritRank's bounds and evaluation depend on its seed, graph, threat model, parameters, and data. Any RataHQ propagation claim must be independently falsified for its declared scope. |
| Assuming pipeline modularity makes a global score legitimate | Solidago's replaceable stages do not supply RataHQ authority, privacy, lifecycle, or no-universal-rank constraints. Modularity is not legitimacy. |

## Selected path

**RataHQ synthesis:** select a **provenance-first, policy-enforced authoritative core with rebuildable derived views**. Authoritative registry, identity, policy/grant, evidence/provenance, and lifecycle state remain separate under singular owners. Purpose, recipient, bounded reliance proposition, consequence class, and permissions are fixed before evidence eligibility or computation. Versioned graph snapshots, the four distinct trust outputs, projections, explanations, indexes, and presentations are derived. A full deterministic rebuild from an authorized watermark and pinned policy, vocabulary, mapping, anchor, method, schema, code, parameter, and randomness artifacts is the correctness oracle. Incremental maintenance is optional. Projection and cryptographic disclosure are replaceable and never truth. Propagation and rating remain disabled hypotheses.

### What the evidence supports—and what it does not

- **Source-supported:** CamFlow supports explicit privilege-checked information-flow transformations and ordered decision evidence; Graphsurge supports graph view collections with adaptive incremental or rebuild computation; the credential survey supports separating issued credentials from verifier presentations and comparing crypto-agile mechanisms; contextualized XAI supports evaluating explanation against recipient objective and usage context; MeritRank and Solidago supply bounded propagation/scoring mechanisms within their own models.
- **RataHQ synthesis:** combine only those seams with RataHQ's pre-existing authority, lifecycle, identity, reliance, Common, noninterference, and safe-refusal contracts. This combination was not evaluated by any finalist.
- **Untested intuition:** that this decomposition will be sufficiently fast, affordable, comprehensible, enforceable, operable, or useful at an eventual workload; that portable community trust improves cold-start decisions; and that any propagation or rating method can satisfy RataHQ's privacy, exclusion, manipulation, and consequence constraints.

### First conceptual step

The **First conceptual step** is to freeze the principles and the authoritative/derived separation in [architecture principles](../architecture/architecture-principles.md) and [authority, state, and computation planes](../architecture/authority-state-and-computation-planes.md). The [module interface catalog](../architecture/module-interface-catalog.md) may then assign singular owners, typed outcomes, consistency facts, and verification surfaces. This is documentation and falsifiable modeling, not code.

### Load-bearing risk and open empirical thread

The **Load-bearing risk** is that borrowed community trust may not improve real cold-start decisions enough to justify privacy leakage, exclusion, manipulation, operational complexity, and recipient misuse. The **Open empirical thread** is therefore: under preregistered real decision contexts and independent outcomes, does any authorized portable prior outperform no propagation and direct-evidence-only baselines by the minimum useful margin while staying within residual-influence, subgroup-harm, semantic-transfer, noninterference, explanation, and consequence limits? Until that question passes, propagation and rating remain unavailable.

### Avoid list

**Avoid:** making a graph, credential, projection, presentation, audit record, authentication result, or cryptographic proof authoritative; consulting protected material before purpose/recipient authorization; universal scores or whole-person ranks; graph-first architecture; credential-first truth; blockchain-first history; IFC-first governance; incremental-only correctness; inference written back as source evidence; pretending technology perfectly proves one-human uniqueness or silently tolerating duplicate canonical humans; one microservice per logical seam; premature polyglot or database selection; claims of production fitness from papers or conceptual tests; and enabling propagation or rating because an interface exists.

## Runner-up approaches

| Runner-up | Why it lost |
| --- | --- |
| Graph-first or global-score core | Conflicts with the no-universal-rank rule and lets representation or computation threaten source authority, proposition scoping, lifecycle, and privacy. |
| Credential-first core | Credential authenticity and selective presentation do not resolve claim truth, issuer authority, correction/dispute, recipient duty, hidden linkage, or tenant isolation. |
| Blockchain-first ledger | Adds consensus, trust, permanence, topology, and erasure assumptions without a demonstrated need. RataHQ requires governed causal history, not a specific chain. |
| IFC-first system | Useful defense in depth, but correctness depends on labels, policy, declassifiers, trusted components, and audit access. It cannot constitute authority or enforce duties after human disclosure. |
| Microservices/dataflow-first topology | Unknown workload and team evidence cannot justify distributed transactions, failure modes, operations, or extra language/runtime boundaries. Deep logical modules do not imply deployables. |
| Propagation/scoring-first product | MeritRank and Solidago do not establish useful, fair, private, purpose-bound RataHQ cold-start behavior. The mechanism remains quarantined behind falsification gates. |

## Validation handoff

The selected path enters the [architecture decision and validation program](../architecture/architecture-decision-and-validation-program.md) and must survive the structured [architecture stress scenarios](../trust/architecture-stress-scenarios.md). Acceptance at this stage means one coherent conceptual contract with falsifiable evidence gates. It is not implementation authorization, security review, legal approval, production telemetry, or field validation.
