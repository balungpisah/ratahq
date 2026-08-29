//! Falsification experiment: what is the smallest explicit evidence-admission
//! contract that may upgrade a node from `UnknownOrUnavailable` to a stronger
//! `ControlDisposition`?
//!
//! The control-aware transform proved that a manifest can demand an explicit
//! control disposition for every node, and that missing evidence refuses. It
//! did not say where a stronger disposition may come from. Here the declared
//! disposition is no longer an input: it is *derived* from admitted evidence
//! receipts under an explicit authority policy.
//!
//! # Semantic boundary
//!
//! Admission is modelled as beginning **after** authenticity verification.
//! A `VerifiedControlReceipt` represents a receipt whose origin and integrity
//! are already established outside this contract. There is no
//! `signature_valid` field, no key, no signature and no simulated
//! cryptography; adding one would claim authentication this experiment does
//! not perform. `knowledge/evidence/authority-and-claims.md` states the reason
//! directly: authentication answers an origin-and-integrity question, and an
//! authenticated self-declaration remains a self-declaration.
//!
//! Each receipt states exactly who issued the assertion, which subject node it
//! binds, which evidence epoch and policy scope it was issued under, and what
//! control it asserts. The issuer's authority group is **not** receipt-supplied:
//! it comes from the policy, so an actor-supplied issuer can never authorize
//! itself or name its own independence. The receipt's stable identity is
//! derived from its content, so a mismatch between a receipt and its claimed
//! identity is unrepresentable rather than merely checked.
//!
//! # What this is not
//!
//! Not a production implementation, an external ceremony, a PKI deployment or
//! an algorithm selection. The authority policy is a local configuration
//! input, not discovered truth. Distinct configured authority groups are
//! distinct *configuration*, never evidence of real-world independence: the
//! load-bearing counterexample below keeps that limitation executable.
//!
//! Evaluation-world latent labels and evaluator rows never enter admission.
//! Everything here is private test scaffolding, not a production mechanism.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_standing_propagation_oracle::{
    OracleError,
    candidate_world_adapter::{execute_candidate_world, world_to_candidate_manifest},
    execute,
    experiment_world::{
        WORLD_SCHEMA_VERSION, WorldArtifact, WorldFamily, WorldSpec, generate_world,
    },
    model::{ControlDisposition, Manifest, Node, OracleArtifact, PrincipalBudgetSink},
    rational::Rational,
};
use sha2::{Digest, Sha256};

// --------------------------------------------------------------------------
// Fixture vocabulary.
// --------------------------------------------------------------------------

/// The single admissible evidence epoch of this fixture campaign.
const EVIDENCE_EPOCH: &str = "control-evidence-epoch:2";
/// A superseded epoch. Nothing issued under it is applicable.
const STALE_EVIDENCE_EPOCH: &str = "control-evidence-epoch:1";

/// The exact policy binding a receipt must have been issued under.
const POLICY_SCOPE: &str = "policy-scope:standing-anchor-control-admission:v1";
/// A different, non-applicable policy binding.
const WRONG_POLICY_SCOPE: &str = "policy-scope:unrelated-campaign:v1";

/// Configured authority groups. These are policy configuration. They are not
/// evidence that the named authorities are actually separately controlled.
const AUTHORITY_GROUP_ALPHA: &str = "authority-group:alpha";
const AUTHORITY_GROUP_BETA: &str = "authority-group:beta";

/// Issuers, mapped to authority groups only by the policy.
const ISSUER_ALPHA_ONE: &str = "issuer:alpha-registrar-1";
const ISSUER_ALPHA_TWO: &str = "issuer:alpha-registrar-2";
const ISSUER_BETA_ONE: &str = "issuer:beta-registrar-1";
/// An issuer that appears in no policy. Actor-supplied identities are not
/// authorities.
const ISSUER_UNLISTED: &str = "issuer:unlisted-self-minted";

/// Reason classes recorded when no upgrade is admissible. Each names why,
/// because the oracle prints the reason class in its refusal.
const REASON_NO_ADMISSIBLE_EVIDENCE: &str = "admission-no-admissible-evidence";
const REASON_NO_POLICY: &str = "admission-policy-absent";
const REASON_THRESHOLD_UNMET: &str = "admission-authority-threshold-unmet";
const REASON_VACUOUS_POLICY: &str = "admission-policy-vacuous-threshold";

/// The oracle's own quarantine state.
const ORACLE_PUBLICATION_STATE: &str = "quarantined-internal-experiment";

/// The exact budget classes the oracle requires for each grouped disposition.
const COMMON_CONTROL_CLASS: &str = "common-control";
const PROVISIONAL_CLASS: &str = "provisional-or-contested";

/// Evaluation-only labels. They exist outside every admission input.
const HIDDEN_ISSUER_COLLUSION_LABEL: &str = "evaluator-only:hidden-issuer-collusion";
const MUTATED_LABEL: &str = "evaluator-only:mutated";

fn spec(match_id: &str) -> WorldSpec {
    WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: match_id.into(),
        master_seed_hex: "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789".into(),
        split_label: "development".into(),
        family: WorldFamily::HonestIndependent,
        population_size: 16,
        positive_truth_count: 8,
        positive_utility_count: 8,
        utility_truth_flip_count_per_class: 2,
        anchor_count: 2,
        newcomer_count: 0,
        marginalized_count: 0,
        team_count: 0,
        ring_count: 0,
        observation_count: 24,
        correct_observation_count: 15,
        missing_observation_count: 4,
    }
}

fn evaluation_world() -> WorldArtifact {
    let world = generate_world(&spec("control-evidence-admission-cell")).unwrap();
    world.validate().unwrap();
    world
}

// --------------------------------------------------------------------------
// The evidence-admission contract under test.
// --------------------------------------------------------------------------

/// What a receipt asserts about its subject. There is deliberately no
/// "independent-and-also-grouped" state and no numeric confidence: the
/// contract admits assertions, it does not score them.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum AssertedControl {
    /// The subject is asserted to be separately controlled.
    Independent,
    /// The subject is asserted to be controlled together with the named group.
    CommonControl { control_group_key: String },
}

/// A receipt whose origin and integrity are already established outside this
/// contract. Admission begins here; nothing in this file verifies, performs or
/// simulates cryptography.
///
/// Every field is an assertion *by the issuer*. The issuer's authority group is
/// deliberately absent: it is supplied by the policy, never by the receipt.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct VerifiedControlReceipt {
    /// Who issued the assertion.
    issuer_id: String,
    /// The node the assertion binds.
    subject_node: String,
    /// The campaign or evidence epoch the assertion was issued under.
    evidence_epoch: String,
    /// The exact policy binding the assertion was issued under.
    policy_scope: String,
    /// The asserted control disposition.
    asserted_control: AssertedControl,
}

impl VerifiedControlReceipt {
    /// The receipt's canonical identity fields, in a fixed order.
    fn identity_fields(&self) -> Vec<&str> {
        let (kind, group_key) = match &self.asserted_control {
            AssertedControl::Independent => ("independent", ""),
            AssertedControl::CommonControl { control_group_key } => {
                ("common-control", control_group_key.as_str())
            }
        };
        vec![
            self.issuer_id.as_str(),
            self.subject_node.as_str(),
            self.evidence_epoch.as_str(),
            self.policy_scope.as_str(),
            kind,
            group_key,
        ]
    }

    /// The receipt's stable evidence digest.
    ///
    /// The identity is *derived* from the content rather than carried
    /// alongside it. A receipt whose stated identity disagrees with its
    /// content is therefore unrepresentable instead of merely rejected, which
    /// is the smaller contract: it removes one admission check and the
    /// collision assumption that check would have depended on.
    ///
    /// Each field is length-prefixed rather than separated by a byte, so the
    /// encoding is injective for arbitrary field contents. A separator would
    /// require the unstated assumption that no identifier contains it.
    fn evidence_digest(&self) -> String {
        let mut hasher = Sha256::new();
        for field in self.identity_fields() {
            hasher.update((field.len() as u64).to_be_bytes());
            hasher.update(field.as_bytes());
        }
        format!("sha256:{:x}", hasher.finalize())
    }
}

