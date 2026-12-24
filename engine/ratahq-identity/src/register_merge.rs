//! Person merge and erroneous-merge split for the identity register: the adjudicator's
//! authorizations, the retained merge manifest, and the two commands.

use std::collections::BTreeMap;

use super::*;
use crate::domain::ActorRef;

/// What a merge did to one membership. Nothing is bulk copied; each outcome names the exact
/// individually authorized transition that was applied.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "outcome", rename_all = "kebab-case")]
pub enum MergeMembershipOutcome {
    /// The continuing person's own membership stayed current with advanced epochs.
    RemainedCurrent,
    /// The continuing person already held this pair; the duplicate's membership was
    /// superseded and no authority was copied into the existing one.
    SupersededIntoExisting { continuing_membership: MembershipId },
    /// The continuing person held no membership here; the duplicate's was superseded and a
    /// fresh provisional successor with a new ID and handle was created.
    SupersededWithSuccessor { successor_membership: MembershipId },
}

/// The per-membership merge audit row. `origin_subject` is the load-bearing field: it is the
/// human this relation belonged to *before* the merge, and an erroneous-merge split may
/// assign the relation to that human and to no other.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MergedMembership {
    pub origin_subject: SubjectId,
    pub origin_membership: MembershipId,
    pub origin_state: MembershipState,
    pub application: ApplicationId,
    pub outcome: MergeMembershipOutcome,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "outcome", rename_all = "kebab-case")]
pub enum MergeBindingOutcome {
    /// Uniqueness or control was unresolved, so the binding kept its reservation and resolved
    /// no login.
    Quarantined,
    /// Individually authorized and conflict-checked: the source was terminalized as
    /// transferred and a fresh binding was created under the continuing relation.
    Rebound { new_binding: BindingId },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MergedBinding {
    pub origin_subject: SubjectId,
    pub origin_membership: MembershipId,
    pub origin_binding: BindingId,
    pub outcome: MergeBindingOutcome,
}

/// The complete before/after dependency manifest of one merge. It is retained so a later
/// erroneous-merge split can reattribute every relation to the human it came from without
/// guessing, and so no relation can be assigned to a different human.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MergeRecord {
    /// Fresh for each application, even if a restored database reuses the case.
    pub merge_id: String,
    /// The list records a later split. Rebound authority was ended on restore.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rebound_access_ended: bool,
    pub case: ResolutionCaseId,
    pub continuing: SubjectId,
    pub duplicate: SubjectId,
    pub memberships: Vec<MergedMembership>,
    pub bindings: Vec<MergedBinding>,
    /// Protected lineage between the erroneous merge and its repair.
    pub split_repaired_by: Option<ResolutionCaseId>,
}

impl MergeRecord {
    /// The sign-ins invalidated when this merge is repaired, even if already unlinked.
    pub(super) fn rebound_bindings(&self) -> impl Iterator<Item = &BindingId> {
        self.bindings
            .iter()
            .filter_map(|binding| match &binding.outcome {
                MergeBindingOutcome::Rebound { new_binding } => Some(new_binding),
                MergeBindingOutcome::Quarantined => None,
            })
    }
}

/// The adjudicator's merge authorization.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MergeAuthorization {
    pub case: ResolutionCaseId,
    pub continuing: SubjectId,
    pub duplicate: SubjectId,
    /// The bindings the adjudicator individually authorized to be rebound under fresh proof.
    /// Everything not named here is quarantined: silence never rebinds.
    pub rebind: BTreeSet<BindingId>,
}

/// Independent facts from all applicable departures of one pre-merge relation.
/// An entry that names no person cannot cancel another person's recorded departure.
#[derive(Debug, Default)]
pub struct SplitDepartureEvidence {
    pub owners: BTreeSet<SubjectId>,
    pub undecided: bool,
}

/// How one pre-merge relation is reattributed by a split.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "assignment", rename_all = "kebab-case")]
pub enum SplitAssignment {
    /// Proven to remain with the human that currently holds it. Legal only where that human
    /// is also the relation's recorded origin.
    RemainsWith { subject: SubjectId },
    /// Proven to belong to a different human than the post-merge holder. The named subject
    /// must be the relation's recorded origin.
    AssignTo { subject: SubjectId },
    /// Ordinarily suspend the relation and quarantine its bindings. For a listed split
    /// with an undecided departure, separate the people without reopening the relation.
    Ambiguous,
}

/// The adjudicator's split authorization. Every membership the merge recorded must appear.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SplitAuthorization {
    pub case: ResolutionCaseId,
    pub merge_case: ResolutionCaseId,
    pub assignments: BTreeMap<MembershipId, SplitAssignment>,
}

/// The frozen proposal a second adjudicator approves, as journalled by
/// [`IdentityRegister::record_dual_control_approval`].
#[derive(Clone, Copy, Debug)]
pub struct DualControlApproval<'a> {
    /// The owning service's opaque proposal identifier.
    pub proposal: &'a str,
    /// `merge` or `split`.
    pub action: &'a str,
    pub case: &'a ResolutionCaseId,
    pub proposer: &'a ActorRef,
    pub proposer_reason_class: &'a str,
}

