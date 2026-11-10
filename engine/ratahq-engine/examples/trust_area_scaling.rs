//! Scaling check for one area of the evidence-flow trust computation
//! (`docs/plans/2026-11-10-trust-math-v2.md` §4–§7) in production arithmetic (`Interval64`):
//! 200,000 members, about 2,000,000 atoms with mixed classes and polarities on clustered
//! dependencies, endorsements, judgement records and 8 anchor groups.
//!
//! Run with `cargo run --release -p ratahq-engine --example trust_area_scaling`; measure peak
//! memory with `/usr/bin/time -l` on macOS. Stages are timed separately: graph construction,
//! the community view, 1,000 community opinions, and 1,000 personal views (one view and one
//! opinion each). Queried targets are ones the view's referees have spoken about, so most
//! opinions are published and the certified lower bound `L` is computed for them.

use std::{error::Error, time::Instant};

use ratahq_engine::{
    Rational, SubjectId,
    trust::{
        graph::AreaGraph,
        number::Interval64,
        opinion::Abstention,
        parameters::{
            BandThresholds, ClassBudgets, ClassTable, ResourceCeilings, TimeDecay,
            TrustParameterSet,
        },
        signal::{
            Anchor, AreaEvidence, AreaId, BudgetKey, Dependency, EvidenceAtom, EvidenceClass,
            JudgementEndorsement, JudgementOutcome, JudgementRecord, Member, MemberControl,
            Polarity, SeedGroupId, ViewSeeds,
        },
    },
};

const MEMBERS: usize = 200_000;
const ATOMS_PER_SOURCE: usize = 10;
const GROUPS: usize = 8;
const ANCHORS_PER_GROUP: usize = 25;
const QUERIES: usize = 1_000;
const NOW: u64 = 2_000_000_000;
const DAY: u64 = 86_400;

/// Deterministic SplitMix64 stream.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

fn name(member: usize) -> String {
    format!("m{member:06}")
}

fn decay(retention: (i64, i64), days: u64) -> TimeDecay {
    TimeDecay::Retention {
        retention: Rational::new(retention.0, retention.1),
        bucket_seconds: days * DAY,
    }
}

fn parameter_set() -> TrustParameterSet {
    TrustParameterSet {
        restart: Rational::new(1, 5),
        decay: Rational::new(9, 10),
        depth: 3,
        prior_weight: Rational::from_integer(2),
        base_rate: Rational::new(1, 2),
        judge_prior: Rational::new(1, 2),
        judge_prior_weight: Rational::from_integer(2),
        class_weights: ClassTable {
            outcome_verified: Rational::one(),
            activity_attested: Rational::new(3, 4),
            vouch: Rational::new(1, 2),
            hearsay: Rational::new(1, 5),
            interaction: Rational::new(1, 10),
        },
        endorsement_weight: Rational::new(1, 2),
        time_decay: ClassTable {
            outcome_verified: decay((19, 20), 90),
            activity_attested: decay((9, 10), 90),
            vouch: decay((9, 10), 60),
            hearsay: decay((4, 5), 30),
            interaction: decay((4, 5), 30),
        },
        endorsement_decay: decay((9, 10), 90),
        area_mapping: Vec::new(),
        pair_cap: Rational::from_integer(3),
        budgets: ClassBudgets {
            independent: Rational::one(),
            common_control: Rational::new(1, 2),
            provisional: Rational::new(1, 4),
        },
        // C ≥ ρ·(largest seed share) must hold for the personal view, whose share is 1.
        clip_cap: Rational::new(1, 5),
        anchor_quorum: 2,
        publication_floor: Rational::new(1, 100),
        bands: BandThresholds {
            weak: Rational::new(1, 2),
            moderate: Rational::from_integer(2),
            strong: Rational::from_integer(8),
        },
        lower_tail: Rational::new(1, 20),
        decimal_places: 4,
        quantile_series_terms: 4_096,
        ceilings: ResourceCeilings {
            members: MEMBERS,
            atoms: 4_000_000,
            edges: 4_000_000,
            seed_groups: GROUPS,
        },
    }
}

