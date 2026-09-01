# Integration gates: frozen evaluation and production preparation

- [ ] RP1: The production release gate accepts only the exact frozen preregistration and technical advancement package.
  EVIDENCE: BLOCKED — exact-package validation is implemented and tested, but the consumed campaign produced no technical advancement package. A future package requires a new approved campaign.
- [x] RP2: Held-out failure or absent external authorization leaves production abstained; no local artifact can self-authorize representative validity or production.
  EVIDENCE: failed execution artifact sets every authority false; consumer output remains `propagation-not-authorized`; release tests require a separate active, current external authorization bound to the exact package digest.
- [x] RP3: End-to-end replay, tamper, rollback, and public-contract checks pass.
  EVIDENCE: one-use replay refused; gameplay/package mutation tests pass; release rollback/staleness tests pass; public contract, deterministic report replay, three PostgreSQL process journeys, and diff hygiene pass.
