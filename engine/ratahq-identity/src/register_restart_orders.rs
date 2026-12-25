//! A backup from any earlier point of a generated order must always start again. This keeps the
//! entries that the service lists and settles them on the copy in the order in which
//! `ratahq-service` does (`persistence/removals.rs`).

use super::*;
use crate::DepartureStage;

/// A membership that was one of another before a merge, and the merges on the way.
type Origin = (MembershipId, BTreeSet<ResolutionCaseId>);

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Left {
    leave: String,
    stage: DepartureStage,
    membership: MembershipId,
    starter: Option<BindingId>,
    notified: bool,
    earlier: Vec<Origin>,
    after_splits: BTreeSet<ResolutionCaseId>,
}

/// What the removals list says. Entries are only ever added.
#[derive(Clone, Default)]
pub(super) struct Listed {
    /// By merge, the leaves its split cancelled, and those it kept.
    splits: BTreeMap<ResolutionCaseId, (BTreeSet<String>, BTreeSet<String>)>,
    departures: BTreeSet<Left>,
    links: BTreeSet<(MembershipId, Vec<Origin>)>,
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

impl Listed {
    /// List what `register` ended and the list lacks, as right after a commit.
    pub(super) fn follow(&mut self, register: &IdentityRegister) {
        for (case, merge) in register.merges.sorted_iter() {
            if merge.split_repaired_by.is_some() || merge.added_access_ended {
                let (cancelled, kept) = self.splits.entry(case.clone()).or_default();
                cancelled.extend(merge.cancelled_leaves.keys().cloned());
                kept.extend(merge.kept_leaves.iter().cloned());
            }
        }
        for (row, stage) in register.departures() {
            let after = register.splits_clear_of(row, &BTreeMap::new());
            self.departures.insert(Left {
                leave: row.departure_id().unwrap().to_owned(),
                stage,
                membership: row.membership_id.clone(),
                starter: row.departure_starter().cloned(),
                notified: row.departure_notified(),
                earlier: earlier(register, &row.membership_id),
                after_splits: after.into_iter().map(|merge| merge.case.clone()).collect(),
            });
        }
        for row in register.linked_memberships() {
            let id = &row.membership_id;
            self.links.insert((id.clone(), earlier(register, id)));
        }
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

    /// Start `copy` with this list at `now`. Answers how many links it applied.
    pub(super) fn start(
        &self,
        copy: &IdentityRegister,
        now: u64,
    ) -> Result<(IdentityRegister, usize), IdentityError> {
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
                    let known = departures.entry(id.clone()).or_insert((left.stage, left));
                    if left.stage > known.0 {
                        *known = (left.stage, left);
                    }
                }
            }
        }
        let links: BTreeSet<_> = self
            .links
            .iter()
            .flat_map(|(id, earlier)| self.applicable(id, earlier))
            .filter(|id| {
                copy.membership(id)
                    .is_some_and(|held| !held.sign_in_ended_by_link())
            })
            .cloned()
            .collect();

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
        copy.end_listed_links(&policy(), &links)?;
        copy.check_start_rules()?;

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
        for id in &links {
            let row = loaded.membership(id).unwrap();
            let works =
                |row: &BindingRecord| row.state == BindingState::Active && !is_account_name(row);
            assert!(row.sign_in_ended_by_link() && !loaded.provider_bindings_of(id).any(works));
        }
        Ok((loaded, links.len()))
    }
}
