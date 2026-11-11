//! Owner-presentation grants and per-membership consent revisions.
//!
//! This authority is its own sealed component: [`OwnerGrantState`] serializes to the
//! `owner_grants` bytes of [`crate::service::SealedServiceState`], is bound by the composite
//! state signature, and is budgeted separately from identity, registry and client authority.
//! Its derived byte ledger tracks the exact canonical component length so capacity checks never
//! re-serialize the grant maps.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_state::{CowMap, Depth};
use serde::{Deserialize, Serialize};

use crate::client_auth::{
    ClientAuthError, valid_registration_text, validate_consumer_identifier,
    validate_idempotency_key,
};
use crate::snapshot_capacity::{
    MAX_OWNER_GRANT_APPLICATION_BYTES, MAX_OWNER_GRANT_TENANT_BYTES, OWNER_GRANT_PARTITION_BYTES,
};

/// The only owner-grant state version restore accepts.
const OWNER_GRANT_STATE_VERSION: u8 = 1;

/// Grants one membership may hold in one application at once (lead decision 7), so one
/// membership cannot exhaust its application's grants.
pub const MAX_LIVE_OWNER_GRANTS_PER_MEMBERSHIP: usize = 64;

/// Canonical bytes of the empty component. Every non-empty component adds its entry bytes
/// plus one `,` separator per entry beyond the first in each map.
const EMPTY_COMPONENT_BYTES: usize = br#"{"version":1,"grants":{},"consent_revisions":{}}"#.len();

/// The identity epochs a grant was registered against. Reads match only the exact
/// binding: any membership transition — suspend, reactivate, supersede, terminate —
/// advances `membership_epoch`, so a grant bound before the fence never satisfies a
/// read prepared after it. Both epochs are `>= 1` in live state.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredGrantIdentityBinding {
    pub membership_epoch: u64,
    pub binding_epoch: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredOwnerPresentationGrant {
    pub grant_id: String,
    pub tenant_id: String,
    pub application_id: String,
    pub subject: String,
    pub purpose: crate::consumer::ContributionPurpose,
    pub recipient: String,
    pub period_start: u64,
    pub period_end: u64,
    pub registered_at_unix_seconds: u64,
    /// The identity fence this grant consented under.
    pub identity: StoredGrantIdentityBinding,
}

/// Borrowed parameters of one owner-presentation-grant match: the tenant, application and
/// grant id segments of the lookup key plus the subject, purpose, recipient, period and
/// current membership epochs a caller asks the grant to cover. `period` is `(start, end)`
/// in unix seconds and matches only when the stored grant's period *contains* it — a
/// widened read is refused, never silently clipped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OwnerPresentationGrantQuery<'a> {
    pub(crate) tenant_id: &'a str,
    pub(crate) application_id: &'a str,
    pub(crate) subject: &'a str,
    pub(crate) grant_id: &'a str,
    pub(crate) purpose: crate::consumer::ContributionPurpose,
    pub(crate) recipient: &'a str,
    pub(crate) period: (u64, u64),
    /// Live `membership_epoch`/`binding_epoch` of the membership the subject handle
    /// resolves to at call time. A grant whose stored binding differs does not match.
    pub(crate) membership_epoch: u64,
    pub(crate) binding_epoch: u64,
}

/// The sealed owner-grant component.
///
/// `grants` holds standalone owner presentation grants authorizing passport projection reads
/// even before a matching claim is submitted, keyed
/// `{tenant}\u{1f}{application}\u{1f}{grant_id}`. `consent_revisions` holds bounded
/// per-membership monotonic consent revisions, keyed
/// `{tenant}\u{1f}{application}\u{1f}{subject-handle}`. Every effective grant mutation —
/// including the first — advances the membership's revision, so a stale create or lifecycle
/// request cannot revive consent after withdrawal, supersession, or reclamation. Revision
/// entries persist after their grants are withdrawn and are reclaimed only with the
/// membership itself.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerGrantState {
    version: u8,
    #[serde(deserialize_with = "crate::client_auth::cow::map_three")]
    grants: CowMap<String, StoredOwnerPresentationGrant>,
    #[serde(deserialize_with = "crate::client_auth::cow::map_three")]
    consent_revisions: CowMap<String, u64>,
}

impl Default for OwnerGrantState {
    fn default() -> Self {
        Self {
            version: OWNER_GRANT_STATE_VERSION,
            grants: CowMap::with_depth(Depth::Three),
            consent_revisions: CowMap::with_depth(Depth::Three),
        }
    }
}

/// Derived byte ledger: canonical entry bytes per `(tenant, application)` scope and per
/// tenant summed over grant and consent-revision entries, the full canonical component
/// length in `total_bytes`, and the revision-entry slice in `revision_bytes` so the grant
/// map's entry sum stays recoverable. Exact against the serialized component; maintained
/// incrementally on mutation and rebuilt by restore validation, never persisted.
#[derive(Clone, Debug, Eq, PartialEq)]
struct OwnerGrantLedger {
    scope_bytes: BTreeMap<String, usize>,
    tenant_bytes: BTreeMap<String, usize>,
    total_bytes: usize,
    revision_bytes: usize,
}

impl Default for OwnerGrantLedger {
    fn default() -> Self {
        Self {
            scope_bytes: BTreeMap::new(),
            tenant_bytes: BTreeMap::new(),
            total_bytes: EMPTY_COMPONENT_BYTES,
            revision_bytes: 0,
        }
    }
}

impl OwnerGrantLedger {
    /// Add `entry_bytes` to the scope and tenant ledgers.
    fn charge(&mut self, scope_key: &str, tenant_id: &str, entry_bytes: usize) {
        *self.scope_bytes.entry(scope_key.to_owned()).or_insert(0) += entry_bytes;
        *self.tenant_bytes.entry(tenant_id.to_owned()).or_insert(0) += entry_bytes;
    }

    /// Remove `entry_bytes` from the scope and tenant ledgers; zeroed rows prune so the
    /// ledger stays minimal.
    fn discharge(
        &mut self,
        scope_key: &str,
        tenant_id: &str,
        entry_bytes: usize,
    ) -> Result<(), ClientAuthError> {
        for (map, key) in [
            (&mut self.scope_bytes, scope_key),
            (&mut self.tenant_bytes, tenant_id),
        ] {
            if let Some(bytes) = map.get_mut(key) {
                *bytes = bytes
                    .checked_sub(entry_bytes)
                    .ok_or(ClientAuthError::InvalidOperation)?;
            }
        }
        for (map, key) in [
            (&mut self.scope_bytes, scope_key),
            (&mut self.tenant_bytes, tenant_id),
        ] {
            if map.get(key) == Some(&0) {
                map.remove(key);
            }
        }
        Ok(())
    }

    /// The grant map's entry sum: the full component minus framing and revision entries.
    fn grant_entry_bytes(
        &self,
        grant_count: usize,
        revision_count: usize,
    ) -> Result<usize, ClientAuthError> {
        self.total_bytes
            .checked_sub(framing_bytes(grant_count, revision_count)?)
            .and_then(|bytes| bytes.checked_sub(self.revision_bytes))
            .ok_or(ClientAuthError::InvalidOperation)
    }
}

