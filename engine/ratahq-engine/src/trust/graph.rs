//! Per-area construction (`docs/plans/2026-11-10-trust-math-v2.md` §4, steps 1–7).
//!
//! [`AreaGraph::build`] turns one area's evidence into the referral matrix `P` (a
//! [`PreparedChain`]), the pair evidence indexed by target, and the judge reliabilities `q_u`.
//! Everything is generic over [`Scalar`] and written in the spec's continuous form: every cap
//! is a product with `min(1, ·)` ([`Scalar::ratio_capped_at_one`]), never a branch on a value,
//! so [`crate::rational::Rational`] and [`crate::trust::number::Interval64`] take the same path.
//! Inclusion decisions (exclusions, which pairs have a referral edge) are categorical: they
//! read only the input records and the exact parameter set, never a computed value.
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
        parameters::{TimeDecay, TrustParameters},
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
}

/// Excluded records per kind and reason.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct Exclusions {
    pub atoms: BTreeMap<EvidenceExclusion, usize>,
    pub endorsements: BTreeMap<EvidenceExclusion, usize>,
    pub judgements: BTreeMap<EvidenceExclusion, usize>,
}

fn count(counts: &mut BTreeMap<EvidenceExclusion, usize>, reason: EvidenceExclusion) {
    *counts.entry(reason).or_insert(0) += 1;
}

/// One collapsed fact about a target after §4.2–4.4: what `source` contributes under
/// `dependency`, already shared with the fact's other sources and scaled by the pair cap.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceItem<S> {
    pub source: usize,
    pub polarity: Polarity,
    /// The strongest class among the copies collapsed into this item. Labels are categorical
    /// and never chosen by comparing computed weights (§7).
    pub class: EvidenceClass,
    /// Index into [`AreaGraph::dependencies`].
    pub dependency: usize,
    /// `c_j · min(1, K/S)`.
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

/// One area's evidence, constructed for evaluation at `now` (§4).
#[derive(Debug)]
pub struct AreaGraph<S> {
    area: AreaId,
    now: u64,
    parameters: TrustParameters,
    members: Vec<Member>,
    budget_key_of: Vec<usize>,
    judge_reliability: Vec<S>,
    chain: PreparedChain<S>,
    evidence_start: Vec<usize>,
    evidence: Vec<EvidenceItem<S>>,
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
    /// `observed_at ≤ now`.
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
        let exponent = (self.now - observed_at) / bucket_seconds;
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

/// An item before its target is known to be grouped.
struct Item<S> {
    target: usize,
    item: EvidenceItem<S>,
}

/// §4 steps 2–4 over admitted atoms: copies collapse to their maximum, one fact counts once
/// across its sources, and the members of one budget key share the pair cap `K` per target.
/// The result is sorted by `(target, budget key, source, polarity, class, dependency)`.
fn pair_evidence<S: Scalar>(
    mut admitted: Vec<Admitted<S>>,
    budget_key_of: &[usize],
    pair_cap: &S,
) -> Result<Vec<Item<S>>, TrustError> {
    admitted.sort_unstable_by_key(|atom| {
        (
            atom.dependency,
            atom.target,
            atom.polarity,
            atom.source,
            atom.class,
        )
    });
    let mut collapsed: Vec<Admitted<S>> = Vec::with_capacity(admitted.len());
    for atom in admitted {
        match collapsed.last_mut() {
            Some(last)
                if (last.dependency, last.target, last.polarity, last.source)
                    == (atom.dependency, atom.target, atom.polarity, atom.source) =>
            {
                // Sorted by class within the copy, so `last.class` is already the strongest.
                last.weight = last.weight.maximum(&atom.weight);
            }
            _ => collapsed.push(atom),
        }
    }

    let mut items: Vec<Item<S>> = Vec::with_capacity(collapsed.len());
    for fact in collapsed.chunk_by(|left, right| {
        (left.dependency, left.target, left.polarity)
            == (right.dependency, right.target, right.polarity)
    }) {
        let mut total = S::zero();
        let mut cap = S::zero();
        for copy in fact {
            total = total.add(&copy.weight)?;
            cap = cap.maximum(&copy.weight);
        }
        for copy in fact {
            items.push(Item {
                target: copy.target,
                item: EvidenceItem {
                    source: copy.source,
                    polarity: copy.polarity,
                    class: copy.class,
                    dependency: copy.dependency,
                    amount: cap.mul(&copy.weight.ratio_capped_at_one(&total))?,
                },
            });
        }
    }

    items.sort_unstable_by_key(|entry| {
        let item = &entry.item;
        (
            entry.target,
            budget_key_of[item.source],
            item.source,
            item.polarity,
            item.class,
            item.dependency,
        )
    });
    let mut start = 0;
    while start < items.len() {
        let group = (items[start].target, budget_key_of[items[start].item.source]);
        let mut end = start;
        let mut total = S::zero();
        while end < items.len()
            && (items[end].target, budget_key_of[items[end].item.source]) == group
        {
            total = total.add(&items[end].item.amount)?;
            end += 1;
        }
        let factor = pair_cap.ratio_capped_at_one(&total);
        for entry in &mut items[start..end] {
            entry.item.amount = entry.item.amount.mul(&factor)?;
        }
        start = end;
    }
    Ok(items)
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
    /// classes; one assessor's dependency both corroborated and contradicted. Records that §4.1
    /// excludes are counted in [`AreaGraph::exclusions`], not refused.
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
        let functional = pair_evidence(admitted, &population.budget_key_of, &pair_cap)?;
        let first_hand = pair_evidence(first_hand, &population.budget_key_of, &pair_cap)?;

        let judge_reliability =
            judge_reliability(evidence, &population, parameters, &mut exclusions)?;
        let endorsements =
            admit_endorsements(evidence, &population, &mut weights, &mut exclusions)?;
        let rows = referral_rows(
            &first_hand,
            endorsements,
            &population,
            &judge_reliability,
            parameters,
        )?;
        let chain = PreparedChain::new(
            population.members.len(),
            &rows,
            &parameters.chain_parameters(),
            &parameters.chain_limits(),
        )?;

        let mut evidence_start = Vec::with_capacity(population.members.len() + 1);
        let mut items = Vec::with_capacity(functional.len());
        let mut cursor = functional.into_iter().peekable();
        for target in 0..population.members.len() {
            evidence_start.push(items.len());
            while let Some(entry) = cursor.next_if(|entry| entry.target == target) {
                items.push(entry.item);
            }
        }
        evidence_start.push(items.len());

        Ok(Self {
            area: area.clone(),
            now,
            parameters: parameters.clone(),
            members: population.members,
            budget_key_of: population.budget_key_of,
            judge_reliability,
            chain,
            evidence_start,
            evidence: items,
            dependencies,
            exclusions,
            incoming: OnceLock::new(),
        })
    }

