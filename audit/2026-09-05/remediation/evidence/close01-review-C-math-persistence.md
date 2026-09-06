
Reference convention: bare source filenames are under engine/ratahq-service/src/, except execution.rs, which is under engine/ratahq-engine/src/. Other paths are explicit.

TICKET MATH-01: VERDICT = WEAK
  decisive assertion: execution.rs:876 — rejects 9/10,1/10 against equal manifest weights. Old code checked only anchor names; the exact comparison at execution.rs:272 now rejects it. Sink edges, disconnected chains, endpoints, controls, and budget equations also have causal negative assertions at :889, :908, :916, :952, and :1001.
  matrix gaps: All new tests call verify_binding directly. Neither adapter’s normal ingestion interface runs the new malformed-artifact matrix. The “CLI” test at execution.rs:1064 checks whether the engine crate declares a binary; the actual CLI is another crate.
  alternate paths / concerns: Both ingestion adapters call verify_binding: engine/ratahq-store/src/memory.rs:549 and engine/ratahq-store-postgres/src/lib.rs:1552. Partial artifacts remain valid (:973). CLI attribute/scores still emit bookkeeping results without an explicit binding disposition: engine/ratahq-cli/src/lib.rs:195 and :202.
  test quality: Delete execution.rs:273’s weight-comparison loop: NO, the selected test fails. Delete either adapter’s verify_binding call: YES, these new tests still pass.
  required actions: 1. Run every malformed case through both adapters. 2. Test and label actual CLI output as standalone/unverified. No existing engine test weakening or required wire migration found.

TICKET MATH-02: VERDICT = WEAK
  decisive assertion: reliability_derivation.rs:3125 — clearing future IDs/digests preserves registration identity; the old whole-declaration digest changed. Favorable/unfavorable publication is asserted at :3142 and :3224.
  matrix gaps: The “chronological” test starts with all three records already constructed (:3115), then clears and restores bindings. It never registers and ingests through DurableEvidenceLedger. The swapped resolution test selects a nonexistent row (:3186), not an existing authenticated but wrongly linked resolution.
  alternate paths / concerns: Registration still does not commit outcome type or actual maturity rules: TrialRegistrationCommitment at reliability_derivation.rs:2043 omits both. Outcome type comes from the later caller key; maturity comes from mutable derivation parameters (:619). This violates frozen decision 13.
  test quality: Delete the historical-reference check at reliability_derivation.rs:863: YES, the positive chronological test still passes; it is vacuous for chronology enforcement.
  required actions: 1. Add durable chronological favorable/unfavorable journeys. 2. Commit outcome type and concrete interpretation/censoring/maturity rules. 3. Test existing wrong-linkage records and isolated retrospective edits. Declaration schema v2 is enforced at :220, but add explicit v1-refusal coverage.

TICKET MATH-03: VERDICT = WEAK
  decisive assertion: reliability_derivation.rs:3248 — shared declared dependency reduces two favorable records to one; old clustering retained two canonical dependency IDs. Group-cap totals are independently asserted at :3311 and :3325.
  matrix gaps: The “transitive” fixture has only one dependency edge (:3242). No multi-edge chain through non-trial records, complete per-group allocations, or actual reciprocal graph is tested.
  alternate paths / concerns: Unknown resolver abstention requires more than one unknown resolver (:604); one unknown resolver publishes. The positive fixture contains only the source in its roster (:2297), yet publication is asserted at :3142. Unknown outcome control never causes abstention (:984). Same-controller resolvers are counted as one independent support unit instead of refusing their adjudication (:1234). Collapsing a dependency retains the first nonempty resolver/outcome control (:1076), making later grouping order-dependent.
  test quality: Delete dependency union at reliability_derivation.rs:1043: NO, :3248 fails. The test does not protect the missing independence refusals.
  required actions: 1. Abstain on every unresolved independence requirement. 2. Refuse same-controller adjudication. 3. Collapse complete dependency/control relationships deterministically. 4. Test multi-edge chains, outcome aliases, reciprocal partitions, and permutations.

