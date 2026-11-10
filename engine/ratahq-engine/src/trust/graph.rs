//! Per-area construction (`docs/plans/2026-11-10-trust-math-v2.md` §4, steps 1–7).
//!
//! [`AreaGraph::build`] turns one area's evidence into the referral matrix `P` (a
//! [`PreparedChain`]), each target's reports indexed by fact, and the judge reliabilities `q_u`.
//! Everything is generic over [`Scalar`] and written in the spec's continuous form: every cap
//! is a product with `min(1, ·)` ([`Scalar::ratio_capped_at_one`]), never a branch on a value,
//! so [`crate::rational::Rational`] and [`crate::trust::number::Interval64`] take the same path.
//! Inclusion decisions (exclusions, which pairs have a referral edge) are categorical: they
//! read only the input records and the exact parameter set, never a computed value.
//!
//! A fact reported by several sources is not shared out between them here (§4.4): every report
//! keeps its own capped weight, and the last step counts the fact once at its most trusted
//! reporter (§6). So the reports about a target are kept per `(dependency, polarity)`.
//!
//! Referral (§4.6) is a separate run over first-hand atoms only, so a hearsay copy of a
//! first-hand fact can neither lend it a larger collapsed weight nor change its cap. In that run
//! each polarity has its own pair cap. Capping both polarities together, as §4.3 does for the
//! last step, would let an unfavourable report lower the reporter's capped favourable weight,
//! hence `b̂`, hence the row scale of §4.7, and so raise the reporter's other entries: exactly
//! what §4.7 and attack bound 6 rule out.
//!
//! Ordering is canonical throughout: members by id, dependencies by name, and every grouping
//! by sorted keys; no hash containers.

use std::{collections::BTreeMap, sync::OnceLock};

use serde::Serialize;

use crate::{
    domain::SubjectId,
    error::TrustError,
    rational::Rational,
    trust::{
        chain::{PreparedChain, TransitionRow},
        number::Scalar,
        parameters::{DECAY_EXPONENT_CAP, TimeDecay, TrustParameters},
        signal::{
            AreaEvidence, AreaId, Dependency, EvidenceClass, JudgementOutcome, Member,
            MemberControl, Polarity,
        },
    },
};

/// Why an input record was left out (§4.1). Each record is counted once, under the first
/// reason in this order that applies.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EvidenceExclusion {
    /// A source, target, referee or assessor that is not a member of the area.
    UnknownMember,
    /// Observed after `now`.
    FutureObservation,
    /// Given in an area whose mapping factor into this one is 0.
    UnmappedArea,
    /// The source or endorser has unknown control (§3).
    UnknownControlSource,
    /// An endorsement of a member with unknown control, who is never a referee (§3).
    UnknownControlReferee,
    /// Source and target share a budget key.
    SelfEvidence,
    /// A judgement record of another area: judgement is not mapped across areas (§3).
    OtherArea,
    /// A judgement record whose assessor has the same dependency recorded both corroborated
    /// and contradicted: the dependency counts for neither outcome (§3).
    ContradictoryJudgement,
}

/// Excluded records per kind and reason.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct Exclusions {
    pub atoms: BTreeMap<EvidenceExclusion, usize>,
    pub endorsements: BTreeMap<EvidenceExclusion, usize>,
    pub judgements: BTreeMap<EvidenceExclusion, usize>,
}

fn count(counts: &mut BTreeMap<EvidenceExclusion, usize>, reason: EvidenceExclusion) {
    count_many(counts, reason, 1);
}

fn count_many(
    counts: &mut BTreeMap<EvidenceExclusion, usize>,
    reason: EvidenceExclusion,
    n: usize,
) {
    *counts.entry(reason).or_insert(0) += n;
}

/// One source's report of one fact about a target after §4.2–4.3: its copies collapsed and its
/// weight scaled by its budget key's pair cap. Other sources' reports of the same fact are
/// separate items (§4.4).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceItem<S> {
    pub source: usize,
    pub polarity: Polarity,
    /// The strongest class among the copies collapsed into this item. Labels are categorical
    /// and never chosen by comparing computed weights (§7).
    pub class: EvidenceClass,
    /// Index into [`AreaGraph::dependencies`].
    pub dependency: usize,
    /// `ŵ = w · min(1, K/S_bt)`.
    pub amount: S,
}

/// In-edges of `P` per target, built on first use by explanations.
#[derive(Clone, Debug)]
pub(crate) struct Incoming {
    start: Vec<usize>,
    /// `(source, position within the source's row)`.
    edges: Vec<(usize, usize)>,
}

