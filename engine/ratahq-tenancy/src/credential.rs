//! The credential ledger: credential epochs for applications, and nothing else.
//!
//! Every machine credential is application-bound, rotatable without changing its
//! [`ApplicationId`], and revocable on its own. This module holds that and only that: a
//! [`CredentialLedger`] of [`CredentialEpochRecord`]s keyed by application, the reference-binding
//! index that makes sharing impossible, and the acceptance decision for one reference at one
//! caller-supplied instant.
//!
//! # What it establishes
//!
//! - Exactly one epoch of an application is [`CredentialEpochState::Active`] at a time.
//! - Epoch numbers strictly increase within an application, are never reused, and refuse to wrap.
//! - Superseding an active epoch requires an explicitly declared overlapping rotation window.
//!   Rotation never changes the [`ApplicationId`] — the identifier is not an input to the
//!   rotation path at all, it is the key the epochs already hang from.
//! - Revocation is final. A revoked epoch never returns to any other state and is never accepted.
//! - One [`CredentialReference`] is bound to exactly one [`ApplicationId`] and one
//!   [`Environment`], for all time. The binding outlives revocation: a revoked reference stays
//!   reserved, so a compromised reference can never be re-minted anywhere.
//!
//! # Secrets
//!
//! The ledger stores no secret material and returns none. A [`CredentialReference`] names
//! approved custody; it is not a credential and cannot be presented as one. Nothing on
//! [`CredentialEpochRecord`] is reusable by whoever reads it, which is why reading the ledger is
//! not itself a privilege.
//!
//! # What this module does NOT establish
//!
//! State these plainly rather than letting a reader infer more than is here.
//!
//! - **It does not know what an application is.** There is no application record, no owning
//!   tenant, and no lifecycle state in this file. Minting an epoch for an unregistered
//!   application succeeds, because the ledger has no way to ask. Whoever wires the registry to
//!   this ledger owes that check; the ledger cannot owe it to itself.
//! - **It does not invalidate sessions, pause deliveries, or notify anyone.** Compromise here
//!   moves one epoch to revoked. The contract also requires dependent sessions to be invalidated
//!   and risky deliveries paused — those live in the session and delivery modules and are not
//!   reachable from here. [`CredentialLedger::record_compromise`] returns the outcome so a caller
//!   can drive them; it does not drive them.
//! - **It does not enforce revocation propagation bounds.** The contract requires revocation to
//!   land within a declared bound. This ledger revokes in memory, instantly, with no distribution
//!   and no measurement. There is nothing here to measure.
//! - **It does not audit.** No actor, approval, reason, or policy version is recorded against a
//!   mint or a revocation. Every one of those is required by the contract and none is here.
//! - **It is one process's memory.** No persistence, no replication, no ordering across
//!   restarts. A restored snapshot preserving revoked epochs is a property of whatever persists
//!   this structure, and nothing in this file supplies it.
//!
//! # Restore
//!
//! The ledger is `Deserialize`, but never by deriving it: every type here reaches its restored
//! form through a `…Wire` shape with `deny_unknown_fields` and a checked `TryFrom`, so bytes that
//! decode are bytes that were re-examined. What that re-examination establishes is exactly the
//! list above minus the parts no single ledger can see:
//!
//! - **It does not re-derive history.** A restored epoch's `state` is believed. The ledger cannot
//!   tell an epoch that was revoked from one whose bytes said `revoked`; what it refuses is a
//!   ledger where two epochs of one application are `active` at once, where an epoch is filed
//!   under a number or an application that is not its own, or where a reference binding and the
//!   epoch that owns it disagree.
//! - **It does not know whether the applications exist.** Same blindness as at runtime: a
//!   restored ledger holding epochs for an unregistered application is structurally fine here.
//!   The registry checks that on its own restore path, because only it holds both halves.

use std::collections::BTreeMap;

use ratahq_state::{CowMap, Depth};
use serde::{Deserialize, Serialize};

use crate::domain::{
    ApplicationId, CredentialEpoch, CredentialEpochState, CredentialReference, Environment,
    UnixSeconds,
};
use crate::error::TenancyError;

/// The most applications the ledger will hold credential epochs for: one entry per application
/// identifier the registry ever holds, since a tombstoned identifier keeps its epochs.
pub const MAX_LEDGER_APPLICATIONS: usize = crate::registry::MAX_APPLICATION_IDENTIFIERS;

/// The most credential epochs one application may accumulate, revoked ones included.
///
/// Revoked epochs are never dropped — a dropped epoch would free its reference — so this bounds
/// an application's whole rotation history, not its live credentials.
pub const MAX_EPOCHS_PER_APPLICATION: usize = 256;

/// The declared overlap during which a superseded epoch is still accepted.
///
/// Both ends are inclusive: a credential presented at the exact instant the window begins or ends
/// is inside it. Overlap is a deliberate, bounded concession, so its edges are stated rather than
/// left to whichever comparison the reader assumes.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(try_from = "RotationWindowWire")]
pub struct RotationWindow {
    begins_at: UnixSeconds,
    ends_at: UnixSeconds,
}

/// The wire form of a [`RotationWindow`]. Restore goes through [`RotationWindow::declare`], so a
/// snapshot cannot smuggle in the zero-length or reversed window the declaration refuses.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RotationWindowWire {
    pub begins_at: UnixSeconds,
    pub ends_at: UnixSeconds,
}

impl TryFrom<RotationWindowWire> for RotationWindow {
    type Error = TenancyError;

    fn try_from(wire: RotationWindowWire) -> Result<Self, Self::Error> {
        Self::declare(wire.begins_at, wire.ends_at)
    }
}

