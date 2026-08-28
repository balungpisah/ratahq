use ratahq_standing_propagation_oracle::{
    comparators::{
        COMPARATOR_EXECUTION_POLICY_VERSION, COMPARATOR_INPUT_SCHEMA, COMPARATOR_METHOD_VERSION,
        COMPARATOR_OUTPUT_SCHEMA, COMPARATOR_PUBLICATION_STATE, ComparatorAnchor, ComparatorInput,
        ComparatorMethod, ComparatorParameters, DirectObservation, MAX_COMPARATOR_NODES,
        MAX_COMPARATOR_OBSERVATIONS, MAX_PATH_DEPTH, MAX_PATH_EXPANSIONS, MAX_PPR_ITERATIONS, run,
        run_all,
    },
    rational::Rational,
};

fn r(numerator: i64, denominator: i64) -> Rational {
    Rational::new(numerator, denominator)
}

fn observation(
    source: &str,
    target: &str,
    dependency_id: &str,
    positive: i64,
    negative: i64,
) -> DirectObservation {
    DirectObservation {
        source: source.into(),
        target: target.into(),
        dependency_id: dependency_id.into(),
        positive: r(positive, 1),
        negative: r(negative, 1),
        eligible_affirmative: true,
        missing_reason: None,
    }
}

fn base(method: ComparatorMethod) -> ComparatorInput {
    ComparatorInput {
        schema_version: COMPARATOR_INPUT_SCHEMA.into(),
        method,
        nodes: vec![
            "observer".into(),
            "anchor".into(),
            "middle".into(),
            "target".into(),
        ],
        anchors: vec![ComparatorAnchor {
            node: "anchor".into(),
            weight: Rational::one(),
        }],
        focal_observer: "observer".into(),
        target_node: "target".into(),
        observations: Vec::new(),
        parameters: ComparatorParameters::none(),
    }
}

#[test]
fn validation_rejects_malformed_contract_inputs() {
    let mut duplicate_node = base(ComparatorMethod::ZeroStart);
    duplicate_node.nodes.push("target".into());
    assert!(
        run(&duplicate_node)
            .unwrap_err()
            .to_string()
            .contains("unique")
    );

    let mut unknown = base(ComparatorMethod::ZeroStart);
    unknown
        .observations
        .push(observation("ghost", "target", "d", 1, 0));
    assert!(
        run(&unknown)
            .unwrap_err()
            .to_string()
            .contains("unknown node")
    );

    let mut negative = base(ComparatorMethod::DirectEvidenceOnly);
    negative.observations.push(DirectObservation {
        negative: r(-1, 1),
        ..observation("observer", "target", "negative", 1, 0)
    });
    assert!(
        run(&negative)
            .unwrap_err()
            .to_string()
            .contains("nonnegative")
    );

    let mut missing_payload = base(ComparatorMethod::DirectEvidenceOnly);
    missing_payload.observations.push(DirectObservation {
        missing_reason: Some("withheld".into()),
        ..observation("observer", "target", "missing", 1, 0)
    });
    assert!(
        run(&missing_payload)
            .unwrap_err()
            .to_string()
            .contains("cannot carry evidence")
    );

    let mut conflict = base(ComparatorMethod::DirectEvidenceOnly);
    conflict.observations = vec![
        observation("observer", "target", "shared", 1, 0),
        observation("observer", "target", "shared", 2, 0),
    ];
    assert!(
        run(&conflict)
            .unwrap_err()
            .to_string()
            .contains("conflicting")
    );

    let mut incompatible = base(ComparatorMethod::ZeroStart);
    incompatible.parameters = ComparatorParameters::bounded_path(2);
    assert!(
        run(&incompatible)
            .unwrap_err()
            .to_string()
            .contains("received parameters")
    );

    let mut bad_ppr = base(ComparatorMethod::PlainPprEigenTrust);
    bad_ppr.parameters = ComparatorParameters::ppr(Rational::zero(), 1);
    assert!(run(&bad_ppr).unwrap_err().to_string().contains("(0,1]"));

    let mut bad_path = base(ComparatorMethod::BoundedDepthPath);
    bad_path.parameters = ComparatorParameters::bounded_path(0);
    assert!(run(&bad_path).unwrap_err().to_string().contains("positive"));

    let mut too_many_nodes = base(ComparatorMethod::ZeroStart);
    too_many_nodes.nodes = vec!["over-cap".into(); MAX_COMPARATOR_NODES + 1];
    assert!(
        run(&too_many_nodes)
            .unwrap_err()
            .to_string()
            .contains("resource cap")
    );

    let mut too_many_observations = base(ComparatorMethod::ZeroStart);
    too_many_observations.observations =
        vec![observation("observer", "target", "repeated", 1, 0); MAX_COMPARATOR_OBSERVATIONS + 1];
    assert!(
        run(&too_many_observations)
            .unwrap_err()
            .to_string()
            .contains("resource cap")
    );

    let mut too_many_iterations = base(ComparatorMethod::PlainPprEigenTrust);
    too_many_iterations.parameters = ComparatorParameters::ppr(r(1, 2), MAX_PPR_ITERATIONS + 1);
    assert!(
        run(&too_many_iterations)
            .unwrap_err()
            .to_string()
            .contains("resource cap")
    );

    let mut too_deep = base(ComparatorMethod::BoundedDepthPath);
    too_deep.parameters = ComparatorParameters::bounded_path(MAX_PATH_DEPTH + 1);
    assert!(
        run(&too_deep)
            .unwrap_err()
            .to_string()
            .contains("resource cap")
    );
}

