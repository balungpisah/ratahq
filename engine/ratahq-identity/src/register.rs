//! The Identity owner's aggregate: ceremonies, lifecycle, resolution, merge, and repair.
//!
//! [`IdentityRegister`] is the singular writer for person records, application memberships,
//! and bindings. Every command checks a bootstrap-minted [`crate::capability::RoleCapability`]
//! (see the crate-level "THE IN-PROCESS TRUST BOUNDARY" section), revalidates the
//! registry-resolved tenant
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
//! key if the key is free and the membership still admits attachment (departure has not
//! committed) — and stops. Reactivation is
//! [`IdentityRegister::transition_membership`] with [`MembershipTransition::Reactivate`],
//! which exists only for `suspended` and requires the adjudicator role.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::{OperatorPrincipal, SubjectId};
use serde::{Deserialize, Serialize};

use crate::{
    capability::{ConstitutionalBootstrap, RoleCapability, require_capability},
    domain::{
        ApplicationAccountRef, ApplicationId, AuthenticatedPrincipal, BindingId, BindingKey,
        HandleDerivationKey, MembershipHandle, MembershipId, NamespaceVersion,
        ParticipationEpochId, ProofClass, ProviderAdapter, ProviderAdapterConfig, ProviderIssuer,
        ProviderKind, ProviderSubject, ResolutionCaseId, StoredProviderAdapter, TenantId,
    },
    error::{IdentityError, REASON_INFLUENCE_SUBJECT_UNKNOWN},
    event::{DependencyFence, IdentityActorRole, IdentityEvent, IdentityEventKind},
    membership::{
        ApplicationMembershipView, BindingCause, BindingRecord, BindingState, BindingTransition,
        CreationRoute, MembershipRecord, MembershipState, MembershipTransition,
        StoredBindingRecord, next_binding_state, next_membership_state,
    },
    person::{
        ControlState, ParticipationEpochRecord, ParticipationEpochStatus, PersonDisposition,
        PersonRecord, PortableInfluenceEligibility, ResolutionState, StoredPersonRecord,
        UncertaintyState,
    },
    snapshot::{SealedRegisterSnapshot, SnapshotSigner, SnapshotVerifyingKey},
};

/// Every monotonic counter in this aggregate is bounded below `u64::MAX`. Restore refuses a
/// counter parked at the ceiling, so producers refuse the advance that would publish
/// unrestorable `MAX`. Every advance is `checked_add`-guarded and pre-validated before any
/// mutation, so no command can panic, wrap to a reused value, leave a partial mutation behind
/// on overflow, or seal a snapshot that cannot restart.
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
/// [`HandleDerivationKey`]. That payload is the custody envelope: snapshot signing proves
/// integrity of the bytes, not confidentiality, and a store adapter must hold it under
/// approved custody and must never expose the register's serialized form to an application;
/// the application-facing forms are [`ApplicationMembershipView`] and [`ResolutionOutcome`].
/// `Debug` of the key (and of a sealed snapshot) redacts the secret so logs cannot print it.
///
/// It deliberately does not derive `Deserialize`. A derived deserializer would trust arbitrary
/// bytes to reconstruct the live aggregate, letting a crafted snapshot install duplicate or
/// dangling reservations, a `next_membership_ordinal` of `u64::MAX`, or a live binding carrying
/// a forged external key. Rehydration goes through [`IdentityRegister::restore_sealed`], which rebuilds
/// the aggregate from the crate-private snapshot and rechecks the STRUCTURAL invariants listed
/// on that method before returning it. That is not a proof of historical truth — see `restore`.
/// It keeps `Serialize` so a store adapter can still journal the register.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct IdentityRegister {
    operator: OperatorPrincipal,
    #[serde(serialize_with = "crate::domain::serialize_handle_derivation_key")]
    handle_key: HandleDerivationKey,
    applications: BTreeMap<ApplicationId, TenantId>,
    /// `provider_kind|canonical_issuer -> adapter`. Registered configuration: a login can only
    /// name an adapter that a privileged actor put here, so the namespace scope kind, sector,
    /// and canonicalization version are never a caller's choice.
    provider_adapters: BTreeMap<String, ProviderAdapter>,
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

impl IdentityRegister {
    pub fn new(
        operator: OperatorPrincipal,
        handle_key: HandleDerivationKey,
    ) -> (Self, ConstitutionalBootstrap) {
        let register = Self {
            operator,
            handle_key,
            applications: BTreeMap::new(),
            provider_adapters: BTreeMap::new(),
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
        };
        (register, ConstitutionalBootstrap::new())
    }

    /// Seal the register for persistence under a custody-held signing key.
    ///
    /// The sealed bytes include the handle-derivation key in plaintext. The signature proves
    /// integrity, not confidentiality; the store adapter is the custody boundary.
    pub fn seal(&self, signer: &SnapshotSigner) -> Result<SealedRegisterSnapshot, IdentityError> {
        let snapshot =
            serde_json::to_vec(self).map_err(|error| IdentityError::RecordSerialization {
                reason: error.to_string(),
            })?;
        Ok(SealedRegisterSnapshot {
            snapshot: snapshot.clone(),
            signature_hex: signer.sign_snapshot(&snapshot),
        })
    }

    /// Rehydrate a register from a signed snapshot.
    ///
    /// Verifies the domain-separated ed25519 signature, then runs the same structural
    /// revalidation as [`Self::restore`]. Public callers must use this path; unsealed bytes are
    /// accepted only through the crate-private restore helper used in tests.
    pub fn restore_sealed(
        sealed: &SealedRegisterSnapshot,
        verifying_key: &SnapshotVerifyingKey,
    ) -> Result<Self, IdentityError> {
        if sealed.signature_hex.is_empty() {
            return Err(IdentityError::SnapshotSignatureInvalid {
                detail: "signature is missing".to_owned(),
            });
        }
        verifying_key.verify_snapshot(&sealed.snapshot, &sealed.signature_hex)?;
        Self::restore(&sealed.snapshot)
    }

    /// Rehydrate a register from unsealed bytes. Crate-private: tests and [`Self::restore_sealed`].
    pub(crate) fn restore(serialized: &[u8]) -> Result<Self, IdentityError> {
        let snapshot: RegisterSnapshot = serde_json::from_slice(serialized).map_err(|error| {
            IdentityError::RecordSerialization {
                reason: error.to_string(),
            }
        })?;
        let register = Self {
            operator: snapshot.operator,
            handle_key: snapshot.handle_key,
            applications: snapshot.applications,
            provider_adapters: snapshot
                .provider_adapters
                .into_iter()
                .map(|(key, adapter)| (key, adapter.into_adapter()))
                .collect(),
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
        };
        register.validate_invariants()?;
        Ok(register)
    }

