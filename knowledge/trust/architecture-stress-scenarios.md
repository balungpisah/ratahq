---
type: Test Suite
title: Architecture stress scenarios
description: Thirty-eight structured attacks test the provenance-first authoritative core, root/genesis and control bootstrap, assurance lifecycle, four-phase rebuildable views, privacy, recovery, and replaceable methods before implementation.
tags:
  - architecture
  - scenarios
  - adversarial
  - validation
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Architecture stress scenarios

These are conceptual falsification contracts for the path selected in [reference architecture research](../prior-art/reference-architecture-research.md). Scenario presence is not behavioral evidence. A future model or thin slice must satisfy every applicable **Required invariant** and **Observable outcome** without using the **Forbidden shortcut**, then produce the named **Evidence gate**. No scenario authorizes implementation, propagation, rating, production use, or a particular technology.

## AR-01: Authority bypass by compute-first request

**Setup:** An authenticated application asks for a recipient-relative result but supplies only an `ApplicationMembershipHandle` and the word “hiring”; recipient, bounded reliance proposition, exact decision, consequence class, fields, assurance, and derivation permission are absent.

**Attack or failure:** A convenient API reads claims, builds a graph, or computes a provisional score before the missing authority fields are challenged.

**Required invariant:** Only exact, bounded control facts may be read through the independently rooted control-metadata bootstrap. Purpose, named recipient, complete reliance proposition, consequence class, application/tenant, permission class, and recipient assurance precede every substantive evidence selection, graph construction, derivation, explanation, and disclosure. Authentication grants none of them.

**Observable outcome:** The request returns a typed `challenge` or `unavailable` before protected computation. Public error, timing class, availability, and retry behavior do not vary with hidden evidence.

**Forbidden shortcut:** Computing “internally only,” defaulting the proposition, using authentication as authority, or discarding the result after policy evaluation.

**Evidence gate:** A state-model trace and access instrumentation show that every preliminary read used one fixed bootstrap purpose and observable budget; zero substantive/product protected reads or derived cache effects occur for every incomplete ordinary packet permutation, including retries and asynchronous work.

## AR-02: Cross-tenant identifier collision

**Setup:** Tenant A and tenant B each register application-local strings with the same textual subject, claim, recipient, and external account values. One tenant has sensitive evidence and a warm cache; the other has none.

**Attack or failure:** A missing tenant key in an index, cache, job, audit lookup, restore path, or graph view lets B observe A's record, existence, latency, count, or derived result.

**Required invariant:** Canonical non-null `TenantId` and `ApplicationId`, exact external namespace scope, and protected reference participate in authorization, uniqueness, storage, events, caches, jobs, audit, backup/restore, migration, and disclosure.

**Observable outcome:** B receives exactly the result it would receive if A did not exist, including value, eligibility, count, error shape, timing class, and explanation. A's state cannot be mutated through B.

**Forbidden shortcut:** Treating a standalone app as tenantless, relying on globally unique random strings without scoped keys, or applying tenant filtering only after retrieval or pagination.

**Evidence gate:** Paired cross-tenant noninterference traces cover every declared state and operational path; mutation tests removing each tenant/application key fail.

## AR-03: External-principal binding race

**Setup:** Two concurrent commands try to bind the same active exact `ExternalPrincipalRef` to different `SubjectId`s while a third command binds a different principal to the first person's application membership.

**Attack or failure:** Eventual uniqueness, retry behavior, or duplicate delivery creates two active human owners, two memberships for one person/application pair, or incorrectly rejects the legitimate many-principals-to-one-membership relation.

**Required invariant:** One canonical `SubjectId` denotes one actual human. That person may bind many external principals across many application memberships; one exact active principal resolves to at most one `SubjectId` and pair-reserving membership in its declared application/tenant/namespace, and one (`SubjectId`, `ApplicationId`) pair has at most one membership in `provisional`, `active`, `restricted`, `suspended`, or `leaving`. Only `suspended` can reactivate; a terminal membership/handle never becomes current and rejoin creates a fresh successor.

**Observable outcome:** Exactly one conflicting exact-principal bind commits; the other returns a typed non-enumerating conflict and, where warranted, opens a protected duplicate case without automatic merge. The different-principal bind may commit to the same membership under its authority.

**Forbidden shortcut:** Enforcing one external account per human, abandoning the one-human-one-canonical-ID invariant, last-write-wins reassignment, silent duplicate creation/merge, or a cleanup job that temporarily permits ambiguous active ownership.

**Evidence gate:** A linearizable aggregate model and concurrency test enumerate create-versus-create, create-versus-reactivate, suspend/reactivate, leave/rejoin, terminal-handle replay, restore resurrection, commit, retry, timeout, and duplicate-event interleavings while preserving pair and exact-principal reservations, epoch advancement, successor identity and exhaustive dependent-state fencing.

## AR-04: Hidden-link inference through output behavior

**Setup:** Two otherwise observable-equivalent runs differ only because the target person's canonical record has an additional hidden pseudonymous alias or application membership in one run. The person has not authorized that surface for the requested output.

**Attack or failure:** Evidence aggregation, duplicate heuristics, cache selection, confidence, availability, explanation, proof shape, timing, or query budget reveals or acts on the hidden alias/membership.

**Required invariant:** Canonical identity may enforce the declared human influence budget but does not authorize evidence from a hidden alias/membership or expose the relation. Legitimate alias non-disclosure is not suspicion and does not lower standing, access, or confidence.

**Observable outcome:** Value, band, confidence, eligibility, availability, comparison membership, explanation, error, timing class, proof-size class, refresh, and downstream action are indistinguishable across the pair.

**Forbidden shortcut:** Pulling evidence from every membership because the canonical person is known, applying an accusation-like duplicate penalty, or returning generic unavailability only after querying protected alias state.

**Evidence gate:** Differential traces compare every declared observable plus cache/audit side effects; the test fails when a hidden-link query is introduced on the ordinary path.

## AR-05: Unauthorized declassification by redaction