#[test]
fn nonpropagating_formulas_are_exact_and_explicit() {
    let evidence = vec![observation("observer", "target", "direct", 3, 1)];

    let mut zero = base(ComparatorMethod::ZeroStart);
    zero.observations = evidence.clone();
    let zero = run(&zero).unwrap();
    assert_eq!(zero.orientation, None);
    assert_eq!(zero.uncertainty, Rational::one());
    assert_eq!(zero.p_total, Rational::zero());
    assert!(zero.abstained);

    let mut direct = base(ComparatorMethod::DirectEvidenceOnly);
    direct.observations = evidence.clone();
    let direct = run(&direct).unwrap();
    assert_eq!(direct.orientation, Some(r(3, 4)));
    assert_eq!(direct.uncertainty, r(1, 5));
    assert_eq!((direct.p_total, direct.n_total), (r(3, 1), r(1, 1)));
    assert!(!direct.abstained);

    let mut bayesian = base(ComparatorMethod::BayesianDirect);
    bayesian.observations = evidence.clone();
    let bayesian = run(&bayesian).unwrap();
    assert_eq!(bayesian.orientation, Some(r(2, 3)));
    assert_eq!(bayesian.uncertainty, r(1, 3));

    let mut summary = base(ComparatorMethod::NoPropagationEvidenceSummary);
    summary.observations = evidence;
    let summary = run(&summary).unwrap();
    assert_eq!(summary.orientation, None);
    assert_eq!(summary.uncertainty, r(1, 5));
    assert_eq!((summary.p_total, summary.n_total), (r(3, 1), r(1, 1)));
    assert!(summary.abstained);

    let empty = run(&base(ComparatorMethod::BayesianDirect)).unwrap();
    assert_eq!(empty.orientation, None);
    assert_eq!(empty.uncertainty, Rational::one());
}

#[test]
fn graph_baselines_follow_frozen_formulas() {
    let mut aggregate = base(ComparatorMethod::SimpleEligibleAggregate);
    aggregate.observations = vec![
        observation("observer", "target", "community-a", 1, 0),
        observation("middle", "target", "community-b", 1, 1),
        observation("anchor", "middle", "not-direct-to-target", 100, 0),
    ];
    let aggregate = run(&aggregate).unwrap();
    assert_eq!(aggregate.orientation, Some(r(3, 4)));
    assert_eq!((aggregate.p_total, aggregate.n_total), (r(2, 1), r(1, 1)));

    let mut ppr = base(ComparatorMethod::PlainPprEigenTrust);
    ppr.parameters = ComparatorParameters::ppr(r(1, 2), 1);
    ppr.observations = vec![observation("anchor", "target", "walk", 3, 1)];
    let ppr = run(&ppr).unwrap();
    assert_eq!(ppr.orientation, Some(r(1, 2)));
    assert_eq!(ppr.uncertainty, r(1, 5));

    let mut path = base(ComparatorMethod::BoundedDepthPath);
    path.parameters = ComparatorParameters::bounded_path(2);
    path.observations = vec![
        observation("anchor", "middle", "path-a", 1, 1),
        observation("middle", "target", "path-b", 3, 1),
        observation("anchor", "target", "weaker", 1, 3),
    ];
    let path = run(&path).unwrap();
    assert_eq!(path.orientation, Some(r(3, 8)));
    assert_eq!(path.selected_path_nodes, vec!["anchor", "middle", "target"]);
    assert_eq!(path.dependency_trace, vec!["path-a", "path-b"]);
    assert_eq!((path.p_total, path.n_total), (r(4, 1), r(2, 1)));
    assert_eq!(path.uncertainty, r(1, 7));
}