    /// Recheck every structural invariant a live register maintains. Called by [`Self::restore`]
    /// so that no rehydrated snapshot can smuggle in state the command methods would never
    /// produce.
    fn validate_invariants(&self) -> Result<(), IdentityError> {
        let refuse = |detail: String| Err(IdentityError::RestoreInvariantViolated { detail });

        // EVERY keyed map must be filed under the identity the record carries.
        //
        // The command methods only ever insert `map[record.id] = record`, so key and record
        // agree by construction. Nothing re-established that after deserialization: the
        // validator iterated `values()` and never compared a key to its record's own
        // identifier, so a snapshot could file `alice`'s person record under the key `mallory`
        // and every subsequent lookup — `persons.get(&membership.subject)`,
        // `memberships.get(id)`, `bindings.get(id)`, `merges.get(&case)` — would answer with a
        // record that names a different subject, membership, binding, or case than the one
        // asked for. That is a whole class of identity substitution reachable purely from
        // bytes, so every keyed map is checked here, not only the ones whose keys happen to be
        // derived strings (`pair_reservations`, `key_reservations`, `provider_adapters`,
        // checked further down).
        for (subject, person) in &self.persons {
            if &person.subject != subject {
                return refuse(format!(
                    "person filed under {subject} carries subject {}",
                    person.subject
                ));
            }
        }
        for (membership_id, membership) in &self.memberships {
            if &membership.membership_id != membership_id {
                return refuse(format!(
                    "membership filed under {membership_id} carries membership {}",
                    membership.membership_id
                ));
            }
        }
        for (binding_id, binding) in &self.bindings {
            if &binding.binding_id != binding_id {
                return refuse(format!(
                    "binding filed under {binding_id} carries binding {}",
                    binding.binding_id
                ));
            }
        }
        for (case, merge) in &self.merges {
            if &merge.case != case {
                return refuse(format!(
                    "merge record filed under {case} carries case {}",
                    merge.case
                ));
            }
        }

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

        // EVERY monotonic counter, not only the three allocators. A person epoch, participation
        // ordinal, membership epoch, binding epoch, binding revision, or rejoin ordinal parked at
        // `u64::MAX` would make the next advance of that counter overflow. Before this check a
        // crafted snapshot could park a person epoch at the ceiling and then panic (debug) or
        // wrap (release) inside `complete_recovery`, after that command had already mutated
        // control state — a partial mutation reachable purely from bytes.
        for person in self.persons.values() {
            for (name, counter) in [
                ("person_epoch", person.person_epoch),
                ("participation ordinal", person.participation.ordinal),
            ] {
                if counter == u64::MAX {
                    return refuse(format!(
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
                    return refuse(format!(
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
                    return refuse(format!(
                        "binding {}'s {name} is parked at its ceiling",
                        binding.binding_id
                    ));
                }
            }
        }

        // Every registered adapter must be filed under its own identity, so a snapshot cannot
        // present an adapter under a key that names a different provider and have a login for
        // that provider mint keys in this one's namespace.
        for (key, adapter) in &self.provider_adapters {
            if &adapter.own_registry_key() != key {
                return refuse(format!(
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
                return refuse(format!(
                    "provider adapter {key} would be refused by its own registration validator"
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

        // Every membership names a known person, its handle is exactly the one the register's
        // own deriver would produce from its key, that handle is globally unique, and the
        // issued-handle set is exactly the set of membership handles.
        //
        // Re-DERIVING is the load-bearing part. Checking only that a handle appears in
        // `issued_handles` accepted any hand-crafted 32-hex string as long as the snapshot also
        // listed it, and two memberships could carry the same one; a handle is supposed to be a
        // never-reassigned per-application address, so both were non-reassignment defects that
        // a snapshot could install without the command methods ever agreeing to them.
        let mut seen_handles: BTreeSet<&MembershipHandle> = BTreeSet::new();
        for membership in self.memberships.values() {
            if !self.persons.contains_key(&membership.subject) {
                return refuse(format!(
                    "membership {} names unknown subject {}",
                    membership.membership_id, membership.subject
                ));
            }
            if let Err(error) = self.revalidate_tenant(membership) {
                return refuse(format!(
                    "membership {} tenant does not match the registered application: {error}",
                    membership.membership_id
                ));
            }
            let expected = MembershipHandle::derive(
                &self.handle_key,
                &membership.application,
                &membership.membership_id,
                membership.rejoin_ordinal,
            );
            if membership.handle != expected {
                return refuse(format!(
                    "membership {}'s handle is not the one derived from its own key",
                    membership.membership_id
                ));
            }
            if !seen_handles.insert(&membership.handle) {
                return refuse(format!(
                    "membership {} shares its handle with another membership",
                    membership.membership_id
                ));
            }
            if !self.issued_handles.contains(&membership.handle) {
                return refuse(format!(
                    "membership {}'s handle is not in the issued-handle set",
                    membership.membership_id
                ));
            }
        }
        if self.issued_handles.len() != seen_handles.len() {
            return refuse(format!(
                "the issued-handle set holds {} handles but {} memberships exist; a handle was \
                 issued to no membership or withdrawn from one",
                self.issued_handles.len(),
                seen_handles.len()
            ));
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
        cap: &RoleCapability,
        application: ApplicationId,
        tenant: TenantId,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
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
        // Journal budget proved BEFORE the registry fact is installed: a sequence-ceiling
        // refusal must not leave an application registered that was never journalled.
        self.require_sequence_headroom(1)?;
        self.applications
            .insert(application.clone(), tenant.clone());
        self.append(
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
    }

    fn owning_tenant(&self, application: &ApplicationId) -> Result<TenantId, IdentityError> {
        self.applications.get(application).cloned().ok_or_else(|| {
            IdentityError::ApplicationNotRegistered {
                application: application.to_string(),
            }
        })
    }

    // -----------------------------------------------------------------------------------
    // Provider adapters: registered, validated configuration
    // -----------------------------------------------------------------------------------

    /// Register one versioned provider adapter from a declared configuration.
    ///
    /// This is the ONLY way a [`ProviderAdapter`] comes into existence, and only the tenant
    /// administrator or the constitutional policy authority may do it. A caller cannot declare
    /// its own namespace scope kind, sector, canonical issuer, or canonicalization version and
    /// then mint a key in it: it can only use an adapter someone with that authority already
    /// put here. Re-registering the same (kind, issuer) is refused — a namespace change is a
    /// version advance through [`Self::advance_provider_namespace_version`], never a silent
    /// overwrite that would retarget every key minted under the old declaration.
    pub fn register_provider_adapter(
        &mut self,
        cap: &RoleCapability,
        config: ProviderAdapterConfig,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[
                IdentityActorRole::TenantAdministrator,
                IdentityActorRole::ConstitutionalPolicyAuthority,
            ],
            "register-provider-adapter",
        )?;
        let adapter = ProviderAdapter::from_config(config)?;
        let key = adapter.own_registry_key();
        if self.provider_adapters.contains_key(&key) {
            return Err(IdentityError::ProviderAdapterAlreadyRegistered {
                provider_kind: adapter.provider_kind().to_string(),
                canonical_issuer: adapter.canonical_issuer().to_string(),
            });
        }
        self.provider_adapters.insert(key, adapter);
        Ok(())
    }

    /// Advance a registered adapter's canonicalization version, as provider-subject recycling
    /// or a namespace change requires. Keys minted before and after are different keys, so the
    /// old reservation is never silently reused by a new controller.
    pub fn advance_provider_namespace_version(
        &mut self,
        cap: &RoleCapability,
        provider_kind: &ProviderKind,
        canonical_issuer: &ProviderIssuer,
        namespace_version: NamespaceVersion,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[
                IdentityActorRole::TenantAdministrator,
                IdentityActorRole::ConstitutionalPolicyAuthority,
            ],
            "advance-provider-namespace-version",
        )?;
        let key = ProviderAdapter::registry_key(provider_kind, canonical_issuer);
        let adapter = self.provider_adapters.get(&key).ok_or_else(|| {
            IdentityError::ProviderAdapterNotRegistered {
                provider_kind: provider_kind.to_string(),
                canonical_issuer: canonical_issuer.to_string(),
            }
        })?;
        let advanced = adapter.with_namespace_version(namespace_version);
        self.provider_adapters.insert(key, advanced);
        Ok(())
    }

    /// The registered adapter for one provider, if any. Read-only: a caller can look at the
    /// declaration but cannot construct, mutate, or re-version one through this handle.
    pub fn provider_adapter(
        &self,
        provider_kind: &ProviderKind,
        canonical_issuer: &ProviderIssuer,
    ) -> Option<&ProviderAdapter> {
        self.provider_adapters.get(&ProviderAdapter::registry_key(
            provider_kind,
            canonical_issuer,
        ))
    }

    fn require_provider_adapter(
        &self,
        provider_kind: &ProviderKind,
        canonical_issuer: &ProviderIssuer,
    ) -> Result<&ProviderAdapter, IdentityError> {
        self.provider_adapter(provider_kind, canonical_issuer)
            .ok_or_else(|| IdentityError::ProviderAdapterNotRegistered {
                provider_kind: provider_kind.to_string(),
                canonical_issuer: canonical_issuer.to_string(),
            })
    }

    // -----------------------------------------------------------------------------------
    // Authentication mints: the only public way to obtain an AuthenticatedPrincipal
    // -----------------------------------------------------------------------------------

    /// Mint the login result of a provider assertion, in the namespace the REGISTERED adapter
    /// chose.
    ///
    /// Every input the caller supplies is either checked against register-held state or is not
    /// namespace-bearing: the adapter must be registered, the application must carry a
    /// registry-consumed owning tenant, and the tenant used for a `tenant`-scoped namespace is
    /// that resolved tenant rather than one the caller named. The caller therefore cannot pick
    /// the issuer, the scope kind, the sector, or the version.
    ///
    /// What this does NOT establish is that the provider ever spoke: no signature, token,
    /// nonce, or issuer metadata is verified anywhere in this crate. See the module docs — that
    /// is the honest residual trust assumption at the true boundary, and it belongs to a
    /// verifying authenticator that does not exist yet.
    pub fn authenticate_provider_assertion(
        &self,
        cap: &RoleCapability,
        provider_kind: &ProviderKind,
        canonical_issuer: &ProviderIssuer,
        application: &ApplicationId,
        provider_subject: ProviderSubject,
    ) -> Result<AuthenticatedPrincipal, IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::SubjectController],
            "authenticate-provider-assertion",
        )?;
        let tenant = self.owning_tenant(application)?;
        let adapter = self.require_provider_adapter(provider_kind, canonical_issuer)?;
        let principal = adapter.principal(&tenant, application, provider_subject)?;
        Ok(AuthenticatedPrincipal::from_provider_assertion(
            principal,
            application.clone(),
        ))
    }

    /// Mint the login result of an application-local credential, recovery, or invitation check
    /// against one account key.
    ///
    /// The application must carry a registry-consumed owning tenant — a fact only the register
    /// holds — the account must belong to that same application, and a provider-assertion proof
    /// class is refused over an account key, so this mint cannot launder an application account
    /// into a provider assertion.
    ///
    /// The residual trust assumption is the mirror of the provider one: this crate performs no
    /// credential check, no recovery challenge, and no invitation redemption. It records the
    /// class of check a caller asserts it performed.
    pub fn authenticate_account_login(
        &self,
        cap: &RoleCapability,
        account: ApplicationAccountRef,
        application: &ApplicationId,
        proof_class: ProofClass,
    ) -> Result<AuthenticatedPrincipal, IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::SubjectController],
            "authenticate-account-login",
        )?;
        self.owning_tenant(application)?;
        AuthenticatedPrincipal::from_account_login(account, application.clone(), proof_class)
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
    /// one branch is recorded. The whole ceremony runs on a working clone published only on
    /// complete success, and key availability plus every ordinal, epoch, revision, and event
    /// budget is proved before the first mutation.
    pub fn create_or_bind(
        &mut self,
        cap: &RoleCapability,
        request: CreateOrBindRequest,
    ) -> Result<CeremonyRecord, IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::SubjectController],
            "create-or-bind",
        )?;
        request
            .authenticated
            .require_application(&request.application)?;
        let _tenant = self.owning_tenant(&request.application)?;
        let mut working = self.clone();
        let record = working.apply_create_or_bind(cap, request)?;
        *self = working;
        Ok(record)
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
            CeremonyBranch::BindExistingPerson { subject } => {
                self.bind_existing_person(cap, &request, &tenant, subject)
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

    fn bind_existing_person(
        &mut self,
        cap: &RoleCapability,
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

        // The whole ceremony's journal budget, proved before its first mutation: at most one
        // membership creation, one binding, and the ceremony record itself. Over-approximating
        // is deliberate — it can only refuse marginally earlier at the ceiling, never leave a
        // half-written ceremony behind.
        self.require_sequence_headroom(3)?;

        // Create is disjoint: an existing pair-reserving membership is reported, and the
        // presented key is linked if it is free and the membership still admits attachment.
        // Departure has committed at `leaving`, so attach refuses there.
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
                    cap,
                    &existing,
                    request.authenticated.key().clone(),
                    request.authenticated.proof_class(),
                    BindingCause::Link,
                    BindingState::Active,
                )?)
            };
            let outcome = self.outcome_for(&existing);
            self.append(
                cap,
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
            )?;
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

        let presented = request.authenticated.key().canonical();
        if self.key_reservations.contains_key(&presented) {
            return Err(IdentityError::BindingKeyReserved { key: presented });
        }
        let binding_state = if person.uncertainty().is_some() {
            BindingState::Quarantined
        } else {
            BindingState::Active
        };
        let membership =
            self.join_application(cap, &subject, &request.application, request.route)?;
        let binding = self.attach_binding(
            cap,
            &membership,
            request.authenticated.key().clone(),
            request.authenticated.proof_class(),
            binding_cause(request.route),
            binding_state,
        )?;
        let outcome = self.outcome_for(&membership);
        self.append(
            cap,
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
        )?;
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
            restored_by_split: None,
        };
        let uncertainty = person.uncertainty();
        // Person creation, the optional resolution case, the membership, the binding, and the
        // ceremony record — the whole budget proved before the person is installed, so a
        // sequence-ceiling refusal cannot leave a person record behind with no journal.
        self.require_sequence_headroom(if risk.is_some() { 5 } else { 4 })?;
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
        require_capability(
            cap,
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
            cap,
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
    ///
    /// The person and journal counters are preflighted before the state change, so a typed
    /// refusal cannot publish either half of the state-plus-event transaction.
    pub fn activate_participation_epoch(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::ConstitutionalPolicyAuthority],
            "activate-participation-epoch",
        )?;
        self.require_sequence_headroom(1)?;
        let person = self.person_mut(subject)?;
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
        self.append(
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
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::IdentityAdjudicator],
            "canonicalize-person",
        )?;
        self.require_sequence_headroom(1)?;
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
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        person.disposition = PersonDisposition::Canonical;
        person.person_epoch = person_epoch;
        self.append(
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
            "duplicate-review-complete",
            DependencyFence::NONE,
        )?;
        Ok(())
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
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::IdentityAdjudicator],
            "open-resolution-case",
        )?;
        self.require_sequence_headroom(1)?;
        let person = self.person_mut(subject)?;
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
            DuplicateRiskDecision::Contested => ResolutionState::Contested { case: case.clone() },
        };
        person.person_epoch = person_epoch;
        let state = person.resolution.as_token();
        self.append(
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
            "identity-resolution-case-opened",
            DependencyFence::EXHAUSTIVE,
        )?;
        Ok(())
    }

    /// Close the person's open case. The person returns to `settled`; portable influence
    /// becomes available again only if every other predicate also passes.
    ///
    /// The person and journal counters are preflighted before the case change, so a typed
    /// refusal cannot publish either half of the state-plus-event transaction.
    pub fn close_resolution_case(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        case: &ResolutionCaseId,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::IdentityAdjudicator],
            "close-resolution-case",
        )?;
        self.require_sequence_headroom(1)?;
        let person = self.person_mut(subject)?;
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
        self.append(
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
            "identity-resolution-case-closed",
            DependencyFence::EXHAUSTIVE,
        )?;
        Ok(())
    }

    /// Record a compromise of person control: control moves to `compromised`, every
    /// pair-reserving membership is suspended, and every live binding is quarantined under
    /// the exhaustive dependency fence. The whole command runs on a working clone after
    /// preflighting every person/membership/binding epoch, revision, and event budget.
    pub fn record_compromise(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[
                IdentityActorRole::IdentityAdjudicator,
                IdentityActorRole::ConstitutionalPolicyAuthority,
            ],
            "record-compromise",
        )?;
        let mut working = self.clone();
        working.apply_record_compromise(cap, subject, reason_class)?;
        *self = working;
        Ok(())
    }

    fn apply_record_compromise(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        self.preflight_compromise(subject)?;
        let person = self.person_mut(subject)?;
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        let before = person.control;
        person.control = ControlState::Compromised;
        person.person_epoch = person_epoch;
        self.append(
            cap,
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
        )?;
        self.fence_subject(cap, subject, reason_class, true)
    }

    /// Hold control while an independently authenticated recovery is adjudicated.
    ///
    /// This is an administrative Identity-ledger transition, not passkey authentication.
    /// [`RoleCapability`] proves only authority to request this state change; this crate does
    /// not verify a credential or recovery ceremony. An owning service must perform and bind
    /// that authentication before invoking this command. Nothing is restored or reactivated
    /// here.
    ///
    /// The person and journal counters are preflighted before the control change, so a typed
    /// refusal cannot publish either half of the state-plus-event transaction.
    pub fn begin_recovery(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::SubjectController],
            "begin-recovery",
        )?;
        self.require_sequence_headroom(1)?;
        let person = self.person_mut(subject)?;
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        let before = person.control;
        person.control = ControlState::RecoveryHeld;
        person.person_epoch = person_epoch;
        self.append(
            cap,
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
        )?;
        Ok(())
    }

    /// Complete recovery: bounded control is restored through new binding epochs.
    ///
    /// It creates no second person, revives no terminal membership, and reactivates nothing.
    /// A suspended membership stays suspended until a separately authorized reactivation.
    ///
    /// This is an administrative Identity-ledger adjudication, not proof that a passkey or
    /// other authenticator was verified. The adjudicator capability authorizes this ledger
    /// transition only; an owning service must independently verify and bind any required
    /// recovery ceremony before invoking it.
    ///
    /// Recovery mutates one person and every one of its live relations, so it holds the same
    /// all-or-nothing discipline as merge and split: EVERY counter it will advance — the person
    /// epoch and each relation's binding epoch — is validated before the first write, and the
    /// whole command runs on a working clone committed only on full success. Before this,
    /// `binding_epoch += 1` on a snapshot-installed ceiling epoch panicked in debug and wrapped
    /// in release, after person control had already been flipped to `controlled` and its event
    /// journalled — a partial mutation that left the register asserting a control state its own
    /// relations contradicted.
    pub fn complete_recovery(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        let mut working = self.clone();
        working.apply_complete_recovery(cap, subject)?;
        *self = working;
        Ok(())
    }

    fn apply_complete_recovery(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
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
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        // Pre-validate every relation's binding epoch BEFORE the first mutation. One relation at
        // its ceiling refuses the whole recovery rather than fencing some relations and not
        // others.
        let live: Vec<MembershipId> = self
            .memberships
            .values()
            .filter(|membership| {
                &membership.subject == subject && membership.state.is_pair_reserving()
            })
            .map(|membership| membership.membership_id.clone())
            .collect();
        for membership_id in &live {
            let Some(membership) = self.memberships.get(membership_id) else {
                continue;
            };
            checked_advance(membership.binding_epoch, "binding-epoch")?;
        }
        // One control event plus one binding-epoch fence per live relation.
        self.require_sequence_headroom(1 + live.len() as u64)?;

        let person = self.person_mut(subject)?;
        person.control = ControlState::Controlled;
        person.person_epoch = person_epoch;
        self.append(
            cap,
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
        )?;
        // New binding epochs on every live relation: old authenticator state is not current.
        // Each mutation appends its own membership event so the log can reconstruct the binding
        // epoch of every relation rather than inferring it from the person-control change. Every
        // advance below was already proved to fit above, so none of them can fail here.
        for membership_id in live {
            let Some(membership) = self.memberships.get_mut(&membership_id) else {
                continue;
            };
            membership.binding_epoch = checked_advance(membership.binding_epoch, "binding-epoch")?;
            let state = membership.state;
            let binding_epoch = membership.binding_epoch;
            let membership_epoch = membership.membership_epoch;
            let application = membership.application.clone();
            let tenant = membership.tenant.clone();
            self.append(
                cap,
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
            )?;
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
        cap: &RoleCapability,
        membership_id: &MembershipId,
        transition: MembershipTransition,
        reason_class: &str,
    ) -> Result<MembershipState, IdentityError> {
        if matches!(
            transition,
            MembershipTransition::Leave | MembershipTransition::CloseTermination
        ) {
            let mut working = self.clone();
            let after =
                working.apply_leave_or_close(cap, membership_id, transition, reason_class)?;
            *self = working;
            return Ok(after);
        }
        self.apply_single_membership_transition(cap, membership_id, transition, reason_class)
    }

    fn apply_single_membership_transition(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
        transition: MembershipTransition,
        reason_class: &str,
    ) -> Result<MembershipState, IdentityError> {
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
        // Pre-validated: neither an epoch ceiling nor the journal ceiling may be discovered
        // after the state has been written.
        let next_membership_epoch =
            checked_advance(membership.membership_epoch, "membership-epoch")?;
        self.require_sequence_headroom(1)?;
        let membership_mut = self.memberships.get_mut(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        membership_mut.state = after;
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

    fn apply_leave_or_close(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
        transition: MembershipTransition,
        reason_class: &str,
    ) -> Result<MembershipState, IdentityError> {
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
        let live = self.live_bindings_of(membership_id);
        checked_advance(membership.membership_epoch, "membership-epoch")?;
        self.preflight_revoke_bindings(membership_id)?;
        self.require_sequence_headroom(1 + live.len() as u64)?;
        match transition {
            MembershipTransition::CloseTermination => {
                for binding_id in &live {
                    self.transition_binding(
                        cap,
                        binding_id,
                        BindingTransition::Revoke,
                        "departure-fence",
                    )?;
                }
                self.apply_single_membership_transition(
                    cap,
                    membership_id,
                    transition,
                    reason_class,
                )
            }
            MembershipTransition::Leave => {
                let after = self.apply_single_membership_transition(
                    cap,
                    membership_id,
                    transition,
                    reason_class,
                )?;
                for binding_id in &live {
                    self.transition_binding(
                        cap,
                        binding_id,
                        BindingTransition::Revoke,
                        "departure-fence",
                    )?;
                }
                Ok(after)
            }
            _ => Err(IdentityError::InvalidMembershipTransition {
                membership: membership_id.to_string(),
                from: membership.state.as_token(),
                transition: transition.as_token(),
            }),
        }
    }

    /// Commit an authorized terminal departure: `-> leaving`, then every binding is revoked
    /// and every dependency fenced. The person and its memberships in other applications are
    /// untouched. Direct [`MembershipTransition::Leave`] uses the same fence.
    pub fn leave_application(
        &mut self,
        cap: &RoleCapability,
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
            cap,
            &membership_id,
            MembershipTransition::Leave,
            "authorized-departure",
        )?;
        Ok(membership_id)
    }

    /// Close a fenced departure as `terminated`. Remaining live bindings are revoked
    /// atomically with the terminal transition so a leftover attach cannot keep a key.
    pub fn close_departure(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
    ) -> Result<(), IdentityError> {
        self.transition_membership(
            cap,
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
        cap: &RoleCapability,
        subject: &SubjectId,
        application: &ApplicationId,
        authenticated: &AuthenticatedPrincipal,
    ) -> Result<BindingId, IdentityError> {
        require_capability(cap, &[IdentityActorRole::SubjectController], "link")?;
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
            cap,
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
        cap: &RoleCapability,
        binding_id: &BindingId,
    ) -> Result<(), IdentityError> {
        require_capability(cap, &[IdentityActorRole::SubjectController], "unlink")?;
        self.transition_binding(cap, binding_id, BindingTransition::Revoke, "unlinked")
    }

    /// Apply one named binding transition. Terminal binding state is never undone.
    ///
    /// The binding table alone is not the whole legality question. A binding is subordinate to
    /// exactly one membership and can never be more alive than that relation, so a transition
    /// whose result would resolve a login is additionally refused unless the parent membership
    /// still holds its pair reservation and is not on its way out.
    ///
    /// This closes a concrete orphaning path the adversarial review found: `Restore` moved a
    /// quarantined binding back to `active` with no reference to the membership at all, so a
    /// binding under a membership the merge had already superseded could be restored to
    /// `active`. Split then failed to release it — its repair looked only for `quarantined` —
    /// and the key stayed reserved under a dead relation, making the legitimate relink fail
    /// with `BindingKeyReserved`.
    pub fn transition_binding(
        &mut self,
        cap: &RoleCapability,
        binding_id: &BindingId,
        transition: BindingTransition,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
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
        cap: &RoleCapability,
        authorization: MergeAuthorization,
    ) -> Result<MergeRecord, IdentityError> {
        // All-or-nothing. The merge threads many individually authorized transitions together;
        // any one of them may legitimately refuse (an illegal binding transition, a rebind key
        // conflict). Applying to a working clone and committing only on full success guarantees
        // that a refusal partway through mutates nothing, rather than leaving a membership
        // superseded and its pair reservation dropped with no MergeRecord to repair from.
        let mut working = self.clone();
        let record = working.apply_merge(cap, authorization)?;
        *self = working;
        Ok(record)
    }

    fn apply_merge(
        &mut self,
        cap: &RoleCapability,
        authorization: MergeAuthorization,
    ) -> Result<MergeRecord, IdentityError> {
        require_capability(cap, &[IdentityActorRole::IdentityAdjudicator], "merge")?;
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
                cap,
                &source.membership_id,
                MembershipTransition::Supersede,
                "merged-into-continuing-person",
            )?;
            let (outcome, target) = match existing {
                Some(existing_id) => {
                    // The continuing relation stays current with advanced epochs. Nothing is
                    // copied into it.
                    let advanced =
                        self.advance_epochs(cap, &existing_id, "merge-advanced-epochs")?;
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
                        cap,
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
                        cap,
                        &binding_id,
                        BindingTransition::Transfer,
                        "merge-rebind-source",
                    )?;
                    let new_binding = self.attach_binding(
                        cap,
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
                            cap,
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

        // Both person epochs validated before either person is touched.
        let next_duplicate_epoch = self
            .persons
            .get(&duplicate)
            .map(|person| checked_advance(person.person_epoch, "person-epoch"))
            .transpose()?;
        let next_continuing_epoch = self
            .persons
            .get(&continuing)
            .map(|person| checked_advance(person.person_epoch, "person-epoch"))
            .transpose()?;
        if let Some(person) = self.persons.get_mut(&duplicate)
            && let Some(next) = next_duplicate_epoch
        {
            person.disposition = PersonDisposition::Superseded {
                continuing: continuing.clone(),
            };
            person.control = ControlState::Uncontrolled;
            person.resolution = ResolutionState::Settled;
            person.person_epoch = next;
        }
        if let Some(person) = self.persons.get_mut(&continuing)
            && let Some(next) = next_continuing_epoch
        {
            person.person_epoch = next;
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
            cap,
            IdentityEventKind::PersonsMerged { case },
            EventRefs {
                subject: Some(continuing),
                person_epoch: self.persons.get(&duplicate).map(|p| p.person_epoch),
                ..EventRefs::default()
            },
            "adjudicated-same-human",
            DependencyFence::EXHAUSTIVE,
        )?;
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
        cap: &RoleCapability,
        authorization: SplitAuthorization,
    ) -> Result<(), IdentityError> {
        // All-or-nothing, like the merge it repairs: apply on a working clone and commit only
        // on full success, so a refusal during the mutation phase mutates nothing.
        let mut working = self.clone();
        working.apply_split(cap, authorization)?;
        *self = working;
        Ok(())
    }

    fn apply_split(
        &mut self,
        cap: &RoleCapability,
        authorization: SplitAuthorization,
    ) -> Result<(), IdentityError> {
        require_capability(cap, &[IdentityActorRole::IdentityAdjudicator], "split")?;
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
                    self.advance_epochs(cap, &merged.origin_membership, "split-advanced-epochs")?;
                }
                (SplitAssignment::AssignTo { subject }, outcome) => {
                    self.restore_person_for_split(cap, subject, &case)?;
                    let predecessor = match outcome {
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership,
                        } => {
                            self.transition_membership(
                                cap,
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
                        cap,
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
                            cap,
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
                                cap,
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
                            cap,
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
                //
                // The release is keyed on "does it still hold a reservation", NOT on "is it
                // exactly quarantined". Matching only `Quarantined` orphaned the reservation of
                // any binding that had legitimately moved on since the merge, which is the
                // second half of the same defect the membership-state guard in
                // `transition_binding` closes.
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
                            .is_some_and(|record| record.state.holds_reservation())
                    {
                        self.transition_binding(
                            cap,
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
            cap,
            IdentityEventKind::ErroneousMergeSplit { case },
            EventRefs {
                subject: Some(merge.continuing.clone()),
                ..EventRefs::default()
            },
            "erroneous-merge-repaired",
            DependencyFence::EXHAUSTIVE,
        )?;
        Ok(())
    }

    fn restore_person_for_split(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        case: &ResolutionCaseId,
    ) -> Result<(), IdentityError> {
        let person = self.person_mut(subject)?;
        if person.restored_by_split.as_ref() == Some(case) {
            return Ok(());
        }
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        self.require_sequence_headroom(1)?;
        let person = self.person_mut(subject)?;
        let before = person.disposition.as_token();
        person.disposition = PersonDisposition::Canonical;
        // A restored human needs a fresh controller and recovery grant: nothing about control
        // is inherited from the merged record.
        person.control = ControlState::Uncontrolled;
        person.restored_by_split = Some(case.clone());
        person.person_epoch = person_epoch;
        self.append(
            cap,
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
        )?;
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
        cap: &RoleCapability,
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
        // The rejoin ordinal is a monotonic per-(subject, application) counter like any other,
        // and it was the one advance in the crate that was still unchecked. `restore` admits a
        // membership parked at `u64::MAX - 1`, so one legitimate rejoin took the successor to
        // `u64::MAX` and the rejoin after that overflowed — a panic in debug, a wrap to a
        // reused handle-derivation input in release. It is now checked, and the allocation
        // additionally stops one short of the ceiling so the register it produces is still
        // restorable: producers refuse the advance that would park a counter at `u64::MAX`.
        // Both checks run before any mutation, so a ceiling refusal leaves nothing behind.
        let rejoin_ordinal = match self
            .memberships
            .values()
            .filter(|membership| {
                &membership.subject == subject && &membership.application == application
            })
            .map(|membership| membership.rejoin_ordinal)
            .max()
        {
            None => 0,
            Some(highest) => {
                let next = checked_advance(highest, "rejoin-ordinal")?;
                if next == u64::MAX {
                    return Err(IdentityError::OrdinalCeilingReached {
                        counter: "rejoin-ordinal",
                    });
                }
                next
            }
        };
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
        let next_ordinal = checked_advance(ordinal, "membership")?;
        self.require_sequence_headroom(1)?;
        let membership_id = MembershipId::new(format!("mem-{ordinal:012}"))?;
        self.next_membership_ordinal = next_ordinal;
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

    fn attach_binding(
        &mut self,
        cap: &RoleCapability,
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
        if !membership.state.admits_attach_or_restore_binding() {
            return Err(IdentityError::InvalidMembershipTransition {
                membership: membership_id.to_string(),
                from: membership.state.as_token(),
                transition: "attach-binding",
            });
        }
        // Both counters this command advances are validated before either is written.
        let next_binding_epoch = checked_advance(membership.binding_epoch, "binding-epoch")?;
        let ordinal = self.next_binding_ordinal;
        let next_ordinal = checked_advance(ordinal, "binding")?;
        self.require_sequence_headroom(1)?;
        let binding_id = BindingId::new(format!("bnd-{ordinal:012}"))?;
        self.next_binding_ordinal = next_ordinal;
        let membership_mut = self.memberships.get_mut(membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        membership_mut.binding_epoch = next_binding_epoch;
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

    fn fence_subject(
        &mut self,
        cap: &RoleCapability,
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
                cap,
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
                            cap,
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

    /// Prove the journal can absorb `events` more appends BEFORE the command mutates anything.
    ///
    /// The event-sequence ceiling is the one refusal every command shares, and it used to be
    /// discovered inside [`Self::append`] — that is, after the command had already written its
    /// state change. `register_application` installed the `ApplicationId -> TenantId` fact,
    /// then failed the sequence advance, then returned `Err` with the application installed and
    /// nothing journalled; a retry answered `Ok` (the idempotent same-tenant branch) having
    /// never journalled the registration at all. Every mutating command now proves its journal
    /// budget here first, so a ceiling refusal mutates nothing and leaves nothing installed.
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
        self.memberships
            .values()
            .filter(|membership| {
                &membership.subject == subject
                    && next_membership_state(membership.state, MembershipTransition::Suspend)
                        .is_some()
            })
            .map(|membership| {
                let bindings = if quarantine_bindings {
                    self.bindings
                        .values()
                        .filter(|binding| {
                            binding.membership_id == membership.membership_id
                                && binding.state == BindingState::Active
                        })
                        .count() as u64
                } else {
                    0
                };
                1 + bindings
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
        for membership in self.memberships.values().filter(|membership| {
            &membership.subject == subject
                && next_membership_state(membership.state, MembershipTransition::Suspend).is_some()
        }) {
            checked_advance(membership.membership_epoch, "membership-epoch")?;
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
        self.require_sequence_headroom(1 + self.fence_event_budget(subject, true))?;
        Ok(())
    }

    /// Journal one accepted fact.
    ///
    /// It is fallible for one reason only: the monotonic sequence counter is checked rather
    /// than incremented blindly, so the log can never wrap to a reused sequence and make the
    /// journal ambiguous. Every command that appends already returns a typed refusal, every
    /// command pre-validates its journal budget through [`Self::require_sequence_headroom`]
    /// before its first mutation. Multi-record commands (create-or-bind, leave,
    /// close-departure, compromise, merge, split, recovery completion) additionally run on a
    /// working clone, so a ceiling refusal here is a refusal of the whole command rather than a
    /// partial write.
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
        self.events.push(IdentityEvent {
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
        });
        Ok(())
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
        AccountNamespace, ActorRef, ApplicationUserId, NamespaceScopeKind, ProviderAdapterConfig,
    };
    use crate::event::IdentityActor;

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

    const TEST_ACTOR_REF: &str = "actor-1";

    fn test_bootstrap() -> &'static ConstitutionalBootstrap {
        static BOOT: std::sync::OnceLock<ConstitutionalBootstrap> = std::sync::OnceLock::new();
        BOOT.get_or_init(ConstitutionalBootstrap::new)
    }

    fn mint(role: IdentityActorRole) -> RoleCapability {
        test_bootstrap().grant(role, ActorRef::new(TEST_ACTOR_REF).unwrap())
    }

    fn controller() -> RoleCapability {
        mint(IdentityActorRole::SubjectController)
    }

    fn adjudicator() -> RoleCapability {
        mint(IdentityActorRole::IdentityAdjudicator)
    }

    fn policy() -> RoleCapability {
        mint(IdentityActorRole::ConstitutionalPolicyAuthority)
    }

    fn registry() -> RoleCapability {
        mint(IdentityActorRole::TenantAdministrator)
    }

    fn authorized_for(transition: MembershipTransition) -> RoleCapability {
        mint(required_membership_roles(transition)[0])
    }

    struct RegisterHarness {
        register: IdentityRegister,
        _bootstrap: ConstitutionalBootstrap,
    }

    impl RegisterHarness {
        fn new() -> Self {
            let (mut register, bootstrap) = IdentityRegister::new(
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
                .register_provider_adapter(
                    &registry(),
                    ProviderAdapterConfig {
                        provider_kind: provider_kind(),
                        canonical_issuer: provider_issuer(),
                        namespace_scope_kind: NamespaceScopeKind::Application,
                        namespace_version: NamespaceVersion::new("v1").unwrap(),
                        sector: None,
                    },
                )
                .unwrap();
            Self {
                register,
                _bootstrap: bootstrap,
            }
        }

        fn create_or_bind(
            &mut self,
            request: CreateOrBindRequest,
        ) -> Result<CeremonyRecord, IdentityError> {
            self.register.create_or_bind(&controller(), request)
        }
    }

    impl std::ops::Deref for RegisterHarness {
        type Target = IdentityRegister;
        fn deref(&self) -> &Self::Target {
            &self.register
        }
    }

    impl std::ops::DerefMut for RegisterHarness {
        fn deref_mut(&mut self) -> &mut Self::Target {
            &mut self.register
        }
    }

    fn test_snapshot_authority() -> (SnapshotSigner, SnapshotVerifyingKey) {
        let secret = [0x22_u8; 32];
        let signer = SnapshotSigner::from_custody_secret(secret);
        let verifying =
            SnapshotVerifyingKey::from_configured_hex(&signer.verification_key_hex()).unwrap();
        (signer, verifying)
    }

    fn restore_sealed_roundtrip(register: &IdentityRegister) -> IdentityRegister {
        let (signer, verifying) = test_snapshot_authority();
        let sealed = register.seal(&signer).unwrap();
        IdentityRegister::restore_sealed(&sealed, &verifying).unwrap()
    }

    fn restore_patched(
        register: &IdentityRegister,
        patch: impl FnOnce(&mut serde_json::Value),
    ) -> IdentityRegister {
        let mut snapshot = serde_json::to_value(register).unwrap();
        patch(&mut snapshot);
        IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap()
    }

    fn assert_whole_state_eq(left: &IdentityRegister, right: &IdentityRegister) {
        assert_eq!(left, right);
    }

    fn provider_kind() -> ProviderKind {
        ProviderKind::new("oidc").unwrap()
    }

    fn provider_issuer() -> ProviderIssuer {
        ProviderIssuer::new("issuer.example").unwrap()
    }

    fn account_ref(app: &str, user: &str) -> ApplicationAccountRef {
        ApplicationAccountRef::new(
            application(app),
            AccountNamespace::new("local").unwrap(),
            ApplicationUserId::new(user).unwrap(),
            NamespaceVersion::new("v1").unwrap(),
        )
    }

    /// An application-local account key: the direct-signup route. A key on its own confers
    /// nothing; only the register's login mint turns one into an `AuthenticatedPrincipal`.
    fn account_key(app: &str, user: &str) -> BindingKey {
        BindingKey::ApplicationAccount(account_ref(app, user))
    }

    /// The application-local login, minted by the register against its registry-consumed
    /// `ApplicationId -> TenantId` fact.
    fn account_login(
        register: &IdentityRegister,
        app: &str,
        user: &str,
        proof: ProofClass,
    ) -> AuthenticatedPrincipal {
        register
            .authenticate_account_login(
                &controller(),
                account_ref(app, user),
                &application(app),
                proof,
            )
            .unwrap()
    }

    /// The OAuth login, minted by the register through the adapter an operator REGISTERED. The
    /// test can no more choose the namespace tag, sector, issuer, or version than a caller can:
    /// it names a provider and a subject, and the registered declaration decides the rest.
    fn oauth_login(
        register: &IdentityRegister,
        app: &str,
        provider_subject: &str,
    ) -> AuthenticatedPrincipal {
        register
            .authenticate_provider_assertion(
                &controller(),
                &provider_kind(),
                &provider_issuer(),
                &application(app),
                ProviderSubject::new(provider_subject).unwrap(),
            )
            .unwrap()
    }

    /// The key that login reserves, for the resolution-side assertions.
    fn oauth_key(register: &IdentityRegister, app: &str, provider_subject: &str) -> BindingKey {
        oauth_login(register, app, provider_subject).key().clone()
    }

    fn register() -> RegisterHarness {
        RegisterHarness::new()
    }

    /// Direct signup: create a provisional person plus its first provisional membership.
    fn direct_signup(
        harness: &mut RegisterHarness,
        who: &str,
        app: &str,
        user: &str,
    ) -> CeremonyRecord {
        let authenticated = account_login(harness, app, user, ProofClass::ApplicationCredential);
        harness
            .create_or_bind(CreateOrBindRequest {
                authenticated,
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
    fn activate_person(harness: &mut RegisterHarness, who: &str, membership: &MembershipId) {
        harness
            .activate_participation_epoch(&policy(), &subject(who))
            .unwrap();
        harness
            .canonicalize_person(&adjudicator(), &subject(who))
            .unwrap();
        harness
            .transition_membership(
                &controller(),
                membership,
                MembershipTransition::Activate,
                "epoch-activated",
            )
            .unwrap();
    }

    fn settled_person(
        harness: &mut RegisterHarness,
        who: &str,
        app: &str,
        user: &str,
    ) -> MembershipId {
        let record = direct_signup(harness, who, app, user);
        let membership = record.membership.clone().unwrap();
        activate_person(harness, who, &membership);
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
                authenticated: oauth_login(&register, APP_A, "provider-sub-1"),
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
            register.resolve(
                &oauth_key(&register, APP_A, "provider-sub-1"),
                &application(APP_A)
            ),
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
        let record = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: account_login(
                    &register,
                    APP_B,
                    "user-99",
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
                authenticated: account_login(
                    &register,
                    APP_A,
                    "user-2",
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
                &controller(),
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
                authenticated: oauth_login(&register, APP_A, "provider-sub-2"),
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
            register.resolve(
                &oauth_key(&register, APP_A, "provider-sub-2"),
                &application(APP_A)
            ),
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
        let oauth = oauth_login(&register, APP_A, "provider-sub-1");
        let linked = register
            .link_binding(
                &controller(),
                &subject("alice"),
                &application(APP_A),
                &oauth,
            )
            .unwrap();
        assert_eq!(register.binding(&linked).unwrap().cause, BindingCause::Link);
        assert!(matches!(
            register.resolve(
                &oauth_key(&register, APP_A, "provider-sub-1"),
                &application(APP_A)
            ),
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
            register.resolve(
                &oauth_key(&register, APP_A, "provider-sub-1"),
                &application(APP_A)
            ),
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
        let shared = oauth_login(&register, APP_B, "provider-sub-shared");
        register
            .link_binding(
                &controller(),
                &subject("alice"),
                &application(APP_B),
                &shared,
            )
            .unwrap();
        // Bob presents the same exact key in the same application. It is reserved to at most
        // one subject, so the link refuses — and the refusal names only what bob presented,
        // never the canonical subject that holds it.
        let error = register
            .link_binding(&controller(), &subject("bob"), &application(APP_B), &shared)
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
                authenticated: account_login(
                    &register,
                    APP_B,
                    "user-9",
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
                authenticated: account_login(
                    &register,
                    APP_A,
                    "user-1",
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
        let oauth = oauth_login(&register, APP_A, "provider-sub-1");
        let binding = register
            .link_binding(
                &controller(),
                &subject("alice"),
                &application(APP_A),
                &oauth,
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
            register.resolve(
                &oauth_key(&register, APP_A, "provider-sub-1"),
                &application(APP_A)
            ),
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
    fn merge_fixture() -> (RegisterHarness, MembershipId, MembershipId, MembershipId) {
        let mut register = register();
        let alice_a = settled_person(&mut register, "alice", APP_A, "user-1");
        let alice_b = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: account_login(
                    &register,
                    APP_B,
                    "user-1b",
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

    fn merge(harness: &mut RegisterHarness, rebind: BTreeSet<BindingId>) -> MergeRecord {
        harness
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
                .merge_persons(&mint(IdentityActorRole::SupportPersonnel), authorization)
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
                            branch: CeremonyBranch::BindExistingPerson {
                                subject: subject("alice"),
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
                authenticated: account_login(
                    &register,
                    APP_B,
                    "user-9",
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
        let encoded = serde_json::to_vec(&*register).unwrap();
        // The live aggregate no longer derives Deserialize: rehydration goes through `restore`,
        // which revalidates every invariant before returning the register.
        let decoded = restore_sealed_roundtrip(&register);
        assert_eq!(register.register, decoded);
        let tampered = String::from_utf8(encoded)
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
            !implements_deserialize!(PortableInfluenceEligibility),
            "eligibility must be mintable only by a passing predicate"
        );
        assert!(
            !implements_deserialize!(PersonRecord),
            "the eligibility mint's ONLY input must not be parseable either, or the token's \
             own gate is decorative"
        );
        assert!(
            !implements_deserialize!(ParticipationEpochRecord),
            "the active-epoch half of the eligibility predicate must not be parseable"
        );
        assert!(
            !implements_deserialize!(crate::domain::ExternalPrincipalRef),
            "an external key must be mintable only by the provider adapter"
        );
        assert!(
            !implements_deserialize!(ProviderAdapter),
            "the external key mint's own input — the adapter — must be registered, not parsed"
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
        // `ProviderAdapterConfig` is deliberately parseable BECAUSE it is not in a mint
        // position: holding one mints nothing until a privileged actor registers it.
        assert!(implements_deserialize!(MembershipState));
        assert!(implements_deserialize!(ProviderAdapterConfig));
    }

    /// BLOCKER 1. `PortableInfluenceEligibility` was still trivially forgeable: a caller built
    /// a canonical + controlled + settled + active `PersonRecord` — public fields, public
    /// `Deserialize`, no constructor needed — and called the public `influence_eligibility()`
    /// mint on it.
    ///
    /// The record is now the gate. It has no public constructor, `pub(crate)` fields, and no
    /// `Deserialize`; the predicate is `pub(crate)`; and the sole public mint reads a person
    /// the register itself holds. Reverting ANY of those three makes this test fail.
    #[test]
    fn influence_eligibility_can_only_come_from_a_register_held_person() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        // The register-held person passes, and the token names the epoch it was decided under.
        let held = register.influence_eligibility(&subject("alice")).unwrap();
        assert_eq!(held.subject(), &subject("alice"));
        assert_eq!(
            held.person_epoch(),
            register.person(&subject("alice")).unwrap().person_epoch
        );

        // A caller cannot supply its own record: the serialized form of a PASSING record is
        // exactly what a forger would present, and it does not parse back into anything the
        // mint accepts. The public API exposes no `PersonRecord` constructor and no
        // record-taking eligibility mint at all.
        let passing = serde_json::to_string(register.person(&subject("alice")).unwrap()).unwrap();
        assert!(passing.contains("canonical"), "{passing}");
        assert!(!implements_deserialize!(PersonRecord));

        // And the mint is a real check, not a formality: it refuses for a subject the register
        // does not hold, and it stops passing the moment the held record stops qualifying.
        assert_eq!(
            register
                .influence_eligibility(&subject("nobody-the-register-holds"))
                .unwrap_err(),
            IdentityError::InfluenceIneligible {
                subject: "nobody-the-register-holds".into(),
                reason_class: REASON_INFLUENCE_SUBJECT_UNKNOWN,
            }
        );
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        assert!(register.influence_eligibility(&subject("alice")).is_err());
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Suspended
        );
    }

    /// BLOCKER 2. `ProviderAdapter` derived `Deserialize` with all fields public, so a caller
    /// picked its own namespace scope kind, issuer, and version, called `principal`, and fed
    /// the result to the public `from_provider_assertion` mint. `from_account_login` likewise
    /// took a caller-chosen credential class over a caller-built key with no register-held
    /// input at all.
    ///
    /// Both mints are now `pub(crate)` behind register methods that require register-held
    /// state: a REGISTERED adapter, and the registry-consumed `ApplicationId -> TenantId` fact.
    #[test]
    fn both_login_mints_require_state_only_the_register_holds() {
        let mut register = register();

        // An unregistered provider mints nothing, however well-formed the request looks.
        assert_eq!(
            register
                .authenticate_provider_assertion(
                    &controller(),
                    &ProviderKind::new("oidc").unwrap(),
                    &ProviderIssuer::new("attacker.example").unwrap(),
                    &application(APP_A),
                    ProviderSubject::new("provider-sub-1").unwrap(),
                )
                .unwrap_err(),
            IdentityError::ProviderAdapterNotRegistered {
                provider_kind: "oidc".into(),
                canonical_issuer: "attacker.example".into(),
            }
        );
        // Nor does an unregistered application, on either route.
        for error in [
            register
                .authenticate_provider_assertion(
                    &controller(),
                    &provider_kind(),
                    &provider_issuer(),
                    &application("app-three"),
                    ProviderSubject::new("provider-sub-1").unwrap(),
                )
                .unwrap_err(),
            register
                .authenticate_account_login(
                    &controller(),
                    account_ref("app-three", "user-1"),
                    &application("app-three"),
                    ProofClass::ApplicationCredential,
                )
                .unwrap_err(),
        ] {
            assert!(matches!(
                error,
                IdentityError::ApplicationNotRegistered { .. }
            ));
        }

        // Registration is privileged. An ordinary subject controller cannot declare a namespace
        // into existence and then mint in it.
        let attacker_config = ProviderAdapterConfig {
            provider_kind: provider_kind(),
            canonical_issuer: ProviderIssuer::new("attacker.example").unwrap(),
            namespace_scope_kind: NamespaceScopeKind::ProviderPublic,
            namespace_version: NamespaceVersion::new("v1").unwrap(),
            sector: None,
        };
        assert!(matches!(
            register
                .register_provider_adapter(&controller(), attacker_config.clone())
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));

        // The registered declaration — not the caller — decides the namespace. The caller named
        // only a provider and a subject, yet the key is application-scoped at v1 because that is
        // what the operator registered.
        let key = oauth_login(&register, APP_A, "provider-sub-1")
            .key()
            .clone();
        assert_eq!(
            key.canonical(),
            "external|oidc|issuer.example|application|app-one|provider-sub-1|v1"
        );

        // A registered adapter cannot be silently re-declared out from under the keys minted in
        // its namespace; re-registration refuses and re-versioning is an explicit command.
        assert!(matches!(
            register
                .register_provider_adapter(
                    &registry(),
                    ProviderAdapterConfig {
                        provider_kind: provider_kind(),
                        canonical_issuer: provider_issuer(),
                        namespace_scope_kind: NamespaceScopeKind::ProviderPublic,
                        namespace_version: NamespaceVersion::new("v9").unwrap(),
                        sector: None,
                    },
                )
                .unwrap_err(),
            IdentityError::ProviderAdapterAlreadyRegistered { .. }
        ));
        assert!(matches!(
            register
                .advance_provider_namespace_version(
                    &controller(),
                    &provider_kind(),
                    &provider_issuer(),
                    NamespaceVersion::new("v2").unwrap(),
                )
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));
        register
            .advance_provider_namespace_version(
                &registry(),
                &provider_kind(),
                &provider_issuer(),
                NamespaceVersion::new("v2").unwrap(),
            )
            .unwrap();
        // The same provider subject after the advance is a DIFFERENT key, so the old
        // reservation is never silently reused by a new controller.
        let advanced = oauth_login(&register, APP_A, "provider-sub-1")
            .key()
            .clone();
        assert_ne!(advanced.canonical(), key.canonical());
        assert_eq!(
            advanced.canonical(),
            "external|oidc|issuer.example|application|app-one|provider-sub-1|v2"
        );

        // The account route's own register-held input: the account must belong to the
        // application the login is scoped to, so one application's account is not another's.
        assert!(matches!(
            register
                .authenticate_account_login(
                    &controller(),
                    account_ref(APP_A, "user-1"),
                    &application(APP_B),
                    ProofClass::ApplicationCredential,
                )
                .unwrap_err(),
            IdentityError::ApplicationScopeMismatch { .. }
        ));
        // And a provider-assertion class still cannot be laundered over an account key.
        assert!(
            register
                .authenticate_account_login(
                    &controller(),
                    account_ref(APP_A, "user-1"),
                    &application(APP_A),
                    ProofClass::ProviderAssertion,
                )
                .is_err()
        );
    }

    /// A merge that refuses PARTWAY THROUGH must leave the register byte-identical.
    ///
    /// The old version of this test only walked the success path, so the review called it
    /// vacuous: deleting the working-clone rollback would not have failed it. This one drives a
    /// merge that supersedes its first source relation, advances the continuing relation's
    /// epochs, and only then hits the "continuing pair reservation is leaving" refusal on the
    /// second relation — exactly the shape that used to leave a relation superseded with its
    /// pair reservation dropped and no `MergeRecord` to repair from.
    #[test]
    fn a_merge_that_refuses_partway_through_rolls_back_completely() {
        let mut register = register();
        // The continuing human holds a relation in both applications.
        let alice_a = settled_person(&mut register, "alice", APP_A, "user-1a");
        let alice_b = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: account_login(
                    &register,
                    APP_B,
                    "user-1b",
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
        // The duplicate holds one in each too. APP_A is created first, so the merge processes
        // it first and the refusal lands on the SECOND relation, after real mutation.
        let alias_a = settled_person(&mut register, "alias", APP_A, "user-2a");
        let alias_b = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: account_login(
                    &register,
                    APP_B,
                    "user-2b",
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_B),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::BindExistingPerson {
                    subject: subject("alias"),
                },
            })
            .unwrap()
            .membership
            .unwrap();
        assert!(alias_a < alias_b, "APP_A relation must be processed first");
        // The continuing human's APP_B relation commits to departure. The merge cannot fold a
        // leaving relation, but it only discovers that on the second iteration.
        register
            .transition_membership(
                &controller(),
                &alice_b,
                MembershipTransition::Leave,
                "authorized-departure",
            )
            .unwrap();
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
            )
            .unwrap();

        let before = serde_json::to_vec(&*register).unwrap();
        let error = register
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case("case-merge"),
                    continuing: subject("alice"),
                    duplicate: subject("alias"),
                    rebind: BTreeSet::new(),
                },
            )
            .unwrap_err();
        assert!(matches!(error, IdentityError::MergeCaseRefused { .. }));

        // Nothing moved: not the state it had already superseded, not the epochs it had already
        // advanced, not the pair reservation it had already dropped, and not the event log.
        assert_eq!(serde_json::to_vec(&*register).unwrap(), before);
        assert_eq!(
            register.membership(&alias_a).unwrap().state,
            MembershipState::Active
        );
        assert!(
            register
                .pair_reserving_membership(&subject("alias"), &application(APP_A))
                .is_some()
        );
        assert_eq!(register.membership(&alice_a).unwrap().membership_epoch, 2);
        assert!(register.merge_record(&case("case-merge")).is_none());

        // And the same merge succeeds once the obstruction is gone, proving the refusal was the
        // guard and not a broken fixture.
        register.close_departure(&controller(), &alice_b).unwrap();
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
                .is_ok()
        );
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
            .link_binding(
                &controller(),
                &subject("alice"),
                &application(APP_A),
                &login_one,
            )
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
                .link_binding(
                    &controller(),
                    &subject("alice"),
                    &application(APP_A),
                    &login_two,
                )
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached { counter: "binding" }
        );
    }

    /// MAJOR 3. Split still orphaned a reservation. `transition_binding(Restore)` validated the
    /// binding table and nothing else, so a binding whose membership the merge had already
    /// superseded could be restored to `active`; split's repair then looked only for
    /// `quarantined` and left the key reserved under a dead relation, so the legitimate relink
    /// failed with `BindingKeyReserved`.
    ///
    /// Both halves are fixed: the restore is refused outright, and split releases whatever
    /// still holds a reservation. Removing either guard makes this test fail.
    #[test]
    fn a_split_never_orphans_a_reservation_under_a_dead_relation() {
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
        let reserved_key = register.binding(&source_binding).unwrap().key.clone();
        merge(&mut register, BTreeSet::new());
        // After the merge the relation is superseded and its binding is quarantined but still
        // holds the reservation, which is the point of quarantine.
        assert_eq!(
            register.membership(&alias_b).unwrap().state,
            MembershipState::Superseded
        );
        assert_eq!(
            register.binding(&source_binding).unwrap().state,
            BindingState::Quarantined
        );

        // Half one: the binding cannot be walked back to `active` under a superseded relation.
        // A binding is subordinate to its membership and can never be more alive than it.
        assert_eq!(
            register
                .transition_binding(
                    &adjudicator(),
                    &source_binding,
                    BindingTransition::Restore,
                    "review-cleared",
                )
                .unwrap_err(),
            IdentityError::BindingMembershipStateIllegal {
                binding: source_binding.to_string(),
                membership: alias_b.to_string(),
                membership_state: "superseded",
                transition: "restore",
            }
        );

        // Half two: the split releases it, so the restored human can prove the key again.
        let alice_origin = register
            .merge_record(&case("case-merge"))
            .unwrap()
            .memberships
            .iter()
            .find(|merged| merged.origin_subject == subject("alice"))
            .unwrap()
            .origin_membership
            .clone();
        register
            .split_merge(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments: BTreeMap::from([
                        (
                            alias_b.clone(),
                            SplitAssignment::AssignTo {
                                subject: subject("alias"),
                            },
                        ),
                        (
                            alice_origin,
                            SplitAssignment::RemainsWith {
                                subject: subject("alice"),
                            },
                        ),
                    ]),
                },
            )
            .unwrap();
        assert!(
            register
                .binding(&source_binding)
                .unwrap()
                .state
                .is_terminal(),
            "the reattributed binding must not keep holding the reservation"
        );
        // The reservation is genuinely free: the key resolves as unbound and a fresh binding
        // for it succeeds rather than refusing with BindingKeyReserved.
        assert_eq!(
            register.resolve(&reserved_key, &application(APP_B)),
            Ok(ResolutionOutcome::Unbound)
        );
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

    /// MAJOR 5. `restore` admitted ceiling epochs, and `complete_recovery` then appended the
    /// person event and flipped control to `controlled` before running `binding_epoch += 1`,
    /// which panicked in debug and wrapped in release — a partial mutation reachable from bytes.
    ///
    /// Every counter is now validated at restore, and recovery pre-validates every advance it
    /// will make before the first write and commits on a working clone.
    #[test]
    fn recovery_refuses_all_or_nothing_at_a_ceiling_binding_epoch() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .begin_recovery(&controller(), &subject("alice"))
            .unwrap();

        // A ceiling binding epoch is refused at restore outright.
        let mut snapshot = serde_json::to_value(&*register).unwrap();
        snapshot["memberships"][membership.as_str()]["binding_epoch"] = serde_json::json!(u64::MAX);
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // One below the reserved ceiling is legitimate state, and recovery's FIRST completion
        // consumes it to `MAX - 1`. The second relation-fencing advance would publish
        // unrestorable `MAX`, so the whole command refuses.
        snapshot["memberships"][membership.as_str()]["binding_epoch"] =
            serde_json::json!(u64::MAX - 2);
        register.register =
            IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        register
            .complete_recovery(&adjudicator(), &subject("alice"))
            .unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().binding_epoch,
            u64::MAX - 1
        );

        let before = serde_json::to_vec(&*register).unwrap();
        register
            .begin_recovery(&controller(), &subject("alice"))
            .unwrap();
        let control_before = register.person(&subject("alice")).unwrap().control;
        let staged = serde_json::to_vec(&*register).unwrap();
        assert_ne!(staged, before);
        assert_eq!(
            register
                .complete_recovery(&adjudicator(), &subject("alice"))
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "binding-epoch"
            }
        );
        // ALL of nothing: control was not flipped, no event was journalled, and the aggregate is
        // byte-identical to the moment before the refused command.
        assert_eq!(
            register.person(&subject("alice")).unwrap().control,
            control_before
        );
        assert_eq!(serde_json::to_vec(&*register).unwrap(), staged);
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
                .close_resolution_case(&adjudicator(), &subject("alice"), &case("case-1"))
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

    /// A departed relation: the membership is `terminated` and its binding `revoked`, so
    /// neither holds a reservation and neither is reachable through `pair_reservations` or
    /// `key_reservations`. That is exactly the shape in which a key/record identity mismatch
    /// escapes every OTHER structural check, which is why the map-key test uses it.
    fn departed_fixture() -> (RegisterHarness, MembershipId, BindingId) {
        let mut register = register();
        let record = direct_signup(&mut register, "alice", APP_A, "user-1");
        let membership = record.membership.clone().unwrap();
        let binding = record.binding.clone().unwrap();
        activate_person(&mut register, "alice", &membership);
        register
            .leave_application(&controller(), &subject("alice"), &application(APP_A))
            .unwrap();
        register
            .close_departure(&controller(), &membership)
            .unwrap();
        (register, membership, binding)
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
        let authenticated = account_login(
            &register,
            APP_A,
            "user-1",
            ProofClass::ApplicationCredential,
        );
        assert_eq!(
            register
                .create_or_bind(CreateOrBindRequest {
                    authenticated,
                    application: application(APP_A),
                    route: CreationRoute::DirectSignup,
                    branch: CeremonyBranch::BindExistingPerson {
                        subject: subject("alice"),
                    },
                })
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
                .link_binding(
                    &controller(),
                    &subject("alice"),
                    &application(APP_A),
                    &login_nine,
                )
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
        let cap = bootstrap.grant(IdentityActorRole::SubjectController, forged_actor.actor_ref);
        assert!(
            require_capability(
                &cap,
                &[IdentityActorRole::TenantAdministrator],
                "register-application"
            )
            .is_err()
        );
        let admin_cap = bootstrap.grant(
            IdentityActorRole::TenantAdministrator,
            ActorRef::new(TEST_ACTOR_REF).unwrap(),
        );
        assert_eq!(
            admin_cap.actor().role,
            IdentityActorRole::TenantAdministrator
        );
    }

    #[test]
    fn remediation_idten_01_existing_person_conflicting_key_creates_no_membership_or_event() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-alice");
        settled_person(&mut register, "bob", APP_B, "user-bob");
        let before = register.register.clone();
        let error = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: account_login(
                    &register,
                    APP_B,
                    "user-bob",
                    ProofClass::ApplicationCredential,
                ),
                application: application(APP_B),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::BindExistingPerson {
                    subject: subject("alice"),
                },
            })
            .unwrap_err();
        assert_eq!(
            error,
            IdentityError::BindingKeyReserved {
                key: "account|app-two|local|user-bob|v1".into()
            }
        );
        assert_whole_state_eq(&register.register, &before);
        assert!(
            register
                .pair_reserving_membership(&subject("alice"), &application(APP_B))
                .is_none()
        );
    }

    #[test]
    fn remediation_idten_01_departure_epoch_exhaustion_is_atomic_with_multiple_bindings() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let oauth = oauth_login(&register, APP_A, "provider-sub-1");
        let second = register
            .link_binding(
                &controller(),
                &subject("alice"),
                &application(APP_A),
                &oauth,
            )
            .unwrap();

        register.register = restore_patched(&register, |snapshot| {
            snapshot["bindings"][second.as_str()]["binding_revision"] =
                serde_json::json!(u64::MAX - 1);
        });
        let before = register.register.clone();
        assert_eq!(
            register
                .leave_application(&controller(), &subject("alice"), &application(APP_A))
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
        let oauth = oauth_login(&epoch_register, APP_A, "provider-sub-1");
        epoch_register
            .link_binding(
                &controller(),
                &subject("alice"),
                &application(APP_A),
                &oauth,
            )
            .unwrap();
        epoch_register.register = restore_patched(&epoch_register, |snapshot| {
            snapshot["memberships"][epoch_membership.as_str()]["binding_epoch"] =
                serde_json::json!(u64::MAX - 2);
        });
        let before_epoch = epoch_register.register.clone();
        assert_eq!(
            epoch_register
                .leave_application(&controller(), &subject("alice"), &application(APP_A))
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "binding-epoch"
            }
        );
        assert_whole_state_eq(&epoch_register.register, &before_epoch);
    }

    #[test]
    fn remediation_idten_01_compromise_epoch_exhaustion_is_atomic_across_memberships() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        let second = register
            .create_or_bind(CreateOrBindRequest {
                authenticated: account_login(
                    &register,
                    APP_B,
                    "user-1b",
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
        register.register = restore_patched(&register, |snapshot| {
            snapshot["memberships"][second.as_str()]["membership_epoch"] =
                serde_json::json!(u64::MAX - 1);
        });
        let before = register.register.clone();
        assert_eq!(
            register
                .record_compromise(&adjudicator(), &subject("alice"), "theft")
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "membership-epoch"
            }
        );
        assert_whole_state_eq(&register.register, &before);
        assert_eq!(
            register.person(&subject("alice")).unwrap().control,
            ControlState::Controlled
        );
    }

    #[test]
    fn remediation_idten_02_departing_membership_refuses_link_and_create_or_bind() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .leave_application(&controller(), &subject("alice"), &application(APP_A))
            .unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Leaving
        );
        let before = register.register.clone();
        let oauth = oauth_login(&register, APP_A, "provider-sub-leave");
        assert!(matches!(
            register
                .link_binding(
                    &controller(),
                    &subject("alice"),
                    &application(APP_A),
                    &oauth,
                )
                .unwrap_err(),
            IdentityError::InvalidMembershipTransition { .. }
        ));
        assert_whole_state_eq(&register.register, &before);
        assert!(matches!(
            register
                .create_or_bind(CreateOrBindRequest {
                    authenticated: account_login(
                        &register,
                        APP_A,
                        "user-new",
                        ProofClass::ApplicationCredential,
                    ),
                    application: application(APP_A),
                    route: CreationRoute::DirectSignup,
                    branch: CeremonyBranch::BindExistingPerson {
                        subject: subject("alice"),
                    },
                })
                .unwrap_err(),
            IdentityError::InvalidMembershipTransition { .. }
        ));
        assert_whole_state_eq(&register.register, &before);
    }

    #[test]
    fn remediation_idten_02_closed_departure_has_no_live_binding_reservations() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let original_key = account_key(APP_A, "user-1");
        let oauth = oauth_login(&register, APP_A, "provider-sub-close");
        register
            .link_binding(
                &controller(),
                &subject("alice"),
                &application(APP_A),
                &oauth,
            )
            .unwrap();
        register
            .leave_application(&controller(), &subject("alice"), &application(APP_A))
            .unwrap();
        register
            .close_departure(&controller(), &membership)
            .unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Terminated
        );
        for binding in register.register.bindings.values() {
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
                .contains_key(&oauth_key(&register, APP_A, "provider-sub-close").canonical())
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
        leftover["key_reservations"][original_key.canonical()] = serde_json::json!(binding_id);
        register.register =
            IdentityRegister::restore(&serde_json::to_vec(&leftover).unwrap()).unwrap();
        register
            .close_departure(&controller(), &membership)
            .unwrap();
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
        let restored = restore_sealed_roundtrip(&register);
        assert_whole_state_eq(&register.register, &restored);
    }

    #[test]
    fn remediation_idten_02_same_key_rejoins_after_departure_and_restart() {
        let mut register = register();
        let first = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .leave_application(&controller(), &subject("alice"), &application(APP_A))
            .unwrap();
        register.close_departure(&controller(), &first).unwrap();
        let restored = restore_sealed_roundtrip(&register);
        register.register = restored;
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
                branch: CeremonyBranch::BindExistingPerson {
                    subject: subject("alice"),
                },
            })
            .unwrap();
        let successor = record.membership.clone().unwrap();
        assert_ne!(successor, first);
        assert_eq!(
            register
                .binding(&record.binding.clone().unwrap())
                .unwrap()
                .key,
            account_key(APP_A, "user-1")
        );
        let restarted = restore_sealed_roundtrip(&register);
        assert_whole_state_eq(&register.register, &restarted);
    }

    #[test]
    fn remediation_idten_03_every_successful_boundary_command_seals_and_restores() {
        fn refuse_next(register: &mut RegisterHarness, counter: &'static str) {
            let before = register.register.clone();
            let error = match counter {
                "person-epoch" => register
                    .close_resolution_case(&adjudicator(), &subject("alice"), &case("case-1"))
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
                        .link_binding(
                            &controller(),
                            &subject("alice"),
                            &application(APP_A),
                            &login,
                        )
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
                        .values()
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
                    .values()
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
                    .link_binding(
                        &controller(),
                        &subject("alice"),
                        &application(APP_A),
                        &login,
                    )
                    .unwrap();
                assert_eq!(register.register.next_binding_ordinal, u64::MAX - 1);
            } else if counter == "membership" {
                register.register =
                    restore_patched(&register, |snapshot| patch(snapshot, &membership));
                let authenticated = account_login(
                    &register,
                    APP_B,
                    "user-1b",
                    ProofClass::ApplicationCredential,
                );
                register
                    .create_or_bind(CreateOrBindRequest {
                        authenticated,
                        application: application(APP_B),
                        route: CreationRoute::DirectSignup,
                        branch: CeremonyBranch::BindExistingPerson {
                            subject: subject("alice"),
                        },
                    })
                    .unwrap();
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
            let restarted = restore_sealed_roundtrip(&register);
            assert_whole_state_eq(&register.register, &restarted);
            refuse_next(&mut register, counter);
        }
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
    fn remediation_sec_risk_02_register_debug_and_sealed_snapshot_omit_the_key() {
        let secret = "operator-handle-key";
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        let rendered = format!("{:?}", register.register);
        assert!(rendered.contains("HandleDerivationKey(\"<redacted>\")"));
        assert!(!rendered.contains(secret));
        let (signer, _) = test_snapshot_authority();
        let sealed = register.seal(&signer).unwrap();
        let sealed_debug = format!("{sealed:?}");
        assert!(sealed_debug.contains("<redacted>"));
        assert!(!sealed_debug.contains(secret));
        assert!(!format!("{signer:?}").contains(secret));
    }
}
