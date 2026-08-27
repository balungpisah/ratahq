# Primary-language arXiv search ledger — 2026-08-27

This source record preserves the complete candidate accounting used by [primary production language research](../prior-art/primary-language-research.md). It is research-process evidence, not a concept card and not proof that arXiv is complete.

## Client and query policy

- Client: `/Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py`.
- Endpoint behavior: official arXiv export API, category-sequential requests, relevance ordering, three-second courtesy delay, unversioned-ID deduplication while retaining returned latest version metadata.
- Run date: 2026-08-27, Asia/Jakarta.
- Screen 1 command arguments: `--category cs.PL --category cs.SE --category cs.DC --term "ownership type systems" --term "memory safety concurrency" --term "actor fault tolerance" --term "functional programming reliability" --term "programming language defects" --max-results 6 --since-years 12`. `cs.PL` returned two records without widening; `cs.SE` and `cs.DC` each widened once to their unfiltered category because the term query was thin. Deduped result: 13.
- Screen 2 command arguments: `--category cs.PL --category cs.SE --term "Rust programming language safety" --term "Rust memory safety" --term "Erlang fault tolerance" --term "actor model fault tolerance" --term "functional programming defects" --max-results 10 --since-years 0 --no-widen`. Deduped result: 3.
- Screen 3 command arguments: `--category cs.PL --category cs.SE --category cs.DC --term "static typing software defects" --term "dynamic typing software quality" --term "algebraic data types reliability" --term "Erlang supervision fault tolerance" --term "BEAM virtual machine" --max-results 10 --since-years 0 --no-widen`. Deduped result: 3.
- Direct follow-up queries: `site:arxiv.org RustBelt Securing the Foundations of the Rust Programming Language`; `site:arxiv.org Erlang OTP supervision fault tolerance actor model`; `site:arxiv.org Clojure static typing dynamic typing software defects empirical`; `site:arxiv.org programming language type systems code quality empirical static dynamic`; `RustBelt arxiv Rust foundations Jung Dreyer`; `site:arxiv.org "RustBelt"`; `site:arxiv.org "Understanding Memory and Thread Safety Practices" Rust`; and `site:arxiv.org "Impact of Programming Languages on Code Quality"`. Seven additional arXiv records were verified by direct abstract URL.

## Complete candidate ledger

