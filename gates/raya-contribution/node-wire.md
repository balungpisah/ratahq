# Gates: Contribution wire integration

Historical gate record: superseded 2026-10-19 by `gates/contribution-contract/root.md`; the `raya_contribution_seam` target below is a dated reference.
historical: true

Scope: Integrate the platform-neutral wire and lossless Passport behaviors described in
`leaf-wire-counts.md`. Evidence was observed by Main on 2026-09-05.

- [x] I1: Management-scoped authority, contribution command ceremony, and lossless pagination compose through the supported consumer surface.
  CHECK: bash scripts/production-consumer/check-contribution-authority.sh
  EXPECT: /PRODUCTION_CONTRIBUTION_AUTHORITY_OK/
  EVIDENCE: 2026-09-05 — Main ran `bash scripts/production-consumer/check-contribution-authority.sh`: OK (`PRODUCTION_CONTRIBUTION_AUTHORITY_OK`); exact tests cover management onboarding without authority widening, `wire_ceremony`, and `platform_signals_are_lossless_and_paginate_by_stable_claim_id`.

- [x] I2: The complete targeted API contribution seam suite passes.
  CHECK: cargo test --manifest-path engine/Cargo.toml -p ratahq-api --test raya_contribution_seam
  EXPECT: /test result: ok\. 20 passed/
  EVIDENCE: 2026-09-05 — Main ran `cargo test -p ratahq-api --test raya_contribution_seam` from the engine workspace: 20 passed.
