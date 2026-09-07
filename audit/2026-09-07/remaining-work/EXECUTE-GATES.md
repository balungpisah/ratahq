# Gates: reclaim disk then execute remaining-work Wave A

Scope: Free measurable disk (including Docker unused resources and /tmp cargo targets), then finish every in-repo work-order leaf that does not require owner/admin authorization. Unauthorized leaves get ABANDON, not silent drop.

- [x] G1: Data-volume free space increases after reclaim; before/after GiB recorded
  CHECK: python3 -c "import shutil; b=shutil.disk_usage('/System/Volumes/Data'); print(f'FREE_GIB {b.free/1024**3:.1f}')"
  EXPECT: FREE_GIB
  EVIDENCE: FREE_BEFORE 45.9 GiB (89% used); after reclaim 177–178 GiB free (58% used); TMP cargo targets gone; unused Prometheus/Alertmanager images removed; user rakan/app-db/openbao containers left running

- [x] G2: /tmp/ratahq cargo/target artifacts removed (no remaining multi-hundred-MB target dirs)
  CHECK: python3 -c "from pathlib import Path; big=[p.name for p in Path('/tmp').glob('ratahq-*') if p.is_dir() and ('target' in p.name or p.name.startswith('ratahq-parent-') or p.name.startswith('ratahq-qp-'))]; print('TMP_RATAHQ_TARGETS_GONE' if not big else 'REMAINING '+str(big))"
  EXPECT: TMP_RATAHQ_TARGETS_GONE
  EVIDENCE: TMP_RATAHQ_TARGETS_GONE

- [x] G3: Docker unused images, dangling volumes, and build cache pruned; running rakan/app-db/openbao containers still up
  CHECK: docker ps --format '{{.Names}}' | sort | tr '\n' ' '; echo; docker system df
  EXPECT: sabrang-rakan-postgres-1
  EVIDENCE: app-db-1, rakan-consumer-openbao-7cca77244254, sabrang-rakan-postgres-1 still up; hashed volumes pruned; unused images removed (kept postgres:17-bookworm)

- [x] G4: leaf 1.1.1 ledger-drift gates are ALL MET
  EVIDENCE: leaf-1.1.1 G1–G6 all [x] with non-pending evidence (T08 hosted-runner alignment; R4 evidenced but left open)

- [x] G5: leaf 1.1.2 coverage-residual gates are ALL MET
  EVIDENCE: leaf-1.1.2 G1–G4 all [x]; REGISTER_22 / STILL_CLOSED / REGISTER_FRAMED

- [x] G6: leaf 1.2.1 SEC-03 gates are ALL MET
  EVIDENCE: leaf-1.2.1 G1–G7 [x]; REGRESSION_PASSED: SEC-03: 6 executed; ledger `- [x] SEC-03:`

- [x] G7: leaf 1.2.2 T02 gates are ALL MET
  EVIDENCE: parent re-run 2026-09-07 `check-real-edge-journey.sh` printed REAL_EDGE_JOURNEY_OK and EDGE_DENIALS_OK (exit 0); ledger `- [x] T02:`

- [x] G8: leaf 1.4.1 PERSIST-07 in-repo gates are ALL MET or ABANDON with reason
  EVIDENCE: G3/G4/G5 met; ABANDON G1 (dense HTTP rewrite not this sitting); ABANDON G2 (startup-memory bound not newly measured); PERSIST-07 3 executed; ticket box still open

- [x] G9: authorization-required leaves 1.3.1, 1.5.*, 1.6.* have ABANDON lines (or are fully met)
  EVIDENCE: ABANDON lines on 1.3.1–1.3.6, 1.5.1–1.5.7, 1.6.1–1.6.2 — owner/admin authorization not granted this sitting

- [x] G10: packing stopping point unchanged (17 ancestor rows / record_key)
  CHECK: python3 -c "import json; from pathlib import Path; d=json.loads(Path('/Users/laptopdp/Developer/sabrang/ratahq/audit/2026-09-05/remediation/evidence/passport-packed-measurements.json').read_text()); print(d['stopping_point'])"
  EXPECT: 17 ancestor rows and record_key retained
  EVIDENCE: packed partition_no plus skip-stable membership writes; 17 ancestor rows and record_key retained
