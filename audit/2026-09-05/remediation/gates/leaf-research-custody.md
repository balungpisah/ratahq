# Gates: research-custody

Scope: CUSTODY-01..03 and RESEARCH-05 if bounds live in owned files. Own successor/replacement/two_channel/bounded_artifact/heldout bin and matching tests. Fake clocks and filesystem seams only. Never run a held-out campaign.

In-flight-expiry policy (CUSTODY-03): **boundary-refusal, not cancellation.** A live claim authorizes starting claimed seed generation, execution, and calibration. Each seam samples a trusted clock and refuses once the claim has expired. Work that has already entered a seam may run to completion; this crate does not interrupt in-flight generation, runner execution, or calibration. Historical committed-audit verification remains valid after expiry because it is not live execution authority.

RESEARCH-05: not repaired here. Legacy input/trace ceilings live in `oracle.rs` and the standing-oracle/pilot/preregister bins, which the compute leaf owns. `bounded_artifact.rs` already provides byte-limited readers; this leaf did not change it.

- [x] G1: CUSTODY-01 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle CUSTODY-01
  EXPECT: REGRESSION_PASSED: CUSTODY-01:
  EVIDENCE: 2026-09-05 `REGRESSION_PASSED: CUSTODY-01: 3 executed`. Tests `remediation_custody_01_durable_order_is_create_write_file_sync_directory_sync_campaign`, `remediation_custody_01_every_phase_fault_zero_campaigns_and_directory_sync_retains`, `remediation_custody_01_fresh_object_refuses_existing_durable_marker`. Fake FS seam: create-new → write → file-sync → directory-sync → campaign. Directory-sync (and every earlier phase) fault yields 0 campaigns; post-create faults retain the marker. Fresh object refuses an existing production marker. Parent path is canonicalized then opened with the publication no-follow descriptor; file sync then directory sync before campaign.

- [x] G2: CUSTODY-02 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle CUSTODY-02
  EXPECT: REGRESSION_PASSED: CUSTODY-02:
  EVIDENCE: 2026-09-05 `REGRESSION_PASSED: CUSTODY-02: 3 executed`. Tests `remediation_custody_02_delayed_valid_commit_finalizes_identical_payload_once`, `remediation_custody_02_clock_failure_after_dispatch_preserves_recoverable_payload`, `remediation_custody_02_late_issued_receipt_still_refuses`. Fake custodian commits at `expires−1` and returns at `expires+1`: one commit, identical payload digest, zero recoveries, no rerun. Clock failure after dispatch returns `Pending`; recover finalizes the same digest (1 commit, 1 recover). Late-issued receipt (`issued_at >= expires`) still refuses.

- [x] G3: CUSTODY-03 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle CUSTODY-03
  EXPECT: REGRESSION_PASSED: CUSTODY-03:
  EVIDENCE: 2026-09-05 `REGRESSION_PASSED: CUSTODY-03: 3 executed`. Tests `remediation_custody_03_clock_advance_after_training_blocks_next_heldout_access`, `remediation_custody_03_each_claimed_seam_rejects_expired_retained_handle`, `remediation_custody_03_historical_committed_audit_remains_valid_after_expiry`. Fake clock advanced after first training: next held-out seed/execute/calibration do not start. Expired retained handles refuse at generate, runner, and `apply_claimed_campaign_calibration`. `verify_committed_history` still succeeds after expiry.

- [x] G4: In-flight-expiry policy is recorded as boundary-refusal.
  EVIDENCE: `VerifiedClaim` and `successor_v6_run` module docs state that seams refuse starting new claimed work after expiry and do not cancel in-flight work. Tests prove the next held-out callback does not begin; they do not claim hard real-time interruption.

## Four passes

1. Implement: directory-durable consume; delayed/historical commit finalize; `ensure_currently_live` at seed, execute, calibrate; injectable fake unix clock; synthetic FS/campaign seams.
2. Expert re-read: canonicalize parent before no-follow open so macOS `/var` aliases do not fail consume; keep live `verify_terminal` when the claim is still live; route only post-dispatch expiry through historical verification.
3. Defect hunt: fault every consume phase; clock failure after dispatch returns `Pending` (one commit, recover); late-issued receipt refuses; historical audit after expiry still verifies.
4. Polish: POSIX durability docs; in-flight policy text; rustfmt. No held-out campaign was run.