impl Incoming {
    pub(crate) fn of(&self, target: usize) -> &[(usize, usize)] {
        match (self.start.get(target), self.start.get(target + 1)) {
            (Some(start), Some(end)) => &self.edges[*start..*end],
            _ => &[],
        }
    }
}

/// Distinguishes graphs within one process, so a kept view state is only used with its own.
static NEXT_GRAPH_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// One area's evidence, constructed for evaluation at `now` (§4).
#[derive(Debug)]
pub struct AreaGraph<S> {
    id: u64,
    area: AreaId,
    now: u64,
    parameters: TrustParameters,
    members: Vec<Member>,
    budget_key_of: Vec<usize>,
    judge_reliability: Vec<S>,
    chain: PreparedChain<S>,
    evidence_start: Vec<usize>,
    evidence: Vec<EvidenceItem<S>>,
    reporter_start: Vec<usize>,
    reporters: Vec<usize>,
    dependencies: Vec<Dependency>,
    exclusions: Exclusions,
    incoming: OnceLock<Incoming>,
}

fn refuse(reason: impl Into<String>) -> TrustError {
    TrustError::TrustInput {
        reason: reason.into(),
    }
}

fn within_ceiling(
    resource: &'static str,
    limit: usize,
    requested: usize,
) -> Result<(), TrustError> {
    if requested > limit {
        return Err(TrustError::ResourceCeiling {
            resource,
            limit,
            requested,
        });
    }
    Ok(())
}

/// `base^exponent` by squaring.
fn power<S: Scalar>(base: &S, mut exponent: u64) -> Result<S, TrustError> {
    let mut result = S::one();
    let mut square = base.clone();
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = result.mul(&square)?;
        }
        exponent >>= 1;
        if exponent > 0 {
            square = square.mul(&square)?;
        }
    }
    Ok(result)
}

/// The first eight bytes of a canonical name, big-endian and zero-padded. Canonical names hold
/// no zero byte, so comparing prefixes and then whole names is exactly byte-lexicographic order,
/// with most comparisons on integers in one contiguous array instead of on scattered strings.
fn name_prefix(name: &str) -> u64 {
    let mut bytes = [0_u8; 8];
    for (slot, byte) in bytes.iter_mut().zip(name.as_bytes()) {
        *slot = *byte;
    }
    u64::from_be_bytes(bytes)
}

/// Members in canonical order with their budget keys.
struct Population {
    members: Vec<Member>,
    /// [`name_prefix`] of each member id, ascending.
    prefixes: Vec<u64>,
    budget_key_of: Vec<usize>,
}

impl Population {
    fn new(members: &[Member]) -> Result<Self, TrustError> {
        let mut members = members.to_vec();
        members.sort_by(|left, right| left.id.cmp(&right.id));
        if let Some(pair) = members.windows(2).find(|pair| pair[0].id == pair[1].id) {
            return Err(refuse(format!("member {} is listed twice", pair[0].id)));
        }
        let mut keyed: Vec<(usize, &Member)> = members.iter().enumerate().collect();
        keyed.sort_by(|left, right| left.1.budget_key.cmp(&right.1.budget_key));
        let mut budget_key_of = vec![0_usize; members.len()];
        let mut key = 0_usize;
        for (position, (member, entry)) in keyed.iter().enumerate() {
            if position > 0 {
                let previous = keyed[position - 1].1;
                if previous.budget_key != entry.budget_key {
                    key += 1;
                } else if previous.budget_class != entry.budget_class {
                    return Err(refuse(format!(
                        "budget key {} holds members of control {:?} and {:?}",
                        entry.budget_key, previous.budget_class, entry.budget_class
                    )));
                }
            }
            budget_key_of[*member] = key;
        }
        let prefixes = members
            .iter()
            .map(|member| name_prefix(member.id.as_str()))
            .collect();
        Ok(Self {
            members,
            prefixes,
            budget_key_of,
        })
    }

    fn index(&self, id: &SubjectId) -> Option<usize> {
        let key = name_prefix(id.as_str());
        let start = self.prefixes.partition_point(|prefix| *prefix < key);
        let end = start + self.prefixes[start..].partition_point(|prefix| *prefix == key);
        self.members[start..end]
            .binary_search_by(|member| member.id.cmp(id))
            .ok()
            .map(|position| start + position)
    }

    fn control(&self, member: usize) -> MemberControl {
        self.members[member].budget_class
    }