/// Owner-grant authority: the sealed state plus what is derived from it — the byte ledger and
/// the grant keys each membership holds, keyed like its consent revision
/// (`{tenant}\u{1f}{application}\u{1f}{subject-handle}`). Neither is serialised or a row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnerGrantAuthority {
    state: OwnerGrantState,
    ledger: OwnerGrantLedger,
    memberships: CowMap<String, BTreeSet<String>>,
}

impl Default for OwnerGrantAuthority {
    fn default() -> Self {
        Self::new()
    }
}

impl OwnerGrantAuthority {
    pub fn new() -> Self {
        Self {
            state: OwnerGrantState::default(),
            ledger: OwnerGrantLedger::default(),
            memberships: CowMap::with_depth(Depth::Three),
        }
    }

    /// Every public mutating entry point runs through here. Each proves every refusal before
    /// its first write; under test this is asserted, and so is that a successful command's
    /// targeted change set equals the full row diff, its membership index a fresh rebuild, and
    /// the row loader its restore (`owner_grants_rows`).
    fn command<T>(
        &mut self,
        run: impl FnOnce(&mut Self) -> Result<T, ClientAuthError>,
    ) -> Result<T, ClientAuthError> {
        #[cfg(test)]
        let before = self.clone();
        let outcome = run(self);
        // Index touches are never rows.
        self.memberships.take_dirty();
        #[cfg(test)]
        self.assert_change_capture(&before, outcome.as_ref().err());
        outcome
    }

    /// Restore a decoded component: the one validation path of the sealed restore and the row
    /// loader. Only version 1 restores; every retained byte must fit the same scope, tenant
    /// and component quotas live admission enforces; every grant's membership must have a
    /// consent revision and hold at most [`MAX_LIVE_OWNER_GRANTS_PER_MEMBERSHIP`] grants.
    pub(crate) fn restore(state: OwnerGrantState) -> Result<Self, ClientAuthError> {
        if state.version != OWNER_GRANT_STATE_VERSION {
            return Err(ClientAuthError::UnsupportedStateVersion);
        }
        let ledger = owner_grant_state_ledger(&state)?;
        let memberships = membership_index(&state);
        // Order-insensitive: every violation refuses with the same error.
        if memberships.unordered_iter().any(|(membership, grants)| {
            grants.len() > MAX_LIVE_OWNER_GRANTS_PER_MEMBERSHIP
                || !state.consent_revisions.contains_key(membership)
        }) {
            return Err(ClientAuthError::InvalidOperation);
        }
        Ok(Self {
            state,
            ledger,
            memberships,
        })
    }

    fn index_grant(&mut self, key: &str, grant: &StoredOwnerPresentationGrant) {
        self.memberships
            .get_or_insert_with(owner_grant_membership_key(grant), BTreeSet::new)
            .insert(key.to_owned());
    }

    fn unindex_grant(&mut self, key: &str, grant: &StoredOwnerPresentationGrant) {
        let membership = owner_grant_membership_key(grant);
        let emptied = self.memberships.get_mut(&membership).is_some_and(|grants| {
            grants.remove(key);
            grants.is_empty()
        });
        if emptied {
            self.memberships.remove(&membership);
        }
    }

    /// The canonical sealed component bytes of the legacy composite (tests only until R8
    /// phase 6 deletes the byte ledger).
    #[cfg(test)]
    pub(crate) fn write_snapshot(&self, writer: impl std::io::Write) -> serde_json::Result<()> {
        serde_json::to_writer(writer, &self.state)
    }

    /// Exact length of [`Self::write_snapshot`]'s output, in O(1) from the ledger.
    #[cfg(test)]
    pub(crate) fn serialized_len(&self) -> usize {
        self.ledger.total_bytes
    }

    /// Admit one owner-presented grant into its `(tenant, application)` scope. A grant id
    /// repeats freely across applications — the scope segments of the key make them
    /// independent registrations — while the same id re-presented inside one scope must
    /// bind identical meaning.
    ///
    /// The call is a compare-and-swap on the subject membership's consent ledger:
    /// `expected_consent_revision` must equal the membership's current revision (an
    /// absent ledger entry reads as 0). Every effective registration — including the
    /// first — advances the revision exactly once, so a replay of a withdrawn,
    /// superseded, or membership-reclaimed consent refuses with
    /// [`ClientAuthError::OwnerGrantStale`] rather than reviving it. An exact replay of
    /// the stored tuple *and* identity binding is consent-neutral by construction and
    /// returns the current revision without advancing it.
    ///
    /// New grants are bounded: the insert refuses, mutating nothing, when the membership
    /// already holds [`MAX_LIVE_OWNER_GRANTS_PER_MEMBERSHIP`] grants, or when grant and
    /// revision entries together would push their scope past
    /// [`MAX_OWNER_GRANT_APPLICATION_BYTES`], their tenant past
    /// [`MAX_OWNER_GRANT_TENANT_BYTES`], or the whole canonical component past
    /// [`OWNER_GRANT_PARTITION_BYTES`]. Retained grants are never evicted; capacity is
    /// refused at admission instead.
    ///
    /// Returns the consent revision after the operation — the only value the caller may
    /// next offer as `expected_consent_revision` for this membership.
    pub(crate) fn insert_owner_presentation_grant(
        &mut self,
        grant: StoredOwnerPresentationGrant,
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        self.command(|this| {
            this.insert_owner_presentation_grant_now(grant, expected_consent_revision)
        })
    }

    fn insert_owner_presentation_grant_now(
        &mut self,
        grant: StoredOwnerPresentationGrant,
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        validate_restored_owner_grant(&grant)?;
        let key = owner_grant_key(&grant);
        if let Some(existing) = self.state.grants.get(&key) {
            let identical = existing.subject == grant.subject
                && existing.application_id == grant.application_id
                && existing.purpose == grant.purpose
                && existing.recipient == grant.recipient
                && existing.period_start == grant.period_start
                && existing.period_end == grant.period_end;
            if identical && existing.identity == grant.identity {
                // Consent-neutral replay: the caller already holds this consent, so no
                // expected-revision check and no advance — just the current revision.
                return Ok(self.owner_grant_consent_revision(
                    &grant.tenant_id,
                    &grant.application_id,
                    &grant.subject,
                ));
            }
            // A tuple or re-binding change under the same grant id is a lifecycle term
            // change: the caller must supersede explicitly.
            return Err(ClientAuthError::InvalidGrant);
        }
        let entry_bytes = owner_grant_entry_bytes(&key, &grant)?;
        let next_revision = self.apply_owner_grant_delta(OwnerGrantDelta {
            tenant_id: &grant.tenant_id,
            application_id: &grant.application_id,
            subject: &grant.subject,
            expected_consent_revision,
            grant_entry_added: Some(entry_bytes),
            grant_entry_removed: 0,
        })?;
        self.index_grant(&key, &grant);
        self.state.grants.insert(key, grant);
        Ok(next_revision)
    }

