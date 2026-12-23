//! Departures seen from outside the register: which memberships were left, and applying a
//! recorded departure again after the register was restored from an older copy.
use super::*;

/// How far a departure went.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DepartureStage {
    /// The person left; the departure is not closed yet.
    Left,
    /// The departure is closed: the membership is terminated.
    Closed,
}

impl DepartureStage {
    /// The stage this membership's departure reached; `None` when its person did not leave.
    pub fn of(membership: &MembershipRecord) -> Option<Self> {
        match membership.state {
            MembershipState::Leaving => Some(Self::Left),
            MembershipState::Terminated => Some(Self::Closed),
            // A tombstone without a successor stands for a closed departure.
            MembershipState::Tombstoned if membership.successor.is_none() => Some(Self::Closed),
            _ => None,
        }
    }

    /// What is still to do for a membership in `state` to reach this stage.
    fn remaining(self, state: MembershipState) -> Vec<MembershipTransition> {
        let leave = crate::membership::next_membership_state(state, MembershipTransition::Leave)
            .map(|_| MembershipTransition::Leave);
        let close = (self == Self::Closed
            && (leave.is_some() || state == MembershipState::Leaving))
            .then_some(MembershipTransition::CloseTermination);
        leave.into_iter().chain(close).collect()
    }
}

impl IdentityRegister {
    /// Every membership its person has left, in membership-id order, with the stage reached.
    pub fn departures(&self) -> impl Iterator<Item = (&MembershipRecord, DepartureStage)> {
        self.memberships
            .sorted_iter()
            .filter_map(|(_, membership)| {
                DepartureStage::of(membership).map(|stage| (membership, stage))
            })
    }

    /// Whether `departed` is an id this register, restored from an older copy, would give out
    /// again.
    pub fn would_reissue(&self, departed: &MembershipId) -> bool {
        membership_ordinal(departed).is_some_and(|ordinal| ordinal >= self.next_membership_ordinal)
    }

    /// Never give out `departed`, or an id before it, again: the record of that departure
    /// would end the new membership.
    pub fn retire_membership_id(&mut self, departed: &MembershipId) -> Result<(), IdentityError> {
        if self.would_reissue(departed)
            && let Some(ordinal) = membership_ordinal(departed)
        {
            self.next_membership_ordinal = checked_advance(ordinal, "membership")?;
        }
        Ok(())
    }

    /// Whether [`Self::reapply_departure`] would change this register.
    pub fn departure_is_missing(
        &self,
        membership_id: &MembershipId,
        stage: DepartureStage,
    ) -> bool {
        self.memberships
            .get(membership_id)
            .is_some_and(|membership| !stage.remaining(membership.state).is_empty())
    }

    /// Apply the departure of `membership_id` again, up to `stage`. Answers whether anything
    /// changed: a membership that already reached the stage, or that ended another way, stays
    /// as it is.
    ///
    /// Departure is the person's own act, so this is not a way for an operator to remove
    /// anybody: the caller must hold the record of a departure that person made and that this
    /// register, restored from an older copy, no longer knows. The events carry `actor_ref` and
    /// the reason `departure-reapplied`, so they are never read as a second departure.
    pub fn reapply_departure(
        &mut self,
        _authority: &ConstitutionalBootstrap,
        actor_ref: crate::domain::ActorRef,
        membership_id: &MembershipId,
        stage: DepartureStage,
    ) -> Result<bool, IdentityError> {
        let state = self
            .memberships
            .get(membership_id)
            .map(|membership| membership.state)
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            })?;
        let transitions = stage.remaining(state);
        let cap = RoleCapability::subject_controller(actor_ref);
        for transition in &transitions {
            self.transition_membership(&cap, membership_id, *transition, "departure-reapplied")?;
        }
        Ok(!transitions.is_empty())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::register::test_support::*;

    fn actor() -> crate::domain::ActorRef {
        crate::domain::ActorRef::new("removals-list").unwrap()
    }

    /// A register with one active membership, and an older copy of it.
    fn register_and_copy() -> (RegisterHarness, IdentityRegister, MembershipId) {
        let mut harness = register();
        let membership = settled_person(&mut harness, "alice", APP_A, "user-1");
        let copy = harness.register.clone();
        (harness, copy, membership)
    }

    #[test]
    fn a_departure_is_applied_again_to_an_older_copy_up_to_its_stage() {
        for stage in [DepartureStage::Left, DepartureStage::Closed] {
            let (mut harness, mut older, membership) = register_and_copy();
            harness
                .register
                .leave_as(&subject("alice"), &application(APP_A))
                .unwrap();
            if stage == DepartureStage::Closed {
                harness.register.close_departure_as(&membership).unwrap();
            }
            let left: Vec<_> = harness
                .register
                .departures()
                .map(|(record, stage)| (record.membership_id.clone(), stage))
                .collect();
            assert_eq!(left, [(membership.clone(), stage)]);

            assert!(older.departure_is_missing(&membership, stage));
            assert!(
                older
                    .reapply_departure(test_bootstrap(), actor(), &membership, stage)
                    .unwrap()
            );
            assert_eq!(
                older.membership(&membership).unwrap().state,
                harness.register.membership(&membership).unwrap().state
            );
            assert!(older.live_bindings_of(&membership).is_empty());
            // Applying it once more changes nothing.
            assert!(!older.departure_is_missing(&membership, stage));
            let settled = older.clone();
            assert!(
                !older
                    .reapply_departure(test_bootstrap(), actor(), &membership, stage)
                    .unwrap()
            );
            assert!(older == settled);
        }
    }

    #[test]
    fn a_closed_departure_finishes_one_that_was_only_left() {
        let (_, mut older, membership) = register_and_copy();
        for stage in [DepartureStage::Left, DepartureStage::Closed] {
            assert!(
                older
                    .reapply_departure(test_bootstrap(), actor(), &membership, stage)
                    .unwrap()
            );
        }
        assert_eq!(
            older.membership(&membership).unwrap().state,
            MembershipState::Terminated
        );
    }

    #[test]
    fn a_retired_membership_id_is_not_issued_again() {
        let (mut harness, mut older, _) = register_and_copy();
        let departed = settled_person(&mut harness, "bob", APP_A, "user-2");
        assert!(older.would_reissue(&departed));
        older.retire_membership_id(&departed).unwrap();
        assert!(!older.would_reissue(&departed));
        harness.register = older;
        let next = settled_person(&mut harness, "bob", APP_A, "user-2");
        assert!(next > departed);
        // An id already behind the counter, or of another form, changes nothing.
        let settled = harness.register.clone();
        for id in [departed, MembershipId::new("imported-1").unwrap()] {
            harness.register.retire_membership_id(&id).unwrap();
        }
        assert!(harness.register == settled);
    }

    #[test]
    fn an_unknown_membership_is_refused() {
        let (_, mut older, _) = register_and_copy();
        assert!(matches!(
            older.reapply_departure(
                test_bootstrap(),
                actor(),
                &MembershipId::new("mem-000000009999").unwrap(),
                DepartureStage::Left
            ),
            Err(IdentityError::UnknownMembership { .. })
        ));
    }
}