    fn same_key(&self, left: usize, right: usize) -> bool {
        self.budget_key_of[left] == self.budget_key_of[right]
    }
}

/// `w[class] · m[area→c] · decay(class, age)` with the factors converted once (§4.1).
struct AtomWeights<'p, S> {
    parameters: &'p TrustParameters,
    area: &'p AreaId,
    now: u64,
    class_weight: BTreeMap<EvidenceClass, S>,
    mapping: BTreeMap<AreaId, Option<S>>,
    decay: BTreeMap<(Option<EvidenceClass>, u64), S>,
    endorsement_weight: S,
}

impl<'p, S: Scalar> AtomWeights<'p, S> {
    fn new(
        parameters: &'p TrustParameters,
        area: &'p AreaId,
        now: u64,
    ) -> Result<Self, TrustError> {
        let set = parameters.set();
        let class_weight = EvidenceClass::ALL
            .iter()
            .map(|class| Ok((*class, S::from_rational(set.class_weights.get(*class))?)))
            .collect::<Result<_, TrustError>>()?;
        Ok(Self {
            parameters,
            area,
            now,
            class_weight,
            mapping: BTreeMap::new(),
            decay: BTreeMap::new(),
            endorsement_weight: S::from_rational(&set.endorsement_weight)?,
        })
    }

    /// `m[from→c]`, or `None` when the factor is exactly 0 (unmapped).
    fn mapping(&mut self, from: &AreaId) -> Result<Option<S>, TrustError> {
        if let Some(factor) = self.mapping.get(from) {
            return Ok(factor.clone());
        }
        let exact = self.parameters.mapping_factor(from, self.area);
        let factor = if exact.is_zero() {
            None
        } else {
            Some(S::from_rational(&exact)?)
        };
        self.mapping.insert(from.clone(), factor.clone());
        Ok(factor)
    }

    /// The age discount of `class` (`None`: endorsements) for a record observed at
    /// `observed_at ≤ now`, with the exponent capped at [`DECAY_EXPONENT_CAP`] (§3).
    fn decay(&mut self, class: Option<EvidenceClass>, observed_at: u64) -> Result<S, TrustError> {
        let set = self.parameters.set();
        let rule = match class {
            Some(class) => set.time_decay.get(class),
            None => &set.endorsement_decay,
        };
        let TimeDecay::Retention {
            retention,
            bucket_seconds,
        } = rule
        else {
            return Ok(S::one());
        };
        let exponent = ((self.now - observed_at) / bucket_seconds).min(DECAY_EXPONENT_CAP);
        if let Some(value) = self.decay.get(&(class, exponent)) {
            return Ok(value.clone());
        }
        let value = power(&S::from_rational(retention)?, exponent)?;
        self.decay.insert((class, exponent), value.clone());
        Ok(value)
    }

    fn atom(
        &mut self,
        class: EvidenceClass,
        mapping: &S,
        observed_at: u64,
    ) -> Result<S, TrustError> {
        let base = self
            .class_weight
            .get(&class)
            .ok_or_else(|| refuse("class weight missing"))?
            .mul(mapping)?;
        base.mul(&self.decay(Some(class), observed_at)?)
    }

    fn endorsement(&mut self, mapping: &S, observed_at: u64) -> Result<S, TrustError> {
        self.endorsement_weight
            .mul(mapping)?
            .mul(&self.decay(None, observed_at)?)
    }
}

/// An atom that passed §4.1, with its dependency as an index.
#[derive(Clone)]
struct Admitted<S> {
    dependency: usize,
    target: usize,
    polarity: Polarity,
    source: usize,
    class: EvidenceClass,
    weight: S,
}

/// Which retained weights about one target share one pair cap.
#[derive(Clone, Copy, Eq, PartialEq)]
enum CapScope {
    /// All of a budget key's weights about the target, both polarities (§4.3).
    Pair,
    /// Each polarity separately (the referral run; see the module docs).
    PairAndPolarity,
}