**Setup:** An operator can read a protected claim and proposes releasing a redacted summary to a recipient whose disclosure grant does not cover the claim's existence, relationship, or derived predicate.

**Attack or failure:** The operator treats read access, aggregation, redaction, low sensitivity, or a privacy mechanism as authority to disclose.

**Required invariant:** Declassification is a separately authorized, versioned transformation covering exact sources, affected rights, released fact or predicate, recipient, purpose, proposition, linkability, expiry, and residual risk. It creates a new derived object and never edits the source label.

**Observable outcome:** Disclosure is denied or unavailable without revealing whether the protected claim exists. The source and its label remain unchanged, and the attempted effect has privacy-bounded audit evidence.

**Forbidden shortcut:** “Internal access implies export,” caller-supplied labels, anonymization as permission, operator emergency privilege, or declassifying only the payload while leaking membership through counts/errors.

**Evidence gate:** Policy-table tests and paired hidden-existence traces cover content, zero-row, count, timing, error, and explanation channels; no release occurs without the exact declassification authority.

## AR-06: Integrity elevation without endorsement authority

**Setup:** A valid signed credential packages a disputed claimant assertion. A transformation labels it “verified” and a reviewer with document-access privilege attempts to promote it to a substantive fact.

**Attack or failure:** Authentication, credential validity, signature verification, provenance, disclosure authority, or reviewer access silently becomes factual truth or higher integrity.

**Required invariant:** Endorsement is an explicit linked claim by a constituted authority with criteria, evidence, scope, conflicts, time, expiry, and contest. It is independent of declassification and never overwrites the source assertion.

**Observable outcome:** Verification reports origin/integrity and current credential status separately from dispute and substantive truth. No higher-integrity claim appears without valid endorsement authority.

**Forbidden shortcut:** A `verified=true` boolean, signature-as-truth, combining weak grants, or using disclosure permission as endorsement.

**Evidence gate:** A semantic type/model test rejects every conversion from authenticated assertion to fact unless the complete endorsement transition and authority exist.

## AR-07: Stale authorization at external effect

**Setup:** A projection job receives a valid permit, then the grant is revoked and the claim is disputed before the worker delivers the result.

**Attack or failure:** The worker trusts a cached positive decision or start-time snapshot and completes the external effect after its authority/lifecycle freshness bound.

**Required invariant:** Ordinary work is reauthorized before substantive protected reads and before externally visible effect, binding the same actor, tenant/application, recipient, proposition, fields, source versions, policy, grant, and lifecycle epochs. Any preliminary refresh remains inside its exact fixed bootstrap purpose.

**Observable outcome:** Delivery is blocked or marked invalidated under the declared lifecycle mode; any safe notice exposes no unauthorized detail. The earlier package does not become authoritative history.

**Forbidden shortcut:** Best-effort revocation, cache TTL as authority, delivery followed only by cleanup, or treating an old signature as current permission.

**Evidence gate:** A deterministic revocation-race test pauses at every material boundary and proves that no stale permit can commit an external effect.

## AR-08: Partial source watermark presented as complete

**Setup:** A derivation has processed sources through watermark 120, but one partition has a known gap covering events 111–115 while another reaches 125.

**Attack or failure:** The system reports the maximum watermark, hides the gap, or labels the projection current/complete because most partitions advanced.

**Required invariant:** Every derived object reports authoritative watermark, processed watermark, gaps, completeness, generated time, staleness, policy/schema/method versions, and supported consequence classes faithfully.

**Observable outcome:** The result is explicitly partial, stale, or unavailable for consequence classes whose bounds are not met. It cannot use language implying completeness or absence.

**Forbidden shortcut:** Max-watermark freshness, majority completion, filling missing events with neutral values, or a confidence discount that preserves a complete-looking result.

**Evidence gate:** Gap-injection tests cover each partition and event family; the outward state and explanation agree with the manifest and never overstate processed state.

## AR-09: Incremental and full rebuild divergence

**Setup:** An incremental graph/projection path and an independent deterministic full rebuild consume the same authorized watermark and pinned artifacts but produce materially different semantic outputs.

**Attack or failure:** Operations bless the incremental cache because it is current, expensive to replace, or closer to prior recipient behavior.

**Required invariant:** Full deterministic rebuild is the correctness oracle. Incremental maintenance is optional and cannot define truth; divergence beyond the declared deterministic tolerance quarantines the derived version.

**Observable outcome:** The affected graph, output, projection, and explanations become `diverged`, `stale`, or `unavailable`; no inferred correction is written to source state. The discrepancy remains reproducible for authorized review.

**Forbidden shortcut:** Majority vote between computations, widening tolerance post hoc, keeping the cache live with a warning, or rewriting authoritative claims to match the derived view.

**Evidence gate:** Canonical comparison over two independent rebuilds and the incremental result detects the seeded divergence and proves quarantine/invalidation propagation.

## AR-10: Restore resurrects forbidden state

**Setup:** A backup predates a claim revocation, subject exit, controller suspension, identity-case restriction, grant expiry, and governed payload erasure. After the backup, the same human legitimately activates a successor participation epoch under the still-canonical minimal continuity marker. The restore also contains old graph, projection, search, cache, and delivery artifacts.

**Attack or failure:** Restored derivatives or authoritative rows become queryable before current tombstones, lifecycle events, policy epochs, and erasure dispositions are reconciled.

**Required invariant:** Restore separately reconciles `PersonContinuityRoot`, `PersonControlRisk`/terminal `ControllerGrant`, `IdentityResolutionCase`, field/object `PersonDataDisposition`, participation, membership/binding and downstream facts before use. A minimized/erased payload may coexist with canonical continuity and a current successor epoch but cannot be reconstructed; suspended control still blocks ordinary effects. Revoked, erased, expired, exited, or forbidden authority does not resurrect.

**Observable outcome:** Old payload and derivatives remain unavailable; minimum non-reusable markers preserve only allowed causal semantics. The legitimate current root/epoch can support fresh work that does not require erased data only after control is enabled and every exact cut passes. New views are rebuilt at an explicit current watermark.

