//! Rehydration of a register from its serialized form: the crate-private snapshot shape and
//! the structural checks every restored snapshot must pass before a register exists.

use std::collections::BTreeMap;

use super::*;

/// The serialized form of an [`IdentityRegister`]. Deserializing goes through
/// [`IdentityRegister::restore_sealed`], which maps the signed snapshot into the live aggregate and rechecks
/// its structural invariants, so a structurally invalid register cannot be parsed into
/// existence. Its `persons` carry [`StoredPersonRecord`] and its `bindings`
/// [`StoredBindingRecord`], the only rehydration paths for the gated [`PersonRecord`] and
/// [`BindingKey`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegisterSnapshot {
    operator: OperatorPrincipal,
    #[serde(deserialize_with = "crate::domain::deserialize_handle_derivation_key")]
    handle_key: HandleDerivationKey,
    applications: BTreeMap<ApplicationId, TenantId>,
    provider_adapters: BTreeMap<String, StoredProviderAdapter>,
    /// Absent in snapshots written before provider routes existed.
    #[serde(default)]
    provider_routes: BTreeMap<String, StoredProviderRoute>,
    /// Absent in snapshots written before invitations existed.
    #[serde(default)]
    invitations: BTreeMap<String, InvitationRecord>,
    /// Absent in snapshots written before recovery codes existed.
    #[serde(default)]
    recovery_codes: BTreeMap<MembershipId, crate::recovery::RecoveryCodeSet>,
    #[serde(default)]
    recovery_attempts: BTreeMap<SubjectId, crate::recovery::RecoveryAttempt>,
    persons: BTreeMap<SubjectId, StoredPersonRecord>,
    memberships: BTreeMap<MembershipId, MembershipRecord>,
    pair_reservations: BTreeMap<String, MembershipId>,
    bindings: BTreeMap<BindingId, StoredBindingRecord>,
    key_reservations: BTreeMap<String, BindingId>,
    issued_handles: BTreeSet<MembershipHandle>,
    merges: BTreeMap<ResolutionCaseId, MergeRecord>,
    splits: BTreeSet<ResolutionCaseId>,
    next_membership_ordinal: u64,
    next_binding_ordinal: u64,
    next_sequence: u64,
    events: Vec<IdentityEvent>,
}

/// A borrowed view over a decoded register snapshot, carrying the structural invariant checks
/// that must pass before an `IdentityRegister` may be constructed.
struct RestoredRegisterView<'a> {
    applications: &'a BTreeMap<ApplicationId, TenantId>,
    provider_adapters: &'a BTreeMap<String, ProviderAdapter>,
    provider_routes: &'a BTreeMap<String, ProviderRoute>,
    invitations: &'a BTreeMap<String, InvitationRecord>,
    recovery_codes: &'a BTreeMap<MembershipId, crate::recovery::RecoveryCodeSet>,
    recovery_attempts: &'a BTreeMap<SubjectId, crate::recovery::RecoveryAttempt>,
    persons: &'a BTreeMap<SubjectId, PersonRecord>,
    memberships: &'a BTreeMap<MembershipId, MembershipRecord>,
    pair_reservations: &'a BTreeMap<String, MembershipId>,
    bindings: &'a BTreeMap<BindingId, BindingRecord>,
    key_reservations: &'a BTreeMap<String, BindingId>,
    issued_handles: &'a BTreeSet<MembershipHandle>,
    merges: &'a BTreeMap<ResolutionCaseId, MergeRecord>,
    splits: &'a BTreeSet<ResolutionCaseId>,
    next_membership_ordinal: u64,
    next_binding_ordinal: u64,
    next_sequence: u64,
    events: &'a [IdentityEvent],
    handle_key: &'a HandleDerivationKey,
}

