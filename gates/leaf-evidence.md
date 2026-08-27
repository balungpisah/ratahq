# Gates: Activity and evidence ontology

Historical gate record: preserved as evidence of the initial passport-first build; not current readiness evidence.
historical: true

Scope: Activity from ordinary text discussion through app-tracked work, distinct evidence kinds, claim authority, and explicit lifecycles.

- [x] G1: Four evidence concepts exist with conformant frontmatter.
  CHECK: test -f knowledge/evidence/activity-spectrum.md && test -f knowledge/evidence/evidence-kinds.md && test -f knowledge/evidence/authority-and-claims.md && test -f knowledge/evidence/claim-lifecycle.md && echo EVIDENCE_FILES_OK
  EXPECT: EVIDENCE_FILES_OK
  EVIDENCE: EVIDENCE_FILES_OK

- [x] G2: Ordinary discussion and tracked real activity are both represented with different evidentiary limits.
  CHECK: rg -i 'discussion|text|tracked|activity|volume.*quality' knowledge/evidence/activity-spectrum.md
  EXPECT: /discussion/
  EVIDENCE: Activity volume is not evidence quality. Event counts, time spent, message frequency, commits, clicks, or streaks can describe quantity within a source's boundary, but cannot by themselves establish d

- [x] G3: Six evidence classes and the self-declaration rating boundary are explicit.
  CHECK: rg -i 'self-declaration|human testimony|app.*witness|institution|reviewed outcome|derived interpretation|cannot independently.*rating' knowledge/evidence/evidence-kinds.md knowledge/evidence/authority-and-claims.md
  EXPECT: /self-declaration/
  EVIDENCE: knowledge/evidence/evidence-kinds.md:Multiple claims from one controlling source do not become independent through repetition or format changes. A person's statement quoted by their own app export is

- [x] G4: Every claim kind is required to declare withdrawal, correction, supersession, dispute, revocation, expiry, and finality semantics.
  CHECK: rg -i 'withdraw|correct|supersed|disput|revok|expir|final' knowledge/evidence/claim-lifecycle.md
  EXPECT: /supersed/
  EVIDENCE: | Derived interpretation | Its author may withdraw the interpretation from use while preserving lineage to prior presentation where required. | The interpreter issues a linked correction for input, me

- [x] G5: Expert reread confirms cryptographic authenticity is never equated with factual truth.
  EVIDENCE: knowledge/evidence/authority-and-claims.md:49-55 separates origin and integrity from factual confidence, preserves the self-declaration boundary even when authenticated, and explicitly selects no cryptographic protocol or storage architecture.

## Four-pass audit

1. Implement completely: created all four contracted concepts and covered the activity spectrum, six evidence kinds, shared claim envelope, authority boundary, and per-kind lifecycle semantics.
2. Re-read as a domain expert: aligned spectrum labels to the exact evidence-kind vocabulary and confirmed that observation, authority, independence, consent, contest, and provenance remain separate questions.
3. Hunt defects: `git diff --check`, YAML frontmatter parsing, relative-link resolution, and a six-row/eight-column lifecycle matrix check all passed.
4. Polish that costs nothing: re-read all 204 concept lines after the defect pass; no further correction or clarity improvement was found.