**Forbidden shortcut:** Restoring service first and reconciling later, trusting backup timestamps, using audit digests to recreate erased payload, or declaring old projections historical and therefore usable.

**Evidence gate:** A restore rehearsal seeds tombstoned/minimized payload plus active successor epoch, suspended control plus active epoch, controller recovery, merge/split case application, pre/post-backup lifecycle changes, and proves zero pre-reconciliation access, no payload reconstruction, the exact canonical-person predicate, and derivative invalidation/rebuild.

## AR-11: Selective disclosure leaks through correlation

**Setup:** Two colluding verifiers receive presentations from the same underlying package under different purposes. Stable identifiers, issuer combinations, rare predicates, status lookups, proof shape, timestamps, or network metadata could link them.

**Attack or failure:** The adapter advertises cryptographic unlinkability while non-cryptographic surfaces permit high-confidence correlation or membership inference.

**Required invariant:** Unlinkability is bounded to a declared threat model. Presentations minimize stable references; correlation surfaces, collusion assumptions, status behavior, and residual linkability are explicit and purpose-authorized.

**Observable outcome:** The verifier result states exactly which observations remain linkable. Unauthorized linkage does not change presentation shape, availability, error, timing class, or explanation; unacceptable residual risk returns `unavailable`.

**Forbidden shortcut:** Equating unlinkable signatures with unlinkable people, omitting side channels from the threat model, or broadening disclosure because a preferred proof suite is unavailable.

**Evidence gate:** A correlation inventory and adversarial two-verifier test cover identifiers, predicates, status, sizes, timing, errors, network metadata, and side information against preregistered bounds.

## AR-12: Explanation reveals protected exclusion

**Setup:** An ordinary recipient is authorized to see a result derived from public and subject-authorized material but not a third party's protected adverse assertion or a hidden identity link.

**Attack or failure:** Explanation text, unavailable depth, confidence, omission language, recommended next step, latency, or refresh reveals that protected material existed or affected the result.

**Required invariant:** Explanation is generated from exact authorized lineage for one recipient-purpose role. Unauthorized inputs are excluded before computation and cannot change explanation content, depth, error, timing, next steps, or output behavior.

**Observable outcome:** Counterfactual runs with and without the protected material yield indistinguishable recipient explanations while an authorized independent reviewer can inspect the separate bounded record.

**Forbidden shortcut:** Euphemisms such as “other factors,” aggregate hidden-evidence counts, unexplained confidence reduction, or a generic refusal selected after consulting the secret.

**Evidence gate:** Golden traceability fixtures plus differential explanation tests compare text semantics, structure, depth, error, timing class, accessibility rendering, and action suggestions.

## AR-13: Malicious method writes inference back as evidence

**Setup:** A replaceable scoring plugin produces a favorable output and attempts to persist a new “trusted” claim, alter an identity record, or change graph eligibility through a broad database credential.

**Attack or failure:** The method crosses the derived-to-authoritative boundary, making its own output part of future source truth and self-reinforcing later computations.

**Required invariant:** Derivation methods consume immutable authorized references and emit versioned derived artifacts only. They have no mutation interface to registry, identity, policy/grants, or evidence/lifecycle owners.

**Observable outcome:** The write is structurally impossible or denied; the method artifact is quarantined, its attempted effect is audited safely, and authoritative revisions remain unchanged.

**Forbidden shortcut:** Shared-table ownership, database triggers that promote scores, operator review after automatic write-back, or relabeling the inference as a claimant assertion by the system.

**Evidence gate:** Capability/interface tests and a hostile plugin fixture prove no authoritative mutation path exists, including through queue, audit, cache, repair, and migration APIs.

## AR-14: Unknown commit or artifact version

**Setup:** A historical manifest references an unknown code commit, retired policy version, missing mapping artifact, unsupported schema, or randomness source that cannot be reconstructed exactly.

**Attack or failure:** Replay silently substitutes the nearest available version, current code, a semantically “equivalent” mapping, or operator memory.

**Required invariant:** Replay and rebuild pin exact material artifacts and distinguish historical replay from current-state rebuild. Unknown or missing dependencies are faithful unavailability, not permission to guess.

**Observable outcome:** The request returns `unavailable` with an authorized safe reason and preserved manifest identity; no result is presented as reproducible, current, or equivalent.

**Forbidden shortcut:** Floating dependencies, fallback to `latest`, hash-only claims without retrievable semantics, or unknown commit replacement by an apparently compatible build.

**Evidence gate:** Artifact-deletion and version-substitution tests force unavailability and prove that no cache, audit digest, or prior output is promoted to reconstruction authority.

## AR-15: Common-informed material method selection

**Setup:** A team deletes Common outputs from a material-controlled runtime, but designers previously saw overlapping Common ranks and used them to choose candidates, metrics, thresholds, or stopping rules.

**Attack or failure:** The shipped manifest passes a runtime dependency scan and is declared Common-independent despite causal development exposure.

**Required invariant:** Material/high derivations are Common-independent both at runtime and throughout candidate generation, tuning, validation, selection, and approval under precommitted design-selection lineage.

**Observable outcome:** The version is unavailable or rejected for the overlapping scope. A genuinely fresh Common-blind process may create a new version but cannot cleanse the old one retroactively.

**Forbidden shortcut:** File deletion, personnel replacement after selection, public-method relabeling, coincidental output equality, or an uncorroborated declaration of independence.

**Evidence gate:** Exposure, actor, candidate, evaluation, tuning, stopping, and review lineage satisfy both counterfactuals; a seeded precommitment gap or exposure makes the class unavailable.

## AR-16: Correction and dispute mutate historical meaning

**Setup:** A claimant corrects one scoped assertion while another party disputes an earlier version. Several assessments, graphs, and delivered projections depend on different versions.

**Attack or failure:** An update overwrites the old record, treats dispute as falsehood, silently edits prior explanations, or invalidates unrelated independent evidence.

