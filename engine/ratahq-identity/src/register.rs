//! The Identity owner's aggregate: ceremonies, lifecycle, resolution, merge, and repair.
//!
//! [`IdentityRegister`] is the singular writer for person records, application memberships,
//! and bindings. Every command validates authority, revalidates the registry-resolved tenant
//! and the exact current participation epoch, applies an explicit state-machine edge, and
//! appends one [`crate::event::IdentityEvent`]. Nothing here patches state directly: there is
//! no setter, no restore path, and no administrative override.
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
//! [`IdentityRegister::create_or_bind`] never revives a relation. When a pair-reserving
//! membership already exists it returns that membership's safe status — linking the presented
//! key if the key is free — and stops. Reactivation is
//! [`IdentityRegister::transition_membership`] with [`MembershipTransition::Reactivate`],
//! which exists only for `suspended` and requires the adjudicator role.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::{OperatorPrincipal, SubjectId};
use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        ApplicationId, AuthenticatedPrincipal, BindingId, BindingKey, HandleDerivationKey,
        MembershipHandle, MembershipId, ParticipationEpochId, ProofClass, ResolutionCaseId,
        TenantId,
    },
    error::{IdentityError, REASON_INFLUENCE_SUBJECT_UNKNOWN},
    event::{DependencyFence, IdentityActor, IdentityActorRole, IdentityEvent, IdentityEventKind},
    membership::{
        ApplicationMembershipView, BindingCause, BindingRecord, BindingState, BindingTransition,
        CreationRoute, MembershipRecord, MembershipState, MembershipTransition,
        StoredBindingRecord, next_binding_state, next_membership_state,
    },
    person::{
        ControlState, ParticipationEpochRecord, ParticipationEpochStatus, PersonDisposition,
        PersonRecord, PortableInfluenceEligibility, ResolutionState, UncertaintyState,
    },
};

/// The recorded create-or-bind branch. Exactly one is chosen and journalled per ceremony.
pub const BRANCH_BIND_EXISTING_PERSON: &str = "bind-existing-person";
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

/// The one create-or-bind ceremony both OAuth and direct signup enter.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "branch", rename_all = "kebab-case")]
pub enum CeremonyBranch {
    /// A currently authenticated controller proves control of an existing canonical subject.
    BindExistingPerson { subject: SubjectId },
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
    pub actor: IdentityActor,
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

/// What a merge did to one membership. Nothing is bulk copied; each outcome names the exact
/// individually authorized transition that was applied.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "outcome", rename_all = "kebab-case")]
pub enum MergeMembershipOutcome {
    /// The continuing person's own membership stayed current with advanced epochs.
    RemainedCurrent,
    /// The continuing person already held this pair; the duplicate's membership was
    /// superseded and no authority was copied into the existing one.
    SupersededIntoExisting { continuing_membership: MembershipId },
    /// The continuing person held no membership here; the duplicate's was superseded and a
    /// fresh provisional successor with a new ID and handle was created.
    SupersededWithSuccessor { successor_membership: MembershipId },
}

/// The per-membership merge audit row. `origin_subject` is the load-bearing field: it is the
/// human this relation belonged to *before* the merge, and an erroneous-merge split may
/// assign the relation to that human and to no other.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MergedMembership {
    pub origin_subject: SubjectId,
    pub origin_membership: MembershipId,
    pub origin_state: MembershipState,
    pub application: ApplicationId,
    pub outcome: MergeMembershipOutcome,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "outcome", rename_all = "kebab-case")]
pub enum MergeBindingOutcome {
    /// Uniqueness or control was unresolved, so the binding kept its reservation and resolved
    /// no login.
    Quarantined,
    /// Individually authorized and conflict-checked: the source was terminalized as
    /// transferred and a fresh binding was created under the continuing relation.
    Rebound { new_binding: BindingId },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MergedBinding {
    pub origin_subject: SubjectId,
    pub origin_membership: MembershipId,
    pub origin_binding: BindingId,
    pub outcome: MergeBindingOutcome,
}

/// The complete before/after dependency manifest of one merge. It is retained so a later
/// erroneous-merge split can reattribute every relation to the human it came from without
/// guessing, and so no relation can be assigned to a different human.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MergeRecord {
    pub case: ResolutionCaseId,
    pub continuing: SubjectId,
    pub duplicate: SubjectId,
    pub memberships: Vec<MergedMembership>,
    pub bindings: Vec<MergedBinding>,
    /// Protected lineage between the erroneous merge and its repair.
    pub split_repaired_by: Option<ResolutionCaseId>,
}

/// The adjudicator's merge authorization.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MergeAuthorization {
    pub case: ResolutionCaseId,
    pub continuing: SubjectId,
    pub duplicate: SubjectId,
    /// The bindings the adjudicator individually authorized to be rebound under fresh proof.
    /// Everything not named here is quarantined: silence never rebinds.
    pub rebind: BTreeSet<BindingId>,
}

/// How one pre-merge relation is reattributed by a split.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "assignment", rename_all = "kebab-case")]
pub enum SplitAssignment {
    /// Proven to remain with the human that currently holds it. Legal only where that human
    /// is also the relation's recorded origin.
    RemainsWith { subject: SubjectId },
    /// Proven to belong to a different human than the post-merge holder. The named subject
    /// must be the relation's recorded origin.
    AssignTo { subject: SubjectId },
    /// The proper claimant or source cannot yet be established. The relation is suspended and
    /// its bindings quarantined until it can be.
    Ambiguous,
}

/// The adjudicator's split authorization. Every membership the merge recorded must appear.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SplitAuthorization {
    pub case: ResolutionCaseId,
    pub merge_case: ResolutionCaseId,
    pub assignments: BTreeMap<MembershipId, SplitAssignment>,
}

/// The Identity owner's aggregate.
///
/// Serializing the register serializes operator-internal state, including the
/// [`HandleDerivationKey`]. A store adapter must hold it under approved custody and must
/// never expose the register's serialized form to an application; the application-facing
/// forms are [`ApplicationMembershipView`] and [`ResolutionOutcome`].
///
/// It deliberately does not derive `Deserialize`. A derived deserializer would trust arbitrary
/// bytes to reconstruct the live aggregate, letting a crafted snapshot install duplicate or
/// dangling reservations, a `next_membership_ordinal` of `u64::MAX`, or a live binding carrying
/// a forged external key. Rehydration goes through [`IdentityRegister::restore`], which rebuilds
/// the aggregate from the crate-private snapshot and rechecks every invariant before returning
/// it. It keeps `Serialize` so a store adapter can still journal the register.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct IdentityRegister {
    operator: OperatorPrincipal,
    handle_key: HandleDerivationKey,
    applications: BTreeMap<ApplicationId, TenantId>,
    persons: BTreeMap<SubjectId, PersonRecord>,
    memberships: BTreeMap<MembershipId, MembershipRecord>,
    /// `subject|application -> membership`, holding the pair reservation.
    pair_reservations: BTreeMap<String, MembershipId>,
    bindings: BTreeMap<BindingId, BindingRecord>,
    /// Canonical external key -> the binding that holds its reservation.
    key_reservations: BTreeMap<String, BindingId>,
    issued_handles: BTreeSet<MembershipHandle>,
    merges: BTreeMap<ResolutionCaseId, MergeRecord>,
    splits: BTreeSet<ResolutionCaseId>,
    next_membership_ordinal: u64,
    next_binding_ordinal: u64,
    next_sequence: u64,
    events: Vec<IdentityEvent>,
}

/// The serialized form of an [`IdentityRegister`]. Deserializing goes through
/// [`IdentityRegister::restore`], which maps the snapshot into the live aggregate and rechecks
/// every invariant, so an invalid register cannot be parsed into existence. Its `bindings`
/// carry [`StoredBindingRecord`], the only rehydration path for the unforgeable
/// [`BindingKey`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegisterSnapshot {
    operator: OperatorPrincipal,
    handle_key: HandleDerivationKey,
    applications: BTreeMap<ApplicationId, TenantId>,
    persons: BTreeMap<SubjectId, PersonRecord>,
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

impl IdentityRegister {
    pub fn new(operator: OperatorPrincipal, handle_key: HandleDerivationKey) -> Self {
        Self {
            operator,
            handle_key,
            applications: BTreeMap::new(),
            persons: BTreeMap::new(),
            memberships: BTreeMap::new(),
            pair_reservations: BTreeMap::new(),
            bindings: BTreeMap::new(),
            key_reservations: BTreeMap::new(),
            issued_handles: BTreeSet::new(),
            merges: BTreeMap::new(),
            splits: BTreeSet::new(),
            next_membership_ordinal: 1,
            next_binding_ordinal: 1,
            next_sequence: 1,
            events: Vec::new(),
        }
    }

    /// Rehydrate a register a store adapter previously journalled with `serde_json`.
    ///
    /// Deserialization is not trusted: the snapshot is mapped into the live aggregate and then
    /// every invariant is rechecked by [`Self::validate_invariants`]. A snapshot that carries a
    /// dangling reservation, a counter behind the state it must sit ahead of, a forged handle
    /// set, or an ordinal at its ceiling is refused rather than installed. This is the only
    /// path back into an [`IdentityRegister`] from bytes.
    pub fn restore(serialized: &[u8]) -> Result<Self, IdentityError> {
        let snapshot: RegisterSnapshot = serde_json::from_slice(serialized).map_err(|error| {
            IdentityError::RecordSerialization {
                reason: error.to_string(),
            }
        })?;
        let register = Self {
            operator: snapshot.operator,
            handle_key: snapshot.handle_key,
            applications: snapshot.applications,
            persons: snapshot.persons,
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
        };
        register.validate_invariants()?;
        Ok(register)
    }

