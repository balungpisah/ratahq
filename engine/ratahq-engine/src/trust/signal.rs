//! Inputs of the evidence-flow trust computation (`docs/plans/2026-11-10-trust-math-v2.md` §3).
//!
//! Pure data for one area: the engine does no I/O. Times are whole seconds on one clock chosen
//! by the caller (Unix seconds in the service); only differences `now − observed_at` are used.
//! Disputed evidence is removed by the caller before it becomes an atom (§6).

use serde::{Deserialize, Serialize};

use crate::{
    domain::{SubjectId, canonical_identifier},
    rational::Rational,
};

canonical_identifier!(
    /// An area of activity. Trust is computed for one area at a time and never summed across
    /// areas (§1); evidence from another area enters only through a declared mapping factor.
    AreaId,
    "area_id"
);
canonical_identifier!(
    /// Members sharing a budget key are one source for the pair cap (§4.3) and share one row
    /// budget (§4.7): one person with many accounts has one budget.
    BudgetKey,
    "budget_key"
);
canonical_identifier!(
    /// The upstream fact an atom rests on: the activity, or the relayed statement (§3). Copies
    /// of one fact by one source collapse (§4.2); across sources the fact counts once, at its
    /// most trusted reporter (§6).
    Dependency,
    "dependency"
);
canonical_identifier!(
    /// A governed anchor group of the community view (§3, §5).
    SeedGroupId,
    "seed_group_id"
);

/// How the identity layer knows who controls a member (§3).
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MemberControl {
    Independent,
    CommonControl,
    Provisional,
    /// May be a target; never a source of evidence, an endorser, or a referee.
    Unknown,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub id: SubjectId,
    pub budget_key: BudgetKey,
    pub budget_class: MemberControl,
}

/// The closed evidence classes, strongest first: the derived order is that order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EvidenceClass {
    /// A real activity whose outcome is known.
    OutcomeVerified,
    /// First-hand, names an activity.
    ActivityAttested,
    /// First-hand, no activity.
    Vouch,
    /// Relayed.
    Hearsay,
    /// Passive contact.
    Interaction,
}

impl EvidenceClass {
    pub const ALL: [Self; 5] = [
        Self::OutcomeVerified,
        Self::ActivityAttested,
        Self::Vouch,
        Self::Hearsay,
        Self::Interaction,
    ];

    /// Whether the class may build referral (§4.6). Relayed and passive evidence is cheap to
    /// farm, so it counts only as functional evidence at the last step.
    pub const fn is_first_hand(self) -> bool {
        matches!(
            self,
            Self::OutcomeVerified | Self::ActivityAttested | Self::Vouch
        )
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Polarity {
    Favourable,
    Unfavourable,
}

/// One statement by `source` about `target` (§3).
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceAtom {
    pub source: SubjectId,
    pub target: SubjectId,
    pub area: AreaId,
    pub polarity: Polarity,
    pub class: EvidenceClass,
    pub dependency: Dependency,
    /// Seconds; an atom observed after `now` is excluded.
    pub observed_at: u64,
}

/// "I rely on this member's judgement" (§3); feeds referral only (§4.6).
///
/// The specification lists no area for an endorsement. Reliance is per area like everything
/// else, so an endorsement carries one and is weighted by the same mapping factor as an atom.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JudgementEndorsement {
    pub source: SubjectId,
    pub referee: SubjectId,
    pub area: AreaId,
    pub dependency: Dependency,
    /// Seconds; an endorsement given after `now` is excluded.
    pub observed_at: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum JudgementOutcome {
    Corroborated,
    Contradicted,
}

/// An earlier assessment by `assessor` in `area`, under `dependency`, that a real outcome later
/// confirmed or refuted (§3, §4.5). The caller derives these only from terminal resolutions.
///
/// A record counts only for its own area: judgement is not mapped across areas in this version,
/// whatever the area mapping factors say.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JudgementRecord {
    pub assessor: SubjectId,
    pub area: AreaId,
    pub outcome: JudgementOutcome,
    pub dependency: Dependency,
}

/// A governed anchor of the community view.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub member: SubjectId,
    pub group: SeedGroupId,
    /// Strictly positive.
    pub raw_weight: Rational,
}

/// Whose point of view the chain starts from (§3).
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "kebab-case")]
pub enum ViewSeeds {
    /// The governed anchors.
    Community { anchors: Vec<Anchor> },
    /// The viewer alone: one group, weight 1.
    Personal { viewer: SubjectId },
}

/// Everything known about one area's population.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AreaEvidence {
    pub members: Vec<Member>,
    #[serde(default)]
    pub atoms: Vec<EvidenceAtom>,
    #[serde(default)]
    pub endorsements: Vec<JudgementEndorsement>,
    #[serde(default)]
    pub judgements: Vec<JudgementRecord>,
}