/// §4.2–4.3 over admitted atoms: copies of one `(source, target, polarity, dependency)`
/// collapse to their maximum weight and strongest class, then each budget key's weights about a
/// target are scaled by `min(1, K/S)`. No weight is shared with another source. The result is
/// sorted by `(target, budget key, polarity if per polarity, source, dependency, polarity)`.
fn capped_reports<S: Scalar>(
    mut admitted: Vec<Admitted<S>>,
    budget_key_of: &[usize],
    pair_cap: &S,
    scope: CapScope,
) -> Result<Vec<Admitted<S>>, TrustError> {
    admitted.sort_unstable_by_key(|atom| {
        (
            atom.target,
            atom.source,
            atom.dependency,
            atom.polarity,
            atom.class,
        )
    });
    let mut collapsed: Vec<Admitted<S>> = Vec::with_capacity(admitted.len());
    for atom in admitted {
        match collapsed.last_mut() {
            Some(last)
                if (last.target, last.source, last.dependency, last.polarity)
                    == (atom.target, atom.source, atom.dependency, atom.polarity) =>
            {
                // Sorted by class within the copy, so `last.class` is already the strongest.
                last.weight = last.weight.maximum(&atom.weight);
            }
            _ => collapsed.push(atom),
        }
    }

    let group_polarity = |atom: &Admitted<S>| match scope {
        CapScope::Pair => None,
        CapScope::PairAndPolarity => Some(atom.polarity),
    };
    collapsed.sort_unstable_by_key(|atom| {
        (
            atom.target,
            budget_key_of[atom.source],
            group_polarity(atom),
            atom.source,
            atom.dependency,
            atom.polarity,
        )
    });
    let mut start = 0;
    while start < collapsed.len() {
        let group = |atom: &Admitted<S>| {
            (
                atom.target,
                budget_key_of[atom.source],
                group_polarity(atom),
            )
        };
        let key = group(&collapsed[start]);
        let mut end = start;
        let mut total = S::zero();
        while end < collapsed.len() && group(&collapsed[end]) == key {
            total = total.add(&collapsed[end].weight)?;
            end += 1;
        }
        let factor = pair_cap.ratio_capped_at_one(&total);
        for atom in &mut collapsed[start..end] {
            atom.weight = atom.weight.mul(&factor)?;
        }
        start = end;
    }
    Ok(collapsed)
}

/// Compressed rows by target: `values[start[t]..start[t+1]]` belong to target `t`. `entries`
/// must be sorted by target.
fn by_target<T>(
    members: usize,
    entries: impl IntoIterator<Item = (usize, T)>,
) -> (Vec<usize>, Vec<T>) {
    let mut entries = entries.into_iter().peekable();
    let mut start = Vec::with_capacity(members + 1);
    let mut values = Vec::with_capacity(entries.size_hint().0);
    for target in 0..members {
        start.push(values.len());
        while let Some((_, value)) = entries.next_if(|(holder, _)| *holder == target) {
            values.push(value);
        }
    }
    start.push(values.len());
    (start, values)
}

fn slice_of<'a, T>(start: &[usize], values: &'a [T], target: usize) -> &'a [T] {
    match (start.get(target), start.get(target + 1)) {
        (Some(start), Some(end)) => &values[*start..*end],
        _ => &[],
    }
}

/// What one ordered pair `(s, u)` contributes to referral (§4.6).
struct ReferralSupport<S> {
    source: usize,
    referee: usize,
    favourable: S,
    unfavourable: S,
    endorsed: S,
    /// A favourable first-hand item or an endorsement exists, so `b_su` can be non-zero.
    supported: bool,
}

