# Gates: primary production language selection

Scope: Select one planning language without claiming implementation or production evidence.

- [x] L1: A reproducible greenfield research packet compares Rust, Gleam, and Clojure using mechanism prior art, current official documentation, explicit search/isolation scope, limitations, and one recommendation.
  CHECK: python3 scripts/check_primary_language_decision.py knowledge --check research
  EXPECT: /PRIMARY LANGUAGE RESEARCH: complete/
  EVIDENCE: The research card and source ledger record exact commands, widening behavior, all 26 unique arXiv identifiers/titles/dispositions, four exact abstract-only isolated finalists, current official Rust 1.98.0/Clojure 1.12.5/Gleam 1.18.0 and `gleam_otp` 1.3.0 snapshots, source-specific traps, candidate comparison, one Rust path, first executable step, load-bearing risk, and one open maintainer question.

- [x] L2: Rust is selected as exactly one primary production language, and the decision states why Gleam and Clojure lost without treating language folklore as evidence.
  CHECK: python3 scripts/check_primary_language_decision.py knowledge --check decision
  EXPECT: /PRIMARY LANGUAGE DECISION: Rust/
  EVIDENCE: The decision names Rust, modular-monolith/Cargo-workspace placement, stable/2024/safe-first-party profile, typed domain and failure rules, pure deterministic kernel, adapter and concurrency obligations, dependency trust, explicit Gleam/Clojure dispositions, avoid list, expiry, and reassessment.

- [x] L3: The selection remains planning-only and every implementation, dependency, runtime, ecosystem, supply-chain, maintainer, and second-language claim has an executable admission or refusal gate.
  CHECK: python3 scripts/check_primary_language_decision.py knowledge --check boundary
  EXPECT: /POLYGLOT BOUNDARY: one primary/ and /IMPLEMENTATION STATUS: not authorized/
  EVIDENCE: Six conjunctive validation rows cover domain-state fit, deterministic rebuild, concurrency/failure, ecosystem closure, supply chain, and maintainer/operations. The policy still requires the full nine-part polyglot packet; no database, async runtime, framework, queue, crypto suite, cloud, graph engine, or implementation is selected.

- [x] L4: The decision and research are indexed, linked, structurally valid, mutation-tested, placeholder-free, and preserve every earlier documentation suite.
  CHECK: bash scripts/test_technology_selection.sh
  EXPECT: /ALL_TECHNOLOGY_SELECTION_GATES_OK/
  EVIDENCE: The aggregate runner replays primary-language mutations, OKF/index validation, the complete reference-architecture suite, gate status, placeholder scan, and diff hygiene while retaining planning-only status.
