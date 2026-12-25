//! Derived lookups over the register's own records, so no command or read scans every
//! membership, binding or recovery-code set.
//!
//! Never serialised: restore rebuilds them from the records. Every indexed attribute (a
//! membership's handle, a binding's membership and key, a recovery code's lookup, a passkey's
//! credential id) is fixed once its record exists, except a membership's person, which a claim
//! changes. State transitions never touch an index; only the creation of a membership, binding
//! or merge, a claim, and the installation or removal of a recovery-code or passkey set do. Merge indexes retain immutable manifest references; reads consult
//! the manifest's current repair status.

use std::collections::BTreeSet;

use ratahq_engine::SubjectId;
use ratahq_state::{CowMap, Depth};

use crate::{
    domain::{BindingId, MembershipHandle, MembershipId, ResolutionCaseId},
    membership::{BindingRecord, MembershipRecord},
    passkey::PasskeySet,
    recovery::RecoveryCodeSet,
};

// The inner sets stay ordered: commands walk a person's memberships and a membership's
// bindings in id order, and that order decides the order their fence events are journalled.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct RegisterIndexes {
    membership_by_handle: CowMap<MembershipHandle, MembershipId>,
    memberships_of: CowMap<SubjectId, BTreeSet<MembershipId>>,
    bindings_of: CowMap<MembershipId, BTreeSet<BindingId>>,
    /// Canonical key -> every binding ever created for it, terminal ones included.
    bindings_by_key: CowMap<String, BTreeSet<BindingId>>,
    recovery_lookup: CowMap<String, MembershipId>,
    /// Passkey credential id -> its person.
    passkey_holder: CowMap<String, SubjectId>,
    merges_of: CowMap<MembershipId, BTreeSet<ResolutionCaseId>>,
    /// Past and current merges. Check the split state on the current record.
    merges_into: CowMap<SubjectId, BTreeSet<ResolutionCaseId>>,
    /// The declared person -> the memberships that somebody claimed from them.
    claimed_from: CowMap<SubjectId, BTreeSet<MembershipId>>,
}

impl Default for RegisterIndexes {
    fn default() -> Self {
        Self::with_depth(Depth::Three)
    }
}

impl RegisterIndexes {
    fn with_depth(depth: Depth) -> Self {
        Self {
            membership_by_handle: CowMap::with_depth(depth),
            memberships_of: CowMap::with_depth(depth),
            bindings_of: CowMap::with_depth(depth),
            bindings_by_key: CowMap::with_depth(depth),
            recovery_lookup: CowMap::with_depth(depth),
            passkey_holder: CowMap::with_depth(depth),
            merges_of: CowMap::with_depth(depth),
            merges_into: CowMap::with_depth(depth),
            claimed_from: CowMap::with_depth(depth),
        }
    }

