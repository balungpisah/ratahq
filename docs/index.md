# RataHQ documentation

RataHQ is a typed trust-ledger service: an Ed25519-keyed consumer API over
append-only contribution records and platform-submitted evidence, with live
per-area trust opinions, backed by PostgreSQL, shipped as a signed
single-container release. This wiki is the reading map — each page points at
the authoritative file rather than duplicating it.

## Pick your path

| You are | Start here |
| --- | --- |
| Integrating a consumer application | [integration](integration.md) → [the quickstart](../api/production-consumer-v1/GETTING-STARTED.md) |
| Operating a deployment | [operations](operations.md) → [the stack runbook](../deploy/development/README.md) |
| Changing engine behavior | [architecture](architecture.md) → [`engine/`](../engine/) |
| Measuring runtime performance | [performance measurement](performance-measurement.md) → disposable comparisons and attribution |
| Reviewing readiness claims | [governance](governance.md) → [`operations/production-admission/`](../operations/production-admission/) |
| Tuning trust parameters & scheduled LLM analysis | [LLM parameter advisor](llm-parameter-advisor.md) → offline `ratahq-cli` diagnostics and shadow diffs |
| Comparing intent with today's behaviour | [repository map](ecosystem/repo-map.md) → purpose, boundaries and ranked gaps at `f03127c` |
| Tracing why a rule exists | [`knowledge/index.md`](../knowledge/index.md) (the OKF 0.2 bundle) |
| Onboarding an AI agent | [`AGENTS.md`](../AGENTS.md) — canonical entry point |

## The repository map, once

- [`engine/`](../engine/) — the Rust monolith (api, service, identity, tenancy, store,
  shell BFF, consumer client, shared wire contract, canonical bytes, copy-on-write state,
  and the engine with its evidence-flow trust calculation). All runtime behavior.
- [`api/`](../api/) — the versioned public contract: OpenAPI, schemas, fixtures, problem
  registry. The single source of truth for integrators.
- [`sdk/`](../sdk/) — first-party consumer client libraries: Elixir ([`sdk/elixir/`](../sdk/elixir/)),
  TypeScript/Node.js ([`sdk/typescript/`](../sdk/typescript/)), and Python ([`sdk/python/`](../sdk/python/));
  the Rust client and CLI live in [`engine/ratahq-consumer-client/`](../engine/ratahq-consumer-client/).
- [`deploy/`](../deploy/) — compose/Caddy/Kubernetes/OpenTofu for the development host.
- [`operations/`](../operations/) — runbooks and the production-admission evidence packet.
- [`knowledge/`](../knowledge/) — the OKF 0.2 knowledge bundle: concepts, ontology, prior art.
  Structured and index-linted; it is a product artifact, not helper text.
- [`gates/`](../gates/), [`audit/`](../audit/), [`readiness-evidence/`](../readiness-evidence/) — dated ledgers and evidence.
  Records: append or reference, do not rewrite.
- [`docs/records/`](records/index.md) — frozen project decision records (design phases, program
  contracts, findings). Also records — cite, don't edit.
- [`scripts/`](../scripts/) — every executable gate; `scripts/verify.sh` is the entry point.

## House rules for docs

- Every claim links to a checkable artifact — a script, a fixture, a gate, or
  a dated record. Docs that assert without a pointer drift; don't write them.
- Dated records keep their date and status lines. If a decision evolves, update
  the current summary and keep the earlier reasoning in place.
- New top-level directories need a row in the root `README.md` path table and
  a mention here.
- Three pin classes exist and are *not* interchangeable. **Artifact pins**
  (SHA + path, e.g. `knowledge/references/` reviews) freeze evidence bytes —
  never edit them; add a dated redirect instead. **Wiring pins** (glob +
  marker checks, e.g. `historical: true` on root `gates/*.md`) guard ledger
  structure. **Field pins** (e.g. `phase:`, `status:` frontmatter) carry
  current claims so prose stays free to evolve. What prose pins remain are
  review-mandated literals sealed by their reconciliations — do not treat
  their sentences as product-state prose. `scripts/check_markdown_links.py`
  (run by `scripts/test_all_gates.sh`) refuses broken relative links and any
  new absolute local-path links outside hash-pinned `knowledge/references/`.

## Historical assessments

The [2026-10-24 delivery and performance assessment](../readiness-evidence/verification-layered-test-evidence/2026-10-24-debt-followup/assessment.md)
records the initial local checks, comparative results, remote CI failures and deployment requirements.
The [publication addendum](../readiness-evidence/verification-layered-test-evidence/2026-10-24-debt-publication/README.md)
records subsequent authorization, PR publication and the CI host-security review.
The [local verification addendum](../readiness-evidence/verification-layered-test-evidence/2026-10-24-debt-local-ci/README.md)
records independent cloud-machine checks, the named-test gate fix and retained failed attempts.
The [write-performance assessment](../readiness-evidence/verification-layered-test-evidence/2026-10-24-write-attribution/assessment.md)
records subsequent controlled saturation and paced comparisons, database attribution, rejected experiments
and the unresolved saturated mixed-write tail. Its [evidence bundle](../readiness-evidence/verification-layered-test-evidence/2026-10-24-write-attribution/README.md)
retains every completed trial, interrupted attempt, source identity and checksum.
The [mixed-write root-cause investigation](../readiness-evidence/verification-layered-test-evidence/2026-10-24-mixed-write-root-cause/assessment.md)
adds writer queue/wake and transaction-boundary diagnostics, independent native
SQL/HTTP probes, controlled interventions and fresh comparison results. Its
[evidence guide](../readiness-evidence/verification-layered-test-evidence/2026-10-24-mixed-write-root-cause/README.md)
includes source identities, all paired losses and the separate CI advisory blocker.
The [write-stall resolution assessment](../readiness-evidence/verification-layered-test-evidence/2026-10-24-write-stall-resolution/assessment.md)
records the adopted batched-write/shared-read implementation, passing original
and current ordinary comparisons, every retained loss and remaining attribution
limits. Its [portable evidence guide](../readiness-evidence/verification-layered-test-evidence/2026-10-24-write-stall-resolution/README.md)
includes checksum verification, source identities and the disclosed profiling-screen
decision. The former `crypto-bigint` advisory (`RUSTSEC-2026-0387`) has since been resolved by
upgrading to `crypto-bigint` `0.7.11`; remote CI and deployment remain separate evidence layers.
