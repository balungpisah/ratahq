# Gates: RataHQ OKF 0.2 conceptual foundation

> **This is a historical record.** It says what each gate checked on its own date, not what holds
> today. Many scripts it names are deleted, among them the decision checkers and everything for
> the standing-propagation research. To read or run one, check out commit `e2f0662`, the last commit
> on `main` that has them all. What is checked today is listed in the [README](README.md).

## 2026-09-05 independent code audit

This audit has its own evidence ledger at `audit/2026-09-05/GATES.md` and work contract at `audit/2026-09-05/PLAN.md`. Historical readiness checkboxes below are not evidence of this audit. Its remediation handoff closed 2026-09-08 (see [audit/README.md](audit/README.md)); this file is the OKF 0.2 conceptual-foundation gate ledger and stays at the root because checkers resolve it by path.

Scope: A complete, navigable, conformant knowledge foundation for a global typed trust substrate with contextual outputs, person control, semantic containment, attack resistance, edge applications, and prior-art lineage without prematurely choosing production architecture.

## Running these checks

`CHECK:` lines that invoke `"$UNLAZY_GATE_CHECK"` need an external gate-runner that is **not
part of this repository**: it is a personal tooling skill (`unlazy`) held by the author. Point
`UNLAZY_GATE_CHECK` at `scripts/gate-check.mjs` inside a checkout of that tool, or read the
gate files directly — each one states its own `CHECK`, `EXPECT` and `EVIDENCE` in plain text
and can be evaluated by hand.

Nothing in the repository's own aggregate gates depends on it. Those are listed in the
[README](README.md) and run under `scripts/`. Historical references to `search_arxiv.py`
likewise name an external literature-search tool, recorded so the provenance of a citation is
traceable, not so a reader can re-run it.

## Gate interpretation

Local development remains open: synthetic/development experiments, implementation, testing and isolated exact-commit review may proceed without external organizations, protected state or a production ceremony. The `ABANDON` dispositions below use the gate checker's explicit honest-exit mechanism: they remove obsolete or deferred requirements from the active local stop condition without marking them complete.

The **release-only boundary** remains fail-closed. Before protected-state access, held-out execution or production authorization, the applicable v6 leaf ledgers must be reopened and satisfied with their named external evidence. A green root ledger therefore means “no active local-development blocker”; it does not authorize protected-state access, a held-out run or production release.

An external dependency never excuses leaving safe local preparation undone inside an active track. Work each track to the local evidence boundary, label the exact remainder as local or external, use isolated subagent review where appropriate, and defer only the irreducibly external proof. A deferred track may resume at any time without waiting for its external provider.

- [x] G1: Every current review-rectification leaf and integration gate is satisfied with evidence; original gates remain historical records rather than current proof.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/review-rectification/leaf-governance-reliance.md gates/review-rectification/leaf-standing-disclosure.md gates/review-rectification/leaf-semantics-propagation.md gates/review-rectification/leaf-integration.md
  EXPECT: /ALL MET/
  EVIDENCE: `gate-check.mjs --status` reports `ALL MET (28 met)` across the four current rectification leaves after the d97594f repair; original gate files remain machine-labeled historical records.

- [x] G2: The complete knowledge bundle conforms to the repository's OKF 0.2 and house-rule checker.
  CHECK: python3 scripts/okf_lint.py knowledge
  EXPECT: /OKF 0\.2 VALID/
  EVIDENCE: OKF 0.2 VALID

- [x] G3: Current concept cards contain no unfinished marker language; verbatim source reports are excluded from this authorship check.
  CHECK: if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge --glob '!**/references/**'; then exit 1; else echo NO_PLACEHOLDERS; fi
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
  EVIDENCE: DISCLOSURE CONTRACT SHAPE: present

