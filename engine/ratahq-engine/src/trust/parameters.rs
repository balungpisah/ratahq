//! The governed parameter set (`docs/plans/2026-11-10-trust-math-v2.md` §3).
//!
//! [`TrustParameterSet`] is the signed document as read; [`TrustParameterSet::validate`] is the
//! one place every §3 bound is checked, and the only way to obtain [`TrustParameters`], the form
//! the algorithm accepts. The remaining bound, `C ≥ ρ·max seed share`, depends on the seeds of
//! a view and is checked by the chain when a view starts.

use serde::{Deserialize, Serialize};

use crate::{
    error::TrustError,
    rational::Rational,
    trust::{
        chain::{ChainLimits, ChainParameters, validate_parameters},
        signal::{AreaId, EvidenceClass, MemberControl},
    },
};

/// Fewest and most published decimal places (§3).
pub const DECIMAL_PLACES: std::ops::RangeInclusive<u8> = 2..=9;

/// `ρ`, `W` and `Wq` are at least `2^-PRIOR_WEIGHT_FLOOR_BITS` (§3). Every divisor of §4.6, §4.7 and
/// §6 contains `W`, so the floor keeps it provably positive in
/// [`crate::trust::number::Interval64`].
pub const PRIOR_WEIGHT_FLOOR_BITS: u32 = 16;

/// Largest admitted pair cap `K` (§3). Evidence sums stay far below the `Interval64` range.
pub const MAX_PAIR_CAP: u64 = 1 << 20;

/// Largest decay exponent `floor(age / bucket_seconds)` (§3). An older record counts as this
/// many buckets old, in both number systems, so exact arithmetic never raises a retention to an
/// unbounded power. Pick `retention` and `bucket_seconds` so that `retention^cap` is negligible.
pub const DECAY_EXPONENT_CAP: u64 = 1 << 16;

/// Largest admitted `quantile_series_terms` (§3, §8): the Beta module's own default ceiling.
pub const MAX_QUANTILE_SERIES_TERMS: u32 = crate::beta::DEFAULT_MAX_SERIES_TERMS;

/// One value per evidence class, keyed by the class's wire name.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ClassTable<T> {
    pub outcome_verified: T,
    pub activity_attested: T,
    pub vouch: T,
    pub hearsay: T,
    pub interaction: T,
}

impl<T> ClassTable<T> {
    pub fn get(&self, class: EvidenceClass) -> &T {
        match class {
            EvidenceClass::OutcomeVerified => &self.outcome_verified,
            EvidenceClass::ActivityAttested => &self.activity_attested,
            EvidenceClass::Vouch => &self.vouch,
            EvidenceClass::Hearsay => &self.hearsay,
            EvidenceClass::Interaction => &self.interaction,
        }
    }
}

/// Age discount of one class: `retention^floor(age / bucket_seconds)`, or none.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "kebab-case")]
pub enum TimeDecay {
    Disabled,
    Retention {
        /// `0 < retention ≤ 1`.
        retention: Rational,
        /// `> 0`.
        bucket_seconds: u64,
    },
}

/// `m[from→to]`, the declared weight of evidence given in `from` when evaluating `to`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AreaMapping {
    pub from: AreaId,
    pub to: AreaId,
    /// `0 ≤ factor ≤ 1`.
    pub factor: Rational,
}

/// Row budget `B` per control class; members of unknown control have no row.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClassBudgets {
    pub independent: Rational,
    pub common_control: Rational,
    pub provisional: Rational,
}

/// `0 < weak ≤ moderate ≤ strong`, compared with the published evidence mass `M`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BandThresholds {
    pub weak: Rational,
    pub moderate: Rational,
    pub strong: Rational,
}

/// Inputs above any ceiling are refused before allocation.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceCeilings {
    pub members: usize,
    /// Evidence atoms, endorsements and judgement records together.
    pub atoms: usize,
    /// Referral edges of `P`.
    pub edges: usize,
    pub seed_groups: usize,
}