    /// Withdraw one stored grant and advance the subject membership's consent revision.
    /// Withdrawal is identity-free: it works on suspended or terminal-bound grants because
    /// revocation is never a term change.
    pub(crate) fn withdraw_owner_presentation_grant(
        &mut self,
        tenant_id: &str,
        application_id: &str,
        grant_id: &str,
        subject: &str,
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        self.command(|this| {
            this.withdraw_owner_presentation_grant_now(
                tenant_id,
                application_id,
                grant_id,
                subject,
                expected_consent_revision,
            )
        })
    }

    fn withdraw_owner_presentation_grant_now(
        &mut self,
        tenant_id: &str,
        application_id: &str,
        grant_id: &str,
        subject: &str,
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        let key = format!("{tenant_id}\u{1f}{application_id}\u{1f}{grant_id}");
        let grant = self
            .state
            .grants
            .get(&key)
            .ok_or(ClientAuthError::InvalidGrant)?;
        if grant.subject != subject {
            return Err(ClientAuthError::InvalidGrant);
        }
        let entry_bytes = owner_grant_entry_bytes(&key, grant)?;
        let next_revision = self.apply_owner_grant_delta(OwnerGrantDelta {
            tenant_id,
            application_id,
            subject,
            expected_consent_revision,
            grant_entry_added: None,
            grant_entry_removed: entry_bytes,
        })?;
        if let Some(removed) = self.state.grants.remove(&key) {
            self.unindex_grant(&key, &removed);
        }
        Ok(next_revision)
    }

    /// Replace one stored grant's terms wholesale and rebind it to the caller-admitted
    /// membership epochs. The caller validates admission and supplies the binding; the
    /// consent revision still applies, so a supersede replayed from a stale witness
    /// refuses rather than resurrecting superseded terms.
    pub(crate) fn supersede_owner_presentation_grant(
        &mut self,
        grant: StoredOwnerPresentationGrant,
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        self.command(|this| {
            this.supersede_owner_presentation_grant_now(grant, expected_consent_revision)
        })
    }

    fn supersede_owner_presentation_grant_now(
        &mut self,
        grant: StoredOwnerPresentationGrant,
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        validate_restored_owner_grant(&grant)?;
        let key = owner_grant_key(&grant);
        let existing = self
            .state
            .grants
            .get(&key)
            .ok_or(ClientAuthError::InvalidGrant)?;
        if existing.subject != grant.subject {
            return Err(ClientAuthError::InvalidGrant);
        }
        let old_entry_bytes = owner_grant_entry_bytes(&key, existing)?;
        let new_entry_bytes = owner_grant_entry_bytes(&key, &grant)?;
        let next_revision = self.apply_owner_grant_delta(OwnerGrantDelta {
            tenant_id: &grant.tenant_id,
            application_id: &grant.application_id,
            subject: &grant.subject,
            expected_consent_revision,
            grant_entry_added: Some(new_entry_bytes),
            grant_entry_removed: old_entry_bytes,
        })?;
        self.state.grants.insert(key, grant);
        Ok(next_revision)
    }

    /// Narrow one stored grant's coverage to a strict sub-period of its stored period.
    /// Purpose, recipient and identity binding stay untouched — narrowing can never
    /// widen consent — so no re-admission is required; the revision still advances
    /// because effective consent changed.
    pub(crate) fn narrow_owner_presentation_grant(
        &mut self,
        tenant_id: &str,
        application_id: &str,
        grant_id: &str,
        subject: &str,
        period: (u64, u64),
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        self.command(|this| {
            this.narrow_owner_presentation_grant_now(
                tenant_id,
                application_id,
                grant_id,
                subject,
                period,
                expected_consent_revision,
            )
        })
    }

    fn narrow_owner_presentation_grant_now(
        &mut self,
        tenant_id: &str,
        application_id: &str,
        grant_id: &str,
        subject: &str,
        period: (u64, u64),
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        if period.0 > period.1 {
            return Err(ClientAuthError::InvalidGrant);
        }
        let key = format!("{tenant_id}\u{1f}{application_id}\u{1f}{grant_id}");
        let grant = self
            .state
            .grants
            .get(&key)
            .ok_or(ClientAuthError::InvalidGrant)?;
        if grant.subject != subject
            || period.0 < grant.period_start
            || period.1 > grant.period_end
            || (period.0 == grant.period_start && period.1 == grant.period_end)
        {
            return Err(ClientAuthError::InvalidGrant);
        }
        let old_entry_bytes = owner_grant_entry_bytes(&key, grant)?;
        let narrowed = StoredOwnerPresentationGrant {
            period_start: period.0,
            period_end: period.1,
            ..grant.clone()
        };
        let new_entry_bytes = owner_grant_entry_bytes(&key, &narrowed)?;
        let next_revision = self.apply_owner_grant_delta(OwnerGrantDelta {
            tenant_id,
            application_id,
            subject,
            expected_consent_revision,
            grant_entry_added: Some(new_entry_bytes),
            grant_entry_removed: old_entry_bytes,
        })?;
        self.state.grants.insert(key, narrowed);
        Ok(next_revision)
    }

    /// The subject membership's current consent revision — 0 when nothing has ever been
    /// granted under it. Callers freeze this into read witnesses so a consent change
    /// mid-read is refused, not silently straddled.
    pub(crate) fn owner_grant_consent_revision(
        &self,
        tenant_id: &str,
        application_id: &str,
        subject: &str,
    ) -> u64 {
        let revision_key = owner_grant_consent_key(tenant_id, application_id, subject);
        *self
            .state
            .consent_revisions
            .get(&revision_key)
            .unwrap_or(&0)
    }

    /// Reclaim every grant and the consent-revision ledger entry belonging to one
    /// membership, in the same staged mutation that transitions it terminal. Every byte
    /// value and ledger discharge is validated before any mutation, so a serialization
    /// failure or a ledger imbalance refuses without leaving a partial reclamation behind.
    pub(crate) fn reclaim_owner_grants_for_membership(
        &mut self,
        tenant_id: &str,
        application_id: &str,
        subject: &str,
    ) -> Result<usize, ClientAuthError> {
        self.command(|this| {
            this.reclaim_owner_grants_for_membership_now(tenant_id, application_id, subject)
        })
    }

