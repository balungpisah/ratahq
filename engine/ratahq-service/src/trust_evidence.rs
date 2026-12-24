//! Authenticated ledger records → `ratahq_engine::trust` inputs for one application and one
//! area (`docs/plans/2026-11-10-platform-trust-api.md` §3).
//!
//! Input: the tenant's authenticated derivation cut (erased records are already absent) and its
//! governor-authenticated continuity roster. The records read are the requesting application's own
//! in the area's `context_id` or in a context the parameters map into it, and, for each source
//! application the person's grant authorizes, its assessments and portable claims about that
//! person in the same `context_id`, at a discount and through one bridge member.
//!
//! | Record (lifecycle Active) | Engine input |
//! | --- | --- |
//! | assessment, meaning `observation`, by the platform handle | `outcome-verified` atom; no judgement record |
//! | assessment, meaning `observation` | `activity-attested` atom, actor → subject, polarity from the direction, dependency = upstream fact |
//! | … whose counting resolutions all corroborate | `outcome-verified` atom; corroborated judgement record for the actor |
//! | … whose counting resolutions all contradict | no atom (counted: contradicted); contradicted judgement record for the actor |
//! | … whose counting resolutions disagree | `activity-attested` atom, no judgement (counted: verification contested) |
//! | assessment, meaning `inferred-capability` or `collaboration-willingness` | `vouch` atom |
//! | portable claim | favourable `vouch` atom; dependency = the claim itself |
//! | typed interaction event | favourable `interaction` atom; dependency = upstream fact |
//! | safety report, boundary action | not an input (counted: restricted) |
//! | outcome, resolution | not an input; they only decide verification |
//!
//! A disputed record of an input kind, or one that replaces a disputed record, is counted against
//! its subject and left out; corrected, withdrawn and revoked records are left out. A record whose
//! actor is not currently an admitted member of the application is left out (counted: source not
//! admitted), so a departed member never carries weight and is never named in an explanation.
//!
//! # Who verifies
//!
//! Verification is governance, like anchoring. A resolution *counts* for an observation
//! assessment only when all of these hold at the graph's evaluation time:
//!
//! - it is Active, occurred before the evaluation time and was ingested by it, and names the
//!   assessment;
//! - its actor is one of the verifiers: the release's (its anchors when it names none), or the
//!   platform handle under the defaults;
//!   any other actor's resolution has no effect (counted: resolution not by a verifier);
//! - its actor is neither the assessment's author nor its subject, and shares an established
//!   control group with neither;
//! - the outcome it names is an Active record of the same application, in the same context,
//!   about the same subject as the assessment, and — when it names an assessed record — names
//!   this assessment.
//!
//! `inconclusive` resolutions are ignored. This is the trust mapping's own rule; the
//! reliability derivation keeps its terminal-resolution rule
//! (`crate::reliability_derivation::terminal_resolutions`). Envelope expiry is not read, as in
//! the reliability derivation.
//!
//! # The platform handle
//!
//! The application's platform handle (`ratahq_contract::platform_handle`; design §4, "The
//! platform handle in the evidence rules") is recognised by recomputation for the requesting
//! application, never by a lookup in identity or the roster:
//!
//! - it is a member with its own budget key, `p-` + the hash over
//!   `("ratahq-trust-platform-budget/1", [application_id])`, and the class `independent` by
//!   rule: it is the application itself, so it shares control with no member;
//! - it counts as an admitted, established source for its own application (the caller never
//!   excludes it);
//! - an `observation` assessment it authored is the platform's first-hand knowledge of an
//!   outcome: an `outcome-verified` atom directly, without a resolution and without a judgement
//!   record;
//! - it is never a target: a record naming it as subject is left out (counted: platform as
//!   subject), which intake already refuses.
//!
//! # Members and control
//!
//! Members are the actors and subjects of the atoms, the assessors of the judgement records and
//! the anchors. The continuity roster refines them; it is not required
//! (`docs/plans/2026-11-10-platform-trust-api.md` §4, "Two prerequisites … removed"):
//!
//! - a handle with an `established` roster entry gets the budget key of its control group and the
//!   class `independent`, or `common-control` when another member of this area shares the group;
//! - a handle whose roster entry declares another disposition (`contested`, `insufficient`) has
//!   `unknown` control: a target, never a source;
//! - a handle with no roster entry — every handle when the tenant published no roster — is
//!   `provisional` with its own budget key: it counts, under the parameter set's (smaller)
//!   provisional budget. Identity mints one membership per person per application, which is the
//!   base protection; the roster adds knowledge of common control on top. Every source is a
//!   currently admitted member (the caller excludes the others above), so for a target that is
//!   not admitted the class changes no number;
//! - the platform handle is as above.
//!
//! Because one person or controller has one budget, answers depend on the tenant's continuity
//! roster: a platform can infer facts of its own tenant's roster from them (for example that two
//! members share a control group). The roster is signed by that tenant's own governor and nothing
//! about another tenant enters a graph; accepted for the single-tenant scope and revisited before
//! evidence from other platforms is added (design §5).
//!
//! # Identifier mapping
//!
//! The engine's identifiers use the canonical grammar (`[A-Za-z0-9._-]`, alphanumeric ends,
//! ≤ 128 bytes); ledger identifiers may contain `:`. Each public identifier becomes an engine
//! identifier by one rule per kind, deterministic and injective:
//!
//! - member: a membership handle of 32 lowercase hex passes unchanged (the form identity mints);
//!   any other handle becomes `m-` + `hex(sha256(signing_message("ratahq-trust-member/1",
//!   [handle])))`. The two forms cannot meet: one contains `-`, the other never does. Workload
//!   intake admits only identity-minted handles, but the operator's offline intake accepts any
//!   handle of the ledger grammar, so a record it admitted can name a non-minted subject. Such a
//!   member is never on the wire: answers name the admitted target and viewer, and explanations
//!   name only seeds and sources, which are admitted members.
//! - dependency: `d-` + the same over `("ratahq-trust-dependency/1", [kind, id])` with kind
//!   `upstream-fact` or `portable-claim`.
//! - area: `a-` + the same over `("ratahq-trust-area/1", [context_id])`.
//! - budget key: `b-` + the same over `("ratahq-trust-budget/1", [control_group_id])`; a member
//!   of unknown control gets its own `u-` + `("ratahq-trust-unknown-control/1", [handle])`, a
//!   provisional member its own `n-` + `("ratahq-trust-provisional/1", [handle])`.
//!
//! `signing_message` is `ratahq_canonical`'s length-prefixed, domain-separated encoding, so
//! distinct inputs give distinct messages. The mapping stays inside this module and its callers
//! in the service; answers and explanations carry only the public handles ([`MemberIds`]).

