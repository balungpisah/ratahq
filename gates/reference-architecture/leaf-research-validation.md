# Gates: architecture research, decision programme, and stress scenarios

Scope: Preserve the exact NeuroArxiv evidence boundary, turn it into falsifiable architecture decisions, and attack the selected path before implementation.

- [x] R1: `reference-architecture-research.md` records greenfield mode, decision packet, categories, phrases, window, screened count, two-wave isolated reading, six papers, read levels and numeric scores.
  CHECK: test -f knowledge/prior-art/reference-architecture-research.md && rg -n 'Greenfield|Decision packet|cs.DB|cs.DC|cs.CR|cs.MA|cs.HC|twelve-year|46|two.*wave|8\.5/10|6/10' knowledge/prior-art/reference-architecture-research.md
  EXPECT: Matching search/provenance anchors.
  EVIDENCE: Exact CHECK matched Greenfield/decision/search anchors, the twelve-year window, 46 screened candidates, the two-wave isolation record, and endpoint scores 8.5/10 through 6/10.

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

- [x] R5: `architecture-stress-scenarios.md` contains at least twenty structured scenarios with ID, setup, attack/failure, required invariant, observable outcome, forbidden shortcut and evidence gate.
  CHECK: test -f knowledge/trust/architecture-stress-scenarios.md && test "$(rg -c '^## AR-[0-9]{2}:' knowledge/trust/architecture-stress-scenarios.md)" -ge 20 && rg -n 'Setup:|Attack or failure:|Required invariant:|Observable outcome:|Forbidden shortcut:|Evidence gate:' knowledge/trust/architecture-stress-scenarios.md
  EXPECT: At least twenty IDs and all structured fields.
  EVIDENCE: Structural count found 28 unique AR IDs and exactly 28 occurrences of each of the six required fields; scenario checker returned REFERENCE ARCHITECTURE SCENARIOS: complete.

- [x] R6: Cards pass OKF validation; scenario coverage includes every named threat family; four-pass reread finds no paper laundering, metric invention, production claim or placeholder.
  CHECK: python3 scripts/okf_lint.py knowledge && rg -n 'authority bypass|cross-tenant|hidden-link|declassification|stale|partial|rebuild|restore|selective disclosure|correlation|explanation|malicious method|unknown commit' knowledge/trust/architecture-stress-scenarios.md && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this|papers prove RataHQ|production-ready' knowledge/prior-art/reference-architecture-research.md knowledge/architecture/architecture-decision-and-validation-program.md knowledge/trust/architecture-stress-scenarios.md; then exit 1; else echo RESEARCH_VALIDATION_CLEAN; fi
  EXPECT: Matching threat anchors and /RESEARCH_VALIDATION_CLEAN/
  EVIDENCE: `python3 scripts/okf_lint.py knowledge` returned OKF 0.2 VALID; exact threat search matched every family; clean-language search returned RESEARCH_VALIDATION_CLEAN; semantic/authority, privacy/adversarial, state/recovery, and evidence/language rereads found no blocker.