    fn reclaim_owner_grants_for_membership_now(
        &mut self,
        tenant_id: &str,
        application_id: &str,
        subject: &str,
    ) -> Result<usize, ClientAuthError> {
        let scope_key = owner_grant_scope_key(tenant_id, application_id);
        let revision_key = owner_grant_consent_key(tenant_id, application_id, subject);
        let mut removals: Vec<(String, usize)> = Vec::new();
        for key in self.memberships.get(&revision_key).into_iter().flatten() {
            let grant = self
                .state
                .grants
                .get(key)
                .ok_or(ClientAuthError::InvalidOperation)?;
            removals.push((key.clone(), owner_grant_entry_bytes(key, grant)?));
        }
        let revision_entry = self
            .state
            .consent_revisions
            .get(&revision_key)
            .copied()
            .map(|revision| owner_grant_revision_entry_bytes(&revision_key, revision))
            .transpose()?;

        let grant_count = self.state.grants.len();
        let revision_count = self.state.consent_revisions.len();
        let removed_grant_bytes = removals
            .iter()
            .try_fold(0_usize, |sum, (_, bytes)| sum.checked_add(*bytes))
            .ok_or(ClientAuthError::InvalidOperation)?;
        let removed_revision_bytes = revision_entry.unwrap_or(0);
        let removed_bytes = removed_grant_bytes
            .checked_add(removed_revision_bytes)
            .ok_or(ClientAuthError::InvalidOperation)?;
        let grant_sum = self
            .ledger
            .grant_entry_bytes(grant_count, revision_count)?
            .checked_sub(removed_grant_bytes)
            .ok_or(ClientAuthError::InvalidOperation)?;
        let revision_sum = self
            .ledger
            .revision_bytes
            .checked_sub(removed_revision_bytes)
            .ok_or(ClientAuthError::InvalidOperation)?;
        let total_bytes = framing_bytes(
            grant_count - removals.len(),
            revision_count - usize::from(revision_entry.is_some()),
        )?
        .checked_add(grant_sum)
        .and_then(|bytes| bytes.checked_add(revision_sum))
        .ok_or(ClientAuthError::InvalidOperation)?;
        if removed_bytes > 0
            && [
                self.ledger.scope_bytes.get(&scope_key),
                self.ledger.tenant_bytes.get(tenant_id),
            ]
            .into_iter()
            .any(|charged| charged.is_none_or(|charged| *charged < removed_bytes))
        {
            return Err(ClientAuthError::InvalidOperation);
        }

        let reclaimed = removals.len();
        for (key, _) in &removals {
            self.state.grants.remove(key);
        }
        self.memberships.remove(&revision_key);
        if revision_entry.is_some() {
            self.state.consent_revisions.remove(&revision_key);
        }
        if removed_bytes > 0 {
            self.ledger
                .discharge(&scope_key, tenant_id, removed_bytes)?;
        }
        self.ledger.total_bytes = total_bytes;
        self.ledger.revision_bytes = revision_sum;
        Ok(reclaimed)
    }

    /// Read one stored grant for the inspection route without mutating anything.
    /// The returned revision is always the membership's *current* one — also when the
    /// grant is absent — so a caller can author a compare-and-swap against it.
    pub(crate) fn inspect_owner_presentation_grant(
        &self,
        tenant_id: &str,
        application_id: &str,
        grant_id: &str,
        subject: &str,
    ) -> (Option<&StoredOwnerPresentationGrant>, u64) {
        let key = format!("{tenant_id}\u{1f}{application_id}\u{1f}{grant_id}");
        let grant = self.state.grants.get(&key);
        (
            grant.filter(|grant| grant.subject == subject),
            self.owner_grant_consent_revision(tenant_id, application_id, subject),
        )
    }

    /// Whether `application_id` retains a standalone grant in `tenant_id` covering this
    /// subject, purpose and recipient, a stored period that *contains* the requested one,
    /// and an identity binding that exactly equals the caller's current membership
    /// epochs. The application binds the lookup key itself: a grant other applications
    /// registered under the same tenant and grant id neither matches nor conflicts here.
    pub(crate) fn matches_owner_presentation_grant(
        &self,
        query: OwnerPresentationGrantQuery<'_>,
    ) -> bool {
        let key = format!(
            "{}\u{1f}{}\u{1f}{}",
            query.tenant_id, query.application_id, query.grant_id
        );
        self.state.grants.get(&key).is_some_and(|grant| {
            grant.application_id == query.application_id
                && grant.subject == query.subject
                && grant.purpose == query.purpose
                && grant.recipient == query.recipient
                && grant.period_start <= query.period.0
                && grant.period_end >= query.period.1
                && grant.identity.membership_epoch == query.membership_epoch
                && grant.identity.binding_epoch == query.binding_epoch
        })
    }

    /// Apply one CAS'd grant mutation atomically: check the expected consent revision,
    /// verify scope/tenant/component headroom over the post-mutation ledger sums, then
    /// advance the revision and reconcile every byte ledger. The caller performs the
    /// map-level grant change itself after this returns.
    fn apply_owner_grant_delta(
        &mut self,
        delta: OwnerGrantDelta<'_>,
    ) -> Result<u64, ClientAuthError> {
        let revision_key =
            owner_grant_consent_key(delta.tenant_id, delta.application_id, delta.subject);
        let current_entry = self.state.consent_revisions.get(&revision_key).copied();
        let current = current_entry.unwrap_or(0);
        if delta.expected_consent_revision != current {
            return Err(ClientAuthError::OwnerGrantStale);
        }
        if delta.grant_entry_added.is_some()
            && delta.grant_entry_removed == 0
            && self
                .memberships
                .get(&revision_key)
                .is_some_and(|grants| grants.len() >= MAX_LIVE_OWNER_GRANTS_PER_MEMBERSHIP)
        {
            return Err(ClientAuthError::OwnerGrantCapacity);
        }
        let next_revision = current
            .checked_add(1)
            .ok_or(ClientAuthError::OwnerGrantStale)?;
        let revision_old_bytes = current_entry
            .map(|revision| owner_grant_revision_entry_bytes(&revision_key, revision))
            .transpose()?
            .unwrap_or(0);
        let revision_new_bytes = owner_grant_revision_entry_bytes(&revision_key, next_revision)?;

        // Post-mutation counts, entry sums and full component length, computed before any
        // map or ledger changes.
        let grant_count = self.state.grants.len();
        let revision_count = self.state.consent_revisions.len();
        let grant_added = delta.grant_entry_added.unwrap_or(0);
        let grant_sum = self
            .ledger
            .grant_entry_bytes(grant_count, revision_count)?
            .checked_add(grant_added)
            .and_then(|bytes| bytes.checked_sub(delta.grant_entry_removed))
            .ok_or(ClientAuthError::InvalidOperation)?;
        let revision_sum = self
            .ledger
            .revision_bytes
            .checked_sub(revision_old_bytes)
            .and_then(|bytes| bytes.checked_add(revision_new_bytes))
            .ok_or(ClientAuthError::InvalidOperation)?;
        let proposed_grant_count = match (
            delta.grant_entry_added.is_some(),
            delta.grant_entry_removed > 0,
        ) {
            (true, false) => grant_count.checked_add(1),
            (false, true) => grant_count.checked_sub(1),
            _ => Some(grant_count),
        }
        .ok_or(ClientAuthError::InvalidOperation)?;
        let proposed_revision_count = revision_count
            .checked_add(usize::from(current_entry.is_none()))
            .ok_or(ClientAuthError::InvalidOperation)?;
        let total_bytes = framing_bytes(proposed_grant_count, proposed_revision_count)?
            .checked_add(grant_sum)
            .and_then(|bytes| bytes.checked_add(revision_sum))
            .ok_or(ClientAuthError::InvalidOperation)?;
        let scope_key = owner_grant_scope_key(delta.tenant_id, delta.application_id);
        let scope_delta = grant_added as i128 - delta.grant_entry_removed as i128
            + (revision_new_bytes as i128 - revision_old_bytes as i128);
        let scope_bytes = (*self.ledger.scope_bytes.get(&scope_key).unwrap_or(&0) as i128)
            .checked_add(scope_delta)
            .filter(|bytes| *bytes >= 0)
            .ok_or(ClientAuthError::InvalidOperation)? as usize;
        let tenant_bytes = (*self.ledger.tenant_bytes.get(delta.tenant_id).unwrap_or(&0) as i128)
            .checked_add(scope_delta)
            .filter(|bytes| *bytes >= 0)
            .ok_or(ClientAuthError::InvalidOperation)? as usize;
        if scope_bytes > MAX_OWNER_GRANT_APPLICATION_BYTES
            || tenant_bytes > MAX_OWNER_GRANT_TENANT_BYTES
            || total_bytes > OWNER_GRANT_PARTITION_BYTES
        {
            return Err(ClientAuthError::OwnerGrantCapacity);
        }

        // Mutation: the revision map write is infallible; byte-ledger moves were already
        // proven by the candidate sums above.
        self.state
            .consent_revisions
            .insert(revision_key, next_revision);
        if delta.grant_entry_removed > 0 {
            self.ledger
                .discharge(&scope_key, delta.tenant_id, delta.grant_entry_removed)?;
        }
        if let Some(added) = delta.grant_entry_added {
            self.ledger.charge(&scope_key, delta.tenant_id, added);
        }
        if revision_new_bytes > revision_old_bytes {
            self.ledger.charge(
                &scope_key,
                delta.tenant_id,
                revision_new_bytes - revision_old_bytes,
            );
        } else if revision_old_bytes > revision_new_bytes {
            self.ledger.discharge(
                &scope_key,
                delta.tenant_id,
                revision_old_bytes - revision_new_bytes,
            )?;
        }
        self.ledger.total_bytes = total_bytes;
        self.ledger.revision_bytes = revision_sum;
        Ok(next_revision)
    }
}

