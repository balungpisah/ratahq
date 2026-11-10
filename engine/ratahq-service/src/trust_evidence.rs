//! Authenticated ledger records → `ratahq_engine::trust` inputs for one application and one
//! area (`docs/plans/2026-11-10-platform-trust-api.md` §3).
//!
//! Input: the tenant's authenticated derivation cut (erased records are already absent) and its
//! governor-authenticated continuity roster. Only records whose envelope names the requesting
//! application and whose contexts include the area's `context_id` are read.
//!
//! | Record (lifecycle Active) | Engine input |
//! | --- | --- |
//! | assessment, meaning `observation` | `activity-attested` atom, actor → subject, polarity from the direction, dependency = upstream fact |
//! | … with a terminal resolution that corroborates | `outcome-verified` atom; corroborated judgement record for the actor |
//! | … with a terminal resolution that contradicts | no atom (counted: contradicted); contradicted judgement record for the actor |
//! | assessment, meaning `inferred-capability` or `collaboration-willingness` | `vouch` atom |
//! | portable claim | favourable `vouch` atom; dependency = the claim itself |
//! | typed interaction event | favourable `interaction` atom; dependency = upstream fact |
//! | safety report, boundary action | not an input (counted: restricted) |
//! | outcome, resolution | not an input; they only decide verification |
//!
//! A disputed record of an input kind is counted and left out; corrected, withdrawn and revoked
//! records are left out. "Terminal resolution" is [`terminal_resolutions`], the reliability
//! derivation's own definition, at the graph's evaluation time; an ambiguous (several) or
//! inconclusive resolution leaves the assessment `activity-attested`. A resolution verifies
//! only while the outcome it names is an Active record of the same application that, if it
//! names an assessed record, names this assessment. Envelope expiry is not read, as in the
//! reliability derivation.
//!
//! Members are the actors and subjects of the atoms, the assessors of the judgement records and
//! the release's anchors. A handle with an `established` roster entry gets the budget key of its
//! control group and the class `independent`, or `common-control` when another member of this
//! area shares the group; any other handle has `unknown` control (a target, never a source).
//!
//! # Identifier mapping
//!
//! The engine's identifiers use the canonical grammar (`[A-Za-z0-9._-]`, alphanumeric ends,
//! ≤ 128 bytes); ledger identifiers may contain `:`. Each public identifier becomes an engine
//! identifier by one rule per kind, deterministic and injective:
//!
//! - member: a membership handle of 32 lowercase hex passes unchanged (the form identity mints);
//!   any other handle becomes `m-` + `hex(sha256(signing_message("ratahq-trust-member/1",
//!   [handle])))`. The two forms cannot meet: one contains `-`, the other never does.
//! - dependency: `d-` + the same over `("ratahq-trust-dependency/1", [kind, id])` with kind
//!   `upstream-fact` or `portable-claim`.
//! - area: `a-` + the same over `("ratahq-trust-area/1", [context_id])`.
//! - budget key: `b-` + the same over `("ratahq-trust-budget/1", [control_group_id])`; a member
//!   of unknown control gets its own `u-` + `("ratahq-trust-unknown-control/1", [handle])`.
//!
//! `signing_message` is `ratahq_canonical`'s length-prefixed, domain-separated encoding, so
//! distinct inputs give distinct messages. The mapping stays inside this module and its callers
//! in the service; answers and explanations carry only the public handles ([`MemberIds`]).

use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::{
    SubjectId,
    trust::signal::{
        AreaEvidence, AreaId, BudgetKey, Dependency, EvidenceAtom, EvidenceClass, JudgementOutcome,
        JudgementRecord, Member, MemberControl, Polarity,
    },
};
use ratahq_tenancy::domain::ApplicationId;

use crate::{
    context_contracts::ContextId,
    evidence_contracts::{
        AssessmentDirection, AssessmentMeaning, EvidenceRecordRef, LifecycleStatus,
        MembershipHandle, ResolutionBearing,
    },
    evidence_persistence::{
        CanonicalContinuityRosterWire, DerivationLedgerRecord, PersistedRecord,
        derivation_control_group_id,
    },
    reliability_derivation::terminal_resolutions,
};

