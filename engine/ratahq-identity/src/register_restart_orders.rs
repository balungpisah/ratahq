//! A backup from any earlier point of a generated order must always start again. This keeps the
//! entries that the service lists and settles them on the copy in the order in which
//! `ratahq-service` does (`persistence/removals.rs`).

use super::*;
use crate::{
    ClosedPerson, DepartureStage,
    account_return::AccessClosure,
    membership::{Linker, ListedLink, RemovedSignInState, SignInChecks},
};

/// A membership that was one of another before a merge, and the merges on the way.
type Origin = (MembershipId, BTreeSet<ResolutionCaseId>);

/// Whom an entry names for each membership in it. The service writes keyed values of them.
type People = BTreeMap<MembershipId, BTreeSet<SubjectId>>;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Left {
    leave: String,
    stage: DepartureStage,
    membership: MembershipId,
    starter: Option<BindingId>,
    notified: bool,
    earlier: Vec<Origin>,
    after_splits: BTreeSet<ResolutionCaseId>,
    people: People,
}

/// One link, or one unlink where nobody is named who linked it.
#[derive(Clone, Debug)]
struct Turn {
    membership: MembershipId,
    turn: u64,
    linked_by: Option<Linker>,
    kept_closed: SignInChecks,
    earlier: Vec<Origin>,
    people: People,
}

/// One sign-in that its person removed.
#[derive(Clone, Debug)]
struct TakenOff {
    id: String,
    membership: MembershipId,
    check: String,
    last: bool,
    earlier: Vec<Origin>,
    people: People,
}

/// What a start repeated of the links and unlinks that the copy lacked.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Repeated {
    pub(super) links: usize,
    pub(super) unlinks: usize,
    /// Removed sign-ins that it closed.
    pub(super) sign_ins: usize,
    /// Whether it closed any access or stopped a return.
    pub(super) closed: bool,
}

/// What the list says about returns and closed access.
#[derive(Clone, Default)]
pub(super) struct Closings {
    closed: BTreeMap<SubjectId, BTreeMap<String, AccessClosure>>,
    pub(super) over: BTreeSet<ReturnId>,
    /// The leaves that returns cancelled.
    leaves: BTreeSet<String>,
    undone: BTreeSet<String>,
}

impl Closings {
    fn follow(&mut self, register: &IdentityRegister) {
        for closed in register.all_closed() {
            let known = self.closed.entry(closed.subject).or_default();
            known.extend(closed.closures);
        }
        self.over.extend(register.all_returns_over());
        self.leaves.extend(
            register
                .persons
                .sorted_iter()
                .filter_map(|(_, person)| person.closed_access())
                .flat_map(|closed| closed.cancelled_leaves().keys().cloned()),
        );
        self.undone.extend(
            register
                .repaired_merges()
                .map(|merge| merge.merge_id.clone()),
        );
    }

    /// What `register` does not know, by whoever holds the access there.
    pub(super) fn open_in(&self, register: &IdentityRegister) -> Vec<ClosedPerson> {
        let mut open = BTreeMap::<SubjectId, BTreeMap<_, _>>::new();
        for (subject, closures) in &self.closed {
            let listed = ClosedPerson {
                subject: subject.clone(),
                closures: closures.clone(),
            };
            if let Some(due) =
                register.closing_due(&listed, |merge| self.undone.contains(&merge.merge_id))
                && !due.closures.is_empty()
            {
                open.entry(due.subject).or_default().extend(due.closures);
            }
        }
        open.into_iter()
            .map(|(subject, closures)| ClosedPerson { subject, closures })
            .collect()
    }

    /// Whether anything had to change.
    pub(super) fn settle(
        &self,
        register: &mut IdentityRegister,
        now: u64,
    ) -> Result<bool, IdentityError> {
        let mut changed = false;
        for closed in self.open_in(register) {
            assert!(register.close_listed_access(&policy(), &closed, &self.over, now)?);
            register.check_start_rules()?;
            changed = true;
        }
        for id in &self.over {
            changed |= register.stop_listed_return(&policy(), id, now)?;
            register.check_start_rules()?;
        }
        Ok(changed)
    }
}