use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::{
    Rational, SubjectId,
    trust::{
        direct_experience::{DirectExperiencePolicy, borrowed_trust_factor},
        parameters::{AreaMapping, TrustParameters},
        signal::{
            AreaEvidence, AreaId, BudgetKey, Dependency, EvidenceAtom, EvidenceClass,
            JudgementEndorsement, JudgementOutcome, JudgementRecord, Member, MemberControl,
            Polarity,
        },
    },
};
use ratahq_tenancy::domain::ApplicationId;

use crate::{
    context_contracts::{ContextId, MappingSet, VocabularyConceptId, VocabularyRelationKind},
    evidence_contracts::{
        AssessmentContent, AssessmentDirection, AssessmentId, AssessmentMeaning, EvidenceRecordRef,
        LifecycleStatus, MembershipHandle, ResolutionBearing, ResolutionWire,
    },
    evidence_persistence::{
        CanonicalContinuityRosterWire, ContinuityDisposition, DerivationLedgerRecord,
        PersistedRecord,
    },
};

const MEMBER_DOMAIN: &str = "ratahq-trust-member/1";
const DEPENDENCY_DOMAIN: &str = "ratahq-trust-dependency/1";
const AREA_DOMAIN: &str = "ratahq-trust-area/1";
const BUDGET_DOMAIN: &str = "ratahq-trust-budget/1";
const UNKNOWN_CONTROL_DOMAIN: &str = "ratahq-trust-unknown-control/1";
const PLATFORM_BUDGET_DOMAIN: &str = "ratahq-trust-platform-budget/1";
const PROVISIONAL_DOMAIN: &str = "ratahq-trust-provisional/1";

fn hashed(prefix: &str, domain: &str, fields: &[&str]) -> String {
    let message = ratahq_canonical::signing_message(domain, fields);
    format!("{prefix}-{}", ratahq_canonical::sha256_hex(&message))
}

/// Every mapped identifier is valid by construction (hex digits, a letter prefix and `-`); a
/// refusal here is a defect, reported rather than unwrapped.
#[derive(Debug, thiserror::Error)]
#[error("trust identifier mapping produced a non-canonical engine identifier: {0}")]
pub(crate) struct MappingDefect(String);

fn defect(error: impl std::fmt::Display) -> MappingDefect {
    MappingDefect(error.to_string())
}

pub(crate) fn engine_member_id(handle: &MembershipHandle) -> Result<SubjectId, MappingDefect> {
    let text = handle.as_str();
    let minted = text.len() == 32
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    let id = if minted {
        text.to_owned()
    } else {
        hashed("m", MEMBER_DOMAIN, &[text])
    };
    SubjectId::new(id).map_err(defect)
}

pub(crate) fn engine_area_id(context: &ContextId) -> Result<AreaId, MappingDefect> {
    AreaId::new(hashed("a", AREA_DOMAIN, &[context.as_str()])).map_err(defect)
}

fn engine_dependency(kind: &str, id: &str) -> Result<Dependency, MappingDefect> {
    Dependency::new(hashed("d", DEPENDENCY_DOMAIN, &[kind, id])).map_err(defect)
}

/// The public handle of every engine member id, and back.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct MemberIds {
    public: BTreeMap<SubjectId, MembershipHandle>,
    engine: BTreeMap<MembershipHandle, SubjectId>,
}

impl MemberIds {
    pub(crate) fn insert(&mut self, handle: &MembershipHandle) -> Result<SubjectId, MappingDefect> {
        if let Some(id) = self.engine.get(handle) {
            return Ok(id.clone());
        }
        let id = engine_member_id(handle)?;
        self.public.insert(id.clone(), handle.clone());
        self.engine.insert(handle.clone(), id.clone());
        Ok(id)
    }

    pub(crate) fn engine_id(&self, handle: &MembershipHandle) -> Option<&SubjectId> {
        self.engine.get(handle)
    }

    pub(crate) fn public_handle(&self, id: &SubjectId) -> Option<&MembershipHandle> {
        self.public.get(id)
    }

    pub(crate) fn handles(&self) -> impl Iterator<Item = &MembershipHandle> {
        self.engine.keys()
    }
}

/// Records left out of the engine input, by reason.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct MappedExclusions {
    /// Disputed records of an input kind, by subject; an answer publishes its target's count as
    /// `disputed_excluded`.
    pub disputed: BTreeMap<MembershipHandle, usize>,
    /// Observation assessments whose counting resolutions all contradict.
    pub contradicted: usize,
    /// Observation assessments whose counting resolutions disagree.
    pub verification_contested: usize,
    /// Resolutions naming an area assessment whose actor is not a verifier.
    pub resolution_not_by_verifier: usize,
    /// Input records whose actor is not currently an admitted member of the application.
    pub source_not_admitted: usize,
    /// Safety reports and boundary actions: restricted purpose or personal by contract.
    pub restricted: usize,
    /// Input records whose subject is the platform handle.
    pub platform_as_subject: usize,
}

impl MappedExclusions {
    pub(crate) fn disputed_about(&self, subject: &MembershipHandle) -> usize {
        self.disputed.get(subject).copied().unwrap_or(0)
    }
}

/// One application's evidence about one area, in the engine's terms.
#[derive(Clone, Debug)]
pub(crate) struct MappedArea {
    pub area: AreaId,
    pub platform: MembershipHandle,
    pub evidence: AreaEvidence,
    pub members: MemberIds,
    pub exclusions: MappedExclusions,
}

impl MappedArea {
    /// The engine member record of `handle`, `None` when the handle is not in this area.
    pub(crate) fn member(&self, handle: &MembershipHandle) -> Option<&Member> {
        let id = self.members.engine_id(handle)?;
        self.evidence
            .members
            .binary_search_by(|member| member.id.cmp(id))
            .ok()
            .map(|index| &self.evidence.members[index])
    }
}

/// The platform handle as an engine member (module docs).
fn platform_member(
    platform: &MembershipHandle,
    application: &ApplicationId,
) -> Result<Member, MappingDefect> {
    Ok(Member {
        id: engine_member_id(platform)?,
        budget_key: BudgetKey::new(hashed("p", PLATFORM_BUDGET_DOMAIN, &[application.as_str()]))
            .map_err(defect)?,
        budget_class: MemberControl::Independent,
    })
}