fn generate() -> Result<(AreaEvidence, ViewSeeds, Vec<SubjectId>), Box<dyn Error>> {
    // Anchors are placed at multiples of 997 so the 200 of them spread over the communities.
    let mut generator = Generator(20_261_110);
    let area = AreaId::new("area-c")?;
    let ids: Vec<SubjectId> = (0..MEMBERS)
        .map(|member| SubjectId::new(name(member)))
        .collect::<Result<_, _>>()?;
    let mut members = Vec::with_capacity(MEMBERS);
    for (member, id) in ids.iter().enumerate() {
        // 1% in common-control groups of five, 2% provisional, 0.5% unknown control.
        let (key, control) = match member % 200 {
            0..=1 => (
                format!("ctrl{:05}", member / 1_000),
                MemberControl::CommonControl,
            ),
            2..=5 => (name(member), MemberControl::Provisional),
            6 => (name(member), MemberControl::Unknown),
            _ => (name(member), MemberControl::Independent),
        };
        members.push(Member {
            id: id.clone(),
            budget_key: BudgetKey::new(key)?,
            budget_class: control,
        });
    }
    let classes = [
        (10, EvidenceClass::OutcomeVerified),
        (30, EvidenceClass::ActivityAttested),
        (60, EvidenceClass::Vouch),
        (85, EvidenceClass::Hearsay),
        (100, EvidenceClass::Interaction),
    ];
    let mut atoms = Vec::with_capacity(MEMBERS * ATOMS_PER_SOURCE);
    for source in 0..MEMBERS {
        // Sources mostly speak about a local community of 2,000 members, sometimes anyone.
        let community = source / 2_000;
        for _ in 0..ATOMS_PER_SOURCE {
            let target = if generator.below(5) == 0 {
                generator.below(MEMBERS)
            } else {
                (community * 2_000 + generator.below(2_000)) % MEMBERS
            };
            if target == source {
                continue;
            }
            let roll = generator.below(100);
            let class = classes
                .iter()
                .find(|(limit, _)| roll < *limit)
                .map_or(EvidenceClass::Interaction, |(_, class)| *class);
            let polarity = if generator.below(100) < 85 {
                Polarity::Favourable
            } else {
                Polarity::Unfavourable
            };
            // Clustered dependencies: a few activities per target, and relayed stories that
            // many sources repeat.
            let dependency = if class.is_first_hand() {
                format!("act-{target}-{}", generator.below(4))
            } else {
                format!("story-{target}-{}", generator.below(2))
            };
            atoms.push(EvidenceAtom {
                source: ids[source].clone(),
                target: ids[target].clone(),
                area: area.clone(),
                polarity,
                class,
                dependency: Dependency::new(dependency)?,
                observed_at: NOW - generator.below(730) as u64 * DAY,
            });
        }
    }
    let mut endorsements = Vec::with_capacity(MEMBERS);
    let mut judgements = Vec::with_capacity(MEMBERS);
    for source in 0..MEMBERS {
        let referee = (source / 2_000 * 2_000 + generator.below(2_000)) % MEMBERS;
        if referee != source {
            endorsements.push(JudgementEndorsement {
                source: ids[source].clone(),
                referee: ids[referee].clone(),
                area: area.clone(),
                dependency: Dependency::new(format!("endorse-{source}"))?,
                observed_at: NOW - generator.below(365) as u64 * DAY,
            });
        }
        let outcome = if generator.below(4) == 0 {
            JudgementOutcome::Contradicted
        } else {
            JudgementOutcome::Corroborated
        };
        judgements.push(JudgementRecord {
            assessor: ids[generator.below(MEMBERS)].clone(),
            area: area.clone(),
            outcome,
            dependency: Dependency::new(format!("case-{source}"))?,
        });
    }
    let mut anchors = Vec::with_capacity(GROUPS * ANCHORS_PER_GROUP);
    for group in 0..GROUPS {
        for position in 0..ANCHORS_PER_GROUP {
            let member = (group * ANCHORS_PER_GROUP + position) * 997 % MEMBERS;
            anchors.push(Anchor {
                member: ids[member].clone(),
                group: SeedGroupId::new(format!("anchors-{group}"))?,
                raw_weight: Rational::one(),
            });
        }
    }
    let viewers = (0..QUERIES)
        .map(|position| ids[(position * 197 + 11) % MEMBERS].clone())
        .collect();
    Ok((
        AreaEvidence {
            members,
            atoms,
            endorsements,
            judgements,
        },
        ViewSeeds::Community { anchors },
        viewers,
    ))
}

/// The first referral target of `member`, if any.
fn first_referee(graph: &AreaGraph<Interval64>, member: usize) -> Option<usize> {
    graph.chain().row(member).0.first().copied()
}