impl IdentityRegister {
    /// Journal that a second, distinct adjudicator approved a frozen dual-control proposal.
    ///
    /// The owning service calls this in the same command as the [`Self::merge_persons_with_id`] or
    /// [`Self::split_merge_at`] it authorizes, so a refusal of either rolls both back. The
    /// approver is the capability's actor; this crate cannot authenticate either party, so
    /// the distinctness of proposer and approver is the owning service's obligation, and it is
    /// only re-checked here as far as the recorded references allow.
    pub fn record_dual_control_approval(
        &mut self,
        cap: &RoleCapability,
        approval: DualControlApproval<'_>,
        approver_reason_class: &str,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            let DualControlApproval {
                proposal,
                action,
                case,
                proposer,
                proposer_reason_class,
            } = approval;
            require_capability(
                cap,
                &[IdentityActorRole::IdentityAdjudicator],
                "approve-dual-control-proposal",
            )?;
            if &cap.actor().actor_ref == proposer {
                return Err(IdentityError::AuthorityInsufficient {
                    action: "approve-own-dual-control-proposal",
                    required: "a second, distinct identity-adjudicator",
                    presented: "the proposing identity-adjudicator",
                });
            }
            register.require_sequence_headroom(1)?;
            register.append(
                cap,
                IdentityEventKind::DualControlApproved {
                    proposal: proposal.to_owned(),
                    action: action.to_owned(),
                    case: case.clone(),
                    proposer: proposer.clone(),
                    proposer_reason_class: proposer_reason_class.to_owned(),
                },
                EventRefs::default(),
                approver_reason_class,
                DependencyFence::NONE,
            )
        })
    }

    #[cfg(test)]
    pub fn merge_persons(
        &mut self,
        cap: &RoleCapability,
        authorization: MergeAuthorization,
    ) -> Result<MergeRecord, IdentityError> {
        let mut id = [0; 32];
        id[..8].copy_from_slice(&self.next_sequence.to_be_bytes());
        self.merge_persons_with_id(cap, authorization, id)
    }

    /// Merge two canonical records adjudicated to be one actual human.
    ///
    /// A merge is a case disposition: the duplicate must have an open resolution case with
    /// exactly this identifier. Nothing is bulk copied — each membership and binding moves
    /// through an individually authorized, conflict-checked transition, and the complete
    /// before/after manifest is retained as a [`MergeRecord`] so the merge is repairable.
    pub fn merge_persons_with_id(
        &mut self,
        cap: &RoleCapability,
        authorization: MergeAuthorization,
        random_id: [u8; 32],
    ) -> Result<MergeRecord, IdentityError> {
        self.preflighted(|register| {
            // All-or-nothing. The merge threads many individually authorized transitions together;
            // any one of them may legitimately refuse (an illegal binding transition, a rebind key
            // conflict). Applying to a working clone and committing only on full success guarantees
            // that a refusal partway through mutates nothing, rather than leaving a membership
            // superseded and its pair reservation dropped with no MergeRecord to repair from.
            register.transact(|working| working.apply_merge(cap, authorization, random_id))
        })
    }

    fn apply_merge(
        &mut self,
        cap: &RoleCapability,
        authorization: MergeAuthorization,
        random_id: [u8; 32],
    ) -> Result<MergeRecord, IdentityError> {
        require_capability(cap, &[IdentityActorRole::IdentityAdjudicator], "merge")?;
        let MergeAuthorization {
            case,
            continuing,
            duplicate,
            rebind,
        } = authorization;
        if self.merges.contains_key(&case) {
            return Err(IdentityError::MergeCaseRefused {
                case: case.to_string(),
                detail: "has already been applied".to_owned(),
            });
        }
        if continuing == duplicate {
            return Err(IdentityError::MergeCaseRefused {
                case: case.to_string(),
                detail: "names one subject as both continuing and duplicate".to_owned(),
            });
        }
        let continuing_person = self.persons.get(&continuing).cloned().ok_or_else(|| {
            IdentityError::UnknownSubject {
                subject: continuing.to_string(),
            }
        })?;
        let duplicate_person =
            self.persons
                .get(&duplicate)
                .cloned()
                .ok_or_else(|| IdentityError::UnknownSubject {
                    subject: duplicate.to_string(),
                })?;
        // High-risk recovery freezes duplicate resolution and merge/split, and a compromise is
        // the emergency fence (knowledge/architecture/authentication-session-and-recovery.md,
        // Recovery contract): neither person may be compromised or recovery-held.
        refuse_frozen_control(&continuing, &continuing_person, "be merged")?;
        refuse_frozen_control(&duplicate, &duplicate_person, "be merged")?;
        if duplicate_person.resolution.case() != Some(&case) {
            return Err(IdentityError::MergeCaseRefused {
                case: case.to_string(),
                detail: "is not the duplicate's open identity-resolution case".to_owned(),
            });
        }
        // Passkeys stay with the person they were added for. A merge can neither move them nor
        // end them without the person.
        if self.has_passkeys(&duplicate) {
            return Err(IdentityError::MergeCaseRefused {
                case: case.to_string(),
                detail: "cannot run while the duplicate person has passkeys".to_owned(),
            });
        }

        let duplicate_memberships: Vec<MembershipRecord> = self
            .memberships_of(&duplicate)
            .filter(|membership| membership.state.is_pair_reserving())
            .cloned()
            .collect();
        if duplicate_memberships
            .iter()
            .any(|membership| membership.state == MembershipState::Leaving)
        {
            return Err(IdentityError::MergeCaseRefused {
                case: case.to_string(),
                detail: "cannot run while a source membership is leaving; it must finish as terminated first"
                    .to_owned(),
            });
        }

        let mut memberships = Vec::new();
        let mut bindings = Vec::new();
        for source in duplicate_memberships {
            let existing = self
                .pair_reservations
                .get(&pair_key(&continuing, &source.application))
                .cloned();
            if let Some(existing_id) = existing.clone()
                && self
                    .memberships
                    .get(&existing_id)
                    .is_some_and(|membership| membership.state == MembershipState::Leaving)
            {
                return Err(IdentityError::MergeCaseRefused {
                    case: case.to_string(),
                    detail:
                        "the continuing pair reservation is leaving and must finish as terminated first"
                            .to_owned(),
                });
            }
            let source_bindings = self.live_bindings_of(&source.membership_id);
            self.transition_membership(
                cap,
                &source.membership_id,
                MembershipTransition::Supersede,
                "merged-into-continuing-person",
            )?;
            let (outcome, target) = match existing {
                Some(existing_id) => {
                    // The continuing relation stays current with advanced epochs. Nothing is
                    // copied into it.
                    let advanced =
                        self.advance_epochs(cap, &existing_id, "merge-advanced-epochs")?;
                    memberships.push(MergedMembership {
                        origin_subject: continuing.clone(),
                        origin_membership: existing_id.clone(),
                        origin_state: advanced,
                        application: source.application.clone(),
                        outcome: MergeMembershipOutcome::RemainedCurrent,
                    });
                    (
                        MergeMembershipOutcome::SupersededIntoExisting {
                            continuing_membership: existing_id.clone(),
                        },
                        existing_id,
                    )
                }
                None => {
                    let successor = self.open_membership(
                        cap,
                        &continuing,
                        &source.application,
                        &source.tenant,
                        &continuing_person.participation.epoch,
                        MembershipState::Provisional,
                        CreationRoute::GovernedMigration,
                    )?;
                    if let Some(record) = self.memberships.get_mut(&successor) {
                        record.predecessor = Some(source.membership_id.clone());
                    }
                    if let Some(record) = self.memberships.get_mut(&source.membership_id) {
                        record.successor = Some(successor.clone());
                    }
                    (
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership: successor.clone(),
                        },
                        successor,
                    )
                }
            };
            memberships.push(MergedMembership {
                origin_subject: duplicate.clone(),
                origin_membership: source.membership_id.clone(),
                origin_state: source.state,
                application: source.application.clone(),
                outcome,
            });
            for binding_id in source_bindings {
                let record = self.bindings.get(&binding_id).cloned().ok_or_else(|| {
                    IdentityError::UnknownBinding {
                        binding: binding_id.to_string(),
                    }
                })?;
                if rebind.contains(&binding_id) {
                    self.transition_binding(
                        cap,
                        &binding_id,
                        BindingTransition::Transfer,
                        "merge-rebind-source",
                    )?;
                    let new_binding = self.attach_binding(
                        cap,
                        &target,
                        record.key.clone(),
                        record.sign_in_route.clone(),
                        record.proof_class,
                        BindingCause::MergeRebind,
                        BindingState::Active,
                    )?;
                    if let Some(new_record) = self.bindings.get_mut(&new_binding) {
                        new_record.predecessor = Some(binding_id.clone());
                    }
                    if let Some(old_record) = self.bindings.get_mut(&binding_id) {
                        old_record.successor = Some(new_binding.clone());
                    }
                    bindings.push(MergedBinding {
                        origin_subject: duplicate.clone(),
                        origin_membership: source.membership_id.clone(),
                        origin_binding: binding_id,
                        outcome: MergeBindingOutcome::Rebound { new_binding },
                    });
                } else {
                    // An unrebound binding ends quarantined, keeping its reservation. A binding
                    // that is already quarantined is left as it is: re-issuing the Quarantine
                    // edge would be an illegal transition and abort the whole merge.
                    if record.state == BindingState::Active {
                        self.transition_binding(
                            cap,
                            &binding_id,
                            BindingTransition::Quarantine,
                            "merge-unresolved-binding",
                        )?;
                    }
                    bindings.push(MergedBinding {
                        origin_subject: duplicate.clone(),
                        origin_membership: source.membership_id.clone(),
                        origin_binding: binding_id,
                        outcome: MergeBindingOutcome::Quarantined,
                    });
                }
            }
        }

        // Both person epochs validated before either person is touched.
        let next_duplicate_epoch = self
            .persons
            .get(&duplicate)
            .map(|person| checked_advance(person.person_epoch, "person-epoch"))
            .transpose()?;
        let next_continuing_epoch = self
            .persons
            .get(&continuing)
            .map(|person| checked_advance(person.person_epoch, "person-epoch"))
            .transpose()?;
        if let Some(person) = self.persons.get_mut(&duplicate)
            && let Some(next) = next_duplicate_epoch
        {
            person.disposition = PersonDisposition::Superseded {
                continuing: continuing.clone(),
            };
            person.control = ControlState::Uncontrolled;
            person.resolution = ResolutionState::Settled;
            person.person_epoch = next;
        }
        if let Some(person) = self.persons.get_mut(&continuing)
            && let Some(next) = next_continuing_epoch
        {
            person.person_epoch = next;
            if person.resolution.case() == Some(&case) {
                person.resolution = ResolutionState::Settled;
            }
        }
        let merge_id = hex::encode(random_id);
        if random_id == [0; 32]
            || self
                .merges
                .unordered_iter()
                .any(|(_, merge)| merge.merge_id == merge_id)
        {
            return Err(IdentityError::MergeCaseRefused {
                case: case.to_string(),
                detail: "invalid or repeated merge identifier".to_owned(),
            });
        }
        let record = MergeRecord {
            merge_id,
            rebound_access_ended: false,
            case: case.clone(),
            continuing: continuing.clone(),
            duplicate: duplicate.clone(),
            memberships,
            bindings,
            split_repaired_by: None,
        };
        self.indexes.record_merge(&record);
        self.merges.insert(case.clone(), record.clone());
        self.append(
            cap,
            IdentityEventKind::PersonsMerged { case },
            EventRefs {
                subject: Some(continuing),
                person_epoch: self.persons.get(&duplicate).map(|p| p.person_epoch),
                ..EventRefs::default()
            },
            "adjudicated-same-human",
            DependencyFence::EXHAUSTIVE,
        )?;
        Ok(record)
    }

    #[cfg(test)]
    pub fn split_merge(
        &mut self,
        cap: &RoleCapability,
        authorization: SplitAuthorization,
    ) -> Result<(), IdentityError> {
        self.split_merge_at(cap, authorization, 0, None)
    }

    /// Repair an erroneous merge that joined two actual humans.
    ///
    /// Every relation the merge recorded must be individually assigned, and a relation may be
    /// assigned only to the human it is recorded as having come from: assigning it elsewhere
    /// refuses with [`IdentityError::ClaimLaunderingRefused`]. An ambiguous assignment
    /// normally suspends the relation and quarantines its bindings.
    /// Nothing favourable moves merely because it was present on the merged record: a
    /// restored person comes back uncontrolled and provisional where they have not left.
    /// For a listed repair, pass the evidence from startup by original membership.
    /// When a departure cannot be attributed and the duplicate has no known departure,
    /// only an ambiguous assignment may separate the people. It grants no membership.
    pub fn split_merge_at(
        &mut self,
        cap: &RoleCapability,
        authorization: SplitAuthorization,
        now: u64,
        departures: Option<&BTreeMap<MembershipId, SplitDepartureEvidence>>,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            // All-or-nothing, like the merge it repairs: apply on a working clone and commit only
            // on full success, so a refusal during the mutation phase mutates nothing.
            register.transact(|working| working.apply_split(cap, authorization, now, departures))
        })
    }

    fn apply_split(
        &mut self,
        cap: &RoleCapability,
        authorization: SplitAuthorization,
        now: u64,
        departures: Option<&BTreeMap<MembershipId, SplitDepartureEvidence>>,
    ) -> Result<(), IdentityError> {
        require_capability(cap, &[IdentityActorRole::IdentityAdjudicator], "split")?;
        let SplitAuthorization {
            case,
            merge_case,
            assignments,
        } = authorization;
        let merge = self.merges.get(&merge_case).cloned().ok_or_else(|| {
            IdentityError::MergeCaseRefused {
                case: merge_case.to_string(),
                detail: "was never applied, so it cannot be split".to_owned(),
            }
        })?;
        if merge.rebound_access_ended && departures.is_none() {
            return Err(IdentityError::MergeCaseRefused {
                case: merge_case.to_string(),
                detail: "listed split requires settled departure records".to_owned(),
            });
        }
        // The same freeze holds for the repair: no person the split touches may be compromised
        // or recovery-held.
        let mut touched = vec![merge.continuing.clone(), merge.duplicate.clone()];
        for assignment in assignments.values() {
            if let SplitAssignment::RemainsWith { subject }
            | SplitAssignment::AssignTo { subject } = assignment
            {
                touched.push(subject.clone());
            }
        }
        for subject in &touched {
            if let Some(person) = self.persons.get(subject) {
                refuse_frozen_control(subject, person, "take part in a split")?;
            }
        }
        if merge.split_repaired_by.is_some() || self.splits.contains(&case) {
            return Err(IdentityError::MergeCaseRefused {
                case: merge_case.to_string(),
                detail: "has already been repaired".to_owned(),
            });
        }
        for merged in &merge.memberships {
            if !assignments.contains_key(&merged.origin_membership) {
                return Err(IdentityError::SplitAssignmentIncomplete {
                    membership: merged.origin_membership.to_string(),
                });
            }
        }
        for membership in assignments.keys() {
            if !merge
                .memberships
                .iter()
                .any(|merged| &merged.origin_membership == membership)
            {
                return Err(IdentityError::SplitAssignmentForeign {
                    membership: membership.to_string(),
                    case: merge_case.to_string(),
                });
            }
        }
        let mut separate_without_membership = BTreeSet::new();
        // Validate every assignment against the recorded origin BEFORE mutating anything, so
        // a laundering attempt cannot leave a half-applied repair behind.
        for merged in &merge.memberships {
            let assignment = assignments.get(&merged.origin_membership).ok_or({
                IdentityError::SplitAssignmentIncomplete {
                    membership: merged.origin_membership.to_string(),
                }
            })?;
            let named = match assignment {
                SplitAssignment::RemainsWith { subject }
                | SplitAssignment::AssignTo { subject } => Some(subject),
                SplitAssignment::Ambiguous => None,
            };
            if let Some(named) = named
                && named != &merged.origin_subject
            {
                return Err(IdentityError::ClaimLaunderingRefused {
                    membership: merged.origin_membership.to_string(),
                    origin_subject: merged.origin_subject.to_string(),
                    attempted_subject: named.to_string(),
                });
            }
            if matches!(assignment, SplitAssignment::AssignTo { .. })
                && matches!(merged.outcome, MergeMembershipOutcome::RemainedCurrent)
            {
                return Err(IdentityError::MergeCaseRefused {
                    case: merge_case.to_string(),
                    detail: "a retained membership requires remains-with or ambiguous".to_owned(),
                });
            }
            if merge.rebound_access_ended {
                let evidence = departures.and_then(|rows| rows.get(&merged.origin_membership));
                // The list may not yet include a departure made in this process.
                // A direct departure names the membership, not which person left.
                let direct = match &merged.outcome {
                    MergeMembershipOutcome::SupersededWithSuccessor {
                        successor_membership,
                    } => self
                        .memberships
                        .get(successor_membership)
                        .is_some_and(|record| {
                            DepartureStage::of(record).is_some()
                                && (!record.departure_replayed || evidence.is_none())
                        }),
                    _ => false,
                };
                if (direct || evidence.is_some_and(|row| row.undecided))
                    && !evidence.is_some_and(|row| row.owners.contains(&merge.duplicate))
                {
                    if !matches!(assignment, SplitAssignment::Ambiguous) {
                        return Err(IdentityError::SplitDepartureUndecided);
                    }
                    separate_without_membership.insert(merged.origin_membership.clone());
                }
            }
            if matches!(assignment, SplitAssignment::RemainsWith { .. })
                && !matches!(merged.outcome, MergeMembershipOutcome::RemainedCurrent)
            {
                return Err(remains_with_superseded(
                    &merge_case,
                    &merged.origin_membership,
                ));
            }
        }

        for merged in merge.memberships.clone() {
            let assignment = assignments.get(&merged.origin_membership).ok_or({
                IdentityError::SplitAssignmentIncomplete {
                    membership: merged.origin_membership.to_string(),
                }
            })?;
            let separate = separate_without_membership.contains(&merged.origin_membership);
            let departed = if let MergeMembershipOutcome::SupersededWithSuccessor {
                successor_membership,
            } = &merged.outcome
                && merge.rebound_access_ended
                && let Some(record) = self.memberships.get(successor_membership)
                && let Some(stage) = DepartureStage::of(record)
            {
                if stage == DepartureStage::Left {
                    // Only the person can close a departure. Retire the mistaken
                    // successor even if the relation must remain unassigned.
                    self.apply_single_membership_transition(
                        cap,
                        successor_membership,
                        MembershipTransition::Supersede,
                        "split-listed-departure",
                        Some(&merge),
                    )?;
                }
                true
            } else {
                false
            };
            match (assignment, merged.outcome.clone()) {
                (SplitAssignment::RemainsWith { .. }, MergeMembershipOutcome::RemainedCurrent) => {
                    self.advance_epochs(cap, &merged.origin_membership, "split-advanced-epochs")?;
                }
                (SplitAssignment::Ambiguous, outcome) if !separate => {
                    let ambiguous = match outcome {
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership,
                        } => successor_membership,
                        _ => merged.origin_membership.clone(),
                    };
                    if self.memberships.get(&ambiguous).is_some_and(|record| {
                        next_membership_state(record.state, MembershipTransition::Suspend).is_some()
                    }) {
                        self.transition_membership(
                            cap,
                            &ambiguous,
                            MembershipTransition::Suspend,
                            "split-ambiguous-relation",
                        )?;
                    }
                    for binding_id in self.live_bindings_of(&ambiguous) {
                        if self
                            .bindings
                            .get(&binding_id)
                            .is_some_and(|record| record.state == BindingState::Active)
                        {
                            self.transition_binding(
                                cap,
                                &binding_id,
                                BindingTransition::Quarantine,
                                "split-ambiguous-binding",
                            )?;
                        }
                    }
                }
                (SplitAssignment::AssignTo { .. } | SplitAssignment::Ambiguous, outcome) => {
                    // Named assignments were checked against this origin. An
                    // undecided departure permits only separation, never re-enrolment.
                    let subject = &merged.origin_subject;
                    self.restore_person_for_split(cap, subject, &case)?;
                    let evidence =
                        departures.and_then(|records| records.get(&merged.origin_membership));
                    let predecessor = match outcome {
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership,
                        } => {
                            if !departed {
                                self.transition_membership(
                                    cap,
                                    &successor_membership,
                                    MembershipTransition::Supersede,
                                    "erroneous-merge-repair",
                                )?;
                            }
                            successor_membership
                        }
                        _ => merged.origin_membership.clone(),
                    };
                    if separate || evidence.is_some_and(|row| row.owners.contains(subject)) {
                        continue;
                    }
                    let epoch = self
                        .persons
                        .get(subject)
                        .map(|person| person.participation.epoch.clone())
                        .ok_or_else(|| IdentityError::UnknownSubject {
                            subject: subject.to_string(),
                        })?;
                    let tenant = self.owning_tenant(&merged.application)?;
                    let restored = self.open_membership(
                        cap,
                        subject,
                        &merged.application,
                        &tenant,
                        &epoch,
                        MembershipState::Provisional,
                        CreationRoute::GovernedMigration,
                    )?;
                    // A declaration follows the relation's recorded origin, not the person
                    // mistakenly selected by the merge. No account-bearing binding is copied.
                    let predecessor = if self.membership_claim(&merged.origin_membership).is_some()
                    {
                        merged.origin_membership.clone()
                    } else {
                        predecessor
                    };
                    if let Some(record) = self.memberships.get_mut(&restored) {
                        record.predecessor = Some(predecessor);
                    }
                }
                (SplitAssignment::RemainsWith { .. }, _) => {
                    // Refused during pre-validation; repeated here so no path can reach a
                    // silent no-op if the pre-validation is ever narrowed.
                    return Err(remains_with_superseded(
                        &merge_case,
                        &merged.origin_membership,
                    ));
                }
            }
        }

        // Repair every binding the merge touched so no key reservation is orphaned under a
        // superseded relation.
        for merged_binding in merge.bindings.clone() {
            match merged_binding.outcome {
                // A rebound binding carried login authority to the wrong human. It is revoked,
                // not moved back: the proper claimant must prove the key again.
                MergeBindingOutcome::Rebound { new_binding } => {
                    if self
                        .bindings
                        .get(&new_binding)
                        .is_some_and(|record| !record.state.is_terminal())
                    {
                        self.transition_binding(
                            cap,
                            &new_binding,
                            BindingTransition::Revoke,
                            "split-revoked-rebound-binding",
                        )?;
                    }
                }
                // Ordinary ambiguity keeps the reservation. When a listed departure
                // ends the relation, release it just as for a named assignment.
                MergeBindingOutcome::Quarantined => {
                    let release = separate_without_membership
                        .contains(&merged_binding.origin_membership)
                        || matches!(
                            assignments.get(&merged_binding.origin_membership),
                            Some(
                                SplitAssignment::RemainsWith { .. }
                                    | SplitAssignment::AssignTo { .. }
                            )
                        );
                    if release
                        && self
                            .bindings
                            .get(&merged_binding.origin_binding)
                            .is_some_and(|record| record.state.holds_reservation())
                    {
                        self.transition_binding(
                            cap,
                            &merged_binding.origin_binding,
                            BindingTransition::Revoke,
                            "split-released-quarantined-binding",
                        )?;
                    }
                }
            }
        }

        // The split journal entry covers the removal of authority derived from
        // rebound sign-ins. Keep the continuing person's own credentials intact.
        self.end_rebound_passkeys(&merge, now);

        if let Some(record) = self.merges.get_mut(&merge_case) {
            record.split_repaired_by = Some(case.clone());
        }
        self.splits.insert(case.clone());
        self.append(
            cap,
            IdentityEventKind::ErroneousMergeSplit { case },
            EventRefs {
                subject: Some(merge.continuing.clone()),
                ..EventRefs::default()
            },
            "erroneous-merge-repaired",
            DependencyFence::EXHAUSTIVE,
        )?;
        Ok(())
    }

    /// Revoke the access covered by a listed split without assigning any relation.
    /// The adjudicators must still repeat the split under dual control.
    pub fn end_listed_split_access(
        &mut self,
        cap: &RoleCapability,
        case: &ResolutionCaseId,
        now: u64,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::ConstitutionalPolicyAuthority],
            "listed-split",
        )?;
        self.preflighted(|register| {
            register.transact(|working| {
                let merge = working.merges.get(case).cloned().ok_or_else(|| {
                    IdentityError::MergeCaseRefused {
                        case: case.to_string(),
                        detail: "was never applied".to_owned(),
                    }
                })?;
                if merge.rebound_access_ended || merge.split_repaired_by.is_some() {
                    return Ok(());
                }
                for binding in merge.rebound_bindings() {
                    if working
                        .bindings
                        .get(binding)
                        .is_some_and(|record| !record.state.is_terminal())
                    {
                        working.transition_binding(
                            cap,
                            binding,
                            BindingTransition::Revoke,
                            "listed-split-revoked-binding",
                        )?;
                    }
                }
                working.end_rebound_passkeys(&merge, now);
                if let Some(record) = working.merges.get_mut(case) {
                    record.rebound_access_ended = true;
                }
                working.append(
                    cap,
                    IdentityEventKind::ListedSplitAccessEnded { case: case.clone() },
                    EventRefs {
                        subject: Some(merge.continuing),
                        ..EventRefs::default()
                    },
                    "listed-split-access-ended",
                    DependencyFence::EXHAUSTIVE,
                )?;
                Ok(())
            })
        })
    }

    fn end_rebound_passkeys(&mut self, merge: &MergeRecord, now: u64) {
        let rebound: BTreeSet<_> = merge.rebound_bindings().collect();
        if !self.passkeys.get(&merge.continuing).is_some_and(|set| {
            set.passkeys
                .values()
                .any(|key| rebound.contains(&key.added_through))
        }) {
            return;
        }
        if let Some(mut set) = self.passkeys.remove(&merge.continuing) {
            self.indexes.forget_passkeys(&set);
            // Undo the use of the replacement only when this split ends it.
            let ends_replacement = set.passkeys.values().any(|key| {
                key.replaces_after_recovery
                    && key.is_live(now)
                    && rebound.contains(&key.added_through)
            });
            set.passkeys
                .retain(|_, key| !rebound.contains(&key.added_through) && key.is_live(now));
            if set.passkeys.is_empty() && !ends_replacement {
                return;
            }
            // Never revive expired credentials. Keep a last usable key when
            // the removal request relied on a now-revoked replacement.
            if set.passkeys.values().all(|key| key.removal.is_some()) {
                for key in set.passkeys.values_mut() {
                    key.removal = None;
                }
            }
            self.indexes.record_passkeys(&merge.continuing, &set);
            self.passkeys.insert(merge.continuing.clone(), set);
        }
    }

    fn restore_person_for_split(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        case: &ResolutionCaseId,
    ) -> Result<(), IdentityError> {
        let person = self.person_mut(subject)?;
        if person.restored_by_split.as_ref() == Some(case) {
            return Ok(());
        }
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        self.require_sequence_headroom(1)?;
        let person = self.person_mut(subject)?;
        let before = person.disposition.as_token();
        person.disposition = PersonDisposition::Canonical;
        // A restored human needs a fresh controller and recovery grant: nothing about control
        // is inherited from the merged record.
        person.control = ControlState::Uncontrolled;
        person.restored_by_split = Some(case.clone());
        person.person_epoch = person_epoch;
        self.append(
            cap,
            IdentityEventKind::PersonDispositionChanged {
                before: before.to_owned(),
                after: "canonical".to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "restored-by-erroneous-merge-split",
            DependencyFence::EXHAUSTIVE,
        )?;
        Ok(())
    }
}