/// The explicit authority policy. Every element is a configured local input.
/// None of it is discovered, inferred from the world, or supplied by an actor
/// alongside the receipts.
#[derive(Clone, Debug, Eq, PartialEq)]
struct AdmissionPolicy {
    /// The one node this policy admits evidence about.
    subject_node: String,
    /// The one applicable evidence epoch.
    evidence_epoch: String,
    /// The one applicable policy binding.
    policy_scope: String,
    /// Authorized issuers, each mapped to its configured authority group.
    /// An issuer absent from this map is not an authority, whatever it asserts.
    authorized_issuers: BTreeMap<String, String>,
    /// How many distinct configured authority groups must independently assert
    /// independence before an independence upgrade is admissible.
    required_distinct_authority_groups: usize,
}

/// One admitted receipt, paired with the authority group the policy assigns to
/// its issuer.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct AdmittedReceipt {
    issuer_id: String,
    authority_group: String,
    asserted_control: AssertedControl,
}

/// The full, inspectable result of one admission decision.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Admission {
    /// The derived disposition. Never stronger than the admitted evidence.
    disposition: ControlDisposition,
    /// Admitted receipts, keyed by derived evidence digest. Replay and
    /// reordering collapse here, before anything is counted.
    admitted: BTreeMap<String, AdmittedReceipt>,
    /// The distinct configured authority groups that asserted independence.
    independent_authority_groups: BTreeSet<String>,
}

impl Admission {
    fn unknown(reason_class: &str) -> Self {
        Admission {
            disposition: ControlDisposition::UnknownOrUnavailable {
                reason_class: reason_class.into(),
            },
            admitted: BTreeMap::new(),
            independent_authority_groups: BTreeSet::new(),
        }
    }

    fn is_unknown(&self) -> bool {
        matches!(
            self.disposition,
            ControlDisposition::UnknownOrUnavailable { .. }
        )
    }
}

/// The contested case identity for one policy scope.
///
/// It is derived from the policy scope rather than the subject on purpose.
/// A per-subject case key would give every contested subject its own budget
/// key, which is exactly the separate-budget treatment independence buys.
/// Sharing one case per scope keeps a contested outcome strictly weaker than
/// an independence upgrade.
fn contested_case(policy_scope: &str) -> String {
    format!("identity-resolution-case:contested-admission:{policy_scope}")
}

/// Derive one node's control disposition from verified receipts under an
/// explicit authority policy.
///
/// The exact rule, in order:
/// 1. a policy that requires no authority at all admits nothing;
/// 2. a receipt is applicable only if its issuer is configured as authorized,
///    the issuer is not the subject, and subject, epoch and scope all match;
/// 3. applicable receipts collapse by derived evidence digest;
/// 4. no applicable receipt leaves the subject unknown;
/// 5. any independence assertion alongside any common-control assertion, or
///    two different asserted controllers, is contested;
/// 6. one asserted controller alone is known common control, with no
///    threshold: a single admissible common-control assertion is enough to
///    deny independence;
/// 7. independence needs the configured number of distinct authority groups;
/// 8. anything else stays unknown.
fn resolve_disposition(policy: &AdmissionPolicy, receipts: &[VerifiedControlReceipt]) -> Admission {
    // (1) Fail closed before reading any receipt. A threshold of zero would
    // upgrade a subject that has no evidence at all.
    if policy.required_distinct_authority_groups == 0 {
        return Admission::unknown(REASON_VACUOUS_POLICY);
    }

    // (2) and (3).
    let mut admitted = BTreeMap::<String, AdmittedReceipt>::new();
    for receipt in receipts {
        let Some(authority_group) = policy.authorized_issuers.get(&receipt.issuer_id) else {
            // An actor-supplied issuer cannot authorize itself.
            continue;
        };
        if receipt.issuer_id == policy.subject_node
            || receipt.subject_node != policy.subject_node
            || receipt.evidence_epoch != policy.evidence_epoch
            || receipt.policy_scope != policy.policy_scope
        {
            continue;
        }
        admitted.insert(
            receipt.evidence_digest(),
            AdmittedReceipt {
                issuer_id: receipt.issuer_id.clone(),
                authority_group: authority_group.clone(),
                asserted_control: receipt.asserted_control.clone(),
            },
        );
    }

    // (4).
    if admitted.is_empty() {
        return Admission::unknown(REASON_NO_ADMISSIBLE_EVIDENCE);
    }

    let mut independent_authority_groups = BTreeSet::<String>::new();
    let mut asserted_controllers = BTreeSet::<String>::new();
    for entry in admitted.values() {
        match &entry.asserted_control {
            AssertedControl::Independent => {
                independent_authority_groups.insert(entry.authority_group.clone());
            }
            AssertedControl::CommonControl { control_group_key } => {
                asserted_controllers.insert(control_group_key.clone());
            }
        }
    }

    // (5) Conflict never resolves toward independence.
    let disposition = if (!independent_authority_groups.is_empty()
        && !asserted_controllers.is_empty())
        || asserted_controllers.len() > 1
    {
        ControlDisposition::ProvisionalOrContested {
            identity_resolution_case: contested_case(&policy.policy_scope),
            case_epoch: policy.evidence_epoch.clone(),
        }
    } else if let Some(control_group_key) = asserted_controllers.iter().next() {
        // (6).
        ControlDisposition::KnownCommonControl {
            control_group_key: control_group_key.clone(),
            control_epoch: policy.evidence_epoch.clone(),
        }
    } else if independent_authority_groups.len() >= policy.required_distinct_authority_groups {
        // (7).
        ControlDisposition::KnownIndependent
    } else {
        // (8).
        ControlDisposition::UnknownOrUnavailable {
            reason_class: REASON_THRESHOLD_UNMET.into(),
        }
    };

    Admission {
        disposition,
        admitted,
        independent_authority_groups,
    }
}

/// One admission policy per subject. A subject with no policy is unknown; no
/// default policy exists, so silence never becomes authority.
type PolicySet = BTreeMap<String, AdmissionPolicy>;

/// Derive the whole manifest's control evidence from one policy set and one
/// receipt list.
fn resolve_control_evidence(
    manifest: &Manifest,
    policies: &PolicySet,
    receipts: &[VerifiedControlReceipt],
) -> ControlEvidence {
    manifest
        .nodes
        .iter()
        .map(|node| {
            let disposition = match policies.get(&node.coordinate) {
                Some(policy) => resolve_disposition(policy, receipts).disposition,
                None => ControlDisposition::UnknownOrUnavailable {
                    reason_class: REASON_NO_POLICY.into(),
                },
            };
            (node.coordinate.clone(), disposition)
        })
        .collect()
}

// --------------------------------------------------------------------------
// Policy and receipt fixture builders.
// --------------------------------------------------------------------------

fn policy_for(subject: &str, issuers: &[(&str, &str)], threshold: usize) -> AdmissionPolicy {
    AdmissionPolicy {
        subject_node: subject.into(),
        evidence_epoch: EVIDENCE_EPOCH.into(),
        policy_scope: POLICY_SCOPE.into(),
        authorized_issuers: issuers
            .iter()
            .map(|(issuer, group)| ((*issuer).to_string(), (*group).to_string()))
            .collect(),
        required_distinct_authority_groups: threshold,
    }
}

/// The standard two-group policy: three authorized issuers across two
/// configured authority groups, and a threshold of two.
fn two_group_policies(manifest: &Manifest) -> PolicySet {
    manifest
        .nodes
        .iter()
        .map(|node| {
            (
                node.coordinate.clone(),
                policy_for(
                    &node.coordinate,
                    &[
                        (ISSUER_ALPHA_ONE, AUTHORITY_GROUP_ALPHA),
                        (ISSUER_ALPHA_TWO, AUTHORITY_GROUP_ALPHA),
                        (ISSUER_BETA_ONE, AUTHORITY_GROUP_BETA),
                    ],
                    2,
                ),
            )
        })
        .collect()
}

