//! The canonical person: disposition, control, uncertainty, and influence eligibility.
//!
//! A canonical [`ratahq_engine::SubjectId`] denotes exactly one actual human. There is no
//! combined person-status enum: a person record carries three orthogonal facts —
//! [`PersonDisposition`] (what the permanent root is), [`ControlState`] (whether a controller
//! currently holds it), and [`ResolutionState`] (whether an identity-resolution case is open
//! against it) — plus the current participation epoch. Collapsing them would let one axis
//! silently answer for another.
//!
//! # Uncertainty is a state, never a default
//!
//! `provisional`, `suspected-duplicate`, and `contested` are first-class. They are reachable
//! only through explicit commands, and [`PersonRecord::uncertainty`] reports them as
//! [`UncertaintyState`] rather than as an absence. Technology cannot prove that two signups
//! are or are not the same biological person; that epistemic limit is why these states exist,
//! and it does not turn the referent into a persona.
//!
//! # Portable influence
//!
//! [`PortableInfluenceEligibility`] has no public constructor. The only way to obtain one is
//! [`crate::register::IdentityRegister::influence_eligibility`], which refuses for every
//! uncertain, non-canonical, uncontrolled, or non-active-epoch person. A trust-side caller
//! therefore cannot hold an eligibility token it did not obtain from a passing check, and an
//! uncertain identity cannot multiply portable influence by construction rather than by the
//! caller remembering to ask.

use ratahq_engine::SubjectId;
use serde::{Deserialize, Serialize};

use crate::{
    domain::{ParticipationEpochId, ResolutionCaseId},
    error::{
        IdentityError, REASON_INFLUENCE_CONTESTED, REASON_INFLUENCE_CONTROL_NOT_CURRENT,
        REASON_INFLUENCE_EPOCH_NOT_ACTIVE, REASON_INFLUENCE_PERSON_NOT_CANONICAL,
        REASON_INFLUENCE_PERSON_PROVISIONAL, REASON_INFLUENCE_SUSPECTED_DUPLICATE,
    },
};

/// The permanent root's disposition. Exit or erasure never turns a canonical root into a
/// whole-person tombstone; there is no such variant.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "disposition", rename_all = "kebab-case")]
pub enum PersonDisposition {
    /// Created through a ceremony branch whose duplicate checks or activation are incomplete.
    Provisional,
    /// Adjudicated as one actual human's current canonical record.
    Canonical,
    /// Replaced by a continuing canonical record through an authorized merge. It resolves
    /// only inside the Identity owner and is never reused.
    Superseded { continuing: SubjectId },
    /// Creation was refused. No membership or binding exists under it.
    Refused,
    /// The person left. Independently retained claims follow their own authority.
    Retired,
}

impl PersonDisposition {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::Provisional => "provisional",
            Self::Canonical => "canonical",
            Self::Superseded { .. } => "superseded",
            Self::Refused => "refused",
            Self::Retired => "retired",
        }
    }
}

/// Whether a controller currently holds the person, from the control-risk contract. This
/// crate models the axis, not the full `PersonControlRisk`/`ControllerGrant` lifecycles.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ControlState {
    /// A current controller grant is in force.
    Controlled,
    /// Control is held pending a recovery ceremony.
    RecoveryHeld,
    /// Control is believed to be in the wrong hands. Every dependent effect is fenced.
    Compromised,
    /// No controller currently holds the person.
    Uncontrolled,
}

impl ControlState {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::Controlled => "controlled",
            Self::RecoveryHeld => "recovery-held",
            Self::Compromised => "compromised",
            Self::Uncontrolled => "uncontrolled",
        }
    }

    pub fn is_current(&self) -> bool {
        matches!(self, Self::Controlled)
    }
}

/// Whether a separately keyed identity-resolution case is open against this person.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "resolution", rename_all = "kebab-case")]
pub enum ResolutionState {
    /// No case is open. This is a decided fact, not the absence of one: a person reaches it
    /// only by being created without conflict or by an adjudicated case closure.
    Settled,
    /// Current evidence indicates a possible existing person. The system neither creates an
    /// unrestricted second person nor reveals the possible existing record.
    SuspectedDuplicate { case: ResolutionCaseId },
    /// Continuity, control, or attribution is disputed and under adjudication.
    Contested { case: ResolutionCaseId },
}

impl ResolutionState {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::Settled => "settled",
            Self::SuspectedDuplicate { .. } => "suspected-duplicate",
            Self::Contested { .. } => "contested",
        }
    }

    pub fn case(&self) -> Option<&ResolutionCaseId> {
        match self {
            Self::Settled => None,
            Self::SuspectedDuplicate { case } | Self::Contested { case } => Some(case),
        }
    }
}

