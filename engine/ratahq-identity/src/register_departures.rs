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
            MembershipState::Tombstoned
                if membership.tombstoned_from == Some(MembershipState::Terminated) =>
            {
                Some(Self::Closed)
            }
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
    /// Record the product event in the same commit as the subject action.
    pub fn mark_departure_notified(
        &mut self,
        _authority: &ConstitutionalBootstrap,
        id: &MembershipId,
    ) -> Result<(), IdentityError> {
        let d = self
            .memberships
            .get_mut(id)
            .and_then(|row| row.departure.as_mut())
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: id.to_string(),
            })?;
        d.notified = true;
        Ok(())
    }

    /// Reapply the original identity only to a departure this call begins.
    pub fn replay_listed_departure(
        &mut self,
        authority: &ConstitutionalBootstrap,
        actor: crate::domain::ActorRef,
        membership: &MembershipId,
        stage: DepartureStage,
        facts: (&str, Option<&BindingId>, bool),
    ) -> Result<bool, IdentityError> {
        self.replay_listed_departure_at(authority, actor, membership, stage, facts, None)
    }

    /// As [`Self::replay_listed_departure`], recording `now` as an upper bound on when the leave
    /// began so already-expired owner removals can never return.
    pub fn replay_listed_departure_at(
        &mut self,
        authority: &ConstitutionalBootstrap,
        actor: crate::domain::ActorRef,
        membership: &MembershipId,
        stage: DepartureStage,
        facts: (&str, Option<&BindingId>, bool),
        now: Option<u64>,
    ) -> Result<bool, IdentityError> {
        let begins = self
            .memberships
            .get(membership)
            .is_some_and(|m| next_membership_state(m.state, MembershipTransition::Leave).is_some());
        // A linked account is left from its person's RataHQ sign-in.
        let from_ratahq = facts
            .1
            .zip(self.memberships.get(membership))
            .is_some_and(|(id, left)| self.leaves_from_ratahq(id, left));
        let changed = self.reapply_departure(authority, actor, membership, stage)?;
        if begins
            && let Some(d) = self
                .memberships
                .get_mut(membership)
                .and_then(|row| row.departure.as_mut())
        {
            d.id = facts.0.to_owned();
            d.starter = facts
                .1
                .filter(|id| from_ratahq || d.bindings.get(*id) == Some(&BindingState::Active))
                .cloned();
            d.notified = facts.2;
            if let Some(at) = now {
                d.started_at = Some(at);
            }
        }
        if begins && let Some(at) = now {
            self.prune_expired_departure_passkeys(membership, at);
        }
        Ok(changed)
    }

    /// Every membership its person has left, in membership-id order, with the stage reached.
    pub fn departures(&self) -> impl Iterator<Item = (&MembershipRecord, DepartureStage)> {
        self.memberships
            .sorted_iter()
            .filter_map(|(_, membership)| {
                DepartureStage::of(membership).map(|stage| (membership, stage))
            })
    }

    /// The memberships that were this same relation of the person to the application before
    /// `membership_id` was: what it replaced after a merge or an earlier end, and what a merge
    /// added to it. A copy from an earlier time holds the relation under one of these.
    ///
    /// A merge that a split repaired joined two people, so the way through its successor leads
    /// on only to memberships of this membership's own person.
    pub fn earlier_memberships(&self, membership_id: &MembershipId) -> Vec<&MembershipRecord> {
        self.departure_origins(membership_id)
            .into_iter()
            .map(|(record, _)| record)
            .collect()
    }

    /// The merges a departure depends on to reach each earlier membership.
    pub fn departure_origins(
        &self,
        membership_id: &MembershipId,
    ) -> Vec<(&MembershipRecord, Vec<&MergeRecord>)> {
        let Some(person) = self
            .memberships
            .get(membership_id)
            .map(|membership| &membership.subject)
        else {
            return Vec::new();
        };
        let mut earlier = Vec::new();
        let mut visited = BTreeSet::from([membership_id.clone()]);
        let mut pending = vec![(membership_id.clone(), person, Vec::new())];
        while let Some((id, from_owner, path)) = pending.pop() {
            let mut origins = Vec::new();
            let mut mistaken = false;
            for merge in self
                .indexes
                .merges_of(&id)
                .filter_map(|case| self.merges.get(case))
            {
                let mut merged_into = merge
                    .memberships
                    .iter()
                    .filter(|entry| indexes::merge_target(&entry.outcome) == Some(&id));
                if merge.split_repaired_by.is_none() {
                    origins
                        .extend(merged_into.map(|entry| (&entry.origin_membership, Some(merge))));
                } else {
                    mistaken |= merged_into.any(|entry| {
                        matches!(
                            entry.outcome,
                            MergeMembershipOutcome::SupersededWithSuccessor { .. }
                        )
                    });
                }
            }
            let predecessor = self
                .memberships
                .get(&id)
                .and_then(|membership| membership.predecessor.as_ref())
                .and_then(|id| self.memberships.get(id))
                .filter(|before| !mistaken || &before.subject == from_owner)
                .map(|before| &before.membership_id);
            // The predecessor of a merge successor is also in the manifest. Visit
            // the manifest first so the plain predecessor cannot bypass its condition.
            for (origin, via) in origins.into_iter().chain(predecessor.map(|id| (id, None))) {
                if visited.insert(origin.clone())
                    && let Some(membership) = self.memberships.get(origin)
                {
                    let mut through = path.clone();
                    through.extend(via);
                    earlier.push((membership, through.clone()));
                    // A repaired successor may have belonged to the wrong person.
                    // Follow the owner of the relation entering that successor.
                    let owner = self
                        .memberships
                        .get(&id)
                        .map_or(from_owner, |record| &record.subject);
                    pending.push((origin.clone(), owner, through));
                }
            }
        }
        earlier
    }

    /// Merges for which adjudicators have not yet assigned the relations again.
    pub fn standing_merges(&self) -> impl Iterator<Item = &MergeRecord> {
        self.merges
            .sorted_iter()
            .map(|(_, merge)| merge)
            .filter(|merge| merge.split_repaired_by.is_none())
    }

    /// Repairs retained even after the corresponding journal entries expire.
    pub fn repaired_merges(&self) -> impl Iterator<Item = &MergeRecord> {
        self.merges
            .sorted_iter()
            .map(|(_, merge)| merge)
            .filter(|merge| merge.split_repaired_by.is_some())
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
            .is_some_and(|membership| {
                !stage.remaining(membership.state).is_empty()
                    || (DepartureStage::of(membership).is_some()
                        && self.has_departing_passkeys(membership))
            })
    }

    /// Apply the departure of `membership_id` again, up to `stage`. Answers whether anything
    /// changed: an already recorded departure may still need its passkeys erased.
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
        let membership = self.memberships.get(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        let transitions = stage.remaining(membership.state);
        let cap = RoleCapability::subject_controller(actor_ref);
        if transitions.is_empty() && self.departure_is_missing(membership_id, stage) {
            let subject = membership.subject.clone();
            let leaving = membership.state == MembershipState::Leaving;
            self.require_sequence_headroom(1)?;
            let ended = self.end_passkeys(
                &cap,
                &subject,
                passkeys::PasskeyEnd::Departure("departure-reapplied"),
            )?;
            if leaving
                && let Some(departure) = self
                    .memberships
                    .get_mut(membership_id)
                    .and_then(|row| row.departure.as_mut())
            {
                for (owner, set) in ended {
                    departure.ended_passkeys.entry(owner).or_insert(set);
                }
            }
            return Ok(true);
        }
        for transition in &transitions {
            self.transition_membership(&cap, membership_id, *transition, "departure-reapplied")?;
            if *transition == MembershipTransition::Leave
                && let Some(record) = self.memberships.get_mut(membership_id)
            {
                record.departure_replayed = true;
            }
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
    fn tombstones_preserve_the_difference_between_merging_and_leaving() {
        let (mut harness, alice, _, duplicate) = merge_fixture();
        merge(&mut harness, BTreeSet::new());
        harness
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        harness.close_departure_as(&alice).unwrap();
        for membership in [&duplicate, &alice] {
            harness
                .transition_membership(
                    &adjudicator(),
                    membership,
                    MembershipTransition::Tombstone,
                    "retention",
                )
                .unwrap();
        }
        let restored = rows_roundtrip(&harness);
        let departures: Vec<_> = restored
            .departures()
            .map(|(record, stage)| (&record.membership_id, stage))
            .collect();
        assert_eq!(departures, [(&alice, DepartureStage::Closed)]);
    }

    #[test]
    fn a_merge_keeps_the_way_back_to_the_memberships_it_replaced() {
        let earlier = |harness: &RegisterHarness, membership: &MembershipId| {
            let mut ids: Vec<_> = harness
                .register
                .earlier_memberships(membership)
                .into_iter()
                .map(|membership| membership.membership_id.clone())
                .collect();
            ids.sort();
            ids
        };
        let split = |harness: &mut RegisterHarness, record: &MergeRecord| {
            let assignments = record
                .memberships
                .iter()
                .map(|entry| {
                    let subject = entry.origin_subject.clone();
                    let assignment = match entry.outcome {
                        MergeMembershipOutcome::RemainedCurrent => {
                            SplitAssignment::RemainsWith { subject }
                        }
                        _ => SplitAssignment::AssignTo { subject },
                    };
                    (entry.origin_membership.clone(), assignment)
                })
                .collect();
            harness
                .split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-split"),
                        merge_case: case("case-merge"),
                        assignments,
                    },
                )
                .unwrap();
        };
        let held = |harness: &RegisterHarness, who: &str| {
            harness
                .pair_reserving_membership(&subject(who), &application(APP_B))
                .unwrap()
                .membership_id
                .clone()
        };

        // Merged into a membership the continuing person already had.
        let (mut harness, alice_a, alice_b, alias_b) = merge_fixture();
        assert!(earlier(&harness, &alice_b).is_empty());
        let record = merge(&mut harness, BTreeSet::new());
        assert_eq!(earlier(&harness, &alice_b), std::slice::from_ref(&alias_b));
        assert!(earlier(&harness, &alice_a).is_empty());
        split(&mut harness, &record);
        assert!(earlier(&harness, &alice_b).is_empty());
        assert_eq!(earlier(&harness, &held(&harness, "alias")), [alias_b]);

        // Merged into a new successor.
        let mut harness = register();
        settled_person(&mut harness, "alice", APP_A, "user-1");
        let alias_b = settled_person(&mut harness, "alias", APP_B, "user-2b");
        harness
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let record = merge(&mut harness, BTreeSet::new());
        let successor = held(&harness, "alice");
        assert_eq!(
            earlier(&harness, &successor),
            std::slice::from_ref(&alias_b)
        );
        // After the repair each person has a way back to their own memberships only. Both had
        // the successor: one by mistake, the other as the continuation of the relation.
        split(&mut harness, &record);
        assert_eq!(
            earlier(&harness, &held(&harness, "alias")),
            [alias_b.clone(), successor.clone()]
        );
        let (joined, _) = harness.join_existing("alice", APP_B, "alice-own").unwrap();
        assert_eq!(earlier(&harness, &joined), [successor]);

        // A later correct merge changes the final owner, but not the owner
        // whose relation continued through the repaired successor.
        let current = settled_person(&mut harness, "continuing", APP_B, "another-account");
        harness
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("later-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "review",
            )
            .unwrap();
        harness
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case("later-merge"),
                    continuing: subject("continuing"),
                    duplicate: subject("alias"),
                    rebind: BTreeSet::new(),
                },
            )
            .unwrap();
        harness
            .leave_as(&subject("continuing"), &application(APP_B))
            .unwrap();
        harness.register = rows_roundtrip(&harness);
        assert!(earlier(&harness, &current).contains(&alias_b));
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
