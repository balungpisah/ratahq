//! The Identity owner's aggregate: ceremonies, lifecycle, resolution, merge, and repair.
//!
//! [`IdentityRegister`] is the singular writer for person records, application memberships,
//! and bindings. Every command checks a bootstrap-minted [`crate::capability::RoleCapability`]
//! (see the crate-level "THE IN-PROCESS TRUST BOUNDARY" section), revalidates the
//! registry-resolved tenant
//! and the exact current participation epoch, applies an explicit state-machine edge, and
//! appends one [`crate::event::IdentityEvent`]. Nothing here patches state directly: there is
//! no setter and no administrative override, and the only rehydration is the revalidating
//! [`RegisterLoader`].
//!
//! # Cardinality, enforced by construction
//!
//! - one canonical [`SubjectId`] per person record, and creation refuses a second record for
//!   the same identifier;
//! - at most one **pair-reserving** membership per (`SubjectId`, `ApplicationId`) — stronger
//!   than counting `active`, so a second create is refused while the first relation is
//!   provisional, restricted, suspended, or leaving;
//! - at most one binding holding the reservation for one exact external key, across every
//!   subject and every application;
//! - exactly one immutable owning tenant per application, consumed from the registry;
//! - one membership handle is derived once and never reassigned.
//!
//! # Create is disjoint from reactivate
//!
//! [`IdentityRegister::enrol_application_account`] creates a person and their first
//! membership, then activates that membership. [`IdentityRegister::join_application`]
//! refuses an existing pair reservation with [`IdentityError::PairReservationHeld`].
//! A holder can add a verified provider login to their own membership through
//! [`IdentityRegister::link_binding_from_login`]. Reactivation requires
//! [`IdentityRegister::transition_membership`] with [`MembershipTransition::Reactivate`],
//! which exists only for `suspended` and requires the adjudicator role.

use std::collections::{BTreeMap, BTreeSet};

#[path = "register_departures.rs"]
mod departures;
pub use departures::DepartureStage;
#[path = "register_enrolment.rs"]
mod enrolment;

/// One standing merge in a subject's merge/claim component, used to group kept expired passkey
/// records by the innermost standing merge (deepest merged person in the chain).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct StandingMergeGroup {
    pub(super) case: ResolutionCaseId,
    /// Depth of `merge.duplicate` in the chain from the passkey owner (`1` for a direct merge
    /// into the owner, `2` for a merge into that merged person, and so on).
    pub(super) depth: usize,
    pub(super) ended: BTreeSet<BindingId>,
}

use ratahq_engine::{OperatorPrincipal, SubjectId};
use ratahq_state::{CowMap, CowSet, Depth};
use serde::{Deserialize, Serialize};

use crate::{
    capability::{ConstitutionalBootstrap, RoleCapability, require_capability},
    domain::{
        ApplicationAccountRef, ApplicationId, AuthenticatedPrincipal, BindingId, BindingKey,
        HandleDerivationKey, MembershipHandle, MembershipId, NamespaceVersion,
        ParticipationEpochId, ProofClass, ProviderRouteId, ResolutionCaseId, TenantId,
    },
    error::IdentityError,
    event::{DependencyFence, IdentityActorRole, IdentityEvent, IdentityEventKind},
    invitation::InvitationRecord,
    membership::{
        ApplicationMembershipView, BindingCause, BindingFence, BindingRecord, BindingState,
        BindingTransition, CreationRoute, MembershipRecord, MembershipState, MembershipTransition,
        StoredBindingRecord, next_binding_state, next_membership_state,
    },
    person::{
        ControlState, ParticipationEpochRecord, ParticipationEpochStatus, PersonDisposition,
        PersonRecord, ResolutionState, StoredPersonRecord, UncertaintyState,
    },
    provider_route::{ProviderRoute, SignInRoute, StoredProviderRoute},
    provider_verify::{LoginExpectation, VerifiedProviderLogin, verify_id_token},
    subject::{SubjectCapability, SubjectRelation, SubjectSessionAnchor, SubjectSessionClass},
};

// Each sibling holds one family of `IdentityRegister` inherent methods and sees this module's
// private items through `super::*`.
#[path = "register_indexes.rs"]
mod indexes;
use indexes::RegisterIndexes;
#[path = "register_merge.rs"]
mod merge;
pub use merge::{
    CancelledLeaves, DualControlApproval, ListedLeaves, MergeAuthorization, MergeBindingOutcome,
    MergeMembershipOutcome, MergeRecord, MergedBinding, MergedMembership, SplitAssignment,
    SplitAuthorization, SplitDepartureEvidence,
};
#[path = "register_journal.rs"]
mod journal;
pub use journal::{Events, RetainedEvents};
#[path = "register_rows.rs"]
mod rows;
pub use rows::{IDENTITY_COLLECTIONS, MEMBERSHIP as MEMBERSHIP_COLLECTION, RegisterLoader};
#[path = "register_return.rs"]
mod account_return;
#[path = "register_return_listed.rs"]
mod account_return_listed;
pub use account_return_listed::ClosedPerson;
#[path = "register_invitations.rs"]
mod invitations;
#[path = "register_linking.rs"]
mod linking;
#[path = "register_unlinking.rs"]
mod unlinking;
pub use unlinking::LinkedAccountChoice;
#[path = "register_passkeys.rs"]
mod passkeys;
#[path = "register_recovery.rs"]
mod recovery;
#[path = "register_removed_sign_ins.rs"]
mod removed_sign_ins;
pub use removed_sign_ins::{ListedSignIn, ListedSignInsApplied};
#[path = "register_restore.rs"]
mod restore;
#[path = "register_routes.rs"]
mod routes;
#[path = "register_sign_in_route.rs"]
mod sign_in_route;
#[path = "register_subject.rs"]
mod subject_commands;
#[cfg(test)]
#[path = "register_test_support.rs"]
mod test_support;
#[cfg(any(test, feature = "test-support"))]
use subject_commands::login_actor_ref;

/// How many of the newest identity events the register keeps, stored with it, for a store
/// adapter to journal. Older events are dropped, so no command or read may decide anything
/// from this journal: every fact a decision needs is state.
pub const MAX_RETAINED_IDENTITY_EVENTS: usize = 16_384;

/// Directory depth of each collection (see `ratahq_state::Depth`): population-scale ones at
/// three levels, administrative ones at one or two.
mod depths {
    use ratahq_state::Depth;

    pub(super) const POPULATION: Depth = Depth::Three;
    pub(super) const APPLICATIONS: Depth = Depth::Two;
    pub(super) const PROVIDER_ROUTES: Depth = Depth::Two;
    pub(super) const INVITATIONS: Depth = Depth::Three;
    pub(super) const RECOVERY_CODES: Depth = Depth::Three;
    pub(super) const RECOVERY_ATTEMPTS: Depth = Depth::Two;
    pub(super) const PASSKEYS: Depth = Depth::Three;
    pub(super) const MERGES: Depth = Depth::Two;
}

/// A map of `depth` holding `entries`, with no touched keys: a base, not a change.
fn base_map<K, V>(depth: Depth, entries: impl IntoIterator<Item = (K, V)>) -> CowMap<K, V>
where
    K: Ord + std::hash::Hash + Clone,
    V: Clone,
{
    let mut map = CowMap::with_depth(depth);
    for (key, value) in entries {
        map.insert(key, value);
    }
    map.take_dirty();
    map
}

fn base_set<K>(depth: Depth, keys: impl IntoIterator<Item = K>) -> CowSet<K>
where
    K: Ord + std::hash::Hash + Clone,
{
    let mut set = CowSet::with_depth(depth);
    for key in keys {
        set.insert(key);
    }
    set.take_dirty();
    set
}

/// The counter value in an id this register issued; `None` for an id of another form.
fn membership_ordinal(id: &MembershipId) -> Option<u64> {
    id.as_str().strip_prefix("mem-")?.parse().ok()
}

/// Every monotonic counter in this aggregate is bounded below `u64::MAX`. Restore refuses a
/// counter parked at the ceiling, so producers refuse the advance that would publish
/// unrestorable `MAX`. Every advance is `checked_add`-guarded and pre-validated before any
/// mutation, so no command can panic, wrap to a reused value, leave a partial mutation behind
/// on overflow, or commit rows that cannot restart.
fn checked_advance(value: u64, counter: &'static str) -> Result<u64, IdentityError> {
    let next = value
        .checked_add(1)
        .ok_or(IdentityError::OrdinalCeilingReached { counter })?;
    if next == u64::MAX {
        return Err(IdentityError::OrdinalCeilingReached { counter });
    }
    Ok(next)
}

/// The recorded create-or-bind branch. Exactly one is chosen and journalled per ceremony.
pub const BRANCH_CREATE_PROVISIONAL_PERSON: &str = "create-provisional-person";
pub const BRANCH_QUARANTINE_POSSIBLE_DUPLICATE: &str = "quarantine-possible-duplicate";
pub const BRANCH_REJECT_OR_DEFER: &str = "reject-or-defer";

/// The risk decision a quarantine branch records. Both are explicit uncertainty states; there
/// is no third "probably fine" value.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DuplicateRiskDecision {
    SuspectedDuplicate,
    Contested,
}

/// The branch recorded by the creation ceremony. Account enrolment uses
/// [`Self::CreateProvisionalPerson`]. Adding a provider binding to a membership instead
/// requires [`IdentityRegister::link_binding_from_login`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "branch", rename_all = "kebab-case")]
pub enum CeremonyBranch {
    /// The participant represents that they have no RataHQ person and policy permits
    /// creation. The person, its first participation epoch, and the first membership are
    /// created provisionally and atomically.
    CreateProvisionalPerson {
        subject: SubjectId,
        participation_epoch: ParticipationEpochId,
    },
    /// Current evidence conflicts or indicates a possible existing person. Nothing is
    /// revealed about the possible existing record.
    QuarantinePossibleDuplicate {
        subject: SubjectId,
        participation_epoch: ParticipationEpochId,
        case: ResolutionCaseId,
        decision: DuplicateRiskDecision,
    },
    /// Missing authority, stale proof, provider uncertainty, or unavailable review. It is
    /// never permission to guess.
    RejectOrDefer { reason_class: String },
}

/// One create-or-bind request.
///
/// It does not derive `Deserialize`: it carries an [`AuthenticatedPrincipal`], the unforgeable
/// result of a login, so a request must be assembled in-process from a real authentication
/// rather than parsed from caller-supplied bytes. It keeps `Serialize` for journalling.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CreateOrBindRequest {
    pub authenticated: AuthenticatedPrincipal,
    pub application: ApplicationId,
    pub route: CreationRoute,
    pub branch: CeremonyBranch,
}

/// The Identity owner's own record of a ceremony. It is internal: the application-facing part
/// is [`CeremonyRecord::outcome`], which carries no canonical or internal identifier.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CeremonyRecord {
    pub branch: String,
    pub outcome: ResolutionOutcome,
    pub subject: Option<SubjectId>,
    pub membership: Option<MembershipId>,
    pub binding: Option<BindingId>,
    pub recorded_uncertainty: Option<UncertaintyState>,
    pub reason_class: Option<String>,
}

/// The complete resolution vocabulary, transcribed from the card. Success returns only the
/// current handle, membership state and epochs, and bounded participation status. It never
/// returns a `SubjectId`, `ParticipationEpochId`, or `MembershipId`, and a terminal result
/// never returns the old handle as current.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "outcome", rename_all = "kebab-case")]
pub enum ResolutionOutcome {
    ResolvedMembership { view: ApplicationMembershipView },
    Unbound,
    Provisional { view: ApplicationMembershipView },
    Restricted { view: ApplicationMembershipView },
    Suspended { view: ApplicationMembershipView },
    Leaving { view: ApplicationMembershipView },
    Terminated,
    Superseded,
    Tombstoned,
    SuspectedDuplicate,
    Contested,
    ProviderUnavailable,
    NamespaceUnsupported,
}

/// The Identity owner's aggregate.
///
/// Serializing the register serializes operator-internal state, including the
/// [`HandleDerivationKey`]. A caller must never expose the register's serialized form to an
/// application; the application-facing forms are [`ApplicationMembershipView`] and
/// [`ResolutionOutcome`]. `Debug` of the key redacts the secret so logs cannot print it.
///
/// It deliberately does not derive `Deserialize`. A derived deserializer would trust arbitrary
/// bytes to reconstruct the live aggregate, letting a crafted snapshot install duplicate or
/// dangling reservations, a `next_membership_ordinal` of `u64::MAX`, or a live binding carrying
/// a forged external key. Rehydration goes through [`RegisterLoader`], which rebuilds the
/// aggregate from its rows and rechecks every STRUCTURAL invariant (listed in the crate
/// documentation) before returning it. That is not a proof of historical truth.
/// It keeps `Serialize` so a store adapter can still journal the register.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct IdentityRegister {
    operator: OperatorPrincipal,
    #[serde(serialize_with = "crate::domain::serialize_handle_derivation_key")]
    handle_key: HandleDerivationKey,
    applications: CowMap<ApplicationId, TenantId>,
    /// `application|route -> route`: per-application OIDC trust material registered by the
    /// owning tenant's administrator. The only source of verified provider logins.
    provider_routes: CowMap<String, ProviderRoute>,
    /// `invitation verifier -> record`: outstanding single-use first-binding invitations.
    invitations: CowMap<String, InvitationRecord>,
    /// `membership -> enrolled recovery-code set` (lookups and keyed verifiers only).
    recovery_codes: CowMap<MembershipId, crate::recovery::RecoveryCodeSet>,
    /// `person -> begun recovery attempt`.
    recovery_attempts: CowMap<SubjectId, crate::recovery::RecoveryAttempt>,
    /// `person -> passkeys of the RataHQ account` (public keys only).
    passkeys: CowMap<SubjectId, crate::passkey::PasskeySet>,
    persons: CowMap<SubjectId, PersonRecord>,
    memberships: CowMap<MembershipId, MembershipRecord>,
    /// `subject|application -> membership`, holding the pair reservation.
    pair_reservations: CowMap<String, MembershipId>,
    bindings: CowMap<BindingId, BindingRecord>,
    /// Canonical external key -> the binding that holds its reservation.
    key_reservations: CowMap<String, BindingId>,
    issued_handles: CowSet<MembershipHandle>,
    merges: CowMap<ResolutionCaseId, MergeRecord>,
    splits: CowSet<ResolutionCaseId>,
    next_membership_ordinal: u64,
    next_binding_ordinal: u64,
    next_sequence: u64,
    events: RetainedEvents,
    #[serde(skip)]
    indexes: RegisterIndexes,
}

fn revalidate_membership_tenant(
    owning_tenant: Option<&TenantId>,
    membership: &MembershipRecord,
) -> Result<(), IdentityError> {
    let current = owning_tenant.ok_or_else(|| IdentityError::ApplicationNotRegistered {
        application: membership.application.to_string(),
    })?;
    if current != &membership.tenant {
        return Err(IdentityError::ApplicationTenantImmutable {
            application: membership.application.to_string(),
            owning_tenant: current.to_string(),
            attempted_tenant: membership.tenant.to_string(),
        });
    }
    Ok(())
}

fn random_id(field: &'static str) -> Result<[u8; 32], IdentityError> {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut id = [0; 32];
    SystemRandom::new()
        .fill(&mut id)
        .map_err(|_| IdentityError::InvalidIdentifier {
            field,
            reason: "random source unavailable".into(),
        })?;
    Ok(id)
}

/// A fresh command input consumed by exactly one departure. Restoring an
/// older database must never issue an identifier from a discarded timeline.
pub struct DepartureId([u8; 32]);

impl DepartureId {
    pub fn fresh() -> Result<Self, IdentityError> {
        random_id("departure").map(Self)
    }

    /// Deterministic input for comparing two executions of one command.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_test(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

impl IdentityRegister {
    /// Apply a command to a working copy of the whole register and install it only after the
    /// command succeeds. For merge and split, whose chains of individually authorized
    /// transitions are not preflighted as a whole, and for commands that prove at their end that
    /// the next start accepts the result. The copy shares every collection with the
    /// register, so it costs one reference count per collection; a refusal drops it with the
    /// keys it touched.
    fn transact<T>(
        &mut self,
        command: impl FnOnce(&mut Self) -> Result<T, IdentityError>,
    ) -> Result<T, IdentityError> {
        let mut working = self.clone();
        let result = command(&mut working)?;
        *self = working;
        Ok(result)
    }

    /// Run a command whose every refusal is proved before its first write, so a refused
    /// command leaves the register unchanged without a working copy. Every public mutating
    /// command runs through here. Under this crate's tests a refusal that wrote anything
    /// panics, and every command's targeted change set must equal the full row difference of
    /// the states before and after it (`register_rows::assert_change_capture`), so the whole
    /// suite checks both proofs.
    fn preflighted<T>(
        &mut self,
        command: impl FnOnce(&mut Self) -> Result<T, IdentityError>,
    ) -> Result<T, IdentityError> {
        #[cfg(test)]
        let (before, scope) = (self.clone(), rows::CommandScope::enter());
        let result = command(self);
        #[cfg(test)]
        {
            if let Err(error) = &result {
                assert!(
                    *self == before,
                    "a refused command ({error:?}) wrote state before refusing"
                );
            }
            self.assert_change_capture(&before, result.is_err(), &scope);
        }
        result
    }

    pub fn new(
        operator: OperatorPrincipal,
        handle_key: HandleDerivationKey,
    ) -> (Self, ConstitutionalBootstrap) {
        let register = Self {
            operator,
            handle_key,
            applications: CowMap::with_depth(depths::APPLICATIONS),
            provider_routes: CowMap::with_depth(depths::PROVIDER_ROUTES),
            invitations: CowMap::with_depth(depths::INVITATIONS),
            recovery_codes: CowMap::with_depth(depths::RECOVERY_CODES),
            recovery_attempts: CowMap::with_depth(depths::RECOVERY_ATTEMPTS),
            passkeys: CowMap::with_depth(depths::PASSKEYS),
            persons: CowMap::with_depth(depths::POPULATION),
            memberships: CowMap::with_depth(depths::POPULATION),
            pair_reservations: CowMap::with_depth(depths::POPULATION),
            bindings: CowMap::with_depth(depths::POPULATION),
            key_reservations: CowMap::with_depth(depths::POPULATION),
            issued_handles: CowSet::with_depth(depths::POPULATION),
            merges: CowMap::with_depth(depths::MERGES),
            splits: CowSet::with_depth(depths::MERGES),
            next_membership_ordinal: 1,
            next_binding_ordinal: 1,
            next_sequence: 1,
            events: RetainedEvents::empty(1),
            indexes: RegisterIndexes::default(),
        };
        (register, ConstitutionalBootstrap::new())
    }

    /// Write the canonical serialized form without cloning the register.
    pub fn write_snapshot(&self, writer: impl std::io::Write) -> serde_json::Result<()> {
        serde_json::to_writer(writer, self)
    }

    pub fn operator(&self) -> &OperatorPrincipal {
        &self.operator
    }

    /// The bounded recent journal: the newest [`MAX_RETAINED_IDENTITY_EVENTS`] events, gapless
    /// and in sequence order, for a store adapter to journal. No decision reads it.
    pub fn events(&self) -> &RetainedEvents {
        &self.events
    }

    pub fn person(&self, subject: &SubjectId) -> Option<&PersonRecord> {
        self.persons.get(subject)
    }

    pub fn membership(&self, membership: &MembershipId) -> Option<&MembershipRecord> {
        self.memberships.get(membership)
    }

    pub fn binding(&self, binding: &BindingId) -> Option<&BindingRecord> {
        self.bindings.get(binding)
    }

    pub fn merge_record(&self, case: &ResolutionCaseId) -> Option<&MergeRecord> {
        self.merges.get(case)
    }

    /// The membership currently holding the (`subject`, `application`) pair reservation, if
    /// any. Terminal memberships never appear here.
    pub fn pair_reserving_membership(
        &self,
        subject: &SubjectId,
        application: &ApplicationId,
    ) -> Option<&MembershipRecord> {
        self.pair_reservations
            .get(&pair_key(subject, application))
            .and_then(|membership| self.memberships.get(membership))
    }

