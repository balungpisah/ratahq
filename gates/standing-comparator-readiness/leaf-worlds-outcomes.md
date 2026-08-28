# Standing honest-world and outcome gates

- [x] W1: Canonical world specifications validate seed, population, cohort, topology, missingness, observation and outcome parameters exactly.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test experiment_world_contract validation
  EXPECT: /test result: ok/
  EVIDENCE: `validation_accepts_exact_specs_and_rejects_bounds_and_noncanonical_seed` passes. `WorldSpec::validate` pins the v1 schema, canonical 64-lowercase-hex seed, the O(N²)-safe `MAX_POPULATION_SIZE=512` cap (including cap+1 rejection), exact positive-truth/positive-utility counts, symmetric per-class utility flips bounded by both truth classes, family/cohort bounds, loop-free topology capacity, and exact visible/correct/missing count relationships. Artifact validation rejects overlapping cohorts, label tampering and inconsistent outcome specifications.

- [x] W2: Latent proposition truth and utility labels are constructed before and independently from observed evidence and graph topology.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test experiment_world_contract no_leakage
  EXPECT: /test result: ok/
  EVIDENCE: `no_leakage_topology_and_cohorts_do_not_change_with_truth_assignment` passes. `generate_world` selects proposition truth first, then separately selects exact positive-to-negative and negative-to-positive utility flips from their truth classes using a matched split-isolated domain. Truth-blind cohort/topology functions run next, then the sole truth-reading observation channel, and evaluator rows join last; changing all latent assignments leaves topology/cohorts byte-equal while observations change. Tests prove exact utility cardinality and `2 * flips` truth/outcome disagreement.

- [x] W3: Deterministic matched pairs cover honest independent, sparse/newcomer, marginalized-cohort, legitimate-team and reciprocal-ring families.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test experiment_world_contract families
  EXPECT: /test result: ok/
  EVIDENCE: `families_cover_every_preregistered_family_and_matched_dense_pair` passes all five `WorldFamily` variants with exact truth/utility cardinalities, exact symmetric truth/outcome disagreement, topology/evidence cardinalities and unique dependencies. Sparse newcomers each have exactly one anchor-reachable edge before background edges. The legitimate-team/reciprocal-ring pair has identical anchors, dense subject membership, proposition/utility labels and matched-ranked background edges; only the intended dense structural selection differs.

- [x] W4: Observation channels preserve missingness and uncertainty instead of converting missing/adverse evidence into positive walk mass.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test experiment_world_contract missingness
  EXPECT: /test result: ok/
  EVIDENCE: `missingness_remains_explicit_and_never_becomes_evidence_mass` passes exact present/missing/correct counts, proves marginalized-target observations receive the preregistered missingness first while non-cohort evidence remains visible, proves missing records have `p=n=0`, and executes the constructed comparator input after proving missing observations retain a reason and are ineligible.

- [x] W5: Identical seed/spec bytes reproduce identical canonical artifacts; domain-separated split labels produce distinct commitments.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test experiment_world_contract deterministic
  EXPECT: /test result: ok/
  EVIDENCE: `deterministic_bytes_and_domain_commitments_are_distinct` passes byte-identical JSON replay and five distinct 64-hex SHA-256 commitments over the domain plus canonical full `WorldSpec` bytes. Split labels enter both family-specific and matched ranking, so a held-out split changes truth, topology and evidence. Count and split mutations change commitments; validator recomputation rejects commitment tampering and canonical component reordering. The generator uses length-prefixed SHA-256 domains only, with no RNG, float or iteration-order dependency.

- [x] W6: Generator artifacts are synthetic, quarantined, population-aggregate only and never assert representative fairness, privacy or real-person validity.
  EVIDENCE: The full five-test world contract and warning-denying all-target Clippy pass. `WorldArtifact` fixes `synthetic=true`, `population_aggregate_only=true`, `publication_state=quarantined-synthetic-experiment`, `production_authorized=false`, and all representative-fairness/privacy-sufficiency/real-person-validity claim fields false; the deterministic test asserts every boundary.
