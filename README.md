# RataHQ

RataHQ is currently a knowledge-first project. Its product foundation lives in the [OKF 0.2 knowledge bundle](knowledge/index.md); no production architecture or implementation language is selected.

The north star is: **trust earned somewhere should help a person begin somewhere new**. RataHQ explores a global trust substrate within one system—a durable ledger, derived typed graph, and contextual projections—without creating a universal score of human worth. A job-market passport is one edge application.

Key distinctions:

- the ledger records scoped assertions and lifecycle events, not reputation balances;
- Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment are separate outputs;
- ontology constrains where trust may travel, while propagation estimates how far;
- anchors and mappings are governed, versioned, and contestable; and
- portable trust helps a relationship begin, then yields to sufficient direct experience.

Validate the bundle with:

```sh
python3 scripts/okf_lint.py knowledge --check-index-coverage
bash scripts/test_okf_lint.sh
python3 scripts/check_rebase.py knowledge
python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md
python3 scripts/check_review_rectification.py knowledge --check all
bash scripts/test_rebase_checks.sh
```

The full current-gate runner is `bash scripts/test_all_gates.sh`. Its wiring check is deliberately non-circular: it verifies the immutable independent-review artifact, substantive root-gate state, four current leaf ledgers, selected textual and mutation-based regression alarms, and structural checks separately. These automated checks establish inventory and declared anchors, not semantic consistency; immutable human review owns that judgment. The runner becomes green only after the fresh independent-review gate is evidenced. Historical `gates/*.md` files are machine-marked and excluded from current readiness. Draft cards record real open questions; they are not authorization to invent an answer during implementation. The three readiness axes on every concept distinguish agreed law from mechanism selection and evidence maturity.