/// What the removals list says. Entries are only ever added.
#[derive(Clone, Default)]
pub(super) struct Listed {
    /// By merge, the leaves its split cancelled, and those it kept.
    splits: BTreeMap<ResolutionCaseId, (BTreeSet<String>, BTreeSet<String>)>,
    departures: BTreeSet<Left>,
    /// In the order in which they were listed.
    links: Vec<Turn>,
    /// Also in that order, and which of them came to their account again.
    sign_ins: Vec<TakenOff>,
    back: BTreeSet<String>,
    pub(super) closings: Closings,
}

fn earlier(register: &IdentityRegister, membership: &MembershipId) -> Vec<Origin> {
    register
        .departure_origins(membership)
        .into_iter()
        .map(|(row, through)| {
            let through = through.into_iter().map(|merge| merge.case.clone());
            (row.membership_id.clone(), through.collect())
        })
        .collect()
}

fn people(register: &IdentityRegister, membership: &MembershipId, earlier: &[Origin]) -> People {
    std::iter::once(membership)
        .chain(earlier.iter().map(|(id, _)| id))
        .filter_map(|id| register.membership(id))
        .map(|row| (row.membership_id.clone(), row.subjects().cloned().collect()))
        .collect()
}

/// The service refuses to start where a row and its entry have nobody in common.
fn names_same_person(copy: &IdentityRegister, id: &MembershipId, people: &People) {
    let row = copy.membership(id).unwrap();
    assert!(
        row.subjects().any(|who| people[id].contains(who)),
        "{id:?} is another person's in the list: {people:?}, here {:?}",
        row.subjects().collect::<Vec<_>>()
    );
}

impl Listed {
    /// List what `register` ended and the list lacks, as right after a commit.
    pub(super) fn follow(&mut self, register: &IdentityRegister) {
        self.closings.follow(register);
        for (case, merge) in register.merges.sorted_iter() {
            if merge.split_repaired_by.is_some() || merge.added_access_ended {
                let (cancelled, kept) = self.splits.entry(case.clone()).or_default();
                cancelled.extend(merge.cancelled_leaves.keys().cloned());
                kept.extend(merge.kept_leaves.iter().cloned());
            }
        }
        for (row, stage) in register.departures() {
            let after = register.splits_clear_of(row, &BTreeMap::new());
            let leave = row.departure_id().unwrap().to_owned();
            let earlier = earlier(register, &row.membership_id);
            // The entry of a leave is written once and keeps whom it named then.
            let written = self.departures.iter().find(|left| {
                (&left.leave, left.stage, &left.membership) == (&leave, stage, &row.membership_id)
            });
            let mut people = people(register, &row.membership_id, &earlier);
            if let Some(written) = written {
                people.extend(written.people.clone());
            }
            self.departures.insert(Left {
                leave,
                stage,
                membership: row.membership_id.clone(),
                starter: row.departure_starter().cloned(),
                notified: row.departure_notified(),
                earlier,
                people,
                after_splits: after.into_iter().map(|merge| merge.case.clone()).collect(),
            });
        }
        for row in register.linked_memberships() {
            let id = &row.membership_id;
            let turn = row.link_turn();
            if !self
                .links
                .iter()
                .any(|known| &known.membership == id && known.turn == turn)
            {
                let earlier = earlier(register, id);
                self.links.push(Turn {
                    people: people(register, id, &earlier),
                    membership: id.clone(),
                    turn,
                    linked_by: (!row.unlinked_by_person()).then(|| register.linker_of(row)),
                    kept_closed: row.kept_closed().clone(),
                    earlier,
                });
            }
        }
        let mut removed = Vec::new();
        for row in register.with_removed_sign_ins() {
            for (id, sign_in) in row.removed_sign_ins() {
                if sign_in.state == RemovedSignInState::Back {
                    self.back.insert(id.clone());
                }
                if sign_in.account == row.membership_id
                    && !self.sign_ins.iter().any(|known| &known.id == id)
                {
                    let earlier = earlier(register, &row.membership_id);
                    let entry = TakenOff {
                        id: id.clone(),
                        membership: row.membership_id.clone(),
                        check: sign_in.check.clone(),
                        last: sign_in.last,
                        people: people(register, &row.membership_id, &earlier),
                        earlier,
                    };
                    removed.push((sign_in.order, entry));
                }
            }
        }
        removed.sort_by_key(|(order, _)| *order);
        self.sign_ins
            .extend(removed.into_iter().map(|(_, entry)| entry));
    }