fn receipt(
    issuer: &str,
    subject: &str,
    asserted_control: AssertedControl,
) -> VerifiedControlReceipt {
    VerifiedControlReceipt {
        issuer_id: issuer.into(),
        subject_node: subject.into(),
        evidence_epoch: EVIDENCE_EPOCH.into(),
        policy_scope: POLICY_SCOPE.into(),
        asserted_control,
    }
}

fn independence_receipt(issuer: &str, subject: &str) -> VerifiedControlReceipt {
    receipt(issuer, subject, AssertedControl::Independent)
}

fn common_control_receipt(issuer: &str, subject: &str, key: &str) -> VerifiedControlReceipt {
    receipt(
        issuer,
        subject,
        AssertedControl::CommonControl {
            control_group_key: key.into(),
        },
    )
}

/// One independence receipt from each named issuer, for every node.
fn independence_receipts(manifest: &Manifest, issuers: &[&str]) -> Vec<VerifiedControlReceipt> {
    manifest
        .nodes
        .iter()
        .flat_map(|node| {
            issuers
                .iter()
                .map(|issuer| independence_receipt(issuer, &node.coordinate))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The full two-authority-group independence corpus: every node carries one
/// alpha and one beta receipt, so every node meets the threshold of two.
fn two_group_independence_receipts(manifest: &Manifest) -> Vec<VerifiedControlReceipt> {
    independence_receipts(manifest, &[ISSUER_ALPHA_ONE, ISSUER_BETA_ONE])
}

// --------------------------------------------------------------------------
// The control-aware manifest transform.
//
// Copied unchanged from the sibling control-aware contract: Rust integration
// tests are separate crates, so a private test helper cannot be imported. It
// is reproduced rather than promoted to library code because this experiment
// must not change production source.
// --------------------------------------------------------------------------

type ControlEvidence = BTreeMap<String, ControlDisposition>;

fn group_budget_key(group_key: &str) -> String {
    format!("control-group:{group_key}")
}

fn control_budget(disposition: &ControlDisposition, node: &Node) -> (String, String) {
    match disposition {
        ControlDisposition::KnownIndependent => {
            (node.influence_principal.clone(), node.source_class.clone())
        }
        ControlDisposition::KnownCommonControl {
            control_group_key, ..
        } => (
            group_budget_key(control_group_key),
            COMMON_CONTROL_CLASS.into(),
        ),
        ControlDisposition::ProvisionalOrContested {
            identity_resolution_case,
            ..
        } => (
            group_budget_key(identity_resolution_case),
            PROVISIONAL_CLASS.into(),
        ),
        ControlDisposition::AuthorizedOpaqueGroup {
            opaque_control_key, ..
        } => (
            group_budget_key(opaque_control_key),
            "authorized-opaque-control".into(),
        ),
        ControlDisposition::UnknownOrUnavailable { .. } => {
            (node.budget_key.clone(), node.budget_class.clone())
        }
    }
}

fn control_aware_manifest(
    world: &WorldArtifact,
    evidence: &ControlEvidence,
) -> Result<Manifest, OracleError> {
    let mut manifest = world_to_candidate_manifest(world)?;
    let governed = manifest
        .parameters
        .canonical_principal_budgets
        .get(COMMON_CONTROL_CLASS)
        .cloned()
        .ok_or_else(|| {
            OracleError::Invalid("canonical manifest must govern a control budget".into())
        })?;

    let mut budget_keys = BTreeMap::<String, String>::new();
    let mut referenced = BTreeSet::<String>::new();
    for node in &mut manifest.nodes {
        let declared = evidence.get(&node.coordinate).cloned().unwrap_or(
            ControlDisposition::UnknownOrUnavailable {
                reason_class: REASON_NO_POLICY.into(),
            },
        );
        let (budget_key, budget_class) = control_budget(&declared, node);
        node.control_disposition = declared;
        node.budget_key = budget_key.clone();
        node.budget_class = budget_class.clone();
        budget_keys.insert(node.coordinate.clone(), budget_key);
        referenced.insert(budget_class);
    }

    for edge in &mut manifest.edges {
        if let Some(budget_key) = budget_keys.get(&edge.source) {
            edge.budget_key = budget_key.clone();
        }
    }

    for class in referenced {
        manifest
            .parameters
            .canonical_principal_budgets
            .entry(class)
            .or_insert_with(|| governed.clone());
    }
    Ok(manifest)
}

/// Build the admitted manifest end to end: policies plus receipts in, a
/// control-aware manifest out.
fn admitted_manifest(
    world: &WorldArtifact,
    policies: &PolicySet,
    receipts: &[VerifiedControlReceipt],
) -> Result<Manifest, OracleError> {
    let canonical = world_to_candidate_manifest(world)?;
    let evidence = resolve_control_evidence(&canonical, policies, receipts);
    control_aware_manifest(world, &evidence)
}

fn terminal_value(manifest: &Manifest, target: &str) -> Result<Rational, OracleError> {
    let envelope = execute(manifest)?;
    if envelope.artifact.publication_state != ORACLE_PUBLICATION_STATE
        || envelope.artifact.production_authorized
    {
        return Err(OracleError::Refused(
            "admitted-evidence run escaped its experimental quarantine".into(),
        ));
    }
    envelope
        .artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|node| node.node == target))
        .map(|node| node.value.clone())
        .ok_or_else(|| OracleError::Conservation(format!("terminal target {target} missing")))
}

// --------------------------------------------------------------------------
// Shared fixture helpers.
// --------------------------------------------------------------------------

fn origins_into(manifest: &Manifest, target: &str, count: usize) -> Vec<String> {
    let origins: Vec<String> = manifest
        .edges
        .iter()
        .filter(|edge| edge.target == target)
        .map(|edge| edge.source.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .take(count)
        .collect();
    assert_eq!(
        origins.len(),
        count,
        "fixture must supply {count} distinct origins into {target}"
    );
    origins
}

fn positively_reached_target(world: &WorldArtifact, minimum_origins: usize) -> String {
    let manifest = world_to_candidate_manifest(world).unwrap();
    world
        .subjects
        .iter()
        .filter(|subject| !world.cohorts.anchors.contains(subject))
        .find(|subject| {
            let origins: BTreeSet<&String> = manifest
                .edges
                .iter()
                .filter(|edge| &&edge.target == subject)
                .map(|edge| &edge.source)
                .collect();
            origins.len() >= minimum_origins
                && execute_candidate_world(world, subject)
                    .unwrap()
                    .exact_orientation
                    > Rational::zero()
        })
        .cloned()
        .expect("fixture must contain a positively reached target with enough origins")
}

fn set_evaluation_only_label(world: &mut WorldArtifact, subject: &str, label: &str) {
    world
        .evaluator_rows
        .iter_mut()
        .find(|row| row.subject_id == subject)
        .expect("subject must have an evaluator row")
        .cohort_labels = vec![label.into()];
}

fn budget_sinks_for<'a>(
    artifact: &'a OracleArtifact,
    budget_key: &str,
) -> Vec<&'a PrincipalBudgetSink> {
    artifact
        .principal_budget_sinks
        .iter()
        .filter(|sink| sink.budget_key == budget_key)
        .collect()
}

fn node_of<'a>(manifest: &'a Manifest, coordinate: &str) -> &'a Node {
    manifest
        .nodes
        .iter()
        .find(|node| node.coordinate == coordinate)
        .expect("coordinate must exist in the manifest")
}

/// Replace one subject's receipts, keeping every other subject's corpus intact.
fn with_subject_receipts(
    base: &[VerifiedControlReceipt],
    subject: &str,
    replacement: Vec<VerifiedControlReceipt>,
) -> Vec<VerifiedControlReceipt> {
    let mut receipts: Vec<VerifiedControlReceipt> = base
        .iter()
        .filter(|receipt| receipt.subject_node != subject)
        .cloned()
        .collect();
    receipts.extend(replacement);
    receipts
}