/// The governed parameter set as written (§3). Exact rationals and integers only.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustParameterSet {
    /// `ρ`, `0 < ρ < 1`.
    pub restart: Rational,
    /// `δ`, `0 < δ ≤ 1`.
    pub decay: Rational,
    /// `D`, `1..=6`.
    pub depth: u32,
    /// `W ≥ 2^-16`.
    pub prior_weight: Rational,
    /// `β0`, `0 < β0 < 1`.
    pub base_rate: Rational,
    /// `q0`, `0 < q0 < 1`.
    pub judge_prior: Rational,
    /// `Wq ≥ 2^-16`.
    pub judge_prior_weight: Rational,
    /// `w[class] ∈ [0, 1]`, non-increasing from `outcome-verified` to `interaction`.
    pub class_weights: ClassTable<Rational>,
    /// `w_e ∈ [0, 1]`.
    pub endorsement_weight: Rational,
    pub time_decay: ClassTable<TimeDecay>,
    /// Age discount of endorsements. §4.6 writes `w_e·decay` without naming whose decay; an
    /// endorsement has no class, so it gets its own.
    pub endorsement_decay: TimeDecay,
    /// `m[c'→c]` for `c' ≠ c`; the identity `m[c→c] = 1` is implicit and not configurable, and an
    /// unlisted pair is 0 (unmapped).
    pub area_mapping: Vec<AreaMapping>,
    /// `0 < K ≤ 2^20`.
    pub pair_cap: Rational,
    /// `B[class] ∈ (0, 1]`.
    pub budgets: ClassBudgets,
    /// `C ∈ (0, 1]`.
    pub clip_cap: Rational,
    /// `q ≥ 1`.
    pub anchor_quorum: usize,
    /// `M_min ≥ 0`.
    pub publication_floor: Rational,
    pub bands: BandThresholds,
    /// `τ ∈ {1/20, 1/10}`.
    pub lower_tail: Rational,
    /// `d ∈ 2..=9`.
    pub decimal_places: u8,
    /// Terms of each Beta series per quantile evaluation point (§8);
    /// `1..=`[`MAX_QUANTILE_SERIES_TERMS`].
    pub quantile_series_terms: u32,
    pub ceilings: ResourceCeilings,
}

/// A parameter set that passed every bound of §3. Only [`TrustParameterSet::validate`] makes one.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct TrustParameters {
    set: TrustParameterSet,
}

fn refuse(reason: impl Into<String>) -> TrustError {
    TrustError::ParameterSet {
        reason: reason.into(),
    }
}

fn in_open_unit(name: &str, value: &Rational) -> Result<(), TrustError> {
    if value <= &Rational::zero() || value >= &Rational::one() {
        return Err(refuse(format!("{name} {value} is outside (0, 1)")));
    }
    Ok(())
}

fn in_closed_unit(name: &str, value: &Rational) -> Result<(), TrustError> {
    if !value.checked_unit_interval() {
        return Err(refuse(format!("{name} {value} is outside [0, 1]")));
    }
    Ok(())
}

fn in_half_open_unit(name: &str, value: &Rational) -> Result<(), TrustError> {
    if value <= &Rational::zero() || value > &Rational::one() {
        return Err(refuse(format!("{name} {value} is outside (0, 1]")));
    }
    Ok(())
}

fn positive(name: &str, value: &Rational) -> Result<(), TrustError> {
    if value <= &Rational::zero() {
        return Err(refuse(format!("{name} {value} is not positive")));
    }
    Ok(())
}

fn prior_weight_floor(name: &str, value: &Rational) -> Result<(), TrustError> {
    let floor = Rational::new(1, 1_i64 << PRIOR_WEIGHT_FLOOR_BITS);
    if value < &floor {
        return Err(refuse(format!("{name} {value} is below {floor}")));
    }
    Ok(())
}

fn valid_decay(name: &str, decay: &TimeDecay) -> Result<(), TrustError> {
    match decay {
        TimeDecay::Disabled => Ok(()),
        TimeDecay::Retention {
            retention,
            bucket_seconds,
        } => {
            in_half_open_unit(&format!("{name} retention"), retention)?;
            if *bucket_seconds == 0 {
                return Err(refuse(format!("{name} bucket_seconds must be positive")));
            }
            Ok(())
        }
    }
}