/// Canonical bytes of the component apart from its map entries: the empty component plus
/// one `,` separator between consecutive entries of each map.
fn framing_bytes(grant_count: usize, revision_count: usize) -> Result<usize, ClientAuthError> {
    EMPTY_COMPONENT_BYTES
        .checked_add(grant_count.saturating_sub(1))
        .and_then(|bytes| bytes.checked_add(revision_count.saturating_sub(1)))
        .ok_or(ClientAuthError::InvalidOperation)
}

fn validate_restored_owner_grant(
    grant: &StoredOwnerPresentationGrant,
) -> Result<(), ClientAuthError> {
    if validate_idempotency_key(&grant.grant_id).is_err()
        || validate_consumer_identifier(&grant.tenant_id).is_err()
        || validate_consumer_identifier(&grant.application_id).is_err()
        || !valid_registration_text(&grant.subject, 512)
        || !valid_registration_text(&grant.recipient, 512)
        || grant.period_start > grant.period_end
        // A zero epoch can never be produced by the identity registry's checked
        // advance; a stored zero is a corrupt or hand-built binding.
        || grant.identity.membership_epoch == 0
        || grant.identity.binding_epoch == 0
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    Ok(())
}

/// Sealed-map key for one grant: `{tenant}\u{1f}{application}\u{1f}{grant_id}`. Tenant,
/// application and grant id all carry identifier profiles that refuse `\u{1f}`, so the
/// segments can never be spoofed across fields.
fn owner_grant_key(grant: &StoredOwnerPresentationGrant) -> String {
    format!(
        "{}\u{1f}{}\u{1f}{}",
        grant.tenant_id, grant.application_id, grant.grant_id
    )
}

/// The consent-revision key of the membership a grant belongs to.
fn owner_grant_membership_key(grant: &StoredOwnerPresentationGrant) -> String {
    owner_grant_consent_key(&grant.tenant_id, &grant.application_id, &grant.subject)
}

/// Each membership's grant keys, from the grants alone.
fn membership_index(state: &OwnerGrantState) -> CowMap<String, BTreeSet<String>> {
    let mut memberships: CowMap<String, BTreeSet<String>> = CowMap::with_depth(Depth::Three);
    // Order-insensitive fold: a set per membership.
    for (key, grant) in state.grants.unordered_iter() {
        memberships
            .get_or_insert_with(owner_grant_membership_key(grant), BTreeSet::new)
            .insert(key.clone());
    }
    memberships.take_dirty();
    memberships
}

fn owner_grant_scope_key(tenant_id: &str, application_id: &str) -> String {
    format!("{tenant_id}\u{1f}{application_id}")
}

/// Sealed-map key for the subject membership's consent ledger:
/// `{tenant}\u{1f}{application}\u{1f}{subject-handle}`. The handle is membership-scoped
/// text rather than an identifier; `parse_owner_grant_consent_key` is the only inverse.
fn owner_grant_consent_key(tenant_id: &str, application_id: &str, subject: &str) -> String {
    format!("{tenant_id}\u{1f}{application_id}\u{1f}{subject}")
}

/// Split a consent-ledger key back into `(tenant, application, subject)`. Tenant and
/// application never contain `\u{1f}` (identifier profile), so the first two splits are
/// exact; the subject handle may not contain `\u{1f}` by construction of
/// `owner_grant_consent_key`'s callers, and this parse refuses any third separator so a
/// forged key segment can never alias another membership.
fn parse_owner_grant_consent_key(key: &str) -> Option<(&str, &str, &str)> {
    let mut parts = key.split('\u{1f}');
    let tenant_id = parts.next()?;
    let application_id = parts.next()?;
    let subject = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    Some((tenant_id, application_id, subject))
}

/// Bytes one consent-ledger entry contributes to the canonical seal: the key serialized
/// as a JSON string plus `:` plus the revision's decimal digits. Same model as
/// `owner_grant_entry_bytes`; the revision's digit width changes when it crosses a
/// power of ten, so byte accounting recomputes on every advance.
fn owner_grant_revision_entry_bytes(key: &str, revision: u64) -> Result<usize, ClientAuthError> {
    let mut meter = crate::snapshot_capacity::Budget::new(usize::MAX);
    serde_json::to_writer(&mut meter, key)
        .and_then(|()| serde_json::to_writer(&mut meter, &revision))
        .map_err(|_| ClientAuthError::InvalidOperation)?;
    Ok(meter.used() + 1)
}

/// One caller-requested mutation of the owner-grant maps: the subject membership the CAS
/// fences, the serialized grant-entry bytes being added and removed. `grant_entry_added`
/// `Some` combined with a nonzero `grant_entry_removed` replaces the row in place;
/// `None` means pure removal (withdraw); `Some` with zero removed is insertion.
struct OwnerGrantDelta<'a> {
    tenant_id: &'a str,
    application_id: &'a str,
    subject: &'a str,
    expected_consent_revision: u64,
    grant_entry_added: Option<usize>,
    grant_entry_removed: usize,
}

