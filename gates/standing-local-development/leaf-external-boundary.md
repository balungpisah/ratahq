# Standing local-development and external-release boundary gates

- [x] D1: The root ledger explicitly permits unrestricted synthetic/development work, requires safe local preparation to continue to its evidence boundary, and reserves protected-state access, held-out execution and production authorization for release gates.
  CHECK: for phrase in 'Local development remains open' 'external dependency never excuses leaving safe local preparation undone' 'release-only boundary' 'does not authorize protected-state access'; do rg -qi "$phrase" GATES.md || exit 1; done && echo LOCAL_RELEASE_SCOPE_EXPLICIT
  EXPECT: LOCAL_RELEASE_SCOPE_EXPLICIT
  EVIDENCE: The root policy contains all four required boundaries: local work remains open; active tracks exhaust safe local preparation; release-only evidence remains fail-closed; and green local status authorizes neither protected-state access nor production.

- [x] D2: Every obsolete or externally deferred root gate has an explicit honest disposition and a precise reopening condition; no unchecked gate is falsely marked complete.
  CHECK: for gate in G111 G113 G114 G115 G116 G118; do rg -q "^ABANDON: $gate " GATES.md || exit 1; done && test "$(rg -c '^ABANDON: G(111|113|114|115|116|118) ' GATES.md)" -eq 6 && echo EXTERNAL_GATE_DISPOSITIONS_OK
  EXPECT: EXTERNAL_GATE_DISPOSITIONS_OK
  EVIDENCE: The exact inventory finds six and only six dispositions: historical v5 G111/G113/G114 are retired; v6 G115/G116/G118 each names when it must reopen. All six root checkboxes remain unchecked.

- [x] D3: The root workflow has no active unmet development blocker, while the underlying v6 release leaves remain visibly unchecked and auditable.
  CHECK: root_status="$(node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status GATES.md)" && printf '%s\n' "$root_status" | rg -q 'ALL MET \(112 met, 6 abandoned\)' && release_status="$(node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/standing-successor-v6/leaf-approval-custody.md gates/standing-successor-v6/leaf-publication-audit.md gates/standing-successor-v6/node-integration.md || true)" && printf '%s\n' "$release_status" | rg -q 'UNMET: 10' && echo LOCAL_OPEN_RELEASE_VISIBLE
  EXPECT: LOCAL_OPEN_RELEASE_VISIBLE
  EVIDENCE: Root status reports `ALL MET (112 met, 6 abandoned)` for the active local workflow. Direct status over the three v6 release ledgers still reports 10 unmet gates—C1/C2/C4, P2/P3/P4 and I1–I4—so no release requirement was erased or declared complete.

- [x] D4: The active algorithm experiment remains green, documentation records the scope change, and repository hygiene passes without touching protected state.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/standing-anchor-assurance/leaf-history-assurance.md && python3 scripts/okf_lint.py knowledge --check-index-coverage && git diff --check && echo LOCAL_DEVELOPMENT_BOUNDARY_OK
  EXPECT: LOCAL_DEVELOPMENT_BOUNDARY_OK
  EVIDENCE: The history-assurance ledger remains 4/4; OKF reports complete index coverage and valid 0.2 structure; `git diff --check` exits zero. No protected state was read or changed.
