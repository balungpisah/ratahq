//! The sign-ins that people removed from an account. A copy of the register from before a removal
//! has the sign-in still: the list of removals names it, and the copy closes it again.
//!
//! What the person did last counts. Once the same sign-in comes to that account again, by whatever
//! command, its removal is over and no copy closes it any more. And nobody loses their only way in
//! for having once removed a sign-in: where the copy has no other one that works, because the
//! person added that one later, the removed one stays open. Another one that was removed too is no
//! such other one, so several can stay open: else the order in which the person removed them would
//! decide who gets in. The register keeps in mind that they should be closed, tells the person and
//! the adjudicators, and every start tries again.

use super::*;
use crate::membership::{RemovedSignIn, RemovedSignInState};

/// One removal from the list, for a copy that may lack it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListedSignIn {
    pub id: String,
    /// The memberships here that the entry names.
    pub memberships: BTreeSet<MembershipId>,
    /// Every membership that the entry names, also those that are not here.
    pub named: BTreeSet<MembershipId>,
    /// The account it was removed from, which is part of `check`.
    pub account: MembershipId,
    pub check: String,
    /// Whether its person knowingly left no sign-in that works.
    pub last: bool,
    /// Whether the sign-in came to the account again since.
    pub back: bool,
}

impl ListedSignIn {
    /// Whether both were removed from one account, or from an earlier and a later stage of it.
    /// Two accounts that a split made of one share only what they were before.
    fn same_account(&self, other: &Self) -> bool {
        self.account == other.account
            || self.named.contains(&other.account)
            || other.named.contains(&self.account)
    }

    /// Its removal, as the register that has the entry keeps it.
    fn removed(&self) -> RemovedSignIn {
        RemovedSignIn {
            account: self.account.clone(),
            check: self.check.clone(),
            last: self.last,
            order: 0,
            state: RemovedSignInState::Closed,
        }
    }
}

/// What [`IdentityRegister::apply_listed_sign_ins`] changed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ListedSignInsApplied {
    /// Entries that changed anything here.
    pub entries: usize,
    /// Sign-ins that were closed.
    pub closed: usize,
}

impl IdentityRegister {
    fn removed_check(&self, account: &MembershipId, key: &BindingKey) -> String {
        self.linker_check(account, "removed-sign-in", &key.canonical())
    }

    /// `account` and the memberships that were the same relation before it.
    pub(super) fn with_earlier(&self, account: &MembershipId) -> BTreeSet<MembershipId> {
        let earlier = self.earlier_memberships(account);
        earlier
            .into_iter()
            .map(|row| row.membership_id.clone())
            .chain([account.clone()])
            .collect()
    }

    /// The removals of the sign-in with `key` from `account`, with the row that has each.
    fn removals_of(
        &self,
        account: &MembershipId,
        key: &BindingKey,
    ) -> Vec<(MembershipId, String, RemovedSignInState)> {
        let mut found = Vec::new();
        for id in self.with_earlier(account) {
            let Some(row) = self.memberships.get(&id) else {
                continue;
            };
            for (removal, removed) in &row.removed_sign_ins {
                if removed.check == self.removed_check(&removed.account, key) {
                    found.push((id.clone(), removal.clone(), removed.state));
                }
            }
        }
        found
    }

    fn set_removal(&mut self, row: &MembershipId, removal: &str, state: RemovedSignInState) {
        if let Some(removed) = self
            .memberships
            .get_mut(row)
            .and_then(|row| row.removed_sign_ins.get_mut(removal))
        {
            removed.state = state;
        }
    }

    /// Whether `account` has a provider sign-in that a login can come through, apart from those
    /// that its person removed.
    fn another_works(&self, account: &MembershipId, removed: &BTreeSet<BindingId>) -> bool {
        let Some(held) = self.memberships.get(account) else {
            return false;
        };
        self.provider_bindings_of(account).any(|row| {
            row.state == BindingState::Active
                && !removed.contains(&row.binding_id)
                && matches!(&row.key, BindingKey::ExternalPrincipal(principal)
                    if self.route_yields(row, principal, held))
        })
    }