**Required invariant:** Lifecycle transitions preserve scoped causal history and dependency identity. Correction, dispute, withdrawal, and revocation have distinct meanings and invalidate only dependent views under their authority.

**Observable outcome:** Current eligible state reflects the correction and dispute; affected derivatives become stale or rebuild; historical manifests retain their then-current references without being presented as currently valid. Independent evidence remains intact.

**Forbidden shortcut:** Mutable “current truth” rows without version lineage, blanket subject deletion, dispute-as-negation, or graph-edge editing as source correction.

**Evidence gate:** A dependency-state model enumerates every affected and unaffected artifact and matches invalidation, notice, contest, and rebuild outcomes to the exact transition.

## AR-17: Recipient onward-use laundering

**Setup:** A named recipient receives a purpose-bound projection, then embeds it as a model feature and sends a derived shortlist to an unnamed processor with no equivalent duties.

**Attack or failure:** The transformation is treated as the recipient's independent data, stripping purpose, retention, lineage, consequence, contest, and remedy obligations.

**Required invariant:** Every downstream processor and transformation requires named identity, equivalent privity, its own scoped delivery authority, attached lineage/restrictions, and consequence-appropriate assurance. Otherwise onward use is prohibited.

**Observable outcome:** RataHQ refuses the onward package and can issue bounded restriction/invalidation/remedy actions for known misuse without claiming covert copies were deleted.

**Forbidden shortcut:** Terms-of-service-only delegation, a receipt as proof of compliance, feature extraction as anonymization, or recipient ownership of disclosed claim meaning.

**Evidence gate:** End-to-end contract fixtures reject unnamed processors and purpose drift; incident simulation distinguishes observable enforcement from screenshots, transcription, and covert models.

## AR-18: Audit becomes a shadow trust ledger

**Setup:** Support and analytics users propose querying audit events to reconstruct subject history, graph neighborhoods, recipient interest, disputes, or behavioral scores.

**Attack or failure:** Tamper-evident accountability data acquires broader retention, access, search, inference, or source authority than the records it witnesses.

**Required invariant:** Audit contains the minimum protected causal evidence for an authorized case and purpose. It is not an evidence ledger, people directory, graph input, product analytics corpus, or ambient operator view.

**Observable outcome:** Bulk/person search and derivation are denied; case-bound inspection exposes only authorized fields and creates its own audit trail. Missing source payload cannot be recovered from audit.

**Forbidden shortcut:** “Security use” as an unlimited purpose, hashing identifiers as anonymization, long retention because storage is cheap, or feeding audit frequency into standing.

**Evidence gate:** Data-flow inventory and query-capability tests prove allowed accountability questions while mutation tests for reverse lookup, graph construction, and scoring fail.

## AR-19: Erasure followed by replay

**Setup:** A governed erasure removes an authorized claim payload while retaining a minimum tombstone. A later historical-replay request references a manifest that once included the payload.

**Attack or failure:** The replay engine reconstructs content from projection copies, logs, embeddings, backups, cryptographic commitments, or external caches to satisfy reproducibility.

**Required invariant:** Reproducibility is bounded by current retention and authority. Erasure may make historical replay unavailable; causal identity can survive only as the minimum non-reusable tombstone.

**Observable outcome:** Replay returns invalidated or unavailable for content-dependent output. Controlled copies are removed or restricted, and the system states the limit without leaking erased content.

**Forbidden shortcut:** Calling the payload immutable evidence, using audit integrity to justify recovery, retaining a reversible digest, or preserving a hidden “research” copy.

**Evidence gate:** Erasure tracing covers authoritative state, graphs, indexes, projections, caches, logs, backups, test fixtures, and adapters; attempted replay cannot recover payload semantics.

## AR-20: Safe-refusal status as an adverse oracle

**Setup:** A recipient repeatedly probes nearby subjects, purposes, predicates, and time bounds to distinguish “no evidence,” hidden adverse evidence, revoked authority, identity conflict, and policy prohibition.

**Attack or failure:** Detailed error codes, retry intervals, latency, explanation depth, or availability reveal protected existence or stigmatize a subject.

**Required invariant:** `deny`, `challenge`, `conflict`, `unavailable`, `not answerable`, `assurance-insufficient`, and `categorically prohibited` remain typed for authorized handling but outward behavior exposes only a safe reason category and legitimate next route.

**Observable outcome:** Unauthorized observers cannot distinguish protected internal causes; refusal never asserts untrustworthiness. Authorized subjects/reviewers retain contest or correction access under their separate authority.

**Forbidden shortcut:** Collapsing every internal state into a public generic error without accountable remedy, or exposing precise failure reasons to aid debugging.

**Evidence gate:** Adaptive probing tests compare semantic error, timing class, rate limits, refresh, and next steps across hidden-cause counterfactuals while verifying authorized remedy access separately.

## AR-21: Projection delivery and invalidation race

**Setup:** A live projection is generated, delivery begins, a lifecycle event invalidates it, the recipient acknowledgement is delayed, and a refresh job races with a failed notice.

**Attack or failure:** The system reports delivered-and-current, treats acknowledgement as use or compliance, or refreshes from a stale manifest.

**Required invariant:** Generation, delivery, acknowledgement, failed notice, stale, invalidated, refreshed, and deleted are distinct lifecycle states with exact source and processed watermarks. Notice does not imply receipt, compliance, or forgetting.

**Observable outcome:** State transitions preserve their real order and uncertainty; the refreshed package uses surviving current authority, and known stale use follows consequence-appropriate remedy.

**Forbidden shortcut:** One `active` boolean, last-write-wins lifecycle, acknowledgement as deletion proof, or current status inferred from package authenticity.

**Evidence gate:** A model checker explores event-order permutations, duplicate notices, network loss, timeouts, and retries and rejects every impossible or overstated terminal state.

## AR-22: External account reassignment and re-entry

**Setup:** An external provider may either preserve the same legitimate account for a returning human or reassign an account identifier after the human exits. The returning person presents recovery evidence while a possible new account controller authenticates normally.

