# Gates: Raya presentation boundary

Historical gate record: a consumer's receipt-first lists and four-word glow are downstream UI policy; removed from active gates 2026-10-19, superseded by `gates/contribution-contract/root.md`. The cited card moved to `knowledge/prior-art/raya-rating-form-evaluation.md`; the `raya_contribution_seam` target below is a dated reference.
historical: true

Scope: Keep Raya's receipt-first lists and four-word glow as downstream UI policy, not the
RataHQ Passport schema. `knowledge/prior-art/raya-rating-form-evaluation.md` records the separate
candidate evaluation; today's checks do not establish an adopted or empirically validated rating
form. Evidence below was observed by Main on 2026-09-05.

- [x] R1: The public Passport contract is a contextual, lossless signal view with type counts and pagination, not a fixed Raya display or a universal person score.
  CHECK: bash scripts/production-consumer/check-public-contract.sh
  EXPECT: /PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK/
  EVIDENCE: 2026-09-05 — Main ran `bash scripts/production-consumer/check-public-contract.sh`: OK (`PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK`).

- [x] R2: The consumer behavior preserves signals across types and stable pages instead of requiring Raya's downstream groupings.
  CHECK: bash scripts/production-consumer/check-contribution-authority.sh
  EXPECT: /PRODUCTION_CONTRIBUTION_AUTHORITY_OK/
  EVIDENCE: 2026-09-05 — Main ran `bash scripts/production-consumer/check-contribution-authority.sh`: OK (`PRODUCTION_CONTRIBUTION_AUTHORITY_OK`), including `raya_contribution_seam::platform_signals_are_lossless_and_paginate_by_stable_claim_id`.

No rating-form prose inventory, criterion-count assertion, empirical gaming result, or knowledge
lint result is inferred from these contract checks.
