# Gates: Living passport and job-market interface

Historical gate record: preserved as evidence of the initial passport-first build; not current readiness evidence.
historical: true

Scope: The passport's three clocks, ownership, purpose-bound disclosure, intent, and external application role.

- [x] G1: Four passport concepts exist with conformant frontmatter.
  CHECK: test -f knowledge/passport/living-passport.md && test -f knowledge/passport/three-clocks.md && test -f knowledge/passport/person-controlled-disclosure.md && test -f knowledge/passport/job-market-integration.md && echo PASSPORT_FILES_OK
  EXPECT: PASSPORT_FILES_OK
  EVIDENCE: PASSPORT_FILES_OK; all four frontmatter blocks at lines 1-11 contain non-empty type, title, one-sentence description, tags, and an allowed status, with no timestamp.

- [x] G2: The three clocks preserve foundational, accumulating, and living information while stating that stability does not imply relevance or disclosure.
  CHECK: rg -i 'foundational|accumulating|living|stability.*(relevance|disclos)' knowledge/passport/three-clocks.md
  EXPECT: /foundational/
  EVIDENCE: three-clocks.md:19 names foundational examples and explicitly separates stability from job relevance and disclosure; lines 23 and 27 define accumulating history and living community activity.

- [x] G3: Intent/availability and purpose-bound person authorization are explicit.
  CHECK: rg -i 'intent|availability|purpose-bound|authoriz' knowledge/passport/person-controlled-disclosure.md knowledge/passport/job-market-integration.md
  EXPECT: /purpose-bound/
  EVIDENCE: three-clocks.md:29-33 makes intent and availability the separate fastest-changing state; person-controlled-disclosure.md:17-27 defines purpose-bound authorization; job-market-integration.md:19 applies it externally.

- [x] G4: Expert reread confirms the passport is useful as a living CV without becoming a public background-check database.
  EVIDENCE: Four-pass review complete: P1 produced all four concepts; P2 clarified maintained passport versus purpose-selected CV view at living-passport.md:15,31; P3 separated current intent from authorization at three-clocks.md:31-33; P4 tightened presentation and authorization-period wording at living-passport.md:19 and person-controlled-disclosure.md:24. Anti-database boundaries appear at living-passport.md:37, person-controlled-disclosure.md:39-41, and job-market-integration.md:33; integration choices remain open at job-market-integration.md:35-37.