const MEMBER_DOMAIN: &str = "ratahq-trust-member/1";
const DEPENDENCY_DOMAIN: &str = "ratahq-trust-dependency/1";
const AREA_DOMAIN: &str = "ratahq-trust-area/1";
const BUDGET_DOMAIN: &str = "ratahq-trust-budget/1";
const UNKNOWN_CONTROL_DOMAIN: &str = "ratahq-trust-unknown-control/1";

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
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct MappedExclusions {
    /// Disputed records of an input kind; published as `disputed_excluded`.
    pub disputed: usize,
    /// Observation assessments a terminal resolution contradicted.
    pub contradicted: usize,
    /// Safety reports and boundary actions: restricted purpose or personal by contract.
    pub restricted: usize,
}

/// One application's evidence about one area, in the engine's terms.
#[derive(Clone, Debug)]
pub(crate) struct MappedArea {
    pub area: AreaId,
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

/// A member outside the area's evidence, as the engine must see it when it is added to a
/// one-off graph: unknown control, its own budget key. Such a member reports nothing, so its
/// control never changes a number.
pub(crate) fn outside_member(handle: &MembershipHandle) -> Result<Member, MappingDefect> {
    Ok(Member {
        id: engine_member_id(handle)?,
        budget_key: BudgetKey::new(hashed("u", UNKNOWN_CONTROL_DOMAIN, &[handle.as_str()]))
            .map_err(defect)?,
        budget_class: MemberControl::Unknown,
    })
}

fn polarity(direction: AssessmentDirection) -> Polarity {
    match direction {
        AssessmentDirection::Favorable => Polarity::Favourable,
        AssessmentDirection::Adverse => Polarity::Unfavourable,
    }
}

/// What a terminal resolution says about one observation assessment.
enum Verification {
    Unresolved,
    Corroborated,
    Contradicted,
}

/// Maps the cut for `application` and `context` at `cutoff` (the graph's evaluation time).
/// `anchors` become members even without evidence, so the community view can seed them.
pub(crate) fn map_area<'a>(
    records: &[DerivationLedgerRecord],
    roster: Option<&CanonicalContinuityRosterWire>,
    application: &ApplicationId,
    context: &ContextId,
    anchors: impl IntoIterator<Item = &'a MembershipHandle>,
    cutoff: u64,
) -> Result<MappedArea, MappingDefect> {
    let area = engine_area_id(context)?;
    let own: Vec<&DerivationLedgerRecord> = records
        .iter()
        .filter(|record| record.record.envelope().application_id == *application)
        .collect();
    let index: BTreeMap<EvidenceRecordRef, &DerivationLedgerRecord> = own
        .iter()
        .map(|record| (record.record.record_ref(), *record))
        .collect();
    let resolutions = terminal_resolutions(own.iter().copied(), cutoff);
    let verification = |assessment: &crate::evidence_contracts::AssessmentId| {
        let Some(Some(resolution)) = resolutions.get(assessment) else {
            return Verification::Unresolved;
        };
        let outcome_holds = index
            .get(&EvidenceRecordRef::Outcome(
                resolution.content.outcome_id.clone(),
            ))
            .is_some_and(|outcome| match &outcome.record {
                PersistedRecord::Outcome { wire } => {
                    outcome.status == LifecycleStatus::Active
                        && wire
                            .content
                            .assessed_record
                            .as_ref()
                            .is_none_or(|assessed| assessed == assessment)
                }
                _ => false,
            });
        match (outcome_holds, resolution.content.bearing) {
            (true, ResolutionBearing::Corroborates) => Verification::Corroborated,
            (true, ResolutionBearing::Contradicts) => Verification::Contradicted,
            _ => Verification::Unresolved,
        }
    };

    let mut members = MemberIds::default();
    let mut atoms = Vec::new();
    let mut judgements = Vec::new();
    let mut exclusions = MappedExclusions::default();
    for record in &own {
        let envelope = record.record.envelope();
        if !envelope
            .contexts
            .iter()
            .any(|reference| reference.context_id == *context)
        {
            continue;
        }
        let input_kind = matches!(
            record.record,
            PersistedRecord::Assessment { .. }
                | PersistedRecord::PortableClaim { .. }
                | PersistedRecord::Event { .. }
        );
        if record.status != LifecycleStatus::Active {
            if input_kind && record.status == LifecycleStatus::Disputed {
                exclusions.disputed += 1;
            }
            continue;
        }
        let source = &envelope.actor_handle;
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
                area: area.clone(),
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
                let class = match content.meaning {
                    AssessmentMeaning::Observation => match verification(&content.assessment_id) {
                        Verification::Unresolved => EvidenceClass::ActivityAttested,
                        Verification::Corroborated => {
                            judgements.push(JudgementRecord {
                                assessor: members.insert(source)?,
                                area: area.clone(),
                                outcome: JudgementOutcome::Corroborated,
                                dependency: dependency.clone(),
                            });
                            EvidenceClass::OutcomeVerified
                        }
                        Verification::Contradicted => {
                            judgements.push(JudgementRecord {
                                assessor: members.insert(source)?,
                                area: area.clone(),
                                outcome: JudgementOutcome::Contradicted,
                                dependency,
                            });
                            exclusions.contradicted += 1;
                            continue;
                        }
                    },
                    AssessmentMeaning::InferredCapability
                    | AssessmentMeaning::CollaborationWillingness => EvidenceClass::Vouch,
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
    for anchor in anchors {
        members.insert(anchor)?;
    }

    let control: BTreeMap<&MembershipHandle, &str> = members
        .handles()
        .filter_map(|handle| {
            let roster = roster?;
            derivation_control_group_id(roster, handle)
                .ok()
                .map(|group| (handle, group.as_str()))
        })
        .collect();
    let mut group_sizes: BTreeMap<&str, usize> = BTreeMap::new();
    for group in control.values() {
        *group_sizes.entry(group).or_insert(0) += 1;
    }
    let mut engine_members = Vec::new();
    for handle in members.handles() {
        let member = match control.get(handle) {
            Some(group) => Member {
                id: engine_member_id(handle)?,
                budget_key: BudgetKey::new(hashed("b", BUDGET_DOMAIN, &[group])).map_err(defect)?,
                budget_class: if group_sizes.get(group).copied().unwrap_or(0) > 1 {
                    MemberControl::CommonControl
                } else {
                    MemberControl::Independent
                },
            },
            None => outside_member(handle)?,
        };
        engine_members.push(member);
    }
    engine_members.sort_by(|left, right| left.id.cmp(&right.id));
    atoms.sort_by(|left, right| {
        (
            &left.source,
            &left.target,
            &left.dependency,
            left.polarity,
            left.class,
            left.observed_at,
        )
            .cmp(&(
                &right.source,
                &right.target,
                &right.dependency,
                right.polarity,
                right.class,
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
        evidence: AreaEvidence {
            members: engine_members,
            atoms,
            endorsements: Vec::new(),
            judgements,
        },
        members,
        exclusions,
    })
}

/// The anchors of `release` that hold an `established` roster entry: all of them, or the
/// release cannot serve.
pub(crate) fn anchors_established(
    roster: Option<&CanonicalContinuityRosterWire>,
    anchors: &[&MembershipHandle],
) -> bool {
    let Some(roster) = roster else {
        return false;
    };
    let distinct: BTreeSet<&&MembershipHandle> = anchors.iter().collect();
    distinct.len() == anchors.len()
        && anchors
            .iter()
            .all(|anchor| derivation_control_group_id(roster, anchor).is_ok())
}

#[cfg(test)]
#[path = "trust_evidence_tests.rs"]
mod tests;