    /// The same list, had nobody written down which sign-ins were removed.
    pub(super) fn without_sign_ins(&self) -> Self {
        Self {
            sign_ins: Vec::new(),
            back: BTreeSet::new(),
            ..self.clone()
        }
    }

    /// The memberships that were `membership` before, in `register`, for the same person.
    pub(super) fn own_before(
        &self,
        register: &IdentityRegister,
        membership: &MembershipId,
    ) -> BTreeSet<MembershipId> {
        let earlier = earlier(register, membership);
        let own = self.applicable(membership, &earlier);
        own.into_iter().cloned().collect()
    }

    /// `membership` and those it was before, without what only an undone merge made one of them.
    fn applicable<'a>(
        &self,
        membership: &'a MembershipId,
        earlier: &'a [Origin],
    ) -> Vec<&'a MembershipId> {
        let own = earlier
            .iter()
            .filter(|(_, through)| !through.iter().any(|case| self.splits.contains_key(case)))
            .map(|(id, _)| id);
        std::iter::once(membership).chain(own).collect()
    }

    /// Start `copy` with this list at `now`. Answers what it repeated.
    pub(super) fn start(
        &self,
        copy: &IdentityRegister,
        now: u64,
    ) -> Result<(IdentityRegister, Repeated), IdentityError> {
        let (mut copy, mut repeated) = self.start_open(copy, now)?;
        // Only now: a leave that is open or cancelled again must not bring a sign-in back.
        repeated.closed = self.closings.settle(&mut copy, now)?;
        Ok((load_rows(&copy, stored_rows(&copy))?, repeated))
    }

    /// As [`Self::start`], up to what the list says about returns and closed access.
    pub(super) fn start_open(
        &self,
        copy: &IdentityRegister,
        now: u64,
    ) -> Result<(IdentityRegister, Repeated), IdentityError> {
        let mut copy = rows_roundtrip(copy);
        let own_closed = copy
            .departures()
            .filter(|(_, stage)| *stage == DepartureStage::Closed)
            .filter_map(|(row, _)| row.departure_id().map(str::to_owned));
        let listed_closed = self
            .departures
            .iter()
            .filter(|left| left.stage == DepartureStage::Closed)
            .map(|left| left.leave.clone());
        let closed: BTreeSet<_> = own_closed.chain(listed_closed).collect();
        let cancelled: BTreeSet<_> = self
            .splits
            .values()
            .flat_map(|(cancelled, _)| cancelled)
            .chain(&self.closings.leaves)
            .filter(|leave| !closed.contains(*leave))
            .cloned()
            .collect();

        let mut notices = BTreeMap::new();
        let mut departures = BTreeMap::<MembershipId, (DepartureStage, &Left)>::new();
        for left in &self.departures {
            if cancelled.contains(&left.leave) {
                if copy.membership(&left.membership).is_some() {
                    let row = BTreeMap::from([(left.membership.clone(), left.notified)]);
                    notices.insert(left.leave.clone(), row);
                }
                continue;
            }
            for id in self.applicable(&left.membership, &left.earlier) {
                if copy.membership(id).is_some() {
                    names_same_person(&copy, id, &left.people);
                    let known = departures.entry(id.clone()).or_insert((left.stage, left));
                    if left.stage > known.0 {
                        *known = (left.stage, left);
                    }
                }
            }
        }
        let mut links = BTreeMap::new();
        for (at, entry) in self.links.iter().enumerate() {
            let line = at as u64 + 1;
            let known = copy
                .membership(&entry.membership)
                .is_some_and(|held| held.link_turn() >= entry.turn);
            for id in self.applicable(&entry.membership, &entry.earlier) {
                if copy.membership(id).is_some() {
                    names_same_person(&copy, id, &entry.people);
                    if known {
                        continue;
                    }
                    let earlier: Option<ListedLink> = links.remove(id);
                    let before = earlier.as_ref().map_or(0, |last| last.turn);
                    let mut kept_closed = earlier.map_or_else(BTreeMap::new, |e| e.kept_closed);
                    for (account, closed) in entry.kept_closed.clone() {
                        kept_closed.entry(account).or_default().extend(closed);
                    }
                    let last = ListedLink {
                        line,
                        turn: entry.turn.max(before),
                        linked_by: entry.linked_by.clone(),
                        kept_closed,
                    };
                    links.insert(id.clone(), last);
                }
            }
        }

        let pending: Vec<_> = copy
            .standing_merges()
            .filter_map(|merge| {
                let (ended, kept) = self.splits.get(&merge.case)?;
                let mut own = kept.clone();
                own.extend(
                    self.departures
                        .iter()
                        .filter(|left| left.after_splits.contains(&merge.case))
                        .map(|left| left.leave.clone()),
                );
                let leaves = ListedLeaves {
                    closed: closed.clone(),
                    cancelled: ended
                        .iter()
                        .filter(|leave| !merge.cancelled_leaves.contains_key(*leave))
                        .filter_map(|leave| Some((leave.clone(), notices.get(leave)?.clone())))
                        .collect(),
                    own,
                };
                (!merge.added_access_ended || !leaves.cancelled.is_empty())
                    .then(|| (merge.case.clone(), leaves))
            })
            .collect();
        for (case, leaves) in &pending {
            copy.settle_listed_split(&policy(), case, now, &BTreeMap::new(), leaves)?;
        }
        copy.cancel_listed_leaves(&policy(), &cancelled, now)?;
        copy.apply_listed_links(&policy(), &links)?;
        copy.check_start_rules()?;
        let mut repeated = Repeated::default();
        let taken_off: Vec<_> = self
            .sign_ins
            .iter()
            .map(|entry| {
                let named = self
                    .applicable(&entry.membership, &entry.earlier)
                    .into_iter();
                let named: BTreeSet<_> = named.cloned().collect();
                let here = named.iter().filter(|id| copy.membership(id).is_some());
                let memberships: BTreeSet<_> = here.cloned().collect();
                for id in &memberships {
                    names_same_person(&copy, id, &entry.people);
                }
                ListedSignIn {
                    id: entry.id.clone(),
                    memberships,
                    named,
                    account: entry.membership.clone(),
                    check: entry.check.clone(),
                    last: entry.last,
                    back: self.back.contains(&entry.id),
                }
            })
            .collect();
        // In small parts, which the next start would finish.
        loop {
            let applied = copy.apply_listed_sign_ins(&policy(), &taken_off, 2)?;
            copy.check_start_rules()?;
            repeated.sign_ins += applied.closed;
            if applied.entries == 0 {
                break;
            }
        }

        // The service commits these in parts, so each one alone leaves rows that load.
        for (id, (stage, left)) in &departures {
            if copy.departure_is_missing(id, *stage) {
                copy.replay_listed_departure_at(
                    test_bootstrap(),
                    ActorRef::new("removals-list").unwrap(),
                    id,
                    *stage,
                    (&left.leave, left.starter.as_ref(), left.notified),
                    Some(now),
                )?;
                copy.check_start_rules()?;
            }
        }
        let loaded = load_rows(&copy, stored_rows(&copy))?;
        for (id, last) in &links {
            let row = loaded.membership(id).unwrap();
            let works =
                |row: &BindingRecord| row.state == BindingState::Active && !is_account_name(row);
            // An unlink that has to wait for a repeated split leaves nobody a way in.
            let closed = row.sign_in_ended_by_link() && !loaded.provider_bindings_of(id).any(works);
            if last.linked_by.is_some() {
                repeated.links += 1;
                assert!(closed, "{id:?} is linked and its product still opens it");
            } else {
                repeated.unlinks += 1;
                assert!(
                    row.claimed.is_none() || row.link.unlink_listed,
                    "{id:?} was unlinked and is linked again"
                );
            }
        }
        Ok((loaded, repeated))
    }
}