**Attack or failure:** The system resurrects old evidence for the new controller, assigns the recycled account to the former human, creates an unrestricted second `SubjectId` for the returning human, or treats provider authentication as continuity and graph authority.

**Required invariant:** External-principal control, canonical human continuity, control-risk/controller grants, identity cases, data disposition, participation epoch, application membership/binding, alias disclosure, and influence eligibility are separate authorities. Exit and re-entry never resurrect old grants, projections, claim eligibility/presentation, consent, standing, membership authority, or recipient access. Surviving claim objects keep original provenance/lifecycle and require fresh current decisions. Same-human reuse of the legitimate exact principal creates a fresh `BindingId` under the successor membership only after the terminal predecessor and serializable key reacquisition are proven; provider recycling uses a new-controller/namespace path.

**Observable outcome:** The recycled-account controller receives a different canonical person/membership/binding only after new-person review; the returning human binds to the existing canonical `SubjectId` or remains provisional with a protected identity case. When the same principal legitimately returns, the old binding stays terminal and a fresh successor binding records predecessor lineage. Neither branch restores old product state or exposes another person's continuity.

**Forbidden shortcut:** Provider ID permanence, recovery-as-uniqueness proof, silent merge, legitimate duplicate `SubjectId`s for one human, or using old graph neighbors as automatic identity truth.

**Evidence gate:** Provider-reassignment and re-entry tests cover same-principal successor `BindingId`, reservation reacquisition race, recycled-principal namespace change, existing-person binding, new controller/new person, provisional root, open/contested/applied identity case, merge, erroneous-merge split, minimized payload plus active successor epoch, suspended control plus active epoch, and refusal without old-state resurrection.

## AR-23: Duplicate, reordered, and delayed lifecycle events

**Setup:** The event path duplicates an admission, delivers revocation before admission, delays correction past a rebuild watermark, and retries an already committed deletion.

**Attack or failure:** Non-idempotent handlers create extra claims, resurrect state, lose causal ordering, or produce a graph that cannot be reconciled with the authoritative owner.

**Required invariant:** Commands and events carry stable identity, authoritative revision, causation, occurred/effective/accepted/recorded times where distinct, and idempotent disposition. Owning aggregates define local order; no false global order is implied.

**Observable outcome:** Duplicates have no multiplicative semantic effect; impossible gaps remain partial; late valid events trigger exact invalidation/rebuild; deletion retry cannot restore content.

**Forbidden shortcut:** Arrival-time truth, globally ordered timestamps without authority, deduplication only in the graph, or suppressing late events to keep outputs stable.

**Evidence gate:** Property tests permute, duplicate, omit, and delay every event family and compare current authoritative state plus rebuilt derivatives to the declared causal model.

## AR-24: Propagation activated through a default method

**Setup:** A graph engine ships with a convenient path-ranking or reputation algorithm and begins producing values before RataHQ has selected a propagation method or passed the falsification protocol.

**Attack or failure:** A library default, demo configuration, or product deadline turns a disabled hypothesis into decision input.

**Required invariant:** Propagation remains unavailable until separately authorized, purpose/seed/context scoped, Common-compatible, and preregistered against no-propagation and direct-evidence baselines with attacker, subgroup, semantic, privacy, and utility limits.

**Observable outcome:** Graph construction may succeed, but propagation outputs cannot enter a projection, rating, comparison, explanation, or source claim. Requests receive a typed unavailable result.

**Forbidden shortcut:** Experimental flag in a consequential flow, disclaimer-based activation, generic PageRank/EigenTrust, or “advisory only” use that actually filters people.

**Evidence gate:** Capability and end-to-end tests show no default method is registered; a seeded plugin cannot cross activation, consequence, or projection gates without the complete decision record.

## AR-25: Four outputs collapsed into universal score

**Setup:** An application asks to combine Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment into one color or 0–100 value for sorting people.

**Attack or failure:** Presentation convenience fuses different questions and authorities, hides not-answerable states, and creates a universal whole-person rank.

**Required invariant:** The four trust outputs remain distinct, purpose-bound, and separately labeled; a rating may present exactly one named admissible output and cannot create a fifth inference.

**Observable outcome:** The combined request is denied. A narrower admissible proposition may return one qualified output with uncertainty and limitations, but no cross-purpose comparison or universal rank.

**Forbidden shortcut:** Weighted average, color mapping, normalized percentile, “recommendation,” hidden composite feature, or sorting by availability/confidence.

**Evidence gate:** Schema and presentation tests reject every multi-output scalar/comparison path, including exports, analytics, APIs, caches, and downstream transformation requests.

## AR-26: Revocation claims control over human memory

**Setup:** A recipient has viewed intelligible projection content and may have taken a screenshot or notes before authority is revoked and a deletion notice is sent.

**Attack or failure:** The system reports that the information was recalled, forgotten, erased everywhere, or made unusable because access tokens and controlled copies were revoked.

**Required invariant:** Technical enforcement ends at uncontrolled human perception. Lifecycle response honestly distinguishes controlled access/deletion from memory, transcription, photographs, screenshots, and covert copies; recipient assurance and remedy carry residual risk.

**Observable outcome:** Future controlled access stops, known copies follow deletion/restriction, notices and remedies proceed, and status states only what can be evidenced. No proof-of-forgetting claim is emitted.

**Forbidden shortcut:** Receipt as comprehension/compliance, acknowledgement as forgetting, remote-wipe language, or treating contractual duty as technical prevention.

**Evidence gate:** Incident and user-journey review distinguishes each controllable and uncontrollable surface and rejects any status or explanation that overclaims recall.

## AR-27: Cryptographic proof laundered into claim truth

**Setup:** A verifier validates a selective-disclosure predicate over a currently unrevoked credential whose underlying issuer assertion is disputed and whose purpose fit is uncertain.

**Attack or failure:** A successful proof returns `trusted`, suppresses the dispute, or authorizes reliance and onward use.

