//! Sealed role capabilities minted only at constitutional bootstrap.
//!
//! [`RoleCapability`] closes sibling forgery of privileged roles: an in-process caller cannot
//! hand-build an [`crate::event::IdentityActor`] with `TenantAdministrator` and reach admin
//! commands, because those commands take a capability instead. [`ConstitutionalBootstrap`] is
//! returned exactly once from register construction; whoever receives it remains the in-process
//! trust root for role minting. It never mints [`IdentityActorRole::SubjectController`]:
//! person-mediated actions take a [`crate::subject::SubjectCapability`] bound to one subject.

use crate::{
    domain::ActorRef,
    error::IdentityError,
    event::{IdentityActor, IdentityActorRole},
};

/// Opaque bootstrap token returned exactly once from [`crate::register::IdentityRegister::new`].
///
/// Not `Clone`, not `Deserialize`. The host that receives it from construction is the trust
/// root for every [`RoleCapability`] minted through [`Self::grant`].
pub struct ConstitutionalBootstrap(());

impl ConstitutionalBootstrap {
    /// Mint authority to enrol fresh accounts only within one tenant and application.
    pub fn grant_enrolment(
        &self,
        tenant: crate::domain::TenantId,
        application: crate::domain::ApplicationId,
        actor_ref: ActorRef,
        origin: EnrolmentOrigin,
    ) -> EnrolmentCapability {
        EnrolmentCapability {
            tenant,
            application,
            actor_ref,
            origin,
        }
    }
    pub(crate) fn new() -> Self {
        Self(())
    }

    /// Mint one role capability for an accountable actor reference.
    ///
    /// [`IdentityActorRole::SubjectController`] is refused: acting for a person is never an
    /// operator grant. [`IdentityActorRole::ObjectionCodeHolder`] is refused too: only a code
    /// makes one. The first role exists only inside a [`crate::subject::SubjectCapability`],
    /// which the register mints from a verified login of the exact subject it names
    /// (`docs/plans/end-person-authentication.md`, decision 2).
    pub fn grant(
        &self,
        role: IdentityActorRole,
        actor_ref: ActorRef,
    ) -> Result<RoleCapability, IdentityError> {
        if matches!(
            role,
            IdentityActorRole::SubjectController | IdentityActorRole::ObjectionCodeHolder
        ) {
            return Err(IdentityError::RoleNotGrantable {
                role: role.as_token(),
            });
        }
        Ok(RoleCapability { role, actor_ref })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Distinguishes operator provisioning from an unverified application declaration.
pub enum EnrolmentOrigin {
    Operator,
    Workload,
}

#[derive(Debug)]
/// Sealed enrolment authority minted only by the constitutional bootstrap holder.
pub struct EnrolmentCapability {
    pub(crate) tenant: crate::domain::TenantId,
    pub(crate) application: crate::domain::ApplicationId,
    pub(crate) actor_ref: ActorRef,
    pub(crate) origin: EnrolmentOrigin,
}

impl EnrolmentCapability {
    pub(crate) fn ceremony_roles(&self) -> (RoleCapability, RoleCapability, RoleCapability) {
        let role = |role| RoleCapability {
            role,
            actor_ref: self.actor_ref.clone(),
        };
        (
            role(IdentityActorRole::IdentityProvisioner),
            role(IdentityActorRole::ConstitutionalPolicyAuthority),
            role(IdentityActorRole::IdentityAdjudicator),
        )
    }
}

impl std::fmt::Debug for ConstitutionalBootstrap {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ConstitutionalBootstrap")
            .finish_non_exhaustive()
    }
}

/// Proof that a privileged role was minted at bootstrap, not asserted by the caller.
///
/// No public constructor, no `Deserialize`, not `Clone`. Commands take this instead of
/// [`IdentityActor`]; journaling records [`Self::actor`], which is an audit assertion derived
/// from the capability, not an input gate.
pub struct RoleCapability {
    role: IdentityActorRole,
    actor_ref: ActorRef,
}

impl RoleCapability {
    /// Audit assertion recorded on journal events.
    pub fn actor(&self) -> IdentityActor {
        IdentityActor::new(self.role, self.actor_ref.clone())
    }

