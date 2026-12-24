//! The register as authority rows (R8 phase 2a, `docs/plans/2026-11-10-authority-rows-design.md`
//! sections 1 and 2): a full export, the change set of one command, and a loader.
//!
//! Every stored entity is one row whose value is the record's JSON, decoded on load through
//! the crate's stored codecs. The reservation maps, the
//! issued-handle set, the split set and the lookup indexes are derived and never written; the
//! loader rebuilds them and then runs the structural checks through [`RegisterParts`].
//!
//! The handle-derivation key is never written (lead decision 5): the meta row carries an
//! HMAC-SHA256 commitment to it, and the loader takes the key from configuration and refuses
//! one that does not open the commitment.

use std::collections::BTreeMap;

use ratahq_state::{Change, RowChange};
use serde::de::{DeserializeOwned, IntoDeserializer};
use subtle::ConstantTimeEq;

use super::restore::RegisterParts;
use super::*;
use crate::{
    passkey::PasskeySet,
    recovery::{RecoveryAttempt, RecoveryCodeSet},
};

pub(super) const META: &str = "identity/meta";
pub(super) const COUNTERS: &str = "identity/counters";
pub(super) const APPLICATION: &str = "identity/application";
pub(super) const PROVIDER_ROUTE: &str = "identity/provider-route";
pub(super) const INVITATION: &str = "identity/invitation";
pub(super) const RECOVERY_CODES: &str = "identity/recovery-codes";
pub(super) const RECOVERY_ATTEMPT: &str = "identity/recovery-attempt";
pub(super) const PASSKEYS: &str = "identity/passkeys";
pub(super) const PERSON: &str = "identity/person";
pub(super) const MEMBERSHIP: &str = "identity/membership";
pub(super) const BINDING: &str = "identity/binding";
pub(super) const MERGE: &str = "identity/merge";
pub(super) const EVENT: &str = "identity/event";

/// Every collection the register writes, in the order [`IdentityRegister::rows`] emits them.
pub const IDENTITY_COLLECTIONS: [&str; 13] = [
    META,
    COUNTERS,
    APPLICATION,
    PROVIDER_ROUTE,
    INVITATION,
    RECOVERY_CODES,
    RECOVERY_ATTEMPT,
    PASSKEYS,
    PERSON,
    MEMBERSHIP,
    BINDING,
    MERGE,
    EVENT,
];

/// The key of the two singleton rows.
const SINGLETON_KEY: &str = "-";