fn main() -> Result<(), Box<dyn Error>> {
    let started = Instant::now();
    let (evidence, community, viewers) = generate()?;
    let parameters = parameter_set().validate()?;
    let area = AreaId::new("area-c")?;
    println!(
        "members {}, atoms {}, endorsements {}, judgement records {}, anchors {} in {GROUPS} groups",
        evidence.members.len(),
        evidence.atoms.len(),
        evidence.endorsements.len(),
        evidence.judgements.len(),
        match &community {
            ViewSeeds::Community { anchors } => anchors.len(),
            ViewSeeds::Personal { .. } => 1,
        }
    );
    println!("input generation: {:?}", started.elapsed());

    let stage = Instant::now();
    let graph = AreaGraph::<Interval64>::build(&evidence, &area, NOW, &parameters)?;
    println!("graph construction: {:?}", stage.elapsed());
    let items: usize = (0..graph.members().len())
        .map(|member| graph.evidence_about(member).len())
        .sum();
    println!(
        "referral edges {}, evidence items {items}, dependencies {}, exclusions {:?}",
        graph.chain().edges(),
        graph.dependencies().len(),
        graph.exclusions()
    );

    let stage = Instant::now();
    let view = graph.view(&community)?;
    println!("community view: {:?}", stage.elapsed());
    println!(
        "community view: members reached {}, with g > 0 {}, rows read {}, edges read {}",
        view.chain().members_reached(),
        view.chain().referee_weight.len(),
        view.chain().work.rows_read,
        view.chain().work.edges_read
    );

    // Targets that weighted referees have first-hand evidence about.
    let mut targets: Vec<usize> = view
        .chain()
        .referee_weight
        .iter()
        .flat_map(|(member, _)| graph.chain().row(*member).0.iter().copied())
        .collect();
    targets.sort_unstable();
    targets.dedup();
    let queries: Vec<SubjectId> = targets
        .iter()
        .step_by((targets.len() / QUERIES).max(1))
        .take(QUERIES)
        .map(|member| graph.members()[*member].id.clone())
        .collect();
    println!(
        "community query targets: {} (of {} candidates)",
        queries.len(),
        targets.len()
    );

    let stage = Instant::now();
    let mut published = 0;
    let mut abstained = [0_usize; 6];
    for target in &queries {
        let opinion = view.opinion(target)?;
        if opinion.values.is_some() {
            published += 1;
        }
        for reason in &opinion.abstentions {
            abstained[*reason as usize] += 1;
        }
    }
    println!(
        "{} community opinions: {:?}",
        queries.len(),
        stage.elapsed()
    );
    println!(
        "  published {published}; abstentions {:?} for {:?}",
        abstained,
        [
            Abstention::NoEvidence,
            Abstention::InsufficientEvidence,
            Abstention::NoReachableReferee,
            Abstention::TargetUnknown,
            Abstention::ResourceBudgetExceeded,
            Abstention::ArithmeticUnavailable,
        ]
    );

    let stage = Instant::now();
    let mut reached = 0;
    let mut edges_read = 0;
    let mut published = 0;
    let mut chain_time = std::time::Duration::ZERO;
    for viewer in &viewers {
        let chain_started = Instant::now();
        let personal = graph.view(&ViewSeeds::Personal {
            viewer: viewer.clone(),
        })?;
        chain_time += chain_started.elapsed();
        reached += personal.chain().members_reached();
        edges_read += personal.chain().work.edges_read;
        // A member two referral hops from the viewer, else the viewer's direct referee.
        let index = graph.member_index(viewer).ok_or("viewer is a member")?;
        let target = first_referee(&graph, index)
            .map(|referee| first_referee(&graph, referee).unwrap_or(referee))
            .unwrap_or(index);
        if personal
            .opinion(&graph.members()[target].id)?
            .values
            .is_some()
        {
            published += 1;
        }
    }
    println!(
        "{QUERIES} personal views (view + one opinion each): {:?} (chain alone {chain_time:?})",
        stage.elapsed()
    );
    println!(
        "  mean members reached {}, mean edges read {}, published {published}",
        reached / QUERIES,
        edges_read / QUERIES
    );

    let stage = Instant::now();
    let mut explained = 0;
    for target in queries.iter().take(100) {
        if let Some(explanation) = view.explain(target, 5)? {
            explained += explanation.referees.len();
        }
    }
    println!(
        "100 community explanations (top 5 referees): {:?}, {explained} referees",
        stage.elapsed()
    );
    println!("total: {:?}", started.elapsed());
    Ok(())
}
