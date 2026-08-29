# Standing successor v6 capability API containment gates

- [x] A1: External callers cannot construct caller-selected v6 lineage/policy/tracker state or mint a live claim; those seams are crate-private while signed-artifact parsing and historical audit remain public.
  CHECK: python3 scripts/check_v6_capability_containment.py
  EXPECT: /V6_CAPABILITY_CONTAINMENT_OK/
  EVIDENCE: `python3 scripts/check_v6_capability_containment.py` exited 0 and printed `V6_CAPABILITY_CONTAINMENT_OK`.

- [x] A2: Legacy authorization consumption, plaintext runtime-seed verification and authorized held-out world generation are crate-private, while the frozen v5 public entry still refuses before inspecting any supplied path.
  CHECK: cargo test --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test successor_v5_preregistration_contract rejected_v5_entry_refuses_before_any_path_access
  EXPECT: /test result: ok/
  EVIDENCE: Exact focused command exited 0: `rejected_v5_entry_refuses_before_any_path_access ... ok`; `1 passed; 0 failed`.

- [x] A3: The stored-byte replay witness remains executable and passing, proving that visibility containment has not been mislabeled as campaign-global singleton enforcement.
  CHECK: cargo test --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test successor_v6_custody_contract stored_claim_evidence_replays_into_two_live_process_capabilities
  EXPECT: /test result: ok/
  EVIDENCE: Exact focused command exited 0: `stored_claim_evidence_replays_into_two_live_process_capabilities ... ok`; `1 passed; 0 failed`.

- [x] A4: Formatting, strict all-target lint, world/custody/publication/audit contracts and the capability-typed runner seam pass without protected-state access.
  CHECK: bash scripts/check_v6_capability_regressions.sh
  EXPECT: /V6_CAPABILITY_REGRESSIONS_OK/
  EVIDENCE: `bash scripts/check_v6_capability_regressions.sh` exited 0 and printed `V6_CAPABILITY_REGRESSIONS_OK`; strict Clippy, formatting and generated public-Rustdoc absence checks passed, with 4 v5, 7 custody, 12 world, 1 focused runner, 4 audit and 4 publication tests passing.
