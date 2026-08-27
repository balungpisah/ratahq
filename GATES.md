# Gates: RataHQ OKF 0.2 conceptual foundation

Scope: A complete, navigable, conformant knowledge foundation for a global typed trust substrate with contextual outputs, person control, semantic containment, attack resistance, edge applications, and prior-art lineage without prematurely choosing production architecture.

- [ ] G1: Every current review-rectification leaf and integration gate is satisfied with evidence; original gates remain historical records rather than current proof.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/review-rectification/leaf-governance-reliance.md gates/review-rectification/leaf-standing-disclosure.md gates/review-rectification/leaf-semantics-propagation.md gates/review-rectification/leaf-integration.md
  EXPECT: /ALL MET/
  EVIDENCE: pending

- [x] G2: The complete knowledge bundle conforms to the repository's OKF 0.2 and house-rule checker.
  CHECK: python3 scripts/okf_lint.py knowledge
  EXPECT: /OKF 0\.2 VALID/
  EVIDENCE: OKF 0.2 VALID

- [x] G3: The bundle contains no unfinished placeholder language.
  CHECK: if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge; then exit 1; else echo NO_PLACEHOLDERS; fi
  EXPECT: NO_PLACEHOLDERS
  EVIDENCE: NO_PLACEHOLDERS

- [x] G4: The root index provides complete progressive disclosure over every concept document.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage
  EXPECT: /INDEX COVERAGE: complete/
  EVIDENCE: INDEX COVERAGE: complete | OKF 0.2 VALID

- [x] G5 (historical, superseded by G15): The two unpreserved passport-first review summaries had an explicit disposition register.
  CHECK: test -f knowledge/prior-art/cold-review-reconciliation.md && rg -n 'Review A was the better discovery audit|Review B was the better calibration pass|B F3 original' knowledge/prior-art/cold-review-reconciliation.md
  EXPECT: Three matching disposition lines.
  EVIDENCE: Historical record only. The reconciliation register reports both review summaries, but their full texts are absent and this gate is not current readiness evidence. G15 governs the preserved trust-model review.

- [x] G6: Disclosure selection is nondeceptive and protected inputs obey a determinate noninterference or restricted-process contract without hidden adverse signaling.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check disclosure
  EXPECT: /DISCLOSURE CONTRACT SHAPE: present/
  EVIDENCE: `DISCLOSURE CONTRACT SHAPE: present`; S16/S17 require counterfactual noninterference, fixed frame and completeness-fact authority, and the Restricted-process boundary. Completeness-leak and protected-penalty mutants are rejected.

- [x] G7: Purpose limits survive delivery as recipient duties rather than presentation wishes internal to RataHQ.
  CHECK: rg -n 'Conditions of receipt|RataHQ.s duty on misuse|RataHQ refuses integrations' knowledge/passport/recipient-duties.md
  EXPECT: Receipt conditions, misuse duties, and refusal policy are all present.
  EVIDENCE: Recipient duties cover purpose, semantic-depth preservation, recombination, onward use, retention, lifecycle notices, audit, complaint, remedy, and incompatible-integration refusal while stating technical recall limits honestly.

- [x] G8: All current concepts are navigable and the complete bundle remains structurally conformant.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh
  EXPECT: /INDEX COVERAGE: complete/ and /OKF_LINTER_TESTS_OK/
  EVIDENCE: `INDEX COVERAGE: complete`, `OKF 0.2 VALID`, and `OKF_LINTER_TESTS_OK` passed after cold-review rectification; verbatim Markdown sources below `references/` are validated as readable sources, not misclassified as concepts.

## Trust-ledger rebase

- [x] G9: The north star, problem, boundary, vocabulary, and founding laws make trust cold-start across social boundaries the core; job-market use is explicitly an edge application.
  CHECK: rg -n 'Trust earned somewhere should help|trust cold-start|edge application|global substrate' knowledge/vision/north-star.md knowledge/vision/problem.md knowledge/vision/product-boundary.md knowledge/vision/vocabulary.md knowledge/vision/founding-laws.md
  EXPECT: Core vision terms appear across all five vision surfaces.
  EVIDENCE: The five vision surfaces now say “Trust earned somewhere should help a person begin somewhere new,” define the trust cold-start, distinguish global substrate from universal meaning, and place the job-market passport at the edge.

