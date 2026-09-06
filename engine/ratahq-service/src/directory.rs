//! The authoritative principal directory.
//!
//! This is the piece the wave-one libraries could not have. A verified session proves *who
//! authenticated*; it says nothing about what they may do. The directory is the service's own
//! answer to the second question, and it is the only answer the service will accept.
//!
//! # Why the caller cannot reach it
//!
//! [`PrincipalDirectory`] has no public mutator. Enrolment goes through the service, which
//! requires an authorization decision first. A caller therefore cannot name its own role, and
//! cannot name someone else's: the role the service acts on is looked up from the verified
//! session's subject binding, never read from a request.
//!
//! Deserialization goes through [`EnrolledPrincipalWire`] and a checked conversion, never a
//! bare derive. Be exact about what that buys and what it does not: a caller CAN still
//! construct a [`PrincipalDirectory`] by deserializing one, because the type is `Deserialize`
//! so the service's own sealed restore can rehydrate it. What stops a hand-built directory
//! becoming the service's is that
//! the service's restore verifies a signature over the directory bytes — and now over all five
//! sealed components together — before installing anything, and the field is private. The conversion is the house rule being
//! honoured, not the whole defence.

use std::collections::BTreeMap;

use ratahq_authn::domain::SubjectBindingHandle;
use ratahq_authz::domain::{ActorId, IdentityCertainty};
use ratahq_identity::{domain::ActorRef, event::IdentityActorRole};
use serde::{Deserialize, Serialize};

use crate::error::ServiceError;

/// One enrolled principal: the roles and identifiers the service will act on for a subject
/// binding, decided by the service and never by the caller.
/// The wire form. Deserialization lands here, and only a checked conversion produces the real
/// thing — the house rule is that a type conferring authority has one trusted construction path
/// and a derived `Deserialize` is never it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EnrolledPrincipalWire {
    pub authz_actor: ActorId,
    pub identity_actor: ActorRef,
    pub role: IdentityActorRole,
    pub certainty: IdentityCertainty,
}

impl TryFrom<EnrolledPrincipalWire> for EnrolledPrincipal {
    type Error = ServiceError;

    fn try_from(wire: EnrolledPrincipalWire) -> Result<Self, Self::Error> {
        // The certainty a principal is enrolled with is asserted to the authorization engine,
        // which is authoritative and denies on disagreement. Anything below canonical would be
        // asserting a confidence the service does not have.
        if wire.certainty != IdentityCertainty::Canonical {
            return Err(ServiceError::EnrolmentRefused {
                detail: format!(
                    "an enrolled principal is asserted at canonical certainty, not {:?}",
                    wire.certainty
                ),
            });
        }
        Ok(Self {
            authz_actor: wire.authz_actor,
            identity_actor: wire.identity_actor,
            role: wire.role,
            certainty: wire.certainty,
        })
    }
}

impl From<EnrolledPrincipal> for EnrolledPrincipalWire {
    fn from(principal: EnrolledPrincipal) -> Self {
        Self {
            authz_actor: principal.authz_actor,
            identity_actor: principal.identity_actor,
            role: principal.role,
            certainty: principal.certainty,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(
    deny_unknown_fields,
    try_from = "EnrolledPrincipalWire",
    into = "EnrolledPrincipalWire"
)]
pub struct EnrolledPrincipal {
    /// The identifier the authorization engine decides about.
    pub authz_actor: ActorId,
    /// The accountable reference recorded on identity journal events.
    pub identity_actor: ActorRef,
    /// The single role this principal holds.
    pub role: IdentityActorRole,
    /// The certainty the service asserts to the authorization engine. The authorization
    /// registry remains authoritative and denies on disagreement.
    pub certainty: IdentityCertainty,
}

/// The service-owned map from authenticated subject binding to enrolled principal.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PrincipalDirectory {
    principals: BTreeMap<SubjectBindingHandle, EnrolledPrincipal>,
}

/// The largest directory the service will hold.
///
/// Enrolment is an authorized command, so this is not a public flood surface. It is bounded
/// anyway: an unbounded map reachable through any authorized path is still a memory exhaustion
/// vector, and the wave-one review found exactly this class of defect three times.
///
/// This count is not a persistability proof. Sealed directory bytes are nested in the complete
/// service JSON as a `Vec<u8>` integer array; publication is fenced by
/// [`ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES`] and the generated model in [`ratahq_store::capacity`].
/// Declared producer maxima across registry, directory and retained history do not jointly fit
/// that budget — see PERSIST-07.
pub const MAX_ENROLLED_PRINCIPALS: usize = 100_000;

impl PrincipalDirectory {
    pub(crate) fn new() -> Self {
        Self {
            principals: BTreeMap::new(),
        }
    }

    /// The enrolled principal for a verified subject binding, if there is one.
    pub fn principal(&self, binding: &SubjectBindingHandle) -> Option<&EnrolledPrincipal> {
        self.principals.get(binding)
    }

    pub fn len(&self) -> usize {
        self.principals.len()
    }

