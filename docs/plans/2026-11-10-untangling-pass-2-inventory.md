# Untangling pass 2 — problem inventory (2026-11-10)

Condensed reviewer reports for tree `c70cb53`. Line numbers refer to that tree. The fixes are in
`2026-11-10-codebase-untangling-pass-2.md`.

## Slice A — ratahq-engine + ratahq-cli (reviewer report, condensed; tree c70cb53)

KEY FACT: none of the engine calculations run on a request path. roster dispositions, admission, manifest, artifact
validate/bind, attribution, revocation, scores run only in ratahq-cli, the experiment oracle and tests. Service stopped
calling AdmissionPolicySet::audit_dispositions in 58318a7 (2026-10-22). check-surface.sh:159-165 forbids put_manifest/put_artifact in API.
Hot-path engine items: identifier types, Rational (service reliability_derivation / room_moderation_projection), serde of
FirstPartyControlRoster/AdmissionPolicySet as sealed app config.

- A1 calc-correctness: revocation.rs:60-67 (anchor_group_of cfg(test) only), pipeline.rs:521 format!("anchor-group:{}"),
  revocation.rs:153-191, cli lib.rs:235-241. `residue --group X` for a nonexistent group returns residue_free:true (vacuous).
  Fix: anchor_group_of production single owner used by pipeline; residue refuses a group not present / takes --subject. (CLI flag change)
- A2 calc-correctness: revocation.rs:261-314 group_mass not is_encodable-checked (sibling attribution.rs:191 is). -> A3.
- A3 hidden: rational.rs:164-171 Serialize writes any value; emitters must remember is_encodable (execution.rs:488, attribution.rs:191,
  revocation.rs:298,366, service reliability_derivation.rs:2137, room_moderation_projection.rs:761). Oracle copy refuses in Serialize.
  Fix: Serialize refuses unencodable. Removes A2.
- A4 hidden: admission.rs:538-555 verify_receipt, 573-613 audit_signed_receipt, 639-670 admit_verified, 1095-1101: signature verification
  and applicability written twice. Fix: one private classify(). Keep deliberate count differences (test admission.rs:1774).
- A5 surplus (OWNER DECISION): admission algorithm has no production consumer; service stores roster+policies sealed and only echoes them
  (onboarding.rs:63,83,127,153,861; registration.rs:575-600). Sealed format frozen. gate leaf-provenance.md names a test that no longer exists.
- A6 hidden: roster.rs:190-198 signing_bytes copied verbatim in experiments/.../gameplay_control.rs:191-196. Fix: expose
  ControlAuthoritySnapshot::signing_message(), oracle calls it.
- A7 calc-completeness: pipeline.rs:306-335 MechanismManifest Deserialize only verify_digest; ingestion doesn't enforce construction invariants. Add validate_content(). Offline only.
- A8 calc-completeness: execution.rs:251-301,313-361 verify_binding never checks principal_budget_sinks budget_key/class vs manifest. doc 19-21 claims it.
- A9 perf (offline): admission.rs:559-562 fingerprint re-serialises policy per receipt; nested loop 1080-1114. Compute once in new().
- A10 perf (offline): unbounded bigint growth summing rationals (execution.rs:163-177,195,214; attribution.rs:177; revocation.rs:281).
- A11 needless: rational.rs:33-36 new(i64,i64) panics; 207-213 impl Div unused + panics; 48-53 is_encodable allocates 2 strings.
  Service callers cast `as i64`: reliability_derivation.rs:842,1477,1505; room_moderation_projection.rs:529.
  Fix: from_integer / checked_ratio(u64,u64); delete Div; is_encodable via bits()/precomputed 10^64.
- A12 surplus/hidden: three identifier macros: domain.rs:19-53, admission.rs:108-150, pipeline.rs:50-98; domain.rs:121 hardcodes "exceeds 128 bytes".
- A13 hidden: three lowercase-hex grammars roster.rs:213-225, admission.rs:1165-1187, execution.rs:139-145.
- A14 needless: error.rs:73-76 reason_class String vs &'static; service consumer/operation.rs:264-290 identity-match table. Fix: closed AdmissionReason enum.
- A15 special: admission.rs:560 unwrap_or_default on fingerprint serialisation; attribution.rs:187 sort key unwrap_or_default.
- A16 special/surplus: unreachable branches pipeline.rs:438-447 (ExclusionAccountingUnbalanced), 407-412; admission.rs:652-654, 1081-1087; revocation.rs:271-297.
- A17 needless: roster.rs:107-111,184-188 control-authority failures reported as ArtifactRefused.
- A18 surplus: #[cfg(test)] pub APIs in prod modules attribution.rs:79-133, revocation.rs:60-67,239-243,333-372, admission.rs:995-998;
  test instrumentation in prod fn admission.rs:574-575, 931-934 (AUDIT_CLASSIFICATION_COUNT). Docs describe them as real API.
- A19 comment stale: pipeline.rs:22-24; execution.rs:19-21; revocation.rs:27-28; attribution.rs:13.
- A20 comment restating: admission.rs:231-239, 316, 716; pipeline.rs:130,132, 240-247; execution.rs:37; rational.rs:38; error.rs:48,51; cli lib.rs:46-53.
- A21 hidden: cli main.rs:19 process::exit(2) vs EXIT_USAGE lib.rs:51.
- A22 hidden: domain.rs:73-101 vs admission.rs:752-879 parallel enums. low value.
- A23 surplus FROZEN: redundant fields in digested mechanism (pipeline.rs:271, 280, 310-316, 241-247). Leave.
- A24 calc-completeness low: execution.rs:247-250 no mass bound. Owner decision. Leave.

Tests (most PINNED by readiness-evidence/verification-layered-test-evidence/requirement-test-map.md or gates leaf docs):
T1 residue_reports_a_group_that_survives_nowhere cli tests/commands.rs:546 (vacuous; PINNED)
T2 hidden_collusion_between_authority_groups_is_indistinguishable admission.rs:2141 f(x)==f(x) PINNED
T3 alias_self_assertion_is_indistinguishable_from_third_party_evidence admission.rs:2194 PINNED
T4 canonical_authenticated_replay_is_deterministic_and_collapses_common_control roster.rs:444-447 const==literal part PINNED
T5 audit_classification_is_once_per_distinct_receipt_not_per_subject admission.rs:2550 internal call count; free
T6 every_signed_receipt_occurrence_has_one_exact_bounded_classification admission.rs:2526-2530 PINNED
T7 serde_round_trips_are_stable admission.rs:2366-2385 PINNED
T8 insider_injection_is_read_directly_from_the_artifact attribution.rs:448-455 PINNED
T9 revocation.rs:801, :889 PINNED
T10 remediation_math_01a_... execution.rs:803 free (logs only)
T11 makeup_snapshot_builds_a_deterministic_digested_manifest pipeline.rs:727 PINNED
T12 scores_are_deterministic_and_round_trip_through_serde revocation.rs:964; admission.rs:2260; pipeline.rs:747 PINNED

Fine: no floats/HashMap/time in engine; BTree everywhere; digests length-prefixed; verify_strict; D3/D14 in place.

## Slice B — derivations/projections (reviewer report, condensed; tree c70cb53)

- B1 perf + retry special case: evidence_persistence.rs:3401-3471, 3476-3504; callers persistence.rs:2016, 2073.
  open_authenticated_derivation_cut: on cache miss reloads + authenticates the WHOLE tenant evidence journal; `for _ in 0..3` retry on
  head change then fails; no single-flight; runs inline on async workers (no spawn_blocking / compute admission, unlike compute_passport
  persistence.rs:334-358). Any tenant evidence write invalidates. Fix: extend cached cut from journal suffix; single-flight per tenant;
  bounded compute pool; PG REPEATABLE READ snapshot instead of retry. Digest bytes frozen. Also B21 (unbounded cache, :934-936).
- B2 perf: room_moderation_projection.rs:364-374 -> reliability_derivation.rs:511-518 -> derive_from_cut (:559-563, 566-578, 635-667, 845, 907);
  each snapshot verified by full replay; BTreeMap of all tenant records + roster digest rebuilt per replay; check_snapshot_admissibility run
  3x per request (contextual_evidence.rs:357, room:347, :506) + snapshot_shape_ok. O(P*(N_tenant+R)).
- B3 calc-completeness (design): replay sets evidence_state_manifest_digest to CURRENT cut digest then requires equality
  (reliability_derivation.rs:865, 868, 519) -> any tenant write between snapshot and room projection refuses. Wire frozen. OWNER / product.
