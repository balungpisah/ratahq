//! The registry's record shapes: a tenant and an application, well-formed or not at all.
//!
//! Everything here is data plus the validation that data has to survive to exist. A
//! [`TenantRecord`] names an isolation namespace. An [`ApplicationRecord`] carries the fields
//! the tenant-and-application-registry contract requires of one registered integration, and its
//! only constructor refuses the shapes the contract calls release-blocking: an application whose
//! owning tenant is its own identifier, an application that declares no capability, and a quota
//! profile that leaves a class undeclared — because an undeclared class reads as unlimited.
//!
//! Collections are `BTreeSet`/`BTreeMap` and bounded. Ordering is deterministic so two records
//! with the same content serialize identically, and a bound exists so a caller cannot grow a
//! record without limit.
//!
//! # What this module does NOT establish
//!
//! State these plainly; they are the reasons a well-formed record is not by itself a registered
//! application.
//!
//! - **No registry.** Nothing here stores, indexes, looks up, or de-duplicates a record. That an
//!   [`ApplicationRecord`] exists says nothing about whether its `ApplicationId` is unique, its
//!   owning tenant exists, or its identifier was reserved by a tombstone. Uniqueness,
//!   reservation and the singleton-tenant rule are the registry's, not this module's.
//!
//! - **No lifecycle.** [`ApplicationRecord::lifecycle_state`] is a recorded field, not a claim
//!   that the state was reached legitimately. This module admits any state on any record; which
//!   transitions exist, what approvals they need and how their effective times order is
//!   `lifecycle`'s contract.
//!
//! - **No succession.** [`ApplicationRecord::predecessor`] is historical provenance and grants
//!   no cross-tenant authority whatsoever. This module does not check that the predecessor
//!   exists, that it is retired, or that nothing of it was reused. A record that names a
//!   predecessor is not a successor; it is a record that names one.
//!
//! - **No credentials.** [`CredentialReference`] values held here name custody. No secret
//!   material is stored, returned, or printed; a reference is not a credential and cannot be
//!   presented as one. Which epoch is active, whether it is revoked, and whether a reference is
//!   shared across applications or environments is `credential`'s contract.
//!
//! - **The narrowing check is arithmetic, not authority.**
//!   [`ApplicationRecord::check_narrows`] compares a declaration against a
//!   [`SuperiorConstraint`] the caller supplies. Whoever supplies the constraint decides what
//!   "superior" means. This module cannot tell a platform control from a value the caller
//!   invented, and it does not resolve the effective policy conjunction the contract describes.
//!
//! - **No clock.** Every time is caller-supplied [`UnixSeconds`]. A `created_at` in the future
//!   or before its tenant's is accepted here; nothing in this module can tell.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::domain::{
    ApplicationId, ApplicationLifecycleState, AssuranceTierId, ConsequenceClass,
    CredentialReference, DeclaredEndpoint, Environment, IntegrationCapabilityId, OperatorReference,
    PolicyVersion, QuotaClass, QuotaProfileId, ResidencyProfileId, TenantId, TenantKind,
    UnixSeconds,
};
use crate::error::TenancyError;

pub const MAX_DISPLAY_NAME_BYTES: usize = 256;
pub const MAX_DESCRIPTION_BYTES: usize = 1024;
pub const MAX_DECLARED_ENDPOINTS: usize = 64;
pub const MAX_DECLARED_CAPABILITIES: usize = 256;
pub const MAX_ACCOUNTABLE_CONTACTS: usize = 32;
pub const MAX_CREDENTIAL_REFERENCES: usize = 16;

/// Human-facing text. Mutable attributes, never canonical identifiers: a record is not found,
/// scoped, or authorized by its display name.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(try_from = "DisplayMetadataWire", into = "DisplayMetadataWire")]
pub struct DisplayMetadata {
    wire: DisplayMetadataWire,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayMetadataWire {
    pub display_name: String,
    pub description: String,
}

impl From<DisplayMetadata> for DisplayMetadataWire {
    fn from(metadata: DisplayMetadata) -> Self {
        metadata.wire
    }
}

impl TryFrom<DisplayMetadataWire> for DisplayMetadata {
    type Error = TenancyError;