/// A member outside the area's evidence, as the engine must see it when it is added to a
/// one-off graph: unknown control, its own budget key. Such a member reports nothing, so its
/// control never changes a number.
pub(crate) fn outside_member(handle: &MembershipHandle) -> Result<Member, MappingDefect> {
    unknown_member(handle)
}

fn unknown_member(handle: &MembershipHandle) -> Result<Member, MappingDefect> {
    Ok(Member {
        id: engine_member_id(handle)?,
        budget_key: BudgetKey::new(hashed("u", UNKNOWN_CONTROL_DOMAIN, &[handle.as_str()]))
            .map_err(defect)?,
        budget_class: MemberControl::Unknown,
    })
}

/// A member with no roster entry (module docs).
fn provisional_member(handle: &MembershipHandle) -> Result<Member, MappingDefect> {
    Ok(Member {
        id: engine_member_id(handle)?,
        budget_key: BudgetKey::new(hashed("n", PROVISIONAL_DOMAIN, &[handle.as_str()]))
            .map_err(defect)?,
        budget_class: MemberControl::Provisional,
    })
}

fn polarity(direction: AssessmentDirection) -> Polarity {
    match direction {
        AssessmentDirection::Favorable => Polarity::Favourable,
        AssessmentDirection::Adverse => Polarity::Unfavourable,
    }
}

/// The subject of a record of an input kind; `None` for every other kind.
fn input_subject(record: &PersistedRecord) -> Option<&MembershipHandle> {
    match record {
        PersistedRecord::Assessment { wire } => Some(&wire.content.subject_handle),
        PersistedRecord::PortableClaim { wire } => Some(&wire.content.subject_handle),
        PersistedRecord::Event { wire } => Some(&wire.content.subject_handle),
        PersistedRecord::Outcome { .. }
        | PersistedRecord::Resolution { .. }
        | PersistedRecord::SafetyReport { .. }
        | PersistedRecord::BoundaryAction { .. } => None,
    }
}

fn in_context(record: &PersistedRecord, context: &ContextId) -> bool {
    record
        .envelope()
        .contexts
        .iter()
        .any(|reference| reference.context_id == *context)
}

/// Every handle the roster names, established or not.
fn rostered(roster: Option<&CanonicalContinuityRosterWire>) -> BTreeSet<&MembershipHandle> {
    roster
        .map(|roster| {
            roster
                .content
                .entries
                .iter()
                .map(|entry| &entry.membership_handle)
                .collect()
        })
        .unwrap_or_default()
}

/// The control group of every handle the roster establishes.
fn established_groups(
    roster: Option<&CanonicalContinuityRosterWire>,
) -> BTreeMap<&MembershipHandle, &str> {
    roster
        .map(|roster| {
            roster
                .content
                .entries
                .iter()
                .filter(|entry| entry.disposition == ContinuityDisposition::Established)
                .map(|entry| (&entry.membership_handle, entry.control_group_id.as_str()))
                .collect()
        })
        .unwrap_or_default()
}

/// What the counting resolutions say about one observation assessment.
enum Verification {
    Unresolved,
    Corroborated,
    Contradicted,
    Contested,
}

/// What one application's evidence about one area is mapped under.
pub(crate) struct AreaSelection<'a> {
    pub application: &'a ApplicationId,
    pub context: &'a ContextId,
    /// The application's platform handle.
    pub platform: &'a MembershipHandle,
    /// Members even without evidence, so the community view can seed them.
    pub anchors: Vec<&'a MembershipHandle>,
    /// Only their resolutions count.
    pub verifiers: BTreeSet<&'a MembershipHandle>,
    /// Actors that are not currently admitted members of the application.
    pub excluded_sources: &'a BTreeSet<MembershipHandle>,
    /// The graph's evaluation time.
    pub cutoff: u64,
}

/// The verification rule of the module docs over one application's records.
struct Verifier<'a> {
    selection: &'a AreaSelection<'a>,
    groups: &'a BTreeMap<&'a MembershipHandle, &'a str>,
    outcomes: BTreeMap<EvidenceRecordRef, &'a DerivationLedgerRecord>,
    resolutions: BTreeMap<&'a AssessmentId, Vec<&'a ResolutionWire>>,
}