/// Refuse a merge or split touching a person whose control is frozen: `compromised` (the
/// emergency fence) or `recovery-held` (a high-risk recovery in progress).
fn refuse_frozen_control(
    subject: &SubjectId,
    person: &PersonRecord,
    action: &'static str,
) -> Result<(), IdentityError> {
    if matches!(
        person.control,
        ControlState::Compromised | ControlState::RecoveryHeld
    ) {
        return Err(IdentityError::ControlNotCurrent {
            subject: subject.to_string(),
            control: person.control.as_token(),
            action,
        });
    }
    Ok(())
}

/// A relation the merge superseded has no current holder, so it cannot "remain" with anyone.
/// The adjudicator must assign it to its origin human or mark it ambiguous.
fn remains_with_superseded(
    merge_case: &ResolutionCaseId,
    membership: &MembershipId,
) -> IdentityError {
    IdentityError::MergeCaseRefused {
        case: merge_case.to_string(),
        detail: format!(
            "membership {membership} was superseded by the merge and has no current holder; \
             assign it to its origin human or mark it ambiguous"
        ),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use crate::register::test_support::*;

    #[test]
    fn a_dual_control_approval_is_journalled_and_refuses_self_approval() {
        let mut register = register();
        let proposer = ActorRef::new("proposer-1").unwrap();
        let approval = crate::DualControlApproval {
            proposal: "proposal-1",
            action: "merge",
            case: &case("case-dual-1"),
            proposer: &proposer,
            proposer_reason_class: "same-human-evidence",
        };
        let before = register.events().len();
        // The proposer itself cannot approve, and a non-adjudicator role is refused.
        let own = test_bootstrap()
            .grant(IdentityActorRole::IdentityAdjudicator, proposer.clone())
            .unwrap();
        assert!(matches!(
            register
                .record_dual_control_approval(&own, approval, "concurs")
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));
        assert!(matches!(
            register
                .record_dual_control_approval(&policy(), approval, "concurs")
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));
        assert_eq!(register.events().len(), before);
        register
            .record_dual_control_approval(&adjudicator(), approval, "second-review-concurs")
            .unwrap();
        let event = register.events().last().unwrap();
        assert_eq!(
            event.kind,
            IdentityEventKind::DualControlApproved {
                proposal: "proposal-1".to_owned(),
                action: "merge".to_owned(),
                case: case("case-dual-1"),
                proposer,
                proposer_reason_class: "same-human-evidence".to_owned(),
            }
        );
        assert_eq!(event.actor.actor_ref.as_str(), TEST_ACTOR_REF);
        assert_eq!(event.reason_class, "second-review-concurs");
        let encoded = serde_json::to_value(event).unwrap();
        assert_eq!(encoded["kind"]["kind"], "dual-control-approved");
    }

    #[test]
    fn merge_and_split_refuse_a_compromised_or_recovery_held_person() {
        let authorization = || MergeAuthorization {
            case: case("case-merge"),
            continuing: subject("alice"),
            duplicate: subject("alias"),
            rebind: BTreeSet::new(),
        };
        // Either person compromised or recovery-held freezes the merge, with no effect.
        for (who, frozen) in [
            ("alice", "compromised"),
            ("alias", "compromised"),
            ("alice", "recovery-held"),
            ("alias", "recovery-held"),
        ] {
            let (mut register, ..) = merge_fixture();
            if frozen == "compromised" {
                register
                    .record_compromise(&adjudicator(), &subject(who), "account-takeover")
                    .unwrap();
            } else {
                register.begin_recovery_as(&subject(who)).unwrap();
            }
            let before = (*register).clone();
            assert!(
                matches!(
                    register.merge_persons(&adjudicator(), authorization()).unwrap_err(),
                    IdentityError::ControlNotCurrent { control, .. } if control == frozen
                ),
                "{who} {frozen}"
            );
            assert_whole_state_eq(&register, &before);
        }

        // A split of an applied merge is frozen the same way.
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        register.begin_recovery_as(&subject("alice")).unwrap();
        let before = (*register).clone();
        let split = SplitAuthorization {
            case: case("case-split"),
            merge_case: case("case-merge"),
            assignments: BTreeMap::from([
                (
                    alias_b,
                    SplitAssignment::AssignTo {
                        subject: subject("alias"),
                    },
                ),
                (
                    alice_b,
                    SplitAssignment::RemainsWith {
                        subject: subject("alice"),
                    },
                ),
            ]),
        };
        assert!(matches!(
            register.split_merge(&adjudicator(), split).unwrap_err(),
            IdentityError::ControlNotCurrent {
                control: "recovery-held",
                ..
            }
        ));
        assert_whole_state_eq(&register, &before);
    }

    #[test]
    fn merge_supersedes_the_duplicate_relation_without_copying_authority() {
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        let epochs_before = register.membership(&alice_b).unwrap().membership_epoch;
        let record = merge(&mut register, BTreeSet::new());
        // The duplicate's relation is superseded; the continuing relation stays current with
        // advanced epochs and receives nothing.
        assert_eq!(
            register.membership(&alias_b).unwrap().state,
            MembershipState::Superseded
        );
        assert_eq!(
            register.membership(&alice_b).unwrap().state,
            MembershipState::Active
        );
        assert!(register.membership(&alice_b).unwrap().membership_epoch > epochs_before);
        // The duplicate record is a non-reusable alias of the continuing record.
        assert_eq!(
            register.person(&subject("alias")).unwrap().disposition,
            PersonDisposition::Superseded {
                continuing: subject("alice")
            }
        );
        let alice = register.person(&subject("alice")).unwrap();
        assert_eq!(alice.disposition, PersonDisposition::Canonical);
        assert!(alice.control.is_current());
        // Unauthorized bindings are quarantined, never silently moved.
        assert!(
            record
                .bindings
                .iter()
                .all(|binding| binding.outcome == MergeBindingOutcome::Quarantined)
        );
        assert_eq!(
            register.resolve(&account_key(APP_B, "user-2b"), &application(APP_B)),
            Ok(ResolutionOutcome::Superseded)
        );
        // The audit trail records the human each relation came from.
        let merged = record
            .memberships
            .iter()
            .find(|entry| entry.origin_membership == alias_b)
            .unwrap();
        assert_eq!(merged.origin_subject, subject("alias"));
        assert_eq!(
            merged.outcome,
            MergeMembershipOutcome::SupersededIntoExisting {
                continuing_membership: alice_b
            }
        );
    }

    #[test]
    fn merge_creates_a_provisional_successor_where_the_continuing_person_had_no_relation() {
        let mut register = register();
        let alice_a = settled_person(&mut register, "alice", APP_A, "user-1");
        let alias_b = settled_person(&mut register, "alias", APP_B, "user-2b");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let source_binding = register
            .events()
            .iter()
            .filter_map(|event| event.binding.clone())
            .find(|id| {
                register
                    .binding(id)
                    .is_some_and(|record| record.membership_id == alias_b)
            })
            .unwrap();
        let record = merge(&mut register, BTreeSet::from([source_binding.clone()]));
        let successor = record
            .memberships
            .iter()
            .find_map(|entry| match &entry.outcome {
                MergeMembershipOutcome::SupersededWithSuccessor {
                    successor_membership,
                } => Some(successor_membership.clone()),
                _ => None,
            })
            .unwrap();
        let successor_record = register.membership(&successor).unwrap();
        // A successor inherits no access: it is provisional, with a fresh ID and handle.
        assert_eq!(successor_record.state, MembershipState::Provisional);
        assert_eq!(successor_record.subject, subject("alice"));
        assert_eq!(successor_record.predecessor, Some(alias_b.clone()));
        assert_ne!(
            successor_record.handle,
            register.membership(&alias_b).unwrap().handle
        );
        assert_ne!(
            successor_record.handle,
            register.membership(&alice_a).unwrap().handle
        );
        // The explicitly authorized binding was terminalized and re-created, never moved.
        assert_eq!(
            register.binding(&source_binding).unwrap().state,
            BindingState::Transferred
        );
        let rebound = record
            .bindings
            .iter()
            .find_map(|entry| match &entry.outcome {
                MergeBindingOutcome::Rebound { new_binding } => Some(new_binding.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            register.binding(&rebound).unwrap().predecessor,
            Some(source_binding)
        );
        assert_eq!(register.binding(&rebound).unwrap().membership_id, successor);
    }

    #[test]
    fn merge_refuses_without_the_duplicates_open_resolution_case_or_the_adjudicator_role() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        settled_person(&mut register, "alias", APP_B, "user-2b");
        let authorization = MergeAuthorization {
            case: case("case-merge"),
            continuing: subject("alice"),
            duplicate: subject("alias"),
            rebind: BTreeSet::new(),
        };
        assert!(matches!(
            register
                .merge_persons(&adjudicator(), authorization.clone())
                .unwrap_err(),
            IdentityError::MergeCaseRefused { .. }
        ));
        // Support-only approval is impossible: the role is checked too.
        assert!(matches!(
            register
                .merge_persons(&mint(IdentityActorRole::SupportPersonnel), authorization)
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));
    }

    #[test]
    fn an_erroneous_merge_splits_back_to_the_humans_it_joined() {
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        let merge_record = merge(&mut register, BTreeSet::new());
        // The merge quarantined the duplicate's binding under its now-superseded relation. It
        // still holds the key reservation, so the split must release it.
        let quarantined_binding = merge_record
            .bindings
            .iter()
            .find(|entry| entry.origin_membership == alias_b)
            .map(|entry| entry.origin_binding.clone())
            .unwrap();
        assert_eq!(
            register.binding(&quarantined_binding).unwrap().state,
            BindingState::Quarantined
        );
        let assignments = BTreeMap::from([
            (
                alias_b.clone(),
                SplitAssignment::AssignTo {
                    subject: subject("alias"),
                },
            ),
            (
                alice_b.clone(),
                SplitAssignment::RemainsWith {
                    subject: subject("alice"),
                },
            ),
        ]);
        let epochs_before = register.membership(&alice_b).unwrap().membership_epoch;
        register
            .split_merge(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments,
                },
            )
            .unwrap();
        // The wrongly merged human is restored as a canonical record with fresh lineage.
        let alias = register.person(&subject("alias")).unwrap();
        assert_eq!(alias.disposition, PersonDisposition::Canonical);
        assert_eq!(alias.restored_by_split, Some(case("case-split")));
        // Nothing favourable came back with it: control must be re-established.
        assert_eq!(alias.control, ControlState::Uncontrolled);
        // The relation is restored as a fresh provisional membership, never revived.
        let restored = register
            .pair_reserving_membership(&subject("alias"), &application(APP_B))
            .unwrap();
        assert_eq!(restored.state, MembershipState::Provisional);
        assert_ne!(restored.membership_id, alias_b);
        assert_ne!(
            restored.handle,
            register.membership(&alias_b).unwrap().handle
        );
        assert_eq!(restored.predecessor, Some(alias_b.clone()));
        // The quarantined binding under the superseded relation was released, not orphaned: it
        // is revoked and its key reservation is free again. Before the repair it stayed
        // quarantined and its reservation orphaned, so a later legitimate relink of the same key
        // failed with BindingKeyReserved. `resolve` now reports the key as unbound.
        assert_eq!(
            register.binding(&quarantined_binding).unwrap().state,
            BindingState::Revoked
        );
        assert_eq!(
            register.resolve(&account_key(APP_B, "user-2b"), &application(APP_B)),
            Ok(ResolutionOutcome::Unbound)
        );
        // The continuing person's own relation stays current, with advanced epochs.
        assert_eq!(
            register.membership(&alice_b).unwrap().state,
            MembershipState::Active
        );
        assert!(register.membership(&alice_b).unwrap().membership_epoch > epochs_before);
        // The merge keeps a protected lineage to its repair.
        assert_eq!(
            register
                .merge_record(&case("case-merge"))
                .unwrap()
                .split_repaired_by,
            Some(case("case-split"))
        );
        assert_eq!(merge_record.split_repaired_by, None);
        // The same merge cannot be repaired twice.
        assert!(matches!(
            register
                .split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-split-2"),
                        merge_case: case("case-merge"),
                        assignments: BTreeMap::new(),
                    },
                )
                .unwrap_err(),
            IdentityError::MergeCaseRefused { .. }
        ));
    }

    #[test]
    fn a_split_refuses_to_launder_a_relation_onto_another_human() {
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        let assignments = BTreeMap::from([
            (
                alias_b.clone(),
                // The relation came from `alias`. Assigning it to `alice` would launder its
                // whole claim history onto a different human.
                SplitAssignment::AssignTo {
                    subject: subject("alice"),
                },
            ),
            (
                alice_b,
                SplitAssignment::RemainsWith {
                    subject: subject("alice"),
                },
            ),
        ]);
        let error = register
            .split_merge(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments,
                },
            )
            .unwrap_err();
        assert_eq!(
            error,
            IdentityError::ClaimLaunderingRefused {
                membership: alias_b.to_string(),
                origin_subject: "alias".into(),
                attempted_subject: "alice".into(),
            }
        );
        // The refusal is atomic: nothing was half-applied.
        assert_eq!(
            register.person(&subject("alias")).unwrap().disposition,
            PersonDisposition::Superseded {
                continuing: subject("alice")
            }
        );
        assert_eq!(
            register
                .merge_record(&case("case-merge"))
                .unwrap()
                .split_repaired_by,
            None
        );
    }

    #[test]
    fn a_split_refuses_an_incomplete_or_foreign_assignment() {
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        // Silence is not an assignment.
        assert!(matches!(
            register
                .split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-split"),
                        merge_case: case("case-merge"),
                        assignments: BTreeMap::from([(
                            alias_b.clone(),
                            SplitAssignment::Ambiguous
                        )]),
                    },
                )
                .unwrap_err(),
            IdentityError::SplitAssignmentIncomplete { .. }
        ));
        // A membership the merge never moved cannot be assigned by the repair.
        let foreign = register
            .pair_reserving_membership(&subject("alice"), &application(APP_A))
            .unwrap()
            .membership_id
            .clone();
        assert!(matches!(
            register
                .split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-split"),
                        merge_case: case("case-merge"),
                        assignments: BTreeMap::from([
                            (alias_b, SplitAssignment::Ambiguous),
                            (
                                alice_b,
                                SplitAssignment::RemainsWith {
                                    subject: subject("alice")
                                }
                            ),
                            (foreign, SplitAssignment::Ambiguous),
                        ]),
                    },
                )
                .unwrap_err(),
            IdentityError::SplitAssignmentForeign { .. }
        ));
        // A merge that was never applied cannot be split.
        assert!(matches!(
            register
                .split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-split"),
                        merge_case: case("case-never"),
                        assignments: BTreeMap::new(),
                    },
                )
                .unwrap_err(),
            IdentityError::MergeCaseRefused { .. }
        ));
    }

    #[test]
    fn a_listed_split_applies_each_relations_evidence_and_restores_the_person_once() {
        let mut register = register();
        for app in ["unknown", "ordinary"] {
            register
                .register_application(
                    &registry(),
                    application(app),
                    TenantId::new(TENANT).unwrap(),
                )
                .unwrap();
        }
        settled_person(&mut register, "alice", APP_A, "user-1");
        let decided = settled_person(&mut register, "alias", APP_B, "user-2");
        let (unknown, unknown_key) = register
            .join_existing("alias", "unknown", "user-3")
            .unwrap();
        let (ordinary, ordinary_key) = register
            .join_existing("alias", "ordinary", "user-4")
            .unwrap();
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let record = merge(&mut register, BTreeSet::new());
        let before = register.person(&record.duplicate).unwrap().person_epoch();
        register
            .end_listed_split_access(&policy(), &record.case, 1)
            .unwrap();
        for app in [APP_B, "unknown"] {
            let successor = register
                .pair_reserving_membership(&record.continuing, &application(app))
                .unwrap()
                .membership_id
                .clone();
            register
                .reapply_departure(
                    test_bootstrap(),
                    ActorRef::new("removals-list").unwrap(),
                    &successor,
                    DepartureStage::Left,
                )
                .unwrap();
        }
        let evidence = BTreeMap::from([
            (
                decided.clone(),
                SplitDepartureEvidence {
                    owners: BTreeSet::from([record.continuing.clone()]),
                    undecided: false,
                },
            ),
            (
                unknown.clone(),
                SplitDepartureEvidence {
                    owners: BTreeSet::new(),
                    undecided: true,
                },
            ),
        ]);
        register
            .split_merge_at(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: record.case,
                    assignments: BTreeMap::from([
                        (
                            decided,
                            SplitAssignment::AssignTo {
                                subject: record.duplicate.clone(),
                            },
                        ),
                        (unknown, SplitAssignment::Ambiguous),
                        (ordinary, SplitAssignment::Ambiguous),
                    ]),
                },
                1,
                Some(&evidence),
            )
            .unwrap();
        let loaded = rows_roundtrip(&register);
        let person = loaded.person(&record.duplicate).unwrap();
        assert_eq!(person.disposition(), &PersonDisposition::Canonical);
        assert_eq!(person.person_epoch(), before + 1);
        let reserved = |who, app| {
            loaded
                .pair_reserving_membership(who, &application(app))
                .map(|membership| membership.state)
        };
        assert_eq!(
            reserved(&record.duplicate, APP_B),
            Some(MembershipState::Provisional)
        );
        assert_eq!(reserved(&record.continuing, APP_B), None);
        for who in [&record.duplicate, &record.continuing] {
            assert_eq!(reserved(who, "unknown"), None);
        }
        assert!(
            !loaded
                .binding(&unknown_key)
                .unwrap()
                .state
                .holds_reservation()
        );
        assert_eq!(reserved(&record.duplicate, "ordinary"), None);
        assert_eq!(
            reserved(&record.continuing, "ordinary"),
            Some(MembershipState::Suspended)
        );
        assert_eq!(
            loaded.binding(&ordinary_key).unwrap().state,
            BindingState::Quarantined
        );
    }

    #[test]
    fn an_ambiguous_split_assignment_suspends_the_relation_until_the_claimant_is_known() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        let alias_b = settled_person(&mut register, "alias", APP_B, "user-2b");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let record = merge(&mut register, BTreeSet::new());
        let successor = record
            .memberships
            .iter()
            .find_map(|entry| match &entry.outcome {
                MergeMembershipOutcome::SupersededWithSuccessor {
                    successor_membership,
                } => Some(successor_membership.clone()),
                _ => None,
            })
            .unwrap();
        let split = SplitAuthorization {
            case: case("case-split"),
            merge_case: case("case-merge"),
            assignments: BTreeMap::from([(alias_b, SplitAssignment::Ambiguous)]),
        };
        let mut listed = rows_roundtrip(&register);
        listed
            .end_listed_split_access(&policy(), &split.merge_case, 1)
            .unwrap();
        listed
            .split_merge_at(&adjudicator(), split.clone(), 1, Some(&BTreeMap::new()))
            .unwrap();
        assert_eq!(
            listed.membership(&successor).unwrap().state,
            MembershipState::Suspended
        );
        assert!(!record.bindings.is_empty());
        for binding in &record.bindings {
            assert_eq!(
                listed.binding(&binding.origin_binding).unwrap().state,
                BindingState::Quarantined
            );
        }
        register.split_merge(&adjudicator(), split).unwrap();
        // Until the proper claimant is established the relation is fenced, not guessed.
        assert_eq!(
            register.membership(&successor).unwrap().state,
            MembershipState::Suspended
        );
    }

    /// A merge that refuses PARTWAY THROUGH must leave the register byte-identical.
    ///
    /// The old version of this test only walked the success path, so the review called it
    /// vacuous: deleting the working-clone rollback would not have failed it. This one drives a
    /// merge that supersedes its first source relation, advances the continuing relation's
    /// epochs, and only then hits the "continuing pair reservation is leaving" refusal on the
    /// second relation — exactly the shape that used to leave a relation superseded with its
    /// pair reservation dropped and no `MergeRecord` to repair from.
    #[test]
    fn a_merge_that_refuses_partway_through_rolls_back_completely() {
        let mut register = register();
        // The continuing human holds a relation in both applications.
        let alice_a = settled_person(&mut register, "alice", APP_A, "user-1a");
        let (alice_b, _) = register.join_existing("alice", APP_B, "user-1b").unwrap();
        // The duplicate holds one in each too. APP_A is created first, so the merge processes
        // it first and the refusal lands on the SECOND relation, after real mutation.
        let alias_a = settled_person(&mut register, "alias", APP_A, "user-2a");
        let (alias_b, _) = register.join_existing("alias", APP_B, "user-2b").unwrap();
        assert!(alias_a < alias_b, "APP_A relation must be processed first");
        // The continuing human's APP_B relation commits to departure. The merge cannot fold a
        // leaving relation, but it only discovers that on the second iteration.
        register
            .transition_membership(
                &controller(),
                &alice_b,
                MembershipTransition::Leave,
                "authorized-departure",
            )
            .unwrap();
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();

        let before = serde_json::to_vec(&*register).unwrap();
        let error = register
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case("case-merge"),
                    continuing: subject("alice"),
                    duplicate: subject("alias"),
                    rebind: BTreeSet::new(),
                },
            )
            .unwrap_err();
        assert!(matches!(error, IdentityError::MergeCaseRefused { .. }));

        // Nothing moved: not the state it had already superseded, not the epochs it had already
        // advanced, not the pair reservation it had already dropped, and not the event log.
        assert_eq!(serde_json::to_vec(&*register).unwrap(), before);
        assert_eq!(
            register.membership(&alias_a).unwrap().state,
            MembershipState::Active
        );
        assert!(
            register
                .pair_reserving_membership(&subject("alias"), &application(APP_A))
                .is_some()
        );
        assert_eq!(register.membership(&alice_a).unwrap().membership_epoch, 2);
        assert!(register.merge_record(&case("case-merge")).is_none());

        // And the same merge succeeds once the obstruction is gone, proving the refusal was the
        // guard and not a broken fixture.
        register.close_departure_as(&alice_b).unwrap();
        assert!(
            register
                .merge_persons(
                    &adjudicator(),
                    MergeAuthorization {
                        case: case("case-merge"),
                        continuing: subject("alice"),
                        duplicate: subject("alias"),
                        rebind: BTreeSet::new(),
                    },
                )
                .is_ok()
        );
    }

    // Finding 3: an already-quarantined source binding must not abort a merge midway. Before
    // the repair the merge superseded the source membership and dropped its pair reservation,
    // then failed the illegal Quarantined -> Quarantine edge with no MergeRecord and no
    // rollback.
    #[test]
    fn merge_succeeds_atomically_with_an_already_quarantined_source_binding() {
        let (mut register, _alice_a, _alice_b, alias_b) = merge_fixture();
        let source_binding = register
            .events()
            .iter()
            .filter_map(|event| event.binding.clone())
            .find(|id| {
                register
                    .binding(id)
                    .is_some_and(|record| record.membership_id == alias_b)
            })
            .unwrap();
        // Quarantine the duplicate's binding before the merge ever runs.
        register
            .transition_binding(
                &adjudicator(),
                &source_binding,
                BindingTransition::Quarantine,
                "pre-merge-quarantine",
            )
            .unwrap();
        assert_eq!(
            register.binding(&source_binding).unwrap().state,
            BindingState::Quarantined
        );
        let record = merge(&mut register, BTreeSet::new());
        // The merge now completes: the source relation is superseded and the already-quarantined
        // binding is left quarantined, keeping its reservation.
        assert_eq!(
            register.membership(&alias_b).unwrap().state,
            MembershipState::Superseded
        );
        assert_eq!(
            register.binding(&source_binding).unwrap().state,
            BindingState::Quarantined
        );
        assert!(
            record
                .bindings
                .iter()
                .any(|entry| entry.origin_binding == source_binding
                    && entry.outcome == MergeBindingOutcome::Quarantined)
        );
    }

    /// MAJOR 3. Split still orphaned a reservation. `transition_binding(Restore)` validated the
    /// binding table and nothing else, so a binding whose membership the merge had already
    /// superseded could be restored to `active`; split's repair then looked only for
    /// `quarantined` and left the key reserved under a dead relation, so the legitimate relink
    /// failed with `BindingKeyReserved`.
    ///
    /// Both halves are fixed: the restore is refused outright, and split releases whatever
    /// still holds a reservation. Removing either guard makes this test fail.
    #[test]
    fn a_split_never_orphans_a_reservation_under_a_dead_relation() {
        let (mut register, _alice_a, _alice_b, alias_b) = merge_fixture();
        let source_binding = register
            .events()
            .iter()
            .filter_map(|event| event.binding.clone())
            .find(|id| {
                register
                    .binding(id)
                    .is_some_and(|record| record.membership_id == alias_b)
            })
            .unwrap();
        let reserved_key = register.binding(&source_binding).unwrap().key.clone();
        merge(&mut register, BTreeSet::new());
        // After the merge the relation is superseded and its binding is quarantined but still
        // holds the reservation, which is the point of quarantine.
        assert_eq!(
            register.membership(&alias_b).unwrap().state,
            MembershipState::Superseded
        );
        assert_eq!(
            register.binding(&source_binding).unwrap().state,
            BindingState::Quarantined
        );

        // Half one: the binding cannot be walked back to `active` under a superseded relation.
        // A binding is subordinate to its membership and can never be more alive than it.
        assert_eq!(
            register
                .transition_binding(
                    &adjudicator(),
                    &source_binding,
                    BindingTransition::Restore,
                    "review-cleared",
                )
                .unwrap_err(),
            IdentityError::BindingMembershipStateIllegal {
                binding: source_binding.to_string(),
                membership: alias_b.to_string(),
                membership_state: "superseded",
                transition: "restore",
            }
        );

        // Half two: the split releases it, so the restored human can prove the key again.
        let alice_origin = register
            .merge_record(&case("case-merge"))
            .unwrap()
            .memberships
            .iter()
            .find(|merged| merged.origin_subject == subject("alice"))
            .unwrap()
            .origin_membership
            .clone();
        register
            .split_merge(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments: BTreeMap::from([
                        (
                            alias_b.clone(),
                            SplitAssignment::AssignTo {
                                subject: subject("alias"),
                            },
                        ),
                        (
                            alice_origin,
                            SplitAssignment::RemainsWith {
                                subject: subject("alice"),
                            },
                        ),
                    ]),
                },
            )
            .unwrap();
        assert!(
            register
                .binding(&source_binding)
                .unwrap()
                .state
                .is_terminal(),
            "the reattributed binding must not keep holding the reservation"
        );
        // The reservation is genuinely free: the key resolves as unbound and a fresh binding
        // for it succeeds rather than refusing with BindingKeyReserved.
        assert_eq!(
            register.resolve(&reserved_key, &application(APP_B)),
            Ok(ResolutionOutcome::Unbound)
        );
    }
}
