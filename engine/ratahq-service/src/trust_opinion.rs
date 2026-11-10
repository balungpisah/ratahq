//! Live trust opinions (`docs/plans/2026-11-10-platform-trust-api.md` §5): the request and
//! answer of `POST /api/v1/passport/trust-opinion`, the cached area graphs, and the engine runs
//! behind one answer.
//!
//! # Cache
//!
//! One [`AreaGraph<Interval64>`] per (tenant, application, context, release content digest,
//! decay bucket, tenant evidence journal head), built once on the bounded compute pool with
//! single flight per key, held in a cache of at most [`MAX_CACHED_AREAS`] entries (least
//! recently used evicted first). An entry for a newer journal head of the same scope evicts the
//! older ones; a read whose cut is older than a cached head is computed and answered without
//! being cached, so an older completion never displaces a newer head.
//!
//! The decay bucket: when every decay of the release is disabled the bucket is constant and the
//! graph is evaluated with no time cut (every admitted record counts; nothing ages). Otherwise
//! serving time is quantised to the smallest configured `bucket_seconds` and the graph is
//! evaluated at the last second of the current bucket (its exclusive end minus one second):
//! ages, and therefore opinions, change at bucket boundaries, not continuously, while a record
//! observed at any moment up to serving time counts as soon as the evidence journal head moves.
//!
//! The community view's chain run depends only on the graph and the release's anchors, so it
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
pub const MAX_CACHED_AREAS: usize = 64;
pub const MAX_MEMOIZED_COMMUNITY_OPINIONS: usize = 1_024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrustOpinionView {
    /// Seeded at the release's governed anchors.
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
    /// No release is configured for this application and context, it is outside its effective
    /// window, or one of its anchors is not an active member with an established continuity
    /// entry. Nothing is computed with defaults.
    ReleaseUnavailable,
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

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrustLineage {
    pub method_id: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameter_digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence_journal_head: Option<u64>,
    /// The instant the graph was evaluated at — the last second of the current decay bucket;
    /// absent when no decay is configured.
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
    pub mass: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrustRefereeExplanation {
    pub member: String,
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

/// One served opinion. Decimal values are strings on the release's grid; every value an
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

    /// The typed abstention for a release that cannot serve. Nothing else is said.
    pub(crate) fn release_unavailable(
        &self,
        release_digest: Option<String>,
        evidence_journal_head: Option<u64>,
    ) -> TrustOpinionAnswer {
        let mut answer = self.empty(TrustLineage {
            method_id: TRUST_OPINION_METHOD_ID,
            release_digest,
            parameter_digest: None,
            evidence_journal_head,
            evaluated_at_unix_seconds: None,
        });
        answer.abstentions = vec![TrustAbstention::ReleaseUnavailable];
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
        answer.contributing_referees = Some(opinion.contributing_referees);
        answer.distinct_dependencies = Some(opinion.distinct_dependencies);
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
    /// Run on the first community read; the anchors are fixed by the entry's release digest.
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
) -> Result<TrustExplanation, TrustComputeError> {
    let referees = explanation
        .referees
        .into_iter()
        .map(|referee| {
            let path = referee
                .path
                .map(|path| {
                    Ok::<_, TrustComputeError>(TrustPath {
                        members: path
                            .members
                            .iter()
                            .map(|member| public_id(members, outside, member))
                            .collect::<Result<_, _>>()?,
                        mass: path.mass.to_string(),
                    })
                })
                .transpose()?;
            Ok(TrustRefereeExplanation {
                member: public_id(members, outside, &referee.member)?,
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
) -> Result<ComputedOpinion, TrustComputeError> {
    let view = match graph.view(seeds) {
        Ok(view) => view,
        Err(TrustError::ResourceCeiling { .. }) => return Ok(exceeded(target.clone(), explain)),
        Err(error) => return Err(error.into()),
    };
    view_opinion(&view, target, explain, members, outside)
}

/// The last step of `view` for `target`, and its explanation when asked.
fn view_opinion(
    view: &TrustView<'_, Interval64>,
    target: &SubjectId,
    explain: bool,
    members: &MemberIds,
    outside: Outside<'_>,
) -> Result<ComputedOpinion, TrustComputeError> {
    let opinion = view.opinion(target)?;
    let explanation = if explain {
        view.explain(target, MAX_EXPLAINED_REFEREES)?
            .map(|explanation| public_explanation(explanation, members, outside))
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

/// The cache key without the journal head: entries of one scope differ only by head.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct AreaScope {
    pub tenant: TenantId,
    pub application: ApplicationId,
    pub context: ContextId,
    pub release_digest: String,
    /// The decay bucket start; `None` when the release configures no decay.
    pub bucket: Option<u64>,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct AreaKey {
    pub scope: AreaScope,
    pub journal_head: u64,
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

type AreaCell = Arc<tokio::sync::OnceCell<Arc<CachedArea>>>;

struct Slot {
    cell: AreaCell,
    last_used: u64,
}

#[derive(Default)]
struct CacheState {
    entries: BTreeMap<AreaKey, Slot>,
    tick: u64,
    builds: u64,
}

/// The bounded, single-flight cache of area graphs (module docs). Clones share one cache.
#[derive(Clone, Default)]
pub(crate) struct TrustAreaCache {
    state: Arc<Mutex<CacheState>>,
}

impl TrustAreaCache {
    /// The cached area for `key`, building it with `build` when absent. Concurrent callers of
    /// one key share one build; a failed or cancelled build leaves the key absent for the next
    /// caller.
    pub(crate) async fn get_or_build<F, Fut>(
        &self,
        key: AreaKey,
        build: F,
    ) -> Result<Arc<CachedArea>, ServiceError>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Arc<CachedArea>, ServiceError>>,
    {
        let cell =
            {
                let mut state = lock(&self.state);
                if state.entries.keys().any(|cached| {
                    cached.scope == key.scope && cached.journal_head > key.journal_head
                }) {
                    None
                } else {
                    state.tick += 1;
                    let tick = state.tick;
                    state.entries.retain(|cached, _| {
                        cached.scope != key.scope || cached.journal_head >= key.journal_head
                    });
                    let cell = match state.entries.get_mut(&key) {
                        Some(slot) => {
                            slot.last_used = tick;
                            Arc::clone(&slot.cell)
                        }
                        None => {
                            let cell: AreaCell = Arc::default();
                            state.entries.insert(
                                key.clone(),
                                Slot {
                                    cell: Arc::clone(&cell),
                                    last_used: tick,
                                },
                            );
                            while state.entries.len() > MAX_CACHED_AREAS {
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
                            cell
                        }
                    };
                    Some(cell)
                }
            };
        let Some(cell) = cell else {
            self.count_build();
            return build().await;
        };
        let built = cell
            .get_or_try_init(|| {
                self.count_build();
                build()
            })
            .await
            .map(Arc::clone);
        if built.is_err() {
            let mut state = lock(&self.state);
            if state
                .entries
                .get(&key)
                .is_some_and(|slot| Arc::ptr_eq(&slot.cell, &cell) && !slot.cell.initialized())
            {
                state.entries.remove(&key);
            }
        }
        built
    }

    fn count_build(&self) {
        let mut state = lock(&self.state);
        state.builds = state.builds.saturating_add(1);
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
            .filter_map(|slot| slot.cell.get())
            .map(|area| area.community_runs())
            .sum()
    }
}

#[cfg(test)]
pub(crate) mod tests_support;

#[cfg(test)]
#[path = "trust_opinion_tests.rs"]
mod tests;
