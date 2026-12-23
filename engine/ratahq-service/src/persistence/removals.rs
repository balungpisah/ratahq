//! Bringing the database and the removals list together before the service opens.
//! [`crate::removals`] describes the list.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

use ratahq_identity::{DepartureStage, domain::MembershipId};
use ratahq_store::Store;

use super::PersistedService;
use crate::{
    error::ServiceError,
    evidence_intake::evidence_refusal,
    evidence_persistence::EvidencePersistenceError,
    removals::{Removal, RemovalsList, RemovalsSettled},
};

/// Departures applied in one commit.
const DEPARTURES_PER_COMMIT: usize = 100;

fn settle_refusal(error: EvidencePersistenceError) -> ServiceError {
    match error {
        EvidencePersistenceError::AttestationSecretAbsent => ServiceError::RemovalsRefused {
            detail: "an erasure must be applied again, but no evidence custody is configured"
                .to_owned(),
        },
        error => evidence_refusal(error),
    }
}

impl<S: Store + 'static> PersistedService<S> {
    /// Create an empty removals list for this service. An existing file is never replaced.
    pub fn create_removals(&self, path: &Path) -> Result<(), ServiceError> {
        Ok(RemovalsList::create(
            path,
            &self.operator,
            self.service.core.custody(),
        )?)
    }

    /// Create the removals list of a service that never held anything; call it before genesis.
    /// A missing list beside a database with a history is a lost list: nothing is created, and
    /// [`Self::settle_removals`] refuses.
    pub fn begin_removals(&self, path: &Path) -> Result<(), ServiceError> {
        if self.service.registry().requires_genesis() && !path.exists() {
            self.create_removals(path)?;
        }
        Ok(())
    }

    /// Open the removals list, apply every removal this database lacks, then list every removal
    /// it has and the list lacks. From here on each departure and erasure is listed right after
    /// its commit. Must finish before the service answers anybody.
    pub async fn settle_removals(&mut self, path: &Path) -> Result<RemovalsSettled, ServiceError> {
        self.ensure_command_ready()?;
        let (list, removals) =
            RemovalsList::open(path, &self.operator, self.service.core.custody())?;
        let list = Arc::new(list);
        let mut settled = RemovalsSettled::default();

        // The furthest stage each listed person reached.
        let mut departures: BTreeMap<MembershipId, DepartureStage> = BTreeMap::new();
        let mut erasures = Vec::new();
        // The highest departed id that an older copy of the register would give out again.
        let mut reissuable: Option<MembershipId> = None;
        for removal in removals {
            match removal {
                Removal::Departure {
                    membership_id,
                    person_check,
                    stage,
                } => {
                    let departed = MembershipId::new(membership_id).ok();
                    let held = departed
                        .as_ref()
                        .and_then(|id| self.service.identity().membership(id))
                        .filter(|membership| list.person_check(membership) == person_check);
                    match held {
                        Some(membership) => {
                            let furthest = departures
                                .entry(membership.membership_id.clone())
                                .or_insert(stage);
                            *furthest = (*furthest).max(stage);
                        }
                        None => settled.not_present += 1,
                    }
                    reissuable = reissuable
                        .max(departed.filter(|id| self.service.identity().would_reissue(id)));
                }
                Removal::Erasure {
                    tenant_id,
                    transition,
                } => erasures.push((tenant_id, transition)),
            }
        }
        if let Some(departed) = reissuable {
            self.commit(|owner| owner.retire_membership_id(&departed))
                .await?;
        }
        departures.retain(|id, stage| self.service.identity().departure_is_missing(id, *stage));
        let missing: Vec<_> = departures.into_iter().collect();
        for batch in missing.chunks(DEPARTURES_PER_COMMIT) {
            self.commit(|owner| {
                for (membership, stage) in batch {
                    owner.reapply_departure(membership, *stage)?;
                }
                Ok(())
            })
            .await?;
            settled.departures_applied += batch.len() as u64;
        }

        for (tenant, erasure) in erasures {
            match self
                .evidence
                .reapply_erasure(&tenant, &erasure)
                .await
                .map_err(settle_refusal)?
            {
                Some(true) => settled.erasures_applied += 1,
                Some(false) => {}
                None => settled.not_present += 1,
            }
        }

        let listed_before = list.len();
        let departures: Vec<_> = self
            .service
            .identity()
            .departures()
            .map(|(membership, stage)| list.departure(membership, stage))
            .collect();
        for departure in departures {
            list.append(departure).await?;
        }
        let mut tenants: BTreeSet<_> = self.service.registry().tenant_ids().cloned().collect();
        if let Some(catalog) = self.service.core.contextual_evidence() {
            tenants.extend(catalog.keys().signer_tenants());
        }
        for tenant in tenants {
            let erasures = self
                .evidence
                .unlisted_erasures(&tenant, |id| list.lists_erasure(&tenant, id))
                .await
                .map_err(settle_refusal)?;
            for transition in erasures {
                list.append(Removal::Erasure {
                    tenant_id: tenant.clone(),
                    transition: Box::new(transition),
                })
                .await?;
            }
        }
        settled.listed = list.len();
        settled.appended = settled.listed - listed_before;

        self.evidence.list_removals(Arc::clone(&list));
        self.health.watch_removals(Arc::clone(&list));
        self.removals = Some(list);
        Ok(settled)
    }
}

impl<S: Store> PersistedService<S> {
    /// List the departure just committed for `membership`. A failure is reported by
    /// [`super::PersistenceHealth`], which stops the process.
    pub(super) async fn list_departure(
        &self,
        membership: &MembershipId,
    ) -> Result<(), ServiceError> {
        let Some(list) = &self.removals else {
            return Ok(());
        };
        let departure = self
            .service
            .identity()
            .membership(membership)
            .and_then(|membership| {
                DepartureStage::of(membership).map(|stage| list.departure(membership, stage))
            });
        if let Some(departure) = departure {
            list.append(departure).await?;
        }
        Ok(())
    }
}