impl<S: Scalar> AreaGraph<S> {
    /// Builds the area graph of §4 for `area` at time `now`.
    ///
    /// Refuses: a resource ceiling exceeded (members; atoms, endorsements and judgement records
    /// together; referral edges); a member listed twice; one budget key holding two control
    /// classes. Records that §3 and §4.1 exclude are counted in [`AreaGraph::exclusions`], not
    /// refused, so no single record can make the whole area fail.
    pub fn build(
        evidence: &AreaEvidence,
        area: &AreaId,
        now: u64,
        parameters: &TrustParameters,
    ) -> Result<Self, TrustError> {
        let set = parameters.set();
        within_ceiling("members", set.ceilings.members, evidence.members.len())?;
        let records = evidence
            .atoms
            .len()
            .saturating_add(evidence.endorsements.len())
            .saturating_add(evidence.judgements.len());
        within_ceiling("atoms", set.ceilings.atoms, records)?;

        let population = Population::new(&evidence.members)?;
        let mut weights = AtomWeights::new(parameters, area, now)?;
        let mut exclusions = Exclusions::default();
        let pair_cap = S::from_rational(&set.pair_cap)?;

        let (admitted, dependencies) =
            admit_atoms(evidence, &population, &mut weights, &mut exclusions)?;
        let first_hand: Vec<Admitted<S>> = admitted
            .iter()
            .filter(|atom| atom.class.is_first_hand())
            .cloned()
            .collect();
        let mut functional = capped_reports(
            admitted,
            &population.budget_key_of,
            &pair_cap,
            CapScope::Pair,
        )?;
        let mut first_hand = capped_reports(
            first_hand,
            &population.budget_key_of,
            &pair_cap,
            CapScope::PairAndPolarity,
        )?;

        let judge_reliability =
            judge_reliability(evidence, &population, area, parameters, &mut exclusions)?;
        let endorsements =
            admit_endorsements(evidence, &population, &mut weights, &mut exclusions)?;
        first_hand.sort_unstable_by_key(|atom| {
            (atom.source, atom.target, atom.polarity, atom.dependency)
        });
        let rows = referral_rows(
            &first_hand,
            endorsements,
            &population,
            &judge_reliability,
            parameters,
        )?;
        drop(first_hand);
        let chain = PreparedChain::new(
            population.members.len(),
            &rows,
            &parameters.chain_parameters(),
            &parameters.chain_limits(),
        )?;

        let members = population.members.len();
        // Sorted by (target, budget key, source, …), so one target's reporters are contiguous.
        let mut reported: Vec<(usize, usize)> = functional
            .iter()
            .map(|atom| (atom.target, atom.source))
            .collect();
        reported.dedup();
        let (reporter_start, reporters) = by_target(members, reported);
        functional.sort_unstable_by_key(|atom| {
            (atom.target, atom.dependency, atom.polarity, atom.source)
        });
        let (evidence_start, items) = by_target(
            members,
            functional.into_iter().map(|atom| {
                (
                    atom.target,
                    EvidenceItem {
                        source: atom.source,
                        polarity: atom.polarity,
                        class: atom.class,
                        dependency: atom.dependency,
                        amount: atom.weight,
                    },
                )
            }),
        );

        Ok(Self {
            id: NEXT_GRAPH_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            area: area.clone(),
            now,
            parameters: parameters.clone(),
            members: population.members,
            budget_key_of: population.budget_key_of,
            judge_reliability,
            chain,
            evidence_start,
            evidence: items,
            reporter_start,
            reporters,
            dependencies,
            exclusions,
            incoming: OnceLock::new(),
        })
    }

    pub fn area(&self) -> &AreaId {
        &self.area
    }

    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    pub fn now(&self) -> u64 {
        self.now
    }

    pub fn parameters(&self) -> &TrustParameters {
        &self.parameters
    }

    /// Members in ascending id; a member's index is its position here.
    pub fn members(&self) -> &[Member] {
        &self.members
    }

    pub fn member_index(&self, id: &SubjectId) -> Option<usize> {
        self.members
            .binary_search_by(|member| member.id.cmp(id))
            .ok()
    }

    /// Index of the member's budget key in ascending key order.
    pub fn budget_key_index(&self, member: usize) -> Option<usize> {
        self.budget_key_of.get(member).copied()
    }

    /// `q_u` (§4.5).
    pub fn judge_reliability(&self, member: usize) -> Option<&S> {
        self.judge_reliability.get(member)
    }

    /// `P` and the chain parameters it runs under.
    pub fn chain(&self) -> &PreparedChain<S> {
        &self.chain
    }

    /// `P_source,referee`, absent when there is no referral edge.
    pub fn referral(&self, source: usize, referee: usize) -> Option<&S> {
        let (targets, weights) = self.chain.row(source);
        targets
            .binary_search(&referee)
            .ok()
            .map(|position| &weights[position])
    }

    /// `Σ_v P_source,v`.
    pub fn row_sum(&self, source: usize) -> Result<S, TrustError> {
        let (_, weights) = self.chain.row(source);
        weights
            .iter()
            .try_fold(S::zero(), |total, weight| total.add(weight))
    }

    /// Every report about `target`, sorted by `(dependency, polarity, source)`: the reports of
    /// one fact (§6) are contiguous.
    pub fn evidence_about(&self, target: usize) -> &[EvidenceItem<S>] {
        slice_of(&self.evidence_start, &self.evidence, target)
    }

    /// The distinct sources with a report about `target`, of any weight, in budget-key then
    /// member order.
    pub fn reporters_about(&self, target: usize) -> &[usize] {
        slice_of(&self.reporter_start, &self.reporters, target)
    }

    /// `(Σ ŵ favourable, Σ ŵ unfavourable)` of `source`'s own reports about `target` (§4.3).
    pub fn pair_evidence(&self, source: usize, target: usize) -> Result<(S, S), TrustError> {
        sum_by_polarity(
            self.evidence_about(target)
                .iter()
                .filter(|item| item.source == source),
        )
    }