    pub fn area(&self) -> &AreaId {
        &self.area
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

    /// Every evidence item about `target`, sorted by `(budget key, source, polarity, class,
    /// dependency)`: one source's items are contiguous.
    pub fn evidence_about(&self, target: usize) -> &[EvidenceItem<S>] {
        match (
            self.evidence_start.get(target),
            self.evidence_start.get(target + 1),
        ) {
            (Some(start), Some(end)) => &self.evidence[*start..*end],
            _ => &[],
        }
    }

    /// `(r_st, n_st)` after §4.4.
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
/// converted once.
fn judge_reliability<S: Scalar>(
    evidence: &AreaEvidence,
    population: &Population,
    parameters: &TrustParameters,
    exclusions: &mut Exclusions,
) -> Result<Vec<S>, TrustError> {
    let mut records: Vec<(usize, &Dependency, JudgementOutcome)> = Vec::new();
    for record in &evidence.judgements {
        match population.index(&record.assessor) {
            Some(assessor) => records.push((assessor, &record.dependency, record.outcome)),
            None => count(&mut exclusions.judgements, EvidenceExclusion::UnknownMember),
        }
    }
    records.sort_unstable();
    records.dedup();
    let mut tallies = vec![(0_u64, 0_u64); population.members.len()];
    for pair in records.windows(2) {
        if (pair[0].0, pair[0].1) == (pair[1].0, pair[1].1) {
            return Err(refuse(format!(
                "member {} has dependency {} both corroborated and contradicted",
                population.members[pair[0].0].id, pair[0].1
            )));
        }
    }
    for (assessor, _, outcome) in records {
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

/// §4.6–4.7: `ω_su = b_su·q_u` with `b_su = (r¹+e)/(r¹+e+n¹+W)` from first-hand evidence and
/// endorsements, then each budget key's rows scaled by `min(1, B/H)`.
fn referral_rows<S: Scalar>(
    first_hand: &[Item<S>],
    endorsements: Vec<(usize, usize, S)>,
    population: &Population,
    judge_reliability: &[S],
    parameters: &TrustParameters,
) -> Result<Vec<TransitionRow<usize, S>>, TrustError> {
    let mut support: Vec<ReferralSupport<S>> = Vec::new();
    for pair in first_hand.chunk_by(|left, right| {
        (left.target, left.item.source) == (right.target, right.item.source)
    }) {
        let (favourable, unfavourable) = sum_by_polarity(pair.iter().map(|entry| &entry.item))?;
        support.push(ReferralSupport {
            source: pair[0].item.source,
            referee: pair[0].target,
            favourable,
            unfavourable,
            endorsed: S::zero(),
            supported: pair
                .iter()
                .any(|entry| entry.item.polarity == Polarity::Favourable),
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
        let belief = support.checked_div(&support.add(&entry.unfavourable)?.add(&prior_weight)?)?;
        let omega = belief.mul(&judge_reliability[entry.referee])?;
        let key = population.budget_key_of[entry.source];
        key_total[key] = key_total[key].add(&omega)?;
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
