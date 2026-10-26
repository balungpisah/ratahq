//! Person merge and erroneous-merge split for the identity register.
//!
//! Extracted from `register.rs` without behaviour change: inherent `impl` blocks
//! may live in any module of the same crate. The shared journal helper `append`
//! stays in the parent beside the other commands that call it.

use super::*;
use crate::domain::ActorRef;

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
    // -----------------------------------------------------------------------------------
    // Merge and erroneous-merge split
    // -----------------------------------------------------------------------------------

    /// Journal that a second, distinct adjudicator approved a frozen dual-control proposal.
    ///
    /// The owning service calls this in the same command as the [`Self::merge_persons`] or
    /// [`Self::split_merge`] it authorizes, so a refusal of either rolls both back. The
    /// approver is the capability's actor; this crate cannot authenticate either party, so
    /// the distinctness of proposer and approver is the owning service's obligation, and it is
    /// only re-checked here as far as the recorded references allow.
    pub fn record_dual_control_approval(
        &mut self,
        cap: &RoleCapability,
        approval: DualControlApproval<'_>,
        approver_reason_class: &str,
    ) -> Result<(), IdentityError> {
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
        self.require_sequence_headroom(1)?;
        self.append(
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
    }

    /// Merge two canonical records adjudicated to be one actual human.
    ///
    /// A merge is a case disposition: the duplicate must have an open resolution case with
    /// exactly this identifier. Nothing is bulk copied — each membership and binding moves
    /// through an individually authorized, conflict-checked transition, and the complete
    /// before/after manifest is retained as a [`MergeRecord`] so the merge is repairable.
    pub fn merge_persons(
        &mut self,
        cap: &RoleCapability,
        authorization: MergeAuthorization,
    ) -> Result<MergeRecord, IdentityError> {
        // All-or-nothing. The merge threads many individually authorized transitions together;
        // any one of them may legitimately refuse (an illegal binding transition, a rebind key
        // conflict). Applying to a working clone and committing only on full success guarantees
        // that a refusal partway through mutates nothing, rather than leaving a membership
        // superseded and its pair reservation dropped with no MergeRecord to repair from.
        let mut working = self.clone();
        let record = working.apply_merge(cap, authorization)?;
        *self = working;
        Ok(record)
    }

    fn apply_merge(
        &mut self,
        cap: &RoleCapability,
        authorization: MergeAuthorization,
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

        let duplicate_memberships: Vec<MembershipRecord> = self
            .memberships
            .values()
            .filter(|membership| {
                membership.subject == duplicate && membership.state.is_pair_reserving()
            })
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
                    // edge would be an illegal transition, and before this was corrected an
                    // already-quarantined source binding aborted the whole merge midway.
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
        let record = MergeRecord {
            case: case.clone(),
            continuing: continuing.clone(),
            duplicate: duplicate.clone(),
            memberships,
            bindings,
            split_repaired_by: None,
        };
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

    /// Repair an erroneous merge that joined two actual humans.
    ///
    /// Every relation the merge recorded must be individually assigned, and a relation may be
    /// assigned only to the human it is recorded as having come from: assigning it elsewhere
    /// refuses with [`IdentityError::ClaimLaunderingRefused`]. Ambiguous relations are
    /// suspended and their bindings quarantined until the proper claimant is established.
    /// Nothing favourable moves merely because it was present on the merged record: a
    /// restored person comes back uncontrolled and provisional in every application.
    pub fn split_merge(
        &mut self,
        cap: &RoleCapability,
        authorization: SplitAuthorization,
    ) -> Result<(), IdentityError> {
        // All-or-nothing, like the merge it repairs: apply on a working clone and commit only
        // on full success, so a refusal during the mutation phase mutates nothing.
        let mut working = self.clone();
        working.apply_split(cap, authorization)?;
        *self = working;
        Ok(())
    }

    fn apply_split(
        &mut self,
        cap: &RoleCapability,
        authorization: SplitAuthorization,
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
            match (assignment, merged.outcome.clone()) {
                (SplitAssignment::RemainsWith { .. }, MergeMembershipOutcome::RemainedCurrent) => {
                    self.advance_epochs(cap, &merged.origin_membership, "split-advanced-epochs")?;
                }
                (SplitAssignment::AssignTo { subject }, outcome) => {
                    self.restore_person_for_split(cap, subject, &case)?;
                    let predecessor = match outcome {
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership,
                        } => {
                            self.transition_membership(
                                cap,
                                &successor_membership,
                                MembershipTransition::Supersede,
                                "erroneous-merge-repair",
                            )?;
                            successor_membership
                        }
                        _ => merged.origin_membership.clone(),
                    };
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
                    if let Some(record) = self.memberships.get_mut(&restored) {
                        record.predecessor = Some(predecessor);
                    }
                }
                (SplitAssignment::Ambiguous, outcome) => {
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
                // A binding the merge quarantined still holds its uniqueness reservation under
                // the now-superseded source relation. Where the split definitively reattributes
                // that relation (RemainsWith or AssignTo), the reservation must be released so
                // the restored human can prove the key again; leaving it reserved would fail a
                // legitimate relink with BindingKeyReserved. An Ambiguous relation stays
                // quarantined until its claimant is established.
                //
                // The release is keyed on "does it still hold a reservation", NOT on "is it
                // exactly quarantined". Matching only `Quarantined` orphaned the reservation of
                // any binding that had legitimately moved on since the merge, which is the
                // second half of the same defect the membership-state guard in
                // `transition_binding` closes.
                MergeBindingOutcome::Quarantined => {
                    let definitively_reattributed = matches!(
                        assignments.get(&merged_binding.origin_membership),
                        Some(
                            SplitAssignment::RemainsWith { .. } | SplitAssignment::AssignTo { .. }
                        )
                    );
                    if definitively_reattributed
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
