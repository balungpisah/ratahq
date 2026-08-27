# RataHQ

RataHQ is currently a knowledge-first project. Its product foundation lives in the [OKF 0.2 knowledge bundle](knowledge/index.md); no production architecture or implementation language is selected.

The north star is: **trust earned somewhere should help a person begin somewhere new**. RataHQ explores a global trust substrate within one system—a durable ledger, derived typed graph, and contextual projections—without creating a universal score of human worth. A job-market passport is one edge application.

Key distinctions:

- the ledger records scoped assertions and lifecycle events, not reputation balances;
- network standing, recipient-relative trust, and evidence sufficiency are separate outputs;
- ontology constrains where trust may travel, while propagation estimates how far;
- anchors and mappings are governed, versioned, and contestable; and
- portable trust helps a relationship begin, then yields to sufficient direct experience.

Validate the bundle with:

```sh
python3 scripts/okf_lint.py knowledge --check-index-coverage
bash scripts/test_okf_lint.sh
python3 scripts/check_rebase.py knowledge
python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md
bash scripts/test_rebase_checks.sh
```

Draft cards record real open questions. They are not authorization to invent an answer during implementation.