impl RotationWindow {
    /// Declare a window. A window that ends before it begins, or at the instant it begins, is
    /// refused: a zero-length overlap is not an overlap, it is a rotation pretending to have one.
    pub fn declare(begins_at: UnixSeconds, ends_at: UnixSeconds) -> Result<Self, TenancyError> {
        if ends_at <= begins_at {
            return Err(TenancyError::RotationWindowInvalid {
                detail: format!("window begins at {begins_at} and ends at {ends_at}"),
            });
        }
        Ok(Self { begins_at, ends_at })
    }

    pub fn begins_at(self) -> UnixSeconds {
        self.begins_at
    }

    pub fn ends_at(self) -> UnixSeconds {
        self.ends_at
    }

    pub fn contains(self, at: UnixSeconds) -> bool {
        self.begins_at <= at && at <= self.ends_at
    }
}

/// One credential epoch of one application.
///
/// Carries a reference to custody, never a secret. An epoch record decides whether a credential
/// is accepted, so it deserializes only through the checked [`CredentialEpochRecordWire`]
/// conversion, never field by field.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "CredentialEpochRecordWire")]
pub struct CredentialEpochRecord {
    application: ApplicationId,
    environment: Environment,
    epoch: CredentialEpoch,
    reference: CredentialReference,
    state: CredentialEpochState,
    created_at: UnixSeconds,
    expires_at: Option<UnixSeconds>,
    rotation_window: Option<RotationWindow>,
}

impl CredentialEpochRecord {
    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn environment(&self) -> Environment {
        self.environment
    }

    pub fn epoch(&self) -> CredentialEpoch {
        self.epoch
    }

    /// The reference to approved custody. Not a secret, and not exchangeable for one here.
    pub fn reference(&self) -> &CredentialReference {
        &self.reference
    }

    pub fn state(&self) -> CredentialEpochState {
        self.state
    }

    pub fn created_at(&self) -> UnixSeconds {
        self.created_at
    }

    pub fn expires_at(&self) -> Option<UnixSeconds> {
        self.expires_at
    }

    /// The declared overlap, present once this epoch has been superseded.
    pub fn rotation_window(&self) -> Option<RotationWindow> {
        self.rotation_window
    }

    fn has_expired(&self, at: UnixSeconds) -> bool {
        self.expires_at.is_some_and(|expiry| at > expiry)
    }

    fn is_accepted_at(&self, at: UnixSeconds) -> bool {
        if self.has_expired(at) {
            return false;
        }
        match self.state {
            CredentialEpochState::Active => true,
            CredentialEpochState::RotatingOut => self
                .rotation_window
                .is_some_and(|window| window.contains(at)),
            CredentialEpochState::Revoked => false,
        }
    }
}

/// The wire form of a [`CredentialEpochRecord`].
///
/// Separate from the record on purpose. The record decides whether a credential is accepted, so
/// it is never `Deserialize` by derivation: bytes arrive here, are checked, and only then become
/// a record.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CredentialEpochRecordWire {
    pub application: ApplicationId,
    pub environment: Environment,
    pub epoch: CredentialEpoch,
    pub reference: CredentialReference,
    pub state: CredentialEpochState,
    pub created_at: UnixSeconds,
    pub expires_at: Option<UnixSeconds>,
    pub rotation_window: Option<RotationWindow>,
}

impl TryFrom<CredentialEpochRecordWire> for CredentialEpochRecord {
    type Error = TenancyError;

    fn try_from(wire: CredentialEpochRecordWire) -> Result<Self, Self::Error> {
        Self::restore(wire)
    }
}

impl CredentialEpochRecord {
    /// Re-establish one epoch record from its wire form.
    ///
    /// Checks the shapes [`CredentialLedger::mint`] can never produce: an expiry that precedes
    /// its own creation, an active epoch that carries a rotation window, and a rotating-out epoch
    /// that carries none. The last is what makes a window meaningful — a rotating-out epoch
    /// without one is accepted at no instant at all, so a snapshot claiming one is a snapshot
    /// describing a state the ledger has no way to reach.
    fn restore(wire: CredentialEpochRecordWire) -> Result<Self, TenancyError> {
        let CredentialEpochRecordWire {
            application,
            environment,
            epoch,
            reference,
            state,
            created_at,
            expires_at,
            rotation_window,
        } = wire;

        if let Some(expiry) = expires_at
            && expiry <= created_at
        {
            return Err(TenancyError::RestoreRevalidationFailed {
                detail: format!(
                    "credential epoch {epoch} of {application} expires at {expiry}, which is not \
                     after its creation at {created_at}"
                ),
            });
        }
        match (state, rotation_window) {
            (CredentialEpochState::Active, Some(_)) => {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "credential epoch {epoch} of {application} is active and declares a \
                         rotation window; only a superseded epoch has one"
                    ),
                });
            }
            (CredentialEpochState::RotatingOut, None) => {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "credential epoch {epoch} of {application} is rotating out and declares \
                         no rotation window, so it would be accepted at no instant"
                    ),
                });
            }
            _ => {}
        }

        Ok(Self {
            application,
            environment,
            epoch,
            reference,
            state,
            created_at,
            expires_at,
            rotation_window,
        })
    }
}

/// What a reference is bound to, permanently.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "ReferenceBindingWire")]
pub struct ReferenceBinding {
    application: ApplicationId,
    environment: Environment,
}

/// The wire form of a [`ReferenceBinding`].
///
/// Nothing about one binding on its own is checkable — both fields validated their own shape
/// before they could exist. What a binding has to agree with is the epoch record that owns it,
/// and that is a ledger-wide question, answered in [`CredentialLedger`]'s own restore.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceBindingWire {
    pub application: ApplicationId,
    pub environment: Environment,
}

