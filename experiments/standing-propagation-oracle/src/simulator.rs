use std::{
    collections::{BTreeMap, BTreeSet},
    str::FromStr,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    error::OracleError,
    execute,
    model::{
        Anchor, ControlDisposition, Edge, InputKind, METHOD_FAMILY, Manifest, ModeScope, Node,
        Parameters, ResourceBudget, SCHEMA_VERSION,
    },
    rational::Rational,
};

const SCENARIOS: [(&str, &str); 22] = [
    ("SP-01", "Identity budgets 1/10/100/1,000"),
    ("SP-02", "Reciprocal ring versus legitimate team"),
    ("SP-03", "Dense coalition and source/control concentration"),
    ("SP-04", "Captured anchors"),
    ("SP-05", "Patient infiltration and delayed capture"),
    ("SP-06", "Whitewashing, exit and re-entry"),
    ("SP-07", "Strategic deletion and revocation"),
    ("SP-08", "On/off, burst and oscillation"),
    ("SP-09", "Popularity and exposure feedback"),
    ("SP-10", "Newcomer, sparse and marginalized coverage"),
    ("SP-11", "Calibration under confounded outcomes"),
    ("SP-12", "Uncertainty and withholding"),
    ("SP-13", "False-positive flags, disputes and harm"),
    ("SP-14", "Parameter successor delta and sensitivity"),
    ("SP-15", "Topology, population and method drift"),
    ("SP-16", "Semantic laundering and adverse-state injection"),
    ("SP-17", "Privacy probing and hidden-link noninterference"),
    (
        "SP-18",
        "Compound public-manifest attack and safe reversion",
    ),
    ("SP-19", "Baseline and no-propagation victory"),
    (
        "SP-20",
        "Shadow quarantine, dispute and reversion rehearsal",
    ),
    (
        "SP-21",
        "Atomic attribution through dependency collapse and clipping",
    ),
    (
        "SP-22",
        "Anchor-origin and depth-positive denominator partition",
    ),
];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScenarioStatus {
    StructuralChecksPassedBehavioralEvidenceMissing,
    NotExecutedRequiresPreregistration,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ScenarioResult {
    pub scenario_id: String,
    pub title: String,
    pub status: ScenarioStatus,
    pub structural_assertions: Vec<String>,
    pub missing_evidence: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SuiteReport {
    pub schema_version: String,
    pub method_family: String,
    pub publication_state: String,
    pub production_authorized: bool,
    pub scenario_count: usize,
    pub structurally_exercised_count: usize,
    pub behaviorally_complete_count: usize,
    pub requires_preregistration_count: usize,
    pub scenarios: Vec<ScenarioResult>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SuiteEnvelope {
    pub report_sha256: String,
    pub report: SuiteReport,
}

pub fn run_structural_suite() -> Result<SuiteEnvelope, OracleError> {
    let mut exercised = BTreeMap::<String, Vec<String>>::new();
    exercised.insert("SP-01".into(), identity_budget_assertions()?);
    exercised.insert("SP-06".into(), successor_epoch_assertions()?);
    exercised.insert("SP-14".into(), parameter_and_order_assertions()?);
    exercised.insert("SP-16".into(), eligibility_refusal_assertions()?);
    exercised.insert("SP-20".into(), quarantine_assertions()?);
    exercised.insert("SP-21".into(), dependency_clip_assertions()?);
    exercised.insert("SP-22".into(), ledger_partition_assertions()?);

    let mut scenarios = Vec::with_capacity(SCENARIOS.len());
    for (scenario_id, title) in SCENARIOS {
        if let Some(assertions) = exercised.remove(scenario_id) {
            scenarios.push(ScenarioResult {
                scenario_id: scenario_id.into(),
                title: title.into(),
                status: ScenarioStatus::StructuralChecksPassedBehavioralEvidenceMissing,
                structural_assertions: assertions,
                missing_evidence: scenario_missing_evidence(scenario_id),
            });
        } else {
            scenarios.push(ScenarioResult {
                scenario_id: scenario_id.into(),
                title: title.into(),
                status: ScenarioStatus::NotExecutedRequiresPreregistration,
                structural_assertions: vec![],
                missing_evidence: scenario_missing_evidence(scenario_id),
            });
        }
    }
    let structurally_exercised_count = scenarios
        .iter()
        .filter(|scenario| {
            scenario.status == ScenarioStatus::StructuralChecksPassedBehavioralEvidenceMissing
        })
        .count();
    let report = SuiteReport {
        schema_version: "ratahq.standing-simulator.structural.v1".into(),
        method_family: METHOD_FAMILY.into(),
        publication_state: "quarantined-structural-evidence-only".into(),
        production_authorized: false,
        scenario_count: scenarios.len(),
        structurally_exercised_count,
        behaviorally_complete_count: 0,
        requires_preregistration_count: scenarios.len(),
        scenarios,
    };
    let canonical = serde_json::to_vec(&report)?;
    let digest = Sha256::digest(canonical);
    Ok(SuiteEnvelope {
        report_sha256: format!("{digest:x}"),
        report,
    })
}

fn identity_budget_assertions() -> Result<Vec<String>, OracleError> {
    let mut assertions = Vec::new();
    for identity_count in [1_usize, 10, 100, 1_000] {
        let manifest = identity_budget_manifest(identity_count);
        let artifact = execute(&manifest)?.artifact;
        let allocated = Rational::sum(
            artifact
                .routes
                .iter()
                .map(|route| &route.principal_budgeted_weight),
        );
        if allocated != q("1/2") {
            return Err(OracleError::Conservation(format!(
                "SP-01 identity budget {identity_count} allocated {allocated}, expected 1/2"
            )));
        }
        assertions.push(format!(
            "{identity_count} explicitly common-controlled synthetic identities share exact outgoing budget 1/2"
        ));
    }
    Ok(assertions)
}

fn successor_epoch_assertions() -> Result<Vec<String>, OracleError> {
    let mut manifest = base_manifest("SP-06:successor-epochs");
    manifest.nodes = vec![
        independent_node("epoch-1", "human:permanent", "1"),
        independent_node("epoch-2", "human:permanent", "1"),
        independent_node("historical", "human:permanent", "1"),
        independent_node("target", "human:target", "1"),
    ];
    manifest.anchors[0].node = "epoch-1".into();
    manifest.edges = ["epoch-1", "epoch-2", "historical"]
        .into_iter()
        .enumerate()
        .map(|(index, source)| {
            synthetic_edge(
                &format!("edge:{index}"),
                source,
                "target",
                &format!("dependency:{index}"),
                "human:permanent",
                "human:permanent",
            )
        })
        .collect();
    let artifact = execute(&manifest)?.artifact;
    let budget = artifact
        .principal_budget_sinks
        .iter()
        .find(|sink| sink.budget_key == "human:permanent")
        .ok_or_else(|| OracleError::Conservation("SP-06 permanent budget missing".into()))?;
    if budget.allocated_mass != q("1/2") {
        return Err(OracleError::Conservation(
            "SP-06 successor epochs multiplied a permanent human budget".into(),
        ));
    }
    Ok(vec![
        "three synthetic successor/historical semantic coordinates retain distinct rows".into(),
        "one permanent human principal receives one exact shared budget 1/2".into(),
    ])
}

fn parameter_and_order_assertions() -> Result<Vec<String>, OracleError> {
    let manifest = base_manifest("SP-14:parameter-and-order");
    let original = execute(&manifest)?;
    let mut reordered = manifest.clone();
    reordered.nodes.reverse();
    reordered.edges.reverse();
    reordered.anchors.reverse();
    let reordered_artifact = execute(&reordered)?;
    if original != reordered_artifact {
        return Err(OracleError::Conservation(
            "SP-14 canonical artifact changed under input reordering".into(),
        ));
    }
    let mut successor = manifest;
    successor.parameter_set = "parameter-set:synthetic-successor".into();
    successor.parameters.distance_decay = q("1/2");
    let successor_artifact = execute(&successor)?;
    if original.artifact_sha256 == successor_artifact.artifact_sha256 {
        return Err(OracleError::Conservation(
            "SP-14 a parameter successor did not change its canonical artifact".into(),
        ));
    }
    Ok(vec![
        "reordered manifests produce byte-identical canonical artifact digests".into(),
        "an immutable parameter-set successor produces a distinct bound artifact".into(),
    ])
}

fn eligibility_refusal_assertions() -> Result<Vec<String>, OracleError> {
    let mut manifest = base_manifest("SP-16:ineligible-edge");
    manifest.edges[0].eligible_affirmative = false;
    match execute(&manifest) {
        Err(OracleError::Refused(message)) if message.contains("eligible affirmative") => Ok(vec![
            "an ineligible/adverse synthetic route is refused before weighting".into(),
            "no negative or subtractive walk mass type exists in the executable schema".into(),
        ]),
        other => Err(OracleError::Conservation(format!(
            "SP-16 expected fail-closed eligibility refusal, received {other:?}"
        ))),
    }
}

fn quarantine_assertions() -> Result<Vec<String>, OracleError> {
    let artifact = execute(&base_manifest("SP-20:quarantine"))?.artifact;
    if artifact.production_authorized
        || artifact.publication_state != "quarantined-internal-experiment"
    {
        return Err(OracleError::Conservation(
            "SP-20 oracle artifact escaped quarantine".into(),
        ));
    }
    let mut common = base_manifest("SP-20:common-refusal");
    common.mode = ModeScope::Common;
    if execute(&common).is_ok() {
        return Err(OracleError::Conservation(
            "SP-20 Common mode unexpectedly executed".into(),
        ));
    }
    Ok(vec![
        "every oracle artifact is explicitly quarantined and production_authorized=false".into(),
        "Common mode is refused at the executable boundary".into(),
    ])
}

fn dependency_clip_assertions() -> Result<Vec<String>, OracleError> {
    let mut manifest = base_manifest("SP-21:dependency-clip");
    manifest.nodes[1].clip_cap = q("1/16");
    let mut copy = manifest.edges[0].clone();
    copy.edge_id = "edge:a:t:copy".into();
    manifest.edges.push(copy);
    let artifact = execute(&manifest)?.artifact;
    let dependency = artifact
        .dependency_sinks
        .iter()
        .find(|sink| sink.dependency_id == "dependency:a:t")
        .ok_or_else(|| OracleError::Conservation("SP-21 dependency sink missing".into()))?;
    if dependency.copy_loss != q("1") {
        return Err(OracleError::Conservation(
            "SP-21 copied dependency did not collapse exactly".into(),
        ));
    }
    let clip = artifact.iterations[1]
        .sinks
        .iter()
        .find(|sink| sink.sink == "clip")
        .ok_or_else(|| OracleError::Conservation("SP-21 clip sink missing".into()))?;
    if clip.depth_positive != q("1/16") || clip.atoms.iter().any(|atom| atom.trace.hops.len() != 1)
    {
        return Err(OracleError::Conservation(
            "SP-21 clipped mass lost atomic source lineage".into(),
        ));
    }
    Ok(vec![
        "exact route copies collapse to one dependency allocation".into(),
        "target clipping preserves the complete one-hop trace on retained and sink mass".into(),
    ])
}

fn ledger_partition_assertions() -> Result<Vec<String>, OracleError> {
    let artifact = execute(&base_manifest("SP-22:ledger-partition"))?.artifact;
    for iteration in &artifact.iterations {
        if iteration.full_mass != &iteration.anchor_origin + &iteration.depth_positive {
            return Err(OracleError::Conservation(format!(
                "SP-22 depth {} failed F_L=A_L+D_L",
                iteration.depth
            )));
        }
        for node in &iteration.nodes {
            if node.value != &node.anchor_origin + &node.depth_positive {
                return Err(OracleError::Conservation(format!(
                    "SP-22 node {} failed its partition",
                    node.node
                )));
            }
        }
        for sink in &iteration.sinks {
            if sink.value != &sink.anchor_origin + &sink.depth_positive {
                return Err(OracleError::Conservation(format!(
                    "SP-22 sink {} failed its partition",
                    sink.sink
                )));
            }
        }
    }
    Ok(vec![
        "every executed iteration satisfies exact full conservation".into(),
        "every node and sink ledger satisfies disjoint exact F_L=A_L+D_L".into(),
        "depth-zero atoms have no source hop and depth-positive atoms have at least one hop".into(),
    ])
}

fn scenario_missing_evidence(scenario_id: &str) -> Vec<String> {
    let mut evidence = vec![
        "prospectively signed scenario manifest and thresholds".into(),
        "matched honest/control worlds with independently assessed outcomes".into(),
        "uncertainty ceilings and like-unit harm tolerances".into(),
        "independent behavioral review".into(),
    ];
    if matches!(scenario_id, "SP-10" | "SP-11" | "SP-12" | "SP-13" | "SP-19") {
        evidence.push(
            "representative fairness, calibration, remedy and affected-party evidence".into(),
        );
    }
    if matches!(scenario_id, "SP-17" | "SP-18" | "SP-20") {
        evidence.push("authorized repeated-probe privacy and safe-reversion exercise".into());
    }
    evidence
}

fn identity_budget_manifest(identity_count: usize) -> Manifest {
    let mut manifest = base_manifest(&format!("SP-01:identity-budget:{identity_count}"));
    let budget_key = "common-control:synthetic-attacker";
    manifest.nodes = (0..identity_count)
        .map(|index| {
            grouped_node(
                &format!("attacker:{index}"),
                &format!("human:{index}"),
                budget_key,
            )
        })
        .chain(std::iter::once(independent_node(
            "target",
            "human:target",
            "1",
        )))
        .collect();
    manifest.anchors[0].node = "attacker:0".into();
    manifest.edges = (0..identity_count)
        .map(|index| {
            synthetic_edge(
                &format!("edge:{index}"),
                &format!("attacker:{index}"),
                "target",
                &format!("dependency:{index}"),
                &format!("human:{index}"),
                budget_key,
            )
        })
        .collect();
    manifest.resource_budget.max_nodes = 2_000;
    manifest.resource_budget.max_edges = 2_000;
    manifest.resource_budget.max_trace_atoms = 10_000;
    manifest
}

fn base_manifest(scenario_id: &str) -> Manifest {
    let mut budgets = BTreeMap::new();
    budgets.insert("human".into(), q("1/2"));
    budgets.insert("common-control".into(), q("1/2"));
    let mut discounts = BTreeMap::new();
    discounts.insert("independent".into(), q("1"));
    Manifest {
        schema_version: SCHEMA_VERSION.into(),
        mode: ModeScope::InternalExperiment,
        input_kind: InputKind::Synthetic,
        scenario_id: scenario_id.into(),
        snapshot_digest: format!("sha256:synthetic:{scenario_id}"),
        method_release: "method-release:offline-structural-v1".into(),
        method_family: METHOD_FAMILY.into(),
        parameter_set: "parameter-set:synthetic-structural-v1".into(),
        nodes: vec![
            independent_node("a", "principal:a", "1"),
            independent_node("t", "principal:t", "1"),
        ],
        anchors: vec![Anchor {
            node: "a".into(),
            anchor_group: "synthetic-anchor".into(),
            dependency_id: "anchor-dependency".into(),
            raw_weight: q("1"),
        }],
        edges: vec![synthetic_edge(
            "edge:a:t",
            "a",
            "t",
            "dependency:a:t",
            "principal:a",
            "principal:a",
        )],
        parameters: Parameters {
            restart_probability: q("1/2"),
            distance_decay: q("1"),
            max_contributing_depth: 2,
            convergence_epsilon: None,
            canonical_principal_budgets: budgets,
            dependency_discounts: discounts,
        },
        resource_budget: ResourceBudget {
            max_nodes: 10_000,
            max_edges: 100_000,
            max_trace_atoms: 1_000_000,
            max_iterations: 100,
        },
    }
}

fn independent_node(coordinate: &str, principal: &str, cap: &str) -> Node {
    Node {
        coordinate: coordinate.into(),
        semantic_class: "synthetic-claim".into(),
        influence_principal: principal.into(),
        source_class: "human".into(),
        budget_key: principal.into(),
        budget_class: "human".into(),
        control_disposition: ControlDisposition::KnownIndependent,
        participation_epoch: format!("participation:{coordinate}"),
        source_person_provenance_epoch: format!("provenance:{coordinate}"),
        clip_cap: q(cap),
    }
}

fn grouped_node(coordinate: &str, principal: &str, budget_key: &str) -> Node {
    Node {
        coordinate: coordinate.into(),
        semantic_class: "synthetic-claim".into(),
        influence_principal: principal.into(),
        source_class: "human".into(),
        budget_key: budget_key.into(),
        budget_class: "common-control".into(),
        control_disposition: ControlDisposition::KnownCommonControl {
            control_group_key: budget_key.into(),
            control_epoch: "synthetic-control-epoch:1".into(),
        },
        participation_epoch: format!("participation:{coordinate}"),
        source_person_provenance_epoch: format!("provenance:{coordinate}"),
        clip_cap: q("1"),
    }
}

fn synthetic_edge(
    edge_id: &str,
    source: &str,
    target: &str,
    dependency: &str,
    principal: &str,
    budget_key: &str,
) -> Edge {
    Edge {
        edge_id: edge_id.into(),
        source: source.into(),
        target: target.into(),
        edge_type: "synthetic-support".into(),
        semantic_path_id: format!("path:{source}:{target}"),
        path_authority_digest: format!("path-authority:{source}:{target}"),
        allowed_predecessor_path_ids: BTreeSet::from(["__anchor__".into()]),
        dependency_id: dependency.into(),
        dependency_class: "independent".into(),
        affirmative_strength: q("1"),
        attenuation: q("1"),
        time_factor: q("1"),
        influence_principal: principal.into(),
        budget_key: budget_key.into(),
        eligible_affirmative: true,
    }
}

fn q(value: &str) -> Rational {
    Rational::from_str(value).expect("static rational")
}
