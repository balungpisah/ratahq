# Gates: Rating, progressive disclosure, and attack resistance

Historical gate record: preserved as evidence of the initial passport-first build; not current readiness evidence.
historical: true

Scope: The need for compression, bounded rating laws, uncertainty, threat model, defenses, and unresolved rating form.

- [x] G1: Four rating concepts exist with conformant frontmatter.
  CHECK: test -f knowledge/rating/progressive-disclosure.md && test -f knowledge/rating/rating-principles.md && test -f knowledge/rating/attack-model.md && test -f knowledge/rating/rating-form-open-question.md && echo RATING_FILES_OK
  EXPECT: RATING_FILES_OK
  EVIDENCE: RATING_FILES_OK

- [x] G2: Rating is permitted but constrained against a single opaque universal score.
  CHECK: rg -i 'rating.*permit|single opaque universal|person.*worth|domain-specific' knowledge/rating/rating-principles.md
  EXPECT: /single opaque universal/
  EVIDENCE: 2. **Name the context and purpose.** Identify the relevant role, conditions, audience, and intended use. A rating is domain-specific and purpose-bound, not transferable by default to a different domai

- [x] G3: Progressive disclosure contains first-glance, explanation, and proof depths.
  CHECK: rg -i 'first glance|why|proof|drill|evidence' knowledge/rating/progressive-disclosure.md
  EXPECT: /first glance/
  EVIDENCE: - the explanation cites evidence that cannot be traced at the proof depth without disclosing the limitation; | - the proof contains a material dispute, contradiction, stale input, or common-source dep

- [x] G4: Threat model covers identity, collusion, volume farming, AI-generated discussion, compromised issuers/apps, staleness, retaliation, and selective disclosure.
  CHECK: rg -i 'fake identit|collusion|volume farming|AI-generated|compromised|stale|retaliat|selective disclosure' knowledge/rating/attack-model.md
  EXPECT: /collusion/
  EVIDENCE: - privacy, consent, retaliation, and compelled-disclosure harms; | - behavior under compromised sources and compound attacks, not only honest inputs.

- [x] G5: Percentile and final rating mechanics remain honestly open with evaluation criteria, not a disguised decision.
  CHECK: rg -i 'percentile|open question|must not.*selected|evaluation criteria' knowledge/rating/rating-form-open-question.md
  EXPECT: /percentile/
  EVIDENCE: | **Percentile** | Gives a compact relative position within a reference population and may be familiar to readers. | It requires a defensible comparison population, sampling boundary, time window, and

- [x] G6: Expert reread confirms proposed defenses are hypotheses and no attack-proof claim is made.
  EVIDENCE: Manual expert reread: knowledge/rating/attack-model.md:15-17 explicitly makes defenses testable hypotheses, not guarantees; knowledge/rating/rating-principles.md:62 explicitly says attack resistance does not mean attack-proof.
