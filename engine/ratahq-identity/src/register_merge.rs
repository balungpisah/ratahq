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
    /// Retained for settlement even after the journal rotates.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cancelled_leaves: CancelledLeaves,
    /// The open leaves the split found and let stand, because they were begun with a sign-in
    /// it did not end. An older copy may lack that sign-in.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub kept_leaves: BTreeSet<String>,
    /// The list records a later split. Rebound authority was ended on restore.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rebound_access_ended: bool,
    /// Everything added through that authority was ended with it. An earlier version ended the
    /// moved sign-ins and their passkeys alone; the next start completes it, once: what comes
    /// after it, the person added themselves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub added_access_ended: bool,
    pub case: ResolutionCaseId,
    pub continuing: SubjectId,
    pub duplicate: SubjectId,
    pub memberships: Vec<MergedMembership>,
    pub bindings: Vec<MergedBinding>,
    /// Protected lineage between the erroneous merge and its repair.
    pub split_repaired_by: Option<ResolutionCaseId>,
    /// The merged memberships whose account the split gave back to their person by name. One
    /// that it left ambiguous is not here.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) given_back: BTreeSet<MembershipId>,
    /// The ordinal of the next binding when the merge was applied: every binding from it on
    /// was made since. Absent on a merge from before it was recorded, and on the copy
    /// [`IdentityRegister::merge_persons`] returns: only the register uses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bindings_since: Option<u64>,
    /// The sign-ins its split gave back ([`IdentityRegister::sign_ins_given_back`]).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub sign_ins_given_back: BTreeSet<BindingId>,
    /// The memberships its split left closed ([`IdentityRegister::kept_closed_by_link`]).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub kept_closed_by_link: BTreeSet<MembershipId>,
    /// The origin memberships of which its split could not say whose they are.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub left_unclear: BTreeSet<MembershipId>,
}

impl MergeRecord {
    /// The ordinal from which a binding counts as made since the merge. Without a record it is
    /// that of the first sign-in the merge moved; a merge that moved none is only known to be
    /// later than the sign-ins it found.
    pub(super) fn first_binding_since(&self) -> u64 {
        self.bindings_since
            .or_else(|| {
                self.bindings
                    .iter()
                    .filter_map(|merged| match &merged.outcome {
                        MergeBindingOutcome::Rebound { new_binding } => {
                            Some(binding_ordinal(new_binding).unwrap_or(0))
                        }
                        MergeBindingOutcome::Quarantined => None,
                    })
                    .min()
            })
            .unwrap_or_else(|| {
                self.bindings
                    .iter()
                    .filter_map(|merged| binding_ordinal(&merged.origin_binding))
                    .max()
                    .map_or(0, |last| last.saturating_add(1))
            })
    }
}

impl MergeRecord {
    /// Whether the split can be applied although one of its people is in `control`. A split that
    /// the removals list knows was decided before the restore, so a compromise that the copy has
    /// does not hold it up. It ends no compromise.
    pub fn is_repeated_despite(&self, control: ControlState) -> bool {
        self.added_access_ended && control == ControlState::Compromised
    }

    /// Whether the split gave the account of `merged` back by name.
    pub(super) fn gave_back(&self, merged: &MergedMembership) -> bool {
        self.given_back.contains(&merged.origin_membership)
    }

    /// Only a split gives accounts back, and only those the merge took.
    pub(super) fn given_back_is_sound(&self) -> bool {
        (self.given_back.is_empty() || self.split_repaired_by.is_some())
            && self.given_back.iter().all(|id| {
                self.memberships.iter().any(|merged| {
                    &merged.origin_membership == id
                        && indexes::merge_target(&merged.outcome).is_some()
                })
            })
    }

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

/// What the removals list says about the leaves a repeated split meets, each by its own id.
#[derive(Debug, Default)]
pub struct SplitDepartureEvidence {
    /// Leaves shown not to have been begun through the access the split ends. It never cancels
    /// them, even where this copy does not know the sign-in they were begun with.
    pub own: BTreeSet<String>,
    /// The leaves that ended each pre-merge relation, and whom each one names. One that names
    /// nobody cannot cancel another person's recorded departure.
    pub relations: BTreeMap<MembershipId, BTreeMap<String, BTreeSet<SubjectId>>>,
}

/// What the removals list says about leaves when a listed split is settled.
#[derive(Debug, Default)]
pub struct ListedLeaves {
    /// Finished leaves. They take precedence even if this copy still has the open leave.
    pub closed: BTreeSet<String>,
    /// Leaves a listed split cancelled.
    pub cancelled: CancelledLeaves,
    /// See [`SplitDepartureEvidence::own`].
    pub own: BTreeSet<String>,
}

/// Cancelled leaves by id: each membership that carried the leave, and whether the product was
/// told that the person left that one.
pub type CancelledLeaves = BTreeMap<String, BTreeMap<MembershipId, bool>>;

/// What a split makes of the leaves it finds.
#[derive(Default)]
struct JudgedLeaves {
    cancelled: BTreeSet<String>,
    /// Open leaves that stand.
    kept: BTreeSet<String>,
    /// Leaves, open or finished, begun with a known sign-in that is not the split's concern.
    known: BTreeSet<String>,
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
    /// `merge`, `split` or `return`.
    pub action: &'a str,
    /// Absent for a return.
    pub case: Option<&'a ResolutionCaseId>,
    pub proposer: &'a ActorRef,
    pub proposer_reason_class: &'a str,
}

/// Everything one split ends: what was added through the sign-ins the merge moved, and what
/// came in by an invitation since.
#[derive(Default)]
pub(super) struct SplitAccess {
    /// The moved sign-ins, the sign-ins redeemed by invitation since, and every sign-in added
    /// through one of them, directly or through a chain.
    bindings: BTreeSet<BindingId>,
    /// Memberships claimed for the person through one of those sign-ins.
    claimed: BTreeSet<MembershipId>,
    /// Memberships such a sign-in reached through a merge from before `bindings_since` was
    /// recorded, with the time of that merge where it is known. Nothing tells who added what
    /// there since, so everything added since ends unless its own source is recorded.
    unrecorded: BTreeMap<MembershipId, Option<u64>>,
    /// Memberships whose outstanding invitation is withdrawn: an invitation does not record
    /// who received it.
    invited: BTreeSet<MembershipId>,
}

impl SplitAccess {
    fn contains(&self, binding: Option<&BindingId>) -> bool {
        binding.is_some_and(|binding| self.bindings.contains(binding))
    }

    fn ends_recovery(&self, attempt: &crate::recovery::RecoveryAttempt) -> bool {
        // A return is two adjudicators' decision: it keeps the split frozen until it ends.
        let Some((membership, _)) = attempt.code() else {
            return false;
        };
        self.unrecorded.contains_key(membership)
            || self.claimed.contains(membership)
            || self.contains(attempt.added_through())
            || self.contains(attempt.contested_through.as_ref())
    }

    /// Codes with a recorded source end with it. Of the others, those issued in the second of
    /// the merge count as issued since.
    fn ends_codes(&self, set: &crate::recovery::RecoveryCodeSet) -> bool {
        (set.added_through.is_none()
            && self
                .unrecorded
                .get(&set.membership)
                .is_some_and(|merged_at| {
                    merged_at.is_none_or(|merged_at| set.issued_at >= merged_at)
                }))
            || self.claimed.contains(&set.membership)
            || self.contains(set.added_through.as_ref())
    }
}

/// The ordinal of a binding id. Ordinals only grow, so a later binding has a higher one.
pub(super) fn binding_ordinal(id: &BindingId) -> Option<u64> {
    id.as_str().strip_prefix("bnd-")?.parse().ok()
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
                    case: case.cloned(),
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
        self.merge_persons_at(cap, authorization, 0)
    }

    #[cfg(test)]
    pub fn merge_persons_at(
        &mut self,
        cap: &RoleCapability,
        authorization: MergeAuthorization,
        now: u64,
    ) -> Result<MergeRecord, IdentityError> {
        let mut id = [0; 32];
        id[..8].copy_from_slice(&self.next_sequence.to_be_bytes());
        self.merge_persons_with_id(cap, authorization, id, now)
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
        now: u64,
    ) -> Result<MergeRecord, IdentityError> {
        self.preflighted(|register| {
            // All-or-nothing. The merge threads many individually authorized transitions together;
            // any one of them may legitimately refuse (an illegal binding transition, a rebind key
            // conflict). Applying to a working clone and committing only on full success guarantees
            // that a refusal partway through mutates nothing, rather than leaving a membership
            // superseded and its pair reservation dropped with no MergeRecord to repair from.
            // The next start must accept what is installed here.
            register.transact(|working| {
                let record = working.apply_merge(cap, authorization, random_id, now)?;
                working.check_start_rules()?;
                Ok(record)
            })
        })
    }

    /// Refuse a merge or a recorded compromise that names somebody who no longer stands for
    /// themselves. What is theirs belongs to whoever they were merged into, whom such a command
    /// would not look at.
    pub fn require_standing(&self, subject: &SubjectId) -> Result<(), IdentityError> {
        let named = self
            .persons
            .get(subject)
            .ok_or_else(|| IdentityError::UnknownSubject {
                subject: subject.to_string(),
            })?;
        if named.admits_relation() {
            return Ok(());
        }
        let mut seen = BTreeSet::from([subject]);
        let mut last = named;
        // After a restore: a merge whose split is listed joins nobody any more, so whoever it
        // leads to does not stand for them.
        let mut undone = None;
        // After a split that left open whose the accounts are: whoever it set apart is still
        // superseded, and the other person does not stand for them any more.
        let mut apart = false;
        while let PersonDisposition::Superseded { continuing } = &last.disposition {
            let merges: Vec<_> = self
                .indexes
                .merges_into(continuing)
                .filter_map(|case| self.merges.get(case))
                .filter(|merge| merge.duplicate == last.subject)
                .collect();
            let mut standing = merges
                .iter()
                .filter(|merge| merge.split_repaired_by.is_none())
                .peekable();
            apart = !merges.is_empty() && standing.peek().is_none();
            undone = standing.find(|merge| merge.added_access_ended).copied();
            match self.persons.get(continuing) {
                Some(next) if undone.is_none() && !apart && seen.insert(continuing) => last = next,
                _ => break,
            }
        }
        Err(IdentityError::PersonStandsNoMore {
            subject: subject.to_string(),
            state: named.disposition.as_token(),
            now: match undone {
                Some(merge) => format!("the split of merge {} must be repeated first", merge.case),
                None if last.admits_relation() || (apart && last.subject != named.subject) => {
                    format!("{} stands for them now", last.subject)
                }
                None => "nobody stands for them now".to_owned(),
            },
        })
    }