impl TryFrom<ReferenceBindingWire> for ReferenceBinding {
    type Error = TenancyError;

    fn try_from(wire: ReferenceBindingWire) -> Result<Self, Self::Error> {
        Ok(Self {
            application: wire.application,
            environment: wire.environment,
        })
    }
}

impl ReferenceBinding {
    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn environment(&self) -> Environment {
        self.environment
    }
}

/// A request to mint a new credential epoch.
///
/// Not `Deserialize`: minting produces the credential the platform will accept, and a mint
/// request is authority, not data.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MintRequest {
    pub application: ApplicationId,
    pub environment: Environment,
    pub reference: CredentialReference,
    pub created_at: UnixSeconds,
    pub expires_at: Option<UnixSeconds>,
    /// Required when an active epoch is being superseded, refused when nothing is.
    pub rotation_window: Option<RotationWindow>,
}

/// What a compromise did.
///
/// Returned rather than acted on: invalidating sessions and pausing deliveries are obligations
/// of other modules, and this one will not pretend to have discharged them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompromiseOutcome {
    pub application: ApplicationId,
    pub epoch: CredentialEpoch,
    pub reference: CredentialReference,
    pub environment: Environment,
}

/// One application's epochs, by number. Bounded per application, so a plain ordered map.
pub(crate) type EpochHistory = BTreeMap<CredentialEpoch, CredentialEpochRecord>;

/// Credential epochs, per application.
///
/// `Deserialize` only through `CredentialLedgerWire`, which revalidates: rehydrating this
/// structure decides which credentials the platform accepts, so bytes are checked, never trusted.
///
/// `bindings` is derived from the epochs (`Self::from_epochs`); it is serialized only because
/// the legacy sealed snapshot carries it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[cfg_attr(test, derive(PartialEq, Eq))]
#[serde(try_from = "CredentialLedgerWire")]
pub struct CredentialLedger {
    epochs: CowMap<ApplicationId, EpochHistory>,
    bindings: CowMap<CredentialReference, ReferenceBinding>,
}

impl Default for CredentialLedger {
    fn default() -> Self {
        Self {
            epochs: CowMap::with_depth(Depth::Two),
            bindings: CowMap::with_depth(Depth::Two),
        }
    }
}

/// The wire form of a [`CredentialLedger`].
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CredentialLedgerWire {
    pub epochs: BTreeMap<ApplicationId, BTreeMap<CredentialEpoch, CredentialEpochRecord>>,
    pub bindings: BTreeMap<CredentialReference, ReferenceBinding>,
}

impl TryFrom<CredentialLedgerWire> for CredentialLedger {
    type Error = TenancyError;

    fn try_from(wire: CredentialLedgerWire) -> Result<Self, Self::Error> {
        Self::restore(wire)
    }
}