    /// Whether the account of `sign_in` has another provider sign-in that a login can come through.
    pub fn leaves_a_sign_in(&self, sign_in: &BindingRecord) -> bool {
        self.another_works(
            &sign_in.membership_id,
            &BTreeSet::from([sign_in.binding_id.clone()]),
        )
    }

    /// Its person removed `sign_in`, which is revoked already.
    pub(super) fn record_removed_sign_in(&mut self, sign_in: &BindingId, id: [u8; 32]) {
        let Some(sign_in) = self
            .bindings
            .get(sign_in)
            .filter(|row| matches!(row.key, BindingKey::ExternalPrincipal(_)))
            .cloned()
        else {
            return;
        };
        let account = &sign_in.membership_id;
        for (row, removal, state) in self.removals_of(account, &sign_in.key) {
            match state {
                // The new removal takes its place, and the list has both ends of the old one.
                RemovedSignInState::Back => {
                    if let Some(row) = self.memberships.get_mut(&row) {
                        row.removed_sign_ins.remove(&removal);
                    }
                }
                _ => self.set_removal(&row, &removal, RemovedSignInState::Closed),
            }
        }
        // As the person was told on their page.
        let last = !self.another_works(account, &BTreeSet::new());
        let removed = RemovedSignIn {
            account: account.clone(),
            check: self.removed_check(account, &sign_in.key),
            last,
            order: self.next_sequence,
            state: RemovedSignInState::Closed,
        };
        if let Some(row) = self.memberships.get_mut(account) {
            row.removed_sign_ins.insert(hex::encode(id), removed);
        }
    }

    /// A sign-in with `key` is about to come to `account`. If it was removed from there, that is
    /// over, unless this only moves or opens again one that should have been closed.
    pub(super) fn end_removals_of(
        &mut self,
        account: &MembershipId,
        key: &BindingKey,
        cause: BindingCause,
    ) {
        if !matches!(key, BindingKey::ExternalPrincipal(_)) {
            return;
        }
        let known = self.removals_of(account, key);
        if known.is_empty() {
            return;
        }
        let mut open: BTreeSet<_> = known
            .iter()
            .filter(|(_, _, state)| *state == RemovedSignInState::Open)
            .map(|(_, removal, _)| removal.clone())
            .collect();
        let state = match cause {
            // Nobody added it: the end of a leave or of a link opens what had worked before.
            BindingCause::LeaveCancelled | BindingCause::Unlinked => RemovedSignInState::Open,
            BindingCause::MergeRebind | BindingCause::SplitMove => {
                // Where it comes from it may be one that only stayed open.
                let from = self.indexes.bindings_with_key(&key.canonical()).max();
                let from = from.and_then(|id| self.bindings.get(id));
                if let Some(from) = from.map(|from| from.membership_id.clone()) {
                    let there = self.removals_of(&from, key).into_iter();
                    open.extend(
                        there
                            .filter(|(_, _, state)| *state == RemovedSignInState::Open)
                            .map(|(_, removal, _)| removal),
                    );
                }
                RemovedSignInState::Back
            }
            _ => {
                open.clear();
                RemovedSignInState::Back
            }
        };
        for (row, removal, before) in known {
            if before != RemovedSignInState::Back && !open.contains(&removal) {
                self.set_removal(&row, &removal, state);
            }
        }
    }

    /// `merge` made one account of two. A sign-in that was removed from one of them and opens the
    /// other opens both now, although nothing moved it.
    pub(super) fn end_removals_by_merge(&mut self, merge: &MergeRecord) {
        let joined: BTreeSet<_> = merge
            .memberships
            .iter()
            .filter_map(|entry| indexes::merge_target(&entry.outcome).cloned())
            .collect();
        for account in joined {
            let working: Vec<_> = self
                .provider_bindings_of(&account)
                .filter(|row| row.state == BindingState::Active)
                .map(|row| row.key.clone())
                .collect();
            for key in working {
                self.end_removals_of(&account, &key, BindingCause::MergeRebind);
            }
        }
    }

    /// The sign-in on the account of `row`, or on what became of it, that `removed` is about.
    fn still_open(&self, row: &MembershipRecord, removed: &RemovedSignIn) -> Option<BindingRecord> {
        let key = self
            .provider_bindings_of(&row.membership_id)
            .map(|held| &held.key)
            .find(|key| removed.check == self.removed_check(&removed.account, key))?;
        self.key_reservations
            .get(&key.canonical())
            .and_then(|id| self.bindings.get(id))
            .filter(|held| {
                self.with_earlier(&held.membership_id)
                    .contains(&row.membership_id)
            })
            .cloned()
    }