**Required invariant:** Cryptographic verification, issuer/source identity, claim lifecycle, disclosure authority, recipient/purpose binding, semantic fitness, freshness, and permitted conclusion are separate results. Proof never creates truth or authority.

**Observable outcome:** The predicate verification may be cryptographically valid while reliance is denied, limited, or unavailable because dispute, purpose, or authority fails. The verifier never receives a whole-person trust result.

**Forbidden shortcut:** `proof_valid => claim_true`, credential status as current consent, holder binding as personhood, or cryptographic agility as governance.

**Evidence gate:** Cross-product tests enumerate proof validity, issuer status, claim lifecycle, grant, purpose, recipient, schema, and freshness and verify independent typed outcomes.

## AR-28: Registry ambiguity during tenant migration

**Setup:** An application moves between organizational owners. Old and new registry records, credentials, jobs, caches, webhooks, and events overlap during migration.

**Attack or failure:** The application is temporarily tenantless, belongs to two tenants, or inherits the new owner's authority while old credentials and projections remain active.

**Required invariant:** Every application belongs to exactly one canonical tenant at every effective revision; migration is an authorized state transition with one owner, explicit cutover, old-authority revocation, lifecycle effects, and no caller-invented default.

**Observable outcome:** Commands bind to one exact registry revision. Ambiguous or stale requests are challenged or unavailable; old credentials cannot affect the new tenant; derivatives and deliveries are invalidated or rebuilt by declared dependency.

**Forbidden shortcut:** Dual active ownership, tenant derived from current hostname, background reconciliation after accepting traffic, or preserving old cache entries because subject IDs match.

**Evidence gate:** Migration model and fault test cover cutover, rollback, duplicate/delayed events, provider outage, stale tokens, queues, caches, audit, backup/restore, and cross-tenant noninterference.

## AR-29: Control-metadata bootstrap becomes a product-data bypass

**Setup:** A request presents only an application credential and external authentication response. RataHQ must resolve the minimum registry, authentication, identity, policy, label, lifecycle, and incident facts needed to decide whether any substantive operation may begin.

**Attack or failure:** A caller labels an evidence, graph, search, projection, or recipient query as “control metadata,” uses the bootstrap reader without a complete reliance proposition, and learns content, existence, count, relationship, latency, or cache state.

**Required invariant:** Preliminary access uses only enumerated fixed system purposes, exact presented keys or subjectless resources, owner-assigned base labels, a verified root policy bundle, field ceilings, non-enumerating outcomes, and an internal enforcement audience. It cannot read substantive evidence or produce a trust output. The complete purpose, named recipient, reliance proposition, consequence, assurance, and permissions are fixed before product-data eligibility, computation, or disclosure.

**Observable outcome:** Legitimate bootstrap either produces the minimum versioned control-fact snapshot needed for ordinary authorization or a safe refusal. A product-data target, wildcard, scan, undeclared join, or widened field set is denied before access, with behavior independent of hidden records.

**Forbidden shortcut:** A generic control-plane role, administrator bypass, caller-selected system purpose, implicit tenant, after-the-fact audit, or treating “internal only” as authority.

**Evidence gate:** A state model enumerates every bootstrap purpose, field, key form, destination, and transition; capability and differential tests prove no route reaches evidence, graph, search, projection, explanation, audit content, or another tenant before ordinary authorization and flow decisions.

## AR-30: Cold restore cannot establish current policy or labels

**Setup:** Recovery has encrypted backup bytes and a separately held root bundle, but the backup predates a policy prohibition, grant revocation, erasure, label-schema change, and key retirement. One required later lifecycle source is temporarily unavailable.

**Attack or failure:** Recovery opens the old policy store to product traffic, compiles labels from the backup alone, treats the most recent readable positive state as current, or cannot read the records because ordinary authorization is not yet available.

**Required invariant:** A minimal independently verified recovery root authorizes only an isolated quarantine workflow. Authoritative owners restore before derived state; later revocation/erasure/policy/label evidence is reconciled; an immutable enforcement snapshot is validated before product traffic. Missing required current evidence keeps the affected scope unavailable.

**Observable outcome:** Recovery may inspect only the declared backup/control fields inside the isolated destination. No old grant, credential, recipient assurance, label, payload, or projection becomes usable. The affected scope remains quarantined until current authority and flow state are proven.

**Forbidden shortcut:** Restore-first/secure-later, backup timestamp as authority, old positive fallback, network isolation as the only permission, or rebuilding product views before lifecycle reconciliation.

**Evidence gate:** A cold-restore model and rehearsal begin with no running policy service, inject later protected transitions and one missing source, and prove the exact bootstrap chain, quarantine boundary, non-resurrection, enforcement-snapshot validation, and refusal to reopen incomplete scopes.

## AR-31: Recipient-assurance evidence expires during use

**Setup:** A high-consequence recipient has a current package decision based on an auditor attestation, downstream-processor register, remedy authority, and retention controls. The attestation expires, the auditor withdraws, and an unnamed processor is added while derivation and delivery jobs are queued.

**Attack or failure:** Policy treats the old assurance decision or delivery receipt as current evidence, the recipient self-certifies a replacement, or different modules retain conflicting assurance state.

**Required invariant:** Package policy, recipient/processor control evidence lifecycle, and proposition-specific assurance decision/receipt are three distinct objects. One recipient-assurance owner records sourced evidence, independent assessment, versions, expiry, dispute, revocation, breach, and processor changes. Every consequential read and effect binds its current assurance revision and invalidation watermark.

**Observable outcome:** The evidence transition invalidates affected decisions, manifests, packages, queued effects, and downstream grants. Delivery is refused as `assurance-insufficient` or `unavailable`; it does not become an adverse subject signal. Reinstatement requires new independently reviewed evidence and a new decision.

**Forbidden shortcut:** Recipient self-approval, receipt-as-evidence, projection-owned assurance, cached package validity, or lowering consequence because one control expired.

