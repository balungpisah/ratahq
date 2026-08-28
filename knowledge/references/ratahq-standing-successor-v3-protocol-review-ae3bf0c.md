Independent cold protocol/statistics review — exact target `ae3bf0ca9a9f2b7a60446cf5d5b486b0a09c5a4d`

Independence/conflicts: I did not author the target, had no successor-seed access, and have no known conflict. Review was read-only. I did not access external custody, generate any world/report, execute held-out coordinates, or rerun tests that generate worlds.

Verdict: **Not ready for held-out execution**

Severity counts: **0 Blocker, 3 Major, 1 Minor, 4 Note**

Findings

1. **Major — The dense differential is matched at the world-basis level but not at the analysis-target/support level.**  
   `experiments/standing-propagation-oracle/src/successor_runner.rs:938-975` validates common typed coordinates and the 60 target/truth/utility census, but does not require identical candidate-supported target identities. `experiments/standing-propagation-oracle/src/successor_runner.rs:1629-1656` independently drops unsupported rows in each treatment family, then compares two separately denominated means; even the report validator permits unequal positive supported counts at `:1235-1254`. This can confound orientation change with treatment-induced reachability/support-composition change, so it is not a dense paired-target estimand despite the preregistered matched differential at `experiments/standing-propagation-oracle/fixtures/falsification-pilot-v3.preregistration.json:164-166`. Freeze the common-support rule or a full-60-target unsupported mapping, bind exact paired target IDs, and report asymmetric availability separately before execution.

2. **Major — The evaluator-label permutation control is recorded but never applied to an executed input.**  
   The shell constructs a target permutation at `experiments/standing-propagation-oracle/src/successor_world.rs:903-924`, but `experiments/standing-propagation-oracle/src/successor_runner.rs:1459-1485` calls `execute_mechanism` twice on the identical canonical mechanism. The permutation only contributes to an artifact hash; no evaluator rows or labels are transformed and consumed. Therefore zero divergence is tautological, not the preregistered “base versus evaluator-label-permuted execution divergence indicator” at `experiments/standing-propagation-oracle/fixtures/falsification-pilot-v3.preregistration.json:174-176`. The controlled execution must actually traverse the label-bearing join/evaluation surface while proving the mechanism surface unchanged.

3. **Major — The one-run authorization object does not cryptographically or semantically bind several fields it claims to bind.**  
   `experiments/standing-propagation-oracle/src/replacement_preregistration.rs:451-475` carries target commit, report digest, cell-set digest, nonce, issuer, and reviewer facts, but `:477-518` checks the target/report/cell-set/nonce mostly for shape and literal strings. It does not compare `review_target_commit` with the reviewed exact target, verify report bytes/digest or issuer authority, recompute the held-out cell-set digest, or atomically consume the nonce. The contract test demonstrates acceptance of arbitrary repeated-hex values at `experiments/standing-propagation-oracle/tests/replacement_preregistration_contract.rs:168-200`. Public held-out APIs remain safely refused, but the claimed future reviewer/one-run authority boundary is not yet executable without new degrees of freedom.

4. **Minor — Unused decision thresholds conflict with the declared descriptive-only/no-advancement protocol.**  
   The fixture fixes `advancement_rule: null` and structural non-authorization at `experiments/standing-propagation-oracle/fixtures/falsification-pilot-v3.preregistration.json:194-200`. Nevertheless `experiments/standing-propagation-oracle/src/successor_analysis.rs:574-635` freezes zero, one-eighth, and compound cohort thresholds, and the test explicitly calls them metric thresholds at `experiments/standing-propagation-oracle/tests/successor_analysis_contract.rs:94-110`. They are currently unused, so they do not alter the descriptive report, but they are latent post-result decision degrees of freedom. Remove them or mark every threshold `DescriptiveOnly`.

Notes

5. **Note — Counts and denominators recompute exactly.**  
   `5 families × 3 splits × 4 replicates = 60 cells`; held-out is `5 × 4 = 20`. Each cell has `64 − 4 = 60` nonanchor targets and `60 × 9 = 540` rows. Totals are `60 × 540 = 32,400`, held-out `20 × 540 = 10,800`, and one report `40 × 540 = 21,600`. Per method, calibration and application populations are each 1,200 rows. Application marginalized/noncohort denominators are respectively `4 × 8 = 32` and `1,200 − 32 = 1,168`.

6. **Note — Common estimand, calibration separation, and abstention mapping are otherwise coherent.**  
   Fixed per-method four-bin Beta(1,1) fitting uses supported training rows only at `experiments/standing-propagation-oracle/src/successor_analysis.rs:391-449`; application rejects training rows and maps unsupported outputs to exact `1/2` at `:467-509`. Brier and ECE use the complete 1,200-target method population, coverage remains separate, confident-error boundaries are inclusive, and zero confident denominators remain typed failures.

7. **Note — Descriptive-only handling avoids multiplicity-driven winner selection.**  
   Reports structurally keep the candidate rejected, no propagation retained, and advancement/production false at `experiments/standing-propagation-oracle/src/successor_runner.rs:1577-1607`. No inferential multiplicity correction is needed while no threshold, winner, or advancement decision is permitted; Finding 4 should be resolved to keep that boundary unambiguous.

8. **Note — Freeze, custody, and predecessor evidence reconcile exactly.**  
   Workspace was clean and `HEAD` equaled the target. The v3 fixture byte SHA-256 recomputed as `09f8a194853f2589099346afc0a771b6f691262056df292c64ae2455941695b1`; compact canonical-document SHA-256 recomputed as `f33674dd16cad89e8fbc40c3ed01263abfd81f8d2c47b46a5027e2b1256f742c`, matching `knowledge/prior-art/standing-successor-replacement-freeze.md:19`. Only the commitment is tracked in the reviewed v3 surfaces. Public execution and analysis refuse held-out cells at `experiments/standing-propagation-oracle/src/successor_runner.rs:255-265` and `:1369-1389`. The predecessor v1 preregistration and result blobs, and the rejected v2 fixture, remain byte-identical to their referenced baselines.