- [x] G7: Purpose limits survive delivery as recipient duties rather than presentation wishes internal to RataHQ.
  CHECK: rg -n 'Conditions of receipt|RataHQ.s duty on misuse|RataHQ refuses integrations' knowledge/passport/recipient-duties.md
  EXPECT: Receipt conditions, misuse duties, and refusal policy are all present.
  EVIDENCE: Recipient duties cover purpose, semantic depth, recombination, onward use, lifecycle, audit, complaint, and remedy while admitting recall limits. Common viewers additionally need per-target grants and may not enumerate, reverse-search, delegate, republish, shortlist, or reconstruct the value inside material use; incompatible integrations are refused.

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
  CHECK: rg -n 'Trust ledger|Typed trust graph|Network standing|Recipient-relative trust|Evidence sufficiency|Bounded substantive assessment' knowledge/trust/*.md
  EXPECT: The ledger and graph layers plus all four output concepts are defined in the trust spine.
  EVIDENCE: The six-layer model and four outputs remain separate. Common is subject-presented orientation; material/high recipient derivation now requires runtime removal plus precommitted Common-blind design-selection lineage. Runtime cleanup cannot erase Common-informed selection, while coincidental equality may pass only with independent lineage. Sufficiency and assessment remain orthogonal, and ratings present one output only.

- [x] G11: Global Markov computation is a documented hypothesis with explicit seeds, typed transitions, contextual filtering, restart/attenuation, versioning, attack limits, and no selected production formula.
  CHECK: rg -n 'p_\{t\+1\}|seed|typed transition|restart|attenuation|version|hypothesis|not selected' knowledge/trust/markov-propagation-hypothesis.md
  EXPECT: The hypothesis contains every required mechanism and limitation.
  EVIDENCE: The candidate equation, construction obligations, two projection modes, attack limits, reproducibility envelope, baselines, and validation evidence are explicit; the card states that the formula is not selected.

- [x] G12: ESCO is preserved as prior art and specified as a versioned occupational vocabulary pack that constrains semantic travel without becoming RataHQ's universal ontology.
  CHECK: rg -n 'ESCO|vocabulary pack|semantic containment|not.*universal ontology|version' knowledge/ontology/*.md knowledge/prior-art/*.md
  EXPECT: ESCO's role, boundary, versioning, and lineage are all explicit.
  EVIDENCE: Grid's ESCO-first and implemented ISCO-08 lineage is recorded separately from RataHQ's decision; ESCO is a versioned occupational pack alongside other packs, and mappings are governed derived claims.

- [x] G13: Constitutional governance gives mandates a legitimate root, separates powers, assigns decision rights and precedence, and defines rules intended to address both self-declared malicious communities and captured incumbents.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check governance
  EXPECT: /GOVERNANCE CONTRACT SHAPE: present/
  EVIDENCE: `GOVERNANCE CONTRACT SHAPE: present`; the charter roots and separates authority. Decision rights assign the pre-result harm inventory/tolerance set, affected-party challenge, independent completeness review, evaluator and like-unit operator roles, plus Common-blind method selection/review and Common-exposed-role exclusions. The wording claims threat-model coverage, not demonstrated capture resistance.

- [x] G14: Structured adversarial and honest scenarios cover all original and cold-review journeys with actors, reliance proposition, authorities, expected state, privacy, lifecycle, remedy, and explicit failure criteria.
  CHECK: python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md
  EXPECT: /SCENARIOS: 37\/37 present/ and /STRUCTURED FIELDS: complete/ and /REQUIRED THREATS: complete/ and /TEXTUAL OUTCOME ANCHORS: 14\/14 present/ and /SEMANTIC REVIEW: human immutable review required/
  EVIDENCE: The checker reports `SCENARIOS: 37/37 present`, complete fields and threats, `TEXTUAL OUTCOME ANCHORS: 14/14 present`, and mandatory immutable human semantic review. S36 distinguishes Common-informed selection from precommitted coincidental equality; S37 rejects single-measure shopping and post-result thresholds.

- [x] G15: Historical review and rebase claims are qualified to preserved evidence; all rejection reports are immutable source material and every finding/note has a disposition.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check findings
  EXPECT: /REVIEW FINDINGS: 27\/27 disposed/, /FRESH REVIEW FINDINGS: 8\/8 disposed/, /IMMUTABLE REVIEW FINDINGS: 3\/3 disposed/, /A9919E5 FINAL REVIEW FINDINGS: 8\/8 disposed/, /D97594F COLD REVIEW FINDINGS: 4\/4 disposed/, and /HISTORICAL CLAIMS: qualified/
  EVIDENCE: The checker reports 27/27, 8/8, 3/3, 8/8, and 4/4 dispositions plus qualified historical claims. Five rejection reports remain verbatim with checked line counts and SHA-256 identities; none is reused as favorable readiness evidence.

- [x] G16: Job-market material remains complete and navigable under an application layer rather than being deleted or mistaken for the core product.
  CHECK: test -f knowledge/applications/job-market.md && rg -n 'edge application|external job-market|hiring' knowledge/applications/job-market.md
  EXPECT: The job-market edge card exists and retains its boundary.
  EVIDENCE: The application card preserves the three information cadences, purpose-bound application view, ratings boundary, ESCO occupational containment, external integration boundary, recipient accountability, and the living-CV lineage.

- [x] G17: Research claims are labeled source-supported, RataHQ synthesis, or untested intuition, and propagation has precommitted success and rejection criteria including no-propagation as a valid winner.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check research
  EXPECT: /RESEARCH CLAIM LABELS: present/ and /FALSIFICATION CONTRACT SHAPE: present/
  EVIDENCE: Research/falsification shape checks pass. The protocol preregisters a complete material-harm inventory and one like-unit envelope/tolerance per applicable effect, with strictest-effect failure, without choosing measures, formulas, data, confidence levels, or numeric thresholds. No-propagation remains a first-class winner and effectiveness remains unvalidated.

- [x] G18: The rebased bundle is conformant, fully indexed, placeholder-free, internally linked, and its deterministic tests pass.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && python3 scripts/check_rebase.py knowledge && python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md && bash scripts/test_rebase_checks.sh && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge --glob '!**/references/**'; then exit 1; else echo NO_PLACEHOLDERS; fi
  EXPECT: /INDEX COVERAGE: complete/, /OKF 0.2 VALID/, /OKF_LINTER_TESTS_OK/, /REBASE COVERAGE: complete/, /SCENARIOS: 37\/37 present/, /TEXTUAL OUTCOME ANCHORS: 14\/14 present/, /SEMANTIC REVIEW: human immutable review required/, /REBASE_CHECK_TESTS_OK/, and /NO_PLACEHOLDERS/
  EVIDENCE: The full command reports index coverage complete, `OKF 0.2 VALID`, linter tests passing, rebase 36/36 with zero core leaks, 37/37 scenarios, 14/14 textual anchors with the human-review disclaimer, `REBASE_CHECK_TESTS_OK`, and no placeholders.

- [x] G19: A fresh independent review of the repaired baseline reports no blockers, and every remaining major is explicitly bounded outside the conceptual-architecture entry contract.
  CHECK: python3 scripts/check_final_review.py review-evidence.json
  EXPECT: /FINAL REVIEW ARTIFACT: verified/ and /REVIEW BLOCKERS: 0/
  EVIDENCE: The independent review of exact clean commit `afed716db2b84404a466b4a267a382c92a981140` reports `Ready with bounded nonblocking architecture/research gates`, zero blockers, zero majors, two minors, and two notes. Its 456-line repository copy has SHA-256 `482da8c230273595c7373407002f754239bca020f84bdb972564f5138fa30eca`; `check_final_review.py` verifies the immutable baseline, tracked artifact, hash, verdict, and blocker count. MIN-1 and MIN-2 are repaired as reviewed metadata/gate-record corrections; N-1 and N-2 remain explicit boundaries.

## Cold-review rectification

- [x] G20: The 1,098-line cold adversarial review is preserved verbatim inside the repository with baseline and provenance.
  CHECK: test -f knowledge/references/ratahq-okf-0.2-cold-adversarial-review.md && test "$(wc -l < knowledge/references/ratahq-okf-0.2-cold-adversarial-review.md | tr -d ' ')" -eq 1098 && rg -n 'f5567a110333737d70e0dff06fda94c3a75abbd9|Not ready\.|B1 —|M16 —|MIN5 —|N2 —' knowledge/references/ratahq-okf-0.2-cold-adversarial-review.md
  EXPECT: Matching baseline, verdict, and terminal finding markers.
  EVIDENCE: Repository copy is exactly 1,098 lines and `cmp -s` against `/tmp/ratahq-okf-review.L2RmjN/ratahq-okf-0.2-cold-adversarial-review.md` reported `REVIEW_VERBATIM_OK`; baseline, verdict, B1, M16, MIN5, and N2 markers are present.

- [x] G21: A bounded reliance proposition determines the entrusted act, expected behavior, parties, conditions, exposure, reversibility, residual-influence tolerance, consequence, and exact decision before evidence or graph selection.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check reliance
  EXPECT: /RELIANCE PROPOSITION SHAPE: present/
  EVIDENCE: `RELIANCE PROPOSITION SHAPE: present`; the proposition includes a complete pre-result residual-influence tolerance set, per-effect reviewed disposition, strictest-effect precedence, and subject-presented Common access. Material/high derivations require runtime and development independence with Common-blind selection lineage; runtime deletion alone is insufficient.

- [x] G22: Network standing has explicit noninterchangeable modes covering input universe, derivation basis, purpose, visibility, privacy, comparability, exit, explanation, and withholding.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check standing
  EXPECT: /NETWORK STANDING MODE SHAPES: present/
  EVIDENCE: `NETWORK STANDING MODE SHAPES: present`; Common access remains subject-presented, per-target, finite, non-enumerable, and non-bulk. Material/high output must be Common-independent across runtime, candidate choice, tuning, validation, and approval; exposed or unknown lineage fails closed while independently precommitted coincidental equality is allowed.

- [x] G23: The semantic object model, bounded substantive assessment, negative and conflict roles, and dependency lifecycle remove the fourth-output and copied-evidence ambiguities.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check objects
  EXPECT: /SEMANTIC OBJECT MODEL SHAPE: present/ and /ASSESSMENT OUTPUT SHAPE: present/ and /NEGATIVE SIGNAL CONTRACT SHAPE: present/
  EVIDENCE: `SEMANTIC OBJECT MODEL SHAPE: present`, `ASSESSMENT OUTPUT SHAPE: present`, and `NEGATIVE SIGNAL CONTRACT SHAPE: present`; copied wrappers retain one upstream dependency, design-selection lineage is a derivation-provenance facet rather than subject evidence, and ratings present rather than author conclusions.

- [x] G24: Semantic route composition is conservative and executable at the conceptual level, with discovery barriers, purpose intersection, incompatibility, cycles, hops, and path-level approval.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check mappings
  EXPECT: /SEMANTIC PATH ALGEBRA SHAPE: present/
  EVIDENCE: `SEMANTIC PATH ALGEBRA SHAPE: present`; S02 and the paired surgeon/software example carry only discoverable evidence through related edges, never standing, conclusions, or priors. The attenuated-related-prior mutant is rejected.

- [x] G25: Identity plurality, common-control influence, post-exit state, direct-experience confounding, uncertainty response, recipient assurance, and lifecycle-delivery failure all have explicit contracts.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check lifecycle
  EXPECT: /IDENTITY INFLUENCE SHAPE: present/ and /NONPARTICIPANT STATE SHAPE: present/ and /DIRECT EXPERIENCE SHAPE: present/ and /RECIPIENT ASSURANCE SHAPE: present/ and /DELIVERY FAILURE SHAPE: present/
  EVIDENCE: All lifecycle shape lines pass. Authorized control counts once; unresolved control exposes a complete pre-result material measure set, per-measure envelopes/tolerances, reviewed immaterial dispositions, and strictest-effect failure. Exit/re-entry, recovery, direct experience, uncertainty, assurance, delivery failure, and remedy boundaries remain explicit.

- [x] G26: Status metadata separates normative stability, mechanism maturity, and evidence level; no card is architecture-ready merely because its law is agreed.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check status
  EXPECT: /STATUS AXES: present/
  EVIDENCE: `STATUS AXES: present` and `COVERAGE VOCABULARY: present`; every concept has valid independent axes and none uses `mechanism_maturity: architecture_ready`.

- [x] G27: Current gates execute transitively, historical gates are labeled historical, and structural checks make no semantic-completeness claim.
  CHECK: bash scripts/test_all_gates.sh
  EXPECT: /ALL_CURRENT_GATES_OK/
  EVIDENCE: `test_all_gates.sh` reports `ALL_CURRENT_GATES_OK` after independently replaying OKF/index validation, linter fixtures, rebase and scenario checks, all review dispositions, current leaf gates, mutation tests, final-review artifact verification, wiring, placeholder, and diff-hygiene checks. Textual tools continue to disclaim semantic completeness.

- [x] G28: The repaired bundle is structurally conformant, fully indexed, placeholder-free, regression-tested, and cleanly separates knowledge foundation from conceptual architecture.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && python3 scripts/check_rebase.py knowledge && python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md && python3 scripts/check_review_rectification.py knowledge --check all && bash scripts/test_rebase_checks.sh
  EXPECT: /OKF 0\.2 VALID/, /REVIEW RECTIFICATION SHAPES: present/, and /REBASE_CHECK_TESTS_OK/
  EVIDENCE: Combined checks pass: OKF/index, linter fixtures, rebase 36/36, scenarios 37/37, textual anchors 14/14 with mandatory human review, all 27+8+3+8+4 rejection dispositions, six preserved reports, expanded additive/replacement mutants, wiring, placeholders, and diff hygiene. The separate final entry decision records the passing G19 review and keeps conceptual readiness distinct from empirical or operational validation.

## Production-readiness documentation expansion

- [x] G29: The platform shell assigns every major runtime responsibility to a deep module with a small interface, explicit invariants, failure states, ownership, and technology-selection boundary.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-readiness/leaf-platform-identity.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay verifies all P1–P7 gates across eight architecture cards; the leaf gate checker reports `ALL MET (7 met)`.

- [x] G30: Tenant/application registration and external-account binding explicitly support one canonical human linked to many namespaced app/OAuth/direct-signup principals, with governed uncertainty and duplicate resolution.
  CHECK: python3 scripts/check_production_readiness.py knowledge --check identity
  EXPECT: /IDENTITY AND TENANCY CONTRACT: complete/
  EVIDENCE: `check_production_readiness.py --check identity` and its negative fixtures pass. One human has one intended canonical `SubjectId`, many application memberships, one owning tenant per application, no authoritative installation, and governed provisional/duplicate/merge/split repair.

- [x] G31: Security, privacy, data governance, cryptographic custody, compliance evidence, abuse response, and incident handling have owned readiness contracts and fail-closed states.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-readiness/leaf-security-data-governance.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay verifies all S1–S6 gates across six operations cards; the leaf gate checker reports `ALL MET (6 met)`.

- [x] G32: Reliability, observability, capacity, deployment, migration, rollback, disaster recovery, support, vendor dependency, and software-supply-chain obligations have measurable evidence gates.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-readiness/leaf-delivery-operations.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay verifies all O1–O7 gates across seven operations cards; the leaf gate checker reports `ALL MET (7 met)`.

- [x] G33: A canonical production-readiness checklist covers product, governance, architecture, security, privacy, data, reliability, delivery, testing, operations, support, compliance, and retirement without confusing documentation with implementation.
  CHECK: python3 scripts/check_production_readiness.py knowledge --check checklist && bash scripts/test_production_readiness_checks.sh
  EXPECT: /PRODUCTION READINESS CHECKLIST: complete/ and /READINESS STATES: explicit/
  EVIDENCE: The checker verifies exactly 40 unique expected readiness capabilities, ten nonblank cells per row, allowed row states, all required domains, five distinct lifecycle states, explicit applicability/exception evidence, and the rule that documentation cannot establish production readiness. Negative fixtures reject missing/duplicate rows, blank owner/gate/failure/expiry/re-review cells, unknown states, and weakened identity/authentication contracts.

- [x] G34: The expanded Zettelkasten is fully indexed, internally linked, structurally conformant, and passes all prior and new deterministic checks without claiming semantic proof.
  CHECK: bash scripts/test_production_docs.sh
  EXPECT: /ALL_PRODUCTION_DOCUMENTATION_GATES_OK/
  EVIDENCE: The aggregate runner replays the complete prior foundation suite, OKF/index validation, production contract checker and negative fixtures, all four production leaf ledgers (25/25 gates), SHA/baseline-bound review evidence, placeholder scan, and diff hygiene; it reports `ALL_PRODUCTION_DOCUMENTATION_GATES_OK` while retaining the human-review limitation.

- [x] G35: A fresh independent immutable review finds no blocker or unresolved major in the expanded production-readiness documentation contract.
  CHECK: python3 scripts/check_production_review.py production-review-evidence.json
  EXPECT: /PRODUCTION DOCUMENTATION REVIEW: verified/ and /REVIEW BLOCKERS: 0/
  EVIDENCE: The independent review of exact clean commit `419b97ebff8d4114acfa2b5452b0fd927f771d8a` reports `Ready for implementation planning with bounded nonblocking implementation/validation gates`, 0 blockers, 0 majors, 3 repaired minors, and 4 retained notes. The verbatim 385-line report and SHA-256 are tracked and machine-verified.

## Research-backed reference architecture

- [x] G36: RataHQ has a concise, research-bounded set of architectural principles that preserves every founding law while ruling out graph-first, score-first, credential-first, blockchain-first, and topology-first shortcuts.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/reference-architecture/leaf-foundations-modules.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay reports `ALL MET (26 met)`. Foundations now include separated Root Release Authority/record ownership/custody/activation verification, one-use genesis and irreversible handoff, plus the independently verified fixed-purpose control bootstrap and restore contract while retaining all 22 principles and topology-neutral planes.

- [x] G37: Authority and data flow through a small set of deep modules whose interfaces, owned state, forbidden decisions, errors, consistency and test surfaces are explicit without implying microservices.
  CHECK: python3 scripts/check_reference_architecture.py knowledge --check modules
  EXPECT: /REFERENCE ARCHITECTURE MODULES: complete/
  EVIDENCE: The module checker reports complete across exactly thirteen modules and all seven interface fields. Authority/policy owns the root transition record without becoming an external/fourteenth product-data module; graph eligibility/derivation owns four immutable phase records as derived lineage; recipient assurance and Audit/accountability boundaries remain singular.

- [x] G38: Authoritative lifecycle, derived views, invalidation, deterministic replay, full rebuild, incremental maintenance, watermarks, partial failure and disaster restoration form one coherent state model.
  CHECK: python3 scripts/check_reference_architecture.py knowledge --check state
  EXPECT: /REFERENCE ARCHITECTURE STATE MODEL: complete/
  EVIDENCE: The state checker reports complete. Root/genesis transitions serialize with permanent handoff/tombstone and rollback refusal. Selection authorization, realized eligibility, execution authorization and run record are four acyclic immutable artifacts; full rebuild uses that chain. Assurance lifecycle, watermarks and quarantined restore remain explicit.

- [x] G39: Purpose-bound authorization, information-flow defense, projection minimization, selective disclosure, explanation and post-delivery recipient duty compose without treating provenance, credentials or access as truth.
  CHECK: python3 scripts/check_reference_architecture.py knowledge --check privacy
  EXPECT: /REFERENCE ARCHITECTURE PRIVACY AND PROJECTION: complete/
  EVIDENCE: The privacy checker reports complete. Root/genesis cannot read product evidence; preliminary access is exact control metadata; ordinary authorization/flow/audit bind protected eligibility selection before its first candidate read and graph/output execution separately; projection/assurance/proof/receipt truth boundaries remain intact.

- [x] G40: The reference architecture preserves historical arXiv search accounting with explicit reproducibility limits and an inspectable six-finalist evidence boundary, isolated read levels, scores, source-specific traps, selected synthesis, rejected alternatives, load-bearing risk and unresolved empirical question.
  CHECK: python3 scripts/check_reference_architecture.py knowledge --check research
  EXPECT: /REFERENCE ARCHITECTURE RESEARCH: complete/
  EVIDENCE: The research checker reports complete. The card explicitly marks 46 as unreproducible historical accounting because the raw query/candidate ledger is absent; only six exact IDs and recorded read notes form the inspectable evidence boundary, with four full-text and two abstract-only.

- [x] G41: Architecture stress scenarios cover authority bypass, lifecycle/rebuild races, cross-tenant and hidden-link leakage, declassification failure, stale/partial views, malicious methods, selective-disclosure correlation, explanation misuse and restore resurrection.
  CHECK: python3 scripts/check_reference_architecture.py knowledge --check scenarios
  EXPECT: /REFERENCE ARCHITECTURE SCENARIOS: complete/
  EVIDENCE: The scenario checker requires and finds exact stable IDs AR-01 through AR-38, all six fields and every named threat family. AR-37 covers empty install, root lifecycle and non-repeatable handoff; AR-38 covers pre-selection authorization and four-phase ordering. Presence remains conceptual rather than behavioral proof.

- [x] G42: All new cards are indexed, structurally conformant, linked to the reviewed foundation, mutation-tested, placeholder-free, and pass prior and new aggregate checks without claiming semantic proof.
  CHECK: bash scripts/test_reference_architecture.sh
  EXPECT: /ALL_REFERENCE_ARCHITECTURE_GATES_OK/
  EVIDENCE: `bash scripts/test_reference_architecture.sh` reports `ALL_REFERENCE_ARCHITECTURE_GATES_OK` after the prior production suite, 14/14 inventory, OKF/index coverage, 26/26 authored leaf gates, root/selection/scenario mutations, twenty-three review-checker positive/adversarial tests, placeholder scan and diff hygiene. It still prints `SEMANTIC REVIEW: immutable human review required`.

- [x] G43: A fresh independent immutable review finds no blocker or unresolved major in the integrated reference-architecture baseline.
  CHECK: python3 scripts/check_reference_architecture_review.py reference-architecture-review-evidence.json
  EXPECT: /REFERENCE ARCHITECTURE REVIEW: verified/ and /REVIEW BLOCKERS: 0/
  EVIDENCE: The independent third cold review of exact clean commit `de0624890078575a28219bfa054b4ccfa01780cd` reports `Ready for technology-selection planning with bounded nonblocking research/validation gates`, 0 blockers, 0 majors, 2 repaired minors, and 3 retained notes with no unresolved Major IDs. Its verbatim 231-line report has SHA-256 `a0099c8e38792d7f70c3f1148fc4bb0319d946d797bb5bd95eb9f3938bb72eb7`; the evidence checker binds the tracked report, exact baseline, digest, line count, one canonical verdict/count/unresolved declaration, and all five stable finding headings. RA-MIN-07 hardens that checker with 23 tests; RA-MIN-08 gives every root transition an exact bounded session disposition. The entry decision opens technology-selection planning only.

## Primary production language selection

- [x] G44: A bounded greenfield evidence packet compares Rust, Gleam, and Clojure using mechanism prior art, current official documentation, explicit read levels, limitations, and one recommendation.
  CHECK: python3 scripts/check_primary_language_decision.py knowledge --check research
  EXPECT: /PRIMARY LANGUAGE RESEARCH: complete/
  EVIDENCE: The checker verifies the complete 26/26 identifier/title/disposition ledger, exact query commands and widening behavior, `cs.PL`/`cs.SE`/`cs.DC`, four exact arXiv finalists and abstract-only isolated reads, current Rust/Clojure/Gleam/OTP snapshots, one Rust recommendation, risk, and open thread.

- [x] G45: Rust is selected as exactly one primary production language under a stable, safe-first-party, typed-domain profile with explicit Gleam and Clojure dispositions.
  CHECK: python3 scripts/check_primary_language_decision.py knowledge --check decision
  EXPECT: /PRIMARY LANGUAGE DECISION: Rust/
  EVIDENCE: The decision checker verifies Rust, the modular-monolith Cargo workspace, the implemented Rust 1.97.1 pin with Rust 2024 edition, `unsafe_code = "forbid"`, typed domain and failures, deterministic kernel, both rejected alternatives, bounded Kani role, and reassessment/expiry.

- [x] G46: The language decision does not authorize implementation, any unselected stack component, production readiness, or a second language without full admission evidence.
  CHECK: python3 scripts/check_primary_language_decision.py knowledge --check boundary
  EXPECT: /POLYGLOT BOUNDARY: one primary/ and /IMPLEMENTATION STATUS: not authorized/
  EVIDENCE: Six validation rows and the existing nine-part polyglot packet keep domain fit, rebuild, failure, ecosystem, supply chain, maintainer capacity, runtime/framework/store, and second-language claims open until exact evidence exists.

- [x] G47: The two cards and selection status are indexed, structurally conformant, mutation-tested, placeholder-free, and preserve the full reviewed reference-architecture suite.
  CHECK: bash scripts/test_technology_selection.sh
  EXPECT: /ALL_TECHNOLOGY_SELECTION_GATES_OK/
  EVIDENCE: The aggregate runner passes seven negative mutations, OKF/index coverage, the complete prior reference-architecture aggregate, all four language-selection leaf gates, placeholder scan, and diff hygiene while printing planning-only status.

## Authoritative persistence and transaction selection

- [x] G48: A bounded Greenfield packet accounts for 62 unique arXiv records, six isolated abstract reads, four fixed search screens, current PostgreSQL capabilities, and current Rust candidates without claiming exhaustive or production evidence.
  CHECK: python3 scripts/check_persistence_decision.py knowledge --check research
  EXPECT: /PERSISTENCE RESEARCH: complete/
  EVIDENCE: The complete ledger records 29, 0, 21, and 12 unique results; all 62 identifiers appear exactly once with 6 finalist, 28 supporting/trap, and 28 excluded dispositions. The synthesis preserves read levels, source limitations, one recommendation, the load-bearing risk, first step, rejected alternatives, and open workload/operations thread.

- [x] G49: PostgreSQL is selected as the initial authoritative database with relational current state, append-addressable lifecycle history, protected payload separation, operation receipts, causal obligations, and outbox rows in one transaction.
  CHECK: python3 scripts/check_persistence_decision.py knowledge --check decision
  EXPECT: /PERSISTENCE DECISION: PostgreSQL/ and /TRANSACTION MODEL: relational current state plus lifecycle journal and outbox/
  EVIDENCE: The decision selects PostgreSQL 18.6 as a dated evaluation baseline and one logical writable-primary authority. It specifies serializable command attempts, SQLSTATE 40001 retry classification, receipt-based unknown-commit resolution, exact source cuts, scope constraints, RLS defense in depth, durable outbox scans, receiver acceptance evidence, WAL boundaries, and quarantined non-resurrecting restore.

- [x] G50: Full event sourcing and premature distributed or multi-writer persistence are rejected without losing causal history, rebuildability, replaceability, or a measured future reopening path.
  CHECK: python3 scripts/check_persistence_decision.py knowledge --check decision
  EXPECT: /PERSISTENCE DECISION: PostgreSQL/
  EVIDENCE: Current truth is directly inspectable and constrained while lifecycle events remain append-addressable and protected content erasable. EventCore/KurrentDB, FoundationDB/Cockroach-style distribution, logical decoding as primary event source, no-history tables, and blockchain/authenticated-log authority retain explicit dispositions and reassessment conditions.

- [x] G51: Rust persistence and test candidates have exact dated versions and evidence-limited dispositions rather than automatic dependency admission.
  CHECK: python3 scripts/check_persistence_decision.py knowledge --check crates
  EXPECT: /RUST PERSISTENCE CANDIDATES: dispositioned/
  EVIDENCE: SQLx/sqlx-cli 0.9.0, proptest 1.11.0, proptest-state-machine 0.8.0, testcontainers 0.28.0, Diesel 2.3.12, tokio-postgres 0.7.18, outbox-postgres 0.3.0, EventCore 2.0.1, KurrentDB eventstore 4.0.0, and FoundationDB 0.11.0 have explicit preferred, conditional, counter, fallback, reference, or rejection statuses.

- [x] G52: The decision is indexed, linked, mutation-tested, noncontradictory with the language selection, placeholder-free, and preserves every prior technology/reference-architecture gate without authorizing implementation.
  CHECK: bash scripts/test_technology_selection.sh
  EXPECT: /ALL_TECHNOLOGY_SELECTION_GATES_OK/
  EVIDENCE: The aggregate runner replays seven language and ten persistence mutations, complete OKF/index validation, the prior reference-architecture suite, both then-current technology leaf ledgers, placeholder scan, and diff hygiene. At that stage Rust and PostgreSQL were conceptually selected while runtime, framework, external broker, graph engine, cloud, cryptographic suite, physical topology, implementation, and production readiness remained open; later stages select runtime and bounded authentication/crypto profiles without implementation.

## Rust runtime, HTTP, and worker execution selection

- [x] G53: A bounded Greenfield packet accounts for 39 unique arXiv records, five isolated abstract reads, three fixed screens, and current official Rust ecosystem documentation without claiming exhaustive or production evidence.
  CHECK: python3 scripts/check_runtime_execution_decision.py knowledge --check research
  EXPECT: /RUNTIME RESEARCH: complete/
  EVIDENCE: The complete ledger records 14, 20, and 10 unique screen results, five third-screen duplicates, 39 exact unique IDs, 5 finalists, 12 supporting/trap records, and 22 exclusions. The synthesis preserves paper-specific limits, scores, one recommendation, first step, load-bearing risk, alternates, and open execution-envelope thread.

- [x] G54: Tokio is selected as the one async runtime and Axum over Tower as the HTTP adapter under RataHQ-owned supervised cooperative concurrency with durable effects.
  CHECK: python3 scripts/check_runtime_execution_decision.py knowledge --check decision
  EXPECT: /ASYNC RUNTIME DECISION: Tokio/ and /HTTP ADAPTER DECISION: Axum over Tower/ and /EXECUTION MODEL: supervised cooperative concurrency with durable effects/
  EVIDENCE: One runtime per process, one named Supervisor seam, closed subsystem exits, observed panics, joined local fan-out, durable post-commit work, thin HTTP/application ports, and prohibitions on detached/unbounded work define the execution model.

- [x] G55: Disconnect, deadline, cancellation, task abort, blocking work, overload, panic, graceful shutdown, forced termination, and restart cannot manufacture rollback or lose required work silently.
  CHECK: python3 scripts/check_runtime_execution_decision.py knowledge --check decision
  EXPECT: /EXECUTION MODEL: supervised cooperative concurrency with durable effects/
  EVIDENCE: The decision distinguishes six cancellation/effect phases, prohibits generic authoritative timeout/retry/buffer layers, defines work-class/per-tenant early admission, treats started blocking work as unabortable, specifies a seven-phase shutdown protocol, and keeps eleven executable acceptance gates.

- [x] G56: Current runtime, HTTP, supervision, observability, alternate, and verification candidates have exact dated versions and evidence-limited dispositions.
  CHECK: python3 scripts/check_runtime_execution_decision.py knowledge --check ecosystem
  EXPECT: /RUNTIME ECOSYSTEM: dispositioned/
  EVIDENCE: Tokio/Tokio-util/Axum/Tower/Tower HTTP and tracing are selected or preferred candidates; Actix/Poem/Hyper are counter/fallback candidates; Smol/async-std/Glommio are explicitly dispositioned; Tokio-test/Loom/Turmoil remain bounded verification tools.

- [x] G57: Runtime selection is indexed, linked, mutation-tested, noncontradictory with Rust/PostgreSQL, placeholder-free, and preserves prior suites without authorizing implementation or physical topology.
  CHECK: bash scripts/test_technology_selection.sh
  EXPECT: /ALL_TECHNOLOGY_SELECTION_GATES_OK/
  EVIDENCE: The aggregate runner replays eleven runtime, ten persistence, and seven language mutations; complete OKF/index and reference-architecture suites; three then-current technology leaf ledgers; placeholder scan; and diff hygiene. At that stage process placement, TLS/ingress, serialization, identity/crypto, cloud, graph compute, implementation, dependency acceptance, and production readiness remained open; G58–G62 later select bounded authentication/crypto profiles without implementing them.

## Authentication and cryptographic stack selection

- [x] G58: A reproducible Greenfield packet accounts for 27 unique arXiv records and six isolated full-text reads across OAuth/OIDC, passkey/recovery, and crypto-agility lanes while distinguishing paper evidence, architecture inference, and current standards.
  CHECK: python3 scripts/check_authentication_crypto_decision.py knowledge --check research
  EXPECT: /AUTHENTICATION AND CRYPTO RESEARCH: complete/
  EVIDENCE: One preserved zero-result exact OAuth screen, one 11-result direct follow-up, one 7-result passkey screen and one 9-result crypto-lifecycle screen produce 27 exact IDs. The ledger contains 6 finalists, 7 supporting/trap records and 14 exclusions; full-text page/read records, scores, limitations, one recommendation, first step, load-bearing risk, alternates and open threads remain explicit.

- [x] G59: Human authentication, session/token and recovery profiles establish only bounded control facts and preserve explicit many-application external binding, current authorization, root epochs and fail-closed lifecycle.
  CHECK: python3 scripts/check_authentication_crypto_decision.py knowledge --check decision
  EXPECT: /HUMAN AUTHENTICATION: OIDC code plus PKCE and WebAuthn passkeys/ and /SESSION MODEL: opaque PostgreSQL-backed keyed-verifier state/
  EVIDENCE: Registered OIDC routes bind issuer/client/tenant/application/redirect/browser/state/nonce/PKCE; WebAuthn binds RP/origin/challenge/user verification and random non-global handles; opaque session/access records bind current epochs and scope; recovery prefers multiple passkeys plus offline codes under notification and quarantine. None implies personhood, linkage, evidence, graph, rating or disclosure authority.

- [x] G60: Confidential workload authentication, transport cryptography and application custody have selected bounded profiles without generic JWT, crypto helper, master key, silent provider negotiation or vendor lock-in.
  CHECK: python3 scripts/check_authentication_crypto_decision.py knowledge --check decision
  EXPECT: /WORKLOAD AUTHENTICATION: mTLS or private_key_jwt/ and /TLS BASELINE: rustls with AWS-LC/ and /CRYPTO CUSTODY: purpose-level versioned port/
  EVIDENCE: Exact registered workload identities use mTLS or replay-protected private-key assertions and narrowly bound access. rustls/AWS-LC is the one-provider TLS spike baseline with TLS 1.3 preference and bounded TLS 1.2 compatibility. `CryptoCustody`, envelope AAD, stable logical/exact version coordinates, CBOM and separate rotation/algorithm/provider ceremonies retain cryptographic governance.

- [x] G61: Current Rust protocol, session, TLS/provider, secret-handling and conditional password candidates have exact dated versions and evidence-limited dispositions.
  CHECK: python3 scripts/check_authentication_crypto_decision.py knowledge --check ecosystem
  EXPECT: /AUTHENTICATION AND CRYPTO ECOSYSTEM: dispositioned/
  EVIDENCE: `openidconnect` 4.0.1/`oauth2` 5.0.0 and `webauthn-rs` 0.5.5 are selected relying-party spike candidates; `tower-sessions` 0.15.0 cannot own session authority; rustls 0.23.43/AWS-LC 1.18.0 is the TLS/provider spike; secrecy 0.10.3/zeroize 1.9.0 are bounded hygiene candidates; Argon2 0.6.0 is conditional; generic JWT and KMS/HSM SDKs remain unselected.

- [x] G62: The authentication/crypto selection is indexed, linked, mutation-tested, noncontradictory with prior decisions, placeholder-free and preserves all prior suites without authorizing implementation, deployment, provider/vendor choice or production readiness.
  CHECK: bash scripts/test_technology_selection.sh
  EXPECT: /ALL_TECHNOLOGY_SELECTION_GATES_OK/
  EVIDENCE: The aggregate replays authentication/crypto plus prior runtime, persistence and language mutations; OKF/index and reference-architecture suites; four technology leaf ledgers; placeholder scan and diff hygiene. Public providers/authorization-server role, KMS/HSM/CA, ingress/termination, exact at-rest algorithms, dependency admission, implementation, deployment and production readiness remain open.

## Multi-application integration protocol selection

- [x] G63: A reproducible Greenfield packet accounts for 38 unique arXiv records and reports the six isolated reader records at their actually retained evidentiary strength.
  CHECK: python3 scripts/check_integration_protocol_decision.py knowledge --check research
  EXPECT: /INTEGRATION PROTOCOL RESEARCH: complete/
  EVIDENCE: The research and repair checkers verify 38 exact IDs, 6 finalists, 10 supporting/trap records and 22 exclusions. Six isolated agents reported full-text reads; the committed synthesis and ledger explicitly disclose that raw transcripts, PDF digests and page spans were not retained.

- [x] G64: The public HTTP/schema profile and exact many-application shell implement one canonical human per `SubjectId`, many app memberships per human, one owning tenant per application, and a narrow OAuth authorization-server role.
  CHECK: python3 scripts/check_integration_protocol_decision.py knowledge --check decision
  EXPECT: /PUBLIC CONTRACT: OpenAPI 3.1.2 REST JSON/ and /DELEGATION: narrow OAuth AS with PAR RAR PKCE/
  EVIDENCE: OpenAPI 3.1.2/JSON Schema 2020-12 remains canonical. Identity/membership checks require one actual human, many OAuth/direct-signup memberships, application-scoped handles, one owning tenant per application, and no installation authority; PAR/RAR/PKCE preserve current server-side grants while general OIDC-provider behavior is prohibited.

- [x] G65: Operations, OAuth lifecycles, queries, errors, events, webhook integrity, control notices, reconciliation, versioning, deprecation and SDKs have singular owners and exact failure/authority boundaries.
  CHECK: python3 scripts/check_integration_protocol_decision.py knowledge --check decision
  EXPECT: /COMMANDS: durable idempotent operation receipts/ and /EVENTS: signed at-least-once CloudEvents with catch-up/ and /EVOLUTION: explicit major and deprecation lifecycle/
  EVIDENCE: The decision checker passes after the second repair. Operation enum authority is singular; human/workload OAuth paths are disjoint and complete; frozen event enrollment and subscription-scoped revision/stream/sequence/cursor reconciliation are explicit; implementation remains unauthorized.

- [x] G66: Current Rust serialization, schema validation/generation, event, problem, signing and OAuth candidates have exact dated versions and evidence-limited dispositions.
  CHECK: python3 scripts/check_integration_protocol_decision.py knowledge --check ecosystem
  EXPECT: /INTEGRATION ECOSYSTEM: dispositioned/
  EVIDENCE: Serde, JSON Schema, Utoipa/Schemars, Rust codegen, CloudEvents, AsyncAPI, HTTP problems, signatures/digests, JCS, OAuth and Axum are classified. No authorization-server framework, event generator, GraphQL or gRPC public stack is admitted.

- [x] G67: The repaired integration selection is indexed, linked, mutation-tested, structurally consistent across declared consumers, placeholder-free and preserves all prior suites without authorizing implementation, deployment or production readiness; independent exact-commit review supplies the separate semantic gate.
  CHECK: bash scripts/test_technology_selection.sh
  EXPECT: /ALL_TECHNOLOGY_SELECTION_GATES_OK/
  EVIDENCE: The declared-consumer checker and expanded 118-mutation suite pass. Rebase, production-documentation, reference-architecture and technology-selection suites all pass; OKF/index and diff hygiene pass. The independent exact-commit review supplies conceptual semantic closure while implementation, deployment and production authorization remain open.

## Human identity and integration-protocol semantic repair

- [x] G68: Every current normative card agrees that one canonical `SubjectId` denotes one actual human, while uncertainty and duplicates are explicit states rather than alternate identity contexts.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check identity
  EXPECT: /HUMAN IDENTITY MODEL: complete/
  EVIDENCE: The identity checker, old-doctrine repository scan and destructive mutations pass across vision, architecture, passport, trust, evidence, rating, governance and operations. Identity singularly owns orthogonal continuity-root, control-risk/controller-grant, identity-case and field/object data-disposition facts with complete lifecycles and one exact current-effect predicate; historical persona and overloaded person-state text is explicitly superseded.

- [x] G69: OAuth and direct signup bind many application principals to one human through an explicit owned membership lifecycle without treating authentication as proof of uniqueness, truth or authorization.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check membership
  EXPECT: /APPLICATION MEMBERSHIP MODEL: structurally consistent across declared consumers/
  EVIDENCE: Identity now singularly owns the canonical-person facts, one-current `ParticipationEpoch`, complete membership lifecycle, and immutable binding identities/lineage across the reviewed inventory. Create/reactivate, terminal successor/non-reuse, atomic first-membership activation, provisional proposed-epoch binding, same-principal fresh successor binding, payload-erasure/restore interaction, provider recycling, merge/split/exit and surviving person-attached claim continuity are explicit; structural checks and the 118-mutation suite pass without claiming perfect human uniqueness.

- [x] G70: One authoritative operation model and disjoint complete human/workload OAuth lifecycles replace rival status vocabularies and unowned grant/token state.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check operation-oauth
  EXPECT: /OPERATION AND OAUTH MODELS: structurally consistent across declared consumers/
  EVIDENCE: Operation remains the sole command status authority. Human OAuth is consent-only; every transaction and descendant carries one immutable `HumanAuthorityOrigin` bound to the exact person, participation epoch, membership and binding revisions; successful code redemption atomically reaches terminal `completed` with one issuance result. A successor cannot satisfy the predecessor origin. Subjectless workload OAuth remains disjoint and cannot synthesize human authority. Reviewed-consumer checks and destructive mutations pass.

- [x] G71: Event identifiers, signatures, endpoint validation, frozen enrollment, observable reconciliation, control notices and compatibility/retention rules close every delivery and evolution finding.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check event-evolution
  EXPECT: /EVENT AND EVOLUTION MODEL: structurally consistent across declared consumers/
  EVIDENCE: Ordinary events retain scoped identity/signatures/enrollment/reconciliation. The independent control-notice channel now has exact channel/notice/attempt identities, signature components, inbox keys, controller/key lifecycle, receipt/remedy semantics and bounded post-decommission behavior without renewed data authority. Checks and mutations pass.

- [x] G72: Every exact rejected review is preserved and every actionable finding plus retained note has an explicit disposition backed by current cards and cross-card tests.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check review
  EXPECT: /REJECTED INTEGRATION REVIEWS: exact artifacts reconciled/
  EVIDENCE: The exact 329-line, 682-line, 708-line, 395-line and 306-line rejected reviews are commit/SHA-bound and reconciled row-by-row, including all retained notes. The exact 448-line passing review of `e79bd4d…` is also SHA-bound and reconciled across two repaired Minors and five retained Notes. The all-category checker passes and the destructive suite reports 118 mutations; immutable passing evidence is verified by G73/N6.

- [x] G73: All leaf gates, negative mutations, OKF/index checks and historical suites pass, then a fresh independent exact-commit review reports no blocker or unresolved major.
  CHECK: bash scripts/test_integration_protocol_repair.sh && python3 scripts/check_integration_protocol_repair_review.py integration-protocol-repair-review-evidence.json
  EXPECT: /ALL_INTEGRATION_PROTOCOL_REPAIR_GATES_OK/ and /INTEGRATION PROTOCOL REPAIR REVIEW: verified/
  EVIDENCE: Exact commit `e79bd4da65a3dfb950bf1e779e2a253b11296cae` received the verdict `Ready with bounded nonblocking corrections` with 0 Blockers and 0 Majors. The exact 448-line report and SHA-256 are immutable evidence; corrections at `cfb0448de7479bd85c80b475b5ab82085a65d846` address both Minors without changing authoritative semantics. The evidence checker, 118 mutations, all repair leaves, all historical suites, OKF/index validation and diff hygiene pass. This closes conceptual semantic review only; implementation and production remain unauthorized.

## Standing propagation and operational tuning selection

- [x] G74: The bounded fetched prior-art inventory and direct-source additions are completely accounted for, independently read at their retained evidence level, compared across every required algorithm family and converged on one falsifiable experimental or production disposition.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-propagation/leaf-research-selection.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay reports `ALL MET (6 met)`. The reproducible ledger accounts for 31 unique arXiv records plus six direct primary sources; seven isolated reads retain two full-text and five abstract-only levels. The cards and checker now state only complete accounting of that bounded inventory, keep threat/monitoring evidence separate from algorithm ranking, and mutation-reject literature-completeness overclaim.

- [x] G75: The selected path has an exact deterministic computation contract and a complete typed parameter registry that keeps constitutional invariants outside ordinary tuning.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-propagation/leaf-computation-parameters.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay reports `ALL MET (7 met)`. Raw/computational semantic state, permanent-human principal/control budget and presentation namespaces are disjoint; distinct Claims/Artifacts/Assessments/memberships retain row continuity, certificate-only representation collapse is exhaustive, and the no-splice fixture requires `t=0`. One snapshot-current SubjectId principal budget spans successor participation and historical provenance epochs. All 22 payloads use exactly one global governed-state wrapper; only three experimental starts are selected.

- [x] G76: Immutable method/parameter release lifecycle, safe live activation, rollback, kill switch, multi-instance consistency and separated constitutional governance are explicit.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-propagation/leaf-release-governance.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay reports `ALL MET (7 met)`. Signed immutable releases activate atomically only at run boundaries, stale instances refuse, rollback creates an approved successor, emergency action can only narrow/disable, and separated roles, dual control, public manifests and anti-targeting rules forbid covert boosts or widened authority.

- [x] G77: Observability, balance/attack monitoring, simulator, calibration, falsification, shadow evaluation and no-propagation reversion criteria cover every named honest and adversarial obligation.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-propagation/leaf-monitoring-simulation.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay reports `ALL MET (7 met)`. Every terminal ledger declares disjoint exact `F_L=A_L+D_L`: anchor measures use anchor-origin `A_L`; source/principal/control/dependency/path/edge measures use depth-positive `D_L`; full conservation uses `F_L`. SP-22 covers anchor-only, one-hop, clipped node/sink and denominator/attribution mutations without inventing an anchor principal. The simulator now contains 22 scenarios.

- [x] G78: New cards and all named consumers compose without contradicting settled identity, Common-independence, semantic eligibility, privacy, lifecycle, derivation, reliability or configuration contracts.
  CHECK: python3 scripts/check_standing_propagation_decision.py knowledge --check all
  EXPECT: /STANDING PROPAGATION DECISION: complete/
  EVIDENCE: `check_standing_propagation_decision.py --check all` passes the 37-source/7-read decision, 22 families/one wrapper, three starts, 22 scenarios, distinct state/principal/presentation semantics, successor-epoch human-budget equality, per-ledger denominator identity, all 17 consumers, both immutable rejected reviews and all 17 ordered dispositions without implementation or empirical claims.

- [x] G79: Stage checks, destructive mutations, OKF/index coverage, placeholder scan and every historical gate pass from a clean conceptual tree without claiming empirical or implementation proof.
  CHECK: bash scripts/test_standing_propagation_decision.sh
  EXPECT: /ALL_STANDING_PROPAGATION_GATES_OK/
  EVIDENCE: Final parent replay passes 134 decision mutations, 14 review-verifier mutations, all 27 leaf and seven integration gates, tracked final-review verification, OKF/index coverage, placeholder/diff hygiene and the complete historical aggregate, ending `ALL_STANDING_PROPAGATION_GATES_OK`.

- [x] G80: A fresh independent review of an exact clean commit reports no unresolved Blocker or Major, and every Blocker, Major, Minor and retained Note has an explicit preserved disposition.
  CHECK: python3 scripts/check_standing_propagation_review.py standing-propagation-review-evidence.json
  EXPECT: /STANDING PROPAGATION REVIEW: verified/ and /REVIEW BLOCKERS: 0/ and /REVIEW MAJORS: 0/
  EVIDENCE: The independent final review of exact clean commit `33adfd913478701384a2f7e3e9d29e81c93679de` was completed first in unique external Markdown, then preserved verbatim at 362 lines/SHA-256 `2ca52faa7d72aabfbcbbb4c410947154ebc25b8b98f5edff242ceb1a51004ad1`. It reports `Ready for Stage 11 conceptual completion with four bounded nonblocking evidence notes`, 0 Blocker/0 Major/0 Minor/4 Note and zero unresolved Blockers/Majors. Reconciliation commit `0d3eec196986faea0d2bae83502830df1bf56e49` retains all four Notes as downstream gates; the tracked verifier passes.

## Standing propagation offline oracle

- [x] G81: The first executable artifact is an isolated synthetic-only Internal-experiment oracle with no production-serving integration.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-oracle/leaf-executable-boundary.md
  EXPECT: /ALL MET (5 met)/
  EVIDENCE: The boundary leaf passes five gates covering mode/data refusal, release pins, explicit control, resource refusal and absence of service/persistence/runtime surfaces.

- [x] G82: The exact rational dependency, budget, matrix, recurrence, sink, trace and ledger-partition contract is executable and mutation-tested.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-oracle/leaf-exact-computation.md
  EXPECT: /ALL MET (7 met)/
  EVIDENCE: Seven computation gates cover arbitrary precision, dependency collapse, shared budgets, semantic no-splice, exact clipped restart, path authority and atomic `F_L=A_L+D_L` lineage.

- [x] G83: The structural harness accounts for all 22 scenarios while keeping behavioral completion and production authorization at zero.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-oracle/leaf-structural-simulator.md
  EXPECT: /ALL MET (5 met)/
  EVIDENCE: Seven scenarios have bounded structural fixtures, all 22 retain missing-evidence records, and the canonical report says zero behaviorally complete.

- [x] G84: Formatting, warning-free lint, tests, repeated CLI/simulator runs, pinned digests, quarantine assertions and production-surface scans pass together.
  CHECK: bash scripts/test_standing_propagation_oracle.sh
  EXPECT: /ALL_STANDING_PROPAGATION_ORACLE_GATES_OK/
  EVIDENCE: The aggregate passes formatting, Clippy `-D warnings`, 20 current tests, byte-repeatability, exact fixture/report hashes, 22-scenario accounting, no-production assertions and diff hygiene.

- [x] G85: The complete historical conceptual aggregate passes unchanged and the exact offline-oracle baseline is committed from a clean tree.
  CHECK: bash scripts/test_standing_propagation_decision.sh && git status --porcelain=v1
  EXPECT: /ALL_STANDING_PROPAGATION_GATES_OK/ and an empty status
  EVIDENCE: The complete historical aggregate ends `ALL_STANDING_PROPAGATION_GATES_OK`; exact baseline commit `19638fec2829dcebe953a363af4ddd39a899582c` records the isolated oracle after the focused aggregate passed. The five integration gates and all G81–G85 are closed without claiming behavioral or production validation.

## Standing falsification pilot 1

- [x] G86: A complete canonical preregistration is frozen in Git before held-out execution.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-falsification-pilot/leaf-preregistration.md
  EXPECT: /ALL MET (5 met)/
  EVIDENCE: Five gates bind exact commit `1abcf18328d352ade6d94e62a4ed211da25aee0e`, 22 scenarios, nine comparators, four measures, fixed seeds and strict no-propagation missing/tie/change rules.

- [x] G87: The held-out synthetic mechanism cells execute deterministically against the frozen pair and retain every exact result.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-falsification-pilot/leaf-execution.md
  EXPECT: /ALL MET (6 met)/
  EVIDENCE: Six execution gates cover repeatability, four identity budgets, captured-anchor candidate/baseline effects, semantic refusal, determinism and quarantine.

- [x] G88: The candidate's captured-anchor failure and missing-comparator/review gaps force no-propagation retention.
  CHECK: bash scripts/test_standing_falsification_pilot.sh
  EXPECT: /ALL_STANDING_FALSIFICATION_PILOT_GATES_OK/
  EVIDENCE: Canonical report SHA-256 `416341e5c6c1edac337e1f80ce077cd92eeb3e784ca8849cfccfd5c7cce33adf` records seven passes, one `1/16 > 0` failure, seven unavailable comparators, pending review, zero behaviorally complete scenarios and disposition `rejected-no-propagation-retained`.

- [x] G89: The evidence is incorporated into OKF without claiming field utility, fairness, privacy, calibration, remedy, attack resistance or production readiness.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage
  EXPECT: /OKF 0.2 VALID/ and /INDEX COVERAGE: complete/
  EVIDENCE: The pilot card, offline-oracle consumer, index and log preserve the narrow synthetic evidence boundary and name the next missing experiment inputs.

- [x] G90: Focused and historical aggregates pass, then the exact pilot report and evidence closure are committed from a clean tree.
  CHECK: bash scripts/test_standing_falsification_pilot.sh && bash scripts/test_standing_propagation_decision.sh
  EXPECT: /ALL_STANDING_FALSIFICATION_PILOT_GATES_OK/ and /ALL_STANDING_PROPAGATION_GATES_OK/
  EVIDENCE: Both aggregates pass; exact result baseline `827f47525ab8f7cfda03e9c5dd24831c25b1afc3` preserves the report, reproducibility test, gate ledger and bounded OKF evidence before this clean-tree closure.

## Standing comparator readiness and successor preregistration

- [x] G91: A bounded prior-art refresh and brownfield decision packet fix one evidence-grounded comparator/world integration path.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-comparator-readiness/leaf-research-contract.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay passes all five research gates. Three deterministic no-widen searches produced a bounded 17 category-record/14 unique-paper inventory; three isolated full-text reads ground exact evidence/Bayesian, bounded-path and topology-sensitive comparator choices without claiming exhaustive coverage.

- [x] G92: All seven previously unavailable comparators execute deterministically through one typed exact-rational interface without changing pilot 1.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-comparator-readiness/leaf-comparators.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay passes six comparator gates and five contract tests. Seven methods share canonical exact inputs, dependency/missingness rules, hard resource caps, same-world enforcement, ordered quarantined outputs and adversarial coverage.

- [x] G93: Honest-world construction separates latent outcomes from observed evidence and deterministically covers matched utility, sparse/newcomer and cohort cases.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-comparator-readiness/leaf-worlds-outcomes.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay passes six world gates and five contract tests. Truth/utility, topology/cohorts, observations and evaluation are one-way; splits genuinely differ; dense pairs are matched; newcomers are sparse/reachable; marginalized missingness is targeted; canonical artifacts are regeneration-validated.

- [x] G94: The unchanged rejected candidate has one exact, deterministic, synthetic-only world adapter with no semantic leakage or production surface.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-comparator-readiness/leaf-candidate-adapter.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay passes all six adapter gates and five focused tests. Stable adapter version `standing-candidate-world-adapter-v1` binds exact pilot-1 parameters, positive-only semantic mapping, canonical path authority, exclusion counts, evaluator-label noninterference and quarantine.

- [x] G95: A successor preregistration freezes exact generators, splits, metrics, comparator formulas, missingness, multiplicity and fail-closed decision rules before held-out execution.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-comparator-readiness/leaf-successor-preregistration.md
  EXPECT: /ALL MET/
  EVIDENCE: All six preregistration gates pass. Exact pre-result commit `89658b3797c4587da0fc0e6294c0e92ecfff7ab2` binds the nine methods, five families, 60 base cells/20 held-out cells, ten fail-closed metrics and unchanged rejected candidate before any preregistered successor held-out execution. Canonical SHA-256 is `ae55ae1c60dc3be65a42bc57e65fec80bf3cb95115d88135eb3c9a9decb691ff`; raw fixture SHA-256 is `c17fb8b096b85900123d710525da441b8ab359bfb6188bc3d441e2650f8c9f67`.

- [x] G96: Focused and complete historical gates pass and the exact comparator-readiness baseline closes from a clean tree without running held-out evaluation.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-comparator-readiness/node-integration.md
  EXPECT: /ALL MET/
  EVIDENCE: All six integration gates close. Focused aggregate `ALL_STANDING_COMPARATOR_READINESS_GATES_OK` and historical aggregate `ALL_STANDING_PROPAGATION_GATES_OK` pass. Pre-result freeze `89658b3797c4587da0fc0e6294c0e92ecfff7ab2` and readiness-evidence baseline `b290be1539e4bee138703095a7b873a59ab51a60` preserve exact chronology, digests, no-result scans, 41 tests and the no-production boundary.
ABANDON: G96 Retired 2026-10-26: the dead successor research code this gate evidences (runner, worlds, v2-v5 preregistration validators and their scripts) was removed; the frozen fixture JSON and review records remain, and git history before this date holds the code.

## Standing successor independent cold review

- [x] G97: A bounded prior-art audit rechecks the load-bearing comparator and trust-propagation assumptions without widening the frozen experiment.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-cold-review/leaf-prior-art-audit.md
  EXPECT: /ALL MET/
  EVIDENCE: Four prior-art gates close after 13 unique screened records and three isolated finalists (one abstract, two full text). The selected disposition preserves comparison roles but rejects algorithm-validity, expected-winner and production claims.

- [x] G98: An independent code audit of exact baseline `ea527fcf2f92b37ceb5d5f130da2df97138fd276` examines generator, comparator, adapter, determinism and quarantine correctness.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-cold-review/leaf-code-audit.md
  EXPECT: /ALL MET/
  EVIDENCE: All five code-audit gates close from an isolated archive. Component formula/quarantine strengths survive, but execution is rejected for missing runner/NoPropagation, unfrozen population/abstention, scale mismatch, dense-pair defects, public held-out material and canonical lineage gaps.

- [x] G99: An independent protocol audit examines cell accounting, metric validity, multiplicity, missingness, leakage, predecessor immutability and decision authority.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-cold-review/leaf-protocol-audit.md
  EXPECT: /ALL MET/
  EVIDENCE: All five protocol gates close. Independent recomputation confirms declared top-level counts/hashes and predecessor immutability while finding target-level counts and multiple metric/control semantics noncanonical. Verdict is `Not ready for held-out execution`.

- [x] G100: The complete cold-review report is preserved, every finding is dispositioned, and the review either authorizes the exact held-out runner or keeps execution blocked.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-cold-review/node-integration.md
  EXPECT: /ALL MET/
  EVIDENCE: All six integration gates pass. The immutable 195-line report has SHA-256 `eec08c1089037060b8b140e3aecdea6085271a9c95ce771e9bc88f6cf5545bf7` and verdict `Not ready for held-out execution`; its 6 Blockers, 6 Majors, 1 Minor and 4 Notes are dispositioned in order. Ten verifier mutations plus focused and historical aggregates pass. Execution and production remain unauthorized.

## Standing successor replacement design and runner

- [x] G101: A bounded prior-art/design contract selects one common-estimand and selective-prediction repair without claiming external validity.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-replacement/leaf-research-semantics.md
  EXPECT: /ALL MET/
  EVIDENCE: all four research/semantics gates pass. Ten unique papers were screened, three isolated reads were synthesized at their actual evidence levels, and the selected fixed-bin Beta mapping is explicitly labelled an unvalidated RataHQ synthesis.

- [x] G102: Analysis units, calibration, abstention, all metric formulas and descriptive-only decision semantics are typed and executable.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-replacement/leaf-analysis-metrics.md
  EXPECT: /ALL MET/
  EVIDENCE: all five analysis gates pass with 16 focused tests: one common target/focal population, exact training-only calibration, unsupported=`1/2` full-population loss, separate coverage/cohort metrics, typed failures and permanently descriptive/no-authority output.

- [x] G103: Replacement worlds have exact matched counterfactuals, canonical execution views, concealed-seed commitment interfaces and full lineage.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-replacement/leaf-world-lineage.md
  EXPECT: /ALL MET/
  EVIDENCE: all six world/lineage gates pass with nine focused tests across all five families. Dense pairs prove identical nontreatment material, the tracked plan contains only a commitment, runtime seed material is redacted/nonserializable/zeroized, and ordinary/control tampering refuses.
ABANDON: G103 Retired 2026-10-26: the dead successor research code this gate evidences (runner, worlds, v2-v5 preregistration validators and their scripts) was removed; the frozen fixture JSON and review records remain, and git history before this date holds the code.

- [x] G104: One typed nine-method runner and strict quarantined report execute training/development coordinates only in tests and enforce exact work/resource limits.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-replacement/leaf-runner-report.md
  EXPECT: /ALL MET/
  EVIDENCE: all six runner gates and four resource-hardening gates pass. The exact 20 Training + 20 Development census emits 21,600 rows through one nine-method path, report/cell mutations refuse, path work is capped, and public/test held-out execution refuses.
ABANDON: G104 Retired 2026-10-26: the dead successor research code this gate evidences (runner, worlds, v2-v5 preregistration validators and their scripts) was removed; the frozen fixture JSON and review records remain, and git history before this date holds the code.

- [x] G105: A replacement preregistration binds the complete implementation before secret reveal, all rejected-review findings are re-audited, and held-out execution stays blocked pending independent custody/review.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-replacement/node-integration.md
  EXPECT: /ALL MET/
  EVIDENCE: all six integration gates pass. Exact target `ae3bf0c…` received three isolated reviews; all reject execution. The consolidated 6 Blocker, 4 Major, 1 Minor and 4 Note register expires v3 before reveal, preserves the concealed commitment and orders a new additive repair. No held-out or production authority exists.
ABANDON: G105 Retired 2026-10-26: the dead successor research code this gate evidences (runner, worlds, v2-v5 preregistration validators and their scripts) was removed; the frozen fixture JSON and review records remain, and git history before this date holds the code.

## Standing successor v4 authorization and provenance repair

- [x] G106: Signed, expiring and atomically consumed authority is required at every held-out seam and the complete guarded path exists before freeze.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v4/leaf-authority-boundary.md
  EXPECT: /ALL MET/
  EVIDENCE: all four authority gates pass: strict Ed25519 claims, system-time expiry, atomic durable single-use nonce consumption, noncloneable permit checks at every held-out seam, unguarded refusal and a capability-typed full path compiled without seed access or held-out instantiation.
ABANDON: G106 Retired 2026-10-26: the dead v5/v6 held-out execution code this gate evidences was removed (no binary or live module reached it); every public path still refuses a held-out world, and git history before this date holds the code.

- [x] G107: Every execution and report is recomputed from exact world-bearing inputs and exact frozen bindings rather than accepted through self-hashes.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v4/leaf-provenance-recompute.md
  EXPECT: /ALL MET/
  EVIDENCE: all four provenance gates pass. Analysis reruns every world/view/method before calibration, the v4 fixture supplies the sole exact binding, report validity rebuilds the entire report from exact bundles, and coordinated world/row/report rehash mutations refuse.
ABANDON: G107 Retired 2026-10-26: the dead successor research code this gate evidences (runner, worlds, v2-v5 preregistration validators and their scripts) was removed; the frozen fixture JSON and review records remain, and git history before this date holds the code.

- [x] G108: Canonical match IDs, full-population dense pairing, an applied evaluator control and descriptive-only thresholds remove the remaining protocol ambiguity.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v4/leaf-protocol-controls.md
  EXPECT: /ALL MET/
  EVIDENCE: all four protocol gates pass: canonical split/replicate IDs, 60-target dense means with unavailable=`1/2` and support asymmetry, typed non-no-op evaluator joins over unchanged method outputs, and zero-field descriptive-only decision semantics.
ABANDON: G108 Retired 2026-10-26: the dead successor research code this gate evidences (runner, worlds, v2-v5 preregistration validators and their scripts) was removed; the frozen fixture JSON and review records remain, and git history before this date holds the code.

- [x] G109: Bounded decoding/rational work and immutable v1/v2/v3 evidence close artifact-resource gaps without rewriting history.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v4/leaf-bounded-artifacts.md
  EXPECT: /ALL MET/
  EVIDENCE: all four bounded/history gates pass: class-specific predecode caps, pre-BigInt rational grammar limits, unchanged historical fixture/review bytes with 21 v3 verifier mutations, and v4-frozen resource/descriptive caps.

- [x] G110: A new additive v4 freeze disposes every rejected-v3 finding and receives a fresh exact-target review before seed access.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v4/node-integration.md
  EXPECT: /ALL MET/
  EVIDENCE: freeze `6b58b7c…` disposes all v3 findings and exact target `41e1694e588b5201e0d8f297f01be4ffdd65eb8e` receives three unanimous refusal reviews. Strongest consolidation is 6 Blocker, 4 Major, 1 Note. V4 expires without seed access, held-out generation, nonce, authorization or result; repair must be additive v5.
ABANDON: G110 Retired 2026-10-26: the dead successor research code this gate evidences (runner, worlds, v2-v5 preregistration validators and their scripts) was removed; the frozen fixture JSON and review records remain, and git history before this date holds the code.

## Standing successor v5 sealed-session repair

- [ ] G111: The authority root, stable ledger and expiring one-use session are sealed rather than caller-selected.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v5/leaf-sealed-authority.md
  EXPECT: /ALL MET/
  EVIDENCE: REFUSED: exact review finds self-derived approval trust, per-nonce rather than campaign-wide single-use, rollbackable ledger custody, macOS path races and finalization expiry.
ABANDON: G111 Historical refused v5 design; its public executor is permanently fail-closed and additive v6 supersedes it. Retain for audit, never as an active local-development task.
ABANDON: G111 Retired 2026-10-26: the dead successor research code this gate evidences (runner, worlds, v2-v5 preregistration validators and their scripts) was removed; the frozen fixture JSON and review records remain, and git history before this date holds the code.

- [x] G112: Exact seed-commitment lineage and capability checks close every held-out world/computation bypass.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v5/leaf-seed-computation.md
  EXPECT: /ALL MET/
  EVIDENCE: S1–S4 all close: verified commitment is retained, held-out provenance is opaque and exact, public lower seams refuse, and adversarial mutations pass without external seed access or held-out instantiation.
ABANDON: G112 Retired 2026-10-26: the dead successor research code this gate evidences (runner, worlds, v2-v5 preregistration validators and their scripts) was removed; the frozen fixture JSON and review records remain, and git history before this date holds the code.

- [ ] G113: Held-out report validity is session-bound recomputation and evaluator permutation produces a real descriptive control statistic.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v5/leaf-report-control.md
  EXPECT: /ALL MET/
  EVIDENCE: runtime recomputation/control tests pass, but R1 reopens because the serialized one-shot result cannot be independently authenticated or recomputed post-session.
ABANDON: G113 Historical refused v5 report design, superseded by v6 publication/audit. Retain for audit; do not repair v5 or block current local work on it.

- [ ] G114: One end-to-end bounded session is frozen in v5 and freshly reviewed before any seed access or held-out execution.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v5/node-integration.md
  EXPECT: /ALL MET/
  EVIDENCE: exact target `f37f13c…` is unanimously refused with 3 Blockers, 5 Majors, 3 Minors and 2 Notes. V5 remains pre-result and unauthorized; additive repair is required.
ABANDON: G114 Historical v5 integration was conclusively refused and superseded by additive v6. Retain the refusal as evidence; never reactivate v5 execution.

## Standing successor v6 independent custody and durable audit

Successor reviewer eligibility now follows the [v7 AI technical-review policy](knowledge/operations/standing-successor-ai-review-policy.md), which permits a disclosed repository-owner-delegated AI review. G115 and G118 retain the frozen v6 campaign requirements and refusal history. The amended review rule and actual review evidence are tracked separately in G131 and G132.

- [ ] G115: Exact approving review evidence and campaign-global single-use are enforced by independently verifiable custody rather than operator-owned local state.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v6/leaf-approval-custody.md
  EXPECT: /ALL MET/
  EVIDENCE: exact target `5a00ba1…` was refused. The execution-boundary, capability-containment and trust-anchor-candidate leaves are each 4/4: external callers cannot construct generic v6 trust/tracker/claim capabilities or legacy seed/held-out capabilities, execution evidence remains explicitly unverified, and a canonical countersigned candidate can prove possession of declared role keys. Candidate identities remain self-asserted and have no bridge to custody or execution. The internal stored-byte replay witness still passes, while no real frozen independent identities, provider verifier, authority, transport or owning execution path exist; C1, C2 and C4 therefore remain open.
ABANDON: G115 Deferred release dependency, not a local-development blocker. Reopen before integrating independent custody/execution services, accepting real administrative identities or accessing protected state.
ABANDON: G115 Retired 2026-10-26: the dead v5/v6 held-out execution code this gate evidences was removed (no binary or live module reached it); every public path still refuses a held-out world, and git history before this date holds the code. Rebuild custody from that history if independent custody is ever pursued.

- [x] G116: Descriptor-relative publication has a precise expiry-sensitive commit point and the saved result is self-contained, bounded and independently recomputable.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v6/leaf-publication-audit.md
  EXPECT: /ALL MET/
  EVIDENCE: the leaf reports ALL MET (5 met) after the deferred owning-path track resumed. `run_claimed_campaign` in `src/successor_v6_run.rs` is now the single frozen constructor path for `PreparedV6AuditPayload`: custody verifies before the seed, the approved lineage supplies every binding, and the full loop run → external payload-digest commit → proof-bearing envelope → bounded parse → exact offline recomputation → local replica passes positively, including the ambiguous-commit recovery branch. This closes the local evidence boundary only: authority is synthetic conformance custody, so independently administered receipts and a real externally committed envelope remain required before held-out execution or production publication.
ABANDON: G116 Retired 2026-10-26: the dead v5/v6 held-out execution code this gate evidences was removed (no binary or live module reached it); every public path still refuses a held-out world, and git history before this date holds the code.

- [x] G117: A complete frozen interpretation manifest prevents selective descriptive overclaiming while retaining exact scientific semantics.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v6/leaf-interpretation.md
  EXPECT: /ALL MET/
  EVIDENCE: the interpretation leaf is 3/3 and its five contracts bind all ten report metrics, exact estimands/denominators/pooling/roles, canonical digest and nine prohibited-claim families.
ABANDON: G117 Retired 2026-10-26: the dead v5/v6 held-out execution code this gate evidences was removed (no binary or live module reached it); every public path still refuses a held-out world, and git history before this date holds the code.

- [ ] G118: V6 closes every v5 review finding and receives a fresh exact-target review without repository-owned approval/custody or protected-state access.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/standing-successor-v6/node-integration.md
  EXPECT: /ALL MET/
  EVIDENCE: 0/4 met, with real findings recorded in place of `pending`. I1 is partial: V6R-BLK-03/04/05 and every Major and Minor are repaired at the mechanism level; execution-wire, capability-containment and trust-anchor-candidate leaves each pass 4/4, but BLK-01/02 remain at the independent system boundary and the unchanged internal replay witness preserves BLK-02 evidence. I2 is partial: v6 custody 7/7, execution wire 3/3, trust-anchor candidate 3/3, world 12/12 and interpretation 5/5 pass, but no positive end-to-end branch exists. I3 is absent: the candidate schema can bind approver, custodian, executor and witness claims, yet there is no v6 fixture or real pinned independent key. I4 is absent: self-declared distinct organizations plus valid signatures prove key possession, not administrative independence or fresh exact-target approval. Refusal is preserved in the v6 leaf ledgers even when the root workflow defers this release track.
ABANDON: G118 Deferred release-integration gate, not a blanket coding prerequisite. Reopen after a local owning path and fixture exist, run an isolated exact-commit subagent review on-box, and require real external evidence only for the custody/administration claims.
ABANDON: G118 Retired 2026-10-26: the dead v5/v6 held-out execution code this gate evidences was removed (no binary or live module reached it); every public path still refuses a held-out world, and git history before this date holds the code.

## Production Consumer Path v1

- [x] G119: Complete authoritative service and client/replay state survive restart under one signed, revision-fenced durable lineage.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-consumer-v1/node-authority.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 production-consumer authority node reported ALL MET (6/6) after locked workspace and real PostgreSQL reruns.

- [x] G120: A supported authenticated and authorized consumer command produces only the repository-approved deterministic manifest plus typed fail-closed abstention.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-consumer-v1/node-consumer.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 production-consumer command/API node reported ALL MET (7/7), with exact provenance and threshold-refusal tests green.

- [x] G121: A real spawned process and real PostgreSQL prove genesis, onboarding, isolation, bounded admission, retry/conflict and restart recovery without a consumer maintenance bypass.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-consumer-v1/node-release.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 release node reported ALL MET (6/6); real PostgreSQL passed 18/18 and all three spawned-process tests passed with success sentinels.

- [x] G122: Every locally actionable Production Consumer Path v1 leaf and integration branch is met with no silent PostgreSQL skip.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-consumer-v1/root.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 root reported ALL MET (5/5); every one of 13 leaf ledgers and all three integration nodes report ALL MET.

## Contextual Passport v2 Phase 3

- [x] G123: The Contextual Passport v2 Phase 3 persistence and authorization leaf is met with no silent PostgreSQL skip; meeting it authorizes no Phase 4, no production activation and no external pilot.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/contextual-passport-v2-phase3/leaf-persistence.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-09-02 leaf reported ALL MET (5/5): service 94/94 with 31 named Phase 3 tests, store 20/20 and Postgres library 6/6, least-privilege boundary agreement across four sites, disposable real PostgreSQL 23/23 with zero skips, strict lint and formatting clean. Hardening and evidence only; Phase 4 sign-off is a separate governance act.

## Contextual Passport v2 Phase 4

- [x] G124: The Contextual Passport v2 Phase 4 reliability and stewardship derivation leaf is met; meeting it authorizes no Phase 5, production activation, external pilot, person-facing output, or relaxation of `propagation-not-authorized`.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/contextual-passport-v2-phase4/leaf-derivation.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-09-02 leaf reported ALL MET (5/5): 28 named Phase 4 tests, durable precommit and continuity binding, multi-handle-roster isolation, deterministic conservative arithmetic with closed-form references, twelve invariant and all parameter-bound refusals, workspace strict checks with only the seventeen documented environment failures, all current gates green, and Phase 3 disposable PostgreSQL 23/23 with zero skips. Derivation only; no production authorization.

## Contextual Passport v2 Phase 5

- [x] G125: The Contextual Passport v2 Phase 5 room-moderation projection leaf is met; meeting it authorizes no Phase 6, production activation, external pilot, person-facing numeric weight, or relaxation of `propagation-not-authorized`.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/contextual-passport-v2-phase5/leaf-room-moderation.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-09-02 leaf reported ALL MET (5/5): service 134/134 with 13 required tests, exact newcomer/control baselines and independently proven individual/control/principal/reciprocal bonus caps, frozen pre-vote epochs, strict policy/Passport separation, governor-authenticated grouping, byte-identical replay, workspace strict checks, all prior gates, and Phase 3 disposable PostgreSQL 23/23. Projection only; no Phase 6 or production authorization.

## Production admission preparation

- [x] G126: Every repository-owned engineering mechanism and real-environment evidence check needed for admission is executable without treating an unrun mechanism as evidence.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-admission/leaf-engineering.md
  EXPECT: /ALL MET/
  EVIDENCE: The engineering leaf reports `ALL MET (3 met)`: Compose configuration validates with pinned Prometheus/Alertmanager tools; prior live private containers became healthy, loaded 5 groups/16 rules and one Alertmanager. The v2 ledger has 22 controls and retains thirteen mandatory release controls with fail-closed mutation checks. Real host/image/clock/alert/backup evidence remains pending.

- [x] G127: On-call, escalation, communications, access review, rotation, break-glass, and governed key custody have complete operating templates that expose all unassigned human decisions.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-admission/leaf-operations.md
  EXPECT: /ALL MET/
  EVIDENCE: The operations leaf reports `ALL MET (3 met)` for a complete agreement and machine-checked roster. Eleven primary/alternate assignments, real channels, acceptances, inventories and drill receipts are intentionally `UNASSIGNED` and continue to block admission.

- [x] G128: Disclosed AI review, operational custody, and production admission have complete contracts with optional external assurance.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-admission/leaf-governance.md
  EXPECT: /ALL MET/
  EVIDENCE: The governance leaf covers the v2 policy, separate security/privacy reports, custody records, final AI approval and fifteen admission regressions. Templates remain unreviewed and refusing. Seventeen v1 regressions retain the optional legacy signature route.

- [x] G129: Production-admission preparation permits AI approval while actual admission requires bound review evidence, named operators, and demonstrated operating readiness.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/production-admission/root.md
  EXPECT: /ALL MET/
  EVIDENCE: The preparation root reports `ALL MET (4 met)` and the aggregate reports `PRODUCTION_ADMISSION_PREPARATION_OK` together with `PRODUCTION_ADMISSION_STATUS: NOT_ADMITTED`. This closes repository preparation only, not any human or real-environment release gate.

## Contribution contract

- [x] G130: RataHQ enforces one platform-neutral contribution and Passport contract for every consumer — public schemas, OpenAPI, closed typed-claim protocol, authority, wire ceremony and lossless pagination — without any consumer-specific fixture corpus, adapter policy or undocumented response field.
  CHECK: node "$UNLAZY_GATE_CHECK" --status gates/contribution-contract/root.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-10-19 — The public bundle/checksums, contribution-authority gate, lifecycle-wire gate, and `contribution_contract` suite passed. The neutral ledger status returned `ALL MET (4 met)`; named-consumer ledgers are historical only.

## Standing successor v7 AI technical review

- [x] G131: A versioned rule permits disclosed AI reviewers and checks immutable review evidence while retaining zero unresolved Blockers/Majors and separate custody and execution requirements.
  CHECK: python3 scripts/test_standing_successor_ai_review.py
  EXPECT: /OK/
  EVIDENCE: The pinned policy validates and all eight verifier tests pass, including positive AI eligibility and adversarial evidence/authority mutations. `bash scripts/test_all_gates.sh` executes both commands and the full oracle suite, and returns `ALL_CURRENT_GATES_OK`. Existing v6 trust-anchor, capability-containment, and execution-boundary checks pass; actual review acceptance remains separately open in G132.

- [x] G132: An actual exact-target review under the amended policy approves and its committed report/evidence pass the AI technical-review gate.
  CHECK: python3 scripts/check_standing_successor_ai_review.py standing-successor-v7-review-evidence.json
  EXPECT: /STANDING_SUCCESSOR_AI_TECHNICAL_REVIEW_APPROVED/
  EVIDENCE: REPORT SHA-256: 723e4a34319d24d3d2f8739ded9b1939477888438cb578d8ea189820cb87bd74 | CAMPAIGN EXECUTION: requires separate custody and execution authority

## Production AI admission

- [x] G133: The owner's production release policy permits disclosed AI approval with external assurance optional, while retaining current evidence and zero unresolved Blockers/Majors.
  CHECK: python3 scripts/production-admission/test_ai_admission.py
  EXPECT: /OK/
  EVIDENCE: Fifteen tests pass, including an admitted fictional packet with no external reviewer or signing key and adversarial policy, report, operational evidence, target, finding and parser mutations. The production preparation and repository aggregate runners execute the tests.

- [ ] G134: The actual production candidate has current AI security/privacy/admission approval and verified operational evidence for the intended deployment target.
  CHECK: python3 scripts/production-admission/check_evidence_packet.py operations/production-admission/evidence.json --require-admitted --expected-source-commit "$RELEASE_COMMIT" --expected-image-digest "$RELEASE_IMAGE_DIGEST" --expected-environment "$RELEASE_ENVIRONMENT"
  EXPECT: /PRODUCTION_ADMISSION_STATUS: ADMITTED/
  EVIDENCE: The actual packet is NOT_ADMITTED: source, image and environment are null; all thirteen release controls are pending. No production approval or deployment is asserted by the policy change.