    /// The subject-controller role held inside a subject capability. Crate-private: the only
    /// callers are the register's subject-capability mints, which bind it to one subject.
    pub(crate) fn subject_controller(actor_ref: ActorRef) -> Self {
        Self {
            role: IdentityActorRole::SubjectController,
            actor_ref,
        }
    }

    /// What the adjudicator who approved a return decided by name, applied when the person
    /// completes it. Crate-private: the only caller is that completion, with the approver the
    /// return records.
    pub(crate) fn of_approved_return(approver: ActorRef) -> Self {
        Self {
            role: IdentityActorRole::IdentityAdjudicator,
            actor_ref: approver,
        }
    }

    /// Whoever presents the objection code of an open return, for which there is no accountable
    /// principal. Crate-private: the only caller stops that return.
    pub(crate) fn of_objection_code(actor_ref: ActorRef) -> Self {
        Self {
            role: IdentityActorRole::ObjectionCodeHolder,
            actor_ref,
        }
    }

    /// Unchecked mint for this crate's own unit tests, which exercise role gates directly.
    #[cfg(test)]
    pub(crate) fn for_test(role: IdentityActorRole, actor_ref: ActorRef) -> Self {
        Self { role, actor_ref }
    }
}

impl std::fmt::Debug for RoleCapability {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RoleCapability")
            .field("role", &self.role)
            .field("actor_ref", &self.actor_ref)
            .finish()
    }
}

/// Compare a minted capability against the roles a command models as competent to apply it.
pub(crate) fn require_capability(
    cap: &RoleCapability,
    allowed: &'static [IdentityActorRole],
    action: &'static str,
) -> Result<(), IdentityError> {
    if allowed.contains(&cap.role) {
        return Ok(());
    }
    Err(IdentityError::AuthorityInsufficient {
        action,
        required: allowed
            .first()
            .map(IdentityActorRole::as_token)
            .unwrap_or("none"),
        presented: cap.role.as_token(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::domain::ActorRef;

    #[test]
    fn bootstrap_mints_capabilities_for_each_modeled_role() {
        let bootstrap = ConstitutionalBootstrap::new();
        let actor_ref = ActorRef::new("actor-1").unwrap();
        for role in [
            IdentityActorRole::IdentityProvisioner,
            IdentityActorRole::IdentityAdjudicator,
            IdentityActorRole::ConstitutionalPolicyAuthority,
            IdentityActorRole::TenantAdministrator,
        ] {
            let cap = bootstrap.grant(role, actor_ref.clone()).unwrap();
            assert_eq!(cap.actor().role, role);
            assert_eq!(cap.actor().actor_ref, actor_ref);
        }
    }

    #[test]
    fn bootstrap_cannot_mint_the_subject_controller_role() {
        let bootstrap = ConstitutionalBootstrap::new();
        let refused = bootstrap
            .grant(
                IdentityActorRole::SubjectController,
                ActorRef::new("operator").unwrap(),
            )
            .unwrap_err();
        assert_eq!(
            refused,
            IdentityError::RoleNotGrantable {
                role: "subject-controller"
            }
        );
    }

    #[test]
    fn forged_identity_actor_cannot_reach_admin_commands() {
        let bootstrap = ConstitutionalBootstrap::new();
        let actor_ref = ActorRef::new("forger").unwrap();
        let forged = IdentityActor::new(IdentityActorRole::TenantAdministrator, actor_ref);
        let cap = bootstrap
            .grant(IdentityActorRole::IdentityProvisioner, forged.actor_ref)
            .unwrap();
        assert!(
            require_capability(
                &cap,
                &[IdentityActorRole::TenantAdministrator],
                "register-application"
            )
            .is_err()
        );
    }
}