const HANDLE_KEY_COMMITMENT_DOMAIN: &[u8] = b"ratahq-identity/handle-key-commitment/v1";

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct MetaRow {
    operator: OperatorPrincipal,
    handle_key_commitment: String,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct CountersRow {
    next_membership_ordinal: u64,
    next_binding_ordinal: u64,
    next_sequence: u64,
    /// `next_sequence` when no event is retained.
    first_retained_sequence: u64,
    retained_events: u64,
}

/// RFC 2104 HMAC-SHA256.
fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    const BLOCK: usize = 64;
    let mut key_block = [0_u8; BLOCK];
    if key.len() > BLOCK {
        key_block[..32].copy_from_slice(Sha256::digest(key).as_slice());
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(key_block.map(|byte| byte ^ 0x36));
    inner.update(message);
    let mut outer = Sha256::new();
    outer.update(key_block.map(|byte| byte ^ 0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

/// A PRF output under the key: it identifies the key without disclosing it.
fn handle_key_commitment(key: &HandleDerivationKey) -> String {
    hex::encode(hmac_sha256(
        key.as_str().as_bytes(),
        HANDLE_KEY_COMMITMENT_DOMAIN,
    ))
}

fn event_key(sequence: u64) -> String {
    format!("{sequence:020}")
}

fn encode<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, IdentityError> {
    serde_json::to_vec(value).map_err(|error| IdentityError::RecordSerialization {
        reason: error.to_string(),
    })
}

fn tenant_text(tenant: &TenantId) -> String {
    tenant.as_str().to_owned()
}

/// Emits rows; `upsert` and `delete` name the collection once per call site.
struct Rows<'e, E: FnMut(RowChange, bool)> {
    emit: &'e mut E,
}

impl<E: FnMut(RowChange, bool)> Rows<'_, E> {
    fn upsert<T: Serialize + ?Sized>(
        &mut self,
        collection: &'static str,
        key: String,
        tenant: Option<String>,
        value: &T,
        base_present: bool,
    ) -> Result<(), IdentityError> {
        (self.emit)(
            RowChange {
                collection,
                key,
                tenant,
                value: Some(encode(value)?),
            },
            base_present,
        );
        Ok(())
    }

    fn delete(&mut self, collection: &'static str, key: String, tenant: Option<String>) {
        (self.emit)(
            RowChange {
                collection,
                key,
                tenant,
                value: None,
            },
            true,
        );
    }
}

/// One stored entity, before it is encoded.
#[derive(PartialEq)]
enum Entry<'a> {
    Meta(MetaRow),
    Counters(CountersRow),
    Application(&'a TenantId),
    ProviderRoute(&'a ProviderRoute),
    Invitation(&'a InvitationRecord),
    RecoveryCodes(&'a RecoveryCodeSet),
    RecoveryAttempt(&'a RecoveryAttempt),
    Passkeys(&'a PasskeySet),
    Person(&'a PersonRecord),
    Membership(&'a MembershipRecord),
    Binding(&'a BindingRecord),
    Merge(&'a MergeRecord),
    Event(&'a IdentityEvent),
}

impl Entry<'_> {
    fn encode(&self) -> Result<Vec<u8>, IdentityError> {
        match self {
            Self::Meta(meta) => encode(meta),
            Self::Counters(counters) => encode(counters),
            Self::Application(tenant) => encode(tenant),
            Self::ProviderRoute(route) => encode(route),
            Self::Invitation(invitation) => encode(invitation),
            Self::RecoveryCodes(set) => encode(set),
            Self::RecoveryAttempt(attempt) => encode(attempt),
            Self::Passkeys(set) => encode(set),
            Self::Person(person) => encode(person),
            Self::Membership(membership) => encode(membership),
            Self::Binding(binding) => encode(binding),
            Self::Merge(merge) => encode(merge),
            Self::Event(event) => encode(event),
        }
    }
}

impl IdentityRegister {
    fn meta_row(&self) -> MetaRow {
        MetaRow {
            operator: self.operator.clone(),
            handle_key_commitment: handle_key_commitment(&self.handle_key),
        }
    }

    fn counters_row(&self) -> CountersRow {
        CountersRow {
            next_membership_ordinal: self.next_membership_ordinal,
            next_binding_ordinal: self.next_binding_ordinal,
            next_sequence: self.next_sequence,
            first_retained_sequence: self
                .events
                .first()
                .map_or(self.next_sequence, |event| event.sequence),
            retained_events: self.events.len() as u64,
        }
    }

    fn invitation_tenant(&self, invitation: &InvitationRecord) -> Option<String> {
        self.applications
            .get(&invitation.application)
            .map(tenant_text)
    }

    fn membership_tenant(&self, membership: &MembershipId) -> Option<String> {
        self.memberships
            .get(membership)
            .map(|membership| tenant_text(&membership.tenant))
    }

    /// Every stored entity with its row key and tenant, collection by collection in
    /// [`IDENTITY_COLLECTIONS`] order and in ascending key order within each.
    fn visit_entries<'a>(
        &'a self,
        visit: &mut impl FnMut(
            &'static str,
            String,
            Option<String>,
            Entry<'a>,
        ) -> Result<(), IdentityError>,
    ) -> Result<(), IdentityError> {
        visit(
            META,
            SINGLETON_KEY.to_owned(),
            None,
            Entry::Meta(self.meta_row()),
        )?;
        visit(
            COUNTERS,
            SINGLETON_KEY.to_owned(),
            None,
            Entry::Counters(self.counters_row()),
        )?;
        for (application, tenant) in self.applications.sorted_iter() {
            visit(
                APPLICATION,
                application.to_string(),
                Some(tenant_text(tenant)),
                Entry::Application(tenant),
            )?;
        }
        for (key, route) in self.provider_routes.sorted_iter() {
            visit(
                PROVIDER_ROUTE,
                key.clone(),
                Some(tenant_text(route.tenant())),
                Entry::ProviderRoute(route),
            )?;
        }
        for (verifier, invitation) in self.invitations.sorted_iter() {
            visit(
                INVITATION,
                verifier.clone(),
                self.invitation_tenant(invitation),
                Entry::Invitation(invitation),
            )?;
        }
        for (membership, set) in self.recovery_codes.sorted_iter() {
            visit(
                RECOVERY_CODES,
                membership.to_string(),
                self.membership_tenant(membership),
                Entry::RecoveryCodes(set),
            )?;
        }
        for (subject, attempt) in self.recovery_attempts.sorted_iter() {
            visit(
                RECOVERY_ATTEMPT,
                subject.to_string(),
                None,
                Entry::RecoveryAttempt(attempt),
            )?;
        }
        for (subject, set) in self.passkeys.sorted_iter() {
            visit(PASSKEYS, subject.to_string(), None, Entry::Passkeys(set))?;
        }
        for (subject, person) in self.persons.sorted_iter() {
            visit(PERSON, subject.to_string(), None, Entry::Person(person))?;
        }
        for (id, membership) in self.memberships.sorted_iter() {
            visit(
                MEMBERSHIP,
                id.to_string(),
                Some(tenant_text(&membership.tenant)),
                Entry::Membership(membership),
            )?;
        }
        for (id, binding) in self.bindings.sorted_iter() {
            visit(
                BINDING,
                id.to_string(),
                self.membership_tenant(&binding.membership_id),
                Entry::Binding(binding),
            )?;
        }
        for (case, merge) in self.merges.sorted_iter() {
            visit(MERGE, case.to_string(), None, Entry::Merge(merge))?;
        }
        for event in self.events.iter() {
            visit(
                EVENT,
                event_key(event.sequence),
                event.tenant.as_ref().map(tenant_text),
                Entry::Event(event),
            )?;
        }
        Ok(())
    }

    /// Every stored row, collection by collection in [`IDENTITY_COLLECTIONS`] order and in
    /// ascending key order within each.
    pub fn rows(&self, emit: &mut impl FnMut(RowChange)) -> Result<(), IdentityError> {
        self.visit_entries(&mut |collection, key, tenant, entry| {
            emit(RowChange {
                collection,
                key,
                tenant,
                value: Some(entry.encode()?),
            });
            Ok(())
        })
    }

    /// The rows that differ from `base`, for every key touched since the touched sets were last
    /// drained; drains them, the derived collections' included.
    ///
    /// Correct when `self` was derived from `base` by commands and its touched keys were last
    /// drained no later than `base` was taken: every mutation touches the key it writes, and a
    /// key touched without a change compares equal and yields nothing. Until something drains
    /// them, touched keys accumulate and every clone copies them. Deletes carry the tenant of
    /// the row they delete. Emitted in [`IDENTITY_COLLECTIONS`] order.
    pub fn take_changes(
        &mut self,
        base: &Self,
        emit: &mut impl FnMut(RowChange),
    ) -> Result<(), IdentityError> {
        self.take_changes_with_base(base, &mut |row, _| emit(row))
    }

    /// [`Self::take_changes`], also reporting whether `base` held the emitted row's exact key.
    /// `true` means replacement or deletion; `false` means insertion. Presence comes from
    /// the base state, independently of any persistence witness index.
    pub fn take_changes_with_base(
        &mut self,
        base: &Self,
        emit: &mut impl FnMut(RowChange, bool),
    ) -> Result<(), IdentityError> {
        let mut rows = Rows { emit };
        let meta = self.meta_row();
        if meta != base.meta_row() {
            rows.upsert(META, SINGLETON_KEY.to_owned(), None, &meta, true)?;
        }
        let counters = self.counters_row();
        if counters != base.counters_row() {
            rows.upsert(COUNTERS, SINGLETON_KEY.to_owned(), None, &counters, true)?;
        }
        for change in self.applications.changes_against(&base.applications) {
            match change {
                Change::Upsert(application, tenant) => rows.upsert(
                    APPLICATION,
                    application.to_string(),
                    Some(tenant_text(tenant)),
                    tenant,
                    base.applications.contains_key(&application),
                )?,
                Change::Delete(application) => rows.delete(
                    APPLICATION,
                    application.to_string(),
                    base.applications.get(&application).map(tenant_text),
                ),
            }
        }
        for change in self.provider_routes.changes_against(&base.provider_routes) {
            match change {
                Change::Upsert(key, route) => rows.upsert(
                    PROVIDER_ROUTE,
                    key.clone(),
                    Some(tenant_text(route.tenant())),
                    route,
                    base.provider_routes.contains_key(&key),
                )?,
                Change::Delete(key) => {
                    let tenant = base
                        .provider_routes
                        .get(&key)
                        .map(|route| tenant_text(route.tenant()));
                    rows.delete(PROVIDER_ROUTE, key, tenant);
                }
            }
        }
        for verifier in self.invitations.take_dirty() {
            match (
                base.invitations.get(&verifier),
                self.invitations.get(&verifier),
            ) {
                (Some(before), Some(after)) if before == after => {}
                (_, Some(after)) => {
                    let tenant = self.invitation_tenant(after);
                    rows.upsert(
                        INVITATION,
                        verifier.clone(),
                        tenant,
                        after,
                        base.invitations.contains_key(&verifier),
                    )?;
                }
                (Some(before), None) => {
                    rows.delete(INVITATION, verifier, base.invitation_tenant(before));
                }
                (None, None) => {}
            }
        }
        for membership in self.recovery_codes.take_dirty() {
            match (
                base.recovery_codes.get(&membership),
                self.recovery_codes.get(&membership),
            ) {
                (Some(before), Some(after)) if before == after => {}
                (_, Some(after)) => {
                    let tenant = self.membership_tenant(&membership);
                    rows.upsert(
                        RECOVERY_CODES,
                        membership.to_string(),
                        tenant,
                        after,
                        base.recovery_codes.contains_key(&membership),
                    )?;
                }
                (Some(_), None) => {
                    let tenant = base.membership_tenant(&membership);
                    rows.delete(RECOVERY_CODES, membership.to_string(), tenant);
                }
                (None, None) => {}
            }
        }
        for change in self
            .recovery_attempts
            .changes_against(&base.recovery_attempts)
        {
            match change {
                Change::Upsert(subject, attempt) => {
                    rows.upsert(
                        RECOVERY_ATTEMPT,
                        subject.to_string(),
                        None,
                        attempt,
                        base.recovery_attempts.contains_key(&subject),
                    )?;
                }
                Change::Delete(subject) => rows.delete(RECOVERY_ATTEMPT, subject.to_string(), None),
            }
        }
        for change in self.passkeys.changes_against(&base.passkeys) {
            match change {
                Change::Upsert(subject, set) => {
                    rows.upsert(
                        PASSKEYS,
                        subject.to_string(),
                        None,
                        set,
                        base.passkeys.contains_key(&subject),
                    )?;
                }
                Change::Delete(subject) => rows.delete(PASSKEYS, subject.to_string(), None),
            }
        }
        for change in self.persons.changes_against(&base.persons) {
            match change {
                Change::Upsert(subject, person) => {
                    rows.upsert(
                        PERSON,
                        subject.to_string(),
                        None,
                        person,
                        base.persons.contains_key(&subject),
                    )?;
                }
                Change::Delete(subject) => rows.delete(PERSON, subject.to_string(), None),
            }
        }
        for change in self.memberships.changes_against(&base.memberships) {
            match change {
                Change::Upsert(id, membership) => rows.upsert(
                    MEMBERSHIP,
                    id.to_string(),
                    Some(tenant_text(&membership.tenant)),
                    membership,
                    base.memberships.contains_key(&id),
                )?,
                Change::Delete(id) => {
                    let tenant = base.membership_tenant(&id);
                    rows.delete(MEMBERSHIP, id.to_string(), tenant);
                }
            }
        }
        for id in self.bindings.take_dirty() {
            match (base.bindings.get(&id), self.bindings.get(&id)) {
                (Some(before), Some(after)) if before == after => {}
                (_, Some(after)) => {
                    let tenant = self.membership_tenant(&after.membership_id);
                    rows.upsert(
                        BINDING,
                        id.to_string(),
                        tenant,
                        after,
                        base.bindings.contains_key(&id),
                    )?;
                }
                (Some(before), None) => {
                    let tenant = base.membership_tenant(&before.membership_id);
                    rows.delete(BINDING, id.to_string(), tenant);
                }
                (None, None) => {}
            }
        }
        for change in self.merges.changes_against(&base.merges) {
            match change {
                Change::Upsert(case, merge) => rows.upsert(
                    MERGE,
                    case.to_string(),
                    None,
                    merge,
                    base.merges.contains_key(&case),
                )?,
                Change::Delete(case) => rows.delete(MERGE, case.to_string(), None),
            }
        }
        for change in self.events.slots.changes_against(&base.events.slots) {
            match change {
                Change::Upsert(_, event) => rows.upsert(
                    EVENT,
                    event_key(event.sequence),
                    event.tenant.as_ref().map(tenant_text),
                    event,
                    base.events
                        .since(event.sequence)
                        .next()
                        .is_some_and(|before| before.sequence == event.sequence),
                )?,
                Change::Delete(position) => {
                    if let Some(event) = base.events.slots.get(&position) {
                        rows.delete(
                            EVENT,
                            event_key(event.sequence),
                            event.tenant.as_ref().map(tenant_text),
                        );
                    }
                }
            }
        }
        self.forget_derived_touches();
        Ok(())
    }

    /// The derived collections are rebuilt on load, never written: drop their touched keys.
    fn forget_derived_touches(&mut self) {
        self.pair_reservations.take_dirty();
        self.key_reservations.take_dirty();
        self.issued_handles.take_dirty();
        self.splits.take_dirty();
        self.indexes.forget_touches();
    }
}

/// Rebuilds a register from its rows. Every row of [`IdentityRegister::rows`] must be
/// accepted, in any order, before [`Self::finish`].
pub struct RegisterLoader {
    handle_key: HandleDerivationKey,
    meta: Option<MetaRow>,
    counters: Option<CountersRow>,
    applications: BTreeMap<ApplicationId, TenantId>,
    provider_routes: BTreeMap<String, ProviderRoute>,
    invitations: BTreeMap<String, InvitationRecord>,
    recovery_codes: BTreeMap<MembershipId, RecoveryCodeSet>,
    recovery_attempts: BTreeMap<SubjectId, RecoveryAttempt>,
    passkeys: BTreeMap<SubjectId, PasskeySet>,
    persons: BTreeMap<SubjectId, PersonRecord>,
    memberships: BTreeMap<MembershipId, MembershipRecord>,
    bindings: BTreeMap<BindingId, BindingRecord>,
    merges: BTreeMap<ResolutionCaseId, MergeRecord>,
    events: BTreeMap<u64, IdentityEvent>,
    /// Row tenants that depend on another row, checked once every row is in.
    deferred_tenants: Vec<(Deferred, Option<String>)>,
}

enum Deferred {
    Invitation(String),
    RecoveryCodes(MembershipId),
    Binding(BindingId),
}

fn refuse<T>(detail: String) -> Result<T, IdentityError> {
    Err(IdentityError::RestoreInvariantViolated { detail })
}

fn decode<T: DeserializeOwned>(row: &RowChange, value: &[u8]) -> Result<T, IdentityError> {
    serde_json::from_slice(value).map_err(|error| IdentityError::RecordSerialization {
        reason: format!("{} row {}: {error}", row.collection, row.key),
    })
}

fn parse_key<T: DeserializeOwned>(row: &RowChange) -> Result<T, IdentityError> {
    T::deserialize(row.key.as_str().into_deserializer()).map_err(
        |error: serde::de::value::Error| IdentityError::RestoreInvariantViolated {
            detail: format!(
                "{} row key {:?} is not an identifier: {error}",
                row.collection, row.key
            ),
        },
    )
}

fn insert_once<K: Ord, V>(
    map: &mut BTreeMap<K, V>,
    row: &RowChange,
    key: K,
    value: V,
) -> Result<(), IdentityError> {
    if map.insert(key, value).is_some() {
        return refuse(format!("{} row {} appears twice", row.collection, row.key));
    }
    Ok(())
}

fn expect_tenant(row: &RowChange, expected: Option<String>) -> Result<(), IdentityError> {
    if row.tenant != expected {
        return refuse(format!(
            "{} row {} carries a tenant its record does not name",
            row.collection, row.key
        ));
    }
    Ok(())
}

impl RegisterLoader {
    /// `handle_key` is the configured key; the rows only hold a commitment to it.
    pub fn new(handle_key: HandleDerivationKey) -> Self {
        Self {
            handle_key,
            meta: None,
            counters: None,
            applications: BTreeMap::new(),
            provider_routes: BTreeMap::new(),
            invitations: BTreeMap::new(),
            recovery_codes: BTreeMap::new(),
            recovery_attempts: BTreeMap::new(),
            passkeys: BTreeMap::new(),
            persons: BTreeMap::new(),
            memberships: BTreeMap::new(),
            bindings: BTreeMap::new(),
            merges: BTreeMap::new(),
            events: BTreeMap::new(),
            deferred_tenants: Vec::new(),
        }
    }

    /// Decode one row. Refuses an unknown collection, a delete, a duplicate key, a value its
    /// codec refuses, and a tenant the record does not imply.
    pub fn accept(&mut self, row: RowChange) -> Result<(), IdentityError> {
        let Some(value) = row.value.as_deref() else {
            return refuse(format!(
                "{} row {} carries no value",
                row.collection, row.key
            ));
        };
        match row.collection {
            META | COUNTERS => {
                if row.key != SINGLETON_KEY {
                    return refuse(format!("{} row is keyed {:?}", row.collection, row.key));
                }
                expect_tenant(&row, None)?;
                let duplicate = if row.collection == META {
                    self.meta.replace(decode(&row, value)?).is_some()
                } else {
                    self.counters.replace(decode(&row, value)?).is_some()
                };
                if duplicate {
                    return refuse(format!("{} row appears twice", row.collection));
                }
            }
            APPLICATION => {
                let tenant: TenantId = decode(&row, value)?;
                expect_tenant(&row, Some(tenant_text(&tenant)))?;
                let application = parse_key(&row)?;
                insert_once(&mut self.applications, &row, application, tenant)?;
            }
            PROVIDER_ROUTE => {
                let route = decode::<StoredProviderRoute>(&row, value)?
                    .into_route()
                    .map_err(|error| IdentityError::RestoreInvariantViolated {
                        detail: format!("provider route failed revalidation: {error}"),
                    })?;
                expect_tenant(&row, Some(tenant_text(route.tenant())))?;
                insert_once(&mut self.provider_routes, &row, row.key.clone(), route)?;
            }
            INVITATION => {
                let invitation = decode(&row, value)?;
                insert_once(&mut self.invitations, &row, row.key.clone(), invitation)?;
                self.deferred_tenants
                    .push((Deferred::Invitation(row.key), row.tenant));
            }
            RECOVERY_CODES => {
                let set = decode(&row, value)?;
                let membership: MembershipId = parse_key(&row)?;
                insert_once(&mut self.recovery_codes, &row, membership.clone(), set)?;
                self.deferred_tenants
                    .push((Deferred::RecoveryCodes(membership), row.tenant));
            }
            RECOVERY_ATTEMPT => {
                expect_tenant(&row, None)?;
                let attempt = decode(&row, value)?;
                let subject = parse_key(&row)?;
                insert_once(&mut self.recovery_attempts, &row, subject, attempt)?;
            }
            PASSKEYS => {
                expect_tenant(&row, None)?;
                let set = decode(&row, value)?;
                let subject = parse_key(&row)?;
                insert_once(&mut self.passkeys, &row, subject, set)?;
            }
            PERSON => {
                expect_tenant(&row, None)?;
                let person = decode::<StoredPersonRecord>(&row, value)?.into_record();
                let subject = parse_key(&row)?;
                insert_once(&mut self.persons, &row, subject, person)?;
            }
            MEMBERSHIP => {
                let membership: MembershipRecord = decode(&row, value)?;
                expect_tenant(&row, Some(tenant_text(&membership.tenant)))?;
                let id = parse_key(&row)?;
                insert_once(&mut self.memberships, &row, id, membership)?;
            }
            BINDING => {
                let binding = decode::<StoredBindingRecord>(&row, value)?.into_record();
                let id: BindingId = parse_key(&row)?;
                insert_once(&mut self.bindings, &row, id.clone(), binding)?;
                self.deferred_tenants
                    .push((Deferred::Binding(id), row.tenant));
            }
            MERGE => {
                expect_tenant(&row, None)?;
                let merge = decode(&row, value)?;
                let case = parse_key(&row)?;
                insert_once(&mut self.merges, &row, case, merge)?;
            }
            EVENT => {
                let event: IdentityEvent = decode(&row, value)?;
                if row.key != event_key(event.sequence) {
                    return refuse(format!(
                        "event row {} carries sequence {}",
                        row.key, event.sequence
                    ));
                }
                expect_tenant(&row, event.tenant.as_ref().map(tenant_text))?;
                insert_once(&mut self.events, &row, event.sequence, event)?;
            }
            other => return refuse(format!("unknown identity collection {other:?}")),
        }
        Ok(())
    }

    /// Check the singletons and the handle-key commitment, derive the reservation maps, the
    /// issued handles and the split set, and run restore's checks.
    pub fn finish(self) -> Result<IdentityRegister, IdentityError> {
        let Some(meta) = self.meta else {
            return refuse("the identity meta row is missing".to_owned());
        };
        let Some(counters) = self.counters else {
            return refuse("the identity counters row is missing".to_owned());
        };
        let configured = handle_key_commitment(&self.handle_key);
        if !bool::from(
            configured
                .as_bytes()
                .ct_eq(meta.handle_key_commitment.as_bytes()),
        ) {
            return refuse(
                "the configured handle-derivation key does not open the stored commitment"
                    .to_owned(),
            );
        }
        let first_retained = self
            .events
            .keys()
            .next()
            .copied()
            .unwrap_or(counters.next_sequence);
        if self.events.len() as u64 != counters.retained_events
            || first_retained != counters.first_retained_sequence
        {
            return refuse(format!(
                "{} event rows from sequence {first_retained} do not match the counters' {} \
                 from {}",
                self.events.len(),
                counters.retained_events,
                counters.first_retained_sequence
            ));
        }
        for (row, tenant) in &self.deferred_tenants {
            let (collection, key, expected) = match row {
                Deferred::Invitation(verifier) => (
                    INVITATION,
                    verifier.as_str(),
                    self.invitations
                        .get(verifier)
                        .and_then(|invitation| self.applications.get(&invitation.application)),
                ),
                Deferred::RecoveryCodes(membership) => (
                    RECOVERY_CODES,
                    membership.as_str(),
                    self.memberships
                        .get(membership)
                        .map(|membership| &membership.tenant),
                ),
                Deferred::Binding(id) => (
                    BINDING,
                    id.as_str(),
                    self.bindings
                        .get(id)
                        .and_then(|binding| self.memberships.get(&binding.membership_id))
                        .map(|membership| &membership.tenant),
                ),
            };
            if tenant.as_deref() != expected.map(TenantId::as_str) {
                return refuse(format!(
                    "{collection} row {key} carries a tenant its record does not name"
                ));
            }
        }
        // Derived exactly as the live register maintains them; a collision (two holders of one
        // pair, key or handle, one repair named twice) leaves a record its map does not name,
        // which the shared checks refuse.
        let pair_reservations = self
            .memberships
            .values()
            .filter(|membership| membership.state.is_pair_reserving())
            .map(|membership| {
                (
                    pair_key(&membership.subject, &membership.application),
                    membership.membership_id.clone(),
                )
            })
            .collect();
        let key_reservations = self
            .bindings
            .values()
            .filter(|binding| binding.state.holds_reservation())
            .map(|binding| (binding.key.canonical(), binding.binding_id.clone()))
            .collect();
        let issued_handles = self
            .memberships
            .values()
            .map(|membership| membership.handle.clone())
            .collect();
        let splits = self
            .merges
            .values()
            .filter_map(|merge| merge.split_repaired_by.clone())
            .collect();
        RegisterParts {
            operator: meta.operator,
            handle_key: self.handle_key,
            applications: self.applications,
            provider_routes: self.provider_routes,
            invitations: self.invitations,
            recovery_codes: self.recovery_codes,
            recovery_attempts: self.recovery_attempts,
            passkeys: self.passkeys,
            persons: self.persons,
            memberships: self.memberships,
            pair_reservations,
            bindings: self.bindings,
            key_reservations,
            issued_handles,
            merges: self.merges,
            splits,
            next_membership_ordinal: counters.next_membership_ordinal,
            next_binding_ordinal: counters.next_binding_ordinal,
            next_sequence: counters.next_sequence,
            events: self.events.into_values().collect(),
        }
        .into_register()
    }
}

/// The per-command full row diff compares every row of both states, so it is skipped above
/// this many rows across the two; the journal-flood tests and the later steps of the row-set
/// model tests reach it. The model tests check change capture at those sizes by applying each
/// change set to the previous rows.
#[cfg(test)]
const ORACLE_MAX_ROWS: usize = 1_000;

#[cfg(test)]
thread_local! {
    static KEEP_TOUCHES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static COMMAND_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Test-only: one `preflighted` command in progress on this thread. Commands call other
/// commands (a split supersedes through `transition_membership`), and only the outermost may
/// drain the touched keys: an inner drain would hide the outer command's earlier writes from
/// its own change set.
#[cfg(test)]
pub(super) struct CommandScope {
    outermost: bool,
}

#[cfg(test)]
impl CommandScope {
    pub(super) fn enter() -> Self {
        let depth = COMMAND_DEPTH.get();
        COMMAND_DEPTH.set(depth + 1);
        Self {
            outermost: depth == 0,
        }
    }
}

#[cfg(test)]
impl Drop for CommandScope {
    fn drop(&mut self) {
        COMMAND_DEPTH.set(COMMAND_DEPTH.get().saturating_sub(1));
    }
}

/// Test-only: on this thread the oracle leaves the register's touched keys in place, so the
/// test can take one change set over several commands. By default the oracle drains them
/// after every command, as the owning service does after every commit; left in place they
/// grow with every command, and so does every clone.
#[cfg(test)]
pub(super) fn keep_touches_on_this_thread() {
    KEEP_TOUCHES.set(true);
}

#[cfg(test)]
pub(super) type RowSet = BTreeMap<(&'static str, String), (Option<String>, Vec<u8>)>;

#[cfg(test)]
impl IdentityRegister {
    pub(super) fn stored_row_count(&self) -> usize {
        2 + self.applications.len()
            + self.provider_routes.len()
            + self.invitations.len()
            + self.recovery_codes.len()
            + self.recovery_attempts.len()
            + self.passkeys.len()
            + self.persons.len()
            + self.memberships.len()
            + self.bindings.len()
            + self.merges.len()
            + self.events.len()
    }

    pub(super) fn row_set(&self) -> RowSet {
        let mut set = RowSet::new();
        self.rows(&mut |row| {
            let value = row.value.unwrap_or_default();
            let previous = set.insert((row.collection, row.key), (row.tenant, value));
            assert!(previous.is_none(), "rows() emitted one key twice");
        })
        .unwrap_or_else(|error| panic!("rows() failed: {error}"));
        set
    }

    /// Whether any collection, derived ones and indexes included, holds a touched key.
    pub(super) fn has_touches(&self) -> bool {
        self.applications.has_dirty()
            || self.provider_routes.has_dirty()
            || self.invitations.has_dirty()
            || self.recovery_codes.has_dirty()
            || self.recovery_attempts.has_dirty()
            || self.passkeys.has_dirty()
            || self.persons.has_dirty()
            || self.memberships.has_dirty()
            || self.pair_reservations.has_dirty()
            || self.bindings.has_dirty()
            || self.key_reservations.has_dirty()
            || self.issued_handles.has_dirty()
            || self.merges.has_dirty()
            || self.splits.has_dirty()
            || self.events.slots.has_dirty()
            || self.indexes.has_touches()
    }

    /// The change-capture oracle `preflighted` runs after every command: the targeted change
    /// set equals the full row difference of `before` and `self`, and is empty for a refusal.
    /// The outermost command drains the register's touched keys; an inner one, or any command
    /// under [`keep_touches_on_this_thread`], asks a copy, so the register keeps them.
    pub(super) fn assert_change_capture(
        &mut self,
        before: &Self,
        refused: bool,
        scope: &CommandScope,
    ) {
        let mut targeted = Vec::new();
        let mut captured_presence = Vec::new();
        let mut collect = |row, held| {
            targeted.push(row);
            captured_presence.push(held);
        };
        let taken = if KEEP_TOUCHES.get() || !scope.outermost {
            self.clone().take_changes_with_base(before, &mut collect)
        } else {
            self.take_changes_with_base(before, &mut collect)
        };
        taken.unwrap_or_else(|error| panic!("take_changes failed: {error}"));
        assert!(
            !refused || targeted.is_empty(),
            "a refused command changed rows: {}",
            describe(&targeted)
        );
        if self.stored_row_count() + before.stored_row_count() > ORACLE_MAX_ROWS {
            return;
        }
        let base_entries = before.entry_view();
        for (row, held) in targeted.iter().zip(captured_presence) {
            assert_eq!(
                held,
                base_entries.contains_key(&(row.collection, row.key.clone())),
                "incorrect base presence for {}/{}",
                row.collection,
                row.key
            );
        }
        sort_rows(&mut targeted);
        let full = entry_diff(&base_entries, &self.entry_view());
        assert!(
            targeted == full,
            "targeted change set\n{}\ndiffers from the full row diff\n{}",
            describe(&targeted),
            describe(&full)
        );
    }
}

#[cfg(test)]
type EntryView<'a> = BTreeMap<(&'static str, String), (Option<String>, Entry<'a>)>;

#[cfg(test)]
impl IdentityRegister {
    fn entry_view(&self) -> EntryView<'_> {
        let mut view = EntryView::new();
        self.visit_entries(&mut |collection, key, tenant, entry| {
            let previous = view.insert((collection, key), (tenant, entry));
            assert!(previous.is_none(), "one row key visited twice");
            Ok(())
        })
        .unwrap_or_else(|error| panic!("visit_entries failed: {error}"));
        view
    }
}

/// The full row difference of two states: every row of both is compared, and a row is
/// written where the key is new, the tenant differs or the encoded value differs. Equal
/// entries encode to equal bytes, so only the entries that differ are encoded: the result of
/// diffing the two states' `rows()`, at the cost of one comparison per row.
#[cfg(test)]
fn entry_diff(before: &EntryView<'_>, after: &EntryView<'_>) -> Vec<RowChange> {
    let encoded = |entry: &Entry<'_>| {
        entry
            .encode()
            .unwrap_or_else(|error| panic!("encode failed: {error}"))
    };
    let mut changes = Vec::new();
    for (row, (tenant, entry)) in after {
        let unchanged = before.get(row).is_some_and(|(old_tenant, old_entry)| {
            old_tenant == tenant && (old_entry == entry || encoded(old_entry) == encoded(entry))
        });
        if !unchanged {
            changes.push(RowChange {
                collection: row.0,
                key: row.1.clone(),
                tenant: tenant.clone(),
                value: Some(encoded(entry)),
            });
        }
    }
    for (row, (tenant, _)) in before {
        if !after.contains_key(row) {
            changes.push(RowChange {
                collection: row.0,
                key: row.1.clone(),
                tenant: tenant.clone(),
                value: None,
            });
        }
    }
    sort_rows(&mut changes);
    changes
}

#[cfg(test)]
fn sort_rows(rows: &mut [RowChange]) {
    rows.sort_by(|left, right| (left.collection, &left.key).cmp(&(right.collection, &right.key)));
}

#[cfg(test)]
fn describe(rows: &[RowChange]) -> String {
    rows.iter()
        .map(|row| {
            format!(
                "  {} {} tenant={:?} {}",
                row.collection,
                row.key,
                row.tenant,
                row.value
                    .as_deref()
                    .map_or("<delete>".into(), String::from_utf8_lossy)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The rows to write to turn `before` into `after`, by comparing every row.
#[cfg(test)]
pub(super) fn row_diff(before: &RowSet, after: &RowSet) -> Vec<RowChange> {
    let mut changes = Vec::new();
    for (row, (tenant, value)) in after {
        let (collection, key) = row;
        if before
            .get(row)
            .is_none_or(|(old_tenant, old_value)| old_tenant != tenant || old_value != value)
        {
            changes.push(RowChange {
                collection,
                key: key.clone(),
                tenant: tenant.clone(),
                value: Some(value.clone()),
            });
        }
    }
    for (row, (tenant, _)) in before {
        let (collection, key) = row;
        if !after.contains_key(row) {
            changes.push(RowChange {
                collection,
                key: key.clone(),
                tenant: tenant.clone(),
                value: None,
            });
        }
    }
    sort_rows(&mut changes);
    changes
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;
    use rand::{Rng, SeedableRng, rngs::StdRng};

    use ratahq_state::RowChange;

    use super::{RowSet, hmac_sha256, keep_touches_on_this_thread, row_diff};
    use crate::register::test_support::*;

    fn handle_key() -> HandleDerivationKey {
        HandleDerivationKey::new("operator-handle-key").unwrap()
    }

    fn rows_of(register: &IdentityRegister) -> Vec<RowChange> {
        let mut rows = Vec::new();
        register.rows(&mut |row| rows.push(row)).unwrap();
        rows
    }

    fn load(rows: Vec<RowChange>) -> Result<IdentityRegister, IdentityError> {
        let mut loader = RegisterLoader::new(handle_key());
        for row in rows {
            loader.accept(row)?;
        }
        loader.finish()
    }

    fn load_refused(rows: Vec<RowChange>, fragment: &str) {
        match load(rows) {
            Err(IdentityError::RestoreInvariantViolated { detail }) => {
                assert!(detail.contains(fragment), "{detail}");
            }
            Err(IdentityError::RecordSerialization { reason }) => {
                assert!(reason.contains(fragment), "{reason}");
            }
            other => panic!("expected a load refusal naming {fragment:?}, got {other:?}"),
        }
    }

    /// Drain the touched keys so the register is a base again, as the owning service does
    /// after each commit.
    fn settle(register: &mut IdentityRegister) -> Vec<RowChange> {
        let base = register.clone();
        let mut changes = Vec::new();
        register
            .take_changes(&base, &mut |row| changes.push(row))
            .unwrap();
        changes
    }

    /// The changes since `base`; `base` then becomes the current state.
    fn advance(register: &mut IdentityRegister, base: &mut IdentityRegister) -> Vec<RowChange> {
        let mut changes = Vec::new();
        register
            .take_changes(base, &mut |row| changes.push(row))
            .unwrap();
        *base = register.clone();
        changes
    }

    fn apply(model: &mut RowSet, changes: Vec<RowChange>) {
        for change in changes {
            let key = (change.collection, change.key);
            match change.value {
                Some(value) => {
                    model.insert(key, (change.tenant, value));
                }
                None => {
                    assert!(
                        model.remove(&key).is_some(),
                        "delete of an absent row {key:?}"
                    );
                }
            }
        }
    }

    /// A register restored with `next_sequence` ahead of its newest retained event, as a counters
    /// row may carry, that has then journalled more: positions and sequences differ.
    fn lagging_journal() -> RegisterHarness {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        register.register = restore_patched(&register, |snapshot| {
            snapshot["next_sequence"] = serde_json::json!(5_000);
        });
        settled_person(&mut register, "bob", APP_B, "user-2");
        register
    }

    fn flooded() -> RegisterHarness {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        flood_journal(&mut register, MAX_RETAINED_IDENTITY_EVENTS + 3);
        register
    }

    #[test]
    fn capture_reports_exact_base_presence_and_preserves_the_wrapper() {
        let mut live = register();
        settle(&mut live);
        let base = live.register.clone();
        live.applications
            .insert(application(APP_A), TenantId::new("replacement").unwrap());
        live.applications.remove(&application(APP_B));
        live.applications
            .insert(application("new-app"), TenantId::new("new-tenant").unwrap());
        live.applications
            .insert(application("transient"), TenantId::new("t").unwrap());
        live.applications.remove(&application("transient"));
        let mut legacy = Vec::new();
        live.register
            .clone()
            .take_changes(&base, &mut |row| legacy.push(row))
            .unwrap();
        let mut captured = Vec::new();
        live.take_changes_with_base(&base, &mut |row, held| captured.push((row, held)))
            .unwrap();
        assert_eq!(
            legacy,
            captured
                .iter()
                .map(|(row, _)| row.clone())
                .collect::<Vec<_>>()
        );
        assert_eq!(captured.len(), 3);
        for (row, held) in &captured {
            assert_eq!(*held, row.key != "new-app");
            assert_eq!(row.value.is_none(), row.key == APP_B);
        }
        live.take_changes_with_base(&base, &mut |_, _| panic!("touches were not drained"))
            .unwrap();
        let base = live.register.clone();
        live.applications
            .insert(application(APP_A), TenantId::new("replacement").unwrap());
        live.take_changes_with_base(&base, &mut |_, _| panic!("unchanged touch emitted a row"))
            .unwrap();
    }

    #[test]
    fn capture_uses_event_sequence_presence_after_restore_and_retention() {
        keep_touches_on_this_thread();
        let mut live = lagging_journal();
        settle(&mut live);
        let base = live.register.clone();
        let base_rows = base.row_set();
        // Exercise journal position/sequence capture directly. Running thousands of commands
        // while deliberately retaining every touch would repeatedly copy a growing dirty set.
        let template = live.events.last().unwrap().clone();
        for _ in 0..MAX_RETAINED_IDENTITY_EVENTS + 3 {
            let mut event = template.clone();
            event.sequence = live.next_sequence;
            live.next_sequence += 1;
            live.events.push(event, MAX_RETAINED_IDENTITY_EVENTS);
        }
        let mut saw_insert = false;
        let mut saw_delete = false;
        live.take_changes_with_base(&base, &mut |row, held| {
            assert_eq!(
                held,
                base_rows.contains_key(&(row.collection, row.key.clone()))
            );
            if row.collection == super::EVENT {
                saw_insert |= row.value.is_some() && !held;
                saw_delete |= row.value.is_none() && held;
            }
        })
        .unwrap();
        assert!(saw_insert && saw_delete);
    }

    #[test]
    fn rows_then_loader_equals_restore() {
        for (name, live) in [
            ("new", register()),
            ("generated", generated_register().0),
            ("rich", rich_register()),
            ("lagging journal", lagging_journal()),
            ("trimmed journal", flooded()),
        ] {
            let loaded = load(rows_of(&live)).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(!loaded.has_touches(), "{name}: a loaded register is a base");
            assert_eq!(loaded, *live, "{name}");
            assert_eq!(loaded.indexes(), live.indexes(), "{name}");
            let serialized = serde_json::to_vec(&*live).unwrap();
            assert_eq!(
                loaded,
                IdentityRegister::restore(&serialized).unwrap(),
                "{name}"
            );
            assert_eq!(loaded.row_set(), live.row_set(), "{name}");
            assert_eq!(serde_json::to_vec(&loaded).unwrap(), serialized, "{name}");
        }
    }

    #[test]
    fn the_retained_journal_answers_in_order_by_position_and_by_sequence() {
        let register = lagging_journal();
        let events = register.events();
        let sequences: Vec<u64> = events.iter().map(|event| event.sequence).collect();
        assert!(sequences.windows(2).all(|pair| pair[0] < pair[1]));
        // The restore jumped `next_sequence`: the journal has a gap, its positions do not.
        let gap = sequences
            .windows(2)
            .position(|pair| pair[1] != pair[0] + 1)
            .unwrap();
        assert_eq!(sequences[gap + 1], 5_000);
        assert_eq!(events.first().unwrap().sequence, sequences[0]);
        assert_eq!(events.last().unwrap().sequence, *sequences.last().unwrap());
        assert_eq!(events.iter().len(), sequences.len());
        let reversed: Vec<u64> = events.iter().rev().map(|event| event.sequence).collect();
        assert_eq!(
            reversed,
            sequences.iter().rev().copied().collect::<Vec<_>>()
        );
        for probe in [
            0,
            sequences[0],
            sequences[gap],
            sequences[gap] + 1,
            5_000,
            u64::MAX,
        ] {
            let since: Vec<u64> = events.since(probe).map(|event| event.sequence).collect();
            let expected: Vec<u64> = sequences
                .iter()
                .copied()
                .filter(|sequence| *sequence >= probe)
                .collect();
            assert_eq!(since, expected, "since {probe}");
        }
    }

    #[test]
    fn rows_name_the_handle_key_only_through_its_commitment() {
        let register = rich_register();
        let rows = rows_of(&register);
        let secret = b"operator-handle-key";
        for row in &rows {
            let value = row.value.as_deref().unwrap();
            assert!(
                !value.windows(secret.len()).any(|window| window == secret),
                "{} {} carries the handle key",
                row.collection,
                row.key
            );
        }
        let mut loader =
            RegisterLoader::new(HandleDerivationKey::new("another-handle-key").unwrap());
        for row in rows {
            loader.accept(row).unwrap();
        }
        match loader.finish() {
            Err(IdentityError::RestoreInvariantViolated { detail }) => {
                assert!(detail.contains("commitment"), "{detail}");
            }
            other => panic!("a foreign handle key must refuse, got {other:?}"),
        }
    }

    #[test]
    fn rows_carry_the_one_tenant_their_entity_belongs_to() {
        let register = rich_register();
        for row in rows_of(&register) {
            let expected = match row.collection {
                "identity/application"
                | "identity/provider-route"
                | "identity/invitation"
                | "identity/recovery-codes"
                | "identity/membership"
                | "identity/binding" => Some(TENANT.to_owned()),
                "identity/event" => {
                    let event: IdentityEvent =
                        serde_json::from_slice(row.value.as_deref().unwrap()).unwrap();
                    event.tenant.map(|tenant| tenant.as_str().to_owned())
                }
                _ => None,
            };
            assert_eq!(row.tenant, expected, "{} {}", row.collection, row.key);
        }
    }

    #[test]
    fn both_restore_paths_require_an_open_departure_record() {
        let mut h = register();
        let membership = settled_person(&mut h, "alice", APP_A, "user-1");
        h.leave_as(&subject("alice"), &application(APP_A)).unwrap();
        for field in ["departure", "before", "id"] {
            let remove = |row: &mut serde_json::Value| {
                let obj = if field == "departure" {
                    row
                } else {
                    &mut row["departure"]
                };
                obj.as_object_mut().unwrap().remove(field).unwrap();
            };
            let mut rows = rows_of(&h);
            let row = rows
                .iter_mut()
                .find(|r| r.collection == "identity/membership")
                .unwrap();
            let mut value = serde_json::from_slice(row.value.as_ref().unwrap()).unwrap();
            remove(&mut value);
            row.value = Some(serde_json::to_vec(&value).unwrap());
            assert!(load(rows).is_err());
            let mut snapshot = serde_json::to_value(&*h).unwrap();
            remove(&mut snapshot["memberships"][membership.as_str()]);
            assert!(IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).is_err());
        }
    }

    #[test]
    fn the_loader_refuses_rows_no_register_writes() {
        let register = generated_register().0;
        let rows = rows_of(&register);
        let edited = |collection: &str, change: &dyn Fn(&mut RowChange)| {
            let mut rows = rows.clone();
            let row = rows
                .iter_mut()
                .find(|row| row.collection == collection)
                .unwrap();
            change(row);
            rows
        };
        let without = |collection: &str| {
            let mut rows = rows.clone();
            let position = rows
                .iter()
                .position(|row| row.collection == collection)
                .unwrap();
            rows.remove(position);
            rows
        };

        load_refused(
            edited("identity/person", &|row| {
                row.collection = "identity/unknown"
            }),
            "unknown identity collection",
        );
        let mut twice = rows.clone();
        twice.push(
            rows.iter()
                .find(|row| row.collection == "identity/binding")
                .unwrap()
                .clone(),
        );
        load_refused(twice, "appears twice");
        load_refused(
            edited("identity/person", &|row| row.value = Some(b"{".to_vec())),
            "identity/person row",
        );
        load_refused(
            edited("identity/membership", &|row| row.value = None),
            "no value",
        );
        load_refused(without("identity/meta"), "meta row is missing");
        load_refused(without("identity/counters"), "counters row is missing");
        load_refused(
            edited("identity/binding", &|row| row.tenant = None),
            "carries a tenant",
        );
        load_refused(
            edited("identity/membership", &|row| {
                row.tenant = Some("tenant-two".to_owned());
            }),
            "carries a tenant",
        );
        load_refused(
            edited("identity/event", &|row| row.key = "1".to_owned()),
            "event row 1",
        );
        load_refused(without("identity/event"), "do not match the counters");
        // A person row removed: its memberships now name nobody.
        load_refused(without("identity/person"), "unknown subject");
        // A row filed under another identity than its record carries.
        load_refused(
            edited("identity/person", &|row| row.key = "person-99".to_owned()),
            "person filed under person-99",
        );
        // A departed relation turned live again: two memberships now reserve one pair, and
        // the derived reservation map can name only one of them.
        let departed = register
            .memberships
            .sorted_iter()
            .find(|(_, membership)| membership.state == MembershipState::Terminated)
            .map(|(id, _)| id.to_string())
            .unwrap();
        let mut revived = rows.clone();
        let row = revived
            .iter_mut()
            .find(|row| row.collection == "identity/membership" && row.key == departed)
            .unwrap();
        let mut value: serde_json::Value =
            serde_json::from_slice(row.value.as_deref().unwrap()).unwrap();
        value["state"] = serde_json::json!("active");
        row.value = Some(serde_json::to_vec(&value).unwrap());
        load_refused(revived, "pair reservation");
        // The untouched rows still load.
        load(rows).unwrap();
    }

    #[test]
    fn a_refused_command_yields_no_changes_and_leaves_the_rows_untouched() {
        keep_touches_on_this_thread();
        let mut register = rich_register();
        settle(&mut register);
        let rows = register.row_set();
        let base = register.clone();
        assert!(
            register
                .register_application(
                    &registry(),
                    application(APP_A),
                    TenantId::new("tenant-two").unwrap()
                )
                .is_err()
        );
        // Refused inside `transact`, after the working copy wrote.
        assert!(
            register
                .merge_persons(
                    &adjudicator(),
                    MergeAuthorization {
                        case: case("case-merge"),
                        continuing: subject("alice"),
                        duplicate: subject("alias"),
                        rebind: BTreeSet::new(),
                    },
                )
                .is_err()
        );
        assert!(
            register
                .leave_as(&subject("person-01"), &application(APP_A))
                .is_err()
        );
        let mut changes = Vec::new();
        register
            .take_changes(&base, &mut |row| changes.push(row))
            .unwrap();
        assert_eq!(changes, Vec::new());
        assert_eq!(register.row_set(), rows);
    }

    #[test]
    fn compromise_changes_reload_after_recovery_begins() {
        keep_touches_on_this_thread();
        let mut register = register();
        login_settled_alice(&mut register);
        let shown = alice_enrols(&mut register, 1);
        settle(&mut register);
        let mut base = register.register.clone();
        let mut model = register.row_set();
        let key = (super::RECOVERY_ATTEMPT, subject("alice").to_string());

        register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        apply(&mut model, advance(&mut register, &mut base));
        assert!(model.contains_key(&key));
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        apply(&mut model, advance(&mut register, &mut base));
        let rows = model
            .iter()
            .map(|((collection, key), (tenant, value))| RowChange {
                collection,
                key: key.clone(),
                tenant: tenant.clone(),
                value: Some(value.clone()),
            })
            .collect();
        let restored = load(rows).unwrap();
        assert!(!model.contains_key(&key));
        assert_eq!(restored.row_set(), model);
    }

    /// The row-set model: over a long random sequence of commands, applying each change set
    /// to the rows of the state it was taken against yields exactly the rows of the new state.
    #[test]
    fn change_sets_replay_onto_the_base_rows_as_the_new_state() {
        keep_touches_on_this_thread();
        let mut random = StdRng::seed_from_u64(0x005e_ed2a);
        let mut register = register();
        let mut model = register.row_set();
        settle(&mut register);
        let mut base = register.register.clone();
        let mut people: Vec<(String, &'static str, MembershipId)> = Vec::new();
        let mut shown: Vec<(String, Vec<String>)> = Vec::new();
        for step in 0..400_u64 {
            match random.gen_range(0..9) {
                0 | 1 => {
                    let who = format!("p{step}");
                    let app = if random.gen_bool(0.5) { APP_A } else { APP_B };
                    let membership = settled_person(&mut register, &who, app, &format!("u{step}"));
                    people.push((who, app, membership));
                }
                2 if !people.is_empty() => {
                    let (who, app, _) = people[random.gen_range(0..people.len())].clone();
                    let other = if app == APP_A { APP_B } else { APP_A };
                    let _ = register.join_existing(&who, other, &format!("{who}-{other}"));
                }
                3 if !people.is_empty() => {
                    let (who, app, membership) = people[random.gen_range(0..people.len())].clone();
                    if register.leave_as(&subject(&who), &application(app)).is_ok() {
                        register.close_departure_as(&membership).unwrap();
                    }
                }
                4 if !people.is_empty() => {
                    let (who, app, _) = people[random.gen_range(0..people.len())].clone();
                    let principal = oauth_login(app, &format!("provider-{step}"));
                    let _ = register.link_as(&subject(&who), &application(app), &principal);
                }
                5 if !people.is_empty() => {
                    let (who, app, membership) = people[random.gen_range(0..people.len())].clone();
                    let live = register
                        .membership(&membership)
                        .is_some_and(|record| record.state == MembershipState::Active);
                    if live {
                        let cap = register.cap_for(
                            &subject(&who),
                            Some(&application(app)),
                            SubjectSessionClass::Ordinary,
                        );
                        let material = codes(step as u8);
                        if register
                            .enroll_recovery_codes(&cap, &material, RECOVERY_BEGUN_AT)
                            .is_ok()
                        {
                            shown.push((who, material.expose_once()));
                        }
                    }
                }
                6 if !shown.is_empty() => {
                    let (who, codes) = shown.swap_remove(random.gen_range(0..shown.len()));
                    let _ = register.record_compromise(&adjudicator(), &subject(&who), "takeover");
                    let _ = register.begin_recovery_with_code(&codes[0], RECOVERY_BEGUN_AT);
                    let _ = register.complete_recovery(
                        &other_adjudicator(),
                        &subject(&who),
                        AFTER_QUARANTINE,
                    );
                }
                7 if !people.is_empty() => {
                    let (_, _, membership) = people[random.gen_range(0..people.len())].clone();
                    let _ = register.issue_invitation(
                        &provisioner(),
                        &membership,
                        &secret(step as u8),
                        tokens::NOW + step,
                    );
                }
                _ => {
                    // A refusal, then one journalled fact.
                    let _ = register.register_application(
                        &registry(),
                        application(APP_A),
                        TenantId::new("tenant-two").unwrap(),
                    );
                    flood_journal(&mut register, 1);
                }
            }
            apply(&mut model, advance(&mut register, &mut base));
            if step % 10 == 0 {
                assert_eq!(model, register.row_set(), "step {step}");
            }
        }
        assert_eq!(model, register.row_set());
        assert_eq!(load(rows_of(&register)).unwrap(), *register);
    }

    /// The row-set model past the journal bound: each further fact deletes the oldest event
    /// row, and a change set taken over many facts carries both ends of the ring.
    #[test]
    fn change_sets_replay_the_journal_ring_past_its_bound() {
        keep_touches_on_this_thread();
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        settle(&mut register);
        let mut model = register.row_set();
        let mut base = register.register.clone();
        // Chunks keep the touched sets, and so each command's clone, bounded.
        let mut remaining = MAX_RETAINED_IDENTITY_EVENTS + 600 - register.events().len();
        while remaining > 0 {
            let chunk = remaining.min(512);
            flood_journal(&mut register, chunk);
            remaining -= chunk;
            apply(&mut model, advance(&mut register, &mut base));
        }
        assert_eq!(register.events().len(), MAX_RETAINED_IDENTITY_EVENTS);
        assert_eq!(row_diff(&model, &register.row_set()), Vec::new());
        assert_eq!(load(rows_of(&register)).unwrap(), *register);
    }

    /// RFC 4231 test cases 1, 2 and 6 (a key longer than the block).
    #[test]
    fn the_handle_key_commitment_is_rfc_4231_hmac_sha256() {
        assert_eq!(
            hex::encode(hmac_sha256(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            hex::encode(hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            hex::encode(hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }
}