    fn try_from(wire: DisplayMetadataWire) -> Result<Self, Self::Error> {
        Self::new(wire)
    }
}

impl DisplayMetadata {
    pub fn new(wire: DisplayMetadataWire) -> Result<Self, TenancyError> {
        if wire.display_name.trim().is_empty() {
            return Err(TenancyError::RecordMalformed {
                field: "display_name",
                reason: "must not be empty or whitespace".to_owned(),
            });
        }
        if wire.display_name.len() > MAX_DISPLAY_NAME_BYTES {
            return Err(TenancyError::RecordMalformed {
                field: "display_name",
                reason: format!("must be at most {MAX_DISPLAY_NAME_BYTES} bytes"),
            });
        }
        if wire.description.len() > MAX_DESCRIPTION_BYTES {
            return Err(TenancyError::RecordMalformed {
                field: "description",
                reason: format!("must be at most {MAX_DESCRIPTION_BYTES} bytes"),
            });
        }
        Ok(Self { wire })
    }

    pub fn display_name(&self) -> &str {
        &self.wire.display_name
    }

    pub fn description(&self) -> &str {
        &self.wire.description
    }
}

/// A quota and rate-limit profile: a named profile plus one declared ceiling per class.
///
/// The classes are measured separately so bulk export cannot consume the budget subject-rights
/// work needs, and every class must be declared. A ceiling of zero declares that the class is
/// not permitted at all; the absence of a class would declare nothing, and nothing reads as
/// unlimited.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "QuotaProfileWire", into = "QuotaProfileWire")]
pub struct QuotaProfile {
    wire: QuotaProfileWire,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct QuotaProfileWire {
    pub profile: QuotaProfileId,
    /// Permitted operations per class, per the named profile's own window.
    pub ceilings: BTreeMap<QuotaClass, u64>,
}

impl From<QuotaProfile> for QuotaProfileWire {
    fn from(profile: QuotaProfile) -> Self {
        profile.wire
    }
}

impl TryFrom<QuotaProfileWire> for QuotaProfile {
    type Error = TenancyError;

    fn try_from(wire: QuotaProfileWire) -> Result<Self, Self::Error> {
        Self::new(wire)
    }
}

impl QuotaProfile {
    pub fn new(wire: QuotaProfileWire) -> Result<Self, TenancyError> {
        for class in QuotaClass::ALL {
            if !wire.ceilings.contains_key(&class) {
                return Err(TenancyError::QuotaProfileIncomplete { missing: class });
            }
        }
        Ok(Self { wire })
    }

    pub fn profile(&self) -> &QuotaProfileId {
        &self.wire.profile
    }

    /// The declared ceiling for a class. Total, because construction proved every class is
    /// declared.
    pub fn ceiling(&self, class: QuotaClass) -> u64 {
        self.wire.ceilings.get(&class).copied().unwrap_or_default()
    }
}

/// A superior constraint an application's own declaration must sit inside.
///
/// Supplied by the caller from platform risk controls or tenant restrictions. This type holds
/// what is comparable; it is not the effective policy conjunction.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "SuperiorConstraintWire", into = "SuperiorConstraintWire")]
pub struct SuperiorConstraint {
    wire: SuperiorConstraintWire,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SuperiorConstraintWire {
    pub consequence_ceiling: ConsequenceClass,
    pub permitted_capabilities: BTreeSet<IntegrationCapabilityId>,
}

impl From<SuperiorConstraint> for SuperiorConstraintWire {
    fn from(constraint: SuperiorConstraint) -> Self {
        constraint.wire
    }
}

impl TryFrom<SuperiorConstraintWire> for SuperiorConstraint {
    type Error = TenancyError;

    fn try_from(wire: SuperiorConstraintWire) -> Result<Self, Self::Error> {
        Self::new(wire)
    }
}

impl SuperiorConstraint {
    pub fn new(wire: SuperiorConstraintWire) -> Result<Self, TenancyError> {
        bound(
            wire.permitted_capabilities.len(),
            MAX_DECLARED_CAPABILITIES,
            "permitted capabilities",
        )?;
        Ok(Self { wire })
    }

    pub fn consequence_ceiling(&self) -> ConsequenceClass {
        self.wire.consequence_ceiling
    }

    pub fn permitted_capabilities(&self) -> &BTreeSet<IntegrationCapabilityId> {
        &self.wire.permitted_capabilities
    }