/// The three explicit uncertainty states, projected from the two axes that can carry them.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UncertaintyState {
    Provisional,
    SuspectedDuplicate,
    Contested,
}

/// The status of the person's one current participation epoch.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ParticipationEpochStatus {
    Proposed,
    Active,
    Exiting,
    Exited,
}

impl ParticipationEpochStatus {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Active => "active",
            Self::Exiting => "exiting",
            Self::Exited => "exited",
        }
    }
}

/// One serializable current-epoch reservation per subject.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ParticipationEpochRecord {
    pub epoch: ParticipationEpochId,
    pub status: ParticipationEpochStatus,
    /// Monotonic ordinal of this epoch in the person's history. Re-entry allocates a fresh
    /// epoch; it never reactivates an exited one.
    pub ordinal: u64,
}

/// The canonical person record owned by the Identity owner.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PersonRecord {
    pub subject: SubjectId,
    pub disposition: PersonDisposition,
    pub control: ControlState,
    pub resolution: ResolutionState,
    pub participation: ParticipationEpochRecord,
    /// Monotonic person invalidation epoch. Every accepted material person transition
    /// advances it, so a dependent cache or projection can be fenced against it.
    pub person_epoch: u64,
    /// Protected lineage: the erroneous-merge repair, if any, that restored this record.
    pub restored_by_split: Option<ResolutionCaseId>,
}

impl PersonRecord {
    /// The explicit uncertainty state, if the person is in one. `None` means the record is a
    /// settled canonical root, not that uncertainty was skipped.
    pub fn uncertainty(&self) -> Option<UncertaintyState> {
        match &self.resolution {
            ResolutionState::SuspectedDuplicate { .. } => {
                Some(UncertaintyState::SuspectedDuplicate)
            }
            ResolutionState::Contested { .. } => Some(UncertaintyState::Contested),
            ResolutionState::Settled => match self.disposition {
                PersonDisposition::Provisional => Some(UncertaintyState::Provisional),
                _ => None,
            },
        }
    }

    /// The fail-closed portable-influence predicate the trust side calls.
    ///
    /// It refuses, with a named reason class, for every uncertainty state, every
    /// non-canonical disposition, every non-current control state, and every participation
    /// epoch that is not active. There is no partial or reduced eligibility: an uncertain
    /// identity yields a refusal, never a smaller amount of portable influence.
    pub fn influence_eligibility(&self) -> Result<PortableInfluenceEligibility, IdentityError> {
        let refuse = |reason_class: &'static str| {
            Err(IdentityError::InfluenceIneligible {
                subject: self.subject.to_string(),
                reason_class,
            })
        };
        match self.uncertainty() {
            Some(UncertaintyState::Provisional) => {
                return refuse(REASON_INFLUENCE_PERSON_PROVISIONAL);
            }
            Some(UncertaintyState::SuspectedDuplicate) => {
                return refuse(REASON_INFLUENCE_SUSPECTED_DUPLICATE);
            }
            Some(UncertaintyState::Contested) => return refuse(REASON_INFLUENCE_CONTESTED),
            None => {}
        }
        if !matches!(self.disposition, PersonDisposition::Canonical) {
            return refuse(REASON_INFLUENCE_PERSON_NOT_CANONICAL);
        }
        if !self.control.is_current() {
            return refuse(REASON_INFLUENCE_CONTROL_NOT_CURRENT);
        }
        if self.participation.status != ParticipationEpochStatus::Active {
            return refuse(REASON_INFLUENCE_EPOCH_NOT_ACTIVE);
        }
        Ok(PortableInfluenceEligibility {
            subject: self.subject.clone(),
            participation_epoch: self.participation.epoch.clone(),
            person_epoch: self.person_epoch,
        })
    }
}

/// Proof that one canonical human is currently eligible to carry portable influence.
///
/// The fields are private, there is no public constructor, and it deliberately does not derive
/// `Deserialize`: the only way to obtain one is by-value from
/// [`PersonRecord::influence_eligibility`], so a trust-side caller can neither build a struct
/// literal nor parse one out of JSON. Holding one is evidence that the predicate passed for the
/// exact person epoch it names. It keeps `Serialize` for audit and downstream fencing only;
/// that is a one-way projection and is never a construction path back into this type.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PortableInfluenceEligibility {
    subject: SubjectId,
    participation_epoch: ParticipationEpochId,
    person_epoch: u64,
}

impl PortableInfluenceEligibility {
    pub fn subject(&self) -> &SubjectId {
        &self.subject
    }

