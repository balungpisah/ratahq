# Gates: Rust runtime, HTTP, and worker execution selection

Scope: Select the execution stack and semantic boundaries without claiming implementation or production evidence.

- [x] X1: A reproducible Greenfield packet accounts for 39 unique arXiv candidates and five isolated abstract reads covering cooperative fairness, schedule testing, admission, stable visibility, and resource-aware concurrency.
  CHECK: python3 scripts/check_runtime_execution_decision.py knowledge --check research
  EXPECT: /RUNTIME RESEARCH: complete/
  EVIDENCE: Three fixed no-widen screens produced 14, 20, and 10 unique records, with five cross-screen duplicates in the third screen and 39 unique overall. The ledger contains 5 finalists, 12 supporting/trap records, and 22 exclusions plus source limits, scores, one recommendation, load-bearing risk, first step, alternates, and open thread.

- [x] X2: Tokio is selected as the one async runtime and Axum over Tower as the HTTP adapter while a RataHQ Supervisor owns every first-party long-lived task and durable effects precede transient execution.
  CHECK: python3 scripts/check_runtime_execution_decision.py knowledge --check decision
  EXPECT: /ASYNC RUNTIME DECISION: Tokio/ and /HTTP ADAPTER DECISION: Axum over Tower/ and /EXECUTION MODEL: supervised cooperative concurrency with durable effects/
  EVIDENCE: The decision binds dated Tokio/Tokio-util/Axum/Tower/Tower HTTP baselines, one runtime per process, a named task supervisor, explicit spawn/join rules, thin adapters, durable post-commit obligations, and rejection of actor/workflow/job frameworks absent measured need.

- [x] X3: Cancellation, disconnect, deadlines, admission, overload, blocking work, panic, graceful shutdown, forced termination, and restart have exact boundaries that cannot manufacture rollback or silently lose required work.
  CHECK: python3 scripts/check_runtime_execution_decision.py knowledge --check decision
  EXPECT: /EXECUTION MODEL: supervised cooperative concurrency with durable effects/
  EVIDENCE: Generic timeout/retry/buffer middleware is prohibited around authoritative commands; `select!`, cancellation tokens, dropped handles, `spawn_blocking`, class capacity and seven shutdown phases retain explicit caveats and eleven executable acceptance gates.

- [x] X4: Current runtime, HTTP, supervision, observability, and verification candidates have dated versions and explicit selected, preferred, counter, fallback, conditional, or rejected dispositions.
  CHECK: python3 scripts/check_runtime_execution_decision.py knowledge --check ecosystem
  EXPECT: /RUNTIME ECOSYSTEM: dispositioned/
  EVIDENCE: Tokio 1.53.1, Tokio-util 0.7.19, Axum 0.8.9, Tower 0.5.3, Tower HTTP 0.7.0, tracing 0.1.44, tracing-subscriber 0.3.23, Actix Web 4.15.0, Poem 3.1.12, Smol 2.0.2, async-std 1.13.2, Glommio 0.9.0, Tokio-test 0.4.5, Loom 0.7.2, and Turmoil 0.7.2 retain evidence-limited dispositions.

- [x] X5: Runtime selection is integrated without contradicting Rust/PostgreSQL decisions, selecting physical topology, authorizing implementation, or advancing production readiness.
  CHECK: bash scripts/test_technology_selection.sh
  EXPECT: /ALL_TECHNOLOGY_SELECTION_GATES_OK/
  EVIDENCE: Eleven runtime mutations, prior language/persistence mutations, complete OKF/index coverage, all then-current technology leaf ledgers, the prior reference-architecture aggregate, placeholder scan, and diff hygiene pass. At that stage deployment, process placement, TLS/ingress, serialization, identity/crypto, cloud, graph compute, and production dependency acceptance remained open; G58–G62 later select bounded authentication/crypto profiles without deployment or dependency acceptance.
