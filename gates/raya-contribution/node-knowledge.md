# Gates: Contribution knowledge integration

Historical gate record: superseded 2026-10-19 by `gates/contribution-contract/root.md`; the `check_raya_fixtures.py` CHECK below is a dated reference.
historical: true

Scope: Ground the seam and trust-ledger cards in executable contracts, with Raya presentation
kept downstream. The lifecycle and rating leaves record bounded behavior, not prose parsing or
a new rating-selection decision. Evidence was observed by Main on 2026-09-05.

- [x] K1: The canonical schema and public examples pass the contract check used as documentation authority.
  CHECK: bash scripts/production-consumer/check-public-contract.sh
  EXPECT: /PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK/
  EVIDENCE: 2026-09-05 — Main ran `bash scripts/production-consumer/check-public-contract.sh`: OK (`PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK`).

- [x] K2: The local Raya mapping and Passport example are supported by the complete structured fixture corpus.
  CHECK: python3 scripts/check_raya_fixtures.py --all
  EXPECT: /RAYA_FIXTURES_OK: 8\/8/
  EVIDENCE: 2026-09-05 — Main ran `python3 scripts/check_raya_fixtures.py --all`: `RAYA_FIXTURES_OK: 8/8`.

These results do not establish documentation-index coverage or empirical validation of Raya's
rating-form candidate.
