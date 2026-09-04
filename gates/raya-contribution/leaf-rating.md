# Gates: raya rating-form decision

Scope: Close contribution-seam Gap 11 with an explicit upstream evaluation card.

- [x] R1: A new indexed rating card evaluates §8 against every criterion in the rating-form open question, including gaming pressure.
  CHECK: python3 scripts/check_raya_rating_form.py --timeout 30
  EXPECT: /RAYA_RATING_FORM_EVALUATION_OK/
  EVIDENCE: The explicit-timeout checker reports all five §8 parts inventoried, 13/13 numbered criteria including gaming pressure, both no-rating and concise-evidence-summary baselines, and the candidate-only decision before ending `RAYA_RATING_FORM_EVALUATION_OK`. Four passes completed: implementation added the card/checker/index seam; conceptual-domain kept evidence facts separate from one named output; contradiction review treated §8's compliance claim as a hypothesis and preserved the upstream open-selection boundary; final polish passed compilation, lint, index coverage, and diff hygiene.

- [x] R2: The card gives an explicit adopt-as-candidate or refute decision while preserving no-whole-person-number and receipt reachability.
  CHECK: rg -n 'adopt|refute|candidate|whole-person|receipt' knowledge/rating/raya-rating-form-evaluation.md
  EXPECT: /candidate/
  EVIDENCE: The command returns the unambiguous line-20 adopt-as-candidate-only decision, line-24 whole-person-score prohibition and receipt-level proof route, receipt requirements for the four-count and names/flow elements, purpose-specific refutation thresholds, and the explicit statement that a laboratory pass would not be final validation.

- [x] R3: The knowledge bundle has complete index coverage after the new card.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage
  EXPECT: /INDEX COVERAGE: complete/
  EVIDENCE: The command exits zero and prints `INDEX COVERAGE: complete` and `OKF 0.2 VALID`; `git diff --check` also exits zero.
