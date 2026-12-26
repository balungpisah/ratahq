//! Bringing the database and the removals list together before the service opens.
//! [`crate::removals`] describes the list.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

use ratahq_engine::SubjectId;
use ratahq_identity::{
    AccessClosure, ClosedPerson, DepartureStage, IdentityRegister, ListedLeaves, ListedLink,
    ListedSignIn, MergeMembershipOutcome, domain::MembershipId,
};
use ratahq_store::Store;

use super::PersistedService;
use crate::{
    error::ServiceError,
    evidence_intake::evidence_refusal,
    evidence_persistence::{EvidencePersistenceError, ReappliedErasure},
    removals::{EarlierMembership, ListedMembership, Removal, RemovalsList, RemovalsSettled},
    service::RataHqService,
};

/// Departures applied in one commit.
const DEPARTURES_PER_COMMIT: usize = 100;
/// Removed sign-ins that are settled in one commit.
const SIGN_INS_PER_COMMIT: usize = 100;

/// Closings of access that the list has and this copy cannot apply yet: the split that the list
/// has of a standing merge must be repeated first, or it would close the wrong person's access.
#[derive(Default)]
pub(super) struct WaitingClosures {
    people: Vec<ClosedPerson>,
    /// The merges that the list says were undone.
    undone: BTreeSet<String>,
    list: Option<Arc<RemovalsList>>,
}

impl WaitingClosures {
    /// What is due for whoever holds the access now, for each closing that waits for no split
    /// any more.
    fn due<'a>(
        &'a self,
        register: &'a IdentityRegister,
    ) -> impl Iterator<Item = ClosedPerson> + 'a {
        self.people.iter().filter_map(move |person| {
            let list = self.list.as_ref()?;
            register.closing_due(person, |merge| self.undone.contains(&list.merge_tag(merge)))
        })
    }

    pub(super) fn holders(&self, register: &IdentityRegister) -> BTreeSet<SubjectId> {
        self.due(register).map(|person| person.subject).collect()
    }

    /// Close whatever waits for no split any more. What was closed before is left alone.
    pub(super) fn apply(&self, service: &mut RataHqService, now: u64) -> Result<(), ServiceError> {
        let closing: Vec<_> = self.due(service.identity()).collect();
        // Every listed return that was open here was stopped at the start.
        service.close_listed_access(&closing, &BTreeSet::new(), now)?;
        Ok(())
    }
}

/// People whose access is closed in one commit.
const PEOPLE_PER_COMMIT: usize = 100;

fn settle_refusal(error: EvidencePersistenceError) -> ServiceError {
    match error {
        EvidencePersistenceError::AttestationSecretAbsent => ServiceError::RemovalsRefused {
            detail: "an erasure must be applied again, but no evidence custody is configured"
                .to_owned(),
        },
        error => evidence_refusal(error),
    }
}

fn settlement_time() -> Result<u64, ServiceError> {
    match crate::evidence_persistence::system_evidence_clock()() {
        0 => Err(ServiceError::RemovalsRefused {
            detail: "the clock is unavailable".to_owned(),
        }),
        now => Ok(now),
    }
}

fn listed_id(listed: &ListedMembership, index: usize) -> Result<MembershipId, ServiceError> {
    MembershipId::new(listed.membership_id.clone()).map_err(|_| ServiceError::RemovalsRefused {
        detail: format!("invalid membership on line {}", index + 2),
    })
}

fn other_person(index: usize, what: &str) -> ServiceError {
    ServiceError::RemovalsRefused {
        detail: format!(
            "line {} is the {what} of a membership whose id this database holds for another \
             person, so the list and the database do not belong together",
            index + 2
        ),
    }
}

