//! Bringing the database and the removals list together before the service opens.
//! [`crate::removals`] describes the list.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

use ratahq_identity::{DepartureStage, MergeMembershipOutcome, domain::MembershipId};
use ratahq_store::Store;

use super::PersistedService;
use crate::{
    error::ServiceError,
    evidence_intake::evidence_refusal,
    evidence_persistence::{EvidencePersistenceError, ReappliedErasure},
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
        let (mut list, removals) =
            RemovalsList::open(path, &self.operator, self.service.core.custody())?;

        let mut settled = RemovalsSettled::default();

        // Resolve every repair before considering any departure, including a split
        // committed immediately before a crash that prevented its append.
        let repairs: BTreeSet<_> = self
            .service
            .identity()
            .repaired_merges()
            .map(|merge| list.merge_tag(merge))
            .collect();
        let mut split = repairs.clone();
        for entry in &removals {
            if let Removal::Split { merge } = entry {
                split.insert(merge.clone());
            }
        }
        // A replacement may name a merge successor or an already superseded
        // origin. The latter never changes state during departure replay.
        let mut relations = BTreeMap::<_, Vec<_>>::new();
        for merge in self.service.identity().standing_merges() {
            if !split.contains(&list.merge_tag(merge)) {
                continue;
            }
            list.split_departures
                .entry(merge.merge_id.clone())
                .or_default();
            for entry in &merge.memberships {
                match &entry.outcome {
                    MergeMembershipOutcome::RemainedCurrent => continue,
                    MergeMembershipOutcome::SupersededIntoExisting { .. } => {}
                    MergeMembershipOutcome::SupersededWithSuccessor {
                        successor_membership,
                    } => {
                        relations
                            .entry(successor_membership)
                            .or_default()
                            .push((merge, entry));
                    }
                }
                relations
                    .entry(&entry.origin_membership)
                    .or_default()
                    .push((merge, entry));
            }
        }
        // The furthest stage each listed person reached.
        let mut departures: BTreeMap<MembershipId, DepartureStage> = BTreeMap::new();
        let mut erasures = Vec::new();
        // The highest departed id that an older copy of the register would give out again.
        let mut reissuable: Option<MembershipId> = None;
        for (index, removal) in removals.into_iter().enumerate() {
            match removal {
                Removal::Departure {
                    membership,
                    earlier,
                    stage,
                } => {
                    let mut present = false;
                    let applicable = earlier
                        .iter()
                        .filter(|origin| origin.through.iter().all(|merge| !split.contains(merge)))
                        .map(|origin| &origin.membership);
                    for listed in std::iter::once(&membership).chain(applicable) {
                        let id = MembershipId::new(listed.membership_id.clone()).map_err(|_| {
                            ServiceError::RemovalsRefused {
                                detail: format!("invalid membership on line {}", index + 2),
                            }
                        })?;
                        if let Some(held) = self.service.identity().membership(&id) {
                            // Nothing is written yet. Skipping the entry could let a person
                            // back in who left; applying it could end somebody else's
                            // membership.
                            if !list.is_listed(listed, held) {
                                return Err(ServiceError::RemovalsRefused {
                                    detail: format!(
                                        "line {} is the departure of a membership whose id this \
                                         database holds for another person, so the list and the \
                                         database do not belong together",
                                        index + 2
                                    ),
                                });
                            }
                            for (merge, entry) in relations.get(&id).into_iter().flatten() {
                                let Some(owner) = list.split_departure_owner(
                                    &membership,
                                    entry.application.as_str(),
                                    &merge.continuing,
                                    &entry.origin_subject,
                                ) else {
                                    return Err(ServiceError::RemovalsRefused {
                                        detail: format!(
                                            "line {} does not identify a unique person for the listed split",
                                            index + 2
                                        ),
                                    });
                                };
                                list.split_departures
                                    .entry(merge.merge_id.clone())
                                    .or_default()
                                    .entry(entry.origin_membership.clone())
                                    .or_default()
                                    .insert(owner);
                            }
                            present = true;
                            let furthest = departures.entry(id.clone()).or_insert(stage);
                            *furthest = (*furthest).max(stage);
                        }
                        if self.service.identity().would_reissue(&id) {
                            reissuable = reissuable.max(Some(id));
                        }
                    }
                    settled.not_present += u64::from(!present);
                }
                Removal::Split { .. } => {}
                Removal::Erasure {
                    tenant_id,
                    transition,
                } => erasures.push((tenant_id, transition)),
            }
        }
        let list = Arc::new(list);
        // The list proves that rebound authority ended. Only adjudicators may
        // assign the relations again, so keep reporting the case until they do.
        let mut pending = Vec::new();
        for merge in self.service.identity().standing_merges() {
            if split.contains(&list.merge_tag(merge)) {
                settled.splits_pending += 1;
                if !merge.rebound_access_ended {
                    pending.push(merge.case.clone());
                }
            }
        }
        for case in pending {
            let now = crate::evidence_persistence::system_evidence_clock()();
            if now == 0 {
                return Err(ServiceError::RemovalsRefused {
                    detail: "clock unavailable for listed split".to_owned(),
                });
            }
            self.commit(|owner| owner.end_listed_split_access(&case, now))
                .await?;
        }
        if let Some(departed) = reissuable {
            self.commit(|owner| owner.retire_membership_id(&departed))
                .await?;
        }
        let missing: Vec<_> = departures
            .iter()
            .filter(|(id, stage)| self.service.identity().departure_is_missing(id, **stage))
            .map(|(id, stage)| (id.clone(), *stage))
            .collect();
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
                ReappliedErasure::Applied => settled.erasures_applied += 1,
                ReappliedErasure::AlreadyErased => {}
                ReappliedErasure::NotPresent => settled.not_present += 1,
                ReappliedErasure::OtherContent => settled.other_content += 1,
            }
        }

        let listed_before = list.len();
        for merge in repairs {
            if !list.lists_split(&merge) {
                list.append(Removal::Split { merge }).await?;
            }
        }
        let register = self.service.identity();
        // A departure applied through a merge must never become an independent
        // departure that would survive a later repair of that merge.
        let departures: Vec<_> = register
            .departures()
            .filter(|(membership, stage)| {
                departures
                    .get(&membership.membership_id)
                    .is_none_or(|covered| covered < stage)
            })
            .map(|(membership, stage)| list.departure(register, membership, stage))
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
        let register = self.service.identity();
        let departure = register.membership(membership).and_then(|membership| {
            DepartureStage::of(membership).map(|stage| list.departure(register, membership, stage))
        });
        if let Some(departure) = departure {
            list.append(departure).await?;
        }
        Ok(())
    }
}