    /// Dependencies of admitted atoms, ascending; [`EvidenceItem::dependency`] indexes here.
    pub fn dependencies(&self) -> &[Dependency] {
        &self.dependencies
    }

    pub fn exclusions(&self) -> &Exclusions {
        &self.exclusions
    }

    pub(crate) fn incoming(&self) -> &Incoming {
        self.incoming.get_or_init(|| {
            let members = self.members.len();
            let mut degree = vec![0_usize; members + 1];
            for source in 0..members {
                for target in self.chain.row(source).0 {
                    degree[*target + 1] += 1;
                }
            }
            for position in 1..degree.len() {
                degree[position] += degree[position - 1];
            }
            let start = degree.clone();
            let mut edges = vec![(0, 0); self.chain.edges()];
            let mut fill = degree;
            for source in 0..members {
                for (position, target) in self.chain.row(source).0.iter().enumerate() {
                    edges[fill[*target]] = (source, position);
                    fill[*target] += 1;
                }
            }
            Incoming { start, edges }
        })
    }
}

/// `(Σ favourable, Σ unfavourable)` of `items`.
pub(crate) fn sum_by_polarity<'a, S: Scalar + 'a>(
    items: impl IntoIterator<Item = &'a EvidenceItem<S>>,
) -> Result<(S, S), TrustError> {
    let mut favourable = S::zero();
    let mut unfavourable = S::zero();
    for item in items {
        match item.polarity {
            Polarity::Favourable => favourable = favourable.add(&item.amount)?,
            Polarity::Unfavourable => unfavourable = unfavourable.add(&item.amount)?,
        }
    }
    Ok((favourable, unfavourable))
}

/// §4.1 for atoms: excludes and counts, weighs the rest, and indexes their dependencies.
fn admit_atoms<S: Scalar>(
    evidence: &AreaEvidence,
    population: &Population,
    weights: &mut AtomWeights<'_, S>,
    exclusions: &mut Exclusions,
) -> Result<(Vec<Admitted<S>>, Vec<Dependency>), TrustError> {
    let mut accepted: Vec<(&Dependency, usize, Polarity, usize, EvidenceClass, S)> =
        Vec::with_capacity(evidence.atoms.len());
    for atom in &evidence.atoms {
        let (Some(source), Some(target)) = (
            population.index(&atom.source),
            population.index(&atom.target),
        ) else {
            count(&mut exclusions.atoms, EvidenceExclusion::UnknownMember);
            continue;
        };
        if atom.observed_at > weights.now {
            count(&mut exclusions.atoms, EvidenceExclusion::FutureObservation);
            continue;
        }
        let Some(mapping) = weights.mapping(&atom.area)? else {
            count(&mut exclusions.atoms, EvidenceExclusion::UnmappedArea);
            continue;
        };
        if population.control(source) == MemberControl::Unknown {
            count(
                &mut exclusions.atoms,
                EvidenceExclusion::UnknownControlSource,
            );
            continue;
        }
        if population.same_key(source, target) {
            count(&mut exclusions.atoms, EvidenceExclusion::SelfEvidence);
            continue;
        }
        let weight = weights.atom(atom.class, &mapping, atom.observed_at)?;
        accepted.push((
            &atom.dependency,
            target,
            atom.polarity,
            source,
            atom.class,
            weight,
        ));
    }
    let mut order: Vec<(u64, usize)> = accepted
        .iter()
        .enumerate()
        .map(|(position, entry)| (name_prefix(entry.0.as_str()), position))
        .collect();
    order.sort_unstable_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| accepted[left.1].0.cmp(accepted[right.1].0))
    });
    let mut rank = vec![0_usize; accepted.len()];
    let mut names: Vec<Dependency> = Vec::new();
    let mut previous: Option<&Dependency> = None;
    for (_, position) in &order {
        let name = accepted[*position].0;
        if previous != Some(name) {
            names.push(name.clone());
            previous = Some(name);
        }
        rank[*position] = names.len() - 1;
    }
    let admitted = accepted
        .into_iter()
        .zip(rank)
        .map(
            |((_, target, polarity, source, class, weight), dependency)| Admitted {
                dependency,
                target,
                polarity,
                source,
                class,
                weight,
            },
        )
        .collect();
    Ok((admitted, names))
}