- B4 calc-completeness: reliability_derivation.rs:1753-1794 certified_beta_quantile closed forms only (Beta(1,1), (a,1), (1,b)); everything
  else ArithmeticUnavailable -> Abstained. Mixed evidence always abstains. Frozen Phase 4 record specifies bounded bisection for general
  quantiles. Tests assert the abstention (:3264, 3148-3171, 4724-4742; derivation_http_tests.rs:1127). Behaviour change -> OWNER.
- B5 calc-completeness/scale: declarations capped 1024 / 1 MiB body; no time window; frozen contract shapes. OWNER / product.
- B6 = E1 membership_by_handle scan.
- B7 perf: reliability_derivation.rs:559-563, 1177-1185, 579-580, 845; evidence_continuity.rs:498-507 derivation_control_group_id linear find;
  room:515, 631. Fix: precompute per-application record index, handle->control map, roster digest at cut build. Fixes most of B2.
- B8 needless/hidden duplicate pipeline: ledger-path entry points (derive_reliability_snapshot, verify_snapshot, project_room_moderation,
  verify_room_moderation_projection) used ONLY by tests/consumer_boundary_contextual_passport.rs; production uses _from_cut. reliability:394-420,
  447-473 vs 423-442, 498-523; room:256-330, 387-414 vs 335-384. Fix: ledger API builds an AuthenticatedDerivationCut and calls _from_cut.
  Gate string pin phase5.py:107-108 `verify_derivation_governor_artifact` in room_moderation_projection.rs must keep matching.
- B9 needless: persistence.rs:2003-2058 vs 2064-2101; consumer/projection.rs:465-496 vs 501-528; api consumer.rs:1712-1717 vs projection.rs:52-57;
  consumer.rs:1746-1750 vs projection.rs:63-67 (API struct duplicates service struct; only API has serde(default) on mapping_hops).
- B10 special: persistence.rs:2034-2041 served fetch refuses when source has no Established control; derive_from_cut abstains
  (reliability:579-589, 1097-1100). Unreachable-over-HTTP abstention branch. Behaviour choice.
- B11 special (authz gap, med): room prepare/finalize admit no participant memberships (projection.rs:501-528, 550-557) vs reliability (472-474, 540-546).
- B12 calc-correctness/surplus: dependency_partition_key (reliability:1206-1222, 1299-1335, 1371-1377) always unique -> dependency_n == 1; caps.dependency degenerate. Frozen param wire.
- B13 surplus: dead arms reliability:1323-1328, 1331-1334, 1343, 1399-1403, 1267-1268.
- B14 hidden/perf: union-find copy-pasted reliability:1194-1205 and 1411-1422; O(n^2) clustering 1423-1446.
- B15 hidden: six copies of sha256: digest / digest-shape / identifier validation helpers: reliability:1695, 2223-2231; room:810-826;
  context_contracts.rs:900, 951, 976; evidence_contracts.rs:1410, 1445, 1473; evidence_persistence.rs:501. Fix: one sealed_digest module (same bytes).
- B16 surplus: room:483 digests declaration itself vs RoomContextDeclaration::fingerprint (context_contracts.rs:761) unused; ContextDescriptor::fingerprint,
  primary_context(), secondary_contexts() test-only (context_contracts.rs:635, 753-759, 766-773); admit_descriptor pass-through.
- B17 calc-completeness: mapping_hops caller supplied, unverified (projection.rs:56; consumer.rs:1715-1716; contextual_evidence.rs:280-299; reliability:1641).
- B18 special med: epoch check vs caller-chosen calculation_epoch (room:449; reliability:133). Wire semantics.
- B19 perf: contextual_evidence.rs:231-258, 278-279, 310, 366-367, 376 re-admits whole catalog + clones full EvidenceKeyRegistry per request. Fix: Arc of pre-admitted.
- B20 perf: consumer/projection.rs:442-449 registered_clients().any over all clients per management dispute read (client_auth.rs:1281).
- B22 hidden: record key hand-built projection.rs:455-458 vs claims.rs:778-784 contribution_scope_key.
- B23 hidden: trial flags listed twice reliability:1651-1693.
- B24 special: wire round-trip failure reported as ArithmeticUnavailable (reliability:2150-2153; room:794-797).
- B25 surplus: `let _ = person;` projection.rs:174, 613; coverage only 2 of 6 variants (398-402).
- B26 surplus: room:775-779 require_projection_encodable re-checks policy.
- B27 stale doc: docs/architecture.md:150-160 COUNT(*)/MAX claim; code uses MAX-only tenant_journal_head (evidence_persistence.rs:3486, journal.rs:214-231).
- B28 stale code docs: reliability:3-4; room:3-4; persistence.rs:1999-2002.
- B29 comment density: test docs with review-history narrative reliability:3737-3750, 4426-4429, 4576-4586; restating field docs contextual_evidence.rs:99-109,
  projection.rs:69-80, 627-668.

Tests:
T1 derive_reliability_snapshot_from_cut_matches_derive_from_cut reliability:4871 free (wrapper==wrapped)
T2 project_room_moderation_from_cut_preserves_projection_and_governor_auth room:1547 free
T3 projection_replay_is_byte_identical_and_tampering_refuses room:1300 PINNED phase5.py:30 (tamper half checks nothing)
T4 vocabulary_pack_is_versioned_digest_bound_and_deterministic context_contracts.rs:1087 free
T5 matched_sybil_scenario_has_no_budget_multiplication reliability:3376 (PINNED phase4 not in CI), invariant_8_... :2974 free
T6 scripts/check_contextual_passport_v2_phase4.py:24-58 pins 7 tests deleted in e21bb94; CI runs only phase5 --all (verification.yml:201).
T7 phase5 pins source string verify_derivation_governor_artifact (phase5.py:107-108).
T8 derivation_cache_refreshes_both_routes_after_roster_change derivation_http_tests.rs:888 free
T9 claim_submission_overlaps_its_two_store_reads passport_concurrency.rs:1215; lifecycle_submission_overlaps_its_store_reads :1489 free (internal counts)
T10 passport_shared_fetch_* passport_concurrency.rs:592, 616, 632, 654 free (scheduling internals)
T11 remediation_math_09_* reliability:4588, 4620 (second PINNED audit/2026-09-05/REMEDIATION-GATES.md)
T12 exact_ledger_cut_derives_and_replays_byte_identically :2669 PINNED phase4
T13 remediation_math_02_post_outcome_and_tampered_commitment_refuse :3718-3734 last block any is_err(); free
T14 passport_concurrency.rs:52-53 #[path] includes consumer/mutation_http_tests.rs; unrelated tests mixed.

Fine: BTree determinism; exact Rational; casts bounded by 1024; outward rounding correct; cut cache mutex not across await.

## Slice C — service persistence + evidence (reviewer report, condensed; tree c70cb53)

prod/test split: evidence_persistence.rs prod 1–3528, tests 3529–8990. evidence_contracts.rs prod 1–1478. persistence.rs prod ~3.9k
(1–2162, 2398–4120), tests 2163–2397, 4121–4558. persistence/subject.rs all prod 1396.

- C1 perf (TOP): every durable write is O(total sealed state S <= ~6 MiB). persistence.rs:3556-3747; service.rs:340-361 touch_component,
  1009-1079, 2143-2220, 1562-1582; state_binding.rs:114-127; snapshot_capacity_tests.rs:329-343 (2,300 apps fill 4 MiB budget).
  Per write: (1) deep clone of touched component (Arc::make_mut always clones — publication + backup hold the Arc); (2) full re-serialise
  + Ed25519 sign of touched; (3) memcpy of untouched sealed bytes (checkpoint.identity.clone()); (4) SHA-256 over all four for binding;
  (5) base64+JSON of all four; (6) one-row store write ~1.33*S. All under writer mutex.
  Structural fix needs sealed format 11 (FROZEN -> owner). Format-neutral mitigations: Arc<[u8]> component bytes, cache per-component
  SHA-256 in checkpoint (binding O(dirty)), removes passes 3 and 4.
- C2 hidden/perf: client_auth.rs:369 clock_high_water, :378 contribution_chain, :1444; ~30 `client_authority_mut().observe_service_time(now)`
  sites: touch_component marks dirty + make_mut before knowing if anything changes. Fix (format-neutral): observe via read-only borrow first,
  touch only if value advances.
- C3 perf: evidence ledger full-tenant rebuild on many paths: evidence_persistence.rs:1381-1400 open, 1429-1445 resync, 1821-1830 & 1982-1991
  non-incremental confirm, 1640-1650 recovery, 2162-2163 erased retention_disposition (full rebuild discarded), 2312-2362 derivation_records,
  3401-3471 cut. 3-attempt sandwich :3312. Two PG COUNT(*) per sandwich (journal.rs:192). = B1.
