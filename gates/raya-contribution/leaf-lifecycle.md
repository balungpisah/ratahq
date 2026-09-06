# Gates: Raya lifecycle mapping

Scope: Raya's native lifecycle words map to platform events; the seam card documents that
adapter policy. The verified boundary is executable lifecycle behavior, not whether prose
contains a word list. Evidence was observed by Main on 2026-09-05.

- [x] L1: F4 binds a verification and separate Finality event to the vouch; F6 binds Dispute and Revocation to its seeded claim.
  CHECK: python3 scripts/check_raya_fixtures.py --all
  EXPECT: /RAYA_FIXTURES_OK: 8\/8/
  EVIDENCE: 2026-09-05 — Main ran `python3 scripts/check_raya_fixtures.py --all`: `RAYA_FIXTURES_OK: 8/8`.

- [x] L2: The current seam API suite passes, including lifecycle command ceremony.
  CHECK: cargo test --manifest-path engine/Cargo.toml -p ratahq-api --test raya_contribution_seam
  EXPECT: /test result: ok\. 20 passed/
  EVIDENCE: 2026-09-05 — Main ran `cargo test -p ratahq-api --test raya_contribution_seam` from the engine workspace: 20 passed.

- [x] L3: Dispute changes the live projection's credit without hiding the disputed signal.
  EVIDENCE: 2026-09-05 — Main used `scripts/development/local-stack.sh` and the browser → shell BFF → pinned-TLS Caddy → API path: active capture, Dispute, dispute-state `disputed`, and visible disputed Passport signal with `counts_by_type` `{active: 0, disputed: 1}`.

Raya's refusal to edit speech and its stake-return policy are platform choices, not restrictions
on the ledger's other supported lifecycle semantics.