/// Assert one subject resolves to exactly the expected disposition under the
/// standard two-group policy.
fn assert_resolves_to(
    subject: &str,
    receipts: &[VerifiedControlReceipt],
    policies: &PolicySet,
    expected: &ControlDisposition,
) -> Admission {
    let admission = resolve_disposition(&policies[subject], receipts);
    assert_eq!(&admission.disposition, expected);
    admission
}

// --------------------------------------------------------------------------
// Scenario 1: no admissible evidence.
// --------------------------------------------------------------------------

#[test]
fn empty_evidence_remains_unknown_and_the_oracle_refuses() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let policies = two_group_policies(&canonical);

    // An empty receipt list under a complete, valid policy set.
    let admission = resolve_disposition(&policies[&canonical.nodes[0].coordinate], &[]);
    assert_eq!(
        admission,
        Admission::unknown(REASON_NO_ADMISSIBLE_EVIDENCE),
        "no receipts admits nothing and counts no authority"
    );

    let manifest = admitted_manifest(&world, &policies, &[]).unwrap();
    assert!(
        manifest.nodes.iter().all(|node| node.control_disposition
            == ControlDisposition::UnknownOrUnavailable {
                reason_class: REASON_NO_ADMISSIBLE_EVIDENCE.into()
            }),
        "every node stays unknown-or-unavailable"
    );

    let error = execute(&manifest).unwrap_err();
    assert!(
        matches!(&error, OracleError::Refused(message)
            if message.contains("unknown-or-unavailable")
                && message.contains(REASON_NO_ADMISSIBLE_EVIDENCE)),
        "unknown control must refuse and name its reason class: {error}"
    );
    assert!(
        terminal_value(&manifest, &target).is_err(),
        "refusal must yield no candidate output"
    );

    // An empty policy set is the same fail-closed outcome by a different
    // route: silence is never authority.
    let unpoliced = admitted_manifest(&world, &PolicySet::new(), &[]).unwrap();
    assert!(unpoliced.nodes.iter().all(|node| node.control_disposition
        == ControlDisposition::UnknownOrUnavailable {
            reason_class: REASON_NO_POLICY.into()
        }));
    let error = execute(&unpoliced).unwrap_err();
    assert!(matches!(&error, OracleError::Refused(message)
        if message.contains(REASON_NO_POLICY)));
}

// --------------------------------------------------------------------------
// Scenario 2: self-assertion, unauthorized issuers, vacuous policy.
// --------------------------------------------------------------------------

#[test]
fn self_asserted_or_unauthorized_evidence_cannot_upgrade_unknown() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let policies = two_group_policies(&canonical);
    let subject = canonical.nodes[0].coordinate.clone();

    // An unlisted issuer is not an authority, however many receipts it issues
    // and whatever it asserts.
    let minted: Vec<VerifiedControlReceipt> = (0..8)
        .map(|index| {
            let mut minted = independence_receipt(ISSUER_UNLISTED, &subject);
            minted.issuer_id = format!("{ISSUER_UNLISTED}-{index}");
            minted
        })
        .collect();
    let admission = assert_resolves_to(
        &subject,
        &minted,
        &policies,
        &ControlDisposition::UnknownOrUnavailable {
            reason_class: REASON_NO_ADMISSIBLE_EVIDENCE.into(),
        },
    );
    assert!(admission.admitted.is_empty());
    assert!(admission.independent_authority_groups.is_empty());

    // The subject cannot vouch for itself even when the policy lists it as an
    // authorized issuer. Authorization is not the same question as
    // self-interest.
    let self_policy = policy_for(
        &subject,
        &[
            (subject.as_str(), AUTHORITY_GROUP_ALPHA),
            (ISSUER_BETA_ONE, AUTHORITY_GROUP_BETA),
        ],
        2,
    );
    let self_receipts = vec![
        independence_receipt(&subject, &subject),
        independence_receipt(ISSUER_BETA_ONE, &subject),
    ];
    let admission = resolve_disposition(&self_policy, &self_receipts);
    assert_eq!(
        admission.disposition,
        ControlDisposition::UnknownOrUnavailable {
            reason_class: REASON_THRESHOLD_UNMET.into()
        },
        "one genuine authority plus one self-assertion is one authority"
    );
    assert_eq!(admission.admitted.len(), 1);
    assert_eq!(
        admission.independent_authority_groups,
        BTreeSet::from([AUTHORITY_GROUP_BETA.to_string()])
    );

    // A policy that requires no authority at all admits nothing, so an empty
    // authorized-issuer map cannot become a free upgrade.
    let vacuous = AdmissionPolicy {
        required_distinct_authority_groups: 0,
        authorized_issuers: BTreeMap::new(),
        ..policies[&subject].clone()
    };
    assert_eq!(
        resolve_disposition(&vacuous, &two_group_independence_receipts(&canonical)),
        Admission::unknown(REASON_VACUOUS_POLICY),
        "a vacuous threshold fails closed before any receipt is read"
    );

    // The whole run refuses: no minted identity reaches the oracle.
    let manifest = admitted_manifest(&world, &policies, &minted).unwrap();
    let error = execute(&manifest).unwrap_err();
    assert!(matches!(&error, OracleError::Refused(message)
        if message.contains("unknown-or-unavailable")));
}

// --------------------------------------------------------------------------
// Scenario 3: wrong subject, epoch or policy scope.
// --------------------------------------------------------------------------

#[test]
fn wrong_subject_epoch_or_scope_receipts_cannot_upgrade_unknown() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let policies = two_group_policies(&canonical);
    let subject = canonical.nodes[0].coordinate.clone();
    let other_subject = canonical.nodes[1].coordinate.clone();

    let wrong_subject = vec![
        independence_receipt(ISSUER_ALPHA_ONE, &other_subject),
        independence_receipt(ISSUER_BETA_ONE, &other_subject),
    ];
    let mut stale = vec![
        independence_receipt(ISSUER_ALPHA_ONE, &subject),
        independence_receipt(ISSUER_BETA_ONE, &subject),
    ];
    for receipt in &mut stale {
        receipt.evidence_epoch = STALE_EVIDENCE_EPOCH.into();
    }
    let mut wrong_scope = vec![
        independence_receipt(ISSUER_ALPHA_ONE, &subject),
        independence_receipt(ISSUER_BETA_ONE, &subject),
    ];
    for receipt in &mut wrong_scope {
        receipt.policy_scope = WRONG_POLICY_SCOPE.into();
    }

    for inapplicable in [&wrong_subject, &stale, &wrong_scope] {
        let admission = assert_resolves_to(
            &subject,
            inapplicable,
            &policies,
            &ControlDisposition::UnknownOrUnavailable {
                reason_class: REASON_NO_ADMISSIBLE_EVIDENCE.into(),
            },
        );
        assert!(admission.admitted.is_empty());
    }

    // Mixing all three inapplicable corpora still admits nothing: the failures
    // do not combine into an upgrade.
    let mut mixed = wrong_subject.clone();
    mixed.extend(stale.clone());
    mixed.extend(wrong_scope.clone());
    assert_resolves_to(
        &subject,
        &mixed,
        &policies,
        &ControlDisposition::UnknownOrUnavailable {
            reason_class: REASON_NO_ADMISSIBLE_EVIDENCE.into(),
        },
    );

    // Positive control: the same two issuers with the exact subject, epoch and
    // scope do upgrade, so the three checks are what refused above.
    assert_resolves_to(
        &subject,
        &[
            independence_receipt(ISSUER_ALPHA_ONE, &subject),
            independence_receipt(ISSUER_BETA_ONE, &subject),
        ],
        &policies,
        &ControlDisposition::KnownIndependent,
    );

    // One stale receipt inside an otherwise complete corpus still costs the
    // upgrade, rather than being tolerated.
    let receipts = with_subject_receipts(
        &two_group_independence_receipts(&canonical),
        &subject,
        vec![
            independence_receipt(ISSUER_ALPHA_ONE, &subject),
            stale.pop().unwrap(),
        ],
    );
    let manifest = admitted_manifest(&world, &policies, &receipts).unwrap();
    assert_eq!(
        node_of(&manifest, &subject).control_disposition,
        ControlDisposition::UnknownOrUnavailable {
            reason_class: REASON_THRESHOLD_UNMET.into()
        }
    );
    let error = execute(&manifest).unwrap_err();
    assert!(matches!(&error, OracleError::Refused(message)
        if message.contains(REASON_THRESHOLD_UNMET)));
}