| # | arXiv ID | Title | Discovery | Disposition |
| ---: | --- | --- | --- | --- |
| 1 | `2309.02983` | Reference Capabilities for Flexible Memory Management: Extended Version | Screen 1 | Supporting only: ownership/region research, not a candidate language or RataHQ evaluation |
| 2 | `2607.01504` | Kani: A Model Checker for Rust | Screen 1 | **Finalist**, abstract-only isolated read; compiler-guarantee boundary and verification tooling |
| 3 | `2012.14086` | A Kubernetes Controller for Managing the Availability of Elastic Microservice Based Stateful Applications | Screen 1 widened | Excluded: topology/controller availability, not language choice |
| 4 | `1904.08007` | Metamorphic Testing for Quality Assurance of Protein Function Prediction Tools | Screen 1 widened | Excluded: useful testing idea but unrelated domain/language decision |
| 5 | `1905.02258` | Toward Human-Like Summaries Generated from Heterogeneous Software Artefacts | Screen 1 widened | Excluded: unrelated summarization work |
| 6 | `1904.12131` | Boundary Objects and their Use in Agile Systems Engineering | Screen 1 widened | Excluded: documentation/process study, not language mechanism |
| 7 | `1904.13195` | Test Selection for Deep Learning Systems | Screen 1 widened | Excluded: unrelated ML test selection |
| 8 | `1904.08164` | Impact of requirements volatility on software architecture: How do software teams keep up with ever-changing requirements? | Screen 1 widened | Supporting only: decision-rationale traceability, not candidate evidence |
| 9 | `1905.03061` | Generalized formal model of big data | Screen 1 widened | Excluded: unrelated broad data model |
| 10 | `1904.12059` | ARCHANGEL: Tamper-proofing Video Archives using Temporal Content Hashes on the Blockchain | Screen 1 widened | Excluded: archive/blockchain mechanism, not language choice |
| 11 | `1904.12068` | Authenticated Key-Value Stores with Hardware Enclaves | Screen 1 widened | Excluded: storage/enclave mechanism belongs to later store decisions |
| 12 | `1904.12728` | Accurate MapReduce Algorithms for k-median and k-means in General Metric Spaces | Screen 1 widened | Excluded: unrelated distributed clustering |
| 13 | `1904.13093` | Please, do not decentralize the Internet with (permissionless) blockchains! | Screen 1 widened | Excluded: topology/decentralization argument, not language choice |
| 14 | `2502.19810` | Automatic Linear Resource Bound Analysis for Rust via Prophecy Potentials | Screen 2 | Supporting only: Rust resource-analysis research; not needed for recommendation |
| 15 | `2212.02754` | Petri Nets-based Methods on Automatically Detecting for Concurrency Bugs in Rust Programs | Screen 2 | Supporting/trap: Rust still has concurrency bugs; evaluation details not inspected |
| 16 | `2607.21957` | KaPilot: LLM-Assisted Generation of Kani Specifications for Unsafe Rust Verification | Screen 2 | Excluded: LLM specification generation and unsafe Rust, too indirect for language choice |
| 17 | `2605.24036` | Intent-Driven Computing: A Computational Model for Governed Autonomous Systems | Screen 3 | Supporting only: typed intents/governed effects on BEAM; novel single work, not language comparison |
| 18 | `2605.01037` | Certified Purity for Cognitive Workflow Executors: From Static Analysis to Cryptographic Attestation | Screen 3 | Supporting/trap: BEAM external/effect bypasses need structural control; unrelated application domain |
| 19 | `2512.05224` | NVLang: Unified Static Typing for Actor-Based Concurrency on the BEAM | Screen 3 | Supporting only: typed actor protocols; studies a different experimental language, not Gleam |
| 20 | `1608.03321` | An Erlang Implementation of Multiparty Session Actors | Direct follow-up | **Finalist**, abstract-only isolated read; actor reliability versus communication-protocol correctness |
| 21 | `1704.07234` | Scaling Reliably: Improving the Scalability of the Erlang Distributed Actor Platform | Direct follow-up | Supporting only: BEAM reliability/scaling plus global-recovery-data limitation |
| 22 | `1812.03571` | Practical Optional Types for Clojure | Direct follow-up | **Finalist**, abstract-only isolated read; optional static confidence and coverage boundary |
| 23 | `2304.06395` | Communicating Actor Automata -- Modelling Erlang Processes as Communicating Machines | Direct follow-up | Supporting only: model/verification basis for actor mailboxes and dynamic topology |
| 24 | `1901.10220` | On the Impact of Programming Languages on Code Quality | Direct follow-up | **Finalist**, abstract-only isolated read; methodology trap against language folklore |
| 25 | `1911.11894` | FSE/CACM Rebuttal²: Correcting A Large-Scale Study of Programming Languages and Code Quality in GitHub | Direct follow-up | Supporting only: continued dispute reinforces non-causal/non-decisive status of repository correlations |
| 26 | `1806.02693` | Rust Distilled: An Expressive Tower of Languages | Direct follow-up | Supporting only: formal Rust semantics research; not needed for selected mechanism claims |

Coverage: **26/26 unique arXiv IDs accounted for**; 4 finalists, 11 supporting/trap records, and 11 excluded records. A changed arXiv result set on a later date does not alter this historical ledger; a new decision run must record its own query results and date.

## Current official-source URLs checked separately

Papers were not used for volatile versions or package behavior. The run separately inspected:

- `https://blog.rust-lang.org/2026/08/20/Rust-1.98.0/`
- `https://doc.rust-lang.org/book/ch06-00-enums.html`
- `https://doc.rust-lang.org/book/ch16-00-concurrency.html`
- `https://doc.rust-lang.org/cargo/faq.html#why-have-cargolock-in-version-control`
- `https://clojure.org/releases/downloads`
- `https://clojure.org/about/rationale`
- `https://clojure.org/about/spec`
- `https://gleam.run/news/`
- `https://tour.gleam.run/data-types/results/`
- `https://gleam-otp.hexdocs.pm/`
- `https://gleam.run/documentation/externals/`

These are dated observations. They must be rechecked before any executable spike pins a compiler or dependency.
