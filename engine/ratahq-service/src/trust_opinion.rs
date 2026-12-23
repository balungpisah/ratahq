//! Live trust opinions (`docs/plans/2026-11-10-platform-trust-api.md` §5): the request and
//! answer of `POST /api/v1/passport/trust-opinion`, the cached area graphs, and the engine runs
//! behind one answer.
//!
//! # Cache
//!
//! One [`AreaGraph<Interval64>`] per (tenant, application, context, governance — the release
//! content digest or the defaults' version id —, decay bucket, tenant evidence journal head, the area's sources that are not currently
//! admitted), built once on the trust compute pool with single flight per key, held in a cache
//! of a configured number of entries ([`DEFAULT_CACHED_AREAS`], least recently used evicted
//! first). A build runs in its own task: a caller that goes away does not stop it, the result is
//! cached, and a retry joins it. An entry for a newer (bucket, journal head) of the same scope
//! evicts the older ones; a read older than a cached entry of its scope is computed and answered
//! without being cached, so an older completion never displaces a newer one.
//!
//! The journal head is the tenant's: every admitted record of the tenant, in any application or
//! context, starts a new entry. A per-scope incremental view replaces it in the hardening phase
//! (`docs/plans/2026-11-10-platform-trust-api.md` §6).
//!
//! Membership admission is identity state, not journal state, so it is part of the key: a graph
//! never reads the records of a source that is not currently an admitted member of the
//! application, and a member leaving or returning selects another graph.
//!
//! The decay bucket: when every decay of the parameter set is disabled the bucket is constant and the
//! graph is evaluated with no time cut (every admitted record counts; nothing ages). Otherwise
//! serving time is quantised to the smallest configured `bucket_seconds` and the graph is
//! evaluated at the last second of the current bucket (its exclusive end minus one second):
//! ages, and therefore opinions, change at bucket boundaries, not continuously, while a record
//! observed at any moment up to serving time counts as soon as the evidence journal head moves.
//!
//! The community view's chain run depends only on the graph and the anchors, so it
//! is run once per entry and kept beside the graph as an engine [`ViewState`]; each new target
//! costs only the last step. Finished community opinions are memoized in the entry too (at most
//! [`MAX_MEMOIZED_COMMUNITY_OPINIONS`] per entry): a repeated community read is a lookup. A
//! personal view runs per request.

use std::{
    collections::BTreeMap,
    future::Future,
    sync::{Arc, Mutex},
};

use ratahq_engine::{
    SubjectId, TrustError,
    trust::{
        explain::Explanation,
        graph::AreaGraph,
        number::Interval64,
        opinion::{Abstention, Band, TrustOpinion},
        parameters::TrustParameters,
        signal::{Anchor, AreaEvidence, EvidenceClass, Polarity, ViewSeeds},
        view::{TrustView, ViewState},
    },
};
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::{Deserialize, Serialize};

use crate::{
    consumer::{ContributionPeriod, ContributionPurpose},
    context_contracts::ContextId,
    error::ServiceError,
    evidence_contracts::MembershipHandle,
    trust_evidence::{MappedArea, MappingDefect, MemberIds, engine_member_id, outside_member},
    trust_release::TrustReleaseAnchor,
};

pub const TRUST_OPINION_METHOD_ID: &str = "ratahq-evidence-flow-trust/1";
/// Referees an explanation lists before it counts the rest as `omitted`.
pub const MAX_EXPLAINED_REFEREES: usize = 16;
/// Area graphs one service instance caches when the runtime config does not say.
pub const DEFAULT_CACHED_AREAS: usize = 8;
/// The largest configurable cache bound.
pub const MAX_CACHED_AREAS: usize = 256;
pub const MAX_MEMOIZED_COMMUNITY_OPINIONS: usize = 1_024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrustOpinionView {
    /// Seeded at the release's governed anchors, or at the platform handle under the defaults.
    Community,
    /// Seeded at the viewer alone.
    Personal,
}

/// `POST /api/v1/passport/trust-opinion`. The grant coordinates are the passport projection's:
/// the subject presented this grant to this recipient for this purpose and period.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustOpinionRequest {
    /// The target's membership handle in the requesting application.
    pub subject: String,
    pub context_id: ContextId,
    pub view: TrustOpinionView,
    /// Required for `personal`, refused for `community`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer: Option<String>,
    /// Optional cross-application source applications in the same tenant whose portable
    /// evidence for the same canonical person enters the opinion at a conservative discount.
    /// Empty reads only the requesting application.
    /// Until sharing is published, any application but the caller's own is refused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
    pub owner_presentation_grant_id: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    #[serde(default)]
    pub explain: bool,
}

