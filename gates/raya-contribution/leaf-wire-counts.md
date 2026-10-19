# Gates: Platform-neutral contribution wire and Passport

Historical gate record: the platform-neutral wire and Passport behaviors here carried forward into `gates/contribution-contract/root.md` on 2026-10-19; the F1–F8 corpus check, `check_raya_fixtures.py`, the `raya_contribution_seam` target and the manual browser journey below are dated references.
historical: true

Scope: Typed claims, lifecycle, authenticated authority, and the lossless owner-presented view.
Raya is a worked adapter mapping, not the ledger ontology. Evidence was observed by Main on
2026-09-05; no historical process or prose-check result is carried forward as current proof.

- [x] W1: The public contract supports `/api/v1/token`, typed-claim and lifecycle-event submission under `/api/v1/contribution`, claim dispute-state reads, and `/api/v1/passport/subjects/{subject}/projection`; typed input uses `signal_type` and `category`, refusing retired fields.
  CHECK: bash scripts/production-consumer/check-public-contract.sh
  EXPECT: /PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK/
  EVIDENCE: 2026-09-05 — Main ran `bash scripts/production-consumer/check-public-contract.sh`: OK (`PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK`).

- [x] W2: Consumer workload authority cannot widen management-approved scope; both contribution commands enforce idempotency and expected participation epoch, with a separate owner-presentation grant for typed claims.
  CHECK: bash scripts/production-consumer/check-contribution-authority.sh
  EXPECT: /PRODUCTION_CONTRIBUTION_AUTHORITY_OK/
  EVIDENCE: 2026-09-05 — Main ran `bash scripts/production-consumer/check-contribution-authority.sh`: OK (`PRODUCTION_CONTRIBUTION_AUTHORITY_OK`); the script runs exactly `ratahq-service` `consumer_service_journey::management_onboards_and_consumers_cannot_widen_authority`, and `ratahq-api` `raya_contribution_seam::wire_ceremony` and `raya_contribution_seam::platform_signals_are_lossless_and_paginate_by_stable_claim_id`.

- [x] W3: Passport preserves typed signals and contextual metadata with stable claim-ID pagination and full-authorized-selection `counts_by_type`, rather than reducing the response to a fixed set of counters.
  CHECK: bash scripts/production-consumer/check-contribution-authority.sh
  EXPECT: /PRODUCTION_CONTRIBUTION_AUTHORITY_OK/
  EVIDENCE: 2026-09-05 — Main ran `bash scripts/production-consumer/check-contribution-authority.sh`: OK (`PRODUCTION_CONTRIBUTION_AUTHORITY_OK`), including `raya_contribution_seam::platform_signals_are_lossless_and_paginate_by_stable_claim_id`.

- [x] W4: Fixture-backed consent selection uses overlap with each claim's consent period and requires the activity timestamp inside that consent period; F8 retains signal identity and lifecycle rather than prose-derived evidence.
  CHECK: python3 scripts/check_raya_fixtures.py --all
  EXPECT: /RAYA_FIXTURES_OK: 8\/8/
  EVIDENCE: 2026-09-05 — Main ran `python3 scripts/check_raya_fixtures.py --all`: `RAYA_FIXTURES_OK: 8/8`.

- [x] W5: The current contribution seam behavior passes the complete targeted API suite, including lifecycle ceremony with `{"event": {...}}` bodies.
  CHECK: cargo test --manifest-path engine/Cargo.toml -p ratahq-api --test raya_contribution_seam
  EXPECT: /test result: ok\. 20 passed/
  EVIDENCE: 2026-09-05 — Main ran `cargo test -p ratahq-api --test raya_contribution_seam` from the engine workspace: 20 passed.

- [x] W6: A real browser journey through the shell BFF and pinned-TLS Caddy to the API preserves a disputed signal while removing active credit.
  EVIDENCE: 2026-09-05 — Main launched the local stack with `scripts/development/local-stack.sh` and exercised browser → `ratahq-shell` BFF → Caddy (pinned TLS) → API: capture returned active; Dispute produced dispute-state `disputed`; Passport retained that signal and returned its `counts_by_type` entry `{active: 0, disputed: 1}`.

The live observation is a manual integration gate, not a startup-script success marker. It does
not establish deployment admission, a cross-platform subject merge, or a universal person score.