    /// Whether a declaration narrows this constraint on every dimension.
    ///
    /// Narrowing is fine on any dimension and widening is never fine on any: a declaration that
    /// is broader on the consequence ceiling or that names one capability this constraint does
    /// not permit is refused whole.
    pub fn admits(&self, declaration: &ApplicationDeclaration<'_>) -> Result<(), TenancyError> {
        if declaration.consequence_ceiling > self.wire.consequence_ceiling {
            return Err(TenancyError::PolicyWidensSuperiorAuthority {
                detail: format!(
                    "declared consequence ceiling {} exceeds the superior ceiling {}",
                    declaration.consequence_ceiling, self.wire.consequence_ceiling
                ),
            });
        }
        if let Some(widened) = declaration
            .capabilities
            .difference(&self.wire.permitted_capabilities)
            .next()
        {
            return Err(TenancyError::PolicyWidensSuperiorAuthority {
                detail: format!(
                    "declared capability {widened} is not permitted by the superior constraint"
                ),
            });
        }
        Ok(())
    }
}

/// What an application declares, viewed for comparison against a [`SuperiorConstraint`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ApplicationDeclaration<'a> {
    pub consequence_ceiling: ConsequenceClass,
    pub capabilities: &'a BTreeSet<IntegrationCapabilityId>,
}

/// A tenant: the mandatory administrative and isolation namespace for one or more applications.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "TenantRecordWire", into = "TenantRecordWire")]
pub struct TenantRecord {
    wire: TenantRecordWire,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TenantRecordWire {
    pub tenant: TenantId,
    pub kind: TenantKind,
    pub display: DisplayMetadata,
    pub accountable_operator: OperatorReference,
    pub created_at: UnixSeconds,
}

impl From<TenantRecord> for TenantRecordWire {
    fn from(record: TenantRecord) -> Self {
        record.wire
    }
}

impl TryFrom<TenantRecordWire> for TenantRecord {
    type Error = TenancyError;

    fn try_from(wire: TenantRecordWire) -> Result<Self, Self::Error> {
        Self::new(wire)
    }
}

impl TenantRecord {
    /// The only constructor. `TenantId` and `OperatorReference` already validated their own
    /// shape, so what is left to check is the display text.
    pub fn new(wire: TenantRecordWire) -> Result<Self, TenancyError> {
        Ok(Self { wire })
    }

    pub fn tenant(&self) -> &TenantId {
        &self.wire.tenant
    }

    pub fn kind(&self) -> TenantKind {
        self.wire.kind
    }

    pub fn display(&self) -> &DisplayMetadata {
        &self.wire.display
    }

    pub fn accountable_operator(&self) -> &OperatorReference {
        &self.wire.accountable_operator
    }

    pub fn created_at(&self) -> UnixSeconds {
        self.wire.created_at
    }

    /// Whether this tenant was created by the system to own exactly one standalone application.
    ///
    /// That it owns exactly one is the registry's invariant, not this record's; the mark is
    /// here so no caller has to infer a singleton from an absence.
    pub fn is_system_created_singleton(&self) -> bool {
        matches!(self.wire.kind, TenantKind::SystemCreatedSingleton)
    }
}

/// One independently registered integration and authorization audience.
///
/// The owning tenant is a field of the record and never derived from an identifier, an endpoint,
/// or a deployment. There is no second owning tenant anywhere in this shape.
#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "ApplicationRecordWire", into = "ApplicationRecordWire")]
pub struct ApplicationRecord {
    wire: ApplicationRecordWire,
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationRecordWire {
    pub application: ApplicationId,
    /// Exactly one, for the whole lifetime of the identifier. There is no second owner field.
    pub owning_tenant: TenantId,
    pub environment: Environment,
    pub display: DisplayMetadata,
    pub verified_operator: OperatorReference,
    pub accountable_contacts: BTreeSet<OperatorReference>,
    pub declared_endpoints: BTreeSet<DeclaredEndpoint>,
    pub declared_capabilities: BTreeSet<IntegrationCapabilityId>,
    pub consequence_ceiling: ConsequenceClass,
    pub quota_profile: QuotaProfile,
    pub residency_profile: ResidencyProfileId,
    pub assurance_tier: AssuranceTierId,
    pub effective_policy_version: PolicyVersion,
    pub lifecycle_state: ApplicationLifecycleState,
    /// Names custody. Never secret material, and never printed by `Debug`.
    pub credential_references: BTreeSet<CredentialReference>,
    /// Historical provenance only. Grants no authority, least of all across tenants.
    pub predecessor: Option<ApplicationId>,
}

impl From<ApplicationRecord> for ApplicationRecordWire {
    fn from(record: ApplicationRecord) -> Self {
        record.wire
    }
}

impl TryFrom<ApplicationRecordWire> for ApplicationRecord {
    type Error = TenancyError;

