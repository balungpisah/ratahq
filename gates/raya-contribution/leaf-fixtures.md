# Gates: Raya handshake fixtures

Historical gate record: the F1–F8 named-consumer fixture corpus and `scripts/check_raya_fixtures.py` were removed 2026-10-19; platform-neutral validation now lives in `gates/contribution-contract/root.md` via `scripts/check_public_contract.py`. Dated evidence, not current readiness proof.
historical: true

Scope: The local RataHQ F1–F8 corpus against the platform-neutral public contract. Evidence below
was observed by Main on 2026-09-05; it is not a rerun or proof of a separate Raya deployment.

- [x] F1: The F1–F8 corpus validates against canonical schemas and OpenAPI, including lifecycle linkage, F7's no-submission case, and F8's lossless Passport and consent-overlap semantics.
  CHECK: python3 scripts/check_raya_fixtures.py --all
  EXPECT: /RAYA_FIXTURES_OK: 8\/8/
  EVIDENCE: 2026-09-05 — Main ran `python3 scripts/check_raya_fixtures.py --all`: `RAYA_FIXTURES_OK: 8/8`.

- [x] F2: The executable Raya contribution seam suite passes on the current signal wire and Passport response.
  CHECK: cargo test --manifest-path engine/Cargo.toml -p ratahq-api --test raya_contribution_seam
  EXPECT: /test result: ok\. 20 passed/
  EVIDENCE: 2026-09-05 — Main ran `cargo test -p ratahq-api --test raya_contribution_seam` from the engine workspace: 20 passed.

- [x] F3: The published contract checks pass, including refusal of retired request fields rather than compatibility aliases.
  CHECK: bash scripts/production-consumer/check-public-contract.sh
  EXPECT: /PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK/
  EVIDENCE: 2026-09-05 — Main ran `bash scripts/production-consumer/check-public-contract.sh`: OK (`PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK`).

These gates check structured artifacts and executable behavior, not whether documentation repeats
a response-field inventory. They do not certify arbitrary nested signal content as a person score.