/// Rebuild the byte ledger over the whole component — grant rows and consent-revision
/// entries alike — re-validating every key, then refuse anything over the quotas live
/// admission enforces. Revision keys must parse into valid tenant/application identifiers
/// plus a subject that is plausible registration text; anything else is a corrupt or
/// foreign state.
fn owner_grant_state_ledger(state: &OwnerGrantState) -> Result<OwnerGrantLedger, ClientAuthError> {
    let mut ledger = OwnerGrantLedger::default();
    let grant_bytes = charge_restored_grants(&mut ledger, &state.grants)?;
    let mut revision_bytes = 0_usize;
    // Order-insensitive: sums, and every malformed entry refuses with the same error.
    for (key, revision) in state.consent_revisions.unordered_iter() {
        let Some((tenant_id, application_id, subject)) = parse_owner_grant_consent_key(key) else {
            return Err(ClientAuthError::InvalidOperation);
        };
        if validate_consumer_identifier(tenant_id).is_err()
            || validate_consumer_identifier(application_id).is_err()
            || !valid_registration_text(subject, 512)
        {
            return Err(ClientAuthError::InvalidOperation);
        }
        let entry_bytes = owner_grant_revision_entry_bytes(key, *revision)?;
        ledger.charge(
            &owner_grant_scope_key(tenant_id, application_id),
            tenant_id,
            entry_bytes,
        );
        revision_bytes = revision_bytes
            .checked_add(entry_bytes)
            .ok_or(ClientAuthError::InvalidOperation)?;
    }
    ledger.total_bytes = framing_bytes(state.grants.len(), state.consent_revisions.len())?
        .checked_add(grant_bytes)
        .and_then(|bytes| bytes.checked_add(revision_bytes))
        .ok_or(ClientAuthError::InvalidOperation)?;
    ledger.revision_bytes = revision_bytes;
    if ledger.total_bytes > OWNER_GRANT_PARTITION_BYTES
        || ledger
            .scope_bytes
            .values()
            .any(|bytes| *bytes > MAX_OWNER_GRANT_APPLICATION_BYTES)
        || ledger
            .tenant_bytes
            .values()
            .any(|bytes| *bytes > MAX_OWNER_GRANT_TENANT_BYTES)
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    Ok(ledger)
}

/// Bytes one map entry contributes to the canonical seal: the key serialized as a JSON
/// string plus `:` plus the grant's own serialized object. The key is serialized, not
/// measured with `len()`: each `\u{1f}` separator escapes to six bytes on the wire.
fn owner_grant_entry_bytes(
    key: &str,
    grant: &StoredOwnerPresentationGrant,
) -> Result<usize, ClientAuthError> {
    let mut meter = crate::snapshot_capacity::Budget::new(usize::MAX);
    serde_json::to_writer(&mut meter, key)
        .and_then(|()| serde_json::to_writer(&mut meter, grant))
        .map_err(|_| ClientAuthError::InvalidOperation)?;
    Ok(meter.used() + 1)
}

/// Charge every restored grant to the scope/tenant ledgers, re-validating each key and
/// grant, and return the grant map's entry sum. Strict three-segment keys only: anything
/// else is a corrupt or foreign state.
fn charge_restored_grants(
    ledger: &mut OwnerGrantLedger,
    grants: &CowMap<String, StoredOwnerPresentationGrant>,
) -> Result<usize, ClientAuthError> {
    let mut grant_bytes = 0_usize;
    // Order-insensitive: sums, and every malformed grant refuses with the same error.
    for (key, grant) in grants.unordered_iter() {
        if *key != owner_grant_key(grant) {
            return Err(ClientAuthError::InvalidOperation);
        }
        validate_restored_owner_grant(grant)?;
        let entry_bytes = owner_grant_entry_bytes(key, grant)?;
        ledger.charge(
            &owner_grant_scope_key(&grant.tenant_id, &grant.application_id),
            &grant.tenant_id,
            entry_bytes,
        );
        grant_bytes = grant_bytes
            .checked_add(entry_bytes)
            .ok_or(ClientAuthError::InvalidOperation)?;
    }
    Ok(grant_bytes)
}

#[cfg(test)]
mod owner_grant_isolation_tests {
    #![allow(clippy::field_reassign_with_default, clippy::unwrap_used)]
    use super::*;

    fn grant(application: &str, grant_id: &str, recipient: &str) -> StoredOwnerPresentationGrant {
        StoredOwnerPresentationGrant {
            grant_id: grant_id.to_owned(),
            tenant_id: "tenant".to_owned(),
            application_id: application.to_owned(),
            subject: "subject".to_owned(),
            purpose: crate::consumer::ContributionPurpose::LivingRecord,
            recipient: recipient.to_owned(),
            period_start: 10,
            period_end: 20,
            registered_at_unix_seconds: 100,
            identity: StoredGrantIdentityBinding {
                membership_epoch: 1,
                binding_epoch: 1,
            },
        }
    }

    /// Grant ids of fixed 128-byte width (the idempotency-key ceiling) make per-entry byte
    /// metering deterministic: quota pressure is exercised by repetition, since the
    /// subject/recipient text fields cap at 512 bytes each.
    fn wide_grant(application: &str, index: usize) -> StoredOwnerPresentationGrant {
        wide_grant_in("tenant", application, index)
    }

    /// Capacity probes give every grant its own subject so each insert is the first
    /// consent under that membership — `expected_consent_revision = 0` always matches
    /// and a fresh revision row costs only a few bytes per entry.
    fn wide_grant_in(
        tenant: &str,
        application: &str,
        index: usize,
    ) -> StoredOwnerPresentationGrant {
        let mut grant = grant(
            application,
            &format!("grant-{index:04}-{}", "k".repeat(117)),
            &"r".repeat(512),
        );
        grant.subject = format!("{index:08}{}", "s".repeat(504));
        grant.tenant_id = tenant.to_owned();
        grant
    }

    /// The matching predicate at a grant's canonical tuple and stored identity binding:
    /// the application segment binds the lookup key, the stored period must contain the
    /// queried one, and the epochs must equal the binding — so only the scope and
    /// membership instance that registered the grant can satisfy it.
    fn matches(authority: &OwnerGrantAuthority, grant: &StoredOwnerPresentationGrant) -> bool {
        authority.matches_owner_presentation_grant(OwnerPresentationGrantQuery {
            tenant_id: &grant.tenant_id,
            application_id: &grant.application_id,
            subject: &grant.subject,
            grant_id: &grant.grant_id,
            purpose: grant.purpose,
            recipient: &grant.recipient,
            period: (grant.period_start, grant.period_end),
            membership_epoch: grant.identity.membership_epoch,
            binding_epoch: grant.identity.binding_epoch,
        })
    }