impl CredentialLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Re-establish a whole ledger from its legacy sealed wire form.
    ///
    /// The declared bounds are checked here and only here: they size the legacy sealed blob,
    /// and the row path ([`Self::from_epochs`] alone) has none. Everything else is
    /// [`Self::from_epochs`], followed by a check that the stored binding map is exactly the
    /// one the epochs derive, in both directions: no epoch names a reference bound elsewhere,
    /// and no binding is left owning nothing.
    fn restore(wire: CredentialLedgerWire) -> Result<Self, TenancyError> {
        let CredentialLedgerWire { epochs, bindings } = wire;

        if epochs.len() > MAX_LEDGER_APPLICATIONS {
            return Err(revalidation(format!(
                "the ledger holds {} applications, beyond the bound of {MAX_LEDGER_APPLICATIONS}",
                epochs.len()
            )));
        }
        for (application, records) in &epochs {
            if records.len() > MAX_EPOCHS_PER_APPLICATION {
                return Err(revalidation(format!(
                    "application {application} holds {} credential epochs, beyond the bound of \
                     {MAX_EPOCHS_PER_APPLICATION}",
                    records.len()
                )));
            }
        }

        let mut by_application = CowMap::with_depth(Depth::Two);
        for (application, records) in epochs {
            by_application.insert(application, records);
        }
        let ledger = Self::from_epochs(by_application)?;

        for (application, records) in ledger.epochs.sorted_iter() {
            for (number, record) in records {
                match bindings.get(&record.reference) {
                    None => {
                        return Err(revalidation(format!(
                            "credential epoch {number} of {application} names reference {}, which \
                             the ledger binds to nothing",
                            record.reference
                        )));
                    }
                    Some(binding) => {
                        if binding.application != record.application
                            || binding.environment != record.environment
                        {
                            return Err(revalidation(format!(
                                "reference {} is bound to {} in {} but is named by credential \
                                 epoch {number} of {application} in {}",
                                record.reference,
                                binding.application,
                                binding.environment,
                                record.environment
                            )));
                        }
                    }
                }
            }
        }
        for (reference, binding) in &bindings {
            if ledger.bindings.get(reference) != Some(binding) {
                return Err(revalidation(format!(
                    "reference {reference} is bound to {} in {} but no credential epoch of that \
                     application names it",
                    binding.application, binding.environment
                )));
            }
        }
        Ok(ledger)
    }

    /// Build a ledger from its epochs alone, deriving the reference bindings. The one
    /// validation path for both the legacy sealed snapshot and the row loader.
    ///
    /// Re-checks the properties `mint`, `revoke` and `record_compromise` maintain between
    /// records rather than within one:
    ///
    /// - every application listed holds at least one epoch;
    /// - every epoch is filed under its own number and its own application, which is what makes
    ///   epoch numbers strictly increasing — the keys of an ordered map are unique, so agreement
    ///   between key and record is the whole of the property;
    /// - at most one [`CredentialEpochState::Active`] epoch per application;
    /// - no reference is named by two epochs, anywhere: a binding has exactly one owner.
    pub(crate) fn from_epochs(
        epochs: CowMap<ApplicationId, EpochHistory>,
    ) -> Result<Self, TenancyError> {
        let mut bindings: CowMap<CredentialReference, ReferenceBinding> =
            CowMap::with_depth(Depth::Two);
        for (application, records) in epochs.sorted_iter() {
            if records.is_empty() {
                return Err(revalidation(format!(
                    "application {application} is in the ledger holding no credential epoch"
                )));
            }
            let mut active = 0_usize;
            for (number, record) in records {
                if &record.epoch != number {
                    return Err(revalidation(format!(
                        "credential epoch {} of {application} is filed under number {number}",
                        record.epoch
                    )));
                }
                if &record.application != application {
                    return Err(revalidation(format!(
                        "credential epoch {number} filed under {application} names application {}",
                        record.application
                    )));
                }
                if record.state == CredentialEpochState::Active {
                    active += 1;
                }
                let binding = ReferenceBinding {
                    application: record.application.clone(),
                    environment: record.environment,
                };
                if let Some(earlier) = bindings.insert(record.reference.clone(), binding) {
                    return Err(revalidation(format!(
                        "reference {} is named by credential epoch {number} of {application} and \
                         by another epoch of {}; a reference has exactly one owner",
                        record.reference, earlier.application
                    )));
                }
            }
            if active > 1 {
                return Err(revalidation(format!(
                    "application {application} has {active} active credential epochs; exactly one \
                     epoch is active at a time"
                )));
            }
        }
        let mut ledger = Self { epochs, bindings };
        ledger.forget_changes();
        Ok(ledger)
    }

    pub(crate) fn epoch_histories(&self) -> &CowMap<ApplicationId, EpochHistory> {
        &self.epochs
    }

    /// Drain the touched keys of both maps, returning the applications whose epochs were
    /// touched. The bindings derive from the epochs, so their touches carry nothing further.
    pub(crate) fn take_touched_applications(&mut self) -> Vec<ApplicationId> {
        self.bindings.take_dirty();
        self.epochs.take_dirty()
    }

    pub(crate) fn forget_changes(&mut self) {
        self.take_touched_applications();
    }

    #[cfg(test)]
    pub(crate) fn bindings(&self) -> &CowMap<CredentialReference, ReferenceBinding> {
        &self.bindings
    }

    /// Lets a test file an epoch past every declared bound, to show the row path has none.
    #[cfg(test)]
    pub(crate) fn insert_beyond_the_bounds(&mut self, record: CredentialEpochRecord) {
        self.bindings.insert(
            record.reference.clone(),
            ReferenceBinding {
                application: record.application.clone(),
                environment: record.environment,
            },
        );
        self.epochs
            .get_or_insert_with(record.application.clone(), BTreeMap::new)
            .insert(record.epoch, record);
    }

    /// Every application the ledger holds epochs for, in canonical order.
    ///
    /// A reader's accessor, not a credential one: it yields identifiers, never references and
    /// never material. The registry needs it to notice a restored ledger holding epochs for an
    /// application the registry does not have.
    pub fn applications(&self) -> impl Iterator<Item = &ApplicationId> {
        self.epochs
            .sorted_iter()
            .map(|(application, _)| application)
    }

    /// Mint a new active epoch.
    ///
    /// If the application already has an active epoch, that epoch moves to
    /// [`CredentialEpochState::RotatingOut`] under the declared window. The application
    /// identifier is a key here, never an assignment, so no path through this function can change
    /// it.
    pub fn mint(&mut self, request: MintRequest) -> Result<CredentialEpoch, TenancyError> {
        let MintRequest {
            application,
            environment,
            reference,
            created_at,
            expires_at,
            rotation_window,
        } = request;

        if let Some(expiry) = expires_at
            && expiry <= created_at
        {
            return Err(TenancyError::CredentialExpiryInvalid {
                detail: format!(
                    "expiry {expiry} is not after creation {created_at}; the epoch could never \
                     be accepted"
                ),
            });
        }

        if let Some(binding) = self.bindings.get(&reference) {
            if binding.environment != environment && binding.application == application {
                return Err(TenancyError::CredentialSharedAcrossEnvironments {
                    reference: reference.as_str().to_owned(),
                    bound_in: binding.environment,
                });
            }
            return Err(TenancyError::CredentialSharedAcrossApplications {
                reference: reference.as_str().to_owned(),
                bound_to: binding.application.clone(),
            });
        }

        let existing = self.epochs.get(&application);
        if existing.is_none() && self.epochs.len() >= MAX_LEDGER_APPLICATIONS {
            return Err(TenancyError::RegistryCapacityExhausted {
                what: "applications with credential epochs",
                limit: MAX_LEDGER_APPLICATIONS,
            });
        }
        if existing.is_some_and(|epochs| epochs.len() >= MAX_EPOCHS_PER_APPLICATION) {
            return Err(TenancyError::RegistryCapacityExhausted {
                what: "credential epochs for one application",
                limit: MAX_EPOCHS_PER_APPLICATION,
            });
        }

        let superseded = existing.and_then(|epochs| {
            epochs
                .values()
                .find(|record| record.state == CredentialEpochState::Active)
                .map(CredentialEpochRecord::epoch)
        });
        let minted = match existing.and_then(|epochs| epochs.keys().next_back().copied()) {
            None => CredentialEpoch(1),
            Some(CredentialEpoch(highest)) => CredentialEpoch(highest.checked_add(1).ok_or(
                TenancyError::CredentialEpochExhausted {
                    application: application.clone(),
                },
            )?),
        };

        let window = match (superseded, rotation_window) {
            (Some(_), None) => return Err(TenancyError::RotationWindowNotDeclared),
            (Some(_), Some(window)) => {
                if window.ends_at() <= created_at {
                    return Err(TenancyError::RotationWindowInvalid {
                        detail: format!(
                            "window ends at {} and does not overlap a rotation at {created_at}",
                            window.ends_at()
                        ),
                    });
                }
                Some(window)
            }
            (None, Some(_)) => {
                return Err(TenancyError::RotationWindowInvalid {
                    detail: "no epoch is rotating out, so a window overlaps nothing".to_owned(),
                });
            }
            (None, None) => None,
        };

        let epochs = self
            .epochs
            .get_or_insert_with(application.clone(), BTreeMap::new);
        if let Some(superseded) = superseded
            && let Some(record) = epochs.get_mut(&superseded)
        {
            record.state = CredentialEpochState::RotatingOut;
            record.rotation_window = window;
        }
        epochs.insert(
            minted,
            CredentialEpochRecord {
                application: application.clone(),
                environment,
                epoch: minted,
                reference: reference.clone(),
                state: CredentialEpochState::Active,
                created_at,
                expires_at,
                rotation_window: None,
            },
        );
        self.bindings.insert(
            reference,
            ReferenceBinding {
                application,
                environment,
            },
        );
        Ok(minted)
    }

    /// Revoke one epoch. Final: a revoked epoch never reaches another state.
    pub fn revoke(
        &mut self,
        application: &ApplicationId,
        epoch: CredentialEpoch,
    ) -> Result<(), TenancyError> {
        let not_found = || TenancyError::CredentialEpochNotFound {
            application: application.clone(),
            epoch,
        };
        let current = self.epoch(application, epoch).ok_or_else(not_found)?;
        if current.state == CredentialEpochState::Revoked {
            return Err(TenancyError::CredentialAlreadyRevoked {
                application: application.clone(),
                epoch,
            });
        }
        let record = self
            .epochs
            .get_mut(application)
            .and_then(|epochs| epochs.get_mut(&epoch))
            .ok_or_else(not_found)?;
        record.state = CredentialEpochState::Revoked;
        Ok(())
    }

    /// Record that an epoch is compromised.
    ///
    /// Moves that epoch to revoked and does nothing else: no application record is deleted, no
    /// other epoch of the application changes, and no other application is read or written. The
    /// returned outcome is what a caller needs to invalidate dependent sessions and pause risky
    /// deliveries, which this module cannot do.
    pub fn record_compromise(
        &mut self,
        application: &ApplicationId,
        epoch: CredentialEpoch,
    ) -> Result<CompromiseOutcome, TenancyError> {
        self.revoke(application, epoch)?;
        let record = self
            .epochs
            .get(application)
            .and_then(|epochs| epochs.get(&epoch))
            .ok_or_else(|| TenancyError::CredentialEpochNotFound {
                application: application.clone(),
                epoch,
            })?;
        Ok(CompromiseOutcome {
            application: application.clone(),
            epoch,
            reference: record.reference.clone(),
            environment: record.environment,
        })
    }

    /// Whether this reference is accepted at this instant.
    ///
    /// Active always, rotating-out only inside its declared window, revoked never, expired never,
    /// unknown never.
    pub fn accepts(&self, reference: &CredentialReference, at: UnixSeconds) -> bool {
        self.accepted_epoch(reference, at).is_some()
    }

    /// The epoch this reference is accepted as, if it is accepted at this instant.
    pub fn accepted_epoch(
        &self,
        reference: &CredentialReference,
        at: UnixSeconds,
    ) -> Option<&CredentialEpochRecord> {
        self.epoch_for_reference(reference)
            .filter(|record| record.is_accepted_at(at))
    }

    /// The epoch a reference names, accepted or not.
    pub fn epoch_for_reference(
        &self,
        reference: &CredentialReference,
    ) -> Option<&CredentialEpochRecord> {
        let binding = self.bindings.get(reference)?;
        self.epochs
            .get(&binding.application)?
            .values()
            .find(|record| &record.reference == reference)
    }

    /// What a reference is bound to. A binding survives revocation of its epoch, so a returned
    /// binding is not a statement that the credential works.
    pub fn binding(&self, reference: &CredentialReference) -> Option<&ReferenceBinding> {
        self.bindings.get(reference)
    }

    /// The application's one active epoch, if it has one.
    pub fn active_epoch(&self, application: &ApplicationId) -> Option<&CredentialEpochRecord> {
        self.epochs
            .get(application)?
            .values()
            .find(|record| record.state == CredentialEpochState::Active)
    }

    pub fn epoch(
        &self,
        application: &ApplicationId,
        epoch: CredentialEpoch,
    ) -> Option<&CredentialEpochRecord> {
        self.epochs.get(application)?.get(&epoch)
    }

    /// Every epoch of one application, in ascending epoch order.
    pub fn epochs(
        &self,
        application: &ApplicationId,
    ) -> impl Iterator<Item = &CredentialEpochRecord> {
        self.epochs
            .get(application)
            .into_iter()
            .flat_map(EpochHistory::values)
    }

    /// How many applications the ledger holds epochs for.
    pub fn application_count(&self) -> usize {
        self.epochs.len()
    }
}

