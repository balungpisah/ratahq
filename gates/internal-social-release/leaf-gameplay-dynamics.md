# Leaf gates: all-scenario internal behavioral execution

- [x] GD1: SP-01–SP-22 each execute a candidate-bound internal treatment rather than relying only on fixture prose or a structural trace.
  EVIDENCE: `scripts/test_standing_gameplay.sh` measured 22/22 candidate-bound scenarios and 24 candidate executions (SP-04 has supported, contested, and unavailable executions), each with the candidate plus all seven comparators from a canonical synthetic world.
- [x] GD2: Patient infiltration, whitewashing, strategic deletion, on/off attack, popularity feedback, sparse-community, privacy-probing, and compound treatments execute state transitions with matched controls.
  EVIDENCE: gameplay scenario census is 22/22; every scenario has fixture/control artifact SHA-256 lineage and at least one candidate/comparator execution. Dynamic fixtures remain diagnostics and are not counted as candidate evidence.
- [x] GD3: Every scenario records named outcomes, direction, development threshold/harm ceiling, abstention behavior, and exact lineage without claiming representative validity.
  EVIDENCE: measured fixture disposition census is 13 passed, 7 failed, 2 unavailable; held-out evidence count is 0, production and advancement authorization are false, external affected-party evidence remains pending, and source-frozen development threshold provenance is explicit.
- [x] GD4: Scenario tests, deterministic report replay, tamper refusal, strict Clippy, and pinned digest pass.
  EVIDENCE: `scripts/test_standing_gameplay.sh` passed strict locked all-target Clippy, 5 gameplay report tests, 4 candidate-adapter tests, byte-for-byte replay, checker/tamper refusals, and pinned SHA-256 `b5ae384e667cf6d83fbd8443884f893d3085b3a331c3fa07f347426b2b69613e` on 2026-09-01.