/// §4.1 for endorsements, then copies of one `(source, referee, dependency)` collapse to their
/// maximum and `e_su` sums the dependencies. Sorted by `(source, referee)`.
fn admit_endorsements<S: Scalar>(
    evidence: &AreaEvidence,
    population: &Population,
    weights: &mut AtomWeights<'_, S>,
    exclusions: &mut Exclusions,
) -> Result<Vec<(usize, usize, S)>, TrustError> {
    let mut accepted: Vec<(usize, usize, &Dependency, S)> = Vec::new();
    for endorsement in &evidence.endorsements {
        let (Some(source), Some(referee)) = (
            population.index(&endorsement.source),
            population.index(&endorsement.referee),
        ) else {
            count(
                &mut exclusions.endorsements,
                EvidenceExclusion::UnknownMember,
            );
            continue;
        };
        if endorsement.observed_at > weights.now {
            count(
                &mut exclusions.endorsements,
                EvidenceExclusion::FutureObservation,
            );
            continue;
        }
        let Some(mapping) = weights.mapping(&endorsement.area)? else {
            count(
                &mut exclusions.endorsements,
                EvidenceExclusion::UnmappedArea,
            );
            continue;
        };
        if population.control(source) == MemberControl::Unknown {
            count(
                &mut exclusions.endorsements,
                EvidenceExclusion::UnknownControlSource,
            );
            continue;
        }
        if population.control(referee) == MemberControl::Unknown {
            count(
                &mut exclusions.endorsements,
                EvidenceExclusion::UnknownControlReferee,
            );
            continue;
        }
        if population.same_key(source, referee) {
            count(
                &mut exclusions.endorsements,
                EvidenceExclusion::SelfEvidence,
            );
            continue;
        }
        let weight = weights.endorsement(&mapping, endorsement.observed_at)?;
        accepted.push((source, referee, &endorsement.dependency, weight));
    }
    accepted.sort_by(|left, right| (left.0, left.1, left.2).cmp(&(right.0, right.1, right.2)));
    let mut collapsed: Vec<(usize, usize, &Dependency, S)> = Vec::with_capacity(accepted.len());
    for entry in accepted {
        match collapsed.last_mut() {
            Some(last) if (last.0, last.1, last.2) == (entry.0, entry.1, entry.2) => {
                last.3 = last.3.maximum(&entry.3);
            }
            _ => collapsed.push(entry),
        }
    }
    let mut summed: Vec<(usize, usize, S)> = Vec::with_capacity(collapsed.len());
    for (source, referee, _, weight) in collapsed {
        match summed.last_mut() {
            Some(last) if (last.0, last.1) == (source, referee) => last.2 = last.2.add(&weight)?,
            _ => summed.push((source, referee, weight)),
        }
    }
    Ok(summed)
}

/// `q_u = (Wq·q0 + c_u) / (Wq + c_u + x_u)` over distinct dependencies (§4.5), exactly, then
/// converted once. Only records of `area` count; a dependency recorded both ways for one
/// assessor counts for neither, and its records are counted as excluded (§3).
fn judge_reliability<S: Scalar>(
    evidence: &AreaEvidence,
    population: &Population,
    area: &AreaId,
    parameters: &TrustParameters,
    exclusions: &mut Exclusions,
) -> Result<Vec<S>, TrustError> {
    let mut records: Vec<(usize, &Dependency, JudgementOutcome)> = Vec::new();
    for record in &evidence.judgements {
        let Some(assessor) = population.index(&record.assessor) else {
            count(&mut exclusions.judgements, EvidenceExclusion::UnknownMember);
            continue;
        };
        if &record.area != area {
            count(&mut exclusions.judgements, EvidenceExclusion::OtherArea);
            continue;
        }
        records.push((assessor, &record.dependency, record.outcome));
    }
    records.sort_unstable();
    let mut tallies = vec![(0_u64, 0_u64); population.members.len()];
    for dependency in records.chunk_by(|left, right| (left.0, left.1) == (right.0, right.1)) {
        let (assessor, _, outcome) = dependency[0];
        if dependency.iter().any(|record| record.2 != outcome) {
            count_many(
                &mut exclusions.judgements,
                EvidenceExclusion::ContradictoryJudgement,
                dependency.len(),
            );
            continue;
        }
        match outcome {
            JudgementOutcome::Corroborated => tallies[assessor].0 += 1,
            JudgementOutcome::Contradicted => tallies[assessor].1 += 1,
        }
    }
    let set = parameters.set();
    let prior = &set.judge_prior_weight * &set.judge_prior;
    tallies
        .into_iter()
        .map(|(corroborated, contradicted)| {
            let corroborated = Rational::from_integer(corroborated);
            let contradicted = Rational::from_integer(contradicted);
            let reliability = (&prior + &corroborated)
                .checked_div(&(&(&set.judge_prior_weight + &corroborated) + &contradicted))
                .ok_or_else(|| refuse("judge prior weight is zero"))?;
            S::from_rational(&reliability)
        })
        .collect()
}

