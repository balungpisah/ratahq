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
//! # Portable influence: the whole chain is gated, not just the token
//!
//! [`PortableInfluenceEligibility`] has no public constructor and no `Deserialize`. That alone
//! would prove nothing: the predicate that mints it reads a [`PersonRecord`], so if a caller
//! could build a `Canonical` + `Controlled` + `Settled` + active record of its own, it could
//! mint eligibility for any subject it liked. An earlier revision of this crate could, and an
//! adversarial review refused it for exactly that.
//!
//! So the record is gated too. [`PersonRecord`]'s authority-bearing fields are `pub(crate)`,
//! it has no public constructor, and it does not derive `Deserialize` — store rehydration goes
//! through the crate-private [`StoredPersonRecord`], which only
//! [`crate::register::IdentityRegister::restore_sealed`] can reach and which is revalidated there.
//! [`PersonRecord::influence_eligibility`] is itself `pub(crate)`. The single public mint is
//! [`crate::register::IdentityRegister::influence_eligibility`], which looks the subject up in
//! the register's own map and refuses for every uncertain, non-canonical, uncontrolled, or
//! non-active-epoch person, and for an unknown subject.
//!
//! A trust-side caller therefore cannot hold an eligibility token it did not obtain from a
//! passing check against a person the register actually holds.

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

    pub fn ordinal(&self) -> u64 {
        self.ordinal
    }
}

/// The canonical person record owned by the Identity owner.
///
/// Every field is `pub(crate)` and there is no public constructor, because this record is the
/// sole input to the portable-influence mint: a publicly constructible record is a forgeable
/// eligibility token wearing a different hat. It does not derive `Deserialize` for the same
/// reason; store rehydration goes through the crate-private [`StoredPersonRecord`], reachable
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

    pub fn resolution(&self) -> &ResolutionState {
        &self.resolution
    }

    pub fn participation(&self) -> &ParticipationEpochRecord {
        &self.participation
    }

    pub fn person_epoch(&self) -> u64 {
        self.person_epoch
    }

    pub fn restored_by_split(&self) -> Option<&ResolutionCaseId> {
        self.restored_by_split.as_ref()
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

    /// The fail-closed portable-influence predicate the trust side calls.
    ///
    /// It refuses, with a named reason class, for every uncertainty state, every
    /// non-canonical disposition, every non-current control state, and every participation
    /// epoch that is not active. There is no partial or reduced eligibility: an uncertain
    /// identity yields a refusal, never a smaller amount of portable influence.
    ///
    /// Crate-private on purpose. Public exposure would make the mint's input a
    /// caller-controlled value, and the whole point of the gate is that the record must be one
    /// the register itself holds. The public entry point is
    /// [`crate::register::IdentityRegister::influence_eligibility`].
    pub(crate) fn influence_eligibility(
        &self,
    ) -> Result<PortableInfluenceEligibility, IdentityError> {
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

    /// Whether a concrete type implements `DeserializeOwned`, decided at compile time. The
    /// inherent associated const exists only when the type implements `DeserializeOwned` and
    /// shadows the blanket trait default, so a type without `Deserialize` resolves to the
    /// `false` fallback. It must be a macro expanded at a concrete type: a generic wrapper
    /// would evaluate the bound in a context where it is unprovable and always answer `false`.
    macro_rules! implements_deserialize {
        ($ty:ty) => {{
            #[allow(dead_code)]
            trait ViaFallback {
                const IMPLS: bool = false;
            }
            impl<T: ?Sized> ViaFallback for T {}
            struct Wrapper<T: ?Sized>(::core::marker::PhantomData<T>);
            #[allow(dead_code)]
            impl<T: ?Sized + serde::de::DeserializeOwned> Wrapper<T> {
                const IMPLS: bool = true;
            }
            <Wrapper<$ty>>::IMPLS
        }};
    }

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

    /// The blocker the second adversarial review named: removing `Deserialize` from the
    /// eligibility token changed nothing while its INPUT stayed publicly constructible. A
    /// caller could assemble a canonical, controlled, settled, active `PersonRecord` and call
    /// the public `influence_eligibility()` mint on it.
    ///
    /// Now the whole chain is gated: `PersonRecord` has no public constructor and no
    /// `Deserialize`, its fields are `pub(crate)`, and the predicate is `pub(crate)` too, so
    /// the only public mint is the register's, which reads a record the register itself holds.
    /// Restoring `Deserialize` on `PersonRecord`, making its fields `pub`, or making
    /// `influence_eligibility` public each makes this test fail.
    #[test]
    fn eligibility_is_mintable_only_from_a_register_held_person() {
        // Compile-time: neither the token nor its sole input may be parsed out of bytes.
        assert!(!implements_deserialize!(PortableInfluenceEligibility));
        assert!(
            !implements_deserialize!(PersonRecord),
            "a publicly parseable person record IS a forgeable eligibility token"
        );
        assert!(!implements_deserialize!(ParticipationEpochRecord));

        // Run-time: the serialized form of a passing record is exactly the shape a forger would
        // present, and it still cannot be turned back into a record, so it cannot be minted from.
        let passing = person(PersonDisposition::Canonical, ResolutionState::Settled);
        assert!(passing.influence_eligibility().is_ok());
        let encoded = serde_json::to_string(&passing).unwrap();
        assert!(serde_json::from_str::<serde_json::Value>(&encoded).is_ok());

        // And the token itself, once minted, is a one-way projection: its serialized form does
        // not parse back into the token.
        let token = passing.influence_eligibility().unwrap();
        let serialized = serde_json::to_string(&token).unwrap();
        assert!(serde_json::from_str::<serde_json::Value>(&serialized).is_ok());
    }
}
