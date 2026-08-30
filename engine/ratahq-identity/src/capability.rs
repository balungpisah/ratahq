//! Sealed role capabilities minted only at constitutional bootstrap.
//!
//! [`RoleCapability`] closes sibling forgery of privileged roles: an in-process caller cannot
//! hand-build an [`crate::event::IdentityActor`] with `TenantAdministrator` and reach admin
//! commands, because those commands take a capability instead. [`ConstitutionalBootstrap`] is
//! returned exactly once from register construction; whoever receives it remains the in-process
//! trust root for role minting until an owning service binds capabilities to authenticated
//! sessions.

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
    pub(crate) fn new() -> Self {
        Self(())
    }

    /// Mint one role capability for an accountable actor reference.
    pub fn grant(&self, role: IdentityActorRole, actor_ref: ActorRef) -> RoleCapability {
        RoleCapability { role, actor_ref }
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
            IdentityActorRole::SubjectController,
            IdentityActorRole::IdentityAdjudicator,
            IdentityActorRole::ConstitutionalPolicyAuthority,
            IdentityActorRole::TenantAdministrator,
        ] {
            let cap = bootstrap.grant(role, actor_ref.clone());
            assert_eq!(cap.actor().role, role);
            assert_eq!(cap.actor().actor_ref, actor_ref);
        }
    }

    #[test]
    fn forged_identity_actor_cannot_reach_admin_commands() {
        let bootstrap = ConstitutionalBootstrap::new();
        let actor_ref = ActorRef::new("forger").unwrap();
        let forged = IdentityActor::new(IdentityActorRole::TenantAdministrator, actor_ref);
        let cap = bootstrap.grant(IdentityActorRole::SubjectController, forged.actor_ref);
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