- C4 perf: per admit/transition `let mut probe = self.view.clone()` evidence_persistence.rs:1762, 1918; :1499 tenant_journal_high_water (COUNT(*)) per write.
- C5 calc-completeness: continuity roster freshness not authenticated: evidence_persistence.rs:2643-2645 ContinuityRosterReplaced{..}=>{};
  evidence_continuity.rs:426-435, 33-37, 237-246. Fix: read_journal_witnesses keeps latest roster_sha256; open_continuity_roster requires match. Adds refusal, no format change.
- C6 calc-completeness (tamper-only, med): delivery binding table never counted: evidence_continuity.rs:145-196; evidence_persistence.rs:3277.
  Fix: refuse deliveries.len() != records.len()+transitions.len().
- C7 perf: O(n^2) in rebuild: evidence_persistence.rs:2846, 3125-3142, 3236, 856 (self.clone per replayed record); tombstones decoded+MAC'd 3x
  (2768, 2835, 3104), records decoded 2x (2742, 3101), erasure transitions verified 2x (2857, 2991).
- C8 hidden: record kind/schema names in 3 copies + eight 7-arm matches: evidence_persistence.rs:582-604, 685-742, 758-888; evidence_contracts.rs:36-43, 339, 392.
  Fix: one kind table macro. Strings persisted — values must not change.
- C9 hidden: row/journal coordinate predicates x5: evidence_persistence.rs:1160-1181, 2744-2762, 3254-3262, 1230-1249 vs 1251-1269; evidence_continuity.rs:148-155, 176-183.
- C10 hidden: "sign everything except signature" two ways: evidence_persistence.rs:1077-1099 (clone+clear+serialize x3); evidence_continuity.rs:64-87 hand-copied Seal field list. Bytes frozen.
- C11 = E14 canonical signing/hex helpers copied: state_binding.rs:129-160; identity snapshot.rs:124-152; tenancy snapshot.rs:189-217;
  hex decode evidence_persistence.rs:550-574, engine admission.rs:1167; "sha256:{:x}" at evidence_persistence.rs:501, evidence_contracts.rs:1476,
  registration_status.rs:130, client_auth.rs:224, room_moderation_projection.rs:825 + ratahq_store::bytes_sha256.
- C12 hidden: evidence id grammar (allows ':') evidence_contracts.rs:55, 1445-1471 separate from ratahq-identifiers. Name it there; don't tighten.
- C13 needless: evidence_continuity.rs is #[path] child with `use super::*` (evidence_persistence.rs:3518-3527). Split evidence_persistence along
  reasons: keys / formats / authenticate / ledger / rebuild / cut / manifest-continuity-inspection.
- C14 needless/surplus: persistence.rs fuses publication+settlement (267-760), 7 prepare/fetch/finalize read kinds (766-2110), projection single-flight
  (280-410, 1645-1825), write pipeline (2398-4120), ~25 one-pattern wrappers (2921-3488: ensure_command_ready -> prepare_X(...) -> run_consumer_operation;
  adjudicator wrappers must remember with_operator_principal). Seven finalizers repeat Arc::ptr_eq + reauthorize (1077, 1116, 1244, 1313, 1494, 1546, 1586).
- C15 special: persistence.rs:3531-3534 operation_kind.starts_with("registration-") re-fingerprints with original created_at.
- C16 special (med; product): capacity pre-check on pre-command state refuses shrinking commands: persistence.rs:3580-3587, 2883-2887, 3238.
- C17 hidden: three ensure_not_poisoned w/ two predicates: persistence.rs:2570 (!= Ready), :888 (== Poisoned); registration_status.rs:331.
- C18 hidden: format!("client-{}") x3: consumer/registration.rs:421, consumer/history.rs:167, registration_status.rs:208.
- C19 hidden: two weakness rules for evidence attestation secret: custody.rs:209-215 vs evidence_persistence.rs:371.
- C20 perf: subject session GETs run as writer-mutex mutations: persistence/subject.rs:391-440, 495-525; api subject.rs:791, 946, 966 (run_mutation).
- C21 surplus: configured verifying keys re-parsed from own signers custody.rs:276-291; service.rs:1426-1428; state_binding.rs:53-92; `pub mod state_binding` no external user.
- C22 surplus but pinned: authorize_inspection :2256, seal_state_manifest :2187, shared_control_budget, verify_protected_content (evidence_continuity.rs:446, 596). Leave.
- C23 calc-correctness: evidence clock unwrap_or(0) evidence_persistence.rs:1288 (doc says fails closed); subject.rs:412, 509, 835 saturating_sub treats future timestamp as age 0.
- C24 calc-completeness (med): registration_status.rs:251-256 `_ =>` unknown decision status -> pending/expired.
- C25 comment stale/misplaced: evidence_persistence.rs:1-9, 1303-1305; docs/architecture.md:151-159; persistence.rs:131-135; custody.rs:293-296 (doc on wrong fn);
  persistence.rs:2844-2848; evidence_persistence.rs:2538-2546; garbled 2183-2184, 2718-2720.
- C26 comment restating: state_binding.rs:33, 38, 74; evidence_persistence.rs:823; persistence.rs:2617; evidence_contracts.rs:1165; custody.rs:107;
  repeated sentence evidence_persistence.rs:1277, 1314, 1379, 1700, 1866; evidence_continuity.rs:3-5. Keep phase/remediation tags.

Tests (historical-only pins unless noted):
T1 wrong_type_audience_key_and_expiry_are_rejected registration_status.rs:502; T2 wrong_algorithm_audience_nonce_and_key_binding_are_rejected :517
   (tamper w/o re-sign -> signature fails first; guards untested) -> REWRITE to re-sign.
T3 a_malformed_signature_refuses_before_verification state_binding.rs:221
T4 the_signer_debug_output_redacts_the_key state_binding.rs:265 (cannot catch leak) -> rewrite
T5 debug_output_carries_no_secret_material custody.rs:520 -> rewrite
T6 distinct_secrets_establish_custody custody.rs:462
T7 waiters_share_one_generation_and_cancellation_releases_slots persistence.rs:2287 (internals)
T8 filing_history_scope_targets_the_future_approved_workload persistence.rs:4226
T9 sole_writer_reconciles_confirmed_writes_incrementally evidence_persistence.rs:8852; derivation_cut_cache_reuses_and_refreshes_tenant_history :8407 (exact call counts) free

Fine: capacity math checked; no floats; BTree; state binding binds 4 digests+revision; format-10 version checked first.

## Slice D — ratahq-store + ratahq-store-postgres (condensed; tree c70cb53)

- D1 perf: tenant journal `SELECT COUNT(*), MAX(tenant_sequence)` (postgres journal.rs:192-197) once per confirmed evidence write
  (evidence_persistence.rs:1499 sole_journal_delta) and twice per cut open/rebuild/state-coordinates (3318/3321, 3412/3440; evidence_continuity.rs:102/104).
  Redundant in cut open: read_journal_witnesses (2564-2580) already checks gaplessness. Fix: tenant_journal_high_water_since(tenant, verified_floor);
  head-only probes where replay proves contiguity.
- D2 perf: list_evidence_records/transitions/deliveries unbounded fetch_all over whole tenant (store evidence.rs:304, 358, 417; postgres evidence.rs:390-406,
  612-624, 793-805). Fix: keyset-paged listings + incremental cut from tenant journal delta.
- D3 surplus/perf: EngineArtifactStore (put/get roster, snapshot, manifest, artifact; journal, journal_high_water, journal_head) has NO production caller
  (store lib.rs:313-398; memory.rs:663-857; postgres lib.rs:294-355, registry.rs, journal.rs:61-159). Yet every service commit appends a store-global journal
  row `COALESCE(MAX("sequence"),0)+1` under SERIALIZABLE (projection_commit.rs:65, 116; fresh_projection.sql:59): unbounded growth + all writers conflict on PK tail.
  Fix: new migration; stop global gapless append; move EngineArtifactStore behind test/research boundary or delete.
- D4 calc-correctness: memory commit validates history/archives BEFORE replay check (memory.rs:285-317 vs 324-348); PG decides replay first
  (service_operations.rs:610-622). Fix: memory order = disposition, preflight, write; add to conformance.
- D5 calc-correctness latent: history scope predicate: store service.rs:93-127 (Tenant row matches Workload query) vs PG list SQL business_history.rs:262-263.
  Fix: refuse HistoryScope::Tenant rows in check_business_history_event.
- D6 hidden: contract accepts session values schema refuses (service.rs:940-966 vs migrations/0006; subject_sessions.rs:84, 183-219): class<=512 vs 64,
  revocation_reason 512 vs 128, verifier_key_version 0 / >=32768; revoke reason unvalidated. Fix: contract constants.