    fn try_from(wire: ApplicationRecordWire) -> Result<Self, Self::Error> {
        Self::new(wire)
    }
}

impl ApplicationRecord {
    /// The only constructor, and the only way through `Deserialize`.
    pub fn new(wire: ApplicationRecordWire) -> Result<Self, TenancyError> {
        if wire.owning_tenant.as_str() == wire.application.as_str() {
            return Err(TenancyError::RecordMalformed {
                field: "owning_tenant",
                reason: format!(
                    "an application identifier ({}) must never stand in for a tenant",
                    wire.application
                ),
            });
        }
        if wire.declared_capabilities.is_empty() {
            return Err(TenancyError::RecordMalformed {
                field: "declared_capabilities",
                reason: "an application that declares no capability can never act".to_owned(),
            });
        }
        bound(
            wire.declared_capabilities.len(),
            MAX_DECLARED_CAPABILITIES,
            "declared capabilities",
        )?;
        bound(
            wire.declared_endpoints.len(),
            MAX_DECLARED_ENDPOINTS,
            "declared endpoints",
        )?;
        bound(
            wire.accountable_contacts.len(),
            MAX_ACCOUNTABLE_CONTACTS,
            "accountable contacts",
        )?;
        bound(
            wire.credential_references.len(),
            MAX_CREDENTIAL_REFERENCES,
            "credential references",
        )?;
        Ok(Self { wire })
    }

    pub fn application(&self) -> &ApplicationId {
        &self.wire.application
    }

    pub fn owning_tenant(&self) -> &TenantId {
        &self.wire.owning_tenant
    }

    pub fn environment(&self) -> Environment {
        self.wire.environment
    }

    pub fn display(&self) -> &DisplayMetadata {
        &self.wire.display
    }

    pub fn verified_operator(&self) -> &OperatorReference {
        &self.wire.verified_operator
    }

    pub fn accountable_contacts(&self) -> &BTreeSet<OperatorReference> {
        &self.wire.accountable_contacts
    }

    pub fn declared_endpoints(&self) -> &BTreeSet<DeclaredEndpoint> {
        &self.wire.declared_endpoints
    }

    pub fn declared_capabilities(&self) -> &BTreeSet<IntegrationCapabilityId> {
        &self.wire.declared_capabilities
    }

    pub fn consequence_ceiling(&self) -> ConsequenceClass {
        self.wire.consequence_ceiling
    }

    pub fn quota_profile(&self) -> &QuotaProfile {
        &self.wire.quota_profile
    }

    pub fn residency_profile(&self) -> &ResidencyProfileId {
        &self.wire.residency_profile
    }

    pub fn assurance_tier(&self) -> &AssuranceTierId {
        &self.wire.assurance_tier
    }

    pub fn effective_policy_version(&self) -> PolicyVersion {
        self.wire.effective_policy_version
    }

    /// Move the record's mirror of the lifecycle state.
    ///
    /// Crate-private, and called only by the registry when it records a transition. The history
    /// is authoritative; this keeps the record from contradicting it. Two representations that
    /// can disagree are two chances to read the wrong one.
    pub(crate) fn set_lifecycle_state(&mut self, state: ApplicationLifecycleState) {
        self.wire.lifecycle_state = state;
    }

    pub fn lifecycle_state(&self) -> ApplicationLifecycleState {
        self.wire.lifecycle_state
    }

    /// The credential references held for this application: names of custody, never secrets.
    pub fn credential_references(&self) -> &BTreeSet<CredentialReference> {
        &self.wire.credential_references
    }

    /// The predecessor this record was registered to succeed, if any.
    ///
    /// Historical provenance and nothing else. It grants no authority over the predecessor, no
    /// authority over the predecessor's tenant, and no cross-tenant reach in either direction:
    /// the predecessor's credentials, grants, memberships, handles, subscriptions and
    /// idempotency coordinates never become valid here. Whether a succession was permitted is
    /// the registry's decision; this accessor only reports what was recorded.
    pub fn predecessor(&self) -> Option<&ApplicationId> {
        self.wire.predecessor.as_ref()
    }

    /// Refuse a consequence class above the declared ceiling.
    pub fn permits_consequence(&self, requested: ConsequenceClass) -> Result<(), TenancyError> {
        if requested > self.wire.consequence_ceiling {
            return Err(TenancyError::ConsequenceCeilingExceeded {
                ceiling: self.wire.consequence_ceiling,
                requested,
            });
        }
        Ok(())
    }

