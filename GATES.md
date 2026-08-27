# Gates: RataHQ OKF 0.2 conceptual foundation

Scope: A complete, navigable, conformant knowledge foundation for a global typed trust substrate with contextual outputs, person control, semantic containment, attack resistance, edge applications, and prior-art lineage without prematurely choosing production architecture.

- [x] G1: Every leaf and branch gate is satisfied with evidence.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/leaf-vision.md gates/leaf-passport.md gates/leaf-evidence.md gates/leaf-rating.md gates/leaf-lineage.md gates/leaf-tooling.md gates/node-foundation.md gates/node-evidence-rating.md gates/node-lineage-tooling.md
  EXPECT: /UNMET: 0/
  EVIDENCE: Parent status audit reports all 28 leaf gates and all 6 branch gates checked with evidence: 34/34 child gates met, zero abandoned.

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

- [x] G5: Every finding from both cold reviews has an explicit disposition and every accepted finding is represented in the concepts it changes.
  CHECK: test -f knowledge/prior-art/cold-review-reconciliation.md && rg -n 'Review A was the better discovery audit|Review B was the better calibration pass|B F3 original' knowledge/prior-art/cold-review-reconciliation.md
  EXPECT: Three matching disposition lines.
  EVIDENCE: The reconciliation register maps both blocker sets and all major/minor groups to accepted repairs, calibrated status, or the reviewer's own withdrawal. The earlier G5 assertion is superseded: structural validity did not prove conceptual completeness.

- [x] G6: Person-controlled disclosure and rating sufficiency no longer reveal hidden adverse information.
  CHECK: rg -n 'never reveal, count, characterize, or hint|not rateable|must not say or imply that hidden adverse evidence exists' knowledge/passport/person-controlled-disclosure.md knowledge/passport/purpose-profile-and-materiality.md knowledge/rating/rating-principles.md
  EXPECT: The non-leakage rule and non-adverse sufficiency outcome appear across disclosure, purpose, and rating concepts.
  EVIDENCE: The person previews the purpose profile and application view; the named rating author judges only authorized evidence. Insufficient scope produces a non-adverse not-rateable result rather than an omission hint.

- [x] G7: Purpose limits survive delivery as recipient duties rather than presentation wishes internal to RataHQ.
  CHECK: rg -n 'Conditions of receipt|RataHQ.s duty on misuse|RataHQ refuses integrations' knowledge/passport/recipient-duties.md
  EXPECT: Receipt conditions, misuse duties, and refusal policy are all present.
  EVIDENCE: Recipient duties cover purpose, semantic-depth preservation, recombination, onward use, retention, lifecycle notices, audit, complaint, remedy, and incompatible-integration refusal while stating technical recall limits honestly.

- [x] G8: All post-review concepts are navigable and the complete bundle remains structurally conformant.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh
  EXPECT: /INDEX COVERAGE: complete/ and /OKF_LINTER_TESTS_OK/
  EVIDENCE: `INDEX COVERAGE: complete`, `OKF 0.2 VALID`, and `OKF_LINTER_TESTS_OK` all passed after the 36-card review rectification.

## Trust-ledger rebase

- [x] G9: The north star, problem, boundary, vocabulary, and founding laws make trust cold-start across social boundaries the core; job-market use is explicitly an edge application.
  CHECK: rg -n 'Trust earned somewhere should help|trust cold-start|edge application|global substrate' knowledge/vision/north-star.md knowledge/vision/problem.md knowledge/vision/product-boundary.md knowledge/vision/vocabulary.md knowledge/vision/founding-laws.md
  EXPECT: Core vision terms appear across all five vision surfaces.
  EVIDENCE: The five vision surfaces now say “Trust earned somewhere should help a person begin somewhere new,” define the trust cold-start, distinguish global substrate from universal meaning, and place the job-market passport at the edge.