- D7 calc-correctness: autocommit statements map all driver errors to NotCommitted (subject_sessions.rs:18-22; registration.rs:269, 344, 374).
  Fix: shared classifier (acquire error = NotCommitted; after send = Backend unless definitive SQLSTATE).
- D8 hidden: projection eligibility predicate + radix geometry in ~6 SQL + 2 Rust copies (0001_schema.sql:329-375; fresh_projection.sql:25-32;
  memory/contribution.rs:88-105, 184-188). Parity cfg only on fixtures. Fix: new migration with IMMUTABLE SQL helper functions.
- D9 perf: ~35 index-bearing rows per claim; partition per subject scope; partition_no INTEGER; benchmark uses single SCOPE. Design-level.
- D10 calc-completeness: contribution_scope_claims no byte budget / no contract max limit (store contribution.rs:413-423; memory/contribution.rs:99-140;
  postgres contribution.rs:302-333); limit==0 -> Backend not RecordRefused.
- D11 latent: memory projection dedupes record_key across scopes; PG per (scope, record_key) (memory/contribution.rs:149-157 vs postgres contribution.rs:381-402).
- D12 surplus: put_service_snapshot_and_operation (no history) no production caller (service.rs:413-417, 438-456; memory/service.rs:79-91; service_operations.rs:537-549).
- D13 surplus: append_business_history, list_operations_for_history_backfill, put_registration_archive, list_contribution_records,
  MAX_OPERATION_HISTORY_BACKFILL_PAGE: test/audit-only callers (service.rs:460-497, 556-569, 776).
- D14 hidden: ~30 trait methods default to runtime "unsupported" Backend error for six test doubles (service.rs:458-712; contribution.rs:357-443; evidence.rs:260-528).
  Fix: all required; test doubles delegate to InMemoryStore.
- D15 hidden: retention divergence memory vs PG (memory/service.rs:514, 531-533, 552-563; memory.rs:598, 639-661 vs registration.rs:295-407; service_operations.rs:221-237).
  PG never purges challenges on insert (public endpoint -> pile-up).
- D16 hidden: re-decision outcome IdempotencyConflict (memory.rs:310-314) vs RecordRefused (registration.rs:165-168).
- D17 test: conformance.rs only 5 suites; ~20 behaviours tested twice separately (memory.rs tests vs postgres_semantics.rs). Fix: move paired tests into conformance::check_*<S: Store>.
- D18 perf (memory adapter): memory.rs:283 base.clone() of whole State per commit; :442-451; :573-576, 611-614; :826-833; memory/service.rs:139;
  memory/contribution.rs:63-66, 88, 114, 151; memory/evidence.rs:200, 218, 370, 502.
- D19 surplus: postgres lib.rs:294-748 ~60 trait methods forwarding to *_impl.
- D20 needless: memory.rs prod only 1–858; 859–4376 tests.
- D21 surplus: witness predicates return bool; adapters re-derive for error text (store evidence.rs:13-45; memory/evidence.rs:18-77; postgres evidence.rs:61-71, 87-114).
- D22 hidden SQL fragment copies: journal append (journal.rs:74, 91; projection_commit.rs:66, 117; fresh_projection.sql:60); history purge DELETE
  (business_history.rs:84; projection_commit.rs:60, 110; fresh_projection.sql:54); contribution column lists contribution.rs:18, 26, 35.
- D23 perf: unused index business_history_revision_position (migrations/0002:33-34). New migration DROP INDEX.
- D24 perf low: commit fetches last contribution row's full record_bytes to re-hash (service_operations.rs:111-113, 159-162; memory.rs:395-397).
- D25 perf: whole sealed snapshot bytea rewritten per write + cloned twice (service_operations.rs:238, 586, 600; memory.rs:273, 283).
- D26 special: two ways to replace snapshot (service_operations.rs:473-487 DELETE+INSERT vs :238 UPDATE).
- D27 surplus: capacity.rs:62-300 CapacityModel/ProducerBounds test-only; copies tenancy limits.
- D28 perf low-confidence: purge under SERIALIZABLE.
- D29 comments: adapter comments restate trait docs (memory/evidence.rs:88-90, 196-198, 367-368, 526-527, 534-535; postgres/evidence.rs:247, 432; postgres/lib.rs:12-41).
  Wrong: service.rs:177-179 (doc on wrong fn), 217-219; postgres/evidence.rs:58-60.

Tests: T1 lib.rs:507 remediation_persist_07_... free; T2 remediation_persist_06_validator_shape_table x5 free; T3 lib.rs:565 free; T4 postgres tests.rs:96 free;
T5 tests.rs:148 json_round_trip_preserves_the_engine_value PINNED; T6 memory.rs:2273 journal_clamps_limit_to_max_page PINNED; T7 journal_head tests free;
T8 backfill tests memory.rs:1478, 1515, postgres_semantics.rs:2095 free; T9 17 postgres_semantics tests use harness() that skips w/o DB; T10 paired dups (D17);
T11 fresh_projection_* PINNED postgres-gate.sh.
Fine: transaction.rs retry; keyset paging everywhere; projection read bounded; BTree only.

## Slice E — identity + tenancy (reviewer report, condensed; tree c70cb53)

register.rs 9509 lines: 1–3290 prod, 3291–9509 one cfg(test) module (105 tests). ~2050 test lines (7461–9509)
exercise register_subject/recovery/invitations/routes; ~530 (4610–5138) exercise register_merge. Shared fixtures 3300–3725.
registry.rs 4182: 1–1541 prod, rest tests.

- E1 perf: register.rs:1441-1449 membership_by_handle = linear scan over ALL memberships; called on every consumer
  read/write via service consumer/projection.rs:157 admit_membership_subject (projection.rs:205/474/542, grants.rs:216/335/601,
  claims.rs:452/606). Fix: derived (application, handle)->MembershipId index, serde(skip), rebuilt in restore.