TICKET MATH-04: VERDICT = WEAK
  decisive assertion: reliability_derivation.rs:3391 — duplicate resolved assessments report coverage exactly 1; old code produced one cluster divided by two assessments. Genuine unresolved coverage is asserted at :3473.
  matrix gaps: The mixed-maturity test changes assessment occurrence to 1000 while its outcome remains at 200 (:3489; fixture :2260). Chronology rejects that trial before maturity aggregation, so the test never challenges two eligible mixed-maturity declarations. Publication equality is not asserted in the permutation test.
  alternate paths / concerns: An unrelated protocol actively adds an abstention reason instead of having no effect; the regression endorses that behavior at :3453. First-control retention at :1076 can change independent counts and publication under permutation even when coverage stays equal.
  test quality: Delete the earliest-occurrence merge at reliability_derivation.rs:1058: YES, the mixed-maturity test still passes; vacuous for that guard.
  required actions: 1. Use chronologically valid mature/immature duplicates and assert the expected coverage. 2. Assert publication equality under permutations. 3. Filter unrelated protocols without poisoning the requested population.

TICKET MATH-05: VERDICT = WEAK
  decisive assertion: reliability_derivation.rs:3530 — “upper > 1/2” uses exactly the preserved alpha. The old endpoint was 1/2 and fails. Independent Decimal recalculation confirms the true quantile is 0.500…005389610875299…, matching the log.
  matrix gaps: The regression itself contains no independent high-precision enclosure oracle; it checks only the boundary threshold. Beta(1,2)’s assertion at :3567 compares its upper endpoint against a value below the true quantile. Wilson all-success and small-z checks assert only positivity (:3590, :3594). Accepted extremes and forced arithmetic exhaustion are missing.
  alternate paths / concerns: General Beta now correctly refuses at :1670; exact rational remainder/square-root calculations replace uncertified floating evaluation. However, exp_positive refuses immediately when its first-step ratio is at least one (:1824), even where later terms could establish a remainder bound. That refusal also masks MATH-06.
  test quality: Replace upper-bracket selection at reliability_derivation.rs:1621 with the lower bracket: NO, the tiny-boundary assertion fails.
  required actions: 1. Add independent enclosure fixtures across supported shapes/extremes and precise Wilson references. 2. Test exhausted evaluation explicitly. Existing tests at :2537 and :2564 changed Beta(7/2,5/2) to Beta(2,1): justified domain narrowing, but general-domain replay coverage was removed.

TICKET MATH-06: VERDICT = WEAK
  decisive assertion: reliability_derivation.rs:3612 checks ArithmeticUnavailable for the exact 64-digit cap. Old arithmetic emitted 65-digit components. The room test independently asserts an unencodable product and refusal at room_moderation_projection.rs:1255.
  matrix gaps: The posterior test does not independently assert the 65-digit numerator/denominator or identify which arithmetic guard refused. Round-trip fixtures mostly use small rationals; large coprime sums/divisions and overlapping groups are missing (:3648; room_moderation_projection.rs:1279).
  alternate paths / concerns: The implementation checks derived values and reparses the complete snapshot (:2018, :2026). Room output fields are checked at room_moderation_projection.rs:655. I found no successful-output bypass of these aggregate checks.
  test quality: Delete the posterior encodability checks, including final snapshot closure: YES, :3612 still passes. Its lower-tail evaluation reaches exp_positive with t≈2.995732 and refuses at :1824. This regression is vacuous for encodability.
  required actions: 1. Assert the exact arbitrary-precision 65-digit witness. 2. Exercise output closure independently of Beta evaluation, plus a successful adjacent boundary. 3. Add large-component property tests and exact replay checks.