impl TrustParameterSet {
    /// Checks every bound of §3 and returns the form the algorithm accepts.
    pub fn validate(self) -> Result<TrustParameters, TrustError> {
        validate_parameters(&self.chain_parameters()).map_err(|error| refuse(error.to_string()))?;
        prior_weight_floor("restart", &self.restart)?;
        prior_weight_floor("prior_weight", &self.prior_weight)?;
        in_open_unit("base_rate", &self.base_rate)?;
        in_open_unit("judge_prior", &self.judge_prior)?;
        prior_weight_floor("judge_prior_weight", &self.judge_prior_weight)?;
        let mut stronger: Option<(EvidenceClass, &Rational)> = None;
        for class in EvidenceClass::ALL {
            let weight = self.class_weights.get(class);
            in_closed_unit(&format!("class weight {class:?}"), weight)?;
            if let Some((above, above_weight)) = stronger
                && weight > above_weight
            {
                return Err(refuse(format!(
                    "class weight {class:?} {weight} exceeds the stronger class {above:?} \
                     {above_weight}"
                )));
            }
            stronger = Some((class, weight));
            valid_decay(&format!("time decay {class:?}"), self.time_decay.get(class))?;
        }
        in_closed_unit("endorsement_weight", &self.endorsement_weight)?;
        valid_decay("endorsement decay", &self.endorsement_decay)?;
        let mut pairs: Vec<(&AreaId, &AreaId)> = Vec::with_capacity(self.area_mapping.len());
        for mapping in &self.area_mapping {
            if mapping.from == mapping.to {
                return Err(refuse(format!(
                    "area mapping {}→{} restates the fixed identity factor 1",
                    mapping.from, mapping.to
                )));
            }
            in_closed_unit(
                &format!("area mapping {}→{}", mapping.from, mapping.to),
                &mapping.factor,
            )?;
            pairs.push((&mapping.from, &mapping.to));
        }
        pairs.sort_unstable();
        if let Some(pair) = pairs.windows(2).find(|pair| pair[0] == pair[1]) {
            return Err(refuse(format!(
                "area mapping {}→{} is given twice",
                pair[0].0, pair[0].1
            )));
        }
        positive("pair_cap", &self.pair_cap)?;
        if self.pair_cap > Rational::from_integer(MAX_PAIR_CAP) {
            return Err(refuse(format!(
                "pair_cap {} exceeds {MAX_PAIR_CAP}",
                self.pair_cap
            )));
        }
        for (name, budget) in [
            ("independent", &self.budgets.independent),
            ("common-control", &self.budgets.common_control),
            ("provisional", &self.budgets.provisional),
        ] {
            in_half_open_unit(&format!("budget {name}"), budget)?;
        }
        if self.publication_floor.is_negative() {
            return Err(refuse(format!(
                "publication_floor {} is negative",
                self.publication_floor
            )));
        }
        let BandThresholds {
            weak,
            moderate,
            strong,
        } = &self.bands;
        positive("band weak", weak)?;
        if weak > moderate || moderate > strong {
            return Err(refuse(format!(
                "bands {weak} ≤ {moderate} ≤ {strong} are out of order"
            )));
        }
        if self.lower_tail != Rational::new(1, 20) && self.lower_tail != Rational::new(1, 10) {
            return Err(refuse(format!(
                "lower_tail {} is neither 1/20 nor 1/10",
                self.lower_tail
            )));
        }
        if !DECIMAL_PLACES.contains(&self.decimal_places) {
            return Err(refuse(format!(
                "decimal_places {} is outside 2..=9",
                self.decimal_places
            )));
        }
        if !(1..=MAX_QUANTILE_SERIES_TERMS).contains(&self.quantile_series_terms) {
            return Err(refuse(format!(
                "quantile_series_terms {} is outside 1..={MAX_QUANTILE_SERIES_TERMS}",
                self.quantile_series_terms
            )));
        }
        let ResourceCeilings {
            members,
            atoms,
            edges,
            seed_groups,
        } = self.ceilings;
        for (name, ceiling) in [
            ("members", members),
            ("atoms", atoms),
            ("edges", edges),
            ("seed_groups", seed_groups),
        ] {
            if ceiling == 0 {
                return Err(refuse(format!("ceiling {name} must be positive")));
            }
        }
        Ok(TrustParameters { set: self })
    }

    fn chain_parameters(&self) -> ChainParameters {
        ChainParameters {
            restart: self.restart.clone(),
            decay: self.decay.clone(),
            depth: self.depth,
            clip_cap: self.clip_cap.clone(),
            quorum: self.anchor_quorum,
        }
    }
}

impl TryFrom<TrustParameterSet> for TrustParameters {
    type Error = TrustError;

    fn try_from(set: TrustParameterSet) -> Result<Self, Self::Error> {
        set.validate()
    }
}

impl TrustParameters {
    pub fn set(&self) -> &TrustParameterSet {
        &self.set
    }

    pub fn chain_parameters(&self) -> ChainParameters {
        self.set.chain_parameters()
    }

    pub fn chain_limits(&self) -> ChainLimits {
        ChainLimits {
            max_members: self.set.ceilings.members,
            max_edges: self.set.ceilings.edges,
            max_groups: self.set.ceilings.seed_groups,
        }
    }