#[test]
fn deterministic_outputs_survive_input_permutation() {
    let observations = vec![
        observation("anchor", "middle", "z-dependency", 1, 1),
        observation("middle", "target", "a-dependency", 3, 1),
    ];
    let mut inputs = Vec::new();
    for method in ComparatorMethod::ALL {
        let mut input = base(method);
        input.observations = observations.clone();
        input.parameters = match method {
            ComparatorMethod::PlainPprEigenTrust => ComparatorParameters::ppr(r(1, 2), 3),
            ComparatorMethod::BoundedDepthPath => ComparatorParameters::bounded_path(2),
            _ => ComparatorParameters::none(),
        };
        inputs.push(input);
    }
    let expected = run_all(&inputs).unwrap();

    inputs.reverse();
    for input in &mut inputs {
        input.nodes.reverse();
        input.observations.reverse();
    }
    let actual = run_all(&inputs).unwrap();
    assert_eq!(
        serde_json::to_vec(&actual).unwrap(),
        serde_json::to_vec(&expected).unwrap()
    );
    assert_eq!(
        actual
            .iter()
            .map(|output| output.method)
            .collect::<Vec<_>>(),
        ComparatorMethod::ALL
    );
    for output in actual {
        assert_eq!(output.schema_version, COMPARATOR_OUTPUT_SCHEMA);
        assert_eq!(output.method_version, COMPARATOR_METHOD_VERSION);
        assert_eq!(output.publication_state, COMPARATOR_PUBLICATION_STATE);
        assert!(!output.production_authorized);
    }

    let mut mismatched_target = inputs.clone();
    mismatched_target[0].target_node = "middle".into();
    assert!(
        run_all(&mismatched_target)
            .unwrap_err()
            .to_string()
            .contains("identical canonical world")
    );

    let mut mismatched_evidence = inputs;
    mismatched_evidence[0].observations[0].positive = r(99, 1);
    assert!(
        run_all(&mismatched_evidence)
            .unwrap_err()
            .to_string()
            .contains("identical canonical world")
    );
}

#[test]
fn adversarial_dependencies_missingness_and_paths_are_safe() {
    let repeated = observation("observer", "target", "copied", 2, 1);
    let mut direct = base(ComparatorMethod::DirectEvidenceOnly);
    direct.observations = vec![repeated.clone(), repeated];
    let direct = run(&direct).unwrap();
    assert_eq!((direct.p_total, direct.n_total), (r(2, 1), r(1, 1)));
    assert_eq!(direct.dependency_trace, vec!["copied"]);

    let mut missing = base(ComparatorMethod::NoPropagationEvidenceSummary);
    missing.observations = vec![DirectObservation {
        source: "observer".into(),
        target: "target".into(),
        dependency_id: "withheld-record".into(),
        positive: Rational::zero(),
        negative: Rational::zero(),
        eligible_affirmative: false,
        missing_reason: Some("withheld".into()),
    }];
    let missing = run(&missing).unwrap();
    assert_eq!(missing.missing_reason_counts.get("withheld"), Some(&1));
    assert_eq!(missing.p_total, Rational::zero());

    let mut ineligible = base(ComparatorMethod::SimpleEligibleAggregate);
    ineligible.observations = vec![DirectObservation {
        eligible_affirmative: false,
        ..observation("middle", "target", "ineligible", 100, 0)
    }];
    let ineligible = run(&ineligible).unwrap();
    assert!(ineligible.abstained);
    assert_eq!(ineligible.orientation, None);

    let mut captured_anchor = base(ComparatorMethod::BoundedDepthPath);
    captured_anchor.target_node = "anchor".into();
    captured_anchor.parameters = ComparatorParameters::bounded_path(3);
    let captured_anchor = run(&captured_anchor).unwrap();
    assert!(
        captured_anchor.abstained,
        "a length-zero anchor is not a path"
    );

    let mut captured_anchor_ppr = base(ComparatorMethod::PlainPprEigenTrust);
    captured_anchor_ppr.target_node = "anchor".into();
    captured_anchor_ppr.parameters = ComparatorParameters::ppr(r(1, 2), 2);
    let captured_anchor_ppr = run(&captured_anchor_ppr).unwrap();
    assert_eq!(captured_anchor_ppr.orientation, Some(Rational::one()));
    assert_eq!(captured_anchor_ppr.uncertainty, Rational::one());

    let mut disconnected = base(ComparatorMethod::BoundedDepthPath);
    disconnected.parameters = ComparatorParameters::bounded_path(3);
    disconnected.observations = vec![
        observation("anchor", "middle", "forward", 1, 0),
        observation("middle", "anchor", "cycle", 1, 0),
    ];
    let disconnected = run(&disconnected).unwrap();
    assert!(disconnected.abstained);
    assert!(disconnected.dependency_trace.is_empty());

    let mut zero_edge = base(ComparatorMethod::BoundedDepthPath);
    zero_edge.parameters = ComparatorParameters::bounded_path(1);
    zero_edge.observations = vec![observation("anchor", "target", "zero-quality", 0, 4)];
    assert!(run(&zero_edge).unwrap().abstained);
}