TICKET MATH-07: VERDICT = VERIFIED
  decisive assertion: context_contracts.rs:1917 — an expired mapping within an active set is refused. Old descriptor admission checked only the set. Exact expiry and future-effective cases are asserted at :1928 and :1943; room containment at :1962.
  matrix gaps: None found for the stated mapping-window matrix.
  alternate paths / concerns: Tried descriptor reuse, room end beyond mapping expiry, secondary contexts, and equal expiry. Descriptor use checks each mapping at :591; room dependency traversal checks mappings and both endpoint packs at :806. Shorter rooms and equal expiry remain accepted.
  test quality: Delete context_contracts.rs:591’s mapping activity check: NO, the descriptor regression fails.
  required actions: none. No pre-existing tests were changed; no wire-shape migration is required.

TICKET MATH-08: VERDICT = VERIFIED
  decisive assertion: context_contracts.rs:2116 — cross-pack overlapping IDs and differing versions admit. Old bare-concept pairing falsely grouped them. Genuine reverse conflicts still refuse at :2118.
  matrix gaps: None found.
  alternate paths / concerns: Tried cross-pack swaps, same-pack reverse conflicts, different versions, and same directed endpoints. Mapping keys include pack ID/version/concept at :471; pack-internal relations correctly retain their separate local-name grouping.
  test quality: Remove pack/version coordinates from the endpoint key at context_contracts.rs:471: NO, the cross-pack/version cases fail.
  required actions: none. Existing tests remain intact; wire representation is unchanged.

TICKET MATH-09: VERDICT = WEAK
  decisive assertion: reliability_derivation.rs:3769 — post-cutoff stewardship is excluded; old code ignored ingestion cutoff. Positive eligibility and outcome lineage are asserted at :3720 and :3729.
  matrix gaps: No isolated withdrawn/stale fixture. The foreign-source fixture also has the wrong assessment linkage (:3685, :3671), masking deletion of the source guard.
  alternate paths / concerns: Non-assessment evidence passes “related” whenever the outcome subject equals the source (:1557). Thus an event about someone else plus an unrelated outcome about the source can become eligible. constructive_kind remains ignored (:1563). Numeric bonus remains zero (:1568).
  test quality: Delete source matching at reliability_derivation.rs:1543: YES, “stewardship_requires_authenticated_linkage” still passes because its foreign assessment fails the separate relationship check. Vacuous for source binding.
  required actions: 1. Require authenticated record-to-outcome linkage for every supported record kind, or disable affirmative eligibility. 2. Isolate source/context/linkage/cutoff/lifecycle guards in tests. 3. Test constructive-kind semantics and all consumed lineage.

TICKET MATH-10: VERDICT = WEAK
  decisive assertion: reliability_derivation.rs:3869 — LeaveOneSourceOut is rejected; old validation accepted it. JSON naming assertions at :3807 verify baseline-distance terminology.
  matrix gaps: The regression explicitly asserts that changing drift_shutdown_limit leaves reliability unchanged (:3822). That preserves an inert option contrary to frozen decision 21. Build tests check only that strings contain “src/sha256:” (:3811).
  alternate paths / concerns: Build identity hashes only reliability_derivation.rs (:1479), omitting Rational implementation, dependencies, toolchain, and other calculation inputs. Those can change while the alleged build identity stays fixed.
  test quality: Delete the LeaveOneSourceOut guard at reliability_derivation.rs:1314: NO, the selected test fails. Drift remains deliberately unguarded.
  required actions: 1. Remove/refuse drift configuration or implement its frozen semantics. 2. Bind complete source/build provenance and test differential identities. Parameter/snapshot v2 checks exist at :129 and :484; add explicit legacy refusal tests.