    pub fn participation_epoch(&self) -> &ParticipationEpochId {
        &self.participation_epoch
    }

    /// The exact person epoch the eligibility was decided under. A consumer that caches this
    /// value must fence the cache on it.
    pub fn person_epoch(&self) -> u64 {
        self.person_epoch
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;

    fn person(disposition: PersonDisposition, resolution: ResolutionState) -> PersonRecord {
        PersonRecord {
            subject: SubjectId::new("alice").unwrap(),
            disposition,
            control: ControlState::Controlled,
            resolution,
            participation: ParticipationEpochRecord {
                epoch: ParticipationEpochId::new("epoch-1").unwrap(),
                status: ParticipationEpochStatus::Active,
                ordinal: 1,
            },
            person_epoch: 3,
            restored_by_split: None,
        }
    }

    fn case() -> ResolutionCaseId {
        ResolutionCaseId::new("case-1").unwrap()
    }

    #[test]
    fn a_settled_canonical_controlled_person_is_influence_eligible() {
        let record = person(PersonDisposition::Canonical, ResolutionState::Settled);
        assert_eq!(record.uncertainty(), None);
        let eligibility = record.influence_eligibility().unwrap();
        assert_eq!(eligibility.subject().as_str(), "alice");
        assert_eq!(eligibility.person_epoch(), 3);
    }

    #[test]
    fn every_uncertainty_state_refuses_portable_influence() {
        let cases = [
            (
                person(PersonDisposition::Provisional, ResolutionState::Settled),
                UncertaintyState::Provisional,
                "influence-person-provisional",
            ),
            (
                person(
                    PersonDisposition::Canonical,
                    ResolutionState::SuspectedDuplicate { case: case() },
                ),
                UncertaintyState::SuspectedDuplicate,
                "influence-suspected-duplicate",
            ),
            (
                person(
                    PersonDisposition::Canonical,
                    ResolutionState::Contested { case: case() },
                ),
                UncertaintyState::Contested,
                "influence-contested",
            ),
        ];
        for (record, expected_state, expected_reason) in cases {
            assert_eq!(record.uncertainty(), Some(expected_state));
            assert_eq!(
                record.influence_eligibility().unwrap_err(),
                IdentityError::InfluenceIneligible {
                    subject: "alice".into(),
                    reason_class: expected_reason,
                }
            );
        }
    }

    #[test]
    fn non_current_control_and_inactive_epochs_refuse_portable_influence() {
        for control in [
            ControlState::RecoveryHeld,
            ControlState::Compromised,
            ControlState::Uncontrolled,
        ] {
            let mut record = person(PersonDisposition::Canonical, ResolutionState::Settled);
            record.control = control;
            assert_eq!(
                record.influence_eligibility().unwrap_err(),
                IdentityError::InfluenceIneligible {
                    subject: "alice".into(),
                    reason_class: "influence-control-not-current",
                }
            );
        }
        for status in [
            ParticipationEpochStatus::Proposed,
            ParticipationEpochStatus::Exiting,
            ParticipationEpochStatus::Exited,
        ] {
            let mut record = person(PersonDisposition::Canonical, ResolutionState::Settled);
            record.participation.status = status;
            assert_eq!(
                record.influence_eligibility().unwrap_err(),
                IdentityError::InfluenceIneligible {
                    subject: "alice".into(),
                    reason_class: "influence-participation-epoch-not-active",
                }
            );
        }
    }

    #[test]
    fn a_superseded_or_retired_root_is_not_a_current_canonical_human() {
        for disposition in [
            PersonDisposition::Superseded {
                continuing: SubjectId::new("bob").unwrap(),
            },
            PersonDisposition::Refused,
            PersonDisposition::Retired,
        ] {
            let record = person(disposition, ResolutionState::Settled);
            assert_eq!(record.uncertainty(), None);
            assert_eq!(
                record.influence_eligibility().unwrap_err(),
                IdentityError::InfluenceIneligible {
                    subject: "alice".into(),
                    reason_class: "influence-person-not-canonical",
                }
            );
        }
    }

    #[test]
    fn person_records_round_trip_through_serde_with_unknown_fields_refused() {
        let record = person(
            PersonDisposition::Canonical,
            ResolutionState::Contested { case: case() },
        );
        let encoded = serde_json::to_string(&record).unwrap();
        let decoded: PersonRecord = serde_json::from_str(&encoded).unwrap();
        assert_eq!(record, decoded);
        let tampered = encoded.replace("{\"subject\"", "{\"smuggled\":1,\"subject\"");
        assert!(serde_json::from_str::<PersonRecord>(&tampered).is_err());
    }
}
