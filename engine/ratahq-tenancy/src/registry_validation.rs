//! Replay, succession and reactivation guards for the application registry.
//!
//! These free functions were extracted from `registry.rs` without behaviour change.
//! They see the registry's private items through the parent module.

use super::*;

pub(super) fn replay_identifier((): (), application: ApplicationId) -> ApplicationId {
    application
}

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

pub(super) fn singleton_tenants_awaiting(
    tenants: &BTreeMap<TenantId, TenantRecord>,
    singleton_owner: &BTreeMap<TenantId, ApplicationId>,
    singleton_ever_owned: &BTreeMap<TenantId, ApplicationId>,
) -> Vec<TenantId> {
    tenants
        .iter()
        .filter(|(id, record)| {
            record.kind() == TenantKind::SystemCreatedSingleton
                && !singleton_owner.contains_key(*id)
                && !singleton_ever_owned.contains_key(*id)
        })
        .map(|(id, _)| id.clone())
        .collect()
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
        let reactivating = transition.from == ApplicationLifecycleState::Suspended
            && matches!(
                transition.to,
                ApplicationLifecycleState::Active | ApplicationLifecycleState::Restricted
            );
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
    let mut hasher = Sha256::new();
    for field in fields {
        hasher.update((field.len() as u64).to_be_bytes());
        hasher.update(field.as_bytes());
    }
    format!("sha256:{:x}", hasher.finalize())
}