- [x] G10: The model separates the durable trust ledger, derived typed trust graph, network standing, recipient-relative trust, and evidence sufficiency without treating trust as stored human worth.
  CHECK: rg -n 'Trust ledger|Typed trust graph|Network standing|Recipient-relative trust|Evidence sufficiency' knowledge/trust/*.md
  EXPECT: All five canonical concepts are defined in the trust spine.
  EVIDENCE: The five-layer trust model is defined once, each of the three outputs has its own deep card, and the synthesis forbids merging them into one unlabeled score.

- [x] G11: Global Markov computation is a documented hypothesis with explicit seeds, typed transitions, contextual filtering, restart/attenuation, versioning, attack limits, and no selected production formula.
  CHECK: rg -n 'p_\{t\+1\}|seed|typed transition|restart|attenuation|version|hypothesis|not selected' knowledge/trust/markov-propagation-hypothesis.md
  EXPECT: The hypothesis contains every required mechanism and limitation.
  EVIDENCE: The candidate equation, construction obligations, two projection modes, attack limits, reproducibility envelope, baselines, and validation evidence are explicit; the card states that the formula is not selected.

- [x] G12: ESCO is preserved as prior art and specified as a versioned occupational vocabulary pack that constrains semantic travel without becoming RataHQ's universal ontology.
  CHECK: rg -n 'ESCO|vocabulary pack|semantic containment|not.*universal ontology|version' knowledge/ontology/*.md knowledge/prior-art/*.md
  EXPECT: ESCO's role, boundary, versioning, and lineage are all explicit.
  EVIDENCE: Grid's ESCO-first and implemented ISCO-08 lineage is recorded separately from RataHQ's decision; ESCO is a versioned occupational pack alongside other packs, and mappings are governed derived claims.

- [x] G13: Trust anchors and governance are explicit, including pretrust allocation, domain scope, change authority, transparency, capture risk, and contestability.
  CHECK: rg -n 'pretrust|trust mass|domain|change|capture|contest' knowledge/trust/trust-anchors-and-governance.md
  EXPECT: Anchor origin and governance cannot remain an implicit algorithm parameter.
  EVIDENCE: Anchor declarations cover domain, mandate, trust-mass allocation, diversity, dependencies, change authority, monitoring, capture, contest, unknown-community entry, impact simulation, rollout, and rollback.

- [x] G14: A domain-independent adversarial scenario suite tests honest cold-start, unknown communities, malicious communities, Sybils, collusion, context laundering, revocation, disagreement, pseudonymity, recipient misuse, and replacement by direct experience.
  CHECK: python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md
  EXPECT: /SCENARIOS: 15\/15 present/ and /REQUIRED THREATS: complete/
  EVIDENCE: `SCENARIOS: 15/15 present` and `REQUIRED THREATS: complete`; the regression test also removes S15 and proves the validator rejects the mutation.

- [x] G15: Every pre-rebase concept was re-read and either generalized, retained as a core invariant, or explicitly classified as an edge/lineage concept; no job-market-centered sentence remains in core vision, trust, evidence, passport, or rating cards.
  CHECK: python3 scripts/check_rebase.py knowledge
  EXPECT: /REBASE COVERAGE: complete/ and /CORE JOB-MARKET LEAKS: 0/
  EVIDENCE: `REBASE COVERAGE: complete (36/36)` and `CORE JOB-MARKET LEAKS: 0`; the disposition register names every pre-rebase path and the mutation test proves a job-first regression fails.

- [x] G16: Job-market material remains complete and navigable under an application layer rather than being deleted or mistaken for the core product.
  CHECK: test -f knowledge/applications/job-market.md && rg -n 'edge application|external job-market|hiring' knowledge/applications/job-market.md
  EXPECT: The job-market edge card exists and retains its boundary.
  EVIDENCE: The application card preserves the three information cadences, purpose-bound application view, ratings boundary, ESCO occupational containment, external integration boundary, recipient accountability, and the living-CV lineage.

- [x] G17: The NeuroArxiv evidence is preserved with verified paper identifiers, source-specific takeaways, traps, and an explicit separation between paper claims and RataHQ synthesis.
  CHECK: rg -n '1012\.1358|1607\.02232|2308\.01539|2211\.01179|Paper evidence|RataHQ synthesis' knowledge/prior-art/trust-propagation-research.md
  EXPECT: Four verified finalists and provenance discipline are present.
  EVIDENCE: All four verified identifiers are present with separate “Paper evidence” and “RataHQ synthesis” sections, limitations, a recommended experiment, and verification measures.

- [x] G18: The rebased bundle is conformant, fully indexed, placeholder-free, internally linked, and its deterministic tests pass.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && python3 scripts/check_rebase.py knowledge && python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md && bash scripts/test_rebase_checks.sh && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge; then exit 1; else echo NO_PLACEHOLDERS; fi
  EXPECT: /INDEX COVERAGE: complete/, /OKF 0.2 VALID/, /OKF_LINTER_TESTS_OK/, /REBASE COVERAGE: complete/, /SCENARIOS: 15\/15 present/, /REBASE_CHECK_TESTS_OK/, and /NO_PLACEHOLDERS/
  EVIDENCE: `INDEX COVERAGE: complete`, `OKF 0.2 VALID`, `OKF_LINTER_TESTS_OK`, `REBASE COVERAGE: complete (36/36)`, `CORE JOB-MARKET LEAKS: 0`, `SCENARIOS: 15/15 present`, `REQUIRED THREATS: complete`, `REBASE_CHECK_TESTS_OK`, and `NO_PLACEHOLDERS` all passed together.

- [x] G19: A four-pass expert audit finds no cheap substitution, contradiction, missing link, falsely stable mechanism, or unsupported completion claim.
  EVIDENCE: Pass 1 completed the implementation and 36-card disposition. Pass 2 split the three outputs into deep cards and added the technology-feasibility boundary. Pass 3 found and repaired the hidden-adverse derivation contradiction by separating admission, retention, derivation, disclosure, and explanation authority. Pass 4 normalized interpreting-authority vocabulary, clarified exit versus independent claims, rechecked global-versus-universal language, and reran every deterministic gate. All mechanism choices that still require evidence remain draft.