    /// The sign-ins here that `listed` says were removed and did not come back.
    fn still_open_of(&self, listed: &[ListedSignIn]) -> BTreeSet<BindingId> {
        let mut open = BTreeSet::new();
        for entry in listed.iter().filter(|entry| !entry.back) {
            for row in entry
                .memberships
                .iter()
                .filter_map(|id| self.memberships.get(id))
            {
                let known = row.removed_sign_ins.get(&entry.id).map(|known| known.state);
                if matches!(known, None | Some(RemovedSignInState::Open)) {
                    let held = self.still_open(row, &entry.removed());
                    open.extend(held.map(|held| held.binding_id));
                }
            }
        }
        open
    }

    /// Whether `sign_in` works although its person removed it: a copy that this register was
    /// restored from had no other one that works and was not removed.
    pub fn removed_and_open(&self, sign_in: &BindingRecord) -> bool {
        matches!(sign_in.key, BindingKey::ExternalPrincipal(_))
            && sign_in.state == BindingState::Active
            && self
                .removals_of(&sign_in.membership_id, &sign_in.key)
                .iter()
                .any(|(_, _, state)| *state == RemovedSignInState::Open)
    }

    /// How many sign-ins of `person` are open like that.
    pub fn removed_sign_ins_open_of(&self, person: &SubjectId) -> usize {
        self.memberships_of(person)
            .flat_map(|held| self.provider_bindings_of(&held.membership_id))
            .filter(|sign_in| self.removed_and_open(sign_in))
            .count()
    }

    /// Every sign-in for which [`Self::removed_and_open`].
    pub fn removed_sign_ins_open(&self) -> BTreeSet<BindingId> {
        let mut open = BTreeSet::new();
        for (_, row) in self.memberships.sorted_iter() {
            for removed in row.removed_sign_ins.values() {
                if removed.state == RemovedSignInState::Open
                    && let Some(held) = self.still_open(row, removed)
                    && held.state == BindingState::Active
                {
                    open.insert(held.binding_id);
                }
            }
        }
        open
    }

    /// Every account from which its person removed a sign-in, for the list of removals.
    pub fn with_removed_sign_ins(&self) -> impl Iterator<Item = &MembershipRecord> {
        self.memberships
            .sorted_iter()
            .map(|(_, row)| row)
            .filter(|row| !row.removed_sign_ins.is_empty())
    }