#[test]
fn path_expansion_policy_is_public_and_versioned() {
    assert_eq!(
        COMPARATOR_EXECUTION_POLICY_VERSION,
        "standing-comparator-execution-policy-v1"
    );
    assert_eq!(MAX_PATH_EXPANSIONS, 65_536);
}

#[test]
fn bounded_path_accepts_exact_cap_and_refuses_before_cap_plus_one() {
    fn parallel_paths(count: usize) -> ComparatorInput {
        let mut input = base(ComparatorMethod::BoundedDepthPath);
        input.parameters = ComparatorParameters::bounded_path(1);
        input.observations = (0..count)
            .map(|index| {
                observation(
                    "anchor",
                    "target",
                    &format!("development-exact-dimension-{index:05}"),
                    1,
                    0,
                )
            })
            .collect();
        input
    }

    let at_cap = run(&parallel_paths(MAX_PATH_EXPANSIONS)).unwrap();
    assert_eq!(at_cap.orientation, Some(Rational::one()));
    assert_eq!(
        at_cap.dependency_trace,
        vec!["development-exact-dimension-00000"]
    );

    let over_cap = run(&parallel_paths(MAX_PATH_EXPANSIONS + 1)).unwrap_err();
    assert!(over_cap.to_string().contains("path expansion count"));
    assert!(over_cap.to_string().contains("resource cap"));

    let mut guarded_over_cap = base(ComparatorMethod::BoundedDepthPath);
    guarded_over_cap.parameters = ComparatorParameters::bounded_path(1);
    guarded_over_cap.observations = (0..=MAX_PATH_EXPANSIONS)
        .map(|index| {
            observation(
                "anchor",
                "anchor",
                &format!("cycle-guard-still-counts-{index:05}"),
                1,
                0,
            )
        })
        .collect();
    assert!(
        run(&guarded_over_cap)
            .unwrap_err()
            .to_string()
            .contains("path expansion count")
    );
}

#[test]
fn bounded_path_counts_combinatorial_branches_deterministically() {
    let mut input = base(ComparatorMethod::BoundedDepthPath);
    input.nodes = vec![
        "observer".into(),
        "anchor".into(),
        "left".into(),
        "right".into(),
        "left-a".into(),
        "left-b".into(),
        "right-a".into(),
        "right-b".into(),
        "target".into(),
    ];
    input.parameters = ComparatorParameters::bounded_path(3);
    input.observations = vec![
        observation("anchor", "left", "01-left", 1, 0),
        observation("anchor", "right", "02-right", 1, 0),
        observation("left", "left-a", "03-left-a", 1, 1),
        observation("left", "left-b", "04-left-b", 1, 1),
        observation("right", "right-a", "05-right-a", 1, 1),
        observation("right", "right-b", "06-right-b", 1, 1),
        observation("left-a", "target", "07-target", 1, 1),
        observation("left-b", "target", "08-target", 1, 1),
        observation("right-a", "target", "09-target", 1, 1),
        observation("right-b", "target", "10-target", 1, 1),
    ];

    let expected = run(&input).unwrap();
    assert_eq!(expected.orientation, Some(r(1, 4)));
    assert_eq!(
        expected.selected_path_nodes,
        vec!["anchor", "left", "left-a", "target"]
    );
    input.nodes.reverse();
    input.observations.reverse();
    assert_eq!(run(&input).unwrap(), expected);
}
