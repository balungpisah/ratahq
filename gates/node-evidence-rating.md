# Gates: Evidence and rating integration

Historical gate record: preserved as evidence of the initial passport-first build; not current readiness evidence.
historical: true

Scope: Evidence semantics support concise rating without collapsing provenance or overstating truth.

- [x] G1: Evidence and rating leaf gates are fully met.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/leaf-evidence.md gates/leaf-rating.md
  EXPECT: /UNMET: 0/
  EVIDENCE: Parent status checks report `ALL MET (5 met)` for `gates/leaf-evidence.md` and `ALL MET (6 met)` for `gates/leaf-rating.md`.

- [x] G2: Integration reread confirms each rating input retains claim kind, authority, independence, evidence, context, review, recency, and dispute state.
  EVIDENCE: `knowledge/evidence/evidence-kinds.md` keeps six kinds separate; `knowledge/evidence/authority-and-claims.md` defines the claim envelope; `knowledge/rating/rating-principles.md` laws 2–10 preserve purpose, evidence, scoped authority, uncertainty, recency, drillability, lifecycle, omissions, and manipulation resistance.