/// Why an opinion is not (fully) given: the engine's abstentions plus the service's own.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrustAbstention {
    NoEvidence,
    InsufficientEvidence,
    NoReachableReferee,
    TargetUnknown,
    ResourceBudgetExceeded,
    ArithmeticUnavailable,
    /// A release IS configured for this application and context and cannot serve: it is
    /// outside its effective window, one of its anchors or verifiers is not an active member
    /// with an established continuity entry, or one of these changed while the read was
    /// computed. A broken release is never replaced by the defaults.
    ReleaseUnavailable,
    /// Community view under the defaults, and the platform handle has no outgoing referral
    /// edge in the area: it never attested, first-hand and favourably (`outcome-verified`,
    /// `activity-attested` or `vouch`), anything about another member, so the chain seeded at it
    /// gives weight to nobody but the platform. Nothing is computed.
    NoPlatformAttestation,
    /// A personal view's viewer has a continuity-roster entry that declares a disposition
    /// other than `established`: whose budget the viewer's reports spend is unknown, so the
    /// view is not computed. A viewer with no roster entry is provisional and is served.
    ViewerControlUnknown,
}

impl From<Abstention> for TrustAbstention {
    fn from(abstention: Abstention) -> Self {
        match abstention {
            Abstention::NoEvidence => Self::NoEvidence,
            Abstention::InsufficientEvidence => Self::InsufficientEvidence,
            Abstention::NoReachableReferee => Self::NoReachableReferee,
            Abstention::TargetUnknown => Self::TargetUnknown,
            Abstention::ResourceBudgetExceeded => Self::ResourceBudgetExceeded,
            Abstention::ArithmeticUnavailable => Self::ArithmeticUnavailable,
        }
    }
}

