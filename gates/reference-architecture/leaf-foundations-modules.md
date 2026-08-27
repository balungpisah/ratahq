# Gates: architectural principles, planes, and deep modules

Scope: Define the stable architecture doctrine, authority/state/computation planes, and deep module interfaces without selecting deployment topology or technology.

- [x] F1: `architecture-principles.md` states the provenance-first path and at least fourteen decision rules covering authority, history, purpose, derivation, rebuild, privacy, disclosure, methods, explanation, refusal, topology and evidence labels.
  CHECK: test -f knowledge/architecture/architecture-principles.md && rg -n 'provenance-first|deterministic full rebuild|safe refusal|logical.*does not imply|Source-supported|RataHQ synthesis|Untested' knowledge/architecture/architecture-principles.md
  EXPECT: Matching principle anchors.
  EVIDENCE: `architecture-principles.md:18-43` contains the selected path and 22 numbered decision rules; anchors for rebuild, safe refusal, topology, and all three evidence labels occur at lines 34, 38, 41, and 65-67.

- [x] F2: Principles explicitly reject graph-as-truth, universal scores, authentication/credential truth, blockchain necessity, incremental-only correctness, microservice implication and language selection.
  CHECK: rg -n 'graph.*source of truth|universal|credential|blockchain|incremental|microservice|programming language' knowledge/architecture/architecture-principles.md
  EXPECT: Matching rejection anchors.
  EVIDENCE: Decision rules 4, 9-10, 13, and 20-21 plus the seven-row `Rejected substitutions` table at `architecture-principles.md:47-57` explicitly reject every listed substitution.

- [x] F3: `authority-state-and-computation-planes.md` assigns root/genesis, authoritative, derived, disclosure, control and accountability responsibilities with legal flows and forbidden reverse flows.
  CHECK: test -f knowledge/architecture/authority-state-and-computation-planes.md && rg -n 'Root Release Authority|RootRelease|Genesis|Authority plane|Authoritative state plane|Derivation plane|Projection and disclosure plane|Accountability plane|Forbidden reverse' knowledge/architecture/authority-state-and-computation-planes.md
  EXPECT: Matching plane headings.
  EVIDENCE: The five plane sections remain explicit. Root approval, Authority-owned transition state, custody, activation verification, one-use genesis and handoff are separated inside the Authority plane; the legal-flow table and forbidden reverse flows preserve ordinary and derived boundaries.

- [x] F4: The plane model follows a complete ingest-to-reaction journey and preserves tenant/application, identity, purpose, policy, causation, watermark, lineage and lifecycle context.
  CHECK: rg -n 'Ingest-to-reaction|TenantId|ApplicationId|purpose|policy|causation|watermark|lineage|lifecycle' knowledge/architecture/authority-state-and-computation-planes.md
  EXPECT: Matching journey/context anchors.
  EVIDENCE: The journey now begins with root/genesis handoff or root verification, proceeds through fixed-purpose control resolution, then ordinary authorization, four-phase selection/derivation, projection and reaction while preserving canonical context and refusing missing phase lineage.

- [x] F5: `module-interface-catalog.md` gives each deep module one small interface, owned state, hidden complexity, prohibited decisions, typed outcomes, consistency promise and interface-level test contract.
  CHECK: test -f knowledge/architecture/module-interface-catalog.md && rg -n 'Small interface|Owned state|Hidden complexity|Must not decide|Typed outcomes|Consistency promise|Interface test surface' knowledge/architecture/module-interface-catalog.md
  EXPECT: Matching deep-module interface fields.
  EVIDENCE: Measured 13 numbered module sections and exactly 13 occurrences of each required field. Recipient-assurance evidence/lifecycle is singularly owned; information-flow, explanation, search, and audit/accountability remain explicit seams; operational source state stays with its named operations owners.

- [x] F6: `control-metadata-bootstrap-and-recovery.md` defines owned root release, a one-use genesis ceremony, an independently verified fixed-purpose/non-enumerating preliminary guard, and quarantined cold restore without granting product authority.
  CHECK: test -f knowledge/architecture/control-metadata-bootstrap-and-recovery.md && rg -n 'Root Release Authority|RootRelease|RootTransitionContext|GenesisCapability|GenesisHandoff|RootControlBundle|BaseControlLabel|ControlAccessContext|Fixed purposes|Observable budgets|Acyclic evaluation sequence|Bootstrap audit|EnforcementSnapshot|rollback|quarantine' knowledge/architecture/control-metadata-bootstrap-and-recovery.md
  EXPECT: Matching bootstrap, audit, non-substitution, and restore anchors.
  EVIDENCE: The checker and exact search cover separated semantic approval/record ownership/custody/verification, versioned root transitions, one-use staged genesis and irreversible handoff, independently verified runtime root, seven purposes/budgets, bootstrap audit, rollback refusal, quarantined restore and immutable enforcement snapshot. Root/genesis/control contexts cannot reach product evidence or persist as a superuser.

- [x] F7: The four cards pass OKF structural validation and an integrated expert reread finds no duplicated authority, topology implication or unresolved placeholder.
  CHECK: python3 scripts/okf_lint.py knowledge && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge/architecture/architecture-principles.md knowledge/architecture/authority-state-and-computation-planes.md knowledge/architecture/module-interface-catalog.md knowledge/architecture/control-metadata-bootstrap-and-recovery.md; then exit 1; else echo FOUNDATIONS_CLEAN; fi
  EXPECT: /OKF 0\.2 VALID/ and /FOUNDATIONS_CLEAN/
  EVIDENCE: `python3 scripts/okf_lint.py knowledge --check-index-coverage` reports complete/valid and the exact incomplete-marker scan is clean. Cross-card reread reconciled bootstrap versus ordinary permits, 13-module ownership, audit scope, assurance ownership, and technology neutrality; semantic readiness still requires independent review.