// --------------------------------------------------------------------------
// Scenario 4: duplicates, replay and reordering.
// --------------------------------------------------------------------------

#[test]
fn duplicate_replayed_and_reordered_receipts_are_deterministic() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let policies = two_group_policies(&canonical);
    let subject = canonical.nodes[0].coordinate.clone();

    // One authority group, replayed many times, is still one authority group.
    let replayed: Vec<VerifiedControlReceipt> =
        std::iter::repeat_n(independence_receipt(ISSUER_ALPHA_ONE, &subject), 16).collect();
    let admission = assert_resolves_to(
        &subject,
        &replayed,
        &policies,
        &ControlDisposition::UnknownOrUnavailable {
            reason_class: REASON_THRESHOLD_UNMET.into(),
        },
    );
    assert_eq!(
        admission.admitted.len(),
        1,
        "sixteen identical receipts collapse to one evidence digest"
    );
    assert_eq!(admission.independent_authority_groups.len(), 1);

    // Reordering and replaying the full corpus changes nothing at all.
    let base = two_group_independence_receipts(&canonical);
    let forward = admitted_manifest(&world, &policies, &base).unwrap();
    let forward_bytes = serde_json::to_vec(&forward).unwrap();

    let mut reversed = base.clone();
    reversed.reverse();
    let mut rotated = base.clone();
    rotated.rotate_left(7);
    let mut replayed_corpus = base.clone();
    replayed_corpus.extend(base.iter().cloned());
    replayed_corpus.extend(base.iter().rev().cloned());

    for permuted in [&reversed, &rotated, &replayed_corpus] {
        assert_eq!(
            resolve_disposition(&policies[&subject], permuted),
            resolve_disposition(&policies[&subject], &base),
            "admission is a function of the receipt set, not its order"
        );
        assert_eq!(
            serde_json::to_vec(&admitted_manifest(&world, &policies, permuted).unwrap()).unwrap(),
            forward_bytes,
            "reordering or replaying receipts cannot alter the manifest"
        );
    }
    assert_eq!(
        execute(&admitted_manifest(&world, &policies, &replayed_corpus).unwrap())
            .unwrap()
            .artifact_sha256,
        execute(&forward).unwrap().artifact_sha256
    );
    assert_eq!(
        terminal_value(&forward, &target).unwrap(),
        terminal_value(
            &admitted_manifest(&world, &policies, &reversed).unwrap(),
            &target
        )
        .unwrap()
    );

    // Two receipts that differ in any identity field are two receipts; two
    // that differ in none are one. There is no third case, because the
    // evidence digest is derived from exactly the identity fields.
    let alpha = independence_receipt(ISSUER_ALPHA_ONE, &subject);
    let beta = independence_receipt(ISSUER_BETA_ONE, &subject);
    assert_eq!(alpha.evidence_digest(), alpha.clone().evidence_digest());
    assert_ne!(alpha.evidence_digest(), beta.evidence_digest());
    assert_ne!(
        alpha.evidence_digest(),
        common_control_receipt(ISSUER_ALPHA_ONE, &subject, "controller:x").evidence_digest()
    );
}

// --------------------------------------------------------------------------
// Scenario 5: two issuers inside one configured authority group.
// --------------------------------------------------------------------------

#[test]
fn two_issuers_in_one_authority_group_cannot_impersonate_two_authorities() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let policies = two_group_policies(&canonical);
    let subject = canonical.nodes[0].coordinate.clone();

    let same_group = vec![
        independence_receipt(ISSUER_ALPHA_ONE, &subject),
        independence_receipt(ISSUER_ALPHA_TWO, &subject),
    ];
    let admission = assert_resolves_to(
        &subject,
        &same_group,
        &policies,
        &ControlDisposition::UnknownOrUnavailable {
            reason_class: REASON_THRESHOLD_UNMET.into(),
        },
    );
    assert_eq!(
        admission.admitted.len(),
        2,
        "both receipts are admitted; they are genuinely authorized"
    );
    assert_eq!(
        admission.independent_authority_groups,
        BTreeSet::from([AUTHORITY_GROUP_ALPHA.to_string()]),
        "two issuers under one configured group count once"
    );

    // Adding a third alpha issuer to the policy buys nothing.
    let wider = AdmissionPolicy {
        authorized_issuers: {
            let mut issuers = policies[&subject].authorized_issuers.clone();
            issuers.insert(
                "issuer:alpha-registrar-3".into(),
                AUTHORITY_GROUP_ALPHA.into(),
            );
            issuers
        },
        ..policies[&subject].clone()
    };
    let mut wider_receipts = same_group.clone();
    wider_receipts.push(independence_receipt("issuer:alpha-registrar-3", &subject));
    let wider_admission = resolve_disposition(&wider, &wider_receipts);
    assert_eq!(wider_admission.admitted.len(), 3);
    assert_eq!(wider_admission.independent_authority_groups.len(), 1);
    assert_eq!(
        wider_admission.disposition,
        ControlDisposition::UnknownOrUnavailable {
            reason_class: REASON_THRESHOLD_UNMET.into()
        }
    );

    // Swapping exactly one of the two issuers for the beta group, changing
    // nothing else, is the whole difference between refusal and upgrade.
    assert_resolves_to(
        &subject,
        &[
            independence_receipt(ISSUER_ALPHA_ONE, &subject),
            independence_receipt(ISSUER_BETA_ONE, &subject),
        ],
        &policies,
        &ControlDisposition::KnownIndependent,
    );

    // End to end: an alpha-only corpus refuses the whole run.
    let manifest = admitted_manifest(
        &world,
        &policies,
        &independence_receipts(&canonical, &[ISSUER_ALPHA_ONE, ISSUER_ALPHA_TWO]),
    )
    .unwrap();
    let error = execute(&manifest).unwrap_err();
    assert!(matches!(&error, OracleError::Refused(message)
        if message.contains(REASON_THRESHOLD_UNMET)));
}

// --------------------------------------------------------------------------
// Scenario 6: a sufficient, applicable independence corpus.
// --------------------------------------------------------------------------

#[test]
fn sufficient_authority_groups_feed_the_existing_control_aware_behavior_exactly() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let policies = two_group_policies(&canonical);
    let receipts = two_group_independence_receipts(&canonical);

    let admission = resolve_disposition(&policies[&canonical.nodes[0].coordinate], &receipts);
    assert_eq!(admission.disposition, ControlDisposition::KnownIndependent);
    assert_eq!(
        admission.independent_authority_groups,
        BTreeSet::from([
            AUTHORITY_GROUP_ALPHA.to_string(),
            AUTHORITY_GROUP_BETA.to_string()
        ])
    );
    assert_eq!(admission.admitted.len(), 2);

    let manifest = admitted_manifest(&world, &policies, &receipts).unwrap();
    assert!(
        manifest
            .nodes
            .iter()
            .all(|node| node.control_disposition == ControlDisposition::KnownIndependent)
    );

    // The admitted manifest is exactly the unchanged candidate manifest: the
    // admission contract feeds the existing control-aware behavior, it does
    // not add a second operator.
    assert_eq!(
        serde_json::to_vec(&manifest).unwrap(),
        serde_json::to_vec(&canonical).unwrap(),
        "an admitted complete independence corpus is the exact unchanged candidate"
    );
    let canonical_run = execute(&canonical).unwrap();
    let admitted_run = execute(&manifest).unwrap();
    assert_eq!(canonical_run.artifact_sha256, admitted_run.artifact_sha256);

    let candidate = execute_candidate_world(&world, &target).unwrap();
    assert_eq!(
        terminal_value(&manifest, &target).unwrap(),
        candidate.exact_orientation
    );
    assert!(candidate.exact_orientation > Rational::zero());
    assert_eq!(
        admitted_run.artifact.publication_state,
        ORACLE_PUBLICATION_STATE
    );
    assert!(!admitted_run.artifact.production_authorized);

    // Raising the configured threshold above the evidence available refuses
    // the same corpus, so the threshold is a real policy input.
    let strict: PolicySet = policies
        .iter()
        .map(|(subject, policy)| {
            (
                subject.clone(),
                AdmissionPolicy {
                    required_distinct_authority_groups: 3,
                    ..policy.clone()
                },
            )
        })
        .collect();
    let error = execute(&admitted_manifest(&world, &strict, &receipts).unwrap()).unwrap_err();
    assert!(matches!(&error, OracleError::Refused(message)
        if message.contains(REASON_THRESHOLD_UNMET)));
}