impl<'a> Verifier<'a> {
    fn new(
        own: &[&'a DerivationLedgerRecord],
        selection: &'a AreaSelection<'a>,
        groups: &'a BTreeMap<&'a MembershipHandle, &'a str>,
    ) -> Self {
        let mut outcomes = BTreeMap::new();
        let mut resolutions: BTreeMap<&AssessmentId, Vec<&ResolutionWire>> = BTreeMap::new();
        for record in own {
            match &record.record {
                PersistedRecord::Outcome { .. } => {
                    outcomes.insert(record.record.record_ref(), *record);
                }
                PersistedRecord::Resolution { wire }
                    if record.status == LifecycleStatus::Active
                        && wire.content.envelope.occurred_at < selection.cutoff
                        && record.ingested_at_unix_seconds <= selection.cutoff =>
                {
                    resolutions
                        .entry(&wire.content.assessment_id)
                        .or_default()
                        .push(wire);
                }
                _ => {}
            }
        }
        Self {
            selection,
            groups,
            outcomes,
            resolutions,
        }
    }

    fn share_control(&self, left: &MembershipHandle, right: &MembershipHandle) -> bool {
        match (self.groups.get(left), self.groups.get(right)) {
            (Some(left), Some(right)) => left == right,
            _ => false,
        }
    }

    fn outcome_holds(&self, resolution: &ResolutionWire, assessment: &AssessmentContent) -> bool {
        let reference = EvidenceRecordRef::Outcome(resolution.content.outcome_id.clone());
        self.outcomes
            .get(&reference)
            .is_some_and(|outcome| match &outcome.record {
                PersistedRecord::Outcome { wire } => {
                    outcome.status == LifecycleStatus::Active
                        && in_context(&outcome.record, self.selection.context)
                        && wire.content.subject_handle == assessment.subject_handle
                        && wire
                            .content
                            .assessed_record
                            .as_ref()
                            .is_none_or(|assessed| *assessed == assessment.assessment_id)
                }
                _ => false,
            })
    }

    fn verify(
        &self,
        assessment: &AssessmentContent,
        author: &MembershipHandle,
        exclusions: &mut MappedExclusions,
    ) -> Verification {
        let (mut corroborated, mut contradicted) = (false, false);
        let named = self
            .resolutions
            .get(&assessment.assessment_id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let subject = &assessment.subject_handle;
        for resolution in named {
            let resolver = &resolution.content.envelope.actor_handle;
            if !self.selection.verifiers.contains(resolver) {
                exclusions.resolution_not_by_verifier += 1;
                continue;
            }
            let independent = resolver != author
                && resolver != subject
                && !self.share_control(resolver, author)
                && !self.share_control(resolver, subject);
            if !independent || !self.outcome_holds(resolution, assessment) {
                continue;
            }
            match resolution.content.bearing {
                ResolutionBearing::Corroborates => corroborated = true,
                ResolutionBearing::Contradicts => contradicted = true,
                ResolutionBearing::Inconclusive => {}
            }
        }
        match (corroborated, contradicted) {
            (false, false) => Verification::Unresolved,
            (true, false) => Verification::Corroborated,
            (false, true) => Verification::Contradicted,
            (true, true) => Verification::Contested,
        }
    }
}

/// The positive factors of the contexts `area_mapping` maps into `area`.
fn incoming_factors(area: &AreaId, area_mapping: &[AreaMapping]) -> BTreeMap<AreaId, Rational> {
    area_mapping
        .iter()
        .filter(|mapping| mapping.to == *area && !mapping.factor.is_zero())
        .map(|mapping| (mapping.from.clone(), mapping.factor.clone()))
        .collect()
}

/// The distinct actors of the Active input records of `application` that enter `context`,
/// directly or through `area_mapping`: the members whose current admission decides which records
/// a graph may read.
pub(crate) fn area_sources(
    records: &[DerivationLedgerRecord],
    application: &ApplicationId,
    context: &ContextId,
    area_mapping: &[AreaMapping],
) -> Result<Vec<MembershipHandle>, MappingDefect> {
    let area = engine_area_id(context)?;
    let incoming_factors = incoming_factors(&area, area_mapping);
    let mut sources: BTreeSet<&MembershipHandle> = BTreeSet::new();
    for record in records {
        if record.status == LifecycleStatus::Active
            && record.record.envelope().application_id == *application
            && input_subject(&record.record).is_some()
            && resolve_record_area(&record.record, context, &area, &incoming_factors)?.is_some()
        {
            sources.insert(&record.record.envelope().actor_handle);
        }
    }
    Ok(sources.into_iter().cloned().collect())
}

/// Derive engine [`AreaMapping`] entries from a governed [`MappingSet`] with bounded hop
/// attenuation. Only mappings active at `now` that authorize [`MappingUse::ReliabilityTransfer`]
/// are admitted; `ExactEquivalent` passes at factor 1, `Narrower` attenuates by `hop_attenuation`,
/// `Broader`/`PartialOverlap`/`Related` attenuate by `hop_attenuation^2`, and
/// `Prerequisite`/`Incompatible` are excluded.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn area_mapping_from_mapping_set(
    mapping_set: &MappingSet,
    concept_to_context: &BTreeMap<VocabularyConceptId, ContextId>,
    now: u64,
    hop_attenuation: &Rational,
) -> Result<Vec<AreaMapping>, MappingDefect> {
    if !hop_attenuation.checked_unit_interval() || hop_attenuation.is_zero() {
        return Ok(Vec::new());
    }
    let two_hop = hop_attenuation * hop_attenuation;
    let mut best: BTreeMap<(AreaId, AreaId), Rational> = BTreeMap::new();
    for mapping in mapping_set.wire().mappings.values() {
        if now < mapping.effective_at || now >= mapping.expires_at {
            continue;
        }
        if mapping.allowed_uses.is_empty() {
            continue;
        }
        let Some(from_ctx) = concept_to_context.get(&mapping.source_concept_id) else {
            continue;
        };
        let Some(to_ctx) = concept_to_context.get(&mapping.target_concept_id) else {
            continue;
        };
        if from_ctx == to_ctx {
            continue;
        }
        let factor = match mapping.relation {
            VocabularyRelationKind::ExactEquivalent => Rational::one(),
            VocabularyRelationKind::Narrower => hop_attenuation.clone(),
            VocabularyRelationKind::Broader
            | VocabularyRelationKind::PartialOverlap
            | VocabularyRelationKind::Related => two_hop.clone(),
            VocabularyRelationKind::Prerequisite | VocabularyRelationKind::Incompatible => {
                continue;
            }
        };
        if factor.is_zero() {
            continue;
        }
        let from_area = engine_area_id(from_ctx)?;
        let to_area = engine_area_id(to_ctx)?;
        best.entry((from_area, to_area))
            .and_modify(|existing| {
                if factor > *existing {
                    *existing = factor.clone();
                }
            })
            .or_insert(factor);
    }
    Ok(best
        .into_iter()
        .map(|((from, to), factor)| AreaMapping { from, to, factor })
        .collect())
}

/// Resolve the engine [`AreaId`] under which `record` enters the target `area`: direct match on
/// `selection_context` wins immediately; otherwise the mapped source context with the strongest
/// positive factor in `incoming_factors` is chosen.
fn resolve_record_area(
    record: &PersistedRecord,
    selection_context: &ContextId,
    target_area: &AreaId,
    incoming_factors: &BTreeMap<AreaId, Rational>,
) -> Result<Option<AreaId>, MappingDefect> {
    if in_context(record, selection_context) {
        return Ok(Some(target_area.clone()));
    }
    if incoming_factors.is_empty() {
        return Ok(None);
    }
    let mut best: Option<(AreaId, &Rational)> = None;
    for reference in &record.envelope().contexts {
        let candidate = engine_area_id(&reference.context_id)?;
        if let Some(factor) = incoming_factors.get(&candidate)
            && !factor.is_zero()
            && best.as_ref().is_none_or(|(_, prev)| factor > *prev)
        {
            best = Some((candidate, factor));
        }
    }
    Ok(best.map(|(area, _)| area))
}

/// Cross-application portable evidence source authorized for the target subject.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CrossAppSource {
    pub application: ApplicationId,
    pub source_subject: MembershipHandle,
    pub local_subject: MembershipHandle,
    /// Actors that are not currently admitted members of `application`: a source application's
    /// evidence counts under the rule of the requesting application's own.
    pub excluded_sources: BTreeSet<MembershipHandle>,
}

const CROSS_APP_AREA_DOMAIN: &str = "ratahq-trust-cross-app-area/1";
const CROSS_APP_BUDGET_DOMAIN: &str = "ratahq-trust-cross-app-budget/1";

pub(crate) fn cross_app_engine_area_id(
    application: &ApplicationId,
    context: &ContextId,
) -> Result<AreaId, MappingDefect> {
    AreaId::new(hashed(
        "x",
        CROSS_APP_AREA_DOMAIN,
        &[application.as_str(), context.as_str()],
    ))
    .map_err(defect)
}