    pub fn is_empty(&self) -> bool {
        self.principals.is_empty()
    }

    /// Enrol a principal. Crate-private: the service calls this only after an authorization
    /// decision has admitted the enrolment.
    ///
    /// Re-enrolling an already-enrolled binding refuses rather than overwriting. A silent
    /// overwrite is a role change disguised as an enrolment, and a role change must be visible
    /// as one.
    pub(crate) fn enrol(
        &mut self,
        binding: SubjectBindingHandle,
        principal: EnrolledPrincipal,
    ) -> Result<(), ServiceError> {
        if self.principals.contains_key(&binding) {
            return Err(ServiceError::EnrolmentRefused {
                detail: format!("the subject binding {binding} is already enrolled"),
            });
        }
        if self.principals.len() >= MAX_ENROLLED_PRINCIPALS {
            return Err(ServiceError::EnrolmentRefused {
                detail: format!(
                    "the directory already holds its maximum of {MAX_ENROLLED_PRINCIPALS} principals"
                ),
            });
        }
        self.principals.insert(binding, principal);
        Ok(())
    }

    /// Withdraw an enrolment. Crate-private, same reasoning as [`Self::enrol`].
    ///
    /// Withdrawing a binding that is not enrolled refuses rather than succeeding silently: a
    /// caller that believes it removed a role it never removed is the more dangerous outcome.
    pub(crate) fn withdraw(
        &mut self,
        binding: &SubjectBindingHandle,
    ) -> Result<EnrolledPrincipal, ServiceError> {
        self.principals
            .remove(binding)
            .ok_or_else(|| ServiceError::EnrolmentRefused {
                detail: format!("the subject binding {binding} is not enrolled"),
            })
    }

    /// The enrolled bindings, in canonical order.
    pub fn bindings(&self) -> impl Iterator<Item = &SubjectBindingHandle> {
        self.principals.keys()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// Handles are `sha256:<64 lowercase hex>`; `seed` picks which one.
    fn binding(seed: u8) -> SubjectBindingHandle {
        SubjectBindingHandle::parse(format!("sha256:{}", format!("{seed:02x}").repeat(32))).unwrap()
    }

    pub(crate) fn principal(role: IdentityActorRole) -> EnrolledPrincipal {
        EnrolledPrincipal {
            authz_actor: ActorId::new("actor-one").unwrap(),
            identity_actor: ActorRef::new("actor-one").unwrap(),
            role,
            certainty: IdentityCertainty::Canonical,
        }
    }

    #[test]
    fn an_unenrolled_binding_has_no_principal() {
        let directory = PrincipalDirectory::new();
        assert!(directory.principal(&binding(1)).is_none());
        assert!(directory.is_empty());
    }

    #[test]
    fn enrolment_is_readable_and_ordered() {
        let mut directory = PrincipalDirectory::new();
        directory
            .enrol(binding(2), principal(IdentityActorRole::SubjectController))
            .unwrap();
        directory
            .enrol(
                binding(1),
                principal(IdentityActorRole::TenantAdministrator),
            )
            .unwrap();
        let order: Vec<String> = directory.bindings().map(ToString::to_string).collect();
        assert_eq!(
            order,
            vec![binding(1).to_string(), binding(2).to_string()],
            "canonical order is by handle, not insertion"
        );
        assert_eq!(directory.len(), 2);
    }

    #[test]
    fn re_enrolling_a_binding_refuses_rather_than_silently_changing_its_role() {
        let mut directory = PrincipalDirectory::new();
        directory
            .enrol(binding(1), principal(IdentityActorRole::SubjectController))
            .unwrap();
        let error = directory
            .enrol(
                binding(1),
                principal(IdentityActorRole::TenantAdministrator),
            )
            .unwrap_err();
        assert!(
            matches!(error, ServiceError::EnrolmentRefused { ref detail } if detail.contains("already enrolled")),
            "{error:?}"
        );
        assert_eq!(
            directory.principal(&binding(1)).unwrap().role,
            IdentityActorRole::SubjectController,
            "the refused enrolment must not have taken effect"
        );
    }

    #[test]
    fn withdrawing_an_unenrolled_binding_refuses_rather_than_succeeding_silently() {
        let mut directory = PrincipalDirectory::new();
        let error = directory.withdraw(&binding(3)).unwrap_err();
        assert!(
            matches!(error, ServiceError::EnrolmentRefused { ref detail } if detail.contains("not enrolled")),
            "{error:?}"
        );
    }

    #[test]
    fn withdrawal_removes_the_role_entirely() {
        let mut directory = PrincipalDirectory::new();
        directory
            .enrol(
                binding(1),
                principal(IdentityActorRole::TenantAdministrator),
            )
            .unwrap();
        let withdrawn = directory.withdraw(&binding(1)).unwrap();
        assert_eq!(withdrawn.role, IdentityActorRole::TenantAdministrator);
        assert!(directory.principal(&binding(1)).is_none());
    }
}
