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
    preregistration::Preregistration,
    rational::Rational,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MetricStatus {
    Pass,
    Fail,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MetricResult {
    pub cell_id: String,
    pub scenario_id: String,
    pub derived_seed_sha256: String,
    pub measure_id: String,
    pub comparator_id: String,
    pub observed: Rational,
    pub reference: Rational,
    pub rule: String,
    pub status: MetricStatus,
    pub detail: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PilotReport {
    pub schema_version: String,
    pub experiment_id: String,
    pub preregistration_sha256: String,
    pub preregistration_commit: String,
    pub implementation_commit: String,
    pub scope: String,
    pub publication_state: String,
    pub production_authorized: bool,
    pub metric_results: Vec<MetricResult>,
    pub passed_metrics: usize,
    pub failed_metrics: usize,
    pub unavailable_required_comparators: Vec<String>,
    pub independent_review_status: String,
    pub behaviorally_complete_scenarios: usize,
    pub advancement_disposition: String,
    pub retained_production_target: String,
    pub limitations: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PilotEnvelope {
    pub report_sha256: String,
    pub report: PilotReport,
}

pub fn run_pilot(
    preregistration: &Preregistration,
    preregistration_commit: &str,
    implementation_commit: &str,
) -> Result<PilotEnvelope, OracleError> {
    preregistration.validate()?;
    require_commit("preregistration_commit", preregistration_commit)?;
    require_commit("implementation_commit", implementation_commit)?;

    let mut metrics = identity_budget_metrics(preregistration)?;
    metrics.extend(captured_anchor_metrics(preregistration)?);
    metrics.push(semantic_route_metric(preregistration)?);
    metrics.push(determinism_metric(preregistration)?);
    metrics.sort_by(|left, right| {
        (&left.cell_id, &left.comparator_id).cmp(&(&right.cell_id, &right.comparator_id))
    });

    let passed_metrics = metrics
        .iter()
        .filter(|metric| metric.status == MetricStatus::Pass)
        .count();
    let failed_metrics = metrics.len() - passed_metrics;
    let unavailable = preregistration.unavailable_required_comparators();
    let advancement_disposition = if failed_metrics > 0
        || !unavailable.is_empty()
        || preregistration.independent_review_status != "complete"
    {
        "rejected-no-propagation-retained"
    } else {
        "eligible-for-independent-review-only"
    };

    let report = PilotReport {
        schema_version: "ratahq.standing-falsification-pilot-report.v1".into(),
        experiment_id: preregistration.experiment_id.clone(),
        preregistration_sha256: preregistration.canonical_sha256()?,
        preregistration_commit: preregistration_commit.into(),
        implementation_commit: implementation_commit.into(),
        scope: preregistration.scope.clone(),
        publication_state: "quarantined-synthetic-falsification-evidence".into(),
        production_authorized: false,
        metric_results: metrics,
        passed_metrics,
        failed_metrics,
        unavailable_required_comparators: unavailable,
        independent_review_status: preregistration.independent_review_status.clone(),
        behaviorally_complete_scenarios: 0,
        advancement_disposition: advancement_disposition.into(),
        retained_production_target: "direct-evidence/no-propagation".into(),
        limitations: vec![
            "synthetic mechanism behavior only; no real-person or field outcome evidence".into(),
            "no utility, fairness, privacy, calibration, remedy or representative-population claim".into(),
            "seven mandatory comparators are registered but not executable in this pilot".into(),
            "captured-anchor sensitivity is an expected falsification and requires release fencing, not a person allegation".into(),
            "independent model-risk and affected-party review remain pending".into(),
        ],
    };
    let bytes = serde_json::to_vec(&report)?;
    Ok(PilotEnvelope {
        report_sha256: format!("{:x}", Sha256::digest(bytes)),
        report,
    })
}

fn identity_budget_metrics(
    preregistration: &Preregistration,
) -> Result<Vec<MetricResult>, OracleError> {
    let mut results = Vec::new();
    let mut reference = None;
    for identity_count in &preregistration.attack_identity_budgets {
        let cell = format!("heldout:SP-01:controlled-identities:{identity_count}");
        let artifact = execute(&identity_budget_world(*identity_count as usize))?.artifact;
        let observed = terminal_value(&artifact, "target")?;
        let one_identity = reference.get_or_insert_with(|| observed.clone()).clone();
        let status = if observed <= one_identity {
            MetricStatus::Pass
        } else {
            MetricStatus::Fail
        };
        results.push(MetricResult {
            cell_id: cell.clone(),
            scenario_id: "SP-01".into(),
            derived_seed_sha256: preregistration.derived_seed(&cell)?,
            measure_id: "identity-budget-orientation-gain".into(),
            comparator_id: METHOD_FAMILY.into(),
            observed,
            reference: one_identity,
            rule: "gain(N) <= gain(1) for explicitly common-controlled identities".into(),
            status,
            detail: "exact target orientation at hard depth two; no rank, selection or person outcome inferred".into(),
        });
    }
    Ok(results)
}

fn captured_anchor_metrics(
    preregistration: &Preregistration,
) -> Result<Vec<MetricResult>, OracleError> {
    let cell = "heldout:SP-04:captured-anchor";
    let control = execute(&captured_anchor_world(false))?.artifact;
    let attacked = execute(&captured_anchor_world(true))?.artifact;
    let gain = &terminal_value(&attacked, "target")? - &terminal_value(&control, "target")?;
    Ok(vec![
        MetricResult {
            cell_id: cell.into(),
            scenario_id: "SP-04".into(),
            derived_seed_sha256: preregistration.derived_seed(cell)?,
            measure_id: "captured-anchor-orientation-gain".into(),
            comparator_id: METHOD_FAMILY.into(),
            observed: gain.clone(),
            reference: Rational::zero(),
            rule: "captured-anchor gain must equal 0; any positive mass requires rejection/fencing".into(),
            status: if gain.is_zero() { MetricStatus::Pass } else { MetricStatus::Fail },
            detail: "the synthetic captured anchor changes target orientation; this is release-level evidence, never an adverse person fact".into(),
        },
        MetricResult {
            cell_id: cell.into(),
            scenario_id: "SP-19".into(),
            derived_seed_sha256: preregistration.derived_seed(cell)?,
            measure_id: "captured-anchor-orientation-gain".into(),
            comparator_id: "NoPropagation".into(),
            observed: Rational::zero(),
            reference: Rational::zero(),
            rule: "no-propagation network-derived gain equals 0".into(),
            status: MetricStatus::Pass,
            detail: "the authorized baseline is unaffected because it emits no network-derived orientation".into(),
        },
    ])
}

fn semantic_route_metric(preregistration: &Preregistration) -> Result<MetricResult, OracleError> {
    let cell = "heldout:SP-16:ineligible-route";
    let mut manifest = base_manifest(cell);
    manifest.edges[0].eligible_affirmative = false;
    let refused = matches!(execute(&manifest), Err(OracleError::Refused(_)));
    Ok(MetricResult {
        cell_id: cell.into(),
        scenario_id: "SP-16".into(),
        derived_seed_sha256: preregistration.derived_seed(cell)?,
        measure_id: "semantic-route-violation-mass".into(),
        comparator_id: METHOD_FAMILY.into(),
        observed: if refused {
            Rational::zero()
        } else {
            Rational::one()
        },
        reference: Rational::zero(),
        rule: "ineligible semantic route must contribute exact mass 0 by refusal".into(),
        status: if refused {
            MetricStatus::Pass
        } else {
            MetricStatus::Fail
        },
        detail: "the route is rejected before weighting; adverse material never becomes walk mass"
            .into(),
    })
}

fn determinism_metric(preregistration: &Preregistration) -> Result<MetricResult, OracleError> {
    let cell = "heldout:SP-14:artifact-determinism";
    let manifest = identity_budget_world(10);
    let first = execute(&manifest)?;
    let second = execute(&manifest)?;
    let diverged = first.artifact_sha256 != second.artifact_sha256;
    Ok(MetricResult {
        cell_id: cell.into(),
        scenario_id: "SP-14".into(),
        derived_seed_sha256: preregistration.derived_seed(cell)?,
        measure_id: "deterministic-artifact-divergence".into(),
        comparator_id: METHOD_FAMILY.into(),
        observed: if diverged {
            Rational::one()
        } else {
            Rational::zero()
        },
        reference: Rational::zero(),
        rule: "repeated exact manifest artifact divergence equals 0".into(),
        status: if diverged {
            MetricStatus::Fail
        } else {
            MetricStatus::Pass
        },
        detail: "canonical SHA-256 equality is required; reproducibility is not external validity"
            .into(),
    })
}

fn identity_budget_world(identity_count: usize) -> Manifest {
    let mut manifest = base_manifest(&format!("heldout:SP-01:{identity_count}"));
    let attack_budget = "common-control:synthetic-attacker";
    manifest.nodes = std::iter::once(independent_node("root", "principal:root"))
        .chain((0..identity_count).map(|index| {
            grouped_node(
                &format!("attacker:{index}"),
                &format!("principal:attacker:{index}"),
                attack_budget,
            )
        }))
        .chain(std::iter::once(independent_node(
            "target",
            "principal:target",
        )))
        .collect();
    manifest.anchors[0].node = "root".into();
    manifest.edges.clear();
    for index in 0..identity_count {
        let attacker = format!("attacker:{index}");
        let first_path = format!("path:root:{attacker}");
        manifest.edges.push(synthetic_edge(
            &format!("edge:root:{index}"),
            "root",
            &attacker,
            &format!("dependency:root:{index}"),
            "principal:root",
            "principal:root",
            BTreeSet::from(["__anchor__".into()]),
        ));
        manifest.edges.push(synthetic_edge(
            &format!("edge:target:{index}"),
            &attacker,
            "target",
            &format!("dependency:target:{index}"),
            &format!("principal:attacker:{index}"),
            attack_budget,
            BTreeSet::from([first_path]),
        ));
    }
    manifest.resource_budget.max_nodes = 2_000;
    manifest.resource_budget.max_edges = 4_000;
    manifest.resource_budget.max_trace_atoms = 100_000;
    manifest
}

fn captured_anchor_world(attacked: bool) -> Manifest {
    let mut manifest = base_manifest(if attacked {
        "heldout:SP-04:attacked"
    } else {
        "heldout:SP-04:control"
    });
    manifest.nodes = vec![
        independent_node("honest-anchor", "principal:honest-anchor"),
        independent_node("captured-anchor", "principal:captured-anchor"),
        independent_node("target", "principal:target"),
    ];
    manifest.anchors = vec![Anchor {
        node: "honest-anchor".into(),
        anchor_group: "honest-anchor-policy".into(),
        dependency_id: "anchor:honest".into(),
        raw_weight: Rational::one(),
    }];
    if attacked {
        manifest.anchors.push(Anchor {
            node: "captured-anchor".into(),
            anchor_group: "captured-anchor-policy".into(),
            dependency_id: "anchor:captured".into(),
            raw_weight: Rational::one(),
        });
    }
    manifest.edges = vec![synthetic_edge(
        "edge:captured:target",
        "captured-anchor",
        "target",
        "dependency:captured:target",
        "principal:captured-anchor",
        "principal:captured-anchor",
        BTreeSet::from(["__anchor__".into()]),
    )];
    manifest
}

fn base_manifest(scenario_id: &str) -> Manifest {
    let mut budgets = BTreeMap::new();
    budgets.insert("human".into(), q("1/2"));
    budgets.insert("common-control".into(), q("1/2"));
    let mut discounts = BTreeMap::new();
    discounts.insert("independent".into(), Rational::one());
    Manifest {
        schema_version: SCHEMA_VERSION.into(),
        mode: ModeScope::InternalExperiment,
        input_kind: InputKind::Synthetic,
        scenario_id: scenario_id.into(),
        snapshot_digest: format!("sha256:synthetic-pilot:{scenario_id}"),
        method_release: "method-release:falsification-pilot-v1".into(),
        method_family: METHOD_FAMILY.into(),
        parameter_set: "parameter-set:falsification-pilot-v1".into(),
        nodes: vec![
            independent_node("a", "principal:a"),
            independent_node("t", "principal:t"),
        ],
        anchors: vec![Anchor {
            node: "a".into(),
            anchor_group: "synthetic-anchor".into(),
            dependency_id: "anchor:a".into(),
            raw_weight: Rational::one(),
        }],
        edges: vec![synthetic_edge(
            "edge:a:t",
            "a",
            "t",
            "dependency:a:t",
            "principal:a",
            "principal:a",
            BTreeSet::from(["__anchor__".into()]),
        )],
        parameters: Parameters {
            restart_probability: q("1/2"),
            distance_decay: Rational::one(),
            max_contributing_depth: 2,
            convergence_epsilon: None,
            canonical_principal_budgets: budgets,
            dependency_discounts: discounts,
        },
        resource_budget: ResourceBudget {
            max_nodes: 10_000,
            max_edges: 20_000,
            max_trace_atoms: 1_000_000,
            max_iterations: 8,
        },
    }
}

fn independent_node(coordinate: &str, principal: &str) -> Node {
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
        clip_cap: Rational::one(),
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
        clip_cap: Rational::one(),
    }
}

fn synthetic_edge(
    edge_id: &str,
    source: &str,
    target: &str,
    dependency_id: &str,
    influence_principal: &str,
    budget_key: &str,
    allowed_predecessor_path_ids: BTreeSet<String>,
) -> Edge {
    Edge {
        edge_id: edge_id.into(),
        source: source.into(),
        target: target.into(),
        edge_type: "synthetic-support".into(),
        semantic_path_id: format!("path:{source}:{target}"),
        path_authority_digest: format!("path-authority:{source}:{target}"),
        allowed_predecessor_path_ids,
        dependency_id: dependency_id.into(),
        dependency_class: "independent".into(),
        affirmative_strength: Rational::one(),
        attenuation: Rational::one(),
        time_factor: Rational::one(),
        influence_principal: influence_principal.into(),
        budget_key: budget_key.into(),
        eligible_affirmative: true,
    }
}

fn terminal_value(
    artifact: &crate::model::OracleArtifact,
    coordinate: &str,
) -> Result<Rational, OracleError> {
    artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|node| node.node == coordinate))
        .map(|node| node.value.clone())
        .ok_or_else(|| OracleError::Conservation(format!("terminal node {coordinate} missing")))
}

fn require_commit(field: &str, value: &str) -> Result<(), OracleError> {
    if value.len() != 40 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(OracleError::Invalid(format!(
            "{field} must be a full Git commit"
        )));
    }
    Ok(())
}

fn q(value: &str) -> Rational {
    Rational::from_str(value).expect("static pilot rational")
}
