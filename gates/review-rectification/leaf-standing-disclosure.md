# Gates: standing, disclosure, identity, and exit

Scope: Resolve B2, B3, M7–M10, and the privacy portions of M15 while preserving useful global computation.

- [x] SD1: Network standing defines common, private/purpose, and internal experimental modes with noninterchangeable inputs, visibility, purpose, comparability, explanation, exit, and withholding.
  CHECK: rg -n 'Common standing|Purpose-relative projection|Internal experiment|Input universe|Visibility|Comparability|Exit|Withhold|noninterchangeable' knowledge/trust/network-standing.md
  EXPECT: Three modes and their contracts are explicit.
  EVIDENCE: `knowledge/trust/network-standing.md:14-28` defines the three noninterchangeable mode contracts and every required dimension; `:34-44` gives their common envelope; `:54-56` fixes hidden-input failure behavior and post-exit scope. The exact CHECK returns all required terms, and `python3 scripts/check_review_rectification.py knowledge --check standing` prints `NETWORK STANDING MODE SHAPES: present`.

- [x] SD2: Disclosure-selection regimes distinguish curated examples, frame-complete sets, rule-bound samples, and illustrative evidence, with permitted claims and no deceptive completeness label.
  CHECK: rg -n 'Subject-curated|Frame-complete|Rule-bound sample|Illustrative|Permitted conclusion|representative|outcome-conditioned' knowledge/trust/disclosure-selection.md
  EXPECT: Four regimes and claim limits are explicit.
  EVIDENCE: The four-regime table gives distinct permitted conclusions. The frame-privacy section fixes frame membership before outcomes, separates enumeration/content/completeness-fact authority, and makes the outward view subject-curated in both hidden-item counterfactuals when completeness authority is absent. S16 and the completeness-leak mutant exercise that rule.

- [x] SD3: Protected-input noninterference defines observable equivalence and a restricted-process exception with threshold, independent authority, safe notice, audit, expiry, and remedy.
  CHECK: rg -n 'observable|noninterference|Restricted process|threshold|independent|safe notice|audit|expiry|remedy' knowledge/trust/visibility-and-derivation-authority.md
  EXPECT: Noninterference and every exception control appear.
  EVIDENCE: Observable equivalence covers value, confidence, eligibility, availability, explanation, errors, timing, refresh, and downstream action. The separately labeled Restricted process has threshold, independent authority, safe notice/representation, audit, expiry, remedy, and a categorical ban on editing standing. The S17 protected-penalty mutant is rejected.

- [x] SD4: Identity influence defines pseudonym rights, common control, independence, privacy-safe influence limits or explicit unavailability, probing resistance, and accepted residual Sybil risk.
  CHECK: rg -n 'pseudonym|common control|independence|influence|unavailable|probing|residual Sybil' knowledge/trust/identity-and-influence-plurality.md
  EXPECT: Privacy and integrity tradeoff is determinate.
  EVIDENCE: The identity policy allows linkage effects only when the person deliberately enters the declared assurance process and accepts disclosure of the assurance state. Otherwise one uniform structural rule applies to the full proposition class before any hidden-link query. Trustee mandate, appointment, removal, review, contest, and appeal trace to the charter. S07, S19, S30, and the hidden-link mutant guard the counterfactual.

- [x] SD5: Nonparticipant and post-exit states determine retention, identity resolution, graph eligibility, output eligibility, discoverability, notice, contest, and independent public claims.
  CHECK: rg -n 'Nonparticipant|retention|identity resolution|graph eligibility|output eligibility|discoverability|notice|contest|public claim' knowledge/trust/nonparticipant-and-post-exit.md
  EXPECT: Post-exit behavior is complete.
  EVIDENCE: The state table defines retention, identity resolution, graph and output eligibility, discoverability, notice, contest, and erasure independently. S18 now permits a public claim only in its source/claim context and forbids person standing, people search, cross-claim search, and dossiers; the exit-discovery mutant is rejected.

- [x] SD6: Uncertainty distinguishes epistemic meaning from proportionate decision response and requires alternatives, notice, impact review, and remedy.
  CHECK: rg -n 'epistemic|decision response|proportionate|alternative|notice|impact|remedy' knowledge/trust/evidence-sufficiency.md
  EXPECT: Unknown is not distrust but may have bounded operational consequences.
  EVIDENCE: `knowledge/trust/evidence-sufficiency.md:34-50` states that unknown is not distrust, separately permits a proportionate bounded decision response, and requires less restrictive alternatives, notice, disparate-impact review, contest, reassessment, and remedy without promising a favorable outcome. `knowledge/passport/coverage-and-unobserved-contribution.md:27-28` applies the distinction to coverage states. The exact CHECK returns all required terms.

- [x] SD7: Four-pass reread finds no hidden-input side channel, cherry-picking route, ambient dossier, or global/relative output collapse.
  EVIDENCE: Pass 1 verified mode, authority, selection, identity, exit, and uncertainty interfaces. Pass 2 replayed the first review plus F2/F3/F6 counterexamples. Pass 3 ran field-local semantic guards and five negative mutants. Pass 4 searched all hidden/protected/unavailable/complete/representative/dossier/Common/Purpose-relative seams and found no remaining direct contradiction; private inputs have no unauthorized observable effect, curated evidence cannot claim the hidden frame, public claims cannot restore a person surface, and standing modes cannot inherit one another's inputs or publication status.