    pub(super) fn rebuild<'a>(
        memberships: impl IntoIterator<Item = &'a MembershipRecord>,
        bindings: impl IntoIterator<Item = &'a BindingRecord>,
        recovery_codes: impl IntoIterator<Item = &'a RecoveryCodeSet>,
        passkeys: impl IntoIterator<Item = (&'a SubjectId, &'a PasskeySet)>,
        merges: impl IntoIterator<Item = &'a super::MergeRecord>,
    ) -> Self {
        Self::rebuild_at(
            Depth::Three,
            memberships,
            bindings,
            recovery_codes,
            passkeys,
            merges,
        )
    }

    fn rebuild_at<'a>(
        depth: Depth,
        memberships: impl IntoIterator<Item = &'a MembershipRecord>,
        bindings: impl IntoIterator<Item = &'a BindingRecord>,
        recovery_codes: impl IntoIterator<Item = &'a RecoveryCodeSet>,
        passkeys: impl IntoIterator<Item = (&'a SubjectId, &'a PasskeySet)>,
        merges: impl IntoIterator<Item = &'a super::MergeRecord>,
    ) -> Self {
        let mut indexes = Self::with_depth(depth);
        for membership in memberships {
            indexes.record_membership(membership);
        }
        for binding in bindings {
            indexes.record_binding(binding);
        }
        for set in recovery_codes {
            indexes.record_recovery_codes(set);
        }
        for (subject, set) in passkeys {
            indexes.record_passkeys(subject, set);
        }
        for merge in merges {
            indexes.record_merge(merge);
        }
        indexes.forget_touches();
        indexes
    }

    /// Indexes are derived, never written as rows: their touched keys are only dropped.
    pub(super) fn forget_touches(&mut self) {
        self.membership_by_handle.take_dirty();
        self.memberships_of.take_dirty();
        self.bindings_of.take_dirty();
        self.bindings_by_key.take_dirty();
        self.recovery_lookup.take_dirty();
        self.passkey_holder.take_dirty();
        self.merges_of.take_dirty();
        self.merges_into.take_dirty();
        self.claimed_from.take_dirty();
    }

    pub(super) fn record_merge(&mut self, merge: &super::MergeRecord) {
        self.merges_into
            .get_or_insert_with(merge.continuing.clone(), BTreeSet::new)
            .insert(merge.case.clone());
        for entry in &merge.memberships {
            for membership in [Some(&entry.origin_membership), merge_target(&entry.outcome)]
                .into_iter()
                .flatten()
            {
                self.merges_of
                    .get_or_insert_with(membership.clone(), BTreeSet::new)
                    .insert(merge.case.clone());
            }
        }
    }

    pub(super) fn merges_into(
        &self,
        continuing: &SubjectId,
    ) -> impl Iterator<Item = &ResolutionCaseId> {
        self.merges_into.get(continuing).into_iter().flatten()
    }

    pub(super) fn merges_of(
        &self,
        membership: &MembershipId,
    ) -> impl Iterator<Item = &ResolutionCaseId> {
        self.merges_of.get(membership).into_iter().flatten()
    }

    pub(super) fn record_membership(&mut self, membership: &MembershipRecord) {
        self.membership_by_handle
            .insert(membership.handle.clone(), membership.membership_id.clone());
        self.memberships_of
            .get_or_insert_with(membership.subject.clone(), BTreeSet::new)
            .insert(membership.membership_id.clone());
        if let Some(claim) = &membership.claimed {
            self.record_claim(&claim.declared_subject, &membership.membership_id);
        }
    }

    fn record_claim(&mut self, declared: &SubjectId, membership: &MembershipId) {
        self.claimed_from
            .get_or_insert_with(declared.clone(), BTreeSet::new)
            .insert(membership.clone());
    }

    pub(super) fn claimed_from(&self, declared: &SubjectId) -> impl Iterator<Item = &MembershipId> {
        self.claimed_from.get(declared).into_iter().flatten()
    }

    /// `subject` claims the membership from its recorded person.
    pub(super) fn move_membership(&mut self, membership: &MembershipRecord, subject: &SubjectId) {
        self.change_holder(membership, subject);
        self.record_claim(&membership.subject, &membership.membership_id);
    }

    /// The membership goes back from whoever claimed it to `subject`.
    pub(super) fn give_back_membership(
        &mut self,
        membership: &MembershipRecord,
        subject: &SubjectId,
    ) {
        self.change_holder(membership, subject);
        if let Some(claim) = &membership.claimed
            && let Some(claimed) = self.claimed_from.get_mut(&claim.declared_subject)
        {
            claimed.remove(&membership.membership_id);
            if claimed.is_empty() {
                self.claimed_from.remove(&claim.declared_subject);
            }
        }
    }

    fn change_holder(&mut self, membership: &MembershipRecord, subject: &SubjectId) {
        if let Some(held) = self.memberships_of.get_mut(&membership.subject) {
            held.remove(&membership.membership_id);
            if held.is_empty() {
                self.memberships_of.remove(&membership.subject);
            }
        }
        self.memberships_of
            .get_or_insert_with(subject.clone(), BTreeSet::new)
            .insert(membership.membership_id.clone());
    }

    pub(super) fn record_binding(&mut self, binding: &BindingRecord) {
        self.bindings_of
            .get_or_insert_with(binding.membership_id.clone(), BTreeSet::new)
            .insert(binding.binding_id.clone());
        self.bindings_by_key
            .get_or_insert_with(binding.key.canonical(), BTreeSet::new)
            .insert(binding.binding_id.clone());
    }

    pub(super) fn record_recovery_codes(&mut self, set: &RecoveryCodeSet) {
        for lookup in set.verifiers.keys() {
            self.recovery_lookup
                .insert(lookup.clone(), set.membership.clone());
        }
    }

    pub(super) fn forget_recovery_codes(&mut self, set: &RecoveryCodeSet) {
        for lookup in set.verifiers.keys() {
            self.recovery_lookup.remove(lookup);
        }
    }

    pub(super) fn record_passkeys(&mut self, subject: &SubjectId, set: &PasskeySet) {
        for passkey in set.passkeys.values() {
            self.passkey_holder
                .insert(passkey.credential_id.clone(), subject.clone());
        }
    }

    pub(super) fn forget_passkeys(&mut self, set: &PasskeySet) {
        for passkey in set.passkeys.values() {
            self.passkey_holder.remove(&passkey.credential_id);
        }
    }

    pub(super) fn passkey_holder(&self, credential_id: &str) -> Option<&SubjectId> {
        self.passkey_holder.get(credential_id)
    }

    pub(super) fn membership_with_handle(
        &self,
        handle: &MembershipHandle,
    ) -> Option<&MembershipId> {
        self.membership_by_handle.get(handle)
    }

    /// Every membership the person ever held, in membership-id order.
    pub(super) fn memberships_of(
        &self,
        subject: &SubjectId,
    ) -> impl Iterator<Item = &MembershipId> {
        self.memberships_of.get(subject).into_iter().flatten()
    }

    /// Every binding the membership ever held, in binding-id order.
    pub(super) fn bindings_of(
        &self,
        membership: &MembershipId,
    ) -> impl Iterator<Item = &BindingId> {
        self.bindings_of.get(membership).into_iter().flatten()
    }

    pub(super) fn bindings_with_key(
        &self,
        canonical_key: &str,
    ) -> impl Iterator<Item = &BindingId> {
        self.bindings_by_key
            .get(canonical_key)
            .into_iter()
            .flatten()
    }

    pub(super) fn recovery_membership(&self, lookup: &str) -> Option<&MembershipId> {
        self.recovery_lookup.get(lookup)
    }
}