    /// Refuse a capability this application did not declare.
    pub fn permits_capability(
        &self,
        capability: &IntegrationCapabilityId,
    ) -> Result<(), TenancyError> {
        if self.wire.declared_capabilities.contains(capability) {
            return Ok(());
        }
        Err(TenancyError::CapabilityNotDeclared {
            application: self.wire.application.clone(),
            capability: capability.to_string(),
        })
    }

    /// The declared ceiling for one quota class. Total: construction proved all are declared.
    pub fn quota_ceiling(&self, class: QuotaClass) -> u64 {
        self.wire.quota_profile.ceiling(class)
    }

    pub fn declaration(&self) -> ApplicationDeclaration<'_> {
        ApplicationDeclaration {
            consequence_ceiling: self.wire.consequence_ceiling,
            capabilities: &self.wire.declared_capabilities,
        }
    }

    /// Refuse this record's own declaration where it is broader than a superior constraint.
    ///
    /// Configuration may narrow superior authority and may never widen it, on any dimension.
    pub fn check_narrows(&self, superior: &SuperiorConstraint) -> Result<(), TenancyError> {
        superior.admits(&self.declaration())
    }

    /// Whether this is the same registration installed by genesis, allowing only the lifecycle
    /// mirror to have advanced through the registry's transition machine.
    pub(crate) fn matches_genesis_origin(&self, initial: &Self) -> bool {
        self.wire.application == initial.wire.application
            && self.wire.owning_tenant == initial.wire.owning_tenant
            && self.wire.environment == initial.wire.environment
            && self.wire.display == initial.wire.display
            && self.wire.verified_operator == initial.wire.verified_operator
            && self.wire.accountable_contacts == initial.wire.accountable_contacts
            && self.wire.declared_endpoints == initial.wire.declared_endpoints
            && self.wire.declared_capabilities == initial.wire.declared_capabilities
            && self.wire.consequence_ceiling == initial.wire.consequence_ceiling
            && self.wire.quota_profile == initial.wire.quota_profile
            && self.wire.residency_profile == initial.wire.residency_profile
            && self.wire.assurance_tier == initial.wire.assurance_tier
            && self.wire.effective_policy_version == initial.wire.effective_policy_version
            && self.wire.credential_references == initial.wire.credential_references
            && self.wire.predecessor == initial.wire.predecessor
    }
}

/// `Debug` prints no credential reference and no display text of unbounded provenance beyond
/// what a refusal would already carry. Credential references name custody rather than material,
/// but a record printed into a log is the wrong place to enumerate custody, so they are counted.
impl fmt::Debug for ApplicationRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ApplicationRecord")
            .field("application", &self.wire.application)
            .field("owning_tenant", &self.wire.owning_tenant)
            .field("environment", &self.wire.environment)
            .field("lifecycle_state", &self.wire.lifecycle_state)
            .field("consequence_ceiling", &self.wire.consequence_ceiling)
            .field("capabilities", &self.wire.declared_capabilities.len())
            .field("endpoints", &self.wire.declared_endpoints.len())
            .field(
                "credential_references",
                &Redacted(self.wire.credential_references.len()),
            )
            .field("predecessor", &self.wire.predecessor)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for ApplicationRecordWire {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ApplicationRecordWire")
            .field("application", &self.application)
            .field("owning_tenant", &self.owning_tenant)
            .field(
                "credential_references",
                &Redacted(self.credential_references.len()),
            )
            .finish_non_exhaustive()
    }
}

struct Redacted(usize);

impl fmt::Debug for Redacted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "<{} redacted>", self.0)
    }
}