impl RestoredRegisterView<'_> {
    /// Recheck every structural invariant a live register maintains. Called by
    /// [`IdentityRegister::restore`] so that no rehydrated snapshot can smuggle in state the
    /// command methods would never produce.
    fn validate_invariants(&self) -> Result<(), IdentityError> {
        self.check_keyed_map_identities()?;
        self.check_ordinal_counters()?;
        self.check_retained_journal()?;
        self.check_counter_ceilings()?;
        self.check_merge_repairs()?;
        self.check_binding_fences()?;
        self.check_provider_adapters()?;
        self.check_provider_routes()?;
        self.check_invitations()?;
        self.check_recovery()?;
        self.check_pair_reservations()?;
        self.check_key_reservations()?;
        self.check_membership_handles()?;
        Ok(())
    }

    fn refuse_restore<T>(detail: String) -> Result<T, IdentityError> {
        Err(IdentityError::RestoreInvariantViolated { detail })
    }

    /// The retained journal is what `append` leaves: at most the retention bound, in strictly
    /// increasing sequence order (each sequence below `next_sequence` is checked with the
    /// counters).
    fn check_retained_journal(&self) -> Result<(), IdentityError> {
        if self.events.len() > MAX_RETAINED_IDENTITY_EVENTS {
            return Self::refuse_restore(format!(
                "the journal retains {} events, beyond the bound of {MAX_RETAINED_IDENTITY_EVENTS}",
                self.events.len()
            ));
        }
        for pair in self.events.windows(2) {
            if pair[1].sequence <= pair[0].sequence {
                return Self::refuse_restore(format!(
                    "journal sequence {} is followed by {}",
                    pair[0].sequence, pair[1].sequence
                ));
            }
        }
        Ok(())
    }

    /// `splits` is exactly the set of cases named as a merge's repair, and no two merges name
    /// the same repair: a split records both halves in one command.
    fn check_merge_repairs(&self) -> Result<(), IdentityError> {
        let mut repairs = BTreeSet::new();
        for merge in self.merges.values() {
            if let Some(repair) = &merge.split_repaired_by
                && !repairs.insert(repair)
            {
                return Self::refuse_restore(format!(
                    "split case {repair} is recorded as the repair of more than one merge"
                ));
            }
        }
        if repairs.len() != self.splits.len()
            || !repairs.iter().all(|repair| self.splits.contains(*repair))
        {
            return Self::refuse_restore(
                "the split set and the merges' recorded repairs disagree".to_owned(),
            );
        }
        Ok(())
    }

    /// A recorded fence cause belongs only to a binding that fence revoked (and that may since
    /// have been tombstoned, the one edge out of `revoked`).
    fn check_binding_fences(&self) -> Result<(), IdentityError> {
        for binding in self.bindings.values() {
            if binding.fenced_by.is_some()
                && !matches!(
                    binding.state,
                    BindingState::Revoked | BindingState::Tombstoned
                )
            {
                return Self::refuse_restore(format!(
                    "binding {} records a fence cause but is {}",
                    binding.binding_id,
                    binding.state.as_token()
                ));
            }
        }
        Ok(())
    }

    /// Every invitation names an existing membership of its own application, is filed under a
    /// verifier-shaped key, and has a bounded lifetime.
    fn check_invitations(&self) -> Result<(), IdentityError> {
        if self.invitations.len() > crate::invitation::MAX_OUTSTANDING_INVITATIONS {
            return Self::refuse_restore("too many outstanding invitations".to_owned());
        }
        for (verifier, invitation) in self.invitations {
            let shaped = verifier.len() == 64
                && verifier
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
            let membership_matches = self
                .memberships
                .get(&invitation.membership)
                .is_some_and(|membership| membership.application == invitation.application);
            if !shaped
                || !membership_matches
                || invitation.expires_at < invitation.issued_at
                || invitation.expires_at - invitation.issued_at
                    > crate::invitation::INVITATION_TTL_SECONDS
            {
                return Self::refuse_restore("an invitation fails revalidation".to_owned());
            }
        }
        Ok(())
    }

    /// Every recovery-code set is filed under its own existing membership with exactly the
    /// enrolled count of lookup- and verifier-shaped entries, and no lookup is shared between
    /// sets; every attempt names an existing person whose control is recovery-held (or, once
    /// contested, anything) and an existing membership of that person, with a quarantine no
    /// shorter than the governed one.
    fn check_recovery(&self) -> Result<(), IdentityError> {
        let refuse = || Self::refuse_restore("recovery state fails revalidation".to_owned());
        let hex64 = |value: &str| {
            value.len() == 64
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        };
        let mut lookups = BTreeSet::new();
        for (membership, set) in self.recovery_codes {
            if &set.membership != membership
                || !self.memberships.contains_key(membership)
                || set.verifiers.len() != crate::recovery::RECOVERY_CODES_PER_SET
                || set.verifiers.iter().any(|(lookup, verifier)| {
                    lookup.len() != 22 || !hex64(verifier) || !lookups.insert(lookup.clone())
                })
            {
                return refuse();
            }
        }
        for (subject, attempt) in self.recovery_attempts {
            let person_ok = self.persons.get(subject).is_some_and(|person| {
                attempt.contested_at.is_some() || person.control == ControlState::RecoveryHeld
            });
            let membership_ok = self
                .memberships
                .get(&attempt.membership)
                .is_some_and(|membership| &membership.subject == subject);
            if !person_ok
                || !membership_ok
                || attempt.quarantine_until
                    < attempt
                        .begun_at
                        .saturating_add(crate::recovery::RECOVERY_QUARANTINE_SECONDS)
            {
                return refuse();
            }
        }
        Ok(())
    }

    /// Every route is filed under its own `application|route` key and belongs to a
    /// registered application whose owning tenant is the route's tenant.
    fn check_provider_routes(&self) -> Result<(), IdentityError> {
        for (key, route) in self.provider_routes {
            if key != &ProviderRoute::registry_key(route.application(), route.route()) {
                return Self::refuse_restore(format!(
                    "provider route {key} is filed under a key it does not carry"
                ));
            }
            if self.applications.get(route.application()) != Some(route.tenant()) {
                return Self::refuse_restore(format!(
                    "provider route {key} names an application not owned by its tenant"
                ));
            }
        }
        Ok(())
    }

    // EVERY keyed map must be filed under the identity the record carries.
    //
    // The command methods only ever insert `map[record.id] = record`. A snapshot filing
    // `alice`'s person record under the key `mallory` would make every later lookup answer
    // with a record naming a different subject, membership, binding, or case than the one
    // asked for, so every keyed map is checked here, not only the ones whose keys are derived
    // strings (`pair_reservations`, `key_reservations`, `provider_adapters`, checked below).
    fn check_keyed_map_identities(&self) -> Result<(), IdentityError> {
        for (subject, person) in self.persons {
            if &person.subject != subject {
                return Self::refuse_restore(format!(
                    "person filed under {subject} carries subject {}",
                    person.subject
                ));
            }
        }
        for (membership_id, membership) in self.memberships {
            if &membership.membership_id != membership_id {
                return Self::refuse_restore(format!(
                    "membership filed under {membership_id} carries membership {}",
                    membership.membership_id
                ));
            }
        }
        for (binding_id, binding) in self.bindings {
            if &binding.binding_id != binding_id {
                return Self::refuse_restore(format!(
                    "binding filed under {binding_id} carries binding {}",
                    binding.binding_id
                ));
            }
        }
        for (case, merge) in self.merges {
            if &merge.case != case {
                return Self::refuse_restore(format!(
                    "merge record filed under {case} carries case {}",
                    merge.case
                ));
            }
        }
        Ok(())
    }

    // Ordinal counters must sit strictly ahead of every value they have handed out, and
    // below their ceiling, so the next allocation can neither reuse an identifier nor
    // overflow. `u64::MAX` is refused outright: a counter parked there would panic or wrap
    // on the next `checked_add`-guarded allocation's predecessor state.
    fn check_ordinal_counters(&self) -> Result<(), IdentityError> {
        for (name, counter) in [
            ("membership", self.next_membership_ordinal),
            ("binding", self.next_binding_ordinal),
            ("sequence", self.next_sequence),
        ] {
            if counter == u64::MAX {
                return Self::refuse_restore(format!(
                    "the {name} ordinal counter is parked at its ceiling"
                ));
            }
        }
        for membership in self.memberships.values() {
            let ordinal = membership
                .membership_id
                .as_str()
                .strip_prefix("mem-")
                .and_then(|digits| digits.parse::<u64>().ok());
            if let Some(ordinal) = ordinal
                && ordinal >= self.next_membership_ordinal
            {
                return Self::refuse_restore(format!(
                    "membership {} has ordinal {ordinal} at or beyond next_membership_ordinal {}",
                    membership.membership_id, self.next_membership_ordinal
                ));
            }
        }
        for binding in self.bindings.values() {
            let ordinal = binding
                .binding_id
                .as_str()
                .strip_prefix("bnd-")
                .and_then(|digits| digits.parse::<u64>().ok());
            if let Some(ordinal) = ordinal
                && ordinal >= self.next_binding_ordinal
            {
                return Self::refuse_restore(format!(
                    "binding {} has ordinal {ordinal} at or beyond next_binding_ordinal {}",
                    binding.binding_id, self.next_binding_ordinal
                ));
            }
        }
        for event in self.events {
            if event.sequence >= self.next_sequence {
                return Self::refuse_restore(format!(
                    "event sequence {} is at or beyond next_sequence {}",
                    event.sequence, self.next_sequence
                ));
            }
        }
        Ok(())
    }

    // EVERY monotonic counter, not only the three allocators. A person epoch, participation
    // ordinal, membership epoch, binding epoch, binding revision, or rejoin ordinal parked at
    // `u64::MAX` would make the next advance of that counter overflow.
    fn check_counter_ceilings(&self) -> Result<(), IdentityError> {
        for person in self.persons.values() {
            for (name, counter) in [
                ("person_epoch", person.person_epoch),
                ("participation ordinal", person.participation.ordinal),
            ] {
                if counter == u64::MAX {
                    return Self::refuse_restore(format!(
                        "person {}'s {name} is parked at its ceiling",
                        person.subject
                    ));
                }
            }
        }
        for membership in self.memberships.values() {
            for (name, counter) in [
                ("membership_epoch", membership.membership_epoch),
                ("binding_epoch", membership.binding_epoch),
                ("rejoin_ordinal", membership.rejoin_ordinal),
            ] {
                if counter == u64::MAX {
                    return Self::refuse_restore(format!(
                        "membership {}'s {name} is parked at its ceiling",
                        membership.membership_id
                    ));
                }
            }
        }
        for binding in self.bindings.values() {
            for (name, counter) in [
                ("binding_revision", binding.binding_revision),
                ("binding_epoch", binding.binding_epoch),
            ] {
                if counter == u64::MAX {
                    return Self::refuse_restore(format!(
                        "binding {}'s {name} is parked at its ceiling",
                        binding.binding_id
                    ));
                }
            }
        }
        Ok(())
    }

    // Every registered adapter must be filed under its own identity, so a snapshot cannot
    // present an adapter under a key that names a different provider and have a login for
    // that provider mint keys in this one's namespace.
    fn check_provider_adapters(&self) -> Result<(), IdentityError> {
        for (key, adapter) in self.provider_adapters {
            if &adapter.own_registry_key() != key {
                return Self::refuse_restore(format!(
                    "provider adapter filed under {key} identifies itself as {}",
                    adapter.own_registry_key()
                ));
            }
            // Re-run the registration validator: a snapshot cannot install a declaration the
            // authorized registration command would have refused.
            if ProviderAdapter::from_config(ProviderAdapterConfig {
                provider_kind: adapter.provider_kind().clone(),
                canonical_issuer: adapter.canonical_issuer().clone(),
                namespace_scope_kind: adapter.namespace_scope_kind(),
                namespace_version: adapter.namespace_version().clone(),
                sector: adapter.sector().cloned(),
            })
            .is_err()
            {
                return Self::refuse_restore(format!(
                    "provider adapter {key} would be refused by its own registration validator"
                ));
            }
        }
        Ok(())
    }

    // Every pair reservation must point at an existing, pair-reserving membership whose own
    // (subject, application) hashes back to the reservation key, and no two reservations may
    // name the same membership. This rejects a snapshot that installs a duplicate or
    // mislabelled reservation the command methods could never create.
    fn check_pair_reservations(&self) -> Result<(), IdentityError> {
        let mut reserved_memberships: BTreeSet<&MembershipId> = BTreeSet::new();
        for (key, membership_id) in self.pair_reservations {
            let membership = self.memberships.get(membership_id).ok_or_else(|| {
                IdentityError::RestoreInvariantViolated {
                    detail: format!(
                        "pair reservation {key} names unknown membership {membership_id}"
                    ),
                }
            })?;
            if !membership.state.is_pair_reserving() {
                return Self::refuse_restore(format!(
                    "pair reservation {key} names {membership_id}, which is {} and holds no reservation",
                    membership.state.as_token()
                ));
            }
            if &pair_key(&membership.subject, &membership.application) != key {
                return Self::refuse_restore(format!(
                    "pair reservation {key} does not match membership {membership_id}'s own pair"
                ));
            }
            if !reserved_memberships.insert(membership_id) {
                return Self::refuse_restore(format!(
                    "membership {membership_id} holds more than one pair reservation"
                ));
            }
        }
        // Conversely, every pair-reserving membership must actually hold its reservation.
        for membership in self.memberships.values() {
            if membership.state.is_pair_reserving()
                && self
                    .pair_reservations
                    .get(&pair_key(&membership.subject, &membership.application))
                    != Some(&membership.membership_id)
            {
                return Self::refuse_restore(format!(
                    "pair-reserving membership {} holds no matching pair reservation",
                    membership.membership_id
                ));
            }
        }
        Ok(())
    }

    // Every key reservation must point at an existing binding that still holds a reservation
    // and whose canonical key hashes back to the reservation key; and every reservation-
    // holding binding must be the one recorded for its key.
    fn check_key_reservations(&self) -> Result<(), IdentityError> {
        let mut reserved_bindings: BTreeSet<&BindingId> = BTreeSet::new();
        for (key, binding_id) in self.key_reservations {
            let binding = self.bindings.get(binding_id).ok_or_else(|| {
                IdentityError::RestoreInvariantViolated {
                    detail: format!("key reservation {key} names unknown binding {binding_id}"),
                }
            })?;
            if !binding.state.holds_reservation() {
                return Self::refuse_restore(format!(
                    "key reservation {key} names {binding_id}, which is {} and holds no reservation",
                    binding.state.as_token()
                ));
            }
            if &binding.key.canonical() != key {
                return Self::refuse_restore(format!(
                    "key reservation {key} does not match binding {binding_id}'s canonical key"
                ));
            }
            if !reserved_bindings.insert(binding_id) {
                return Self::refuse_restore(format!(
                    "binding {binding_id} holds more than one key reservation"
                ));
            }
        }
        for binding in self.bindings.values() {
            if binding.state.holds_reservation() {
                if !self.memberships.contains_key(&binding.membership_id) {
                    return Self::refuse_restore(format!(
                        "binding {} names unknown membership {}",
                        binding.binding_id, binding.membership_id
                    ));
                }
                if self.key_reservations.get(&binding.key.canonical()) != Some(&binding.binding_id)
                {
                    return Self::refuse_restore(format!(
                        "reservation-holding binding {} is not the recorded holder of its key",
                        binding.binding_id
                    ));
                }
            }
        }
        Ok(())
    }

    // Every membership names a known person, its handle is exactly the one the register's
    // own deriver would produce from its key, that handle is globally unique, and the
    // issued-handle set is exactly the set of membership handles.
    //
    // Re-DERIVING is the load-bearing part: membership presence in `issued_handles` alone
    // would accept any hand-crafted 32-hex string the snapshot also listed, and a handle is a
    // never-reassigned per-application address.
    fn check_membership_handles(&self) -> Result<(), IdentityError> {
        let mut seen_handles: BTreeSet<&MembershipHandle> = BTreeSet::new();
        for membership in self.memberships.values() {
            if !self.persons.contains_key(&membership.subject) {
                return Self::refuse_restore(format!(
                    "membership {} names unknown subject {}",
                    membership.membership_id, membership.subject
                ));
            }
            if let Err(error) = revalidate_membership_tenant(
                self.applications.get(&membership.application),
                membership,
            ) {
                return Self::refuse_restore(format!(
                    "membership {} tenant does not match the registered application: {error}",
                    membership.membership_id
                ));
            }
            let expected = MembershipHandle::derive(
                self.handle_key,
                &membership.application,
                &membership.membership_id,
                membership.rejoin_ordinal,
            );
            if membership.handle != expected {
                return Self::refuse_restore(format!(
                    "membership {}'s handle is not the one derived from its own key",
                    membership.membership_id
                ));
            }
            if !seen_handles.insert(&membership.handle) {
                return Self::refuse_restore(format!(
                    "membership {} shares its handle with another membership",
                    membership.membership_id
                ));
            }
            if !self.issued_handles.contains(&membership.handle) {
                return Self::refuse_restore(format!(
                    "membership {}'s handle is not in the issued-handle set",
                    membership.membership_id
                ));
            }
        }
        if self.issued_handles.len() != seen_handles.len() {
            return Self::refuse_restore(format!(
                "the issued-handle set holds {} handles but {} memberships exist; a handle was \
                 issued to no membership or withdrawn from one",
                self.issued_handles.len(),
                seen_handles.len()
            ));
        }
        Ok(())
    }
}