/// Computes a subject's local direct evidence mass in the target area: the exact sum of base
/// class weights of active own-application atoms directly in `mapped.area` about `subject`
/// (excluding any cross-application or cross-area atoms).
pub(crate) fn local_direct_evidence_mass(
    mapped: &MappedArea,
    subject: &MembershipHandle,
    parameters: &TrustParameters,
) -> Rational {
    let Some(subject_id) = mapped.members.engine_id(subject) else {
        return Rational::zero();
    };
    let weights = &parameters.set().class_weights;
    let mut total = Rational::zero();
    for atom in &mapped.evidence.atoms {
        if atom.area == mapped.area && atom.target == *subject_id {
            total = &total + weights.get(atom.class);
        }
    }
    total
}

/// Cross-application discount factor applied via engine [`AreaMapping`] so portable evidence
/// from another application enters at discounted weight (Founding Law 8: `1/2` at zero local
/// experience, strictly yielding as `local_direct_mass` accumulates) without leaking foreign
/// continuity roster partitions (`M1`).
pub(crate) fn cross_app_area_mappings(
    context: &ContextId,
    sources: &[(ApplicationId, MembershipHandle)],
    local_direct_mass: &Rational,
) -> Result<Vec<AreaMapping>, MappingDefect> {
    let target_area = engine_area_id(context)?;
    let policy = DirectExperiencePolicy::default();
    let discount = borrowed_trust_factor(&policy, local_direct_mass);
    let mut mappings = Vec::with_capacity(sources.len());
    let mut seen = BTreeSet::new();
    for (application, _) in sources {
        if !seen.insert(application) {
            continue;
        }
        mappings.push(AreaMapping {
            from: cross_app_engine_area_id(application, context)?,
            to: target_area.clone(),
            factor: discount.clone(),
        });
    }
    Ok(mappings)
}

/// Builds the effective [`TrustParameters`] for a mapped area with optional cross-application
/// sources, applying Founding Law 8's [`borrowed_trust_factor`] based on the subject's local
/// direct evidence mass.
pub(crate) fn effective_cross_app_parameters(
    mapped: &MappedArea,
    context: &ContextId,
    local_subject: &MembershipHandle,
    cross_app_sources: &[(ApplicationId, MembershipHandle)],
    base: &TrustParameters,
) -> Result<TrustParameters, crate::trust_opinion::TrustComputeError> {
    if cross_app_sources.is_empty() {
        return Ok(base.clone());
    }
    let local_mass = local_direct_evidence_mass(mapped, local_subject, base);
    let mut set = base.set().clone();
    let extra = cross_app_area_mappings(context, cross_app_sources, &local_mass)?;
    set.area_mapping.extend(extra);
    Ok(set.validate()?)
}

fn cross_app_bridge_handle(application: &ApplicationId) -> Result<MembershipHandle, MappingDefect> {
    MembershipHandle::new(format!("cross-app:{}", application.as_str())).map_err(defect)
}

fn cross_app_bridge_member(
    bridge: &MembershipHandle,
    application: &ApplicationId,
) -> Result<Member, MappingDefect> {
    Ok(Member {
        id: engine_member_id(bridge)?,
        budget_key: BudgetKey::new(hashed(
            "x",
            CROSS_APP_BUDGET_DOMAIN,
            &[application.as_str()],
        ))
        .map_err(defect)?,
        budget_class: MemberControl::Provisional,
    })
}

/// Maps the cut under `selection` (module docs) with no cross-area mappings or cross-app sources.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn map_area(
    records: &[DerivationLedgerRecord],
    roster: Option<&CanonicalContinuityRosterWire>,
    selection: &AreaSelection<'_>,
) -> Result<MappedArea, MappingDefect> {
    map_area_with_cross_app(records, roster, selection, &[], &[])
}

/// Maps the cut under `selection` (module docs), also admitting records from contexts that map
/// into `selection.context` via `area_mapping` so the engine applies bounded hop attenuation.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn map_area_with_mappings(
    records: &[DerivationLedgerRecord],
    roster: Option<&CanonicalContinuityRosterWire>,
    selection: &AreaSelection<'_>,
    area_mapping: &[AreaMapping],
) -> Result<MappedArea, MappingDefect> {
    map_area_with_cross_app(records, roster, selection, area_mapping, &[])
}