#[cfg(test)]
impl super::IdentityRegister {
    /// Test-only: the live indexes equal a fresh rebuild from the records. Called after every
    /// journalled fact, so every command in the suite checks that its index updates are exact.
    pub(super) fn assert_indexes_match_a_rebuild(&self) {
        // Order-insensitive: every index is a map of sets keyed by the record. Equality is by
        // content, so the copy is built at one level: a sparse three-level map allocates a
        // directory node per entry, after every journalled fact of the suite.
        let rebuilt = RegisterIndexes::rebuild_at(
            Depth::One,
            self.memberships.unordered_iter().map(|(_, record)| record),
            self.bindings.unordered_iter().map(|(_, record)| record),
            self.recovery_codes.unordered_iter().map(|(_, set)| set),
            self.passkeys.unordered_iter(),
            self.merges.unordered_iter().map(|(_, merge)| merge),
        );
        assert!(
            self.indexes == rebuilt,
            "derived indexes drifted from the records they index"
        );
    }

    pub(super) fn indexes(&self) -> &RegisterIndexes {
        &self.indexes
    }
}

#[cfg(test)]
impl RegisterIndexes {
    pub(super) fn has_touches(&self) -> bool {
        self.membership_by_handle.has_dirty()
            || self.memberships_of.has_dirty()
            || self.bindings_of.has_dirty()
            || self.bindings_by_key.has_dirty()
            || self.recovery_lookup.has_dirty()
            || self.passkey_holder.has_dirty()
            || self.merges_of.has_dirty()
            || self.merges_into.has_dirty()
            || self.claimed_from.has_dirty()
    }
}

pub(super) fn merge_target(outcome: &super::MergeMembershipOutcome) -> Option<&MembershipId> {
    match outcome {
        super::MergeMembershipOutcome::RemainedCurrent => None,
        super::MergeMembershipOutcome::SupersededIntoExisting {
            continuing_membership,
        } => Some(continuing_membership),
        super::MergeMembershipOutcome::SupersededWithSuccessor {
            successor_membership,
        } => Some(successor_membership),
    }
}