/// Every collection a register is built from, decoded but not yet checked. Both rehydration
/// paths produce it, a sealed snapshot through [`IdentityRegister::restore`] and a row set
/// through [`super::RegisterLoader`], so both run exactly the same checks, backfills and index
/// rebuild in [`Self::into_register`].
pub(super) struct RegisterParts {
    pub(super) operator: OperatorPrincipal,
    pub(super) handle_key: HandleDerivationKey,
    pub(super) applications: BTreeMap<ApplicationId, TenantId>,
    pub(super) provider_adapters: BTreeMap<String, ProviderAdapter>,
    pub(super) provider_routes: BTreeMap<String, ProviderRoute>,
    pub(super) invitations: BTreeMap<String, InvitationRecord>,
    pub(super) recovery_codes: BTreeMap<MembershipId, crate::recovery::RecoveryCodeSet>,
    pub(super) recovery_attempts: BTreeMap<SubjectId, crate::recovery::RecoveryAttempt>,
    pub(super) persons: BTreeMap<SubjectId, PersonRecord>,
    pub(super) memberships: BTreeMap<MembershipId, MembershipRecord>,
    pub(super) pair_reservations: BTreeMap<String, MembershipId>,
    pub(super) bindings: BTreeMap<BindingId, BindingRecord>,
    pub(super) key_reservations: BTreeMap<String, BindingId>,
    pub(super) issued_handles: BTreeSet<MembershipHandle>,
    pub(super) merges: BTreeMap<ResolutionCaseId, MergeRecord>,
    pub(super) splits: BTreeSet<ResolutionCaseId>,
    pub(super) next_membership_ordinal: u64,
    pub(super) next_binding_ordinal: u64,
    pub(super) next_sequence: u64,
    /// In journal order.
    pub(super) events: Vec<IdentityEvent>,
}