- E2 calc-correctness/security: register.rs:84, 3183-3186 event log capped at 16,384, oldest dropped; begin_recovery
  (register_recovery.rs:158-171) finds compromise recorder from log `.find(after=="compromised").unwrap_or_default()` ->
  after trim, conflict list empty (separation of duties lost); departure_login (register_subject.rs:331-334) requires
  retained "departure-fence" event -> after trim can never close departure. Doc at register.rs:1037-1041 false.
  Fix: facts in state (new #[serde(default)] fields): compromise_recorded_by; binding revocation cause. Removes E11.
- E3 perf unauth: register_recovery.rs:359-371, 493-499 scan all recovery code sets per attempt (called persistence/subject.rs:234, :700).
  Fix: derived lookup->MembershipId index.
- E4 perf: missing derived indexes: register.rs:2737 live_bindings_of; 2806-2835 open_membership; 3068-3091 fence_event_budget;
  3113-3144 preflight_compromise; 2978/3003 fence_subject; register_subject.rs:321,:728,:756,:944; register_recovery.rs:112,182,296,612;
  register_merge.rs:145. Fix: one private RegisterIndexes (subject->memberships, membership->bindings, handle->membership, lookup->set),
  rebuilt in restore, updated only in open_membership/attach_binding/transition_binding/apply_single_membership_transition. Covers E1,E3,E4.
- E5 perf: register.rs:878-886 transact clones whole aggregate (plus service Arc::make_mut first-touch clone, service.rs:350-361);
  register_invitations.rs:52 doesn't need it. Fix: preflight-then-mutate or undo log.
- E6 perf: register.rs:3183-3186 Vec drain(0..overflow) per append. Fix VecDeque (same JSON) or fix E2.
- E7 hidden: tenancy credential.rs:77 MAX_LEDGER_APPLICATIONS=4096 vs registry.rs:69-76 MAX_APPLICATIONS/TOMBSTONES/ATTEMPTS=50_000;
  tombstoned apps keep ledger entries (registry.rs:1185), attempts never pruned (1514). Real lifetime limit 4096 registrations.
- E8 hidden: reactivation predicate x3: lifecycle.rs:319-321, registry.rs:604-608, registry_validation.rs:80-84.
- E9 hidden: person/session admission predicate x5: register.rs:1624-1635, 1927-1938; register_recovery.rs:144-152; register_subject.rs:27-34, 206-223.
- E10 surplus: register_subject.rs:164-242 subject_capability (test-only callers); register.rs:1603-1751 bind_existing_person + variant :116
  (both public entry points refuse it 1472-1482, 1513-1518; reachable only through test harness bypass 3549-3553). Tests pinned (T4).
- E11 hidden: logic keyed on journal string literals ("departure-fence" register.rs:2343,2365 vs register_subject.rs:333; "compromised").
- E12 hidden: restore checks less than commands maintain: register.rs:564-615, 402-414; events order/uniqueness/len not checked;
  splits set vs merges[*].split_repaired_by never compared (register_merge.rs:398, 602-604).
- E13 hidden: registry.rs:1525-1535 vs 1033-1041 nine-field is-empty list twice.
- E14 hidden: snapshot signer/verifier/canonical_message/hex duplicated: identity/snapshot.rs:1-155, tenancy/snapshot.rs:55-220,
  service/state_binding.rs:129; hex_nibble in 4 more crates. Signed bytes frozen — reproduce exactly.
- E15 perf (frozen): seal signs hex copy of whole snapshot (identity/snapshot.rs:116-122, tenancy/snapshot.rs:181-187). Needs new format version. NOT in scope w/o owner decision.
- E16 calc-completeness: registry.rs:881-886 `_ => ResolutionOutcome::Suspended` for Proposed/InReview/Decommissioning.
- E17 special: invitation.rs:19 MAX_OUTSTANDING_INVITATIONS global not per tenant; expired purged only on issue. (behaviour change)
- E18 special(time): lifecycle.rs:526-533 same-second transitions refused. (behaviour change; med)
- E19 comments stale: register.rs:78-84 (doc on wrong item), 1037-1038, 8-9, 63-64; credential.rs:141-143; registry.rs:41-42; history narration
  register.rs:619-622, 2570-2575, 2798-2805, 3043-3049; registry.rs:193-195, 756, 824; register_merge.rs:1-5; registry_validation.rs:3.
- E20 surplus: register.rs:2817-2822 second u64::MAX check after checked_advance.
- E21 needless: register.rs fuses merge types (186-283), restore view (375-852), tests. Move types to register_merge.rs, restore to register/restore.rs, split tests per sibling w/ shared test_support.
- E22 perf minor: registry.rs:914-916, 1482-1487 seal re-runs reactivation chronology.
- E23 hidden low: `|`-joined map keys rely on identifier grammar excluding `|` (register.rs:3204; domain.rs:547-566,751; provider_route.rs:256). Add test in ratahq-identifiers.
- E24 special low: register.rs:2370-2374 unreachable `_ =>` arm.

Tests: T1 the_event_log_is_gapless_monotonic_and_deterministic (register.rs:5436) PINNED scripts/readiness/identity_lifecycle.sh; no test of trim.
T2 each_lifecycle_state_resolves_to_its_own_outcome (registry.rs:2168) free, covers 3 of 7 states.
T3 duplicate pairs registry.rs 2708/3601, 2834/3619, 2767/3678, 2801/3706; probes PINNED by scripts/falsify_guards.py; non-probe free (but non-probe checks exact variant = stronger).
T4 binding_an_existing_person_in_a_second_application_creates_a_second_membership (register.rs:3823) PINNED identity_lifecycle.sh.
T5 12 identity tests drive subject_capability (test-only path).

Fine: state machine tables single; counters checked_advance; BTreeMap everywhere (no HashMap); tenancy transition preflights.

## Slice F1 — service core + consumer workflows (condensed; tree c70cb53). IDs prefixed S to avoid clash with F2.

- S1 perf (= C1/C2): every consumer write deep-clones, reserialises, rehashes whole client authority. observe_service_time ~30 sites (claims.rs:448, 519 …);
  client_auth.rs:1436-1442 clock high-water sealed; 521-537 chain head; service.rs:350-361 backup Arc before make_mut (always clones); 2170-2177 full JSON write +
  byte compare; 2160, 2168, 2194 clones of untouched checkpoint Vec<u8>; state_binding.rs:39-42; persistence.rs:3663 to_bytes().
  Fix: move clock + chain head (+ pending_records) into a tiny separately-bound component (format change, now allowed); cache per-component digest + encoded
  string in checkpoint; Arc<[u8]>.
- S2 perf: single writer mutex holds prepare + pre-reads + staging + history probe + commit (api consumer.rs:532; persistence.rs:3242-3306, 3317-3407, 3688,
  3755-3769, 3696-3711). History probe exists only because store duplicate event id is reported like a fence conflict and poisons (comment 3749-3754).
  Fix: prepare outside lock w/ O(1) recheck; store returns typed non-poisoning duplicate-identity refusal; drop probe.
- S3 scale ceiling: token/replay capacity global, divided across never-removed clients: client_auth.rs:1418-1434 client_share; 1477-1487, 1579-1589, 1622-1632;
  registration.rs:435-447; api bootstrap.rs:365-366 max_tokens 1_024; client_auth.rs:770-775; restore 2323-2331. 1,024 clients lifetime; ~1.7 token exchanges/s.
  (Removed in R8 phase 6: `max_tokens`, `client_share` and `MAX_RETAINED_TOKENS` are gone; only per-client bounds remain.)
  Fix: tokens + jti replay out of sealed authority into store table w/ TTL index; drop disabled from eligible set.
- S4 scale ceiling: owner-grant consent revisions never pruned (owner_grants.rs:80-85, 284-312, 606-611; snapshot_capacity.rs:28, 37, 44): ~3,700 subjects/app ever.
  Fix: owner grants + revisions into store rows keyed by membership w/ CAS in commit txn.
- S5 calc-correctness: subject self-view counts drop finalized claims: subject_actions.rs:571-576 vs claims.rs:315-318 (Active|Final => Active). Counts over first 200 rows only.
  Fix: one eligibility mapping (projection_fields().state); counts from store or flagged page-local.
- S6 calc-completeness: lifecycle transition table via 3 guards + fall-through (claims.rs:1207-1276; comment 1251-1253 wrong). Disputed can move to
  Withdrawn/Corrected/Revoked/Expired/Superseded; supersession never checks target state; occurred_at never validated; lifecycle events skip membership admission
  (claims admit at 451, 606). Fix: one exhaustive match (state, finalized, kind), no `_`.
- S7 hidden: idempotency fingerprint policy per workflow: claims.rs:609, 1279; grants.rs:467-473 vs 500, 537, 570; registration.rs:742, 789 + replay_fingerprint;
  onboarding.rs:780, 819; proposals.rs:368; adjudication.rs:361; provider_routes.rs:236; subject_invitations.rs:189, 246; persistence.rs:3531-3534 prefix test.
  Fix: trait fn semantic_fingerprint(&self) per command excluding transport fields.
- S8 needless: ~30 commit fns repeat skeleton; three identical fn prepared<C> (adjudication.rs:354, proposals.rs:361, provider_routes.rs:229); order of
  check/validate/authorize differs (claims.rs:589-607 authorizes first; 629-631 + registration.rs:695-737 validate first -> 422 before 401).
  Fix: PreparedConsumerOperation::new + generic apply in operation.rs with one order: authenticate, validate, fingerprint.
- S9 hidden: store_view fills placeholders staging overwrites (operation.rs:172-173 vs service.rs:978-982, 1051-1055).
- S10 error collapse: ClientAuthError::InvalidOperation catch-all (49 uses client_auth.rs, 29 owner_grants.rs); client_auth.rs:1117 TokenCapacity for proposal capacity;
  proposals.rs:628; grants.rs:635-638 `_ =>`. Fix: own error enum for owner grants; split InvalidOperation into input / capacity / invariant.
- S11 hidden: ServiceError::StartRefused doubles as runtime invariant error (operation.rs:56, 243, 249; registration.rs:255, 381, 453, 461, 484, 502, 670, 779;
  service.rs:420, 438). Fix: ServiceError::Invariant{detail}.
- S12 copied values: client-{app} (registration.rs:421, history.rs:167); environment parsing (access.rs:112-123, registration.rs:464-475); pseudo-subject
  AuthorizedWorkload literal (subject_actions.rs:232-241, subject_invitations.rs:231-240); "passport:owner-presentation-grant/v1" x4 grants.rs; "atomic-operation" x4;
  ClientAuthState version 12 at client_auth.rs:408, 599.
- S13 needless: operator principal travels in commands (registration.rs:111-121; persistence.rs:2960, 3015–3200 x10; archive placeholder registration.rs:268, 348, 636
  filled at persistence.rs:3793-3794). Fix: service reads it from own state.
- S14 surplus: test-only public seams in ClientAuthAuthority (client_auth.rs:1559, 1609, 1675, 1736, 589, 614) force duplicate housekeeping: 4 tokens.retain, 2 replay.retain,
  3 token scans, 3 SHA per authorize. revoke_token never called in production.
- S15 surplus (low-med): reference stage_command (service.rs:946-995) used in prod only when reseal differs.
- S16 surplus: test-only wrappers onboarding.rs:473-560 (singular forms); RataHqService duplicates five ReadCore methods service.rs:265-300 vs 1978-2052, 2222.
- S17 special: ignored field-name params validate_text(_field…) claims.rs:840; validate_owner_grant_field grants.rs:644.
- S18 hidden: onboarding package coherence rules x3 (onboarding.rs:414-428, 119-143, 591-629); :147 unwrap_or_default on serialization.
- S19 special: history.rs:103-117 missing registration silently files under caller scope.
- S20 needless: service.rs:928 imports consumer::route_refusal; O(clients) scans (service.rs:916-923; client_auth.rs:675, 659); owner_grants.rs:425 scans all grants.
- S21 noisy neighbour: one global 4 MiB budget (snapshot_capacity.rs:13; service.rs:1523-1532; persistence.rs:3580-3587).
- S22 hidden: as_str tables repeat serde renames (claims.rs:84-95, 275-288) w/o parity test.
- S23 perf minor: service.rs:2171 Vec::new() w/o capacity.
- S24 special: access.rs:79-81 authorization change reported as DurableStateUnreadable.
Comments restating: service.rs:30-33, 277, 282, 2029, 2222, 287-300 = 2039-2046, 265-275 = 1978-1986; owner_grants.rs:129, 135-136; client_auth.rs:1180; subject_actions.rs:182.
Stale: claims.rs:1251-1253; client_auth.rs:2111-2112 (doc on wrong fn), 2833-2834, 1591-1592; lib.rs:94-99; error.rs:15-17.

Tests: T1 operation_generation_identity_is_semantic_and_scope_bound claims.rs:1386 (first half cannot fail); T2 registration_timestamp_replay_uses_typed_field_order :1360;
T3 remediation_sec_risk_03_unpadded_base64url_matches_client_engine client_auth.rs:2613; T4 idempotency_key_profile_has_exact_shared_boundaries,
consumer_identifier_profile_is_exact_at_128_bytes client_auth.rs:2779, 2801 (dups of contract tests); T5 service.rs:1687, 1723 exercise reference stage_command only;
T6 remediation_persist_10_foreign_state_binding_key_refuses_decode service.rs:1839 (byte layout); T7 retention_policy_refuses_unbounded_token_cardinality client_auth.rs:2825;
T8 missing: no test enumerates lifecycle (state x event); T9 missing: self_view finalized + truncation; T10 fixture copies. All pins evidence-only (historical).
Fine: BTreeMap; assertion verification strict; write_path_profile earns place.

## Slice F2 — ratahq-api (reviewer report, condensed; tree c70cb53)

- F2-1 hidden: consumer.rs:1404,1428,1464,1557,1624,… 23x `let _admission = admission;`; subject.rs:450,659,690,708,737,792,818,887,920,949,969,997,
  1036,1063,1097,1144,1184 (17 run_mutation calls with no Admission) -> permits released on disconnect. Fix: run_mutation takes Admission; one generic
  write(state, admission, token, command, PersistedService::method) helper.
- F2-2 perf (= C20): subject.rs:786-804, 943-959, 963-979 GETs go through run_mutation (global writer lock). Fix: ReadAuthority + store-level touch.
- F2-3 calc-completeness: POST /history never applies contract grammar: consumer.rs:2341-2371, dto.rs:31-48; store service.rs:865-894; contract lib.rs:120-190.
  `"state": ""` accepted though schema minLength 1. Bounds copied: MAX_HISTORY_LIMIT vs MAX_BUSINESS_HISTORY_PAGE (200); MAX_HISTORY_TEXT_BYTES vs
  MAX_STORE_KEY_BYTES (512). Filter shape x4: BusinessHistoryRequest, ManagementHistoryQuery (consumer.rs:955), HistoryFilters (:1000), HistoryFilterBinding (:990).
  Fix: one typed history filter in ratahq-contract validating on decode. HistoryFilterBinding field names/order feed cursor MAC.
- F2-4 hidden: ClientAuthError::code() (client_auth.rs:1806-1850) mixes private and public codes; API uses reason.code() for 9 variants;
  owner-grant capacity/revision mapping x3 (consumer.rs:2816-2825, grants.rs:627-634, code()); map_token_error OwnerGrantCapacity->422 but OwnerGrantStale->401.
  Fix: one public_problem() table keyed by variant.
- F2-5 hidden: dto.rs:739-771 + service claims.rs:929: "not derived at echo time" literal in both; DTO sets domain defaults. Fix: service constructor
  UnstampedTypedClaim::from_platform_wire + const.
- F2-6 hidden: consumer.rs:2629-2637 reimplements contract valid_operation_id (contract lib.rs:47).
- F2-7 hidden: grant-id grammar borrowed from idempotency key (extract.rs:69, consumer.rs:1577-1581); query param unchecked (dto.rs:923).
- F2-8 perf: main.rs:782-785 `app.clone().layer(Extension(PeerAddress))` per connection re-layers ~75 routes per request (keep-alive off).
  Fix: map_request wrapper / per-connection service wrapper inserting extension.
- F2-9 perf: error.rs:97-107 -> security.rs:139-158 -> telemetry.rs:412-433: problem JSON encoded, decoded, re-encoded, decoded again; harden_headers strips
  Content-Length from every response (security.rs:220). Fix: typed problem extension.
- F2-10 perf: telemetry.rs:198-218, 81-94, 364-410 global Mutex 1-3x per request, to_owned allocs, sync stderr write on worker.
- F2-11 special (sleeps): main.rs:473-485 poison monitor polls 50ms though Mutations::terminated() Notify exists; PersistenceHealth bare AtomicU8
  (service persistence.rs:2120); :813-821 wait_for_database_health polls 100x50ms. Legit: :436, :492, :770. Tests :917, :950.
- F2-12 hidden: main.rs:327-337 parses free-text StartRefused.detail (service.rs:1605). Fix: typed ServiceError::UnsupportedSealedFormat.
- F2-13 hidden: startup sequence x3: main.rs:309-348, seed.rs:139-163, operator.rs:184-225; timeout constants x3; roster signing x2 seed.rs:183-231 vs operator.rs:703-740.
- F2-14 hidden: main.rs:53 USAGE omits `membership invite`; parse_mode duplicates operator::parse; third CLI w/o typed command table.
- F2-15 hidden: limits copied: 1 MiB (runtime_config.rs:39,525; consumer.rs:207,652); token audience path (bootstrap.rs:311, runtime_config.rs:423 vs router);
  MAX_IN_FLIGHT_REQUESTS/2 (consumer.rs:357,358,561; comment :1252).
- F2-16 hidden: registration status filter vocab: consumer.rs:2570-2575 vs service registration.rs:860-871 (`_ => false`). Fix typed enum.
- F2-17 needless: operator_principal: String on command structs set to String::new() by API (dto.rs:225,257,378,406,439,467,481,495,509; proposals.rs:99-110).
- F2-18 surplus: consumer.rs:1344-1350 unreachable 401 check on client_assertion_type (dto.rs:122-124 refuses first; client_auth.rs:1993 third).
- F2-19 special: subject.rs:811-816 dup of session_and_csrf :836; bare bounds :499, :989, :1128; :734 unwrap_or_default.
- F2-20 hidden: {"result":…} envelope assembled 3 ways (dto.rs:1114-1121, consumer.rs:2229-2239, subject.rs:1013,1046,1073,1107-1112,1159,1193).
- F2-21 surplus: prepare->fetch->finalize skeleton 9x (consumer.rs:1729,1762,1779,1796,2348,2451,2485,2516,2638); request types outside dto.rs.
- F2-22 hidden: peer.rs vs shell client_ip.rs + rate_limit.rs deliberate copy, diverged.
- F2-23 surplus: runtime_config.rs:551-683 string-matched labels (4 dead labels); hex inconsistent; hex.rs reimplements `hex` crate; 6 more encode_hex copies.
- F2-24 special: seed.rs:253 `let _ = update_bootstrap_summary_file`; :321-322, 292-298, 115-117, 199-200 unwrap_or_default on receipt fields; Value-typed receipts.
- F2-25 calc-completeness: operator.rs:839 `_ => Ok(())`; :575-607 mirror of served validate_shape.
- F2-26 = E3.
- F2-27 surplus: consumer.rs:613-638 hand-written Clone over 19 fields per request; :2377-2383, 2410-2416 inline is_terminal(); 523-527/557-561.
- F2-28 surplus/correctness: bounded readers runtime_config.rs:600, operator.rs:152, seed.rs:91, :394 (seed: size check then fs::read = TOCTOU); "now" helper x5.
- F2-29 hidden low: bootstrap.rs:472-473 hard-codes expected_participation_epoch: 1.
Comments: restating subject.rs:53,75,48; seed.rs:32; extract.rs:201; telemetry.rs:36,353,358; error.rs:59; operator.rs:173; dto.rs:411; banners operator.rs:283-285,
571-573, 659-661, 748-750. Stale: dto.rs:935; mutation_tests.rs:416; consumer.rs:4; consumer.rs:1252; dto.rs:78,87,94.

Tests:
T1 remediation_sec_05_holding_work_lock_does_not_fail_readiness main.rs:858 cannot fail; free
T2 remediation_sec_05_probe_does_not_block_behind_slow_work main.rs:912; free
T3 five byte-identical tests in tests/consumer_api.rs and tests/consumer_boundary_http.rs: retired_pair_count_routes_are_not_supported,
   malformed_and_oversized_requests_refuse_before_domain_work, problem_security_and_credential_redaction_are_stable,
   consequential_requests_use_bounded_idempotency_header, public_identifier_profile_matches_domain_at_exact_boundaries. consumer_api copies PINNED; boundary_http copies free -> delete.
T4 every_client_auth_error_has_an_exact_safe_consumer_mapping consumer.rs:3048 misses OwnerGrantCapacity, OwnerGrantStale. PINNED -> add variants.
T5 reachable_service_error_groups_have_exact_registered_mappings :3149 misses 4 variants. PINNED -> add.
T6 remediation_sec_04_* remediation.rs:52 blind 200ms. free -> event wait.
T7 small_write_class_sheds_fast_and_absorbs_within_capacity mutation_tests.rs:460 fixed 5s sleep.
T8 well_formed_bearer_token_is_extracted_opaquely auth.rs:88 tautology.
T9 histogram_is_cumulative telemetry.rs:476.
T10 world-builder fixture copied into 7 files: tests/{consumer_api,consumer_boundary_http,identity_adjudication_http,identity_proposals_http,
   identity_proposals_postgres,identity_provider_routes_http}.rs + src/test_support.rs.

## Slice G — shell / consumer-client / contract / telemetry / elixir (condensed; tree c70cb53)

- G1 calc-correctness (contract violation): shell config.rs:654-668 idempotency key UUIDv4-shaped = 122 random bits; contract README:14 requires >=128.
  Used by wire.rs:55. Client has separate random_id lib.rs:318. Fix: one exported generator (16 CSPRNG bytes hex), delete shell copy.
- G2 hidden/correctness: shell error.rs:103-110 `_ =>` maps local-input client errors (InvalidRegistrationStatusRequest, InvalidClientId, InvalidCredential,
  PreparedOnboardingMismatch) to 502. Shell pre-validation copies: join.rs:151-160 vs client lib.rs:1092-1120; consumer.rs:117-139; operator.rs:607.
  Fix: exhaustive match; delete pre-validation copies.
- G3 special/hidden: three near-identical rate-limit middlewares app.rs:709-803; Retry-After literals error.rs:181-191 separate from rates (session.rs:33-34,
  join.rs:29-34); login 429 operator.rs:992-998 says 1s, bucket refills 1/60s. Shell emits codes not in problem-types.json (operation-capacity-exhausted,
  status-capacity-exhausted). Fix: RateLimiter::check -> Result<(), Duration>; one middleware.
- G4 needless: operator.rs 13 handlers (:380-973) hand-copied skeleton; capacity literal x14 though wire::capacity_problem exists; dead
  `management_client() else role_disabled` x11, `sample() else` (:234, 276, 308); identity.rs:173-244 has private read/write helpers. Fix: move helpers to wire.rs.
- G5 hidden: Content-Type enforcement differs: wire::parse_json vs raw from_slice at join.rs:79, operator.rs:492, 615, 898, 1000, identity.rs:156.
- G6 hidden: shell telemetry.rs:15-71 == api telemetry.rs:63-104 (log, bound_value); console.rs:34, 1206-1283 hard-code API metric names/buckets
  (api telemetry.rs:36); console.rs:558 slow alert silently ok if bucket missing. Fix: move to ratahq-telemetry; "unknown" when bucket missing.
- G7 hidden: shell serve.rs:72-171 vs api main.rs:745-805 same bounded accept loop.
- G8 hidden: shell identity.rs:46-63 copies service consumer/adjudication.rs:313-331 (id_tokens, case_embeds_subject); identity.rs:89-95 reimplements
  valid_operation_id; identity.rs:584-590 vs consumer-client identity.rs:111.
- G9 hidden: history filter grammar x3: contract lib.rs:120+; client lib.rs:1013-1090; shell consumer.rs:366-395. (= F2-3). Fix: contract-owned typed HistoryFilter.
- G10 needless: shell config split: app.rs:99-227 (4 chained constructors), config.rs:295-297, app.rs:136 dup config.rs:189, app.rs:142-173, 326-335 dup config.rs:287-293.
- G11 surplus: dead gates consumer.rs:141-151 + 8 calls, join.rs:66, 134, 178; is_console_poll "/" "/workbench" app.rs:933-934.
- G12 hidden: route facts outside router app.rs:929-940, 969-976; 12 near-identical static handlers :574-679.
- G13 hidden JS copies: journey rail app.js:99-186, operator.js:168-268, consumer.js:146-246; renderResult consumer.js:275, join.js:89; date helpers app.js:480-510,
  consumer.js:548-566; IDENT regex consumer.js:12,334, join.js:13,138; idempotency regex app.js:84, consumer.js:13, operator.js:2299, 2399; copy/download
  app.js:615-647, consumer.js:945-987; JWS signing consumer.js:350-363, join.js:701-721; operator.js:443 randomKey dup crypto.js (operator.html doesn't load crypto.js).
- G14 special: client sends Idempotency-Key on read POSTs (lib.rs:946-952, assertion.rs:161-169; workload.rs:166-176, assertion.rs:117-140).
- G15 needless: consumer-client lib.rs 3966 lines: prod 1–1335, tests 1336–3966. Split: credential.rs, onboarding.rs, transport.rs, validate.rs; URL building
  still inline in management.rs (8 sites), identity.rs, workload.rs:85-205.
- G16 perf low: prepared_onboarding cache unbounded lib.rs:613, management.rs:31, 52-74.
- G17 hidden: bounded readers lib.rs:1291-1303, console.rs:1025-1040, oidc.rs:98-116; bounded file reads lib.rs:281, config.rs:449-456, 521-528; owner-only mode
  lib.rs:303-311, config.rs:436-448; cookie parse session.rs:212-230, oidc.rs:184-202.
- G18 surplus: pass-through wrappers config.rs:670-678; consumer.rs:112; lib.rs:1209; redundant map_err lib.rs:393, 948, assertion.rs:166, management.rs:45;
  demo.rs:17 re-export; consumer.rs:127-139.
- G19 comments stale: config.rs:654; error.rs:180-184; workload.rs:183; config.rs:560 (#[allow(too_many_arguments)] on 2-arg fn); lib.rs:568-571; lib.rs:122-124; config.rs:296-297.
- G20 low: passport sources not grammar-checked locally lib.rs:592-598.
- G21 low: telemetry Samples exported only under flag; observe signature differs by flag (enabled.rs:301-315).

Tests:
T1 isolated-child tests (shell app.rs:1582, 1655; client lib.rs:1469, 1668): return immediately w/o env var; parent re-runs them. Fix: harness=false self-reexec binary. free.
T2 constant_time_compare_is_exact config.rs:847 + remediation_sec_risk_03_operator_token_compare_is_exact_equality :860 PINNED keep.
T3 operation_id_validation_matches_consumer_grammar config.rs:824; remediation_sec_risk_03_idempotency_grammar_matches_service_profile :874 (via wrappers) free
T4 idempotency_grammar_accepts_generated_keys config.rs:835 (can't catch G1) free
T5 shutdown_lets_in_flight_requests_finish serve.rs:349; T6 a_connection_idle_past_the_browser_reuse_window_is_still_served serve.rs:409 (10.5s wall)
T7 local_input_errors_map_to_closed_codes, transport_faults_are_502_without_new_codes error.rs:283, 318 subsets
T8 states_are_unique oidc.rs:906
T9 serve_until fixture lib.rs:3204-3236 ignores handler panics
T10 tests/operator_console.rs:861 sleep(2100) mirrors SAMPLE_TTL; :1804
Fine: test-idp dev-dep only; telemetry disabled is true no-op; shell limiters/sessions bounded.

## Slice H — test estate + pin map (condensed; tree c70cb53)

## LIVE pins (run by verify.sh / CI .github/workflows/verification.yml)
- P1 scripts/production-consumer/audit-contract.sh: every name in a CHECK:/SUCCESSOR: line of gates/production-consumer-v1/*.md must exist as `fn name`; for `test`
  targets in that exact engine/<pkg>/tests/<target>.rs; lib/bin anywhere under src/. Reverse pin: retired names must be absent. Print:
  rg -o --no-filename "run-named-test\.sh\s+[A-Za-z0-9_-]+\s+(?:(?:test|bin)\s+[A-Za-z0-9_-]+|lib)\s+[A-Za-z0-9_:]+" gates/production-consumer-v1 | sort -u   (41 entries)
- P2 process-journey.sh journey mode: 4 process_* tests by name in ratahq-api --test production_consumer_process; source grep on that file.
- P3 postgres-gate.sh: postgres_semantics twice (normal + --cfg ratahq_test_projection_parity); requires service_snapshot_is_the_only_revision_authority,
  atomic_service_operation_is_concurrent_partitioned_and_restart_durable, concurrent_service_snapshot_writers_leave_exactly_one_winner,
  fresh_projection_path_matches_reference_without_general_update; parity adds fresh_projection_guard_detects_counts_members_and_journal_drift;
  identity_proposals_postgres::a_pending_identity_proposal_persists_in_postgres_across_restart. Refuses skip notice, 0 passed, ignored, filtered out.
- P4 check-observability.sh: telemetry::tests::{middleware_labels_by_route_template_not_path_value, unregistered_problem_codes_collapse_to_one_label},
  bin tests::{clock_step_stops_the_process_before_server_completion, clock_monitor_rebaselines_and_ignores_slew}, consumer-client tests::local_input_refusals_name_the_input_not_the_credential.
- P5 check-config.sh:83-88 content pin: strings https://api.ratahq.test/path, ?query=1, #fragment in production_consumer_process.rs or process_support/.
- P6 check_contextual_passport_v2_phase5.py --all: cargo test -p ratahq-service --lib requires 12 names (BASELINE_TESTS, FREEZE_TESTS, BUDGET_TESTS, PHASE4_REPAIR_TEST at
  phase5.py:22-41); then phase4.check_workspace -> workspace-gate.sh requires 18 REQUIRED_WORKSPACE_TESTS (phase4.py:65-84), zero ignored. Source greps:
  ContextualOrientation, verify_derivation_governor_artifact, current_vote.
- P7 workspace-gate.sh: cargo test --workspace --all-targets --all-features -- --nocapture --test-threads=1; refuses `skipped:|database.*unavailable|N ignored;`;
  6 names process-journey.sh:234-241.
- P8 scripts/readiness/verification_layered.sh: readiness-evidence/verification-layered-test-evidence/requirement-test-map.md: 212 live names must exist as `fn name(`
  ANYWHERE under engine/*/src, engine/*/tests, experiments (no file binding); retired absent; >= 200 names. Print:
  sed '/^## 22\. Retired test names/q' readiness-evidence/verification-layered-test-evidence/requirement-test-map.md | grep -v '^#' | grep -oE '`[a-z][a-z0-9_]*_[a-z0-9_]*`' | tr -d '`' | sort -u
  Files with most map-pinned names: engine admission.rs 23, cli tests/commands.rs 21, pipeline.rs 14, revocation.rs 10, postgres_semantics.rs 7, attribution.rs 7,
  roster.rs 6, cli lib.rs 6, store-postgres tests.rs 5, memory.rs 4.
- P9 scripts/readiness/identity_lifecycle.sh: ~80 names must exist in ratahq-identity/src (lines 51-178) + count pin >= 40 `#[test]`.
- P10 scripts/check_coverage.sh: cargo llvm-cov --workspace --lib --fail-under-lines 80.
- P11 test_all_gates.sh: oracle-crate tests only.
## Historical-only (not executed): phase3 lists, phase4 SERVICE_TESTS (28) (only via --all/--regression), audit/2026-09-05/check_regression.py + remediation_ prefix,
  process-journey contribution mode, gates/* CHECK lines except P1, falsify_guards.py (opt-in; ~18 probe_* names + mutation anchors in registry.rs, persistence.rs, memory.rs),
  scripts/development/rehearse-version-compatibility.sh:119,141 (generate_synthetic_version_compatibility_fixture).
## Counts/hashes: no exact test count or test-file hash pinned live. Thresholds: P9 >=40, P8 >=200, P6 >=18 passed, P10 80%.
  check_security_primitives.py:29 exempts /tests/ and files named exactly test_support.rs / test_fixtures.rs.

## Findings
- H1 perf: CI runs full workspace suite twice (verification.yml:201 phase5 --all; verification_layered.sh:44-51) + overlapping subsets. Fix: run once, share output.
- H2 perf: --test-threads=1 for whole workspace (process-journey.sh:229, run-named-test.sh:45); only process tests (JOURNEY_LOCK) + postgres_semantics need it.
- H3 test: postgres_semantics skip path (`let Some(harness) = harness().await else { return; }`) 17 tests at :1240, 5459, 5548, 5583, 5654, 5703, 5752, 5811, 5889, 5930,
  5962, 6017, 6052, 6283, 6312, 6341, 7873 + remediation_persist_06.rs:61-63, 96-103. RATAHQ_REQUIRE_POSTGRES exported but never read. Fix: required_harness everywhere;
  delete SKIP_NOTICE, 3 gate greps (postgres-gate.sh:120, phase4.py:175, process-journey.sh:231), exports.
- H4 test dup: consumer_boundary_http.rs:490, 597, 680, 756, 843, 906 vs consumer_api.rs:473, 537, 620, 696, 783, 864; contribution_contract.rs:3-4 includes
  consumer_boundary_http.rs as `support` (runs all 15 again). Fix: remove 6 http copies (free); shared fixture to tests/support/http.rs.
- H5 hidden: genesis/config/authority/assertion fixtures copied ~14x (fn plan/genesis_plan in 15 files; ServiceConfig literal in 13). Fix: dev-only `test-support`
  feature on ratahq-service (add to check_release_features.py FORBIDDEN); use URL_SAFE_NO_PAD.
- H6 test dup: memory vs postgres parity copies (rosters_replace_and_journal 1052/1240; immutable_records… 1073/5889; service_snapshots_replace_whole_and_journal 2055/5459;
  journal_pages_by_sequence 2261/6017; operation_purge… 3068/5101; expired_operation_key… 3234/6081; journal_head… 3331/6283; contribution_projection_pages… 916/4175).
  Fix: move into conformance; thin wrappers keep pinned names.
- H7 test dup: remediation_persist_06_validator_shape_table x4 (+fallback). Keep store lib.rs:491 + memory.rs:3913; remove memory.rs:3908, store-postgres tests.rs:166,
  remediation_persist_06.rs:83, :88. free.
- H8 test dup: registry_persistence genesis cases repeat genesis_bootstrap: remove a_restart_does_not_reopen_genesis_over_committed_state, genesis_is_open_on_empty_durable_state;
  merge genesis_is_exactly_idempotent_and_refuses_a_second_attempt's unique assertion into committed_genesis_is_irreversible_across_restart.
- H9 hidden: three fault-injecting stores (genesis_bootstrap.rs:210, common/registry_persistence_fixture.rs:202, consumer_restart_replay.rs:74). One FaultStore.
- H10 test copy: identity_proposals_postgres.rs first 600 lines = identity_proposals_http.rs. #[path] shared module.
- H11 test internals: global MEMBER_HANDLE OnceLock (consumer_service_journey.rs:1612-1656, consumer_restart_replay.rs:898-905, contribution_contract.rs:19, 49).
- H12 test internals: consumer_restart_replay.rs:3412, 3430, 3440 exact wake/sample counts.
- H13 test internals: operator_identity.rs:822 slices operator.js source text.
- H14 flaky: operator_console.rs:861, 1803; postgres_semantics.rs:2741-2776 pg_sleep(16); :7809; genesis_bootstrap.rs:689-698 unbounded loop.
- H15 = G T1 isolated child helpers.
- H16 hidden: gate regexes scan all output incl. child logs.
- H17 perf: parity mode reruns whole PG suite (postgres-gate.sh:100-114). Fix: dedicated tests/postgres_projection_parity.rs target.
- H18 hidden: pinned names listed twice (process-journey.sh:234-241 ⊂ phase4.py:65-84).
- H19 weak pin: map pins match names not locations; identity_lifecycle counts only #[test].
- H20 hidden: shell mock upstreams emit non-contract problem bodies (integration.rs:67, operator_console.rs:182, 256, 327, operator_identity.rs:81).
- H21 test internals: consumer_service_journey.rs:1650 journey_cursor copies cursor encoding.
- H22 near-dup: remediation_persist_07.rs:77 into :40.
- H23 Elixir: ratahq_consumer_test.exs:128 signs with :crypto.sign directly.
- H24 slow: postgres_semantics; process tests; consumer_restart_replay.rs:3093 (402 commits); consumer_service_journey.rs:3932, 4045.
Fine/keep: consumer_boundary_contextual_passport independent oracle; cross-language signing tests; process_support readiness polls.

