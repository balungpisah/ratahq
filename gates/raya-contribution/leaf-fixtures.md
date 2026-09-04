# Gates: raya handshake fixtures

Scope: Materialize and execute contribution-seam F1–F8 on the RataHQ side.

- [x] F1: The raya fixture directory accounts for F1 through F8 with request, response, and test metadata; F7 contains no RataHQ request and documents the upstream refusal.
  CHECK: python3 scripts/check_raya_fixtures.py --structure
  EXPECT: /RAYA_FIXTURE_STRUCTURE_OK: 8\/8/
  EVIDENCE: RAYA_FIXTURE_STRUCTURE_OK: 8/8; measured 8 directories, 12 JSON request bodies, 15 JSON response bodies, 8 test metadata files, and 0 F7 request/response bodies.

- [x] F2: F1–F6 and F8 pass end to end through the authenticated RataHQ consumer surface, including F4/F6 lifecycle chaining and F8 projection constraints.
  CHECK: cargo test --locked --manifest-path engine/Cargo.toml -p ratahq-api --test raya_contribution_seam raya_fixtures_end_to_end -- --exact --nocapture
  EXPECT: /test result: ok/
  EVIDENCE: test raya_fixtures_end_to_end ... ok; test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out.

- [x] F3: Every fixture request and response validates against the served OpenAPI examples/schemas and F7 is verified absent from RataHQ traffic.
  CHECK: python3 scripts/check_raya_fixtures.py --all
  EXPECT: /RAYA_FIXTURES_OK: 8\/8/
  EVIDENCE: RAYA_FIXTURES_OK: 8/8; RAYA_OPENAPI_EXAMPLES_OK: 12/12; RAYA_RESPONSE_FIELDS_OK: 4/4; F7 zero-submission absence probe returned claim-not-found.

- [x] F4: Every success-response field in the fixture inventory is named in seam §4.1, and response schemas, examples, and fixtures expose no headline or whole-person numeric field.
  CHECK: python3 scripts/check_raya_fixtures.py --contract
  EXPECT: /RAYA_CONTRACT_RESPONSE_OK/
  EVIDENCE: RAYA_CONTRACT_RESPONSE_OK; 24/24 paths across 4/4 success surfaces are bound to seam §4.1; 8 response schemas, 8 OpenAPI response examples, and 19 response fixtures passed the headline/whole-person field sweep.
