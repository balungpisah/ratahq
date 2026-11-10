//! Derived lookups over the register's own records, so no command or read scans every
//! membership, binding or recovery-code set.
//!
//! Never serialised: restore rebuilds them from the records. Every indexed attribute (a
//! membership's handle and subject, a binding's membership and key, a recovery code's lookup)
//! is fixed once its record exists, so state transitions never touch an index; only the
//! creation of a membership or binding and the installation or removal of a recovery-code set
//! do.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::SubjectId;

use crate::{
    domain::{BindingId, MembershipHandle, MembershipId},
    membership::{BindingRecord, MembershipRecord},
    recovery::RecoveryCodeSet,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct RegisterIndexes {
    membership_by_handle: BTreeMap<MembershipHandle, MembershipId>,
    memberships_of: BTreeMap<SubjectId, BTreeSet<MembershipId>>,
    bindings_of: BTreeMap<MembershipId, BTreeSet<BindingId>>,
    /// Canonical key -> every binding ever created for it, terminal ones included.
    bindings_by_key: BTreeMap<String, BTreeSet<BindingId>>,
    recovery_lookup: BTreeMap<String, MembershipId>,
}

impl RegisterIndexes {
    pub(super) fn rebuild<'a>(
        memberships: impl IntoIterator<Item = &'a MembershipRecord>,
        bindings: impl IntoIterator<Item = &'a BindingRecord>,
        recovery_codes: impl IntoIterator<Item = &'a RecoveryCodeSet>,
    ) -> Self {
        let mut indexes = Self::default();
        for membership in memberships {
            indexes.record_membership(membership);
        }
        for binding in bindings {
            indexes.record_binding(binding);
        }
        for set in recovery_codes {
            indexes.record_recovery_codes(set);
        }
        indexes
    }

    pub(super) fn record_membership(&mut self, membership: &MembershipRecord) {
        self.membership_by_handle
            .insert(membership.handle.clone(), membership.membership_id.clone());
        self.memberships_of
            .entry(membership.subject.clone())
            .or_default()
            .insert(membership.membership_id.clone());
    }

    pub(super) fn record_binding(&mut self, binding: &BindingRecord) {
        self.bindings_of
            .entry(binding.membership_id.clone())
            .or_default()
            .insert(binding.binding_id.clone());
        self.bindings_by_key
            .entry(binding.key.canonical())
            .or_default()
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
        let rebuilt = RegisterIndexes::rebuild(
            self.memberships.values(),
            self.bindings.values(),
            self.recovery_codes.values(),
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