    /// `m[from→to]`: 1 for the identity, the declared factor, or 0 when unmapped.
    pub fn mapping_factor(&self, from: &AreaId, to: &AreaId) -> Rational {
        if from == to {
            return Rational::one();
        }
        self.set
            .area_mapping
            .iter()
            .find(|mapping| &mapping.from == from && &mapping.to == to)
            .map_or_else(Rational::zero, |mapping| mapping.factor.clone())
    }

    /// `B` for a member's control class; `None` for unknown control, which has no row.
    pub fn budget(&self, control: MemberControl) -> Option<&Rational> {
        let budgets = &self.set.budgets;
        match control {
            MemberControl::Independent => Some(&budgets.independent),
            MemberControl::CommonControl => Some(&budgets.common_control),
            MemberControl::Provisional => Some(&budgets.provisional),
            MemberControl::Unknown => None,
        }
    }

    /// Bisection evaluations that bring a decided quantile bracket below one grid step
    /// `10^-d`: `ceil(d·log₂10) + 4`, i.e. a bracket at most 1/16 of a step.
    pub fn quantile_bisection_steps(&self) -> u32 {
        let grid = 10_u64.pow(u32::from(self.set.decimal_places));
        let mut steps = 0_u32;
        while (1_u64 << steps) < grid {
            steps += 1;
        }
        steps + 4
    }
}

/// The version id of [`default_trust_parameter_set`]. A change of any value is a new version,
/// never an edit of this one (platform trust API design §4).
pub const TRUST_DEFAULTS_ID: &str = "ratahq-trust-defaults/1";
const THIRTY_DAYS_SECONDS: u64 = 30 * 24 * 60 * 60;

/// `ratahq-trust-defaults/1`: exactly the table of `docs/plans/2026-11-10-platform-trust-api.md`
/// §4 (first values, untuned). The table does not fix `area_mapping` (empty: the served area is
/// one context), `quantile_series_terms` (4,096, the value every trust test runs at) or the
/// resource ceilings (200,000 members, 2,000,000 atoms, 2,000,000 edges, 64 seed groups: the
/// largest scale measured in design §6).
pub fn default_trust_parameter_set() -> TrustParameterSet {
    let monthly = |numerator, denominator| TimeDecay::Retention {
        retention: Rational::new(numerator, denominator),
        bucket_seconds: THIRTY_DAYS_SECONDS,
    };
    TrustParameterSet {
        restart: Rational::new(1, 4),
        decay: Rational::one(),
        depth: 3,
        prior_weight: Rational::from_integer(2),
        base_rate: Rational::new(1, 2),
        judge_prior: Rational::new(1, 4),
        judge_prior_weight: Rational::from_integer(2),
        class_weights: ClassTable {
            outcome_verified: Rational::one(),
            activity_attested: Rational::new(3, 4),
            vouch: Rational::new(1, 2),
            hearsay: Rational::new(1, 8),
            interaction: Rational::new(1, 20),
        },
        endorsement_weight: Rational::new(1, 2),
        time_decay: ClassTable {
            outcome_verified: monthly(17, 18),
            activity_attested: monthly(17, 18),
            vouch: monthly(17, 18),
            hearsay: monthly(17, 18),
            interaction: monthly(3, 4),
        },
        endorsement_decay: monthly(17, 18),
        area_mapping: Vec::new(),
        pair_cap: Rational::from_integer(5),
        budgets: ClassBudgets {
            independent: Rational::one(),
            common_control: Rational::new(1, 2),
            provisional: Rational::new(1, 4),
        },
        clip_cap: Rational::one(),
        anchor_quorum: 1,
        publication_floor: Rational::new(1, 4),
        bands: BandThresholds {
            weak: Rational::new(1, 2),
            moderate: Rational::from_integer(3),
            strong: Rational::from_integer(10),
        },
        lower_tail: Rational::new(1, 10),
        decimal_places: 4,
        quantile_series_terms: 4_096,
        ceilings: ResourceCeilings {
            members: 200_000,
            atoms: 2_000_000,
            edges: 2_000_000,
            seed_groups: 64,
        },
    }
}

/// Canonical `sha256:` digest of an admitted parameter set's JSON bytes.
pub fn parameter_digest(parameters: &TrustParameters) -> Result<String, TrustError> {
    let bytes = serde_json::to_vec(parameters.set()).map_err(|error| TrustError::ParameterSet {
        reason: format!("failed to serialize trust parameter set for digest: {error}"),
    })?;
    Ok(ratahq_canonical::sha256_digest(&bytes))
}

#[cfg(test)]
mod tests;