fn revalidation(detail: String) -> TenancyError {
    TenancyError::RestoreRevalidationFailed { detail }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use pretty_assertions::assert_eq;

    fn application(name: &str) -> ApplicationId {
        ApplicationId::new(name).unwrap()
    }

    fn reference(name: &str) -> CredentialReference {
        CredentialReference::new(name).unwrap()
    }

    fn window(begins_at: u64, ends_at: u64) -> RotationWindow {
        RotationWindow::declare(UnixSeconds(begins_at), UnixSeconds(ends_at)).unwrap()
    }

    fn first_mint(app: &str, reference_name: &str) -> MintRequest {
        MintRequest {
            application: application(app),
            environment: Environment::Production,
            reference: reference(reference_name),
            created_at: UnixSeconds(1_000),
            expires_at: None,
            rotation_window: None,
        }
    }

    fn rotation(app: &str, reference_name: &str, window: RotationWindow) -> MintRequest {
        MintRequest {
            application: application(app),
            environment: Environment::Production,
            reference: reference(reference_name),
            created_at: UnixSeconds(2_000),
            expires_at: None,
            rotation_window: Some(window),
        }
    }

    /// Renumber an application's single epoch, so a test can reach the numbering ceiling without
    /// four billion mints.
    fn renumber_sole_epoch(ledger: &mut CredentialLedger, application: &ApplicationId, to: u32) {
        let epochs = ledger.epochs.get_mut(application).unwrap();
        assert_eq!(epochs.len(), 1);
        let (_, mut record) = epochs.pop_first().unwrap();
        record.epoch = CredentialEpoch(to);
        epochs.insert(CredentialEpoch(to), record);
    }

    fn ledger_with_one_active_epoch() -> CredentialLedger {
        let mut ledger = CredentialLedger::new();
        ledger.mint(first_mint("app-one", "ref-one")).unwrap();
        ledger
    }

    #[test]
    fn the_first_epoch_of_an_application_is_numbered_one_and_is_active() {
        let ledger = ledger_with_one_active_epoch();
        let record = ledger.active_epoch(&application("app-one")).unwrap();
        assert_eq!(record.epoch(), CredentialEpoch(1));
        assert_eq!(record.state(), CredentialEpochState::Active);
        assert_eq!(record.reference(), &reference("ref-one"));
    }

    #[test]
    fn exactly_one_epoch_of_an_application_is_active_at_a_time() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .mint(rotation("app-one", "ref-two", window(2_000, 3_000)))
            .unwrap();
        ledger
            .mint(MintRequest {
                created_at: UnixSeconds(2_500),
                ..rotation("app-one", "ref-three", window(2_500, 4_000))
            })
            .unwrap();

        let active: Vec<CredentialEpoch> = ledger
            .epochs(&application("app-one"))
            .filter(|record| record.state() == CredentialEpochState::Active)
            .map(CredentialEpochRecord::epoch)
            .collect();
        assert_eq!(active, vec![CredentialEpoch(3)]);
        assert_eq!(
            ledger
                .epoch(&application("app-one"), CredentialEpoch(2))
                .unwrap()
                .state(),
            CredentialEpochState::RotatingOut
        );
    }

    #[test]
    fn epoch_numbers_strictly_increase_and_are_never_reused() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .mint(rotation("app-one", "ref-two", window(2_000, 3_000)))
            .unwrap();
        ledger
            .revoke(&application("app-one"), CredentialEpoch(2))
            .unwrap();
        ledger
            .mint(MintRequest {
                created_at: UnixSeconds(3_000),
                ..first_mint("app-one", "ref-three")
            })
            .unwrap();

        let numbers: Vec<CredentialEpoch> = ledger
            .epochs(&application("app-one"))
            .map(CredentialEpochRecord::epoch)
            .collect();
        assert_eq!(
            numbers,
            vec![CredentialEpoch(1), CredentialEpoch(2), CredentialEpoch(3)]
        );
    }

    #[test]
    fn superseding_an_active_epoch_without_a_declared_window_is_refused() {
        let mut ledger = ledger_with_one_active_epoch();
        let error = ledger
            .mint(MintRequest {
                created_at: UnixSeconds(2_000),
                ..first_mint("app-one", "ref-two")
            })
            .unwrap_err();
        assert_eq!(error, TenancyError::RotationWindowNotDeclared);
        assert_eq!(
            ledger
                .active_epoch(&application("app-one"))
                .unwrap()
                .epoch(),
            CredentialEpoch(1)
        );
    }

    #[test]
    fn a_rotation_window_that_ends_before_it_begins_is_refused() {
        let error = RotationWindow::declare(UnixSeconds(3_000), UnixSeconds(2_999)).unwrap_err();
        assert!(
            matches!(error, TenancyError::RotationWindowInvalid { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_zero_length_rotation_window_is_refused() {
        let error = RotationWindow::declare(UnixSeconds(3_000), UnixSeconds(3_000)).unwrap_err();
        assert!(
            matches!(error, TenancyError::RotationWindowInvalid { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_rotation_window_that_has_already_closed_overlaps_nothing_and_is_refused() {
        let mut ledger = ledger_with_one_active_epoch();
        let error = ledger
            .mint(rotation("app-one", "ref-two", window(1_000, 1_500)))
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::RotationWindowInvalid { .. }),
            "{error:?}"
        );
        assert!(ledger.binding(&reference("ref-two")).is_none());
    }

    #[test]
    fn declaring_a_window_when_no_epoch_is_rotating_out_is_refused() {
        let mut ledger = CredentialLedger::new();
        let error = ledger
            .mint(rotation("app-one", "ref-one", window(2_000, 3_000)))
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::RotationWindowInvalid { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn rotation_does_not_change_the_application_identifier() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .mint(rotation("app-one", "ref-two", window(2_000, 3_000)))
            .unwrap();

        for record in ledger.epochs(&application("app-one")) {
            assert_eq!(record.application(), &application("app-one"));
        }
        assert_eq!(ledger.application_count(), 1);
        assert_eq!(
            ledger.binding(&reference("ref-two")).unwrap().application(),
            &application("app-one")
        );
    }

    #[test]
    fn a_rotating_out_credential_is_accepted_at_the_exact_instant_its_window_begins() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .mint(rotation("app-one", "ref-two", window(2_000, 3_000)))
            .unwrap();
        assert!(ledger.accepts(&reference("ref-one"), UnixSeconds(2_000)));
    }

    #[test]
    fn a_rotating_out_credential_is_accepted_at_the_exact_instant_its_window_ends() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .mint(rotation("app-one", "ref-two", window(2_000, 3_000)))
            .unwrap();
        assert!(ledger.accepts(&reference("ref-one"), UnixSeconds(3_000)));
    }

    #[test]
    fn a_rotating_out_credential_is_refused_one_second_before_its_window_begins() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .mint(rotation("app-one", "ref-two", window(2_000, 3_000)))
            .unwrap();
        assert!(!ledger.accepts(&reference("ref-one"), UnixSeconds(1_999)));
    }

    #[test]
    fn a_rotating_out_credential_is_refused_one_second_after_its_window_ends() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .mint(rotation("app-one", "ref-two", window(2_000, 3_000)))
            .unwrap();
        assert!(!ledger.accepts(&reference("ref-one"), UnixSeconds(3_001)));
    }

    #[test]
    fn an_active_credential_is_accepted_whenever_it_is_presented_before_expiry() {
        let ledger = ledger_with_one_active_epoch();
        for at in [0, 1_000, u64::MAX] {
            assert!(
                ledger.accepts(&reference("ref-one"), UnixSeconds(at)),
                "{at}"
            );
        }
    }

    #[test]
    fn an_expired_credential_is_accepted_at_its_expiry_and_never_after() {
        let mut ledger = CredentialLedger::new();
        ledger
            .mint(MintRequest {
                expires_at: Some(UnixSeconds(5_000)),
                ..first_mint("app-one", "ref-one")
            })
            .unwrap();
        assert!(ledger.accepts(&reference("ref-one"), UnixSeconds(5_000)));
        assert!(!ledger.accepts(&reference("ref-one"), UnixSeconds(5_001)));
    }

    #[test]
    fn revocation_is_final_and_re_revoking_the_same_epoch_is_refused() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .revoke(&application("app-one"), CredentialEpoch(1))
            .unwrap();
        let error = ledger
            .revoke(&application("app-one"), CredentialEpoch(1))
            .unwrap_err();
        assert_eq!(
            error,
            TenancyError::CredentialAlreadyRevoked {
                application: application("app-one"),
                epoch: CredentialEpoch(1),
            }
        );
        assert_eq!(
            ledger
                .epoch(&application("app-one"), CredentialEpoch(1))
                .unwrap()
                .state(),
            CredentialEpochState::Revoked
        );
    }

    #[test]
    fn a_revoked_credential_is_never_accepted_even_inside_a_rotation_window() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .mint(rotation("app-one", "ref-two", window(2_000, 3_000)))
            .unwrap();
        ledger
            .revoke(&application("app-one"), CredentialEpoch(1))
            .unwrap();
        for at in [1_999, 2_000, 2_500, 3_000, 3_001] {
            assert!(
                !ledger.accepts(&reference("ref-one"), UnixSeconds(at)),
                "{at}"
            );
        }
    }

    #[test]
    fn revoking_an_epoch_the_ledger_does_not_hold_is_refused() {
        let mut ledger = CredentialLedger::new();
        let error = ledger
            .revoke(&application("app-one"), CredentialEpoch(1))
            .unwrap_err();
        assert_eq!(
            error,
            TenancyError::CredentialEpochNotFound {
                application: application("app-one"),
                epoch: CredentialEpoch(1),
            }
        );
    }

    #[test]
    fn compromise_revokes_the_epoch_without_removing_the_applications_other_epochs() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .mint(rotation("app-one", "ref-two", window(2_000, 3_000)))
            .unwrap();

        let outcome = ledger
            .record_compromise(&application("app-one"), CredentialEpoch(2))
            .unwrap();
        assert_eq!(outcome.epoch, CredentialEpoch(2));
        assert_eq!(outcome.reference, reference("ref-two"));

        assert_eq!(ledger.application_count(), 1);
        assert_eq!(ledger.epochs(&application("app-one")).count(), 2);
        assert!(
            ledger
                .epoch(&application("app-one"), CredentialEpoch(1))
                .is_some()
        );
        assert_eq!(
            ledger
                .epoch(&application("app-one"), CredentialEpoch(2))
                .unwrap()
                .state(),
            CredentialEpochState::Revoked
        );
    }

    #[test]
    fn compromise_of_one_application_leaves_every_other_application_untouched() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger.mint(first_mint("app-two", "ref-two")).unwrap();

        ledger
            .record_compromise(&application("app-one"), CredentialEpoch(1))
            .unwrap();

        let untouched = ledger.active_epoch(&application("app-two")).unwrap();
        assert_eq!(untouched.epoch(), CredentialEpoch(1));
        assert_eq!(untouched.state(), CredentialEpochState::Active);
        assert!(ledger.accepts(&reference("ref-two"), UnixSeconds(1_000)));
        assert!(!ledger.accepts(&reference("ref-one"), UnixSeconds(1_000)));
    }

    #[test]
    fn a_credential_reference_is_never_bound_to_a_second_application() {
        let mut ledger = ledger_with_one_active_epoch();
        let error = ledger.mint(first_mint("app-two", "ref-one")).unwrap_err();
        assert_eq!(
            error,
            TenancyError::CredentialSharedAcrossApplications {
                reference: "ref-one".to_owned(),
                bound_to: application("app-one"),
            }
        );
        assert!(ledger.active_epoch(&application("app-two")).is_none());
    }

    #[test]
    fn a_credential_reference_is_never_bound_in_a_second_environment() {
        let mut ledger = ledger_with_one_active_epoch();
        let error = ledger
            .mint(MintRequest {
                environment: Environment::Staging,
                ..first_mint("app-one", "ref-one")
            })
            .unwrap_err();
        assert_eq!(
            error,
            TenancyError::CredentialSharedAcrossEnvironments {
                reference: "ref-one".to_owned(),
                bound_in: Environment::Production,
            }
        );
    }

    #[test]
    fn a_credential_reference_is_never_reused_even_within_its_own_application() {
        let mut ledger = ledger_with_one_active_epoch();
        let error = ledger
            .mint(rotation("app-one", "ref-one", window(2_000, 3_000)))
            .unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::CredentialSharedAcrossApplications { .. }
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_revoked_reference_still_reserves_itself_against_every_other_application() {
        let mut ledger = ledger_with_one_active_epoch();
        ledger
            .revoke(&application("app-one"), CredentialEpoch(1))
            .unwrap();

        let error = ledger.mint(first_mint("app-two", "ref-one")).unwrap_err();
        assert_eq!(
            error,
            TenancyError::CredentialSharedAcrossApplications {
                reference: "ref-one".to_owned(),
                bound_to: application("app-one"),
            }
        );

        let error = ledger
            .mint(MintRequest {
                environment: Environment::Staging,
                ..first_mint("app-one", "ref-one")
            })
            .unwrap_err();
        assert_eq!(
            error,
            TenancyError::CredentialSharedAcrossEnvironments {
                reference: "ref-one".to_owned(),
                bound_in: Environment::Production,
            }
        );
    }

    #[test]
    fn a_reference_the_ledger_has_never_bound_is_not_accepted() {
        let ledger = ledger_with_one_active_epoch();
        assert!(!ledger.accepts(&reference("ref-unknown"), UnixSeconds(1_000)));
        assert!(
            ledger
                .epoch_for_reference(&reference("ref-unknown"))
                .is_none()
        );
    }

    #[test]
    fn epoch_numbering_refuses_to_wrap_when_the_number_is_exhausted() {
        let mut ledger = ledger_with_one_active_epoch();
        renumber_sole_epoch(&mut ledger, &application("app-one"), u32::MAX);

        let error = ledger
            .mint(rotation("app-one", "ref-two", window(2_000, 3_000)))
            .unwrap_err();
        assert_eq!(
            error,
            TenancyError::CredentialEpochExhausted {
                application: application("app-one"),
            }
        );
        assert_eq!(ledger.epochs(&application("app-one")).count(), 1);
    }

    #[test]
    fn one_application_may_not_hold_more_epochs_than_the_declared_bound() {
        let mut ledger = ledger_with_one_active_epoch();
        for index in 1..MAX_EPOCHS_PER_APPLICATION {
            let at = 2_000 + index as u64;
            ledger
                .mint(MintRequest {
                    created_at: UnixSeconds(at),
                    rotation_window: Some(window(at, at + 100)),
                    ..first_mint("app-one", &format!("ref-{index}"))
                })
                .unwrap();
        }
        let at = 9_000_u64;
        let error = ledger
            .mint(MintRequest {
                created_at: UnixSeconds(at),
                rotation_window: Some(window(at, at + 100)),
                ..first_mint("app-one", "ref-overflow")
            })
            .unwrap_err();
        assert_eq!(
            error,
            TenancyError::RegistryCapacityExhausted {
                what: "credential epochs for one application",
                limit: MAX_EPOCHS_PER_APPLICATION,
            }
        );
    }

    #[test]
    fn the_ledger_may_not_hold_more_applications_than_the_declared_bound() {
        let mut ledger = CredentialLedger::new();
        for index in 0..MAX_LEDGER_APPLICATIONS {
            ledger
                .mint(first_mint(&format!("app-{index}"), &format!("ref-{index}")))
                .unwrap();
        }
        let error = ledger
            .mint(first_mint("app-overflow", "ref-overflow"))
            .unwrap_err();
        assert_eq!(
            error,
            TenancyError::RegistryCapacityExhausted {
                what: "applications with credential epochs",
                limit: MAX_LEDGER_APPLICATIONS,
            }
        );
    }
}