    // -----------------------------------------------------------------------------------
    // Registry facts
    // -----------------------------------------------------------------------------------

    /// Consume the registry's `ApplicationId -> TenantId` fact.
    ///
    /// The Identity owner cannot invent or override it: re-registering an application under a
    /// different tenant refuses, because a tenant change is a successor `ApplicationId` and
    /// never a mutation. Re-registering with the same tenant is idempotent.
    pub fn register_application(
        &mut self,
        cap: &RoleCapability,
        application: ApplicationId,
        tenant: TenantId,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::TenantAdministrator],
                "register-application",
            )?;
            if let Some(existing) = register.applications.get(&application) {
                if existing != &tenant {
                    return Err(IdentityError::ApplicationTenantImmutable {
                        application: application.to_string(),
                        owning_tenant: existing.to_string(),
                        attempted_tenant: tenant.to_string(),
                    });
                }
                return Ok(());
            }
            // Journal budget proved BEFORE the registry fact is installed: a sequence-ceiling
            // refusal must not leave an application registered that was never journalled.
            register.require_sequence_headroom(1)?;
            register
                .applications
                .insert(application.clone(), tenant.clone());
            register.append(
                cap,
                IdentityEventKind::ApplicationRegistered,
                EventRefs {
                    application: Some(application),
                    tenant: Some(tenant),
                    ..EventRefs::default()
                },
                "registry-fact-consumed",
                DependencyFence::NONE,
            )?;
            Ok(())
        })
    }

    /// The registry-consumed owning tenant of an application, if registered.
    pub fn application_tenant(&self, application: &ApplicationId) -> Option<&TenantId> {
        self.applications.get(application)
    }

    fn owning_tenant(&self, application: &ApplicationId) -> Result<TenantId, IdentityError> {
        self.applications.get(application).cloned().ok_or_else(|| {
            IdentityError::ApplicationNotRegistered {
                application: application.to_string(),
            }
        })
    }

    // -----------------------------------------------------------------------------------
    // Authentication mints: the only public way to obtain an AuthenticatedPrincipal
    // -----------------------------------------------------------------------------------

    /// Verify one ID token offline against the application's registered route. Every
    /// refusal is [`IdentityError::ProviderLoginRefused`] with a fixed reason class.
    pub fn verify_provider_login(
        &self,
        application: &ApplicationId,
        route: &ProviderRouteId,
        id_token: &str,
        expectation: &LoginExpectation<'_>,
    ) -> Result<VerifiedProviderLogin, IdentityError> {
        let route =
            self.provider_route(application, route)
                .ok_or(IdentityError::ProviderLoginRefused {
                    reason: "route-unknown",
                })?;
        verify_id_token(route, id_token, expectation).map_err(|rejection| {
            IdentityError::ProviderLoginRefused {
                reason: rejection.reason_class(),
            }
        })
    }

    /// Mint the login result of a verified ID token. The route must still be registered,
    /// active, at the key-set version that verified the token, and owned by the
    /// application's registry-resolved tenant.
    ///
    /// The login is consumed by value and must be current at `now`
    /// (`require_current_login`): the same route checks as at verification, and no older
    /// than [`crate::provider_verify::MAX_LOGIN_AGE_SECONDS`].
    ///
    /// Crate-private: a login-derived [`AuthenticatedPrincipal`] is `Clone`, so it never
    /// leaves the register. Every public entry that needs one —
    /// [`Self::create_or_bind_from_login`], [`Self::link_binding_from_login`],
    /// [`Self::login_session_capability`] — takes the non-`Clone` [`VerifiedProviderLogin`] and the
    /// current time instead, so a login is single-use and cannot outlive its route or age.
    pub(crate) fn authenticate_provider_login(
        &self,
        verified: VerifiedProviderLogin,
        now: u64,
    ) -> Result<AuthenticatedPrincipal, IdentityError> {
        self.require_current_login(&verified, now)?;
        Ok(AuthenticatedPrincipal::from_provider_login(
            verified.principal,
            verified.application,
            verified.authenticated_at,
            verified.sign_in_route,
        ))
    }

    /// Mint the login result of an application-local credential, recovery, or invitation check
    /// against one account key.
    ///
    /// The application must carry a registry-consumed owning tenant — a fact only the register
    /// holds — the account must belong to that same application, and a provider-assertion proof
    /// class is refused over an account key, so this mint cannot launder an application account
    /// into a provider assertion.
    /// Application declarations are also refused here; they require the sealed enrolment command.
    ///
    /// The residual trust assumption is the mirror of the provider one: this crate performs no
    /// credential check, no recovery challenge, and no invitation redemption. It records the
    /// class of check a caller asserts it performed.
    ///
    /// TEST SUPPORT ONLY: no service command reaches it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn authenticate_account_login(
        &self,
        cap: &RoleCapability,
        account: ApplicationAccountRef,
        application: &ApplicationId,
        proof_class: ProofClass,
    ) -> Result<AuthenticatedPrincipal, IdentityError> {
        // RataHQ verifies no application-local credential, so only operator provisioning may
        // assert one, and only for the provisioning ceremony it is limited to.
        require_capability(
            cap,
            &[IdentityActorRole::IdentityProvisioner],
            "authenticate-account-login",
        )?;
        if proof_class == ProofClass::ApplicationDeclaration {
            return Err(IdentityError::NamespaceUnsupported {
                detail: "application declarations require a sealed enrolment capability".to_owned(),
            });
        }
        self.owning_tenant(application)?;
        AuthenticatedPrincipal::from_account_login(account, application.clone(), proof_class)
    }

    // -----------------------------------------------------------------------------------
    // Resolution
    // -----------------------------------------------------------------------------------

    /// Resolve a verified adapter result plus an application to one bounded outcome.
    ///
    /// A key with no reservation is `unbound`, which starts no implicit person, epoch, or
    /// membership. A reservation held by a membership in a *different* application is also
    /// reported as `unbound`: disclosing that the key exists elsewhere would tell this
    /// application about another application's account. The subsequent create then refuses
    /// with a conflict rather than binding a second person.
    pub fn resolve(
        &self,
        key: &BindingKey,
        application: &ApplicationId,
    ) -> Result<ResolutionOutcome, IdentityError> {
        if !self.applications.contains_key(application) {
            return Err(IdentityError::ApplicationNotRegistered {
                application: application.to_string(),
            });
        }
        let Some(binding_id) = self.key_reservations.get(&key.canonical()) else {
            return Ok(ResolutionOutcome::Unbound);
        };
        let Some(binding) = self.bindings.get(binding_id) else {
            return Ok(ResolutionOutcome::Unbound);
        };
        let Some(membership) = self.memberships.get(&binding.membership_id) else {
            return Ok(ResolutionOutcome::Unbound);
        };
        if &membership.application != application {
            return Ok(ResolutionOutcome::Unbound);
        }
        let Some(person) = self.persons.get(&membership.subject) else {
            return Ok(ResolutionOutcome::Unbound);
        };
        match person.uncertainty() {
            Some(UncertaintyState::SuspectedDuplicate) => {
                return Ok(ResolutionOutcome::SuspectedDuplicate);
            }
            Some(UncertaintyState::Contested) => return Ok(ResolutionOutcome::Contested),
            Some(UncertaintyState::Provisional) | None => {}
        }
        let view = membership.view(person.participation.status);
        Ok(match membership.state {
            MembershipState::Active if binding.state == BindingState::Active => {
                ResolutionOutcome::ResolvedMembership { view }
            }
            // A quarantined binding resolves no ordinary login. It never downgrades to
            // `unbound`, which would invite a second creation.
            MembershipState::Active => ResolutionOutcome::Suspended { view },
            MembershipState::Provisional => ResolutionOutcome::Provisional { view },
            MembershipState::Restricted => ResolutionOutcome::Restricted { view },
            MembershipState::Suspended => ResolutionOutcome::Suspended { view },
            MembershipState::Leaving => ResolutionOutcome::Leaving { view },
            MembershipState::Terminated => ResolutionOutcome::Terminated,
            MembershipState::Superseded => ResolutionOutcome::Superseded,
            MembershipState::Tombstoned => ResolutionOutcome::Tombstoned,
        })
    }

    /// The application-facing view of one membership, or `None` when the pair holds no
    /// current membership.
    pub fn membership_view(
        &self,
        subject: &SubjectId,
        application: &ApplicationId,
    ) -> Option<ApplicationMembershipView> {
        let membership = self.pair_reserving_membership(subject, application)?;
        let person = self.persons.get(subject)?;
        Some(membership.view(person.participation.status))
    }

    /// The membership whose derived [`MembershipHandle`] this is, when the handle was issued
    /// for `application` and still names a record.
    ///
    /// Handles are unguessable and scoped: one application's handle never resolves inside
    /// another, and a terminal membership's handle resolves to that terminal record — the
    /// caller decides which states admit effects. A handle names one membership in the whole
    /// register (restore refuses a shared one).
    pub fn membership_by_handle(
        &self,
        application: &ApplicationId,
        handle: &MembershipHandle,
    ) -> Option<&MembershipRecord> {
        self.indexes
            .membership_with_handle(handle)
            .and_then(|membership| self.memberships.get(membership))
            .filter(|membership| &membership.application == application)
    }

    // -----------------------------------------------------------------------------------
    // Create-or-bind
    // -----------------------------------------------------------------------------------

    /// The one create-or-bind ceremony. OAuth and direct signup both enter here and exactly
    /// one branch is recorded. Key availability plus every ordinal, epoch, revision, and event
    /// budget is proved before the first mutation, so a refusal leaves nothing behind.
    ///
    /// TEST SUPPORT ONLY: no service command reaches it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn create_or_bind(
        &mut self,
        cap: &RoleCapability,
        request: CreateOrBindRequest,
    ) -> Result<CeremonyRecord, IdentityError> {
        self.preflighted(|register| {
            // Operator provisioning: create a provisional person with its first membership from an
            // application-local account, or record a refusal. It can never quarantine a duplicate
            // or present a provider login.
            require_capability(
                cap,
                &[IdentityActorRole::IdentityProvisioner],
                "create-or-bind",
            )?;
            if !matches!(
                request.branch,
                CeremonyBranch::CreateProvisionalPerson { .. }
                    | CeremonyBranch::RejectOrDefer { .. }
            ) || request.authenticated.proof_class() == ProofClass::ProviderAssertion
            {
                return Err(IdentityError::AuthorityInsufficient {
                    action: "create-or-bind",
                    required: IdentityActorRole::SubjectController.as_token(),
                    presented: IdentityActorRole::IdentityProvisioner.as_token(),
                });
            }
            register.run_create_or_bind(cap, request)
        })
    }

    /// The create-or-bind ceremony entered by the holder of a verified provider login with no
    /// existing person: create a provisional person, quarantine a suspected duplicate, or
    /// record a refusal. Adding a principal to the holder's own membership is
    /// [`Self::link_binding_from_login`].
    ///
    /// Consumes the verified login and rechecks it at `now` (route, key-set version, tenant,
    /// age). The ceremony's application is the login's own.
    ///
    /// TEST SUPPORT ONLY: no service command reaches it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn create_or_bind_from_login(
        &mut self,
        verified: VerifiedProviderLogin,
        now: u64,
        route: CreationRoute,
        branch: CeremonyBranch,
    ) -> Result<CeremonyRecord, IdentityError> {
        self.preflighted(|register| {
            let application = verified.application.clone();
            let authenticated = register.authenticate_provider_login(verified, now)?;
            let request = CreateOrBindRequest {
                authenticated,
                application,
                route,
                branch,
            };
            let cap = RoleCapability::subject_controller(login_actor_ref(
                request.authenticated.key(),
                &request.application,
            )?);
            register.run_create_or_bind(&cap, request)
        })
    }

    fn run_create_or_bind(
        &mut self,
        cap: &RoleCapability,
        request: CreateOrBindRequest,
    ) -> Result<CeremonyRecord, IdentityError> {
        request
            .authenticated
            .require_application(&request.application)?;
        let _tenant = self.owning_tenant(&request.application)?;
        self.apply_create_or_bind(cap, request)
    }

    fn apply_create_or_bind(
        &mut self,
        cap: &RoleCapability,
        request: CreateOrBindRequest,
    ) -> Result<CeremonyRecord, IdentityError> {
        let tenant = self.owning_tenant(&request.application)?;

        match request.branch.clone() {
            CeremonyBranch::RejectOrDefer { reason_class } => {
                self.append(
                    cap,
                    IdentityEventKind::CeremonyBranchRecorded {
                        branch: BRANCH_REJECT_OR_DEFER.to_owned(),
                    },
                    EventRefs {
                        application: Some(request.application.clone()),
                        tenant: Some(tenant),
                        proof_class: Some(request.authenticated.proof_class()),
                        ..EventRefs::default()
                    },
                    &reason_class,
                    DependencyFence::NONE,
                )?;
                Ok(CeremonyRecord {
                    branch: BRANCH_REJECT_OR_DEFER.to_owned(),
                    outcome: ResolutionOutcome::Unbound,
                    subject: None,
                    membership: None,
                    binding: None,
                    recorded_uncertainty: None,
                    reason_class: Some(reason_class),
                })
            }
            CeremonyBranch::CreateProvisionalPerson {
                subject,
                participation_epoch,
            } => self.create_person_branch(
                cap,
                &request,
                &tenant,
                subject,
                participation_epoch,
                None,
                BRANCH_CREATE_PROVISIONAL_PERSON,
            ),
            CeremonyBranch::QuarantinePossibleDuplicate {
                subject,
                participation_epoch,
                case,
                decision,
            } => self.create_person_branch(
                cap,
                &request,
                &tenant,
                subject,
                participation_epoch,
                Some((case, decision)),
                BRANCH_QUARANTINE_POSSIBLE_DUPLICATE,
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn create_person_branch(
        &mut self,
        cap: &RoleCapability,
        request: &CreateOrBindRequest,
        tenant: &TenantId,
        subject: SubjectId,
        participation_epoch: ParticipationEpochId,
        risk: Option<(ResolutionCaseId, DuplicateRiskDecision)>,
        branch: &'static str,
    ) -> Result<CeremonyRecord, IdentityError> {
        if self.persons.contains_key(&subject) {
            return Err(IdentityError::SubjectAlreadyExists {
                subject: subject.to_string(),
            });
        }
        if self
            .key_reservations
            .contains_key(&request.authenticated.key().canonical())
        {
            // The key is already reserved. A conflict never creates a second person and
            // never says whose reservation it is.
            return Err(IdentityError::BindingKeyReserved {
                key: request.authenticated.key().canonical(),
            });
        }
        let resolution = match &risk {
            None => ResolutionState::Settled,
            Some((case, DuplicateRiskDecision::SuspectedDuplicate)) => {
                ResolutionState::SuspectedDuplicate { case: case.clone() }
            }
            Some((case, DuplicateRiskDecision::Contested)) => {
                ResolutionState::Contested { case: case.clone() }
            }
        };
        let person = PersonRecord {
            subject: subject.clone(),
            disposition: PersonDisposition::Provisional,
            control: ControlState::Controlled,
            resolution,
            participation: ParticipationEpochRecord {
                epoch: participation_epoch.clone(),
                status: ParticipationEpochStatus::Proposed,
                ordinal: 1,
            },
            person_epoch: 1,
            separated_by_split: None,
            compromise_recorders: BTreeSet::new(),
            compromise_held_names: BTreeSet::new(),
            closures: BTreeMap::new(),
            listed_recorders: BTreeSet::new(),
            closed_access: None,
            returns: BTreeSet::new(),
            stopped_return: None,
        };
        let uncertainty = person.uncertainty();
        // Person creation, the optional resolution case, the membership, the binding, and the
        // ceremony record — the whole budget, both identifier allocations and the new handle,
        // proved before the person is installed, so no refusal can leave a person record
        // behind. A subject with no person holds no membership, so the plan made now is the
        // one `open_membership` makes after the insert.
        self.require_sequence_headroom(if risk.is_some() { 5 } else { 4 })?;
        self.plan_membership(&subject, &request.application)?;
        checked_advance(self.next_binding_ordinal, "binding")?;
        self.persons.insert(subject.clone(), person);
        self.append(
            cap,
            IdentityEventKind::PersonCreated,
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(1),
                proof_class: Some(request.authenticated.proof_class()),
                ..EventRefs::default()
            },
            "provisional-person-created",
            DependencyFence::NONE,
        )?;
        if let Some((case, decision)) = &risk {
            self.append(
                cap,
                IdentityEventKind::ResolutionCaseOpened {
                    case: case.clone(),
                    state: match decision {
                        DuplicateRiskDecision::SuspectedDuplicate => "suspected-duplicate",
                        DuplicateRiskDecision::Contested => "contested",
                    }
                    .to_owned(),
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    person_epoch: Some(1),
                    ..EventRefs::default()
                },
                "possible-existing-person",
                DependencyFence::NONE,
            )?;
        }
        let membership = self.open_membership(
            cap,
            &subject,
            &request.application,
            tenant,
            &participation_epoch,
            MembershipState::Provisional,
            request.route,
        )?;
        let binding = self.attach_binding(
            cap,
            &membership,
            request.authenticated.key().clone(),
            request.authenticated.sign_in_route().cloned(),
            request.authenticated.proof_class(),
            binding_cause(request.route),
            if risk.is_some() {
                BindingState::Quarantined
            } else {
                BindingState::Active
            },
        )?;
        let outcome = self.outcome_for(&membership);
        self.append(
            cap,
            IdentityEventKind::CeremonyBranchRecorded {
                branch: branch.to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                application: Some(request.application.clone()),
                tenant: Some(tenant.clone()),
                membership: Some(membership.clone()),
                binding: Some(binding.clone()),
                proof_class: Some(request.authenticated.proof_class()),
                person_epoch: Some(1),
                ..EventRefs::default()
            },
            branch,
            DependencyFence::NONE,
        )?;
        Ok(CeremonyRecord {
            branch: branch.to_owned(),
            outcome,
            subject: Some(subject),
            membership: Some(membership),
            binding: Some(binding),
            recorded_uncertainty: uncertainty,
            reason_class: None,
        })
    }

    /// Allocate the sole pair-reserving membership for one person in one application.
    ///
    /// It refuses with [`IdentityError::PairReservationHeld`] when any pair-reserving
    /// membership already exists — it is never a reactivation and never a second relation. It
    /// may enter `active` only under an active participation epoch and a settled canonical
    /// person; otherwise it enters `provisional`. It imports no application role as RataHQ
    /// authority.
    pub fn join_application(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        application: &ApplicationId,
        route: CreationRoute,
    ) -> Result<MembershipId, IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[
                    IdentityActorRole::IdentityProvisioner,
                    IdentityActorRole::SubjectController,
                ],
                "join-application",
            )?;
            let tenant = register.owning_tenant(application)?;
            let person = register.persons.get(subject).cloned().ok_or_else(|| {
                IdentityError::UnknownSubject {
                    subject: subject.to_string(),
                }
            })?;
            if !person.control.is_current() {
                return Err(IdentityError::ControlNotCurrent {
                    subject: subject.to_string(),
                    control: person.control.as_token(),
                    action: "join an application",
                });
            }
            if !person.admits_relation() {
                return Err(IdentityError::ControlNotCurrent {
                    subject: subject.to_string(),
                    control: person.disposition.as_token(),
                    action: "join an application",
                });
            }
            let state = if person.uncertainty().is_none()
                && matches!(person.disposition, PersonDisposition::Canonical)
                && person.participation.status == ParticipationEpochStatus::Active
            {
                MembershipState::Active
            } else {
                MembershipState::Provisional
            };
            register.open_membership(
                cap,
                subject,
                application,
                &tenant,
                &person.participation.epoch,
                state,
                route,
            )
        })
    }

    // -----------------------------------------------------------------------------------
    // Person lifecycle
    // -----------------------------------------------------------------------------------

    /// Activate the person's one proposed participation epoch after its decision manifest is
    /// complete. No membership becomes active before this.
    ///
    /// The person and journal counters are preflighted before the state change, so a typed
    /// refusal cannot publish either half of the state-plus-event transaction.
    pub fn activate_participation_epoch(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::ConstitutionalPolicyAuthority],
                "activate-participation-epoch",
            )?;
            register.require_sequence_headroom(1)?;
            let person = register.person_mut(subject)?;
            let before = person.participation.status;
            if before != ParticipationEpochStatus::Proposed {
                return Err(IdentityError::ParticipationEpochNotActive {
                    epoch: person.participation.epoch.to_string(),
                    status: before.as_token(),
                });
            }
            let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
            person.participation.status = ParticipationEpochStatus::Active;
            person.person_epoch = person_epoch;
            register.append(
                cap,
                IdentityEventKind::ParticipationEpochStatusChanged {
                    before: before.as_token().to_owned(),
                    after: "active".to_owned(),
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    person_epoch: Some(person_epoch),
                    ..EventRefs::default()
                },
                "epoch-decision-manifest-complete",
                DependencyFence::NONE,
            )?;
            Ok(())
        })
    }

    /// Adjudicate a provisional root as this human's canonical record, after the declared
    /// duplicate review. It is never automatic and never a side effect of activity.
    ///
    /// The person and journal counters are preflighted before the state change, so a typed
    /// refusal cannot publish either half of the state-plus-event transaction.
    pub fn canonicalize_person(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::IdentityAdjudicator],
                "canonicalize-person",
            )?;
            register.require_sequence_headroom(1)?;
            let person = register.person_mut(subject)?;
            if !matches!(person.disposition, PersonDisposition::Provisional) {
                return Err(IdentityError::ControlNotCurrent {
                    subject: subject.to_string(),
                    control: person.disposition.as_token(),
                    action: "become canonical",
                });
            }
            if !matches!(person.resolution, ResolutionState::Settled) {
                return Err(IdentityError::ResolutionCaseOpen {
                    case: person
                        .resolution
                        .case()
                        .map(ToString::to_string)
                        .unwrap_or_default(),
                    subject: subject.to_string(),
                });
            }
            let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
            person.disposition = PersonDisposition::Canonical;
            person.person_epoch = person_epoch;
            register.append(
                cap,
                IdentityEventKind::PersonDispositionChanged {
                    before: "provisional".to_owned(),
                    after: "canonical".to_owned(),
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    person_epoch: Some(person_epoch),
                    ..EventRefs::default()
                },
                reason_class,
                DependencyFence::NONE,
            )?;
            Ok(())
        })
    }

    /// Open a suspected-duplicate or contested case against a person. The membership is not
    /// silently downgraded here: the adjudicator applies the exact risk decision through
    /// [`Self::transition_membership`].
    ///
    /// The person and journal counters are preflighted before the case change, so a typed
    /// refusal cannot publish either half of the state-plus-event transaction.
    pub fn open_resolution_case(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        case: ResolutionCaseId,
        decision: DuplicateRiskDecision,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::IdentityAdjudicator],
                "open-resolution-case",
            )?;
            register.require_sequence_headroom(1)?;
            let person = register.person_mut(subject)?;
            if let Some(open) = person.resolution.case() {
                return Err(IdentityError::ResolutionCaseOpen {
                    case: open.to_string(),
                    subject: subject.to_string(),
                });
            }
            let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
            person.resolution = match decision {
                DuplicateRiskDecision::SuspectedDuplicate => {
                    ResolutionState::SuspectedDuplicate { case: case.clone() }
                }
                DuplicateRiskDecision::Contested => {
                    ResolutionState::Contested { case: case.clone() }
                }
            };
            person.person_epoch = person_epoch;
            let state = person.resolution.as_token();
            register.append(
                cap,
                IdentityEventKind::ResolutionCaseOpened {
                    case,
                    state: state.to_owned(),
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    person_epoch: Some(person_epoch),
                    ..EventRefs::default()
                },
                reason_class,
                DependencyFence::EXHAUSTIVE,
            )?;
            Ok(())
        })
    }

    /// Close the person's open case. The person returns to `settled`.
    ///
    /// The person and journal counters are preflighted before the case change, so a typed
    /// refusal cannot publish either half of the state-plus-event transaction.
    pub fn close_resolution_case(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        case: &ResolutionCaseId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::IdentityAdjudicator],
                "close-resolution-case",
            )?;
            register.require_sequence_headroom(1)?;
            let person = register.person_mut(subject)?;
            if person.resolution.case() != Some(case) {
                return Err(IdentityError::ResolutionCaseAbsent {
                    case: case.to_string(),
                    subject: subject.to_string(),
                });
            }
            let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
            let state = person.resolution.as_token();
            person.resolution = ResolutionState::Settled;
            person.person_epoch = person_epoch;
            register.append(
                cap,
                IdentityEventKind::ResolutionCaseClosed {
                    case: case.clone(),
                    state: state.to_owned(),
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    person_epoch: Some(person_epoch),
                    ..EventRefs::default()
                },
                reason_class,
                DependencyFence::EXHAUSTIVE,
            )?;
            register.settle_waiting_unlinks(cap);
            Ok(())
        })
    }

    // -----------------------------------------------------------------------------------
    // Membership lifecycle
    // -----------------------------------------------------------------------------------

    /// Apply one named membership transition.
    ///
    /// The edge must exist in [`next_membership_state`], the actor must hold the role that
    /// transition requires, the registry tenant is revalidated, and activation additionally
    /// requires a settled canonical person under current control whose exact bound
    /// participation epoch is active.
    pub fn transition_membership(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
        transition: MembershipTransition,
        reason_class: &str,
    ) -> Result<MembershipState, IdentityError> {
        self.preflighted(|register| {
            let after = register.settle_membership(cap, membership_id, transition, reason_class)?;
            if transition == MembershipTransition::Supersede
                && let Some(ended) = register.memberships.get_mut(membership_id)
            {
                ended.superseded_alone_by = Some(cap.actor().actor_ref);
            }
            if matches!(
                transition,
                MembershipTransition::Supersede | MembershipTransition::Tombstone
            ) {
                let sign_ins: Vec<BindingId> = register
                    .provider_bindings_of(membership_id)
                    .map(|binding| binding.binding_id.clone())
                    .collect();
                for sign_in in sign_ins {
                    register.record_taker(cap, &sign_in);
                }
            }
            Ok(after)
        })
    }

    /// [`Self::transition_membership`] as a consequence of what two adjudicators decided.
    fn settle_membership(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
        transition: MembershipTransition,
        reason_class: &str,
    ) -> Result<MembershipState, IdentityError> {
        self.preflighted(|register| {
            if matches!(
                transition,
                MembershipTransition::Leave | MembershipTransition::CloseTermination
            ) {
                return register.apply_leave_or_close(
                    cap,
                    membership_id,
                    transition,
                    reason_class,
                    None,
                );
            }
            register
                .apply_single_membership_transition(
                    cap,
                    membership_id,
                    transition,
                    reason_class,
                    None,
                )
                .map(|(after, _)| after)
        })
    }

    fn apply_single_membership_transition(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
        transition: MembershipTransition,
        reason_class: &str,
        listed_split: Option<&MergeRecord>,
    ) -> Result<
        (
            MembershipState,
            BTreeMap<SubjectId, crate::passkey::PasskeySet>,
        ),
        IdentityError,
    > {
        require_capability(
            cap,
            required_membership_roles(transition),
            transition.as_token(),
        )?;
        let membership = self
            .memberships
            .get(membership_id)
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            })?
            .clone();
        // A listed split can retire its own mistaken successor after a departure.
        // Ordinary commands have no merge manifest and cannot take this edge.
        let after = if transition == MembershipTransition::Supersede
            && membership.state == MembershipState::Leaving
            && listed_split.is_some_and(|merge| {
                merge.rebound_access_ended
                    && merge.memberships.iter().any(|entry| {
                        matches!(&entry.outcome,
                            MergeMembershipOutcome::SupersededWithSuccessor { successor_membership }
                            if self.latest_successor(successor_membership) == *membership_id)
                    })
            }) {
            MembershipState::Superseded
        } else {
            next_membership_state(membership.state, transition).ok_or({
                IdentityError::InvalidMembershipTransition {
                    membership: membership_id.to_string(),
                    from: membership.state.as_token(),
                    transition: transition.as_token(),
                }
            })?
        };
        self.revalidate_tenant(&membership)?;
        let person = self
            .persons
            .get(&membership.subject)
            .ok_or_else(|| IdentityError::UnknownSubject {
                subject: membership.subject.to_string(),
            })?
            .clone();

        if matches!(
            transition,
            MembershipTransition::Activate
                | MembershipTransition::Unrestrict
                | MembershipTransition::Reactivate
                | MembershipTransition::ReactivateRestricted
        ) {
            self.require_activation_predicate(&membership, &person)?;
        }

        let fence = fence_for(transition);
        // Pre-validated: neither an epoch ceiling nor the journal ceiling may be discovered
        // after the state has been written.
        let next_membership_epoch =
            checked_advance(membership.membership_epoch, "membership-epoch")?;
        let erase = matches!(
            after,
            MembershipState::Leaving | MembershipState::Terminated
        ) || (after == MembershipState::Tombstoned
            && membership.state == MembershipState::Terminated);
        let erase = erase && self.has_departing_passkeys(&membership);
        self.require_sequence_headroom(1 + u64::from(erase))?;
        let ended_passkeys = if erase {
            self.end_passkeys(
                cap,
                &membership.subject,
                passkeys::PasskeyEnd::Departure(reason_class),
            )?
        } else {
            BTreeMap::new()
        };
        let membership_mut = self.memberships.get_mut(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        if after == MembershipState::Tombstoned {
            membership_mut.tombstoned_from = Some(membership.state);
        }
        if after == MembershipState::Superseded {
            membership_mut.departure_replayed = false;
        }
        if after != MembershipState::Leaving
            && let Some(departure) = membership_mut.departure.as_mut()
        {
            departure.ended_passkeys.clear();
        }
        membership_mut.state = after;
        // A leave can be cancelled, so it keeps what a compromise suspended.
        if !matches!(after, MembershipState::Suspended | MembershipState::Leaving) {
            membership_mut.before_compromise = None;
        }
        membership_mut.membership_epoch = next_membership_epoch;
        let membership_epoch = membership_mut.membership_epoch;
        let binding_epoch = membership_mut.binding_epoch;
        if after.is_terminal() {
            self.pair_reservations
                .remove(&pair_key(&membership.subject, &membership.application));
        }
        self.append(
            cap,
            IdentityEventKind::MembershipTransitioned {
                transition,
                before: membership.state.as_token().to_owned(),
                after: after.as_token().to_owned(),
            },
            EventRefs {
                subject: Some(membership.subject.clone()),
                application: Some(membership.application.clone()),
                tenant: Some(membership.tenant.clone()),
                membership: Some(membership_id.clone()),
                membership_epoch: Some(membership_epoch),
                binding_epoch: Some(binding_epoch),
                person_epoch: Some(person.person_epoch),
                ..EventRefs::default()
            },
            reason_class,
            fence,
        )?;
        Ok((after, ended_passkeys))
    }

    fn require_activation_predicate(
        &self,
        membership: &MembershipRecord,
        person: &PersonRecord,
    ) -> Result<(), IdentityError> {
        if person.uncertainty().is_some()
            || !matches!(person.disposition, PersonDisposition::Canonical)
        {
            return Err(IdentityError::ControlNotCurrent {
                subject: person.subject.to_string(),
                control: person.disposition.as_token(),
                action: "authorize an active membership",
            });
        }
        if !person.control.is_current() {
            return Err(IdentityError::ControlNotCurrent {
                subject: person.subject.to_string(),
                control: person.control.as_token(),
                action: "authorize an active membership",
            });
        }
        if membership.participation_epoch != person.participation.epoch {
            return Err(IdentityError::ParticipationEpochMismatch {
                membership: membership.membership_id.to_string(),
                bound: membership.participation_epoch.to_string(),
                current: person.participation.epoch.to_string(),
            });
        }
        if person.participation.status != ParticipationEpochStatus::Active {
            return Err(IdentityError::ParticipationEpochNotActive {
                epoch: person.participation.epoch.to_string(),
                status: person.participation.status.as_token(),
            });
        }
        Ok(())
    }

    /// Leave (`-> leaving`, then revoke every live binding) or close (revoke every live
    /// binding, then `-> terminated`). Every refusal is proved first: the role, the edge, the
    /// tenant, the person, the membership epoch, each binding's revision and epoch, and the
    /// journal budget.
    fn apply_leave_or_close(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
        transition: MembershipTransition,
        reason_class: &str,
        departure_id: Option<DepartureId>,
    ) -> Result<MembershipState, IdentityError> {
        require_capability(
            cap,
            required_membership_roles(transition),
            transition.as_token(),
        )?;
        let leaving = transition == MembershipTransition::Leave;
        let membership = self
            .memberships
            .get(membership_id)
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            })?
            .clone();
        next_membership_state(membership.state, transition).ok_or(
            IdentityError::InvalidMembershipTransition {
                membership: membership_id.to_string(),
                from: membership.state.as_token(),
                transition: transition.as_token(),
            },
        )?;
        self.revalidate_tenant(&membership)?;
        if !self.persons.contains_key(&membership.subject) {
            return Err(IdentityError::UnknownSubject {
                subject: membership.subject.to_string(),
            });
        }
        let live = self.live_bindings_of(membership_id);
        checked_advance(membership.membership_epoch, "membership-epoch")?;
        self.preflight_revoke_bindings(membership_id)?;
        self.require_sequence_headroom(
            1 + live.len() as u64 + u64::from(self.has_departing_passkeys(&membership)),
        )?;
        let mut departure = if leaving {
            let id = match departure_id {
                Some(id) => id,
                None => DepartureId::fresh()?,
            };
            Some(crate::membership::Departure {
                id: hex::encode(id.0),
                before: membership.state,
                suspended_during_leave: false,
                bindings: live
                    .iter()
                    .filter_map(|id| self.bindings.get(id).map(|row| (id.clone(), row.state)))
                    .collect(),
                waited: live
                    .iter()
                    .filter(|id| {
                        self.bindings
                            .get(id)
                            .is_some_and(|row| row.left_out_by_link)
                    })
                    .cloned()
                    .collect(),
                starter: None,
                notified: false,
                person_decides: false,
                started_at: None,
                ended_passkeys: BTreeMap::new(),
            })
        } else {
            None
        };
        let after = if leaving {
            let (after, ended_passkeys) = self.apply_single_membership_transition(
                cap,
                membership_id,
                transition,
                reason_class,
                None,
            )?;
            if let Some(record) = departure.as_mut() {
                record.ended_passkeys = ended_passkeys;
            }
            Some(after)
        } else {
            None
        };
        for binding_id in &live {
            self.apply_binding_transition(
                cap,
                binding_id,
                BindingTransition::Revoke,
                BindingFence::Departure.reason_class(),
                Some(BindingFence::Departure),
            )?;
        }
        match after {
            Some(after) => {
                if let Some(record) = self.memberships.get_mut(membership_id) {
                    record.departure = departure;
                    record.leave_cancelled = false;
                    record.departure_replayed = false;
                }
                Ok(after)
            }
            None => {
                let (after, _) = self.apply_single_membership_transition(
                    cap,
                    membership_id,
                    transition,
                    reason_class,
                    None,
                )?;
                self.end_way_back_after_leave(&membership.subject);
                Ok(after)
            }
        }
    }

    /// Commit an authorized terminal departure: `-> leaving`, then every binding is revoked
    /// and every dependency fenced. The person and its memberships in other applications are
    /// untouched. Direct [`MembershipTransition::Leave`] uses the same fence.
    ///
    /// Only the subject may leave: the capability must be an ordinary-class capability of
    /// this subject, minted through this exact membership at its current epochs.
    pub fn leave_application(
        &mut self,
        cap: &SubjectCapability,
        subject: &SubjectId,
        application: &ApplicationId,
    ) -> Result<MembershipId, IdentityError> {
        self.leave_application_with_id(cap, subject, application, DepartureId::fresh()?)
    }

    /// Same checks as [`Self::leave_application`], recording `now` as when the leave began.
    pub fn leave_application_at(
        &mut self,
        cap: &SubjectCapability,
        subject: &SubjectId,
        application: &ApplicationId,
        now: u64,
    ) -> Result<MembershipId, IdentityError> {
        self.leave_application_with_id_at(cap, subject, application, DepartureId::fresh()?, now)
    }

    /// Same checks as [`Self::leave_application`], with the command's entropy
    /// already supplied by its caller.
    pub fn leave_application_with_id(
        &mut self,
        cap: &SubjectCapability,
        subject: &SubjectId,
        application: &ApplicationId,
        id: DepartureId,
    ) -> Result<MembershipId, IdentityError> {
        let leave_at = cap
            .step_up
            .recorded()
            .map_or(cap.authenticated_at(), |step_up| {
                step_up.authenticated_at.max(cap.authenticated_at())
            });
        self.leave_application_with_id_at(cap, subject, application, id, leave_at)
    }

    /// Same checks as [`Self::leave_application_with_id`], recording `now` as when the leave
    /// began (never earlier than the capability's own confirmation time).
    pub fn leave_application_with_id_at(
        &mut self,
        cap: &SubjectCapability,
        subject: &SubjectId,
        application: &ApplicationId,
        id: DepartureId,
        now: u64,
    ) -> Result<MembershipId, IdentityError> {
        let leave_at = cap
            .step_up
            .recorded()
            .map_or(cap.authenticated_at(), |step_up| {
                step_up.authenticated_at.max(cap.authenticated_at())
            })
            .max(now);
        self.preflighted(|register| {
            register.require_subject(cap, "leave", subject)?;
            let membership_id = register
                .pair_reservations
                .get(&pair_key(subject, application))
                .cloned()
                .ok_or_else(|| IdentityError::UnknownMembership {
                    membership: pair_key(subject, application),
                })?;
            register.require_relation(
                cap,
                "leave",
                &membership_id,
                SubjectSessionClass::Ordinary,
            )?;
            register.require_step_up(cap, crate::subject::StepUpAction::Leave)?;
            // Nobody could open them any more ([`Self::leave_ratahq`]).
            if register.is_ratahq_application(application)
                && !register.accounts_to_decide(subject).is_empty()
            {
                return Err(IdentityError::LinkedAccountsUndecided);
            }
            register.begin_leave(cap, &membership_id, id, leave_at)?;
            Ok(membership_id)
        })
    }

    /// Close a fenced departure as `terminated`. Remaining live bindings are revoked
    /// atomically with the terminal transition so a leftover attach cannot keep a key.
    ///
    /// Requires the departure-class capability of the subject who left
    /// ([`Self::departure_capability`]).
    pub fn close_departure(
        &mut self,
        cap: &SubjectCapability,
        membership_id: &MembershipId,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            let subject = register
                .memberships
                .get(membership_id)
                .map(|membership| membership.subject.clone())
                .ok_or_else(|| IdentityError::UnknownMembership {
                    membership: membership_id.to_string(),
                })?;
            register.require_subject(cap, "close-departure", &subject)?;
            register.require_relation(
                cap,
                "close-departure",
                membership_id,
                SubjectSessionClass::Departure,
            )?;
            let held = register.persons.get(&subject).map(|person| person.control);
            if held == Some(ControlState::RecoveryHeld) {
                return Err(IdentityError::SubjectCapabilityRefused {
                    reason: "nobody finishes a leave while the account is being returned",
                });
            }
            // Close is the second half of leave: the same `Leave` step-up covers it.
            register.require_step_up(cap, crate::subject::StepUpAction::Leave)?;
            let from_ratahq = register
                .memberships
                .get(membership_id)
                .is_some_and(|left| register.is_ratahq_application(&left.application));
            // A merge can have brought one since the leave began.
            if from_ratahq && !register.accounts_to_decide(&subject).is_empty() {
                return Err(IdentityError::LinkedAccountsUndecided);
            }
            register.transact(|working| {
                working.transition_membership(
                    &cap.role,
                    membership_id,
                    MembershipTransition::CloseTermination,
                    "departure-closed",
                )?;
                if from_ratahq {
                    working.close_linked_departures(&cap.role, &subject)?;
                }
                Ok(())
            })
        })
    }

    // -----------------------------------------------------------------------------------
    // Bindings
    // -----------------------------------------------------------------------------------

    /// Link the principal of a fresh verified login to the holder's own membership in the
    /// login's application. Consumes the login and rechecks it at `now` (route, key-set
    /// version, tenant, age).
    pub fn link_binding_from_login(
        &mut self,
        cap: &SubjectCapability,
        subject: &SubjectId,
        verified: VerifiedProviderLogin,
        now: u64,
    ) -> Result<BindingId, IdentityError> {
        self.preflighted(|register| {
            let application = verified.application.clone();
            let authenticated = register.authenticate_provider_login(verified, now)?;
            register.transact(|working| {
                let id = working.link_principal(cap, subject, &application, &authenticated)?;
                working.check_start_rules_of(subject)?;
                Ok(id)
            })
        })
    }

    /// Add a binding to an existing pair-reserving membership under fresh exact proof.
    ///
    /// For an application-local account principal (minted by provisioning). A login-derived
    /// principal is refused here: it must arrive as a consumed
    /// [`VerifiedProviderLogin`] through [`Self::link_binding_from_login`].
    ///
    /// TEST SUPPORT ONLY: no service command reaches it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn link_binding(
        &mut self,
        cap: &SubjectCapability,
        subject: &SubjectId,
        application: &ApplicationId,
        authenticated: &AuthenticatedPrincipal,
    ) -> Result<BindingId, IdentityError> {
        self.preflighted(|register| {
            if authenticated.authenticated_at().is_some() {
                return Err(IdentityError::SubjectMismatch {
                    action: "link",
                    reason: "a provider login links only as a consumed verified login",
                });
            }
            register.link_principal(cap, subject, application, authenticated)
        })
    }

    fn link_principal(
        &mut self,
        cap: &SubjectCapability,
        subject: &SubjectId,
        application: &ApplicationId,
        authenticated: &AuthenticatedPrincipal,
    ) -> Result<BindingId, IdentityError> {
        let membership_id = self.link_target(cap, subject, application, authenticated)?;
        let id = self.attach_binding(
            &cap.role,
            &membership_id,
            authenticated.key().clone(),
            authenticated.sign_in_route().cloned(),
            authenticated.proof_class(),
            BindingCause::Link,
            BindingState::Active,
        )?;
        if let Some(record) = self.bindings.get_mut(&id) {
            record.added_through = cap.binding().cloned();
        }
        Ok(id)
    }

    /// Every refusal a link can make, without writing: the subject, relation, step-up and
    /// role checks, current control, and the attach preflight. Returns the membership the
    /// principal would be linked into.
    fn link_target(
        &self,
        cap: &SubjectCapability,
        subject: &SubjectId,
        application: &ApplicationId,
        authenticated: &AuthenticatedPrincipal,
    ) -> Result<MembershipId, IdentityError> {
        self.require_subject(cap, "link", subject)?;
        let reserved = self
            .pair_reservations
            .get(&pair_key(subject, application))
            .cloned()
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: pair_key(subject, application),
            })?;
        self.require_relation(cap, "link", &reserved, SubjectSessionClass::Ordinary)?;
        self.require_step_up(cap, crate::subject::StepUpAction::Link)?;
        let links = self.sign_in_route_links(cap, authenticated.sign_in_route());
        let cap = &cap.role;
        require_capability(cap, &[IdentityActorRole::SubjectController], "link")?;
        authenticated.require_application(application)?;
        if !links {
            return Err(IdentityError::SubjectMismatch {
                action: "link",
                reason: "a RataHQ-level login links only from a RataHQ-level session",
            });
        }
        let person = self
            .persons
            .get(subject)
            .ok_or_else(|| IdentityError::UnknownSubject {
                subject: subject.to_string(),
            })?;
        if !person.control.is_current() {
            return Err(IdentityError::ControlNotCurrent {
                subject: subject.to_string(),
                control: person.control.as_token(),
                action: "link a binding",
            });
        }
        // The return of an account closed every sign-in from before it for good.
        if self.closed_by_return(subject, authenticated.key()) {
            return Err(IdentityError::ReturnRefused {
                refusal: crate::account_return::ReturnRefusal::OldSignIn,
            });
        }
        if let Some(membership) = self.memberships.get(&reserved) {
            self.require_product_sign_in(membership, authenticated.key())?;
        }
        self.preflight_attach(&reserved, &authenticated.key().canonical())?;
        Ok(reserved)
    }

    /// Unlink one principal: the binding is revoked, its reservation released, and every
    /// session and OAuth artifact resolved through it is fenced. The membership and the
    /// person remain unless separately transitioned.
    pub fn unlink_binding(
        &mut self,
        cap: &SubjectCapability,
        binding_id: &BindingId,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            let membership_id = register
                .bindings
                .get(binding_id)
                .map(|binding| binding.membership_id.clone())
                .ok_or_else(|| IdentityError::UnknownBinding {
                    binding: binding_id.to_string(),
                })?;
            let subject = register
                .memberships
                .get(&membership_id)
                .map(|membership| membership.subject.clone())
                .ok_or_else(|| IdentityError::UnknownMembership {
                    membership: membership_id.to_string(),
                })?;
            register.require_subject(cap, "unlink", &subject)?;
            register.require_relation(
                cap,
                "unlink",
                &membership_id,
                SubjectSessionClass::Ordinary,
            )?;
            register.require_step_up(cap, crate::subject::StepUpAction::Unlink)?;
            require_capability(&cap.role, &[IdentityActorRole::SubjectController], "unlink")?;
            let removal = random_id("sign-in-removal")?;
            register.transition_binding(
                &cap.role,
                binding_id,
                BindingTransition::Revoke,
                "unlinked",
            )?;
            register.record_removed_sign_in(binding_id, removal);
            Ok(())
        })
    }

    /// Apply one named binding transition. Terminal binding state is never undone.
    ///
    /// The binding table alone is not the whole legality question. A binding is subordinate to
    /// exactly one membership and can never be more alive than that relation, so a transition
    /// whose result would resolve a login is additionally refused unless the parent membership
    /// still holds its pair reservation and is not on its way out. Otherwise a binding under a
    /// membership a merge superseded could be restored to `active`, and its key would stay
    /// reserved under a dead relation.
    pub fn transition_binding(
        &mut self,
        cap: &RoleCapability,
        binding_id: &BindingId,
        transition: BindingTransition,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            register.settle_binding(cap, binding_id, transition, reason_class)?;
            // Every other transition takes it away.
            if transition != BindingTransition::Restore {
                register.record_taker(cap, binding_id);
            }
            Ok(())
        })
    }

    /// Whoever takes a provider sign-in away alone, and is not its person, approves no return of
    /// that person. An open return is not completed any more: the sign-in could have objected.
    fn record_taker(&mut self, cap: &RoleCapability, sign_in: &BindingId) {
        let actor = cap.actor();
        if actor.role == IdentityActorRole::SubjectController {
            return;
        }
        let Some(binding) = self
            .bindings
            .get_mut(sign_in)
            .filter(|binding| matches!(binding.key, BindingKey::ExternalPrincipal(_)))
        else {
            return;
        };
        binding.taken_by.insert(actor.actor_ref);
        let Some(membership) = self.memberships.get(&binding.membership_id) else {
            return;
        };
        let subject = membership.subject.clone();
        if self.open_return(&subject).is_some()
            && let Some(attempt) = self.recovery_attempts.get_mut(&subject)
            && let crate::recovery::RecoveryBasis::Return(open) = &mut attempt.basis
        {
            open.sign_in_taken = true;
        }
    }

    /// [`Self::transition_binding`] as a consequence of what two adjudicators decided.
    fn settle_binding(
        &mut self,
        cap: &RoleCapability,
        binding_id: &BindingId,
        transition: BindingTransition,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            register.apply_binding_transition(cap, binding_id, transition, reason_class, None)
        })
    }

    fn apply_binding_transition(
        &mut self,
        cap: &RoleCapability,
        binding_id: &BindingId,
        transition: BindingTransition,
        reason_class: &str,
        fence: Option<BindingFence>,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            required_binding_roles(transition),
            transition.as_token(),
        )?;
        self.change_binding(cap, binding_id, transition, reason_class, fence)
    }

    /// The change itself, for a caller that another rule already allows what `transition` does.
    fn change_binding(
        &mut self,
        cap: &RoleCapability,
        binding_id: &BindingId,
        transition: BindingTransition,
        reason_class: &str,
        fence: Option<BindingFence>,
    ) -> Result<(), IdentityError> {
        let binding = self
            .bindings
            .get(binding_id)
            .ok_or_else(|| IdentityError::UnknownBinding {
                binding: binding_id.to_string(),
            })?
            .clone();
        let after = next_binding_state(binding.state, transition).ok_or({
            IdentityError::InvalidBindingTransition {
                binding: binding_id.to_string(),
                from: binding.state.as_token(),
                transition: transition.as_token(),
            }
        })?;
        let membership = self
            .memberships
            .get(&binding.membership_id)
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: binding.membership_id.to_string(),
            })?
            .clone();
        // A binding may only become (or stay) login-resolving under a membership that still
        // holds its pair reservation and has not committed to departure. Quarantine and the
        // terminal edges stay available in every membership state: fencing and releasing a
        // binding must never be blocked by the state of the relation it hangs off.
        if after == BindingState::Active && !membership.state.admits_attach_or_restore_binding() {
            return Err(IdentityError::BindingMembershipStateIllegal {
                binding: binding_id.to_string(),
                membership: membership.membership_id.to_string(),
                membership_state: membership.state.as_token(),
                transition: transition.as_token(),
            });
        }
        if transition == BindingTransition::Restore {
            self.require_restorable(&binding, &membership.subject)?;
            self.require_product_sign_in(&membership, &binding.key)?;
        }
        // Pre-validate every counter this transition will advance, so a ceiling refusal cannot
        // land after the binding state has already been written.
        let next_revision = checked_advance(binding.binding_revision, "binding-revision")?;
        let next_binding_epoch = checked_advance(membership.binding_epoch, "binding-epoch")?;
        self.require_sequence_headroom(1)?;
        if !after.holds_reservation() {
            self.key_reservations.remove(&binding.key.canonical());
        }
        let binding_mut =
            self.bindings
                .get_mut(binding_id)
                .ok_or_else(|| IdentityError::UnknownBinding {
                    binding: binding_id.to_string(),
                })?;
        binding_mut.state = after;
        binding_mut.binding_revision = next_revision;
        binding_mut.left_out_by_link = false;
        if after == BindingState::Active {
            binding_mut.taken_by.clear();
        }
        if fence.is_some() {
            binding_mut.fenced_by = fence;
        }
        let membership_mut = self
            .memberships
            .get_mut(&binding.membership_id)
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: binding.membership_id.to_string(),
            })?;
        membership_mut.binding_epoch = next_binding_epoch;
        let binding_epoch = membership_mut.binding_epoch;
        if let Some(binding_mut) = self.bindings.get_mut(binding_id) {
            binding_mut.binding_epoch = binding_epoch;
        }
        // Whoever decides about a name now decides instead of the compromise.
        if self
            .persons
            .get(&membership.subject)
            .is_some_and(|person| person.compromise_held_names.contains(binding_id))
        {
            self.person_mut(&membership.subject)?
                .compromise_held_names
                .remove(binding_id);
        }
        self.append(
            cap,
            IdentityEventKind::BindingTransitioned {
                transition,
                before: binding.state.as_token().to_owned(),
                after: after.as_token().to_owned(),
            },
            EventRefs {
                subject: Some(membership.subject.clone()),
                application: Some(membership.application.clone()),
                tenant: Some(membership.tenant.clone()),
                membership: Some(membership.membership_id.clone()),
                binding: Some(binding_id.clone()),
                binding_epoch: Some(binding_epoch),
                ..EventRefs::default()
            },
            reason_class,
            DependencyFence::BINDING_ONLY,
        )?;
        Ok(())
    }

    /// A provider sign-in is not restored while its person is compromised or a recovery is
    /// pending: it could be the stranger's, and it could object again. One that a completed
    /// return closed is never restored.
    fn require_restorable(
        &self,
        binding: &BindingRecord,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        if !matches!(binding.key, BindingKey::ExternalPrincipal(_)) {
            return Ok(());
        }
        if let Some(person) = self.persons.get(subject)
            && matches!(
                person.control,
                ControlState::Compromised | ControlState::RecoveryHeld
            )
        {
            return Err(IdentityError::ControlNotCurrent {
                subject: subject.to_string(),
                control: person.control.as_token(),
                action: "have a sign-in restored",
            });
        }
        if self.closed_by_return(subject, &binding.key) {
            return Err(IdentityError::ReturnRefused {
                refusal: crate::account_return::ReturnRefusal::OldSignIn,
            });
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------
    // Internals
    // -----------------------------------------------------------------------------------

    fn person_mut(&mut self, subject: &SubjectId) -> Result<&mut PersonRecord, IdentityError> {
        self.persons
            .get_mut(subject)
            .ok_or_else(|| IdentityError::UnknownSubject {
                subject: subject.to_string(),
            })
    }

    fn revalidate_tenant(&self, membership: &MembershipRecord) -> Result<(), IdentityError> {
        revalidate_membership_tenant(self.applications.get(&membership.application), membership)
    }

    /// Advance a membership's epochs without changing its state, and journal the exhaustive
    /// fence that follows. A relation that legitimately stays current after a merge or repair
    /// still invalidates everything derived from it.
    fn advance_epochs(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
        reason_class: &str,
    ) -> Result<MembershipState, IdentityError> {
        let record = self.memberships.get_mut(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        // Both counters validated before either is written.
        let next_membership_epoch = checked_advance(record.membership_epoch, "membership-epoch")?;
        let next_binding_epoch = checked_advance(record.binding_epoch, "binding-epoch")?;
        self.require_sequence_headroom(1)?;
        let record = self.memberships.get_mut(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        record.membership_epoch = next_membership_epoch;
        record.binding_epoch = next_binding_epoch;
        let state = record.state;
        let membership_epoch = record.membership_epoch;
        let binding_epoch = record.binding_epoch;
        let subject = record.subject.clone();
        let application = record.application.clone();
        let tenant = record.tenant.clone();
        self.append(
            cap,
            IdentityEventKind::MembershipEpochsAdvanced {
                state: state.as_token().to_owned(),
            },
            EventRefs {
                subject: Some(subject),
                application: Some(application),
                tenant: Some(tenant),
                membership: Some(membership_id.clone()),
                membership_epoch: Some(membership_epoch),
                binding_epoch: Some(binding_epoch),
                ..EventRefs::default()
            },
            reason_class,
            DependencyFence::EXHAUSTIVE,
        )?;
        Ok(state)
    }

    fn live_bindings_of(&self, membership: &MembershipId) -> Vec<BindingId> {
        self.indexes
            .bindings_of(membership)
            .filter(|binding| {
                self.bindings
                    .get(*binding)
                    .is_some_and(|binding| binding.state.holds_reservation())
            })
            .cloned()
            .collect()
    }

    /// Every membership the person ever held, in membership-id order.
    fn memberships_of(&self, subject: &SubjectId) -> impl Iterator<Item = &MembershipRecord> {
        self.indexes
            .memberships_of(subject)
            .filter_map(|membership| self.memberships.get(membership))
    }

    fn outcome_for(&self, membership_id: &MembershipId) -> ResolutionOutcome {
        let Some(membership) = self.memberships.get(membership_id) else {
            return ResolutionOutcome::Unbound;
        };
        let Some(person) = self.persons.get(&membership.subject) else {
            return ResolutionOutcome::Unbound;
        };
        match person.uncertainty() {
            Some(UncertaintyState::SuspectedDuplicate) => {
                return ResolutionOutcome::SuspectedDuplicate;
            }
            Some(UncertaintyState::Contested) => return ResolutionOutcome::Contested,
            Some(UncertaintyState::Provisional) | None => {}
        }
        let view = membership.view(person.participation.status);
        match membership.state {
            MembershipState::Active => ResolutionOutcome::ResolvedMembership { view },
            MembershipState::Provisional => ResolutionOutcome::Provisional { view },
            MembershipState::Restricted => ResolutionOutcome::Restricted { view },
            MembershipState::Suspended => ResolutionOutcome::Suspended { view },
            MembershipState::Leaving => ResolutionOutcome::Leaving { view },
            MembershipState::Terminated => ResolutionOutcome::Terminated,
            MembershipState::Superseded => ResolutionOutcome::Superseded,
            MembershipState::Tombstoned => ResolutionOutcome::Tombstoned,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn open_membership(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        application: &ApplicationId,
        tenant: &TenantId,
        participation_epoch: &ParticipationEpochId,
        state: MembershipState,
        route: CreationRoute,
    ) -> Result<MembershipId, IdentityError> {
        let MembershipPlan {
            reservation,
            membership_id,
            next_ordinal,
            handle,
            rejoin_ordinal,
            predecessor,
        } = self.plan_membership(subject, application)?;
        self.next_membership_ordinal = next_ordinal;
        self.issued_handles.insert(handle.clone());
        let record = MembershipRecord {
            membership_id: membership_id.clone(),
            subject: subject.clone(),
            participation_epoch: participation_epoch.clone(),
            application: application.clone(),
            tenant: tenant.clone(),
            handle,
            state,
            tombstoned_from: None,
            departure_replayed: false,
            departure: None,
            leave_cancelled: false,
            before_compromise: None,
            superseded_alone_by: None,
            membership_epoch: 1,
            binding_epoch: 1,
            creation_route: route,
            controller_confirmed: true,
            claimed: None,
            presentation_aliases: BTreeSet::new(),
            predecessor,
            successor: None,
            rejoin_ordinal,
            claimed_through: None,
            claimed_after: None,
            sign_in_ended_by_link: false,
            link: crate::membership::LinkHistory::default(),
            removed_sign_ins: BTreeMap::new(),
        };
        self.indexes.record_membership(&record);
        self.memberships.insert(membership_id.clone(), record);
        self.pair_reservations
            .insert(reservation, membership_id.clone());
        self.append(
            cap,
            IdentityEventKind::MembershipCreated {
                state: state.as_token().to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                application: Some(application.clone()),
                tenant: Some(tenant.clone()),
                membership: Some(membership_id.clone()),
                membership_epoch: Some(1),
                binding_epoch: Some(1),
                ..EventRefs::default()
            },
            route.as_token(),
            DependencyFence::NONE,
        )?;
        Ok(membership_id)
    }

    /// Every refusal [`Self::open_membership`] can make, without writing, and the identifiers
    /// it would allocate. The handle is a pure function of the derivation key and the next
    /// identifiers, so its collision check needs no write either.
    fn plan_membership(
        &self,
        subject: &SubjectId,
        application: &ApplicationId,
    ) -> Result<MembershipPlan, IdentityError> {
        let reservation = pair_key(subject, application);
        if let Some(existing) = self.pair_reservations.get(&reservation) {
            let state = self
                .memberships
                .get(existing)
                .map(|membership| membership.state.as_token())
                .unwrap_or("unknown");
            return Err(IdentityError::PairReservationHeld {
                subject: subject.to_string(),
                application: application.to_string(),
                state,
            });
        }
        // The rejoin ordinal is a monotonic per-(subject, application) counter: checked, so a
        // restored membership parked one short of the ceiling cannot make the next rejoin
        // overflow into a reused handle-derivation input. Every check here runs before any
        // mutation, so a refusal leaves nothing behind.
        let prior: Vec<&MembershipRecord> = self
            .memberships_of(subject)
            .filter(|membership| &membership.application == application)
            .collect();
        let rejoin_ordinal = match prior
            .iter()
            .map(|membership| membership.rejoin_ordinal)
            .max()
        {
            None => 0,
            Some(highest) => checked_advance(highest, "rejoin-ordinal")?,
        };
        let predecessor = prior
            .iter()
            .filter(|membership| membership.state.is_terminal())
            .max_by_key(|membership| membership.rejoin_ordinal)
            .map(|membership| membership.membership_id.clone());
        let ordinal = self.next_membership_ordinal;
        let next_ordinal = checked_advance(ordinal, "membership")?;
        self.require_sequence_headroom(1)?;
        let membership_id = MembershipId::new(format!("mem-{ordinal:012}"))?;
        let handle = MembershipHandle::derive(
            &self.handle_key,
            application,
            &membership_id,
            rejoin_ordinal,
        );
        if self.issued_handles.contains(&handle) {
            return Err(IdentityError::IdentifierReassignment {
                value: handle.to_string(),
            });
        }
        Ok(MembershipPlan {
            reservation,
            membership_id,
            next_ordinal,
            handle,
            rejoin_ordinal,
            predecessor,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn attach_binding(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
        key: BindingKey,
        sign_in_route: Option<SignInRoute>,
        proof_class: ProofClass,
        cause: BindingCause,
        state: BindingState,
    ) -> Result<BindingId, IdentityError> {
        let canonical = key.canonical();
        let next_binding_epoch = self.preflight_attach(membership_id, &canonical)?;
        // Whatever command asks: a completed return or a link closed it for good. Every command
        // proves this before its first write, or runs on a working copy.
        // A split moves the person's own sign-ins to an account of their own, in the state they
        // have. One that works opens nothing new, and a quarantined one stays so: restoring it is
        // checked again. Refusing here would leave the mistaken merge unrepaired.
        if let Some(membership) = self.memberships.get(membership_id) {
            if cause != BindingCause::SplitMove && self.closed_by_return(&membership.subject, &key)
            {
                return Err(IdentityError::ReturnRefused {
                    refusal: crate::account_return::ReturnRefusal::OldSignIn,
                });
            }
            if state == BindingState::Active {
                self.require_product_sign_in(membership, &key)?;
            }
        }
        let ordinal = self.next_binding_ordinal;
        let next_ordinal = checked_advance(ordinal, "binding")?;
        let binding_id = BindingId::new(format!("bnd-{ordinal:012}"))?;
        self.end_removals_of(membership_id, &key, cause);
        let membership = self
            .memberships
            .get(membership_id)
            .cloned()
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            })?;
        self.next_binding_ordinal = next_ordinal;
        let membership_mut = self.memberships.get_mut(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        membership_mut.binding_epoch = next_binding_epoch;
        let binding_epoch = membership_mut.binding_epoch;
        let record = BindingRecord {
            taken_by: BTreeSet::new(),
            left_out_by_link: false,
            binding_id: binding_id.clone(),
            membership_id: membership_id.clone(),
            key,
            state,
            cause,
            proof_class,
            binding_revision: 1,
            binding_epoch,
            predecessor: None,
            successor: None,
            fenced_by: None,
            added_through: None,
            sign_in_route,
        };
        self.indexes.record_binding(&record);
        self.bindings.insert(binding_id.clone(), record);
        self.key_reservations.insert(canonical, binding_id.clone());
        self.append(
            cap,
            IdentityEventKind::BindingCreated {
                state: state.as_token().to_owned(),
            },
            EventRefs {
                subject: Some(membership.subject),
                application: Some(membership.application),
                tenant: Some(membership.tenant),
                membership: Some(membership_id.clone()),
                binding: Some(binding_id.clone()),
                binding_epoch: Some(binding_epoch),
                proof_class: Some(proof_class),
                ..EventRefs::default()
            },
            cause.as_token(),
            DependencyFence::NONE,
        )?;
        Ok(binding_id)
    }

    /// Every refusal [`Self::attach_binding`] can make, without writing: the key is free, the
    /// membership admits a new binding, and both counters and the journal can advance.
    /// Returns the membership's next binding epoch.
    fn preflight_attach(
        &self,
        membership_id: &MembershipId,
        canonical_key: &str,
    ) -> Result<u64, IdentityError> {
        if self.key_reservations.contains_key(canonical_key) {
            return Err(IdentityError::BindingKeyReserved {
                key: canonical_key.to_owned(),
            });
        }
        let membership = self.memberships.get(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        if !membership.state.admits_attach_or_restore_binding() {
            return Err(IdentityError::InvalidMembershipTransition {
                membership: membership_id.to_string(),
                from: membership.state.as_token(),
                transition: "attach-binding",
            });
        }
        let next_binding_epoch = checked_advance(membership.binding_epoch, "binding-epoch")?;
        checked_advance(self.next_binding_ordinal, "binding")?;
        self.require_sequence_headroom(1)?;
        Ok(next_binding_epoch)
    }

    fn fence_subject(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        reason_class: &str,
        quarantine_bindings: bool,
    ) -> Result<(), IdentityError> {
        let affected: Vec<MembershipId> = self
            .memberships_of(subject)
            .filter(|membership| {
                next_membership_state(membership.state, MembershipTransition::Suspend).is_some()
            })
            .map(|membership| membership.membership_id.clone())
            .collect();
        for membership_id in &affected {
            self.transition_membership(
                cap,
                membership_id,
                MembershipTransition::Suspend,
                reason_class,
            )?;
            if quarantine_bindings {
                self.quarantine_active_bindings_of(cap, membership_id, reason_class)?;
            }
        }
        // Leaving has already fenced every binding. Remember the independent
        // hold even if control is recovered before the departure is reversed.
        let leaving: Vec<_> = self
            .memberships_of(subject)
            .filter(|m| m.state == MembershipState::Leaving)
            .map(|m| m.membership_id.clone())
            .collect();
        for id in leaving {
            self.hold_departure(&id);
        }
        if quarantine_bindings {
            // Every live binding of the person, whatever its membership's state: a membership
            // that was already suspended (so not re-suspended above) keeps no login-resolving
            // binding after a compromise either.
            let remaining: Vec<MembershipId> = self
                .memberships_of(subject)
                .filter(|membership| !affected.contains(&membership.membership_id))
                .map(|membership| membership.membership_id.clone())
                .collect();
            for membership_id in &remaining {
                self.quarantine_active_bindings_of(cap, membership_id, reason_class)?;
            }
        }
        Ok(())
    }

    /// The split of an erroneous merge suspends the membership, whatever suspended it before.
    fn hold_for_split(&mut self, id: &MembershipId) {
        self.hold_departure(id);
        if let Some(row) = self.memberships.get_mut(id)
            && row.before_compromise.is_some()
        {
            row.before_compromise = Some(MembershipState::Suspended);
        }
    }

    fn hold_departure(&mut self, id: &MembershipId) {
        if let Some(row) = self.memberships.get_mut(id)
            && row.state == MembershipState::Leaving
            && let Some(d) = &mut row.departure
        {
            d.suspended_during_leave = true;
        }
    }

    fn quarantine_active_bindings_of(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        for binding_id in self.live_bindings_of(membership_id) {
            if self
                .bindings
                .get(&binding_id)
                .is_some_and(|binding| binding.state == BindingState::Active)
            {
                self.transition_binding(
                    cap,
                    &binding_id,
                    BindingTransition::Quarantine,
                    reason_class,
                )?;
            }
        }
        Ok(())
    }

    /// Prove the journal can absorb `events` more appends BEFORE the command mutates anything.
    ///
    /// The event-sequence ceiling is the one refusal every command shares. Discovered inside
    /// [`Self::append`] it would land after the command's state change, and a retry of an
    /// idempotent command would then answer `Ok` for a fact that was never journalled. Every
    /// mutating command proves its journal budget here first.
    fn require_sequence_headroom(&self, events: u64) -> Result<(), IdentityError> {
        let next =
            self.next_sequence
                .checked_add(events)
                .ok_or(IdentityError::OrdinalCeilingReached {
                    counter: "sequence",
                })?;
        if next == u64::MAX {
            return Err(IdentityError::OrdinalCeilingReached {
                counter: "sequence",
            });
        }
        Ok(())
    }

    /// How many events [`Self::fence_subject`] will journal for this subject right now. It is
    /// derived from current state rather than guessed, so a composite command can prove its
    /// whole journal budget before its first write.
    fn fence_event_budget(&self, subject: &SubjectId, quarantine_bindings: bool) -> u64 {
        self.memberships_of(subject)
            .map(|membership| {
                let suspends = u64::from(
                    next_membership_state(membership.state, MembershipTransition::Suspend)
                        .is_some(),
                );
                let bindings = if quarantine_bindings {
                    self.indexes
                        .bindings_of(&membership.membership_id)
                        .filter(|binding| {
                            self.bindings
                                .get(*binding)
                                .is_some_and(|binding| binding.state == BindingState::Active)
                        })
                        .count() as u64
                } else {
                    0
                };
                suspends + bindings
            })
            .sum()
    }

    fn preflight_revoke_bindings(&self, membership_id: &MembershipId) -> Result<(), IdentityError> {
        let membership = self.memberships.get(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        let mut binding_epoch = membership.binding_epoch;
        for binding_id in self.live_bindings_of(membership_id) {
            let binding =
                self.bindings
                    .get(&binding_id)
                    .ok_or_else(|| IdentityError::UnknownBinding {
                        binding: binding_id.to_string(),
                    })?;
            checked_advance(binding.binding_revision, "binding-revision")?;
            binding_epoch = checked_advance(binding_epoch, "binding-epoch")?;
        }
        Ok(())
    }

    fn preflight_compromise(&self, subject: &SubjectId) -> Result<(), IdentityError> {
        let person = self
            .persons
            .get(subject)
            .ok_or_else(|| IdentityError::UnknownSubject {
                subject: subject.to_string(),
            })?;
        checked_advance(person.person_epoch, "person-epoch")?;
        // Every membership of the person: suspendable ones advance their epoch, and every one
        // with a live binding (an already-suspended one included) advances binding counters.
        for membership in self.memberships_of(subject) {
            if next_membership_state(membership.state, MembershipTransition::Suspend).is_some() {
                checked_advance(membership.membership_epoch, "membership-epoch")?;
            }
            let mut binding_epoch = membership.binding_epoch;
            for binding_id in self.live_bindings_of(&membership.membership_id) {
                let Some(binding) = self.bindings.get(&binding_id) else {
                    continue;
                };
                if binding.state != BindingState::Active {
                    continue;
                }
                checked_advance(binding.binding_revision, "binding-revision")?;
                binding_epoch = checked_advance(binding_epoch, "binding-epoch")?;
            }
        }
        self.require_sequence_headroom(
            1 + u64::from(self.open_return(subject).is_some())
                + self.outstanding_invitations_of(subject)
                + self.fence_event_budget(subject, true),
        )?;
        Ok(())
    }

    /// Journal one accepted fact.
    ///
    /// It is fallible for one reason only: the monotonic sequence counter is checked rather
    /// than incremented blindly, so the log can never wrap to a reused sequence and make the
    /// journal ambiguous. Every command pre-validates its journal budget through
    /// [`Self::require_sequence_headroom`] before its first mutation, so this refusal is never
    /// reached after a write. The oldest event is dropped once the journal holds
    /// [`MAX_RETAINED_IDENTITY_EVENTS`].
    fn append(
        &mut self,
        cap: &RoleCapability,
        kind: IdentityEventKind,
        refs: EventRefs,
        reason_class: &str,
        dependency_fence: DependencyFence,
    ) -> Result<(), IdentityError> {
        let sequence = self.next_sequence;
        self.next_sequence = checked_advance(sequence, "sequence")?;
        let event = IdentityEvent {
            sequence,
            actor: cap.actor(),
            kind,
            subject: refs.subject,
            application: refs.application,
            tenant: refs.tenant,
            membership: refs.membership,
            binding: refs.binding,
            proof_class: refs.proof_class,
            reason_class: reason_class.to_owned(),
            person_epoch: refs.person_epoch,
            membership_epoch: refs.membership_epoch,
            binding_epoch: refs.binding_epoch,
            dependency_fence,
        };
        self.events.push(event, MAX_RETAINED_IDENTITY_EVENTS);
        #[cfg(test)]
        self.assert_indexes_match_a_rebuild();
        Ok(())
    }
}

struct MembershipPlan {
    reservation: String,
    membership_id: MembershipId,
    next_ordinal: u64,
    handle: MembershipHandle,
    rejoin_ordinal: u64,
    predecessor: Option<MembershipId>,
}

#[derive(Clone, Default)]
struct EventRefs {
    subject: Option<SubjectId>,
    application: Option<ApplicationId>,
    tenant: Option<TenantId>,
    membership: Option<MembershipId>,
    binding: Option<BindingId>,
    proof_class: Option<ProofClass>,
    person_epoch: Option<u64>,
    membership_epoch: Option<u64>,
    binding_epoch: Option<u64>,
}

fn pair_key(subject: &SubjectId, application: &ApplicationId) -> String {
    format!("{subject}|{application}")
}

fn binding_cause(route: CreationRoute) -> BindingCause {
    match route {
        CreationRoute::Oauth => BindingCause::OauthSignup,
        CreationRoute::DirectSignup => BindingCause::DirectSignup,
        CreationRoute::Invitation => BindingCause::Link,
        CreationRoute::GovernedMigration => BindingCause::Rejoin,
    }
}

/// Which roles may apply which membership transition. Reactivation, supersession, and
/// tombstoning are adjudicator-only; activation belongs to provisioning or the subject;
/// departure and closure belong to the subject alone, which the constitutional bootstrap can
/// never grant; restriction and suspension are policy or adjudication decisions. The first
/// listed role is the one an operator channel mints.
pub fn required_membership_roles(transition: MembershipTransition) -> &'static [IdentityActorRole] {
    match transition {
        MembershipTransition::Activate => &[
            IdentityActorRole::IdentityProvisioner,
            IdentityActorRole::SubjectController,
        ],
        // Departure is the subject's own act: only a subject capability carries this role.
        MembershipTransition::Leave | MembershipTransition::CloseTermination => {
            &[IdentityActorRole::SubjectController]
        }
        MembershipTransition::Restrict | MembershipTransition::Suspend => &[
            IdentityActorRole::ConstitutionalPolicyAuthority,
            IdentityActorRole::IdentityAdjudicator,
        ],
        MembershipTransition::Unrestrict
        | MembershipTransition::Reactivate
        | MembershipTransition::ReactivateRestricted
        | MembershipTransition::Supersede
        | MembershipTransition::Tombstone => &[IdentityActorRole::IdentityAdjudicator],
    }
}

fn required_binding_roles(transition: BindingTransition) -> &'static [IdentityActorRole] {
    match transition {
        BindingTransition::Quarantine | BindingTransition::Revoke => &[
            IdentityActorRole::SubjectController,
            IdentityActorRole::ConstitutionalPolicyAuthority,
            IdentityActorRole::IdentityAdjudicator,
        ],
        BindingTransition::Restore | BindingTransition::Transfer | BindingTransition::Tombstone => {
            &[IdentityActorRole::IdentityAdjudicator]
        }
    }
}

/// The dependency manifest each transition declares. A departure, supersession, suspension,
/// or repair requires the exhaustive fence; activation and unrestriction do not withdraw
/// authority and so declare none.
fn fence_for(transition: MembershipTransition) -> DependencyFence {
    match transition {
        MembershipTransition::Activate | MembershipTransition::Unrestrict => DependencyFence::NONE,
        MembershipTransition::Reactivate | MembershipTransition::ReactivateRestricted => {
            DependencyFence {
                revoke_sessions: true,
                revoke_oauth_artifacts: true,
                close_subscriptions: false,
                invalidate_derivatives: true,
                emit_control_notice: true,
            }
        }
        _ => DependencyFence::EXHAUSTIVE,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use crate::register::test_support::*;

    #[test]
    fn direct_signup_creates_one_provisional_person_and_one_provisional_membership() {
        let mut register = register();
        let record = direct_signup(&mut register, "alice", APP_A, "user-1");
        assert_eq!(record.branch, BRANCH_CREATE_PROVISIONAL_PERSON);
        assert_eq!(
            record.recorded_uncertainty,
            Some(UncertaintyState::Provisional)
        );
        let person = register.person(&subject("alice")).unwrap();
        assert_eq!(person.disposition, PersonDisposition::Provisional);
        assert_eq!(
            person.participation.status,
            ParticipationEpochStatus::Proposed
        );
        let membership = register
            .membership(&record.membership.clone().unwrap())
            .unwrap();
        assert_eq!(membership.state, MembershipState::Provisional);
        assert_eq!(membership.creation_route, CreationRoute::DirectSignup);
        // The registry-resolved tenant is on the membership; the caller never supplied it.
        assert_eq!(membership.tenant.as_str(), TENANT);
        // Provisional is not permission to act.
        assert!(!membership.state.authorizes_effects());
        let binding = register.binding(&record.binding.clone().unwrap()).unwrap();
        assert_eq!(binding.state, BindingState::Active);
        assert_eq!(binding.cause, BindingCause::DirectSignup);
    }

    #[test]
    fn oauth_create_or_bind_binds_the_adapter_minted_principal_to_one_canonical_subject() {
        let mut register = register();
        let record = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: oauth_login(APP_A, "provider-sub-1"),
                application: application(APP_A),
                route: CreationRoute::Oauth,
                branch: CeremonyBranch::CreateProvisionalPerson {
                    subject: subject("alice"),
                    participation_epoch: epoch("epoch-alice"),
                },
            })
            .unwrap();
        let binding = register.binding(&record.binding.clone().unwrap()).unwrap();
        assert_eq!(binding.cause, BindingCause::OauthSignup);
        assert_eq!(binding.proof_class, ProofClass::ProviderAssertion);
        // Both routes produce exactly one canonical person, not two kinds of person.
        assert_eq!(
            register.person(&subject("alice")).unwrap().disposition,
            PersonDisposition::Provisional
        );
        let view = register
            .membership_view(&subject("alice"), &application(APP_A))
            .unwrap();
        assert_eq!(
            register.resolve(&oauth_key(APP_A, "provider-sub-1"), &application(APP_A)),
            Ok(ResolutionOutcome::Provisional { view })
        );
    }

    #[test]
    fn a_ceremony_may_reject_or_defer_without_creating_anything() {
        let mut register = register();
        let record = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: account_login(
                    &register,
                    APP_A,
                    "user-1",
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_A),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::RejectOrDefer {
                    reason_class: crate::error::REASON_CEREMONY_INSUFFICIENT_PROOF.to_owned(),
                },
            })
            .unwrap();
        assert_eq!(record.branch, BRANCH_REJECT_OR_DEFER);
        assert_eq!(record.outcome, ResolutionOutcome::Unbound);
        assert!(record.subject.is_none() && record.membership.is_none());
        // Refusal is not permission to guess: no person, no reservation.
        assert!(register.person(&subject("alice")).is_none());
        assert_eq!(
            register.resolve(&account_key(APP_A, "user-1"), &application(APP_A)),
            Ok(ResolutionOutcome::Unbound)
        );
    }

    #[test]
    fn binding_an_existing_person_in_a_second_application_creates_a_second_membership() {
        let mut register = register();
        let first = settled_person(&mut register, "alice", APP_A, "user-1");
        let (second, binding) = register.join_existing("alice", APP_B, "user-99").unwrap();
        assert_ne!(first, second);
        let binding = register.binding(&binding).unwrap();
        assert_eq!(binding.membership_id, second);
        assert_eq!(binding.state, BindingState::Active);
        assert!(matches!(
            register.resolve(&account_key(APP_B, "user-99"), &application(APP_B)),
            Ok(ResolutionOutcome::ResolvedMembership { .. })
        ));
        // A settled canonical person under an active epoch joins as active immediately.
        assert_eq!(
            register.membership(&second).unwrap().state,
            MembershipState::Active
        );
        let view_a = register
            .membership_view(&subject("alice"), &application(APP_A))
            .unwrap();
        let view_b = register
            .membership_view(&subject("alice"), &application(APP_B))
            .unwrap();
        assert_ne!(view_a.handle, view_b.handle);
    }

    #[test]
    fn one_pair_holds_at_most_one_pair_reserving_membership() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        // Every pair-reserving state refuses a second create, not just `active`.
        for state in [
            MembershipState::Active,
            MembershipState::Restricted,
            MembershipState::Suspended,
            MembershipState::Leaving,
        ] {
            match state {
                MembershipState::Restricted => {
                    register
                        .transition_membership(
                            &policy(),
                            &membership,
                            MembershipTransition::Restrict,
                            "policy-review",
                        )
                        .unwrap();
                }
                MembershipState::Suspended => {
                    register
                        .transition_membership(
                            &policy(),
                            &membership,
                            MembershipTransition::Suspend,
                            "policy-review",
                        )
                        .unwrap();
                }
                MembershipState::Leaving => {
                    register
                        .transition_membership(
                            &controller(),
                            &membership,
                            MembershipTransition::Leave,
                            "departure",
                        )
                        .unwrap();
                }
                _ => {}
            }
            assert_eq!(register.membership(&membership).unwrap().state, state);
            let error = register
                .join_application(
                    &controller(),
                    &subject("alice"),
                    &application(APP_A),
                    CreationRoute::DirectSignup,
                )
                .unwrap_err();
            assert_eq!(
                error,
                IdentityError::PairReservationHeld {
                    subject: "alice".into(),
                    application: APP_A.into(),
                    state: state.as_token(),
                }
            );
        }
    }

    /// The new membership's handle is checked against every issued handle before the person is
    /// installed: a collision refuses the whole ceremony with nothing written (the test
    /// wrapper around every command panics otherwise). No reachable state collides, so the
    /// issued-handle set is seeded directly.
    #[test]
    fn a_handle_collision_refuses_the_create_before_the_person_is_written() {
        let mut register = register();
        let next =
            MembershipId::new(format!("mem-{:012}", register.next_membership_ordinal)).unwrap();
        let handle = MembershipHandle::derive(&register.handle_key, &application(APP_A), &next, 0);
        register.issued_handles.insert(handle.clone());
        let before = register.register.clone();
        let error = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: account_login(
                    &register,
                    APP_A,
                    "user-1",
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_A),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::CreateProvisionalPerson {
                    subject: subject("alice"),
                    participation_epoch: epoch("epoch-alice"),
                },
            })
            .unwrap_err();
        assert_eq!(
            error,
            IdentityError::IdentifierReassignment {
                value: handle.to_string(),
            }
        );
        assert_whole_state_eq(&before, &register);
        assert!(register.person(&subject("alice")).is_none());
    }

    /// Closing a departure checks the membership's person before the first binding is
    /// revoked. A membership without its person is unreachable (restore refuses one), so the
    /// person is removed directly and a live binding is left under the leaving membership.
    #[test]
    fn closing_a_departure_refuses_an_unknown_person_before_revoking_a_binding() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let binding = register.live_bindings_of(&membership)[0].clone();
        register.memberships.get_mut(&membership).unwrap().state = MembershipState::Leaving;
        register.persons.remove(&subject("alice"));
        let before = register.register.clone();
        assert_eq!(
            register
                .transition_membership(
                    &controller(),
                    &membership,
                    MembershipTransition::CloseTermination,
                    "departure-closed",
                )
                .unwrap_err(),
            IdentityError::UnknownSubject {
                subject: "alice".into(),
            }
        );
        assert_whole_state_eq(&before, &register);
        assert_eq!(
            register.binding(&binding).unwrap().state,
            BindingState::Active
        );
    }

    /// A second create for a pair that already holds a membership reports that membership's
    /// state in its refusal and neither creates nor reactivates anything. The production
    /// entry of an existing person into an application, `join_application`, refuses with
    /// `PairReservationHeld` naming the held relation's state; the create-or-bind ceremony
    /// has no branch for an existing person and refuses with `SubjectAlreadyExists`. The
    /// suspended membership leaves `suspended` only through the adjudicator's `Reactivate`,
    /// which the provisioning authority behind both creates does not hold.
    #[test]
    fn create_returns_the_existing_membership_status_and_never_reactivates() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .transition_membership(
                &policy(),
                &membership,
                MembershipTransition::Suspend,
                "incident",
            )
            .unwrap();
        let before = register.register.clone();
        assert_eq!(
            register
                .join_application(
                    &provisioner(),
                    &subject("alice"),
                    &application(APP_A),
                    CreationRoute::DirectSignup,
                )
                .unwrap_err(),
            IdentityError::PairReservationHeld {
                subject: "alice".into(),
                application: APP_A.into(),
                state: "suspended",
            }
        );
        assert_eq!(
            register
                .create_or_bind(CreateOrBindRequest {
                    authenticated: account_login(
                        &register,
                        APP_A,
                        "user-2",
                        ProofClass::ApplicationCredential,
                    ),
                    application: application(APP_A),
                    route: CreationRoute::DirectSignup,
                    branch: CeremonyBranch::CreateProvisionalPerson {
                        subject: subject("alice"),
                        participation_epoch: epoch("epoch-alice-2"),
                    },
                })
                .unwrap_err(),
            IdentityError::SubjectAlreadyExists {
                subject: "alice".into(),
            }
        );
        assert_whole_state_eq(&before, &register);
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Suspended
        );
        assert!(matches!(
            register.membership_view(&subject("alice"), &application(APP_A)),
            Some(view) if view.state == MembershipState::Suspended
        ));
        assert!(matches!(
            register
                .transition_membership(
                    &provisioner(),
                    &membership,
                    MembershipTransition::Reactivate,
                    "rejoin",
                )
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));
        assert_whole_state_eq(&before, &register);
        assert_eq!(
            register
                .transition_membership(
                    &adjudicator(),
                    &membership,
                    MembershipTransition::Reactivate,
                    "incident-resolved",
                )
                .unwrap(),
            MembershipState::Active
        );
    }

    #[test]
    fn one_exact_external_key_is_reserved_to_at_most_one_subject() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        // A second human presenting the identical account key is a conflict, never a second
        // person and never a silent bind.
        let error = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: account_login(
                    &register,
                    APP_A,
                    "user-1",
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_A),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::CreateProvisionalPerson {
                    subject: subject("mallory"),
                    participation_epoch: epoch("epoch-mallory"),
                },
            })
            .unwrap_err();
        assert_eq!(
            error,
            IdentityError::BindingKeyReserved {
                key: "account|app-one|local|user-1|v1".into()
            }
        );
        assert!(register.person(&subject("mallory")).is_none());
        // The refusal names only the key the caller presented — never its holder.
        assert!(!error.to_string().contains("alice"));
    }

    #[test]
    fn one_subject_identifier_can_never_be_created_twice() {
        let mut register = register();
        direct_signup(&mut register, "alice", APP_A, "user-1");
        let error = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: account_login(
                    &register,
                    APP_B,
                    "user-2",
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_B),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::CreateProvisionalPerson {
                    subject: subject("alice"),
                    participation_epoch: epoch("epoch-other"),
                },
            })
            .unwrap_err();
        assert_eq!(
            error,
            IdentityError::SubjectAlreadyExists {
                subject: "alice".into()
            }
        );
    }

    #[test]
    fn an_application_has_exactly_one_immutable_owning_tenant() {
        let mut register = register();
        // Re-consuming the same registry fact is idempotent.
        register
            .register_application(
                &registry(),
                application(APP_A),
                TenantId::new(TENANT).unwrap(),
            )
            .unwrap();
        let error = register
            .register_application(
                &registry(),
                application(APP_A),
                TenantId::new("tenant-two").unwrap(),
            )
            .unwrap_err();
        assert_eq!(
            error,
            IdentityError::ApplicationTenantImmutable {
                application: APP_A.into(),
                owning_tenant: TENANT.into(),
                attempted_tenant: "tenant-two".into(),
            }
        );
        // An unregistered application has no owning tenant, so no membership can exist.
        let (mut fresh, _) = IdentityRegister::new(
            OperatorPrincipal::new("operator-principal").unwrap(),
            HandleDerivationKey::new("operator-handle-key").unwrap(),
        );
        let error = fresh
            .create_or_bind(
                &provisioner(),
                CreateOrBindRequest {
                    authenticated: account_login(
                        &register,
                        APP_A,
                        "user-1",
                        ProofClass::ApplicationCredential,
                    ),
                    application: application(APP_A),
                    route: CreationRoute::DirectSignup,
                    branch: CeremonyBranch::CreateProvisionalPerson {
                        subject: subject("alice"),
                        participation_epoch: epoch("epoch-alice"),
                    },
                },
            )
            .unwrap_err();
        assert_eq!(
            error,
            IdentityError::ApplicationNotRegistered {
                application: APP_A.into()
            }
        );
    }

    #[test]
    fn provisional_entry_and_exit_are_explicit_and_never_silent() {
        let mut register = register();
        let record = direct_signup(&mut register, "alice", APP_A, "user-1");
        let membership = record.membership.clone().unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().uncertainty(),
            Some(UncertaintyState::Provisional)
        );
        // Activation refuses while the person is provisional.
        let error = register
            .transition_membership(
                &controller(),
                &membership,
                MembershipTransition::Activate,
                "premature",
            )
            .unwrap_err();
        assert!(matches!(error, IdentityError::ControlNotCurrent { .. }));
        activate_person(&mut register, "alice", &membership);
        assert_eq!(
            register.person(&subject("alice")).unwrap().uncertainty(),
            None
        );
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Active
        );
    }

    #[test]
    fn suspected_duplicate_entry_and_exit_are_explicit() {
        let mut register = register();
        let record = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: oauth_login(APP_A, "provider-sub-2"),
                application: application(APP_A),
                route: CreationRoute::Oauth,
                branch: CeremonyBranch::QuarantinePossibleDuplicate {
                    subject: subject("bob"),
                    participation_epoch: epoch("epoch-bob"),
                    case: case("case-dup-1"),
                    decision: DuplicateRiskDecision::SuspectedDuplicate,
                },
            })
            .unwrap();
        assert_eq!(record.branch, BRANCH_QUARANTINE_POSSIBLE_DUPLICATE);
        assert_eq!(
            record.recorded_uncertainty,
            Some(UncertaintyState::SuspectedDuplicate)
        );
        // A membership exists, provisional, and its binding is quarantined.
        assert_eq!(
            register
                .membership(&record.membership.clone().unwrap())
                .unwrap()
                .state,
            MembershipState::Provisional
        );
        assert_eq!(
            register
                .binding(&record.binding.clone().unwrap())
                .unwrap()
                .state,
            BindingState::Quarantined
        );
        // Resolution discloses the state and nothing about the possible existing record.
        assert_eq!(
            register.resolve(&oauth_key(APP_A, "provider-sub-2"), &application(APP_A)),
            Ok(ResolutionOutcome::SuspectedDuplicate)
        );
        // Exit is an adjudicated case closure, never a timeout or an activity signal.
        register
            .close_resolution_case(
                &adjudicator(),
                &subject("bob"),
                &case("case-dup-1"),
                "identity-resolution-case-closed",
            )
            .unwrap();
        assert_eq!(
            register.person(&subject("bob")).unwrap().uncertainty(),
            Some(UncertaintyState::Provisional)
        );
    }

    #[test]
    fn contested_entry_and_exit_are_explicit() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alice"),
                case("case-contest-1"),
                DuplicateRiskDecision::Contested,
                "identity-resolution-case-opened",
            )
            .unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().uncertainty(),
            Some(UncertaintyState::Contested)
        );
        // A second case cannot be opened over an open one.
        assert!(matches!(
            register
                .open_resolution_case(
                    &adjudicator(),
                    &subject("alice"),
                    case("case-contest-2"),
                    DuplicateRiskDecision::Contested,
                    "identity-resolution-case-opened"
                )
                .unwrap_err(),
            IdentityError::ResolutionCaseOpen { .. }
        ));
        // Closing a case that is not the open one refuses.
        assert!(matches!(
            register
                .close_resolution_case(
                    &adjudicator(),
                    &subject("alice"),
                    &case("case-other"),
                    "identity-resolution-case-closed"
                )
                .unwrap_err(),
            IdentityError::ResolutionCaseAbsent { .. }
        ));
        register
            .close_resolution_case(
                &adjudicator(),
                &subject("alice"),
                &case("case-contest-1"),
                "identity-resolution-case-closed",
            )
            .unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().uncertainty(),
            None
        );
    }

    #[test]
    fn link_adds_a_binding_and_unlink_revokes_only_that_principal() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let oauth = oauth_login(APP_A, "provider-sub-1");
        let linked = register
            .link_as(&subject("alice"), &application(APP_A), &oauth)
            .unwrap();
        assert_eq!(register.binding(&linked).unwrap().cause, BindingCause::Link);
        assert!(matches!(
            register.resolve(&oauth_key(APP_A, "provider-sub-1"), &application(APP_A)),
            Ok(ResolutionOutcome::ResolvedMembership { .. })
        ));
        let epoch_before = register.membership(&membership).unwrap().binding_epoch;
        register.unlink_as(&linked).unwrap();
        assert_eq!(
            register.binding(&linked).unwrap().state,
            BindingState::Revoked
        );
        // The membership and the person remain; only that principal stopped resolving.
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Active
        );
        assert!(register.membership(&membership).unwrap().binding_epoch > epoch_before);
        assert_eq!(
            register.resolve(&oauth_key(APP_A, "provider-sub-1"), &application(APP_A)),
            Ok(ResolutionOutcome::Unbound)
        );
        assert!(matches!(
            register.resolve(&account_key(APP_A, "user-1"), &application(APP_A)),
            Ok(ResolutionOutcome::ResolvedMembership { .. })
        ));
    }

    #[test]
    fn a_link_refuses_a_key_already_reserved_elsewhere() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_B, "user-1b");
        settled_person(&mut register, "bob", APP_B, "user-2b");
        // Alice holds the reservation for one exact adapter-minted external key.
        let shared = oauth_login(APP_B, "provider-sub-shared");
        register
            .link_as(&subject("alice"), &application(APP_B), &shared)
            .unwrap();
        // Bob presents the same exact key in the same application. It is reserved to at most
        // one subject, so the link refuses — and the refusal names only what bob presented,
        // never the canonical subject that holds it.
        let error = register
            .link_as(&subject("bob"), &application(APP_B), &shared)
            .unwrap_err();
        assert!(matches!(error, IdentityError::BindingKeyReserved { .. }));
        assert!(!error.to_string().contains("alice"));
    }

    #[test]
    fn leave_fences_every_binding_and_closes_as_terminated() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register.join_existing("alice", APP_B, "user-9").unwrap();
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Leaving
        );
        assert_eq!(
            register.resolve(&account_key(APP_A, "user-1"), &application(APP_A)),
            Ok(ResolutionOutcome::Unbound)
        );
        register.close_departure_as(&membership).unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Terminated
        );
        // Leaving one application deletes neither the person nor its other memberships.
        assert!(register.person(&subject("alice")).is_some());
        assert_eq!(
            register
                .membership_view(&subject("alice"), &application(APP_B))
                .unwrap()
                .state,
            MembershipState::Active
        );
        // A terminal membership can never become current again.
        for transition in [
            MembershipTransition::Activate,
            MembershipTransition::Reactivate,
            MembershipTransition::Unrestrict,
            MembershipTransition::Leave,
        ] {
            assert!(matches!(
                register
                    .transition_membership(
                        &authorized_for(transition),
                        &membership,
                        transition,
                        "attempt"
                    )
                    .unwrap_err(),
                IdentityError::InvalidMembershipTransition { .. }
            ));
        }
    }

    #[test]
    fn rejoin_after_termination_creates_a_successor_with_a_fresh_id_and_handle() {
        let mut register = register();
        let first = settled_person(&mut register, "alice", APP_A, "user-1");
        let first_handle = register.membership(&first).unwrap().handle.clone();
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        register.close_departure_as(&first).unwrap();
        // The same human rejoins and proves the same legitimate account key again.
        let (successor, binding) = register.join_existing("alice", APP_A, "user-1").unwrap();
        assert_ne!(successor, first);
        let successor_record = register.membership(&successor).unwrap();
        assert_ne!(successor_record.handle, first_handle);
        assert_eq!(successor_record.predecessor, Some(first.clone()));
        assert_eq!(successor_record.rejoin_ordinal, 1);
        // The predecessor record is unchanged and its handle is never reused.
        assert_eq!(
            register.membership(&first).unwrap().state,
            MembershipState::Terminated
        );
        // The fresh binding is a new record subordinate to the successor.
        let binding = register.binding(&binding).unwrap();
        assert_eq!(binding.binding_revision, 1);
        assert_eq!(binding.membership_id, successor);
    }

    #[test]
    fn invalid_membership_transitions_refuse_with_a_typed_error() {
        let mut register = register();
        let membership = direct_signup(&mut register, "alice", APP_A, "user-1")
            .membership
            .unwrap();
        for transition in [
            MembershipTransition::Unrestrict,
            MembershipTransition::Reactivate,
            MembershipTransition::ReactivateRestricted,
            MembershipTransition::CloseTermination,
            MembershipTransition::Tombstone,
        ] {
            assert_eq!(
                register
                    .transition_membership(
                        &authorized_for(transition),
                        &membership,
                        transition,
                        "invalid"
                    )
                    .unwrap_err(),
                IdentityError::InvalidMembershipTransition {
                    membership: membership.to_string(),
                    from: "provisional",
                    transition: transition.as_token(),
                }
            );
        }
        assert!(matches!(
            register
                .transition_membership(
                    &controller(),
                    &MembershipId::new("mem-000000009999").unwrap(),
                    MembershipTransition::Activate,
                    "unknown",
                )
                .unwrap_err(),
            IdentityError::UnknownMembership { .. }
        ));
    }

    #[test]
    fn invalid_binding_transitions_refuse_with_a_typed_error() {
        let mut register = register();
        let binding = direct_signup(&mut register, "alice", APP_A, "user-1")
            .binding
            .unwrap();
        // `restore` exists only from `quarantined`.
        assert_eq!(
            register
                .transition_binding(
                    &adjudicator(),
                    &binding,
                    BindingTransition::Restore,
                    "invalid"
                )
                .unwrap_err(),
            IdentityError::InvalidBindingTransition {
                binding: binding.to_string(),
                from: "active",
                transition: "restore",
            }
        );
        register
            .transition_binding(&controller(), &binding, BindingTransition::Revoke, "unlink")
            .unwrap();
        // Terminal binding state is never undone.
        for transition in [
            BindingTransition::Restore,
            BindingTransition::Quarantine,
            BindingTransition::Revoke,
            BindingTransition::Transfer,
        ] {
            assert!(matches!(
                register
                    .transition_binding(&adjudicator(), &binding, transition, "invalid")
                    .unwrap_err(),
                IdentityError::InvalidBindingTransition { .. }
            ));
        }
    }

    #[test]
    fn activation_requires_the_exact_current_and_active_participation_epoch() {
        let mut register = register();
        let membership = direct_signup(&mut register, "alice", APP_A, "user-1")
            .membership
            .unwrap();
        register
            .canonicalize_person(
                &adjudicator(),
                &subject("alice"),
                "duplicate-review-complete",
            )
            .unwrap();
        // Canonical, controlled, settled — but the epoch is still proposed.
        assert_eq!(
            register
                .transition_membership(
                    &controller(),
                    &membership,
                    MembershipTransition::Activate,
                    "premature",
                )
                .unwrap_err(),
            IdentityError::ParticipationEpochNotActive {
                epoch: "epoch-alice".into(),
                status: "proposed",
            }
        );
        register
            .activate_participation_epoch(&policy(), &subject("alice"))
            .unwrap();
        assert!(
            register
                .transition_membership(
                    &controller(),
                    &membership,
                    MembershipTransition::Activate,
                    "epoch-active",
                )
                .is_ok()
        );
        // The epoch can only be activated once.
        assert!(matches!(
            register
                .activate_participation_epoch(&policy(), &subject("alice"))
                .unwrap_err(),
            IdentityError::ParticipationEpochNotActive { .. }
        ));
    }

    #[test]
    fn application_operators_tenant_admins_and_support_cannot_mutate_identity_state() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        for role in [
            IdentityActorRole::ApplicationOperator,
            IdentityActorRole::TenantAdministrator,
            IdentityActorRole::SupportPersonnel,
            IdentityActorRole::IndependentReviewer,
        ] {
            assert_eq!(
                register
                    .transition_membership(
                        &mint(role),
                        &membership,
                        MembershipTransition::Suspend,
                        "attempted",
                    )
                    .unwrap_err(),
                IdentityError::AuthorityInsufficient {
                    action: "suspend",
                    required: "constitutional-policy-authority",
                    presented: role.as_token(),
                }
            );
            let authenticated = account_login(
                &register,
                APP_B,
                "user-x",
                ProofClass::ApplicationCredential,
            );
            assert!(matches!(
                register
                    .register
                    .create_or_bind(
                        &mint(role),
                        CreateOrBindRequest {
                            authenticated,
                            application: application(APP_B),
                            route: CreationRoute::DirectSignup,
                            branch: CeremonyBranch::CreateProvisionalPerson {
                                subject: subject("mallory"),
                                participation_epoch: epoch("epoch-mallory"),
                            },
                        },
                    )
                    .unwrap_err(),
                IdentityError::AuthorityInsufficient { .. }
            ));
        }
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Active
        );
    }

    #[test]
    fn an_authenticated_principal_cannot_be_replayed_into_another_application() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        // Bounded control was established for APP_B and presented against APP_A.
        assert_eq!(
            register
                .create_or_bind(CreateOrBindRequest {
                    authenticated: account_login(
                        &register,
                        APP_B,
                        "user-9",
                        ProofClass::ApplicationCredential
                    ),
                    application: application(APP_A),
                    route: CreationRoute::DirectSignup,
                    branch: CeremonyBranch::CreateProvisionalPerson {
                        subject: subject("mallory"),
                        participation_epoch: epoch("epoch-mallory"),
                    },
                })
                .unwrap_err(),
            IdentityError::ApplicationScopeMismatch {
                scoped: APP_B.into(),
                presented: APP_A.into(),
            }
        );
    }

    #[test]
    fn two_applications_cannot_correlate_one_human_from_what_they_receive() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        register.join_existing("alice", APP_B, "user-9").unwrap();
        let view_a = register
            .membership_view(&subject("alice"), &application(APP_A))
            .unwrap();
        let view_b = register
            .membership_view(&subject("alice"), &application(APP_B))
            .unwrap();
        assert_ne!(view_a.handle, view_b.handle);
        let encoded_a = serde_json::to_string(&view_a).unwrap();
        let encoded_b = serde_json::to_string(&view_b).unwrap();
        for encoded in [&encoded_a, &encoded_b] {
            // No canonical subject, participation epoch, internal membership ID, or tenant.
            for forbidden in ["alice", "epoch-alice", "mem-", TENANT] {
                assert!(!encoded.contains(forbidden), "{encoded}");
            }
        }
        // Neither view contains the other's handle.
        assert!(!encoded_a.contains(view_b.handle.as_str()));
        assert!(!encoded_b.contains(view_a.handle.as_str()));
    }

    #[test]
    fn resolution_never_returns_a_canonical_or_internal_identifier() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let outcome = register
            .resolve(&account_key(APP_A, "user-1"), &application(APP_A))
            .unwrap();
        let encoded = serde_json::to_string(&outcome).unwrap();
        for forbidden in ["alice", "epoch-alice", membership.as_str(), TENANT] {
            assert!(!encoded.contains(forbidden), "{encoded}");
        }
        // A terminal result never returns the old handle as current.
        let handle = register.membership(&membership).unwrap().handle.clone();
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        register.close_departure_as(&membership).unwrap();
        let after = register
            .resolve(&account_key(APP_A, "user-1"), &application(APP_A))
            .unwrap();
        assert_eq!(after, ResolutionOutcome::Unbound);
        assert!(
            !serde_json::to_string(&after)
                .unwrap()
                .contains(handle.as_str())
        );
        // Resolving against an unregistered application fails closed.
        assert!(matches!(
            register
                .resolve(&account_key(APP_A, "user-1"), &application("app-three"))
                .unwrap_err(),
            IdentityError::ApplicationNotRegistered { .. }
        ));
    }

    /// Below the retention bound the journal holds every event from sequence 1, gapless and
    /// in order, and two identical command histories produce byte-identical registers. The
    /// trimmed journal above the bound is covered by
    /// `the_retained_journal_keeps_exactly_the_newest_events_in_order`.
    #[test]
    fn the_event_log_is_gapless_monotonic_and_deterministic() {
        let build = || {
            let (mut register, _a, _b, _c) = merge_fixture();
            merge(&mut register, BTreeSet::new());
            register
        };
        let first = build();
        let second = build();
        assert_eq!(*first, *second);
        assert_eq!(
            serde_json::to_vec(&*first).unwrap(),
            serde_json::to_vec(&*second).unwrap()
        );
        for (index, event) in first.events().iter().enumerate() {
            assert_eq!(event.sequence, index as u64 + 1);
        }
        assert!(first.events().len() > 20);
        // Every journalled transition names a reason class.
        assert!(
            first
                .events()
                .iter()
                .all(|event| !event.reason_class.is_empty())
        );
    }

    #[test]
    fn the_register_round_trips_through_serde_and_refuses_unknown_fields() {
        let (mut register, _a, _b, _c) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        // The live aggregate does not derive Deserialize: rehydration goes through the row
        // loader, which revalidates every invariant before returning the register.
        let decoded = rows_roundtrip(&register);
        assert_eq!(register.register, decoded);
        // Every stored row refuses a field its record does not have.
        let rows = stored_rows(&register);
        let mut objects = 0;
        for index in 0..rows.len() {
            let mut tampered = rows.clone();
            let row = &mut tampered[index];
            let mut value: serde_json::Value =
                serde_json::from_slice(row.value.as_deref().unwrap()).unwrap();
            let Some(fields) = value.as_object_mut() else {
                continue;
            };
            fields.insert("smuggled".to_owned(), serde_json::json!(1));
            row.value = Some(serde_json::to_vec(&value).unwrap());
            let (collection, key) = (row.collection, row.key.clone());
            objects += 1;
            assert!(
                matches!(
                    load_rows(&register, tampered),
                    Err(IdentityError::RecordSerialization { .. })
                ),
                "{collection} row {key} accepted an unknown field"
            );
        }
        assert!(objects > 10);
        // The serialized form the test harness decodes refuses one too.
        let tampered = String::from_utf8(serde_json::to_vec(&*register).unwrap())
            .unwrap()
            .replace("{\"operator\"", "{\"smuggled\":1,\"operator\"");
        assert!(IdentityRegister::restore(tampered.as_bytes()).is_err());

        // The unknown-field check above is `deny_unknown_fields` doing its job, and it would
        // still pass with `validate_invariants` deleted entirely — the review called that out
        // as vacuous. So tamper with REAL invariants instead, each of which serde is perfectly
        // happy to parse and only the revalidation can catch.
        let snapshot = serde_json::to_value(&*register).unwrap();
        let refuse = |value: &serde_json::Value, why: &str| {
            let outcome = IdentityRegister::restore(&serde_json::to_vec(value).unwrap());
            let Err(error) = outcome else {
                panic!("{why}");
            };
            assert!(
                error
                    .to_string()
                    .contains("restored identity register is invalid"),
                "{error}"
            );
        };

        // A key reservation pointing at a binding whose canonical key is something else. The
        // reservation index and the binding it names must agree, or one exact external key is
        // reserved to two different subjects.
        let mut mismatched_key = snapshot.clone();
        {
            let reservations = mismatched_key["key_reservations"].as_object_mut().unwrap();
            let held = reservations.keys().next().unwrap().clone();
            let binding = reservations.remove(&held).unwrap();
            reservations.insert(
                "external|oidc|not.the.real.key|application|app-one|x|v1".to_owned(),
                binding,
            );
        }
        refuse(
            &mismatched_key,
            "a reservation must match its binding's canonical key",
        );

        // A hand-crafted membership handle. It is well-formed 32-char lowercase hex and the
        // snapshot dutifully lists it as issued, so nothing but re-DERIVING it from the
        // membership's own key can tell that the register never issued it.
        let mut forged_handle = snapshot.clone();
        {
            let memberships = forged_handle["memberships"].as_object_mut().unwrap();
            let id = memberships.keys().next().unwrap().clone();
            let real = memberships[&id]["handle"].as_str().unwrap().to_owned();
            let forged = "0123456789abcdef0123456789abcdef";
            memberships[&id]["handle"] = serde_json::json!(forged);
            let issued = forged_handle["issued_handles"].as_array_mut().unwrap();
            for entry in issued.iter_mut() {
                if entry.as_str() == Some(real.as_str()) {
                    *entry = serde_json::json!(forged);
                }
            }
        }
        refuse(
            &forged_handle,
            "a handle must be the one derived from its own membership key",
        );

        // A pair-reserving membership whose reservation was quietly dropped. It would hold no
        // reservation while still occupying the pair, so a second create would succeed.
        let mut orphaned_pair = snapshot.clone();
        {
            let reservations = orphaned_pair["pair_reservations"].as_object_mut().unwrap();
            let some = reservations.keys().next().unwrap().clone();
            reservations.remove(&some);
        }
        refuse(
            &orphaned_pair,
            "a pair-reserving membership must hold its reservation",
        );

        // A person epoch parked at the ceiling: structurally fine, but the next advance of it
        // would overflow mid-command.
        let mut ceiling_epoch = snapshot;
        {
            let persons = ceiling_epoch["persons"].as_object_mut().unwrap();
            let who = persons.keys().next().unwrap().clone();
            persons[&who]["person_epoch"] = serde_json::json!(u64::MAX);
        }
        refuse(
            &ceiling_epoch,
            "a person epoch at its ceiling must be refused",
        );
    }

    /// Whether a concrete type implements `DeserializeOwned`, decided at compile time. The
    /// inherent associated const exists only when the type implements `DeserializeOwned` and
    /// shadows the blanket trait default, so a type without `Deserialize` resolves to the
    /// `false` fallback. It must be a macro expanded at a concrete type: a generic wrapper
    /// would evaluate the bound in a context where it is unprovable and always answer `false`.
    macro_rules! implements_deserialize {
        ($ty:ty) => {{
            #[allow(dead_code)]
            trait ViaFallback {
                const IMPLS: bool = false;
            }
            impl<T: ?Sized> ViaFallback for T {}
            struct Wrapper<T: ?Sized>(::core::marker::PhantomData<T>);
            #[allow(dead_code)]
            impl<T: ?Sized + serde::de::DeserializeOwned> Wrapper<T> {
                const IMPLS: bool = true;
            }
            <Wrapper<$ty>>::IMPLS
        }};
    }

    /// The governing rule, checked at the type level for the WHOLE chain rather than only its
    /// last link. The first review's repair removed `Deserialize` from the outer tokens while
    /// every input to their mints stayed publicly constructible, which closed nothing: the
    /// second review rebuilt the forgery by building the input instead. Every type below is
    /// either a capability or an input to a capability's mint, so parsing any one of them out
    /// of bytes reopens the hole.
    #[test]
    fn capability_and_authority_tokens_are_not_deserialize_forgeable() {
        assert!(
            !implements_deserialize!(PersonRecord),
            "a person record is rehydrated only through the row loader"
        );
        assert!(
            !implements_deserialize!(ParticipationEpochRecord),
            "a participation epoch is rehydrated only through the row loader"
        );
        assert!(
            !implements_deserialize!(crate::domain::ExternalPrincipalRef),
            "an external key must be mintable only by a verified route login"
        );
        assert!(
            !implements_deserialize!(AuthenticatedPrincipal),
            "a login result must be mintable only by the register's login flow"
        );
        assert!(
            !implements_deserialize!(BindingKey),
            "a binding key wraps the unforgeable external key and must not be parseable"
        );
        assert!(
            !implements_deserialize!(RoleCapability),
            "privileged commands must take a bootstrap-minted capability, not a parsed token"
        );
        assert!(
            !implements_deserialize!(ConstitutionalBootstrap),
            "the bootstrap trust root must not be rehydrated from bytes"
        );
        // The live aggregate and its request carry those tokens and must not be parseable either.
        assert!(!implements_deserialize!(IdentityRegister));
        assert!(!implements_deserialize!(CreateOrBindRequest));
        // Control: plain value types and plain configuration still round-trip through serde.
        // `ProviderRouteConfig` is deliberately parseable BECAUSE it is not in a mint
        // position: holding one mints nothing until a privileged actor registers it.
        assert!(implements_deserialize!(MembershipState));
        assert!(implements_deserialize!(
            crate::provider_route::ProviderRouteConfig
        ));
    }

    #[test]
    fn an_opened_case_is_visible_through_the_person_resolution_and_closes_by_its_id() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alice"),
                case("case-visible-1"),
                DuplicateRiskDecision::Contested,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let person = register.person(&subject("alice")).unwrap();
        assert_eq!(person.resolution().case(), Some(&case("case-visible-1")));
        assert_eq!(person.resolution().as_token(), "contested");
        assert!(matches!(
            register
                .close_resolution_case(
                    &adjudicator(),
                    &subject("alice"),
                    &case("case-other"),
                    "identity-resolution-case-closed"
                )
                .unwrap_err(),
            IdentityError::ResolutionCaseAbsent { .. }
        ));
        register
            .close_resolution_case(
                &adjudicator(),
                &subject("alice"),
                &case("case-visible-1"),
                "identity-resolution-case-closed",
            )
            .unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().resolution(),
            &ResolutionState::Settled
        );
    }

    /// The account login takes the owning tenant from the register, never from the caller, and
    /// an account key can carry neither another application nor a provider assertion.
    #[test]
    fn an_account_login_requires_state_only_the_register_holds() {
        let register = register();
        let login = |owner: &str, scoped: &str, proof| {
            register.authenticate_account_login(
                &provisioner(),
                account_ref(owner, "user-1"),
                &application(scoped),
                proof,
            )
        };
        assert!(matches!(
            login("app-three", "app-three", ProofClass::ApplicationCredential).unwrap_err(),
            IdentityError::ApplicationNotRegistered { .. }
        ));
        assert!(matches!(
            login(APP_A, APP_B, ProofClass::ApplicationCredential).unwrap_err(),
            IdentityError::ApplicationScopeMismatch { .. }
        ));
        assert!(login(APP_A, APP_A, ProofClass::ProviderAssertion).is_err());
    }

    // Finding 5: `ReactivateRestricted` must run the same fresh-control/lifecycle predicate as
    // the other reactivating edges. Before the repair it skipped the predicate, so a suspended
    // relation could be narrowed to restricted while control was not current.
    #[test]
    fn reactivate_restricted_runs_the_activation_predicate() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        // The membership is now suspended and control is not current: the edge exists in the
        // table, but the predicate must refuse it.
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Suspended
        );
        assert!(matches!(
            register
                .transition_membership(
                    &adjudicator(),
                    &membership,
                    MembershipTransition::ReactivateRestricted,
                    "narrowed-reactivation",
                )
                .unwrap_err(),
            IdentityError::ControlNotCurrent { .. }
        ));
        // Once control is re-established the same edge is allowed.
        register.begin_recovery_as(&subject("alice")).unwrap();
        register
            .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
        assert_eq!(
            register
                .transition_membership(
                    &adjudicator(),
                    &membership,
                    MembershipTransition::ReactivateRestricted,
                    "narrowed-reactivation",
                )
                .unwrap(),
            MembershipState::Restricted
        );
    }

    // Finding 7: ordinal allocation must refuse at the ceiling rather than wrapping or panicking.
    #[test]
    fn binding_ordinal_allocation_refuses_at_the_ceiling() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        // Park so one allocation can still succeed and leave `next` at the last restorable
        // value (`MAX - 1`). The following allocation would publish unrestorable `MAX`.
        let mut snapshot = serde_json::to_value(&*register).unwrap();
        snapshot["next_binding_ordinal"] = serde_json::json!(u64::MAX - 2);
        register.register =
            IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        let login_one = account_login(
            &register,
            APP_A,
            "user-ceiling-1",
            ProofClass::ApplicationCredential,
        );
        register
            .link_as(&subject("alice"), &application(APP_A), &login_one)
            .unwrap();
        // The next allocation would overflow, so it refuses instead of wrapping.
        let login_two = account_login(
            &register,
            APP_A,
            "user-ceiling-2",
            ProofClass::ApplicationCredential,
        );
        assert_eq!(
            register
                .link_as(&subject("alice"), &application(APP_A), &login_two)
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached { counter: "binding" }
        );
    }

    /// MAJOR 5, the person-epoch half: a ceiling person epoch is refused at restore, and every
    /// person-mutating command pre-validates its advance rather than writing then overflowing.
    #[test]
    fn every_person_epoch_advance_is_checked_before_any_mutation() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let mut snapshot = serde_json::to_value(&*register).unwrap();
        snapshot["persons"]["alice"]["person_epoch"] = serde_json::json!(u64::MAX);
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        snapshot["persons"]["alice"]["person_epoch"] = serde_json::json!(u64::MAX - 2);
        register.register =
            IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        // One advance fits, and parks at the last restorable value.
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alice"),
                case("case-1"),
                DuplicateRiskDecision::Contested,
                "identity-resolution-case-opened",
            )
            .unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().person_epoch,
            u64::MAX - 1
        );
        // The next does not, and refuses without touching the resolution state or the log.
        let before = serde_json::to_vec(&*register).unwrap();
        assert_eq!(
            register
                .close_resolution_case(
                    &adjudicator(),
                    &subject("alice"),
                    &case("case-1"),
                    "identity-resolution-case-closed"
                )
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "person-epoch"
            }
        );
        assert_eq!(serde_json::to_vec(&*register).unwrap(), before);
        assert_eq!(
            register
                .person(&subject("alice"))
                .unwrap()
                .resolution
                .as_token(),
            "contested"
        );
        // Membership epochs are guarded the same way.
        let mut membership_snapshot = serde_json::to_value(&*register).unwrap();
        membership_snapshot["memberships"][membership.as_str()]["membership_epoch"] =
            serde_json::json!(u64::MAX);
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&membership_snapshot).unwrap())
                .unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));
    }

    /// M5.1: the rejoin ordinal was the one counter advance left unchecked. `restore` admits a
    /// membership parked at `u64::MAX - 1`, so a legitimate rejoin took the successor to
    /// `u64::MAX` and the rejoin after that overflowed — a panic in debug, a wrap to a reused
    /// handle-derivation input in release. The advance is checked now, and it stops one short of
    /// the ceiling so the register it produces is still restorable.
    #[test]
    fn the_rejoin_ordinal_advance_refuses_at_its_ceiling() {
        let (mut register, membership, _binding) = departed_fixture();
        let mut snapshot = serde_json::to_value(&*register).unwrap();

        // A rejoin ordinal parked AT the ceiling is refused outright, like every other counter.
        let mut parked = snapshot.clone();
        parked["memberships"][membership.as_str()]["rejoin_ordinal"] = serde_json::json!(u64::MAX);
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&parked).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // One below the ceiling is admissible, so the handle must be re-derived for it: the
        // rejoin ordinal is a handle-derivation input and `restore` re-derives every handle.
        let handle_key = HandleDerivationKey::new("operator-handle-key").unwrap();
        let stale = register.membership(&membership).unwrap().handle.to_string();
        let fresh =
            MembershipHandle::derive(&handle_key, &application(APP_A), &membership, u64::MAX - 1)
                .to_string();
        snapshot["memberships"][membership.as_str()]["rejoin_ordinal"] =
            serde_json::json!(u64::MAX - 1);
        snapshot["memberships"][membership.as_str()]["handle"] = serde_json::json!(fresh);
        for entry in snapshot["issued_handles"].as_array_mut().unwrap() {
            if entry.as_str() == Some(stale.as_str()) {
                *entry = serde_json::json!(fresh);
            }
        }
        register.register =
            IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap();

        // The rejoin would have to allocate `u64::MAX`, so it refuses — and mutates nothing.
        let before = serde_json::to_vec(&*register).unwrap();
        assert_eq!(
            register
                .join_application(
                    &provisioner(),
                    &subject("alice"),
                    &application(APP_A),
                    CreationRoute::DirectSignup,
                )
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "rejoin-ordinal"
            }
        );
        assert_eq!(serde_json::to_vec(&*register).unwrap(), before);
    }

    /// M5.2: `register_application` inserted the registry fact and only THEN discovered the
    /// event-sequence ceiling inside `append`, so it returned `Err` with the application
    /// installed and nothing journalled — and a retry answered `Ok` through the idempotent
    /// same-tenant branch, having never journalled the registration at all. Every mutating
    /// command now proves its journal budget before its first write.
    #[test]
    fn register_application_refuses_atomically_at_the_sequence_ceiling() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let mut snapshot = serde_json::to_value(&*register).unwrap();
        snapshot["next_sequence"] = serde_json::json!(u64::MAX - 2);
        register.register =
            IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap();

        // The last restorable journal slot is consumable.
        register
            .register_application(
                &registry(),
                application("app-three"),
                TenantId::new(TENANT).unwrap(),
            )
            .unwrap();

        // The next registration has no slot. It must refuse AND leave no application installed.
        let before = serde_json::to_vec(&*register).unwrap();
        assert_eq!(
            register
                .register_application(
                    &registry(),
                    application("app-four"),
                    TenantId::new(TENANT).unwrap(),
                )
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "sequence"
            }
        );
        assert_eq!(serde_json::to_vec(&*register).unwrap(), before);
        assert!(
            serde_json::to_value(&*register).unwrap()["applications"]
                .get("app-four")
                .is_none()
        );
        // And the retry does not launder the refusal into a success: with nothing installed,
        // the idempotent same-tenant branch is unreachable and the ceiling refusal stands.
        assert_eq!(
            register
                .register_application(
                    &registry(),
                    application("app-four"),
                    TenantId::new(TENANT).unwrap(),
                )
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "sequence"
            }
        );

        // The same discipline holds for the other command classes at the same ceiling: each
        // refuses on the journal budget rather than after writing its state change.
        let login_nine = account_login(
            &register,
            APP_A,
            "user-9",
            ProofClass::ApplicationCredential,
        );
        let refusals = [
            register
                .link_as(&subject("alice"), &application(APP_A), &login_nine)
                .map(|_| ())
                .unwrap_err(),
            register
                .transition_membership(
                    &authorized_for(MembershipTransition::Leave),
                    &membership,
                    MembershipTransition::Leave,
                    "ceiling",
                )
                .map(|_| ())
                .unwrap_err(),
            register
                .open_resolution_case(
                    &adjudicator(),
                    &subject("alice"),
                    case("case-ceiling"),
                    DuplicateRiskDecision::Contested,
                    "identity-resolution-case-opened",
                )
                .unwrap_err(),
            register
                .record_compromise(&adjudicator(), &subject("alice"), "ceiling")
                .unwrap_err(),
        ];
        for refusal in refusals {
            assert_eq!(
                refusal,
                IdentityError::OrdinalCeilingReached {
                    counter: "sequence"
                }
            );
        }
        assert_eq!(serde_json::to_vec(&*register).unwrap(), before);
    }

    /// A hand-built [`IdentityActor`] with an admin role cannot reach privileged commands:
    /// they take [`RoleCapability`], which has no public constructor. Minting through bootstrap
    /// remains the residual floor — whoever receives [`ConstitutionalBootstrap`] from
    /// [`IdentityRegister::new`] is the in-process trust root.
    #[test]
    fn role_capability_closes_self_asserted_admin_forgery() {
        let (_register, bootstrap) = IdentityRegister::new(
            OperatorPrincipal::new("operator-principal").unwrap(),
            HandleDerivationKey::new("operator-handle-key").unwrap(),
        );
        let forged_actor = IdentityActor::new(
            IdentityActorRole::TenantAdministrator,
            ActorRef::new(TEST_ACTOR_REF).unwrap(),
        );
        // The bootstrap refuses the subject-controller role outright; the forgery attempt
        // now presents the narrowest grantable role instead, which must still be refused.
        assert!(
            bootstrap
                .grant(
                    IdentityActorRole::SubjectController,
                    forged_actor.actor_ref.clone()
                )
                .is_err()
        );
        let cap = bootstrap
            .grant(
                IdentityActorRole::IdentityProvisioner,
                forged_actor.actor_ref,
            )
            .unwrap();
        assert!(
            require_capability(
                &cap,
                &[IdentityActorRole::TenantAdministrator],
                "register-application"
            )
            .is_err()
        );
        let admin_cap = bootstrap
            .grant(
                IdentityActorRole::TenantAdministrator,
                ActorRef::new(TEST_ACTOR_REF).unwrap(),
            )
            .unwrap();
        assert_eq!(
            admin_cap.actor().role,
            IdentityActorRole::TenantAdministrator
        );
    }

    #[test]
    fn remediation_idten_01_departure_epoch_exhaustion_is_atomic_with_multiple_bindings() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let oauth = oauth_login(APP_A, "provider-sub-1");
        let second = register
            .link_as(&subject("alice"), &application(APP_A), &oauth)
            .unwrap();

        register.register = restore_patched(&register, |snapshot| {
            snapshot["bindings"][second.as_str()]["binding_revision"] =
                serde_json::json!(u64::MAX - 1);
        });
        let before = register.register.clone();
        assert_eq!(
            register
                .leave_as(&subject("alice"), &application(APP_A))
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "binding-revision"
            }
        );
        assert_whole_state_eq(&register.register, &before);
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Active
        );

        let mut epoch_register = RegisterHarness::new();
        let epoch_membership = settled_person(&mut epoch_register, "alice", APP_A, "user-1");
        let oauth = oauth_login(APP_A, "provider-sub-1");
        epoch_register
            .link_as(&subject("alice"), &application(APP_A), &oauth)
            .unwrap();
        epoch_register.register = restore_patched(&epoch_register, |snapshot| {
            snapshot["memberships"][epoch_membership.as_str()]["binding_epoch"] =
                serde_json::json!(u64::MAX - 2);
        });
        let before_epoch = epoch_register.register.clone();
        assert_eq!(
            epoch_register
                .leave_as(&subject("alice"), &application(APP_A))
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "binding-epoch"
            }
        );
        assert_whole_state_eq(&epoch_register.register, &before_epoch);
    }

    #[test]
    fn remediation_idten_02_departing_membership_refuses_link_and_create_or_bind() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Leaving
        );
        let before = register.register.clone();
        let oauth = oauth_login(APP_A, "provider-sub-leave");
        assert!(matches!(
            register
                .link_as(&subject("alice"), &application(APP_A), &oauth)
                .unwrap_err(),
            IdentityError::InvalidMembershipTransition { .. }
        ));
        assert_whole_state_eq(&register.register, &before);
        // A leaving relation still holds its pair: no second relation opens beside it.
        assert!(matches!(
            register
                .join_application(
                    &provisioner(),
                    &subject("alice"),
                    &application(APP_A),
                    CreationRoute::DirectSignup,
                )
                .unwrap_err(),
            IdentityError::PairReservationHeld {
                state: "leaving",
                ..
            }
        ));
        assert_whole_state_eq(&register.register, &before);
    }

    #[test]
    fn remediation_idten_02_closed_departure_has_no_live_binding_reservations() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let original_key = account_key(APP_A, "user-1");
        let oauth = oauth_login(APP_A, "provider-sub-close");
        register
            .link_as(&subject("alice"), &application(APP_A), &oauth)
            .unwrap();
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        register.close_departure_as(&membership).unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Terminated
        );
        for binding in register
            .register
            .bindings
            .sorted_iter()
            .map(|(_, binding)| binding)
        {
            if binding.membership_id == membership {
                assert!(
                    !binding.state.holds_reservation(),
                    "{} still holds a reservation after close",
                    binding.binding_id
                );
            }
        }
        assert!(
            !register
                .register
                .key_reservations
                .contains_key(&original_key.canonical())
        );
        assert!(
            !register
                .register
                .key_reservations
                .contains_key(&oauth_key(APP_A, "provider-sub-close").canonical())
        );

        let mut leftover = serde_json::to_value(&*register).unwrap();
        leftover["memberships"][membership.as_str()]["state"] = serde_json::json!("leaving");
        leftover["pair_reservations"][pair_key(&subject("alice"), &application(APP_A))] =
            serde_json::json!(membership.as_str());
        let binding_id = leftover["bindings"]
            .as_object()
            .unwrap()
            .keys()
            .next()
            .unwrap()
            .clone();
        leftover["bindings"][&binding_id]["state"] = serde_json::json!("active");
        leftover["bindings"][&binding_id]
            .as_object_mut()
            .unwrap()
            .remove("fenced_by");
        leftover["key_reservations"][original_key.canonical()] = serde_json::json!(binding_id);
        register.register =
            IdentityRegister::restore(&serde_json::to_vec(&leftover).unwrap()).unwrap();
        register.close_departure_as(&membership).unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Terminated
        );
        assert!(
            !register
                .register
                .key_reservations
                .contains_key(&original_key.canonical())
        );
        let restored = rows_roundtrip(&register);
        assert_whole_state_eq(&register.register, &restored);
    }

    #[test]
    fn remediation_idten_02_same_key_rejoins_after_departure_and_restart() {
        let mut register = register();
        let first = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        register.close_departure_as(&first).unwrap();
        let restored = rows_roundtrip(&register);
        register.register = restored;
        let (successor, binding) = register.join_existing("alice", APP_A, "user-1").unwrap();
        assert_ne!(successor, first);
        assert_eq!(
            register.binding(&binding).unwrap().key,
            account_key(APP_A, "user-1")
        );
        let restarted = rows_roundtrip(&register);
        assert_whole_state_eq(&register.register, &restarted);
    }

    #[test]
    fn remediation_idten_03_every_successful_boundary_command_seals_and_restores() {
        fn refuse_next(register: &mut RegisterHarness, counter: &'static str) {
            let before = register.register.clone();
            let error = match counter {
                "person-epoch" => register
                    .close_resolution_case(
                        &adjudicator(),
                        &subject("alice"),
                        &case("case-1"),
                        "identity-resolution-case-closed",
                    )
                    .unwrap_err(),
                "membership-epoch" => {
                    let membership_id = register
                        .pair_reserving_membership(&subject("alice"), &application(APP_A))
                        .unwrap()
                        .membership_id
                        .clone();
                    register
                        .transition_membership(
                            &policy(),
                            &membership_id,
                            MembershipTransition::Suspend,
                            "ceiling",
                        )
                        .map(|_| ())
                        .unwrap_err()
                }
                "binding" => {
                    let login = account_login(
                        register,
                        APP_A,
                        "user-ceiling-next",
                        ProofClass::ApplicationCredential,
                    );
                    register
                        .link_as(&subject("alice"), &application(APP_A), &login)
                        .map(|_| ())
                        .unwrap_err()
                }
                "membership" => {
                    let authenticated = account_login(
                        register,
                        APP_B,
                        "user-ceiling-mem",
                        ProofClass::ApplicationCredential,
                    );
                    register
                        .create_or_bind(CreateOrBindRequest {
                            authenticated,
                            application: application(APP_B),
                            route: CreationRoute::DirectSignup,
                            branch: CeremonyBranch::CreateProvisionalPerson {
                                subject: subject("bob"),
                                participation_epoch: epoch("epoch-bob"),
                            },
                        })
                        .map(|_| ())
                        .unwrap_err()
                }
                "sequence" => register
                    .register_application(
                        &registry(),
                        application("app-four"),
                        TenantId::new(TENANT).unwrap(),
                    )
                    .unwrap_err(),
                "binding-epoch" => {
                    let membership = register
                        .pair_reserving_membership(&subject("alice"), &application(APP_A))
                        .unwrap()
                        .membership_id
                        .clone();
                    let binding = register
                        .register
                        .bindings
                        .sorted_iter()
                        .map(|(_, binding)| binding)
                        .find(|binding| binding.membership_id == membership)
                        .unwrap()
                        .binding_id
                        .clone();
                    register
                        .transition_binding(
                            &adjudicator(),
                            &binding,
                            BindingTransition::Restore,
                            "ceiling",
                        )
                        .unwrap_err()
                }
                other => panic!("unexpected counter {other}"),
            };
            assert_eq!(error, IdentityError::OrdinalCeilingReached { counter });
            assert_whole_state_eq(&register.register, &before);
        }

        #[allow(clippy::type_complexity)]
        let cases: [(&str, Box<dyn Fn(&mut serde_json::Value, &MembershipId)>); 6] = [
            (
                "person-epoch",
                Box::new(|snapshot, _| {
                    snapshot["persons"]["alice"]["person_epoch"] = serde_json::json!(u64::MAX - 2);
                }),
            ),
            (
                "membership-epoch",
                Box::new(|snapshot, membership| {
                    snapshot["memberships"][membership.as_str()]["membership_epoch"] =
                        serde_json::json!(u64::MAX - 2);
                }),
            ),
            (
                "binding-epoch",
                Box::new(|snapshot, membership| {
                    snapshot["memberships"][membership.as_str()]["binding_epoch"] =
                        serde_json::json!(u64::MAX - 2);
                }),
            ),
            (
                "binding",
                Box::new(|snapshot, _| {
                    snapshot["next_binding_ordinal"] = serde_json::json!(u64::MAX - 2);
                }),
            ),
            (
                "membership",
                Box::new(|snapshot, _| {
                    snapshot["next_membership_ordinal"] = serde_json::json!(u64::MAX - 2);
                }),
            ),
            (
                "sequence",
                Box::new(|snapshot, _| {
                    snapshot["next_sequence"] = serde_json::json!(u64::MAX - 2);
                }),
            ),
        ];

        for (counter, patch) in cases {
            let mut register = register();
            let membership = settled_person(&mut register, "alice", APP_A, "user-1");
            if counter == "person-epoch" {
                register.register =
                    restore_patched(&register, |snapshot| patch(snapshot, &membership));
                register
                    .open_resolution_case(
                        &adjudicator(),
                        &subject("alice"),
                        case("case-1"),
                        DuplicateRiskDecision::Contested,
                        "identity-resolution-case-opened",
                    )
                    .unwrap();
                assert_eq!(
                    register.person(&subject("alice")).unwrap().person_epoch,
                    u64::MAX - 1
                );
            } else if counter == "membership-epoch" {
                register.register =
                    restore_patched(&register, |snapshot| patch(snapshot, &membership));
                register
                    .transition_membership(
                        &policy(),
                        &membership,
                        MembershipTransition::Restrict,
                        "boundary",
                    )
                    .unwrap();
                assert_eq!(
                    register.membership(&membership).unwrap().membership_epoch,
                    u64::MAX - 1
                );
            } else if counter == "binding-epoch" {
                register.register =
                    restore_patched(&register, |snapshot| patch(snapshot, &membership));
                let binding = register
                    .register
                    .bindings
                    .sorted_iter()
                    .map(|(_, binding)| binding)
                    .find(|binding| binding.membership_id == membership)
                    .unwrap()
                    .binding_id
                    .clone();
                register
                    .transition_binding(
                        &policy(),
                        &binding,
                        BindingTransition::Quarantine,
                        "boundary",
                    )
                    .unwrap();
                assert_eq!(
                    register.membership(&membership).unwrap().binding_epoch,
                    u64::MAX - 1
                );
            } else if counter == "binding" {
                register.register =
                    restore_patched(&register, |snapshot| patch(snapshot, &membership));
                let login = account_login(
                    &register,
                    APP_A,
                    "user-ceiling-1",
                    ProofClass::ApplicationCredential,
                );
                register
                    .link_as(&subject("alice"), &application(APP_A), &login)
                    .unwrap();
                assert_eq!(register.register.next_binding_ordinal, u64::MAX - 1);
            } else if counter == "membership" {
                register.register =
                    restore_patched(&register, |snapshot| patch(snapshot, &membership));
                register.join_existing("alice", APP_B, "user-1b").unwrap();
                assert_eq!(register.register.next_membership_ordinal, u64::MAX - 1);
            } else if counter == "sequence" {
                register.register =
                    restore_patched(&register, |snapshot| patch(snapshot, &membership));
                register
                    .register_application(
                        &registry(),
                        application("app-three"),
                        TenantId::new(TENANT).unwrap(),
                    )
                    .unwrap();
                assert_eq!(register.register.next_sequence, u64::MAX - 1);
            }
            let restarted = rows_roundtrip(&register);
            assert_whole_state_eq(&register.register, &restarted);
            refuse_next(&mut register, counter);
        }
    }

    #[test]
    fn remediation_sec_risk_02_register_debug_and_sealed_snapshot_omit_the_key() {
        let secret = "operator-handle-key";
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        let rendered = format!("{:?}", register.register);
        assert!(rendered.contains("HandleDerivationKey(\"<redacted>\")"));
        assert!(!rendered.contains(secret));
        // The sealed snapshot is gone; what is stored now is the register's rows, and neither
        // a row's value nor its `Debug` carries the key.
        for row in stored_rows(&register) {
            let value = String::from_utf8(row.value.clone().unwrap()).unwrap();
            assert!(
                !value.contains(secret),
                "{} row {}",
                row.collection,
                row.key
            );
            assert!(!format!("{row:?}").contains(secret));
        }
    }

    #[test]
    fn provisioning_is_limited_to_creating_a_provisional_person_and_refusals() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        let account = account_login(
            &register,
            APP_B,
            "user-2",
            ProofClass::ApplicationCredential,
        );
        // Quarantining a possible duplicate is an adjudication, never provisioning.
        assert!(matches!(
            register
                .register
                .create_or_bind(
                    &provisioner(),
                    CreateOrBindRequest {
                        authenticated: account,
                        application: application(APP_B),
                        route: CreationRoute::DirectSignup,
                        branch: CeremonyBranch::QuarantinePossibleDuplicate {
                            subject: subject("carol"),
                            participation_epoch: epoch("epoch-carol"),
                            case: case("case-carol"),
                            decision: DuplicateRiskDecision::SuspectedDuplicate,
                        },
                    },
                )
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));
        // Provisioning can never leave, close, link, unlink or begin recovery: those take a
        // subject capability, and the bootstrap cannot mint the role inside one.
        assert!(
            ConstitutionalBootstrap::new()
                .grant(
                    IdentityActorRole::SubjectController,
                    ActorRef::new("identity-provisioning").unwrap()
                )
                .is_err()
        );
        assert_eq!(
            required_membership_roles(MembershipTransition::Leave),
            &[IdentityActorRole::SubjectController]
        );
        assert_eq!(
            required_membership_roles(MembershipTransition::CloseTermination),
            &[IdentityActorRole::SubjectController]
        );
        assert_eq!(
            required_membership_roles(MembershipTransition::Activate)[0],
            IdentityActorRole::IdentityProvisioner
        );
    }

    #[test]
    fn the_retained_journal_keeps_exactly_the_newest_events_in_order() {
        let mut register = register();
        flood_journal(&mut register, MAX_RETAINED_IDENTITY_EVENTS + 7);
        let events = register.events();
        assert_eq!(events.len(), MAX_RETAINED_IDENTITY_EVENTS);
        let newest = register.next_sequence - 1;
        assert_eq!(events.last().unwrap().sequence, newest);
        let oldest = newest + 1 - MAX_RETAINED_IDENTITY_EVENTS as u64;
        for (offset, event) in events.iter().enumerate() {
            assert_eq!(event.sequence, oldest + offset as u64);
        }
        // One more fact drops exactly the oldest one.
        flood_journal(&mut register, 1);
        assert_eq!(register.events().len(), MAX_RETAINED_IDENTITY_EVENTS);
        assert_eq!(register.events().first().unwrap().sequence, oldest + 1);
        // The trimmed journal is an ordinary stored state.
        let restored = rows_roundtrip(&register);
        assert_whole_state_eq(&register, &restored);
    }
}