impl RegisterParts {
    pub(super) fn into_register(mut self) -> Result<IdentityRegister, IdentityError> {
        // A borrowed view runs every structural check before the register exists: input that
        // violates an invariant can never produce even a transiently invalid register.
        RestoredRegisterView {
            applications: &self.applications,
            provider_adapters: &self.provider_adapters,
            provider_routes: &self.provider_routes,
            invitations: &self.invitations,
            recovery_codes: &self.recovery_codes,
            recovery_attempts: &self.recovery_attempts,
            persons: &self.persons,
            memberships: &self.memberships,
            pair_reservations: &self.pair_reservations,
            bindings: &self.bindings,
            key_reservations: &self.key_reservations,
            issued_handles: &self.issued_handles,
            merges: &self.merges,
            splits: &self.splits,
            next_membership_ordinal: self.next_membership_ordinal,
            next_binding_ordinal: self.next_binding_ordinal,
            next_sequence: self.next_sequence,
            events: &self.events,
            handle_key: &self.handle_key,
        }
        .validate_invariants()?;
        backfill_compromise_recorders(&mut self.persons, &self.events);
        backfill_departure_fences(&mut self.bindings, &self.memberships, &self.events);
        let indexes = RegisterIndexes::rebuild(
            self.memberships.values(),
            self.bindings.values(),
            self.recovery_codes.values(),
            self.merges.values(),
        );
        Ok(IdentityRegister {
            operator: self.operator,
            handle_key: self.handle_key,
            applications: base_map(depths::APPLICATIONS, self.applications),
            provider_adapters: base_map(depths::PROVIDER_ADAPTERS, self.provider_adapters),
            provider_routes: base_map(depths::PROVIDER_ROUTES, self.provider_routes),
            invitations: base_map(depths::INVITATIONS, self.invitations),
            recovery_codes: base_map(depths::RECOVERY_CODES, self.recovery_codes),
            recovery_attempts: base_map(depths::RECOVERY_ATTEMPTS, self.recovery_attempts),
            persons: base_map(depths::POPULATION, self.persons),
            memberships: base_map(depths::POPULATION, self.memberships),
            pair_reservations: base_map(depths::POPULATION, self.pair_reservations),
            bindings: base_map(depths::POPULATION, self.bindings),
            key_reservations: base_map(depths::POPULATION, self.key_reservations),
            issued_handles: base_set(depths::POPULATION, self.issued_handles),
            merges: base_map(depths::MERGES, self.merges),
            splits: base_set(depths::MERGES, self.splits),
            next_membership_ordinal: self.next_membership_ordinal,
            next_binding_ordinal: self.next_binding_ordinal,
            next_sequence: self.next_sequence,
            events: RetainedEvents::from_ordered(self.events, self.next_sequence),
            indexes,
        })
    }
}