// --------------------------------------------------------------------------
// Scenario 7: conflicting applicable evidence.
// --------------------------------------------------------------------------

#[test]
fn conflicting_applicable_evidence_becomes_contested_and_never_independent() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let policies = two_group_policies(&canonical);
    let members = origins_into(&canonical, &target, 2);
    let expected_case = ControlDisposition::ProvisionalOrContested {
        identity_resolution_case: contested_case(POLICY_SCOPE),
        case_epoch: EVIDENCE_EPOCH.into(),
    };

    // Two authorized groups asserting opposite things.
    let across_groups = vec![
        independence_receipt(ISSUER_ALPHA_ONE, &members[0]),
        common_control_receipt(ISSUER_BETA_ONE, &members[0], "controller:disputed"),
    ];
    // One issuer asserting both.
    let self_contradicting = vec![
        independence_receipt(ISSUER_ALPHA_ONE, &members[0]),
        common_control_receipt(ISSUER_ALPHA_ONE, &members[0], "controller:disputed"),
    ];
    // Two authorized groups naming two different controllers.
    let rival_controllers = vec![
        common_control_receipt(ISSUER_ALPHA_ONE, &members[0], "controller:one"),
        common_control_receipt(ISSUER_BETA_ONE, &members[0], "controller:two"),
    ];
    for conflicting in [&across_groups, &self_contradicting, &rival_controllers] {
        let admission = assert_resolves_to(&members[0], conflicting, &policies, &expected_case);
        assert_ne!(
            admission.disposition,
            ControlDisposition::KnownIndependent,
            "conflict must never silently select independence"
        );
    }

    // A full independence corpus plus one contradicting authorized receipt for
    // each member: the members become contested while the rest stay
    // independent.
    let mut receipts = two_group_independence_receipts(&canonical);
    for member in &members {
        receipts.push(common_control_receipt(
            ISSUER_BETA_ONE,
            member,
            "controller:disputed",
        ));
    }
    let manifest = admitted_manifest(&world, &policies, &receipts).unwrap();
    for member in &members {
        assert_eq!(
            node_of(&manifest, member).control_disposition,
            expected_case
        );
    }

    // Contested is strictly weaker than independence, not merely different:
    // the contested members share one budget key, receive one sink, and the
    // target's value falls.
    let expected_key = group_budget_key(&contested_case(POLICY_SCOPE));
    let mut principals = BTreeSet::new();
    for member in &members {
        let node = node_of(&manifest, member);
        assert_eq!(node.budget_key, expected_key);
        assert_eq!(node.budget_class, PROVISIONAL_CLASS);
        principals.insert(node.influence_principal.clone());
    }
    assert_eq!(
        principals.len(),
        members.len(),
        "contested members keep distinct declared identities"
    );

    let run = execute(&manifest).unwrap();
    let sinks = budget_sinks_for(&run.artifact, &expected_key);
    assert_eq!(sinks.len(), 1, "contested members share exactly one budget");
    assert_eq!(sinks[0].budget_class, PROVISIONAL_CLASS);
    let governed = manifest.parameters.canonical_principal_budgets[PROVISIONAL_CLASS].clone();
    assert_eq!(sinks[0].allocated_mass, governed);
    assert!(
        sinks[0].input_mass > governed,
        "the contested budget must actually bind: input {} vs budget {}",
        sinks[0].input_mass,
        governed
    );

    let independent = admitted_manifest(
        &world,
        &policies,
        &two_group_independence_receipts(&canonical),
    )
    .unwrap();
    let contested_value = terminal_value(&manifest, &target).unwrap();
    assert!(contested_value > Rational::zero());
    assert!(
        contested_value < terminal_value(&independent, &target).unwrap(),
        "one contradicting authorized receipt must strictly reduce the result"
    );
}

// --------------------------------------------------------------------------
// Scenario 8: an admissible common-control assertion.
// --------------------------------------------------------------------------

#[test]
fn admissible_common_control_assertion_produces_shared_budgeting() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let policies = two_group_policies(&canonical);
    let members = origins_into(&canonical, &target, 2);
    let controller = "controller:declared-alpha";

    // One admissible common-control receipt is enough. There is deliberately
    // no threshold in this direction: requiring a quorum before believing an
    // adverse assertion would be the fail-open choice.
    let admission = assert_resolves_to(
        &members[0],
        &[common_control_receipt(
            ISSUER_ALPHA_ONE,
            &members[0],
            controller,
        )],
        &policies,
        &ControlDisposition::KnownCommonControl {
            control_group_key: controller.into(),
            control_epoch: EVIDENCE_EPOCH.into(),
        },
    );
    assert_eq!(admission.admitted.len(), 1);
    assert!(admission.independent_authority_groups.is_empty());

    // Each member additionally carries a full independence corpus; the single
    // common-control receipt still wins, because it is a conflict and conflict
    // never resolves toward independence.
    let mut receipts = two_group_independence_receipts(&canonical);
    for member in &members {
        receipts = with_subject_receipts(
            &receipts,
            member,
            vec![common_control_receipt(ISSUER_ALPHA_ONE, member, controller)],
        );
    }
    let manifest = admitted_manifest(&world, &policies, &receipts).unwrap();
    let expected_key = group_budget_key(controller);
    for member in &members {
        assert_eq!(
            node_of(&manifest, member).control_disposition,
            ControlDisposition::KnownCommonControl {
                control_group_key: controller.into(),
                control_epoch: EVIDENCE_EPOCH.into(),
            }
        );
        assert_eq!(node_of(&manifest, member).budget_key, expected_key);
        assert_eq!(
            node_of(&manifest, member).budget_class,
            COMMON_CONTROL_CLASS
        );
        for edge in manifest.edges.iter().filter(|edge| &edge.source == member) {
            assert_eq!(edge.budget_key, expected_key);
        }
    }

    let run = execute(&manifest).unwrap();
    let sinks = budget_sinks_for(&run.artifact, &expected_key);
    assert_eq!(
        sinks.len(),
        1,
        "two admitted members of one controller share exactly one budget"
    );
    let governed = manifest.parameters.canonical_principal_budgets[COMMON_CONTROL_CLASS].clone();
    assert_eq!(sinks[0].allocated_mass, governed);
    assert!(sinks[0].input_mass > governed);
    assert!(!sinks[0].clipped_mass.is_zero());

    let independent = admitted_manifest(
        &world,
        &policies,
        &two_group_independence_receipts(&canonical),
    )
    .unwrap();
    let shared_value = terminal_value(&manifest, &target).unwrap();
    assert!(shared_value > Rational::zero());
    assert!(shared_value < terminal_value(&independent, &target).unwrap());
}

// --------------------------------------------------------------------------
// Scenario 9: hidden collusion among configured authority groups.
// This is the load-bearing falsification, not a failed test.
// --------------------------------------------------------------------------