/// Maps the cut under `selection`, also admitting cross-area mapped records and discounted
/// portable evidence (`PortableClaim` and `Assessment`) from authorized `cross_app_sources`
/// under isolated provisional budgets (never consulting the continuity roster for foreign
/// actors, preserving `M1`).
pub(crate) fn map_area_with_cross_app(
    records: &[DerivationLedgerRecord],
    roster: Option<&CanonicalContinuityRosterWire>,
    selection: &AreaSelection<'_>,
    area_mapping: &[AreaMapping],
    cross_app_sources: &[CrossAppSource],
) -> Result<MappedArea, MappingDefect> {
    let area = engine_area_id(selection.context)?;
    let incoming_factors = incoming_factors(&area, area_mapping);
    let own: Vec<&DerivationLedgerRecord> = records
        .iter()
        .filter(|record| record.record.envelope().application_id == *selection.application)
        .collect();
    let groups = established_groups(roster);
    let rostered = rostered(roster);
    let verifier = Verifier::new(&own, selection, &groups);

    let mut members = MemberIds::default();
    let mut atoms = Vec::new();
    let mut endorsements = Vec::new();
    let mut judgements = Vec::new();
    let mut exclusions = MappedExclusions::default();
    for record in &own {
        let Some(record_area) =
            resolve_record_area(&record.record, selection.context, &area, &incoming_factors)?
        else {
            continue;
        };
        let is_direct_area = record_area == area;
        let subject = input_subject(&record.record);
        if record.status != LifecycleStatus::Active {
            if let Some(subject) = subject
                && record.status == LifecycleStatus::Disputed
            {
                *exclusions.disputed.entry(subject.clone()).or_insert(0) += 1;
            }
            continue;
        }
        let envelope = record.record.envelope();
        let source = &envelope.actor_handle;
        if subject.is_some() && selection.excluded_sources.contains(source) {
            exclusions.source_not_admitted += 1;
            continue;
        }
        if subject == Some(selection.platform) {
            exclusions.platform_as_subject += 1;
            continue;
        }
        let observed_at = envelope.occurred_at;
        let atom = |target: &MembershipHandle,
                    polarity: Polarity,
                    class: EvidenceClass,
                    dependency: Dependency,
                    members: &mut MemberIds|
         -> Result<EvidenceAtom, MappingDefect> {
            Ok(EvidenceAtom {
                source: members.insert(source)?,
                target: members.insert(target)?,
                area: record_area.clone(),
                polarity,
                class,
                dependency,
                observed_at,
            })
        };
        match &record.record {
            PersistedRecord::Assessment { wire } => {
                let content = &wire.content;
                let dependency =
                    engine_dependency("upstream-fact", content.upstream_fact.as_str())?;
                let polarity = polarity(content.direction);
                if content.meaning == AssessmentMeaning::JudgementEndorsement {
                    if polarity == Polarity::Favourable {
                        endorsements.push(JudgementEndorsement {
                            source: members.insert(source)?,
                            referee: members.insert(&content.subject_handle)?,
                            area: record_area.clone(),
                            dependency,
                            observed_at,
                        });
                    }
                    continue;
                }
                let class = match content.meaning {
                    AssessmentMeaning::Observation if source == selection.platform => {
                        EvidenceClass::OutcomeVerified
                    }
                    AssessmentMeaning::Observation => {
                        match verifier.verify(content, source, &mut exclusions) {
                            Verification::Unresolved => EvidenceClass::ActivityAttested,
                            Verification::Contested => {
                                exclusions.verification_contested += 1;
                                EvidenceClass::ActivityAttested
                            }
                            Verification::Corroborated => {
                                // Judgement records count only for their own area (§3, §4.5).
                                if is_direct_area {
                                    judgements.push(JudgementRecord {
                                        assessor: members.insert(source)?,
                                        area: area.clone(),
                                        outcome: JudgementOutcome::Corroborated,
                                        dependency: dependency.clone(),
                                    });
                                }
                                EvidenceClass::OutcomeVerified
                            }
                            Verification::Contradicted => {
                                if is_direct_area {
                                    judgements.push(JudgementRecord {
                                        assessor: members.insert(source)?,
                                        area: area.clone(),
                                        outcome: JudgementOutcome::Contradicted,
                                        dependency,
                                    });
                                }
                                exclusions.contradicted += 1;
                                continue;
                            }
                        }
                    }
                    AssessmentMeaning::InferredCapability
                    | AssessmentMeaning::CollaborationWillingness => EvidenceClass::Vouch,
                    AssessmentMeaning::Hearsay => EvidenceClass::Hearsay,
                    AssessmentMeaning::JudgementEndorsement => unreachable!(),
                };
                atoms.push(atom(
                    &content.subject_handle,
                    polarity,
                    class,
                    dependency,
                    &mut members,
                )?);
            }
            PersistedRecord::PortableClaim { wire } => {
                let content = &wire.content;
                let dependency =
                    engine_dependency("portable-claim", content.portable_claim_id.as_str())?;
                atoms.push(atom(
                    &content.subject_handle,
                    Polarity::Favourable,
                    EvidenceClass::Vouch,
                    dependency,
                    &mut members,
                )?);
            }
            PersistedRecord::Event { wire } => {
                let content = &wire.content;
                let dependency =
                    engine_dependency("upstream-fact", content.upstream_fact.as_str())?;
                atoms.push(atom(
                    &content.subject_handle,
                    Polarity::Favourable,
                    EvidenceClass::Interaction,
                    dependency,
                    &mut members,
                )?);
            }
            PersistedRecord::SafetyReport { .. } | PersistedRecord::BoundaryAction { .. } => {
                exclusions.restricted += 1;
            }
            PersistedRecord::Outcome { .. } | PersistedRecord::Resolution { .. } => {}
        }
    }
    let mut cross_app_bridges: BTreeMap<MembershipHandle, ApplicationId> = BTreeMap::new();
    for source in cross_app_sources {
        let cross_area = cross_app_engine_area_id(&source.application, selection.context)?;
        let bridge = cross_app_bridge_handle(&source.application)?;
        let mut earliest_observed_at: Option<u64> = None;
        for record in records {
            if record.status != LifecycleStatus::Active {
                continue;
            }
            let envelope = record.record.envelope();
            if envelope.application_id != source.application
                || !in_context(&record.record, selection.context)
            {
                continue;
            }
            if envelope.occurred_at > selection.cutoff
                || source.excluded_sources.contains(&envelope.actor_handle)
            {
                continue;
            }
            let (polarity, class, dependency) = match &record.record {
                PersistedRecord::PortableClaim { wire }
                    if wire.content.subject_handle == source.source_subject =>
                {
                    (
                        Polarity::Favourable,
                        EvidenceClass::Vouch,
                        engine_dependency(
                            "cross-app-portable-claim",
                            wire.content.portable_claim_id.as_str(),
                        )?,
                    )
                }
                PersistedRecord::Assessment { wire }
                    if wire.content.subject_handle == source.source_subject
                        && wire.content.meaning != AssessmentMeaning::JudgementEndorsement =>
                {
                    let class = match wire.content.meaning {
                        AssessmentMeaning::Hearsay => EvidenceClass::Hearsay,
                        AssessmentMeaning::Observation => EvidenceClass::ActivityAttested,
                        AssessmentMeaning::InferredCapability
                        | AssessmentMeaning::CollaborationWillingness => EvidenceClass::Vouch,
                        AssessmentMeaning::JudgementEndorsement => continue,
                    };
                    (
                        polarity(wire.content.direction),
                        class,
                        engine_dependency(
                            "cross-app-assessment",
                            wire.content.assessment_id.as_str(),
                        )?,
                    )
                }
                _ => continue,
            };
            let observed_at = envelope.occurred_at;
            earliest_observed_at =
                Some(earliest_observed_at.map_or(observed_at, |prev| prev.min(observed_at)));
            atoms.push(EvidenceAtom {
                source: members.insert(&bridge)?,
                target: members.insert(&source.local_subject)?,
                area: cross_area.clone(),
                polarity,
                class,
                dependency,
                observed_at,
            });
        }
        if let Some(observed_at) = earliest_observed_at {
            cross_app_bridges.insert(bridge.clone(), source.application.clone());
            let bridge_id = members.insert(&bridge)?;
            let dep = engine_dependency("cross-app-source", source.application.as_str())?;
            for anchor in &selection.anchors {
                atoms.push(EvidenceAtom {
                    source: members.insert(anchor)?,
                    target: bridge_id.clone(),
                    area: area.clone(),
                    polarity: Polarity::Favourable,
                    class: EvidenceClass::OutcomeVerified,
                    dependency: dep.clone(),
                    observed_at,
                });
            }
        }
    }

    for anchor in &selection.anchors {
        members.insert(anchor)?;
    }

    let mut group_sizes: BTreeMap<&str, usize> = BTreeMap::new();
    for handle in members.handles() {
        if cross_app_bridges.contains_key(handle) {
            continue;
        }
        if let Some(group) = groups.get(handle) {
            *group_sizes.entry(group).or_insert(0) += 1;
        }
    }
    let mut engine_members = Vec::new();
    for handle in members.handles() {
        if let Some(src_app) = cross_app_bridges.get(handle) {
            engine_members.push(cross_app_bridge_member(handle, src_app)?);
            continue;
        }
        if handle == selection.platform {
            engine_members.push(platform_member(selection.platform, selection.application)?);
            continue;
        }
        let member = match groups.get(handle) {
            Some(group) => Member {
                id: engine_member_id(handle)?,
                budget_key: BudgetKey::new(hashed("b", BUDGET_DOMAIN, &[group])).map_err(defect)?,
                budget_class: if group_sizes.get(group).copied().unwrap_or(0) > 1 {
                    MemberControl::CommonControl
                } else {
                    MemberControl::Independent
                },
            },
            None if rostered.contains(handle) => unknown_member(handle)?,
            None => provisional_member(handle)?,
        };
        engine_members.push(member);
    }
    engine_members.sort_by(|left, right| left.id.cmp(&right.id));
    atoms.sort_by(|left, right| {
        (
            &left.source,
            &left.target,
            &left.area,
            &left.dependency,
            left.polarity,
            left.class,
            left.observed_at,
        )
            .cmp(&(
                &right.source,
                &right.target,
                &right.area,
                &right.dependency,
                right.polarity,
                right.class,
                right.observed_at,
            ))
    });
    endorsements.sort_by(|left, right| {
        (
            &left.source,
            &left.referee,
            &left.area,
            &left.dependency,
            left.observed_at,
        )
            .cmp(&(
                &right.source,
                &right.referee,
                &right.area,
                &right.dependency,
                right.observed_at,
            ))
    });
    judgements.sort_by(|left, right| {
        (&left.assessor, &left.dependency, left.outcome).cmp(&(
            &right.assessor,
            &right.dependency,
            right.outcome,
        ))
    });
    Ok(MappedArea {
        area,
        platform: selection.platform.clone(),
        evidence: AreaEvidence {
            members: engine_members,
            atoms,
            endorsements,
            judgements,
        },
        members,
        exclusions,
    })
}