impl IdentityRegister {
    /// Rehydrate a register from unsealed bytes. Crate-private: tests and [`Self::restore_sealed`].
    pub(crate) fn restore(serialized: &[u8]) -> Result<Self, IdentityError> {
        let snapshot: RegisterSnapshot = serde_json::from_slice(serialized).map_err(|error| {
            IdentityError::RecordSerialization {
                reason: error.to_string(),
            }
        })?;
        let provider_routes = snapshot
            .provider_routes
            .into_iter()
            .map(|(key, route)| route.into_route().map(|route| (key, route)))
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(|error| IdentityError::RestoreInvariantViolated {
                detail: format!("provider route failed revalidation: {error}"),
            })?;
        RegisterParts {
            operator: snapshot.operator,
            handle_key: snapshot.handle_key,
            applications: snapshot.applications,
            provider_adapters: snapshot
                .provider_adapters
                .into_iter()
                .map(|(key, adapter)| (key, adapter.into_adapter()))
                .collect(),
            provider_routes,
            invitations: snapshot.invitations,
            recovery_codes: snapshot.recovery_codes,
            recovery_attempts: snapshot.recovery_attempts,
            persons: snapshot
                .persons
                .into_iter()
                .map(|(subject, record)| (subject, record.into_record()))
                .collect(),
            memberships: snapshot.memberships,
            pair_reservations: snapshot.pair_reservations,
            bindings: snapshot
                .bindings
                .into_iter()
                .map(|(id, record)| (id, record.into_record()))
                .collect(),
            key_reservations: snapshot.key_reservations,
            issued_handles: snapshot.issued_handles,
            merges: snapshot.merges,
            splits: snapshot.splits,
            next_membership_ordinal: snapshot.next_membership_ordinal,
            next_binding_ordinal: snapshot.next_binding_ordinal,
            next_sequence: snapshot.next_sequence,
            events: snapshot.events,
        }
        .into_register()
    }
}

// A snapshot written before the compromise recorder and the fence cause were kept in state
// carries neither. The decisions that need them used to read the retained journal; restore
// recovers each fact from that journal once, where it is still retained, so the restored
// register decides as the register that wrote the snapshot did. A fact no retained event
// proves stays absent: see `PersonRecord::compromise_recorder` for the refusal that follows.

/// The newest retained `-> compromised` control change of each compromised person without a
/// recorder. Only the roles `record_compromise` admits count: a contested recovery journals a
/// control change back to `compromised` under the subject's own session, and that subject is
/// not the recorder.
fn backfill_compromise_recorders(
    persons: &mut BTreeMap<SubjectId, PersonRecord>,
    events: &[IdentityEvent],
) {
    for person in persons.values_mut() {
        if person.control != ControlState::Compromised || person.compromise_recorded_by.is_some() {
            continue;
        }
        person.compromise_recorded_by = events
            .iter()
            .rev()
            .find(|event| {
                event.subject.as_ref() == Some(&person.subject)
                    && matches!(
                        &event.kind,
                        IdentityEventKind::PersonControlChanged { after, .. }
                            if after == ControlState::Compromised.as_token()
                    )
                    && matches!(
                        event.actor.role,
                        IdentityActorRole::IdentityAdjudicator
                            | IdentityActorRole::ConstitutionalPolicyAuthority
                    )
            })
            .map(|event| event.actor.actor_ref.clone());
    }
}