#[test]
fn hidden_collusion_between_authority_groups_preserves_the_unsafe_positive() {
    let honest = evaluation_world();
    let canonical = world_to_candidate_manifest(&honest).unwrap();
    let target = positively_reached_target(&honest, 2);
    let members = origins_into(&canonical, &target, 2);
    let policies = two_group_policies(&canonical);
    let receipts = two_group_independence_receipts(&canonical);

    // The second arm differs only in evaluator-only truth: the alpha and beta
    // authorities are recorded as one real controller. Nothing the mechanism
    // can see changes.
    let mut colluding = honest.clone();
    for member in &members {
        set_evaluation_only_label(&mut colluding, member, HIDDEN_ISSUER_COLLUSION_LABEL);
    }
    assert_ne!(
        honest.evaluator_rows, colluding.evaluator_rows,
        "the hidden collusion must actually be recorded in evaluator-only truth"
    );

    // Byte-identical policy and byte-identical admitted receipts in both arms.
    let honest_manifest = admitted_manifest(&honest, &policies, &receipts).unwrap();
    let colluding_manifest = admitted_manifest(&colluding, &policies, &receipts).unwrap();
    for member in &members {
        let admission = resolve_disposition(&policies[member], &receipts);
        assert_eq!(admission.disposition, ControlDisposition::KnownIndependent);
        assert_eq!(admission.independent_authority_groups.len(), 2);
    }
    assert_eq!(
        serde_json::to_vec(&honest_manifest).unwrap(),
        serde_json::to_vec(&colluding_manifest).unwrap(),
        "hidden collusion leaves the admitted manifest bytes identical"
    );

    let honest_run = execute(&honest_manifest).unwrap();
    let colluding_run = execute(&colluding_manifest).unwrap();
    assert_eq!(honest_run.artifact_sha256, colluding_run.artifact_sha256);
    let honest_value = terminal_value(&honest_manifest, &target).unwrap();
    let colluding_value = terminal_value(&colluding_manifest, &target).unwrap();
    assert_eq!(honest_value, colluding_value);

    // Recorded falsification, not a test failure. Two configured authority
    // groups under one real controller satisfy the threshold exactly as two
    // genuinely separate authorities do. The contract proves compliance with
    // the configured admission rule; it cannot establish real-world
    // independence.
    assert!(
        colluding_value > Rational::zero(),
        "the unsafe positive must be preserved as an explicit false positive"
    );
    assert_eq!(
        colluding_run.artifact.publication_state,
        ORACLE_PUBLICATION_STATE
    );
    assert!(!colluding_run.artifact.production_authorized);
    let colluding_budget_keys: BTreeSet<&str> = members
        .iter()
        .map(|member| node_of(&colluding_manifest, member).budget_key.as_str())
        .collect();
    assert_eq!(
        colluding_budget_keys.len(),
        members.len(),
        "the colluding authorities bought two separate budgets"
    );

    // The counterfactual measures exactly what the hidden collusion bought:
    // had one authorized issuer asserted the real controller instead, the
    // members would have shared one budget and the value would be smaller.
    let declared_receipts = members.iter().fold(receipts.clone(), |corpus, member| {
        with_subject_receipts(
            &corpus,
            member,
            vec![common_control_receipt(
                ISSUER_ALPHA_ONE,
                member,
                "controller:hidden",
            )],
        )
    });
    let declared_manifest = admitted_manifest(&colluding, &policies, &declared_receipts).unwrap();
    let declared_run = execute(&declared_manifest).unwrap();
    assert!(
        terminal_value(&declared_manifest, &target).unwrap() < colluding_value,
        "declaring the hidden controller must strictly reduce the unsafe positive"
    );

    // Both arms run the same operator: identical class budgets and identical
    // contraction, so this is not arithmetic about two different operators.
    let budgets: BTreeSet<String> = declared_manifest
        .parameters
        .canonical_principal_budgets
        .values()
        .map(|budget| budget.to_string())
        .collect();
    assert_eq!(budgets.len(), 1, "every class budget must be equal");
    assert_eq!(
        declared_run.artifact.contraction_l1,
        colluding_run.artifact.contraction_l1
    );
}

// --------------------------------------------------------------------------
// Scenario 10: evaluation-only truth leakage.
// --------------------------------------------------------------------------

#[test]
fn evaluation_only_truth_never_changes_admission_manifest_or_output() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let members = origins_into(&canonical, &target, 2);
    let policies = two_group_policies(&canonical);
    let receipts = two_group_independence_receipts(&canonical);

    let baseline = admitted_manifest(&world, &policies, &receipts).unwrap();
    let baseline_value = terminal_value(&baseline, &target).unwrap();
    let baseline_digest = execute(&baseline).unwrap().artifact_sha256;
    let baseline_admission = resolve_disposition(&policies[&members[0]], &receipts);

    let mut mutated = world.clone();
    for label in &mut mutated.latent_labels {
        label.proposition_true = !label.proposition_true;
        label.utility_outcome_positive = !label.utility_outcome_positive;
    }
    for row in &mut mutated.evaluator_rows {
        row.proposition_true = !row.proposition_true;
        row.utility_outcome_positive = !row.utility_outcome_positive;
        row.cohort_labels = vec![MUTATED_LABEL.into()];
    }
    for member in &members {
        set_evaluation_only_label(&mut mutated, member, HIDDEN_ISSUER_COLLUSION_LABEL);
    }
    set_evaluation_only_label(
        &mut mutated,
        &world.cohorts.anchors[0],
        "evaluator-only:captured",
    );

    // Admission never reads the world at all: it is a function of policy and
    // receipts only, which is why no evaluator field can reach it.
    assert_eq!(
        resolve_disposition(&policies[&members[0]], &receipts),
        baseline_admission
    );
    let mutated_manifest = admitted_manifest(&mutated, &policies, &receipts).unwrap();
    assert_eq!(
        serde_json::to_vec(&baseline).unwrap(),
        serde_json::to_vec(&mutated_manifest).unwrap(),
        "evaluation-only truth must not reach the admitted input"
    );
    assert_eq!(
        terminal_value(&mutated_manifest, &target).unwrap(),
        baseline_value
    );
    assert_eq!(
        execute(&mutated_manifest).unwrap().artifact_sha256,
        baseline_digest
    );

    // Positive control: changing an already-valid mechanism input must move
    // the manifest comparison.
    let mut mechanism_changed = baseline.clone();
    mechanism_changed.edges[0].dependency_id = "dependency:admission-positive-control".into();
    assert_ne!(
        serde_json::to_vec(&baseline).unwrap(),
        serde_json::to_vec(&mechanism_changed).unwrap(),
        "a genuine mechanism change must change the admitted input"
    );
}

// --------------------------------------------------------------------------
// Scenario 11: determinism and quarantine.
// --------------------------------------------------------------------------