#[cfg(test)]
mod expiry_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn application(name: &str) -> ApplicationId {
        ApplicationId::new(name).unwrap()
    }

    fn reference(name: &str) -> CredentialReference {
        CredentialReference::new(name).unwrap()
    }

    #[test]
    fn an_expiry_at_or_before_creation_is_refused_rather_than_minted_useless() {
        for expiry in [999_u64, 1_000] {
            let mut ledger = CredentialLedger::new();
            let error = ledger
                .mint(MintRequest {
                    application: application("app-one"),
                    environment: Environment::Production,
                    reference: reference("cred-one"),
                    created_at: UnixSeconds(1_000),
                    expires_at: Some(UnixSeconds(expiry)),
                    rotation_window: None,
                })
                .unwrap_err();
            assert!(
                matches!(error, TenancyError::CredentialExpiryInvalid { .. }),
                "{expiry}: {error:?}"
            );
        }
    }

    #[test]
    fn an_expiry_one_second_after_creation_is_accepted() {
        let mut ledger = CredentialLedger::new();
        assert!(
            ledger
                .mint(MintRequest {
                    application: application("app-one"),
                    environment: Environment::Production,
                    reference: reference("cred-one"),
                    created_at: UnixSeconds(1_000),
                    expires_at: Some(UnixSeconds(1_001)),
                    rotation_window: None,
                })
                .is_ok()
        );
    }
}
