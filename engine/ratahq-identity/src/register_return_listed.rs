//! What the removals list needs of the returns, and gives back to an older copy of the register.
//!
//! The list outlives a restored backup. It names every return that is over and every person
//! whose access was closed, by a recorded compromise or by a completed return. A copy from before
//! has neither, so the owning service brings both back into it before it answers anybody.
//!
//! Each closing has a random id, and a person keeps every id that was applied to them. Nothing
//! else tells whether a copy knows of it: after two restores there are two lines of the register,
//! and no count of one says anything about the other.

use super::*;
use crate::{
    account_return::{AccessClosure, OpenReturn, RecorderCheck, ReturnStopper},
    domain::{ActorRef, ReturnId},
    recovery::RecoveryBasis,
};

/// Closings of one person's access, by their ids.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClosedPerson {
    pub subject: SubjectId,
    pub closures: BTreeMap<String, AccessClosure>,
}

impl IdentityRegister {
    /// The person an open return is about.
    pub fn open_return_by_id(&self, return_id: &ReturnId) -> Option<(&SubjectId, &OpenReturn)> {
        self.recovery_attempts
            .sorted_iter()
            .find_map(|(subject, attempt)| match &attempt.basis {
                RecoveryBasis::Return(open) if &open.return_id == return_id => {
                    Some((subject, open))
                }
                _ => None,
            })
    }

    /// The person for whom a return was approved under this id, whatever became of it.
    pub fn person_of_return(&self, return_id: &ReturnId) -> Option<&SubjectId> {
        self.persons
            .sorted_iter()
            .find(|(_, person)| person.returns.contains(return_id))
            .map(|(subject, _)| subject)
    }

    /// Every return of this person that is over: stopped, ended by a compromise, or completed.
    /// None of these ids is approved or completed again.
    pub fn returns_over(&self, subject: &SubjectId) -> Vec<ReturnId> {
        let open = self.open_return(subject).map(|open| &open.return_id);
        self.persons
            .get(subject)
            .into_iter()
            .flat_map(|person| &person.returns)
            .filter(|id| Some(*id) != open)
            .cloned()
            .collect()
    }

    /// Every person, whatever became of them.
    pub fn subjects(&self) -> impl Iterator<Item = &SubjectId> {
        self.persons.sorted_iter().map(|(subject, _)| subject)
    }

    /// The closures of this person and of everybody merged into them. An older copy can still
    /// have them apart, each with sign-ins of their own.
    pub fn closed_with(&self, subject: &SubjectId) -> Vec<ClosedPerson> {
        self.closed_together(subject)
            .into_iter()
            .filter_map(|held| self.persons.get(held))
            .filter(|person| !person.closures.is_empty())
            .map(|person| ClosedPerson {
                subject: person.subject.clone(),
                closures: person.closures.clone(),
            })
            .collect()
    }

    /// The person and everybody merged into them, without the merges that the removals list says
    /// are undone: those are two people again, though the split must still be repeated.
    fn closed_together<'a>(&'a self, subject: &'a SubjectId) -> BTreeSet<&'a SubjectId> {
        self.merged_people_by(subject, |merge| !merge.added_access_ended)
    }

    /// Name the closing of access that was just applied to this person. It counts for everybody
    /// merged into them too.
    pub(super) fn record_closure(
        &mut self,
        subject: &SubjectId,
        for_good: bool,
    ) -> Result<(), IdentityError> {
        let id = hex::encode(random_id("access-closure")?);
        let recorders = self
            .persons
            .get(subject)
            .into_iter()
            .flat_map(|person| {
                person
                    .compromise_recorders
                    .iter()
                    .map(|recorder| RecorderCheck::of(&self.handle_key, &id, recorder))
                    .chain(person.listed_recorders.iter().cloned())
            })
            .collect();
        let closure = AccessClosure {
            for_good,
            recorders,
        };
        self.keep_closures(subject, &BTreeMap::from([(id, closure)]))
    }

    fn keep_closures(
        &mut self,
        subject: &SubjectId,
        closures: &BTreeMap<String, AccessClosure>,
    ) -> Result<(), IdentityError> {
        let people: Vec<SubjectId> = self.closed_together(subject).into_iter().cloned().collect();
        for held in people {
            self.person_mut(&held)?.closures.extend(
                closures
                    .iter()
                    .map(|(id, closure)| (id.clone(), closure.clone())),
            );
        }
        Ok(())
    }

    /// Whether this adjudicator recorded, in another copy, a compromise the list brought back.
    pub(super) fn is_listed_recorder(&self, subject: &SubjectId, adjudicator: &ActorRef) -> bool {
        self.persons.get(subject).is_some_and(|person| {
            person
                .listed_recorders
                .iter()
                .any(|listed| listed.is_of(&self.handle_key, adjudicator))
        })
    }