TICKET MATH-11: VERDICT = VERIFIED
  decisive assertion: evidence_contracts.rs:2910 — fresh key/epoch/tenant cannot reuse a withdrawn/erased ID. Old insertion returned Accepted and reset Active. Duplicate resolution status is preserved at :3012, where old resolve reinserted Active.
  matrix gaps: None found for the specified raw-API scenarios.
  alternate paths / concerns: Traced all seven admission methods: they use admit_new_record; resolution additionally short-circuits duplicate delivery (:915). Raw insertion is private (:1229); restoration is crate-private (:1111). Rejected delivery keys remain usable (:2951). Durable concurrent-write problems are separately reported under PERSIST-03.
  test quality: Delete evidence_contracts.rs:1195’s immutable-ID guard: NO, the fresh-delivery regression fails.
  required actions: none for this ticket. Existing delivery tests changed to distinct record IDs at :2661 and :2684; appropriate because the new tests now cover prohibited reuse. No persisted raw-state migration is required.

TICKET PERSIST-03: VERDICT = WEAK
  decisive assertion: evidence_persistence.rs:5782 — sequential stale writer refuses and leaves journal unchanged (:5796). Old cached admission accepted the second transition. New resync at :1248 makes this particular schedule pass.
  matrix gaps: No atomic race or coherent-snapshot interleaving test; memory only. “Cancellation” at :5823 is an injected returned error (:3566), not polling and dropping a future. This candidate enum has no Finality, so the substituted inactive transitions are reasonable, but true cancellation remains absent.
  alternate paths / concerns: Neither adapter performs lifecycle CAS: engine/ratahq-store/src/memory.rs:708 and engine/ratahq-store-postgres/src/lib.rs:1789 check delivery/identity/existence only. Two writers can both pass resync, append revision-0 transitions, acknowledge success, and subsequently fail replay at evidence_persistence.rs:2274. Cancellation during :1518 leaves no pre-await poison. Recovery accepts any existing same-ID row without comparing submitted bytes (:1420, :1266). Open/rebuild also samples view and high-water separately (:1203, :1937).
  test quality: Delete replay revision comparison at evidence_persistence.rs:2274: YES, the sequential stale-writer test still passes; vacuous for the claimed CAS fence.
  required actions: 1. Implement atomic revision comparison in both adapters. 2. Add barrier-controlled races and actual future cancellation before/after commit. 3. Reconcile exact submitted identity/bytes. 4. Read coherent snapshots. Transition v2 is enforced at :1870, but versioning cannot substitute for CAS.

TICKET PERSIST-04: VERDICT = WEAK
  decisive assertion: evidence_persistence.rs:6003 — inspection refuses while payload remains Available after failed tombstoning. Old code authorized it. Retry refusal is asserted at :6020 instead of falsely returning Erased.
  matrix gaps: Same-handle failure/restart only; no actual cancellation, after-tombstone fault, or stale second reader.
  alternate paths / concerns: authorize_inspection and derivation_records check cached lifecycle (:1706, :1742) without refreshing it. If handle A commits Erased and cleanup fails, handle B retains Active and can authorize the still-Available payload. effective_erasure reads only self.view (:1765).
  test quality: Delete evidence_persistence.rs:1706’s effective-erasure guard: NO, :6003 fails. This proves only the writing handle’s protection.
  required actions: 1. Bind every access to authoritative lifecycle state. 2. Add a second-handle pending-erasure test and real cancellation faults. 3. Assert cleanup retry and restart idempotence across those schedules.

TICKET PERSIST-05: VERDICT = WEAK
  decisive assertion: evidence_persistence.rs:6120 — a pending-erasure manifest becomes stale after tombstoning. Old coordinates omitted payload state; new coordinates include discriminator and tombstone digest (:2619).
  matrix gaps: Changed tombstone digest, row ordering, and unrelated roster traffic are covered (:6140, :6183, :6198). Coherent snapshot interleavings and legacy manifest refusal regressions are missing.
  alternate paths / concerns: current_state_coordinates independently reads journal, records, transitions, then deliveries (:2601); the sealed coordinates need not describe one atomic state. Continuity is intentionally excluded, demonstrated at :6198, but “every stored coordinate” overstates that scope (:1623).
  test quality: Delete payload discriminator and tombstone digest from :2619’s coordinates: NO, the pending-manifest regression fails.
  required actions: 1. Seal/verify from a coherent store snapshot. 2. Explicitly document continuity exclusion. 3. Test v1 rejection; schema v2 is recorded at :94 and enforced at :1664.