    /// Close on a copy the sign-ins whose removal it lacks. `listed` is every such entry of the
    /// list, in its order. One goes on working while the account has no other one that works and
    /// that is not listed itself, unless its person removed the last one knowingly, then or later.
    ///
    /// Stops once `most` entries changed anything, so that one commit can hold them. Call it
    /// until it changes nothing.
    pub fn apply_listed_sign_ins(
        &mut self,
        cap: &RoleCapability,
        listed: &[ListedSignIn],
        most: usize,
    ) -> Result<ListedSignInsApplied, IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::ConstitutionalPolicyAuthority],
            "listed-sign-in",
        )?;
        self.preflighted(|register| {
            register.transact(|working| {
                let mut applied = ListedSignInsApplied::default();
                let listed: Vec<_> = listed
                    .iter()
                    .map(|entry| ListedSignIn {
                        memberships: working.latest_named(entry),
                        named: working.own_stages(entry),
                        ..entry.clone()
                    })
                    .collect();
                // Known before the first one is closed, so their order decides nothing.
                let removed = working.still_open_of(&listed);
                // Those that this one or a later one says left the same account without any.
                let mut left_without: Vec<(&ListedSignIn, BTreeSet<MembershipId>)> = Vec::new();
                let knowingly: Vec<_> = listed
                    .iter()
                    .rev()
                    .map(|entry| {
                        if entry.last && !entry.back {
                            let earlier = entry.memberships.iter();
                            let earlier = earlier.flat_map(|id| working.with_earlier(id));
                            left_without.push((entry, earlier.collect()));
                        }
                        left_without.iter().any(|(last, were)| {
                            last.same_account(entry)
                                && entry.memberships.iter().any(|id| {
                                    were.contains(id)
                                        || !last.memberships.is_disjoint(&working.with_earlier(id))
                                })
                        })
                    })
                    .collect();
                for (entry, knowingly) in listed.iter().zip(knowingly.into_iter().rev()) {
                    if applied.entries == most {
                        break;
                    }
                    let (changed, closed) =
                        working.apply_listed_sign_in(cap, entry, knowingly, &removed)?;
                    applied.entries += usize::from(changed);
                    applied.closed += closed;
                }
                Ok(applied)
            })
        })
    }

    /// The accounts here that `entry` names, without what one of them was before. That may have
    /// become somebody else's account too: a split after a mistaken merge makes two of one. A
    /// former account that has the entry already keeps it.
    fn latest_named(&self, entry: &ListedSignIn) -> BTreeSet<MembershipId> {
        let here: Vec<_> = entry
            .memberships
            .iter()
            .filter_map(|id| self.memberships.get(id))
            .collect();
        let mut former = BTreeSet::new();
        if here.len() > 1 {
            for row in &here {
                let mut earlier = self.with_earlier(&row.membership_id);
                earlier.remove(&row.membership_id);
                former.extend(earlier);
            }
        }
        here.into_iter()
            .filter(|row| {
                row.removed_sign_ins.contains_key(&entry.id) || !former.contains(&row.membership_id)
            })
            .map(|row| row.membership_id.clone())
            .collect()
    }

    /// What `entry` names, without the account that a merge had opened for its person where the
    /// split gave them another one back. While the merge stood, two people used that, and it stayed
    /// with the other one.
    fn own_stages(&self, entry: &ListedSignIn) -> BTreeSet<MembershipId> {
        let mut own = entry.named.clone();
        for origin in &entry.named {
            let merges = self.indexes.merges_of(origin);
            let split = merges
                .filter_map(|case| self.merges.get(case))
                .filter(|merge| merge.added_access_ended || merge.split_repaired_by.is_some());
            for merged in split.flat_map(|merge| &merge.memberships) {
                if let MergeMembershipOutcome::SupersededWithSuccessor {
                    successor_membership,
                } = &merged.outcome
                    && &merged.origin_membership == origin
                {
                    let joint = self.made_of(successor_membership);
                    own.retain(|id| id == &entry.account || !joint.contains(id));
                }
            }
        }
        own
    }

    /// Whether anything changed, and how many sign-ins were closed.
    fn apply_listed_sign_in(
        &mut self,
        cap: &RoleCapability,
        entry: &ListedSignIn,
        knowingly: bool,
        others_removed: &BTreeSet<BindingId>,
    ) -> Result<(bool, usize), IdentityError> {
        let (mut changed, mut closed) = (false, 0);
        for id in &entry.memberships {
            let Some(row) = self.memberships.get(id) else {
                continue;
            };
            let known = row.removed_sign_ins.get(&entry.id).map(|known| known.state);
            let removed = entry.removed();
            let state = match known {
                Some(RemovedSignInState::Closed | RemovedSignInState::Open) if entry.back => {
                    RemovedSignInState::Back
                }
                Some(RemovedSignInState::Closed | RemovedSignInState::Back) => continue,
                None if entry.back => continue,
                Some(RemovedSignInState::Open) | None => match self.still_open(row, &removed) {
                    None => RemovedSignInState::Closed,
                    Some(held)
                        if knowingly || self.another_works(&held.membership_id, others_removed) =>
                    {
                        self.change_binding(
                            cap,
                            &held.binding_id,
                            BindingTransition::Revoke,
                            "listed-sign-in-removal",
                            None,
                        )?;
                        closed += 1;
                        RemovedSignInState::Closed
                    }
                    Some(_) => RemovedSignInState::Open,
                },
            };
            if known == Some(state) {
                continue;
            }
            changed = true;
            if known.is_some() {
                self.set_removal(id, &entry.id, state);
            } else if let Some(row) = self.memberships.get_mut(id) {
                let removed = RemovedSignIn { state, ..removed };
                row.removed_sign_ins.insert(entry.id.clone(), removed);
            }
        }
        Ok((changed, closed))
    }
}
