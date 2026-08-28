# Standing successor v4 provenance/recomputation gates

- [x] P1: Analysis accepts world-bearing execution bundles and independently regenerates each world/view/method row before calibration or metrics.
  EVIDENCE: `ExecutedCellBundle` carries the exact `WorldArtifact`; `analyze_successor_inner` validates census shape, then validates each world, rebuilds its canonical view, reruns all nine methods and requires exact execution equality before row conversion/calibration. The full runner contract passes over 40 cells.

- [x] P2: Runner bindings require the exact v4 fixture digest and exact frozen implementation identity; dummy and cross-freeze identities refuse.
  EVIDENCE: freeze `6b58b7cfb84dbd70b5d54456b36f3b654fa1a840` validates fixture bytes SHA-256 `2a13c7c636de938fe55f6d8739267f379cdf271bdca60d5ff6a05475f32d4d4a` and constructs the only preregistered `RunnerBinding` from that digest plus core baseline `e3ae6cf0880c0d30c9d1781900fd0ca2b217928d`; binding/cell substitutions refuse in focused tests.

- [x] P3: Report validity is defined against exact bound input bundles and recomputes calibration, all metrics, dense products and controls rather than trusting self-hashes.
  EVIDENCE: `SuccessorReport::validate_against` and `validate_authorized_heldout_against` rebuild the complete report through the corresponding analysis path and require structural equality. The runner contract exercises the development path and rejects a rehashed report-coordinate substitution against unchanged exact inputs.

- [x] P4: Coordinated rehash mutations of worlds, outputs, truth, calibration, metrics, controls and lineage all refuse.
  EVIDENCE: world, analysis and runner contracts reject synthetic/provenance changes, row/output/truth/support/candidate hashes, dense basis, census/binding coordinates, method products, metrics, controls, dispositions and report hashes; the world-bearing `bad_basis` mutation is rehashed internally yet refuses because it does not recompute from its world.