/// Which parameter set an answer was computed under.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ParameterSource {
    /// The built-in set [`crate::trust_release::TRUST_DEFAULTS_ID`]; no release is configured.
    Default,
    /// The configured release's set.
    Release,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrustLineage {
    pub method_id: &'static str,
    pub parameter_source: ParameterSource,
    /// The built-in set's version id; present exactly when `parameter_source` is `default`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameter_set_id: Option<&'static str>,
    /// Present exactly when `parameter_source` is `release`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameter_digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence_journal_head: Option<u64>,
    /// The instant the graph was evaluated at — the last second of the current decay bucket;
    /// absent when the parameter set configures no decay.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evaluated_at_unix_seconds: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrustClassEvidence {
    pub class: EvidenceClass,
    pub polarity: Polarity,
    pub amount: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrustPath {
    /// From a seed to the referee.
    pub members: Vec<String>,
    /// True when any member along this path (typically the seed in default community view) is
    /// the application's platform handle.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_platform: bool,
    pub mass: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrustRefereeExplanation {
    pub member: String,
    /// True when this referee is the application's own platform handle rather than a human peer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_platform: bool,
    pub referee_weight: String,
    pub weight: String,
    pub evidence: Vec<TrustClassEvidence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<TrustPath>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrustExplanation {
    /// When any applies, the explanation carries no number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub withheld_because: Vec<TrustAbstention>,
    pub referees: Vec<TrustRefereeExplanation>,
    pub omitted: usize,
}

/// One served opinion. Decimal values are strings on the parameter set's grid; every value an
/// abstention withholds is absent, never zero.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrustOpinionAnswer {
    pub subject: String,
    /// The `context_id` the opinion is about.
    pub area: ContextId,
    pub view: TrustOpinionView,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub viewer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub favourable: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unfavourable: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lower_bound: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uncertainty: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub band: Option<Band>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contributing_referees: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distinct_dependencies: Option<usize>,
    pub abstentions: Vec<TrustAbstention>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disputed_excluded: Option<usize>,
    pub lineage: TrustLineage,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<TrustExplanation>,
}

/// The coordinates of an answer that do not depend on the computation.
#[derive(Clone, Debug)]
pub(crate) struct AnswerFrame {
    pub subject: MembershipHandle,
    pub area: ContextId,
    pub view: TrustOpinionView,
    pub viewer: Option<MembershipHandle>,
    pub explain: bool,
}

impl AnswerFrame {
    fn empty(&self, lineage: TrustLineage) -> TrustOpinionAnswer {
        TrustOpinionAnswer {
            subject: self.subject.as_str().to_owned(),
            area: self.area.clone(),
            view: self.view,
            viewer: self
                .viewer
                .as_ref()
                .map(|viewer| viewer.as_str().to_owned()),
            favourable: None,
            unfavourable: None,
            evidence: None,
            expected: None,
            lower_bound: None,
            uncertainty: None,
            band: None,
            contributing_referees: None,
            distinct_dependencies: None,
            abstentions: Vec::new(),
            disputed_excluded: None,
            lineage,
            explanation: None,
        }
    }

    /// The typed abstention for a configured release that cannot serve. Nothing else is said.
    pub(crate) fn release_unavailable(
        &self,
        release_digest: String,
        evidence_journal_head: Option<u64>,
    ) -> TrustOpinionAnswer {
        self.abstaining(
            TrustAbstention::ReleaseUnavailable,
            TrustLineage {
                method_id: TRUST_OPINION_METHOD_ID,
                parameter_source: ParameterSource::Release,
                parameter_set_id: None,
                release_digest: Some(release_digest),
                parameter_digest: None,
                evidence_journal_head,
                evaluated_at_unix_seconds: None,
            },
        )
    }

    /// An answer computed from nothing: one abstention, no numbers and no counts.
    pub(crate) fn abstaining(
        &self,
        abstention: TrustAbstention,
        lineage: TrustLineage,
    ) -> TrustOpinionAnswer {
        let mut answer = self.empty(lineage);
        answer.abstentions = vec![abstention];
        answer
    }

    pub(crate) fn published(
        &self,
        computed: &ComputedOpinion,
        disputed_excluded: usize,
        lineage: TrustLineage,
    ) -> TrustOpinionAnswer {
        let mut answer = self.empty(lineage);
        let opinion = &computed.opinion;
        answer.abstentions = opinion
            .abstentions
            .iter()
            .copied()
            .map(TrustAbstention::from)
            .collect();
        // A resource ceiling stopped the computation: the engine counted nothing, and an
        // absent count is not a zero.
        if !opinion
            .abstentions
            .contains(&Abstention::ResourceBudgetExceeded)
        {
            answer.contributing_referees = Some(opinion.contributing_referees);
            answer.distinct_dependencies = Some(opinion.distinct_dependencies);
        }
        if let Some(values) = &opinion.values {
            answer.favourable = Some(values.favourable.to_string());
            answer.unfavourable = Some(values.unfavourable.to_string());
            answer.evidence = Some(values.evidence.to_string());
            answer.expected = Some(values.expected.to_string());
            answer.lower_bound = values.lower_bound.as_ref().map(ToString::to_string);
            answer.uncertainty = Some(values.uncertainty.to_string());
            answer.band = Some(values.band);
        }
        answer.disputed_excluded = Some(disputed_excluded);
        if self.explain {
            answer.explanation = computed.explanation.clone();
        }
        answer
    }
}

/// The engine's opinion about one target and, when asked, its explanation in public ids.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ComputedOpinion {
    pub opinion: TrustOpinion,
    pub explanation: Option<TrustExplanation>,
}

/// One cached area: its mapped input, its graph, and the graph's community chain run.
pub(crate) struct CachedArea {
    pub mapped: MappedArea,
    /// `None` when a resource ceiling stopped the build: every opinion then abstains with
    /// `resource-budget-exceeded`.
    graph: Option<AreaGraph<Interval64>>,
    /// Run on the first community read; the anchors are fixed by the entry's governance key.
    community_view: std::sync::OnceLock<CommunityView>,
    community: Mutex<BTreeMap<(MembershipHandle, bool), Arc<ComputedOpinion>>>,
    #[cfg(test)]
    community_runs: std::sync::atomic::AtomicU64,
}

/// The kept community chain run of one entry's graph.
enum CommunityView {
    Ran(Box<ViewState<Interval64>>),
    /// The chain reached a resource ceiling: every community opinion abstains.
    Exceeded,
}

impl std::fmt::Debug for CachedArea {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CachedArea")
            .field("members", &self.mapped.evidence.members.len())
            .field("atoms", &self.mapped.evidence.atoms.len())
            .field("exceeded", &self.graph.is_none())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum TrustComputeError {
    #[error(transparent)]
    Engine(#[from] TrustError),
    #[error(transparent)]
    Mapping(#[from] MappingDefect),
    #[error("an explanation names a member outside the area")]
    UnmappedMember,
}

impl From<TrustComputeError> for ServiceError {
    fn from(error: TrustComputeError) -> Self {
        ServiceError::ConsumerRefused {
            code: "derivation-refused",
            detail: format!("trust opinion refused: {error}"),
        }
    }
}

fn build_graph(
    evidence: &AreaEvidence,
    mapped: &MappedArea,
    parameters: &TrustParameters,
    now: u64,
) -> Result<Option<AreaGraph<Interval64>>, TrustError> {
    match AreaGraph::<Interval64>::build(evidence, &mapped.area, now, parameters) {
        Ok(graph) => Ok(Some(graph)),
        Err(TrustError::ResourceCeiling { .. }) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Builds the area graph of `mapped` evaluated at `now`.
pub(crate) fn build_area(
    mapped: MappedArea,
    parameters: &TrustParameters,
    now: u64,
) -> Result<CachedArea, TrustComputeError> {
    let graph = build_graph(&mapped.evidence, &mapped, parameters, now)?;
    Ok(CachedArea {
        mapped,
        graph,
        community_view: std::sync::OnceLock::new(),
        community: Mutex::new(BTreeMap::new()),
        #[cfg(test)]
        community_runs: std::sync::atomic::AtomicU64::new(0),
    })
}

impl CachedArea {
    /// True when the graph was built and `anchor` has no outgoing referral edge in it (or is
    /// not in it): a community chain seeded at `anchor` alone reaches nobody else.
    pub(crate) fn anchor_row_empty(&self, anchor: &MembershipHandle) -> bool {
        let Some(graph) = &self.graph else {
            return false;
        };
        let Ok(id) = engine_member_id(anchor) else {
            return false;
        };
        graph
            .member_index(&id)
            .is_none_or(|index| graph.chain().row(index).0.is_empty())
    }

    /// Community chain runs this entry has performed.
    #[cfg(test)]
    pub(crate) fn community_runs(&self) -> u64 {
        self.community_runs
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The community view of `graph`, this entry's graph, run on first use and kept. Two first
    /// readers may both run it; the first kept result serves every later read.
    fn community_view(
        &self,
        graph: &AreaGraph<Interval64>,
        anchors: &[TrustReleaseAnchor],
    ) -> Result<&CommunityView, TrustComputeError> {
        if let Some(kept) = self.community_view.get() {
            return Ok(kept);
        }
        #[cfg(test)]
        self.community_runs
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let ran = match graph.view_state(&community_seeds(anchors)?) {
            Ok(state) => CommunityView::Ran(Box::new(state)),
            Err(TrustError::ResourceCeiling { .. }) => CommunityView::Exceeded,
            Err(error) => return Err(error.into()),
        };
        Ok(self.community_view.get_or_init(|| ran))
    }
}

fn community_seeds(anchors: &[TrustReleaseAnchor]) -> Result<ViewSeeds, MappingDefect> {
    Ok(ViewSeeds::Community {
        anchors: anchors
            .iter()
            .map(|anchor| {
                Ok(Anchor {
                    member: engine_member_id(&anchor.membership_handle)?,
                    group: anchor.anchor_group.clone(),
                    raw_weight: anchor.raw_weight.clone(),
                })
            })
            .collect::<Result<_, MappingDefect>>()?,
    })
}

/// Whose point of view an opinion is computed from.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ViewRequest<'a> {
    Community(&'a [TrustReleaseAnchor]),
    Personal(&'a MembershipHandle),
}

fn exceeded(target: SubjectId, explain: bool) -> ComputedOpinion {
    let reason = Abstention::ResourceBudgetExceeded;
    ComputedOpinion {
        opinion: TrustOpinion::abstaining(target, reason),
        explanation: explain.then(|| TrustExplanation {
            withheld_because: vec![reason.into()],
            referees: Vec::new(),
            omitted: 0,
        }),
    }
}

/// Engine ids of members a one-off graph adds outside the area, with their public handles.
type Outside<'a> = &'a [(SubjectId, &'a MembershipHandle)];

fn public_id(
    members: &MemberIds,
    outside: Outside<'_>,
    id: &SubjectId,
) -> Result<String, TrustComputeError> {
    members
        .public_handle(id)
        .or_else(|| {
            outside
                .iter()
                .find(|(candidate, _)| candidate == id)
                .map(|(_, handle)| *handle)
        })
        .map(|handle| handle.as_str().to_owned())
        .ok_or(TrustComputeError::UnmappedMember)
}

fn public_explanation(
    explanation: Explanation,
    members: &MemberIds,
    outside: Outside<'_>,
    platform: &MembershipHandle,
) -> Result<TrustExplanation, TrustComputeError> {
    let platform_str = platform.as_str();
    let referees = explanation
        .referees
        .into_iter()
        .map(|referee| {
            let path = referee
                .path
                .map(|path| {
                    let path_members: Vec<String> = path
                        .members
                        .iter()
                        .map(|member| public_id(members, outside, member))
                        .collect::<Result<_, _>>()?;
                    let path_has_platform = path_members.iter().any(|m| m == platform_str);
                    Ok::<_, TrustComputeError>(TrustPath {
                        members: path_members,
                        is_platform: path_has_platform,
                        mass: path.mass.to_string(),
                    })
                })
                .transpose()?;
            let member = public_id(members, outside, &referee.member)?;
            let is_platform = member == platform_str;
            Ok(TrustRefereeExplanation {
                member,
                is_platform,
                referee_weight: referee.referee_weight.to_string(),
                weight: referee.weight.to_string(),
                evidence: referee
                    .evidence
                    .into_iter()
                    .map(|evidence| TrustClassEvidence {
                        class: evidence.class,
                        polarity: evidence.polarity,
                        amount: evidence.amount.to_string(),
                    })
                    .collect(),
                path,
            })
        })
        .collect::<Result<_, TrustComputeError>>()?;
    Ok(TrustExplanation {
        withheld_because: explanation
            .withheld_because
            .into_iter()
            .map(TrustAbstention::from)
            .collect(),
        referees,
        omitted: explanation.omitted,
    })
}

/// Runs one view on `graph` for `target`; a resource ceiling reached by the view abstains.
fn run_view(
    graph: &AreaGraph<Interval64>,
    seeds: &ViewSeeds,
    target: &SubjectId,
    explain: bool,
    members: &MemberIds,
    outside: Outside<'_>,
    platform: &MembershipHandle,
) -> Result<ComputedOpinion, TrustComputeError> {
    let view = match graph.view(seeds) {
        Ok(view) => view,
        Err(TrustError::ResourceCeiling { .. }) => return Ok(exceeded(target.clone(), explain)),
        Err(error) => return Err(error.into()),
    };
    view_opinion(&view, target, explain, members, outside, platform)
}

/// The last step of `view` for `target`, and its explanation when asked.
fn view_opinion(
    view: &TrustView<'_, Interval64>,
    target: &SubjectId,
    explain: bool,
    members: &MemberIds,
    outside: Outside<'_>,
    platform: &MembershipHandle,
) -> Result<ComputedOpinion, TrustComputeError> {
    let opinion = view.opinion(target)?;
    let explanation = if explain {
        view.explain(target, MAX_EXPLAINED_REFEREES)?
            .map(|explanation| public_explanation(explanation, members, outside, platform))
            .transpose()?
    } else {
        None
    };
    Ok(ComputedOpinion {
        opinion,
        explanation,
    })
}

/// A one-off graph for a target or viewer that holds no evidence in the area, which the cached
/// graph therefore does not contain. The added member is outside every row, so its control
/// changes no number.
///
/// - target absent: the graph holds the target alone and the view starts at it; no member
///   reported anything about the target, so the engine answers its no-evidence abstentions.
/// - viewer absent (personal view): the graph holds the viewer, the target and every report
///   about the target. Pair caps are per (budget key, target), so the target's reports keep
///   their capped weights, and the viewer, the only weighted member, has no row: exactly the
///   answer of the full graph seeded at a member without evidence.
fn absent_member_opinion(
    area: &CachedArea,
    parameters: &TrustParameters,
    now: u64,
    target: &MembershipHandle,
    viewer: Option<&MembershipHandle>,
    explain: bool,
) -> Result<ComputedOpinion, TrustComputeError> {
    let mapped = &area.mapped;
    let target_id = engine_member_id(target)?;
    let (evidence, seed, added): (AreaEvidence, &MembershipHandle, Vec<&MembershipHandle>) =
        match (mapped.member(target), viewer) {
            (None, _) => (
                AreaEvidence {
                    members: vec![outside_member(target)?],
                    ..AreaEvidence::default()
                },
                target,
                vec![target],
            ),
            (Some(target_member), Some(viewer)) => {
                let atoms: Vec<_> = mapped
                    .evidence
                    .atoms
                    .iter()
                    .filter(|atom| atom.target == target_id)
                    .cloned()
                    .collect();
                let mut members = vec![outside_member(viewer)?, target_member.clone()];
                let all = &mapped.evidence.members;
                for atom in &atoms {
                    if let Ok(index) = all.binary_search_by(|member| member.id.cmp(&atom.source)) {
                        members.push(all[index].clone());
                    }
                }
                members.sort_by(|left, right| left.id.cmp(&right.id));
                members.dedup_by(|left, right| left.id == right.id);
                (
                    AreaEvidence {
                        members,
                        atoms,
                        ..AreaEvidence::default()
                    },
                    viewer,
                    vec![viewer],
                )
            }
            (Some(_), None) => return Err(TrustComputeError::UnmappedMember),
        };
    let outside: Vec<(SubjectId, &MembershipHandle)> = added
        .into_iter()
        .map(|handle| Ok((engine_member_id(handle)?, handle)))
        .collect::<Result<_, MappingDefect>>()?;
    let Some(graph) = build_graph(&evidence, mapped, parameters, now)? else {
        return Ok(exceeded(target_id, explain));
    };
    let seeds = ViewSeeds::Personal {
        viewer: engine_member_id(seed)?,
    };
    run_view(
        &graph,
        &seeds,
        &target_id,
        explain,
        &mapped.members,
        &outside,
        &mapped.platform,
    )
}

/// The opinion about `target` from `view` on the cached `area`. Community opinions are
/// memoized in the entry; personal ones are computed per request.
pub(crate) fn opinion(
    area: &CachedArea,
    parameters: &TrustParameters,
    now: u64,
    target: &MembershipHandle,
    view: ViewRequest<'_>,
    explain: bool,
) -> Result<Arc<ComputedOpinion>, TrustComputeError> {
    let memo_key = (target.clone(), explain);
    if let ViewRequest::Community(_) = view
        && let Some(memoized) = lock(&area.community).get(&memo_key)
    {
        return Ok(Arc::clone(memoized));
    }
    let target_id = engine_member_id(target)?;
    let computed = match (&area.graph, view) {
        (None, _) => exceeded(target_id, explain),
        (Some(graph), view) => {
            let viewer_absent = match view {
                ViewRequest::Personal(viewer) => area.mapped.member(viewer).is_none(),
                ViewRequest::Community(_) => false,
            };
            if area.mapped.member(target).is_none() || viewer_absent {
                let viewer = match view {
                    ViewRequest::Personal(viewer) => Some(viewer),
                    ViewRequest::Community(_) => None,
                };
                absent_member_opinion(area, parameters, now, target, viewer, explain)?
            } else {
                match view {
                    ViewRequest::Community(anchors) => match area.community_view(graph, anchors)? {
                        CommunityView::Exceeded => exceeded(target_id, explain),
                        CommunityView::Ran(state) => view_opinion(
                            &graph.view_with(state)?,
                            &target_id,
                            explain,
                            &area.mapped.members,
                            &[],
                            &area.mapped.platform,
                        )?,
                    },
                    ViewRequest::Personal(viewer) => run_view(
                        graph,
                        &ViewSeeds::Personal {
                            viewer: engine_member_id(viewer)?,
                        },
                        &target_id,
                        explain,
                        &area.mapped.members,
                        &[],
                        &area.mapped.platform,
                    )?,
                }
            }
        }
    };
    let computed = Arc::new(computed);
    if let ViewRequest::Community(_) = view {
        let mut memo = lock(&area.community);
        if memo.len() < MAX_MEMOIZED_COMMUNITY_OPINIONS {
            memo.insert(memo_key, Arc::clone(&computed));
        }
    }
    Ok(computed)
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The part of the cache key one governance serves; its entries differ by position (decay
/// bucket, journal head) and by the excluded sources.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct AreaScope {
    pub tenant: TenantId,
    pub application: ApplicationId,
    pub context: ContextId,
    /// [`crate::trust_release::TrustGovernance::key`]: the release digest or the defaults' id.
    pub governance: String,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct AreaKey {
    pub scope: AreaScope,
    /// The decay bucket start; `None` when the parameter set configures no decay.
    pub bucket: Option<u64>,
    pub journal_head: u64,
    /// The area's sources that are not currently admitted members, sorted.
    pub excluded_sources: Vec<MembershipHandle>,
    /// The same for each source application, sorted.
    pub excluded_cross_app_sources: Vec<(ApplicationId, MembershipHandle)>,
    /// Authorized cross-application source scopes `(source_app, source_subject_handle)`, sorted.
    pub cross_app_sources: Vec<(ApplicationId, MembershipHandle)>,
}

impl AreaKey {
    fn position(&self) -> (Option<u64>, u64) {
        (self.bucket, self.journal_head)
    }
}

/// `(bucket start, graph evaluation time)` for serving time `now` (module docs): the
/// evaluation time is the bucket's last second, `start + bucket_seconds − 1`, which is at or
/// after `now`.
///
/// Without decay nothing ages and the graph is evaluated at `u64::MAX`. That is safe for the
/// engine's only age arithmetic, `now − observed_at` in `AtomWeights::decay`
/// (`ratahq-engine/src/trust/graph.rs`): it is reached only for atoms and endorsements that
/// `admit_atoms` / `admit_endorsements` kept because `observed_at ≤ now`, so it cannot
/// underflow, and with no retention rule `decay` returns 1 before computing it.
pub(crate) fn evaluation_time(bucket_seconds: Option<u64>, now: u64) -> (Option<u64>, u64) {
    match bucket_seconds {
        None => (None, u64::MAX),
        Some(seconds) => {
            let seconds = seconds.max(1);
            let start = now - now % seconds;
            (Some(start), start.saturating_add(seconds - 1))
        }
    }
}

type BuildOutcome = Result<Arc<CachedArea>, ServiceError>;

enum SlotState {
    /// A build task is running; `id` tells this build from a later one of the same key.
    Building {
        id: u64,
        done: tokio::sync::watch::Receiver<Option<BuildOutcome>>,
    },
    Ready(Arc<CachedArea>),
}

struct Slot {
    state: SlotState,
    last_used: u64,
}

type SourcesScope = (TenantId, ApplicationId, ContextId);

#[derive(Default)]
struct CacheState {
    entries: BTreeMap<AreaKey, Slot>,
    tick: u64,
    builds: u64,
    /// The sources of each served area at the newest journal head seen, so a read checks their
    /// admission without scanning the cut again.
    sources: BTreeMap<SourcesScope, (u64, Arc<Vec<MembershipHandle>>)>,
    /// Per-(tenant, application, context) evidence watermarks: when a tenant has tracked scope
    /// watermarks, `TrustAreaCache` keys each scope by its own watermark rather than the
    /// tenant-wide journal head so writes in App B do not invalidate or evict App A's cached
    /// `AreaGraph`.
    scope_watermarks: BTreeMap<SourcesScope, u64>,
    tracked_tenants: std::collections::BTreeSet<TenantId>,
}

impl CacheState {
    fn effective_head(&self, scope: &SourcesScope, tenant_head: u64) -> u64 {
        if self.tracked_tenants.contains(&scope.0) {
            self.scope_watermarks.get(scope).copied().unwrap_or(0)
        } else {
            tenant_head
        }
    }

    fn effective_key(&self, key: &AreaKey) -> AreaKey {
        if !self.tracked_tenants.contains(&key.scope.tenant) {
            return key.clone();
        }
        let scope = (
            key.scope.tenant.clone(),
            key.scope.application.clone(),
            key.scope.context.clone(),
        );
        let head = self.scope_watermarks.get(&scope).copied().unwrap_or(0);
        let mut normalized = key.clone();
        normalized.journal_head = head;
        normalized
    }
}

/// The bounded, single-flight cache of area graphs (module docs). Clones share one cache.
#[derive(Clone)]
pub(crate) struct TrustAreaCache {
    state: Arc<Mutex<CacheState>>,
    capacity: usize,
    /// One gate per tenant: a trust read opens the tenant's cut behind it, so concurrent reads
    /// of one tenant wait for one open instead of each reading the whole tenant.
    cut_gates: Arc<Mutex<BTreeMap<TenantId, Arc<tokio::sync::Mutex<()>>>>>,
}

impl Default for TrustAreaCache {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_CACHED_AREAS)
    }
}

enum Next {
    Ready(Arc<CachedArea>),
    Wait(u64, tokio::sync::watch::Receiver<Option<BuildOutcome>>),
    Start(
        u64,
        tokio::sync::watch::Sender<Option<BuildOutcome>>,
        tokio::sync::watch::Receiver<Option<BuildOutcome>>,
    ),
    Uncached,
}

impl TrustAreaCache {
    /// A cache of at most `capacity` areas (at least one).
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self {
            state: Arc::default(),
            capacity: capacity.max(1),
            cut_gates: Arc::default(),
        }
    }

    /// Record that `(tenant, application, context)` advanced to `revision`. Once a tenant
    /// records any per-scope watermark, cache invalidation for that tenant is scoped to each
    /// `(tenant, application, context)` watermark so writes in one application/context never
    /// evict or force rebuilds of another application's cached `AreaGraph`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn record_scope_watermark(&self, scope: SourcesScope, revision: u64) {
        let mut state = lock(&self.state);
        state.tracked_tenants.insert(scope.0.clone());
        let entry = state.scope_watermarks.entry(scope).or_insert(0);
        if revision > *entry {
            *entry = revision;
        }
    }

    /// The recorded per-scope watermark for `(tenant, application, context)`, if any.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn scope_watermark(&self, scope: &SourcesScope) -> Option<u64> {
        lock(&self.state).scope_watermarks.get(scope).copied()
    }

    /// The cached area for `key`, building it with `build` when absent. Concurrent callers of
    /// one key share one build. The build runs in its own task: it completes and is cached even
    /// when every caller went away, and a later caller joins it. A failed build leaves the key
    /// absent for the next caller.
    pub(crate) async fn get_or_build<F, Fut>(&self, key: AreaKey, build: F) -> BuildOutcome
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = BuildOutcome> + Send + 'static,
    {
        let (effective_key, next) = self.next(&key);
        match next {
            Next::Ready(area) => Ok(area),
            Next::Uncached => {
                self.count_build();
                build().await
            }
            Next::Start(id, sender, receiver) => {
                self.count_build();
                let work = build();
                let cache = self.clone();
                let built = effective_key.clone();
                tokio::spawn(async move {
                    let outcome = work.await;
                    cache.settle(&built, id, outcome.as_ref().ok());
                    // No receiver left means the entry was evicted and nobody waits.
                    let _ = sender.send(Some(outcome));
                });
                self.wait(&effective_key, id, receiver).await
            }
            Next::Wait(id, receiver) => self.wait(&effective_key, id, receiver).await,
        }
    }

    fn next(&self, key: &AreaKey) -> (AreaKey, Next) {
        let mut state = lock(&self.state);
        let key = state.effective_key(key);
        if state
            .entries
            .keys()
            .any(|cached| cached.scope == key.scope && cached.position() > key.position())
        {
            return (key, Next::Uncached);
        }
        state.tick += 1;
        let tick = state.tick;
        state
            .entries
            .retain(|cached, _| cached.scope != key.scope || cached.position() >= key.position());
        if let Some(slot) = state.entries.get_mut(&key) {
            slot.last_used = tick;
            let next = match &slot.state {
                SlotState::Ready(area) => Next::Ready(Arc::clone(area)),
                SlotState::Building { id, done } => Next::Wait(*id, done.clone()),
            };
            return (key, next);
        }
        let (sender, receiver) = tokio::sync::watch::channel(None);
        state.entries.insert(
            key.clone(),
            Slot {
                state: SlotState::Building {
                    id: tick,
                    done: receiver.clone(),
                },
                last_used: tick,
            },
        );
        while state.entries.len() > self.capacity {
            let Some(oldest) = state
                .entries
                .iter()
                .min_by_key(|(_, slot)| slot.last_used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            state.entries.remove(&oldest);
        }
        (key, Next::Start(tick, sender, receiver))
    }

    /// Records the end of build `id` of `key`: kept when it succeeded, forgotten otherwise.
    fn settle(&self, key: &AreaKey, id: u64, built: Option<&Arc<CachedArea>>) {
        let mut state = lock(&self.state);
        let Some(slot) = state.entries.get_mut(key) else {
            return;
        };
        if !matches!(slot.state, SlotState::Building { id: building, .. } if building == id) {
            return;
        }
        match built {
            Some(area) => slot.state = SlotState::Ready(Arc::clone(area)),
            None => {
                state.entries.remove(key);
            }
        }
    }

    async fn wait(
        &self,
        key: &AreaKey,
        id: u64,
        mut receiver: tokio::sync::watch::Receiver<Option<BuildOutcome>>,
    ) -> BuildOutcome {
        let outcome = receiver
            .wait_for(Option::is_some)
            .await
            .ok()
            .and_then(|outcome| outcome.clone());
        match outcome {
            Some(outcome) => outcome,
            None => {
                // The build task ended without a result (it panicked).
                self.settle(key, id, None);
                Err(ServiceError::DurableStateUnreadable {
                    detail: "trust area build ended without a result".to_owned(),
                })
            }
        }
    }

    fn count_build(&self) {
        let mut state = lock(&self.state);
        state.builds = state.builds.saturating_add(1);
    }

    /// Runs `open` behind `tenant`'s gate: one cut open per tenant at a time.
    pub(crate) async fn open_cut_serially<T, Fut>(
        &self,
        tenant: &TenantId,
        open: impl FnOnce() -> Fut,
    ) -> T
    where
        Fut: Future<Output = T>,
    {
        let gate = Arc::clone(lock(&self.cut_gates).entry(tenant.clone()).or_default());
        let _serial = gate.lock().await;
        open().await
    }

    /// The sources kept for `scope` at its effective watermark (or `head` when per-scope
    /// watermarks are not tracked for this tenant).
    pub(crate) fn sources(
        &self,
        scope: &SourcesScope,
        head: u64,
    ) -> Option<Arc<Vec<MembershipHandle>>> {
        let state = lock(&self.state);
        let effective = state.effective_head(scope, head);
        state
            .sources
            .get(scope)
            .filter(|(kept, _)| *kept == effective)
            .map(|(_, sources)| Arc::clone(sources))
    }

    /// Keeps `sources` of `scope` at its effective watermark unless a newer watermark is kept.
    pub(crate) fn keep_sources(
        &self,
        scope: SourcesScope,
        head: u64,
        sources: Arc<Vec<MembershipHandle>>,
    ) {
        let mut state = lock(&self.state);
        let effective = state.effective_head(&scope, head);
        match state.sources.get(&scope) {
            Some((kept, _)) if *kept > effective => {}
            _ => {
                state.sources.insert(scope, (effective, sources));
            }
        }
    }

    /// Builds started since the cache was created.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn builds(&self) -> u64 {
        lock(&self.state).builds
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn cached_keys(&self) -> Vec<AreaKey> {
        lock(&self.state).entries.keys().cloned().collect()
    }

    /// Community chain runs performed by the entries currently cached.
    #[cfg(test)]
    pub(crate) fn community_runs(&self) -> u64 {
        lock(&self.state)
            .entries
            .values()
            .filter_map(|slot| match &slot.state {
                SlotState::Ready(area) => Some(area.community_runs()),
                SlotState::Building { .. } => None,
            })
            .sum()
    }
}

#[cfg(test)]
pub(crate) mod tests_support;

#[cfg(test)]
#[path = "trust_opinion_tests.rs"]
mod tests;

#[cfg(test)]
mod scope_watermark_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::trust_evidence::{AreaSelection, map_area};
    use crate::trust_release::trust_defaults;
    use std::collections::BTreeSet;

    #[tokio::test]
    async fn per_scope_watermarks_prevent_app_b_writes_from_evicting_app_a() {
        let cache = TrustAreaCache::with_capacity(8);
        let tenant = TenantId::new("tenant-scope").unwrap();
        let app_a = ApplicationId::new("app-a").unwrap();
        let app_b = ApplicationId::new("app-b").unwrap();
        let ctx_a = ContextId::new("ctx-a").unwrap();
        let ctx_b = ContextId::new("ctx-b").unwrap();

        let scope_a = (tenant.clone(), app_a.clone(), ctx_a.clone());
        let scope_b = (tenant.clone(), app_b.clone(), ctx_b.clone());

        cache.record_scope_watermark(scope_a.clone(), 5);
        assert_eq!(cache.scope_watermark(&scope_a), Some(5));

        let platform_a = MembershipHandle::new("a".repeat(32)).unwrap();
        let make_area = |app: &ApplicationId, ctx: &ContextId, platform: &MembershipHandle| {
            let excluded = BTreeSet::new();
            let mapped = map_area(
                &[],
                None,
                &AreaSelection {
                    application: app,
                    context: ctx,
                    platform,
                    anchors: vec![platform],
                    verifiers: BTreeSet::from([platform]),
                    excluded_sources: &excluded,
                    cutoff: 1_000,
                },
            )
            .unwrap();
            Arc::new(build_area(mapped, &trust_defaults().unwrap().parameters, 1_000).unwrap())
        };

        let key_a_at_5 = AreaKey {
            scope: AreaScope {
                tenant: tenant.clone(),
                application: app_a.clone(),
                context: ctx_a.clone(),
                governance: "ratahq-trust-defaults/1".to_owned(),
            },
            bucket: Some(0),
            journal_head: 5,
            excluded_sources: Vec::new(),
            excluded_cross_app_sources: Vec::new(),
            cross_app_sources: Vec::new(),
        };
        let built_a = make_area(&app_a, &ctx_a, &platform_a);
        cache
            .get_or_build(key_a_at_5.clone(), move || async move { Ok(built_a) })
            .await
            .unwrap();
        assert_eq!(cache.builds(), 1);

        // App B advances tenant journal head to 10.
        cache.record_scope_watermark(scope_b, 10);

        // App A queried with tenant journal head 10 still resolves to scope_a watermark 5:
        // cache HIT, zero extra builds!
        let mut key_a_at_10 = key_a_at_5;
        key_a_at_10.journal_head = 10;
        let built_a_unused = make_area(&app_a, &ctx_a, &platform_a);
        cache
            .get_or_build(key_a_at_10, move || async move { Ok(built_a_unused) })
            .await
            .unwrap();
        assert_eq!(
            cache.builds(),
            1,
            "App B write must not invalidate or rebuild App A's cached AreaGraph"
        );
    }
}