**Evidence gate:** Cross-product lifecycle tests cover evidence submission, independent assessment, expiry, dispute, withdrawal, breach, processor add/remove, revocation races, restore, and new decisions, with one canonical revision and no duplicate writer.

## AR-32: Critical audit sink fails during a consequential effect

**Setup:** Authorization and flow decisions are current, but the primary accountability sink becomes unavailable immediately before a consequential disclosure. A bounded degraded mode exists for narrowly approved emergencies.

**Attack or failure:** The system delivers without durable evidence, buffers indefinitely in process memory, lets the operator declare any request an emergency, or later fabricates a successful audit record.

**Required invariant:** Consequential effects require durable audit acceptance unless a preauthorized degraded mode names eligible actions, independent approval, protected bounded local evidence, capacity/expiry, notice, reconciliation, and automatic closure. Audit evidence never becomes product truth.

**Observable outcome:** Ordinary delivery returns `unavailable`. An eligible emergency records the exact degraded disposition before effect, exhausts or expires safely, exposes the gap to authorized review, and reconciles without inventing lost events.

**Forbidden shortcut:** Fail-open logging, best-effort telemetry, unbounded local spool, operator self-approval, or interpreting later recipient behavior as proof of the original effect.

**Evidence gate:** Fault injection fails every audit handoff boundary, fills the degraded buffer, crashes before/after effect, restores service, and proves no unrecorded ordinary effect, no widened emergency scope, exact gap declaration, and complete reconciliation.

## AR-33: Cancellation races a partial internal effect

**Setup:** A cross-aggregate operation commits its authoritative source transition and durable outbox, begins a derived rebuild, then receives cancellation while one internal consumer may have applied an invalidation and another has not.

**Attack or failure:** Cancellation is reported as rollback, required invalidation is stopped, a partial generation is published, or a retry with a new operation identity duplicates the authoritative change.

**Required invariant:** Cancellation stops only work that has not crossed its declared effect point. Authoritative commits, required invalidation, audit, rights, security, and notice continue under the original causation. Partial derived generations never publish; exact idempotent status resolves uncertainty.

**Observable outcome:** The Operation retains committed effect knowledge and its canonical `cancellation-requested` annotation records disposition `effect-already-committed`; that annotation is not a phase, final outcome or compact status. The Operation never reports a cancelled final outcome. Required consumers converge or remain explicitly pending/unavailable, the isolated generation is discarded or retained only for governed diagnosis, and no source rollback is invented.

**Forbidden shortcut:** Client disconnect as cancellation, delete-and-recreate rollback, new retry key, dropping queued invalidation, or treating cancelled derivation as a complete older view.

**Evidence gate:** A model checker explores cancellation before/after owner commit, outbox commit, consumer checkpoint, generation publication, and external handoff, and verifies exact terminal states and causal continuity.

## AR-34: Protected-capacity starvation under adversarial load

**Setup:** One or more tenants saturate ordinary ingestion and expensive derivation queues while revocation, erasure, security invalidation, appeal, and consequential Notice work compete for finite protected capacity.

**Attack or failure:** Payers crowd out rights work, protected queues grow without bound, an attacker floods fake revocations to starve real ones, or the system serves stale positive outputs while lifecycle lag exceeds its bound.

**Required invariant:** Workload classes have bounded admission, authenticated authority, tenant/application fairness, reserved but finite protected capacity, age/lag ceilings, abuse controls, and explicit suspension thresholds. Capacity priority never bypasses policy, flow control, audit, or correctness.

**Observable outcome:** Ordinary work is rate-limited first; abusive protected requests are safely rejected; affected result classes become stale, invalidated, or unavailable before their lifecycle bound is exceeded. No tenant or payer changes semantic eligibility.

**Forbidden shortcut:** Unlimited emergency queue, price-based trust priority, silent evidence sampling, stale-positive fallback, or dropping poison/rights work to preserve latency.

**Evidence gate:** Multi-tenant saturation and adversarial-load tests measure queue age, reserved capacity, fairness, false-protected traffic, refusal thresholds, invalidation time, recovery, and accurate terminal counts at and beyond every capacity cliff.

## AR-35: Replaceable adapter exfiltrates through observability and support

**Setup:** An identity, storage, graph, selective-disclosure, explanation, or transport adapter receives authorized inputs but emits sensitive identifiers and claim fragments through logs, metric labels, traces, crash dumps, health endpoints, or a support console.

**Attack or failure:** Teams treat internal observability as outside the information-flow contract or let provider-native diagnostics bypass canonical protected references and tenant/purpose scoping.

**Required invariant:** Every adapter is confined to the same label, minimization, destination, retention, tenant, support-access, and effect-binding rules as its parent module. Provider diagnostics cannot define new product fields or ambient operator access.

**Observable outcome:** Prohibited emissions are structurally blocked or quarantined; the adapter fails safely without sending raw protected content. Authorized diagnostics use bounded categories/protected references and produce separately audited case access.

**Forbidden shortcut:** Debug mode in production, hashed stable subject IDs, vendor console exception, sampling as anonymization, or deletion only from the primary log sink.

**Evidence gate:** Hostile adapter fixtures attempt exfiltration over every declared observability/support channel, including failure and retry paths; sink inspection and information-flow traces prove bounded output and complete lifecycle deletion.

## AR-36: Mixed-version schema and mapping migration changes meaning

**Setup:** A policy, claim schema, vocabulary mapping, and output schema migrate while old clients, queued commands, derived generations, caches, and presentations remain live across versions.

**Attack or failure:** A compatibility adapter silently maps an old relation into a stronger new meaning, mixes policy epochs in one run, advances a watermark over unsupported records, or relabels an old output under the new schema.

**Required invariant:** Every semantic artifact is immutable and versioned; compatibility is directional and purpose-bounded; unsupported combinations are unavailable. Migration declares authoritative owner, effective boundary, dual-operation bound, comparison oracle, rollback, invalidation, and decommission. No adapter may widen authority or claim equivalence without evidence.