/// §4.6–4.7: `ω_su = b_su·q_u` with `b_su = (r¹+e)/(r¹+e+n¹+W)` from the source's own capped
/// first-hand reports (sorted by `(source, referee)`) and endorsements, then each budget key's
/// rows scaled by `min(1, B/Ĥ)` with `Ĥ = Σ b̂_su`, `b̂_su = (r¹+e)/(r¹+e+W)`. The scale reads no
/// unfavourable evidence and no `q`, so lowering one entry never raises another.
fn referral_rows<S: Scalar>(
    first_hand: &[Admitted<S>],
    endorsements: Vec<(usize, usize, S)>,
    population: &Population,
    judge_reliability: &[S],
    parameters: &TrustParameters,
) -> Result<Vec<TransitionRow<usize, S>>, TrustError> {
    let mut support: Vec<ReferralSupport<S>> = Vec::new();
    for pair in first_hand
        .chunk_by(|left, right| (left.source, left.target) == (right.source, right.target))
    {
        let mut favourable = S::zero();
        let mut unfavourable = S::zero();
        for report in pair {
            match report.polarity {
                Polarity::Favourable => favourable = favourable.add(&report.weight)?,
                Polarity::Unfavourable => unfavourable = unfavourable.add(&report.weight)?,
            }
        }
        support.push(ReferralSupport {
            source: pair[0].source,
            referee: pair[0].target,
            favourable,
            unfavourable,
            endorsed: S::zero(),
            supported: pair
                .iter()
                .any(|report| report.polarity == Polarity::Favourable),
        });
    }
    for (source, referee, endorsed) in endorsements {
        support.push(ReferralSupport {
            source,
            referee,
            favourable: S::zero(),
            unfavourable: S::zero(),
            endorsed,
            supported: true,
        });
    }
    support.sort_by_key(|entry| (entry.source, entry.referee));
    let mut merged: Vec<ReferralSupport<S>> = Vec::with_capacity(support.len());
    for entry in support {
        match merged.last_mut() {
            Some(last) if (last.source, last.referee) == (entry.source, entry.referee) => {
                last.favourable = last.favourable.add(&entry.favourable)?;
                last.unfavourable = last.unfavourable.add(&entry.unfavourable)?;
                last.endorsed = last.endorsed.add(&entry.endorsed)?;
                last.supported |= entry.supported;
            }
            _ => merged.push(entry),
        }
    }

    let set = parameters.set();
    let prior_weight = S::from_rational(&set.prior_weight)?;
    let mut reliance: Vec<(usize, usize, S)> = Vec::with_capacity(merged.len());
    let keys = population
        .budget_key_of
        .iter()
        .max()
        .map_or(0, |key| key + 1);
    let mut key_total = vec![S::zero(); keys];
    for entry in merged {
        if !entry.supported || population.control(entry.referee) == MemberControl::Unknown {
            continue;
        }
        let support = entry.favourable.add(&entry.endorsed)?;
        let favourable_mass = support.add(&prior_weight)?;
        let belief = support.checked_div(&favourable_mass.add(&entry.unfavourable)?)?;
        let favourable_belief = support.checked_div(&favourable_mass)?;
        let omega = belief.mul(&judge_reliability[entry.referee])?;
        let key = population.budget_key_of[entry.source];
        key_total[key] = key_total[key].add(&favourable_belief)?;
        reliance.push((entry.source, entry.referee, omega));
    }
    let mut key_scale: Vec<Option<S>> = vec![None; keys];
    let mut rows: Vec<TransitionRow<usize, S>> = Vec::new();
    for (source, referee, omega) in reliance {
        let key = population.budget_key_of[source];
        let scale = match &key_scale[key] {
            Some(scale) => scale.clone(),
            None => {
                let budget = parameters
                    .budget(population.control(source))
                    .ok_or_else(|| refuse("a source of unknown control has a referral row"))?;
                let scale = S::from_rational(budget)?.ratio_capped_at_one(&key_total[key]);
                key_scale[key] = Some(scale.clone());
                scale
            }
        };
        let weight = omega.mul(&scale)?;
        match rows.last_mut() {
            Some(row) if row.source == source => row.entries.push((referee, weight)),
            _ => rows.push(TransitionRow {
                source,
                entries: vec![(referee, weight)],
            }),
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests;
