# Gates: Foundation integration

Historical gate record: preserved as evidence of the initial passport-first build; not current readiness evidence.
historical: true

Scope: Vision and passport form one coherent product definition.

- [x] G1: Vision and passport leaf gates are fully met.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/leaf-vision.md gates/leaf-passport.md
  EXPECT: /UNMET: 0/
  EVIDENCE: Parent status checks report `ALL MET (4 met)` for both `gates/leaf-vision.md` and `gates/leaf-passport.md`.

- [x] G2: Integration reread confirms passport ownership, external job-market role, and the three clocks do not contradict the north star.
  EVIDENCE: `knowledge/vision/north-star.md` makes external opportunity and person control coequal; `knowledge/passport/three-clocks.md` classifies update cadence without authorizing disclosure; `knowledge/passport/person-controlled-disclosure.md` requires a current purpose, audience, scope, and authorization.
