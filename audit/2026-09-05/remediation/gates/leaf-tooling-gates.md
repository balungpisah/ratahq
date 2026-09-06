# Gates: verification gates honesty

Scope: T06, T09. Own Phase 4/5 check scripts and developer bootstrap/docs named in tooling.md T06/T09. Do not own deploy/Caddy.

- [x] G1: T06 — workspace aggregate cannot waive semantic failures by test name; missing/ignored tests fail closed.
  CHECK: python3 audit/2026-09-05/probe_workspace_waiver.py && python3 audit/2026-09-05/probe_t06_workspace_gates.py
  EXPECT: /WORKSPACE_WAIVER_REFUSED[\s\S]*T06_WORKSPACE_GATES_OK/
  EVIDENCE: 2026-09-05 probe_workspace_waiver.py printed WORKSPACE_WAIVER_REFUSED (18 named semantic failures, no ALLOWED_WORKSPACE_FAILURES). probe_t06_workspace_gates.py refused missing/ignored/skip/docker/unparsed-count/missing-sentinel cases, parsed 18/0/0 from a complete fixture, and proved one lib suite plus one workspace-gate per Phase 4/5 aggregate. T06_WORKSPACE_GATES_OK

- [x] G2: T09 — clean setup installs declared Python deps; stale authz prose corrected.
  CHECK: python3 audit/2026-09-05/probe_t09_clean_environment.py
  EXPECT: T09_CLEAN_ENVIRONMENT_OK
  EVIDENCE: 2026-09-05 empty venv bootstrap refused and named scripts/requirements.txt; clean_environment_setup.sh installed it and printed CLEAN_ENVIRONMENT_OK; check_public_contract.py ran in that env; authorization_policy.sh names RataHqService mediation tests. T09_CLEAN_ENVIRONMENT_OK
