//! Builders for trust tests. The base parameter set is the one of the worked vector (§9).

use crate::{
    domain::SubjectId,
    rational::Rational,
    trust::{
        graph::AreaGraph,
        number::Scalar,
        opinion::OpinionValues,
        parameters::{
            BandThresholds, ClassBudgets, ClassTable, ResourceCeilings, TimeDecay,
            TrustParameterSet, TrustParameters,
        },
        signal::{
            Anchor, AreaEvidence, AreaId, BudgetKey, Dependency, EvidenceAtom, EvidenceClass,
            JudgementEndorsement, JudgementOutcome, JudgementRecord, Member, MemberControl,
            Polarity, SeedGroupId, ViewSeeds,
        },
    },
};

pub const AREA: &str = "area-c";

pub fn r(numerator: i64, denominator: i64) -> Rational {
    Rational::new(numerator, denominator)
}

pub fn id(value: &str) -> SubjectId {
    SubjectId::new(value).unwrap()
}

pub fn area(value: &str) -> AreaId {
    AreaId::new(value).unwrap()
}

pub fn dependency(value: &str) -> Dependency {
    Dependency::new(value).unwrap()
}

pub fn member(name: &str, key: &str, control: MemberControl) -> Member {
    Member {
        id: id(name),
        budget_key: BudgetKey::new(key).unwrap(),
        budget_class: control,
    }
}

/// An independent member whose budget key is its own name.
pub fn independent(name: &str) -> Member {
    member(name, name, MemberControl::Independent)
}

pub fn members(names: &[&str]) -> Vec<Member> {
    names.iter().map(|name| independent(name)).collect()
}

pub fn atom(
    source: &str,
    target: &str,
    polarity: Polarity,
    class: EvidenceClass,
    fact: &str,
) -> EvidenceAtom {
    EvidenceAtom {
        source: id(source),
        target: id(target),
        area: area(AREA),
        polarity,
        class,
        dependency: dependency(fact),
        observed_at: 0,
    }
}

pub fn vouch(source: &str, target: &str, fact: &str) -> EvidenceAtom {
    atom(
        source,
        target,
        Polarity::Favourable,
        EvidenceClass::Vouch,
        fact,
    )
}

pub fn report(source: &str, target: &str, fact: &str) -> EvidenceAtom {
    atom(
        source,
        target,
        Polarity::Unfavourable,
        EvidenceClass::Vouch,
        fact,
    )
}

pub fn endorsement(source: &str, referee: &str, fact: &str) -> JudgementEndorsement {
    JudgementEndorsement {
        source: id(source),
        referee: id(referee),
        area: area(AREA),
        dependency: dependency(fact),
        observed_at: 0,
    }
}

pub fn judgement(assessor: &str, outcome: JudgementOutcome, fact: &str) -> JudgementRecord {
    JudgementRecord {
        assessor: id(assessor),
        area: area(AREA),
        outcome,
        dependency: dependency(fact),
    }
}

/// `count` judgement records of one outcome under distinct dependencies.
pub fn judgements(assessor: &str, outcome: JudgementOutcome, count: usize) -> Vec<JudgementRecord> {
    (0..count)
        .map(|index| {
            judgement(
                assessor,
                outcome,
                &format!("{assessor}-{outcome:?}-{index}"),
            )
        })
        .collect()
}

pub fn evidence(members: Vec<Member>, atoms: Vec<EvidenceAtom>) -> AreaEvidence {
    AreaEvidence {
        members,
        atoms,
        endorsements: Vec::new(),
        judgements: Vec::new(),
    }
}

fn table<T: Clone>(value: T) -> ClassTable<T> {
    ClassTable {
        outcome_verified: value.clone(),
        activity_attested: value.clone(),
        vouch: value.clone(),
        hearsay: value.clone(),
        interaction: value,
    }
}

/// §9: ρ = 1/2, δ = 1, D = 2, W = 2, β0 = 1/2, q0 = 1/2, Wq = 2, C = 1, K large, no decay,
/// q = 1, every class weight 1, B = 1; publication floor 0, d = 4.
pub fn parameter_set() -> TrustParameterSet {
    TrustParameterSet {
        restart: r(1, 2),
        decay: r(1, 1),
        depth: 2,
        prior_weight: r(2, 1),
        base_rate: r(1, 2),
        judge_prior: r(1, 2),
        judge_prior_weight: r(2, 1),
        class_weights: table(r(1, 1)),
        endorsement_weight: r(1, 1),
        time_decay: table(TimeDecay::Disabled),
        endorsement_decay: TimeDecay::Disabled,
        area_mapping: Vec::new(),
        pair_cap: r(1_000_000, 1),
        budgets: ClassBudgets {
            independent: r(1, 1),
            common_control: r(1, 1),
            provisional: r(1, 1),
        },
        clip_cap: r(1, 1),
        anchor_quorum: 1,
        publication_floor: r(0, 1),
        bands: BandThresholds {
            weak: r(1, 2),
            moderate: r(2, 1),
            strong: r(8, 1),
        },
        lower_tail: r(1, 20),
        decimal_places: 4,
        quantile_series_terms: 4_096,
        ceilings: ResourceCeilings {
            members: 1_000_000,
            atoms: 10_000_000,
            edges: 10_000_000,
            seed_groups: 64,
        },
    }
}

pub fn parameters() -> TrustParameters {
    parameter_set().validate().unwrap()
}

pub fn build<S: Scalar>(evidence: &AreaEvidence, parameters: &TrustParameters) -> AreaGraph<S> {
    AreaGraph::build(evidence, &area(AREA), 1_000, parameters).unwrap()
}

pub fn personal(viewer: &str) -> ViewSeeds {
    ViewSeeds::Personal { viewer: id(viewer) }
}

pub fn community(anchors: &[(&str, &str, i64)]) -> ViewSeeds {
    ViewSeeds::Community {
        anchors: anchors
            .iter()
            .map(|(member, group, weight)| Anchor {
                member: id(member),
                group: SeedGroupId::new(*group).unwrap(),
                raw_weight: Rational::from_integer(*weight),
            })
            .collect(),
    }
}

pub fn index<S: Scalar>(graph: &AreaGraph<S>, name: &str) -> usize {
    graph.member_index(&id(name)).unwrap()
}

/// `P_source,referee`, 0 when there is no edge.
pub fn referral<S: Scalar>(graph: &AreaGraph<S>, source: &str, referee: &str) -> S {
    graph
        .referral(index(graph, source), index(graph, referee))
        .cloned()
        .unwrap_or_else(S::zero)
}

/// `g_u` of a member under `seeds`, 0 when absent.
pub fn referee_weight<S: Scalar>(graph: &AreaGraph<S>, seeds: &ViewSeeds, name: &str) -> S {
    let view = graph.view(seeds).unwrap();
    view.referee_weight(index(graph, name))
        .cloned()
        .unwrap_or_else(S::zero)
}

pub fn values<S: Scalar>(graph: &AreaGraph<S>, seeds: &ViewSeeds, name: &str) -> OpinionValues<S> {
    graph
        .view(seeds)
        .unwrap()
        .opinion_values(index(graph, name))
        .unwrap()
}

/// Deterministic SplitMix64 stream.
pub struct Generator(pub u64);

impl Generator {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    pub fn pick<T: Clone>(&mut self, values: &[T]) -> T {
        values[self.below(values.len())].clone()
    }

    /// Fisher–Yates.
    pub fn shuffle<T>(&mut self, values: &mut [T]) {
        for position in (1..values.len()).rev() {
            let other = self.below(position + 1);
            values.swap(position, other);
        }
    }
}