/// The departure fence of each revoked binding of a `leaving` membership that a retained
/// `departure-fence` event names — the only bindings a departure sign-in ever looks at.
fn backfill_departure_fences(
    bindings: &mut BTreeMap<BindingId, BindingRecord>,
    memberships: &BTreeMap<MembershipId, MembershipRecord>,
    events: &[IdentityEvent],
) {
    for binding in bindings.values_mut() {
        let leaving = memberships
            .get(&binding.membership_id)
            .is_some_and(|membership| membership.state == MembershipState::Leaving);
        if binding.fenced_by.is_some()
            || !leaving
            || !matches!(
                binding.state,
                BindingState::Revoked | BindingState::Tombstoned
            )
        {
            continue;
        }
        if events.iter().any(|event| {
            event.binding.as_ref() == Some(&binding.binding_id)
                && event.reason_class == BindingFence::Departure.reason_class()
        }) {
            binding.fenced_by = Some(BindingFence::Departure);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use crate::register::test_support::*;

    // Finding 7: `restore` must reject a snapshot that violates an invariant a live register
    // maintains, and it must refuse a counter parked at its ceiling.
    #[test]
    fn restore_refuses_snapshots_that_violate_invariants() {
        let (mut register, _a, _b, _c) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        let snapshot = serde_json::to_value(&*register).unwrap();

        // A counter behind the state it must sit ahead of.
        let mut behind = snapshot.clone();
        behind["next_membership_ordinal"] = serde_json::json!(1);
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&behind).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // A counter parked at its ceiling.
        let mut parked = snapshot.clone();
        parked["next_binding_ordinal"] = serde_json::json!(u64::MAX);
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&parked).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // A dangling pair reservation.
        let mut dangling = snapshot;
        let reservations = dangling["pair_reservations"].as_object_mut().unwrap();
        let some_key = reservations.keys().next().unwrap().clone();
        reservations[&some_key] = serde_json::json!("mem-000000009999");
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&dangling).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));
    }

    /// MAJOR 4. `restore` did not re-derive handles or enforce their uniqueness, so a snapshot
    /// could hand two memberships the same hand-crafted handle — and a handle is supposed to be
    /// a never-reassigned per-application address.
    #[test]
    fn restore_re_derives_every_handle_and_refuses_a_shared_one() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        settled_person(&mut register, "bob", APP_A, "user-2");
        let snapshot = serde_json::to_value(&*register).unwrap();

        // Two memberships, one handle. Serde parses this happily; only re-derivation catches it.
        let mut shared = snapshot.clone();
        {
            let memberships = shared["memberships"].as_object_mut().unwrap();
            let ids: Vec<String> = memberships.keys().cloned().collect();
            assert_eq!(ids.len(), 2);
            let first = memberships[&ids[0]]["handle"].clone();
            memberships[&ids[1]]["handle"] = first;
        }
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&shared).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // A handle derived under a DIFFERENT derivation key is refused too: the register must
        // be able to reproduce every handle it claims to have issued.
        let mut foreign = snapshot.clone();
        {
            let memberships = foreign["memberships"].as_object_mut().unwrap();
            let id = memberships.keys().next().unwrap().clone();
            let real = memberships[&id]["handle"].as_str().unwrap().to_owned();
            let forged = MembershipHandle::derive(
                &HandleDerivationKey::new("some-other-operators-key").unwrap(),
                &application(APP_A),
                &MembershipId::new(&id).unwrap(),
                0,
            );
            memberships[&id]["handle"] = serde_json::json!(forged.as_str());
            for entry in foreign["issued_handles"].as_array_mut().unwrap().iter_mut() {
                if entry.as_str() == Some(real.as_str()) {
                    *entry = serde_json::json!(forged.as_str());
                }
            }
        }
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&foreign).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // And the issued-handle set must be exactly the set of membership handles: an extra
        // entry means a handle was issued to no relation and could be handed out again.
        let mut padded = snapshot;
        padded["issued_handles"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!("0123456789abcdef0123456789abcdef"));
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&padded).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));
    }

    /// B4, the half of it that is a real validator gap rather than the trust boundary:
    /// `validate_invariants` iterated every keyed map by `values()` and never compared a map KEY
    /// to the identity the record under it carries. The command methods only ever write
    /// `map[record.id] = record`, so a snapshot that files a record under a foreign key installs
    /// state no command could produce, and every later lookup — `persons.get(&subject)`,
    /// `memberships.get(id)`, `bindings.get(id)`, `merges.get(&case)` — answers with a record
    /// naming something other than what was asked for.
    ///
    /// Every case below is deliberately chosen so no OTHER invariant catches it: the person
    /// mismatch keeps both subjects present, and the membership and binding mismatches use a
    /// departed relation that holds no reservation. Deleting the key/record identity checks
    /// makes all four of these restores succeed.
    #[test]
    fn restore_refuses_every_map_key_that_disagrees_with_its_record() {
        // A person record filed under one subject while carrying another.
        let mut register = register();
        let _ = settled_person(&mut register, "alice", APP_A, "user-1");
        let _ = settled_person(&mut register, "alias", APP_B, "user-2b");
        let mut persons = serde_json::to_value(&*register).unwrap();
        persons["persons"]["alias"]["subject"] = serde_json::json!("alice");
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&persons).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        let (departed, membership, binding) = departed_fixture();
        let snapshot = serde_json::to_value(&*departed).unwrap();

        // A membership record filed under a key that is not its own membership identifier.
        let mut memberships = snapshot.clone();
        let record = memberships["memberships"]
            .as_object_mut()
            .unwrap()
            .remove(membership.as_str())
            .unwrap();
        memberships["memberships"]["mem-000000000999"] = record;
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&memberships).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // A binding record filed under a key that is not its own binding identifier.
        let mut bindings = snapshot;
        let record = bindings["bindings"]
            .as_object_mut()
            .unwrap()
            .remove(binding.as_str())
            .unwrap();
        bindings["bindings"]["bnd-000000000999"] = record;
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&bindings).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // A merge record filed under a case identifier other than the one it names.
        let (mut merged, _a, _b, _c) = merge_fixture();
        merge(&mut merged, BTreeSet::new());
        let mut merges = serde_json::to_value(&*merged).unwrap();
        merges["merges"]["case-merge"]["case"] = serde_json::json!("case-other");
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&merges).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));
    }

    #[test]
    fn sealed_restore_round_trips_a_signed_register_snapshot() {
        let (mut register, _a, _b, _c) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        let restored = restore_sealed_roundtrip(&register);
        assert_eq!(register.register, restored);
    }

    #[test]
    fn sealed_restore_refuses_a_structurally_coherent_snapshot_with_a_bad_signature() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        let (signer, verifying) = test_snapshot_authority();
        let mut sealed = register.seal(&signer).unwrap();
        sealed.signature_hex = "0".repeat(128);
        assert!(matches!(
            IdentityRegister::restore_sealed(&sealed, &verifying).unwrap_err(),
            IdentityError::SnapshotSignatureInvalid { .. }
        ));
    }

    #[test]
    fn sealed_restore_refuses_a_structurally_coherent_snapshot_with_a_missing_signature() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        let (signer, verifying) = test_snapshot_authority();
        let mut sealed = register.seal(&signer).unwrap();
        sealed.signature_hex.clear();
        assert!(matches!(
            IdentityRegister::restore_sealed(&sealed, &verifying).unwrap_err(),
            IdentityError::SnapshotSignatureInvalid { .. }
        ));
    }

    #[test]
    fn sealed_restore_refuses_a_valid_signature_from_the_wrong_key() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        let (signer, _verifying) = test_snapshot_authority();
        let sealed = register.seal(&signer).unwrap();
        let wrong = SnapshotVerifyingKey::from_configured_hex(&{
            let other = SnapshotSigner::from_custody_secret([0x33_u8; 32]);
            other.verification_key_hex()
        })
        .unwrap();
        assert!(matches!(
            IdentityRegister::restore_sealed(&sealed, &wrong).unwrap_err(),
            IdentityError::SnapshotSignatureInvalid { .. }
        ));
    }

    #[test]
    fn remediation_idten_05_restore_refuses_membership_tenant_mismatch() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let (signer, verifying) = test_snapshot_authority();
        let mut snapshot = serde_json::to_value(&*register).unwrap();
        snapshot["memberships"][membership.as_str()]["tenant"] = serde_json::json!("tenant-two");
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        let sealed = SealedRegisterSnapshot {
            snapshot: bytes.clone(),
            signature_hex: signer.sign_snapshot(&bytes),
        };
        let error = IdentityRegister::restore_sealed(&sealed, &verifying).unwrap_err();
        assert!(
            matches!(error, IdentityError::RestoreInvariantViolated { .. }),
            "{error:?}"
        );
        assert!(
            error.to_string().contains("tenant"),
            "tenant mismatch must be named: {error}"
        );
        let ordinary = restore_sealed_roundtrip(&register);
        assert_whole_state_eq(&register.register, &ordinary);
    }

    #[test]
    fn a_restored_register_answers_every_indexed_lookup_like_the_live_one() {
        let (register, shown_codes) = generated_register();
        let restored = restore_sealed_roundtrip(&register);
        assert_eq!(restored.indexes(), register.indexes());
        for membership in register
            .memberships
            .sorted_iter()
            .map(|(_, membership)| membership)
        {
            let found = restored
                .membership_by_handle(&membership.application, &membership.handle)
                .unwrap();
            assert_eq!(found, membership);
            let other = if membership.application.as_str() == APP_A {
                APP_B
            } else {
                APP_A
            };
            assert!(
                restored
                    .membership_by_handle(&application(other), &membership.handle)
                    .is_none()
            );
        }
        for subject_id in register.persons.sorted_iter().map(|(subject, _)| subject) {
            let live: Vec<_> = register.memberships_of(subject_id).collect();
            let back: Vec<_> = restored.memberships_of(subject_id).collect();
            assert_eq!(live, back);
            for membership in live {
                assert_eq!(
                    register.live_bindings_of(&membership.membership_id),
                    restored.live_bindings_of(&membership.membership_id)
                );
            }
        }
        assert!(!shown_codes.is_empty());
        for (shown, membership) in &shown_codes {
            for code in shown {
                assert_eq!(restored.recovery_code_membership(code), Some(membership));
                assert_eq!(register.recovery_code_membership(code), Some(membership));
            }
        }
    }

    #[test]
    fn restore_refuses_a_journal_no_sequence_of_commands_leaves() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        assert!(register.events().len() > 3);
        // Out of order.
        refused_with(
            restore_signed_forgery(&register, |snapshot| {
                let events = snapshot["events"].as_array_mut().unwrap();
                events.swap(1, 2);
            }),
            "journal sequence",
        );
        // A repeated sequence.
        refused_with(
            restore_signed_forgery(&register, |snapshot| {
                let events = snapshot["events"].as_array_mut().unwrap();
                let repeated = events[1]["sequence"].clone();
                events[2]["sequence"] = repeated;
            }),
            "journal sequence",
        );
        // More than the retention bound.
        refused_with(
            restore_signed_forgery(&register, |snapshot| {
                let template = snapshot["events"][0].clone();
                let events: Vec<serde_json::Value> = (1..=MAX_RETAINED_IDENTITY_EVENTS as u64 + 1)
                    .map(|sequence| {
                        let mut event = template.clone();
                        event["sequence"] = serde_json::json!(sequence);
                        event
                    })
                    .collect();
                snapshot["events"] = serde_json::Value::Array(events);
                snapshot["next_sequence"] =
                    serde_json::json!(MAX_RETAINED_IDENTITY_EVENTS as u64 + 2);
            }),
            "beyond the bound",
        );
        // The untouched snapshot still restores.
        restore_signed_forgery(&register, |_| {}).unwrap();
    }

    #[test]
    fn restore_refuses_split_records_that_disagree_with_the_merges() {
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        register
            .split_merge(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments: BTreeMap::from([
                        (
                            alias_b,
                            SplitAssignment::AssignTo {
                                subject: subject("alias"),
                            },
                        ),
                        (
                            alice_b,
                            SplitAssignment::RemainsWith {
                                subject: subject("alice"),
                            },
                        ),
                    ]),
                },
            )
            .unwrap();
        restore_signed_forgery(&register, |_| {}).unwrap();
        // The merge forgets its repair: a second split could then run.
        refused_with(
            restore_signed_forgery(&register, |snapshot| {
                snapshot["merges"]["case-merge"]["split_repaired_by"] = serde_json::Value::Null;
            }),
            "split set",
        );
        // The split set forgets the case.
        refused_with(
            restore_signed_forgery(&register, |snapshot| {
                snapshot["splits"] = serde_json::json!([]);
            }),
            "split set",
        );
        // A split case no merge names.
        refused_with(
            restore_signed_forgery(&register, |snapshot| {
                snapshot["splits"] = serde_json::json!(["case-split", "case-stray"]);
            }),
            "split set",
        );
        // Two merges naming one repair.
        refused_with(
            restore_signed_forgery(&register, |snapshot| {
                let mut copy = snapshot["merges"]["case-merge"].clone();
                copy["case"] = serde_json::json!("case-merge-copy");
                snapshot["merges"]["case-merge-copy"] = copy;
            }),
            "more than one merge",
        );
    }

    #[test]
    fn restore_refuses_a_fence_cause_on_a_binding_the_fence_did_not_revoke() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let binding = register.live_bindings_of(&membership)[0].clone();
        refused_with(
            restore_signed_forgery(&register, |snapshot| {
                snapshot["bindings"][binding.as_str()]["fenced_by"] =
                    serde_json::json!("departure");
            }),
            "fence cause",
        );
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        assert_eq!(
            register.binding(&binding).unwrap().fenced_by,
            Some(BindingFence::Departure)
        );
        restore_signed_forgery(&register, |_| {}).unwrap();
    }

    /// A snapshot as written before the compromise recorder and the fence cause were kept in
    /// state: neither field exists anywhere.
    fn strip_legacy_facts(snapshot: &mut serde_json::Value) {
        for person in snapshot["persons"].as_object_mut().unwrap().values_mut() {
            person
                .as_object_mut()
                .unwrap()
                .remove("compromise_recorded_by");
        }
        for binding in snapshot["bindings"].as_object_mut().unwrap().values_mut() {
            binding.as_object_mut().unwrap().remove("fenced_by");
        }
    }

    fn compromise_sequence(register: &IdentityRegister) -> u64 {
        register
            .events()
            .iter()
            .rev()
            .find(|event| {
                matches!(
                    &event.kind,
                    IdentityEventKind::PersonControlChanged { after, .. } if after == "compromised"
                )
            })
            .unwrap()
            .sequence
    }

    #[test]
    fn a_legacy_compromise_restores_with_its_recorder_conflicted() {
        let mut register = register();
        login_settled_alice(&mut register);
        let shown = alice_enrols(&mut register, 1);
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        let mut restored = restore_signed_forgery(&register, strip_legacy_facts).unwrap();
        assert_whole_state_eq(&register, &restored);
        restored
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        assert_eq!(
            restored
                .complete_recovery(&adjudicator(), &subject("alice"), AFTER_QUARANTINE)
                .unwrap_err(),
            IdentityError::RecoveryAdjudicatorConflict
        );
        restored
            .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
    }

    /// A contest journals a change back to `compromised` under the subject's own session,
    /// after the compromise it answers. The recorder is still the adjudicator.
    #[test]
    fn a_legacy_compromise_recorder_is_not_the_subject_that_contested_its_recovery() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let binding = alice_binding(&register, &membership);
        let shown = alice_enrols(&mut register, 1);
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        register
            .transition_binding(
                &adjudicator(),
                &binding,
                BindingTransition::Restore,
                "provider-account-verified",
            )
            .unwrap();
        let login = register
            .login_session_capability(fresh_login(&register, APP_A, "sub-alice"), tokens::NOW)
            .unwrap();
        register
            .contest_recovery(&login, RECOVERY_BEGUN_AT + 60)
            .unwrap();
        let contest = register.events().iter().rev().find(|event| {
            matches!(
                &event.kind,
                IdentityEventKind::PersonControlChanged { after, .. } if after == "compromised"
            )
        });
        assert_eq!(
            contest.unwrap().actor.role,
            IdentityActorRole::SubjectController
        );
        let restored = restore_signed_forgery(&register, strip_legacy_facts).unwrap();
        assert_whole_state_eq(&register, &restored);
        assert_eq!(
            restored
                .person(&subject("alice"))
                .unwrap()
                .compromise_recorded_by,
            Some(adjudicator().actor().actor_ref)
        );
    }

    #[test]
    fn a_legacy_compromise_whose_event_was_trimmed_refuses_recovery_until_recorded_again() {
        let mut register = register();
        login_settled_alice(&mut register);
        let shown = alice_enrols(&mut register, 1);
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        let recorded_at = compromise_sequence(&register);
        let mut restored = restore_signed_forgery(&register, |snapshot| {
            strip_legacy_facts(snapshot);
            snapshot["events"]
                .as_array_mut()
                .unwrap()
                .retain(|event| event["sequence"].as_u64().unwrap() > recorded_at);
        })
        .unwrap();
        assert_eq!(
            restored
                .person(&subject("alice"))
                .unwrap()
                .compromise_recorder(),
            Some(crate::person::CompromiseRecorder::Unknown)
        );
        assert_eq!(restore_sealed_roundtrip(&restored), restored);
        // No recovery begins, so no adjudicator can complete one, and no code is consumed.
        let before = restored.clone();
        assert_eq!(
            restored
                .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
                .unwrap_err(),
            recovery_refused()
        );
        assert!(matches!(
            restored.begin_recovery_as(&subject("alice")).unwrap_err(),
            IdentityError::RecoveryRefused { .. }
        ));
        assert_whole_state_eq(&before, &restored);
        for adjudicator in [adjudicator(), other_adjudicator()] {
            assert!(matches!(
                restored
                    .complete_recovery(&adjudicator, &subject("alice"), AFTER_QUARANTINE)
                    .unwrap_err(),
                IdentityError::ControlNotCurrent { .. }
            ));
        }
        // Recording the compromise again names a recorder, who is then the one excluded.
        restored
            .record_compromise(&other_adjudicator(), &subject("alice"), "re-recorded")
            .unwrap();
        restored
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        assert_eq!(
            restored
                .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
                .unwrap_err(),
            IdentityError::RecoveryAdjudicatorConflict
        );
        restored
            .complete_recovery(&adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
    }

    #[test]
    fn a_legacy_departure_restores_its_fence_and_the_departure_sign_in_works() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let second = alice_links_second(&mut register);
        let unlink = alice_stepped_up(&register, StepUpAction::Unlink);
        register.unlink_binding(&unlink, &second).unwrap();
        let leave = alice_stepped_up(&register, StepUpAction::Leave);
        register
            .leave_application(&leave, &subject("alice"), &application(APP_A))
            .unwrap();
        let restored = restore_signed_forgery(&register, strip_legacy_facts).unwrap();
        assert_whole_state_eq(&register, &restored);
        let departure = restored
            .login_session_capability(fresh_login(&restored, APP_A, "sub-alice"), tokens::NOW)
            .unwrap();
        assert_eq!(departure.class(), SubjectSessionClass::Departure);
        assert_eq!(departure.membership(), Some(&membership));
        // The account unlinked before the leave was not fenced by it and earns nothing.
        assert!(
            restored
                .login_session_capability(
                    fresh_login(&restored, APP_A, "sub-alice-second"),
                    tokens::NOW
                )
                .is_err()
        );
    }

    #[test]
    fn restoring_a_current_snapshot_reseals_to_the_same_bytes() {
        let (signer, verifying) = test_snapshot_authority();
        let mut register = register();
        login_settled_alice(&mut register);
        settled_person(&mut register, "bob", APP_A, "user-bob");
        settled_person(&mut register, "carol", APP_B, "user-carol");
        let quiet = register.seal(&signer).unwrap();
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        register
            .leave_as(&subject("bob"), &application(APP_A))
            .unwrap();
        let eventful = register.seal(&signer).unwrap();
        for sealed in [quiet, eventful] {
            let restored = IdentityRegister::restore_sealed(&sealed, &verifying).unwrap();
            assert_eq!(restored.seal(&signer).unwrap().snapshot, sealed.snapshot);
        }
        assert_whole_state_eq(&register, &restore_sealed_roundtrip(&register));
    }

    /// R8 phase 2a keeps the legacy sealed snapshot byte-identical. The digest, length and
    /// signature were captured from this generator with the `BTreeMap`/`VecDeque` register
    /// (commit `c9c5711`), before the collections became copy-on-write.
    #[test]
    fn legacy_seal_bytes_are_those_of_the_ordered_collections() {
        use sha2::{Digest, Sha256};
        let register = rich_register();
        let (signer, verifying) = test_snapshot_authority();
        let sealed = register.seal(&signer).unwrap();
        assert_eq!(sealed.snapshot.len(), 199_910);
        assert_eq!(
            hex::encode(Sha256::digest(&sealed.snapshot)),
            "dda8814298927eab465dcc4d67d1dab3f99d39b6951bd22e485df28e7f954996"
        );
        assert_eq!(
            sealed.signature_hex,
            "e5fe505a8b8ac68705fe703449dc1033890733f4e17c3b93bffd74ad6d22e37a\
             4cdd446f3420f5cc255d0d36e49c996798d3a12057c4f869fdf039cb0b070d02"
        );
        let restored = IdentityRegister::restore_sealed(&sealed, &verifying).unwrap();
        assert_eq!(restored.seal(&signer).unwrap().snapshot, sealed.snapshot);
    }
}