TICKET PERSIST-06: VERDICT = WEAK
  decisive assertion: engine/ratahq-store/src/lib.rs:1000 — malformed “x” must return RecordRefused; old shared validation accepted it. Shared adapter conformance also verifies unchanged rows/revisions/journal and successful/conflicting CAS.
  matrix gaps: PostgreSQL writes are not exercised here. The unset-URL branch in engine/ratahq-store-postgres/tests/remediation_persist_06.rs:96 runs only the shared validator and returns.
  alternate paths / concerns: Both adapter write methods invoke the common validator before CAS: engine/ratahq-store/src/memory.rs:897 and engine/ratahq-store-postgres/src/lib.rs:2087. No shape bypass found. Memory cannot establish PostgreSQL CHECK/error mapping or transactional CAS behavior.
  test quality: Delete the strict shape check at engine/ratahq-store/src/lib.rs:929: NO, shared conformance fails. Delete PostgreSQL’s call: YES, the no-database branch still passes.
  required actions: 1. Execute the PostgreSQL adapter conformance with a database. No SQL migration needed: its existing constraint already specifies the chosen representation.

TICKET PERSIST-07: VERDICT = WEAK
  decisive assertion: MISSING for “oversized command refuses without poisoning.” engine/ratahq-store/src/capacity.rs:503 tests a real rejecting predicate, and engine/ratahq-service/tests/remediation_persist_07.rs:92 compares actual nested serialization with the model, but neither exercises that service invariant.
  matrix gaps: Small-limit rejection is helper-only. The accepted-put test calls an oversized-length predicate separately instead of attempting an oversized put: engine/ratahq-store/src/lib.rs:1311. The model omits PDP policy/delegation contents and nevertheless exposes fits_publication_budget (:297, :305 in capacity.rs).
  alternate paths / concerns: The 512 MiB predicate IS wired into real writes: check_sealed_service_snapshot at store/src/lib.rs:812 → memory.rs:303/:365 and postgres/src/lib.rs:1020/:1135. However, PersistedService marks itself poisoned before that rejection (:539); deterministic capacity refusal follows the failure path. The nested model itself has no production caller.
  test quality: Delete a production store budget-call: YES, the new tests still pass; they independently call the helper. Delete the helper’s condition at capacity.rs:441: NO.
  required actions: 1. Preflight complete encoded size before poisoning/publication. 2. Test refused growth, unchanged revision, healthy subsequent writes, and restart with parameterized limits. 3. Complete the model or rename its lower-bound “fits” claim. RSS/p95 remains an accepted residual, not a finding.

TICKET PERSIST-08: VERDICT = VERIFIED
  decisive assertion: evidence_persistence.rs:6245 — identical local IDs across tenants collide, with one durable record (:6249). This selected global behavior already existed before the fix; it is contract evidence, not a defect-before behavioral regression.
  matrix gaps: None for the frozen “honest store-global ledger” choice. Tenant-isolated operation is deliberately not the selected acceptance branch.
  alternate paths / concerns: Tried opening with different governor identities and traced global record/transition keys. Both raw and durable API documentation explicitly deny tenant isolation: evidence_contracts.rs:786 and evidence_persistence.rs:1150. No partial tenant filtering or new candidate activation found.
  test quality: Delete the store identity check at engine/ratahq-store/src/memory.rs:620: YES, this service test still passes because the raw-ledger guard rejects first. It is vacuous for adapter enforcement; existing direct store tests separately cover immutable identity.
  required actions: none for the selected documentation/API contract. Keep PERSIST-03’s concurrent collision/reconciliation defect open.