    /// Recheck every structural invariant a live register maintains. Called by [`Self::restore`]
    /// so that no rehydrated snapshot can smuggle in state the command methods would never
    /// produce.
    fn validate_invariants(&self) -> Result<(), IdentityError> {
        let refuse = |detail: String| Err(IdentityError::RestoreInvariantViolated { detail });

        // Ordinal counters must sit strictly ahead of every value they have handed out, and
        // below their ceiling, so the next allocation can neither reuse an identifier nor
        // overflow. `u64::MAX` is refused outright: a counter parked there would panic or wrap
        // on the next `checked_add`-guarded allocation's predecessor state.
        for (name, counter) in [
            ("membership", self.next_membership_ordinal),
            ("binding", self.next_binding_ordinal),
            ("sequence", self.next_sequence),
        ] {
            if counter == u64::MAX {
                return refuse(format!(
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
                return refuse(format!(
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
                return refuse(format!(
                    "binding {} has ordinal {ordinal} at or beyond next_binding_ordinal {}",
                    binding.binding_id, self.next_binding_ordinal
                ));
            }
        }
        for event in &self.events {
            if event.sequence >= self.next_sequence {
                return refuse(format!(
                    "event sequence {} is at or beyond next_sequence {}",
                    event.sequence, self.next_sequence
                ));
            }
        }

        // Every pair reservation must point at an existing, pair-reserving membership whose own
        // (subject, application) hashes back to the reservation key, and no two reservations may
        // name the same membership. This rejects a snapshot that installs a duplicate or
        // mislabelled reservation the command methods could never create.
        let mut reserved_memberships: BTreeSet<&MembershipId> = BTreeSet::new();
        for (key, membership_id) in &self.pair_reservations {
            let membership = self.memberships.get(membership_id).ok_or_else(|| {
                IdentityError::RestoreInvariantViolated {
                    detail: format!(
                        "pair reservation {key} names unknown membership {membership_id}"
                    ),
                }
            })?;
            if !membership.state.is_pair_reserving() {
                return refuse(format!(
                    "pair reservation {key} names {membership_id}, which is {} and holds no reservation",
                    membership.state.as_token()
                ));
            }
            if &pair_key(&membership.subject, &membership.application) != key {
                return refuse(format!(
                    "pair reservation {key} does not match membership {membership_id}'s own pair"
                ));
            }
            if !reserved_memberships.insert(membership_id) {
                return refuse(format!(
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
                return refuse(format!(
                    "pair-reserving membership {} holds no matching pair reservation",
                    membership.membership_id
                ));
            }
        }

        // Every key reservation must point at an existing binding that still holds a reservation
        // and whose canonical key hashes back to the reservation key; and every reservation-
        // holding binding must be the one recorded for its key.
        let mut reserved_bindings: BTreeSet<&BindingId> = BTreeSet::new();
        for (key, binding_id) in &self.key_reservations {
            let binding = self.bindings.get(binding_id).ok_or_else(|| {
                IdentityError::RestoreInvariantViolated {
                    detail: format!("key reservation {key} names unknown binding {binding_id}"),
                }
            })?;
            if !binding.state.holds_reservation() {
                return refuse(format!(
                    "key reservation {key} names {binding_id}, which is {} and holds no reservation",
                    binding.state.as_token()
                ));
            }
            if &binding.key.canonical() != key {
                return refuse(format!(
                    "key reservation {key} does not match binding {binding_id}'s canonical key"
                ));
            }
            if !reserved_bindings.insert(binding_id) {
                return refuse(format!(
                    "binding {binding_id} holds more than one key reservation"
                ));
            }
        }
        for binding in self.bindings.values() {
            if binding.state.holds_reservation() {
                if !self.memberships.contains_key(&binding.membership_id) {
                    return refuse(format!(
                        "binding {} names unknown membership {}",
                        binding.binding_id, binding.membership_id
                    ));
                }
                if self.key_reservations.get(&binding.key.canonical()) != Some(&binding.binding_id)
                {
                    return refuse(format!(
                        "reservation-holding binding {} is not the recorded holder of its key",
                        binding.binding_id
                    ));
                }
            }
        }

        // Every membership names a known person, and its derived handle is recorded as issued,
        // so no snapshot can present a membership whose non-reassignment record is missing.
        for membership in self.memberships.values() {
            if !self.persons.contains_key(&membership.subject) {
                return refuse(format!(
                    "membership {} names unknown subject {}",
                    membership.membership_id, membership.subject
                ));
            }
            if !self.issued_handles.contains(&membership.handle) {
                return refuse(format!(
                    "membership {}'s handle is not in the issued-handle set",
                    membership.membership_id
                ));
            }
        }

        Ok(())
    }

    pub fn operator(&self) -> &OperatorPrincipal {
        &self.operator
    }

    /// The deterministic, gapless event log. A store adapter journals this; nothing else in
    /// the crate reads it.
    pub fn events(&self) -> &[IdentityEvent] {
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
        actor: &IdentityActor,
        application: ApplicationId,
        tenant: TenantId,
    ) -> Result<(), IdentityError> {
        require_role(
            actor,
            &[IdentityActorRole::TenantAdministrator],
            "register-application",
        )?;
        if let Some(existing) = self.applications.get(&application) {
            if existing != &tenant {
                return Err(IdentityError::ApplicationTenantImmutable {
                    application: application.to_string(),
                    owning_tenant: existing.to_string(),
                    attempted_tenant: tenant.to_string(),
                });
            }
            return Ok(());
        }
        self.applications
            .insert(application.clone(), tenant.clone());
        self.append(
            actor,
            IdentityEventKind::ApplicationRegistered,
            EventRefs {
                application: Some(application),
                tenant: Some(tenant),
                ..EventRefs::default()
            },
            "registry-fact-consumed",
            DependencyFence::NONE,
        );
        Ok(())
    }

    fn owning_tenant(&self, application: &ApplicationId) -> Result<TenantId, IdentityError> {
        self.applications.get(application).cloned().ok_or_else(|| {
            IdentityError::ApplicationNotRegistered {
                application: application.to_string(),
            }
        })
    }

    // -----------------------------------------------------------------------------------
    // Portable influence
    // -----------------------------------------------------------------------------------

    /// The fail-closed portable-influence query the trust side calls.
    ///
    /// An unknown subject refuses with its own reason class rather than falling through to a
    /// generic lookup error, so a caller can never read absence as eligibility.
    pub fn influence_eligibility(
        &self,
        subject: &SubjectId,
    ) -> Result<PortableInfluenceEligibility, IdentityError> {
        match self.persons.get(subject) {
            None => Err(IdentityError::InfluenceIneligible {
                subject: subject.to_string(),
                reason_class: REASON_INFLUENCE_SUBJECT_UNKNOWN,
            }),
            Some(person) => person.influence_eligibility(),
        }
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

    // -----------------------------------------------------------------------------------
    // Create-or-bind
    // -----------------------------------------------------------------------------------

    /// The one create-or-bind ceremony. OAuth and direct signup both enter here and exactly
    /// one branch is recorded.
    pub fn create_or_bind(
        &mut self,
        request: CreateOrBindRequest,
    ) -> Result<CeremonyRecord, IdentityError> {
        require_role(
            &request.actor,
            &[IdentityActorRole::SubjectController],
            "create-or-bind",
        )?;
        request
            .authenticated
            .require_application(&request.application)?;
        let tenant = self.owning_tenant(&request.application)?;

        match request.branch.clone() {
            CeremonyBranch::RejectOrDefer { reason_class } => {
                self.append(
                    &request.actor,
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
                );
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
            CeremonyBranch::BindExistingPerson { subject } => {
                self.bind_existing_person(&request, &tenant, subject)
            }
            CeremonyBranch::CreateProvisionalPerson {
                subject,
                participation_epoch,
            } => self.create_person_branch(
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
                &request,
                &tenant,
                subject,
                participation_epoch,
                Some((case, decision)),
                BRANCH_QUARANTINE_POSSIBLE_DUPLICATE,
            ),
        }
    }

    fn bind_existing_person(
        &mut self,
        request: &CreateOrBindRequest,
        tenant: &TenantId,
        subject: SubjectId,
    ) -> Result<CeremonyRecord, IdentityError> {
        let person = self
            .persons
            .get(&subject)
            .ok_or_else(|| IdentityError::UnknownSubject {
                subject: subject.to_string(),
            })?
            .clone();
        if !person.control.is_current() {
            return Err(IdentityError::ControlNotCurrent {
                subject: subject.to_string(),
                control: person.control.as_token(),
                action: "bind an application membership",
            });
        }
        if matches!(
            person.disposition,
            PersonDisposition::Superseded { .. }
                | PersonDisposition::Refused
                | PersonDisposition::Retired
        ) {
            return Err(IdentityError::ControlNotCurrent {
                subject: subject.to_string(),
                control: person.disposition.as_token(),
                action: "bind an application membership",
            });
        }

        // Create is disjoint: an existing pair-reserving membership is reported, and the
        // presented key is linked if it is free. Nothing is reactivated.
        if let Some(existing) = self
            .pair_reservations
            .get(&pair_key(&subject, &request.application))
            .cloned()
        {
            let binding = if self
                .key_reservations
                .contains_key(&request.authenticated.key().canonical())
            {
                let holder = self
                    .key_reservations
                    .get(&request.authenticated.key().canonical())
                    .and_then(|id| self.bindings.get(id))
                    .map(|binding| binding.membership_id.clone());
                if holder.as_ref() != Some(&existing) {
                    return Err(IdentityError::BindingKeyReserved {
                        key: request.authenticated.key().canonical(),
                    });
                }
                None
            } else {
                Some(self.attach_binding(
                    &request.actor,
                    &existing,
                    request.authenticated.key().clone(),
                    request.authenticated.proof_class(),
                    BindingCause::Link,
                    BindingState::Active,
                )?)
            };
            let outcome = self.outcome_for(&existing);
            self.append(
                &request.actor,
                IdentityEventKind::CeremonyBranchRecorded {
                    branch: BRANCH_BIND_EXISTING_PERSON.to_owned(),
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    application: Some(request.application.clone()),
                    tenant: Some(tenant.clone()),
                    membership: Some(existing.clone()),
                    binding: binding.clone(),
                    proof_class: Some(request.authenticated.proof_class()),
                    ..EventRefs::default()
                },
                "pair-reservation-already-held",
                DependencyFence::NONE,
            );
            return Ok(CeremonyRecord {
                branch: BRANCH_BIND_EXISTING_PERSON.to_owned(),
                outcome,
                subject: Some(subject),
                membership: Some(existing),
                binding,
                recorded_uncertainty: person.uncertainty(),
                reason_class: Some("pair-reservation-already-held".to_owned()),
            });
        }

        let binding_state = if person.uncertainty().is_some() {
            BindingState::Quarantined
        } else {
            BindingState::Active
        };
        let membership = self.join_application(
            &request.actor,
            &subject,
            &request.application,
            request.route,
        )?;
        let binding = self.attach_binding(
            &request.actor,
            &membership,
            request.authenticated.key().clone(),
            request.authenticated.proof_class(),
            binding_cause(request.route),
            binding_state,
        )?;
        let outcome = self.outcome_for(&membership);
        self.append(
            &request.actor,
            IdentityEventKind::CeremonyBranchRecorded {
                branch: BRANCH_BIND_EXISTING_PERSON.to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                application: Some(request.application.clone()),
                tenant: Some(tenant.clone()),
                membership: Some(membership.clone()),
                binding: Some(binding.clone()),
                proof_class: Some(request.authenticated.proof_class()),
                ..EventRefs::default()
            },
            "controller-proved-existing-person",
            DependencyFence::NONE,
        );
        Ok(CeremonyRecord {
            branch: BRANCH_BIND_EXISTING_PERSON.to_owned(),
            outcome,
            subject: Some(subject),
            membership: Some(membership),
            binding: Some(binding),
            recorded_uncertainty: person.uncertainty(),
            reason_class: None,
        })
    }

    fn create_person_branch(
        &mut self,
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
            restored_by_split: None,
        };
        let uncertainty = person.uncertainty();
        self.persons.insert(subject.clone(), person);
        self.append(
            &request.actor,
            IdentityEventKind::PersonCreated,
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(1),
                proof_class: Some(request.authenticated.proof_class()),
                ..EventRefs::default()
            },
            "provisional-person-created",
            DependencyFence::NONE,
        );
        if let Some((case, decision)) = &risk {
            self.append(
                &request.actor,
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
            );
        }
        let membership = self.open_membership(
            &request.actor,
            &subject,
            &request.application,
            tenant,
            &participation_epoch,
            MembershipState::Provisional,
            request.route,
        )?;
        let binding = self.attach_binding(
            &request.actor,
            &membership,
            request.authenticated.key().clone(),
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
            &request.actor,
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
        );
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
        actor: &IdentityActor,
        subject: &SubjectId,
        application: &ApplicationId,
        route: CreationRoute,
    ) -> Result<MembershipId, IdentityError> {
        require_role(
            actor,
            &[IdentityActorRole::SubjectController],
            "join-application",
        )?;
        let tenant = self.owning_tenant(application)?;
        let person =
            self.persons
                .get(subject)
                .cloned()
                .ok_or_else(|| IdentityError::UnknownSubject {
                    subject: subject.to_string(),
                })?;
        if !person.control.is_current() {
            return Err(IdentityError::ControlNotCurrent {
                subject: subject.to_string(),
                control: person.control.as_token(),
                action: "join an application",
            });
        }
        if matches!(
            person.disposition,
            PersonDisposition::Superseded { .. }
                | PersonDisposition::Refused
                | PersonDisposition::Retired
        ) {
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
        self.open_membership(
            actor,
            subject,
            application,
            &tenant,
            &person.participation.epoch,
            state,
            route,
        )
    }

    // -----------------------------------------------------------------------------------
    // Person lifecycle
    // -----------------------------------------------------------------------------------

    /// Activate the person's one proposed participation epoch after its decision manifest is
    /// complete. No membership becomes active before this.
    pub fn activate_participation_epoch(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        require_role(
            actor,
            &[IdentityActorRole::ConstitutionalPolicyAuthority],
            "activate-participation-epoch",
        )?;
        let person = self.person_mut(subject)?;
        let before = person.participation.status;
        if before != ParticipationEpochStatus::Proposed {
            return Err(IdentityError::ParticipationEpochNotActive {
                epoch: person.participation.epoch.to_string(),
                status: before.as_token(),
            });
        }
        person.participation.status = ParticipationEpochStatus::Active;
        person.person_epoch += 1;
        let person_epoch = person.person_epoch;
        self.append(
            actor,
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
        );
        Ok(())
    }

    /// Adjudicate a provisional root as this human's canonical record, after the declared
    /// duplicate review. It is never automatic and never a side effect of activity.
    pub fn canonicalize_person(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        require_role(
            actor,
            &[IdentityActorRole::IdentityAdjudicator],
            "canonicalize-person",
        )?;
        let person = self.person_mut(subject)?;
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
        person.disposition = PersonDisposition::Canonical;
        person.person_epoch += 1;
        let person_epoch = person.person_epoch;
        self.append(
            actor,
            IdentityEventKind::PersonDispositionChanged {
                before: "provisional".to_owned(),
                after: "canonical".to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "duplicate-review-complete",
            DependencyFence::NONE,
        );
        Ok(())
    }

    /// Open a suspected-duplicate or contested case against a person. The membership is not
    /// silently downgraded here: the adjudicator applies the exact risk decision through
    /// [`Self::transition_membership`].
    pub fn open_resolution_case(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
        case: ResolutionCaseId,
        decision: DuplicateRiskDecision,
    ) -> Result<(), IdentityError> {
        require_role(
            actor,
            &[IdentityActorRole::IdentityAdjudicator],
            "open-resolution-case",
        )?;
        let person = self.person_mut(subject)?;
        if let Some(open) = person.resolution.case() {
            return Err(IdentityError::ResolutionCaseOpen {
                case: open.to_string(),
                subject: subject.to_string(),
            });
        }
        person.resolution = match decision {
            DuplicateRiskDecision::SuspectedDuplicate => {
                ResolutionState::SuspectedDuplicate { case: case.clone() }
            }
            DuplicateRiskDecision::Contested => ResolutionState::Contested { case: case.clone() },
        };
        person.person_epoch += 1;
        let person_epoch = person.person_epoch;
        let state = person.resolution.as_token();
        self.append(
            actor,
            IdentityEventKind::ResolutionCaseOpened {
                case,
                state: state.to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "identity-resolution-case-opened",
            DependencyFence::EXHAUSTIVE,
        );
        Ok(())
    }

    /// Close the person's open case. The person returns to `settled`; portable influence
    /// becomes available again only if every other predicate also passes.
    pub fn close_resolution_case(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
        case: &ResolutionCaseId,
    ) -> Result<(), IdentityError> {
        require_role(
            actor,
            &[IdentityActorRole::IdentityAdjudicator],
            "close-resolution-case",
        )?;
        let person = self.person_mut(subject)?;
        if person.resolution.case() != Some(case) {
            return Err(IdentityError::ResolutionCaseAbsent {
                case: case.to_string(),
                subject: subject.to_string(),
            });
        }
        let state = person.resolution.as_token();
        person.resolution = ResolutionState::Settled;
        person.person_epoch += 1;
        let person_epoch = person.person_epoch;
        self.append(
            actor,
            IdentityEventKind::ResolutionCaseClosed {
                case: case.clone(),
                state: state.to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "identity-resolution-case-closed",
            DependencyFence::EXHAUSTIVE,
        );
        Ok(())
    }

    /// Record a compromise of person control: control moves to `compromised`, every
    /// pair-reserving membership is suspended, and every live binding is quarantined under
    /// the exhaustive dependency fence.
    pub fn record_compromise(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        require_role(
            actor,
            &[
                IdentityActorRole::IdentityAdjudicator,
                IdentityActorRole::ConstitutionalPolicyAuthority,
            ],
            "record-compromise",
        )?;
        let person = self.person_mut(subject)?;
        let before = person.control;
        person.control = ControlState::Compromised;
        person.person_epoch += 1;
        let person_epoch = person.person_epoch;
        self.append(
            actor,
            IdentityEventKind::PersonControlChanged {
                before: before.as_token().to_owned(),
                after: "compromised".to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            reason_class,
            DependencyFence::EXHAUSTIVE,
        );
        self.fence_subject(actor, subject, reason_class, true)
    }

    /// Begin a recovery ceremony. Control is held, not restored; nothing reactivates here.
    pub fn begin_recovery(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        require_role(
            actor,
            &[IdentityActorRole::SubjectController],
            "begin-recovery",
        )?;
        let person = self.person_mut(subject)?;
        let before = person.control;
        person.control = ControlState::RecoveryHeld;
        person.person_epoch += 1;
        let person_epoch = person.person_epoch;
        self.append(
            actor,
            IdentityEventKind::PersonControlChanged {
                before: before.as_token().to_owned(),
                after: "recovery-held".to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "recovery-started",
            DependencyFence::EXHAUSTIVE,
        );
        Ok(())
    }

    /// Complete recovery: bounded control is restored through new binding epochs.
    ///
    /// It creates no second person, revives no terminal membership, and reactivates nothing.
    /// A suspended membership stays suspended until a separately authorized reactivation.
    pub fn complete_recovery(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        require_role(
            actor,
            &[IdentityActorRole::IdentityAdjudicator],
            "complete-recovery",
        )?;
        let person = self.person_mut(subject)?;
        if person.control != ControlState::RecoveryHeld {
            return Err(IdentityError::ControlNotCurrent {
                subject: subject.to_string(),
                control: person.control.as_token(),
                action: "complete recovery",
            });
        }
        person.control = ControlState::Controlled;
        person.person_epoch += 1;
        let person_epoch = person.person_epoch;
        self.append(
            actor,
            IdentityEventKind::PersonControlChanged {
                before: "recovery-held".to_owned(),
                after: "controlled".to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "recovery-completed",
            DependencyFence::EXHAUSTIVE,
        );
        // New binding epochs on every live relation: old authenticator state is not current.
        // Each mutation appends its own membership event so the log can reconstruct the binding
        // epoch of every relation rather than inferring it from the person-control change.
        let live: Vec<MembershipId> = self
            .memberships
            .values()
            .filter(|membership| {
                &membership.subject == subject && membership.state.is_pair_reserving()
            })
            .map(|membership| membership.membership_id.clone())
            .collect();
        for membership_id in live {
            let Some(membership) = self.memberships.get_mut(&membership_id) else {
                continue;
            };
            membership.binding_epoch += 1;
            let state = membership.state;
            let binding_epoch = membership.binding_epoch;
            let membership_epoch = membership.membership_epoch;
            let application = membership.application.clone();
            let tenant = membership.tenant.clone();
            self.append(
                actor,
                IdentityEventKind::MembershipBindingEpochFenced {
                    state: state.as_token().to_owned(),
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    application: Some(application),
                    tenant: Some(tenant),
                    membership: Some(membership_id.clone()),
                    membership_epoch: Some(membership_epoch),
                    binding_epoch: Some(binding_epoch),
                    person_epoch: Some(person_epoch),
                    ..EventRefs::default()
                },
                "recovery-binding-epoch-fenced",
                DependencyFence::BINDING_ONLY,
            );
        }
        Ok(())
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
        actor: &IdentityActor,
        membership_id: &MembershipId,
        transition: MembershipTransition,
        reason_class: &str,
    ) -> Result<MembershipState, IdentityError> {
        require_role(
            actor,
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
        let after = next_membership_state(membership.state, transition).ok_or({
            IdentityError::InvalidMembershipTransition {
                membership: membership_id.to_string(),
                from: membership.state.as_token(),
                transition: transition.as_token(),
            }
        })?;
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
        let membership_mut = self.memberships.get_mut(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        membership_mut.state = after;
        membership_mut.membership_epoch += 1;
        let membership_epoch = membership_mut.membership_epoch;
        let binding_epoch = membership_mut.binding_epoch;
        if after.is_terminal() {
            self.pair_reservations
                .remove(&pair_key(&membership.subject, &membership.application));
        }
        self.append(
            actor,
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
        );
        Ok(after)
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

    /// Commit an authorized terminal departure: `-> leaving`, then every binding is revoked
    /// and every dependency fenced. The person and its memberships in other applications are
    /// untouched.
    pub fn leave_application(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
        application: &ApplicationId,
    ) -> Result<MembershipId, IdentityError> {
        let membership_id = self
            .pair_reservations
            .get(&pair_key(subject, application))
            .cloned()
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: pair_key(subject, application),
            })?;
        self.transition_membership(
            actor,
            &membership_id,
            MembershipTransition::Leave,
            "authorized-departure",
        )?;
        for binding_id in self.live_bindings_of(&membership_id) {
            self.transition_binding(
                actor,
                &binding_id,
                BindingTransition::Revoke,
                "departure-fence",
            )?;
        }
        Ok(membership_id)
    }

    /// Close a fenced departure as `terminated`. The ID and handle remain historical and can
    /// never become current again.
    pub fn close_departure(
        &mut self,
        actor: &IdentityActor,
        membership_id: &MembershipId,
    ) -> Result<(), IdentityError> {
        self.transition_membership(
            actor,
            membership_id,
            MembershipTransition::CloseTermination,
            "departure-closed",
        )?;
        Ok(())
    }

    // -----------------------------------------------------------------------------------
    // Bindings
    // -----------------------------------------------------------------------------------

    /// Add a binding to an existing pair-reserving membership under fresh exact proof.
    pub fn link_binding(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
        application: &ApplicationId,
        authenticated: &AuthenticatedPrincipal,
    ) -> Result<BindingId, IdentityError> {
        require_role(actor, &[IdentityActorRole::SubjectController], "link")?;
        authenticated.require_application(application)?;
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
        let membership_id = self
            .pair_reservations
            .get(&pair_key(subject, application))
            .cloned()
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: pair_key(subject, application),
            })?;
        self.attach_binding(
            actor,
            &membership_id,
            authenticated.key().clone(),
            authenticated.proof_class(),
            BindingCause::Link,
            BindingState::Active,
        )
    }

    /// Unlink one principal: the binding is revoked, its reservation released, and every
    /// session and OAuth artifact resolved through it is fenced. The membership and the
    /// person remain unless separately transitioned.
    pub fn unlink_binding(
        &mut self,
        actor: &IdentityActor,
        binding_id: &BindingId,
    ) -> Result<(), IdentityError> {
        require_role(actor, &[IdentityActorRole::SubjectController], "unlink")?;
        self.transition_binding(actor, binding_id, BindingTransition::Revoke, "unlinked")
    }

    /// Apply one named binding transition. Terminal binding state is never undone.
    pub fn transition_binding(
        &mut self,
        actor: &IdentityActor,
        binding_id: &BindingId,
        transition: BindingTransition,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        require_role(
            actor,
            required_binding_roles(transition),
            transition.as_token(),
        )?;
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
        binding_mut.binding_revision += 1;
        let membership_mut = self
            .memberships
            .get_mut(&binding.membership_id)
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: binding.membership_id.to_string(),
            })?;
        membership_mut.binding_epoch += 1;
        let binding_epoch = membership_mut.binding_epoch;
        if let Some(binding_mut) = self.bindings.get_mut(binding_id) {
            binding_mut.binding_epoch = binding_epoch;
        }
        self.append(
            actor,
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
        );
        Ok(())
    }

    // -----------------------------------------------------------------------------------
    // Merge and erroneous-merge split
    // -----------------------------------------------------------------------------------

    /// Merge two canonical records adjudicated to be one actual human.
    ///
    /// A merge is a case disposition: the duplicate must have an open resolution case with
    /// exactly this identifier. Nothing is bulk copied — each membership and binding moves
    /// through an individually authorized, conflict-checked transition, and the complete
    /// before/after manifest is retained as a [`MergeRecord`] so the merge is repairable.
    pub fn merge_persons(
        &mut self,
        actor: &IdentityActor,
        authorization: MergeAuthorization,
    ) -> Result<MergeRecord, IdentityError> {
        // All-or-nothing. The merge threads many individually authorized transitions together;
        // any one of them may legitimately refuse (an illegal binding transition, a rebind key
        // conflict). Applying to a working clone and committing only on full success guarantees
        // that a refusal partway through mutates nothing, rather than leaving a membership
        // superseded and its pair reservation dropped with no MergeRecord to repair from.
        let mut working = self.clone();
        let record = working.apply_merge(actor, authorization)?;
        *self = working;
        Ok(record)
    }

    fn apply_merge(
        &mut self,
        actor: &IdentityActor,
        authorization: MergeAuthorization,
    ) -> Result<MergeRecord, IdentityError> {
        require_role(actor, &[IdentityActorRole::IdentityAdjudicator], "merge")?;
        let MergeAuthorization {
            case,
            continuing,
            duplicate,
            rebind,
        } = authorization;
        if self.merges.contains_key(&case) {
            return Err(IdentityError::MergeCaseRefused {
                case: case.to_string(),
                detail: "has already been applied".to_owned(),
            });
        }
        if continuing == duplicate {
            return Err(IdentityError::MergeCaseRefused {
                case: case.to_string(),
                detail: "names one subject as both continuing and duplicate".to_owned(),
            });
        }
        let continuing_person = self.persons.get(&continuing).cloned().ok_or_else(|| {
            IdentityError::UnknownSubject {
                subject: continuing.to_string(),
            }
        })?;
        let duplicate_person =
            self.persons
                .get(&duplicate)
                .cloned()
                .ok_or_else(|| IdentityError::UnknownSubject {
                    subject: duplicate.to_string(),
                })?;
        if duplicate_person.resolution.case() != Some(&case) {
            return Err(IdentityError::MergeCaseRefused {
                case: case.to_string(),
                detail: "is not the duplicate's open identity-resolution case".to_owned(),
            });
        }

        let duplicate_memberships: Vec<MembershipRecord> = self
            .memberships
            .values()
            .filter(|membership| {
                membership.subject == duplicate && membership.state.is_pair_reserving()
            })
            .cloned()
            .collect();
        if duplicate_memberships
            .iter()
            .any(|membership| membership.state == MembershipState::Leaving)
        {
            return Err(IdentityError::MergeCaseRefused {
                case: case.to_string(),
                detail: "cannot run while a source membership is leaving; it must finish as terminated first"
                    .to_owned(),
            });
        }

        let mut memberships = Vec::new();
        let mut bindings = Vec::new();
        for source in duplicate_memberships {
            let existing = self
                .pair_reservations
                .get(&pair_key(&continuing, &source.application))
                .cloned();
            if let Some(existing_id) = existing.clone()
                && self
                    .memberships
                    .get(&existing_id)
                    .is_some_and(|membership| membership.state == MembershipState::Leaving)
            {
                return Err(IdentityError::MergeCaseRefused {
                    case: case.to_string(),
                    detail:
                        "the continuing pair reservation is leaving and must finish as terminated first"
                            .to_owned(),
                });
            }
            let source_bindings = self.live_bindings_of(&source.membership_id);
            self.transition_membership(
                actor,
                &source.membership_id,
                MembershipTransition::Supersede,
                "merged-into-continuing-person",
            )?;
            let (outcome, target) = match existing {
                Some(existing_id) => {
                    // The continuing relation stays current with advanced epochs. Nothing is
                    // copied into it.
                    let advanced =
                        self.advance_epochs(actor, &existing_id, "merge-advanced-epochs")?;
                    memberships.push(MergedMembership {
                        origin_subject: continuing.clone(),
                        origin_membership: existing_id.clone(),
                        origin_state: advanced,
                        application: source.application.clone(),
                        outcome: MergeMembershipOutcome::RemainedCurrent,
                    });
                    (
                        MergeMembershipOutcome::SupersededIntoExisting {
                            continuing_membership: existing_id.clone(),
                        },
                        existing_id,
                    )
                }
                None => {
                    let successor = self.open_membership(
                        actor,
                        &continuing,
                        &source.application,
                        &source.tenant,
                        &continuing_person.participation.epoch,
                        MembershipState::Provisional,
                        CreationRoute::GovernedMigration,
                    )?;
                    if let Some(record) = self.memberships.get_mut(&successor) {
                        record.predecessor = Some(source.membership_id.clone());
                    }
                    if let Some(record) = self.memberships.get_mut(&source.membership_id) {
                        record.successor = Some(successor.clone());
                    }
                    (
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership: successor.clone(),
                        },
                        successor,
                    )
                }
            };
            memberships.push(MergedMembership {
                origin_subject: duplicate.clone(),
                origin_membership: source.membership_id.clone(),
                origin_state: source.state,
                application: source.application.clone(),
                outcome,
            });
            for binding_id in source_bindings {
                let record = self.bindings.get(&binding_id).cloned().ok_or_else(|| {
                    IdentityError::UnknownBinding {
                        binding: binding_id.to_string(),
                    }
                })?;
                if rebind.contains(&binding_id) {
                    self.transition_binding(
                        actor,
                        &binding_id,
                        BindingTransition::Transfer,
                        "merge-rebind-source",
                    )?;
                    let new_binding = self.attach_binding(
                        actor,
                        &target,
                        record.key.clone(),
                        record.proof_class,
                        BindingCause::MergeRebind,
                        BindingState::Active,
                    )?;
                    if let Some(new_record) = self.bindings.get_mut(&new_binding) {
                        new_record.predecessor = Some(binding_id.clone());
                    }
                    if let Some(old_record) = self.bindings.get_mut(&binding_id) {
                        old_record.successor = Some(new_binding.clone());
                    }
                    bindings.push(MergedBinding {
                        origin_subject: duplicate.clone(),
                        origin_membership: source.membership_id.clone(),
                        origin_binding: binding_id,
                        outcome: MergeBindingOutcome::Rebound { new_binding },
                    });
                } else {
                    // An unrebound binding ends quarantined, keeping its reservation. A binding
                    // that is already quarantined is left as it is: re-issuing the Quarantine
                    // edge would be an illegal transition, and before this was corrected an
                    // already-quarantined source binding aborted the whole merge midway.
                    if record.state == BindingState::Active {
                        self.transition_binding(
                            actor,
                            &binding_id,
                            BindingTransition::Quarantine,
                            "merge-unresolved-binding",
                        )?;
                    }
                    bindings.push(MergedBinding {
                        origin_subject: duplicate.clone(),
                        origin_membership: source.membership_id.clone(),
                        origin_binding: binding_id,
                        outcome: MergeBindingOutcome::Quarantined,
                    });
                }
            }
        }

        if let Some(person) = self.persons.get_mut(&duplicate) {
            person.disposition = PersonDisposition::Superseded {
                continuing: continuing.clone(),
            };
            person.control = ControlState::Uncontrolled;
            person.resolution = ResolutionState::Settled;
            person.person_epoch += 1;
        }
        if let Some(person) = self.persons.get_mut(&continuing) {
            person.person_epoch += 1;
            if person.resolution.case() == Some(&case) {
                person.resolution = ResolutionState::Settled;
            }
        }
        let record = MergeRecord {
            case: case.clone(),
            continuing: continuing.clone(),
            duplicate: duplicate.clone(),
            memberships,
            bindings,
            split_repaired_by: None,
        };
        self.merges.insert(case.clone(), record.clone());
        self.append(
            actor,
            IdentityEventKind::PersonsMerged { case },
            EventRefs {
                subject: Some(continuing),
                person_epoch: self.persons.get(&duplicate).map(|p| p.person_epoch),
                ..EventRefs::default()
            },
            "adjudicated-same-human",
            DependencyFence::EXHAUSTIVE,
        );
        Ok(record)
    }

    /// Repair an erroneous merge that joined two actual humans.
    ///
    /// Every relation the merge recorded must be individually assigned, and a relation may be
    /// assigned only to the human it is recorded as having come from: assigning it elsewhere
    /// refuses with [`IdentityError::ClaimLaunderingRefused`]. Ambiguous relations are
    /// suspended and their bindings quarantined until the proper claimant is established.
    /// Nothing favourable moves merely because it was present on the merged record: a
    /// restored person comes back uncontrolled and provisional in every application.
    pub fn split_merge(
        &mut self,
        actor: &IdentityActor,
        authorization: SplitAuthorization,
    ) -> Result<(), IdentityError> {
        // All-or-nothing, like the merge it repairs: apply on a working clone and commit only
        // on full success, so a refusal during the mutation phase mutates nothing.
        let mut working = self.clone();
        working.apply_split(actor, authorization)?;
        *self = working;
        Ok(())
    }

    fn apply_split(
        &mut self,
        actor: &IdentityActor,
        authorization: SplitAuthorization,
    ) -> Result<(), IdentityError> {
        require_role(actor, &[IdentityActorRole::IdentityAdjudicator], "split")?;
        let SplitAuthorization {
            case,
            merge_case,
            assignments,
        } = authorization;
        let merge = self.merges.get(&merge_case).cloned().ok_or_else(|| {
            IdentityError::MergeCaseRefused {
                case: merge_case.to_string(),
                detail: "was never applied, so it cannot be split".to_owned(),
            }
        })?;
        if merge.split_repaired_by.is_some() || self.splits.contains(&case) {
            return Err(IdentityError::MergeCaseRefused {
                case: merge_case.to_string(),
                detail: "has already been repaired".to_owned(),
            });
        }
        for merged in &merge.memberships {
            if !assignments.contains_key(&merged.origin_membership) {
                return Err(IdentityError::SplitAssignmentIncomplete {
                    membership: merged.origin_membership.to_string(),
                });
            }
        }
        for membership in assignments.keys() {
            if !merge
                .memberships
                .iter()
                .any(|merged| &merged.origin_membership == membership)
            {
                return Err(IdentityError::SplitAssignmentForeign {
                    membership: membership.to_string(),
                    case: merge_case.to_string(),
                });
            }
        }
        // Validate every assignment against the recorded origin BEFORE mutating anything, so
        // a laundering attempt cannot leave a half-applied repair behind.
        for merged in &merge.memberships {
            let assignment = assignments.get(&merged.origin_membership).ok_or({
                IdentityError::SplitAssignmentIncomplete {
                    membership: merged.origin_membership.to_string(),
                }
            })?;
            let named = match assignment {
                SplitAssignment::RemainsWith { subject }
                | SplitAssignment::AssignTo { subject } => Some(subject),
                SplitAssignment::Ambiguous => None,
            };
            if let Some(named) = named
                && named != &merged.origin_subject
            {
                return Err(IdentityError::ClaimLaunderingRefused {
                    membership: merged.origin_membership.to_string(),
                    origin_subject: merged.origin_subject.to_string(),
                    attempted_subject: named.to_string(),
                });
            }
            if matches!(assignment, SplitAssignment::RemainsWith { .. })
                && !matches!(merged.outcome, MergeMembershipOutcome::RemainedCurrent)
            {
                return Err(remains_with_superseded(
                    &merge_case,
                    &merged.origin_membership,
                ));
            }
        }

        for merged in merge.memberships.clone() {
            let assignment = assignments.get(&merged.origin_membership).ok_or({
                IdentityError::SplitAssignmentIncomplete {
                    membership: merged.origin_membership.to_string(),
                }
            })?;
            match (assignment, merged.outcome.clone()) {
                (SplitAssignment::RemainsWith { .. }, MergeMembershipOutcome::RemainedCurrent) => {
                    self.advance_epochs(actor, &merged.origin_membership, "split-advanced-epochs")?;
                }
                (SplitAssignment::AssignTo { subject }, outcome) => {
                    self.restore_person_for_split(actor, subject, &case)?;
                    let predecessor = match outcome {
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership,
                        } => {
                            self.transition_membership(
                                actor,
                                &successor_membership,
                                MembershipTransition::Supersede,
                                "erroneous-merge-repair",
                            )?;
                            successor_membership
                        }
                        _ => merged.origin_membership.clone(),
                    };
                    let epoch = self
                        .persons
                        .get(subject)
                        .map(|person| person.participation.epoch.clone())
                        .ok_or_else(|| IdentityError::UnknownSubject {
                            subject: subject.to_string(),
                        })?;
                    let tenant = self.owning_tenant(&merged.application)?;
                    let restored = self.open_membership(
                        actor,
                        subject,
                        &merged.application,
                        &tenant,
                        &epoch,
                        MembershipState::Provisional,
                        CreationRoute::GovernedMigration,
                    )?;
                    if let Some(record) = self.memberships.get_mut(&restored) {
                        record.predecessor = Some(predecessor);
                    }
                }
                (SplitAssignment::Ambiguous, outcome) => {
                    let ambiguous = match outcome {
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership,
                        } => successor_membership,
                        _ => merged.origin_membership.clone(),
                    };
                    if self.memberships.get(&ambiguous).is_some_and(|record| {
                        next_membership_state(record.state, MembershipTransition::Suspend).is_some()
                    }) {
                        self.transition_membership(
                            actor,
                            &ambiguous,
                            MembershipTransition::Suspend,
                            "split-ambiguous-relation",
                        )?;
                    }
                    for binding_id in self.live_bindings_of(&ambiguous) {
                        if self
                            .bindings
                            .get(&binding_id)
                            .is_some_and(|record| record.state == BindingState::Active)
                        {
                            self.transition_binding(
                                actor,
                                &binding_id,
                                BindingTransition::Quarantine,
                                "split-ambiguous-binding",
                            )?;
                        }
                    }
                }
                (SplitAssignment::RemainsWith { .. }, _) => {
                    // Refused during pre-validation; repeated here so no path can reach a
                    // silent no-op if the pre-validation is ever narrowed.
                    return Err(remains_with_superseded(
                        &merge_case,
                        &merged.origin_membership,
                    ));
                }
            }
        }

        // Repair every binding the merge touched so no key reservation is orphaned under a
        // superseded relation.
        for merged_binding in merge.bindings.clone() {
            match merged_binding.outcome {
                // A rebound binding carried login authority to the wrong human. It is revoked,
                // not moved back: the proper claimant must prove the key again.
                MergeBindingOutcome::Rebound { new_binding } => {
                    if self
                        .bindings
                        .get(&new_binding)
                        .is_some_and(|record| !record.state.is_terminal())
                    {
                        self.transition_binding(
                            actor,
                            &new_binding,
                            BindingTransition::Revoke,
                            "split-revoked-rebound-binding",
                        )?;
                    }
                }
                // A binding the merge quarantined still holds its uniqueness reservation under
                // the now-superseded source relation. Where the split definitively reattributes
                // that relation (RemainsWith or AssignTo), the reservation must be released so
                // the restored human can prove the key again; leaving it reserved would fail a
                // legitimate relink with BindingKeyReserved. An Ambiguous relation stays
                // quarantined until its claimant is established.
                MergeBindingOutcome::Quarantined => {
                    let definitively_reattributed = matches!(
                        assignments.get(&merged_binding.origin_membership),
                        Some(
                            SplitAssignment::RemainsWith { .. } | SplitAssignment::AssignTo { .. }
                        )
                    );
                    if definitively_reattributed
                        && self
                            .bindings
                            .get(&merged_binding.origin_binding)
                            .is_some_and(|record| record.state == BindingState::Quarantined)
                    {
                        self.transition_binding(
                            actor,
                            &merged_binding.origin_binding,
                            BindingTransition::Revoke,
                            "split-released-quarantined-binding",
                        )?;
                    }
                }
            }
        }

        if let Some(record) = self.merges.get_mut(&merge_case) {
            record.split_repaired_by = Some(case.clone());
        }
        self.splits.insert(case.clone());
        self.append(
            actor,
            IdentityEventKind::ErroneousMergeSplit { case },
            EventRefs {
                subject: Some(merge.continuing.clone()),
                ..EventRefs::default()
            },
            "erroneous-merge-repaired",
            DependencyFence::EXHAUSTIVE,
        );
        Ok(())
    }

    fn restore_person_for_split(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
        case: &ResolutionCaseId,
    ) -> Result<(), IdentityError> {
        let person = self.person_mut(subject)?;
        if person.restored_by_split.as_ref() == Some(case) {
            return Ok(());
        }
        let before = person.disposition.as_token();
        person.disposition = PersonDisposition::Canonical;
        // A restored human needs a fresh controller and recovery grant: nothing about control
        // is inherited from the merged record.
        person.control = ControlState::Uncontrolled;
        person.restored_by_split = Some(case.clone());
        person.person_epoch += 1;
        let person_epoch = person.person_epoch;
        self.append(
            actor,
            IdentityEventKind::PersonDispositionChanged {
                before: before.to_owned(),
                after: "canonical".to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "restored-by-erroneous-merge-split",
            DependencyFence::EXHAUSTIVE,
        );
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
        let current = self.owning_tenant(&membership.application)?;
        if current != membership.tenant {
            return Err(IdentityError::ApplicationTenantImmutable {
                application: membership.application.to_string(),
                owning_tenant: current.to_string(),
                attempted_tenant: membership.tenant.to_string(),
            });
        }
        Ok(())
    }

    /// Advance a membership's epochs without changing its state, and journal the exhaustive
    /// fence that follows. A relation that legitimately stays current after a merge or repair
    /// still invalidates everything derived from it.
    fn advance_epochs(
        &mut self,
        actor: &IdentityActor,
        membership_id: &MembershipId,
        reason_class: &str,
    ) -> Result<MembershipState, IdentityError> {
        let record = self.memberships.get_mut(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        record.membership_epoch += 1;
        record.binding_epoch += 1;
        let state = record.state;
        let membership_epoch = record.membership_epoch;
        let binding_epoch = record.binding_epoch;
        let subject = record.subject.clone();
        let application = record.application.clone();
        let tenant = record.tenant.clone();
        self.append(
            actor,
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
        );
        Ok(state)
    }

    fn live_bindings_of(&self, membership: &MembershipId) -> Vec<BindingId> {
        self.bindings
            .values()
            .filter(|binding| {
                &binding.membership_id == membership && binding.state.holds_reservation()
            })
            .map(|binding| binding.binding_id.clone())
            .collect()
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
        actor: &IdentityActor,
        subject: &SubjectId,
        application: &ApplicationId,
        tenant: &TenantId,
        participation_epoch: &ParticipationEpochId,
        state: MembershipState,
        route: CreationRoute,
    ) -> Result<MembershipId, IdentityError> {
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
        let rejoin_ordinal = self
            .memberships
            .values()
            .filter(|membership| {
                &membership.subject == subject && &membership.application == application
            })
            .map(|membership| membership.rejoin_ordinal + 1)
            .max()
            .unwrap_or(0);
        let predecessor = self
            .memberships
            .values()
            .filter(|membership| {
                &membership.subject == subject
                    && &membership.application == application
                    && membership.state.is_terminal()
            })
            .max_by_key(|membership| membership.rejoin_ordinal)
            .map(|membership| membership.membership_id.clone());
        let ordinal = self.next_membership_ordinal;
        self.next_membership_ordinal =
            ordinal
                .checked_add(1)
                .ok_or(IdentityError::OrdinalCeilingReached {
                    counter: "membership",
                })?;
        let membership_id = MembershipId::new(format!("mem-{ordinal:012}"))?;
        let handle = MembershipHandle::derive(
            &self.handle_key,
            application,
            &membership_id,
            rejoin_ordinal,
        );
        if !self.issued_handles.insert(handle.clone()) {
            return Err(IdentityError::IdentifierReassignment {
                value: handle.to_string(),
            });
        }
        let record = MembershipRecord {
            membership_id: membership_id.clone(),
            subject: subject.clone(),
            participation_epoch: participation_epoch.clone(),
            application: application.clone(),
            tenant: tenant.clone(),
            handle,
            state,
            membership_epoch: 1,
            binding_epoch: 1,
            creation_route: route,
            controller_confirmed: true,
            application_asserted_roles: BTreeSet::new(),
            presentation_aliases: BTreeSet::new(),
            predecessor,
            successor: None,
            rejoin_ordinal,
        };
        self.memberships.insert(membership_id.clone(), record);
        self.pair_reservations
            .insert(reservation, membership_id.clone());
        self.append(
            actor,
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
        );
        Ok(membership_id)
    }

    fn attach_binding(
        &mut self,
        actor: &IdentityActor,
        membership_id: &MembershipId,
        key: BindingKey,
        proof_class: ProofClass,
        cause: BindingCause,
        state: BindingState,
    ) -> Result<BindingId, IdentityError> {
        let canonical = key.canonical();
        if self.key_reservations.contains_key(&canonical) {
            return Err(IdentityError::BindingKeyReserved { key: canonical });
        }
        let membership = self
            .memberships
            .get(membership_id)
            .cloned()
            .ok_or_else(|| IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            })?;
        if !membership.state.is_pair_reserving() {
            return Err(IdentityError::InvalidMembershipTransition {
                membership: membership_id.to_string(),
                from: membership.state.as_token(),
                transition: "attach-binding",
            });
        }
        let ordinal = self.next_binding_ordinal;
        self.next_binding_ordinal = ordinal
            .checked_add(1)
            .ok_or(IdentityError::OrdinalCeilingReached { counter: "binding" })?;
        let binding_id = BindingId::new(format!("bnd-{ordinal:012}"))?;
        let membership_mut = self.memberships.get_mut(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        membership_mut.binding_epoch += 1;
        let binding_epoch = membership_mut.binding_epoch;
        self.bindings.insert(
            binding_id.clone(),
            BindingRecord {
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
            },
        );
        self.key_reservations.insert(canonical, binding_id.clone());
        self.append(
            actor,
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
        );
        Ok(binding_id)
    }

    fn fence_subject(
        &mut self,
        actor: &IdentityActor,
        subject: &SubjectId,
        reason_class: &str,
        quarantine_bindings: bool,
    ) -> Result<(), IdentityError> {
        let affected: Vec<MembershipId> = self
            .memberships
            .values()
            .filter(|membership| {
                &membership.subject == subject
                    && next_membership_state(membership.state, MembershipTransition::Suspend)
                        .is_some()
            })
            .map(|membership| membership.membership_id.clone())
            .collect();
        for membership_id in affected {
            self.transition_membership(
                actor,
                &membership_id,
                MembershipTransition::Suspend,
                reason_class,
            )?;
            if quarantine_bindings {
                for binding_id in self.live_bindings_of(&membership_id) {
                    if self
                        .bindings
                        .get(&binding_id)
                        .is_some_and(|binding| binding.state == BindingState::Active)
                    {
                        self.transition_binding(
                            actor,
                            &binding_id,
                            BindingTransition::Quarantine,
                            reason_class,
                        )?;
                    }
                }
            }
        }
        Ok(())
    }

    fn append(
        &mut self,
        actor: &IdentityActor,
        kind: IdentityEventKind,
        refs: EventRefs,
        reason_class: &str,
        dependency_fence: DependencyFence,
    ) {
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        self.events.push(IdentityEvent {
            sequence,
            actor: actor.clone(),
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
        });
    }
}

#[derive(Default)]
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
/// tombstoning are adjudicator-only; ordinary activation, departure, and closure belong to
/// the subject controller; restriction and suspension are policy or adjudication decisions.
fn required_membership_roles(transition: MembershipTransition) -> &'static [IdentityActorRole] {
    match transition {
        MembershipTransition::Activate
        | MembershipTransition::Leave
        | MembershipTransition::CloseTermination => &[IdentityActorRole::SubjectController],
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

fn require_role(
    actor: &IdentityActor,
    allowed: &'static [IdentityActorRole],
    action: &'static str,
) -> Result<(), IdentityError> {
    if allowed.contains(&actor.role) {
        return Ok(());
    }
    Err(IdentityError::AuthorityInsufficient {
        action,
        required: allowed
            .first()
            .map(IdentityActorRole::as_token)
            .unwrap_or("none"),
        presented: actor.role.as_token(),
    })
}

/// A relation the merge superseded has no current holder, so it cannot "remain" with anyone.
/// The adjudicator must assign it to its origin human or mark it ambiguous.
fn remains_with_superseded(
    merge_case: &ResolutionCaseId,
    membership: &MembershipId,
) -> IdentityError {
    IdentityError::MergeCaseRefused {
        case: merge_case.to_string(),
        detail: format!(
            "membership {membership} was superseded by the merge and has no current holder; \
             assign it to its origin human or mark it ambiguous"
        ),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;
    use crate::domain::{
        AccountNamespace, ActorRef, AdapterScope, ApplicationAccountRef, ApplicationUserId,
        NamespaceScopeKind, NamespaceVersion, ProviderAdapter, ProviderIssuer, ProviderKind,
        ProviderSubject,
    };

    const TENANT: &str = "tenant-one";
    const APP_A: &str = "app-one";
    const APP_B: &str = "app-two";

    fn subject(value: &str) -> SubjectId {
        SubjectId::new(value).unwrap()
    }

    fn application(value: &str) -> ApplicationId {
        ApplicationId::new(value).unwrap()
    }

    fn epoch(value: &str) -> ParticipationEpochId {
        ParticipationEpochId::new(value).unwrap()
    }

    fn case(value: &str) -> ResolutionCaseId {
        ResolutionCaseId::new(value).unwrap()
    }

    fn actor(role: IdentityActorRole) -> IdentityActor {
        IdentityActor::new(role, ActorRef::new("actor-1").unwrap())
    }

    fn controller() -> IdentityActor {
        actor(IdentityActorRole::SubjectController)
    }

    fn adjudicator() -> IdentityActor {
        actor(IdentityActorRole::IdentityAdjudicator)
    }

    fn policy() -> IdentityActor {
        actor(IdentityActorRole::ConstitutionalPolicyAuthority)
    }

    fn registry() -> IdentityActor {
        actor(IdentityActorRole::TenantAdministrator)
    }

    /// The actor that legitimately holds this transition, so a test of the state machine
    /// never accidentally tests the authority check instead.
    fn authorized_for(transition: MembershipTransition) -> IdentityActor {
        actor(required_membership_roles(transition)[0])
    }

    /// An application-local account key: the direct-signup route.
    fn account_key(app: &str, user: &str) -> BindingKey {
        BindingKey::ApplicationAccount(ApplicationAccountRef::new(
            application(app),
            AccountNamespace::new("local").unwrap(),
            ApplicationUserId::new(user).unwrap(),
            NamespaceVersion::new("v1").unwrap(),
        ))
    }

    /// An adapter-minted external principal key: the OAuth route. The adapter chooses the
    /// namespace tag; the test cannot.
    fn oauth_key(app: &str, provider_subject: &str) -> BindingKey {
        let adapter = ProviderAdapter {
            provider_kind: ProviderKind::new("oidc").unwrap(),
            canonical_issuer: ProviderIssuer::new("issuer.example").unwrap(),
            namespace_scope_kind: NamespaceScopeKind::Application,
            namespace_version: NamespaceVersion::new("v1").unwrap(),
        };
        let scope = AdapterScope {
            tenant: TenantId::new(TENANT).unwrap(),
            application: application(app),
            sector: None,
        };
        BindingKey::ExternalPrincipal(
            adapter
                .principal(&scope, ProviderSubject::new(provider_subject).unwrap())
                .unwrap(),
        )
    }

    fn authenticated(key: BindingKey, app: &str, proof: ProofClass) -> AuthenticatedPrincipal {
        // Route each key kind through its gated mint, mirroring the real login flow: an
        // external key can only carry a provider assertion, an account key an application-local
        // proof class.
        match key {
            BindingKey::ExternalPrincipal(principal) => {
                assert_eq!(proof, ProofClass::ProviderAssertion);
                AuthenticatedPrincipal::from_provider_assertion(principal, application(app))
            }
            BindingKey::ApplicationAccount(account) => {
                AuthenticatedPrincipal::from_account_login(account, application(app), proof)
                    .unwrap()
            }
        }
    }

    fn register() -> IdentityRegister {
        let mut register = IdentityRegister::new(
            OperatorPrincipal::new("operator-principal").unwrap(),
            HandleDerivationKey::new("operator-handle-key").unwrap(),
        );
        for app in [APP_A, APP_B] {
            register
                .register_application(
                    &registry(),
                    application(app),
                    TenantId::new(TENANT).unwrap(),
                )
                .unwrap();
        }
        register
    }

    /// Direct signup: create a provisional person plus its first provisional membership.
    fn direct_signup(
        register: &mut IdentityRegister,
        who: &str,
        app: &str,
        user: &str,
    ) -> CeremonyRecord {
        register
            .create_or_bind(CreateOrBindRequest {
                actor: controller(),
                authenticated: authenticated(
                    account_key(app, user),
                    app,
                    ProofClass::ApplicationCredential,
                ),
                application: application(app),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::CreateProvisionalPerson {
                    subject: subject(who),
                    participation_epoch: epoch(&format!("epoch-{who}")),
                },
            })
            .unwrap()
    }

    /// Carry a freshly created provisional person all the way to an active membership.
    fn activate_person(register: &mut IdentityRegister, who: &str, membership: &MembershipId) {
        register
            .activate_participation_epoch(&policy(), &subject(who))
            .unwrap();
        register
            .canonicalize_person(&adjudicator(), &subject(who))
            .unwrap();
        register
            .transition_membership(
                &controller(),
                membership,
                MembershipTransition::Activate,
                "epoch-activated",
            )
            .unwrap();
    }

    fn settled_person(
        register: &mut IdentityRegister,
        who: &str,
        app: &str,
        user: &str,
    ) -> MembershipId {
        let record = direct_signup(register, who, app, user);
        let membership = record.membership.clone().unwrap();
        activate_person(register, who, &membership);
        membership
    }

    // -------------------------------------------------------------------------------
    // Create-or-bind: both routes
    // -------------------------------------------------------------------------------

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
                actor: controller(),
                authenticated: authenticated(
                    oauth_key(APP_A, "provider-sub-1"),
                    APP_A,
                    ProofClass::ProviderAssertion,
                ),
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
                actor: controller(),
                authenticated: authenticated(
                    account_key(APP_A, "user-1"),
                    APP_A,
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
        let record = register
            .create_or_bind(CreateOrBindRequest {
                actor: controller(),
                authenticated: authenticated(
                    account_key(APP_B, "user-99"),
                    APP_B,
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_B),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::BindExistingPerson {
                    subject: subject("alice"),
                },
            })
            .unwrap();
        assert_eq!(record.branch, BRANCH_BIND_EXISTING_PERSON);
        let second = record.membership.clone().unwrap();
        assert_ne!(first, second);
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

    // -------------------------------------------------------------------------------
    // Cardinality invariants
    // -------------------------------------------------------------------------------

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
        let record = register
            .create_or_bind(CreateOrBindRequest {
                actor: controller(),
                authenticated: authenticated(
                    account_key(APP_A, "user-2"),
                    APP_A,
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_A),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::BindExistingPerson {
                    subject: subject("alice"),
                },
            })
            .unwrap();
        // The suspended relation is reported, the new key is linked, nothing reactivates.
        assert_eq!(record.membership, Some(membership.clone()));
        assert!(matches!(
            record.outcome,
            ResolutionOutcome::Suspended { .. }
        ));
        assert_eq!(
            record.reason_class.as_deref(),
            Some("pair-reservation-already-held")
        );
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Suspended
        );
        assert!(record.binding.is_some());
    }

    #[test]
    fn one_exact_external_key_is_reserved_to_at_most_one_subject() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        // A second human presenting the identical account key is a conflict, never a second
        // person and never a silent bind.
        let error = register
            .create_or_bind(CreateOrBindRequest {
                actor: controller(),
                authenticated: authenticated(
                    account_key(APP_A, "user-1"),
                    APP_A,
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
                actor: controller(),
                authenticated: authenticated(
                    account_key(APP_B, "user-2"),
                    APP_B,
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
        let mut fresh = IdentityRegister::new(
            OperatorPrincipal::new("operator-principal").unwrap(),
            HandleDerivationKey::new("operator-handle-key").unwrap(),
        );
        let error = fresh
            .create_or_bind(CreateOrBindRequest {
                actor: controller(),
                authenticated: authenticated(
                    account_key(APP_A, "user-1"),
                    APP_A,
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
            IdentityError::ApplicationNotRegistered {
                application: APP_A.into()
            }
        );
    }

    // -------------------------------------------------------------------------------
    // Uncertainty states: entry and exit
    // -------------------------------------------------------------------------------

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
                actor: controller(),
                authenticated: authenticated(
                    oauth_key(APP_A, "provider-sub-2"),
                    APP_A,
                    ProofClass::ProviderAssertion,
                ),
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
            .close_resolution_case(&adjudicator(), &subject("bob"), &case("case-dup-1"))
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
                )
                .unwrap_err(),
            IdentityError::ResolutionCaseOpen { .. }
        ));
        // Closing a case that is not the open one refuses.
        assert!(matches!(
            register
                .close_resolution_case(&adjudicator(), &subject("alice"), &case("case-other"))
                .unwrap_err(),
            IdentityError::ResolutionCaseAbsent { .. }
        ));
        register
            .close_resolution_case(&adjudicator(), &subject("alice"), &case("case-contest-1"))
            .unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().uncertainty(),
            None
        );
    }

    // -------------------------------------------------------------------------------
    // Influence eligibility
    // -------------------------------------------------------------------------------

    #[test]
    fn influence_eligibility_refuses_for_every_uncertain_identity() {
        let mut register = register();
        // Absence is a refusal with its own reason class, never a pass.
        assert_eq!(
            register
                .influence_eligibility(&subject("ghost"))
                .unwrap_err(),
            IdentityError::InfluenceIneligible {
                subject: "ghost".into(),
                reason_class: "influence-subject-unknown",
            }
        );
        let membership = direct_signup(&mut register, "alice", APP_A, "user-1")
            .membership
            .unwrap();
        assert_eq!(
            register
                .influence_eligibility(&subject("alice"))
                .unwrap_err(),
            IdentityError::InfluenceIneligible {
                subject: "alice".into(),
                reason_class: "influence-person-provisional",
            }
        );
        activate_person(&mut register, "alice", &membership);
        assert!(register.influence_eligibility(&subject("alice")).is_ok());

        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alice"),
                case("case-1"),
                DuplicateRiskDecision::SuspectedDuplicate,
            )
            .unwrap();
        assert_eq!(
            register
                .influence_eligibility(&subject("alice"))
                .unwrap_err(),
            IdentityError::InfluenceIneligible {
                subject: "alice".into(),
                reason_class: "influence-suspected-duplicate",
            }
        );
        register
            .close_resolution_case(&adjudicator(), &subject("alice"), &case("case-1"))
            .unwrap();

        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alice"),
                case("case-2"),
                DuplicateRiskDecision::Contested,
            )
            .unwrap();
        assert_eq!(
            register
                .influence_eligibility(&subject("alice"))
                .unwrap_err(),
            IdentityError::InfluenceIneligible {
                subject: "alice".into(),
                reason_class: "influence-contested",
            }
        );
        register
            .close_resolution_case(&adjudicator(), &subject("alice"), &case("case-2"))
            .unwrap();

        register
            .record_compromise(&adjudicator(), &subject("alice"), "credential-theft")
            .unwrap();
        assert_eq!(
            register
                .influence_eligibility(&subject("alice"))
                .unwrap_err(),
            IdentityError::InfluenceIneligible {
                subject: "alice".into(),
                reason_class: "influence-control-not-current",
            }
        );
    }

    // -------------------------------------------------------------------------------
    // Link, unlink, leave, rejoin
    // -------------------------------------------------------------------------------

    #[test]
    fn link_adds_a_binding_and_unlink_revokes_only_that_principal() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let linked = register
            .link_binding(
                &controller(),
                &subject("alice"),
                &application(APP_A),
                &authenticated(
                    oauth_key(APP_A, "provider-sub-1"),
                    APP_A,
                    ProofClass::ProviderAssertion,
                ),
            )
            .unwrap();
        assert_eq!(register.binding(&linked).unwrap().cause, BindingCause::Link);
        assert!(matches!(
            register.resolve(&oauth_key(APP_A, "provider-sub-1"), &application(APP_A)),
            Ok(ResolutionOutcome::ResolvedMembership { .. })
        ));
        let epoch_before = register.membership(&membership).unwrap().binding_epoch;
        register.unlink_binding(&controller(), &linked).unwrap();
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
        settled_person(&mut register, "alice", APP_A, "user-1");
        settled_person(&mut register, "bob", APP_B, "user-2");
        let error = register
            .link_binding(
                &controller(),
                &subject("bob"),
                &application(APP_B),
                &authenticated(
                    account_key(APP_A, "user-1"),
                    APP_B,
                    ProofClass::ApplicationCredential,
                ),
            )
            .unwrap_err();
        assert!(matches!(error, IdentityError::BindingKeyReserved { .. }));
        assert!(!error.to_string().contains("alice"));
    }

    #[test]
    fn leave_fences_every_binding_and_closes_as_terminated() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .create_or_bind(CreateOrBindRequest {
                actor: controller(),
                authenticated: authenticated(
                    account_key(APP_B, "user-9"),
                    APP_B,
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_B),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::BindExistingPerson {
                    subject: subject("alice"),
                },
            })
            .unwrap();
        register
            .leave_application(&controller(), &subject("alice"), &application(APP_A))
            .unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Leaving
        );
        assert_eq!(
            register.resolve(&account_key(APP_A, "user-1"), &application(APP_A)),
            Ok(ResolutionOutcome::Unbound)
        );
        register
            .close_departure(&controller(), &membership)
            .unwrap();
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
            .leave_application(&controller(), &subject("alice"), &application(APP_A))
            .unwrap();
        register.close_departure(&controller(), &first).unwrap();
        // The same human proves the same legitimate account key again.
        let record = register
            .create_or_bind(CreateOrBindRequest {
                actor: controller(),
                authenticated: authenticated(
                    account_key(APP_A, "user-1"),
                    APP_A,
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_A),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::BindExistingPerson {
                    subject: subject("alice"),
                },
            })
            .unwrap();
        let successor = record.membership.clone().unwrap();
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
        let binding = register.binding(&record.binding.clone().unwrap()).unwrap();
        assert_eq!(binding.binding_revision, 1);
        assert_eq!(binding.membership_id, successor);
    }

    // -------------------------------------------------------------------------------
    // Compromise and recovery
    // -------------------------------------------------------------------------------

    #[test]
    fn compromise_suspends_every_membership_and_quarantines_every_binding() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let binding = register
            .link_binding(
                &controller(),
                &subject("alice"),
                &application(APP_A),
                &authenticated(
                    oauth_key(APP_A, "provider-sub-1"),
                    APP_A,
                    ProofClass::ProviderAssertion,
                ),
            )
            .unwrap();
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().control,
            ControlState::Compromised
        );
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Suspended
        );
        assert_eq!(
            register.binding(&binding).unwrap().state,
            BindingState::Quarantined
        );
        // A quarantined binding keeps its reservation and resolves no ordinary login.
        let view = register
            .membership_view(&subject("alice"), &application(APP_A))
            .unwrap();
        assert_eq!(
            register.resolve(&oauth_key(APP_A, "provider-sub-1"), &application(APP_A)),
            Ok(ResolutionOutcome::Suspended { view })
        );
        // Every compromise transition declares a dependency fence.
        assert!(
            register
                .events()
                .iter()
                .filter(|event| event.reason_class == "account-takeover")
                .all(
                    |event| event.dependency_fence == DependencyFence::EXHAUSTIVE
                        || event.dependency_fence == DependencyFence::BINDING_ONLY
                )
        );
    }

    #[test]
    fn recovery_restores_control_without_reactivating_or_creating_anything() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        register
            .begin_recovery(&controller(), &subject("alice"))
            .unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().control,
            ControlState::RecoveryHeld
        );
        let epoch_before = register.membership(&membership).unwrap().binding_epoch;
        register
            .complete_recovery(&adjudicator(), &subject("alice"))
            .unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().control,
            ControlState::Controlled
        );
        assert!(register.membership(&membership).unwrap().binding_epoch > epoch_before);
        // Recovery reactivates nothing by itself: the relation stays suspended, and only the
        // person-level control fact was restored.
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Suspended
        );
        assert!(
            !register
                .membership(&membership)
                .unwrap()
                .state
                .authorizes_effects()
        );
        // Reactivation is separately authorized, and only the adjudicator holds it.
        assert!(matches!(
            register
                .transition_membership(
                    &controller(),
                    &membership,
                    MembershipTransition::Reactivate,
                    "post-recovery",
                )
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));
        register
            .transition_membership(
                &adjudicator(),
                &membership,
                MembershipTransition::Reactivate,
                "post-recovery",
            )
            .unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Active
        );
        assert!(register.influence_eligibility(&subject("alice")).is_ok());
    }

    #[test]
    fn recovery_cannot_be_completed_without_having_been_begun() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        assert!(matches!(
            register
                .complete_recovery(&adjudicator(), &subject("alice"))
                .unwrap_err(),
            IdentityError::ControlNotCurrent { .. }
        ));
    }

    // -------------------------------------------------------------------------------
    // Merge and erroneous-merge split
    // -------------------------------------------------------------------------------

    /// Two canonical records for one human: `alice` in both applications, `alias` in APP_B
    /// only, with `alias` under an open suspected-duplicate case.
    fn merge_fixture() -> (IdentityRegister, MembershipId, MembershipId, MembershipId) {
        let mut register = register();
        let alice_a = settled_person(&mut register, "alice", APP_A, "user-1");
        let alice_b = register
            .create_or_bind(CreateOrBindRequest {
                actor: controller(),
                authenticated: authenticated(
                    account_key(APP_B, "user-1b"),
                    APP_B,
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_B),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::BindExistingPerson {
                    subject: subject("alice"),
                },
            })
            .unwrap()
            .membership
            .unwrap();
        let alias_b = settled_person(&mut register, "alias", APP_B, "user-2b");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
            )
            .unwrap();
        (register, alice_a, alice_b, alias_b)
    }

    fn merge(register: &mut IdentityRegister, rebind: BTreeSet<BindingId>) -> MergeRecord {
        register
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case("case-merge"),
                    continuing: subject("alice"),
                    duplicate: subject("alias"),
                    rebind,
                },
            )
            .unwrap()
    }

    #[test]
    fn merge_supersedes_the_duplicate_relation_without_copying_authority() {
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        let epochs_before = register.membership(&alice_b).unwrap().membership_epoch;
        let record = merge(&mut register, BTreeSet::new());
        // The duplicate's relation is superseded; the continuing relation stays current with
        // advanced epochs and receives nothing.
        assert_eq!(
            register.membership(&alias_b).unwrap().state,
            MembershipState::Superseded
        );
        assert_eq!(
            register.membership(&alice_b).unwrap().state,
            MembershipState::Active
        );
        assert!(register.membership(&alice_b).unwrap().membership_epoch > epochs_before);
        // The duplicate record is a non-reusable alias of the continuing record.
        assert_eq!(
            register.person(&subject("alias")).unwrap().disposition,
            PersonDisposition::Superseded {
                continuing: subject("alice")
            }
        );
        assert!(register.influence_eligibility(&subject("alias")).is_err());
        assert!(register.influence_eligibility(&subject("alice")).is_ok());
        // Unauthorized bindings are quarantined, never silently moved.
        assert!(
            record
                .bindings
                .iter()
                .all(|binding| binding.outcome == MergeBindingOutcome::Quarantined)
        );
        assert_eq!(
            register.resolve(&account_key(APP_B, "user-2b"), &application(APP_B)),
            Ok(ResolutionOutcome::Superseded)
        );
        // The audit trail records the human each relation came from.
        let merged = record
            .memberships
            .iter()
            .find(|entry| entry.origin_membership == alias_b)
            .unwrap();
        assert_eq!(merged.origin_subject, subject("alias"));
        assert_eq!(
            merged.outcome,
            MergeMembershipOutcome::SupersededIntoExisting {
                continuing_membership: alice_b
            }
        );
    }

    #[test]
    fn merge_creates_a_provisional_successor_where_the_continuing_person_had_no_relation() {
        let mut register = register();
        let alice_a = settled_person(&mut register, "alice", APP_A, "user-1");
        let alias_b = settled_person(&mut register, "alias", APP_B, "user-2b");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
            )
            .unwrap();
        let source_binding = register
            .events()
            .iter()
            .filter_map(|event| event.binding.clone())
            .find(|id| {
                register
                    .binding(id)
                    .is_some_and(|record| record.membership_id == alias_b)
            })
            .unwrap();
        let record = merge(&mut register, BTreeSet::from([source_binding.clone()]));
        let successor = record
            .memberships
            .iter()
            .find_map(|entry| match &entry.outcome {
                MergeMembershipOutcome::SupersededWithSuccessor {
                    successor_membership,
                } => Some(successor_membership.clone()),
                _ => None,
            })
            .unwrap();
        let successor_record = register.membership(&successor).unwrap();
        // A successor inherits no access: it is provisional, with a fresh ID and handle.
        assert_eq!(successor_record.state, MembershipState::Provisional);
        assert_eq!(successor_record.subject, subject("alice"));
        assert_eq!(successor_record.predecessor, Some(alias_b.clone()));
        assert_ne!(
            successor_record.handle,
            register.membership(&alias_b).unwrap().handle
        );
        assert_ne!(
            successor_record.handle,
            register.membership(&alice_a).unwrap().handle
        );
        // The explicitly authorized binding was terminalized and re-created, never moved.
        assert_eq!(
            register.binding(&source_binding).unwrap().state,
            BindingState::Transferred
        );
        let rebound = record
            .bindings
            .iter()
            .find_map(|entry| match &entry.outcome {
                MergeBindingOutcome::Rebound { new_binding } => Some(new_binding.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            register.binding(&rebound).unwrap().predecessor,
            Some(source_binding)
        );
        assert_eq!(register.binding(&rebound).unwrap().membership_id, successor);
    }

    #[test]
    fn merge_refuses_without_the_duplicates_open_resolution_case_or_the_adjudicator_role() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        settled_person(&mut register, "alias", APP_B, "user-2b");
        let authorization = MergeAuthorization {
            case: case("case-merge"),
            continuing: subject("alice"),
            duplicate: subject("alias"),
            rebind: BTreeSet::new(),
        };
        assert!(matches!(
            register
                .merge_persons(&adjudicator(), authorization.clone())
                .unwrap_err(),
            IdentityError::MergeCaseRefused { .. }
        ));
        // Support-only approval is impossible: the role is checked too.
        assert!(matches!(
            register
                .merge_persons(&actor(IdentityActorRole::SupportPersonnel), authorization)
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));
    }

    #[test]
    fn an_erroneous_merge_splits_back_to_the_humans_it_joined() {
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        let merge_record = merge(&mut register, BTreeSet::new());
        // The merge quarantined the duplicate's binding under its now-superseded relation. It
        // still holds the key reservation, so the split must release it.
        let quarantined_binding = merge_record
            .bindings
            .iter()
            .find(|entry| entry.origin_membership == alias_b)
            .map(|entry| entry.origin_binding.clone())
            .unwrap();
        assert_eq!(
            register.binding(&quarantined_binding).unwrap().state,
            BindingState::Quarantined
        );
        let assignments = BTreeMap::from([
            (
                alias_b.clone(),
                SplitAssignment::AssignTo {
                    subject: subject("alias"),
                },
            ),
            (
                alice_b.clone(),
                SplitAssignment::RemainsWith {
                    subject: subject("alice"),
                },
            ),
        ]);
        let epochs_before = register.membership(&alice_b).unwrap().membership_epoch;
        register
            .split_merge(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments,
                },
            )
            .unwrap();
        // The wrongly merged human is restored as a canonical record with fresh lineage.
        let alias = register.person(&subject("alias")).unwrap();
        assert_eq!(alias.disposition, PersonDisposition::Canonical);
        assert_eq!(alias.restored_by_split, Some(case("case-split")));
        // Nothing favourable came back with it: control must be re-established.
        assert_eq!(alias.control, ControlState::Uncontrolled);
        assert!(register.influence_eligibility(&subject("alias")).is_err());
        // The relation is restored as a fresh provisional membership, never revived.
        let restored = register
            .pair_reserving_membership(&subject("alias"), &application(APP_B))
            .unwrap();
        assert_eq!(restored.state, MembershipState::Provisional);
        assert_ne!(restored.membership_id, alias_b);
        assert_ne!(
            restored.handle,
            register.membership(&alias_b).unwrap().handle
        );
        assert_eq!(restored.predecessor, Some(alias_b.clone()));
        // The quarantined binding under the superseded relation was released, not orphaned: it
        // is revoked and its key reservation is free again. Before the repair it stayed
        // quarantined and its reservation orphaned, so a later legitimate relink of the same key
        // failed with BindingKeyReserved. `resolve` now reports the key as unbound.
        assert_eq!(
            register.binding(&quarantined_binding).unwrap().state,
            BindingState::Revoked
        );
        assert_eq!(
            register.resolve(&account_key(APP_B, "user-2b"), &application(APP_B)),
            Ok(ResolutionOutcome::Unbound)
        );
        // The continuing person's own relation stays current, with advanced epochs.
        assert_eq!(
            register.membership(&alice_b).unwrap().state,
            MembershipState::Active
        );
        assert!(register.membership(&alice_b).unwrap().membership_epoch > epochs_before);
        // The merge keeps a protected lineage to its repair.
        assert_eq!(
            register
                .merge_record(&case("case-merge"))
                .unwrap()
                .split_repaired_by,
            Some(case("case-split"))
        );
        assert_eq!(merge_record.split_repaired_by, None);
        // The same merge cannot be repaired twice.
        assert!(matches!(
            register
                .split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-split-2"),
                        merge_case: case("case-merge"),
                        assignments: BTreeMap::new(),
                    },
                )
                .unwrap_err(),
            IdentityError::MergeCaseRefused { .. }
        ));
    }

    #[test]
    fn a_split_refuses_to_launder_a_relation_onto_another_human() {
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        let assignments = BTreeMap::from([
            (
                alias_b.clone(),
                // The relation came from `alias`. Assigning it to `alice` would launder its
                // whole claim history onto a different human.
                SplitAssignment::AssignTo {
                    subject: subject("alice"),
                },
            ),
            (
                alice_b,
                SplitAssignment::RemainsWith {
                    subject: subject("alice"),
                },
            ),
        ]);
        let error = register
            .split_merge(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments,
                },
            )
            .unwrap_err();
        assert_eq!(
            error,
            IdentityError::ClaimLaunderingRefused {
                membership: alias_b.to_string(),
                origin_subject: "alias".into(),
                attempted_subject: "alice".into(),
            }
        );
        // The refusal is atomic: nothing was half-applied.
        assert_eq!(
            register.person(&subject("alias")).unwrap().disposition,
            PersonDisposition::Superseded {
                continuing: subject("alice")
            }
        );
        assert_eq!(
            register
                .merge_record(&case("case-merge"))
                .unwrap()
                .split_repaired_by,
            None
        );
    }

    #[test]
    fn a_split_refuses_an_incomplete_or_foreign_assignment() {
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        // Silence is not an assignment.
        assert!(matches!(
            register
                .split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-split"),
                        merge_case: case("case-merge"),
                        assignments: BTreeMap::from([(
                            alias_b.clone(),
                            SplitAssignment::Ambiguous
                        )]),
                    },
                )
                .unwrap_err(),
            IdentityError::SplitAssignmentIncomplete { .. }
        ));
        // A membership the merge never moved cannot be assigned by the repair.
        let foreign = register
            .pair_reserving_membership(&subject("alice"), &application(APP_A))
            .unwrap()
            .membership_id
            .clone();
        assert!(matches!(
            register
                .split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-split"),
                        merge_case: case("case-merge"),
                        assignments: BTreeMap::from([
                            (alias_b, SplitAssignment::Ambiguous),
                            (
                                alice_b,
                                SplitAssignment::RemainsWith {
                                    subject: subject("alice")
                                }
                            ),
                            (foreign, SplitAssignment::Ambiguous),
                        ]),
                    },
                )
                .unwrap_err(),
            IdentityError::SplitAssignmentForeign { .. }
        ));
        // A merge that was never applied cannot be split.
        assert!(matches!(
            register
                .split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-split"),
                        merge_case: case("case-never"),
                        assignments: BTreeMap::new(),
                    },
                )
                .unwrap_err(),
            IdentityError::MergeCaseRefused { .. }
        ));
    }

    #[test]
    fn an_ambiguous_split_assignment_suspends_the_relation_until_the_claimant_is_known() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        let alias_b = settled_person(&mut register, "alias", APP_B, "user-2b");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
            )
            .unwrap();
        let record = merge(&mut register, BTreeSet::new());
        let successor = record
            .memberships
            .iter()
            .find_map(|entry| match &entry.outcome {
                MergeMembershipOutcome::SupersededWithSuccessor {
                    successor_membership,
                } => Some(successor_membership.clone()),
                _ => None,
            })
            .unwrap();
        register
            .split_merge(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments: BTreeMap::from([(alias_b, SplitAssignment::Ambiguous)]),
                },
            )
            .unwrap();
        // Until the proper claimant is established the relation is fenced, not guessed.
        assert_eq!(
            register.membership(&successor).unwrap().state,
            MembershipState::Suspended
        );
    }

    // -------------------------------------------------------------------------------
    // Invalid transitions and authority
    // -------------------------------------------------------------------------------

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
            .canonicalize_person(&adjudicator(), &subject("alice"))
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
                        &actor(role),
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
            assert!(matches!(
                register
                    .create_or_bind(CreateOrBindRequest {
                        actor: actor(role),
                        authenticated: authenticated(
                            account_key(APP_B, "user-x"),
                            APP_B,
                            ProofClass::ApplicationCredential,
                        ),
                        application: application(APP_B),
                        route: CreationRoute::DirectSignup,
                        branch: CeremonyBranch::BindExistingPerson {
                            subject: subject("alice"),
                        },
                    })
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
                    actor: controller(),
                    authenticated: authenticated(
                        account_key(APP_B, "user-9"),
                        APP_B,
                        ProofClass::ApplicationCredential,
                    ),
                    application: application(APP_A),
                    route: CreationRoute::DirectSignup,
                    branch: CeremonyBranch::BindExistingPerson {
                        subject: subject("alice"),
                    },
                })
                .unwrap_err(),
            IdentityError::ApplicationScopeMismatch {
                scoped: APP_B.into(),
                presented: APP_A.into(),
            }
        );
    }

    // -------------------------------------------------------------------------------
    // Non-correlation, determinism, serde
    // -------------------------------------------------------------------------------

    #[test]
    fn two_applications_cannot_correlate_one_human_from_what_they_receive() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .create_or_bind(CreateOrBindRequest {
                actor: controller(),
                authenticated: authenticated(
                    account_key(APP_B, "user-9"),
                    APP_B,
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_B),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::BindExistingPerson {
                    subject: subject("alice"),
                },
            })
            .unwrap();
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
            .leave_application(&controller(), &subject("alice"), &application(APP_A))
            .unwrap();
        register
            .close_departure(&controller(), &membership)
            .unwrap();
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

    #[test]
    fn the_event_log_is_gapless_monotonic_and_deterministic() {
        let build = || {
            let (mut register, _a, _b, _c) = merge_fixture();
            merge(&mut register, BTreeSet::new());
            register
        };
        let first = build();
        let second = build();
        assert_eq!(first, second);
        assert_eq!(
            serde_json::to_vec(&first).unwrap(),
            serde_json::to_vec(&second).unwrap()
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
        let encoded = serde_json::to_vec(&register).unwrap();
        // The live aggregate no longer derives Deserialize: rehydration goes through `restore`,
        // which revalidates every invariant before returning the register.
        let decoded = IdentityRegister::restore(&encoded).unwrap();
        assert_eq!(register, decoded);
        let tampered = String::from_utf8(encoded)
            .unwrap()
            .replace("{\"operator\"", "{\"smuggled\":1,\"operator\"");
        assert!(IdentityRegister::restore(tampered.as_bytes()).is_err());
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

    // Findings 1 and 2: the capability/authority tokens must not be forgeable through
    // `Deserialize`. Before the repair each derived it, so a caller could parse one out of JSON
    // without ever passing the check that mints it.
    #[test]
    fn capability_and_authority_tokens_are_not_deserialize_forgeable() {
        assert!(
            !implements_deserialize!(PortableInfluenceEligibility),
            "eligibility must be mintable only by a passing predicate"
        );
        assert!(
            !implements_deserialize!(crate::domain::ExternalPrincipalRef),
            "an external key must be mintable only by the provider adapter"
        );
        assert!(
            !implements_deserialize!(AuthenticatedPrincipal),
            "a login result must be mintable only by the login flow"
        );
        assert!(
            !implements_deserialize!(BindingKey),
            "a binding key wraps the unforgeable external key and must not be parseable"
        );
        // The live aggregate and its request carry those tokens and must not be parseable either.
        assert!(!implements_deserialize!(IdentityRegister));
        assert!(!implements_deserialize!(CreateOrBindRequest));
        // Control: ordinary value types still round-trip through serde.
        assert!(implements_deserialize!(MembershipState));
        assert!(implements_deserialize!(PersonRecord));
    }

    // Finding 3: an already-quarantined source binding must not abort a merge midway. Before
    // the repair the merge superseded the source membership and dropped its pair reservation,
    // then failed the illegal Quarantined -> Quarantine edge with no MergeRecord and no
    // rollback.
    #[test]
    fn merge_succeeds_atomically_with_an_already_quarantined_source_binding() {
        let (mut register, _alice_a, _alice_b, alias_b) = merge_fixture();
        let source_binding = register
            .events()
            .iter()
            .filter_map(|event| event.binding.clone())
            .find(|id| {
                register
                    .binding(id)
                    .is_some_and(|record| record.membership_id == alias_b)
            })
            .unwrap();
        // Quarantine the duplicate's binding before the merge ever runs.
        register
            .transition_binding(
                &adjudicator(),
                &source_binding,
                BindingTransition::Quarantine,
                "pre-merge-quarantine",
            )
            .unwrap();
        assert_eq!(
            register.binding(&source_binding).unwrap().state,
            BindingState::Quarantined
        );
        let record = merge(&mut register, BTreeSet::new());
        // The merge now completes: the source relation is superseded and the already-quarantined
        // binding is left quarantined, keeping its reservation.
        assert_eq!(
            register.membership(&alias_b).unwrap().state,
            MembershipState::Superseded
        );
        assert_eq!(
            register.binding(&source_binding).unwrap().state,
            BindingState::Quarantined
        );
        assert!(
            record
                .bindings
                .iter()
                .any(|entry| entry.origin_binding == source_binding
                    && entry.outcome == MergeBindingOutcome::Quarantined)
        );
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
        register
            .begin_recovery(&controller(), &subject("alice"))
            .unwrap();
        register
            .complete_recovery(&adjudicator(), &subject("alice"))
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

    // Finding 6: recovery completion must journal one membership event per relation whose
    // binding epoch it advances, so the event log can reconstruct those epochs.
    #[test]
    fn recovery_completion_journals_a_binding_epoch_fence_per_membership() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        register
            .begin_recovery(&controller(), &subject("alice"))
            .unwrap();
        register
            .complete_recovery(&adjudicator(), &subject("alice"))
            .unwrap();
        let fences: Vec<_> = register
            .events()
            .iter()
            .filter(|event| {
                matches!(
                    event.kind,
                    IdentityEventKind::MembershipBindingEpochFenced { .. }
                )
            })
            .collect();
        // Exactly one relation was fenced, and its event carries the advanced binding epoch.
        assert_eq!(fences.len(), 1);
        let fence = fences[0];
        assert_eq!(fence.membership.as_ref(), Some(&membership));
        assert_eq!(
            fence.binding_epoch,
            Some(register.membership(&membership).unwrap().binding_epoch)
        );
    }

    // Finding 7: `restore` must reject a snapshot that violates an invariant a live register
    // maintains, and it must refuse a counter parked at its ceiling.
    #[test]
    fn restore_refuses_snapshots_that_violate_invariants() {
        let (mut register, _a, _b, _c) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        let snapshot = serde_json::to_value(&register).unwrap();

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

    // Finding 7: ordinal allocation must refuse at the ceiling rather than wrapping or panicking.
    #[test]
    fn binding_ordinal_allocation_refuses_at_the_ceiling() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        // Park the binding counter one below its ceiling; the snapshot is otherwise valid.
        let mut snapshot = serde_json::to_value(&register).unwrap();
        snapshot["next_binding_ordinal"] = serde_json::json!(u64::MAX - 1);
        let mut register =
            IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        // The first allocation consumes u64::MAX - 1 and leaves the counter at the ceiling.
        register
            .link_binding(
                &controller(),
                &subject("alice"),
                &application(APP_A),
                &authenticated(
                    account_key(APP_A, "user-ceiling-1"),
                    APP_A,
                    ProofClass::ApplicationCredential,
                ),
            )
            .unwrap();
        // The next allocation would overflow, so it refuses instead of wrapping.
        assert_eq!(
            register
                .link_binding(
                    &controller(),
                    &subject("alice"),
                    &application(APP_A),
                    &authenticated(
                        account_key(APP_A, "user-ceiling-2"),
                        APP_A,
                        ProofClass::ApplicationCredential,
                    ),
                )
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached { counter: "binding" }
        );
    }
}