    #[test]
    fn grant_ids_are_scoped_per_application_and_replays_are_idempotent() {
        let mut authority = OwnerGrantAuthority::new();
        let shared_id = "grant-0000000000000001";
        authority
            .insert_owner_presentation_grant(grant("application-a", shared_id, "recipient"), 0)
            .unwrap();
        // The same grant id under a second application is an independent registration.
        authority
            .insert_owner_presentation_grant(grant("application-b", shared_id, "recipient"), 0)
            .unwrap();
        // Byte-identical replay inside one scope replays as success, mutating nothing.
        authority
            .insert_owner_presentation_grant(grant("application-a", shared_id, "recipient"), 0)
            .unwrap();
        // The same id rebound inside one scope refuses; the sibling scope is unaffected.
        assert_eq!(
            authority.insert_owner_presentation_grant(
                grant("application-a", shared_id, "other-recipient"),
                0,
            ),
            Err(ClientAuthError::InvalidGrant)
        );
        assert_eq!(authority.state.grants.len(), 2);
        let bound = grant("application-a", shared_id, "recipient");
        assert!(matches(&authority, &bound));
        assert!(matches(
            &authority,
            &grant("application-b", shared_id, "recipient")
        ));
        // Byte quotas are a second isolation axis — per scope, per tenant, and over the
        // whole component — and no axis ever evicts a live grant. A grant id registered in
        // a third application under a different tuple never satisfies this scope's lookup.
        let foreign = grant("application-c", shared_id, "foreign-recipient");
        assert!(!matches(&authority, &foreign));
    }

    #[test]
    fn capacity_is_a_byte_partition_refusal_and_never_evicts() {
        let mut authority = OwnerGrantAuthority::new();
        // ~1 KiB entries fill one (tenant, application) scope after ~250 inserts; the next
        // insert must refuse without displacing any admitted grant.
        let mut admitted = 0_usize;
        while authority
            .insert_owner_presentation_grant(wide_grant("application-a", admitted), 0)
            .is_ok()
        {
            admitted += 1;
            assert!(admitted <= 400, "scope quota must refuse well before this");
        }
        assert_eq!(
            authority.insert_owner_presentation_grant(wide_grant("application-a", admitted), 0),
            Err(ClientAuthError::OwnerGrantCapacity)
        );
        assert_eq!(authority.state.grants.len(), admitted);
        // A sibling scope keeps its own byte budget.
        authority
            .insert_owner_presentation_grant(wide_grant("application-b", 0), 0)
            .unwrap();
        // Every admitted grant still matches — nothing was evicted under pressure.
        for index in 0..admitted {
            assert!(matches(&authority, &wide_grant("application-a", index)));
        }
        // The recorded ledger must not exceed the per-scope ceiling it enforced.
        let scope = owner_grant_scope_key("tenant", "application-a");
        assert!(authority.ledger.scope_bytes[&scope] <= MAX_OWNER_GRANT_APPLICATION_BYTES);
    }

    #[test]
    fn tenant_byte_capacity_saturation_spares_other_tenants() {
        let mut authority = OwnerGrantAuthority::new();
        // Fill two application budgets, then consume their rounding remainder through a
        // third scope. A fresh scope in the saturated tenant must refuse while another
        // tenant still admits normally.
        let mut admitted = 0_usize;
        for application in ["application-a", "application-b", "application-c"] {
            while authority
                .insert_owner_presentation_grant(wide_grant(application, admitted), 0)
                .is_ok()
            {
                admitted += 1;
                assert!(admitted <= 500, "tenant quota must refuse well before this");
            }
        }
        assert_eq!(
            authority.insert_owner_presentation_grant(wide_grant("application-d", 0), 0),
            Err(ClientAuthError::OwnerGrantCapacity)
        );
        assert!(authority.ledger.tenant_bytes["tenant"] <= MAX_OWNER_GRANT_TENANT_BYTES);
        authority
            .insert_owner_presentation_grant(
                wide_grant_in("tenant-other", "application-other", 0),
                0,
            )
            .unwrap();
    }

    #[test]
    fn partition_byte_capacity_refuses_before_the_global_bound() {
        let mut authority = OwnerGrantAuthority::new();
        // Fill each scope to its own ceiling — one scope per tenant — then probe a fresh
        // tenant: with zero scope and zero tenant bytes a refusal can only come from the
        // whole-component byte budget.
        let mut probe = 0_usize;
        loop {
            let tenant = format!("tenant-{probe:02}");
            let application = format!("application-{probe:02}");
            match authority
                .insert_owner_presentation_grant(wide_grant_in(&tenant, &application, 0), 0)
            {
                Err(ClientAuthError::OwnerGrantCapacity) => break,
                Ok(_) => {}
                Err(error) => panic!("unexpected refusal for a fresh scope: {error:?}"),
            }
            let mut admitted = 1_usize;
            while authority
                .insert_owner_presentation_grant(wide_grant_in(&tenant, &application, admitted), 0)
                .is_ok()
            {
                admitted += 1;
                assert!(admitted <= 400);
            }
            probe += 1;
            assert!(
                probe <= 12,
                "the 1 MiB component must refuse new scopes by then"
            );
        }
        assert!(probe > 0, "no scopes were admitted before the refusal");
        // The complete canonical component — framing and separators included — stays
        // inside its bound.
        let mut sealed = Vec::new();
        authority.write_snapshot(&mut sealed).unwrap();
        assert_eq!(authority.serialized_len(), sealed.len());
        assert!(authority.serialized_len() <= OWNER_GRANT_PARTITION_BYTES);
    }

    #[test]
    fn restore_accepts_only_current_grant_keys_at_the_current_version() {
        let grant_id = "grant-0000000000000001";
        let stored = grant("application-a", grant_id, "recipient");
        // Admission records the membership's consent revision with its first grant.
        let current_state = |key: String, grant: StoredOwnerPresentationGrant| {
            let mut state = OwnerGrantState::default();
            state.consent_revisions.insert(
                owner_grant_consent_key(&grant.tenant_id, &grant.application_id, &grant.subject),
                1,
            );
            state.grants.insert(key, grant);
            state
        };

        // The application-bound key restores and stays retrievable for lifecycle management.
        let authority =
            OwnerGrantAuthority::restore(current_state(owner_grant_key(&stored), stored.clone()))
                .unwrap();
        let (inspected, _) = authority.inspect_owner_presentation_grant(
            "tenant",
            "application-a",
            grant_id,
            "subject",
        );
        assert_eq!(inspected, Some(&stored));

        // Grant content never makes an unsupported version restorable.
        for version in [0, 2, 255] {
            let mut unsupported = current_state(owner_grant_key(&stored), stored.clone());
            unsupported.version = version;
            assert_eq!(
                OwnerGrantAuthority::restore(unsupported).unwrap_err(),
                ClientAuthError::UnsupportedStateVersion,
                "version {version}"
            );
        }

        // A two-segment key is corrupt current state, not a migratable legacy shape.
        assert_eq!(
            OwnerGrantAuthority::restore(current_state(
                format!("tenant\u{1f}{grant_id}"),
                stored.clone()
            ))
            .unwrap_err(),
            ClientAuthError::InvalidOperation
        );

        // The component shape is closed and complete: unknown members and missing maps
        // refuse at decode.
        for malformed in [
            r#"{"version":1,"grants":{},"consent_revisions":{},"extra":{}}"#,
            r#"{"version":1,"grants":{}}"#,
            r#"{"version":1,"consent_revisions":{}}"#,
        ] {
            assert!(
                serde_json::from_str::<OwnerGrantState>(malformed).is_err(),
                "{malformed}"
            );
        }

        // The identity binding is required: a grant without one fails to decode.
        let mut unbound =
            serde_json::to_value(current_state(owner_grant_key(&stored), stored.clone())).unwrap();
        unbound["grants"][owner_grant_key(&stored)]
            .as_object_mut()
            .unwrap()
            .remove("identity");
        let error = serde_json::from_value::<OwnerGrantState>(unbound).unwrap_err();
        assert!(
            error.to_string().contains("missing field `identity`"),
            "{error}"
        );

        // A zero epoch in either binding position is corrupt state.
        for (membership_epoch, binding_epoch) in [(0, 1), (1, 0)] {
            let mut zero = stored.clone();
            zero.identity = StoredGrantIdentityBinding {
                membership_epoch,
                binding_epoch,
            };
            assert_eq!(
                OwnerGrantAuthority::restore(current_state(owner_grant_key(&zero), zero))
                    .unwrap_err(),
                ClientAuthError::InvalidOperation,
                "epochs ({membership_epoch}, {binding_epoch})"
            );
        }

        // A complete identity-bound component round-trips through its sealed bytes.
        let mut live = OwnerGrantAuthority::new();
        live.insert_owner_presentation_grant(stored.clone(), 0)
            .unwrap();
        let mut sealed = Vec::new();
        live.write_snapshot(&mut sealed).unwrap();
        let restored =
            OwnerGrantAuthority::restore(serde_json::from_slice(&sealed).unwrap()).unwrap();
        assert_eq!(restored, live);
        assert!(matches(&restored, &stored));
        assert_eq!(
            restored.owner_grant_consent_revision("tenant", "application-a", "subject"),
            1
        );
    }