    /// Whose access has to be closed in this copy for the listed closures of a person, and by
    /// which of them: theirs, or that of whoever they are merged into here. A closure that
    /// anybody between them already has was applied before; whoever took them in later was never
    /// closed. `None` where nobody has the access any more, and where one of these merges is
    /// `undone`: the split that the list has must be repeated first, and closes them.
    pub fn closing_due(
        &self,
        listed: &ClosedPerson,
        undone: impl Fn(&MergeRecord) -> bool,
    ) -> Option<ClosedPerson> {
        let mut person = self.persons.get(&listed.subject)?;
        let mut closures = listed.closures.clone();
        closures.retain(|id, _| !person.closures.contains_key(id));
        while let PersonDisposition::Superseded { continuing } = &person.disposition {
            if self
                .standing_merges()
                .any(|merge| merge.duplicate == person.subject && undone(merge))
            {
                return None;
            }
            person = self.persons.get(continuing)?;
            closures.retain(|id, _| !person.closures.contains_key(id));
        }
        person.admits_relation().then(|| ClosedPerson {
            subject: person.subject.clone(),
            closures,
        })
    }

    /// Close the access that the removals list says was closed, by every closure this copy does
    /// not know. The person is compromised afterwards. Whoever recorded a compromise that is
    /// among them is excluded here too, and the list itself excludes nobody. The person needs a
    /// new return, or a recovery where only a compromise was listed.
    ///
    /// A return in `over` that this copy has open is stopped as such first, so that the pause
    /// after it holds; unless a completed return closed the access, which needs none. Answers
    /// whether there was anything this copy did not know.
    pub fn close_listed_access(
        &mut self,
        cap: &RoleCapability,
        closed: &ClosedPerson,
        over: &BTreeSet<ReturnId>,
        now: u64,
    ) -> Result<bool, IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::ConstitutionalPolicyAuthority],
            "close-listed-access",
        )?;
        let subject = &closed.subject;
        let Some(person) = self
            .persons
            .get(subject)
            .filter(|person| person.admits_relation())
        else {
            return Ok(false);
        };
        let new: BTreeMap<_, _> = closed
            .closures
            .iter()
            .filter(|(id, _)| !person.closures.contains_key(*id))
            .map(|(id, closure)| (id.clone(), closure.clone()))
            .collect();
        if new.is_empty() {
            return Ok(false);
        }
        self.preflighted(|register| {
            register.transact(|working| {
                const REASON: &str = "listed-access-closed";
                if new.values().any(|closure| closure.for_good) {
                    working.end_all_access(cap, subject, REASON, REASON, now)?;
                } else if working
                    .open_return(subject)
                    .is_some_and(|open| over.contains(&open.return_id))
                {
                    working.stop_as_listed(cap, subject, now)?;
                }
                if working.person_mut(subject)?.control != ControlState::Compromised {
                    working.apply_record_compromise(cap, subject, REASON)?;
                }
                working
                    .person_mut(subject)?
                    .listed_recorders
                    .extend(new.values().flat_map(|closure| closure.recorders.clone()));
                working.keep_closures(subject, &new)
            })
        })?;
        Ok(true)
    }

    /// Stop a return the removals list says is over, where this copy still has it open. Answers
    /// whether it was.
    pub fn stop_listed_return(
        &mut self,
        cap: &RoleCapability,
        return_id: &ReturnId,
        now: u64,
    ) -> Result<bool, IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::ConstitutionalPolicyAuthority],
            "stop-listed-return",
        )?;
        let Some(subject) = self
            .open_return_by_id(return_id)
            .map(|(subject, _)| subject.clone())
        else {
            return Ok(false);
        };
        self.preflighted(|register| register.stop_as_listed(cap, &subject, now))?;
        Ok(true)
    }

    fn stop_as_listed(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.apply_stop_return(
            cap,
            subject,
            ReturnStopper::RemovalsList,
            "listed-return-over",
            false,
            now,
        )
    }
}

/// What the removals list gets when it is brought up to date.
#[cfg(test)]
impl IdentityRegister {
    pub(super) fn all_closed(&self) -> Vec<ClosedPerson> {
        self.persons
            .sorted_iter()
            .filter(|(_, person)| !person.closures.is_empty())
            .map(|(subject, person)| ClosedPerson {
                subject: subject.clone(),
                closures: person.closures.clone(),
            })
            .collect()
    }

    pub(super) fn all_returns_over(&self) -> Vec<ReturnId> {
        self.subjects()
            .flat_map(|subject| self.returns_over(subject))
            .collect()
    }
}