fn bound(present: usize, limit: usize, what: &'static str) -> Result<(), TenancyError> {
    if present > limit {
        return Err(TenancyError::RegistryCapacityExhausted { what, limit });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use pretty_assertions::assert_eq;

    fn display() -> DisplayMetadata {
        DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Ledger Front Desk".to_owned(),
            description: "Reads standing, writes nothing.".to_owned(),
        })
        .unwrap()
    }

    fn complete_ceilings() -> BTreeMap<QuotaClass, u64> {
        QuotaClass::ALL
            .into_iter()
            .map(|class| (class, 100))
            .collect()
    }

    fn quota_profile() -> QuotaProfile {
        QuotaProfile::new(QuotaProfileWire {
            profile: QuotaProfileId::new("standard.v1").unwrap(),
            ceilings: complete_ceilings(),
        })
        .unwrap()
    }

    fn capability(name: &str) -> IntegrationCapabilityId {
        IntegrationCapabilityId::new(name).unwrap()
    }

    fn capabilities(names: &[&str]) -> BTreeSet<IntegrationCapabilityId> {
        names.iter().map(|name| capability(name)).collect()
    }

    fn application_wire() -> ApplicationRecordWire {
        ApplicationRecordWire {
            application: ApplicationId::new("app.front-desk").unwrap(),
            owning_tenant: TenantId::new("tenant.acme").unwrap(),
            environment: Environment::Production,
            display: display(),
            verified_operator: OperatorReference::new("operator.acme-gmbh").unwrap(),
            accountable_contacts: [OperatorReference::new("contact.security").unwrap()]
                .into_iter()
                .collect(),
            declared_endpoints: [DeclaredEndpoint::new("desk.acme.example").unwrap()]
                .into_iter()
                .collect(),
            declared_capabilities: capabilities(&["claim.submit", "query.standing"]),
            consequence_ceiling: ConsequenceClass::Ordinary,
            quota_profile: quota_profile(),
            residency_profile: ResidencyProfileId::new("eu.retain-90d").unwrap(),
            assurance_tier: AssuranceTierId::new("tier.two").unwrap(),
            effective_policy_version: PolicyVersion(7),
            lifecycle_state: ApplicationLifecycleState::Active,
            credential_references: [CredentialReference::new("custody.epoch-1").unwrap()]
                .into_iter()
                .collect(),
            predecessor: None,
        }
    }

    fn superior(ceiling: ConsequenceClass, permitted: &[&str]) -> SuperiorConstraint {
        SuperiorConstraint::new(SuperiorConstraintWire {
            consequence_ceiling: ceiling,
            permitted_capabilities: capabilities(permitted),
        })
        .unwrap()
    }

    #[test]
    fn a_fully_declared_application_record_is_constructed_and_reports_every_contract_field() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        assert_eq!(record.application().as_str(), "app.front-desk");
        assert_eq!(record.owning_tenant().as_str(), "tenant.acme");
        assert_eq!(record.environment(), Environment::Production);
        assert_eq!(record.display().display_name(), "Ledger Front Desk");
        assert_eq!(record.verified_operator().as_str(), "operator.acme-gmbh");
        assert_eq!(record.accountable_contacts().len(), 1);
        assert_eq!(record.declared_endpoints().len(), 1);
        assert_eq!(record.declared_capabilities().len(), 2);
        assert_eq!(record.consequence_ceiling(), ConsequenceClass::Ordinary);
        assert_eq!(record.quota_profile().profile().as_str(), "standard.v1");
        assert_eq!(record.residency_profile().as_str(), "eu.retain-90d");
        assert_eq!(record.assurance_tier().as_str(), "tier.two");
        assert_eq!(record.effective_policy_version(), PolicyVersion(7));
        assert_eq!(record.lifecycle_state(), ApplicationLifecycleState::Active);
        assert_eq!(record.predecessor(), None);
        for class in QuotaClass::ALL {
            assert_eq!(record.quota_ceiling(class), 100);
        }
    }

    #[test]
    fn an_application_identifier_used_as_its_own_owning_tenant_is_refused() {
        let mut wire = application_wire();
        wire.owning_tenant = TenantId::new(wire.application.as_str()).unwrap();
        let error = ApplicationRecord::new(wire).unwrap_err();
        assert!(
            matches!(error, TenancyError::RecordMalformed { field, .. } if field == "owning_tenant"),
            "{error:?}"
        );
    }

    #[test]
    fn an_empty_owning_tenant_cannot_be_expressed_because_the_identifier_itself_refuses_it() {
        assert!(TenantId::new("").is_err());
    }

    #[test]
    fn an_application_that_declares_no_capability_is_refused() {
        let mut wire = application_wire();
        wire.declared_capabilities = BTreeSet::new();
        let error = ApplicationRecord::new(wire).unwrap_err();
        assert!(
            matches!(error, TenancyError::RecordMalformed { field, .. } if field == "declared_capabilities"),
            "{error:?}"
        );
    }

    #[test]
    fn a_quota_profile_missing_a_class_is_refused_and_the_refusal_names_the_missing_class() {
        let mut ceilings = complete_ceilings();
        ceilings.remove(&QuotaClass::BulkExport);
        let error = QuotaProfile::new(QuotaProfileWire {
            profile: QuotaProfileId::new("leaky.v1").unwrap(),
            ceilings,
        })
        .unwrap_err();
        assert_eq!(
            error,
            TenancyError::QuotaProfileIncomplete {
                missing: QuotaClass::BulkExport
            }
        );
    }

    #[test]
    fn every_quota_class_must_be_declared_individually() {
        for missing in QuotaClass::ALL {
            let mut ceilings = complete_ceilings();
            ceilings.remove(&missing);
            let error = QuotaProfile::new(QuotaProfileWire {
                profile: QuotaProfileId::new("leaky.v1").unwrap(),
                ceilings,
            })
            .unwrap_err();
            assert_eq!(error, TenancyError::QuotaProfileIncomplete { missing });
        }
    }

    #[test]
    fn a_consequence_class_above_the_declared_ceiling_is_refused() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        assert!(
            record
                .permits_consequence(ConsequenceClass::Informational)
                .is_ok()
        );
        assert!(
            record
                .permits_consequence(ConsequenceClass::Ordinary)
                .is_ok()
        );
        let error = record
            .permits_consequence(ConsequenceClass::Grave)
            .unwrap_err();
        assert_eq!(
            error,
            TenancyError::ConsequenceCeilingExceeded {
                ceiling: ConsequenceClass::Ordinary,
                requested: ConsequenceClass::Grave
            }
        );
    }

    #[test]
    fn an_undeclared_capability_is_refused_and_the_refusal_names_the_application() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        assert!(
            record
                .permits_capability(&capability("claim.submit"))
                .is_ok()
        );
        let error = record
            .permits_capability(&capability("passport.read"))
            .unwrap_err();
        assert_eq!(
            error,
            TenancyError::CapabilityNotDeclared {
                application: ApplicationId::new("app.front-desk").unwrap(),
                capability: "passport.read".to_owned()
            }
        );
    }

    #[test]
    fn a_declaration_that_widens_the_superior_consequence_ceiling_is_refused() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        let error = record
            .check_narrows(&superior(
                ConsequenceClass::Informational,
                &["claim.submit", "query.standing"],
            ))
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::PolicyWidensSuperiorAuthority { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_declaration_that_widens_the_superior_capability_set_is_refused() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        let error = record
            .check_narrows(&superior(ConsequenceClass::Grave, &["claim.submit"]))
            .unwrap_err();
        match error {
            TenancyError::PolicyWidensSuperiorAuthority { detail } => {
                assert!(detail.contains("query.standing"), "{detail}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_declaration_that_narrows_on_both_dimensions_is_accepted() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        record
            .check_narrows(&superior(
                ConsequenceClass::Grave,
                &["claim.submit", "query.standing", "delivery.subscribe"],
            ))
            .unwrap();
    }

    #[test]
    fn a_declaration_equal_to_the_superior_constraint_is_accepted() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        record
            .check_narrows(&superior(
                ConsequenceClass::Ordinary,
                &["claim.submit", "query.standing"],
            ))
            .unwrap();
    }

    #[test]
    fn a_record_round_trips_through_its_wire_form_and_is_revalidated_on_the_way_back() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        let encoded = serde_json::to_string(&record).unwrap();
        let decoded: ApplicationRecord = serde_json::from_str(&encoded).unwrap();
        assert!(decoded == record);
    }

    #[test]
    fn a_wire_form_carrying_an_invalid_record_is_refused_on_deserialization() {
        let mut wire = application_wire();
        wire.owning_tenant = TenantId::new(wire.application.as_str()).unwrap();
        let encoded = serde_json::to_string(&ApplicationRecordWire {
            declared_capabilities: wire.declared_capabilities.clone(),
            ..wire
        })
        .unwrap();
        assert!(serde_json::from_str::<ApplicationRecord>(&encoded).is_err());
    }

    #[test]
    fn a_wire_form_whose_quota_profile_drops_a_class_is_refused_on_deserialization() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        let encoded = serde_json::to_string(&record).unwrap();
        let mangled = encoded.replace(r#""bulk-export":100,"#, "");
        assert_ne!(mangled, encoded);
        assert!(serde_json::from_str::<ApplicationRecord>(&mangled).is_err());
    }

    #[test]
    fn an_unknown_wire_field_is_refused_rather_than_ignored() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        let encoded = serde_json::to_string(&record).unwrap();
        let widened = encoded.replacen('{', r#"{"second_owning_tenant":"tenant.other","#, 1);
        assert!(serde_json::from_str::<ApplicationRecord>(&widened).is_err());
    }

    #[test]
    fn a_growable_collection_beyond_its_bound_is_refused_as_capacity_exhausted() {
        let mut wire = application_wire();
        wire.declared_endpoints = (0..=MAX_DECLARED_ENDPOINTS)
            .map(|index| DeclaredEndpoint::new(format!("endpoint-{index}")).unwrap())
            .collect();
        let error = ApplicationRecord::new(wire).unwrap_err();
        assert_eq!(
            error,
            TenancyError::RegistryCapacityExhausted {
                what: "declared endpoints",
                limit: MAX_DECLARED_ENDPOINTS
            }
        );
    }

    #[test]
    fn debug_output_never_prints_a_credential_reference() {
        let record = ApplicationRecord::new(application_wire()).unwrap();
        let rendered = format!("{record:?}");
        assert!(!rendered.contains("custody.epoch-1"), "{rendered}");
        assert!(rendered.contains("<1 redacted>"), "{rendered}");
        let wire_rendered = format!("{:?}", application_wire());
        assert!(
            !wire_rendered.contains("custody.epoch-1"),
            "{wire_rendered}"
        );
    }

    #[test]
    fn a_predecessor_is_recorded_as_provenance_and_confers_nothing_on_the_successor() {
        let mut wire = application_wire();
        wire.predecessor = Some(ApplicationId::new("app.front-desk.v1").unwrap());
        let record = ApplicationRecord::new(wire).unwrap();
        assert_eq!(
            record.predecessor(),
            Some(&ApplicationId::new("app.front-desk.v1").unwrap())
        );
        assert_eq!(record.owning_tenant().as_str(), "tenant.acme");
        assert!(
            record
                .permits_capability(&capability("passport.read"))
                .is_err()
        );
    }

    #[test]
    fn a_tenant_record_carries_its_kind_and_a_system_created_singleton_is_marked_as_one() {
        let ordinary = TenantRecord::new(TenantRecordWire {
            tenant: TenantId::new("tenant.acme").unwrap(),
            kind: TenantKind::Ordinary,
            display: display(),
            accountable_operator: OperatorReference::new("operator.acme-gmbh").unwrap(),
            created_at: UnixSeconds(1_700_000_000),
        })
        .unwrap();
        assert!(!ordinary.is_system_created_singleton());
        assert_eq!(ordinary.created_at(), UnixSeconds(1_700_000_000));
        assert_eq!(ordinary.kind(), TenantKind::Ordinary);
        assert_eq!(
            ordinary.accountable_operator().as_str(),
            "operator.acme-gmbh"
        );

        let singleton = TenantRecord::new(TenantRecordWire {
            tenant: TenantId::new("tenant.standalone.app-1").unwrap(),
            kind: TenantKind::SystemCreatedSingleton,
            display: display(),
            accountable_operator: OperatorReference::new("operator.solo").unwrap(),
            created_at: UnixSeconds(1_700_000_001),
        })
        .unwrap();
        assert!(singleton.is_system_created_singleton());
    }

    #[test]
    fn a_tenant_record_round_trips_through_its_wire_form() {
        let record = TenantRecord::new(TenantRecordWire {
            tenant: TenantId::new("tenant.acme").unwrap(),
            kind: TenantKind::Ordinary,
            display: display(),
            accountable_operator: OperatorReference::new("operator.acme-gmbh").unwrap(),
            created_at: UnixSeconds(1_700_000_000),
        })
        .unwrap();
        let encoded = serde_json::to_string(&record).unwrap();
        let decoded: TenantRecord = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, record);
    }

    #[test]
    fn empty_display_text_is_refused_so_no_record_is_nameless() {
        for name in ["", "   "] {
            let error = DisplayMetadata::new(DisplayMetadataWire {
                display_name: name.to_owned(),
                description: String::new(),
            })
            .unwrap_err();
            assert!(
                matches!(error, TenancyError::RecordMalformed { field, .. } if field == "display_name"),
                "{error:?}"
            );
        }
        assert!(
            DisplayMetadata::new(DisplayMetadataWire {
                display_name: "a".repeat(MAX_DISPLAY_NAME_BYTES + 1),
                description: String::new(),
            })
            .is_err()
        );
        assert!(
            DisplayMetadata::new(DisplayMetadataWire {
                display_name: "ok".to_owned(),
                description: "d".repeat(MAX_DESCRIPTION_BYTES + 1),
            })
            .is_err()
        );
    }
}