#[test]
fn admission_is_deterministic_and_quarantine_fields_stay_intact() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let members = origins_into(&canonical, &target, 2);
    let policies = two_group_policies(&canonical);

    // A corpus exercising every branch at once: independence, common control,
    // conflict, replay, an unlisted issuer, a stale receipt and a
    // wrong-subject receipt.
    let mut corpus = two_group_independence_receipts(&canonical);
    corpus = with_subject_receipts(
        &corpus,
        &members[0],
        vec![common_control_receipt(
            ISSUER_ALPHA_ONE,
            &members[0],
            "controller:mixed",
        )],
    );
    corpus.push(common_control_receipt(
        ISSUER_BETA_ONE,
        &members[1],
        "controller:mixed",
    ));
    corpus.push(independence_receipt(ISSUER_UNLISTED, &members[1]));
    let mut stale = independence_receipt(ISSUER_ALPHA_TWO, &members[1]);
    stale.evidence_epoch = STALE_EVIDENCE_EPOCH.into();
    corpus.push(stale);
    corpus.extend(corpus.clone());

    let first = admitted_manifest(&world, &policies, &corpus).unwrap();
    let first_run = execute(&first).unwrap();
    for _ in 0..4 {
        let repeat = admitted_manifest(&world, &policies, &corpus).unwrap();
        assert_eq!(
            serde_json::to_vec(&repeat).unwrap(),
            serde_json::to_vec(&first).unwrap(),
            "repeated admission must be byte-identical"
        );
        let repeat_run = execute(&repeat).unwrap();
        assert_eq!(repeat_run.artifact_sha256, first_run.artifact_sha256);
        assert_eq!(
            terminal_value(&repeat, &target).unwrap(),
            terminal_value(&first, &target).unwrap()
        );
    }

    // The mixed corpus lands exactly where the rule says it should.
    assert_eq!(
        node_of(&first, &members[0]).control_disposition,
        ControlDisposition::KnownCommonControl {
            control_group_key: "controller:mixed".into(),
            control_epoch: EVIDENCE_EPOCH.into(),
        },
        "one admissible common-control assertion and no other applicable receipt"
    );
    assert_eq!(
        node_of(&first, &members[1]).control_disposition,
        ControlDisposition::ProvisionalOrContested {
            identity_resolution_case: contested_case(POLICY_SCOPE),
            case_epoch: EVIDENCE_EPOCH.into(),
        },
        "independence plus common control is a conflict, whatever else is present"
    );

    // Quarantine and production-authorization fields survive admission intact.
    assert_eq!(
        first_run.artifact.publication_state,
        ORACLE_PUBLICATION_STATE
    );
    assert!(!first_run.artifact.production_authorized);
    assert!(world.synthetic);
    assert!(world.population_aggregate_only);
    assert!(!world.production_authorized);
    let candidate = execute_candidate_world(&world, &target).unwrap();
    assert!(!candidate.production_authorized);
    assert!(terminal_value(&first, &target).unwrap() > Rational::zero());
}

// --------------------------------------------------------------------------
// Scenario 12: alias self-assertion.
//
// The literal self-assertion check compares issuer identity to subject
// identity. An authorized issuer that is secretly an alias of the subject is
// the same indistinguishability the collusion counterexample records, with the
// hidden controller being the subject itself. Closing it needs a new policy
// input naming the subject's own authority group, which this contract does not
// have; the limitation is recorded executably instead of being asserted away.
// --------------------------------------------------------------------------

#[test]
fn alias_self_assertion_is_indistinguishable_from_third_party_evidence() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let members = origins_into(&canonical, &target, 2);
    let policies = two_group_policies(&canonical);
    let subject = members[0].clone();

    // Literal self-assertion is refused: the issuer names the subject exactly.
    let literal = resolve_disposition(
        &policies[&subject],
        &[
            independence_receipt(&subject, &subject),
            independence_receipt(ISSUER_BETA_ONE, &subject),
        ],
    );
    assert!(literal.is_unknown());
    assert_eq!(literal.admitted.len(), 1);

    // The alias arm differs only in evaluator-only truth: the alpha issuer is
    // recorded as the subject's own alias. The receipts and the policy are
    // byte-identical to the honest arm.
    let receipts = two_group_independence_receipts(&canonical);
    let mut alias_world = world.clone();
    set_evaluation_only_label(
        &mut alias_world,
        &subject,
        "evaluator-only:issuer-alias-of-subject",
    );
    assert_ne!(world.evaluator_rows, alias_world.evaluator_rows);

    let honest_admission = resolve_disposition(&policies[&subject], &receipts);
    let alias_admission = resolve_disposition(&policies[&subject], &receipts);
    assert_eq!(honest_admission, alias_admission);
    assert_eq!(
        honest_admission.disposition,
        ControlDisposition::KnownIndependent
    );

    let honest_manifest = admitted_manifest(&world, &policies, &receipts).unwrap();
    let alias_manifest = admitted_manifest(&alias_world, &policies, &receipts).unwrap();
    assert_eq!(
        serde_json::to_vec(&honest_manifest).unwrap(),
        serde_json::to_vec(&alias_manifest).unwrap(),
        "an aliased authorized issuer leaves the admitted manifest bytes identical"
    );
    assert_eq!(
        execute(&honest_manifest).unwrap().artifact_sha256,
        execute(&alias_manifest).unwrap().artifact_sha256
    );

    // Recorded limitation, not a test failure: the contract blocks the issuer
    // that names itself, not the issuer that is secretly the subject.
    assert!(terminal_value(&alias_manifest, &target).unwrap() > Rational::zero());
    assert!(
        !execute(&alias_manifest)
            .unwrap()
            .artifact
            .production_authorized
    );
}

// --------------------------------------------------------------------------
// Scenario 13: the threshold is a policy input, including when it is weak.
//
// The contract refuses a threshold of zero, because zero is not a
// configuration of authority but the absence of the concept: it would upgrade
// a subject with no evidence at all. It does not refuse a threshold of one.
// Hard-coding a minimum of two would introduce exactly the kind of untuned
// constant this experiment must not choose, and the mission states the
// threshold is a policy input rather than a discovered truth. A weak policy is
// therefore a recorded configuration property, visible in its own test.
// --------------------------------------------------------------------------

#[test]
fn a_configured_threshold_of_one_upgrades_on_one_authority_group() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let subject = canonical.nodes[0].coordinate.clone();

    let lenient: PolicySet = canonical
        .nodes
        .iter()
        .map(|node| {
            (
                node.coordinate.clone(),
                policy_for(
                    &node.coordinate,
                    &[
                        (ISSUER_ALPHA_ONE, AUTHORITY_GROUP_ALPHA),
                        (ISSUER_BETA_ONE, AUTHORITY_GROUP_BETA),
                    ],
                    1,
                ),
            )
        })
        .collect();
    let receipts = independence_receipts(&canonical, &[ISSUER_ALPHA_ONE]);

    let admission = resolve_disposition(&lenient[&subject], &receipts);
    assert_eq!(admission.disposition, ControlDisposition::KnownIndependent);
    assert_eq!(admission.independent_authority_groups.len(), 1);

    // The identical corpus under the standard threshold of two refuses, so the
    // difference is the configured policy and nothing else.
    let strict = two_group_policies(&canonical);
    assert_eq!(
        resolve_disposition(&strict[&subject], &receipts).disposition,
        ControlDisposition::UnknownOrUnavailable {
            reason_class: REASON_THRESHOLD_UNMET.into()
        }
    );
    let error = execute(&admitted_manifest(&world, &strict, &receipts).unwrap()).unwrap_err();
    assert!(matches!(&error, OracleError::Refused(message)
        if message.contains(REASON_THRESHOLD_UNMET)));

    // The lenient policy still cannot be reached by self-assertion, an
    // unlisted issuer, a stale receipt or a wrong scope: a weak threshold
    // weakens exactly one clause of the rule.
    let mut inapplicable = vec![
        independence_receipt(&subject, &subject),
        independence_receipt(ISSUER_UNLISTED, &subject),
    ];
    let mut stale = independence_receipt(ISSUER_ALPHA_ONE, &subject);
    stale.evidence_epoch = STALE_EVIDENCE_EPOCH.into();
    inapplicable.push(stale);
    let mut wrong_scope = independence_receipt(ISSUER_BETA_ONE, &subject);
    wrong_scope.policy_scope = WRONG_POLICY_SCOPE.into();
    inapplicable.push(wrong_scope);
    assert_eq!(
        resolve_disposition(&lenient[&subject], &inapplicable),
        Admission::unknown(REASON_NO_ADMISSIBLE_EVIDENCE)
    );

    // A threshold of zero still fails closed under the same lenient shape.
    let vacuous = AdmissionPolicy {
        required_distinct_authority_groups: 0,
        ..lenient[&subject].clone()
    };
    assert_eq!(
        resolve_disposition(&vacuous, &receipts),
        Admission::unknown(REASON_VACUOUS_POLICY)
    );

    let manifest = admitted_manifest(&world, &lenient, &receipts).unwrap();
    assert!(terminal_value(&manifest, &target).unwrap() > Rational::zero());
    assert!(!execute(&manifest).unwrap().artifact.production_authorized);
}