- [x] G10: The model separates the durable trust ledger, derived typed trust graph, Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment without treating trust as stored human worth.
  CHECK: rg -n 'Trust ledger|Typed trust graph|Network standing|Recipient-relative trust|Evidence sufficiency' knowledge/trust/*.md
  EXPECT: All five canonical concepts are defined in the trust spine.
  EVIDENCE: The six-layer trust model is defined once, each of the four outputs has its own deep card, and the synthesis forbids merging them into one unlabeled score.

- [x] G11: Global Markov computation is a documented hypothesis with explicit seeds, typed transitions, contextual filtering, restart/attenuation, versioning, attack limits, and no selected production formula.
  CHECK: rg -n 'p_\{t\+1\}|seed|typed transition|restart|attenuation|version|hypothesis|not selected' knowledge/trust/markov-propagation-hypothesis.md
  EXPECT: The hypothesis contains every required mechanism and limitation.
  EVIDENCE: The candidate equation, construction obligations, two projection modes, attack limits, reproducibility envelope, baselines, and validation evidence are explicit; the card states that the formula is not selected.

- [x] G12: ESCO is preserved as prior art and specified as a versioned occupational vocabulary pack that constrains semantic travel without becoming RataHQ's universal ontology.
  CHECK: rg -n 'ESCO|vocabulary pack|semantic containment|not.*universal ontology|version' knowledge/ontology/*.md knowledge/prior-art/*.md
  EXPECT: ESCO's role, boundary, versioning, and lineage are all explicit.
  EVIDENCE: Grid's ESCO-first and implemented ISCO-08 lineage is recorded separately from RataHQ's decision; ESCO is a versioned occupational pack alongside other packs, and mappings are governed derived claims.

- [x] G13: Constitutional governance gives mandates a legitimate root, separates powers, assigns decision rights and precedence, and resists both self-declared malicious communities and captured incumbents.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check governance
  EXPECT: /GOVERNANCE CONTRACT SHAPE: present/
  EVIDENCE: GOVERNANCE CONTRACT SHAPE: present

- [x] G14: Structured adversarial and honest scenarios cover all original and cold-review journeys with actors, reliance proposition, authorities, expected state, privacy, lifecycle, remedy, and explicit failure criteria.
  CHECK: python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md
  EXPECT: /SCENARIOS: 30\/30 present/ and /STRUCTURED FIELDS: complete/ and /REQUIRED THREATS: complete/
  EVIDENCE: `SCENARIOS: 30/30 present`, `STRUCTURED FIELDS: complete`, `REQUIRED THREATS: complete`, and `SEMANTIC CONTRACTS: 7/7 guarded`; S01–S30 carry all eight fields and six inventory/semantic mutants are rejected.

- [x] G15: Historical review and rebase claims are qualified to the evidence actually preserved; both cold-review reports are immutable source material and all 27 original plus eight follow-on findings/notes have dispositions.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check findings
  EXPECT: /REVIEW FINDINGS: 27\/27 disposed/, /FRESH REVIEW FINDINGS: 8\/8 disposed/, and /HISTORICAL CLAIMS: qualified/
  EVIDENCE: `REVIEW FINDINGS: 27/27 disposed`, `FRESH REVIEW FINDINGS: 8/8 disposed`, and `HISTORICAL CLAIMS: qualified`. The reports are verbatim at 1,098 and 432 lines; the latter SHA-256 is `454fa34d75afc7d1b070c38a023d25d6b206710b37ea2d5dd189f8e1c8dda504`. Pre-Git claims remain testimony, not proof.

- [x] G16: Job-market material remains complete and navigable under an application layer rather than being deleted or mistaken for the core product.
  CHECK: test -f knowledge/applications/job-market.md && rg -n 'edge application|external job-market|hiring' knowledge/applications/job-market.md
  EXPECT: The job-market edge card exists and retains its boundary.
  EVIDENCE: The application card preserves the three information cadences, purpose-bound application view, ratings boundary, ESCO occupational containment, external integration boundary, recipient accountability, and the living-CV lineage.

- [x] G17: Research claims are labeled source-supported, RataHQ synthesis, or untested intuition, and propagation has precommitted success and rejection criteria including no-propagation as a valid winner.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check research
  EXPECT: /RESEARCH CLAIM LABELS: present/ and /FALSIFICATION CONTRACT SHAPE: present/
  EVIDENCE: `RESEARCH CLAIM LABELS: present` and `FALSIFICATION CONTRACT SHAPE: present`; the protocol preregisters independent outcomes, baselines, graph families, attacker budgets, minimum useful benefit, rejection ceilings, fairness, leakage, explanation fidelity, and no propagation.

- [x] G18: The rebased bundle is conformant, fully indexed, placeholder-free, internally linked, and its deterministic tests pass.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && python3 scripts/check_rebase.py knowledge && python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md && bash scripts/test_rebase_checks.sh && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge; then exit 1; else echo NO_PLACEHOLDERS; fi
  EXPECT: /INDEX COVERAGE: complete/, /OKF 0.2 VALID/, /OKF_LINTER_TESTS_OK/, /REBASE COVERAGE: complete/, /SCENARIOS: 30\/30 present/, /STRUCTURED FIELDS: complete/, /REBASE_CHECK_TESTS_OK/, and /NO_PLACEHOLDERS/
  EVIDENCE: `INDEX COVERAGE: complete`, `OKF 0.2 VALID`, `OKF_LINTER_TESTS_OK`, `REBASE COVERAGE: complete (36/36)`, `CORE JOB-MARKET LEAKS: 0`, `SCENARIOS: 30/30 present`, `STRUCTURED FIELDS: complete`, `REQUIRED THREATS: complete`, `REBASE_CHECK_TESTS_OK`, and `NO_PLACEHOLDERS` all passed together after rectification.

- [ ] G19: A fresh independent review of the repaired baseline reports no blockers, and every remaining major is explicitly bounded outside the conceptual-architecture entry contract.
  CHECK: python3 scripts/check_final_review.py review-evidence.json
  EXPECT: /FINAL REVIEW ARTIFACT: verified/ and /REVIEW BLOCKERS: 0/
  EVIDENCE: pending

## Cold-review rectification

- [x] G20: The 1,098-line cold adversarial review is preserved verbatim inside the repository with baseline and provenance.
  CHECK: test -f knowledge/references/ratahq-okf-0.2-cold-adversarial-review.md && test "$(wc -l < knowledge/references/ratahq-okf-0.2-cold-adversarial-review.md | tr -d ' ')" -eq 1098 && rg -n 'f5567a110333737d70e0dff06fda94c3a75abbd9|Not ready\.|B1 —|M16 —|MIN5 —|N2 —' knowledge/references/ratahq-okf-0.2-cold-adversarial-review.md
  EXPECT: Matching baseline, verdict, and terminal finding markers.
  EVIDENCE: Repository copy is exactly 1,098 lines and `cmp -s` against `/tmp/ratahq-okf-review.L2RmjN/ratahq-okf-0.2-cold-adversarial-review.md` reported `REVIEW_VERBATIM_OK`; baseline, verdict, B1, M16, MIN5, and N2 markers are present.

- [x] G21: A bounded reliance proposition determines the entrusted act, expected behavior, parties, conditions, exposure, reversibility, consequence, and exact decision before evidence or graph selection.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check reliance
  EXPECT: /RELIANCE PROPOSITION SHAPE: present/
  EVIDENCE: `RELIANCE PROPOSITION SHAPE: present`; its field-to-policy table governs evidence, graph eligibility, output, recipient duty, and validation, while its exhaustive consequence table maps three classes to three minimum assurance packages with strictest-factor precedence and separate refusal dispositions.

- [x] G22: Network standing has explicit noninterchangeable modes covering input universe, derivation basis, purpose, visibility, privacy, comparability, exit, explanation, and withholding.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check standing
  EXPECT: /NETWORK STANDING MODE SHAPES: present/
  EVIDENCE: `NETWORK STANDING MODE SHAPES: present`; Common standing uses the common public universe and a `limited-reversible` public discovery-viewer proposition, Purpose-relative projection uses its separately authorized private view, and Internal experiment cannot affect treatment.

- [x] G23: The semantic object model, bounded substantive assessment, negative and conflict roles, and dependency lifecycle remove the fourth-output and copied-evidence ambiguities.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check objects
  EXPECT: /SEMANTIC OBJECT MODEL SHAPE: present/ and /ASSESSMENT OUTPUT SHAPE: present/ and /NEGATIVE SIGNAL CONTRACT SHAPE: present/
  EVIDENCE: `SEMANTIC OBJECT MODEL SHAPE: present`, `ASSESSMENT OUTPUT SHAPE: present`, and `NEGATIVE SIGNAL CONTRACT SHAPE: present`; copied wrappers retain one upstream dependency and ratings present rather than author conclusions.

- [x] G24: Semantic route composition is conservative and executable at the conceptual level, with discovery barriers, purpose intersection, incompatibility, cycles, hops, and path-level approval.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check mappings
  EXPECT: /SEMANTIC PATH ALGEBRA SHAPE: present/
  EVIDENCE: `SEMANTIC PATH ALGEBRA SHAPE: present`; S02 and the paired surgeon/software example carry only discoverable evidence through related edges, never standing, conclusions, or priors. The attenuated-related-prior mutant is rejected.

- [x] G25: Identity plurality, common-control influence, post-exit state, direct-experience confounding, uncertainty response, recipient assurance, and lifecycle-delivery failure all have explicit contracts.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check lifecycle
  EXPECT: /IDENTITY INFLUENCE SHAPE: present/ and /NONPARTICIPANT STATE SHAPE: present/ and /DIRECT EXPERIENCE SHAPE: present/ and /RECIPIENT ASSURANCE SHAPE: present/ and /DELIVERY FAILURE SHAPE: present/
  EVIDENCE: `IDENTITY INFLUENCE SHAPE: present`, `NONPARTICIPANT STATE SHAPE: present`, `DIRECT EXPERIENCE SHAPE: present`, `RECIPIENT ASSURANCE SHAPE: present`, and `DELIVERY FAILURE SHAPE: present`. Hidden linkage requires deliberate authorization or a class-wide rule; exit cannot restore a person surface; direct experience is not independent validation; uncertainty response stays distinct from adverse inference; assurance and notice failure have explicit refusal/remedy states.

- [x] G26: Status metadata separates normative stability, mechanism maturity, and evidence level; no card is architecture-ready merely because its law is agreed.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check status
  EXPECT: /STATUS AXES: present/
  EVIDENCE: `STATUS AXES: present` and `COVERAGE VOCABULARY: present`; every concept has valid independent axes and none uses `mechanism_maturity: architecture_ready`.

- [ ] G27: Current gates execute transitively, historical gates are labeled historical, and structural checks make no semantic-completeness claim.
  CHECK: bash scripts/test_all_gates.sh
  EXPECT: /ALL_CURRENT_GATES_OK/
  EVIDENCE: pending

- [x] G28: The repaired bundle is structurally conformant, fully indexed, placeholder-free, regression-tested, and cleanly separates knowledge foundation from conceptual architecture.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && python3 scripts/check_rebase.py knowledge && python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md && python3 scripts/check_review_rectification.py knowledge --check all && bash scripts/test_rebase_checks.sh
  EXPECT: /OKF 0\.2 VALID/, /REVIEW RECTIFICATION SHAPES: present/, and /REBASE_CHECK_TESTS_OK/
  EVIDENCE: The full pre-review suite emitted `INDEX COVERAGE: complete`, `OKF 0.2 VALID`, `OKF_LINTER_TESTS_OK`, `REBASE COVERAGE: complete (36/36)`, `SCENARIOS: 30/30 present`, `SEMANTIC CONTRACTS: 7/7 guarded`, `REVIEW RECTIFICATION SHAPES: present`, `REBASE_CHECK_TESTS_OK`, `NO_PLACEHOLDERS`, and clean diff whitespace. G19 remains independently open.
