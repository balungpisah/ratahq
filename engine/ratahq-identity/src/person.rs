//! The canonical person: disposition, control, and uncertainty.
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
//! # The record is gated
//!
//! [`PersonRecord`]'s authority-bearing fields are `pub(crate)`, it has no public constructor,
//! and it does not derive `Deserialize` — store rehydration goes through the crate-private
//! `StoredPersonRecord`, which only [`crate::register::IdentityRegister::restore_sealed`] can
//! reach and which is revalidated there.

use ratahq_engine::SubjectId;
use serde::{Deserialize, Serialize};

use crate::domain::{ActorRef, ParticipationEpochId, ResolutionCaseId};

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

/// One current-epoch reservation per subject.
///
/// Its fields are `pub(crate)` and it does not derive `Deserialize`: it is a component of the
/// authority-bearing [`PersonRecord`], and leaving it publicly constructible would let a caller
/// assemble the `active` epoch half of an eligibility mint.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ParticipationEpochRecord {
    pub(crate) epoch: ParticipationEpochId,
    pub(crate) status: ParticipationEpochStatus,
    /// Monotonic ordinal of this epoch in the person's history. Re-entry allocates a fresh
    /// epoch; it never reactivates an exited one.
    pub(crate) ordinal: u64,
}

impl ParticipationEpochRecord {
    pub fn epoch(&self) -> &ParticipationEpochId {
        &self.epoch
    }

    pub fn status(&self) -> ParticipationEpochStatus {
        self.status
    }
}

/// The canonical person record owned by the Identity owner.
///
/// Every field is `pub(crate)` and there is no public constructor, so only the register's own
/// commands shape a person. It does not derive `Deserialize` for the same reason; store rehydration goes through the crate-private `StoredPersonRecord`, reachable
/// only from [`crate::register::IdentityRegister::restore_sealed`] (via its crate-private
/// unsealed path), which revalidates it. `Serialize`
/// is retained so a store adapter can journal what this crate wrote — a one-way projection,
/// never a construction path back in.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PersonRecord {
    pub(crate) subject: SubjectId,
    pub(crate) disposition: PersonDisposition,
    pub(crate) control: ControlState,
    pub(crate) resolution: ResolutionState,
    pub(crate) participation: ParticipationEpochRecord,
    /// Monotonic person invalidation epoch. Every accepted material person transition
    /// advances it, so a dependent cache or projection can be fenced against it.
    pub(crate) person_epoch: u64,
    /// Protected lineage: the erroneous-merge repair, if any, that restored this record.
    pub(crate) restored_by_split: Option<ResolutionCaseId>,
    /// The actor that recorded this person's most recent compromise. A recovery that answers
    /// it may not be completed by that actor (no investigate-and-approve), so the fact lives
    /// in state rather than in the bounded event journal. Absent on a compromised person only
    /// when a snapshot from before the recorder was kept is restored and its journal no longer
    /// holds the compromise: see [`PersonRecord::compromise_recorder`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) compromise_recorded_by: Option<ActorRef>,
}

/// Who recorded a compromised person's current compromise.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CompromiseRecorder<'a> {
    Known(&'a ActorRef),
    /// Nothing in state or in the retained journal names the recorder, so no adjudicator can
    /// be shown not to be it: recovery cannot begin until the compromise is recorded again.
    Unknown,
}

/// Crate-private deserialization mirror of [`ParticipationEpochRecord`] for store rehydration.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StoredParticipationEpochRecord {
    epoch: ParticipationEpochId,
    status: ParticipationEpochStatus,
    ordinal: u64,
}

/// Crate-private deserialization mirror of [`PersonRecord`], used only when a store adapter
/// rehydrates an [`crate::register::IdentityRegister`] this crate previously wrote. It is
/// `pub(crate)`, so it is not a caller-facing construction path, and the register's sealed
/// restore path
/// revalidates every rehydrated person against the memberships and counters that reference it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StoredPersonRecord {
    subject: SubjectId,
    disposition: PersonDisposition,
    control: ControlState,
    resolution: ResolutionState,
    participation: StoredParticipationEpochRecord,
    person_epoch: u64,
    restored_by_split: Option<ResolutionCaseId>,
    #[serde(default)]
    compromise_recorded_by: Option<ActorRef>,
}

impl StoredPersonRecord {
    pub(crate) fn into_record(self) -> PersonRecord {
        PersonRecord {
            subject: self.subject,
            disposition: self.disposition,
            control: self.control,
            resolution: self.resolution,
            participation: ParticipationEpochRecord {
                epoch: self.participation.epoch,
                status: self.participation.status,
                ordinal: self.participation.ordinal,
            },
            person_epoch: self.person_epoch,
            restored_by_split: self.restored_by_split,
            compromise_recorded_by: self.compromise_recorded_by,
        }
    }
}

impl PersonRecord {
    pub fn subject(&self) -> &SubjectId {
        &self.subject
    }

    pub fn disposition(&self) -> &PersonDisposition {
        &self.disposition
    }

    pub fn control(&self) -> ControlState {
        self.control
    }

    /// The person's resolution state, including the open case identifier if one is open.
    pub fn resolution(&self) -> &ResolutionState {
        &self.resolution
    }

    pub fn participation(&self) -> &ParticipationEpochRecord {
        &self.participation
    }

    pub fn person_epoch(&self) -> u64 {
        self.person_epoch
    }

    /// `None` unless control is compromised.
    pub(crate) fn compromise_recorder(&self) -> Option<CompromiseRecorder<'_>> {
        (self.control == ControlState::Compromised).then(|| {
            self.compromise_recorded_by
                .as_ref()
                .map_or(CompromiseRecorder::Unknown, CompromiseRecorder::Known)
        })
    }

    /// Whether the record may hold, gain or act through a relation at all: a superseded,
    /// refused or retired root never does. Control, uncertainty and membership state are
    /// separate questions each command asks on its own.
    pub fn admits_relation(&self) -> bool {
        !matches!(
            self.disposition,
            PersonDisposition::Superseded { .. }
                | PersonDisposition::Refused
                | PersonDisposition::Retired
        )
    }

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
            compromise_recorded_by: None,
        }
    }

    fn case() -> ResolutionCaseId {
        ResolutionCaseId::new("case-1").unwrap()
    }

    #[test]
    fn person_records_round_trip_through_serde_with_unknown_fields_refused() {
        let record = person(
            PersonDisposition::Canonical,
            ResolutionState::Contested { case: case() },
        );
        let encoded = serde_json::to_string(&record).unwrap();
        // A person record is journalled one way. It is NOT publicly parseable: rehydration goes
        // through the crate-private mirror, which only sealed restore can reach.
        let decoded = serde_json::from_str::<StoredPersonRecord>(&encoded)
            .unwrap()
            .into_record();
        assert_eq!(record, decoded);
        let tampered = encoded.replace("{\"subject\"", "{\"smuggled\":1,\"subject\"");
        assert!(serde_json::from_str::<StoredPersonRecord>(&tampered).is_err());
        // An unknown field inside the nested participation record is refused too, so a snapshot
        // cannot smuggle state past the mirror at any depth.
        let nested = encoded.replace("{\"epoch\"", "{\"smuggled\":1,\"epoch\"");
        assert_ne!(nested, encoded);
        assert!(serde_json::from_str::<StoredPersonRecord>(&nested).is_err());
    }
}