    fn apply_merge(
        &mut self,
        cap: &RoleCapability,
        authorization: MergeAuthorization,
        random_id: [u8; 32],
        now: u64,
    ) -> Result<MergeRecord, IdentityError> {
        require_capability(cap, &[IdentityActorRole::IdentityAdjudicator], "merge")?;
        // What a return or a link ended for either person never becomes a way in for the merged
        // one.
        let left_out = self.sign_ins_left_out(&authorization);
        let by_link = self.left_out_only_by_link(&authorization, &left_out);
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
        self.require_standing(&continuing)?;
        self.require_standing(&duplicate)?;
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
        if self.has_passkeys(&duplicate, now) {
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

        let bindings_since = Some(self.next_binding_ordinal);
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
            self.settle_membership(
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
                if rebind.contains(&binding_id) && !left_out.contains(&binding_id) {
                    self.settle_binding(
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
                        new_record.added_through = Some(binding_id.clone());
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
                        self.settle_binding(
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

        for binding in &left_out {
            if self
                .bindings
                .get(binding)
                .is_some_and(|record| record.state == BindingState::Active)
            {
                self.settle_binding(
                    cap,
                    binding,
                    BindingTransition::Quarantine,
                    "merge-left-out-ended-sign-in",
                )?;
                if by_link.contains(binding)
                    && let Some(record) = self.bindings.get_mut(binding)
                {
                    record.left_out_by_link = true;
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
            cancelled_leaves: CancelledLeaves::new(),
            kept_leaves: BTreeSet::new(),
            rebound_access_ended: false,
            added_access_ended: false,
            case: case.clone(),
            continuing: continuing.clone(),
            duplicate: duplicate.clone(),
            memberships,
            bindings,
            split_repaired_by: None,
            given_back: BTreeSet::new(),
            bindings_since,
            sign_ins_given_back: BTreeSet::new(),
            kept_closed_by_link: BTreeSet::new(),
            left_unclear: BTreeSet::new(),
        };
        self.indexes.record_merge(&record);
        self.merges.insert(case.clone(), record.clone());
        self.end_removals_by_merge(&record);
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
        Ok(MergeRecord {
            bindings_since: None,
            ..record
        })
    }

    #[cfg(test)]
    pub fn split_merge(
        &mut self,
        cap: &RoleCapability,
        authorization: SplitAuthorization,
    ) -> Result<(), IdentityError> {
        self.split_merge_at(cap, authorization, 0, None, &BTreeMap::new())
    }

    /// Repair an erroneous merge that joined two actual humans.
    ///
    /// Every relation the merge recorded must be individually assigned, and a relation may be
    /// assigned only to the human it is recorded as having come from: assigning it elsewhere
    /// refuses with [`IdentityError::ClaimLaunderingRefused`]. An ambiguous assignment
    /// normally suspends the relation and quarantines its bindings.
    /// Nothing favourable moves merely because it was present on the merged record: a
    /// restored person comes back uncontrolled and provisional where they have not left.
    /// For a listed repair, pass the evidence from startup.
    /// When a departure cannot be attributed and the duplicate has no known departure,
    /// only an ambiguous assignment may separate the people. It grants no membership.
    ///
    /// `merged_at` holds when merges were applied, by case, where the caller knows it: the
    /// register does not record it. It only decides which claims and recovery codes without a
    /// sign-in record are older than the merge that reached their person.
    pub fn split_merge_at(
        &mut self,
        cap: &RoleCapability,
        authorization: SplitAuthorization,
        now: u64,
        departures: Option<&SplitDepartureEvidence>,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            // All-or-nothing, like the merge it repairs: apply on a working clone and commit only
            // on full success, so a refusal during the mutation phase mutates nothing.
            register.transact(|working| {
                working.apply_split(cap, authorization, now, departures, merged_at)?;
                working.check_start_rules()
            })
        })
    }

    fn apply_split(
        &mut self,
        cap: &RoleCapability,
        authorization: SplitAuthorization,
        now: u64,
        departures: Option<&SplitDepartureEvidence>,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) -> Result<(), IdentityError> {
        require_capability(cap, &[IdentityActorRole::IdentityAdjudicator], "split")?;
        let given_back = self.sign_ins_given_back(&authorization);
        let kept_closed = self.kept_closed_by_link(&authorization);
        let SplitAuthorization {
            case,
            merge_case,
            assignments,
        } = authorization.clone();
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
        let access = self.split_access(&merge, merged_at);
        self.end_split_recoveries(cap, &access)?;
        // The same freeze holds for the repair: no person the split touches may be compromised
        // or recovery-held, unless the list has the split already.
        let mut touched = vec![merge.continuing.clone(), merge.duplicate.clone()];
        touched.extend(given_back.iter().filter_map(|id| {
            let membership = &self.bindings.get(id)?.membership_id;
            Some(self.memberships.get(membership)?.subject.clone())
        }));
        for assignment in assignments.values() {
            if let SplitAssignment::RemainsWith { subject }
            | SplitAssignment::AssignTo { subject } = assignment
            {
                touched.push(subject.clone());
            }
        }
        for subject in &touched {
            if let Some(person) = self.persons.get(subject)
                && !merge.is_repeated_despite(person.control)
            {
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
        // A new invitation may have been redeemed since the listed repair.
        let listed = ListedLeaves {
            own: departures.map(|row| row.own.clone()).unwrap_or_default(),
            ..ListedLeaves::default()
        };
        let judged = self.cancel_leaves(cap, &merge, &access, &listed, now)?;
        let holders = self.holders_with_accounts_of_their_own(&merge);
        // The undecided relations are ambiguous, or the split is refused.
        let undecided = self.split_undecided(&merge, departures, &judged);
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
            if undecided.contains(&merged.origin_membership)
                && !matches!(assignment, SplitAssignment::Ambiguous)
            {
                return Err(IdentityError::SplitDepartureUndecided);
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

        self.mark_carried(&merge, Some(&authorization));

        // A cancelled leave is none.
        let left_by = |origin: &MembershipId, who: &SubjectId| {
            departures
                .and_then(|rows| rows.relations.get(origin))
                .is_some_and(|leaves| {
                    leaves.iter().any(|(leave, named)| {
                        named.contains(who) && !judged.cancelled.contains(leave)
                    })
                })
        };
        let mut left_behind = Vec::new();
        for merged in merge.memberships.clone() {
            let assignment = assignments.get(&merged.origin_membership).ok_or({
                IdentityError::SplitAssignmentIncomplete {
                    membership: merged.origin_membership.to_string(),
                }
            })?;
            let separate = undecided.contains(&merged.origin_membership);
            if let MergeMembershipOutcome::SupersededWithSuccessor {
                successor_membership,
            } = &merged.outcome
                && merge.rebound_access_ended
            {
                let current = self.latest_successor(successor_membership);
                if self.memberships.get(&current).and_then(DepartureStage::of)
                    == Some(DepartureStage::Left)
                {
                    // Only the person can close a departure. Retire the mistaken
                    // successor even if the relation must remain unassigned.
                    self.apply_single_membership_transition(
                        cap,
                        &current,
                        MembershipTransition::Supersede,
                        "split-listed-departure",
                        Some(&merge),
                    )?;
                }
            }
            match (assignment, merged.outcome.clone()) {
                (SplitAssignment::RemainsWith { .. }, MergeMembershipOutcome::RemainedCurrent) => {
                    self.advance_epochs(cap, &merged.origin_membership, "split-advanced-epochs")?;
                }
                (SplitAssignment::Ambiguous, outcome) if !separate => {
                    let ambiguous = match outcome {
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership,
                        } => self.latest_successor(&successor_membership),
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
                    self.hold_for_split(&ambiguous);
                    for binding_id in self.live_bindings_of(&ambiguous) {
                        if self
                            .bindings
                            .get(&binding_id)
                            .is_some_and(|record| record.state == BindingState::Active)
                        {
                            self.settle_binding(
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
                    let left = left_by(&merged.origin_membership, subject);
                    let predecessor = match outcome {
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership,
                        } => {
                            // A departure since the merge, pending or closed, stands.
                            let current = self.latest_successor(&successor_membership);
                            if self.memberships.get(&current).is_some_and(|record| {
                                next_membership_state(record.state, MembershipTransition::Supersede)
                                    .is_some()
                            }) {
                                left_behind.extend(self.own_account_to_leave(&current, &access));
                                self.settle_membership(
                                    cap,
                                    &current,
                                    MembershipTransition::Supersede,
                                    "erroneous-merge-repair",
                                )?;
                            }
                            // Nor was it theirs to whom the split of a later merge gave it.
                            for given in self.made_for_others(&merged) {
                                if self.memberships.get(&given).is_some_and(|record| {
                                    next_membership_state(
                                        record.state,
                                        MembershipTransition::Supersede,
                                    )
                                    .is_some()
                                }) {
                                    left_behind.extend(self.own_account_to_leave(&given, &access));
                                    self.settle_membership(
                                        cap,
                                        &given,
                                        MembershipTransition::Supersede,
                                        "erroneous-merge-repair",
                                    )?;
                                }
                            }
                            successor_membership
                        }
                        _ => merged.origin_membership.clone(),
                    };
                    if separate || left || self.went_back_to_another(&merged.origin_membership) {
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
                    let carry_notice = self
                        .memberships
                        .get(&self.latest_successor(&predecessor))
                        .is_some_and(|row| row.leave_cancelled);
                    // A declaration follows the relation's recorded origin, not the person
                    // mistakenly selected by the merge. No account-bearing binding is copied.
                    let predecessor = if self.membership_claim(&merged.origin_membership).is_some()
                    {
                        merged.origin_membership.clone()
                    } else {
                        predecessor
                    };
                    // Not what others linked: a merge that joins them still counts by itself.
                    let linked = self.is_marked(&merged.origin_membership)
                        || self.linked_there_themselves(subject, &merged.application);
                    let link = self.link_given_back(&merged.origin_membership);
                    if let Some(record) = self.memberships.get_mut(&restored) {
                        record.predecessor = Some(predecessor);
                        record.leave_cancelled = carry_notice;
                        record.sign_in_ended_by_link = linked;
                        record.link = link;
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
                        self.settle_binding(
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
                    let release = undecided.contains(&merged_binding.origin_membership)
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
                        self.settle_binding(
                            cap,
                            &merged_binding.origin_binding,
                            BindingTransition::Revoke,
                            "split-released-quarantined-binding",
                        )?;
                    }
                }
            }
        }

        self.end_split_access(cap, &access, Some(&merge_case), now)?;

        // On an older copy the departure is replayed before the split, when nothing yet said
        // whose it was.
        let duplicate_left = merge.memberships.iter().any(|merged| {
            self.is_ratahq_application(&merged.application)
                && left_by(&merged.origin_membership, &merge.duplicate)
        });
        if duplicate_left {
            self.end_departed_replacements(&merge.duplicate);
        }

        if let Some(record) = self.merges.get_mut(&merge_case) {
            record.split_repaired_by = Some(case.clone());
            record.given_back = assignments
                .iter()
                .filter(|(_, to)| matches!(to, SplitAssignment::AssignTo { .. }))
                .map(|(origin, _)| origin.clone())
                .collect();
            record.left_unclear = assignments
                .iter()
                .filter(|(_, to)| **to == SplitAssignment::Ambiguous)
                .map(|(origin, _)| origin.clone())
                .collect();
        }
        self.splits.insert(case.clone());
        // The two people are apart now, so nothing that was closed for one of them stands in the
        // way of the other.
        for (account, sign_ins) in left_behind {
            self.move_own_sign_ins(cap, &account, &sign_ins, &access)?;
        }
        self.hold_back_for_links(cap)?;
        // Not `given_back`: the split itself may have ended one, or cancelled a leave that held
        // another back.
        let given_back = self.free_of_links(&authorization, |_| true);
        for id in &given_back {
            self.settle_binding(cap, id, BindingTransition::Restore, "split-gave-back")?;
        }
        if let Some(record) = self.merges.get_mut(&merge_case) {
            record.sign_ins_given_back = given_back;
            record.kept_closed_by_link = kept_closed;
        }
        self.settle_listed_unlinks(cap)?;
        for who in holders {
            let left_with_one = self
                .memberships_of(&who)
                .any(|held| held.state.is_pair_reserving());
            if let Some(person) = self.persons.get_mut(&who)
                && !left_with_one
                && person.separated_by_split.is_none()
            {
                person.separated_by_split = Some(case.clone());
            }
        }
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

    /// Whoever now holds what `merge` brought, and may lose their last account when it is split.
    /// Not somebody who is leaving that, nor somebody who left whatever they had themselves: the
    /// split takes nothing from them that they had not given up.
    fn holders_with_accounts_of_their_own(&self, merge: &MergeRecord) -> BTreeSet<SubjectId> {
        let rows = merge.memberships.iter().filter(|row| {
            matches!(
                row.outcome,
                MergeMembershipOutcome::SupersededWithSuccessor { .. }
            )
        });
        let origins: BTreeSet<_> = rows
            .clone()
            .map(|row| row.origin_membership.clone())
            .collect();
        let holders: BTreeSet<_> = rows
            .flat_map(|row| {
                let current = self.latest_successor(&row.origin_membership);
                self.made_for_others(row).into_iter().chain([current])
            })
            .filter_map(|id| self.memberships.get(&id))
            .filter(|held| held.state.is_pair_reserving() && held.state != MembershipState::Leaving)
            .map(|held| held.subject.clone())
            .collect();
        holders
            .into_iter()
            .filter(|who| {
                // The last account of their own in each application.
                let mut own: BTreeMap<&ApplicationId, &MembershipRecord> = BTreeMap::new();
                for held in self.memberships_of(who) {
                    if self.with_earlier(&held.membership_id).is_disjoint(&origins)
                        && own
                            .get(&held.application)
                            .is_none_or(|last| last.membership_id < held.membership_id)
                    {
                        own.insert(&held.application, held);
                    }
                }
                own.values().any(|held| DepartureStage::of(held).is_none())
            })
            .collect()
    }

    /// The accounts, as they are now, that later merges and their splits made of what the merge
    /// opened for `merged`, and that somebody else holds.
    fn made_for_others(&self, merged: &MergedMembership) -> BTreeSet<MembershipId> {
        let MergeMembershipOutcome::SupersededWithSuccessor {
            successor_membership,
        } = &merged.outcome
        else {
            return BTreeSet::new();
        };
        self.made_of(successor_membership)
            .iter()
            .map(|id| self.latest_successor(id))
            .filter(|id| {
                self.memberships
                    .get(id)
                    .is_some_and(|held| held.subject != merged.origin_subject)
            })
            .collect()
    }

    /// Whether `account` is what a mistaken merge made of somebody else's, to whom its split gave
    /// that back. Then it was never its holder's, and a later split owes them none for it.
    fn went_back_to_another(&self, account: &MembershipId) -> bool {
        let Some(holder) = self.memberships.get(account).map(|held| &held.subject) else {
            return false;
        };
        self.repaired_merges().any(|merge| {
            merge.memberships.iter().any(|merged| {
                matches!(&merged.outcome, MergeMembershipOutcome::SupersededWithSuccessor {
                    successor_membership,
                } if merge.gave_back(merged)
                    && &merged.origin_subject != holder
                    && self.made_of(successor_membership).contains(account))
            })
        })
    }

    /// `who` has just left an account for good. If it was the last one of somebody whom a split
    /// had left without any, the way back that the split gave them ends with it. Whoever a split
    /// separates again keeps the mark, because a start reads from it that they were.
    pub(super) fn end_way_back_after_leave(&mut self, who: &SubjectId) {
        if self
            .memberships_of(who)
            .any(|held| held.state.is_pair_reserving())
        {
            return;
        }
        let split = self
            .persons
            .get(who)
            .and_then(|person| person.separated_by_split.clone());
        // Order-insensitive `any`.
        if let Some(split) = split
            && !self.merges.unordered_iter().any(|(_, merge)| {
                merge.split_repaired_by.as_ref() == Some(&split) && &merge.duplicate == who
            })
            && let Some(person) = self.persons.get_mut(who)
        {
            person.separated_by_split = None;
        }
    }

    /// The RataHQ account `current`, about to go back to somebody else, as it is now, with the
    /// provider sign-ins on it that the split does not end: they are its present person's own.
    /// A return gives such a one, and what was linked through it since.
    fn own_account_to_leave(
        &self,
        current: &MembershipId,
        access: &SplitAccess,
    ) -> Option<(MembershipRecord, Vec<BindingId>)> {
        let account = self
            .memberships
            .get(current)
            .filter(|account| self.is_ratahq_application(&account.application))?;
        let own: Vec<BindingId> = self
            .provider_bindings_of(current)
            .filter(|binding| {
                binding.state.holds_reservation() && !access.bindings.contains(&binding.binding_id)
            })
            .map(|binding| binding.binding_id.clone())
            .collect();
        (!own.is_empty()).then(|| (account.clone(), own))
    }

    /// Give the person who had `account` a RataHQ account of their own, in the same state, with
    /// their own `sign_ins` and recovery codes. Without it they would keep a sign-in that opens
    /// nothing.
    fn move_own_sign_ins(
        &mut self,
        cap: &RoleCapability,
        account: &MembershipRecord,
        sign_ins: &[BindingId],
        access: &SplitAccess,
    ) -> Result<(), IdentityError> {
        let own = self.open_membership(
            cap,
            &account.subject,
            &account.application,
            &account.tenant,
            &account.participation_epoch,
            account.state,
            CreationRoute::GovernedMigration,
        )?;
        if let Some(record) = self.memberships.get_mut(&own) {
            record.before_compromise = account.before_compromise;
        }
        let mut moved = BTreeMap::new();
        for id in sign_ins {
            let record =
                self.bindings
                    .get(id)
                    .cloned()
                    .ok_or_else(|| IdentityError::UnknownBinding {
                        binding: id.to_string(),
                    })?;
            self.settle_binding(cap, id, BindingTransition::Transfer, "split-moved-sign-in")?;
            let new = self.attach_binding(
                cap,
                &own,
                record.key,
                record.sign_in_route,
                record.proof_class,
                BindingCause::SplitMove,
                record.state,
            )?;
            if let Some(binding) = self.bindings.get_mut(&new) {
                binding.predecessor = Some(id.clone());
                binding.added_through = Some(id.clone());
            }
            if let Some(binding) = self.bindings.get_mut(id) {
                binding.successor = Some(new.clone());
            }
            moved.insert(id.clone(), new);
        }
        // Codes that were enrolled through one of them stay the person's too.
        if let Some(mut codes) = self.recovery_codes.get(&account.membership_id).cloned()
            && !access.ends_codes(&codes)
            && let Some(through) = codes.added_through.as_ref().and_then(|id| moved.get(id))
        {
            codes.added_through = Some(through.clone());
            codes.membership = own.clone();
            self.remove_recovery_codes(&account.membership_id);
            self.install_recovery_codes(codes);
        }
        self.move_removal_acts(&account.subject, &moved);
        Ok(())
    }

    /// The removal acts on `subject`'s passkeys recorded under a sign-in in `moved` go along to
    /// its new id, so the page still knows that this sign-in asked and a second request is
    /// refused.
    fn move_removal_acts(&mut self, subject: &SubjectId, moved: &BTreeMap<BindingId, BindingId>) {
        let Some(set) = self.passkeys.get_mut(subject) else {
            return;
        };
        for key in set.passkeys.values_mut() {
            let to_move: Vec<(BindingId, BindingId)> = key
                .removal_acts
                .keys()
                .filter_map(|old| moved.get(old).map(|new| (old.clone(), new.clone())))
                .collect();
            for (old, new) in to_move {
                if let Some(act) = key.removal_acts.remove(&old) {
                    key.removal_acts.insert(new, act);
                }
            }
        }
    }

    /// Whether splitting `merge` itself ends the continuing person's recovery hold, so the
    /// hold does not freeze that split. Never true for a compromise, answered or not.
    pub fn split_ends_hold(
        &self,
        merge: &MergeRecord,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) -> bool {
        self.persons
            .get(&merge.continuing)
            .is_some_and(|person| person.control == ControlState::RecoveryHeld)
            && self
                .recovery_attempts
                .get(&merge.continuing)
                .is_some_and(|attempt| {
                    attempt.contested_at.is_none()
                        && attempt.prior_control.is_current()
                        && self.split_access(merge, merged_at).ends_recovery(attempt)
                })
    }

    /// The relations of a listed `merge` that somebody left while nothing tells who. Only an
    /// ambiguous assignment settles one: it separates the two people without a membership.
    /// A leave in `judged` is not open to doubt: the split cancels it, or knows its sign-in.
    fn split_undecided(
        &self,
        merge: &MergeRecord,
        departures: Option<&SplitDepartureEvidence>,
        judged: &JudgedLeaves,
    ) -> BTreeSet<MembershipId> {
        if !merge.rebound_access_ended {
            return BTreeSet::new();
        }
        merge
            .memberships
            .iter()
            .filter(|merged| {
                let listed =
                    departures.and_then(|rows| rows.relations.get(&merged.origin_membership));
                let decided =
                    |leave: &str| judged.cancelled.contains(leave) || judged.known.contains(leave);
                // The list may not yet include a departure made in this process.
                // A direct departure names the membership, not which person left.
                let direct = match &merged.outcome {
                    MergeMembershipOutcome::SupersededWithSuccessor {
                        successor_membership,
                    } => self
                        .memberships
                        .get(&self.latest_successor(successor_membership))
                        .filter(|record| DepartureStage::of(record).is_some())
                        .is_some_and(|record| {
                            record.departure_id().is_none_or(|leave| {
                                !decided(leave) && listed.is_none_or(|row| !row.contains_key(leave))
                            })
                        }),
                    _ => false,
                };
                let mut unnamed = listed
                    .into_iter()
                    .flatten()
                    .filter(|(leave, who)| who.is_empty() && !decided(leave));
                (direct || unnamed.next().is_some())
                    && !listed
                        .is_some_and(|row| row.values().any(|who| who.contains(&merge.duplicate)))
            })
            .map(|merged| merged.origin_membership.clone())
            .collect()
    }

    /// Whether `split`, the split of `merge` it was or would be, gives the merged-away person
    /// their own account back. The answer is the same before and after it is applied.
    pub fn split_restores_duplicate(
        &self,
        split: &SplitAuthorization,
        merge: &MergeRecord,
        departures: Option<&SplitDepartureEvidence>,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) -> bool {
        if merge.split_repaired_by.as_ref() == Some(&split.case) {
            return self.persons.get(&merge.duplicate).is_some_and(|person| {
                // Merged again since, into the same person or another, it was still restored.
                person.separated_by_split.as_ref() == Some(&split.case)
                    || person.disposition
                        != PersonDisposition::Superseded {
                            continuing: merge.continuing.clone(),
                        }
            });
        }
        let undecided = if merge.rebound_access_ended {
            let access = self.split_access(merge, merged_at);
            let none = BTreeSet::new();
            let own = departures.map_or(&none, |row| &row.own);
            self.split_undecided(merge, departures, &self.judge_leaves(merge, &access, own))
        } else {
            BTreeSet::new()
        };
        split
            .assignments
            .iter()
            .any(|(membership, assignment)| match assignment {
                SplitAssignment::AssignTo { subject } => subject == &merge.duplicate,
                SplitAssignment::Ambiguous => undecided.contains(membership),
                SplitAssignment::RemainsWith { .. } => false,
            })
    }

    /// The merges whose split, decided or listed and still to be repeated, leaves the sign-in
    /// that began the open leave of `membership` alone. None where that sign-in is not known.
    pub fn splits_clear_of(
        &self,
        membership: &MembershipRecord,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) -> Vec<&MergeRecord> {
        let Some(starter) = membership
            .departure_starter()
            .filter(|_| membership.state == MembershipState::Leaving)
        else {
            return Vec::new();
        };
        // A decided split has cancelled every leave begun through what it ended.
        self.repaired_merges()
            .chain(self.standing_merges().filter(|merge| {
                merge.added_access_ended
                    && !self
                        .split_access(merge, merged_at)
                        .bindings
                        .contains(starter)
            }))
            .collect()
    }

    /// The membership that carries `id` on after later merges, or `id` itself. A successor is
    /// always a later membership, so the walk ends.
    pub(super) fn latest_successor(&self, id: &MembershipId) -> MembershipId {
        let mut latest = id;
        while let Some(next) = self
            .memberships
            .get(latest)
            .and_then(|record| record.successor.as_ref())
            .filter(|next| *next > latest)
        {
            latest = next;
        }
        latest.clone()
    }

    /// What splitting `merge` ends. It starts from the sign-ins the merge moved and those
    /// redeemed by invitation since, on every membership of the person it reached and of
    /// whoever that person was merged into later, and follows `added_through` from there. Of
    /// a person who claimed one of those memberships since, it reaches that membership only.
    fn split_access(
        &self,
        merge: &MergeRecord,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) -> SplitAccess {
        let mut access = SplitAccess::default();
        let mut added: BTreeMap<&BindingId, Vec<&BindingId>> = BTreeMap::new();
        for (id, binding) in self.bindings.unordered_iter() {
            if let Some(source) = binding
                .added_through
                .as_ref()
                .or(binding.predecessor.as_ref())
            {
                added.entry(source).or_default().push(id);
            }
        }
        let mut claims: BTreeMap<&BindingId, Vec<&MembershipId>> = BTreeMap::new();
        for (id, membership) in self.memberships.unordered_iter() {
            if let Some(source) = &membership.claimed_through {
                claims.entry(source).or_default().push(id);
            }
        }
        let mut rebound: BTreeMap<&BindingId, &MergeRecord> = BTreeMap::new();
        let mut merged_into: BTreeMap<&SubjectId, Vec<&MergeRecord>> = BTreeMap::new();
        let mut carried_on: BTreeMap<&MembershipId, (&MergeRecord, &MembershipId)> =
            BTreeMap::new();
        for (_, record) in self.merges.unordered_iter() {
            for merged in &record.bindings {
                if let MergeBindingOutcome::Rebound { new_binding } = &merged.outcome {
                    rebound.insert(new_binding, record);
                }
            }
            if record.split_repaired_by.is_none() {
                merged_into
                    .entry(&record.duplicate)
                    .or_default()
                    .push(record);
                carried_on.extend(record.memberships.iter().filter_map(|merged| {
                    let target = indexes::merge_target(&merged.outcome)?;
                    Some((&merged.origin_membership, (record, target)))
                }));
            }
        }

        let mut pending: Vec<BindingId> = merge
            .bindings
            .iter()
            .filter_map(|merged| match &merged.outcome {
                MergeBindingOutcome::Rebound { new_binding } => Some(new_binding.clone()),
                MergeBindingOutcome::Quarantined => None,
            })
            .collect();
        let mut people = BTreeSet::from([&merge.continuing]);
        let mut reached = vec![merge];
        let mut seen = BTreeSet::new();
        while let Some(through) = reached.pop() {
            if !seen.insert(&through.case) {
                continue;
            }
            people.insert(&through.continuing);
            let claimed_away = self.claimed_away(through, merged_at);
            let held = self.held_through(through, &claimed_away);
            self.add_invited(&mut access, &mut pending, through, &held, merged_at);
            // A claimed membership is followed into what later merges of its claimant made of
            // it, but not to their other memberships.
            for claimed in &claimed_away {
                let mut line = BTreeSet::from([claimed]);
                let mut next = carried_on.get(claimed);
                while let Some((later, target)) = next.copied()
                    && line.insert(target)
                {
                    let held = [target.clone()];
                    self.add_invited(&mut access, &mut pending, later, &held, merged_at);
                    next = carried_on.get(target);
                }
            }
            reached.extend(
                merged_into
                    .get(&through.continuing)
                    .into_iter()
                    .flatten()
                    .copied(),
            );
        }
        while let Some(id) = pending.pop() {
            if !access.bindings.insert(id.clone()) {
                continue;
            }
            pending.extend(added.get(&id).into_iter().flatten().copied().cloned());
            for membership in claims.get(&id).into_iter().flatten().copied() {
                self.add_claimed(&mut access, &mut pending, membership);
            }
            if let Some(through) = rebound.get(&id).copied()
                && through.bindings_since.is_none()
                && let Some(binding) = self.bindings.get(&id)
            {
                // The merge that moved a sign-in of a claimed membership reached its claimant,
                // of whose memberships only that one is the split's concern.
                let held = if through.case == merge.case || people.contains(&through.duplicate) {
                    people.insert(&through.continuing);
                    self.held_through(through, &self.claimed_away(through, merged_at))
                } else {
                    vec![binding.membership_id.clone()]
                };
                self.add_unrecorded(
                    &mut access,
                    &mut pending,
                    through,
                    &held,
                    through.first_binding_since(),
                    merged_at,
                );
            }
        }
        access
    }

    /// The memberships of the person `through` continued, and those `claimed_away` from them.
    fn held_through(
        &self,
        through: &MergeRecord,
        claimed_away: &[MembershipId],
    ) -> Vec<MembershipId> {
        self.indexes
            .memberships_of(&through.continuing)
            .chain(claimed_away)
            .cloned()
            .collect()
    }

    /// The memberships somebody else claimed from the person `through` continued, since that
    /// merge.
    ///
    /// A claim from before `claimed_after` was recorded counts as made since, unless it is
    /// known to be older: by time, or because the merge has a record and did not find the
    /// membership there.
    fn claimed_away(
        &self,
        through: &MergeRecord,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) -> Vec<MembershipId> {
        let merged_at = merged_at.get(&through.case).copied();
        let claimed_since = |membership: &MembershipRecord| {
            let Some(claim) = &membership.claimed else {
                return false;
            };
            if claim.declared_subject != through.continuing
                || membership.subject == through.continuing
            {
                return false;
            }
            if let Some(merges) = &membership.claimed_after {
                return merges.contains(&through.case);
            }
            let id = &membership.membership_id;
            let was_held = through.memberships.iter().any(|merged| {
                (merged.outcome == MergeMembershipOutcome::RemainedCurrent
                    && &merged.origin_membership == id)
                    || indexes::merge_target(&merged.outcome) == Some(id)
            });
            // A merge with a record is later than every claim without one.
            if was_held || through.bindings_since.is_some() {
                return was_held;
            }
            merged_at.is_none_or(|merged_at| claim.claimed_at >= merged_at)
        };
        self.memberships
            .sorted_iter()
            .filter(|(_, membership)| claimed_since(membership))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The sign-ins redeemed by invitation on `memberships` since `through`, whose outstanding
    /// invitations are withdrawn. Without a record of the merge, everything added since the
    /// first of those sign-ins may have come through it.
    fn add_invited(
        &self,
        access: &mut SplitAccess,
        pending: &mut Vec<BindingId>,
        through: &MergeRecord,
        memberships: &[MembershipId],
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) {
        let first = through.first_binding_since();
        access.invited.extend(memberships.iter().cloned());
        // A redeemed invitation records no sign-in it came through.
        let redeemed: Vec<BindingId> = memberships
            .iter()
            .flat_map(|membership| self.bindings_since(membership, first))
            .filter(|binding| {
                binding.cause == BindingCause::Link
                    && binding.proof_class == ProofClass::InvitationRedemption
            })
            .map(|binding| binding.binding_id.clone())
            .collect();
        if through.bindings_since.is_none()
            && let Some(from) = redeemed
                .iter()
                .map(|id| binding_ordinal(id).unwrap_or(0))
                .min()
        {
            self.add_unrecorded(access, pending, through, memberships, from, merged_at);
        }
        pending.extend(redeemed);
    }

    /// The bindings of `membership` from ordinal `first` on.
    fn bindings_since(
        &self,
        membership: &MembershipId,
        first: u64,
    ) -> impl Iterator<Item = &BindingRecord> {
        self.indexes
            .bindings_of(membership)
            .filter(move |id| binding_ordinal(id).is_none_or(|ordinal| ordinal >= first))
            .filter_map(|id| self.bindings.get(id))
    }

    /// Everything added to `memberships` from the binding ordinal `first` on, reached through
    /// `through`, a merge without a record. A sign-in that records its source is left to
    /// [`Self::split_access`], which ends it with that source: one that came through a sign-in
    /// older than the merge is the owner's.
    fn add_unrecorded(
        &self,
        access: &mut SplitAccess,
        pending: &mut Vec<BindingId>,
        through: &MergeRecord,
        memberships: &[MembershipId],
        first: u64,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) {
        let merged_at = merged_at.get(&through.case).copied();
        for membership in memberships
            .iter()
            .filter_map(|membership| self.memberships.get(membership))
        {
            access
                .unrecorded
                .entry(membership.membership_id.clone())
                .and_modify(|known| {
                    *known = known
                        .zip(merged_at)
                        .map(|(known, merged_at)| known.min(merged_at));
                })
                .or_insert(merged_at);
            access.invited.insert(membership.membership_id.clone());
            pending.extend(
                self.bindings_since(&membership.membership_id, first)
                    // A return's sign-in records no source either, and is its person's own.
                    .filter(|binding| {
                        binding.added_through.is_none() && binding.cause != BindingCause::Recovery
                    })
                    .map(|binding| binding.binding_id.clone()),
            );
            // A claim for that person without a record stays only when it is known to be older
            // than that merge: by time, or because the merge found the membership there.
            if membership.subject == through.continuing
                && membership.claimed_through.is_none()
                && matches!(
                    self.membership_claim_state(&membership.membership_id),
                    Some(crate::domain::MembershipClaimState::Claimed { claimed_at, .. })
                        if merged_at.is_none_or(|merged_at| claimed_at >= merged_at)
                )
                && !through
                    .memberships
                    .iter()
                    .any(|merged| merged.origin_membership == membership.membership_id)
            {
                self.add_claimed(access, pending, &membership.membership_id);
            }
        }
    }

    /// A claimed membership and what later merges made of it, with every sign-in there. Where
    /// somebody else has claimed what they made of it, it is theirs: of its sign-ins only those
    /// end that [`Self::split_access`] reaches itself.
    fn add_claimed(
        &self,
        access: &mut SplitAccess,
        pending: &mut Vec<BindingId>,
        membership: &MembershipId,
    ) {
        let mut line = BTreeSet::from([membership]);
        let mut last = membership;
        while let Some(next) = self
            .memberships
            .get(last)
            .and_then(|record| record.successor.as_ref())
            .filter(|next| line.insert(*next))
        {
            if self
                .memberships
                .get(next)
                .is_some_and(|record| record.claimed.is_some())
            {
                return;
            }
            last = next;
        }
        for id in line {
            access.claimed.insert(id.clone());
            access.invited.insert(id.clone());
            pending.extend(self.indexes.bindings_of(id).cloned());
        }
    }

    /// Close every recovery begun or contested through what the split ends. A hold it leaves
    /// behind returns to the control it replaced.
    fn end_split_recoveries(
        &mut self,
        cap: &RoleCapability,
        access: &SplitAccess,
    ) -> Result<(), IdentityError> {
        let ended: Vec<SubjectId> = self
            .recovery_attempts
            .sorted_iter()
            .filter(|(_, attempt)| access.ends_recovery(attempt))
            .map(|(subject, _)| subject.clone())
            .collect();
        for subject in ended {
            let Some(attempt) = self.recovery_attempts.remove(&subject) else {
                continue;
            };
            let control = self.person_mut(&subject)?.control;
            if attempt.contested_at.is_some() || control != ControlState::RecoveryHeld {
                continue;
            }
            self.change_control(cap, &subject, attempt.prior_control, "split-ended-recovery")?;
        }
        Ok(())
    }

    /// The one rule for a leave, whichever memberships carry it: an open one stands if it is in
    /// `own`, or was begun with a known sign-in outside `access`. Any other is cancelled where
    /// `access` reached one of those memberships. A finished one is only told apart.
    fn judge_leaves(
        &self,
        merge: &MergeRecord,
        access: &SplitAccess,
        own: &BTreeSet<String>,
    ) -> JudgedLeaves {
        let reached: BTreeSet<_> = access
            .bindings
            .iter()
            .filter_map(|id| self.bindings.get(id).map(|row| &row.membership_id))
            .chain(&access.claimed)
            .chain(access.unrecorded.keys())
            .collect();
        let joined: BTreeSet<_> = merge
            .memberships
            .iter()
            .filter_map(|merged| match &merged.outcome {
                MergeMembershipOutcome::SupersededWithSuccessor {
                    successor_membership,
                } => Some(self.latest_successor(successor_membership)),
                _ => None,
            })
            .collect();
        // A copy from before a merge can carry one leave on several memberships.
        let mut leaves = BTreeMap::<_, Vec<_>>::new();
        for (row, stage) in self.departures() {
            if let Some(leave) = &row.departure
                && !own.contains(&leave.id)
            {
                leaves
                    .entry(&leave.id)
                    .or_default()
                    .push((row, leave, stage));
            }
        }
        let mut judged = JudgedLeaves::default();
        for (id, rows) in leaves {
            let starter = rows.iter().find_map(|(_, leave, _)| leave.starter.as_ref());
            // A linked account is left from its person's RataHQ sign-in, which is on another one.
            let is_reached = starter.is_some_and(|starter| access.bindings.contains(starter))
                || rows
                    .iter()
                    .any(|(row, ..)| reached.contains(&row.membership_id));
            if !is_reached
                && !rows
                    .iter()
                    .any(|(row, ..)| joined.contains(&row.membership_id))
            {
                continue;
            }
            let open = rows
                .iter()
                .all(|(.., stage)| *stage == DepartureStage::Left);
            if starter.is_some_and(|starter| !access.bindings.contains(starter)) {
                judged.known.insert(id.clone());
                if open {
                    judged.kept.insert(id.clone());
                }
            } else if open && is_reached {
                judged.cancelled.insert(id.clone());
            }
        }
        judged
    }

    /// For each standing merge involving `subject` (other than `excluding`, when given), its case
    /// id, depth of its merged (`duplicate`) person in the merge chain from `subject`, and the
    /// set of bindings that splitting that merge would end. Walks only merges, memberships, and
    /// bindings in `subject`'s own merge/claim component — never reads unrelated merges.
    pub(super) fn standing_merge_ended_bindings_for_subject(
        &self,
        subject: &SubjectId,
        excluding: Option<&ResolutionCaseId>,
    ) -> Vec<StandingMergeGroup> {
        self.standing_ended_bindings_with_reader(subject, excluding, |case| self.merges.get(case))
    }

    pub(super) fn standing_ended_bindings_with_reader<'a>(
        &'a self,
        subject: &SubjectId,
        excluding: Option<&ResolutionCaseId>,
        mut read_merge: impl FnMut(&ResolutionCaseId) -> Option<&'a MergeRecord>,
    ) -> Vec<StandingMergeGroup> {
        let mut people = BTreeSet::from([subject.clone()]);
        let mut queue = vec![subject.clone()];
        let mut seen_cases = BTreeSet::new();
        let mut component_merges: Vec<&'a MergeRecord> = Vec::new();
        while let Some(person) = queue.pop() {
            for case in self.indexes.merges_into(&person) {
                if !seen_cases.insert(case.clone()) {
                    continue;
                }
                let Some(merge) = read_merge(case) else {
                    continue;
                };
                if people.insert(merge.duplicate.clone()) {
                    queue.push(merge.duplicate.clone());
                }
                component_merges.push(merge);
            }
            for membership_id in self.indexes.memberships_of(&person) {
                if let Some(membership) = self.memberships.get(membership_id)
                    && let Some(claim) = &membership.claimed
                    && people.insert(claim.declared_subject.clone())
                {
                    queue.push(claim.declared_subject.clone());
                }
            }
        }
        let standing: Vec<&'a MergeRecord> = component_merges
            .iter()
            .copied()
            .filter(|merge| merge.split_repaired_by.is_none() && excluding != Some(&merge.case))
            .collect();
        if standing.is_empty() {
            return Vec::new();
        }
        // Depth comes ONLY from standing merges: walk up from each standing merge's continuing
        // person through standing merges until reaching `subject`. Earlier repaired merges and
        // claimed memberships never flatten a standing merge chain.
        let standing_parent: BTreeMap<&SubjectId, &SubjectId> = standing
            .iter()
            .map(|merge| (&merge.duplicate, &merge.continuing))
            .collect();
        let standing_depth = |merge: &MergeRecord| -> usize {
            let mut depth = 1usize;
            let mut cur = &merge.continuing;
            let mut seen = BTreeSet::from([&merge.duplicate]);
            while cur != subject && seen.insert(cur) {
                let Some(&next) = standing_parent.get(cur) else {
                    break;
                };
                depth = depth.saturating_add(1);
                cur = next;
            }
            depth
        };
        let mut added: BTreeMap<&BindingId, Vec<&BindingId>> = BTreeMap::new();
        let mut claims: BTreeMap<&BindingId, Vec<&MembershipId>> = BTreeMap::new();
        for person in &people {
            for membership_id in self.indexes.memberships_of(person) {
                if let Some(membership) = self.memberships.get(membership_id)
                    && let Some(source) = &membership.claimed_through
                {
                    claims.entry(source).or_default().push(membership_id);
                }
                for binding_id in self.indexes.bindings_of(membership_id) {
                    if let Some(binding) = self.bindings.get(binding_id)
                        && let Some(source) = binding
                            .added_through
                            .as_ref()
                            .or(binding.predecessor.as_ref())
                    {
                        added.entry(source).or_default().push(binding_id);
                    }
                }
            }
        }
        let mut rebound: BTreeMap<&BindingId, &MergeRecord> = BTreeMap::new();
        let mut merged_into: BTreeMap<&SubjectId, Vec<&MergeRecord>> = BTreeMap::new();
        for &record in &component_merges {
            for merged in &record.bindings {
                if let MergeBindingOutcome::Rebound { new_binding } = &merged.outcome {
                    rebound.insert(new_binding, record);
                }
            }
            if record.split_repaired_by.is_none() {
                merged_into
                    .entry(&record.duplicate)
                    .or_default()
                    .push(record);
            }
        }
        let mut result = Vec::new();
        let empty = BTreeMap::new();
        for merge in standing {
            let mut access = SplitAccess::default();
            let mut pending: Vec<BindingId> = merge
                .bindings
                .iter()
                .filter_map(|merged| match &merged.outcome {
                    MergeBindingOutcome::Rebound { new_binding } => Some(new_binding.clone()),
                    MergeBindingOutcome::Quarantined => None,
                })
                .collect();
            let mut reached = vec![merge];
            let mut seen = BTreeSet::new();
            while let Some(through) = reached.pop() {
                if !seen.insert(&through.case) {
                    continue;
                }
                let held: Vec<MembershipId> = self
                    .indexes
                    .memberships_of(&through.continuing)
                    .cloned()
                    .collect();
                self.add_invited(&mut access, &mut pending, through, &held, &empty);
                reached.extend(
                    merged_into
                        .get(&through.continuing)
                        .into_iter()
                        .flatten()
                        .copied(),
                );
            }
            while let Some(id) = pending.pop() {
                if !access.bindings.insert(id.clone()) {
                    continue;
                }
                pending.extend(added.get(&id).into_iter().flatten().copied().cloned());
                for membership in claims.get(&id).into_iter().flatten().copied() {
                    self.add_claimed(&mut access, &mut pending, membership);
                }
                if let Some(through) = rebound.get(&id).copied()
                    && through.bindings_since.is_none()
                    && let Some(binding) = self.bindings.get(&id)
                {
                    let held = if through.case == merge.case || people.contains(&through.duplicate)
                    {
                        self.indexes
                            .memberships_of(&through.continuing)
                            .cloned()
                            .collect()
                    } else {
                        vec![binding.membership_id.clone()]
                    };
                    self.add_unrecorded(
                        &mut access,
                        &mut pending,
                        through,
                        &held,
                        through.first_binding_since(),
                        &empty,
                    );
                }
            }
            result.push(StandingMergeGroup {
                case: merge.case.clone(),
                depth: standing_depth(merge),
                ended: access.bindings,
            });
        }
        result
    }

    /// Cancel the leaves [`Self::judge_leaves`] does not let stand, and those already listed as
    /// cancelled.
    fn cancel_leaves(
        &mut self,
        cap: &RoleCapability,
        merge: &MergeRecord,
        access: &SplitAccess,
        listed: &ListedLeaves,
        now: u64,
    ) -> Result<JudgedLeaves, IdentityError> {
        // A listed decision that arrives after this copy ended the access adds only itself.
        let mut judged = if merge.added_access_ended && !listed.cancelled.is_empty() {
            JudgedLeaves::default()
        } else {
            self.judge_leaves(merge, access, &listed.own)
        };
        judged.cancelled.extend(listed.cancelled.keys().cloned());
        judged
            .cancelled
            .retain(|leave| !listed.closed.contains(leave));
        let mut record = CancelledLeaves::new();
        for (leave, rows) in &listed.cancelled {
            if !judged.cancelled.contains(leave) {
                continue;
            }
            for (id, notified) in rows {
                record
                    .entry(leave.clone())
                    .or_default()
                    .insert(id.clone(), *notified);
                if let Some(row) = self.memberships.get_mut(id)
                    && row.departure.is_none()
                    && row.state.is_pair_reserving()
                {
                    // The backup predates the request. No transitions or keys need undoing.
                    row.leave_cancelled = true;
                }
            }
        }
        for (leave, rows) in
            self.reopen_leaves(cap, access, &judged.cancelled, None, Some(&merge.case), now)?
        {
            record.entry(leave).or_default().extend(rows);
        }
        if let Some(merge) = self.merges.get_mut(&merge.case) {
            merge.kept_leaves.extend(judged.kept.iter().cloned());
            for (leave, rows) in record {
                merge
                    .cancelled_leaves
                    .entry(leave)
                    .or_default()
                    .extend(rows);
            }
        }
        Ok(judged)
    }

    /// Cancel `leaves` that a listed split cancelled, where this copy carries them open but
    /// does not have that split's merge. Answers which memberships carried them.
    pub fn cancel_listed_leaves(
        &mut self,
        cap: &RoleCapability,
        leaves: &BTreeSet<String>,
        now: u64,
    ) -> Result<CancelledLeaves, IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::ConstitutionalPolicyAuthority],
            "listed-split",
        )?;
        self.preflighted(|register| {
            register.transact(|working| {
                working.reopen_leaves(cap, &SplitAccess::default(), leaves, None, None, now)
            })
        })
    }

    /// Return every membership that carries one of `leaves` to its state before the leave, with
    /// the sign-ins that neither `access`, nor a completed return, nor a link ended. Of `only`, where it
    /// names memberships.
    ///
    /// While control is held for a return, that return goes on as if the leave had not been:
    /// what nobody decided about since its approval still comes back with it, and no sign-in
    /// works again that a compromise or an overruling return took out.
    pub(super) fn reopen_leaves(
        &mut self,
        cap: &RoleCapability,
        access: &SplitAccess,
        leaves: &BTreeSet<String>,
        only: Option<&BTreeSet<MembershipId>>,
        excluding: Option<&ResolutionCaseId>,
        now: u64,
    ) -> Result<CancelledLeaves, IdentityError> {
        let mut reopened = CancelledLeaves::new();
        let mut moved: BTreeMap<SubjectId, BTreeMap<BindingId, BindingId>> = BTreeMap::new();
        let affected: Vec<_> = self
            .memberships
            .sorted_iter()
            .filter(|(id, row)| {
                row.state == MembershipState::Leaving
                    && only.is_none_or(|only| only.contains(*id))
                    && row
                        .departure_id()
                        .is_some_and(|leave| leaves.contains(leave))
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in affected {
            let Some(row) = self
                .memberships
                .get(&id)
                .filter(|row| row.state == MembershipState::Leaving)
                .cloned()
            else {
                continue;
            };
            let Some(d) = row.departure else { continue };
            let epoch = checked_advance(row.membership_epoch, "membership-epoch")?;
            let eligible: BTreeSet<_> = d
                .bindings
                .keys()
                .filter(|id| {
                    self.bindings
                        .get(*id)
                        .is_some_and(|b| b.fenced_by == Some(BindingFence::Departure))
                })
                .cloned()
                .collect();
            for binding in &eligible {
                self.end_departure_sign_in(cap, binding, BindingFence::Split)?;
            }
            let held = d.suspended_during_leave
                || self
                    .persons
                    .get(&row.subject)
                    .is_some_and(|p| p.control == ControlState::Compromised);
            let restored_state = if held {
                MembershipState::Suspended
            } else {
                d.before
            };
            let names_quarantined = held
                || self
                    .recovery_attempts
                    .get(&row.subject)
                    .is_some_and(|attempt| {
                        attempt.contested_at.is_none()
                            && attempt.prior_control == ControlState::Compromised
                    });
            // An overruling return took every sign-in out, and no account name.
            let sign_ins_quarantined = names_quarantined
                || self
                    .open_return(&row.subject)
                    .is_some_and(|open| open.overrules.is_some());
            let approved = self
                .open_return(&row.subject)
                .and_then(|open| open.memberships.get(&id).cloned());
            if let Some(record) = self.memberships.get_mut(&id) {
                record.state = restored_state;
                record.membership_epoch = epoch;
                record.leave_cancelled = true;
                if restored_state != MembershipState::Suspended {
                    record.before_compromise = None;
                }
                record.departure = None;
                record.departure_replayed = false;
            }
            reopened
                .entry(d.id)
                .or_default()
                .insert(id.clone(), d.notified);
            self.append(
                cap,
                IdentityEventKind::LeaveCancelled {
                    after: restored_state.as_token().to_owned(),
                },
                EventRefs {
                    membership: Some(id.clone()),
                    subject: Some(row.subject.clone()),
                    application: Some(row.application),
                    tenant: Some(row.tenant),
                    membership_epoch: Some(epoch),
                    ..EventRefs::default()
                },
                "leave-cancelled",
                DependencyFence::EXHAUSTIVE,
            )?;
            for (source, state) in d.bindings {
                if (state != BindingState::Active && !d.waited.contains(&source))
                    || !eligible.contains(&source)
                    || self
                        .persons
                        .get(&row.subject)
                        .is_none_or(|p| !p.admits_relation())
                    || access.bindings.contains(&source)
                    || access.claimed.contains(&id)
                {
                    continue;
                }
                let Some(binding) = self
                    .bindings
                    .get(&source)
                    .filter(|b| b.state == BindingState::Revoked)
                    .cloned()
                else {
                    continue;
                };
                let key = binding.key.canonical();
                if self.closed_by_return(&row.subject, &binding.key)
                    || self.key_reservations.contains_key(&key)
                    || self
                        .indexes
                        .bindings_with_key(&key)
                        .any(|other| binding_ordinal(other) > binding_ordinal(&source))
                {
                    continue;
                }
                let name = crate::account_return::is_account_name(&binding);
                // A link holds it back. Where only another person's did, whom a merge brought here,
                // the split gives it back; their own holds it for good.
                let left_out = !name
                    && self.memberships.get(&id).is_some_and(|held| {
                        self.product_sign_in_ended(&held.subject, &held.application)
                    });
                let quarantined = if name {
                    names_quarantined
                } else {
                    sign_ins_quarantined || left_out
                };
                // Revocation is terminal. A new binding retains the source so any
                // subsequent repair that ends the original also ends this one.
                let restored = self.attach_binding(
                    cap,
                    &id,
                    binding.key,
                    binding.sign_in_route,
                    binding.proof_class,
                    BindingCause::LeaveCancelled,
                    if quarantined {
                        BindingState::Quarantined
                    } else {
                        BindingState::Active
                    },
                )?;
                moved
                    .entry(row.subject.clone())
                    .or_default()
                    .insert(source.clone(), restored.clone());
                if let Some(new) = self.bindings.get_mut(&restored) {
                    new.added_through = Some(source);
                    new.left_out_by_link = left_out && !sign_ins_quarantined;
                }
                let person = self.person_mut(&row.subject)?;
                if quarantined && name && !person.compromise_recorders.is_empty() {
                    // The compromise would have quarantined it, had there been no leave.
                    person.compromise_held_names.insert(restored);
                }
            }
            if !d.ended_passkeys.is_empty() {
                self.restore_departure_passkeys(
                    d.started_at,
                    d.ended_passkeys,
                    access,
                    excluding,
                    now,
                );
            }
            if let Some(approved) = approved {
                self.refreeze_approved(&row.subject, &id, &approved, row.membership_epoch);
            }
        }
        // Only now: a leave may give back passkeys whose removal another one's sign-in asked for.
        for (subject, moved) in &moved {
            self.move_removal_acts(subject, moved);
        }
        Ok(reopened)
    }

    /// The open return of `subject` approved `id` when its leave was still open. Where nobody
    /// decided about it between the approval and `before`, its epoch then, it still comes back.
    fn refreeze_approved(
        &mut self,
        subject: &SubjectId,
        id: &MembershipId,
        approved: &crate::account_return::ApprovedMembership,
        before: u64,
    ) {
        let Some(membership_epoch) = self.memberships.get(id).map(|row| row.membership_epoch)
        else {
            return;
        };
        if let Some(crate::recovery::RecoveryAttempt {
            basis: crate::recovery::RecoveryBasis::Return(open),
            ..
        }) = self.recovery_attempts.get_mut(subject)
            && let Some(frozen) = open.memberships.get_mut(id)
            && approved.membership_epoch == before
        {
            frozen.membership_epoch = membership_epoch;
            frozen
                .lifted
                .remove(&crate::account_return::ReturnHold::Leaving);
        }
    }

    /// End the sign-ins, claims, recovery codes, passkeys and invitations in `access`.
    /// Sessions, with their pending confirmations, and owner grants are anchored to the epochs
    /// this advances, so they end with them.
    fn end_split_access(
        &mut self,
        cap: &RoleCapability,
        access: &SplitAccess,
        excluding: Option<&ResolutionCaseId>,
        now: u64,
    ) -> Result<(), IdentityError> {
        for id in &access.bindings {
            let Some(binding) = self.bindings.get(id) else {
                continue;
            };
            // A claimed membership stays suspended with the person it was claimed for: no
            // sign-in opens it, and it cannot be claimed a second time. Its logins are freed,
            // so their owner can prove them again elsewhere. The application's own account name
            // stays reserved and keeps naming this membership.
            let transition = if access.claimed.contains(&binding.membership_id)
                && matches!(binding.key, BindingKey::ApplicationAccount(_))
            {
                BindingTransition::Quarantine
            } else {
                BindingTransition::Revoke
            };
            if next_binding_state(binding.state, transition).is_some() {
                self.settle_binding(cap, id, transition, "split-ended-binding")?;
            } else if binding.fenced_by == Some(BindingFence::Departure) {
                self.end_departure_sign_in(cap, id, BindingFence::Split)?;
            }
        }
        for id in &access.claimed {
            self.hold_for_split(id);
            if self.memberships.get(id).is_some_and(|membership| {
                next_membership_state(membership.state, MembershipTransition::Suspend).is_some()
            }) {
                self.transition_membership(
                    cap,
                    id,
                    MembershipTransition::Suspend,
                    "split-ended-claim",
                )?;
            }
        }
        let codes: Vec<(MembershipId, SubjectId)> = self
            .recovery_codes
            .sorted_iter()
            .filter_map(|(id, set)| {
                let subject = &self.memberships.get(id)?.subject;
                access
                    .ends_codes(set)
                    .then(|| (id.clone(), subject.clone()))
            })
            .collect();
        for (membership, subject) in codes {
            self.remove_recovery_codes(&membership);
            self.append(
                cap,
                IdentityEventKind::RecoveryCodesRevoked,
                EventRefs {
                    subject: Some(subject),
                    membership: Some(membership),
                    ..EventRefs::default()
                },
                "split-ended-codes",
                DependencyFence::NONE,
            )?;
        }
        self.end_split_passkeys(access, excluding, now);
        self.withdraw_invitations(cap, &access.invited, "split-withdrew-invitation")
    }

    /// Whether `key` carries any sign-in reference that `access` ends.
    fn passkey_touches_access(key: &crate::passkey::PasskeyRecord, access: &SplitAccess) -> bool {
        access.contains(Some(&key.added_through))
            || key
                .removal_acts
                .keys()
                .any(|binding| access.contains(Some(binding)))
    }

    /// Re-evaluate a passkey's removal state after stripping acts from `access`.
    /// When `leave_time` is `Some(lt)`, this key is being brought back from a cancelled departure
    /// that began at `lt`; when `None`, this key is settled in place.
    fn settle_passkey_removals(
        key: &mut crate::passkey::PasskeyRecord,
        access: &SplitAccess,
        now: u64,
        leave_time: Option<u64>,
    ) {
        use crate::passkey::{
            PASSKEY_REMOVAL_WAIT_SECONDS, PasskeyRemoval, PasskeyRemovalActKind, PasskeySplitNotice,
        };
        let before = key.removal;
        let was_held_back = key.removal_held_back;
        let acts_before = key.removal_acts.len();
        key.removal_acts
            .retain(|binding, _| !access.contains(Some(binding)));
        let removed_any_act = key.removal_acts.len() != acts_before;
        let last_remaining = key.latest_removal_act().map(|(_, act)| act);

        if let Some(lt) = leave_time {
            match last_remaining {
                None
                | Some(crate::passkey::PasskeyRemovalAct {
                    kind: PasskeyRemovalActKind::Cancel,
                    ..
                }) => {
                    key.removal = None;
                    key.removal_held_back = false;
                    key.split_notice = Some(PasskeySplitNotice::Restored);
                }
                Some(rem_act) => {
                    key.removal_held_back = false;
                    if let Some(r) = before
                        && lt >= r.effective_at
                    {
                        if rem_act.order >= r.started_order
                            && lt >= rem_act.at.saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS)
                        {
                            // Remaining requester's own 72 hours elapsed before the leave began:
                            // keep expired so trimming drops it unless another standing merge can
                            // still bring it back.
                            key.removal = Some(r);
                        } else {
                            // Expired before the leave only because of ended sign-ins while a
                            // remaining request exists: works again only for 72 hours from cancellation.
                            key.removal = Some(PasskeyRemoval {
                                requested_at: rem_act.at,
                                effective_at: now
                                    .saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS)
                                    .max(rem_act.at),
                                started_order: rem_act.order,
                            });
                            key.split_notice = Some(PasskeySplitNotice::RemovalReinstated);
                        }
                    } else {
                        // Either the removal was waiting/held-back when the leave began, or an
                        // ended sign-in had cancelled it: wait a full 72 hours from cancellation.
                        let (requested_at, started_order) = match before {
                            Some(r) if rem_act.order >= r.started_order => {
                                (r.requested_at, r.started_order)
                            }
                            _ => (rem_act.at, rem_act.order),
                        };
                        key.removal = Some(PasskeyRemoval {
                            requested_at,
                            effective_at: now
                                .saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS)
                                .max(requested_at),
                            started_order,
                        });
                        key.split_notice = Some(PasskeySplitNotice::RemovalReinstated);
                    }
                }
            }
            return;
        }

        if !removed_any_act {
            return;
        }
        match last_remaining {
            None
            | Some(crate::passkey::PasskeyRemovalAct {
                kind: PasskeyRemovalActKind::Cancel,
                ..
            }) => {
                key.removal = None;
                key.removal_held_back = false;
                if before.is_some_and(|r| now >= r.effective_at) {
                    key.split_notice = Some(PasskeySplitNotice::Restored);
                } else if before.is_some() || was_held_back {
                    key.split_notice = Some(PasskeySplitNotice::RemovalDropped);
                }
            }
            Some(rem_act) => {
                if was_held_back {
                    // Remains held back until `settle_held_back` decides whether another usable
                    // key now exists to let it run for 72 hours.
                    return;
                }
                if let Some(r) = before
                    && rem_act.order >= r.started_order
                {
                    if now < r.effective_at {
                        // Waited without a break because of the remaining acts: keep its time.
                    } else if now >= rem_act.at.saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS) {
                        // Remaining requester's own 72 hours already completed without a break.
                    } else {
                        // Expired only because an ended sign-in requested earlier: works again
                        // only for 72 hours from the split.
                        key.removal = Some(PasskeyRemoval {
                            requested_at: rem_act.at,
                            effective_at: now
                                .saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS)
                                .max(rem_act.at),
                            started_order: rem_act.order,
                        });
                        key.split_notice = Some(PasskeySplitNotice::RemovalReinstated);
                    }
                } else {
                    // Removal comes back into force (ended access had cancelled or broken it):
                    // wait a full 72 hours from the split.
                    key.removal = Some(PasskeyRemoval {
                        requested_at: rem_act.at,
                        effective_at: now
                            .saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS)
                            .max(rem_act.at),
                        started_order: rem_act.order,
                    });
                    key.split_notice = Some(PasskeySplitNotice::RemovalReinstated);
                }
            }
        }
    }

    /// Apply a split to one passkey set (either live in `self.passkeys` or restored from an open
    /// departure with `leave_time = Some(lt)`). Returns `true` if the set stays stored.
    fn settle_passkey_set_for_split(
        &self,
        owner: &SubjectId,
        set: &mut crate::passkey::PasskeySet,
        access: &SplitAccess,
        excluding: Option<&ResolutionCaseId>,
        now: u64,
        leave_time: Option<u64>,
    ) -> bool {
        let ended = |key: &crate::passkey::PasskeyRecord| access.contains(Some(&key.added_through));
        let live_ref = leave_time.unwrap_or(now);
        let ends_replacement = set
            .passkeys
            .values()
            .any(|key| key.replaces_after_recovery && key.is_live(live_ref) && ended(key));
        set.passkeys.retain(|_, key| {
            !ended(key)
                && (leave_time.is_none()
                    || self.indexes.passkey_holder(&key.credential_id).is_none())
        });
        for key in set.passkeys.values_mut() {
            Self::settle_passkey_removals(key, access, now, leave_time);
        }
        let standing_merges = self.standing_merge_ended_bindings_for_subject(owner, excluding);
        Self::trim_kept_expired_passkeys(set, now, &standing_merges);
        if set.has_live(now) {
            set.replacement_due = false;
            Self::settle_held_back(set, &standing_merges, now, now, true);
            return true;
        }
        if ends_replacement {
            set.replacement_due = true;
        }
        set.replacement_due || !set.passkeys.is_empty()
    }

    /// Bring back only the passkeys that a cancelled departure itself ended, keeping ended any
    /// key added through `access` or independently removed before the departure began, and giving
    /// removals that were still waiting when the departure began a fresh 72 hours from `now`.
    fn restore_departure_passkeys(
        &mut self,
        started_at: Option<u64>,
        ended_passkeys: BTreeMap<SubjectId, crate::passkey::PasskeySet>,
        access: &SplitAccess,
        excluding: Option<&ResolutionCaseId>,
        now: u64,
    ) {
        let leave_time = started_at.unwrap_or(now);
        for (owner, mut set) in ended_passkeys {
            if self.passkeys.contains_key(&owner) {
                continue;
            }
            if set.passkeys.is_empty() {
                if set.replacement_due {
                    self.passkeys.insert(owner, set);
                }
                continue;
            }
            if self.settle_passkey_set_for_split(
                &owner,
                &mut set,
                access,
                excluding,
                now,
                Some(leave_time),
            ) {
                self.indexes.record_passkeys(&owner, &set);
                self.passkeys.insert(owner, set);
            }
        }
    }

    /// End the passkeys added through a sign-in in `access`, whoever's they are, strip acts from
    /// `access` and recompute each key's removal state. Also scrubs any open departure's saved
    /// passkeys so a later leave cancellation never revives ended access or forgets a due
    /// replacement.
    fn end_split_passkeys(
        &mut self,
        access: &SplitAccess,
        excluding: Option<&ResolutionCaseId>,
        now: u64,
    ) {
        let people: Vec<SubjectId> = self
            .passkeys
            .sorted_iter()
            .filter(|(_, set)| {
                set.passkeys
                    .values()
                    .any(|key| Self::passkey_touches_access(key, access))
            })
            .map(|(subject, _)| subject.clone())
            .collect();
        for subject in people {
            let Some(mut set) = self.passkeys.remove(&subject) else {
                continue;
            };
            self.indexes.forget_passkeys(&set);
            if self.settle_passkey_set_for_split(&subject, &mut set, access, excluding, now, None) {
                self.indexes.record_passkeys(&subject, &set);
                self.passkeys.insert(subject, set);
            }
        }
        // Scrub any open departure's saved passkeys whose bindings `access` ends, so a later
        // split cancelling that departure cannot revive them and restore invariants stay true.
        let ended = |key: &crate::passkey::PasskeyRecord| access.contains(Some(&key.added_through));
        let leaving: Vec<MembershipId> = self
            .memberships
            .sorted_iter()
            .filter(|(_, row)| {
                row.state == MembershipState::Leaving
                    && row.departure.as_ref().is_some_and(|d| {
                        d.ended_passkeys.values().any(|set| {
                            set.passkeys
                                .values()
                                .any(|key| Self::passkey_touches_access(key, access))
                        })
                    })
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in leaving {
            let (leave_time, owners_to_scrub): (u64, Vec<SubjectId>) = {
                let Some(departure) = self
                    .memberships
                    .get(&id)
                    .and_then(|row| row.departure.as_ref())
                else {
                    continue;
                };
                let owners = departure
                    .ended_passkeys
                    .iter()
                    .filter(|(_, set)| {
                        set.passkeys
                            .values()
                            .any(|key| Self::passkey_touches_access(key, access))
                    })
                    .map(|(owner, _)| owner.clone())
                    .collect();
                (departure.started_at.unwrap_or(now), owners)
            };
            let standing_by_owner: BTreeMap<SubjectId, Vec<StandingMergeGroup>> = owners_to_scrub
                .iter()
                .map(|owner| {
                    (
                        owner.clone(),
                        self.standing_merge_ended_bindings_for_subject(owner, excluding),
                    )
                })
                .collect();
            let Some(departure) = self
                .memberships
                .get_mut(&id)
                .and_then(|row| row.departure.as_mut())
            else {
                continue;
            };
            let mut drop_owners = Vec::new();
            for owner in &owners_to_scrub {
                let Some(set) = departure.ended_passkeys.get_mut(owner) else {
                    continue;
                };
                let standing_merges = &standing_by_owner[owner];
                let ends_replacement = set.passkeys.values().any(|key| {
                    key.replaces_after_recovery && key.is_live(leave_time) && ended(key)
                });
                set.passkeys.retain(|_, key| !ended(key));
                for key in set.passkeys.values_mut() {
                    Self::settle_passkey_removals(key, access, now, None);
                }
                Self::trim_kept_expired_passkeys(set, leave_time, standing_merges);
                if set.has_live(leave_time) {
                    set.replacement_due = false;
                    Self::settle_held_back(set, standing_merges, now, leave_time, true);
                } else if ends_replacement {
                    set.replacement_due = true;
                }
                if set.passkeys.is_empty() && !set.replacement_due {
                    drop_owners.push(owner.clone());
                }
            }
            for owner in drop_owners {
                departure.ended_passkeys.remove(&owner);
            }
        }
    }

    /// A sign-in the leave of its membership revoked could still finish that departure. Where
    /// `fence` ends the sign-in, it no longer can; the departure itself stands.
    pub(super) fn end_departure_sign_in(
        &mut self,
        cap: &RoleCapability,
        id: &BindingId,
        fence: BindingFence,
    ) -> Result<(), IdentityError> {
        let Some(membership) = self
            .bindings
            .get(id)
            .and_then(|binding| self.memberships.get(&binding.membership_id))
            .filter(|membership| membership.state == MembershipState::Leaving)
            .cloned()
        else {
            return Ok(());
        };
        let binding_epoch = checked_advance(membership.binding_epoch, "binding-epoch")?;
        if let Some(record) = self.memberships.get_mut(&membership.membership_id) {
            record.binding_epoch = binding_epoch;
        }
        if let Some(record) = self.bindings.get_mut(id) {
            record.fenced_by = Some(fence);
            record.binding_epoch = binding_epoch;
        }
        self.append(
            cap,
            IdentityEventKind::MembershipBindingEpochFenced {
                state: membership.state.as_token().to_owned(),
            },
            EventRefs {
                subject: Some(membership.subject),
                application: Some(membership.application),
                tenant: Some(membership.tenant),
                membership: Some(membership.membership_id),
                membership_epoch: Some(membership.membership_epoch),
                binding: Some(id.clone()),
                binding_epoch: Some(binding_epoch),
                ..EventRefs::default()
            },
            fence.reason_class(),
            DependencyFence::BINDING_ONLY,
        )
    }

    /// TEST SUPPORT ONLY — the register as a build from before sources were recorded left it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn test_forget_added_through(&mut self) {
        let bindings: Vec<_> = self
            .bindings
            .sorted_iter()
            .map(|(id, _)| id.clone())
            .collect();
        for id in bindings {
            if let Some(record) = self.bindings.get_mut(&id) {
                record.added_through = None;
            }
        }
        let memberships: Vec<_> = self
            .memberships
            .sorted_iter()
            .map(|(id, _)| id.clone())
            .collect();
        for id in memberships {
            if let Some(record) = self.memberships.get_mut(&id) {
                record.claimed_through = None;
                record.claimed_after = None;
            }
        }
        let codes: Vec<_> = self
            .recovery_codes
            .sorted_iter()
            .map(|(id, _)| id.clone())
            .collect();
        for id in codes {
            if let Some(record) = self.recovery_codes.get_mut(&id) {
                record.added_through = None;
            }
        }
        let attempts: Vec<_> = self
            .recovery_attempts
            .sorted_iter()
            .map(|(id, _)| id.clone())
            .collect();
        for id in attempts {
            if let Some(record) = self.recovery_attempts.get_mut(&id) {
                if let crate::recovery::RecoveryBasis::Code { added_through, .. } =
                    &mut record.basis
                {
                    *added_through = None;
                }
                record.contested_through = None;
            }
        }
        let merges: Vec<_> = self
            .merges
            .sorted_iter()
            .map(|(case, _)| case.clone())
            .collect();
        for case in merges {
            if let Some(record) = self.merges.get_mut(&case) {
                record.bindings_since = None;
            }
        }
    }

    /// TEST SUPPORT ONLY — a listed split as a build without [`Self::split_access`] ended it:
    /// the sign-ins the merge moved, and nothing added through them.
    #[cfg(any(test, feature = "test-support"))]
    pub fn test_end_moved_sign_ins_only(
        &mut self,
        cap: &RoleCapability,
        case: &ResolutionCaseId,
    ) -> Result<(), IdentityError> {
        let moved: Vec<_> = self
            .merges
            .get(case)
            .into_iter()
            .flat_map(MergeRecord::rebound_bindings)
            .cloned()
            .collect();
        for binding in moved {
            self.settle_binding(
                cap,
                &binding,
                BindingTransition::Revoke,
                "listed-split-revoked-binding",
            )?;
        }
        if let Some(record) = self.merges.get_mut(case) {
            record.rebound_access_ended = true;
        }
        Ok(())
    }

    /// End the access a listed split ended, as [`Self::split_merge_at`] does, without assigning
    /// any relation.
    /// The adjudicators must still repeat the split under dual control.
    pub fn end_listed_split_access(
        &mut self,
        cap: &RoleCapability,
        case: &ResolutionCaseId,
        now: u64,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) -> Result<(), IdentityError> {
        self.settle_listed_split(cap, case, now, merged_at, &ListedLeaves::default())
    }

    /// As [`Self::end_listed_split_access`], with what the list says about leaves.
    pub fn settle_listed_split(
        &mut self,
        cap: &RoleCapability,
        case: &ResolutionCaseId,
        now: u64,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
        listed: &ListedLeaves,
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
                if merge.split_repaired_by.is_some() {
                    return Ok(());
                }
                if merge.added_access_ended {
                    if listed.cancelled.is_empty() {
                        return Ok(());
                    }
                    // A later decision can name a leave made after this copy
                    // ended access. Apply just those additions to the list.
                    let access = working.split_access(&merge, merged_at);
                    working.cancel_leaves(cap, &merge, &access, listed, now)?;
                    return Ok(());
                }
                let access = working.split_access(&merge, merged_at);
                working.end_split_recoveries(cap, &access)?;
                working.cancel_leaves(cap, &merge, &access, listed, now)?;
                for binding in merge.rebound_bindings() {
                    if working
                        .bindings
                        .get(binding)
                        .is_some_and(|record| !record.state.is_terminal())
                    {
                        working.settle_binding(
                            cap,
                            binding,
                            BindingTransition::Revoke,
                            "listed-split-revoked-binding",
                        )?;
                    }
                }
                working.end_split_access(cap, &access, Some(case), now)?;
                // From here on the merge counts as undone for the applications' sign-ins.
                working.mark_carried(&merge, None);
                if let Some(record) = working.merges.get_mut(case) {
                    record.rebound_access_ended = true;
                    record.added_access_ended = true;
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

    fn restore_person_for_split(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        case: &ResolutionCaseId,
    ) -> Result<(), IdentityError> {
        let person = self.person_mut(subject)?;
        if person.separated_by_split.as_ref() == Some(case) {
            return Ok(());
        }
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        self.require_sequence_headroom(1)?;
        let person = self.person_mut(subject)?;
        let before = person.disposition.as_token();
        person.disposition = PersonDisposition::Canonical;
        // A restored human needs a fresh controller and recovery grant: nothing about control
        // is inherited from the merged record.
        if person.control != ControlState::Compromised {
            person.control = ControlState::Uncontrolled;
        }
        person.separated_by_split = Some(case.clone());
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
            case: Some(&case("case-dual-1")),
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
                case: Some(case("case-dual-1")),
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

    /// A merge joins two people who both stand for themselves. For anybody else it is refused
    /// without a trace, and the adjudicators read who stands for them now.
    #[test]
    fn a_merge_names_nobody_who_no_longer_stands_for_themselves() {
        let mut register = register();
        for (name, user) in [
            ("alice", "user-1"),
            ("bob", "user-2"),
            ("carol", "user-3"),
            ("dave", "user-4"),
            ("eve", "user-5"),
        ] {
            settled_person(&mut register, name, APP_A, user);
        }
        let refused = |register: &mut RegisterHarness, continuing: &str, duplicate: &str| {
            let name = format!("case-{duplicate}-into-{continuing}");
            // Whoever left may keep no case. The merge is refused for the person, not the case.
            let _ = register.open_resolution_case(
                &adjudicator(),
                &subject(duplicate),
                case(&name),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            );
            let before = (**register).clone();
            let error = register
                .merge_persons(
                    &adjudicator(),
                    MergeAuthorization {
                        case: case(&name),
                        continuing: subject(continuing),
                        duplicate: subject(duplicate),
                        rebind: BTreeSet::new(),
                    },
                )
                .unwrap_err();
            assert_whole_state_eq(register, &before);
            error.to_string()
        };

        merge_into(&mut register, "case-1", "carol", "bob", BTreeSet::new());
        let now_carol = "subject bob is superseded; carol stands for them now";
        assert_eq!(refused(&mut register, "bob", "alice"), now_carol);
        assert_eq!(refused(&mut register, "alice", "bob"), now_carol);
        assert_eq!(refused(&mut register, "carol", "bob"), now_carol);

        // It names the last one of a chain, whom a merge may name.
        merge_into(&mut register, "case-2", "dave", "carol", BTreeSet::new());
        assert_eq!(
            refused(&mut register, "bob", "alice"),
            "subject bob is superseded; dave stands for them now"
        );
        let standing = (*register).clone();
        for gone in [PersonDisposition::Retired, PersonDisposition::Refused] {
            let token = gone.as_token();
            let dave = register.register.persons.get_mut(&subject("dave"));
            dave.unwrap().disposition = gone;
            assert_eq!(
                refused(&mut register, "dave", "alice"),
                format!("subject dave is {token}; nobody stands for them now")
            );
            assert_eq!(
                refused(&mut register, "bob", "alice"),
                "subject bob is superseded; nobody stands for them now"
            );
            register.register = standing.clone();
        }
        merge_into(&mut register, "case-3", "dave", "eve", BTreeSet::new());
    }

    /// Alias was merged into alice with a sign-in. A compromise recorded for alias would stop
    /// nothing and block the split, so it is refused; recorded for alice it stops that sign-in.
    #[test]
    fn a_compromise_is_recorded_for_whoever_stands_for_somebody_merged_away() {
        let mut register = register();
        let (own, other) = two_people(&mut register);
        let split = merge_by_mistake(&mut register, &own, other, true);
        let session = |register: &RegisterHarness| {
            let login = fresh_login(register, APP_A, "sub-other");
            register.login_session_capability(login, tokens::NOW)
        };
        assert_eq!(session(&register).unwrap().subject(), &subject("alice"));
        let before = (*register).clone();
        let refused = register
            .record_compromise(&adjudicator(), &subject("alias"), "account-takeover")
            .unwrap_err();
        assert_eq!(
            refused.to_string(),
            "subject alias is superseded; alice stands for them now"
        );
        assert_whole_state_eq(&register, &before);

        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        assert!(session(&register).is_err());

        register.register = before;
        register.split_merge(&adjudicator(), split).unwrap();
        register
            .record_compromise(&adjudicator(), &subject("alias"), "account-takeover")
            .unwrap();
    }

    /// A split that leaves open whose the accounts are does not make carol stand for herself
    /// again. Dave does not stand for her any more either, nor for bob, whom she took in before.
    #[test]
    fn after_an_unclear_split_a_refusal_does_not_name_the_other_person() {
        let mut register = register();
        for (name, user) in [("bob", "user-1"), ("carol", "user-2"), ("dave", "user-3")] {
            settled_person(&mut register, name, APP_A, user);
        }
        let split = |register: &mut RegisterHarness, merge: &str| {
            let origins = &register.merges.get(&case(merge)).unwrap().memberships;
            let assignments = origins
                .iter()
                .map(|row| (row.origin_membership.clone(), SplitAssignment::Ambiguous))
                .collect();
            let split = SplitAuthorization {
                case: case(&format!("{merge}-split")),
                merge_case: case(merge),
                assignments,
            };
            register.split_merge(&adjudicator(), split).unwrap();
        };
        let says = |register: &RegisterHarness, who: &str| {
            let refused = register.require_standing(&subject(who)).unwrap_err();
            refused.to_string()
        };
        merge_into(&mut register, "case-1", "carol", "bob", BTreeSet::new());
        merge_into(&mut register, "case-2", "dave", "carol", BTreeSet::new());
        split(&mut register, "case-2");
        assert_eq!(
            says(&register, "bob"),
            "subject bob is superseded; carol stands for them now"
        );
        let nobody = |who: &str| format!("subject {who} is superseded; nobody stands for them now");
        assert_eq!(says(&register, "carol"), nobody("carol"));
        split(&mut register, "case-1");
        assert_eq!(says(&register, "bob"), nobody("bob"));
    }

    /// A copy from before a split has the merge, and the start ends what the split ended. Until
    /// the split is repeated, nobody is told that the other person stands for the one it freed.
    #[test]
    fn a_refused_merge_names_the_listed_split_that_must_be_repeated_first() {
        let mut register = register();
        for (name, user) in [
            ("alice", "user-1"),
            ("bob", "user-2"),
            ("carol", "user-3"),
            ("dave", "user-4"),
        ] {
            settled_person(&mut register, name, APP_A, user);
        }
        merge_into(&mut register, "case-1", "carol", "bob", BTreeSet::new());
        merge_into(&mut register, "case-2", "dave", "carol", BTreeSet::new());
        let says = |register: &RegisterHarness, who: &str| {
            let refused = register.require_standing(&subject(who)).unwrap_err();
            refused.to_string()
        };
        let settle = |register: &mut RegisterHarness, name: &str| {
            register
                .settle_listed_split(
                    &policy(),
                    &case(name),
                    tokens::NOW,
                    &BTreeMap::new(),
                    &ListedLeaves::default(),
                )
                .unwrap();
        };
        assert_eq!(
            says(&register, "bob"),
            "subject bob is superseded; dave stands for them now"
        );
        settle(&mut register, "case-2");
        for who in ["bob", "carol"] {
            assert_eq!(
                says(&register, who),
                format!(
                    "subject {who} is superseded; the split of merge case-2 must be repeated first"
                )
            );
        }
        settle(&mut register, "case-1");
        assert_eq!(
            says(&register, "bob"),
            "subject bob is superseded; the split of merge case-1 must be repeated first"
        );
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

    /// Alice and alias each sign in through APP_A. Returns their memberships.
    fn two_people(h: &mut RegisterHarness) -> (MembershipId, MembershipId) {
        (
            login_settled_alice(h),
            login_settled(h, "alias", "sub-other"),
        )
    }

    fn merge_into(
        h: &mut RegisterHarness,
        name: &str,
        continuing: &str,
        duplicate: &str,
        rebind: BTreeSet<BindingId>,
    ) -> MergeRecord {
        h.open_resolution_case(
            &adjudicator(),
            &subject(duplicate),
            case(name),
            DuplicateRiskDecision::SuspectedDuplicate,
            "identity-resolution-case-opened",
        )
        .unwrap();
        h.merge_persons(
            &adjudicator(),
            MergeAuthorization {
                case: case(name),
                continuing: subject(continuing),
                duplicate: subject(duplicate),
                rebind,
            },
        )
        .unwrap()
    }

    /// Merge alias into alice, with its sign-in moved or not. Returns the repairing split.
    fn merge_by_mistake(
        h: &mut RegisterHarness,
        own: &MembershipId,
        other: MembershipId,
        moved: bool,
    ) -> SplitAuthorization {
        let rebind = moved
            .then(|| alice_binding(h, &other))
            .into_iter()
            .collect();
        merge_into(h, "case-merge", "alice", "alias", rebind);
        SplitAuthorization {
            case: case("case-split"),
            merge_case: case("case-merge"),
            assignments: BTreeMap::from([
                (
                    own.clone(),
                    SplitAssignment::RemainsWith {
                        subject: subject("alice"),
                    },
                ),
                (
                    other,
                    SplitAssignment::AssignTo {
                        subject: subject("alias"),
                    },
                ),
            ]),
        }
    }

    /// Alias is merged into alice by mistake with its sign-in moved. Returns alice's
    /// membership and the split that repairs the merge.
    fn mistaken_merge(h: &mut RegisterHarness) -> (MembershipId, SplitAuthorization) {
        let (own, other) = two_people(h);
        let split = merge_by_mistake(h, &own, other, true);
        (own, split)
    }

    fn session(register: &IdentityRegister, sub: &str) -> SubjectCapability {
        register
            .login_session_capability(fresh_login(register, APP_A, sub), tokens::NOW)
            .unwrap()
    }

    fn stepped(register: &IdentityRegister, sub: &str, action: StepUpAction) -> SubjectCapability {
        register
            .step_up(
                session(register, sub),
                fresh_login(register, APP_A, sub),
                action,
                STEP_UP_STARTED,
                tokens::NOW,
            )
            .unwrap()
    }

    /// Whoever signs in with `from` links `to` to alice's account.
    fn link(register: &mut IdentityRegister, from: &str, to: &str) -> BindingId {
        link_to(register, "alice", from, to)
    }

    fn link_to(register: &mut IdentityRegister, who: &str, from: &str, to: &str) -> BindingId {
        let cap = stepped(register, from, StepUpAction::Link);
        let login = fresh_login(register, APP_A, to);
        register
            .link_binding_from_login(&cap, &subject(who), login, tokens::NOW)
            .unwrap()
    }

    fn enrol(register: &mut IdentityRegister, sub: &str, seed: u8) -> Vec<String> {
        let cap = stepped(register, sub, StepUpAction::RecoveryCodes);
        let material = codes(seed);
        register
            .enroll_recovery_codes(&cap, &material, tokens::NOW)
            .unwrap();
        material.expose_once()
    }

    /// Split a register loaded back from its rows, and load the result back again.
    fn split_across_restarts(
        register: &IdentityRegister,
        split: &SplitAuthorization,
    ) -> IdentityRegister {
        split_knowing(register, split, None)
    }

    /// [`split_across_restarts`] where the time of the merge is known.
    fn split_knowing(
        register: &IdentityRegister,
        split: &SplitAuthorization,
        merged_at: Option<u64>,
    ) -> IdentityRegister {
        let merged_at = merged_at
            .map(|merged_at| (split.merge_case.clone(), merged_at))
            .into_iter()
            .collect();
        let mut restarted = rows_roundtrip(register);
        restarted
            .split_merge_at(&adjudicator(), split.clone(), tokens::NOW, None, &merged_at)
            .unwrap();
        rows_roundtrip(&restarted)
    }

    /// Invite somebody to `membership`, redeemed with `sub`'s login.
    fn invited(
        h: &mut RegisterHarness,
        membership: &MembershipId,
        app: &str,
        sub: &str,
    ) -> BindingId {
        let_in_by_invitation(h, membership, app, sub)
    }

    fn unbound(register: &IdentityRegister, app: &str, sub: &str) -> bool {
        !register.provider_principal_bound(&fresh_login(register, app, sub))
    }

    fn state(register: &IdentityRegister, binding: &BindingId) -> BindingState {
        register.binding(binding).unwrap().state
    }

    #[test]
    fn a_split_ends_sign_ins_linked_through_a_moved_one() {
        let mut h = register();
        let (_, split) = mistaken_merge(&mut h);
        let first = link(&mut h, "sub-other", "sub-first");
        let second = link(&mut h, "sub-first", "sub-second");
        let own = link(&mut h, "sub-alice", "sub-alice-second");
        let anchor = h.session_anchor(&session(&h, "sub-second")).unwrap();
        // An unlinked sign-in in the middle does not hide what was linked through it.
        let mut gap = rows_roundtrip(&h);
        let cap = stepped(&gap, "sub-second", StepUpAction::Unlink);
        gap.unlink_binding(&cap, &first).unwrap();

        for register in [rows_roundtrip(&h), gap] {
            let after = split_across_restarts(&register, &split);
            assert_eq!(state(&after, &first), BindingState::Revoked);
            assert_eq!(state(&after, &second), BindingState::Revoked);
            assert!(after.capability_from_anchor(&anchor).is_err());
            assert!(
                after
                    .login_session_capability(fresh_login(&after, APP_A, "sub-second"), tokens::NOW)
                    .is_err()
            );
            // What alice linked herself still signs her in.
            assert_eq!(state(&after, &own), BindingState::Active);
            assert_eq!(
                session(&after, "sub-alice-second").class(),
                SubjectSessionClass::Ordinary
            );
        }
    }

    #[test]
    fn a_split_follows_links_through_a_later_merge() {
        let mut h = register();
        let (own, split) = mistaken_merge(&mut h);
        let carol = login_settled(&mut h, "carol", "sub-carol");
        let first = link(&mut h, "sub-other", "sub-first");
        let rebind = BTreeSet::from([first, alice_binding(&h, &own)]);
        let later = merge_into(&mut h, "case-later", "carol", "alice", rebind);
        assert_eq!(session(&h, "sub-first").membership(), Some(&carol));
        let after = split_across_restarts(&h, &split);
        assert!(
            after
                .login_session_capability(fresh_login(&after, APP_A, "sub-first"), tokens::NOW)
                .is_err()
        );
        // Alice's own sign-in, moved by the later merge, is not touched by this split.
        assert_eq!(later.bindings.len(), 3);
        assert_eq!(session(&after, "sub-alice").membership(), Some(&carol));
    }

    #[test]
    fn a_split_ends_only_the_recovery_codes_enrolled_through_a_moved_sign_in() {
        let mut h = register();
        let (membership, split) = mistaken_merge(&mut h);
        link(&mut h, "sub-other", "sub-first");
        enrol(&mut h, "sub-first", 23);
        let after = split_across_restarts(&h, &split);
        assert!(!after.recovery_codes.contains_key(&membership));
        let own = enrol(&mut h, "sub-alice", 29);
        let mut after = split_across_restarts(&h, &split);
        after
            .begin_recovery_with_code(&own[0], tokens::NOW)
            .unwrap();
    }

    #[test]
    fn a_split_ends_a_recovery_begun_or_contested_through_a_moved_sign_in() {
        // Who enrolled the codes that began it, and who contested it.
        for (began, contested) in [
            ("sub-other", None),
            ("sub-other", Some("sub-other")),
            ("sub-other", Some("sub-alice")),
            ("sub-alice", Some("sub-other")),
        ] {
            let mut h = register();
            let (_, split) = mistaken_merge(&mut h);
            let shown = enrol(&mut h, began, 23);
            h.begin_recovery_with_code(&shown[0], tokens::NOW).unwrap();
            if let Some(contested) = contested {
                let cap = session(&h, contested);
                h.contest_recovery(&cap, tokens::NOW).unwrap();
            }
            let after = split_across_restarts(&h, &split);
            assert!(!after.recovery_attempts.contains_key(&subject("alice")));
            assert_eq!(
                session(&after, "sub-alice").class(),
                SubjectSessionClass::Ordinary
            );
        }
        // Alice's own pending recovery still holds the split.
        let mut h = register();
        let (_, split) = mistaken_merge(&mut h);
        let shown = enrol(&mut h, "sub-alice", 23);
        h.begin_recovery_with_code(&shown[0], tokens::NOW).unwrap();
        assert!(matches!(
            h.split_merge(&adjudicator(), split).unwrap_err(),
            IdentityError::ControlNotCurrent { .. }
        ));
    }

    #[test]
    fn a_compromise_recorded_during_a_recovery_holds_a_split_and_outlasts_a_listed_one() {
        let alice = subject("alice");
        let refused = |register: &IdentityRegister, split: &SplitAuthorization| {
            let mut tried = rows_roundtrip(register);
            assert!(matches!(
                tried
                    .split_merge(&adjudicator(), split.clone())
                    .unwrap_err(),
                IdentityError::ControlNotCurrent {
                    control: "compromised",
                    ..
                }
            ));
            assert_whole_state_eq(&tried, register);
        };
        let listed = |register: &IdentityRegister| {
            let mut ended = rows_roundtrip(register);
            ended
                .end_listed_split_access(
                    &policy(),
                    &case("case-merge"),
                    tokens::NOW,
                    &BTreeMap::new(),
                )
                .unwrap();
            let ended = rows_roundtrip(&ended);
            assert_eq!(
                ended.person(&alice).unwrap().control(),
                ControlState::Compromised
            );
            assert!(!ended.recovery_attempts.contains_key(&alice));
            ended
        };
        // Who enrolled the codes that began the recovery, and whether it answers a compromise.
        for (own, answers) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut h = register();
            let (_, split) = mistaken_merge(&mut h);
            let binding = |sub| session(&h, sub).binding().unwrap().clone();
            let (hers, moved) = (binding("sub-alice"), binding("sub-other"));
            let shown = enrol(&mut h, if own { "sub-alice" } else { "sub-other" }, 23);
            if answers {
                h.record_compromise(&adjudicator(), &alice, "account-takeover")
                    .unwrap();
            }
            h.begin_recovery_with_code(&shown[0], tokens::NOW).unwrap();
            let pending = rows_roundtrip(&h);
            if answers && !own {
                // Ending the recovery leaves the compromise it was to answer.
                refused(&pending, &split);
                listed(&pending);
            }
            h.record_compromise(&adjudicator(), &alice, "account-takeover")
                .unwrap();
            let held = rows_roundtrip(&h);
            assert!(!held.recovery_attempts.contains_key(&alice));
            refused(&held, &split);
            listed(&held);

            if !(answers && own) {
                continue;
            }
            // Alice's own recovery ends the compromise, and the split goes through.
            let quarantined = tokens::NOW + crate::recovery::RECOVERY_QUARANTINE_SECONDS;
            let mut recovered = pending;
            recovered
                .complete_recovery(&other_adjudicator(), &alice, quarantined)
                .unwrap();
            let after = split_across_restarts(&recovered, &split);
            assert!(after.person(&alice).unwrap().control().is_current());
            // Her sign-in waits, as before the split, for the adjudicators to restore it.
            assert_eq!(state(&after, &hers), BindingState::Quarantined);
            assert_eq!(state(&after, &moved), BindingState::Revoked);
        }
    }

    #[test]
    fn a_merge_whose_added_access_ended_before_its_own_is_refused() {
        let mut h = register();
        mistaken_merge(&mut h);
        h.end_listed_split_access(
            &policy(),
            &case("case-merge"),
            tokens::NOW,
            &BTreeMap::new(),
        )
        .unwrap();
        let mut snapshot = serde_json::to_value(&h.register).unwrap();
        IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        let merge = snapshot["merges"]["case-merge"].as_object_mut().unwrap();
        assert_eq!(
            merge.remove("rebound_access_ended"),
            Some(serde_json::Value::Bool(true))
        );
        let refused = IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap());
        assert!(
            refused
                .unwrap_err()
                .to_string()
                .contains("ended what was added through access it did not end")
        );
    }

    #[test]
    fn a_split_ends_invitations_issued_or_redeemed_since_the_merge() {
        let mut h = register();
        let (membership, split) = mistaken_merge(&mut h);
        let redeemed = invited(&mut h, &membership, APP_A, "sub-invited");
        outstanding_invitation(&mut h, &membership, 2);
        let after = split_across_restarts(&h, &split);
        assert_eq!(state(&after, &redeemed), BindingState::Revoked);
        assert!(!invited_to(&after, &membership));
        assert_eq!(
            session(&after, "sub-alice").class(),
            SubjectSessionClass::Ordinary
        );
        // The withdrawal is journalled, once, for its membership.
        let withdrawn: Vec<_> = after
            .events()
            .iter()
            .filter(|event| event.kind == IdentityEventKind::InvitationWithdrawn)
            .map(|event| event.membership.clone())
            .collect();
        assert_eq!(withdrawn, vec![Some(membership)]);
    }

    #[test]
    fn a_split_of_a_merge_that_moved_no_sign_in_ends_what_an_invitation_let_in() {
        for recorded in [true, false] {
            let mut h = register();
            let (own, other) = two_people(&mut h);
            let earlier = invited(&mut h, &own, APP_A, "sub-earlier");
            let split = merge_by_mistake(&mut h, &own, other, false);
            let redeemed = invited(&mut h, &own, APP_A, "sub-invited");
            let linked = link(&mut h, "sub-invited", "sub-first");
            enrol(&mut h, "sub-first", 23);
            let later = link(&mut h, "sub-alice", "sub-alice-second");
            let before = if recorded {
                rows_roundtrip(&h)
            } else {
                without_records(&h)
            };
            let after = split_across_restarts(&before, &split);
            assert_eq!(state(&after, &redeemed), BindingState::Revoked);
            assert_eq!(state(&after, &linked), BindingState::Revoked);
            assert!(!after.recovery_codes.contains_key(&own));
            assert_eq!(
                session(&after, "sub-alice").class(),
                SubjectSessionClass::Ordinary
            );
            // Without a record nothing tells that alice linked the one herself and redeemed the
            // other before the merge.
            for binding in [&later, &earlier] {
                assert_eq!(state(&after, binding) == BindingState::Active, recorded);
            }
        }
        // Nobody came in, so an old merge that moved no sign-in ends nothing.
        let mut h = register();
        let (own, other) = two_people(&mut h);
        let split = merge_by_mistake(&mut h, &own, other, false);
        let linked = link(&mut h, "sub-alice", "sub-alice-second");
        let after = split_across_restarts(&without_records(&h), &split);
        assert_eq!(state(&after, &linked), BindingState::Active);
    }

    #[test]
    fn a_split_ends_invited_sign_ins_on_every_membership_and_through_a_later_merge() {
        let mut h = register();
        let (own, other) = two_people(&mut h);
        with_route(&mut h, APP_B);
        let (elsewhere, _) = h.join_existing("alice", APP_B, "user-1b").unwrap();
        let split = merge_by_mistake(&mut h, &own, other, true);
        let on_other_app = invited(&mut h, &elsewhere, APP_B, "sub-invited");
        outstanding_invitation(&mut h, &elsewhere, 2);
        let after = split_across_restarts(&h, &split);
        assert_eq!(state(&after, &on_other_app), BindingState::Revoked);
        assert!(!invited_to(&after, &elsewhere));

        let carol = login_settled(&mut h, "carol", "sub-carol");
        let own_invitation = invited(&mut h, &carol, APP_A, "sub-carol-second");
        merge_into(&mut h, "case-later", "carol", "alice", BTreeSet::new());
        let on_carol = invited(&mut h, &carol, APP_A, "sub-invited");
        let linked = link_to(&mut h, "carol", "sub-invited", "sub-first");
        outstanding_invitation(&mut h, &carol, 5);
        let after = split_across_restarts(&h, &split);
        assert_eq!(state(&after, &on_carol), BindingState::Revoked);
        assert_eq!(state(&after, &linked), BindingState::Revoked);
        assert!(!invited_to(&after, &carol));
        // Carol's sign-ins from before the later merge stay.
        assert_eq!(state(&after, &own_invitation), BindingState::Active);
        assert_eq!(session(&after, "sub-carol").membership(), Some(&carol));
    }

    /// Whoever signs in with `sub` leaves alice's membership.
    fn leave(register: &mut IdentityRegister, sub: &str) {
        let cap = stepped(register, sub, StepUpAction::Leave);
        register
            .leave_application(&cap, &subject("alice"), &application(APP_A))
            .unwrap();
    }

    /// Sign in with `sub`, whose membership was left, and close the departure.
    fn finish_leaving(
        register: &mut IdentityRegister,
        sub: &str,
        membership: &MembershipId,
    ) -> Result<(), IdentityError> {
        let cap =
            register.login_session_capability(fresh_login(register, APP_A, sub), tokens::NOW)?;
        assert_eq!(cap.class(), SubjectSessionClass::Departure);
        let cap = register.step_up(
            cap,
            fresh_login(register, APP_A, sub),
            StepUpAction::Leave,
            STEP_UP_STARTED,
            tokens::NOW,
        )?;
        register.close_departure(&cap, membership)
    }

    #[test]
    fn membership_after_repair_keeps_prior_controls() {
        for listed in [true, false] {
            for before in [
                MembershipState::Active,
                MembershipState::Restricted,
                MembershipState::Provisional,
            ] {
                let mut h = register();
                let (own, split) = if before == MembershipState::Provisional {
                    with_route(&mut h, APP_A);
                    let login = fresh_login(&h, APP_A, "sub-alice");
                    let own = h
                        .create_or_bind_from_login(
                            login,
                            tokens::NOW,
                            CreationRoute::Oauth,
                            CeremonyBranch::CreateProvisionalPerson {
                                subject: subject("alice"),
                                participation_epoch: epoch("epoch-alice"),
                            },
                        )
                        .unwrap()
                        .membership
                        .unwrap();
                    h.activate_participation_epoch(&policy(), &subject("alice"))
                        .unwrap();
                    h.canonicalize_person(&adjudicator(), &subject("alice"), "reviewed")
                        .unwrap();
                    let other = login_settled(&mut h, "alias", "sub-other");
                    let split = merge_by_mistake(&mut h, &own, other, true);
                    (own, split)
                } else {
                    mistaken_merge(&mut h)
                };
                let held = link(&mut h, "sub-alice", "sub-held");
                h.transition_binding(
                    &adjudicator(),
                    &held,
                    BindingTransition::Quarantine,
                    "review",
                )
                .unwrap();
                if before == MembershipState::Restricted {
                    h.transition_membership(
                        &adjudicator(),
                        &own,
                        MembershipTransition::Restrict,
                        "review",
                    )
                    .unwrap();
                }
                assert_eq!(h.membership(&own).unwrap().state, before);
                leave(&mut h, "sub-other");
                assert!(
                    h.transition_membership(
                        &adjudicator(),
                        &own,
                        MembershipTransition::Restrict,
                        "review"
                    )
                    .is_err()
                );
                let mut copy = rows_roundtrip(&h);
                if listed {
                    copy.end_listed_split_access(
                        &policy(),
                        &split.merge_case,
                        tokens::NOW,
                        &BTreeMap::new(),
                    )
                    .unwrap();
                } else {
                    copy.split_merge(&adjudicator(), split).unwrap();
                }
                let after = rows_roundtrip(&copy);
                assert_eq!(after.membership(&own).unwrap().state, before);
                let lifecycle = after
                    .events()
                    .iter()
                    .filter(|e| e.membership.as_ref() == Some(&own))
                    .filter_map(|e| match &e.kind {
                        IdentityEventKind::MembershipTransitioned {
                            transition: MembershipTransition::Leave,
                            ..
                        } => Some("leaving"),
                        IdentityEventKind::LeaveCancelled { after } => Some(after.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(lifecycle, ["leaving", before.as_token()]);
                assert_eq!(
                    session(&after, "sub-alice").class(),
                    SubjectSessionClass::Ordinary
                );
                assert!(
                    after
                        .login_session_capability(
                            fresh_login(&after, APP_A, "sub-held"),
                            tokens::NOW
                        )
                        .is_err()
                );
            }
        }
    }

    fn repair_restart(h: &IdentityRegister, split: &SplitAuthorization) -> IdentityRegister {
        let mut copy = rows_roundtrip(h);
        copy.split_merge_at(
            &adjudicator(),
            split.clone(),
            tokens::NOW,
            Some(&SplitDepartureEvidence::default()),
            &BTreeMap::new(),
        )
        .unwrap();
        rows_roundtrip(&copy)
    }

    fn listed_restart(h: &IdentityRegister, split: &SplitAuthorization) -> IdentityRegister {
        let mut copy = rows_roundtrip(h);
        copy.end_listed_split_access(&policy(), &split.merge_case, tokens::NOW, &BTreeMap::new())
            .unwrap();
        rows_roundtrip(&copy)
    }

    #[test]
    fn repair_fence_during_leave() {
        for listed in [false, true] {
            let mut h = register();
            let (own, other) = two_people(&mut h);
            // Her codes come from RataHQ itself, so they count for all her accounts.
            h.register_ratahq_core_provider_route(
                &policy(),
                &tenant_one(),
                tokens::route_config(APP_B, "primary"),
            )
            .unwrap();
            let (second, _) = h.join_existing("alice", APP_B, "user-1b").unwrap();
            let core = fresh_login(&h, APP_B, "sub-second");
            h.attach_binding(
                &provisioner(),
                &second,
                BindingKey::ExternalPrincipal(core.principal),
                Some(core.sign_in_route),
                ProofClass::ProviderAssertion,
                BindingCause::Link,
                BindingState::Active,
            )
            .unwrap();
            let login = || fresh_login(&h, APP_B, "sub-second");
            let cap = h.login_session_capability(login(), tokens::NOW).unwrap();
            let cap = h
                .step_up(
                    cap,
                    login(),
                    StepUpAction::RecoveryCodes,
                    STEP_UP_STARTED,
                    tokens::NOW,
                )
                .unwrap();
            let material = codes(31);
            h.enroll_recovery_codes(&cap, &material, tokens::NOW)
                .unwrap();
            let split = merge_by_mistake(&mut h, &own, other, true);
            leave(&mut h, "sub-other");
            let alice = subject("alice");
            h.record_compromise(&adjudicator(), &alice, "account-takeover")
                .unwrap();
            let mut held = if listed {
                listed_restart(&h, &split)
            } else {
                rows_roundtrip(&h)
            };
            if listed {
                assert_eq!(
                    held.membership(&own).unwrap().state,
                    MembershipState::Suspended
                );
            }
            held.begin_recovery_with_code(&material.expose_once()[0], tokens::NOW)
                .unwrap();
            held.complete_recovery(
                &other_adjudicator(),
                &alice,
                tokens::NOW + crate::recovery::RECOVERY_QUARANTINE_SECONDS,
            )
            .unwrap();
            let mut after = repair_restart(&held, &split);
            assert_eq!(
                after.membership(&own).unwrap().state,
                MembershipState::Suspended
            );
            let bindings = after.live_bindings_of(&own);
            assert_eq!(bindings.len(), 1);
            assert_eq!(state(&after, &bindings[0]), BindingState::Quarantined);
            after
                .transition_membership(
                    &adjudicator(),
                    &own,
                    MembershipTransition::Reactivate,
                    "reviewed",
                )
                .unwrap();
            after
                .transition_binding(
                    &adjudicator(),
                    &bindings[0],
                    BindingTransition::Restore,
                    "reviewed",
                )
                .unwrap();
            assert_eq!(
                session(&rows_roundtrip(&after), "sub-alice").membership(),
                Some(&own)
            );
        }
    }

    #[test]
    fn repair_fence_after_listed_access_ended() {
        for unknown in [false, true] {
            let mut h = register();
            let (own, split) = mistaken_merge(&mut h);
            h.register = listed_restart(&h, &split);
            let mut older = rows_roundtrip(&h);
            invited(&mut h, &own, APP_A, "sub-again");
            leave(&mut h, "sub-again");
            if unknown {
                let row = h.membership(&own).unwrap();
                older
                    .replay_listed_departure(
                        test_bootstrap(),
                        ActorRef::new("removals-list").unwrap(),
                        &own,
                        DepartureStage::Left,
                        (row.departure_id().unwrap(), row.departure_starter(), false),
                    )
                    .unwrap();
                assert!(
                    older
                        .membership(&own)
                        .unwrap()
                        .departure_starter()
                        .is_none()
                );
                h.register = older;
            }
            let after = repair_restart(&h, &split);
            assert_eq!(
                after.membership(&own).unwrap().state,
                MembershipState::Active
            );
            assert!(after.membership(&own).unwrap().leave_cancelled);
            assert_eq!(session(&after, "sub-alice").membership(), Some(&own));
        }
    }

    #[test]
    fn repair_fence_notice_follows_successors() {
        let mut h = register();
        with_route(&mut h, APP_A);
        settled_person(&mut h, "alice", APP_B, "user-1b");
        let other = login_settled(&mut h, "alias", "sub-other");
        settled_person(&mut h, "carol", APP_B, "user-3b");
        let moved = BTreeSet::from([alice_binding(&h, &other)]);
        merge_into(&mut h, "case-merge", "alice", "alias", moved);
        let moved = BTreeSet::from([session(&h, "sub-other").binding().unwrap().clone()]);
        merge_into(&mut h, "case-later", "carol", "alice", moved);
        let cap = stepped(&h, "sub-other", StepUpAction::Leave);
        h.leave_application(&cap, &subject("carol"), &application(APP_A))
            .unwrap();
        let split = SplitAuthorization {
            case: case("case-split"),
            merge_case: case("case-merge"),
            assignments: BTreeMap::from([(
                other,
                SplitAssignment::AssignTo {
                    subject: subject("alias"),
                },
            )]),
        };
        for start in [rows_roundtrip(&h), listed_restart(&h, &split)] {
            let after = repair_restart(&start, &split);
            assert!(
                after
                    .pair_reserving_membership(&subject("alias"), &application(APP_A))
                    .unwrap()
                    .leave_cancelled
            );
        }
    }

    #[test]
    fn membership_after_repair() {
        for (starter, legacy, expected) in [
            ("sub-alice", false, MembershipState::Leaving),
            ("sub-other", false, MembershipState::Active),
            ("sub-other", true, MembershipState::Active),
        ] {
            let mut h = register();
            let (own, split) = mistaken_merge(&mut h);
            if legacy {
                // A backup may predate the sign-in named in the leave entry.
                let mut older = rows_roundtrip(&h);
                link(&mut h, starter, "sub-later");
                leave(&mut h, "sub-later");
                let row = h.membership(&own).unwrap();
                older
                    .replay_listed_departure(
                        test_bootstrap(),
                        ActorRef::new("removals-list").unwrap(),
                        &own,
                        DepartureStage::Left,
                        (row.departure_id().unwrap(), row.departure_starter(), false),
                    )
                    .unwrap();
                assert!(
                    older
                        .membership(&own)
                        .unwrap()
                        .departure_starter()
                        .is_none()
                );
                h.register = older;
            } else {
                leave(&mut h, starter);
            }
            let mut repaired = split_across_restarts(&h, &split);
            assert_eq!(repaired.membership(&own).unwrap().state, expected);
            if expected == MembershipState::Active {
                leave(&mut repaired, "sub-alice");
            }
            finish_leaving(&mut repaired, "sub-alice", &own).unwrap();
            assert_eq!(
                rows_roundtrip(&repaired).membership(&own).unwrap().state,
                MembershipState::Terminated
            );
        }
    }

    #[test]
    fn repair_keeps_a_new_claim_on_a_sign_in() {
        let mut h = register();
        let (own, split) = mistaken_merge(&mut h);
        link(&mut h, "sub-alice", "sub-kept");
        leave(&mut h, "sub-other");
        let later = login_settled(&mut h, "carol", "sub-alice");
        for listed in [true, false] {
            let after = if listed {
                let mut copy = rows_roundtrip(&h);
                copy.end_listed_split_access(
                    &policy(),
                    &split.merge_case,
                    tokens::NOW,
                    &BTreeMap::new(),
                )
                .unwrap();
                rows_roundtrip(&copy)
            } else {
                split_across_restarts(&h, &split)
            };
            assert_eq!(session(&after, "sub-alice").membership(), Some(&later));
            assert_eq!(session(&after, "sub-kept").membership(), Some(&own));
        }
    }

    #[test]
    fn membership_after_listed_repair() {
        let mut h = register();
        let (own, split) = mistaken_merge(&mut h);
        leave(&mut h, "sub-other");
        let mut copy = rows_roundtrip(&h);
        for _ in 0..2 {
            copy.end_listed_split_access(
                &policy(),
                &split.merge_case,
                tokens::NOW,
                &BTreeMap::new(),
            )
            .unwrap();
            copy = rows_roundtrip(&copy);
            assert_eq!(
                copy.membership(&own).unwrap().state,
                MembershipState::Active
            );
        }
        leave(&mut copy, "sub-alice");
        copy.split_merge_at(
            &adjudicator(),
            split,
            tokens::NOW,
            Some(&SplitDepartureEvidence::default()),
            &BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            rows_roundtrip(&copy).membership(&own).unwrap().state,
            MembershipState::Leaving
        );
    }

    #[test]
    fn a_split_preserves_finished_departures_only_for_a_moved_sign_in() {
        let mut h = register();
        let (own, split) = mistaken_merge(&mut h);
        let resumable = h.session_anchor(&session(&h, "sub-other")).unwrap();
        leave(&mut h, "sub-other");
        let departing = h
            .login_session_capability(fresh_login(&h, APP_A, "sub-other"), tokens::NOW)
            .unwrap();
        let anchor = h.session_anchor(&departing).unwrap();
        h.resume_departure(&resumable).unwrap();

        let mut after = split_across_restarts(&h, &split);
        assert_eq!(
            after.membership(&own).unwrap().state,
            MembershipState::Active
        );
        assert!(after.capability_from_anchor(&anchor).is_err());
        assert!(after.resume_departure(&resumable).is_err());
        assert!(finish_leaving(&mut after, "sub-other", &own).is_err());
        let ordinary = stepped(&after, "sub-alice", StepUpAction::Leave);
        assert!(after.close_departure(&ordinary, &own).is_err());
        leave(&mut after, "sub-alice");
        finish_leaving(&mut after, "sub-alice", &own).unwrap();
        assert_eq!(
            after.membership(&own).unwrap().state,
            MembershipState::Terminated
        );

        // A departure closed before the split stays closed.
        finish_leaving(&mut h, "sub-other", &own).unwrap();
        let after = split_across_restarts(&h, &split);
        assert_eq!(
            after.membership(&own).unwrap().state,
            MembershipState::Terminated
        );
    }

    #[test]
    fn a_split_repairs_a_relation_that_left_or_moved_on_since_the_merge() {
        for since in ["leaving", "terminated", "superseded"] {
            let mut h = register();
            with_route(&mut h, APP_A);
            settled_person(&mut h, "alice", APP_B, "user-1b");
            let other = login_settled(&mut h, "alias", "sub-other");
            settled_person(&mut h, "carol", APP_B, "user-3b");
            let moved = BTreeSet::from([alice_binding(&h, &other)]);
            merge_into(&mut h, "case-merge", "alice", "alias", moved);
            let successor = h
                .pair_reserving_membership(&subject("alice"), &application(APP_A))
                .unwrap()
                .membership_id
                .clone();
            let expected = match since {
                "superseded" => {
                    merge_into(&mut h, "case-later", "carol", "alice", BTreeSet::new());
                    MembershipState::Superseded
                }
                _ => {
                    leave(&mut h, "sub-other");
                    if since == "terminated" {
                        finish_leaving(&mut h, "sub-other", &successor).unwrap();
                        MembershipState::Terminated
                    } else {
                        MembershipState::Superseded
                    }
                }
            };
            let carried_on = h
                .pair_reserving_membership(&subject("carol"), &application(APP_A))
                .map(|membership| membership.membership_id.clone());
            assert_eq!(carried_on.is_some(), since == "superseded");
            let split = SplitAuthorization {
                case: case("case-split"),
                merge_case: case("case-merge"),
                assignments: BTreeMap::from([(
                    other,
                    SplitAssignment::AssignTo {
                        subject: subject("alias"),
                    },
                )]),
            };
            let after = split_across_restarts(&h, &split);
            assert_eq!(after.membership(&successor).unwrap().state, expected);
            if since == "leaving" {
                assert!(
                    after
                        .pair_reserving_membership(&subject("alias"), &application(APP_A))
                        .unwrap()
                        .leave_cancelled
                );
                let mut ambiguous = split.clone();
                *ambiguous.assignments.values_mut().next().unwrap() = SplitAssignment::Ambiguous;
                let held = split_across_restarts(&h, &ambiguous);
                assert!(held.membership(&successor).unwrap().leave_cancelled);
                assert_eq!(
                    held.membership(&successor).unwrap().state,
                    MembershipState::Suspended
                );
                *ambiguous.assignments.values_mut().next().unwrap() = SplitAssignment::AssignTo {
                    subject: subject("alice"),
                };
                assert!(matches!(
                    rows_roundtrip(&h).split_merge(&adjudicator(), ambiguous),
                    Err(IdentityError::ClaimLaunderingRefused { .. })
                ));
            }
            // What a later merge made of the relation ends with it.
            if let Some(carried_on) = carried_on {
                assert_eq!(
                    after.membership(&carried_on).unwrap().state,
                    MembershipState::Superseded
                );
            }
            assert!(
                after
                    .login_session_capability(fresh_login(&after, APP_A, "sub-other"), tokens::NOW)
                    .is_err()
            );
            assert!(unbound(&after, APP_A, "sub-other"));
            assert_eq!(
                after
                    .pair_reserving_membership(&subject("alias"), &application(APP_A))
                    .unwrap()
                    .state,
                MembershipState::Provisional
            );
        }
    }

    #[test]
    fn splitting_an_unrecorded_merge_keeps_codes_known_to_be_older() {
        for (merged_at, kept) in [
            (Some(tokens::NOW + 1), true),
            (Some(tokens::NOW), false),
            (None, false),
        ] {
            let mut h = register();
            let (own, other) = two_people(&mut h);
            enrol(&mut h, "sub-alice", 23);
            let split = merge_by_mistake(&mut h, &own, other, true);
            let after = split_knowing(&without_records(&h), &split, merged_at);
            assert_eq!(after.recovery_codes.contains_key(&own), kept);
        }
    }

    #[test]
    fn splitting_an_unrecorded_merge_keeps_what_an_earlier_sign_in_is_known_to_have_added() {
        // Alice's own sign-in, or the moved one, adds sign-ins and codes after the upgrade.
        for (source, kept) in [("sub-alice", true), ("sub-other", false)] {
            let mut h = register();
            let (own, split) = mistaken_merge(&mut h);
            let mut register = without_records(&h);
            let second = link(&mut register, source, "sub-second");
            let third = link(&mut register, "sub-second", "sub-third");
            enrol(&mut register, "sub-third", 23);
            let after = split_across_restarts(&register, &split);
            for binding in [&second, &third] {
                assert_eq!(state(&after, binding) == BindingState::Active, kept);
            }
            assert_eq!(after.recovery_codes.contains_key(&own), kept);
        }
    }

    /// The register as a merge from before `added_through` was recorded left it.
    fn without_records(register: &IdentityRegister) -> IdentityRegister {
        fn strip(value: &mut serde_json::Value) {
            match value {
                serde_json::Value::Object(fields) => {
                    for field in [
                        "added_through",
                        "contested_through",
                        "claimed_through",
                        "claimed_after",
                        "bindings_since",
                    ] {
                        fields.remove(field);
                    }
                    fields.values_mut().for_each(strip);
                }
                serde_json::Value::Array(items) => items.iter_mut().for_each(strip),
                _ => {}
            }
        }
        restore_patched(register, strip)
    }

    #[test]
    fn splitting_an_unrecorded_merge_ends_everything_added_since() {
        let mut h = register();
        let (membership, split) = mistaken_merge(&mut h);
        let mut added = vec![
            link(&mut h, "sub-other", "sub-first"),
            link(&mut h, "sub-alice", "sub-alice-second"),
        ];
        // The other person also removes alice's only earlier sign-in.
        let cap = stepped(&h, "sub-first", StepUpAction::Unlink);
        let own = alice_binding(&h, &membership);
        h.unlink_binding(&cap, &own).unwrap();
        enrol(&mut h, "sub-first", 23);
        outstanding_invitation(&mut h, &membership, 1);
        let mut unrecorded = without_records(&h);
        // Added after the upgrade, with a record: it still ends.
        added.push(link(&mut unrecorded, "sub-alice-second", "sub-alice-third"));

        let mut after = split_across_restarts(&unrecorded, &split);
        for binding in &added {
            assert_eq!(state(&after, binding), BindingState::Revoked);
        }
        assert!(!after.recovery_codes.contains_key(&membership));
        assert!(!invited_to(&after, &membership));
        // Alice has no sign-in left, and no invitation gives her account back.
        assert!(
            after
                .issue_invitation(&provisioner(), &membership, &secret(2), tokens::NOW)
                .is_err()
        );
    }

    #[test]
    fn splitting_an_unrecorded_merge_ends_a_pending_recovery_and_keeps_earlier_sign_ins() {
        let mut h = register();
        let (_, split) = mistaken_merge(&mut h);
        let shown = enrol(&mut h, "sub-other", 23);
        h.begin_recovery_with_code(&shown[0], tokens::NOW).unwrap();
        let after = split_across_restarts(&without_records(&h), &split);
        assert!(!after.recovery_attempts.contains_key(&subject("alice")));
        assert_eq!(
            session(&after, "sub-alice").class(),
            SubjectSessionClass::Ordinary
        );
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
        assert_eq!(alias.separated_by_split, Some(case("case-split")));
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
            .end_listed_split_access(&policy(), &record.case, 1, &BTreeMap::new())
            .unwrap();
        let mut leaves = Vec::new();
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
            let row = register.membership(&successor).unwrap();
            leaves.push(row.departure_id().unwrap().to_owned());
        }
        let evidence = SplitDepartureEvidence {
            own: BTreeSet::from([leaves[0].clone()]),
            relations: BTreeMap::from([
                (
                    decided.clone(),
                    BTreeMap::from([(
                        leaves[0].clone(),
                        BTreeSet::from([record.continuing.clone()]),
                    )]),
                ),
                (
                    unknown.clone(),
                    BTreeMap::from([(leaves[1].clone(), BTreeSet::new())]),
                ),
            ]),
        };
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
                &BTreeMap::new(),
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
            .end_listed_split_access(&policy(), &split.merge_case, 1, &BTreeMap::new())
            .unwrap();
        listed
            .split_merge_at(
                &adjudicator(),
                split.clone(),
                1,
                Some(&SplitDepartureEvidence::default()),
                &BTreeMap::new(),
            )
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

    /// A later merge carried the mistaken relation on, and somebody left it there before the
    /// listed split was repeated. It is as unknown who left as without that merge.
    #[test]
    fn a_listed_split_settles_a_departure_after_a_later_merge() {
        let mut h = register();
        settled_person(&mut h, "alice", APP_A, "user-1");
        settled_person(&mut h, "carol", APP_A, "user-3");
        let relation = settled_person(&mut h, "alias", APP_B, "user-2b");
        merge_into(&mut h, "case-merge", "alice", "alias", BTreeSet::new());
        merge_into(&mut h, "case-later", "carol", "alice", BTreeSet::new());
        h.end_listed_split_access(&policy(), &case("case-merge"), 1, &BTreeMap::new())
            .unwrap();
        let carried = h
            .pair_reserving_membership(&subject("carol"), &application(APP_B))
            .unwrap()
            .membership_id
            .clone();
        h.transition_membership(
            &controller(),
            &carried,
            MembershipTransition::Leave,
            "authorized-departure",
        )
        .unwrap();
        let mut repeat = |assignment| {
            h.split_merge_at(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments: BTreeMap::from([(relation.clone(), assignment)]),
                },
                1,
                Some(&SplitDepartureEvidence::default()),
                &BTreeMap::new(),
            )
        };
        assert_eq!(
            repeat(SplitAssignment::AssignTo {
                subject: subject("alias"),
            }),
            Err(IdentityError::SplitDepartureUndecided)
        );
        repeat(SplitAssignment::Ambiguous).unwrap();
        let after = rows_roundtrip(&h);
        assert_eq!(
            after.person(&subject("alias")).unwrap().disposition(),
            &PersonDisposition::Canonical
        );
        assert_eq!(
            after.membership(&carried).unwrap().state,
            MembershipState::Superseded
        );
        for who in ["alias", "carol"] {
            assert!(
                after
                    .pair_reserving_membership(&subject(who), &application(APP_B))
                    .is_none()
            );
        }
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