    #[test]
    fn restore_refuses_over_quota_grant_partitions() {
        // A component carrying more scope bytes than admission could ever have produced is
        // refused rather than silently inheriting the overage.
        let mut over_scope = OwnerGrantState::default();
        for index in 0..400 {
            let oversized = wide_grant("application-a", index);
            over_scope
                .grants
                .insert(owner_grant_key(&oversized), oversized);
        }
        assert_eq!(
            OwnerGrantAuthority::restore(over_scope).unwrap_err(),
            ClientAuthError::InvalidOperation
        );
    }

    #[test]
    fn owner_grant_component_bytes_match_serialization() {
        fn assert_parity(authority: &OwnerGrantAuthority, label: &str) {
            let mut written = Vec::new();
            authority.write_snapshot(&mut written).unwrap();
            assert_eq!(
                authority.ledger.total_bytes,
                authority.serialized_len(),
                "{label}"
            );
            assert_eq!(
                authority.serialized_len(),
                serde_json::to_vec(&authority.state).unwrap().len(),
                "{label}"
            );
            assert_eq!(authority.serialized_len(), written.len(), "{label}");
            let restored =
                OwnerGrantAuthority::restore(serde_json::from_slice(&written).unwrap()).unwrap();
            assert_eq!(restored.ledger, authority.ledger, "{label}");
        }

        let mut authority = OwnerGrantAuthority::new();
        assert_parity(&authority, "empty");
        assert_eq!(authority.serialized_len(), 48);

        // First grant and first revision entry, then several applications.
        let first = grant("application-a", "grant-0000000000000001", "recipient");
        assert_eq!(
            authority
                .insert_owner_presentation_grant(first.clone(), 0)
                .unwrap(),
            1
        );
        assert_parity(&authority, "first grant");
        authority
            .insert_owner_presentation_grant(
                grant("application-b", "grant-0000000000000001", "recipient"),
                0,
            )
            .unwrap();
        assert_parity(&authority, "second application");
        // Escaped and non-ASCII recipient text.
        authority
            .insert_owner_presentation_grant(
                grant(
                    "application-c",
                    "grant-0000000000000001",
                    "quote\" back\\slash é ✓ \u{1f600}",
                ),
                0,
            )
            .unwrap();
        assert_parity(&authority, "escaped recipient");

        // Revisions 2..=10 under one membership: the revision entry crosses 9 → 10.
        for revision in 1..10_u64 {
            let next = authority
                .insert_owner_presentation_grant(
                    grant(
                        "application-a",
                        &format!("grant-{:016}", revision + 1),
                        "recipient",
                    ),
                    revision,
                )
                .unwrap();
            assert_eq!(next, revision + 1);
            assert_parity(&authority, &format!("revision {next}"));
        }

        // Exact replay changes nothing.
        let before = authority.clone();
        assert_eq!(
            authority
                .insert_owner_presentation_grant(first.clone(), 0)
                .unwrap(),
            10
        );
        assert_eq!(authority, before);
        assert_parity(&authority, "replay");

        // Replacement under supersession.
        let mut replacement = first.clone();
        replacement.recipient = "replacement-recipient".to_owned();
        replacement.identity = StoredGrantIdentityBinding {
            membership_epoch: 2,
            binding_epoch: 1,
        };
        assert_eq!(
            authority
                .supersede_owner_presentation_grant(replacement, 10)
                .unwrap(),
            11
        );
        assert_parity(&authority, "supersession");

        // Strict narrowing.
        assert_eq!(
            authority
                .narrow_owner_presentation_grant(
                    "tenant",
                    "application-a",
                    &first.grant_id,
                    "subject",
                    (11, 19),
                    11,
                )
                .unwrap(),
            12
        );
        assert_parity(&authority, "narrowing");

        // Withdrawal leaves only the revision entry for that membership.
        assert_eq!(
            authority
                .withdraw_owner_presentation_grant(
                    "tenant",
                    "application-b",
                    "grant-0000000000000001",
                    "subject",
                    1,
                )
                .unwrap(),
            2
        );
        assert_parity(&authority, "withdrawal");

        // Reclamation: the component passes through a revision-only state and ends empty.
        assert_eq!(
            authority
                .reclaim_owner_grants_for_membership("tenant", "application-a", "subject")
                .unwrap(),
            10
        );
        assert_parity(&authority, "reclaim application-a");
        assert_eq!(
            authority
                .reclaim_owner_grants_for_membership("tenant", "application-c", "subject")
                .unwrap(),
            1
        );
        assert_parity(&authority, "revision-only component");
        assert!(authority.state.grants.is_empty());
        assert_eq!(authority.state.consent_revisions.len(), 1);
        assert_eq!(
            authority
                .reclaim_owner_grants_for_membership("tenant", "application-b", "subject")
                .unwrap(),
            0
        );
        assert_parity(&authority, "reclaimed");
        assert_eq!(authority.serialized_len(), 48);
        assert_eq!(authority.ledger, OwnerGrantLedger::default());
    }
}

#[cfg(test)]
#[path = "owner_grants_rows_tests.rs"]
mod rows_tests;

#[path = "owner_grants_rows.rs"]
mod rows;
pub use rows::{CONSENT_REVISION_ROWS, GRANT_ROWS, OwnerGrantLoader};
