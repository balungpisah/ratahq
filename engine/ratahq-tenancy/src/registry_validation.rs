//! Replay, succession and reactivation guards for the application registry.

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

pub(super) fn check_reactivation_epoch_chronology(
    history: &LifecycleHistory,
    credentials: &CredentialLedger,
) -> Result<(), TenancyError> {
    let application = history.application();
    for transition in history.transitions() {
        let reactivating = is_reactivation(transition.from, transition.to);
        match (reactivating, transition.credential_epoch) {
            (false, CredentialEpochSignal::NoNewEpoch) => {}
            (false, CredentialEpochSignal::NewEpochMinted(epoch)) => {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {application} records new epoch {epoch} on {} -> {}, which \
                         is not a reactivation",
                        transition.from, transition.to
                    ),
                });
            }
            (true, CredentialEpochSignal::NoNewEpoch) => {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {application} records a reactivation without naming a \
                         minted epoch"
                    ),
                });
            }
            (true, CredentialEpochSignal::NewEpochMinted(epoch)) => {
                let Some(record) = credentials.epoch(application, epoch) else {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "application {application} records reactivation minting epoch \
                             {epoch}, which the credential ledger does not hold"
                        ),
                    });
                };
                let prior_revoked = credentials.epochs(application).any(|existing| {
                    existing.epoch() < epoch && existing.state() == CredentialEpochState::Revoked
                });
                if !prior_revoked {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "application {application} reactivation names epoch {epoch} without \
                             a distinct prior revoked epoch"
                        ),
                    });
                }
                if record.created_at() != transition.effective_at {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "application {application} reactivation at {} names epoch {epoch} \
                             created at {}",
                            transition.effective_at,
                            record.created_at()
                        ),
                    });
                }
            }
        }
    }
    // Suspension revokes the live credential epoch (see `transition`), so a suspended
    // application with an active epoch describes a state live publication never produces. A
    // validly signed snapshot that flips a revoked epoch back to active while the lifecycle
    // stays suspended is refused here rather than trusted (IDTEN-05, independent review).
    if history.current_state() == ApplicationLifecycleState::Suspended
        && let Some(active) = credentials.active_epoch(application)
    {
        return Err(TenancyError::RestoreRevalidationFailed {
            detail: format!(
                "application {application} is suspended but credential epoch {} is active; \
                 suspension revokes the live epoch",
                active.epoch()
            ),
        });
    }
    Ok(())
}

/// A length-prefixed digest over the fields that make one attempt the same attempt.
pub(super) fn digest_of<'a>(fields: impl IntoIterator<Item = &'a str>) -> String {
    ratahq_canonical::sha256_digest(&ratahq_canonical::length_prefixed(fields))
}
