# Gates: evidence ledger

Scope: PERSIST-03,04,05,08,09 and MATH-11. Own `evidence_persistence.rs` and `evidence_contracts.rs`. PLAN.md 22–25, 27–28.

- [x] G1: PERSIST-03 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-03
  EXPECT: REGRESSION_PASSED: PERSIST-03:
  EVIDENCE: `CARGO_TARGET_DIR=/tmp/ratahq-evidence-target python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-03` → `REGRESSION_PASSED: PERSIST-03: 2 executed` (`remediation_persist_03_stale_two_writer_refuses_unreplayable_pairs` matrix: withdrawal→dispute, revocation→dispute, revocation→withdrawal; `remediation_persist_03_cancellation_and_commit_then_error_reconcile` cancel-before-commit / commit-then-error reconcile / poison). Fence is journal resync plus persisted `expected_lifecycle_revision` on replay. This crate has no PostgreSQL dependency; adapters are not owned. The same `DurableEvidenceLedger<S: Store>` path is what a Postgres `Store` would call. Evidence `TransitionKind` has no Finality (consumer PERSIST-01).

- [x] G2: PERSIST-04 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-04
  EXPECT: REGRESSION_PASSED: PERSIST-04:
  EVIDENCE: `CARGO_TARGET_DIR=/tmp/ratahq-evidence-target python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-04` → `REGRESSION_PASSED: PERSIST-04: 1 executed` (`remediation_persist_04_pending_erasure_denies_and_retry_is_honest`). View swaps to Erased before tombstone; `authorize_inspection` / `derivation_records` deny immediately while payload is still Available; retry on a faulty store returns Store/ErasureCleanupPending, never Ok with live content; healthy reopen completes tombstone.

- [x] G3: PERSIST-05 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-05
  EXPECT: REGRESSION_PASSED: PERSIST-05:
  EVIDENCE: `CARGO_TARGET_DIR=/tmp/ratahq-evidence-target python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-05` → `REGRESSION_PASSED: PERSIST-05: 1 executed` (`remediation_persist_05_manifest_binds_payload_and_tombstone`). `StateDigestInput` binds `(kind, id, record_sha256, payload_kind, tombstone_sha256)`; pre-tombstone and pre-erasure manifests become `StaleSnapshotRefused` after completion; identical records admitted in opposite order share `state_digest`; roster journal traffic does not stale an exact digest.

- [x] G4: MATH-11 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-11
  EXPECT: REGRESSION_PASSED: MATH-11:
  EVIDENCE: `CARGO_TARGET_DIR=/tmp/ratahq-evidence-target python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-11` → `REGRESSION_PASSED: MATH-11: 2 executed` (`remediation_math_11_fresh_delivery_cannot_reset_withdrawn_or_erased_record`: withdrawn/erased × fresh key/epoch/tenant, refused insert does not consume delivery; `remediation_math_11_duplicate_resolution_delivery_does_not_reactivate`: disputed/withdrawn). Public `UnifiedEvidenceLedger` identity is immutable and not tenant-scoped. Durable store remains the live HTTP fence. No `lib.rs` `pub use` was required.

- [x] G5: PERSIST-08 store-global contract is explicit in types/docs and tested with identical local IDs.
  EVIDENCE: `REGRESSION_PASSED: PERSIST-08: 1 executed` (`remediation_persist_08_identical_local_ids_are_store_global`: tenant-1 and tenant-2 `event-shared` collide; one stored row). Docs: `evidence_persistence.rs` module bullet “Store-global ledger” and `DurableEvidenceLedger` rustdoc (`governor_tenant_id` is not a partition; identical local IDs collide; shared-tenant v2 promotion remains unauthorized). `UnifiedEvidenceLedger` rustdoc: record identity is immutable and not tenant-scoped. Types/names do not promise tenant isolation.

- [x] G6: PERSIST-09 metadata/journal witness binding or an explicit narrowed threat-model tested.
  EVIDENCE: Binding chosen, fail-closed. HMAC-SHA256 over the full persisted entry/transition with `attestation_mac` cleared, keyed by the process-held signer verifying key (not an unkeyed digest beside the row). Rebuild authenticates signature+MAC before comparing journal witnesses, so the overwrite seam (recomputed store digest) still fails on metadata. `REGRESSION_PASSED: PERSIST-09: 1 executed` tampers authority purpose, retention, provenance opportunity, ingestion time (each refuses `metadata attestation`) and journal record/transition/tombstone witnesses (each refuses `witness`). Key-registry compromise is the same trust-root as forging signatures.

Sibling suites after the ticket runs (same target dir, `--lib`): `evidence_persistence` 37 passed / 0 failed / 0 ignored; `evidence_contracts` 23 passed / 0 failed / 0 ignored. Phase 4/5 modules were not edited.
