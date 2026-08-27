# Gates: information flow, projection, selective disclosure, and explanation

Scope: Define purpose-bound flow enforcement and minimal, contextual, accountable disclosure without confusing cryptographic validity, provenance, access, or explanation with truth.

- [x] P1: `information-flow-and-disclosure-enforcement.md` composes ordinary authorization with secrecy/integrity labels, explicit declassification/endorsement, delegation, conflict separation, audit and enforcement limits while using a separate fixed-purpose control-metadata bootstrap.
  CHECK: test -f knowledge/architecture/information-flow-and-disclosure-enforcement.md && rg -n 'Authorization and flow control|Secrecy|Integrity|Declassification|Endorsement|Delegation|Conflict|Enforcement limit' knowledge/architecture/information-flow-and-disclosure-enforcement.md
  EXPECT: Matching flow-control anchors.
  EVIDENCE: Exact anchors and the privacy checker pass. The card now links owner-assigned base labels and the non-circular bootstrap, limits it to preliminary exact control reads, and still requires matching ordinary authority/flow decisions before substantive access or effect.

- [x] P2: Flow policy covers stores, processes, queues, caches, logs, metrics, exports, support, backups and timing while explicitly ending technical enforcement at uncontrolled human receipt.
  CHECK: rg -n 'stores|processes|queues|caches|logs|metrics|exports|support|backups|timing|human memory' knowledge/architecture/information-flow-and-disclosure-enforcement.md
  EXPECT: Matching noninterference/limit anchors.
  EVIDENCE: Complete-path coverage is explicit at information-flow-and-disclosure-enforcement.md:77-83 and the human-memory limit at :93-97; the CHECK exited 0.

- [x] P3: `projection-and-selective-disclosure.md` separates authoritative claims, projection packages, verifier presentations, receipts and notices; cryptographic mechanisms sit behind a replaceable adapter.
  CHECK: test -f knowledge/architecture/projection-and-selective-disclosure.md && rg -n 'Authoritative claim|Projection package|Verifier presentation|Receipt|Notice|Selective-disclosure adapter' knowledge/architecture/projection-and-selective-disclosure.md
  EXPECT: Matching projection-layer anchors.
  EVIDENCE: The artifact matrix is at projection-and-selective-disclosure.md:20-30 and the replaceable adapter contract at :60-68; the CHECK exited 0.

- [x] P4: Projection handles unlinkability limits, correlation surfaces, predicates, freshness, revocation, replay, verifier binding, crypto agility, offline use and a non-cryptographic baseline.
  CHECK: rg -n 'Unlinkability|Correlation|Predicate|Freshness|Revocation|Replay|Verifier|Crypto.agility|Offline|Non-cryptographic' knowledge/architecture/projection-and-selective-disclosure.md
  EXPECT: Matching selective-disclosure anchors.
  EVIDENCE: Baseline, predicate, correlation, verifier, agility, and offline rules are explicit at projection-and-selective-disclosure.md:68-98; the CHECK exited 0.

- [x] P5: `contextual-explanation-contract.md` defines recipient/purpose-specific explanation criteria, provenance fidelity, uncertainty, counterfactual limits, protected details, comprehension evaluation and refusal.
  CHECK: test -f knowledge/architecture/contextual-explanation-contract.md && rg -n 'Usage context|Faithfulness|Uncertainty|Counterfactual|Protected detail|Comprehension|Refusal' knowledge/architecture/contextual-explanation-contract.md
  EXPECT: Matching explanation anchors.
  EVIDENCE: The required explanation criteria and failure rules are present at contextual-explanation-contract.md:20-87; the CHECK exited 0.

- [x] P6: The three cards pass OKF validation and integrated reread finds no claim that provenance, a signature, credential validity, authorization, selective disclosure or explanation establishes truth.
  CHECK: python3 scripts/okf_lint.py knowledge && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this|signature proves truth|credential validity proves truth|authorization proves truth|provenance proves truth' knowledge/architecture/information-flow-and-disclosure-enforcement.md knowledge/architecture/projection-and-selective-disclosure.md knowledge/architecture/contextual-explanation-contract.md; then exit 1; else echo PRIVACY_PROJECTION_CLEAN; fi
  EXPECT: /OKF 0\.2 VALID/ and /PRIVACY_PROJECTION_CLEAN/
  EVIDENCE: OKF/index validation, privacy checker, credential-truth mutation, and exact forbidden-language scan pass. Integrated reread confirms that bootstrap is not product authority, assurance decisions/receipts are not evidence, and human receipt remains the technical enforcement boundary.
