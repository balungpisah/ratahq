# Gates: propagation monitoring, attacks and falsification

Scope: A complete monitoring and offline falsification program that can reject propagation without turning anomalies into adverse facts.

- [x] M1: Distribution, concentration, anchor sensitivity, edge contribution, depth/path concentration, newcomer reach and coverage/exclusion metrics are defined with scope and interpretation limits.
  EVIDENCE: Renewed-review SP-MAJ-02 repaired: every terminal ledger declares exact `F_L`, anchor-origin `A_L`, depth-positive `D_L` and `F_L=A_L+D_L`; anchor concentration uses `A_L`, non-anchor concentration/path/edge metrics use `D_L`, and all earlier scoped distribution, sensitivity, balance and coverage contracts remain.

- [x] M2: Reciprocal rings, dense clusters, source/control concentration, churn, bursts, deletion, on/off behavior and identity budgets 1/10/100/1000 have monitoring and bounded response semantics.
  EVIDENCE: Mandatory source/principal/controller/application/tenant/issuer/funding/appointment concentration retains depth-positive atomic tags through dependency collapse, clipping and sinks, reconciles exactly to each ledger's `D_L`, never invents anchor control, keeps protected groups nonexportable and applicable unknowns release-blocking, and preserves the earlier bounded attack responses.

- [x] M3: Calibration, uncertainty/withholding, false-positive flags, disputes/corrections/appeals/harm reports, parameter deltas and drift/rollback signals are defined.
  EVIDENCE: The monitoring card defines outcome-independent calibration, risk–coverage/withholding, reviewed-flag, case/remedy, immutable successor-delta and scoped drift contracts; SP-09–SP-15 and SP-20 provide falsifying cases.

- [x] M4: Anomalies may cap influence, increase uncertainty, hold a release, trigger investigation or disable an output class but never automatically become adverse person facts.
  EVIDENCE: All three cards state this nonclaim boundary; trigger states act on releases/output classes, telemetry cannot enter evidence/identity/eligibility, and every stress scenario fails if topology, flags, containment or incident association becomes a person fact.

- [x] M5: Simulator covers honest/adversarial synthetic graph families, lawful replay, strategy generators, direct/Bayesian/bounded/no-propagation baselines, and deterministic seeds/manifests.
  EVIDENCE: The manifest now pins per-query ledger/denominator kind plus exact `F_L`/`A_L`/`D_L`; SP-22 adds byte-pinned anchor-only, anchor-plus-one-hop and clipped node/sink cases, while the existing honest/adversarial/replay/baseline program and deterministic full-rebuild oracle remain.

- [x] M6: Utility, calibration, fairness/exclusion, privacy, attack amplification, sensitivity and uncertainty measures have preregistered success/rejection envelopes without fabricated production thresholds.
  EVIDENCE: Concentration/sensitivity now conjunctively rejects origin/tag/authority gaps, full-vs-depth-positive substitution, denominator reuse, invented anchor attribution, `unknown`, `not-measurable`, additive/causal conflation or reconciliation/rebuild failure; prospective `LCB`/`UCB`/`T_*` formulae remain value-free.

- [x] M7: Shadow promotion, rollback and reversion criteria preserve no propagation/direct evidence as first-class winners and include stress scenarios for every named attack family.
  EVIDENCE: All 22 scenarios remain fail-closed. SP-21 preserves atomic principal/control/dependency/clipping tests; SP-22 rejects full-for-depth-positive substitution, undeclared anchor principal/control, dropped restart atoms, cross-ledger denominator reuse and double counting while the safe winner remains direct evidence/no propagation.

## Four-pass leaf record

1. **Contract pass:** read renewed exact-commit review `46eaabb`, reopened M1/M2/M5/M6/M7, and selected its recommended convention: depth-zero restart stays in a separate anchor-origin denominator while non-anchor groupings partition only depth-positive mass.
2. **Trace pass:** traced the disjoint origin classes and every required source/principal/controller/application/tenant/issuer/funding/appointment/dependency/anchor/depth/route/target/sink tag through collapse, clipping, terminal ledgers, simulator manifest and SP-21/SP-22.
3. **Adversarial pass:** SP-22 tests anchor-only, mixed one-hop and clipped node/sink fixtures plus full-for-depth-positive substitution, invented anchor attribution, dropped restart atoms, denominator reuse, double count and origin relabeling; every mutation is an explicit fail-closed condition.
4. **Validation pass:** OKF index/link lint passed; structural assertions found exactly SP-01–SP-22, all required denominator/mutation terms and none of the three superseded contradictory denominator phrases; `git diff --check` passed for all four owned files.