TICKET PERSIST-09: VERDICT = WEAK
  decisive assertion: evidence_persistence.rs:6309 — four still-valid metadata edits must fail specifically on metadata attestation. Old code authenticated source content only and accepted these metadata changes. Digest-witness mutations are checked at :6361.
  matrix gaps: Tests leave attestation_mac unchanged; they never recompute it using public information. They also omit erasure-transition-ID witness tampering.
  alternate paths / concerns: The MAC key is the PUBLIC Ed25519 verifying key, established at :328 and used at :490. Anyone knowing that key can recompute the MAC after rewriting metadata, then recompute database hashes/delivery/journal witnesses. No signing-key compromise is necessary. Furthermore, journal erasure transition identity is explicitly ignored as “_transition” at :2095. Live inspection decodes changed metadata without re-authenticating it (:1723).
  test quality: Delete attestation verification at evidence_persistence.rs:500: NO, the test fails its required error reason, although the changed journal digest still causes refusal. This does not test an attacker capable of recomputing the MAC.
  required actions: 1. Use a separately held secret MAC key or genuine service signature. 2. Test recomputed public-key MAC attacks and every journal witness field. 3. Authenticate authoritative reads. Entry/transition v2 refusal exists (:1853, :1870), but v2 currently overclaims authenticity.

TICKET PERSIST-10: VERDICT = VERIFIED
  decisive assertion: service.rs:1842 — a composite with individually valid but spliced components is refused. This behavior already passed under the pre-refactor mechanism; the ticket is preservation during deduplication, not a new behavioral fix.
  matrix gaps: Runtime execution unavailable here. Existing action/target/role/prohibition and cancellation tests remain present and unweakened; examples include engine/ratahq-service/tests/owning_service_journey.rs:1934/:2022 and consumer_restart_replay.rs:960.
  alternate paths / concerns: Traced identity, directory, and registry admission through AuthorizationContext while retaining command-specific action/target/role checks. Restore and candidate install both use VerifiedComposite; revision equality remains outside decoding. No wider public mutability was introduced.
  test quality: Delete composite signature verification at service.rs:1071: NO, the spliced-component test fails. Helper-only action tests would miss removed call sites, but unchanged owning-service tests exercise those paths.
  required actions: Correct the remaining stale comment in persistence.rs:497, which still describes memory getting ahead of the store. No behavioral repair or schema migration found necessary for this refactor.

Test weakening and claim accuracy:
  - No pre-existing assertion deletion/loosening found in the scoped integration-test diffs. The notable fixture narrowing is MATH-05’s general-to-special-case Beta replacement, identified above.
  - room_moderation_projection.rs:1212 replaces a parameter-schema assertion with a room-schema assertion. This removes that incidental cross-module version check; explicit v1 parameter refusal coverage should replace it.
  - PERSIST-03’s “writers compare-and-swap” claim in evidence_contracts.rs:777 is false for both current adapters.
  - PERSIST-09’s signature-equivalent integrity claim at evidence_persistence.rs:450 is false because its MAC key is public.
  - PERSIST-07 correctly disclaims RSS/p95 measurement, but capacity.rs:602 calls tiny bounds persistable using an incomplete lower-bound model.
  - Candidate quarantine held under caller tracing: derivation/projection call sites outside their modules are integration tests; the live consumer still emits PropagationNotAuthorized at consumer.rs:1128.

Highest-risk residuals

- Public-key “MAC” does not authenticate service metadata against storage rewriting: evidence_persistence.rs:490.
- Missing atomic lifecycle CAS allows acknowledged histories that cannot reopen; cancellation and exact-write reconciliation are also incomplete: engine/ratahq-store/src/memory.rs:708; engine/ratahq-store-postgres/src/lib.rs:1789.
- A stale second handle can inspect content after effective erasure while cleanup is pending: evidence_persistence.rs:1706.
- Unknown/self-controlled adjudication can still produce affirmative reliability; registration omits frozen outcome-type/maturity commitments: reliability_derivation.rs:604 and :2043.
- Capacity rejection occurs after poisoning, while the exact posterior regression is masked by an unrelated arithmetic refusal: persistence.rs:539; reliability_derivation.rs:1824.
