# Gates: architecture research, decision programme, and stress scenarios

Scope: Preserve the exact NeuroArxiv evidence boundary, turn it into falsifiable architecture decisions, and attack the selected path before implementation.

- [x] R1: `reference-architecture-research.md` records greenfield mode, decision packet, historical search summary and its reproducibility limits, two-wave isolated reading, six exact inspectable finalists, read levels and numeric scores.
  CHECK: test -f knowledge/prior-art/reference-architecture-research.md && rg -n 'Greenfield|Decision packet|twelve-year|46 unique candidates|not independently reproducible|six exact finalist|two.*wave|8\.5/10|6/10' knowledge/prior-art/reference-architecture-research.md
  EXPECT: Matching search/provenance anchors.
  EVIDENCE: The exact check and research checker pass. The card now calls 46 historical run accounting, lists missing raw-query/ledger artifacts, disclaims completeness and reproducibility, and limits inspectable evidence to the six exact finalist IDs/read notes.

- [x] R2: Every finalist has exact arXiv ID/version, title, authors, direct URL, mechanism, strength, borrow, limitation/trap, inspected evidence, fit and score; abstract-only reads remain labeled.
  CHECK: rg -n '1506\.04391v3|2004\.05297v2|2207\.09950v2|2401\.08196v1|2206\.10847v3|2211\.01179v3|Abstract-only|Full-text' knowledge/prior-art/reference-architecture-research.md
  EXPECT: All six exact-paper/read-level anchors.
  EVIDENCE: Exact CHECK matched all six versioned IDs and both read-level labels; manual evidence pass confirmed every finalist has all required fields and no abstract-only detail exceeds inspected text.

- [x] R3: Research selects one path, names source-supported versus synthesis versus intuition, explains runner-up losses, states the load-bearing risk, avoid list, first conceptual step and open empirical thread.
  CHECK: rg -n 'Selected path|Source-supported|RataHQ synthesis|Untested intuition|Runner-up|Load-bearing risk|Avoid|First conceptual step|Open empirical thread' knowledge/prior-art/reference-architecture-research.md
  EXPECT: Matching convergence anchors.
  EVIDENCE: Exact CHECK matched all convergence anchors; semantic reread confirmed one selected path, six runner-up dispositions, disabled propagation/rating, and one falsifiable open empirical thread.

- [x] R4: `architecture-decision-and-validation-program.md` specifies decision packets, candidate comparison, thin-slice model/prototype evidence, reversibility, acceptance/rejection, expiry and review without authorizing implementation now.
  CHECK: test -f knowledge/architecture/architecture-decision-and-validation-program.md && rg -n 'Decision packet|Candidate comparison|Thin-slice|Reversibility|Acceptance|Rejection|Expiry|does not authorize implementation' knowledge/architecture/architecture-decision-and-validation-program.md
  EXPECT: Matching decision-program anchors.
  EVIDENCE: Exact CHECK matched every required decision-program anchor; the card includes immutable packets, no-change comparison, six thin slices, conjunctive acceptance, mandatory rejection, expiry triggers, and an explicit no-implementation boundary.

- [x] R5: `architecture-stress-scenarios.md` contains exactly the stable IDs AR-01 through AR-36, each with setup, attack/failure, required invariant, observable outcome, forbidden shortcut and evidence gate.
  CHECK: python3 scripts/check_reference_architecture.py knowledge --check scenarios
  EXPECT: /REFERENCE ARCHITECTURE SCENARIOS: complete/
  EVIDENCE: The checker proves one each of AR-01 through AR-36, all six fields per scenario, and the declared threat anchors. AR-29 through AR-36 cover bootstrap, cold restore, assurance lifecycle, critical audit degradation, cancellation after partial effect, protected-capacity starvation, adapter exfiltration, and mixed-version migration.

- [x] R6: Cards pass OKF validation; scenario coverage includes every named threat family; integrated reread finds no paper laundering, metric invention, production claim or placeholder.
  CHECK: python3 scripts/okf_lint.py knowledge && rg -n 'authority bypass|cross-tenant|hidden-link|declassification|stale|partial|rebuild|restore|selective disclosure|correlation|explanation|malicious method|unknown commit' knowledge/trust/architecture-stress-scenarios.md && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this|papers prove RataHQ|production-ready' knowledge/prior-art/reference-architecture-research.md knowledge/architecture/architecture-decision-and-validation-program.md knowledge/trust/architecture-stress-scenarios.md; then exit 1; else echo RESEARCH_VALIDATION_CLEAN; fi
  EXPECT: Matching threat anchors and /RESEARCH_VALIDATION_CLEAN/
  EVIDENCE: OKF/index validation, research/scenario checks, exact-paper mutation, stable-ID mutation, and forbidden-language scan pass. Human reread keeps paper claims within inspected evidence, broad-search provenance honestly bounded, and scenario presence explicitly distinct from behavioral proof.
