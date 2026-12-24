# Project records

Frozen, dated working records of RataHQ's own development. Each carries its
status line; cite them, don't edit them. They were filed here from the
repository root to keep the top level clean — git history preserves the move.

| Record | Date | What it fixed/decided |
| --- | --- | --- |
| [contextual-passport-v2-implementation-plan.md](contextual-passport-v2-implementation-plan.md) | 2026-09-01 | Master plan for contextual Passport v2; phases 0–5 gated, phase 6 unauthorized |
| [contextual-passport-v2-phase-0-research.md](contextual-passport-v2-phase-0-research.md) | 2026-09-01 | Phase 0 research decision; internal direction only, no release authorization |
| [contextual-passport-v2-phase-4-design.md](contextual-passport-v2-phase-4-design.md) | 2026-09-02 | Phase 4 reliability/stewardship derivation boundary |
| [contextual-passport-v2-phase-5-design.md](contextual-passport-v2-phase-5-design.md) | 2026-09-02 | Phase 5 in-memory room-moderation projection; no person-facing score |
| [internal-social-release-plan.md](internal-social-release-plan.md) | 2026-09 | Program contract for the two-channel Passport candidate |
| [consumer-boundary-findings.md](consumer-boundary-findings.md) | 2026-09 | Scoped-gate timings and consumer-boundary findings from the contract work |
| [2026-11-10-evidence-intake-and-live-trust.md](2026-11-10-evidence-intake-and-live-trust.md) | 2026-11-10 | Successor to the 2026-09-07 candidate-promotion decision: evidence routes and live trust opinions promoted on the owner's decision; EVIDENCE-UNBOUNDED-LIST still open |
| [2026-11-11-authority-dual-write-gates.md](2026-11-11-authority-dual-write-gates.md) | 2026-11-11 | R8 phase 4 (authority dual-write) candidate verification and merge admission on `main` |
| [2026-11-11-authority-row-cutover-gates.md](2026-11-11-authority-row-cutover-gates.md) | 2026-11-11 | R8 phase 5 (authority-row cutover, format-11 head) six candidate gates and merge admission on `main` |
| [2026-11-12-authority-cleanup-gates.md](2026-11-12-authority-cleanup-gates.md) | 2026-11-12 | R8 phase 6 (authority persistence cleanup, removal of composite snapshot codecs/budgets) nine candidate gates and merge admission on `main` |
| [2026-12-24-evidence-archive-removal.md](2026-12-24-evidence-archive-removal.md) | 2026-12-24 | One-time removal of 470 raw evidence archives from the current files; manifest, last commit and restore steps |

The root `PLAN.md` and `GATES.md` stay at top level: three checkers resolve
them by path and dozens of dated records cite them there.

Rename note: on filing, `CONTEXTUAL-PASSPORT-V2-*.md`, `INTERNAL-SOCIAL-RELEASE-PLAN.md`,
and `CONSUMER-BOUNDARY-FINDINGS.md` became the lowercase-hyphen names above; the records'
internal prose still cites the old uppercase filenames.
