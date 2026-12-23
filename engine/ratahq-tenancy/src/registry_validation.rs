//! Replay and succession guards for the application registry.

use super::*;

pub(super) fn require_registry_administrator(
    role: RegistryRole,
    action: &'static str,
) -> Result<(), TenancyError> {
    if role.may_administer_registry() {
        return Ok(());
    }
    Err(TenancyError::RoleNotCompetent {
        action,
        presented: role,
    })
}

/// In ascending order, so the first is the tenant a refusal names.
pub(super) fn singleton_tenants_awaiting(
    tenants: &CowMap<TenantId, TenantRecord>,
    singleton_owner: &CowMap<TenantId, ApplicationId>,
    singleton_ever_owned: &CowMap<TenantId, ApplicationId>,
) -> Vec<TenantId> {
    // Filter in any order, then sort only what the filter keeps.
    let mut awaiting: Vec<TenantId> = tenants
        .unordered_iter()
        .filter(|(id, record)| {
            record.kind() == TenantKind::SystemCreatedSingleton
                && !singleton_owner.contains_key(*id)
                && !singleton_ever_owned.contains_key(*id)
        })
        .map(|(id, _)| id.clone())
        .collect();
    awaiting.sort_unstable();
    awaiting
}

pub(super) fn check_successor_cross_record(
    predecessor: &ApplicationId,
    predecessor_state: Option<ApplicationLifecycleState>,
    predecessor_tenant: Option<&TenantId>,
    successor: &ApplicationRecord,
) -> Result<(), TenancyError> {
    let Some(state) = predecessor_state else {
        return Err(TenancyError::PredecessorNotFound {
            application: predecessor.clone(),
        });
    };
    if !matches!(
        state,
        ApplicationLifecycleState::Decommissioning | ApplicationLifecycleState::Tombstoned
    ) {
        return Err(TenancyError::SuccessorRequiresRetiredPredecessor {
            predecessor: predecessor.clone(),
            state,
        });
    }
    if successor.application() == predecessor {
        return Err(TenancyError::SuccessorMustNotReusePredecessorMaterial {
            predecessor: predecessor.clone(),
            what: "identifier",
        });
    }
    if let Some(previous) = predecessor_tenant
        && previous == successor.owning_tenant()
    {
        return Err(TenancyError::SuccessorMustNotReusePredecessorMaterial {
            predecessor: predecessor.clone(),
            what: "owning tenant, which a succession exists to change",
        });
    }
    Ok(())
}

/// A length-prefixed digest over the fields that make one attempt the same attempt.
pub(super) fn digest_of<'a>(fields: impl IntoIterator<Item = &'a str>) -> String {
    ratahq_canonical::sha256_digest(&ratahq_canonical::length_prefixed(fields))
}
