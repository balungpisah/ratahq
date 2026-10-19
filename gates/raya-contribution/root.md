# Gates: Raya contribution seam root

Historical gate record: closed 2026-09-05 as named-adapter seam evidence; superseded 2026-10-19 by `gates/contribution-contract/root.md`, which enforces one platform-neutral RataHQ contract for every consumer. CHECK commands citing `scripts/check_raya_fixtures.py` and the `raya_contribution_seam` test target are dated references — both were removed in the consumer-neutralization cutover. Not current readiness evidence.
historical: true

Scope: Reconciled local evidence for Raya as a platform adapter into the current contribution and
Passport contract. Main observed these results on 2026-09-05. The sibling ledgers describe their
bounded facets; parsing those ledgers is not evidence of runtime behavior.

- [x] X1: The canonical public schemas, examples, fixtures, and retired-field refusals pass the public-contract check.
  CHECK: bash scripts/production-consumer/check-public-contract.sh
  EXPECT: /PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK/
  EVIDENCE: 2026-09-05 — Main ran `bash scripts/production-consumer/check-public-contract.sh`: OK (`PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK`).

- [x] X2: The complete F1–F8 corpus passes the structured fixture checker, including lossless Passport F8.
  CHECK: python3 scripts/check_raya_fixtures.py --all
  EXPECT: /RAYA_FIXTURES_OK: 8\/8/
  EVIDENCE: 2026-09-05 — Main ran `python3 scripts/check_raya_fixtures.py --all`: `RAYA_FIXTURES_OK: 8/8`.

- [x] X3: Authenticated authority, wire ceremony, and lossless stable pagination pass the contribution-authority gate.
  CHECK: bash scripts/production-consumer/check-contribution-authority.sh
  EXPECT: /PRODUCTION_CONTRIBUTION_AUTHORITY_OK/
  EVIDENCE: 2026-09-05 — Main ran `bash scripts/production-consumer/check-contribution-authority.sh`: OK (`PRODUCTION_CONTRIBUTION_AUTHORITY_OK`); exact cases are `consumer_service_journey::management_onboards_and_consumers_cannot_widen_authority` in `ratahq-service`, plus `raya_contribution_seam::wire_ceremony` and `raya_contribution_seam::platform_signals_are_lossless_and_paginate_by_stable_claim_id` in `ratahq-api`.

- [x] X4: The targeted API seam suite passes.
  CHECK: cargo test --manifest-path engine/Cargo.toml -p ratahq-api --test raya_contribution_seam
  EXPECT: /test result: ok\. 20 passed/
  EVIDENCE: 2026-09-05 — Main ran `cargo test -p ratahq-api --test raya_contribution_seam` from the engine workspace: 20 passed.

- [x] X5: The running integration exposes a disputed claim without granting active credit.
  EVIDENCE: 2026-09-05 — Main used `scripts/development/local-stack.sh` for browser → `ratahq-shell` BFF → Caddy (pinned TLS) → API; observed active capture, Dispute, dispute-state `disputed`, and Passport `counts_by_type` `{active: 0, disputed: 1}` with the disputed signal still visible.

This ledger does not claim a fresh full-workspace, formatting, lint, documentation-index, restart,
or production-deployment pass. Nor does it claim that a separate Raya deployment has migrated.
Its proof is the named contract checks, targeted executable suite, and local browser journey,
not a prose inventory or an assertion that every possible nested field has been score-audited.