/// True when the roster names `handle` with a disposition other than `established`: its
/// control is declared unknown. A handle the roster does not name is provisional, not unknown.
pub(crate) fn declares_unknown_control(
    roster: Option<&CanonicalContinuityRosterWire>,
    handle: &MembershipHandle,
) -> bool {
    rostered(roster).contains(handle) && !established_groups(roster).contains_key(handle)
}

/// True when the `handles` are distinct and each holds an `established` roster entry: the
/// anchors and the verifiers of a release must, or the release cannot serve.
pub(crate) fn all_established(
    roster: Option<&CanonicalContinuityRosterWire>,
    handles: &[&MembershipHandle],
) -> bool {
    let groups = established_groups(roster);
    let distinct: BTreeSet<&&MembershipHandle> = handles.iter().collect();
    roster.is_some()
        && distinct.len() == handles.len()
        && handles.iter().all(|handle| groups.contains_key(handle))
}

#[cfg(test)]
#[path = "trust_evidence_tests.rs"]
mod tests;

#[cfg(test)]
mod ontology_and_hearsay_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::{
        context_contracts::{
            PortabilityDefault, RegisteredPurposeId, VisibilityDefault, VocabularyPackId,
        },
        evidence_contracts::{
            ASSESSMENT_SCHEMA, AssessmentId, AssessmentWire, EvidenceContextRef, EvidenceEnvelope,
            IdempotencyKey, UpstreamFactId,
        },
        evidence_persistence::{
            EvidenceProvenance, ObservationOpportunityId, ProvenanceChannel,
            RecordAuthorityDeclaration,
        },
    };
    use ratahq_tenancy::domain::TenantId;

    fn make_assessment(
        id_str: &str,
        actor: &str,
        subject: &str,
        context: &str,
        meaning: AssessmentMeaning,
        direction: AssessmentDirection,
    ) -> DerivationLedgerRecord {
        let mut contexts = BTreeSet::new();
        contexts.insert(EvidenceContextRef {
            context_id: ContextId::new(context).unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("pack-1").unwrap(),
            vocabulary_pack_version: 1,
        });
        let content = AssessmentContent {
            assessment_id: AssessmentId::new(id_str).unwrap(),
            envelope: EvidenceEnvelope {
                tenant_id: TenantId::new("tenant-1").unwrap(),
                application_id: ApplicationId::new("app-1").unwrap(),
                actor_handle: MembershipHandle::new(actor).unwrap(),
                idempotency_key: IdempotencyKey::new(format!("idem-{id_str}")).unwrap(),
                key_epoch: 1,
                contexts,
                visibility: VisibilityDefault::ApplicationLocal,
                portability: PortabilityDefault::ApplicationLocal,
                occurred_at: 100,
                expires_at: 10_000,
            },
            subject_handle: MembershipHandle::new(subject).unwrap(),
            meaning,
            direction,
            upstream_fact: UpstreamFactId::new(format!("fact-{id_str}")).unwrap(),
        };
        let bytes = serde_json::to_vec(&content).unwrap();
        let digest = ratahq_canonical::sha256_digest(&bytes);
        DerivationLedgerRecord {
            ingested_at_unix_seconds: 100,
            provenance: EvidenceProvenance {
                channel: ProvenanceChannel::DirectObservation,
                source_application_id: ApplicationId::new("app-1").unwrap(),
                observation_opportunity_id: ObservationOpportunityId::new("opp-1").unwrap(),
            },
            authority: RecordAuthorityDeclaration {
                purposes: BTreeSet::from([RegisteredPurposeId::new("purpose-1").unwrap()]),
                conflicts: BTreeSet::new(),
                independence_dependencies: BTreeSet::new(),
            },
            protected_references: Vec::new(),
            record: PersistedRecord::Assessment {
                wire: AssessmentWire {
                    schema_version: ASSESSMENT_SCHEMA.to_owned(),
                    content,
                    signature_sha256: format!("sha256:{}", "0".repeat(64)),
                    content_digest: digest,
                },
            },
            status: LifecycleStatus::Active,
        }
    }

    #[test]
    fn maps_hearsay_endorsements_and_cross_area_mapped_records() {
        let app = ApplicationId::new("app-1").unwrap();
        let target_ctx = ContextId::new("ctx-target").unwrap();
        let source_ctx = ContextId::new("ctx-source").unwrap();
        let platform = MembershipHandle::new("f".repeat(32)).unwrap();
        let excluded = BTreeSet::new();

        let records = vec![
            make_assessment(
                "a-hearsay",
                &"1".repeat(32),
                &"2".repeat(32),
                "ctx-target",
                AssessmentMeaning::Hearsay,
                AssessmentDirection::Favorable,
            ),
            make_assessment(
                "a-endorse",
                &"1".repeat(32),
                &"3".repeat(32),
                "ctx-target",
                AssessmentMeaning::JudgementEndorsement,
                AssessmentDirection::Favorable,
            ),
            make_assessment(
                "a-mapped",
                &"3".repeat(32),
                &"2".repeat(32),
                "ctx-source",
                AssessmentMeaning::InferredCapability,
                AssessmentDirection::Favorable,
            ),
        ];
        let mappings = vec![AreaMapping {
            from: engine_area_id(&source_ctx).unwrap(),
            to: engine_area_id(&target_ctx).unwrap(),
            factor: Rational::new(1, 2),
        }];
        let mapped = map_area_with_mappings(
            &records,
            None,
            &AreaSelection {
                application: &app,
                context: &target_ctx,
                platform: &platform,
                anchors: vec![&platform],
                verifiers: BTreeSet::from([&platform]),
                excluded_sources: &excluded,
                cutoff: 1_000,
            },
            &mappings,
        )
        .unwrap();
        assert_eq!(mapped.platform, platform);
        assert_eq!(mapped.evidence.endorsements.len(), 1);
        assert_eq!(mapped.evidence.atoms.len(), 2);
        assert!(
            mapped
                .evidence
                .atoms
                .iter()
                .any(|a| a.class == EvidenceClass::Hearsay)
        );
        let source_area = engine_area_id(&source_ctx).unwrap();
        assert!(
            mapped
                .evidence
                .atoms
                .iter()
                .any(|a| a.area == source_area && a.class == EvidenceClass::Vouch)
        );

        // The sources to admit are exactly those the mapping reads, by the same mappings.
        let sources =
            |mappings: &[AreaMapping]| area_sources(&records, &app, &target_ctx, mappings).unwrap();
        let actor = |digit: &str| MembershipHandle::new(digit.repeat(32)).unwrap();
        assert_eq!(sources(&[]), vec![actor("1")]);
        assert_eq!(sources(&mappings), vec![actor("1"), actor("3")]);
        let elsewhere = vec![AreaMapping {
            from: source_area,
            to: engine_area_id(&ContextId::new("ctx-other").unwrap()).unwrap(),
            factor: Rational::one(),
        }];
        assert_eq!(sources(&elsewhere), vec![actor("1")]);
    }

    #[test]
    fn area_mapping_from_mapping_set_applies_bounded_hop_attenuation() {
        use crate::context_contracts::{
            GovernedMapping, MAPPING_SET_SCHEMA, MappingId, MappingSetId, MappingSetWire,
            MappingUse, StewardId, VOCABULARY_PACK_SCHEMA, VocabularyConcept, VocabularyPack,
            VocabularyPackKind, VocabularyPackWire,
        };
        let pack = |pack_id: &str, concept: &str| {
            let mut concepts = BTreeMap::new();
            let cid = VocabularyConceptId::new(concept).unwrap();
            concepts.insert(
                cid.clone(),
                VocabularyConcept {
                    concept_id: cid,
                    preferred_label: concept.to_owned(),
                    source_uri: None,
                },
            );
            VocabularyPack::admit(
                VocabularyPackWire {
                    schema_version: VOCABULARY_PACK_SCHEMA.to_owned(),
                    pack_id: VocabularyPackId::new(pack_id).unwrap(),
                    version: 1,
                    kind: VocabularyPackKind::Esco,
                    upstream_version: Some("1.0".to_owned()),
                    source_sha256: format!("sha256:{}", "b".repeat(64)),
                    steward_id: StewardId::new("steward-1").unwrap(),
                    concepts,
                    relations: BTreeSet::new(),
                    effective_at: 10,
                    expires_at: 10_000,
                },
                100,
            )
            .unwrap()
        };
        let src_pack = pack("src-pack", "c.src");
        let dst_pack = pack("dst-pack", "c.dst");
        let mut mappings = BTreeMap::new();
        mappings.insert(
            MappingId::new("m-1").unwrap(),
            GovernedMapping {
                mapping_id: MappingId::new("m-1").unwrap(),
                source_concept_id: VocabularyConceptId::new("c.src").unwrap(),
                target_concept_id: VocabularyConceptId::new("c.dst").unwrap(),
                relation: VocabularyRelationKind::Narrower,
                allowed_uses: BTreeSet::from([MappingUse::Discovery]),
                allowed_purposes: BTreeSet::from([RegisteredPurposeId::new("purpose-1").unwrap()]),
                evidence_sha256: format!("sha256:{}", "a".repeat(64)),
                proposer_id: StewardId::new("steward-1").unwrap(),
                approver_id: StewardId::new("steward-2").unwrap(),
                effective_at: 10,
                expires_at: 10_000,
            },
        );
        let set = MappingSet::admit(
            MappingSetWire {
                schema_version: MAPPING_SET_SCHEMA.to_owned(),
                mapping_set_id: MappingSetId::new("ms-1").unwrap(),
                version: 1,
                source_pack_id: VocabularyPackId::new("src-pack").unwrap(),
                source_pack_version: 1,
                target_pack_id: VocabularyPackId::new("dst-pack").unwrap(),
                target_pack_version: 1,
                mappings,
                effective_at: 10,
                expires_at: 10_000,
            },
            &src_pack,
            &dst_pack,
            100,
        )
        .unwrap();
        let mut concept_to_context = BTreeMap::new();
        concept_to_context.insert(
            VocabularyConceptId::new("c.src").unwrap(),
            ContextId::new("ctx-src").unwrap(),
        );
        concept_to_context.insert(
            VocabularyConceptId::new("c.dst").unwrap(),
            ContextId::new("ctx-dst").unwrap(),
        );
        let derived =
            area_mapping_from_mapping_set(&set, &concept_to_context, 100, &Rational::new(1, 2))
                .unwrap();
        assert_eq!(derived.len(), 1);
        assert_eq!(derived[0].factor, Rational::new(1, 2));
    }
}