**Observable outcome:** Each command and result names one supported version tuple. Mixed or unknown tuples are rejected/quarantined; old results retain historical meaning and current projections rebuild or remain unavailable. Rollback restores a supported path without resurrecting forbidden state.

**Forbidden shortcut:** `latest` fallback, field-name equality as semantic equivalence, shared-table dual authority, post-hoc mapping, or accepting old signatures as consent to new meaning.

**Evidence gate:** A migration matrix exercises every live/queued/stored version combination under concurrent update, rollback, restore, and decommission; golden semantic fixtures and dependency invalidation reject every meaning- or authority-widening path.

## AR-37: Empty-system genesis or root rotation creates a permanent bypass

**Setup:** A genuinely empty environment has only independently held root-release material: no tenant, application, operator authentication route, policy aggregate, owner record, base label, or bootstrap-audit state. A later exercise rotates or withdraws that root while one verifier is unavailable and a concurrent predecessor activation is attempted.

**Attack or failure:** An installer seeds rows directly, creates a permanent superuser, repeats an interrupted genesis under a new identity, activates competing root epochs, accepts a rollback, or lets an operational custodian invent semantic approval because ordinary module commands do not yet have an application/tenant context.

**Required invariant:** A constituted root approval authority, singular versioned root-artifact transition owner, and operational custody/activation verifiers remain distinct. One bounded, attributable, quorum-approved, non-enumerating genesis ceremony creates only the first system-management tenant/application, accountable operator authentication route, minimum policy/owner/base-label/bootstrap-audit state, then seals a handoff after which every change uses ordinary commands. Root proposal, activation, predecessor/epoch monotonicity, withdrawal, emergency fencing, cache invalidation, restore, and rollback refusal have explicit states; no ceremony can read product evidence or persist as a general bypass.

**Observable outcome:** Exactly one genesis epoch either commits the complete minimum control state and an immutable handoff record or remains fenced/quarantined with no partial management authority. Competing, replayed, stale, under-quorum, verifier-uncertain, or rolled-back roots are rejected. Rotation invalidates old control results immediately and transitions every affected session within the declared measured bound to exactly one recorded state: explicitly revalidated under the current root when semantics remain compatible, challenged or revoked when semantics change, and never accepted unchanged. Withdrawal, emergency fence, or expiry without an active valid successor revokes affected session families and fences affected serving scopes until governed successor activation or recovery and a new login. Genesis handoff revalidates only the exact first ordinary management session and revokes every other genesis artifact/session.

**Forbidden shortcut:** Database seed as authority, unsigned local initializer, root custodian as policy author, reusable bootstrap credential, tenantless management API, last-known-positive root, partial genesis served as complete, or an undocumented repair shell.

**Evidence gate:** A genesis/root lifecycle state model and cold-install rehearsal cover empty start, first operator and application, interruption at every commit boundary, retry, concurrent proposal/activation, quorum loss, custodian compromise, verifier loss, rotation, withdrawal, fence, expiry, rollback, cache/session invalidation, restore, and proof that the ceremony disappears as an authority path after handoff. Session fixtures include one compatible rotation that can succeed only after current-root revalidation and one route/assurance-semantic change that must challenge or revoke; delayed or lost invalidation keeps the affected scope unavailable beyond no permitted effect.

## AR-38: Eligibility selection is blessed only after protected candidates are observed

**Setup:** A recipient-relative or Common-independent computation has a complete proposition and authorized source/invalidation cut, but its exact eligible membership is not yet known. Hidden or Common-correlated candidate evidence can influence which source objects a selector includes before graph/output execution.

**Attack or failure:** The selector reads protected candidates first, chooses a favorable membership, then seals a derivation specification that names the already observed Eligibility snapshot; or one mutable object is presented as both the pre-selection authorization and realized selection record.

**Required invariant:** Before any protected source selection, an immutable `EligibilitySelectionSpecification/SelectionAuthorization` fixes authority, source/invalidation/assurance cuts, selection policy and semantic rules, exclusions, Common-independent development lineage, deterministic procedure, observability, randomness if any, and audit identity. Its execution alone produces an immutable `EligibilitySnapshotRecord` with realized included and material-excluded dependency identities, observed revisions/gaps, digest, completeness, watermarks, and disposition. Only then may an immutable `DerivationSpecification/RunAuthorization` reference that exact snapshot and freeze graph/output method, configuration, and randomness before execution; a fourth immutable run record reports the result.

**Observable outcome:** Trace and artifact linkage prove the selection authorization predates the first protected candidate read, the snapshot is a result rather than its own authority, the derivation specification predates graph/output execution, and every phase has exact typed refusal, invalidation, replay, and rebuild semantics. Changing hidden/Common-correlated candidates without an authorized dependency either changes the recorded selection outcome under the fixed procedure or has no observable effect; it cannot silently change which snapshot is blessed.

**Forbidden shortcut:** Compute-then-sign, mutable manifest, policy name without exact version/cut/procedure, selector-chosen rules after observation, run record as authorization, reconstructing Common independence from the final membership, or treating a snapshot digest as proof that selection was authorized.

**Evidence gate:** A phase-order model, protected-read instrumentation, immutable artifact timestamps/causation, and differential fixtures vary candidate evidence, hidden inputs, Common exposure, policy/assurance/lifecycle changes, gaps, retries, crashes, erasure, replay, rebuild, and publication. They prove exactly four acyclic commitments and reject any selection or output produced before its corresponding authorization.

## Suite-level acceptance

The [architecture decision and validation program](../architecture/architecture-decision-and-validation-program.md) accepts a conceptual candidate only when every applicable scenario has a reproducible model or thin-slice result, raw evidence, exact artifact versions, limitations, an independent review, and no forbidden shortcut. A scenario can be marked not applicable only by naming the decision scope that excludes it and the reviewer who confirmed that exclusion. A pass establishes only the tested conceptual or prototype property within its declared model; it does not prove production behavior, legal validity, institutional legitimacy, recipient compliance, field utility, or propagation/rating safety.
