# Gates: standing, disclosure, identity, and exit

Scope: Resolve B2, B3, M7–M10, and the privacy portions of M15 while preserving useful global computation.

- [x] SD1: Network standing defines common, private/purpose, and internal experimental modes with noninterchangeable inputs, visibility, purpose, comparability, explanation, exit, and withholding.
  CHECK: rg -n 'Common standing|Purpose-relative projection|Internal experiment|Input universe|Visibility|Comparability|Exit|Withhold|noninterchangeable' knowledge/trust/network-standing.md
  EXPECT: Three modes and their contracts are explicit.
  EVIDENCE: The mode matrix defines all three contracts and every required dimension. Its Common-view boundary limits Common standing to a complete `limited-reversible` surface, named authenticated Advisory viewers, and one identical value; it refuses anonymous publication and material filtering. The exact CHECK returns every term, and the standing checker reports `NETWORK STANDING MODE SHAPES: present`.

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
  EVIDENCE: Deliberately authorized, established common control counts once. Unresolved or unauthorized linkage instead uses one uniform structural rule and openly reports the finite bound demonstrated at preregistered 1/10/100/1,000-identity budgets; it promises neither zero gain nor protection beyond tested capabilities. Missing, stale, breached, or purpose-inadequate bounds make the whole class unavailable. S07/S19/S30/S32 and both hidden-link and zero-gain mutants enforce the branches.

- [x] SD5: Nonparticipant and post-exit states determine retention, identity resolution, graph eligibility, output eligibility, discoverability, notice, contest, and independent public claims.
  CHECK: rg -n 'Nonparticipant|retention|identity resolution|graph eligibility|output eligibility|discoverability|notice|contest|public claim' knowledge/trust/nonparticipant-and-post-exit.md
  EXPECT: Post-exit behavior is complete.
  EVIDENCE: The state table defines retention, identity resolution, graph/output eligibility, discoverability, notice, contest, and erasure independently. Re-entry is a new participation epoch with same-context, new-context, voluntary-linkage, and disputed-linkage branches; recovery restores no graph authority, consent, standing, or claims. S18/S33 and the exit-discovery and re-entry-resurrection mutants enforce the boundary.

- [x] SD6: Uncertainty distinguishes epistemic meaning from proportionate decision response and requires alternatives, notice, impact review, and remedy.
  CHECK: rg -n 'epistemic|decision response|proportionate|alternative|notice|impact|remedy' knowledge/trust/evidence-sufficiency.md
  EXPECT: Unknown is not distrust but may have bounded operational consequences.
  EVIDENCE: `knowledge/trust/evidence-sufficiency.md:34-50` states that unknown is not distrust, separately permits a proportionate bounded decision response, and requires less restrictive alternatives, notice, disparate-impact review, contest, reassessment, and remedy without promising a favorable outcome. `knowledge/passport/coverage-and-unobserved-contribution.md:27-28` applies the distinction to coverage states. The exact CHECK returns all required terms.

- [x] SD7: Four-pass reread finds no hidden-input side channel, cherry-picking route, ambient dossier, or global/relative output collapse.
  EVIDENCE: Pass 1 traced proposition→access→graph→output→recipient/lifecycle. Pass 2 replayed the original, fresh, and immutable counterexamples, including Common-stage selection, unresolved Sybils, and re-entry. Pass 3 ran all ten scenario contracts and the expanded mutation suite. Pass 4 searched hidden/protected/completeness/dossier/Common/Purpose-relative/recovery seams. Private inputs have no unauthorized observable effect; Common standing cannot enter material selection; unresolved identity multiplication is bounded rather than denied; exit cannot be reversed by login or a public claim.