/// The memberships an entry names, without those reached through a merge that was split.
fn applicable<'a>(
    membership: &'a ListedMembership,
    earlier: &'a [EarlierMembership],
    split: &BTreeSet<String>,
) -> Vec<&'a ListedMembership> {
    std::iter::once(membership)
        .chain(
            earlier
                .iter()
                .filter(|origin| origin.through.iter().all(|merge| !split.contains(merge)))
                .map(|origin| &origin.membership),
        )
        .collect()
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

    /// Commit one step of the settlement, once the rows it leaves are ones a start accepts.
    async fn settle<Outcome>(
        &mut self,
        step: impl FnOnce(&mut crate::RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        self.commit(|owner| {
            let outcome = step(owner)?;
            owner.identity().check_start_rules()?;
            Ok(outcome)
        })
        .await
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
        let repairs: Vec<_> = self
            .service
            .identity()
            .repaired_merges()
            .map(|merge| list.split(merge))
            .collect();
        let mut cancellations = BTreeMap::<String, BTreeSet<String>>::new();
        // By split, the leaves shown not to have come through what it ended.
        let mut own = BTreeMap::<String, BTreeSet<String>>::new();
        // A terminal commit may have reached disk before its list append.
        let mut closed: BTreeSet<_> = self
            .service
            .identity()
            .departures()
            .filter(|(_, stage)| *stage == DepartureStage::Closed)
            .filter_map(|(row, _)| row.departure_id().map(str::to_owned))
            .collect();
        // What returns closed. A completed one may have reached disk before its list appends, and
        // a leave it cancelled must not be applied again.
        let mut returned_leaves = BTreeSet::new();
        for subject in self.service.identity().subjects() {
            for entry in list.closed_access(self.service.identity(), subject) {
                if let Removal::LeaveCancelled { leave } = entry {
                    returned_leaves.insert(leave);
                }
            }
        }
        let mut returns_over = BTreeSet::new();
        let mut sign_ins_back = BTreeSet::new();
        let mut access = BTreeMap::<String, BTreeMap<String, AccessClosure>>::new();
        for entry in &removals {
            match entry {
                Removal::ReturnOver { return_id } => {
                    returns_over.insert(return_id.clone());
                }
                Removal::SignInBack { removal } => {
                    sign_ins_back.insert(removal.clone());
                }
                Removal::AccessClosed {
                    person_check,
                    closure,
                    for_good,
                    recorders,
                } => {
                    access.entry(person_check.clone()).or_default().insert(
                        closure.clone(),
                        AccessClosure {
                            for_good: *for_good,
                            recorders: recorders.clone(),
                        },
                    );
                }
                Removal::LeaveCancelled { leave } => {
                    returned_leaves.insert(leave.clone());
                }
                _ => {}
            }
        }
        for entry in repairs.iter().chain(&removals) {
            if let Removal::Departure {
                leave,
                after_splits,
                ..
            } = entry
            {
                for merge in after_splits {
                    own.entry(merge.clone()).or_default().insert(leave.clone());
                }
            }
            match entry {
                Removal::Split {
                    merge,
                    cancelled,
                    kept,
                } => {
                    cancellations
                        .entry(merge.clone())
                        .or_default()
                        .extend(cancelled.iter().cloned());
                    own.entry(merge.clone())
                        .or_default()
                        .extend(kept.iter().cloned());
                }
                Removal::Departure {
                    stage: DepartureStage::Closed,
                    leave,
                    ..
                } => {
                    closed.insert(leave.clone());
                }
                _ => {}
            }
        }
        let split: BTreeSet<_> = cancellations.keys().cloned().collect();
        let cancelled: BTreeSet<_> = cancellations
            .values()
            .flatten()
            .chain(&returned_leaves)
            .filter(|id| !closed.contains(*id))
            .cloned()
            .collect();
        let mut notices = BTreeMap::new();
        let mut facts = BTreeMap::new();
        // A replacement may name a merge successor or an already superseded
        // origin. The latter never changes state during departure replay.
        let mut relations = BTreeMap::<_, Vec<_>>::new();
        for merge in self.service.identity().standing_merges() {
            let tag = list.merge_tag(merge);
            if !split.contains(&tag) {
                continue;
            }
            list.split_departures
                .entry(merge.merge_id.clone())
                .or_default()
                .own
                .extend(own.get(&tag).into_iter().flatten().cloned());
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
        // The last link or unlink of each membership here, where this copy lacks it.
        let mut links = BTreeMap::<MembershipId, ListedLink>::new();
        // Every sign-in that was removed, in the order of the list.
        let mut sign_ins = Vec::new();
        // The highest listed id that an older copy of the register would give out again.
        let mut reissuable: Option<MembershipId> = None;
        for (index, removal) in removals.into_iter().enumerate() {
            let line = index as u64 + 1;
            match removal {
                Removal::Departure {
                    leave,
                    starter,
                    notified,
                    membership,
                    earlier,
                    stage,
                    replayed_close,
                    after_splits: _,
                } => {
                    if cancelled.contains(&leave) {
                        let id = MembershipId::new(membership.membership_id.clone())?;
                        if let Some(held) = self.service.identity().membership(&id)
                            && list.is_listed(&membership, held)
                        {
                            notices.insert(leave, BTreeMap::from([(id, notified)]));
                        }
                        continue;
                    }
                    // Where two open leaves meet on one membership of an older copy, it
                    // takes the one a repeated split still has to judge.
                    let judged = own.values().any(|leaves| leaves.contains(&leave));
                    let mut present = false;
                    let applicable = applicable(&membership, &earlier, &split);
                    for listed in &applicable {
                        let id = listed_id(listed, index)?;
                        if let Some(held) = self.service.identity().membership(&id) {
                            // Nothing is written yet. Skipping the entry could let a person
                            // back in who left; applying it could end somebody else's
                            // membership.
                            if !list.is_listed(listed, held) {
                                return Err(other_person(index, "departure"));
                            }
                            // A closure still advances the stage. If the leave was
                            // replayed, only its original entries identify who left.
                            if !replayed_close {
                                for (merge, entry) in relations.get(&id).into_iter().flatten() {
                                    list.record_split_departure(
                                        merge,
                                        entry,
                                        &leave,
                                        &earlier,
                                        &applicable,
                                    );
                                }
                            }
                            present = true;
                            let furthest = departures.entry(id.clone()).or_insert(stage);
                            // The product knows of the membership that was left, not of others
                            // the leave is applied to here.
                            let told = notified && *listed == &membership;
                            let candidate = (stage, !judged, leave.clone(), starter.clone(), told);
                            let current =
                                facts.entry(id.clone()).or_insert_with(|| candidate.clone());
                            if candidate > *current {
                                *current = candidate;
                            }
                            *furthest = (*furthest).max(stage);
                        }
                        if self.service.identity().would_reissue(&id) {
                            reissuable = reissuable.max(Some(id));
                        }
                    }
                    settled.not_present += u64::from(!present);
                }
                link @ (Removal::Link { .. } | Removal::Unlink { .. }) => {
                    let (what, membership, earlier, turn, linked_by, kept_closed) = match link {
                        Removal::Link {
                            membership,
                            earlier,
                            turn,
                            linked_by,
                        } => {
                            let by = Some(linked_by);
                            ("link", membership, earlier, turn, by, BTreeMap::new())
                        }
                        Removal::Unlink {
                            membership,
                            earlier,
                            turn,
                            kept_closed,
                        } => ("unlink", membership, earlier, turn, None, kept_closed),
                        _ => continue,
                    };
                    // The copy that has this one has what became of the earlier ones too.
                    let known = self
                        .service
                        .identity()
                        .membership(&listed_id(&membership, index)?)
                        .is_some_and(|held| held.link_turn() >= turn);
                    let mut present = false;
                    for listed in applicable(&membership, &earlier, &split) {
                        let id = listed_id(listed, index)?;
                        if let Some(held) = self.service.identity().membership(&id) {
                            if !list.is_listed(listed, held) {
                                return Err(other_person(index, what));
                            }
                            present = true;
                            if !known && held.applied_line() < line {
                                let last = links.entry(id.clone()).or_insert(ListedLink {
                                    line,
                                    turn,
                                    linked_by: None,
                                    kept_closed: BTreeMap::new(),
                                });
                                last.line = line;
                                last.turn = last.turn.max(turn);
                                last.linked_by.clone_from(&linked_by);
                                for (account, closed) in &kept_closed {
                                    let kept = last.kept_closed.entry(account.clone());
                                    kept.or_default().extend(closed.iter().cloned());
                                }
                            }
                        }
                        if self.service.identity().would_reissue(&id) {
                            reissuable = reissuable.max(Some(id));
                        }
                    }
                    settled.not_present += u64::from(!present);
                }
                Removal::SignInRemoved {
                    removal,
                    membership,
                    earlier,
                    sign_in,
                    last,
                } => {
                    let (mut memberships, mut named) = (BTreeSet::new(), BTreeSet::new());
                    for listed in applicable(&membership, &earlier, &split) {
                        let id = listed_id(listed, index)?;
                        named.insert(id.clone());
                        if self.service.identity().would_reissue(&id) {
                            reissuable = reissuable.max(Some(id.clone()));
                        }
                        if let Some(held) = self.service.identity().membership(&id) {
                            if !list.is_listed(listed, held) {
                                return Err(other_person(index, "removed sign-in"));
                            }
                            memberships.insert(id);
                        }
                    }
                    settled.not_present += u64::from(memberships.is_empty());
                    sign_ins.push(ListedSignIn {
                        back: sign_ins_back.contains(&removal),
                        account: listed_id(&membership, index)?,
                        id: removal,
                        memberships,
                        named,
                        check: sign_in,
                        last,
                    });
                }
                Removal::Split { .. }
                | Removal::SignInBack { .. }
                | Removal::ReturnOver { .. }
                | Removal::AccessClosed { .. }
                | Removal::LeaveCancelled { .. } => {}
                Removal::Erasure {
                    tenant_id,
                    transition,
                } => erasures.push((tenant_id, transition)),
            }
        }
        let split_departures = Arc::new(std::mem::take(&mut list.split_departures));
        let list = Arc::new(list);
        // The list proves that rebound authority ended. Only adjudicators may
        // assign the relations again, so keep reporting the case until they do.
        let mut pending = Vec::new();
        for merge in self.service.identity().standing_merges() {
            if split.contains(&list.merge_tag(merge)) {
                settled.splits_pending += 1;
                let listed: BTreeMap<_, _> = cancellations[&list.merge_tag(merge)]
                    .iter()
                    .filter(|id| !merge.cancelled_leaves.contains_key(*id))
                    .filter_map(|id| notices.get(id).map(|row| (id.clone(), row.clone())))
                    .collect();
                if !merge.added_access_ended || !listed.is_empty() {
                    let leaves = ListedLeaves {
                        closed: closed.clone(),
                        cancelled: listed,
                        own: split_departures
                            .get(&merge.merge_id)
                            .map(|evidence| evidence.own.clone())
                            .unwrap_or_default(),
                    };
                    pending.push((merge.case.clone(), leaves));
                }
            }
        }
        // A backup can hold a cancelled leave open without the merge whose split cancelled it.
        let stale = self.service.identity().departures().any(|(row, stage)| {
            stage == DepartureStage::Left
                && row
                    .departure_id()
                    .is_some_and(|leave| cancelled.contains(leave))
        });
        // The links after the splits. A merge that was undone before the link still stands on this
        // copy, and the link must not close the sign-in of the person it joined by mistake. The
        // order follows from the rules: a linked account that was merged is not linked again, so a
        // merge that stands here is older than every link this copy lacks.
        // A leave cancelled here may give back a sign-in that a link ends.
        //
        // One commit and one check at its end: each part may need another one, which its place
        // in the list says nothing about, before the rows are ones a start accepts.
        // An unlink may still wait for something that has ended since the last start.
        let waiting = |owner: &Self| -> BTreeSet<_> {
            let rows = owner.service.identity().waiting_unlinks();
            rows.map(|row| row.membership_id.clone()).collect()
        };
        let mut unlinks = waiting(self);
        if stale
            || !pending.is_empty()
            || !links.is_empty()
            || !unlinks.is_empty()
            || reissuable.is_some()
        {
            let now = settlement_time()?;
            self.settle(|owner| {
                for (case, leaves) in &pending {
                    owner.end_listed_split_access(case, now, leaves)?;
                }
                if stale {
                    owner.cancel_listed_leaves(&cancelled, now)?;
                }
                owner.apply_listed_links(&links)?;
                if let Some(departed) = &reissuable {
                    owner.retire_membership_id(departed)?;
                }
                Ok(())
            })
            .await?;
            for (id, last) in links {
                if last.linked_by.is_some() {
                    settled.links_applied += 1;
                } else if self
                    .service
                    .identity()
                    .membership(&id)
                    .is_some_and(|row| !row.state.is_terminal())
                {
                    // The entry also reaches those it took the place of, which ended before.
                    unlinks.insert(id);
                }
            }
            let waits = waiting(self);
            settled.unlinks_waiting = waits.len() as u64;
            settled.unlinks_applied = unlinks.difference(&waits).count() as u64;
        }
        // After the links and the cancelled leaves, which may open a removed sign-in again, and
        // before the departures, which close whatever is left. In parts: each closes only what
        // the account can do without.
        while self.service.lacks_listed_sign_ins(&sign_ins)? {
            settled.sign_ins_closed += self
                .settle(|owner| owner.apply_listed_sign_ins(&sign_ins, SIGN_INS_PER_COMMIT))
                .await?;
        }
        // Apart from those, in parts that a commit can hold: a departure only ends sign-ins, so
        // every part of them leaves rows that a start accepts.
        let missing: Vec<_> = departures
            .iter()
            .filter(|(id, stage)| self.service.identity().departure_is_missing(id, **stage))
            .map(|(id, stage)| (id.clone(), *stage))
            .collect();
        for batch in missing.chunks(DEPARTURES_PER_COMMIT) {
            let now = settlement_time()?;
            self.settle(|owner| {
                for (membership, stage) in batch {
                    let (_, _, id, starter, notified) = &facts[membership];
                    owner.apply_recorded_departure(
                        membership,
                        *stage,
                        Some((id, starter.as_ref(), *notified)),
                        Some(now),
                    )?;
                }
                Ok(())
            })
            .await?;
            settled.departures_applied += batch.len() as u64;
        }

        // Only now: a leave that is open or cancelled again must not bring a sign-in back.
        let open_and_over = |owner: &Self| {
            returns_over
                .iter()
                .filter(|id| owner.service.identity().open_return_by_id(id).is_some())
                .cloned()
                .collect::<Vec<_>>()
        };
        settled.returns_stopped = open_and_over(self).len() as u64;
        // By whoever holds the access in this copy.
        let mut closing = BTreeMap::<SubjectId, BTreeMap<_, _>>::new();
        let mut waiting = Vec::new();
        if !access.is_empty() {
            let register = self.service.identity();
            for subject in register.subjects() {
                let Some(entries) = access.remove(&list.closed_person_check(subject)) else {
                    continue;
                };
                let listed = ClosedPerson {
                    subject: subject.clone(),
                    closures: entries,
                };
                match register.closing_due(&listed, |merge| split.contains(&list.merge_tag(merge)))
                {
                    Some(due) if due.closures.is_empty() => {}
                    Some(due) => closing.entry(due.subject).or_default().extend(due.closures),
                    None => waiting.push(listed),
                }
            }
            settled.not_present += access.len() as u64;
        }
        let closing: Vec<_> = closing
            .into_iter()
            .map(|(subject, closures)| ClosedPerson { subject, closures })
            .collect();
        for batch in closing.chunks(PEOPLE_PER_COMMIT) {
            let now = settlement_time()?;
            settled.access_closed += self
                .settle(|owner| owner.close_listed_access(batch, &returns_over, now))
                .await?;
        }
        let stopping = open_and_over(self);
        if !stopping.is_empty() {
            let now = settlement_time()?;
            self.settle(|owner| owner.stop_listed_returns(&stopping, now))
                .await?;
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

        settled.sign_ins_left_open = self.service.identity().removed_sign_ins_open().len() as u64;

        let listed_before = list.len();
        for repair in repairs {
            // The same case may have cancelled another leave on a restored copy.
            // Append deduplicates the complete decision, including its leaves.
            list.append(repair).await?;
        }
        let register = self.service.identity();
        let merged_at = self.service.merges_applied_at();
        // A departure applied through a merge must never become an independent
        // departure that would survive a later repair of that merge.
        let departures: Vec<_> = register
            .departures()
            .filter_map(|(membership, stage)| {
                let covered = departures.get(&membership.membership_id);
                if membership.departure_was_replayed()
                    && covered.is_some_and(|prior| *prior >= stage)
                {
                    return None;
                }
                Some(list.departure(register, membership, stage, covered.is_some(), &merged_at))
            })
            .collect();
        for departure in departures {
            list.append(departure?).await?;
        }
        let closed: Vec<_> = register
            .subjects()
            .flat_map(|subject| list.closed_access(register, subject))
            .collect();
        for entry in closed {
            list.append(entry).await?;
        }
        // What was only applied again here is already listed under the link or unlink itself.
        let linked: Vec<_> = self
            .service
            .identity()
            .linked_memberships()
            .map(|membership| list.link(self.service.identity(), membership))
            .collect();
        for link in linked {
            list.append(link).await?;
        }
        let register = self.service.identity();
        for entry in list.removed_sign_ins(register, register.with_removed_sign_ins()) {
            list.append(entry).await?;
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
        self.waiting_closures = Arc::new(WaitingClosures {
            people: waiting,
            undone: split,
            list: Some(Arc::clone(&list)),
        });
        self.removals = Some(list);
        self.service.core.split_departures = Some(split_departures);
        self.service.core.returns_over = Some(Arc::new(returns_over));
        self.publish_read_authority();
        Ok(settled)
    }
}

impl<S: Store> PersistedService<S> {
    /// List what was just committed about this person's returns and closed access. Like
    /// [`Self::list_departure`], and what is listed already stays as it is.
    pub(crate) async fn list_closed_access(&self, subject: &SubjectId) -> Result<(), ServiceError> {
        let Some(list) = &self.removals else {
            return Ok(());
        };
        for entry in list.closed_access(self.service.identity(), subject) {
            list.append(entry).await?;
        }
        Ok(())
    }

    /// List the link or unlink just committed for `membership`, like [`Self::list_departure`].
    pub(crate) async fn list_link(&self, membership: &MembershipId) -> Result<(), ServiceError> {
        let register = self.service.identity();
        if let Some(list) = &self.removals
            && let Some(membership) = register.membership(membership)
        {
            list.append(list.link(register, membership)).await?;
        }
        Ok(())
    }

    /// List what was just committed about the sign-ins that were removed from `memberships`: a new
    /// removal, or that one of them came back. Every commit does this for the rows it wrote, since
    /// many commands can bring a sign-in to an account. A failure is reported like the one of
    /// [`Self::list_departure`].
    pub(super) async fn list_sign_ins(
        &self,
        memberships: &[MembershipId],
    ) -> Result<(), ServiceError> {
        let Some(list) = &self.removals else {
            return Ok(());
        };
        let register = self.service.identity();
        let rows = memberships.iter().filter_map(|id| register.membership(id));
        for entry in list.removed_sign_ins(register, rows) {
            list.append(entry).await?;
        }
        Ok(())
    }

    /// List the departure just committed for `membership`. A failure is reported by
    /// [`super::PersistenceHealth`], which stops the process.
    pub(crate) async fn list_departure(
        &self,
        membership: &MembershipId,
    ) -> Result<(), ServiceError> {
        let Some(list) = &self.removals else {
            return Ok(());
        };
        let register = self.service.identity();
        let merged_at = self.service.merges_applied_at();
        let departure = register.membership(membership).and_then(|membership| {
            // Settlement has already listed the leave of any replayed membership.
            DepartureStage::of(membership)
                .map(|stage| list.departure(register, membership, stage, true, &merged_at))
        });
        if let Some(departure) = departure {
            list.append(departure?).await?;
        }
        Ok(())
    }
}
