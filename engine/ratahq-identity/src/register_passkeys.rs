//! Adding, using and removing the passkeys of a person's RataHQ account.
//!
//! Every command needs an ordinary session signed in to RataHQ itself. The public key and the
//! checks behind a [`NewPasskey`] or a [`PasskeyUse`] are `ratahq_passkey`'s.

use ratahq_passkey::{NewPasskey, PasskeyUse, StoredPasskey};

use super::*;
use crate::{
    passkey::{
        MAX_KEPT_REMOVED_PASSKEYS, MAX_PASSKEYS, PASSKEY_REMOVAL_WAIT_SECONDS, PasskeyAddition,
        PasskeyRecord, PasskeyRefusal, PasskeyRemoval, PasskeyRemovalAct, PasskeyRemovalActKind,
        PasskeySet, PasskeySplitNotice, valid_name,
    },
    subject::{StepUp, StepUpAction, StepUpProof},
};

/// Whether a fresh provider sign-in may add an account's first passkey. A test setting: off by
/// default, and refused in release graphs by `scripts/security/check_release_features.py`.
const FIRST_PASSKEY_BY_SIGN_IN: bool = cfg!(feature = "first-passkey-by-sign-in");

fn refused<T>(refusal: PasskeyRefusal) -> Result<T, IdentityError> {
    Err(IdentityError::PasskeyRefused { refusal })
}

pub(super) enum PasskeyEnd<'a> {
    Departure(&'a str),
    Recovery(&'a str, u64),
}

impl IdentityRegister {
    /// Whether `subject` holds usable passkeys at `now` that block merging them as a duplicate.
    /// A set with only kept expired-removal records or awaiting replacement after recovery has no
    /// usable passkeys and does not block a merge.
    pub(super) fn has_passkeys(&self, subject: &SubjectId, now: u64) -> bool {
        self.has_usable_passkeys(subject, now)
    }

    /// Whether `subject` has at least one usable passkey at `now`.
    pub(super) fn has_usable_passkeys(&self, subject: &SubjectId, now: u64) -> bool {
        self.passkeys
            .get(subject)
            .is_some_and(|set| set.has_live(now))
    }

    /// Whether recovery (or a split ending its replacement) permits one replacement by sign-in.
    pub fn replacement_after_recovery(&self, cap: &SubjectCapability) -> bool {
        self.is_ratahq_core_session(cap) && self.awaits_replacement(cap)
    }

    pub(super) fn awaits_replacement(&self, cap: &SubjectCapability) -> bool {
        cap.class == SubjectSessionClass::Ordinary
            && cap
                .relation
                .as_ref()
                .is_some_and(|relation| self.is_ratahq_application(&relation.application))
            && self
                .passkeys
                .get(&cap.subject)
                .is_some_and(|set| set.replacement_due)
    }

    fn require_core_session(
        &self,
        cap: &SubjectCapability,
        action: &'static str,
    ) -> Result<(), IdentityError> {
        self.require_subject(cap, action, &cap.subject)?;
        if self.is_ratahq_core_session(cap) {
            Ok(())
        } else {
            Err(IdentityError::SubjectMismatch {
                action,
                reason: "a RataHQ sign-in is required",
            })
        }
    }

    pub(crate) fn live_passkey(
        &self,
        subject: &SubjectId,
        ordinal: u64,
        now: u64,
    ) -> Result<&PasskeyRecord, IdentityError> {
        self.passkeys
            .get(subject)
            .and_then(|set| set.passkeys.get(&ordinal))
            .filter(|passkey| passkey.is_live(now))
            .ok_or(IdentityError::PasskeyRefused {
                refusal: PasskeyRefusal::NotFound,
            })
    }

    /// The passkeys of the capability's own person that still work, oldest first.
    pub fn subject_passkeys(
        &self,
        cap: &SubjectCapability,
        now: u64,
    ) -> Result<Vec<(u64, &PasskeyRecord)>, IdentityError> {
        self.require_core_session(cap, "list-passkeys")?;
        Ok(self
            .passkeys
            .get(&cap.subject)
            .into_iter()
            .flat_map(|set| set.live(now))
            .collect())
    }

    /// The passkeys the person may confirm `action` with now.
    pub fn passkeys_for(
        &self,
        cap: &SubjectCapability,
        action: StepUpAction,
        now: u64,
    ) -> Result<Vec<StoredPasskey>, IdentityError> {
        let live = self.subject_passkeys(cap, now)?;
        if live.is_empty() {
            return refused(PasskeyRefusal::NotFound);
        }
        let usable: Vec<StoredPasskey> = live
            .into_iter()
            .filter(|(_, passkey)| !(waits_when_new(action) && passkey.is_new(now)))
            .filter(|(_, passkey)| Self::check_not_leaving(passkey, action).is_ok())
            .map(|(_, passkey)| passkey.key.clone())
            .collect();
        if usable.is_empty() {
            return refused(PasskeyRefusal::New);
        }
        Ok(usable)
    }

    /// Refuses to link or unlink an account with a passkey that somebody asked to remove. Both
    /// change who opens the account, so whoever is about to lose the passkey confirms neither. A
    /// removal that is held back does not run, and that passkey may be the only one left.
    pub(super) fn check_not_leaving(
        passkey: &PasskeyRecord,
        action: StepUpAction,
    ) -> Result<(), IdentityError> {
        if matches!(
            action,
            StepUpAction::LinkAccount | StepUpAction::UnlinkAccount
        ) && passkey.removal.is_some()
        {
            return refused(PasskeyRefusal::RemovalPending);
        }
        Ok(())
    }

    /// Whether the session is of a RataHQ account that has a passkey. Its actions are confirmed
    /// with a passkey, whichever route of RataHQ's own application the session began with; one
    /// that is not a RataHQ sign-in has to sign in to RataHQ first. A departure session
    /// only closes a leave that was already confirmed, so it keeps the provider sign-in.
    pub fn confirms_with_passkey(&self, cap: &SubjectCapability, now: u64) -> bool {
        let ratahq_account = cap.class == SubjectSessionClass::Ordinary
            && cap
                .relation
                .as_ref()
                .is_some_and(|relation| self.is_ratahq_application(&relation.application));
        ratahq_account
            && self
                .passkeys
                .get(&cap.subject)
                .is_some_and(|set| set.live(now).next().is_some())
    }

    /// Whether a provider sign-in can confirm `action`. Where a passkey confirms the account's
    /// actions it only cancels a removal; it adds a passkey only while there is none.
    pub fn check_sign_in_confirms(
        &self,
        cap: &SubjectCapability,
        action: StepUpAction,
        now: u64,
    ) -> Result<(), IdentityError> {
        if self.awaits_replacement(cap) {
            self.require_core_session(cap, action.as_token())?;
        }
        if action == StepUpAction::RecoveryCodes {
            self.require_confirms_for_person(cap, action.as_token())?;
        }
        match action {
            StepUpAction::Leave
            | StepUpAction::Link
            | StepUpAction::Unlink
            | StepUpAction::RecoveryCodes
            | StepUpAction::CreateGrant => {
                return if self.confirms_with_passkey(cap, now) {
                    refused(PasskeyRefusal::ConfirmWithPasskey)
                } else {
                    Ok(())
                };
            }
            StepUpAction::LinkAccount
            | StepUpAction::UnlinkAccount
            | StepUpAction::OpenAccount
            | StepUpAction::AddPasskey
            | StepUpAction::RemovePasskey
            | StepUpAction::CancelPasskeyRemoval => {}
        }
        self.require_core_session(cap, action.as_token())?;
        match action {
            StepUpAction::CancelPasskeyRemoval => Ok(()),
            StepUpAction::AddPasskey if self.replacement_after_recovery(cap) => Ok(()),
            StepUpAction::AddPasskey if !self.passkeys.contains_key(&cap.subject) => {
                if FIRST_PASSKEY_BY_SIGN_IN {
                    Ok(())
                } else {
                    refused(PasskeyRefusal::FirstPasskey)
                }
            }
            _ => refused(PasskeyRefusal::ConfirmWithPasskey),
        }
    }

    /// Confirm `action` with a checked passkey use: the capability carries a step-up that
    /// names the passkey, and the passkey's stored record moves forward.
    pub fn step_up_with_passkey(
        &mut self,
        cap: SubjectCapability,
        used: &PasskeyUse,
        action: StepUpAction,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        self.preflighted(|register| {
            register.require_core_session(&cap, action.as_token())?;
            let ordinal = register.passkey_ordinal(&cap.subject, used.credential_id())?;
            let passkey = register.live_passkey(&cap.subject, ordinal, now)?;
            if waits_when_new(action) && passkey.is_new(now) {
                return refused(PasskeyRefusal::New);
            }
            Self::check_not_leaving(passkey, action)?;
            register.require_sequence_headroom(1)?;
            if let Some(passkey) = register
                .passkeys
                .get_mut(&cap.subject)
                .and_then(|set| set.passkeys.get_mut(&ordinal))
            {
                passkey.key = used.passkey().clone();
                passkey.last_used_at = Some(now);
            }
            register.append_passkey_event(
                &cap,
                IdentityEventKind::PasskeyUsed {
                    passkey: ordinal,
                    action: action.as_token().to_owned(),
                },
                "passkey-used",
            )?;
            Ok(SubjectCapability {
                step_up: StepUpProof::Fresh(StepUp {
                    action,
                    authenticated_at: now,
                    passkey: Some(ordinal),
                    account: None,
                }),
                authenticated_at: now,
                ..cap
            })
        })
    }

    /// Record that a passkey's use counter went back. The use itself was refused; the passkey
    /// and its stored record do not change.
    pub fn record_passkey_counter_refusal(
        &mut self,
        cap: &SubjectCapability,
        credential_id: &str,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            register.require_core_session(cap, "record-passkey-counter")?;
            let passkey = register.passkey_ordinal(&cap.subject, credential_id)?;
            register.append_passkey_event(
                cap,
                IdentityEventKind::PasskeyCounterWentBack { passkey },
                "passkey-counter-went-back",
            )
        })
    }

    fn passkey_ordinal(
        &self,
        subject: &SubjectId,
        credential_id: &str,
    ) -> Result<u64, IdentityError> {
        self.passkeys
            .get(subject)
            .into_iter()
            .flat_map(|set| &set.passkeys)
            .find(|(_, passkey)| passkey.credential_id == credential_id)
            .map(|(ordinal, _)| *ordinal)
            .ok_or(IdentityError::PasskeyRefused {
                refusal: PasskeyRefusal::NotFound,
            })
    }

    /// The group of a passkey record: the innermost standing merge whose split would end the
    /// sign-in the key was added through (the one whose merged person sits deepest in the chain,
    /// breaking any tie by case id), or `None` for keys added without a standing merge. Always
    /// follows where the key was added, never who removed it.
    pub(super) fn passkey_group(
        added_through: &BindingId,
        standing_merges: &[StandingMergeGroup],
    ) -> Option<ResolutionCaseId> {
        standing_merges
            .iter()
            .filter(|merge| merge.ended.contains(added_through))
            .max_by(|a, b| a.depth.cmp(&b.depth).then_with(|| a.case.cmp(&b.case)))
            .map(|merge| merge.case.clone())
    }

    /// Whether an expired passkey record must be kept because splitting one standing merge, or
    /// several together, would really make the key work again at `now`.
    ///
    /// A remaining request (one not ended by any standing merge that leaves the key alive) makes
    /// the removal final only if it is the latest surviving act on the key, belongs to this
    /// unbroken wait (`order >= removal.started_order`), and its own 72 hours have passed.
    pub(super) fn keep_expired_passkey(
        passkey: &PasskeyRecord,
        standing_merges: &[StandingMergeGroup],
        now: u64,
    ) -> bool {
        let Some(removal) = passkey.removal else {
            return false;
        };
        let mut safe_ended: BTreeSet<&BindingId> = BTreeSet::new();
        for merge in standing_merges {
            if !merge.ended.contains(&passkey.added_through) {
                safe_ended.extend(merge.ended.iter());
            }
        }
        let has_safe_request = passkey.removal_acts.iter().any(|(binding, act)| {
            act.kind == PasskeyRemovalActKind::Request && safe_ended.contains(binding)
        });
        if !has_safe_request {
            return false;
        }
        let latest_surviving = passkey
            .removal_acts
            .iter()
            .filter(|(binding, _)| !safe_ended.contains(binding))
            .max_by_key(|(_, act)| act.order)
            .map(|(_, act)| *act);
        !matches!(
            latest_surviving,
            Some(act)
                if act.kind == PasskeyRemovalActKind::Request
                    && act.order >= removal.started_order
                    && now >= act.at.saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS)
        )
    }

    /// Drop expired passkey records that no split (alone or combined) could make work again, then
    /// enforce [`MAX_KEPT_REMOVED_PASSKEYS`] independently per group (innermost standing merge by
    /// chain depth, or the unmerged group). Each group drops only its own oldest records; no act
    /// on one group ever drops a record of another group. Never refuses.
    pub(super) fn trim_kept_expired_passkeys(
        set: &mut PasskeySet,
        now: u64,
        standing_merges: &[StandingMergeGroup],
    ) {
        set.passkeys.retain(|_, passkey| {
            passkey.is_live(now) || Self::keep_expired_passkey(passkey, standing_merges, now)
        });
        let mut by_group: BTreeMap<Option<ResolutionCaseId>, Vec<(u64, u64)>> = BTreeMap::new();
        for (&ordinal, passkey) in &set.passkeys {
            if passkey.is_live(now) {
                continue;
            }
            let group = Self::passkey_group(&passkey.added_through, standing_merges);
            by_group.entry(group).or_default().push((
                passkey.removal.map_or(0, |removal| removal.effective_at),
                ordinal,
            ));
        }
        for mut records in by_group.into_values() {
            if records.len() > MAX_KEPT_REMOVED_PASSKEYS {
                records.sort_unstable();
                let drop_count = records.len() - MAX_KEPT_REMOVED_PASSKEYS;
                for &(_, ordinal) in &records[..drop_count] {
                    set.passkeys.remove(&ordinal);
                }
            }
        }
    }

    /// Release any held-back removal to run for a full 72 hours from `now` once another usable
    /// key without a pending removal exists.
    pub(super) fn release_held_back_removals(set: &mut PasskeySet, now: u64, from_split: bool) {
        let has_unscheduled = set
            .passkeys
            .values()
            .any(|key| key.is_live(now) && key.removal.is_none() && !key.removal_held_back);
        if !has_unscheduled {
            return;
        }
        for key in set.passkeys.values_mut() {
            if !key.removal_held_back {
                continue;
            }
            key.removal_held_back = false;
            if let Some((_, rem_act)) = key.latest_removal_act()
                && rem_act.kind == PasskeyRemovalActKind::Request
            {
                key.removal = Some(PasskeyRemoval {
                    requested_at: rem_act.at,
                    effective_at: now
                        .saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS)
                        .max(rem_act.at),
                    started_order: rem_act.order,
                });
                if from_split {
                    key.split_notice = Some(PasskeySplitNotice::RemovalReinstated);
                }
            }
        }
    }

    /// Enforce the rule "keep one usable key" without ever deleting removal acts:
    /// - If at least one usable key has no removal, release any held-back removal to run for 72h.
    /// - Otherwise, if every usable key has a removal (or is held back), hold back exactly one
    ///   key chosen by: (1) no removal requested by a sign-in unreached by any standing merge,
    ///   (2) longest in use (earliest `added_at`), (3) lowest ordinal id; every other removal runs.
    pub(super) fn settle_held_back(
        set: &mut PasskeySet,
        standing_merges: &[StandingMergeGroup],
        now: u64,
        live_ref: u64,
        from_split: bool,
    ) {
        if !set.has_live(live_ref) {
            return;
        }
        let has_unscheduled = set
            .passkeys
            .values()
            .any(|key| key.is_live(live_ref) && key.removal.is_none() && !key.removal_held_back);
        if has_unscheduled {
            for key in set.passkeys.values_mut() {
                if !key.removal_held_back {
                    continue;
                }
                key.removal_held_back = false;
                if let Some((_, rem_act)) = key.latest_removal_act()
                    && rem_act.kind == PasskeyRemovalActKind::Request
                {
                    key.removal = Some(PasskeyRemoval {
                        requested_at: rem_act.at,
                        effective_at: now
                            .saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS)
                            .max(rem_act.at),
                        started_order: rem_act.order,
                    });
                    if from_split {
                        key.split_notice = Some(PasskeySplitNotice::RemovalReinstated);
                    }
                }
            }
            return;
        }
        let all_standing_ended: BTreeSet<&BindingId> = standing_merges
            .iter()
            .flat_map(|merge| merge.ended.iter())
            .collect();
        let kept_ord = set
            .passkeys
            .iter()
            .filter(|(_, key)| key.is_live(live_ref))
            .min_by_key(|&(ordinal, key)| {
                let has_unreached_request = key.removal_acts.iter().any(|(binding, act)| {
                    act.kind == PasskeyRemovalActKind::Request
                        && !all_standing_ended.contains(binding)
                });
                (has_unreached_request, key.added_at, *ordinal)
            })
            .map(|(ordinal, _)| *ordinal);
        let Some(kept_ord) = kept_ord else {
            return;
        };
        for (&ordinal, key) in &mut set.passkeys {
            if !key.is_live(live_ref) {
                continue;
            }
            if ordinal == kept_ord {
                key.removal = None;
                key.removal_held_back = true;
                key.split_notice = None;
            } else if key.removal_held_back {
                key.removal_held_back = false;
                if let Some((_, rem_act)) = key.latest_removal_act()
                    && rem_act.kind == PasskeyRemovalActKind::Request
                {
                    key.removal = Some(PasskeyRemoval {
                        requested_at: rem_act.at,
                        effective_at: now
                            .saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS)
                            .max(rem_act.at),
                        started_order: rem_act.order,
                    });
                    if from_split {
                        key.split_notice = Some(PasskeySplitNotice::RemovalReinstated);
                    }
                }
            }
        }
    }

    /// Whether the capability may add a passkey now: a fresh `add-passkey` step-up made with
    /// one of the person's own passkeys. The first passkey has none to confirm it, so it needs
    /// `first_by_sign_in`. `replacement_due` permits one replacement by sign-in. Kept expired
    /// records never refuse adding a key (oldest records are trimmed instead). Returns the
    /// per-standing-merge ended bindings computed once for this command.
    fn require_passkey_addition(
        &self,
        cap: &SubjectCapability,
        first_by_sign_in: bool,
        now: u64,
    ) -> Result<(Option<&PasskeySet>, Vec<StandingMergeGroup>), IdentityError> {
        self.require_core_session(cap, "add-passkey")?;
        self.require_step_up(cap, StepUpAction::AddPasskey)?;
        let Some(set) = self.passkeys.get(&cap.subject) else {
            return if first_by_sign_in {
                Ok((None, Vec::new()))
            } else {
                refused(PasskeyRefusal::FirstPasskey)
            };
        };
        if set.replacement_due
            && !set.has_live(now)
            && cap.step_up.recorded().is_some_and(|proof| {
                proof.passkey.is_none() && self.step_up_counts(cap, proof, now)
            })
        {
            let standing_merges =
                self.standing_merge_ended_bindings_for_subject(&cap.subject, None);
            return Ok((Some(set), standing_merges));
        }
        let ordinal = cap
            .step_up
            .passkey()
            .ok_or(IdentityError::SubjectStepUpRequired {
                action: StepUpAction::AddPasskey.as_token(),
            })?;
        self.live_passkey(&cap.subject, ordinal, now)?;
        if set.live(now).count() >= MAX_PASSKEYS {
            return refused(PasskeyRefusal::Limit);
        }
        let standing_merges = self.standing_merge_ended_bindings_for_subject(&cap.subject, None);
        Ok((Some(set), standing_merges))
    }

    /// Check that the capability may add a passkey, before the device is asked for one.
    pub fn passkey_addition(
        &self,
        cap: &SubjectCapability,
        now: u64,
    ) -> Result<PasskeyAddition, IdentityError> {
        let (set, _) = self.require_passkey_addition(cap, FIRST_PASSKEY_BY_SIGN_IN, now)?;
        Ok(PasskeyAddition {
            user_handle: set.and_then(|set| {
                hex::decode(&set.user_handle)
                    .ok()
                    .and_then(|bytes| bytes.try_into().ok())
            }),
            existing: set
                .into_iter()
                .flat_map(|set| set.live(now))
                .map(|(_, passkey)| passkey.key.clone())
                .collect(),
        })
    }

    /// Store a checked new passkey of the capability's own person. Returns its number.
    pub fn add_passkey(
        &mut self,
        cap: &SubjectCapability,
        new: &NewPasskey,
        name: &str,
        now: u64,
    ) -> Result<u64, IdentityError> {
        self.add_passkey_when(FIRST_PASSKEY_BY_SIGN_IN, cap, new, name, now)
    }

    pub(super) fn add_passkey_when(
        &mut self,
        first_by_sign_in: bool,
        cap: &SubjectCapability,
        new: &NewPasskey,
        name: &str,
        now: u64,
    ) -> Result<u64, IdentityError> {
        self.preflighted(|register| {
            let (set, standing_merges) =
                register.require_passkey_addition(cap, first_by_sign_in, now)?;
            if !valid_name(name) {
                return refused(PasskeyRefusal::Name);
            }
            let user_handle = hex::encode(new.user_handle());
            // The confirming key may be retired before a later split.
            // Carry its recovery origin along the chain of devices.
            let replaces_after_recovery = set.is_some_and(|set| {
                set.replacement_due
                    || cap
                        .step_up
                        .passkey()
                        .and_then(|ordinal| set.passkeys.get(&ordinal))
                        .is_some_and(|key| key.replaces_after_recovery)
            });
            let mut set = set.cloned().unwrap_or_else(|| PasskeySet {
                user_handle: user_handle.clone(),
                next_ordinal: 1,
                replacement_due: false,
                passkeys: BTreeMap::new(),
            });
            // The device was asked before this person's handle existed or changed hands.
            if set.user_handle != user_handle {
                return refused(PasskeyRefusal::NotFound);
            }
            // Removals that took effect leave the set once no standing merge could bring them
            // back (or when more than MAX_KEPT_REMOVED_PASSKEYS remain, dropping the oldest).
            Self::trim_kept_expired_passkeys(&mut set, now, &standing_merges);
            let taken = match register.indexes.passkey_holder(new.credential_id()) {
                Some(holder) if holder == &cap.subject => set
                    .passkeys
                    .values()
                    .any(|passkey| passkey.credential_id == new.credential_id()),
                Some(_) => true,
                None => false,
            };
            if taken {
                return refused(PasskeyRefusal::AlreadyAdded);
            }
            let ordinal = set.next_ordinal;
            set.next_ordinal = checked_advance(ordinal, "passkey")?;
            register.require_sequence_headroom(1)?;
            set.replacement_due = false;
            set.passkeys.insert(
                ordinal,
                PasskeyRecord {
                    replaces_after_recovery,
                    added_through: cap.binding().cloned().ok_or(
                        IdentityError::SubjectMismatch {
                            action: "add-passkey",
                            reason: "a sign-in binding is required",
                        },
                    )?,
                    key: new.passkey().clone(),
                    credential_id: new.credential_id().to_owned(),
                    name: name.to_owned(),
                    added_at: now,
                    last_used_at: None,
                    removal: None,
                    removal_held_back: false,
                    removal_acts: BTreeMap::new(),
                    split_notice: None,
                },
            );
            // Another usable key now exists, so any held-back removal runs for a full 72 hours.
            Self::release_held_back_removals(&mut set, now, false);
            if let Some(before) = register.passkeys.get(&cap.subject) {
                register.indexes.forget_passkeys(before);
            }
            register.indexes.record_passkeys(&cap.subject, &set);
            register.passkeys.insert(cap.subject.clone(), set);
            register.append_passkey_event(
                cap,
                IdentityEventKind::PasskeyAdded { passkey: ordinal },
                "passkey-added",
            )?;
            Ok(ordinal)
        })
    }

    /// Ask for a passkey to be removed, confirmed with a passkey that is not new. It keeps
    /// working until [`PASSKEY_REMOVAL_WAIT_SECONDS`] have passed. At least one passkey that is
    /// not being removed always remains. A request while another sign-in's removal is already
    /// waiting is recorded too without shortening or extending the running 72 hours.
    pub fn request_passkey_removal(
        &mut self,
        cap: &SubjectCapability,
        ordinal: u64,
        now: u64,
    ) -> Result<PasskeyRemoval, IdentityError> {
        self.preflighted(|register| {
            register.require_core_session(cap, "remove-passkey")?;
            register.require_step_up(cap, StepUpAction::RemovePasskey)?;
            let confirmed_by =
                cap.step_up
                    .passkey()
                    .ok_or(IdentityError::SubjectStepUpRequired {
                        action: StepUpAction::RemovePasskey.as_token(),
                    })?;
            if register
                .live_passkey(&cap.subject, confirmed_by, now)?
                .is_new(now)
            {
                return refused(PasskeyRefusal::New);
            }
            let requested_through =
                cap.binding()
                    .cloned()
                    .ok_or(IdentityError::SubjectMismatch {
                        action: "remove-passkey",
                        reason: "a sign-in binding is required",
                    })?;
            let target = register.live_passkey(&cap.subject, ordinal, now)?;
            if target.removal_held_back {
                return refused(PasskeyRefusal::Last);
            }
            let existing = target.removal;
            if let Some(running) = existing {
                if target
                    .removal_acts
                    .get(&requested_through)
                    .is_some_and(|act| {
                        act.kind == PasskeyRemovalActKind::Request
                            && act.order >= running.started_order
                    })
                {
                    return refused(PasskeyRefusal::RemovalPending);
                }
                let order = target.next_act_order()?;
                register.require_sequence_headroom(1)?;
                if let Some(passkey) = register
                    .passkeys
                    .get_mut(&cap.subject)
                    .and_then(|set| set.passkeys.get_mut(&ordinal))
                {
                    passkey.removal_acts.insert(
                        requested_through,
                        PasskeyRemovalAct {
                            kind: PasskeyRemovalActKind::Request,
                            at: now,
                            order,
                        },
                    );
                    passkey.split_notice = None;
                }
                register.append_passkey_event(
                    cap,
                    IdentityEventKind::PasskeyRemovalRequested {
                        passkey: ordinal,
                        effective_at: running.effective_at,
                    },
                    "passkey-removal-requested",
                )?;
                return Ok(running);
            }
            let remains = register.passkeys.get(&cap.subject).is_some_and(|set| {
                set.passkeys.iter().any(|(other, passkey)| {
                    *other != ordinal
                        && passkey.is_live(now)
                        && passkey.removal.is_none()
                        && !passkey.removal_held_back
                })
            });
            if !remains {
                return refused(PasskeyRefusal::Last);
            }
            let order = target.next_act_order()?;
            let removal = PasskeyRemoval {
                requested_at: now,
                effective_at: now.saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS),
                started_order: order,
            };
            register.require_sequence_headroom(1)?;
            if let Some(passkey) = register
                .passkeys
                .get_mut(&cap.subject)
                .and_then(|set| set.passkeys.get_mut(&ordinal))
            {
                passkey.removal = Some(removal);
                passkey.removal_acts.insert(
                    requested_through,
                    PasskeyRemovalAct {
                        kind: PasskeyRemovalActKind::Request,
                        at: now,
                        order,
                    },
                );
                passkey.split_notice = None;
            }
            register.append_passkey_event(
                cap,
                IdentityEventKind::PasskeyRemovalRequested {
                    passkey: ordinal,
                    effective_at: removal.effective_at,
                },
                "passkey-removal-requested",
            )?;
            Ok(removal)
        })
    }

    /// Cancel a removal that has not taken effect, confirmed with any other sign-in method: the
    /// RataHQ provider sign-in, or another passkey that is not new.
    pub fn cancel_passkey_removal(
        &mut self,
        cap: &SubjectCapability,
        ordinal: u64,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            register.require_core_session(cap, "cancel-passkey-removal")?;
            register.require_step_up(cap, StepUpAction::CancelPasskeyRemoval)?;
            if let Some(confirmed_by) = cap.step_up.passkey() {
                if register
                    .live_passkey(&cap.subject, confirmed_by, now)?
                    .is_new(now)
                {
                    return refused(PasskeyRefusal::New);
                }
                if confirmed_by == ordinal {
                    return refused(PasskeyRefusal::SamePasskey);
                }
            }
            let target = register.live_passkey(&cap.subject, ordinal, now)?;
            if target.removal.is_none() && !target.removal_held_back {
                return refused(PasskeyRefusal::NoRemoval);
            }
            let through = cap
                .binding()
                .cloned()
                .ok_or(IdentityError::SubjectMismatch {
                    action: "cancel-passkey-removal",
                    reason: "a sign-in binding is required",
                })?;
            let order = target.next_act_order()?;
            register.require_sequence_headroom(1)?;
            if let Some(set) = register.passkeys.get_mut(&cap.subject) {
                if let Some(passkey) = set.passkeys.get_mut(&ordinal) {
                    passkey.removal = None;
                    passkey.removal_held_back = false;
                    passkey.removal_acts.insert(
                        through,
                        PasskeyRemovalAct {
                            kind: PasskeyRemovalActKind::Cancel,
                            at: now,
                            order,
                        },
                    );
                    passkey.split_notice = None;
                }
                // Cancelling another key's removal leaves a usable key without a removal, so any
                // held-back removal now runs with a full 72 hours.
                Self::release_held_back_removals(set, now, false);
            }
            register.append_passkey_event(
                cap,
                IdentityEventKind::PasskeyRemovalCancelled { passkey: ordinal },
                "passkey-removal-cancelled",
            )
        })
    }

    /// Follow only current merges. An earlier split may have returned a
    /// duplicate's pending replacement to a separate account.
    fn merged_replacements(&self, subject: &SubjectId) -> Vec<SubjectId> {
        let mut pending = vec![subject.clone()];
        let mut seen = BTreeSet::from([subject.clone()]);
        let mut replacements = Vec::new();
        while let Some(owner) = pending.pop() {
            for case in self.indexes.merges_into(&owner) {
                let Some(merge) = self.merges.get(case) else {
                    continue;
                };
                // On restore the list ends rebound access before adjudicators
                // repeat a split. The departure must already respect that split.
                if merge.rebound_access_ended || merge.split_repaired_by.is_some() {
                    continue;
                }
                let duplicate = &merge.duplicate;
                if matches!(self.persons.get(duplicate).map(|p| &p.disposition),
                    Some(PersonDisposition::Superseded { continuing }) if continuing == &owner)
                    && seen.insert(duplicate.clone())
                {
                    pending.push(duplicate.clone());
                    if self
                        .passkeys
                        .get(duplicate)
                        .is_some_and(|set| set.replacement_due)
                    {
                        replacements.push(duplicate.clone());
                    }
                }
            }
        }
        replacements
    }

    /// A replay of an old departure must leave a returning person's new account alone.
    pub(super) fn has_departing_passkeys(&self, membership: &MembershipRecord) -> bool {
        self.is_ratahq_application(&membership.application)
            && (self.passkeys.contains_key(&membership.subject)
                || !self.merged_replacements(&membership.subject).is_empty())
            && !self.memberships_of(&membership.subject).any(|other| {
                other.membership_id != membership.membership_id
                    && other.state.admits_attach_or_restore_binding()
                    && self.is_ratahq_application(&other.application)
            })
    }

    /// `duplicate` left the RataHQ account they had before a merge, as the list says, and the
    /// split separates them again: their pending replacement ends, as at that departure.
    pub(super) fn end_departed_replacements(&mut self, duplicate: &SubjectId) {
        if self.memberships_of(duplicate).any(|held| {
            held.state.admits_attach_or_restore_binding()
                && self.is_ratahq_application(&held.application)
        }) {
            return;
        }
        for person in self
            .merged_replacements(duplicate)
            .into_iter()
            .chain([duplicate.clone()])
        {
            if self
                .passkeys
                .get(&person)
                .is_some_and(|set| set.replacement_due)
                && let Some(removed) = self.passkeys.remove(&person)
            {
                self.indexes.forget_passkeys(&removed);
            }
        }
    }

    /// When a recovery or return runs during an open leave, clear the leave's saved passkeys
    /// and remember that one replacement is due if (and only if) the leave is later cancelled.
    /// A finished leave clears `ended_passkeys` and leaves nothing.
    pub(super) fn clear_departure_passkeys_for_recovery(&mut self, subject: &SubjectId, now: u64) {
        let affected: Vec<MembershipId> = self
            .memberships
            .sorted_iter()
            .filter(|(_, row)| {
                row.departure
                    .as_ref()
                    .is_some_and(|d| d.ended_passkeys.contains_key(subject))
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in affected {
            if let Some(departure) = self
                .memberships
                .get_mut(&id)
                .and_then(|row| row.departure.as_mut())
            {
                let leave_time = departure.started_at.unwrap_or(now);
                let had_usable_or_due = departure
                    .ended_passkeys
                    .get(subject)
                    .is_some_and(|set| set.replacement_due || set.has_live(leave_time));
                if had_usable_or_due {
                    if let Some(set) = departure.ended_passkeys.get_mut(subject) {
                        set.passkeys.clear();
                        set.replacement_due = true;
                    }
                } else {
                    departure.ended_passkeys.remove(subject);
                }
            }
        }
    }

    /// Clear any kept expired passkey records on `subject` during recovery/return when no usable
    /// passkey was live, without granting a new replacement if none was already due.
    pub(super) fn drop_expired_passkeys_for_recovery(&mut self, subject: &SubjectId, now: u64) {
        let Some(mut set) = self.passkeys.remove(subject) else {
            return;
        };
        if set.has_live(now) {
            self.passkeys.insert(subject.clone(), set);
            return;
        }
        self.indexes.forget_passkeys(&set);
        if set.replacement_due {
            set.passkeys.clear();
            self.passkeys.insert(subject.clone(), set);
        }
    }

    /// Drop any already-expired passkeys saved on `membership`'s open departure whose removal
    /// cannot be undone by a standing merge, once the departure start time `at` is known.
    pub(super) fn prune_expired_departure_passkeys(&mut self, membership: &MembershipId, at: u64) {
        let owners: Vec<SubjectId> = self
            .memberships
            .get(membership)
            .and_then(|row| row.departure.as_ref())
            .map(|d| d.ended_passkeys.keys().cloned().collect())
            .unwrap_or_default();
        if owners.is_empty() {
            return;
        }
        let standing_by_owner: BTreeMap<SubjectId, Vec<StandingMergeGroup>> = owners
            .into_iter()
            .map(|owner| {
                let ended = self.standing_merge_ended_bindings_for_subject(&owner, None);
                (owner, ended)
            })
            .collect();
        if let Some(departure) = self
            .memberships
            .get_mut(membership)
            .and_then(|row| row.departure.as_mut())
        {
            let mut drop_owners = Vec::new();
            for (owner, set) in &mut departure.ended_passkeys {
                if set.passkeys.is_empty() {
                    continue;
                }
                let standing_merges = &standing_by_owner[owner];
                Self::trim_kept_expired_passkeys(set, at, standing_merges);
                if set.passkeys.is_empty() && !set.replacement_due {
                    drop_owners.push(owner.clone());
                }
            }
            for owner in drop_owners {
                departure.ended_passkeys.remove(&owner);
            }
        }
    }

    /// End every passkey of `subject`, including one whose removal was pending.
    ///
    /// Kept expired-removal records of a person merged into `subject` STAY under that merged
    /// person when `subject` returns or leaves: a later split may establish they are another
    /// person, and the act of one person must not end the key of another. (Later erasure covers
    /// such records.) On a departure, returns the sets that this call itself removed so an open
    /// leave can remember them in case a split cancels it.
    pub(super) fn end_passkeys(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        end: PasskeyEnd<'_>,
    ) -> Result<BTreeMap<SubjectId, PasskeySet>, IdentityError> {
        let mut ended = BTreeMap::new();
        if matches!(end, PasskeyEnd::Departure(_)) {
            for duplicate in self.merged_replacements(subject) {
                if let Some(mut set) = self.passkeys.remove(&duplicate) {
                    self.indexes.forget_passkeys(&set);
                    if set.passkeys.is_empty() {
                        ended.insert(duplicate, set);
                    } else {
                        // Preserve kept expired-removal records under the merged person while
                        // saving only the empty replacement_due stub on the departure.
                        let stub = PasskeySet {
                            user_handle: set.user_handle.clone(),
                            next_ordinal: set.next_ordinal,
                            replacement_due: true,
                            passkeys: BTreeMap::new(),
                        };
                        set.replacement_due = false;
                        self.indexes.record_passkeys(&duplicate, &set);
                        self.passkeys.insert(duplicate.clone(), set);
                        ended.insert(duplicate, stub);
                    }
                }
            }
        } else if let PasskeyEnd::Recovery(_, now) = end {
            self.clear_departure_passkeys_for_recovery(subject, now);
        }
        let Some(mut set) = self.passkeys.remove(subject) else {
            return Ok(ended);
        };
        self.indexes.forget_passkeys(&set);
        let reason_class = match end {
            PasskeyEnd::Departure(_) if set.replacement_due || set.passkeys.is_empty() => {
                ended.insert(subject.clone(), set);
                return Ok(ended);
            }
            PasskeyEnd::Departure(reason) => {
                ended.insert(subject.clone(), set);
                reason
            }
            PasskeyEnd::Recovery(reason, now) => {
                // Preserve the device handle and never reuse a credential ordinal.
                let due = set.replacement_due || set.has_live(now);
                set.passkeys.clear();
                set.replacement_due = due;
                if due {
                    self.passkeys.insert(subject.clone(), set);
                }
                reason
            }
        };
        self.append(
            cap,
            IdentityEventKind::PasskeysEnded,
            EventRefs {
                subject: Some(subject.clone()),
                ..EventRefs::default()
            },
            reason_class,
            DependencyFence::NONE,
        )?;
        Ok(ended)
    }

    fn append_passkey_event(
        &mut self,
        cap: &SubjectCapability,
        kind: IdentityEventKind,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        self.append(
            &cap.role,
            kind,
            EventRefs {
                subject: Some(cap.subject.clone()),
                ..EventRefs::default()
            },
            reason_class,
            DependencyFence::NONE,
        )
    }
}

/// The actions a new passkey may not confirm yet.
fn waits_when_new(action: StepUpAction) -> bool {
    matches!(
        action,
        StepUpAction::RemovePasskey | StepUpAction::CancelPasskeyRemoval
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;
    use ratahq_passkey::{PasskeySite, UseOutcome};
    use ratahq_test_idp::passkey::SoftwarePasskey;

    use super::{super::test_support::*, *};
    use crate::{
        passkey::NEW_PASSKEY_WAIT_SECONDS,
        provider_verify::test_tokens::{NOW, route_config, valid_ed_token},
    };

    const HANDLE: [u8; 16] = [7; 16];
    /// A minute after the first passkey stopped being new.
    const SETTLED: u64 = NOW + NEW_PASSKEY_WAIT_SECONDS + 60;

    /// Alice (and Bob) sign in to RataHQ itself.
    fn core_register() -> RegisterHarness {
        let mut register = register();
        register
            .register_ratahq_core_provider_route(
                &policy(),
                &tenant_one(),
                route_config(APP_A, "primary"),
            )
            .unwrap();
        login_settled(&mut register, "alice", "sub-alice");
        login_settled(&mut register, "bob", "sub-bob");
        register
    }

    fn first(register: &mut RegisterHarness, device: &mut SoftwarePasskey) -> u64 {
        let cap = alice_stepped_up(register, StepUpAction::AddPasskey);
        register
            .add_passkey_when(true, &cap, &new_passkey(device, HANDLE), "phone", NOW)
            .unwrap()
    }

    /// Confirm `action` with `device`, as the service does.
    fn confirm(
        register: &mut RegisterHarness,
        device: &mut SoftwarePasskey,
        action: StepUpAction,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        confirm_through(register, "sub-alice", device, action, now)
    }

    fn confirm_through(
        register: &mut RegisterHarness,
        sub: &str,
        device: &mut SoftwarePasskey,
        action: StepUpAction,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        let site = PasskeySite::new(ORIGIN).unwrap();
        let cap = register
            .login_session_capability(fresh_login(register, APP_A, sub), NOW)
            .unwrap();
        let offered = register.passkeys_for(&cap, action, now)?;
        let (options, pending) = site.start_use(&offered).unwrap();
        let answer = device.get(&options);
        match site.finish_use(pending, &answer, &offered) {
            Ok(UseOutcome::Verified(used)) => {
                register.step_up_with_passkey(cap, &used, action, now)
            }
            other => panic!("the use was not verified: {other:?}"),
        }
    }

    fn second(
        register: &mut RegisterHarness,
        with: &mut SoftwarePasskey,
        device: &mut SoftwarePasskey,
        now: u64,
    ) -> u64 {
        let cap = confirm(register, with, StepUpAction::AddPasskey, now).unwrap();
        register
            .add_passkey(&cap, &new_passkey(device, HANDLE), "laptop", now)
            .unwrap()
    }

    fn refusal<T: std::fmt::Debug>(result: Result<T, IdentityError>) -> PasskeyRefusal {
        match result.unwrap_err() {
            IdentityError::PasskeyRefused { refusal } => refusal,
            other => panic!("not a passkey refusal: {other:?}"),
        }
    }

    fn numbers(register: &RegisterHarness, now: u64) -> Vec<u64> {
        register
            .subject_passkeys(&alice_cap(register), now)
            .unwrap()
            .into_iter()
            .map(|(ordinal, _)| ordinal)
            .collect()
    }

    fn recovery_with_passkeys() -> RegisterHarness {
        let mut register = core_register();
        let shown = alice_enrols(&mut register, 3);
        let mut phone = device(1);
        first(&mut register, &mut phone);
        second(&mut register, &mut phone, &mut device(2), SETTLED);
        let code = register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        assert_eq!(code.class(), SubjectSessionClass::RightsRecovery);
        assert!(register.passkey_addition(&code, SETTLED).is_err());
        register
    }

    #[test]
    fn only_a_completed_recovery_ends_passkeys_and_allows_one_replacement() {
        let mut register = recovery_with_passkeys();
        let alice = subject("alice");
        let before = register.passkeys.get(&alice).unwrap().clone();
        assert_eq!(before.passkeys.len(), 2);
        assert!(
            register
                .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE - 1)
                .is_err()
        );
        assert_eq!(register.passkeys.get(&alice), Some(&before));
        let mut contested = rows_roundtrip(&register);
        let login = contested
            .login_session_capability(fresh_login(&contested, APP_A, "sub-alice"), NOW)
            .unwrap();
        contested
            .contest_recovery(&login, RECOVERY_BEGUN_AT + 1)
            .unwrap();
        assert!(
            contested
                .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
                .is_err()
        );
        assert_eq!(contested.passkeys.get(&alice), Some(&before));
        register
            .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
            .unwrap();
        register.register = rows_roundtrip(&register);
        let empty = register.passkeys.get(&alice).unwrap();
        assert!(empty.passkeys.is_empty());
        assert_eq!(empty.next_ordinal, before.next_ordinal);
        for key in before.passkeys.values() {
            assert!(
                register
                    .indexes
                    .passkey_holder(&key.credential_id)
                    .is_none()
            );
        }
        assert_eq!(
            register
                .events()
                .iter()
                .filter(|e| matches!(e.kind, IdentityEventKind::PasskeysEnded))
                .count(),
            1
        );
        for action in [
            StepUpAction::Leave,
            StepUpAction::Link,
            StepUpAction::Unlink,
            StepUpAction::RecoveryCodes,
            StepUpAction::CreateGrant,
            StepUpAction::AddPasskey,
        ] {
            register
                .check_sign_in_confirms(&alice_cap(&register), action, NOW)
                .unwrap();
            alice_stepped_up(&register, action);
        }
        let add = alice_stepped_up(&register, StepUpAction::AddPasskey);
        assert!(
            register
                .passkey_addition(&alice_cap(&register), NOW)
                .is_err()
        );
        assert_eq!(
            register.passkey_addition(&add, NOW).unwrap().user_handle,
            Some(HANDLE)
        );
        assert!(
            register
                .passkey_addition(&add, NOW + crate::subject::STEP_UP_MAX_AGE_SECONDS + 1)
                .is_err()
        );
        let mut replacement = device(3);
        assert_eq!(
            register.add_passkey_when(
                false,
                &add,
                &new_passkey(&mut replacement, HANDLE),
                "replacement",
                NOW
            ),
            Ok(3)
        );
        assert!(register.passkey_addition(&add, NOW).is_err());
        assert!(
            register
                .check_sign_in_confirms(&alice_cap(&register), StepUpAction::AddPasskey, NOW)
                .is_err()
        );
        assert_eq!(
            second(&mut register, &mut replacement, &mut device(4), SETTLED),
            4
        );
    }

    #[test]
    fn a_recovery_without_passkeys_does_not_authorize_first_enrolment() {
        let mut register = core_register();
        let shown = alice_enrols(&mut register, 3);
        register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        register
            .complete_recovery(&adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
        let add = alice_stepped_up(&register, StepUpAction::AddPasskey);
        assert!(!register.replacement_after_recovery(&add));
        assert_eq!(
            refusal(register.require_passkey_addition(&add, false, NOW)),
            PasskeyRefusal::FirstPasskey
        );
        if !FIRST_PASSKEY_BY_SIGN_IN {
            assert_eq!(
                refusal(register.check_sign_in_confirms(&add, StepUpAction::AddPasskey, NOW)),
                PasskeyRefusal::FirstPasskey
            );
        }
        assert!(
            !register
                .events()
                .iter()
                .any(|e| matches!(e.kind, IdentityEventKind::PasskeysEnded))
        );
    }

    #[test]
    fn a_recovered_set_stays_with_its_person_across_merge_and_split_and_ends_on_leave() {
        let mut register = recovery_with_passkeys();
        let alice = subject("alice");
        register
            .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
            .unwrap();
        let mut leaving = rows_roundtrip(&register);
        let leave = alice_stepped_up(&leaving, StepUpAction::Leave);
        leaving
            .leave_application(&leave, &alice, &application(APP_A))
            .unwrap();
        assert!(!rows_roundtrip(&leaving).passkeys.contains_key(&alice));

        settled_person(&mut register, "carol", APP_B, "user-carol");
        register
            .open_resolution_case(
                &adjudicator(),
                &alice,
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let record = register
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case("case-merge"),
                    continuing: subject("carol"),
                    duplicate: alice.clone(),
                    rebind: BTreeSet::new(),
                },
            )
            .unwrap();
        register.register = rows_roundtrip(&register);
        register
            .split_merge_at(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: record.case,
                    assignments: record
                        .memberships
                        .into_iter()
                        .map(|m| {
                            (
                                m.origin_membership,
                                SplitAssignment::AssignTo {
                                    subject: alice.clone(),
                                },
                            )
                        })
                        .collect(),
                },
                NOW,
                None,
                &BTreeMap::new(),
            )
            .unwrap();
        let after = rows_roundtrip(&register);
        assert!(after.passkeys.get(&alice).unwrap().passkeys.is_empty());
        assert!(!after.passkeys.contains_key(&subject("carol")));
    }

    #[test]
    fn a_sign_in_adds_the_first_passkey_only_under_the_test_setting() {
        let mut register = core_register();
        let cap = alice_stepped_up(&register, StepUpAction::AddPasskey);
        let new = new_passkey(&mut device(1), HANDLE);
        assert_eq!(
            refusal(register.add_passkey_when(false, &cap, &new, "phone", NOW)),
            PasskeyRefusal::FirstPasskey
        );
        // The setting still needs the fresh sign-in for this one action.
        for cap in [
            alice_cap(&register),
            alice_stepped_up(&register, StepUpAction::Link),
        ] {
            assert_eq!(
                register
                    .add_passkey_when(true, &cap, &new, "phone", NOW)
                    .unwrap_err(),
                step_up_required("add-passkey")
            );
        }
        assert_eq!(
            register.add_passkey_when(true, &cap, &new, "phone", NOW),
            Ok(1)
        );
        assert_eq!(numbers(&register, NOW), [1]);
    }

    #[test]
    fn recovery_rule_requires_a_core_session_and_fresh_core_login() {
        use crate::provider_verify::test_tokens as tokens;
        let mut register = recovery_with_passkeys();
        let alice = subject("alice");
        register
            .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
            .unwrap();
        let mut route = route_config(APP_A, "application");
        route.client_id = "application-client".to_owned();
        route.keys = vec![tokens::ed_pinned("application-key", 22)];
        register
            .register_provider_route(&policy(), &tenant_one(), route)
            .unwrap();
        let login = |register: &IdentityRegister| {
            let mut claims = tokens::claims("sub-other");
            claims["aud"] = serde_json::json!("application-client");
            register
                .verify_provider_login(
                    &application(APP_A),
                    &ProviderRouteId::new("application").unwrap(),
                    &tokens::ed_token(&tokens::ed_header("application-key"), &claims, 22),
                    &login_expectation(),
                )
                .unwrap()
        };
        let link = alice_stepped_up(&register, StepUpAction::Link);
        let other = login(&register);
        register
            .link_binding_from_login(&link, &alice, other, NOW)
            .unwrap();
        let before = register.register.clone();
        let session = || {
            register
                .login_session_capability(login(&register), NOW)
                .unwrap()
        };
        assert!(!register.is_ratahq_core_session(&session()));
        for action in [
            StepUpAction::Leave,
            StepUpAction::Link,
            StepUpAction::Unlink,
            StepUpAction::RecoveryCodes,
            StepUpAction::CreateGrant,
            StepUpAction::AddPasskey,
            StepUpAction::CancelPasskeyRemoval,
        ] {
            assert!(matches!(
                register.check_sign_in_confirms(&session(), action, NOW),
                Err(IdentityError::SubjectMismatch { .. })
            ));
            assert!(!register.step_up_counts(
                &session(),
                StepUp {
                    action,
                    authenticated_at: NOW,
                    passkey: None,
                    account: None
                },
                NOW
            ));
            assert!(
                register
                    .step_up(session(), login(&register), action, STEP_UP_STARTED, NOW)
                    .is_err()
            );
            assert!(
                register
                    .step_up(
                        session(),
                        fresh_login(&register, APP_A, "sub-alice"),
                        action,
                        STEP_UP_STARTED,
                        NOW
                    )
                    .is_err()
            );
            assert!(
                register
                    .step_up(
                        alice_cap(&register),
                        login(&register),
                        action,
                        STEP_UP_STARTED,
                        NOW
                    )
                    .is_err()
            );
            alice_stepped_up(&register, action);
        }
        assert_whole_state_eq(&before, &register);
    }

    #[test]
    fn recovery_rule_departure_erases_the_merged_persons_empty_set() {
        let mut register = recovery_with_passkeys();
        let alice = subject("alice");
        register
            .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
            .unwrap();
        let bob = subject("bob");
        register
            .open_resolution_case(
                &adjudicator(),
                &alice,
                case("merge-case"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "review",
            )
            .unwrap();
        let merge = register
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case("merge-case"),
                    continuing: bob.clone(),
                    duplicate: alice.clone(),
                    rebind: BTreeSet::new(),
                },
            )
            .unwrap();
        let assignments = merge
            .memberships
            .into_iter()
            .map(|entry| {
                let subject = entry.origin_subject;
                let assignment = if subject == bob {
                    SplitAssignment::RemainsWith { subject }
                } else {
                    SplitAssignment::AssignTo { subject }
                };
                (entry.origin_membership, assignment)
            })
            .collect();
        let split = SplitAuthorization {
            case: case("split-case"),
            merge_case: merge.case,
            assignments,
        };
        let leave = |register: &mut IdentityRegister| {
            let login = || fresh_login(register, APP_A, "sub-bob");
            let session = register.login_session_capability(login(), NOW).unwrap();
            let cap = register
                .step_up(session, login(), StepUpAction::Leave, STEP_UP_STARTED, NOW)
                .unwrap();
            register
                .leave_application(&cap, &bob, &application(APP_A))
                .unwrap();
        };
        let mut separate = rows_roundtrip(&register);
        separate
            .split_merge_at(&adjudicator(), split.clone(), NOW, None, &BTreeMap::new())
            .unwrap();
        leave(&mut separate);
        assert!(rows_roundtrip(&separate).passkeys.contains_key(&alice));

        // A backup from before the split loads the listed split fence
        // before replaying the continuing person's later departure.
        let mut listed = rows_roundtrip(&register);
        let membership = listed
            .pair_reserving_membership(&bob, &application(APP_A))
            .unwrap()
            .membership_id
            .clone();
        listed
            .end_listed_split_access(&policy(), &split.merge_case, NOW, &BTreeMap::new())
            .unwrap();
        let mut listed = rows_roundtrip(&listed);
        assert!(
            listed
                .reapply_departure(
                    test_bootstrap(),
                    crate::domain::ActorRef::new("removals-list").unwrap(),
                    &membership,
                    DepartureStage::Left,
                )
                .unwrap()
        );
        let mut listed = rows_roundtrip(&listed);
        assert_eq!(listed.passkeys.get(&alice), register.passkeys.get(&alice));
        // The repeated split knows from the list who left. Only alice's own departure ends her
        // pending replacement.
        let hers = split.assignments.keys().find(|id| {
            split.assignments[*id]
                == SplitAssignment::AssignTo {
                    subject: alice.clone(),
                }
        });
        for (left, kept) in [(&alice, false), (&bob, true)] {
            let evidence = SplitDepartureEvidence {
                relations: BTreeMap::from([(
                    hers.unwrap().clone(),
                    BTreeMap::from([("ab".repeat(32), BTreeSet::from([left.clone()]))]),
                )]),
                ..SplitDepartureEvidence::default()
            };
            let mut repeated = rows_roundtrip(&listed);
            repeated
                .split_merge_at(
                    &adjudicator(),
                    split.clone(),
                    NOW,
                    Some(&evidence),
                    &BTreeMap::new(),
                )
                .unwrap();
            assert_eq!(
                rows_roundtrip(&repeated).passkeys.contains_key(&alice),
                kept,
                "{left} left"
            );
        }
        listed
            .split_merge_at(
                &adjudicator(),
                split.clone(),
                NOW,
                Some(&SplitDepartureEvidence::default()),
                &BTreeMap::new(),
            )
            .unwrap();
        assert_eq!(
            rows_roundtrip(&listed).passkeys.get(&alice),
            register.passkeys.get(&alice)
        );

        let mut merged = rows_roundtrip(&register);
        leave(&mut merged);
        let mut restored = rows_roundtrip(&merged);
        assert!(!restored.passkeys.contains_key(&alice));
        restored
            .split_merge_at(&adjudicator(), split, NOW, None, &BTreeMap::new())
            .unwrap();
        assert!(!rows_roundtrip(&restored).passkeys.contains_key(&alice));
    }

    #[test]
    fn only_a_leave_that_stands_erases_the_empty_set_at_a_repeated_split() {
        let mut register = recovery_with_passkeys();
        let (alice, bob) = (subject("alice"), subject("bob"));
        register
            .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
            .unwrap();
        let split = merge_into(&mut register, "bob", "alice", "sub-alice");
        let left = register
            .pair_reserving_membership(&bob, &application(APP_A))
            .unwrap()
            .membership_id
            .clone();
        register
            .end_listed_split_access(&policy(), &split.merge_case, NOW, &BTreeMap::new())
            .unwrap();
        register
            .reapply_departure(
                test_bootstrap(),
                ActorRef::new("removals-list").unwrap(),
                &left,
                DepartureStage::Left,
            )
            .unwrap();
        let leave = register
            .membership(&left)
            .unwrap()
            .departure_id()
            .unwrap()
            .to_owned();
        let hers = split
            .assignments
            .iter()
            .find(|(_, to)| matches!(to, SplitAssignment::AssignTo { .. }))
            .unwrap()
            .0;
        for stands in [false, true] {
            let evidence = SplitDepartureEvidence {
                own: stands.then(|| leave.clone()).into_iter().collect(),
                relations: BTreeMap::from([(
                    hers.clone(),
                    BTreeMap::from([(leave.clone(), BTreeSet::from([alice.clone()]))]),
                )]),
            };
            let mut repeated = rows_roundtrip(&register);
            repeated
                .split_merge_at(
                    &adjudicator(),
                    split.clone(),
                    NOW,
                    Some(&evidence),
                    &BTreeMap::new(),
                )
                .unwrap();
            let repeated = rows_roundtrip(&repeated);
            // Alice left, or she has her account and her pending replacement back.
            assert_eq!(repeated.passkeys.contains_key(&alice), !stands);
            assert_eq!(
                repeated
                    .pair_reserving_membership(&alice, &application(APP_A))
                    .is_some(),
                !stands
            );
        }
    }

    fn merge_with_rebound_login(register: &mut RegisterHarness) -> SplitAuthorization {
        merge_rebinding(register, "bob", "sub-bob")
    }

    fn merge_rebinding(
        register: &mut RegisterHarness,
        person: &str,
        sub: &str,
    ) -> SplitAuthorization {
        merge_into(register, "alice", person, sub)
    }

    /// `person` is merged into `continuing` by mistake with the sign-in `sub`.
    fn merge_into(
        register: &mut RegisterHarness,
        continuing: &str,
        person: &str,
        sub: &str,
    ) -> SplitAuthorization {
        let continuing = subject(continuing);
        let duplicate = subject(person);
        let login = |register: &IdentityRegister| {
            register
                .login_session_capability(fresh_login(register, APP_A, sub), NOW)
                .unwrap()
        };
        let original = login(register).binding().unwrap().clone();
        register
            .open_resolution_case(
                &adjudicator(),
                &duplicate,
                case(&format!("merge-{person}")),
                DuplicateRiskDecision::SuspectedDuplicate,
                "review",
            )
            .unwrap();
        let merge = register
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case(&format!("merge-{person}")),
                    continuing: continuing.clone(),
                    duplicate,
                    rebind: BTreeSet::from([original]),
                },
            )
            .unwrap();
        let assignments = merge
            .memberships
            .into_iter()
            .map(|entry| {
                let subject = entry.origin_subject;
                let assignment = if subject == continuing {
                    SplitAssignment::RemainsWith { subject }
                } else {
                    SplitAssignment::AssignTo { subject }
                };
                (entry.origin_membership, assignment)
            })
            .collect();
        SplitAuthorization {
            case: case(&format!("split-{person}")),
            merge_case: merge.case,
            assignments,
        }
    }

    /// The register after `split`: as such, ended by the removals list, and ended by it and then
    /// repeated. Each was loaded back from its rows.
    fn split_each_way(
        register: &IdentityRegister,
        split: &SplitAuthorization,
        now: u64,
    ) -> [IdentityRegister; 3] {
        let mut once = rows_roundtrip(register);
        once.split_merge_at(&adjudicator(), split.clone(), now, None, &BTreeMap::new())
            .unwrap();
        let mut listed = rows_roundtrip(register);
        listed
            .end_listed_split_access(&policy(), &split.merge_case, now, &BTreeMap::new())
            .unwrap();
        let listed = rows_roundtrip(&listed);
        let repeated = repeat_split(&listed, split, now);
        [rows_roundtrip(&once), listed, repeated]
    }

    fn repeat_split(
        listed: &IdentityRegister,
        split: &SplitAuthorization,
        now: u64,
    ) -> IdentityRegister {
        let mut repeated = rows_roundtrip(listed);
        repeated
            .split_merge_at(
                &adjudicator(),
                split.clone(),
                now,
                Some(&SplitDepartureEvidence::default()),
                &BTreeMap::new(),
            )
            .unwrap();
        rows_roundtrip(&repeated)
    }

    /// Whoever signs in with `sub` adds the replacement after a recovery.
    fn replace_through(register: &mut IdentityRegister, sub: &str, device: &mut SoftwarePasskey) {
        let cap = stepped_through(register, sub, StepUpAction::AddPasskey);
        assert!(register.replacement_after_recovery(&cap));
        register
            .add_passkey_when(false, &cap, &new_passkey(device, HANDLE), "new", NOW)
            .unwrap();
        assert!(!register.replacement_after_recovery(&cap));
    }

    fn stepped_through(
        register: &IdentityRegister,
        sub: &str,
        action: StepUpAction,
    ) -> SubjectCapability {
        stepped_through_at(register, sub, action, NOW)
    }

    fn fresh_login_at(
        register: &IdentityRegister,
        sub: &str,
        now: u64,
    ) -> crate::provider_verify::VerifiedProviderLogin {
        let mut claims = crate::provider_verify::test_tokens::claims(sub);
        claims["iat"] = serde_json::json!(now - 5);
        claims["exp"] = serde_json::json!(now + 300);
        claims["auth_time"] = serde_json::json!(now - 10);
        let token = crate::provider_verify::test_tokens::ed_token(
            &crate::provider_verify::test_tokens::ed_header(
                crate::provider_verify::test_tokens::ED_KID,
            ),
            &claims,
            7,
        );
        register
            .verify_provider_login(
                &application(APP_A),
                &ProviderRouteId::new("primary").unwrap(),
                &token,
                &crate::provider_verify::LoginExpectation {
                    now_unix_seconds: now,
                    ..login_expectation()
                },
            )
            .unwrap()
    }

    fn stepped_through_at(
        register: &IdentityRegister,
        sub: &str,
        action: StepUpAction,
        now: u64,
    ) -> SubjectCapability {
        let session = register
            .login_session_capability(fresh_login_at(register, sub, now), now)
            .unwrap();
        register
            .step_up(
                session,
                fresh_login_at(register, sub, now),
                action,
                now.saturating_sub(60),
                now,
            )
            .unwrap()
    }

    fn recovered_without_passkeys() -> RegisterHarness {
        let mut register = recovery_with_passkeys();
        register
            .complete_recovery(&adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
        register.register = rows_roundtrip(&register);
        register
    }

    #[test]
    fn a_split_gives_back_the_replacement_taken_through_added_or_twice_moved_access() {
        let alice = subject("alice");
        for twice_moved in [false, true] {
            let mut register = recovered_without_passkeys();
            let (split, sub) = if twice_moved {
                login_settled(&mut register, "carol", "sub-carol");
                let split = merge_into(&mut register, "carol", "bob", "sub-bob");
                merge_into(&mut register, "alice", "carol", "sub-bob");
                (split, "sub-bob")
            } else {
                let split = merge_with_rebound_login(&mut register);
                let cap = stepped_through(&register, "sub-bob", StepUpAction::Link);
                let login = fresh_login(&register, APP_A, "sub-linked");
                register
                    .link_binding_from_login(&cap, &alice, login, NOW)
                    .unwrap();
                (split, "sub-linked")
            };
            register.register = rows_roundtrip(&register);
            let mut phone = device(3);
            replace_through(&mut register, sub, &mut phone);
            for (way, mut after) in split_each_way(&register, &split, NOW)
                .into_iter()
                .enumerate()
            {
                assert!(
                    after
                        .login_session_capability(fresh_login(&after, APP_A, sub), NOW)
                        .is_err()
                );
                assert!(
                    after
                        .indexes
                        .passkey_holder(&phone.credential_id())
                        .is_none()
                );
                assert!(after.passkeys.get(&alice).unwrap().passkeys.is_empty());
                let mut hers = device(4);
                replace_through(&mut after, "sub-alice", &mut hers);
                // Repeating the listed split leaves the one she added herself.
                if way == 1 {
                    after = repeat_split(&after, &split, NOW);
                }
                assert_eq!(
                    rows_roundtrip(&after)
                        .indexes
                        .passkey_holder(&hers.credential_id()),
                    Some(&alice)
                );
            }
        }
    }

    #[test]
    fn a_split_revives_no_passkey_a_recovery_ended_and_keeps_the_last_later_one() {
        let alice = subject("alice");
        // A removal was pending when the recovery ended both passkeys.
        let mut register = core_register();
        let shown = alice_enrols(&mut register, 3);
        let mut old = device(1);
        let removed = first(&mut register, &mut old);
        let mut other = device(2);
        second(&mut register, &mut old, &mut other, NOW);
        let cap = confirm(
            &mut register,
            &mut other,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        register
            .request_passkey_removal(&cap, removed, SETTLED)
            .unwrap();
        register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        register
            .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
            .unwrap();
        let split = merge_with_rebound_login(&mut register);
        for after in split_each_way(&register, &split, SETTLED) {
            assert!(after.passkeys.get(&alice).unwrap().passkeys.is_empty());
            for ended in [&old, &other] {
                assert!(
                    after
                        .indexes
                        .passkey_holder(&ended.credential_id())
                        .is_none()
                );
            }
        }

        // The replacement came through the moved sign-in, and confirms the removal of the one
        // alice added next.
        let mut moved = device(3);
        replace_through(&mut register, "sub-bob", &mut moved);
        let hers = second(&mut register, &mut moved, &mut device(4), NOW);
        let cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut moved,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        register
            .request_passkey_removal(&cap, hers, SETTLED)
            .unwrap();
        for after in split_each_way(&register, &split, SETTLED) {
            let set = &after.passkeys.get(&alice).unwrap().passkeys;
            assert_eq!(set.keys().copied().collect::<Vec<_>>(), [hers]);
            assert_eq!(set.get(&hers).unwrap().removal, None);
            assert!(!after.replacement_after_recovery(&alice_cap(&after)));
        }
    }

    #[test]
    fn a_compromise_before_the_replacement_keeps_it_for_after_the_next_recovery() {
        let alice = subject("alice");
        let mut register = recovered_without_passkeys();
        let shown = alice_enrols(&mut register, 40);
        let split = merge_with_rebound_login(&mut register);
        let hers = alice_cap(&register).binding().unwrap().clone();
        register
            .record_compromise(&adjudicator(), &alice, "account-takeover")
            .unwrap();
        register.register = rows_roundtrip(&register);
        assert!(register.passkeys.get(&alice).unwrap().passkeys.is_empty());
        for sub in ["sub-alice", "sub-bob"] {
            assert!(
                register
                    .login_session_capability(fresh_login(&register, APP_A, sub), NOW)
                    .is_err()
            );
        }
        let mut refused = rows_roundtrip(&register);
        assert!(matches!(
            refused
                .split_merge(&adjudicator(), split.clone())
                .unwrap_err(),
            IdentityError::ControlNotCurrent { .. }
        ));
        assert_whole_state_eq(&refused, &register);

        // The list may end the access before the recovery, or the split follows it.
        for listed in [false, true] {
            let mut after = rows_roundtrip(&register);
            if listed {
                after
                    .end_listed_split_access(&policy(), &split.merge_case, NOW, &BTreeMap::new())
                    .unwrap();
                after = rows_roundtrip(&after);
            }
            after
                .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
                .unwrap();
            after = rows_roundtrip(&after);
            after
                .complete_recovery(&other_adjudicator(), &alice, AFTER_QUARANTINE)
                .unwrap();
            let membership = after.binding(&hers).unwrap().membership_id.clone();
            after
                .transition_membership(
                    &adjudicator(),
                    &membership,
                    MembershipTransition::Reactivate,
                    "post-recovery",
                )
                .unwrap();
            after
                .transition_binding(
                    &adjudicator(),
                    &hers,
                    BindingTransition::Restore,
                    "post-recovery",
                )
                .unwrap();
            let mut after = if listed {
                repeat_split(&after, &split, NOW)
            } else {
                let [once, ..] = split_each_way(&after, &split, NOW);
                once
            };
            assert!(
                after
                    .login_session_capability(fresh_login(&after, APP_A, "sub-bob"), NOW)
                    .is_err()
            );
            replace_through(&mut after, "sub-alice", &mut device(5));
        }
    }

    #[test]
    fn replacement_chain_survives_device_changes_and_splits() {
        for next_login in ["sub-bob", "sub-carol", "sub-alice"] {
            let mut register = recovery_with_passkeys();
            let alice = subject("alice");
            register
                .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
                .unwrap();
            let mut splits = vec![merge_with_rebound_login(&mut register)];
            if next_login == "sub-carol" {
                login_settled(&mut register, "carol", next_login);
                splits.push(merge_rebinding(&mut register, "carol", next_login));
            }
            let login = || fresh_login(&register, APP_A, "sub-bob");
            let session = register.login_session_capability(login(), NOW).unwrap();
            let cap = register
                .step_up(
                    session,
                    login(),
                    StepUpAction::AddPasskey,
                    STEP_UP_STARTED,
                    NOW,
                )
                .unwrap();
            let mut old = device(3);
            let mut new = device(4);
            let original = register
                .add_passkey(&cap, &new_passkey(&mut old, HANDLE), "original", NOW)
                .unwrap();
            register.register = rows_roundtrip(&register);
            let add = confirm_through(
                &mut register,
                next_login,
                &mut old,
                StepUpAction::AddPasskey,
                NOW,
            )
            .unwrap();
            let next = register
                .add_passkey(&add, &new_passkey(&mut new, HANDLE), "next", NOW)
                .unwrap();
            let remove = confirm_through(
                &mut register,
                next_login,
                &mut new,
                StepUpAction::RemovePasskey,
                SETTLED,
            )
            .unwrap();
            let at = register
                .request_passkey_removal(&remove, original, SETTLED)
                .unwrap()
                .effective_at;
            assert_eq!(numbers(&register, at), [next]);
            for listed in [false, true] {
                let mut restored = rows_roundtrip(&register);
                for (index, split) in splits.iter().enumerate() {
                    if listed {
                        restored
                            .end_listed_split_access(
                                &policy(),
                                &split.merge_case,
                                at,
                                &BTreeMap::new(),
                            )
                            .unwrap();
                    } else {
                        restored
                            .split_merge_at(
                                &adjudicator(),
                                split.clone(),
                                at,
                                None,
                                &BTreeMap::new(),
                            )
                            .unwrap();
                    }
                    restored = rows_roundtrip(&restored);
                    let add = alice_stepped_up(&restored, StepUpAction::AddPasskey);
                    if next_login == "sub-alice" || index + 1 < splits.len() {
                        assert!(!restored.replacement_after_recovery(&add));
                        assert!(restored.passkey_addition(&add, NOW).is_err());
                        assert_eq!(restored.subject_passkeys(&add, at).unwrap()[0].0, next);
                    } else {
                        assert!(restored.replacement_after_recovery(&add));
                        assert_eq!(
                            restored.add_passkey(
                                &add,
                                &new_passkey(&mut device(5), HANDLE),
                                "replacement",
                                NOW
                            ),
                            Ok(next + 1)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn recovery_rule_split_restores_the_replacement_after_a_rebound_login() {
        let mut register = recovery_with_passkeys();
        let alice = subject("alice");
        register
            .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
            .unwrap();
        let split = merge_with_rebound_login(&mut register);
        let login = || fresh_login(&register, APP_A, "sub-bob");
        let session = register.login_session_capability(login(), NOW).unwrap();
        let cap = register
            .step_up(
                session,
                login(),
                StepUpAction::AddPasskey,
                STEP_UP_STARTED,
                NOW,
            )
            .unwrap();
        assert_eq!(
            register.add_passkey(
                &cap,
                &new_passkey(&mut device(3), HANDLE),
                "replacement",
                NOW
            ),
            Ok(3)
        );
        for listed in [false, true] {
            let mut restored = rows_roundtrip(&register);
            if listed {
                restored
                    .end_listed_split_access(&policy(), &split.merge_case, NOW, &BTreeMap::new())
                    .unwrap();
            } else {
                restored
                    .split_merge_at(&adjudicator(), split.clone(), NOW, None, &BTreeMap::new())
                    .unwrap();
            }
            let mut restored = rows_roundtrip(&restored);
            let add = alice_stepped_up(&restored, StepUpAction::AddPasskey);
            assert!(restored.replacement_after_recovery(&add));
            assert_eq!(
                restored.add_passkey(&add, &new_passkey(&mut device(4), HANDLE), "new", NOW),
                Ok(4)
            );
            assert!(!rows_roundtrip(&restored).replacement_after_recovery(&add));
        }
    }

    #[test]
    fn split_ends_only_passkeys_added_through_the_rebound_login() {
        let mut register = core_register();
        let alice = subject("alice");
        let split = merge_with_rebound_login(&mut register);
        let cap = register
            .step_up(
                register
                    .login_session_capability(fresh_login(&register, APP_A, "sub-bob"), NOW)
                    .unwrap(),
                fresh_login(&register, APP_A, "sub-bob"),
                StepUpAction::AddPasskey,
                STEP_UP_STARTED,
                NOW,
            )
            .unwrap();
        assert_eq!(cap.subject(), &alice);
        let mut phone = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut phone, HANDLE), "phone", NOW)
            .unwrap();
        let mut laptop = device(2);
        let retained = second(&mut register, &mut phone, &mut laptop, NOW);
        register.register = rows_roundtrip(&register);
        let before = register.passkeys.get(&alice).unwrap().clone();
        let cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let mut pending = rows_roundtrip(&register);
        let removal = pending
            .request_passkey_removal(&cap, retained, SETTLED)
            .unwrap();
        let mut fenced = rows_roundtrip(&pending);
        fenced
            .end_listed_split_access(&policy(), &split.merge_case, SETTLED, &BTreeMap::new())
            .unwrap();
        let fenced = rows_roundtrip(&fenced);
        assert!(
            fenced
                .login_session_capability(fresh_login(&fenced, APP_A, "sub-bob"), NOW)
                .is_err()
        );
        assert_eq!(fenced.passkeys.get(&alice).unwrap().passkeys.len(), 1);
        assert!(
            fenced
                .passkeys
                .get(&alice)
                .unwrap()
                .passkeys
                .contains_key(&retained)
        );
        let mut expired = rows_roundtrip(&pending);
        pending
            .split_merge_at(
                &adjudicator(),
                split.clone(),
                removal.effective_at - 1,
                None,
                &BTreeMap::new(),
            )
            .unwrap();
        assert!(
            pending.passkeys.get(&alice).unwrap().passkeys[&retained]
                .removal
                .is_none()
        );
        expired
            .split_merge_at(
                &adjudicator(),
                split.clone(),
                removal.effective_at,
                None,
                &BTreeMap::new(),
            )
            .unwrap();
        assert!(!expired.passkeys.contains_key(&alice));
        register
            .split_merge_at(&adjudicator(), split, SETTLED, None, &BTreeMap::new())
            .unwrap();
        assert_eq!(numbers(&register, NOW), [retained]);
        assert!(
            register
                .indexes
                .passkey_holder(&phone.credential_id())
                .is_none()
        );
        register.register = rows_roundtrip(&register);
        confirm(&mut register, &mut laptop, StepUpAction::Leave, SETTLED).unwrap();
        refused_with(
            restore_forged(&register, |snapshot| {
                snapshot["passkeys"]["alice"] = serde_json::to_value(before).unwrap();
            }),
            "passkey",
        );
    }

    /// Bob is merged into alice with his sign-in moved. Through it he links another, and through
    /// that one he enrols codes and adds a passkey. A split and a listed split end all of it.
    #[test]
    fn a_split_and_a_listed_split_end_a_passkey_added_through_a_linked_sign_in() {
        let mut register = core_register();
        let alice = subject("alice");
        let session = |register: &IdentityRegister, sub: &str| {
            register
                .login_session_capability(fresh_login(register, APP_A, sub), NOW)
                .unwrap()
        };
        let stepped = |register: &IdentityRegister, sub: &str, action| {
            register
                .step_up(
                    session(register, sub),
                    fresh_login(register, APP_A, sub),
                    action,
                    STEP_UP_STARTED,
                    NOW,
                )
                .unwrap()
        };
        let moved = session(&register, "sub-bob").binding().unwrap().clone();
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("bob"),
                case("merge-case"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "review",
            )
            .unwrap();
        let merge = register
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case("merge-case"),
                    continuing: alice.clone(),
                    duplicate: subject("bob"),
                    rebind: BTreeSet::from([moved]),
                },
            )
            .unwrap();
        let cap = stepped(&register, "sub-bob", StepUpAction::Link);
        let second = fresh_login(&register, APP_A, "sub-bob-second");
        let linked = register
            .link_binding_from_login(&cap, &alice, second, NOW)
            .unwrap();
        let cap = stepped(&register, "sub-bob-second", StepUpAction::RecoveryCodes);
        let membership = cap.membership().unwrap().clone();
        register
            .enroll_recovery_codes(&cap, &codes(9), NOW)
            .unwrap();
        let cap = stepped(&register, "sub-bob-second", StepUpAction::AddPasskey);
        let mut phone = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut phone, HANDLE), "phone", NOW)
            .unwrap();
        let pending = confirm(&mut register, &mut phone, StepUpAction::Leave, NOW)
            .unwrap()
            .step_up
            .recorded()
            .unwrap();
        assert!(register.step_up_counts(&alice_cap(&register), pending, NOW));

        let split = SplitAuthorization {
            case: case("split-case"),
            merge_case: merge.case,
            assignments: merge
                .memberships
                .into_iter()
                .map(|entry| {
                    let subject = entry.origin_subject;
                    let assignment = if subject == alice {
                        SplitAssignment::RemainsWith { subject }
                    } else {
                        SplitAssignment::AssignTo { subject }
                    };
                    (entry.origin_membership, assignment)
                })
                .collect(),
        };
        let ended = |register: &IdentityRegister| {
            let register = rows_roundtrip(register);
            assert_eq!(
                register.binding(&linked).unwrap().state,
                BindingState::Revoked
            );
            assert!(!register.passkeys.contains_key(&alice));
            assert!(
                register
                    .indexes
                    .passkey_holder(&phone.credential_id())
                    .is_none()
            );
            assert!(!register.recovery_codes.contains_key(&membership));
            let own = session(&register, "sub-alice");
            assert!(!register.step_up_counts(&own, pending, NOW));
            register
        };
        let mut once = rows_roundtrip(&register);
        once.split_merge(&adjudicator(), split.clone()).unwrap();
        ended(&once);

        let mut listed = rows_roundtrip(&register);
        listed
            .end_listed_split_access(&policy(), &split.merge_case, NOW, &BTreeMap::new())
            .unwrap();
        let mut listed = ended(&listed);
        listed
            .split_merge_at(
                &adjudicator(),
                split,
                NOW,
                Some(&SplitDepartureEvidence::default()),
                &BTreeMap::new(),
            )
            .unwrap();
        ended(&listed);
    }

    #[test]
    fn splitting_the_first_of_two_merges_ends_a_sign_in_the_second_moved_on() {
        // With and without what the register records about a merge and its sign-ins today.
        for recorded in [true, false] {
            let mut register = core_register();
            login_settled(&mut register, "carol", "sub-carol");
            let binding = |register: &IdentityRegister, sub: &str| {
                register
                    .login_session_capability(fresh_login(register, APP_A, sub), NOW)
                    .map(|cap| cap.binding().unwrap().clone())
            };
            let mut merge = |name: &str, continuing: &str, duplicate: &str| {
                register
                    .open_resolution_case(
                        &adjudicator(),
                        &subject(duplicate),
                        case(name),
                        DuplicateRiskDecision::SuspectedDuplicate,
                        "review",
                    )
                    .unwrap();
                let moved = binding(&register, "sub-bob").unwrap();
                register
                    .merge_persons(
                        &adjudicator(),
                        MergeAuthorization {
                            case: case(name),
                            continuing: subject(continuing),
                            duplicate: subject(duplicate),
                            rebind: BTreeSet::from([moved]),
                        },
                    )
                    .unwrap()
            };
            let first = merge("case-first", "alice", "bob");
            merge("case-second", "carol", "alice");
            let twice = binding(&register, "sub-bob").unwrap();
            let own = binding(&register, "sub-carol").unwrap();
            let cap = register
                .step_up(
                    register
                        .login_session_capability(fresh_login(&register, APP_A, "sub-bob"), NOW)
                        .unwrap(),
                    fresh_login(&register, APP_A, "sub-bob"),
                    StepUpAction::AddPasskey,
                    STEP_UP_STARTED,
                    NOW,
                )
                .unwrap();
            let carol = subject("carol");
            assert_eq!(cap.subject(), &carol);
            let mut phone = device(1);
            register
                .add_passkey_when(true, &cap, &new_passkey(&mut phone, HANDLE), "phone", NOW)
                .unwrap();
            if !recorded {
                register.test_forget_added_through();
            }

            let split = SplitAuthorization {
                case: case("case-split"),
                merge_case: first.case,
                assignments: first
                    .memberships
                    .into_iter()
                    .map(|entry| {
                        let subject = entry.origin_subject;
                        let assignment = if subject.as_str() == "alice" {
                            SplitAssignment::RemainsWith { subject }
                        } else {
                            SplitAssignment::AssignTo { subject }
                        };
                        (entry.origin_membership, assignment)
                    })
                    .collect(),
            };
            let ended = |register: &IdentityRegister| {
                let register = rows_roundtrip(register);
                assert_eq!(
                    register.binding(&twice).unwrap().state,
                    BindingState::Revoked
                );
                assert!(binding(&register, "sub-bob").is_err());
                assert!(!register.passkeys.contains_key(&carol));
                assert!(
                    register
                        .indexes
                        .passkey_holder(&phone.credential_id())
                        .is_none()
                );
                // Carol's own sign-in stays.
                assert_eq!(binding(&register, "sub-carol").as_ref(), Ok(&own));
                register
            };
            let mut once = rows_roundtrip(&register);
            once.split_merge(&adjudicator(), split.clone()).unwrap();
            ended(&once);

            // The later merge still stands when the listed split is replayed and repeated.
            let mut listed = rows_roundtrip(&register);
            listed
                .end_listed_split_access(&policy(), &split.merge_case, NOW, &BTreeMap::new())
                .unwrap();
            let mut listed = ended(&listed);
            listed
                .split_merge_at(
                    &adjudicator(),
                    split,
                    NOW,
                    Some(&SplitDepartureEvidence::default()),
                    &BTreeMap::new(),
                )
                .unwrap();
            assert_eq!(
                ended(&listed)
                    .person(&subject("bob"))
                    .unwrap()
                    .disposition(),
                &crate::person::PersonDisposition::Canonical
            );
        }
    }

    #[test]
    fn a_duplicate_person_with_passkeys_is_not_merged() {
        let mut register = core_register();
        first(&mut register, &mut device(1));
        let other = settled_person(&mut register, "carol", APP_B, "user-carol");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alice"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let authorization = MergeAuthorization {
            case: case("case-merge"),
            continuing: subject("carol"),
            duplicate: subject("alice"),
            rebind: std::collections::BTreeSet::new(),
        };
        assert!(matches!(
            register
                .merge_persons(&adjudicator(), authorization.clone())
                .unwrap_err(),
            IdentityError::MergeCaseRefused { .. }
        ));
        // It is the passkeys that stop it.
        let set = register.passkeys.remove(&subject("alice")).unwrap();
        register.indexes.forget_passkeys(&set);
        register
            .merge_persons(&adjudicator(), authorization)
            .unwrap();
        assert_eq!(
            register.membership(&other).unwrap().subject,
            subject("carol")
        );
    }

    #[test]
    fn leaving_ratahq_ends_passkeys_including_on_replay() {
        let mut register = core_register();
        let mut phone = device(1);
        first(&mut register, &mut phone);
        let alice = subject("alice");
        let product = register
            .join_existing("alice", APP_B, "user-alice")
            .unwrap()
            .0;
        register.leave_as(&alice, &application(APP_B)).unwrap();
        register.close_departure_as(&product).unwrap();
        let leave = confirm(&mut register, &mut phone, StepUpAction::Leave, SETTLED).unwrap();
        let membership = leave.membership().unwrap().clone();
        let credential = register.passkeys.get(&alice).unwrap().passkeys[&1]
            .credential_id
            .clone();
        let backup = serde_json::to_vec(&register.register).unwrap();
        let check = |register: &IdentityRegister| {
            assert!(!register.passkeys.contains_key(&alice));
            assert!(register.indexes.passkey_holder(&credential).is_none());
        };
        register
            .leave_application(&leave, &alice, &application(APP_A))
            .unwrap();
        check(&register);
        // An older writer could have saved the leave without deleting the keys (or recording
        // ended_passkeys on the departure).
        let mut stale = serde_json::to_value(&register.register).unwrap();
        stale["passkeys"] =
            serde_json::from_slice::<serde_json::Value>(&backup).unwrap()["passkeys"].clone();
        stale["memberships"][membership.as_str()]["departure"]
            .as_object_mut()
            .unwrap()
            .remove("ended_passkeys");
        let mut stale = IdentityRegister::restore(&serde_json::to_vec(&stale).unwrap()).unwrap();
        assert!(stale.departure_is_missing(&membership, DepartureStage::Left));
        assert!(
            stale
                .reapply_departure(
                    test_bootstrap(),
                    ActorRef::new("removals-list").unwrap(),
                    &membership,
                    DepartureStage::Left
                )
                .unwrap()
        );
        check(&stale);
        assert!(!stale.departure_is_missing(&membership, DepartureStage::Left));
        for stage in [DepartureStage::Left, DepartureStage::Closed] {
            let mut older = IdentityRegister::restore(&backup).unwrap();
            assert!(
                older
                    .reapply_departure(
                        test_bootstrap(),
                        ActorRef::new("removals-list").unwrap(),
                        &membership,
                        stage
                    )
                    .unwrap()
            );
            check(&older);
        }
    }

    #[test]
    fn replaying_a_closed_departure_spares_the_returning_persons_passkeys() {
        let mut register = core_register();
        let alice = subject("alice");
        let app = application(APP_A);
        let mut phone = device(1);
        first(&mut register, &mut phone);
        let leave = confirm(&mut register, &mut phone, StepUpAction::Leave, SETTLED).unwrap();
        let old = register.leave_application(&leave, &alice, &app).unwrap();
        register.close_departure_as(&old).unwrap();

        let (new, _) = register
            .join_existing("alice", APP_A, "returned-user")
            .unwrap();
        assert_ne!(old, new);
        // She has a RataHQ sign-in again. No command gives a returning person one yet, so a
        // sign-in through a product route is recorded here as one through RataHQ's.
        let core = fresh_login(&register, APP_A, "sub-alice")
            .sign_in_route()
            .clone();
        register
            .register_provider_route(&policy(), &tenant_one(), route_config(APP_A, "product"))
            .unwrap();
        let login = register
            .verify_provider_login(
                &app,
                &ProviderRouteId::new("product").unwrap(),
                &valid_ed_token("sub-alice"),
                &login_expectation(),
            )
            .unwrap();
        let cap = register.cap_for(&alice, Some(&app), SubjectSessionClass::Ordinary);
        let binding = register
            .link_binding_from_login(&cap, &alice, login, NOW)
            .unwrap();
        let mut linked = register.binding(&binding).unwrap().clone();
        linked.sign_in_route = Some(core);
        register.register.bindings.insert(binding, linked);
        let mut laptop = device(2);
        first(&mut register, &mut laptop);
        register.register = rows_roundtrip(&register);
        assert!(!register.departure_is_missing(&old, DepartureStage::Closed));
        assert!(
            !register
                .reapply_departure(
                    test_bootstrap(),
                    ActorRef::new("removals-list").unwrap(),
                    &old,
                    DepartureStage::Closed,
                )
                .unwrap()
        );
        confirm(&mut register, &mut laptop, StepUpAction::Leave, SETTLED).unwrap();
    }

    #[test]
    fn another_passkey_needs_an_existing_one() {
        let mut register = core_register();
        let (mut phone, mut laptop) = (device(1), device(2));
        first(&mut register, &mut phone);
        let by_sign_in = alice_stepped_up(&register, StepUpAction::AddPasskey);
        for setting in [false, true] {
            assert_eq!(
                register
                    .add_passkey_when(
                        setting,
                        &by_sign_in,
                        &new_passkey(&mut laptop, HANDLE),
                        "laptop",
                        NOW
                    )
                    .unwrap_err(),
                step_up_required("add-passkey")
            );
        }
        assert_eq!(second(&mut register, &mut phone, &mut laptop, NOW), 2);
        assert_eq!(numbers(&register, NOW), [1, 2]);
        let cap = confirm(&mut register, &mut phone, StepUpAction::AddPasskey, NOW).unwrap();
        assert_eq!(
            refusal(register.add_passkey(&cap, &new_passkey(&mut laptop, HANDLE), "again", NOW)),
            PasskeyRefusal::AlreadyAdded
        );
        for name in ["", "  ", "a\nb", &"n".repeat(65)] {
            assert_eq!(
                refusal(register.add_passkey(
                    &cap,
                    &new_passkey(&mut device(3), HANDLE),
                    name,
                    NOW
                )),
                PasskeyRefusal::Name
            );
        }
        for seed in 3..=10 {
            second(&mut register, &mut phone, &mut device(seed), NOW);
        }
        let cap = confirm(&mut register, &mut phone, StepUpAction::AddPasskey, NOW).unwrap();
        assert_eq!(
            refusal(register.passkey_addition(&cap, NOW)),
            PasskeyRefusal::Limit
        );
    }

    #[test]
    fn a_passkey_belongs_to_one_person() {
        let mut register = core_register();
        let mut phone = device(1);
        first(&mut register, &mut phone);
        let bob = register
            .step_up(
                register
                    .login_session_capability(fresh_login(&register, APP_A, "sub-bob"), NOW)
                    .unwrap(),
                fresh_login(&register, APP_A, "sub-bob"),
                StepUpAction::AddPasskey,
                STEP_UP_STARTED,
                NOW,
            )
            .unwrap();
        assert_eq!(
            refusal(register.add_passkey_when(
                true,
                &bob,
                &new_passkey(&mut phone, [8; 16]),
                "phone",
                NOW
            )),
            PasskeyRefusal::AlreadyAdded
        );
        assert_eq!(register.subject_passkeys(&bob, NOW).unwrap(), []);
    }

    #[test]
    fn a_product_sign_in_has_no_passkeys() {
        let mut register = register();
        login_settled_alice(&mut register);
        let cap = alice_stepped_up(&register, StepUpAction::AddPasskey);
        assert!(matches!(
            register.add_passkey_when(
                true,
                &cap,
                &new_passkey(&mut device(1), HANDLE),
                "phone",
                NOW
            ),
            Err(IdentityError::SubjectMismatch { .. })
        ));
        assert!(register.subject_passkeys(&cap, NOW).is_err());
    }

    #[test]
    fn a_removal_takes_effect_after_72_hours() {
        let mut register = core_register();
        let (mut phone, mut laptop) = (device(1), device(2));
        first(&mut register, &mut phone);
        second(&mut register, &mut phone, &mut laptop, NOW);
        let cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        assert_eq!(
            refusal(register.request_passkey_removal(&cap, 9, SETTLED)),
            PasskeyRefusal::NotFound
        );
        let removal = register.request_passkey_removal(&cap, 2, SETTLED).unwrap();
        assert_eq!(removal.effective_at, SETTLED + 72 * 60 * 60);
        assert_eq!(
            refusal(register.request_passkey_removal(&cap, 2, SETTLED)),
            PasskeyRefusal::RemovalPending
        );
        // One passkey always stays.
        assert_eq!(
            refusal(register.request_passkey_removal(&cap, 1, SETTLED)),
            PasskeyRefusal::Last
        );
        assert_eq!(numbers(&register, removal.effective_at - 1), [1, 2]);
        confirm(
            &mut register,
            &mut laptop,
            StepUpAction::Leave,
            removal.effective_at - 1,
        )
        .unwrap();
        assert_eq!(numbers(&register, removal.effective_at), [1]);
        assert_eq!(
            refusal(register.request_passkey_removal(&cap, 1, removal.effective_at)),
            PasskeyRefusal::Last
        );
        assert_whole_state_eq(&rows_roundtrip(&register), &register);

        // The number is not used again, and the same device can be added again.
        let again = second(&mut register, &mut phone, &mut laptop, removal.effective_at);
        assert_eq!(again, 3);
        assert_eq!(numbers(&register, removal.effective_at), [1, 3]);
        assert_whole_state_eq(&rows_roundtrip(&register), &register);
    }

    #[test]
    fn a_confirmation_ends_with_its_passkey_and_a_new_passkey_gives_none_to_manage() {
        let mut register = core_register();
        let (mut phone, mut laptop) = (device(1), device(2));
        first(&mut register, &mut phone);
        second(&mut register, &mut phone, &mut laptop, NOW);
        let cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let removal = register.request_passkey_removal(&cap, 2, SETTLED).unwrap();
        let before = removal.effective_at - 1;
        let by_laptop =
            confirm(&mut register, &mut laptop, StepUpAction::AddPasskey, before).unwrap();
        let tablet = new_passkey(&mut device(3), HANDLE);
        assert_eq!(
            refusal(register.add_passkey(&by_laptop, &tablet, "tablet", removal.effective_at)),
            PasskeyRefusal::NotFound
        );
        register
            .add_passkey(&by_laptop, &tablet, "tablet", before)
            .unwrap();

        // A use checked for an ordinary action does not become one to manage passkeys.
        let site = PasskeySite::new(ORIGIN).unwrap();
        let offered = register
            .passkeys_for(&alice_cap(&register), StepUpAction::AddPasskey, before)
            .unwrap();
        let (options, pending) = site.start_use(&offered).unwrap();
        let answer = device(3).get(&options);
        let Ok(UseOutcome::Verified(used)) = site.finish_use(pending, &answer, &offered) else {
            panic!("the new passkey works");
        };
        let cap = alice_cap(&register);
        assert_eq!(
            refusal(register.step_up_with_passkey(cap, &used, StepUpAction::RemovePasskey, before)),
            PasskeyRefusal::New
        );
    }

    #[test]
    fn once_there_is_a_passkey_the_account_is_confirmed_with_it() {
        const CONFIRMED: [StepUpAction; 5] = [
            StepUpAction::Leave,
            StepUpAction::Link,
            StepUpAction::Unlink,
            StepUpAction::RecoveryCodes,
            StepUpAction::CreateGrant,
        ];
        let mut register = core_register();
        let recorded = |register: &RegisterHarness, action| {
            register
                .session_anchor(&alice_stepped_up(register, action))
                .unwrap()
        };
        let before = CONFIRMED.map(|action| (action, recorded(&register, action)));
        for (action, anchor) in &before {
            let cap = alice_cap(&register);
            assert_eq!(register.check_sign_in_confirms(&cap, *action, NOW), Ok(()));
            assert!(
                register
                    .stepped_up_capability_from_anchor(anchor, *action, NOW)
                    .is_ok()
            );
        }
        let mut phone = device(1);
        first(&mut register, &mut phone);
        for (action, anchor) in &before {
            let cap = alice_cap(&register);
            assert_eq!(
                refusal(register.check_sign_in_confirms(&cap, *action, NOW)),
                PasskeyRefusal::ConfirmWithPasskey
            );
            // Nor does a sign-in from just before the passkey was added.
            assert_eq!(
                register
                    .stepped_up_capability_from_anchor(anchor, *action, NOW)
                    .unwrap_err(),
                step_up_required(action.as_token())
            );
            let confirmed = confirm(&mut register, &mut phone, *action, NOW).unwrap();
            let anchor = register.session_anchor(&confirmed).unwrap();
            assert!(
                register
                    .stepped_up_capability_from_anchor(&anchor, *action, NOW)
                    .unwrap()
                    .stepped_up_for(*action)
            );
        }
        // A session of another application, or one that only closes a departure, keeps the
        // provider sign-in even though the person has a passkey.
        let mut product = alice_cap(&register);
        assert!(register.confirms_with_passkey(&product, NOW));
        product.relation.as_mut().unwrap().application = application(APP_B);
        assert!(!register.confirms_with_passkey(&product, NOW));
        let mut departure = alice_cap(&register);
        departure.class = SubjectSessionClass::Departure;
        assert!(!register.confirms_with_passkey(&departure, NOW));
        // The other person has none and keeps the provider sign-in.
        let bob = register
            .login_session_capability(fresh_login(&register, APP_A, "sub-bob"), NOW)
            .unwrap();
        assert!(!register.confirms_with_passkey(&bob, NOW));
    }

    #[test]
    fn a_removal_is_confirmed_with_a_passkey_and_not_with_a_sign_in() {
        let mut register = core_register();
        let (mut phone, mut laptop) = (device(1), device(2));
        first(&mut register, &mut phone);
        second(&mut register, &mut phone, &mut laptop, NOW);
        let by_sign_in = alice_stepped_up(&register, StepUpAction::RemovePasskey);
        assert_eq!(
            register
                .request_passkey_removal(&by_sign_in, 2, SETTLED)
                .unwrap_err(),
            step_up_required("remove-passkey")
        );
    }

    #[test]
    fn any_other_method_cancels_a_removal() {
        let mut register = core_register();
        let (mut phone, mut laptop) = (device(1), device(2));
        first(&mut register, &mut phone);
        second(&mut register, &mut phone, &mut laptop, NOW);
        let remove = |register: &mut RegisterHarness, phone: &mut SoftwarePasskey, at| {
            let cap = confirm(register, phone, StepUpAction::RemovePasskey, at).unwrap();
            register.request_passkey_removal(&cap, 1, at).unwrap()
        };
        let removal = remove(&mut register, &mut phone, SETTLED);
        let cancel = StepUpAction::CancelPasskeyRemoval;

        let same = confirm(&mut register, &mut phone, cancel, SETTLED).unwrap();
        assert_eq!(
            refusal(register.cancel_passkey_removal(&same, 1, SETTLED)),
            PasskeyRefusal::SamePasskey
        );
        assert_eq!(
            refusal(register.cancel_passkey_removal(&same, 2, SETTLED)),
            PasskeyRefusal::NoRemoval
        );
        let other = confirm(&mut register, &mut laptop, cancel, SETTLED).unwrap();
        register.cancel_passkey_removal(&other, 1, SETTLED).unwrap();
        assert_eq!(numbers(&register, removal.effective_at), [1, 2]);

        // A new request waits its own 72 hours, and the provider sign-in can cancel it too.
        let later = SETTLED + 1_000;
        let removal = remove(&mut register, &mut phone, later);
        assert_eq!(removal.effective_at, later + 72 * 60 * 60);
        let by_sign_in = alice_stepped_up(&register, cancel);
        assert_eq!(
            refusal(register.cancel_passkey_removal(&by_sign_in, 1, removal.effective_at)),
            PasskeyRefusal::NotFound
        );
        register
            .cancel_passkey_removal(&by_sign_in, 1, removal.effective_at - 1)
            .unwrap();
        assert_eq!(numbers(&register, removal.effective_at), [1, 2]);
    }

    #[test]
    fn a_new_passkey_removes_and_cancels_nothing_for_72_hours() {
        let mut register = core_register();
        let (mut phone, mut laptop) = (device(1), device(2));
        first(&mut register, &mut phone);
        second(&mut register, &mut phone, &mut laptop, SETTLED);
        let old_enough = SETTLED + 72 * 60 * 60;
        for action in [
            StepUpAction::RemovePasskey,
            StepUpAction::CancelPasskeyRemoval,
        ] {
            let offered = register
                .passkeys_for(&alice_cap(&register), action, old_enough - 1)
                .unwrap();
            assert_eq!(offered.len(), 1);
            let mut capability = confirm(&mut register, &mut phone, action, SETTLED).unwrap();
            // Even a step-up that names the new passkey is refused.
            capability.step_up = StepUpProof::Fresh(StepUp {
                action,
                authenticated_at: SETTLED,
                passkey: Some(2),
                account: None,
            });
            let refused = if action == StepUpAction::RemovePasskey {
                refusal(register.request_passkey_removal(&capability, 1, old_enough - 1))
            } else {
                refusal(register.cancel_passkey_removal(&capability, 1, old_enough - 1))
            };
            assert_eq!(refused, PasskeyRefusal::New);
        }
        let cap = confirm(
            &mut register,
            &mut laptop,
            StepUpAction::RemovePasskey,
            old_enough,
        )
        .unwrap();
        register
            .request_passkey_removal(&cap, 1, old_enough)
            .unwrap();
    }

    #[test]
    fn a_use_moves_the_counter_and_a_counter_going_back_is_recorded() {
        let mut register = core_register();
        let mut phone = device(1);
        phone.counter = Some(4);
        first(&mut register, &mut phone);
        let used_at = NOW + 30;
        let cap = confirm(&mut register, &mut phone, StepUpAction::Leave, used_at).unwrap();
        assert!(cap.stepped_up_for(StepUpAction::Leave));
        let stored = |register: &RegisterHarness| {
            register.passkeys.get(&subject("alice")).unwrap().passkeys[&1].clone()
        };
        let record = stored(&register);
        assert_eq!(record.key.use_counter(), Some(5));
        assert_eq!(record.last_used_at, Some(used_at));

        register
            .record_passkey_counter_refusal(&cap, &phone.credential_id())
            .unwrap();
        assert_eq!(stored(&register), record);
        let kinds: Vec<&IdentityEventKind> = register
            .events()
            .iter()
            .rev()
            .take(2)
            .map(|event| &event.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                &IdentityEventKind::PasskeyCounterWentBack { passkey: 1 },
                &IdentityEventKind::PasskeyUsed {
                    passkey: 1,
                    action: "leave".to_owned()
                },
            ]
        );
        let journal = serde_json::to_string(&register.events()).unwrap();
        assert!(!journal.contains(&phone.credential_id()) && !journal.contains("phone"));
    }

    #[test]
    fn a_session_anchor_covers_the_passkey_behind_its_step_up() {
        let mut register = core_register();
        let mut phone = device(1);
        first(&mut register, &mut phone);
        let cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let anchor = register.session_anchor(&cap).unwrap();
        let stored: SubjectSessionAnchor =
            serde_json::from_slice(&serde_json::to_vec(&anchor).unwrap()).unwrap();
        let read = register
            .stepped_up_capability_from_anchor(&stored, StepUpAction::RemovePasskey, SETTLED)
            .unwrap();
        assert_eq!(read.step_up.passkey(), Some(1));
        for other in [None, Some(2)] {
            let mut changed = anchor.clone();
            changed.step_up = changed.step_up.map(|step_up| StepUp {
                passkey: other,
                ..step_up
            });
            assert!(register.capability_from_anchor(&changed).is_err());
        }
    }

    #[test]
    fn restore_refuses_passkeys_the_register_would_not_have_stored() {
        let mut register = core_register();
        let (mut phone, mut laptop) = (device(1), device(2));
        first(&mut register, &mut phone);
        second(&mut register, &mut phone, &mut laptop, NOW);
        assert_whole_state_eq(&rows_roundtrip(&register), &register);
        let whole = serde_json::to_value(&register.register).unwrap();
        let restore = |change: fn(&mut serde_json::Value)| {
            let mut forged = whole.clone();
            change(&mut forged["passkeys"]);
            IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap())
        };
        assert!(restore(|_| {}).is_ok());
        for change in [
            (|sets| sets["mallory"] = sets["alice"].take()) as fn(&mut serde_json::Value),
            |sets| sets["bob"] = sets["alice"].clone(),
            |sets| sets["bob"] = sets["alice"].take(),
            |sets| sets["alice"]["user_handle"] = "00".into(),
            |sets| sets["alice"]["next_ordinal"] = 2.into(),
            |sets| sets["alice"]["passkeys"]["1"]["key"] = "{}".into(),
            |sets| sets["alice"]["passkeys"]["1"]["credential_id"] = "AAAA".into(),
            |sets| sets["alice"]["passkeys"]["1"]["name"] = "".into(),
        ] {
            let result = restore(change);
            assert!(result.is_err());
        }
    }

    #[test]
    fn split_clears_removal_requested_through_ended_access_when_other_keys_remain() {
        let mut register = core_register();
        let split = merge_with_rebound_login(&mut register);
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        let k1 = register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        assert_eq!(k1, 1);
        let mut alice_key_2 = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut alice_key_2, NOW);
        let mut alice_key_3 = device(3);
        let k3 = second(&mut register, &mut alice_key_2, &mut alice_key_3, NOW);

        let remove_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let removal = register
            .request_passkey_removal(&remove_cap, k2, SETTLED)
            .unwrap();

        let split_at = SETTLED + 60;
        for (way, after) in split_each_way(&register, &split, split_at)
            .into_iter()
            .enumerate()
        {
            let live: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), removal.effective_at)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live, [k2, k3], "way {way}");
            assert!(
                after.passkeys.get(&subject("alice")).unwrap().passkeys[&k2]
                    .removal
                    .is_none(),
                "way {way}"
            );
        }
    }

    #[test]
    fn split_after_removal_expiry_restores_last_key_when_removal_came_through_ended_access() {
        let mut register = core_register();
        let split = merge_with_rebound_login(&mut register);
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut alice_key = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut alice_key, NOW);

        let remove_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let removal = register
            .request_passkey_removal(&remove_cap, k2, SETTLED)
            .unwrap();

        let restored_at = removal.effective_at + 60;
        for (way, mut after) in split_each_way(&register, &split, restored_at)
            .into_iter()
            .enumerate()
        {
            let live: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), restored_at)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live, [k2], "way {way}");
            let site = PasskeySite::new(ORIGIN).unwrap();
            let cap = alice_cap(&after);
            let offered = after
                .passkeys_for(&cap, StepUpAction::Leave, restored_at)
                .unwrap();
            let (options, pending) = site.start_use(&offered).unwrap();
            let answer = alice_key.get(&options);
            let Ok(UseOutcome::Verified(used)) = site.finish_use(pending, &answer, &offered) else {
                panic!("owner key must work again in way {way}");
            };
            after
                .step_up_with_passkey(cap, &used, StepUpAction::Leave, restored_at)
                .unwrap();
        }
    }

    #[test]
    fn split_reinstates_owners_removal_cancelled_through_ended_access() {
        let mut register = core_register();
        let mut phone = device(1);
        let mut stolen = device(2);
        let k1 = first(&mut register, &mut phone);
        let k2 = second(&mut register, &mut phone, &mut stolen, NOW);
        let split = merge_with_rebound_login(&mut register);

        let remove_cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        register
            .request_passkey_removal(&remove_cap, k2, SETTLED)
            .unwrap();

        let cancel_at = SETTLED + 60;
        let cancel_cap = stepped_through(&register, "sub-bob", StepUpAction::CancelPasskeyRemoval);
        register
            .cancel_passkey_removal(&cancel_cap, k2, cancel_at)
            .unwrap();

        let split_at = cancel_at + 60;
        let expected_effective = split_at + PASSKEY_REMOVAL_WAIT_SECONDS;
        for (way, after) in split_each_way(&register, &split, split_at)
            .into_iter()
            .enumerate()
        {
            let live_before: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), expected_effective - 1)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live_before, [k1, k2], "way {way}");
            let live_at: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), expected_effective)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live_at, [k1], "way {way}");
            assert_eq!(
                after.passkeys.get(&subject("alice")).unwrap().passkeys[&k2]
                    .removal
                    .as_ref()
                    .map(|r| r.effective_at),
                Some(expected_effective),
                "way {way}"
            );
        }
    }

    #[test]
    fn adding_a_passkey_keeps_expired_removal_while_a_split_can_still_undo_it() {
        let mut register = core_register();
        let split = merge_with_rebound_login(&mut register);
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut alice_key_2 = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut alice_key_2, NOW);
        let mut alice_key_3 = device(3);
        let k3 = second(&mut register, &mut alice_key_2, &mut alice_key_3, NOW);

        let remove_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let removal = register
            .request_passkey_removal(&remove_cap, k2, SETTLED)
            .unwrap();

        // After the removal has taken effect, k2 does not work, even after alice adds another
        // passkey — yet its record stays until the standing merge is split.
        let after_expiry = removal.effective_at + 60;
        assert_eq!(numbers(&register, after_expiry), [1, k3]);
        assert!(
            register
                .passkeys_for(&alice_cap(&register), StepUpAction::Leave, after_expiry)
                .unwrap()
                .iter()
                .all(|key| key.credential_id().as_deref()
                    != Ok(alice_key_2.credential_id().as_str()))
        );
        let mut alice_key_4 = device(4);
        let k4 = second(
            &mut register,
            &mut alice_key_3,
            &mut alice_key_4,
            after_expiry,
        );
        assert_eq!(numbers(&register, after_expiry), [1, k3, k4]);
        assert!(
            register
                .passkeys
                .get(&subject("alice"))
                .unwrap()
                .passkeys
                .contains_key(&k2)
        );
        assert!(
            register
                .passkeys_for(&alice_cap(&register), StepUpAction::Leave, after_expiry)
                .unwrap()
                .iter()
                .all(|key| key.credential_id().as_deref()
                    != Ok(alice_key_2.credential_id().as_str()))
        );

        let split_at = after_expiry + 60;
        for (way, after) in split_each_way(&register, &split, split_at)
            .into_iter()
            .enumerate()
        {
            let live: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), split_at)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live, [k2, k3, k4], "way {way}");
        }
    }

    #[test]
    fn split_preserves_owners_own_removal_and_cancellation_and_ignores_attackers_self_cancel() {
        let mut register = core_register();
        let mut phone = device(1);
        let mut laptop = device(2);
        let mut tablet = device(3);
        let mut backup = device(4);
        let k1 = first(&mut register, &mut phone);
        let k2 = second(&mut register, &mut phone, &mut laptop, NOW);
        let k3 = second(&mut register, &mut phone, &mut tablet, NOW);
        let k4 = second(&mut register, &mut phone, &mut backup, NOW);
        let split = merge_with_rebound_login(&mut register);

        // Bob also adds a key so he can request and cancel a removal on k4.
        let mut bob_key = device(5);
        let bob_add = confirm_through(
            &mut register,
            "sub-bob",
            &mut phone,
            StepUpAction::AddPasskey,
            SETTLED,
        )
        .unwrap();
        let k5 = register
            .add_passkey(&bob_add, &new_passkey(&mut bob_key, HANDLE), "bob", SETTLED)
            .unwrap();
        let bob_settled = SETTLED + NEW_PASSKEY_WAIT_SECONDS + 60;

        // Alice requests removal of k2 (stays pending).
        let cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            bob_settled,
        )
        .unwrap();
        let own_removal = register
            .request_passkey_removal(&cap, k2, bob_settled)
            .unwrap();

        // Alice requests removal of k3 and cancels it herself (stays cancelled).
        let cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            bob_settled,
        )
        .unwrap();
        register
            .request_passkey_removal(&cap, k3, bob_settled)
            .unwrap();
        let cap = alice_stepped_up(&register, StepUpAction::CancelPasskeyRemoval);
        register
            .cancel_passkey_removal(&cap, k3, bob_settled + 10)
            .unwrap();

        // Bob requests removal of k4 and cancels it himself (split must NOT reinstate Bob's own
        // removal).
        let cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            bob_settled,
        )
        .unwrap();
        register
            .request_passkey_removal(&cap, k4, bob_settled)
            .unwrap();
        let cap = stepped_through(&register, "sub-bob", StepUpAction::CancelPasskeyRemoval);
        register
            .cancel_passkey_removal(&cap, k4, bob_settled + 10)
            .unwrap();

        let split_at = bob_settled + 60;
        for (way, after) in split_each_way(&register, &split, split_at)
            .into_iter()
            .enumerate()
        {
            let set = &after.passkeys.get(&subject("alice")).unwrap().passkeys;
            assert!(!set.contains_key(&k5), "way {way}");
            assert_eq!(
                set[&k2].removal.as_ref().map(|r| r.effective_at),
                Some(own_removal.effective_at),
                "way {way}"
            );
            assert!(set[&k3].removal.is_none(), "way {way}");
            assert!(set[&k4].removal.is_none(), "way {way}");
            assert!(set[&k4].removal_acts.is_empty(), "way {way}");
            assert_eq!(set[&k3].split_notice, None, "way {way}");
            assert_eq!(set[&k4].split_notice, None, "way {way}");
            let live_before: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), own_removal.effective_at - 1)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live_before, [k1, k2, k3, k4], "way {way}");
            let live_after: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), own_removal.effective_at)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live_after, [k1, k3, k4], "way {way}");
        }
    }

    #[test]
    fn split_handles_removal_and_cancellation_through_a_sign_in_linked_via_moved_access() {
        let mut register = core_register();
        let alice = subject("alice");
        let split = merge_with_rebound_login(&mut register);

        // Bob links sub-bob-linked through his moved sign-in sub-bob, then adds passkey 1 there.
        let link_cap = stepped_through(&register, "sub-bob", StepUpAction::Link);
        let login = fresh_login(&register, APP_A, "sub-bob-linked");
        register
            .link_binding_from_login(&link_cap, &alice, login, NOW)
            .unwrap();
        let add_cap = stepped_through(&register, "sub-bob-linked", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(
                true,
                &add_cap,
                &new_passkey(&mut bob_key, HANDLE),
                "bob",
                NOW,
            )
            .unwrap();

        let mut k2_dev = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut k2_dev, NOW);
        let mut k3_dev = device(3);
        let k3 = second(&mut register, &mut k2_dev, &mut k3_dev, NOW);
        let mut k4_dev = device(4);
        let k4 = second(&mut register, &mut k2_dev, &mut k4_dev, NOW);

        // Through sub-bob-linked, Bob requests removal of k3 (and we test past expiry too).
        let rem_cap = confirm_through(
            &mut register,
            "sub-bob-linked",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let bob_removal = register
            .request_passkey_removal(&rem_cap, k3, SETTLED)
            .unwrap();

        // Alice requests removal of stolen k4, and Bob cancels it through sub-bob-linked.
        let own_cap = confirm(
            &mut register,
            &mut k2_dev,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        register
            .request_passkey_removal(&own_cap, k4, SETTLED)
            .unwrap();
        let cancel_cap = stepped_through(
            &register,
            "sub-bob-linked",
            StepUpAction::CancelPasskeyRemoval,
        );
        register
            .cancel_passkey_removal(&cancel_cap, k4, SETTLED + 30)
            .unwrap();

        let split_at = bob_removal.effective_at + 60;
        let reinstated_at = split_at + PASSKEY_REMOVAL_WAIT_SECONDS;
        for (way, after) in split_each_way(&register, &split, split_at)
            .into_iter()
            .enumerate()
        {
            let live_at_split: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), split_at)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live_at_split, [k2, k3, k4], "way {way}");
            let live_after_wait: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), reinstated_at)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live_after_wait, [k2, k3], "way {way}");
        }
    }

    #[test]
    fn a_new_removal_request_keeps_other_sign_ins_acts_and_preserves_owners_timer() {
        let mut register = core_register();
        let mut phone = device(1);
        let mut laptop = device(2);
        let k1 = first(&mut register, &mut phone);
        let k2 = second(&mut register, &mut phone, &mut laptop, NOW);
        let split = merge_with_rebound_login(&mut register);

        // Alice requests removal of k2, Bob cancels it (each sign-in records its own latest act).
        let cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        register.request_passkey_removal(&cap, k2, SETTLED).unwrap();
        let cancel_cap = stepped_through(&register, "sub-bob", StepUpAction::CancelPasskeyRemoval);
        register
            .cancel_passkey_removal(&cancel_cap, k2, SETTLED + 30)
            .unwrap();
        assert_eq!(
            register.passkeys.get(&subject("alice")).unwrap().passkeys[&k2]
                .removal_acts
                .len(),
            2
        );

        // Alice's next request updates her own sign-in's act without erasing Bob's act.
        let later = SETTLED + 120;
        let cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            later,
        )
        .unwrap();
        let second_removal = register.request_passkey_removal(&cap, k2, later).unwrap();
        assert_eq!(
            register.passkeys.get(&subject("alice")).unwrap().passkeys[&k2]
                .removal_acts
                .len(),
            2
        );

        // Split drops Bob's act and leaves Alice's unbroken new removal at its own effective_at.
        for (way, after) in split_each_way(&register, &split, later + 60)
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                after.passkeys.get(&subject("alice")).unwrap().passkeys[&k2]
                    .removal
                    .as_ref()
                    .map(|r| r.effective_at),
                Some(second_removal.effective_at),
                "way {way}"
            );
            assert_eq!(
                after.passkeys.get(&subject("alice")).unwrap().passkeys[&k2]
                    .removal_acts
                    .len(),
                1,
                "way {way}"
            );
            assert_eq!(
                after
                    .subject_passkeys(&alice_cap(&after), second_removal.effective_at)
                    .unwrap()
                    .into_iter()
                    .map(|(ordinal, _)| ordinal)
                    .collect::<Vec<_>>(),
                [k1],
                "way {way}"
            );
        }
    }

    #[test]
    fn restore_refuses_tampered_removal_cancelled_and_departure_passkeys() {
        let mut register = core_register();
        let mut phone = device(1);
        let mut laptop = device(2);
        first(&mut register, &mut phone);
        second(&mut register, &mut phone, &mut laptop, NOW);
        let cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        register.request_passkey_removal(&cap, 2, SETTLED).unwrap();
        let with_removal = serde_json::to_value(&register.register).unwrap();

        let bob_binding = register
            .login_session_capability(fresh_login(&register, APP_A, "sub-bob"), NOW)
            .unwrap()
            .binding()
            .unwrap()
            .as_str()
            .to_owned();
        let alice_binding = alice_cap(&register).binding().unwrap().as_str().to_owned();

        // 1. Tampered removal_acts / removal mismatch / all-keys-removing / empty-without-due /
        //    replacement_due-with-live-key.
        {
            // Missing act for an active removal.
            let mut forged = with_removal.clone();
            forged["passkeys"]["alice"]["passkeys"]["2"]["removal_acts"] = serde_json::json!({});
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "passkey state fails revalidation",
            );
        }
        {
            // Act references unknown binding.
            let mut forged = with_removal.clone();
            let act = forged["passkeys"]["alice"]["passkeys"]["2"]["removal_acts"]
                [alice_binding.as_str()]
            .clone();
            forged["passkeys"]["alice"]["passkeys"]["2"]["removal_acts"] =
                serde_json::json!({ "bnd-000000009999": act });
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "passkey state fails revalidation",
            );
        }
        {
            // Act references another person's binding.
            let mut forged = with_removal.clone();
            let act = forged["passkeys"]["alice"]["passkeys"]["2"]["removal_acts"]
                [alice_binding.as_str()]
            .clone();
            forged["passkeys"]["alice"]["passkeys"]["2"]["removal_acts"] =
                serde_json::json!({ bob_binding.as_str(): act });
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "passkey state fails revalidation",
            );
        }
        {
            // Every key has a waiting removal (no command can produce this).
            let mut forged = with_removal.clone();
            let rem = forged["passkeys"]["alice"]["passkeys"]["2"]["removal"].clone();
            let acts = forged["passkeys"]["alice"]["passkeys"]["2"]["removal_acts"].clone();
            forged["passkeys"]["alice"]["passkeys"]["1"]["removal"] = rem;
            forged["passkeys"]["alice"]["passkeys"]["1"]["removal_acts"] = acts;
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "no usable key without a removal",
            );
        }
        {
            // Empty set without replacement_due.
            let mut forged = with_removal.clone();
            forged["passkeys"]["alice"]["passkeys"] = serde_json::json!({});
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "empty passkey set without replacement_due",
            );
        }
        {
            // replacement_due with a live key.
            let mut forged = with_removal.clone();
            forged["passkeys"]["alice"]["replacement_due"] = true.into();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "replacement_due set cannot hold live keys",
            );
        }
        {
            // removal_held_back alongside an active removal.
            let mut forged = with_removal.clone();
            forged["passkeys"]["alice"]["passkeys"]["2"]["removal_held_back"] = true.into();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "passkey state fails revalidation",
            );
        }
        {
            // removal_held_back without a Request act.
            let mut forged = with_removal.clone();
            forged["passkeys"]["alice"]["passkeys"]["1"]["removal_held_back"] = true.into();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "passkey state fails revalidation",
            );
        }
        {
            // removal_held_back coexisting with another unscheduled key.
            let mut forged = with_removal.clone();
            forged["passkeys"]["alice"]["passkeys"]["2"]["removal"] = serde_json::Value::Null;
            forged["passkeys"]["alice"]["passkeys"]["2"]["removal_held_back"] = true.into();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "held-back removal cannot coexist",
            );
        }
        {
            // More than one held-back removal in one set.
            let mut forged = with_removal.clone();
            let acts = forged["passkeys"]["alice"]["passkeys"]["2"]["removal_acts"].clone();
            forged["passkeys"]["alice"]["passkeys"]["1"]["removal_acts"] = acts;
            forged["passkeys"]["alice"]["passkeys"]["1"]["removal_held_back"] = true.into();
            forged["passkeys"]["alice"]["passkeys"]["2"]["removal"] = serde_json::Value::Null;
            forged["passkeys"]["alice"]["passkeys"]["2"]["removal_held_back"] = true.into();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "more than one held-back removal",
            );
        }
        {
            // Stored passkey count above max_stored_passkeys(0) (20).
            let mut forged = with_removal.clone();
            forged["passkeys"]["alice"]["next_ordinal"] = 30.into();
            let template = forged["passkeys"]["alice"]["passkeys"]["1"].clone();
            for ord in 3..=21 {
                forged["passkeys"]["alice"]["passkeys"][ord.to_string()] = template.clone();
            }
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "exceeds stored limit",
            );
        }
        {
            // Multiple applications with RataHQ-core routes.
            let mut forged = with_removal.clone();
            let mut second_route = forged["provider_routes"][format!("{APP_A}|primary")].clone();
            second_route["application"] = APP_B.into();
            forged["provider_routes"][format!("{APP_B}|primary")] = second_route;
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "multiple applications carry RataHQ-core routes",
            );
        }

        // 2. Cancelled removal act round-trips and refuses tampered cancel act / removal mismatch.
        let cancel_cap = alice_stepped_up(&register, StepUpAction::CancelPasskeyRemoval);
        register
            .cancel_passkey_removal(&cancel_cap, 2, SETTLED + 30)
            .unwrap();
        let with_cancelled = serde_json::to_value(&register.register).unwrap();
        assert!(IdentityRegister::restore(&serde_json::to_vec(&with_cancelled).unwrap()).is_ok());
        {
            // Active removal alongside a latest act of Cancel.
            let mut forged = with_cancelled.clone();
            forged["passkeys"]["alice"]["passkeys"]["2"]["removal"] = serde_json::json!({
                "requested_at": SETTLED,
                "effective_at": SETTLED + PASSKEY_REMOVAL_WAIT_SECONDS,
                "started_order": 1,
            });
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "passkey state fails revalidation",
            );
        }

        // Re-request removal of key 2 so we can test departure.started_at invariants too.
        let cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED + 40,
        )
        .unwrap();
        let waiting = register
            .request_passkey_removal(&cap, 2, SETTLED + 40)
            .unwrap();

        // 3. Departure ended_passkeys load checks, each built from a valid base so only the
        //    tested rule fires and asserts its exact reason.
        let leave_cap =
            confirm(&mut register, &mut phone, StepUpAction::Leave, SETTLED + 60).unwrap();
        let membership = register
            .leave_application_at(
                &leave_cap,
                &subject("alice"),
                &application(APP_A),
                SETTLED + 60,
            )
            .unwrap();
        let leaving = serde_json::to_value(&register.register).unwrap();
        assert!(IdentityRegister::restore(&serde_json::to_vec(&leaving).unwrap()).is_ok());
        let saved =
            leaving["memberships"][membership.as_str()]["departure"]["ended_passkeys"].clone();

        // 3a. Non-leaving (genuinely closed) membership carrying ended_passkeys.
        {
            let mut closed_reg = rows_roundtrip(&register);
            let dep_login = fresh_login(&closed_reg, APP_A, "sub-alice");
            let dep_cap = closed_reg.login_session_capability(dep_login, NOW).unwrap();
            let dep_stepped = closed_reg
                .step_up(
                    dep_cap,
                    fresh_login(&closed_reg, APP_A, "sub-alice"),
                    StepUpAction::Leave,
                    STEP_UP_STARTED,
                    NOW,
                )
                .unwrap();
            closed_reg
                .close_departure(&dep_stepped, &membership)
                .unwrap();
            let mut forged = serde_json::to_value(&closed_reg).unwrap();
            forged["memberships"][membership.as_str()]["departure"]["ended_passkeys"] =
                saved.clone();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "only valid on an open leave",
            );
        }

        // 3b. Non-RataHQ product membership carrying ended_passkeys.
        {
            let mut product_reg = core_register();
            let (prod_mem, _) = product_reg
                .join_existing("alice", APP_B, "alice-b")
                .unwrap();
            product_reg
                .leave_as(&subject("alice"), &application(APP_B))
                .unwrap();
            let mut forged = serde_json::to_value(&product_reg.register).unwrap();
            forged["memberships"][prod_mem.as_str()]["departure"]["ended_passkeys"] = saved.clone();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "only valid on the RataHQ application",
            );
        }

        // 3c. Overlap between live self.passkeys and departure.ended_passkeys.
        {
            let mut forged = leaving.clone();
            forged["passkeys"]["alice"] = saved["alice"].clone();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "overlap live passkeys",
            );
        }

        // 3d. Saved empty replacement_due set for an unrelated person (bob never merged into alice).
        {
            let mut forged = leaving.clone();
            forged["memberships"][membership.as_str()]["departure"]["ended_passkeys"]["bob"] = serde_json::json!({
                "user_handle": hex::encode(HANDLE),
                "next_ordinal": 2,
                "replacement_due": true,
                "passkeys": {},
            });
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "unrelated person",
            );
        }

        // 3e. Tampered contents inside departure.ended_passkeys.
        {
            let mut forged = leaving.clone();
            forged["memberships"][membership.as_str()]["departure"]["ended_passkeys"]["alice"]["passkeys"]
                ["1"]["name"] = "".into();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "passkey state fails revalidation",
            );
        }

        // 3f. Tampered departure.started_at: out of bounds (u64::MAX), in the future past a
        //     waiting removal's effective_at, or earlier than a passkey's added_at.
        {
            let mut forged = leaving.clone();
            forged["memberships"][membership.as_str()]["departure"]["started_at"] = u64::MAX.into();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "started_at is out of bounds",
            );
        }
        {
            let mut forged = leaving.clone();
            forged["memberships"][membership.as_str()]["departure"]["started_at"] =
                waiting.effective_at.into();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "started_at disagrees with ended passkeys",
            );
        }
        {
            let mut forged = leaving.clone();
            forged["memberships"][membership.as_str()]["departure"]["started_at"] =
                (NOW - 1).into();
            refused_with(
                IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()),
                "started_at disagrees with ended passkeys",
            );
        }

        // Refused commands leave register byte-identical.
        let before = register.register.clone();
        assert!(
            register
                .request_passkey_removal(&leave_cap, 1, SETTLED + 60)
                .is_err()
        );
        assert_whole_state_eq(&before, &register);
    }

    #[test]
    fn cancelled_departure_brings_back_only_valid_passkeys_across_splits() {
        let mut register = core_register();
        let alice = subject("alice");
        let split = merge_with_rebound_login(&mut register);

        // Bob adds passkey 1 through moved sign-in sub-bob.
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        let k1_bob = register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();

        // Alice adds passkeys 2..=6 through her own sign-in sub-alice.
        let mut dev2 = device(2);
        let k2_live = second(&mut register, &mut bob_key, &mut dev2, NOW);
        let mut dev3 = device(3);
        let k3_expired_own = second(&mut register, &mut dev2, &mut dev3, NOW);
        let mut dev4 = device(4);
        let k4_waiting_own = second(&mut register, &mut dev2, &mut dev4, NOW);
        let mut dev5 = device(5);
        let k5_bob_removed = second(&mut register, &mut dev2, &mut dev5, NOW);
        let mut dev6 = device(6);
        let k6_bob_cancelled = second(&mut register, &mut dev2, &mut dev6, NOW);

        // 1. Alice removes k3 herself at SETTLED; its removal takes effect at SETTLED + 72h.
        let cap = confirm(
            &mut register,
            &mut dev2,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let k3_removal = register
            .request_passkey_removal(&cap, k3_expired_own, SETTLED)
            .unwrap();

        // Advance past k3's removal effective time.
        let t_after_k3 = k3_removal.effective_at + 120;

        // 2. Alice requests removal of k4 at t_after_k3 (still waiting when Bob leaves!).
        let cap = confirm(
            &mut register,
            &mut dev2,
            StepUpAction::RemovePasskey,
            t_after_k3,
        )
        .unwrap();
        let k4_removal = register
            .request_passkey_removal(&cap, k4_waiting_own, t_after_k3)
            .unwrap();

        // 3. Bob requests removal of k5 through sub-bob.
        let cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            t_after_k3,
        )
        .unwrap();
        register
            .request_passkey_removal(&cap, k5_bob_removed, t_after_k3)
            .unwrap();

        // 4. Alice requests removal of stolen k6, and Bob cancels it through sub-bob.
        let cap = confirm(
            &mut register,
            &mut dev2,
            StepUpAction::RemovePasskey,
            t_after_k3,
        )
        .unwrap();
        register
            .request_passkey_removal(&cap, k6_bob_cancelled, t_after_k3)
            .unwrap();
        let cancel_cap = stepped_through(&register, "sub-bob", StepUpAction::CancelPasskeyRemoval);
        register
            .cancel_passkey_removal(&cancel_cap, k6_bob_cancelled, t_after_k3 + 10)
            .unwrap();

        // 5. Bob starts a leave of Alice's RataHQ account at t_leave (after k3 expired, while k4
        //    is still waiting).
        let t_leave = t_after_k3 + 60;
        assert!(t_leave >= k3_removal.effective_at);
        assert!(t_leave < k4_removal.effective_at);
        let leave_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::Leave,
            t_leave,
        )
        .unwrap();
        register
            .leave_application_at(&leave_cap, &alice, &application(APP_A), t_leave)
            .unwrap();
        assert!(!register.passkeys.contains_key(&alice));

        // 6. Cancel the departure via ordinary, listed, and repeated split at split_at (even
        //    after k4's original effective_at!), each across a restart.
        let split_at = k4_removal.effective_at + 1_000;
        let fresh_wait_end = split_at + PASSKEY_REMOVAL_WAIT_SECONDS;
        let [once, listed, repeated] = split_each_way(&register, &split, split_at);
        // Also verify repeating the listed split at a later time does not extend the 72h wait.
        let repeated_later = repeat_split(&listed, &split, split_at + 3_600);

        for (way, after) in [once, listed, repeated, repeated_later]
            .into_iter()
            .enumerate()
        {
            let set = &after.passkeys.get(&alice).unwrap().passkeys;
            assert!(
                !set.contains_key(&k1_bob),
                "bob key stayed ended (way {way})"
            );
            assert!(
                !set.contains_key(&k3_expired_own),
                "owner's already-removed key must never return (way {way})"
            );
            assert!(set[&k2_live].removal.is_none(), "way {way}");
            assert!(set[&k5_bob_removed].removal.is_none(), "way {way}");
            assert_eq!(
                set[&k4_waiting_own]
                    .removal
                    .as_ref()
                    .map(|r| r.effective_at),
                Some(fresh_wait_end),
                "waiting removal waits a full 72h from cancellation (way {way})"
            );
            assert_eq!(
                set[&k6_bob_cancelled]
                    .removal
                    .as_ref()
                    .map(|r| r.effective_at),
                Some(fresh_wait_end),
                "bob-cancelled removal reinstated for 72h (way {way})"
            );

            let live_before_end: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), fresh_wait_end - 1)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(
                live_before_end,
                [k2_live, k4_waiting_own, k5_bob_removed, k6_bob_cancelled],
                "way {way}"
            );
            let live_at_end: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), fresh_wait_end)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live_at_end, [k2_live, k5_bob_removed], "way {way}");
        }
    }

    #[test]
    fn cancelled_departure_preserves_independent_revocations_and_earlier_splits() {
        // Part 1: recovery completed while the leave is open permanently ends passkeys even if a
        // split later cancels the leave (ordinary, listed, repeated across restarts).
        {
            let mut register = core_register();
            let alice = subject("alice");
            register
                .register_provider_route(&registry(), &tenant_one(), route_config(APP_B, "primary"))
                .unwrap();
            let app_b = application(APP_B);
            let app_b_login = register
                .verify_provider_login(
                    &app_b,
                    &ProviderRouteId::new("primary").unwrap(),
                    &valid_ed_token("sub-alice-b"),
                    &login_expectation(),
                )
                .unwrap();
            let (m_b, _) = register.join_existing("alice", APP_B, "alice-b").unwrap();
            let b_cap = register.cap_for(&alice, Some(&app_b), SubjectSessionClass::Ordinary);
            register
                .link_binding_from_login(&b_cap, &alice, app_b_login, NOW)
                .unwrap();
            let _ = m_b;

            let split = merge_with_rebound_login(&mut register);
            let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
            let mut bob_key = device(1);
            register
                .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
                .unwrap();
            let mut alice_key = device(2);
            second(&mut register, &mut bob_key, &mut alice_key, NOW);

            let leave_cap = confirm_through(
                &mut register,
                "sub-bob",
                &mut bob_key,
                StepUpAction::Leave,
                SETTLED,
            )
            .unwrap();
            register
                .leave_application_at(&leave_cap, &alice, &application(APP_A), SETTLED)
                .unwrap();
            assert!(!register.passkeys.contains_key(&alice));

            // Alice completes a recovery through APP_B while the APP_A leave is open.
            let recovers =
                register.cap_for(&alice, Some(&app_b), SubjectSessionClass::RightsRecovery);
            register
                .begin_recovery(&recovers, &alice, RECOVERY_BEGUN_AT)
                .unwrap();
            register
                .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
                .unwrap();

            for (way, after) in split_each_way(&register, &split, AFTER_QUARANTINE + 60)
                .into_iter()
                .enumerate()
            {
                assert!(
                    after
                        .subject_passkeys(&alice_cap(&after), AFTER_QUARANTINE + 60)
                        .unwrap()
                        .is_empty(),
                    "recovery revoked old passkeys independently (way {way})"
                );
                assert!(
                    after
                        .passkeys
                        .get(&alice)
                        .is_some_and(|set| set.replacement_due),
                    "recovery during open leave remembers one replacement is due (way {way})"
                );
            }
        }

        // Part 2: two mistaken merges (Bob then Carol). Bob adds k1, Alice adds k2, Carol starts
        // a leave. Splitting Bob first does not cancel Carol's leave, yet scrubs Bob's k1 from
        // the open departure; splitting Carol next cancels the leave and returns only Alice's k2.
        {
            let mut register = core_register();
            let alice = subject("alice");
            login_settled(&mut register, "carol", "sub-carol");
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");

            let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
            let mut bob_key = device(1);
            let k1_bob = register
                .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
                .unwrap();
            let mut alice_key = device(2);
            let k2_alice = second(&mut register, &mut bob_key, &mut alice_key, NOW);
            let cap = confirm_through(
                &mut register,
                "sub-carol",
                &mut bob_key,
                StepUpAction::AddPasskey,
                NOW,
            )
            .unwrap();
            let mut carol_key = device(3);
            let k3_carol = register
                .add_passkey(&cap, &new_passkey(&mut carol_key, HANDLE), "carol", NOW)
                .unwrap();

            let leave_cap = confirm_through(
                &mut register,
                "sub-carol",
                &mut carol_key,
                StepUpAction::Leave,
                SETTLED,
            )
            .unwrap();
            register
                .leave_application_at(&leave_cap, &alice, &application(APP_A), SETTLED)
                .unwrap();
            assert!(!register.passkeys.contains_key(&alice));

            // Split Bob first (across a restart); Carol's leave stays open.
            let mut after_bob = rows_roundtrip(&register);
            after_bob
                .split_merge_at(
                    &adjudicator(),
                    split_bob,
                    SETTLED + 30,
                    None,
                    &BTreeMap::new(),
                )
                .unwrap();
            let after_bob = rows_roundtrip(&after_bob);
            assert!(!after_bob.passkeys.contains_key(&alice));

            // Now split Carol (ordinary, listed, repeated across restarts); only Alice's k2 returns.
            for (way, after) in split_each_way(&after_bob, &split_carol, SETTLED + 60)
                .into_iter()
                .enumerate()
            {
                let set = &after.passkeys.get(&alice).unwrap().passkeys;
                assert!(!set.contains_key(&k1_bob), "way {way}");
                assert!(!set.contains_key(&k3_carol), "way {way}");
                assert_eq!(
                    after
                        .subject_passkeys(&alice_cap(&after), SETTLED + 60)
                        .unwrap()
                        .into_iter()
                        .map(|(ordinal, _)| ordinal)
                        .collect::<Vec<_>>(),
                    [k2_alice],
                    "way {way}"
                );
            }
        }

        // Part 3: owner's own leave, or a closed departure, keeps passkeys ended across splits.
        {
            let mut register = core_register();
            let alice = subject("alice");
            let mut phone = device(1);
            first(&mut register, &mut phone);
            let split = merge_with_rebound_login(&mut register);
            let own_leave =
                confirm(&mut register, &mut phone, StepUpAction::Leave, SETTLED).unwrap();
            let membership = register
                .leave_application_at(&own_leave, &alice, &application(APP_A), SETTLED)
                .unwrap();
            for (way, after) in split_each_way(&register, &split, SETTLED + 60)
                .into_iter()
                .enumerate()
            {
                assert!(
                    !after.passkeys.contains_key(&alice),
                    "own leave stays (way {way})"
                );
            }
            // Close the departure and verify ended_passkeys is cleared.
            let dep_login = fresh_login(&register, APP_A, "sub-alice");
            let dep_cap = register.login_session_capability(dep_login, NOW).unwrap();
            let dep_stepped = register
                .step_up(
                    dep_cap,
                    fresh_login(&register, APP_A, "sub-alice"),
                    StepUpAction::Leave,
                    STEP_UP_STARTED,
                    NOW,
                )
                .unwrap();
            register.close_departure(&dep_stepped, &membership).unwrap();
            assert!(
                rows_roundtrip(&register)
                    .membership(&membership)
                    .unwrap()
                    .departure
                    .as_ref()
                    .unwrap()
                    .ended_passkeys
                    .is_empty()
            );
        }
    }

    #[test]
    fn split_reinstates_owners_removal_even_after_attacker_requests_and_cancels_again() {
        for cancel_again in [false, true] {
            let mut register = core_register();
            let mut phone = device(1);
            let mut stolen = device(2);
            let k1 = first(&mut register, &mut phone);
            let k2 = second(&mut register, &mut phone, &mut stolen, NOW);
            let split = merge_with_rebound_login(&mut register);

            // 1. Owner asks for removal of stolen key 2.
            let cap = confirm(
                &mut register,
                &mut phone,
                StepUpAction::RemovePasskey,
                SETTLED,
            )
            .unwrap();
            register.request_passkey_removal(&cap, k2, SETTLED).unwrap();

            // 2. Attacker cancels through moved sign-in.
            let cancel_at = SETTLED + 60;
            let cancel_cap =
                stepped_through(&register, "sub-bob", StepUpAction::CancelPasskeyRemoval);
            register
                .cancel_passkey_removal(&cancel_cap, k2, cancel_at)
                .unwrap();

            // 3. Attacker requests removal again through moved sign-in (confirmed with stolen key
            //    2 itself), and optionally cancels that too.
            let again_at = cancel_at + 60;
            let attacker_req = confirm_through(
                &mut register,
                "sub-bob",
                &mut stolen,
                StepUpAction::RemovePasskey,
                again_at,
            )
            .unwrap();
            register
                .request_passkey_removal(&attacker_req, k2, again_at)
                .unwrap();
            if cancel_again {
                let attacker_cancel =
                    stepped_through(&register, "sub-bob", StepUpAction::CancelPasskeyRemoval);
                register
                    .cancel_passkey_removal(&attacker_cancel, k2, again_at + 30)
                    .unwrap();
            }

            // 4. Split removes attacker's acts; owner's removal must come back for 72h.
            let split_at = again_at + 120;
            let expected_effective = split_at + PASSKEY_REMOVAL_WAIT_SECONDS;
            for (way, after) in split_each_way(&register, &split, split_at)
                .into_iter()
                .enumerate()
            {
                let live_at_end: Vec<u64> = after
                    .subject_passkeys(&alice_cap(&after), expected_effective)
                    .unwrap()
                    .into_iter()
                    .map(|(ordinal, _)| ordinal)
                    .collect();
                assert_eq!(live_at_end, [k1], "cancel_again={cancel_again}, way {way}");
                assert_eq!(
                    after.passkeys.get(&subject("alice")).unwrap().passkeys[&k2]
                        .removal
                        .as_ref()
                        .map(|r| r.effective_at),
                    Some(expected_effective),
                    "cancel_again={cancel_again}, way {way}"
                );
            }
        }
    }

    #[test]
    fn kept_expired_record_never_blocks_replacement_after_recovery() {
        let alice = subject("alice");

        // Main case + Variant 1 (Bob starts a leave before Bob's split).
        for with_bob_leave in [false, true] {
            let mut register = recovered_without_passkeys();
            login_settled(&mut register, "carol", "sub-carol");
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let _split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");

            let mut bob_key = device(1);
            replace_through(&mut register, "sub-bob", &mut bob_key);
            let mut alice_key = device(2);
            let k2 = second(&mut register, &mut bob_key, &mut alice_key, NOW);

            // Carol requests removal of k2 and it takes effect.
            let cap = confirm_through(
                &mut register,
                "sub-carol",
                &mut bob_key,
                StepUpAction::RemovePasskey,
                SETTLED,
            )
            .unwrap();
            let removal = register.request_passkey_removal(&cap, k2, SETTLED).unwrap();
            let after_expiry = removal.effective_at + 60;

            if with_bob_leave {
                let leave_cap = confirm_through(
                    &mut register,
                    "sub-bob",
                    &mut bob_key,
                    StepUpAction::Leave,
                    after_expiry,
                )
                .unwrap();
                register
                    .leave_application_at(&leave_cap, &alice, &application(APP_A), after_expiry)
                    .unwrap();
            }

            let split_at = after_expiry + 60;
            for (way, mut after) in split_each_way(&register, &split_bob, split_at)
                .into_iter()
                .enumerate()
            {
                let add =
                    stepped_through_at(&after, "sub-alice", StepUpAction::AddPasskey, split_at);
                assert!(
                    after.replacement_after_recovery(&add),
                    "with_bob_leave={with_bob_leave}, way {way}"
                );
                assert!(
                    after
                        .subject_passkeys(&alice_cap(&after), split_at)
                        .unwrap()
                        .is_empty(),
                    "with_bob_leave={with_bob_leave}, way {way}"
                );
                let mut replacement = device(3);
                after
                    .add_passkey(
                        &add,
                        &new_passkey(&mut replacement, HANDLE),
                        "fresh",
                        split_at,
                    )
                    .unwrap();
                assert!(
                    !after.replacement_after_recovery(&add),
                    "with_bob_leave={with_bob_leave}, way {way}"
                );
            }
        }

        // Variant 2: Carol starts the leave, Bob is split first (while owner's own expired k2 is
        // still in the saved set), then Carol is split second.
        {
            let mut register = recovered_without_passkeys();
            login_settled(&mut register, "carol", "sub-carol");
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");

            let mut bob_key = device(1);
            replace_through(&mut register, "sub-bob", &mut bob_key);
            let mut alice_key = device(2);
            let k2 = second(&mut register, &mut bob_key, &mut alice_key, NOW);

            // Owner removes k2 herself and it expires before Carol starts the leave.
            let cap = confirm(
                &mut register,
                &mut bob_key,
                StepUpAction::RemovePasskey,
                SETTLED,
            )
            .unwrap();
            let removal = register.request_passkey_removal(&cap, k2, SETTLED).unwrap();
            let after_expiry = removal.effective_at + 60;

            let leave_cap = confirm_through(
                &mut register,
                "sub-carol",
                &mut bob_key,
                StepUpAction::Leave,
                after_expiry,
            )
            .unwrap();
            register
                .leave_application_at(&leave_cap, &alice, &application(APP_A), after_expiry)
                .unwrap();

            let mut after_bob = rows_roundtrip(&register);
            after_bob
                .split_merge_at(
                    &adjudicator(),
                    split_bob,
                    after_expiry + 30,
                    None,
                    &BTreeMap::new(),
                )
                .unwrap();
            let after_bob = rows_roundtrip(&after_bob);

            let split_carol_at = after_expiry + 60;
            for (way, mut after) in split_each_way(&after_bob, &split_carol, split_carol_at)
                .into_iter()
                .enumerate()
            {
                let add = stepped_through_at(
                    &after,
                    "sub-alice",
                    StepUpAction::AddPasskey,
                    split_carol_at,
                );
                assert!(
                    after.replacement_after_recovery(&add),
                    "variant 2 way {way}"
                );
                let mut replacement = device(4);
                after
                    .add_passkey(
                        &add,
                        &new_passkey(&mut replacement, HANDLE),
                        "fresh",
                        split_carol_at,
                    )
                    .unwrap();
            }
        }
    }

    #[test]
    fn request_while_another_sign_in_removal_is_waiting_is_recorded_and_keeps_running_timer() {
        let mut register = core_register();
        let split = merge_with_rebound_login(&mut register);
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut k2_dev = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut k2_dev, NOW);
        let mut k3_dev = device(3);
        let k3 = second(&mut register, &mut k2_dev, &mut k3_dev, NOW);

        // Bob requests removal of k2 first.
        let bob_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let bob_removal = register
            .request_passkey_removal(&bob_cap, k2, SETTLED)
            .unwrap();

        // While Bob's removal is waiting, Alice also requests removal of k2 through sub-alice.
        let alice_req_at = SETTLED + 3_600;
        let alice_cap_req = confirm(
            &mut register,
            &mut k3_dev,
            StepUpAction::RemovePasskey,
            alice_req_at,
        )
        .unwrap();
        let alice_answer = register
            .request_passkey_removal(&alice_cap_req, k2, alice_req_at)
            .unwrap();
        assert_eq!(alice_answer.requested_at, bob_removal.requested_at);
        assert_eq!(alice_answer.effective_at, bob_removal.effective_at);

        // Split before expiry: Bob's act is removed, Alice's remains, running timer stays.
        let split_at = alice_req_at + 60;
        for (way, after) in split_each_way(&register, &split, split_at)
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                after.passkeys.get(&subject("alice")).unwrap().passkeys[&k2]
                    .removal
                    .as_ref()
                    .map(|r| r.effective_at),
                Some(bob_removal.effective_at),
                "way {way}"
            );
            let live_at_end: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), bob_removal.effective_at)
                .unwrap()
                .into_iter()
                .map(|(ordinal, _)| ordinal)
                .collect();
            assert_eq!(live_at_end, [k3], "way {way}");
        }
    }

    #[test]
    fn recovery_during_open_leave_grants_replacement_only_when_cancelled() {
        let mut register = core_register();
        let alice = subject("alice");
        register
            .register_provider_route(&registry(), &tenant_one(), route_config(APP_B, "primary"))
            .unwrap();
        let app_b = application(APP_B);
        let app_b_login = register
            .verify_provider_login(
                &app_b,
                &ProviderRouteId::new("primary").unwrap(),
                &valid_ed_token("sub-alice-b"),
                &login_expectation(),
            )
            .unwrap();
        register.join_existing("alice", APP_B, "alice-b").unwrap();
        let b_cap = register.cap_for(&alice, Some(&app_b), SubjectSessionClass::Ordinary);
        register
            .link_binding_from_login(&b_cap, &alice, app_b_login, NOW)
            .unwrap();

        let split = merge_with_rebound_login(&mut register);
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut alice_key = device(2);
        second(&mut register, &mut bob_key, &mut alice_key, NOW);

        let leave_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::Leave,
            SETTLED,
        )
        .unwrap();
        let membership = register
            .leave_application_at(&leave_cap, &alice, &application(APP_A), SETTLED)
            .unwrap();

        let recovers = register.cap_for(&alice, Some(&app_b), SubjectSessionClass::RightsRecovery);
        register
            .begin_recovery(&recovers, &alice, RECOVERY_BEGUN_AT)
            .unwrap();
        register
            .complete_recovery(&adjudicator(), &alice, AFTER_QUARANTINE)
            .unwrap();
        // While leave is still open, no live passkey set or replacement exists.
        assert!(!register.passkeys.contains_key(&alice));

        // Finishing the leave leaves nothing.
        let mut finished = rows_roundtrip(&register);
        let dep_login = fresh_login(&finished, APP_A, "sub-alice");
        let dep_cap = finished.login_session_capability(dep_login, NOW).unwrap();
        let dep_stepped = finished
            .step_up(
                dep_cap,
                fresh_login(&finished, APP_A, "sub-alice"),
                StepUpAction::Leave,
                STEP_UP_STARTED,
                NOW,
            )
            .unwrap();
        finished.close_departure(&dep_stepped, &membership).unwrap();
        assert!(!rows_roundtrip(&finished).passkeys.contains_key(&alice));

        // Cancelling the leave (ordinary, listed, repeated across restarts) keeps old keys ended
        // and grants exactly one replacement.
        for (way, mut after) in split_each_way(&register, &split, AFTER_QUARANTINE + 60)
            .into_iter()
            .enumerate()
        {
            let add = stepped_through_at(
                &after,
                "sub-alice",
                StepUpAction::AddPasskey,
                AFTER_QUARANTINE + 60,
            );
            assert!(
                after.replacement_after_recovery(&add),
                "replacement due after cancelled leave (way {way})"
            );
            assert!(
                after
                    .subject_passkeys(&alice_cap(&after), AFTER_QUARANTINE + 60)
                    .unwrap()
                    .is_empty(),
                "old keys stayed ended (way {way})"
            );
            let mut replacement = device(3);
            after
                .add_passkey(
                    &add,
                    &new_passkey(&mut replacement, HANDLE),
                    "fresh",
                    AFTER_QUARANTINE + 60,
                )
                .unwrap();
            assert!(!after.replacement_after_recovery(&add), "way {way}");
        }
    }

    #[test]
    fn second_ratahq_core_application_is_refused() {
        let mut register = core_register();
        // Several sign-in routes in the one RataHQ application stay allowed.
        register
            .register_ratahq_core_provider_route(
                &policy(),
                &tenant_one(),
                route_config(APP_A, "secondary"),
            )
            .unwrap();
        let before = register.register.clone();
        assert!(matches!(
            register
                .register_ratahq_core_provider_route(
                    &policy(),
                    &tenant_one(),
                    route_config(APP_B, "core"),
                )
                .unwrap_err(),
            IdentityError::ProviderRouteConflict { .. }
        ));
        assert_whole_state_eq(&before, &register);
    }

    #[test]
    fn standing_merge_check_never_reads_unrelated_merges() {
        let mut register = core_register();
        login_settled(&mut register, "carol", "sub-carol");
        login_settled(&mut register, "dave", "sub-dave");
        let unrelated = merge_into(&mut register, "dave", "carol", "sub-carol");

        // Alice has no merges at all: checking her standing bindings reads zero merges.
        let mut read_cases = BTreeSet::new();
        let bindings =
            register.standing_ended_bindings_with_reader(&subject("alice"), None, |case| {
                read_cases.insert(case.clone());
                register.merges.get(case)
            });
        assert!(bindings.is_empty());
        assert!(read_cases.is_empty());
        assert!(!read_cases.contains(&unrelated.merge_case));

        // Now Bob is merged into Alice: checking Alice's standing bindings reads only Bob's merge,
        // never Carol->Dave's unrelated merge.
        let alice_merge = merge_with_rebound_login(&mut register);
        let mut read_cases = BTreeSet::new();
        let bindings =
            register.standing_ended_bindings_with_reader(&subject("alice"), None, |case| {
                read_cases.insert(case.clone());
                register.merges.get(case)
            });
        assert!(!bindings.is_empty());
        assert!(read_cases.contains(&alice_merge.merge_case));
        assert!(!read_cases.contains(&unrelated.merge_case));
    }

    #[test]
    fn kept_expired_records_drop_oldest_at_limit_and_never_block_additions_removals_or_recovery() {
        let mut register = core_register();
        let alice = subject("alice");
        let split = merge_with_rebound_login(&mut register);
        let mut phone = device(1);
        first(&mut register, &mut phone);
        let mut anchor_dev = device(2);
        let anchor = second(&mut register, &mut phone, &mut anchor_dev, NOW);

        // Create more than MAX_KEPT_REMOVED_PASSKEYS (10) expired owner keys removed by Bob:
        // oldest kept records are dropped permanently and additions are NEVER refused.
        let mut now = SETTLED;
        let mut seed: u8 = 3;
        let mut removed_ords = Vec::new();
        for _ in 0..(crate::MAX_KEPT_REMOVED_PASSKEYS + 5) {
            let mut dev = device(seed);
            seed += 1;
            let ord = second(&mut register, &mut anchor_dev, &mut dev, now);
            let rem_cap = confirm_through(
                &mut register,
                "sub-bob",
                &mut anchor_dev,
                StepUpAction::RemovePasskey,
                now,
            )
            .unwrap();
            let rem = register
                .request_passkey_removal(&rem_cap, ord, now)
                .unwrap();
            removed_ords.push(ord);
            now = rem.effective_at + 10;
        }
        // Adding another key trims expired records to MAX_KEPT_REMOVED_PASSKEYS (dropping the
        // oldest 5) and succeeds.
        let extra = second(&mut register, &mut anchor_dev, &mut device(seed), now);
        let stored = register.passkeys.get(&alice).unwrap();
        let kept_expired: Vec<u64> = stored
            .passkeys
            .iter()
            .filter(|(_, p)| !p.is_live(now))
            .map(|(o, _)| *o)
            .collect();
        assert_eq!(kept_expired.len(), crate::MAX_KEPT_REMOVED_PASSKEYS);
        assert_eq!(kept_expired, removed_ords[5..]);

        // Requesting a removal is never refused by kept records either.
        let rem_cap = confirm(
            &mut register,
            &mut anchor_dev,
            StepUpAction::RemovePasskey,
            now,
        )
        .unwrap();
        register
            .request_passkey_removal(&rem_cap, extra, now)
            .unwrap();

        // Splitting Bob brings back only the 10 kept keys, never the 5 dropped oldest ones.
        let mut split_copy = rows_roundtrip(&register);
        split_copy
            .split_merge_at(&adjudicator(), split, now, None, &BTreeMap::new())
            .unwrap();
        let restored: Vec<u64> = split_copy
            .subject_passkeys(&alice_cap(&split_copy), now)
            .unwrap()
            .into_iter()
            .map(|(o, _)| o)
            .collect();
        for &dropped in &removed_ords[..5] {
            assert!(
                !restored.contains(&dropped),
                "dropped key {dropped} revived"
            );
        }
        for &kept in &removed_ords[5..] {
            assert!(restored.contains(&kept), "kept key {kept} missing");
        }

        // Recovery replacement is never refused by kept records either.
        let mut recovery_reg = recovered_without_passkeys();
        login_settled(&mut recovery_reg, "carol", "sub-carol");
        let split_bob = merge_into(&mut recovery_reg, "alice", "bob", "sub-bob");
        let _split_carol = merge_into(&mut recovery_reg, "alice", "carol", "sub-carol");
        let mut bob_repl = device(1);
        replace_through(&mut recovery_reg, "sub-bob", &mut bob_repl);
        let mut t = SETTLED;
        let mut s: u8 = 2;
        for _ in 0..(crate::MAX_KEPT_REMOVED_PASSKEYS + 2) {
            let mut dev = device(s);
            s += 1;
            let ord = second(&mut recovery_reg, &mut bob_repl, &mut dev, t);
            let rem_cap = confirm_through(
                &mut recovery_reg,
                "sub-carol",
                &mut bob_repl,
                StepUpAction::RemovePasskey,
                t,
            )
            .unwrap();
            let rem = recovery_reg
                .request_passkey_removal(&rem_cap, ord, t)
                .unwrap();
            t = rem.effective_at + 10;
        }
        recovery_reg
            .split_merge_at(&adjudicator(), split_bob, t, None, &BTreeMap::new())
            .unwrap();
        let add_repl = stepped_through_at(&recovery_reg, "sub-alice", StepUpAction::AddPasskey, t);
        assert!(recovery_reg.replacement_after_recovery(&add_repl));
        recovery_reg
            .add_passkey(
                &add_repl,
                &new_passkey(&mut device(s), HANDLE),
                "replacement",
                t,
            )
            .unwrap();
        assert!(!recovery_reg.replacement_after_recovery(&add_repl));
        let _ = anchor;
    }

    #[test]
    fn split_reports_restored_and_reinstated_notices_and_handles_post_expiry_remaining_request() {
        let mut register = core_register();
        let split = merge_with_rebound_login(&mut register);
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut d2 = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut d2, NOW);
        let mut d3 = device(3);
        let k3 = second(&mut register, &mut d2, &mut d3, NOW);
        let mut d4 = device(4);
        let k4 = second(&mut register, &mut d2, &mut d4, NOW);

        // k2: Bob requests removal (no other request) -> split restores k2 with Restored notice.
        let bob_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let k2_rem = register
            .request_passkey_removal(&bob_cap, k2, SETTLED)
            .unwrap();

        // k3: Bob requests at T1 = SETTLED, Alice also requests at T2 = SETTLED + 3600.
        let bob_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let k3_bob_rem = register
            .request_passkey_removal(&bob_cap, k3, SETTLED)
            .unwrap();
        let t2 = SETTLED + 3_600;
        let alice_req = confirm(&mut register, &mut d4, StepUpAction::RemovePasskey, t2).unwrap();
        let k3_alice_ans = register
            .request_passkey_removal(&alice_req, k3, t2)
            .unwrap();
        assert_eq!(k3_alice_ans.requested_at, k3_bob_rem.requested_at);
        assert_eq!(k3_alice_ans.effective_at, k3_bob_rem.effective_at);

        // Split between k3_bob_rem.effective_at and t2 + 72h:
        // - k2's expired removal is undone -> works again with Restored notice.
        // - k3 expired only because Bob requested earlier; Alice's request remains -> k3 works
        //   again ONLY for 72 hours from split, with RemovalReinstated notice!
        let split_mid = k3_bob_rem.effective_at + 60;
        assert!(split_mid < t2 + PASSKEY_REMOVAL_WAIT_SECONDS);
        let reinstated_end = split_mid + PASSKEY_REMOVAL_WAIT_SECONDS;
        for (way, mut after) in split_each_way(&register, &split, split_mid)
            .into_iter()
            .enumerate()
        {
            let set = &after.passkeys.get(&subject("alice")).unwrap().passkeys;
            assert_eq!(
                set[&k2].split_notice,
                Some(crate::PasskeySplitNotice::Restored),
                "way {way}"
            );
            assert_eq!(
                set[&k3].split_notice,
                Some(crate::PasskeySplitNotice::RemovalReinstated),
                "way {way}"
            );
            assert_eq!(
                set[&k3].removal.map(|r| r.effective_at),
                Some(reinstated_end),
                "way {way}"
            );
            assert_eq!(
                after
                    .subject_passkeys(&alice_cap(&after), reinstated_end - 1)
                    .unwrap()
                    .into_iter()
                    .map(|(o, _)| o)
                    .collect::<Vec<_>>(),
                [k2, k3, k4],
                "way {way}"
            );
            assert_eq!(
                after
                    .subject_passkeys(&alice_cap(&after), reinstated_end)
                    .unwrap()
                    .into_iter()
                    .map(|(o, _)| o)
                    .collect::<Vec<_>>(),
                [k2, k4],
                "way {way}"
            );
            // Owner's next act clears split_notice.
            let cancel = alice_stepped_up(&after, StepUpAction::CancelPasskeyRemoval);
            after
                .cancel_passkey_removal(&cancel, k3, split_mid + 10)
                .unwrap();
            assert_eq!(
                after.passkeys.get(&subject("alice")).unwrap().passkeys[&k3].split_notice,
                None,
                "way {way}"
            );
        }

        // Split AFTER t2 + 72h: Alice's own 72 hours already elapsed without a break -> k3 stays
        // expired (dropped), while k2 is still restored!
        let split_late = t2 + PASSKEY_REMOVAL_WAIT_SECONDS + 60;
        assert!(split_late > k2_rem.effective_at);
        for (way, after) in split_each_way(&register, &split, split_late)
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                after
                    .subject_passkeys(&alice_cap(&after), split_late)
                    .unwrap()
                    .into_iter()
                    .map(|(o, _)| o)
                    .collect::<Vec<_>>(),
                [k2, k4],
                "way {way}"
            );
        }
    }

    #[test]
    fn cancelled_departure_clears_expired_removal_requested_through_ended_access_before_leave() {
        let mut register = core_register();
        let alice = subject("alice");
        let split = merge_with_rebound_login(&mut register);
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut d2 = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut d2, NOW);
        let mut d3 = device(3);
        let k3 = second(&mut register, &mut d2, &mut d3, NOW);

        // Bob requests removal of k2 and it expires BEFORE Bob starts the leave.
        let rem_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let rem = register
            .request_passkey_removal(&rem_cap, k2, SETTLED)
            .unwrap();
        let t_leave = rem.effective_at + 120;
        let leave_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::Leave,
            t_leave,
        )
        .unwrap();
        register
            .leave_application_at(&leave_cap, &alice, &application(APP_A), t_leave)
            .unwrap();

        let split_at = t_leave + 60;
        for (way, after) in split_each_way(&register, &split, split_at)
            .into_iter()
            .enumerate()
        {
            let live: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), split_at)
                .unwrap()
                .into_iter()
                .map(|(o, _)| o)
                .collect();
            assert_eq!(live, [k2, k3], "way {way}");
            assert_eq!(
                after.passkeys.get(&alice).unwrap().passkeys[&k2].split_notice,
                Some(crate::PasskeySplitNotice::Restored),
                "way {way}"
            );
        }
    }

    #[test]
    fn cancelled_departure_moves_the_owners_removal_request_to_the_new_sign_in() {
        let mut register = core_register();
        let alice = subject("alice");
        let mut d1 = device(1);
        let k1 = first(&mut register, &mut d1);
        let mut d2 = device(2);
        let k2 = second(&mut register, &mut d1, &mut d2, NOW);
        let split = merge_with_rebound_login(&mut register);
        let owner = alice_cap(&register).binding().unwrap().clone();

        // Alice asks to remove k2. Bob, whom a mistake merged into her, then leaves RataHQ.
        let asks = confirm(&mut register, &mut d1, StepUpAction::RemovePasskey, SETTLED).unwrap();
        register
            .request_passkey_removal(&asks, k2, SETTLED)
            .unwrap();
        let leaves = confirm_through(
            &mut register,
            "sub-bob",
            &mut d1,
            StepUpAction::Leave,
            SETTLED + 60,
        )
        .unwrap();
        register
            .leave_application_at(&leaves, &alice, &application(APP_A), SETTLED + 60)
            .unwrap();

        let split_at = SETTLED + 120;
        for (way, after) in split_each_way(&register, &split, split_at)
            .into_iter()
            .enumerate()
        {
            // Her sign-in works again under a new id, and it still is the one that asked.
            let now_hers = alice_cap(&after).binding().unwrap().clone();
            assert_ne!(now_hers, owner, "way {way}");
            let key = &after.passkeys.get(&alice).unwrap().passkeys[&k2];
            assert_eq!(
                key.removal_acts.keys().collect::<Vec<_>>(),
                [&now_hers],
                "way {way}"
            );
            assert_eq!(key.removal_requested_by(Some(&now_hers)), Some(true));

            let mut after = RegisterHarness {
                register: after,
                ..core_register()
            };
            let again =
                confirm(&mut after, &mut d1, StepUpAction::RemovePasskey, split_at).unwrap();
            assert_eq!(
                refusal(after.request_passkey_removal(&again, k2, split_at)),
                PasskeyRefusal::RemovalPending,
                "way {way}"
            );
            assert_eq!(numbers(&after, split_at), [k1, k2]);
        }
    }

    #[test]
    fn cancelled_departure_skips_credential_registered_by_another_person() {
        let mut register = core_register();
        let alice = subject("alice");
        login_settled(&mut register, "dave", "sub-dave");
        let split = merge_with_rebound_login(&mut register);
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut d2 = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut d2, NOW);
        let mut d3 = device(3);
        let k3 = second(&mut register, &mut d2, &mut d3, NOW);

        let leave_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::Leave,
            SETTLED,
        )
        .unwrap();
        register
            .leave_application_at(&leave_cap, &alice, &application(APP_A), SETTLED)
            .unwrap();

        // While Alice's leave is open, Dave registers d3's credential on Dave's own account.
        let dave_cap = stepped_through(&register, "sub-dave", StepUpAction::AddPasskey);
        register
            .add_passkey_when(
                true,
                &dave_cap,
                &new_passkey(&mut d3, [9; 16]),
                "dave-key",
                SETTLED + 10,
            )
            .unwrap();

        let split_at = SETTLED + 60;
        for (way, after) in split_each_way(&register, &split, split_at)
            .into_iter()
            .enumerate()
        {
            let live: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), split_at)
                .unwrap()
                .into_iter()
                .map(|(o, _)| o)
                .collect();
            assert_eq!(live, [k2], "way {way}");
            assert!(
                !after
                    .passkeys
                    .get(&alice)
                    .unwrap()
                    .passkeys
                    .contains_key(&k3)
            );
            assert!(after.passkeys.contains_key(&subject("dave")));
        }
    }

    #[test]
    fn cancelled_departure_does_not_overwrite_existing_passkey_set() {
        let mut register = recovered_without_passkeys();
        let alice = subject("alice");
        let bob = subject("bob");
        login_settled(&mut register, "carol", "sub-carol");

        // Bob has his own passkey; Alice (with replacement_due) is merged into Bob; Carol is
        // merged into Bob with a moved sign-in.
        let bob_add = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_dev = device(1);
        register
            .add_passkey_when(
                true,
                &bob_add,
                &new_passkey(&mut bob_dev, [4; 16]),
                "bob",
                NOW,
            )
            .unwrap();
        let split_alice = merge_into(&mut register, "bob", "alice", "sub-alice");
        let split_carol = merge_into(&mut register, "bob", "carol", "sub-carol");

        // Carol adds a key on Bob and starts a leave of Bob's RataHQ account (saving both Bob's
        // keys and Alice's merged replacement_due set).
        let carol_add = confirm_through(
            &mut register,
            "sub-carol",
            &mut bob_dev,
            StepUpAction::AddPasskey,
            SETTLED,
        )
        .unwrap();
        let mut carol_dev = device(2);
        register
            .add_passkey(
                &carol_add,
                &new_passkey(&mut carol_dev, [4; 16]),
                "carol",
                SETTLED,
            )
            .unwrap();
        let leave_cap = confirm_through(
            &mut register,
            "sub-carol",
            &mut bob_dev,
            StepUpAction::Leave,
            SETTLED,
        )
        .unwrap();
        register
            .leave_application_at(&leave_cap, &bob, &application(APP_A), SETTLED)
            .unwrap();
        assert!(!register.passkeys.contains_key(&alice));
        assert!(!register.passkeys.contains_key(&bob));

        // Split Alice away from Bob first (Carol's leave on Bob stays open).
        register
            .split_merge_at(
                &adjudicator(),
                split_alice,
                SETTLED + 10,
                None,
                &BTreeMap::new(),
            )
            .unwrap();
        // Alice returns to RataHQ with a fresh sign-in and adds her own passkey.
        let ret_id = crate::ReturnId::new("ret-alice-1").unwrap();
        let req = register
            .return_commitment(
                &fresh_login_at(&register, "sub-alice-new", SETTLED + 15),
                SETTLED + 15,
            )
            .unwrap();
        let proposer = crate::domain::ActorRef::new("adjudicator-two").unwrap();
        register
            .approve_return(
                &adjudicator(),
                crate::account_return::ReturnApproval {
                    return_id: &ret_id,
                    subject: &alice,
                    request: &req,
                    confirmed_request: &req,
                    memberships: &BTreeSet::new(),
                    superseded: &BTreeSet::new(),
                    lifted: &BTreeSet::new(),
                    contact: crate::account_return::ReturnContact::ApplicationRecord,
                    proposer: &proposer,
                    proposer_reason_class: "split-return",
                    proposer_check: None,
                    approver_check: None,
                    overrules: None,
                },
                "person-checked",
                SETTLED + 15,
            )
            .unwrap();
        let told = SETTLED + 20;
        register
            .tell_of_return(&adjudicator(), &alice, &ret_id, told)
            .unwrap();
        let ready = told + crate::account_return::RETURN_WAIT_SECONDS + 10;
        let new_login = fresh_login_at(&register, "sub-alice-new", ready);
        register.complete_return(new_login, ready).unwrap();
        let alice_add =
            stepped_through_at(&register, "sub-alice-new", StepUpAction::AddPasskey, ready);
        let mut alice_new_dev = device(5);
        let alice_ord = register
            .add_passkey_when(
                true,
                &alice_add,
                &new_passkey(&mut alice_new_dev, [5; 16]),
                "alice-new",
                ready,
            )
            .unwrap();

        // Now Carol's merge into Bob is split (cancelling Carol's leave on Bob): Alice's existing
        // passkey set MUST NOT be overwritten by the old saved replacement_due set.
        for (way, after) in split_each_way(&register, &split_carol, ready + 60)
            .into_iter()
            .enumerate()
        {
            assert!(
                after.passkeys.get(&alice).is_some_and(
                    |set| set.passkeys.contains_key(&alice_ord) && !set.replacement_due
                ),
                "existing set must not be overwritten (way {way})"
            );
            assert!(after.passkeys.contains_key(&bob), "way {way}");
        }
    }

    #[test]
    fn reapply_departure_saves_ended_passkeys_for_later_split_cancellation() {
        let mut register = core_register();
        let alice = subject("alice");
        let split = merge_with_rebound_login(&mut register);
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut alice_key = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut alice_key, NOW);

        let backup = serde_json::to_value(&register.register).unwrap();
        let leave_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::Leave,
            SETTLED,
        )
        .unwrap();
        let membership = register
            .leave_application_at(&leave_cap, &alice, &application(APP_A), SETTLED)
            .unwrap();

        // Simulate an older writer that recorded Leaving without deleting passkeys or saving
        // ended_passkeys on Departure.
        let mut stale = serde_json::to_value(&register.register).unwrap();
        stale["passkeys"] = backup["passkeys"].clone();
        stale["memberships"][membership.as_str()]["departure"]
            .as_object_mut()
            .unwrap()
            .remove("ended_passkeys");
        let mut stale = IdentityRegister::restore(&serde_json::to_vec(&stale).unwrap()).unwrap();
        assert!(
            stale
                .reapply_departure(
                    test_bootstrap(),
                    ActorRef::new("removals-list").unwrap(),
                    &membership,
                    DepartureStage::Left,
                )
                .unwrap()
        );
        assert!(!stale.passkeys.contains_key(&alice));
        assert!(
            !stale
                .membership(&membership)
                .unwrap()
                .departure
                .as_ref()
                .unwrap()
                .ended_passkeys
                .is_empty()
        );

        // Cancelling the leave on split brings Alice's key k2 back.
        for (way, after) in split_each_way(&stale, &split, SETTLED + 60)
            .into_iter()
            .enumerate()
        {
            let live: Vec<u64> = after
                .subject_passkeys(&alice_cap(&after), SETTLED + 60)
                .unwrap()
                .into_iter()
                .map(|(o, _)| o)
                .collect();
            assert_eq!(live, [k2], "way {way}");
        }
    }

    #[test]
    fn unrecorded_merge_split_does_not_keep_own_expired_removal_as_standing() {
        let mut register = core_register();
        let alice = subject("alice");
        let alice_login2 = fresh_login(&register, APP_A, "sub-alice-two");
        let link_cap = stepped_through(&register, "sub-alice", StepUpAction::Link);
        register
            .link_binding_from_login(&link_cap, &alice, alice_login2, NOW)
            .unwrap();
        let split = merge_with_rebound_login(&mut register);
        assert!(
            !register
                .standing_merge_ended_bindings_for_subject(&alice, None)
                .is_empty()
        );
        assert!(
            register
                .standing_merge_ended_bindings_for_subject(&alice, Some(&split.merge_case))
                .is_empty()
        );
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut alice_key = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut alice_key, NOW);

        // Simulate an unrecorded binding (`added_through` absent) and request removal of k2
        // through sub-alice-two.
        register.test_forget_added_through();
        let rem_cap = confirm_through(
            &mut register,
            "sub-alice-two",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let rem = register
            .request_passkey_removal(&rem_cap, k2, SETTLED)
            .unwrap();

        // With `merged_at` after sub-alice-two's creation, the split does not end sub-alice-two,
        // and excluding the merge being split ensures expired k2 is dropped rather than kept.
        let mut merged_at = BTreeMap::new();
        merged_at.insert(split.merge_case.clone(), NOW + 1);
        let mut copy = rows_roundtrip(&register);
        copy.split_merge_at(
            &adjudicator(),
            split,
            rem.effective_at + 60,
            None,
            &merged_at,
        )
        .unwrap();
        assert!(!copy.passkeys.contains_key(&alice));
    }

    #[test]
    fn listed_split_late_cancelled_leave_still_filters_ended_passkeys() {
        let mut register = core_register();
        let alice = subject("alice");
        let split = merge_with_rebound_login(&mut register);
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        let k1_bob = register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut alice_key = device(2);
        let k2_alice = second(&mut register, &mut bob_key, &mut alice_key, NOW);

        // Bob starts a leave of Alice's RataHQ account.
        let leave_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut bob_key,
            StepUpAction::Leave,
            SETTLED,
        )
        .unwrap();
        let membership = register
            .leave_application_at(&leave_cap, &alice, &application(APP_A), SETTLED)
            .unwrap();
        let leave_id = register
            .membership(&membership)
            .unwrap()
            .departure_id()
            .unwrap()
            .to_owned();

        // First listed split runs treating this leave as `own` (so the leave stays open while
        // `merge.added_access_ended` becomes true, and end_split_passkeys scrubs bob's key from
        // the open departure). Then a second listed split arrives naming `leave_id` in
        // `listed.cancelled`, exercising the early-return path of `settle_listed_split`!
        let mut copy = rows_roundtrip(&register);
        let keep_first = ListedLeaves {
            own: BTreeSet::from([leave_id.clone()]),
            ..ListedLeaves::default()
        };
        copy.settle_listed_split(
            &policy(),
            &split.merge_case,
            SETTLED + 10,
            &BTreeMap::new(),
            &keep_first,
        )
        .unwrap();
        assert!(
            copy.merge_record(&split.merge_case)
                .unwrap()
                .added_access_ended
        );
        assert_eq!(
            copy.membership(&membership).unwrap().state,
            MembershipState::Leaving
        );

        let cancel_later = ListedLeaves {
            cancelled: BTreeMap::from([(leave_id, BTreeMap::from([(membership, false)]))]),
            ..ListedLeaves::default()
        };
        copy.settle_listed_split(
            &policy(),
            &split.merge_case,
            SETTLED + 20,
            &BTreeMap::new(),
            &cancel_later,
        )
        .unwrap();
        let after = rows_roundtrip(&copy);
        let set = &after.passkeys.get(&alice).unwrap().passkeys;
        assert!(!set.contains_key(&k1_bob));
        assert!(set.contains_key(&k2_alice));
    }

    #[test]
    fn generated_orders_preserve_passkey_removal_split_leave_and_recovery_rules() {
        #[derive(Clone)]
        struct Rng(u64);
        impl Rng {
            fn next(&mut self) -> u64 {
                self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mut z = self.0;
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                z ^ (z >> 31)
            }
            fn below(&mut self, n: usize) -> usize {
                (self.next() as usize) % n
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        enum Actor {
            Alice1,
            Alice2,
            Bob,
            Carol,
        }
        impl Actor {
            fn sub(self) -> &'static str {
                match self {
                    Self::Alice1 => "sub-alice",
                    Self::Alice2 => "sub-alice-two",
                    Self::Bob => "sub-bob",
                    Self::Carol => "sub-carol",
                }
            }
            fn is_owner(self) -> bool {
                matches!(self, Self::Alice1 | Self::Alice2)
            }
        }

        #[derive(Clone)]
        struct World {
            register: IdentityRegister,
            now: u64,
            next_dev_seed: u8,
            act_seq: u64,
            recovery_codes: Vec<String>,
            devices: BTreeMap<u64, SoftwarePasskey>,
            key_owner: BTreeMap<u64, Actor>,
            /// Per-key latest act per actor: (kind, at, causal_seq).
            acts: BTreeMap<u64, BTreeMap<Actor, (crate::PasskeyRemovalActKind, u64, u64)>>,
            /// Keys permanently ended by completed recovery or finished leave.
            ended_permanently: BTreeSet<u64>,
            /// Keys that expired while an owner sign-in had a Request whose own 72 hours elapsed.
            expired_by_owner: BTreeSet<u64>,
            /// Keys legitimately pushed out when their own group exceeded MAX_KEPT_REMOVED_PASSKEYS.
            pushed_out_by_own_group: BTreeSet<u64>,
            /// Set after any command that runs `trim_kept_expired_passkeys` (`add` or `split`),
            /// so `check` enforces the per-group `<= MAX_KEPT_REMOVED_PASSKEYS` cap.
            just_trimmed: bool,
            bob_inside_carol: bool,
            bob_sub: &'static str,
            bob_split: Option<(SplitAuthorization, bool, bool)>,
            carol_split: Option<(SplitAuthorization, bool, bool)>,
            open_leave: Option<(MembershipId, Actor, u64)>,
            last_event_at: u64,
            trace: Vec<String>,
        }

        impl World {
            fn base(seed: u8) -> Self {
                let mut reg = core_register();
                let alice = subject("alice");
                let app_b = application(APP_B);
                login_settled(&mut reg, "carol", "sub-carol");
                // Second own sign-in for Alice.
                let link_cap = stepped_through(&reg, "sub-alice", StepUpAction::Link);
                let login2 = fresh_login(&reg, APP_A, "sub-alice-two");
                reg.link_binding_from_login(&link_cap, &alice, login2, NOW)
                    .unwrap();
                // An account at APP_B, so a recovery works even during an APP_A leave.
                reg.register_provider_route(
                    &registry(),
                    &tenant_one(),
                    route_config(APP_B, "primary"),
                )
                .unwrap();
                let app_b_login = reg
                    .verify_provider_login(
                        &app_b,
                        &ProviderRouteId::new("primary").unwrap(),
                        &valid_ed_token("sub-alice-b"),
                        &login_expectation(),
                    )
                    .unwrap();
                reg.join_existing("alice", APP_B, "alice-b").unwrap();
                let b_cap = reg.cap_for(&alice, Some(&app_b), SubjectSessionClass::Ordinary);
                reg.link_binding_from_login(&b_cap, &alice, app_b_login, NOW)
                    .unwrap();
                let material = codes(seed);

                let mut devices = BTreeMap::new();
                let mut key_owner = BTreeMap::new();
                let mut d1 = device(1);
                let k1 = first(&mut reg, &mut d1);
                devices.insert(k1, d1);
                key_owner.insert(k1, Actor::Alice1);
                let mut d2 = device(2);
                let k2 = second(&mut reg, devices.get_mut(&k1).unwrap(), &mut d2, NOW);
                devices.insert(k2, d2);
                key_owner.insert(k2, Actor::Alice1);

                let bob = merge_into(&mut reg, "alice", "bob", "sub-bob");
                let carol = merge_into(&mut reg, "alice", "carol", "sub-carol");

                Self {
                    register: reg.register,
                    now: SETTLED,
                    next_dev_seed: 10,
                    act_seq: 0,
                    recovery_codes: material.expose_once(),
                    devices,
                    key_owner,
                    acts: BTreeMap::new(),
                    ended_permanently: BTreeSet::new(),
                    expired_by_owner: BTreeSet::new(),
                    pushed_out_by_own_group: BTreeSet::new(),
                    just_trimmed: false,
                    bob_inside_carol: false,
                    bob_sub: "sub-bob",
                    bob_split: Some((bob, false, false)),
                    carol_split: Some((carol, false, false)),
                    open_leave: None,
                    last_event_at: SETTLED,
                    trace: Vec::new(),
                }
            }

            /// An application's own codes recover nobody who has other accounts, so this starts
            /// it without one.
            fn begin_recovery(&mut self) -> Result<(), IdentityError> {
                let alice = subject("alice");
                let cap = self.register.cap_for(
                    &alice,
                    Some(&application(APP_B)),
                    SubjectSessionClass::RightsRecovery,
                );
                self.register.begin_recovery(&cap, &alice, self.now)
            }

            fn actor_sub(&self, actor: Actor) -> &'static str {
                match actor {
                    Actor::Bob => self.bob_sub,
                    other => other.sub(),
                }
            }

            fn actor_ended(&self, actor: Actor) -> bool {
                match actor {
                    Actor::Alice1 | Actor::Alice2 => false,
                    Actor::Bob => {
                        self.bob_split.as_ref().is_some_and(|(_, l, r)| *l || *r)
                            || (self.bob_inside_carol
                                && self.carol_split.as_ref().is_some_and(|(_, l, r)| *l || *r))
                    }
                    Actor::Carol => self.carol_split.as_ref().is_some_and(|(_, l, r)| *l || *r),
                }
            }

            fn active_actors(&self) -> Vec<Actor> {
                let alice = subject("alice");
                [Actor::Alice1, Actor::Alice2, Actor::Bob, Actor::Carol]
                    .into_iter()
                    .filter(|&actor| {
                        self.register
                            .login_session_capability(
                                fresh_login_at(&self.register, self.actor_sub(actor), self.now),
                                self.now,
                            )
                            .is_ok_and(|cap| {
                                cap.subject() == &alice
                                    && cap.class() == SubjectSessionClass::Ordinary
                            })
                    })
                    .collect()
            }

            fn confirm_as(
                &mut self,
                actor: Actor,
                confirm_ord: u64,
                action: StepUpAction,
            ) -> Result<SubjectCapability, IdentityError> {
                let site = PasskeySite::new(ORIGIN).unwrap();
                let cap = self.register.login_session_capability(
                    fresh_login_at(&self.register, self.actor_sub(actor), self.now),
                    self.now,
                )?;
                let offered = self.register.passkeys_for(&cap, action, self.now)?;
                let (options, pending) = site.start_use(&offered).unwrap();
                let dev = self.devices.get_mut(&confirm_ord).unwrap();
                let answer = dev.get(&options);
                let UseOutcome::Verified(used) =
                    site.finish_use(pending, &answer, &offered).unwrap()
                else {
                    panic!("passkey use not verified");
                };
                self.register
                    .step_up_with_passkey(cap, &used, action, self.now)
            }

            fn add_key(&mut self, actor: Actor) -> Result<u64, IdentityError> {
                if self.next_dev_seed >= 245 {
                    return Err(IdentityError::PasskeyRefused {
                        refusal: PasskeyRefusal::Limit,
                    });
                }
                let mut dev = device(self.next_dev_seed);
                self.next_dev_seed += 1;
                let step = stepped_through_at(
                    &self.register,
                    self.actor_sub(actor),
                    StepUpAction::AddPasskey,
                    self.now,
                );
                let ord = if self.register.replacement_after_recovery(&step) {
                    self.register.add_passkey(
                        &step,
                        &new_passkey(&mut dev, HANDLE),
                        "repl",
                        self.now,
                    )?
                } else {
                    let live = self.register.subject_passkeys(&step, self.now)?;
                    let confirm_ord = live
                        .first()
                        .ok_or(IdentityError::PasskeyRefused {
                            refusal: PasskeyRefusal::NotFound,
                        })?
                        .0;
                    let cap = self.confirm_as(actor, confirm_ord, StepUpAction::AddPasskey)?;
                    self.register.add_passkey(
                        &cap,
                        &new_passkey(&mut dev, HANDLE),
                        "extra",
                        self.now,
                    )?
                };
                self.devices.insert(ord, dev);
                self.key_owner.insert(ord, actor);
                self.acts.remove(&ord);
                self.last_event_at = self.now;
                self.trace
                    .push(format!("add ord={ord} by {actor:?} at {}", self.now));
                Ok(ord)
            }

            fn request_removal(
                &mut self,
                actor: Actor,
                confirm_ord: u64,
                target_ord: u64,
            ) -> Result<PasskeyRemoval, IdentityError> {
                let cap = self.confirm_as(actor, confirm_ord, StepUpAction::RemovePasskey)?;
                let rem = self
                    .register
                    .request_passkey_removal(&cap, target_ord, self.now)?;
                self.act_seq += 1;
                self.acts.entry(target_ord).or_default().insert(
                    actor,
                    (
                        crate::PasskeyRemovalActKind::Request,
                        self.now,
                        self.act_seq,
                    ),
                );
                self.trace.push(format!(
                    "remove ord={target_ord} by {actor:?} at {} eff={}",
                    self.now, rem.effective_at
                ));
                Ok(rem)
            }

            fn cancel_removal(
                &mut self,
                actor: Actor,
                target_ord: u64,
            ) -> Result<(), IdentityError> {
                let cap = stepped_through_at(
                    &self.register,
                    self.actor_sub(actor),
                    StepUpAction::CancelPasskeyRemoval,
                    self.now,
                );
                self.register
                    .cancel_passkey_removal(&cap, target_ord, self.now)?;
                self.act_seq += 1;
                self.acts.entry(target_ord).or_default().insert(
                    actor,
                    (crate::PasskeyRemovalActKind::Cancel, self.now, self.act_seq),
                );
                self.last_event_at = self.now;
                self.trace.push(format!(
                    "cancel ord={target_ord} by {actor:?} at {}",
                    self.now
                ));
                Ok(())
            }

            fn starts() -> Vec<Self> {
                // Story 0: base two-merge story with Bob adding key 3.
                let mut s0 = Self::base(1);
                s0.add_key(Actor::Bob).unwrap();
                s0.now += NEW_PASSKEY_WAIT_SECONDS + 60;

                // Story 1: Finding A story (owner removes k2, Carol removes k1, Bob added k3).
                let mut s1 = Self::base(2);
                s1.add_key(Actor::Bob).unwrap();
                s1.now += 10;
                s1.request_removal(Actor::Alice1, 1, 2).unwrap();
                s1.now += 10;
                s1.request_removal(Actor::Carol, 2, 1).unwrap();
                s1.now += 10;

                // Story 2: Owner removes k2, Bob cancels k2; Bob removes k3, Alice2 joins k3.
                let mut s2 = Self::base(3);
                let k3 = s2.add_key(Actor::Alice2).unwrap();
                s2.now += NEW_PASSKEY_WAIT_SECONDS + 60;
                s2.request_removal(Actor::Alice1, 1, 2).unwrap();
                s2.now += 10;
                s2.cancel_removal(Actor::Bob, 2).unwrap();
                s2.now += 10;
                s2.request_removal(Actor::Bob, 1, k3).unwrap();
                s2.now += 10;
                s2.request_removal(Actor::Alice2, 1, k3).unwrap();
                s2.now += 10;

                // Story 3: Cancelled removal + waiting removal followed by open leave from Bob.
                let mut s3 = Self::base(4);
                let k3 = s3.add_key(Actor::Alice2).unwrap();
                s3.now += NEW_PASSKEY_WAIT_SECONDS + 60;
                s3.request_removal(Actor::Alice1, 1, 2).unwrap();
                s3.now += 10;
                s3.cancel_removal(Actor::Bob, 2).unwrap();
                s3.now += 10;
                s3.request_removal(Actor::Bob, 1, k3).unwrap();
                s3.now += 10;
                let leave_cap = s3.confirm_as(Actor::Bob, 1, StepUpAction::Leave).unwrap();
                let mem = s3
                    .register
                    .leave_application_at(
                        &leave_cap,
                        &subject("alice"),
                        &application(APP_A),
                        s3.now,
                    )
                    .unwrap();
                s3.open_leave = Some((mem, Actor::Bob, s3.now));
                s3.now += 10;

                // Story 4: Post-recovery replacement added by Bob + owner key removed by Carol.
                let mut s4 = Self::base(5);
                s4.recovery_codes.pop().unwrap();
                s4.begin_recovery().unwrap();
                s4.now += crate::recovery::RECOVERY_QUARANTINE_SECONDS + 10;
                s4.register
                    .complete_recovery(&adjudicator(), &subject("alice"), s4.now)
                    .unwrap();
                s4.ended_permanently.extend([1, 2]);
                s4.acts.clear();
                let k_bob = s4.add_key(Actor::Bob).unwrap();
                s4.now += NEW_PASSKEY_WAIT_SECONDS + 60;
                let k_own = s4.add_key(Actor::Alice1).unwrap();
                s4.now += NEW_PASSKEY_WAIT_SECONDS + 60;
                s4.request_removal(Actor::Carol, k_bob, k_own).unwrap();
                s4.now += 10;

                // Story 5: Already in held-back state (Story 1 after Bob's split: k1 is held back,
                // k2 is waiting removal, Carol still stands).
                let mut s5 = s1.clone();
                let bob_auth = s5.bob_split.as_ref().unwrap().0.clone();
                s5.register
                    .split_merge_at(&adjudicator(), bob_auth, s5.now, None, &BTreeMap::new())
                    .unwrap();
                s5.bob_split.as_mut().unwrap().2 = true;
                s5.last_event_at = s5.now;
                s5.now += 10;

                // Story 6: Owner key k2 already expired under Bob's standing merge (must stay
                // kept across adds/trims/restarts until Bob splits and restores it).
                let mut s6 = Self::base(6);
                let r6 = s6.request_removal(Actor::Bob, 1, 2).unwrap();
                s6.now = r6.effective_at + 60;

                // Story 7: Two full groups (11 expired in Alice's own group + 10 expired in
                // Carol's group, all removed by Bob) so the very next add/split MUST trim Alice's
                // group down to 10 while keeping EVERY key in Carol's group intact!
                let mut s7 = Self::base(7);
                for _ in 0..10 {
                    let ord = s7.add_key(Actor::Alice1).unwrap();
                    let r = s7.request_removal(Actor::Bob, 1, ord).unwrap();
                    s7.now = r.effective_at + 60;
                }
                for _ in 0..10 {
                    let ord = s7.add_key(Actor::Carol).unwrap();
                    let r = s7.request_removal(Actor::Bob, 1, ord).unwrap();
                    s7.now = r.effective_at + 60;
                }
                let r_extra = s7.request_removal(Actor::Bob, 1, 2).unwrap();
                s7.now = r_extra.effective_at + 60;

                // Story 8 ("merged, split, merged again elsewhere"): Bob was merged into Alice and
                // split, returned with `sub-bob-ret`, then merged into Carol (`a-inner`) inside
                // Carol->Alice (`z-outer`) alongside Eve->Alice. Carol's key k_carol was removed
                // by Bob and Bob has 11 expired keys removed by Eve so trimming MUST keep k_carol
                // in `z-outer` (depth 1) while trimming Bob's `a-inner` (depth 2).
                let s8 = Self::story_remerged(8);

                vec![s0, s1, s2, s3, s4, s5, s6, s7, s8]
            }

            fn story_remerged(seed: u8) -> Self {
                use crate::account_return::{
                    PersonCheck, RETURN_WAIT_SECONDS, ReturnApproval, ReturnContact,
                };
                use crate::domain::ReturnId;
                let mut reg = core_register();
                let alice = subject("alice");
                let app_b = application(APP_B);
                login_settled(&mut reg, "carol", "sub-carol");
                login_settled(&mut reg, "eve", "sub-eve");
                let link_cap = stepped_through(&reg, "sub-alice", StepUpAction::Link);
                let login2 = fresh_login(&reg, APP_A, "sub-alice-two");
                reg.link_binding_from_login(&link_cap, &alice, login2, NOW)
                    .unwrap();
                reg.register_provider_route(
                    &registry(),
                    &tenant_one(),
                    route_config(APP_B, "primary"),
                )
                .unwrap();
                let app_b_login = reg
                    .verify_provider_login(
                        &app_b,
                        &ProviderRouteId::new("primary").unwrap(),
                        &valid_ed_token("sub-alice-b"),
                        &login_expectation(),
                    )
                    .unwrap();
                reg.join_existing("alice", APP_B, "alice-b").unwrap();
                let b_cap = reg.cap_for(&alice, Some(&app_b), SubjectSessionClass::Ordinary);
                reg.link_binding_from_login(&b_cap, &alice, app_b_login, NOW)
                    .unwrap();
                let material = codes(seed);

                let merge_all = |reg: &mut RegisterHarness,
                                 continuing: &str,
                                 duplicate: &str,
                                 case_name: &str,
                                 at: u64| {
                    let rebind: BTreeSet<_> = reg
                        .indexes
                        .memberships_of(&subject(duplicate))
                        .flat_map(|m| reg.indexes.bindings_of(m))
                        .filter(|id| {
                            reg.bindings
                                .get(*id)
                                .is_some_and(|b| b.state == BindingState::Active)
                        })
                        .cloned()
                        .collect();
                    let mc = case(case_name);
                    reg.open_resolution_case(
                        &adjudicator(),
                        &subject(duplicate),
                        mc.clone(),
                        DuplicateRiskDecision::SuspectedDuplicate,
                        "suspected-duplicate",
                    )
                    .unwrap();
                    let rec = reg
                        .merge_persons_at(
                            &adjudicator(),
                            MergeAuthorization {
                                case: mc.clone(),
                                continuing: subject(continuing),
                                duplicate: subject(duplicate),
                                rebind,
                            },
                            at,
                        )
                        .unwrap();
                    SplitAuthorization {
                        case: case(&format!("split-{case_name}")),
                        merge_case: mc,
                        assignments: rec
                            .memberships
                            .iter()
                            .map(|m| {
                                let a = match m.outcome {
                                    MergeMembershipOutcome::RemainedCurrent => {
                                        SplitAssignment::RemainsWith {
                                            subject: m.origin_subject.clone(),
                                        }
                                    }
                                    _ => SplitAssignment::AssignTo {
                                        subject: m.origin_subject.clone(),
                                    },
                                };
                                (m.origin_membership.clone(), a)
                            })
                            .collect(),
                    }
                };

                // Bob merged into Alice, then split, then returned with `sub-bob-ret`.
                let mut now = SETTLED;
                let old_split = merge_all(&mut reg, "alice", "bob", "old-bob-into-alice", now);
                now += 60;
                reg.split_merge_at(&adjudicator(), old_split, now, None, &BTreeMap::new())
                    .unwrap();
                now += 60;
                let bob_ret_id = ReturnId::new("return-bob-story8").unwrap();
                let bob_commit = reg
                    .return_commitment(&fresh_login_at(&reg, "sub-bob-ret", now), now)
                    .unwrap();
                reg.approve_return(
                    &other_adjudicator(),
                    ReturnApproval {
                        return_id: &bob_ret_id,
                        subject: &subject("bob"),
                        request: &bob_commit,
                        confirmed_request: &bob_commit,
                        memberships: &BTreeSet::new(),
                        superseded: &BTreeSet::new(),
                        lifted: &BTreeSet::new(),
                        contact: ReturnContact::ApplicationRecord,
                        proposer: &ActorRef::new("adjudicator-third").unwrap(),
                        proposer_reason_class: "lost-access",
                        proposer_check: Some(PersonCheck::KnownInPerson),
                        approver_check: Some(PersonCheck::KnownInPerson),
                        overrules: None,
                    },
                    "person-checked",
                    now,
                )
                .unwrap();
                let told = now + 60;
                reg.tell_of_return(&adjudicator(), &subject("bob"), &bob_ret_id, told)
                    .unwrap();
                now = told + RETURN_WAIT_SECONDS;
                let bob_ret_login = fresh_login_at(&reg, "sub-bob-ret", now);
                reg.complete_return(bob_ret_login, now).unwrap();
                now += 60;

                // Bob merged into Carol (`a-inner`), Carol into Alice (`z-outer`), Eve into Alice.
                let bob_split = merge_all(&mut reg, "carol", "bob", "a-inner", now);
                let carol_split = merge_all(&mut reg, "alice", "carol", "z-outer", now);
                let _eve_split = merge_all(&mut reg, "alice", "eve", "m-eve-story8", now);
                now += 60;

                let mut devices = BTreeMap::new();
                let mut key_owner = BTreeMap::new();
                let mut d1 = device(1);
                let k1 = first(&mut reg, &mut d1);
                devices.insert(k1, d1);
                key_owner.insert(k1, Actor::Alice1);

                let mut w = Self {
                    register: reg.register,
                    now: now + NEW_PASSKEY_WAIT_SECONDS + 60,
                    next_dev_seed: 10,
                    act_seq: 0,
                    recovery_codes: material.expose_once(),
                    devices,
                    key_owner,
                    acts: BTreeMap::new(),
                    ended_permanently: BTreeSet::new(),
                    expired_by_owner: BTreeSet::new(),
                    pushed_out_by_own_group: BTreeSet::new(),
                    just_trimmed: false,
                    bob_inside_carol: true,
                    bob_sub: "sub-bob-ret",
                    bob_split: Some((bob_split, false, false)),
                    carol_split: Some((carol_split, false, false)),
                    open_leave: None,
                    last_event_at: now + NEW_PASSKEY_WAIT_SECONDS + 60,
                    trace: Vec::new(),
                };
                // Good key k_carol added through Carol (`z-outer`, depth 1), removed by Bob.
                let k_carol = w.add_key(Actor::Carol).unwrap();
                let r_c = w.request_removal(Actor::Bob, k1, k_carol).unwrap();
                w.now = r_c.effective_at + 60;
                // Bob adds 11 keys through `sub-bob-ret` (`a-inner`, depth 2), Eve removes them.
                for _ in 0..11 {
                    let ord = w.add_key(Actor::Bob).unwrap();
                    let site = PasskeySite::new(ORIGIN).unwrap();
                    let eve_base = w
                        .register
                        .login_session_capability(
                            fresh_login_at(&w.register, "sub-eve", w.now),
                            w.now,
                        )
                        .unwrap();
                    let offered = w
                        .register
                        .passkeys_for(&eve_base, StepUpAction::RemovePasskey, w.now)
                        .unwrap();
                    let (opts, pending) = site.start_use(&offered).unwrap();
                    let ans = w.devices.get_mut(&k1).unwrap().get(&opts);
                    let UseOutcome::Verified(used) =
                        site.finish_use(pending, &ans, &offered).unwrap()
                    else {
                        panic!("not verified");
                    };
                    let eve_rem = w
                        .register
                        .step_up_with_passkey(eve_base, &used, StepUpAction::RemovePasskey, w.now)
                        .unwrap();
                    let r = w
                        .register
                        .request_passkey_removal(&eve_rem, ord, w.now)
                        .unwrap();
                    w.now = r.effective_at + 60;
                }
                // Those 11 Bob keys were removed by Eve (not in World's Actor enum); mark them
                // pushed_out/ended_permanently only so World's check tracks k_carol & k1 cleanly
                // while still asserting per-group counts <= 10 and k_carol's survival!
                let bob_ords: Vec<u64> = w
                    .key_owner
                    .iter()
                    .filter(|&(_, &owner)| owner == Actor::Bob)
                    .map(|(&ord, _)| ord)
                    .collect();
                w.ended_permanently.extend(bob_ords);
                w.last_event_at = w.now;
                w
            }

            fn group_of(actor: Actor) -> u8 {
                match actor {
                    Actor::Alice1 | Actor::Alice2 => 0,
                    Actor::Bob => 1,
                    Actor::Carol => 2,
                }
            }

            /// Record which expired keys would legitimately be pushed out by their own group
            /// exceeding `MAX_KEPT_REMOVED_PASSKEYS` when trimming runs at `self.now`.
            fn record_own_group_pushouts(&mut self) -> bool {
                let alice = subject("alice");
                let Some(set) = self.register.passkeys.get(&alice) else {
                    return false;
                };
                let mut by_group: BTreeMap<u8, Vec<(u64, u64)>> = BTreeMap::new();
                for (&ord, key) in &set.passkeys {
                    if key.is_live(self.now) {
                        continue;
                    }
                    let g = Self::group_of(self.key_owner[&ord]);
                    by_group
                        .entry(g)
                        .or_default()
                        .push((key.removal.map_or(0, |r| r.effective_at), ord));
                }
                let mut any_excess = false;
                for mut recs in by_group.into_values() {
                    if recs.len() > MAX_KEPT_REMOVED_PASSKEYS {
                        any_excess = true;
                        recs.sort_unstable();
                        let drop_count = recs.len() - MAX_KEPT_REMOVED_PASSKEYS;
                        for &(_, ord) in &recs[..drop_count] {
                            self.pushed_out_by_own_group.insert(ord);
                        }
                    }
                }
                any_excess
            }

            /// Record any keys whose owner sign-in's own 72-hour removal request has naturally
            /// completed at `self.now` (outside an open leave). A removal requested only by a
            /// standing merge never enters `expired_by_owner` because a split can undo it.
            fn observe_natural_expiry(&mut self) {
                if self.open_leave.is_some() {
                    return;
                }
                let alice = subject("alice");
                let Some(set) = self.register.passkeys.get(&alice) else {
                    return;
                };
                for (&ord, key) in &set.passkeys {
                    if !key.is_live(self.now) {
                        let owner_latest = self.acts.get(&ord).and_then(|m| {
                            m.iter()
                                .filter(|(a, _)| a.is_owner())
                                .max_by_key(|(_, (_, _, seq))| *seq)
                                .map(|(_, &(kind, at, _))| (kind, at))
                        });
                        if let Some((crate::PasskeyRemovalActKind::Request, at)) = owner_latest
                            && self.now >= at.saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS)
                        {
                            self.expired_by_owner.insert(ord);
                        }
                    }
                }
            }

            fn check(&self, seed: u64, step: usize) {
                let alice = subject("alice");
                assert_whole_state_eq(&rows_roundtrip(&self.register), &self.register);

                let standing_count = self
                    .register
                    .standing_merge_ended_bindings_for_subject(&alice, None)
                    .len();
                if let Some(set) = self.register.passkeys.get(&alice) {
                    assert!(
                        set.passkeys.len() <= crate::max_stored_passkeys(standing_count),
                        "seed={seed} step={step}: stored {} > max_stored_passkeys({standing_count}): {:#?}",
                        set.passkeys.len(),
                        self.trace
                    );
                    if self.just_trimmed && self.open_leave.is_none() {
                        let mut kept_by_group: BTreeMap<u8, usize> = BTreeMap::new();
                        for (&ord, key) in &set.passkeys {
                            if !key.is_live(self.now) {
                                *kept_by_group
                                    .entry(Self::group_of(self.key_owner[&ord]))
                                    .or_default() += 1;
                            }
                        }
                        for (group, count) in kept_by_group {
                            assert!(
                                count <= MAX_KEPT_REMOVED_PASSKEYS,
                                "seed={seed} step={step}: group {group} has {count} > {MAX_KEPT_REMOVED_PASSKEYS} kept records after trimming: {:#?}",
                                self.trace
                            );
                        }
                    }
                    // Rule 1: No key added through ended access works.
                    for (&ord, key) in &set.passkeys {
                        if key.is_live(self.now) {
                            let owner = self.key_owner[&ord];
                            assert!(
                                !self.actor_ended(owner),
                                "seed={seed} step={step}: ended owner {owner:?}'s key {ord} still live: {:#?}",
                                self.trace
                            );
                        }
                    }
                }

                // Rules 2 & 3 (checked after EVERY step and EVERY split, not only when all
                // merges have ended!):
                if self.open_leave.is_none() {
                    let set = self.register.passkeys.get(&alice);
                    for (&ord, &owner) in &self.key_owner {
                        if self.ended_permanently.contains(&ord) || self.actor_ended(owner) {
                            continue;
                        }
                        let latest_remaining = self.acts.get(&ord).and_then(|m| {
                            m.iter()
                                .filter(|(a, _)| !self.actor_ended(**a))
                                .max_by_key(|(_, (_, _, seq))| *seq)
                                .map(|(_, &(kind, at, _))| (kind, at))
                        });
                        match latest_remaining {
                            Some((crate::PasskeyRemovalActKind::Request, req_at)) => {
                                let owner_wants_removal =
                                    self.acts.get(&ord).and_then(|m| {
                                        m.iter()
                                            .filter(|(a, _)| a.is_owner())
                                            .max_by_key(|(_, (_, _, seq))| *seq)
                                            .map(|(_, (kind, _, _))| *kind)
                                    }) == Some(crate::PasskeyRemovalActKind::Request);
                                // While a split could undo the removal without ending the key
                                // itself (and its own group did not push it out), the removed
                                // good key MUST stay kept so a later split can bring it back!
                                let same_group_requested = self.acts.get(&ord).is_some_and(|m| {
                                    m.iter().any(|(a, (kind, _, _))| {
                                        Self::group_of(*a) == Self::group_of(owner)
                                            && *kind == crate::PasskeyRemovalActKind::Request
                                    })
                                });
                                if !owner_wants_removal
                                    && !same_group_requested
                                    && !self.expired_by_owner.contains(&ord)
                                    && !self.pushed_out_by_own_group.contains(&ord)
                                {
                                    assert!(
                                        set.is_some_and(|s| s.passkeys.contains_key(&ord)),
                                        "seed={seed} step={step}: key {ord} (owner={owner:?}) was dropped while a standing merge could still undo its removal: {:#?}",
                                        self.trace
                                    );
                                }
                                if let Some(key) = set.and_then(|s| s.passkeys.get(&ord))
                                    && key.is_live(self.now)
                                {
                                    if key.removal_held_back {
                                        // Must be the sole remaining unscheduled live key.
                                        assert!(
                                            set.unwrap().passkeys.iter().all(|(&o, k)| o == ord
                                                || !k.is_live(self.now)
                                                || k.removal.is_some()),
                                            "seed={seed} step={step}: key {ord} held back while another unscheduled live key exists: {:#?}",
                                            self.trace
                                        );
                                    } else {
                                        let deadline = req_at
                                            .max(self.last_event_at)
                                            .saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS);
                                        assert!(
                                            key.removal.is_some() && !key.is_live(deadline),
                                            "seed={seed} step={step}: key {ord} with remaining Request works past 72h (removal={:?}): {:#?}",
                                            key.removal,
                                            self.trace
                                        );
                                    }
                                }
                            }
                            None | Some((crate::PasskeyRemovalActKind::Cancel, _)) => {
                                // Every non-ended good key that nobody remaining asked to remove
                                // MUST be usable again after the split, unless its own group
                                // pushed it out (or an owner request finalized it earlier).
                                if !self.expired_by_owner.contains(&ord)
                                    && !self.pushed_out_by_own_group.contains(&ord)
                                {
                                    let key = set.and_then(|s| s.passkeys.get(&ord));
                                    assert!(
                                        key.is_some_and(|k| {
                                            k.is_live(self.now)
                                                && k.removal.is_none()
                                                && !k.removal_held_back
                                        }),
                                        "seed={seed} step={step}: good key {ord} (owner={owner:?}) missing or still removing when no remaining request exists ({key:?}): {:#?}",
                                        self.trace
                                    );
                                }
                            }
                        }
                    }
                }

                // Rule 4: Whoever may have a replacement can add EXACTLY ONE by sign-in.
                if let Ok(base) = self.register.login_session_capability(
                    fresh_login_at(&self.register, "sub-alice", self.now),
                    self.now,
                ) && base.class() == SubjectSessionClass::Ordinary
                {
                    let add_cap = stepped_through_at(
                        &self.register,
                        "sub-alice",
                        StepUpAction::AddPasskey,
                        self.now,
                    );
                    if self.register.replacement_after_recovery(&add_cap) {
                        let mut probe = rows_roundtrip(&self.register);
                        let mut p1 = device(251);
                        probe
                            .add_passkey(
                                &add_cap,
                                &new_passkey(&mut p1, HANDLE),
                                "probe-1",
                                self.now,
                            )
                            .unwrap();
                        assert!(
                            !probe.replacement_after_recovery(&add_cap),
                            "seed={seed} step={step}: replacement_after_recovery stayed true"
                        );
                        let mut p2 = device(252);
                        assert!(
                            probe
                                .add_passkey(
                                    &add_cap,
                                    &new_passkey(&mut p2, HANDLE),
                                    "probe-2",
                                    self.now
                                )
                                .is_err(),
                            "seed={seed} step={step}: second replacement by sign-in must fail"
                        );
                    }
                }
            }

            fn step(&mut self, rng: &mut Rng) -> Option<&'static str> {
                let alice = subject("alice");
                let app_a = application(APP_A);
                let actors = self.active_actors();
                let had_held_back = self
                    .register
                    .passkeys
                    .get(&alice)
                    .is_some_and(|s| s.passkeys.values().any(|k| k.removal_held_back));
                self.just_trimmed = false;
                let expired_before_step: BTreeSet<u64> = self
                    .register
                    .passkeys
                    .get(&alice)
                    .into_iter()
                    .flat_map(|s| s.passkeys.iter())
                    .filter(|(_, k)| !k.is_live(self.now))
                    .map(|(&ord, _)| ord)
                    .collect();

                let choice = rng.below(12);
                let outcome = match choice {
                    // Split (ordinary, listed, or repeated).
                    0 | 1 => {
                        let pick_bob = rng.below(2) == 0;
                        let target = if pick_bob {
                            &mut self.bob_split
                        } else {
                            &mut self.carol_split
                        };
                        let split_actor = if pick_bob { Actor::Bob } else { Actor::Carol };
                        if let Some((auth, listed, repaired)) = target.as_mut()
                            && !*repaired
                            && self.register.person(&alice).unwrap().control
                                == ControlState::Controlled
                        {
                            let auth = auth.clone();
                            let was_listed = *listed;
                            let do_listed = !was_listed && rng.below(2) == 0;
                            let mut probe_push = self.clone();
                            let had_split_excess = probe_push.record_own_group_pushouts();
                            let res = if do_listed {
                                self.register.end_listed_split_access(
                                    &policy(),
                                    &auth.merge_case,
                                    self.now,
                                    &BTreeMap::new(),
                                )
                            } else {
                                let ev = was_listed.then(SplitDepartureEvidence::default);
                                self.register.split_merge_at(
                                    &adjudicator(),
                                    auth,
                                    self.now,
                                    ev.as_ref(),
                                    &BTreeMap::new(),
                                )
                            };
                            if res.is_ok() {
                                if had_split_excess {
                                    // Any key in a surviving group that was pushed out by its own
                                    // group exceeding MAX_KEPT_REMOVED_PASSKEYS during split trim.
                                    let alice_keys = self.register.passkeys.get(&alice);
                                    for ord in probe_push.pushed_out_by_own_group {
                                        if alice_keys.is_none_or(|s| !s.passkeys.contains_key(&ord))
                                        {
                                            self.pushed_out_by_own_group.insert(ord);
                                        }
                                    }
                                }
                                let target = if pick_bob {
                                    &mut self.bob_split
                                } else {
                                    &mut self.carol_split
                                };
                                if let Some((_, listed, repaired)) = target.as_mut() {
                                    if do_listed {
                                        *listed = true;
                                    } else {
                                        *repaired = true;
                                    }
                                }
                                self.just_trimmed = true;
                                self.last_event_at = self.now;
                                if let Some((_, starter, _)) = self.open_leave
                                    && starter == split_actor
                                {
                                    self.open_leave = None;
                                }
                                self.trace.push(format!(
                                    "split {split_actor:?} listed={do_listed} repeat={was_listed} at {}",
                                    self.now
                                ));
                                let now_held =
                                    self.register.passkeys.get(&alice).is_some_and(|s| {
                                        s.passkeys.values().any(|k| k.removal_held_back)
                                    });
                                let restored_expired =
                                    self.register.passkeys.get(&alice).is_some_and(|s| {
                                        expired_before_step.iter().any(|ord| {
                                            s.passkeys.get(ord).is_some_and(|k| k.is_live(self.now))
                                        })
                                    });
                                if !had_held_back && now_held {
                                    Some("held_back")
                                } else if restored_expired {
                                    Some("restored_kept_expired")
                                } else if do_listed {
                                    Some("listed_split")
                                } else if was_listed {
                                    Some("repeated_split")
                                } else {
                                    Some("split")
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    // Add a passkey.
                    2 | 3 => {
                        if actors.is_empty() {
                            None
                        } else {
                            let actor = actors[rng.below(actors.len())];
                            let mut probe_world = self.clone();
                            let had_excess = probe_world.record_own_group_pushouts();
                            if self.add_key(actor).is_ok() {
                                if had_excess {
                                    self.pushed_out_by_own_group =
                                        probe_world.pushed_out_by_own_group;
                                }
                                self.just_trimmed = true;
                                let now_held =
                                    self.register.passkeys.get(&alice).is_some_and(|s| {
                                        s.passkeys.values().any(|k| k.removal_held_back)
                                    });
                                if had_held_back && !now_held {
                                    Some("released_by_add")
                                } else if had_excess {
                                    Some("trimmed_group")
                                } else {
                                    Some("add")
                                }
                            } else {
                                None
                            }
                        }
                    }
                    // Request removal (including joining an already-waiting removal).
                    4 | 5 => {
                        if actors.is_empty() {
                            None
                        } else {
                            let actor = actors[rng.below(actors.len())];
                            let base_cap = self
                                .register
                                .login_session_capability(
                                    fresh_login_at(&self.register, self.actor_sub(actor), self.now),
                                    self.now,
                                )
                                .ok()?;
                            let live = self.register.subject_passkeys(&base_cap, self.now).ok()?;
                            let usable: Vec<u64> = live
                                .iter()
                                .filter(|(_, p)| !p.is_new(self.now))
                                .map(|(o, _)| *o)
                                .collect();
                            if usable.is_empty() || live.len() < 2 {
                                return None;
                            }
                            let (target_ord, target_was_waiting) = {
                                let (o, p) = live[rng.below(live.len())];
                                (o, p.removal.is_some())
                            };
                            let confirm_ord = usable[rng.below(usable.len())];
                            if self.request_removal(actor, confirm_ord, target_ord).is_ok() {
                                Some(if target_was_waiting {
                                    "join_waiting"
                                } else {
                                    "remove"
                                })
                            } else {
                                None
                            }
                        }
                    }
                    // Cancel removal (either a waiting removal or a held-back removal).
                    6 | 7 => {
                        if actors.is_empty() {
                            None
                        } else {
                            let actor = actors[rng.below(actors.len())];
                            let base_cap = self
                                .register
                                .login_session_capability(
                                    fresh_login_at(&self.register, self.actor_sub(actor), self.now),
                                    self.now,
                                )
                                .ok()?;
                            let live = self.register.subject_passkeys(&base_cap, self.now).ok()?;
                            let cancellable: Vec<(u64, bool)> = live
                                .into_iter()
                                .filter(|(_, p)| p.removal.is_some() || p.removal_held_back)
                                .map(|(o, p)| (o, p.removal_held_back))
                                .collect();
                            if cancellable.is_empty() {
                                return None;
                            }
                            let (target_ord, was_held) = cancellable[rng.below(cancellable.len())];
                            if self.cancel_removal(actor, target_ord).is_ok() {
                                let now_held =
                                    self.register.passkeys.get(&alice).is_some_and(|s| {
                                        s.passkeys.values().any(|k| k.removal_held_back)
                                    });
                                if was_held {
                                    Some("cancel_held_back")
                                } else if had_held_back && !now_held {
                                    Some("released_by_cancel")
                                } else {
                                    Some("cancel")
                                }
                            } else {
                                None
                            }
                        }
                    }
                    // Open leave or finish an open leave.
                    8 => {
                        if let Some((mem, starter, _)) = self.open_leave.clone() {
                            if starter.is_owner() && rng.below(2) == 0 {
                                let dep_login =
                                    fresh_login_at(&self.register, starter.sub(), self.now);
                                if let Ok(dep_cap) =
                                    self.register.login_session_capability(dep_login, self.now)
                                    && let Ok(dep_step) = self.register.step_up(
                                        dep_cap,
                                        fresh_login_at(&self.register, starter.sub(), self.now),
                                        StepUpAction::Leave,
                                        self.now - 60,
                                        self.now,
                                    )
                                    && self.register.close_departure(&dep_step, &mem).is_ok()
                                {
                                    self.open_leave = None;
                                    self.ended_permanently
                                        .extend(self.key_owner.keys().copied());
                                    self.acts.clear();
                                    self.trace.push(format!("finished_leave at {}", self.now));
                                    return Some("finished_leave");
                                }
                            }
                            None
                        } else if !actors.is_empty() {
                            let actor = actors[rng.below(actors.len())];
                            let base_cap = self
                                .register
                                .login_session_capability(
                                    fresh_login_at(&self.register, self.actor_sub(actor), self.now),
                                    self.now,
                                )
                                .ok()?;
                            let live = self.register.subject_passkeys(&base_cap, self.now).ok()?;
                            let usable: Vec<u64> = live
                                .iter()
                                .filter(|(_, p)| !p.is_new(self.now))
                                .map(|(o, _)| *o)
                                .collect();
                            if usable.is_empty() {
                                return None;
                            }
                            let confirm_ord = usable[rng.below(usable.len())];
                            let mut probe_leave = self.clone();
                            let had_leave_excess = probe_leave.record_own_group_pushouts();
                            if let Ok(cap) =
                                self.confirm_as(actor, confirm_ord, StepUpAction::Leave)
                                && let Ok(mem) = self
                                    .register
                                    .leave_application_at(&cap, &alice, &app_a, self.now)
                            {
                                if had_leave_excess {
                                    self.pushed_out_by_own_group =
                                        probe_leave.pushed_out_by_own_group;
                                }
                                self.open_leave = Some((mem, actor, self.now));
                                self.trace
                                    .push(format!("leave by {actor:?} at {}", self.now));
                                Some("leave")
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    // Complete a recovery through APP_B (both normally and during an open leave).
                    9 => {
                        if self.register.person(&alice).unwrap().control == ControlState::Controlled
                            && self.recovery_codes.pop().is_some()
                            && self.begin_recovery().is_ok()
                        {
                            self.now += crate::recovery::RECOVERY_QUARANTINE_SECONDS + 10;
                            if self
                                .register
                                .complete_recovery(&adjudicator(), &alice, self.now)
                                .is_ok()
                            {
                                let during_leave = self.open_leave.is_some();
                                self.ended_permanently
                                    .extend(self.key_owner.keys().copied());
                                self.acts.clear();
                                self.last_event_at = self.now;
                                self.trace.push(format!(
                                    "recovery during_leave={during_leave} at {}",
                                    self.now
                                ));
                                return Some(if during_leave {
                                    "recovery_during_leave"
                                } else {
                                    "recovery"
                                });
                            }
                        }
                        None
                    }
                    // Advance time (short step or >72h).
                    _ => {
                        self.now += if rng.below(2) == 0 {
                            600
                        } else {
                            PASSKEY_REMOVAL_WAIT_SECONDS + 60
                        };
                        self.observe_natural_expiry();
                        Some("time")
                    }
                };
                self.now += 10;
                self.observe_natural_expiry();
                outcome
            }
        }

        let starts = World::starts();
        let seeds: Vec<u64> = (0..90).collect();
        let mut done: BTreeMap<&'static str, usize> = BTreeMap::new();

        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|part| {
                    let starts = &starts;
                    let own: Vec<u64> = seeds.iter().copied().skip(part).step_by(4).collect();
                    scope.spawn(move || {
                        let mut local: BTreeMap<&'static str, usize> = BTreeMap::new();
                        for seed in own {
                            let mut world = starts[seed as usize % starts.len()].clone();
                            world.trace.push(format!("seed={seed}"));
                            let mut rng = Rng(seed ^ 0x517c_c1b7_2722_0a95);
                            for step in 0..20 {
                                if let Some(what) = world.step(&mut rng) {
                                    *local.entry(what).or_default() += 1;
                                    world.check(seed, step);
                                }
                            }
                            world.check(seed, 20);
                        }
                        local
                    })
                })
                .collect();
            for handle in handles {
                for (what, count) in handle.join().unwrap() {
                    *done.entry(what).or_default() += count;
                }
            }
        });

        // Every steered step kind must actually be reached by the generated orders.
        for required in [
            "add",
            "remove",
            "join_waiting",
            "cancel",
            "cancel_held_back",
            "split",
            "listed_split",
            "repeated_split",
            "leave",
            "finished_leave",
            "recovery",
            "recovery_during_leave",
            "held_back",
            "restored_kept_expired",
            "trimmed_group",
            "released_by_add",
            "released_by_cancel",
            "time",
        ] {
            assert!(
                done.contains_key(required),
                "generated orders never reached {required}; counts={done:?}"
            );
        }
    }

    #[test]
    fn keep_one_holds_removal_back_without_erasing_acts_and_runs_when_usable_key_exists() {
        let mut register = core_register();
        login_settled(&mut register, "carol", "sub-carol");
        let mut phone = device(1);
        let k1 = first(&mut register, &mut phone);
        let mut stolen = device(2);
        let k2 = second(&mut register, &mut phone, &mut stolen, NOW);
        let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
        let split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
        // Bob adds key 3.
        let bob_add = confirm_through(
            &mut register,
            "sub-bob",
            &mut stolen,
            StepUpAction::AddPasskey,
            SETTLED,
        )
        .unwrap();
        let mut bob_dev = device(3);
        let _k3 = register
            .add_passkey(
                &bob_add,
                &new_passkey(&mut bob_dev, HANDLE),
                "bob-key",
                SETTLED,
            )
            .unwrap();
        // Owner requests removal of stolen key 2.
        let owner_rem = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED + 10,
        )
        .unwrap();
        register
            .request_passkey_removal(&owner_rem, k2, SETTLED + 10)
            .unwrap();
        // Carol requests removal of phone key 1 through her moved sign-in.
        let carol_rem = confirm_through(
            &mut register,
            "sub-carol",
            &mut stolen,
            StepUpAction::RemovePasskey,
            SETTLED + 20,
        )
        .unwrap();
        register
            .request_passkey_removal(&carol_rem, k1, SETTLED + 20)
            .unwrap();

        // Bob's merge is split (all three ways): key 3 ends, key 1 is held back (with its acts
        // intact!), and stolen key 2's removal keeps running.
        for (way, after_bob) in split_each_way(&register, &split_bob, SETTLED + 60)
            .into_iter()
            .enumerate()
        {
            let set = after_bob.passkeys.get(&subject("alice")).unwrap();
            assert!(set.passkeys[&k1].removal_held_back, "way {way}");
            assert!(set.passkeys[&k1].removal.is_none(), "way {way}");
            assert!(!set.passkeys[&k1].removal_acts.is_empty(), "way {way}");
            assert!(!set.passkeys[&k2].removal_held_back, "way {way}");
            assert!(set.passkeys[&k2].removal.is_some(), "way {way}");

            // Carol's merge is then split: key 1's held-back removal is cleared and stolen key 2
            // MUST NOT work after its 72-hour removal completes.
            for (way2, after_carol) in split_each_way(&after_bob, &split_carol, SETTLED + 120)
                .into_iter()
                .enumerate()
            {
                let set = after_carol.passkeys.get(&subject("alice")).unwrap();
                assert!(!set.passkeys[&k1].removal_held_back, "way {way}/{way2}");
                let ten_years_later = SETTLED + 10 * 365 * 86_400;
                let remaining: Vec<u64> = after_carol
                    .subject_passkeys(&alice_cap(&after_carol), ten_years_later)
                    .unwrap()
                    .into_iter()
                    .map(|(ordinal, _)| ordinal)
                    .collect();
                assert_eq!(
                    remaining,
                    [k1],
                    "stolen key 2 must not survive (way {way}/{way2})"
                );
            }
        }

        // Adding a new key while k1 is held back releases k1's held-back removal for a full 72h.
        {
            let mut after_bob = split_each_way(&register, &split_bob, SETTLED + 60)[0].clone();
            let add_at = SETTLED + 200;
            let site = PasskeySite::new(ORIGIN).unwrap();
            let cap = after_bob
                .login_session_capability(fresh_login_at(&after_bob, "sub-alice", add_at), add_at)
                .unwrap();
            let offered = after_bob
                .passkeys_for(&cap, StepUpAction::AddPasskey, add_at)
                .unwrap();
            let (options, pending) = site.start_use(&offered).unwrap();
            let answer = phone.get(&options);
            let UseOutcome::Verified(used) = site.finish_use(pending, &answer, &offered).unwrap()
            else {
                panic!("use not verified");
            };
            let add_cap = after_bob
                .step_up_with_passkey(cap, &used, StepUpAction::AddPasskey, add_at)
                .unwrap();
            after_bob
                .add_passkey(
                    &add_cap,
                    &new_passkey(&mut device(10), HANDLE),
                    "new",
                    add_at,
                )
                .unwrap();
            let k1_rec = &after_bob.passkeys.get(&subject("alice")).unwrap().passkeys[&k1];
            assert!(!k1_rec.removal_held_back);
            assert_eq!(
                k1_rec.removal.unwrap().effective_at,
                add_at + PASSKEY_REMOVAL_WAIT_SECONDS
            );
        }

        // Cancelling another key's removal (k2) while k1 is held back releases k1's removal for 72h.
        {
            let mut after_bob = split_each_way(&register, &split_bob, SETTLED + 60)[0].clone();
            let cancel_at = SETTLED + 250;
            let cancel_cap = stepped_through_at(
                &after_bob,
                "sub-alice",
                StepUpAction::CancelPasskeyRemoval,
                cancel_at,
            );
            after_bob
                .cancel_passkey_removal(&cancel_cap, k2, cancel_at)
                .unwrap();
            let k1_rec = &after_bob.passkeys.get(&subject("alice")).unwrap().passkeys[&k1];
            assert!(!k1_rec.removal_held_back);
            assert_eq!(
                k1_rec.removal.unwrap().effective_at,
                cancel_at + PASSKEY_REMOVAL_WAIT_SECONDS
            );
        }

        // Cancelling the held-back key (k1) itself keeps k1 and clears removal_held_back.
        {
            let mut after_bob = split_each_way(&register, &split_bob, SETTLED + 60)[0].clone();
            let cancel_at = SETTLED + 260;
            let cancel_cap = stepped_through_at(
                &after_bob,
                "sub-alice",
                StepUpAction::CancelPasskeyRemoval,
                cancel_at,
            );
            after_bob
                .cancel_passkey_removal(&cancel_cap, k1, cancel_at)
                .unwrap();
            let k1_rec = &after_bob.passkeys.get(&subject("alice")).unwrap().passkeys[&k1];
            assert!(!k1_rec.removal_held_back);
            assert!(k1_rec.removal.is_none());
        }

        // Tie-breakers 2 (longest in use / earliest added_at) and 3 (lowest ordinal when same
        // added_at): both keys requested by owner (no standing merge reaches either).
        {
            let mut tie_reg = core_register();
            let mut d1 = device(20);
            let o1 = first(&mut tie_reg, &mut d1);
            let mut d2 = device(21);
            let o2 = second(&mut tie_reg, &mut d1, &mut d2, NOW + 100);
            let split_b = merge_with_rebound_login(&mut tie_reg);
            let add_b = confirm_through(
                &mut tie_reg,
                "sub-bob",
                &mut d1,
                StepUpAction::AddPasskey,
                SETTLED + 100,
            )
            .unwrap();
            tie_reg
                .add_passkey(
                    &add_b,
                    &new_passkey(&mut device(22), HANDLE),
                    "b",
                    SETTLED + 100,
                )
                .unwrap();
            for ord in [o1, o2] {
                let rem = confirm(
                    &mut tie_reg,
                    &mut d1,
                    StepUpAction::RemovePasskey,
                    SETTLED + 120,
                )
                .unwrap();
                tie_reg
                    .request_passkey_removal(&rem, ord, SETTLED + 120)
                    .unwrap();
            }
            tie_reg
                .split_merge_at(
                    &adjudicator(),
                    split_b,
                    SETTLED + 150,
                    None,
                    &BTreeMap::new(),
                )
                .unwrap();
            let set = tie_reg.passkeys.get(&subject("alice")).unwrap();
            // o1 was added earliest -> o1 is held back, o2 runs!
            assert!(set.passkeys[&o1].removal_held_back);
            assert!(set.passkeys[&o2].removal.is_some());
        }
    }

    #[test]
    fn split_restoring_keys_above_ten_stays_within_published_limit_and_refuses_adds_until_below_ten()
     {
        let mut register = core_register();
        let split_bob = merge_with_rebound_login(&mut register);
        let mut phone = device(1);
        first(&mut register, &mut phone);
        let mut now = SETTLED;
        let mut next_seed: u8 = 2;
        // Add 3 owner keys and have Bob remove all 3 so they expire as kept records.
        for _ in 0..3 {
            let mut dev = device(next_seed);
            next_seed += 1;
            let ord = second(&mut register, &mut phone, &mut dev, now);
            let rem_cap = confirm_through(
                &mut register,
                "sub-bob",
                &mut phone,
                StepUpAction::RemovePasskey,
                now,
            )
            .unwrap();
            let rem = register
                .request_passkey_removal(&rem_cap, ord, now)
                .unwrap();
            now = rem.effective_at + 10;
        }
        // Fill up to 10 usable keys.
        while register
            .subject_passkeys(&alice_cap(&register), now)
            .unwrap()
            .len()
            < MAX_PASSKEYS
        {
            let mut dev = device(next_seed);
            next_seed += 1;
            second(&mut register, &mut phone, &mut dev, now);
        }
        assert_eq!(
            register
                .subject_passkeys(&alice_cap(&register), now)
                .unwrap()
                .len(),
            10
        );
        // Bob's split brings back all 3 removed keys -> 13 usable keys.
        register.register = rows_roundtrip(&register);
        register
            .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
            .unwrap();
        let restored = register
            .subject_passkeys(&alice_cap(&register), now)
            .unwrap();
        assert_eq!(restored.len(), 13);
        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../../api/production-consumer-v1/schemas/subject-passkeys-response.schema.json"
        ))
        .unwrap();
        assert!(
            schema["properties"]["passkeys"].get("maxItems").is_none(),
            "per-group kept limits have no fixed constant maxItems on passkeys"
        );
        assert!(
            restored.len() <= crate::max_stored_passkeys(0),
            "returned {} usable passkeys, exceeding max_stored_passkeys(0)={}",
            restored.len(),
            crate::max_stored_passkeys(0)
        );
        // Adding another key is refused until fewer than 10 are usable.
        let add_cap = confirm(&mut register, &mut phone, StepUpAction::AddPasskey, now).unwrap();
        assert_eq!(
            refusal(register.add_passkey(
                &add_cap,
                &new_passkey(&mut device(next_seed), HANDLE),
                "over-limit",
                now
            )),
            PasskeyRefusal::Limit
        );
    }

    #[test]
    fn bob_nine_key_rounds_and_years_of_correct_merge_device_changes_never_block_additions() {
        // Part 1: Bob's 9-key attack rounds through his moved sign-in never keep records and
        // never block the owner from adding her own key.
        {
            let mut register = core_register();
            let mut phone = device(1);
            first(&mut register, &mut phone);
            let _split_bob = merge_with_rebound_login(&mut register);
            let mut now = SETTLED;
            let mut seed: u8 = 2;
            for _round in 0..3 {
                let mut bob_keys = Vec::new();
                for _ in 0..9 {
                    let add_cap = confirm_through(
                        &mut register,
                        "sub-bob",
                        &mut phone,
                        StepUpAction::AddPasskey,
                        now,
                    )
                    .unwrap();
                    let mut dev = device(seed);
                    seed += 1;
                    let ord = register
                        .add_passkey(&add_cap, &new_passkey(&mut dev, HANDLE), "bob-junk", now)
                        .unwrap();
                    bob_keys.push(ord);
                }
                let mut last_eff = now;
                for ord in bob_keys {
                    let rem_cap = confirm_through(
                        &mut register,
                        "sub-bob",
                        &mut phone,
                        StepUpAction::RemovePasskey,
                        now,
                    )
                    .unwrap();
                    let rem = register
                        .request_passkey_removal(&rem_cap, ord, now)
                        .unwrap();
                    last_eff = last_eff.max(rem.effective_at);
                }
                now = last_eff + 60;
            }
            // Owner has only 1 usable key and MUST be able to add another key; zero expired
            // records from Bob's own keys were kept.
            assert_eq!(numbers(&register, now).len(), 1);
            let mut owner_new = device(seed);
            second(&mut register, &mut phone, &mut owner_new, now);
            assert_eq!(numbers(&register, now).len(), 2);
            assert_eq!(
                register
                    .passkeys
                    .get(&subject("alice"))
                    .unwrap()
                    .passkeys
                    .len(),
                2
            );
        }

        // Part 2: A normal person who changes devices for years after a correct merge never hits
        // Limit; oldest kept records are dropped so stored keys stay bounded.
        {
            let mut register = core_register();
            let mut phone = device(1);
            first(&mut register, &mut phone);
            let _correct_merge = merge_with_rebound_login(&mut register);
            let mut now = SETTLED;
            let mut seed: u8 = 2;
            for _year in 0..25 {
                let mut dev = device(seed);
                seed += 1;
                let ord = second(&mut register, &mut phone, &mut dev, now);
                let rem_cap = confirm_through(
                    &mut register,
                    "sub-bob",
                    &mut phone,
                    StepUpAction::RemovePasskey,
                    now,
                )
                .unwrap();
                let rem = register
                    .request_passkey_removal(&rem_cap, ord, now)
                    .unwrap();
                now = rem.effective_at + 60;
            }
            let mut latest = device(seed);
            second(&mut register, &mut phone, &mut latest, now);
            assert_eq!(numbers(&register, now).len(), 2);
        }
    }

    #[test]
    fn person_with_only_kept_expired_records_can_be_merged_as_duplicate() {
        let mut register = core_register();
        login_settled(&mut register, "carol", "sub-carol");
        login_settled(&mut register, "dave", "sub-dave");
        let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
        let _split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut alice_key = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut alice_key, NOW);
        let rem_cap = confirm_through(
            &mut register,
            "sub-carol",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let rem = register
            .request_passkey_removal(&rem_cap, k2, SETTLED)
            .unwrap();
        let after_expiry = rem.effective_at + 60;
        // At SETTLED (before expiry, k2 still live), merging Alice as duplicate is refused.
        let alice = subject("alice");
        let mut before_expiry = register.clone();
        before_expiry
            .open_resolution_case(
                &adjudicator(),
                &alice,
                case("merge-alice-too-early"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "review",
            )
            .unwrap();
        assert!(matches!(
            before_expiry
                .merge_persons_at(
                    &adjudicator(),
                    MergeAuthorization {
                        case: case("merge-alice-too-early"),
                        continuing: subject("dave"),
                        duplicate: alice.clone(),
                        rebind: BTreeSet::new(),
                    },
                    SETTLED,
                )
                .unwrap_err(),
            IdentityError::MergeCaseRefused { .. }
        ));

        // Bob's split ends bob_key; only kept expired k2 remains with replacement_due = false.
        register
            .split_merge_at(
                &adjudicator(),
                split_bob,
                after_expiry,
                None,
                &BTreeMap::new(),
            )
            .unwrap();
        assert!(
            register
                .passkeys
                .get(&alice)
                .is_some_and(|s| !s.replacement_due && !s.passkeys.is_empty())
        );
        assert!(!register.has_usable_passkeys(&alice, after_expiry));

        // Alice has no usable passkeys at after_expiry, so merging her into Dave must succeed.
        register
            .open_resolution_case(
                &adjudicator(),
                &alice,
                case("merge-alice-into-dave"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "review",
            )
            .unwrap();
        register
            .merge_persons_at(
                &adjudicator(),
                MergeAuthorization {
                    case: case("merge-alice-into-dave"),
                    continuing: subject("dave"),
                    duplicate: alice,
                    rebind: BTreeSet::new(),
                },
                after_expiry,
            )
            .unwrap();
    }

    #[test]
    fn split_restoring_usable_key_clears_replacement_due() {
        let mut register = recovered_without_passkeys();
        login_settled(&mut register, "carol", "sub-carol");
        let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
        let split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
        let mut bob_repl = device(1);
        replace_through(&mut register, "sub-bob", &mut bob_repl);
        let mut alice_dev = device(2);
        let k2 = second(&mut register, &mut bob_repl, &mut alice_dev, NOW);
        // Carol removes k2 and it expires.
        let rem_cap = confirm_through(
            &mut register,
            "sub-carol",
            &mut bob_repl,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let rem = register
            .request_passkey_removal(&rem_cap, k2, SETTLED)
            .unwrap();
        let after_expiry = rem.effective_at + 60;
        // Bob's split ends bob_repl -> replacement_due = true while expired k2 stays kept for Carol.
        register
            .split_merge_at(
                &adjudicator(),
                split_bob,
                after_expiry,
                None,
                &BTreeMap::new(),
            )
            .unwrap();
        assert!(
            register
                .passkeys
                .get(&subject("alice"))
                .unwrap()
                .replacement_due
        );
        // Now Carol's split brings k2 back as usable -> replacement_due MUST clear to false!
        register
            .split_merge_at(
                &adjudicator(),
                split_carol,
                after_expiry + 60,
                None,
                &BTreeMap::new(),
            )
            .unwrap();
        let alice_set = register.passkeys.get(&subject("alice")).unwrap();
        assert!(!alice_set.replacement_due);
        assert_eq!(numbers(&register, after_expiry + 60), [k2]);
        assert!(
            rows_roundtrip(&register)
                .passkeys
                .contains_key(&subject("alice"))
        );
    }

    #[test]
    fn recovery_with_only_kept_expired_records_grants_no_replacement() {
        let mut register = core_register();
        login_settled(&mut register, "carol", "sub-carol");
        let alice = subject("alice");
        let shown = alice_enrols(&mut register, 3);
        let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
        let _split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
        let cap = stepped_through(&register, "sub-bob", StepUpAction::AddPasskey);
        let mut bob_key = device(1);
        register
            .add_passkey_when(true, &cap, &new_passkey(&mut bob_key, HANDLE), "bob", NOW)
            .unwrap();
        let mut alice_key = device(2);
        let k2 = second(&mut register, &mut bob_key, &mut alice_key, NOW);
        let rem_cap = confirm_through(
            &mut register,
            "sub-carol",
            &mut bob_key,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let rem = register
            .request_passkey_removal(&rem_cap, k2, SETTLED)
            .unwrap();
        let after_expiry = rem.effective_at + 60;
        // Bob's split ends bob_key (not a recovery replacement), leaving only kept expired k2
        // with replacement_due = false.
        register
            .split_merge_at(
                &adjudicator(),
                split_bob,
                after_expiry,
                None,
                &BTreeMap::new(),
            )
            .unwrap();
        assert!(
            register
                .passkeys
                .get(&alice)
                .is_some_and(|s| !s.replacement_due && !s.passkeys.is_empty())
        );

        // Complete code recovery now: finding only kept expired records must drop them and grant
        // NO new replacement_due!
        register
            .begin_recovery_with_code(&shown[0], after_expiry + 10)
            .unwrap();
        let complete_at = after_expiry + 10 + crate::recovery::RECOVERY_QUARANTINE_SECONDS + 10;
        register
            .complete_recovery(&adjudicator(), &alice, complete_at)
            .unwrap();
        assert!(!register.passkeys.contains_key(&alice));
        let cap = register
            .login_session_capability(
                fresh_login_at(&register, "sub-alice", complete_at),
                complete_at,
            )
            .unwrap();
        assert!(!register.replacement_after_recovery(&cap));
    }

    #[test]
    fn leave_drops_saved_keys_whose_removal_ended_before_leave() {
        let mut register = core_register();
        let alice = subject("alice");
        let mut phone = device(1);
        let k1 = first(&mut register, &mut phone);
        let mut laptop = device(2);
        let k2 = second(&mut register, &mut phone, &mut laptop, NOW);
        // Owner removes k2 herself (no standing merge can undo it) and waits past 72h.
        let rem_cap = confirm(
            &mut register,
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        let rem = register
            .request_passkey_removal(&rem_cap, k2, SETTLED)
            .unwrap();
        let leave_at = rem.effective_at + 60;
        // Still stored in self.passkeys until a prune runs, then owner leaves RataHQ.
        assert!(
            register
                .passkeys
                .get(&alice)
                .unwrap()
                .passkeys
                .contains_key(&k2)
        );
        let leave_cap = confirm(&mut register, &mut phone, StepUpAction::Leave, leave_at).unwrap();
        let mem_id = register
            .leave_application_at(&leave_cap, &alice, &application(APP_A), leave_at)
            .unwrap();
        // Immediately when the leave begins, expired k2 MUST be dropped from departure.ended_passkeys.
        let saved = &register
            .membership(&mem_id)
            .unwrap()
            .departure
            .as_ref()
            .unwrap()
            .ended_passkeys[&alice];
        assert!(saved.passkeys.contains_key(&k1));
        assert!(
            !saved.passkeys.contains_key(&k2),
            "expired k2 must be dropped when the leave begins"
        );
    }

    #[test]
    fn trim_kept_expired_passkeys_keeps_owner_and_carol_keys_across_bob_rounds() {
        // Part 1 (Reviewer's two-wrong-merge story): Bob and Carol are both merged into Alice.
        // Bob removes Alice's good key k1. In each round Bob adds 8 keys and Carol removes them.
        // Past day 12, Bob's split must still bring Alice's good key k1 back.
        {
            let mut register = core_register();
            login_settled(&mut register, "carol", "sub-carol");
            let mut good = device(1);
            let k1 = first(&mut register, &mut good);
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let _split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
            let mut now = SETTLED;
            let mut seed: u8 = 2;
            // Bob adds one live key so he can remove Alice's good key k1.
            let mut bob_anchor = device(seed);
            seed += 1;
            let bob_add0 = confirm_through(
                &mut register,
                "sub-bob",
                &mut good,
                StepUpAction::AddPasskey,
                now,
            )
            .unwrap();
            let _k_bob0 = register
                .add_passkey(
                    &bob_add0,
                    &new_passkey(&mut bob_anchor, HANDLE),
                    "bob-anchor",
                    now,
                )
                .unwrap();
            now += NEW_PASSKEY_WAIT_SECONDS + 60;
            // Bob removes Alice's good key k1.
            let rem_k1 = confirm_through(
                &mut register,
                "sub-bob",
                &mut bob_anchor,
                StepUpAction::RemovePasskey,
                now,
            )
            .unwrap();
            let r1 = register.request_passkey_removal(&rem_k1, k1, now).unwrap();
            now = r1.effective_at + 60;
            // Four rounds (past day 12): Bob adds 8 keys and Carol removes them.
            for _round in 0..4 {
                let mut added = Vec::new();
                for _ in 0..8 {
                    let add_cap = confirm_through(
                        &mut register,
                        "sub-bob",
                        &mut bob_anchor,
                        StepUpAction::AddPasskey,
                        now,
                    )
                    .unwrap();
                    let mut dev = device(seed);
                    seed += 1;
                    let ord = register
                        .add_passkey(&add_cap, &new_passkey(&mut dev, HANDLE), "bob-junk", now)
                        .unwrap();
                    added.push(ord);
                }
                let mut last_eff = now;
                for ord in added {
                    let rem_cap = confirm_through(
                        &mut register,
                        "sub-carol",
                        &mut bob_anchor,
                        StepUpAction::RemovePasskey,
                        now,
                    )
                    .unwrap();
                    let rem = register
                        .request_passkey_removal(&rem_cap, ord, now)
                        .unwrap();
                    last_eff = last_eff.max(rem.effective_at);
                }
                now = last_eff + 60;
            }
            // Bob's split must bring Alice's good key k1 back!
            register
                .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
                .unwrap();
            assert_eq!(
                numbers(&register, now),
                [k1],
                "Bob's 8-key rounds cleared by Carol must never push out Alice's good key k1"
            );
        }

        // Part 2 (One wrong merge, where Carol is Alice's correctly merged second account AND
        // Alice's only good key k1 was added through Carol): both k1 and Bob's 8-key rounds were
        // added through a sign-in some standing merge would end, and k1 is oldest. Because k1 is
        // the last kept record that could give the owner a usable key when Bob's merge splits,
        // k1 must be kept and another dropped.
        {
            let mut register = core_register();
            login_settled(&mut register, "carol", "sub-carol");
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let _correct_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
            let mut now = SETTLED;
            let mut seed: u8 = 2;
            // Alice's only good key k1 was added through her correctly merged second account Carol.
            let cap_carol =
                stepped_through_at(&register, "sub-carol", StepUpAction::AddPasskey, now);
            let mut good = device(1);
            let k1 = register
                .add_passkey_when(
                    true,
                    &cap_carol,
                    &new_passkey(&mut good, HANDLE),
                    "carol-good",
                    now,
                )
                .unwrap();
            now += NEW_PASSKEY_WAIT_SECONDS + 60;
            // Bob adds one live key and removes k1.
            let mut bob_anchor = device(seed);
            seed += 1;
            let bob_add0 = confirm_through(
                &mut register,
                "sub-bob",
                &mut good,
                StepUpAction::AddPasskey,
                now,
            )
            .unwrap();
            let _k_bob0 = register
                .add_passkey(
                    &bob_add0,
                    &new_passkey(&mut bob_anchor, HANDLE),
                    "bob-anchor",
                    now,
                )
                .unwrap();
            now += NEW_PASSKEY_WAIT_SECONDS + 60;
            let rem_k1 = confirm_through(
                &mut register,
                "sub-bob",
                &mut bob_anchor,
                StepUpAction::RemovePasskey,
                now,
            )
            .unwrap();
            let r1 = register.request_passkey_removal(&rem_k1, k1, now).unwrap();
            now = r1.effective_at + 60;
            // Four rounds (past day 12): Bob adds 8 keys and Carol clears them away.
            for _round in 0..4 {
                let mut added = Vec::new();
                for _ in 0..8 {
                    let add_cap = confirm_through(
                        &mut register,
                        "sub-bob",
                        &mut bob_anchor,
                        StepUpAction::AddPasskey,
                        now,
                    )
                    .unwrap();
                    let mut dev = device(seed);
                    seed += 1;
                    let ord = register
                        .add_passkey(&add_cap, &new_passkey(&mut dev, HANDLE), "bob-junk", now)
                        .unwrap();
                    added.push(ord);
                }
                let mut last_eff = now;
                for ord in added {
                    let rem_cap = confirm_through(
                        &mut register,
                        "sub-carol",
                        &mut bob_anchor,
                        StepUpAction::RemovePasskey,
                        now,
                    )
                    .unwrap();
                    let rem = register
                        .request_passkey_removal(&rem_cap, ord, now)
                        .unwrap();
                    last_eff = last_eff.max(rem.effective_at);
                }
                now = last_eff + 60;
            }
            // Splitting the one wrong merge (Bob) must still restore k1!
            register
                .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
                .unwrap();
            assert_eq!(
                numbers(&register, now),
                [k1],
                "last kept record that could give the owner a usable key must be kept over merged junk"
            );
        }

        // Part 3 (One wrong merge with another live owner key k0 already present): Alice has
        // healthy live key k0 plus good key k1 (both added through unmoved sub-alice), Carol is
        // Alice's correctly merged second account, Bob is the wrong merge. Because k0 stays live,
        // k1 is NOT the last lifebuoy — ONLY dropping standing-merge-added keys before unmerged
        // keys keeps k1 alive across Bob's 8-key rounds cleared by Carol.
        {
            let mut register = core_register();
            login_settled(&mut register, "carol", "sub-carol");
            let mut k0_dev = device(1);
            let k0 = first(&mut register, &mut k0_dev);
            let mut k1_dev = device(2);
            let k1 = second(&mut register, &mut k0_dev, &mut k1_dev, NOW + 10);
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let _correct_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
            let mut now = SETTLED + 100;
            let mut seed: u8 = 3;
            let rem_k1 = confirm_through(
                &mut register,
                "sub-bob",
                &mut k0_dev,
                StepUpAction::RemovePasskey,
                now,
            )
            .unwrap();
            let r1 = register.request_passkey_removal(&rem_k1, k1, now).unwrap();
            now = r1.effective_at + 60;
            for _round in 0..4 {
                let mut added = Vec::new();
                for _ in 0..8 {
                    let add_cap = confirm_through(
                        &mut register,
                        "sub-bob",
                        &mut k0_dev,
                        StepUpAction::AddPasskey,
                        now,
                    )
                    .unwrap();
                    let mut dev = device(seed);
                    seed += 1;
                    let ord = register
                        .add_passkey(&add_cap, &new_passkey(&mut dev, HANDLE), "bob-junk", now)
                        .unwrap();
                    added.push(ord);
                }
                let mut last_eff = now;
                for ord in added {
                    let rem_cap = confirm_through(
                        &mut register,
                        "sub-carol",
                        &mut k0_dev,
                        StepUpAction::RemovePasskey,
                        now,
                    )
                    .unwrap();
                    let rem = register
                        .request_passkey_removal(&rem_cap, ord, now)
                        .unwrap();
                    last_eff = last_eff.max(rem.effective_at);
                }
                now = last_eff + 60;
            }
            register
                .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
                .unwrap();
            assert_eq!(
                numbers(&register, now),
                [k0, k1],
                "standing-merge-added junk records must be dropped before unmerged owner key k1"
            );
        }
    }

    #[test]
    fn split_dropping_waiting_or_held_back_removal_does_not_claim_key_was_restored() {
        let mut register = core_register();
        let mut phone = device(1);
        let k1 = first(&mut register, &mut phone);
        let mut laptop = device(2);
        let k2 = second(&mut register, &mut phone, &mut laptop, NOW);
        let split_bob = merge_with_rebound_login(&mut register);
        // Bob requests removal of k2, and Bob is split BEFORE the 72h wait elapses: k2 never
        // stopped working, so its split_notice must NOT say Restored!
        let rem_cap = confirm_through(
            &mut register,
            "sub-bob",
            &mut phone,
            StepUpAction::RemovePasskey,
            SETTLED,
        )
        .unwrap();
        register
            .request_passkey_removal(&rem_cap, k2, SETTLED)
            .unwrap();
        register
            .split_merge_at(
                &adjudicator(),
                split_bob,
                SETTLED + 60,
                None,
                &BTreeMap::new(),
            )
            .unwrap();
        let k2_rec = &register.passkeys.get(&subject("alice")).unwrap().passkeys[&k2];
        assert!(k2_rec.removal.is_none());
        assert_eq!(
            k2_rec.split_notice,
            Some(PasskeySplitNotice::RemovalDropped),
            "a key whose waiting removal was dropped never stopped working"
        );
        assert_eq!(numbers(&register, SETTLED + 60), [k1, k2]);

        // Also check dropping a held-back removal sets RemovalDropped (not Restored).
        {
            let mut reg = core_register();
            login_settled(&mut reg, "carol", "sub-carol");
            let mut d1 = device(1);
            let o1 = first(&mut reg, &mut d1);
            let mut d2 = device(2);
            let o2 = second(&mut reg, &mut d1, &mut d2, NOW);
            let sb = merge_into(&mut reg, "alice", "bob", "sub-bob");
            let sc = merge_into(&mut reg, "alice", "carol", "sub-carol");
            let add_b = confirm_through(
                &mut reg,
                "sub-bob",
                &mut d1,
                StepUpAction::AddPasskey,
                SETTLED,
            )
            .unwrap();
            reg.add_passkey(&add_b, &new_passkey(&mut device(3), HANDLE), "b", SETTLED)
                .unwrap();
            let rem_o2 =
                confirm(&mut reg, &mut d1, StepUpAction::RemovePasskey, SETTLED + 10).unwrap();
            reg.request_passkey_removal(&rem_o2, o2, SETTLED + 10)
                .unwrap();
            let rem_o1 = confirm_through(
                &mut reg,
                "sub-carol",
                &mut d1,
                StepUpAction::RemovePasskey,
                SETTLED + 20,
            )
            .unwrap();
            reg.request_passkey_removal(&rem_o1, o1, SETTLED + 20)
                .unwrap();
            reg.split_merge_at(&adjudicator(), sb, SETTLED + 60, None, &BTreeMap::new())
                .unwrap();
            assert!(reg.passkeys.get(&subject("alice")).unwrap().passkeys[&o1].removal_held_back);
            reg.split_merge_at(&adjudicator(), sc, SETTLED + 120, None, &BTreeMap::new())
                .unwrap();
            let o1_rec = &reg.passkeys.get(&subject("alice")).unwrap().passkeys[&o1];
            assert!(!o1_rec.removal_held_back);
            assert_eq!(
                o1_rec.split_notice,
                Some(PasskeySplitNotice::RemovalDropped),
                "a key whose held-back removal was dropped never stopped working"
            );
        }
    }

    #[test]
    fn held_back_choice_protects_newer_owner_key_releases_on_split_restore_and_moves_choice() {
        // Rule 2a: Stolen key k1 is OLDER (added at NOW, ordinal 1) than owner's good phone k2
        // (added at NOW + 100, ordinal 2). Owner removes stolen k1; Carol (standing merge)
        // removes good k2; Bob added k3. When Bob splits, the first tie-breaker (no unreached
        // request) MUST pick newer k2 to hold back and let older stolen k1 run and end!
        {
            let mut register = core_register();
            login_settled(&mut register, "carol", "sub-carol");
            let mut stolen = device(1);
            let k1 = first(&mut register, &mut stolen);
            let mut phone = device(2);
            let k2 = second(&mut register, &mut stolen, &mut phone, NOW + 100);
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
            let t = SETTLED + 200;
            let bob_add = confirm_through(
                &mut register,
                "sub-bob",
                &mut phone,
                StepUpAction::AddPasskey,
                t,
            )
            .unwrap();
            register
                .add_passkey(&bob_add, &new_passkey(&mut device(3), HANDLE), "bob", t)
                .unwrap();
            // Owner requests removal of OLDER stolen key k1.
            let owner_rem = confirm(
                &mut register,
                &mut phone,
                StepUpAction::RemovePasskey,
                t + 10,
            )
            .unwrap();
            register
                .request_passkey_removal(&owner_rem, k1, t + 10)
                .unwrap();
            // Carol requests removal of NEWER good phone k2.
            let carol_rem = confirm_through(
                &mut register,
                "sub-carol",
                &mut stolen,
                StepUpAction::RemovePasskey,
                t + 20,
            )
            .unwrap();
            register
                .request_passkey_removal(&carol_rem, k2, t + 20)
                .unwrap();

            register
                .split_merge_at(&adjudicator(), split_bob, t + 60, None, &BTreeMap::new())
                .unwrap();
            let set = register.passkeys.get(&subject("alice")).unwrap();
            assert!(
                set.passkeys[&k2].removal_held_back,
                "newer key k2 without unreached request must be held back over older stolen k1"
            );
            assert!(
                !set.passkeys[&k1].removal_held_back && set.passkeys[&k1].removal.is_some(),
                "older stolen key k1 requested by owner must keep running its removal"
            );

            register
                .split_merge_at(&adjudicator(), split_carol, t + 120, None, &BTreeMap::new())
                .unwrap();
            let later = t + PASSKEY_REMOVAL_WAIT_SECONDS + 1_000;
            assert_eq!(numbers(&register, later), [k2]);
        }

        // Rule 2b: A split that brings another usable key back starts the held-back removal for
        // a full 72 hours (and leaves a restorable state).
        {
            let mut register = core_register();
            login_settled(&mut register, "carol", "sub-carol");
            let mut d1 = device(11);
            let k1 = first(&mut register, &mut d1);
            let mut d2 = device(12);
            let k2 = second(&mut register, &mut d1, &mut d2, NOW + 10);
            let mut d3 = device(13);
            let k3 = second(&mut register, &mut d1, &mut d3, NOW + 20);
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
            let mut now = SETTLED + 100;
            // Carol removes k3 and k3 expires (kept record).
            let carol_rem = confirm_through(
                &mut register,
                "sub-carol",
                &mut d1,
                StepUpAction::RemovePasskey,
                now,
            )
            .unwrap();
            let r3 = register
                .request_passkey_removal(&carol_rem, k3, now)
                .unwrap();
            now = r3.effective_at + 60;
            // Bob adds k4 so Alice can request removal of both k1 and k2.
            let bob_add = confirm_through(
                &mut register,
                "sub-bob",
                &mut d1,
                StepUpAction::AddPasskey,
                now,
            )
            .unwrap();
            register
                .add_passkey(
                    &bob_add,
                    &new_passkey(&mut device(14), HANDLE),
                    "bob-k4",
                    now,
                )
                .unwrap();
            for ord in [k1, k2] {
                let rem = confirm(
                    &mut register,
                    &mut d1,
                    StepUpAction::RemovePasskey,
                    now + 10,
                )
                .unwrap();
                register
                    .request_passkey_removal(&rem, ord, now + 10)
                    .unwrap();
            }
            // Bob splits: k4 ends -> k1 is held back, k2 is waiting removal.
            register
                .split_merge_at(&adjudicator(), split_bob, now + 60, None, &BTreeMap::new())
                .unwrap();
            assert!(
                register.passkeys.get(&subject("alice")).unwrap().passkeys[&k1].removal_held_back
            );
            // Carol splits: k3 comes back as usable -> k1's held-back removal MUST start for 72h!
            let split_at = now + 120;
            register
                .split_merge_at(
                    &adjudicator(),
                    split_carol,
                    split_at,
                    None,
                    &BTreeMap::new(),
                )
                .unwrap();
            let set = register.passkeys.get(&subject("alice")).unwrap();
            assert!(set.passkeys[&k3].is_live(split_at) && set.passkeys[&k3].removal.is_none());
            assert!(
                !set.passkeys[&k1].removal_held_back,
                "restoring usable k3 must release held-back removal on k1"
            );
            assert_eq!(
                set.passkeys[&k1].removal.unwrap().effective_at,
                split_at + PASSKEY_REMOVAL_WAIT_SECONDS
            );
            assert_eq!(
                set.passkeys[&k1].split_notice,
                Some(PasskeySplitNotice::RemovalReinstated)
            );
            assert_whole_state_eq(&rows_roundtrip(&register), &register);
        }

        // Rule 2c: When a split moves the held-back choice from k2 to older reinstated key k1,
        // k2's earlier held-back removal MUST start running again for 72 hours (and load cleanly).
        {
            let mut register = core_register();
            login_settled(&mut register, "carol", "sub-carol");
            let mut d1 = device(21);
            let k1 = first(&mut register, &mut d1);
            let mut d2 = device(22);
            let k2 = second(&mut register, &mut d1, &mut d2, NOW + 100);
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
            let t0 = SETTLED + 200;
            let bob_add = confirm_through(
                &mut register,
                "sub-bob",
                &mut d1,
                StepUpAction::AddPasskey,
                t0,
            )
            .unwrap();
            register
                .add_passkey(
                    &bob_add,
                    &new_passkey(&mut device(23), HANDLE),
                    "bob-k3",
                    t0,
                )
                .unwrap();
            // Carol requests removal of older k1 at t0; Alice joins at t0 + 20h.
            let carol_rem = confirm_through(
                &mut register,
                "sub-carol",
                &mut d1,
                StepUpAction::RemovePasskey,
                t0 + 10,
            )
            .unwrap();
            let r1 = register
                .request_passkey_removal(&carol_rem, k1, t0 + 10)
                .unwrap();
            let alice_join_at = t0 + 20 * 3600;
            let alice_rem_k1 = confirm(
                &mut register,
                &mut d1,
                StepUpAction::RemovePasskey,
                alice_join_at,
            )
            .unwrap();
            register
                .request_passkey_removal(&alice_rem_k1, k1, alice_join_at)
                .unwrap();
            // Advance past Carol's 72h expiry (still before Alice's own 72h!).
            let t_exp = r1.effective_at + 60;
            assert!(t_exp < alice_join_at + PASSKEY_REMOVAL_WAIT_SECONDS);
            // Alice requests removal of newer k2 while Bob's k3 is live.
            let alice_rem_k2 =
                confirm(&mut register, &mut d2, StepUpAction::RemovePasskey, t_exp).unwrap();
            register
                .request_passkey_removal(&alice_rem_k2, k2, t_exp)
                .unwrap();
            // Bob splits: k3 ends -> k2 is the only live key -> k2 is held back!
            register
                .split_merge_at(
                    &adjudicator(),
                    split_bob,
                    t_exp + 10,
                    None,
                    &BTreeMap::new(),
                )
                .unwrap();
            assert!(
                register.passkeys.get(&subject("alice")).unwrap().passkeys[&k2].removal_held_back
            );
            // Carol splits: k1 returns with Alice's remaining request (waiting 72h) -> both k1
            // and k2 are live with unreached requests -> held-back choice moves to OLDER k1, so
            // k2's removal MUST start running for 72h!
            let split_at = t_exp + 20;
            register
                .split_merge_at(
                    &adjudicator(),
                    split_carol,
                    split_at,
                    None,
                    &BTreeMap::new(),
                )
                .unwrap();
            let set = register.passkeys.get(&subject("alice")).unwrap();
            assert!(
                set.passkeys[&k1].removal_held_back && set.passkeys[&k1].removal.is_none(),
                "older reinstated key k1 must become the held-back key"
            );
            assert!(
                !set.passkeys[&k2].removal_held_back,
                "earlier held-back key k2 must stop being held back when choice moves to k1"
            );
            assert_eq!(
                set.passkeys[&k2].removal.unwrap().effective_at,
                split_at + PASSKEY_REMOVAL_WAIT_SECONDS
            );
            assert_eq!(
                set.passkeys[&k2].split_notice,
                Some(PasskeySplitNotice::RemovalReinstated)
            );
            assert_whole_state_eq(&rows_roundtrip(&register), &register);
        }
    }

    #[test]
    fn split_scrubbing_open_leave_holds_back_last_saved_key_for_restart() {
        let mut register = core_register();
        let alice = subject("alice");
        let mut d1 = device(1);
        let k1 = first(&mut register, &mut d1);
        let mut d2 = device(2);
        let k2 = second(&mut register, &mut d1, &mut d2, NOW + 10);
        let split_bob = merge_with_rebound_login(&mut register);
        let now = SETTLED + 100;
        // Bob adds k3 so Alice can request removal of both k1 and k2.
        let bob_add = confirm_through(
            &mut register,
            "sub-bob",
            &mut d1,
            StepUpAction::AddPasskey,
            now,
        )
        .unwrap();
        register
            .add_passkey(
                &bob_add,
                &new_passkey(&mut device(3), HANDLE),
                "bob-k3",
                now,
            )
            .unwrap();
        for ord in [k1, k2] {
            let rem = confirm(
                &mut register,
                &mut d1,
                StepUpAction::RemovePasskey,
                now + 10,
            )
            .unwrap();
            register
                .request_passkey_removal(&rem, ord, now + 10)
                .unwrap();
        }
        // Alice herself starts an open leave (saving {k1 removing, k2 removing, k3 unscheduled}).
        let leave_cap = confirm(&mut register, &mut d1, StepUpAction::Leave, now + 20).unwrap();
        let mem_id = register
            .leave_application_at(&leave_cap, &alice, &application(APP_A), now + 20)
            .unwrap();
        // Bob's merge splits while Alice's leave stays open (Bob did not start the leave).
        // Scrubbing k3 leaves only removing k1 and k2 inside departure.ended_passkeys with no
        // standing merge left: holding back k1 inside the saved set is required so restart loads!
        register
            .split_merge_at(&adjudicator(), split_bob, now + 60, None, &BTreeMap::new())
            .unwrap();
        let saved = &register
            .membership(&mem_id)
            .unwrap()
            .departure
            .as_ref()
            .unwrap()
            .ended_passkeys[&alice];
        assert!(saved.passkeys[&k1].removal_held_back);
        assert!(saved.passkeys[&k2].removal.is_some());
        assert_whole_state_eq(&rows_roundtrip(&register), &register);
    }

    #[test]
    fn review_4_order_1_carol_key_survives_bob_rounds_when_alice_has_live_k0() {
        let mut register = core_register();
        login_settled(&mut register, "carol", "sub-carol");
        let mut k0_dev = device(1);
        let k0 = first(&mut register, &mut k0_dev);
        let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
        let _correct_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
        let mut now = SETTLED + 100;
        let mut seed: u8 = 2;
        // Alice adds good key k1 through her correctly merged second account Carol.
        let carol_add = confirm_through(
            &mut register,
            "sub-carol",
            &mut k0_dev,
            StepUpAction::AddPasskey,
            now,
        )
        .unwrap();
        let mut k1_dev = device(seed);
        seed += 1;
        let k1 = register
            .add_passkey(
                &carol_add,
                &new_passkey(&mut k1_dev, HANDLE),
                "carol-k1",
                now,
            )
            .unwrap();
        now += 60;
        // Bob removes k1 and it expires.
        let rem_k1 = confirm_through(
            &mut register,
            "sub-bob",
            &mut k0_dev,
            StepUpAction::RemovePasskey,
            now,
        )
        .unwrap();
        let r1 = register.request_passkey_removal(&rem_k1, k1, now).unwrap();
        now = r1.effective_at + 60;
        // Bob adds keys and Alice clears them away through Carol's sign-in across 3 rounds (past
        // day 12, so trimming runs with 17 > 10 expired keys).
        for _round in 0..3 {
            let mut added = Vec::new();
            for _ in 0..8 {
                let add_cap = confirm_through(
                    &mut register,
                    "sub-bob",
                    &mut k0_dev,
                    StepUpAction::AddPasskey,
                    now,
                )
                .unwrap();
                let mut dev = device(seed);
                seed += 1;
                let ord = register
                    .add_passkey(&add_cap, &new_passkey(&mut dev, HANDLE), "bob-junk", now)
                    .unwrap();
                added.push(ord);
            }
            let mut last_eff = now;
            for ord in added {
                let rem_cap = confirm_through(
                    &mut register,
                    "sub-carol",
                    &mut k0_dev,
                    StepUpAction::RemovePasskey,
                    now,
                )
                .unwrap();
                let rem = register
                    .request_passkey_removal(&rem_cap, ord, now)
                    .unwrap();
                last_eff = last_eff.max(rem.effective_at);
            }
            now = last_eff + 60;
        }
        // Bob's split must bring back Carol-group key k1 alongside live k0!
        register
            .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
            .unwrap();
        assert_eq!(
            numbers(&register, now),
            [k0, k1],
            "Bob's group must never push out k1 from Carol's group"
        );
    }

    #[test]
    fn review_4_order_2_last_carol_key_survives_bob_and_eve_rounds_with_live_eve_key() {
        let mut register = core_register();
        login_settled(&mut register, "carol", "sub-carol");
        login_settled(&mut register, "eve", "sub-eve");
        let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
        let _correct_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
        let split_eve = merge_into(&mut register, "alice", "eve", "sub-eve");
        let mut now = SETTLED + 100;
        let mut seed: u8 = 2;
        // Alice's only good key k1 was added through Carol (her correctly merged second account).
        let cap_carol = stepped_through_at(&register, "sub-carol", StepUpAction::AddPasskey, now);
        let mut k1_dev = device(1);
        let k1 = register
            .add_passkey_when(
                true,
                &cap_carol,
                &new_passkey(&mut k1_dev, HANDLE),
                "carol-k1",
                now,
            )
            .unwrap();
        now += NEW_PASSKEY_WAIT_SECONDS + 60;
        // Eve adds a live key k_eve (so Bob's split alone sees k_eve as healthy).
        let eve_add = confirm_through(
            &mut register,
            "sub-eve",
            &mut k1_dev,
            StepUpAction::AddPasskey,
            now,
        )
        .unwrap();
        let mut eve_dev = device(seed);
        seed += 1;
        let _k_eve = register
            .add_passkey(
                &eve_add,
                &new_passkey(&mut eve_dev, HANDLE),
                "eve-live",
                now,
            )
            .unwrap();
        now += NEW_PASSKEY_WAIT_SECONDS + 60;
        // Bob removes k1 and it expires.
        let rem_k1 = confirm_through(
            &mut register,
            "sub-bob",
            &mut eve_dev,
            StepUpAction::RemovePasskey,
            now,
        )
        .unwrap();
        let r1 = register.request_passkey_removal(&rem_k1, k1, now).unwrap();
        now = r1.effective_at + 60;
        // Bob adds keys and Eve removes them across 3 rounds (past day 12, so trimming runs with
        // 17 > 10 expired keys).
        for _round in 0..3 {
            let mut added = Vec::new();
            for _ in 0..8 {
                let add_cap = confirm_through(
                    &mut register,
                    "sub-bob",
                    &mut eve_dev,
                    StepUpAction::AddPasskey,
                    now,
                )
                .unwrap();
                let mut dev = device(seed);
                seed += 1;
                let ord = register
                    .add_passkey(&add_cap, &new_passkey(&mut dev, HANDLE), "bob-junk", now)
                    .unwrap();
                added.push(ord);
            }
            let mut last_eff = now;
            for ord in added {
                let rem_cap = confirm_through(
                    &mut register,
                    "sub-eve",
                    &mut eve_dev,
                    StepUpAction::RemovePasskey,
                    now,
                )
                .unwrap();
                let rem = register
                    .request_passkey_removal(&rem_cap, ord, now)
                    .unwrap();
                last_eff = last_eff.max(rem.effective_at);
            }
            now = last_eff + 60;
        }
        // Both wrong merges split: Eve's live key ends, Bob's keys end, and Alice's k1 MUST work!
        register
            .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
            .unwrap();
        register
            .split_merge_at(&adjudicator(), split_eve, now + 60, None, &BTreeMap::new())
            .unwrap();
        assert_eq!(
            numbers(&register, now + 60),
            [k1],
            "Alice must keep her last good key k1 after both wrong merges are split"
        );
    }

    #[test]
    fn five_owner_keys_survive_bob_rounds_even_when_owner_group_starts_larger() {
        let mut register = core_register();
        login_settled(&mut register, "carol", "sub-carol");
        let mut k0_dev = device(1);
        let k0 = first(&mut register, &mut k0_dev);
        let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
        let _split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
        let mut now = SETTLED + 100;
        let mut seed: u8 = 2;
        // Bob removes 5 of Alice's own keys so Alice's group starts larger (5) than Bob's (0).
        let mut removed_owner = Vec::new();
        for _ in 0..5 {
            let mut dev = device(seed);
            seed += 1;
            let ord = second(&mut register, &mut k0_dev, &mut dev, now);
            let rem_cap = confirm_through(
                &mut register,
                "sub-bob",
                &mut k0_dev,
                StepUpAction::RemovePasskey,
                now,
            )
            .unwrap();
            let rem = register
                .request_passkey_removal(&rem_cap, ord, now)
                .unwrap();
            now = rem.effective_at + 60;
            removed_owner.push(ord);
        }
        // Bob now adds 8 keys and Carol removes them across 3 rounds (past day 12).
        for _round in 0..3 {
            let mut added = Vec::new();
            for _ in 0..8 {
                let add_cap = confirm_through(
                    &mut register,
                    "sub-bob",
                    &mut k0_dev,
                    StepUpAction::AddPasskey,
                    now,
                )
                .unwrap();
                let mut dev = device(seed);
                seed += 1;
                let ord = register
                    .add_passkey(&add_cap, &new_passkey(&mut dev, HANDLE), "bob-junk", now)
                    .unwrap();
                added.push(ord);
            }
            let mut last_eff = now;
            for ord in added {
                let rem_cap = confirm_through(
                    &mut register,
                    "sub-carol",
                    &mut k0_dev,
                    StepUpAction::RemovePasskey,
                    now,
                )
                .unwrap();
                let rem = register
                    .request_passkey_removal(&rem_cap, ord, now)
                    .unwrap();
                last_eff = last_eff.max(rem.effective_at);
            }
            now = last_eff + 60;
        }
        register
            .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
            .unwrap();
        let mut expected = vec![k0];
        expected.extend(removed_owner);
        assert_eq!(
            numbers(&register, now),
            expected,
            "all five removed owner keys must survive Bob's rounds"
        );
    }

    #[test]
    fn merge_inside_merged_person_and_zoe_order_with_two_bob_sign_ins_use_depth_groups() {
        // Zoe order with TWO sign-ins of Bob, run with BOTH case-id orders so depth comparison
        // (not case-id tie-break) is proved load-bearing:
        // Bob has TWO sign-ins (sub-bob and sub-bob-two).
        // Bob is merged by mistake into Alice; Alice is correctly merged into Zoe; Eve into Zoe.
        // Zoe adds good key k1 through sub-alice (depth 1). Bob removes k1, then adds 18 keys
        // through sub-bob and sub-bob-two (depth 2) while Eve removes them. Splitting Bob->Alice
        // must still restore k1 on Zoe!
        for (bob_case_name, alice_case_name) in [
            ("merge-bob-into-alice", "merge-alice-into-zoe"),
            ("a-bob-into-alice", "z-alice-into-zoe"),
        ] {
            let mut register = core_register();
            login_settled(&mut register, "zoe", "sub-zoe");
            login_settled(&mut register, "eve", "sub-eve");
            // Give Bob a second sign-in BEFORE Bob is merged into Alice.
            let bob_link = stepped_through(&register, "sub-bob", StepUpAction::Link);
            let bob_login2 = fresh_login(&register, APP_A, "sub-bob-two");
            register
                .link_binding_from_login(&bob_link, &subject("bob"), bob_login2, NOW)
                .unwrap();
            let active_bindings =
                |reg: &IdentityRegister, who: &SubjectId| -> BTreeSet<BindingId> {
                    reg.indexes
                        .memberships_of(who)
                        .flat_map(|m| reg.indexes.bindings_of(m))
                        .filter(|id| {
                            reg.bindings
                                .get(*id)
                                .is_some_and(|b| b.state == BindingState::Active)
                        })
                        .cloned()
                        .collect()
                };
            // Wrong inner merge: Bob -> Alice (rebinds BOTH sub-bob and sub-bob-two!).
            let bob_bindings = active_bindings(&register.register, &subject("bob"));
            assert_eq!(bob_bindings.len(), 2);
            let bob_case = case(bob_case_name);
            register
                .open_resolution_case(
                    &adjudicator(),
                    &subject("bob"),
                    bob_case.clone(),
                    DuplicateRiskDecision::SuspectedDuplicate,
                    "suspected-duplicate",
                )
                .unwrap();
            let bob_merge = register
                .merge_persons_at(
                    &adjudicator(),
                    MergeAuthorization {
                        case: bob_case.clone(),
                        continuing: subject("alice"),
                        duplicate: subject("bob"),
                        rebind: bob_bindings,
                    },
                    NOW,
                )
                .unwrap();
            let split_bob = SplitAuthorization {
                case: case(&format!("split-{bob_case_name}")),
                merge_case: bob_case,
                assignments: bob_merge
                    .memberships
                    .iter()
                    .map(|m| {
                        let a = match m.outcome {
                            MergeMembershipOutcome::RemainedCurrent => {
                                SplitAssignment::RemainsWith {
                                    subject: m.origin_subject.clone(),
                                }
                            }
                            _ => SplitAssignment::AssignTo {
                                subject: m.origin_subject.clone(),
                            },
                        };
                        (m.origin_membership.clone(), a)
                    })
                    .collect(),
            };
            // Correct outer merge: Alice (carrying sub-alice, sub-bob, sub-bob-two) -> Zoe.
            let alice_bindings = active_bindings(&register.register, &subject("alice"));
            assert_eq!(alice_bindings.len(), 3);
            let alice_case = case(alice_case_name);
            register
                .open_resolution_case(
                    &adjudicator(),
                    &subject("alice"),
                    alice_case.clone(),
                    DuplicateRiskDecision::SuspectedDuplicate,
                    "suspected-duplicate",
                )
                .unwrap();
            register
                .merge_persons_at(
                    &adjudicator(),
                    MergeAuthorization {
                        case: alice_case,
                        continuing: subject("zoe"),
                        duplicate: subject("alice"),
                        rebind: alice_bindings,
                    },
                    NOW,
                )
                .unwrap();
            let _split_eve = merge_into(&mut register, "zoe", "eve", "sub-eve");

            let mut now = SETTLED + 100;
            let mut seed: u8 = 2;
            // Zoe's first key k0 (unmerged sub-zoe) + good key k1 (through sub-alice, depth 1).
            let zoe_cap0 = stepped_through_at(&register, "sub-zoe", StepUpAction::AddPasskey, now);
            let mut k0_dev = device(1);
            let k0 = register
                .add_passkey_when(
                    true,
                    &zoe_cap0,
                    &new_passkey(&mut k0_dev, HANDLE),
                    "zoe-k0",
                    now,
                )
                .unwrap();
            now += NEW_PASSKEY_WAIT_SECONDS + 60;
            let alice_add = confirm_through(
                &mut register,
                "sub-alice",
                &mut k0_dev,
                StepUpAction::AddPasskey,
                now,
            )
            .unwrap();
            let mut k1_dev = device(seed);
            seed += 1;
            let k1 = register
                .add_passkey(
                    &alice_add,
                    &new_passkey(&mut k1_dev, HANDLE),
                    "alice-k1",
                    now,
                )
                .unwrap();
            now += 60;
            // Bob removes k1 through sub-bob and it expires.
            let rem_k1 = confirm_through(
                &mut register,
                "sub-bob",
                &mut k0_dev,
                StepUpAction::RemovePasskey,
                now,
            )
            .unwrap();
            let r1 = register.request_passkey_removal(&rem_k1, k1, now).unwrap();
            now = r1.effective_at + 60;
            // Bob adds 18 keys alternating between his TWO sign-ins (sub-bob, sub-bob-two) across 3
            // rounds (so trimming runs with 13 > 10 expired keys) while Eve removes them. Depth puts
            // Bob's keys in bob_case (depth 2) and k1 in alice_case (depth 1), so Bob never pushes
            // out k1!
            for round in 0..3 {
                let mut added = Vec::new();
                for i in 0..6 {
                    let sub = if (round + i) % 2 == 0 {
                        "sub-bob"
                    } else {
                        "sub-bob-two"
                    };
                    let add_cap = confirm_through(
                        &mut register,
                        sub,
                        &mut k0_dev,
                        StepUpAction::AddPasskey,
                        now,
                    )
                    .unwrap();
                    let mut dev = device(seed);
                    seed += 1;
                    let ord = register
                        .add_passkey(&add_cap, &new_passkey(&mut dev, HANDLE), "bob-junk", now)
                        .unwrap();
                    added.push(ord);
                }
                let mut last_eff = now;
                for ord in added {
                    let rem_cap = confirm_through(
                        &mut register,
                        "sub-eve",
                        &mut k0_dev,
                        StepUpAction::RemovePasskey,
                        now,
                    )
                    .unwrap();
                    let rem = register
                        .request_passkey_removal(&rem_cap, ord, now)
                        .unwrap();
                    last_eff = last_eff.max(rem.effective_at);
                }
                now = last_eff + 60;
            }
            // Split Bob->Alice: k1 (in Alice->Zoe group) MUST come back on Zoe!
            register
                .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
                .unwrap();
            let zoe_cap = register
                .login_session_capability(fresh_login_at(&register, "sub-zoe", now), now)
                .unwrap();
            let live: Vec<u64> = register
                .subject_passkeys(&zoe_cap, now)
                .unwrap()
                .into_iter()
                .map(|(ord, _)| ord)
                .collect();
            assert_eq!(
                live,
                [k0, k1],
                "({bob_case_name}/{alice_case_name}): inner merge Bob (with two sign-ins) must get its own group by depth and never push out Alice's key k1 on Zoe"
            );
        }
    }

    #[test]
    fn ten_keys_retired_by_both_alice_and_bob_never_push_out_good_key() {
        let mut register = core_register();
        let mut k0_dev = device(1);
        let k0 = first(&mut register, &mut k0_dev);
        let split_bob = merge_with_rebound_login(&mut register);
        let mut now = SETTLED + 100;
        let mut seed: u8 = 2;
        // Bob removes Alice's good key k_good (only Bob asked).
        let mut good_dev = device(seed);
        seed += 1;
        let k_good = second(&mut register, &mut k0_dev, &mut good_dev, now);
        let rem_good = confirm_through(
            &mut register,
            "sub-bob",
            &mut k0_dev,
            StepUpAction::RemovePasskey,
            now,
        )
        .unwrap();
        let rg = register
            .request_passkey_removal(&rem_good, k_good, now)
            .unwrap();
        now = rg.effective_at + 60;
        // Alice retires 10 more keys where BOTH Alice (unmerged) and Bob request removal, and
        // Alice's own 72 hours pass for each one -> those 10 removals are final and must NOT be
        // kept or push out k_good!
        for _ in 0..10 {
            let mut dev = device(seed);
            seed += 1;
            let ord = second(&mut register, &mut k0_dev, &mut dev, now);
            let a_rem =
                confirm(&mut register, &mut k0_dev, StepUpAction::RemovePasskey, now).unwrap();
            let ra = register.request_passkey_removal(&a_rem, ord, now).unwrap();
            let b_rem = confirm_through(
                &mut register,
                "sub-bob",
                &mut k0_dev,
                StepUpAction::RemovePasskey,
                now + 60,
            )
            .unwrap();
            register
                .request_passkey_removal(&b_rem, ord, now + 60)
                .unwrap();
            now = ra.effective_at + 60;
        }
        // Trigger trimming by adding one more key.
        let mut extra = device(seed);
        seed += 1;
        let k_extra = second(&mut register, &mut k0_dev, &mut extra, now);
        // Also test the inverse: Bob asks at `now`, Alice joins 20h later, and we check at
        // `now + 72h + 60` (before Alice's own 72h have elapsed!) -> MUST be kept and split gives
        // a full 72h to cancel!
        let mut late_dev = device(seed);
        let k_late = second(&mut register, &mut k0_dev, &mut late_dev, now);
        let b_late = confirm_through(
            &mut register,
            "sub-bob",
            &mut k0_dev,
            StepUpAction::RemovePasskey,
            now,
        )
        .unwrap();
        let rb = register
            .request_passkey_removal(&b_late, k_late, now)
            .unwrap();
        let alice_join_at = now + 20 * 3600;
        let a_late = confirm(
            &mut register,
            &mut k0_dev,
            StepUpAction::RemovePasskey,
            alice_join_at,
        )
        .unwrap();
        register
            .request_passkey_removal(&a_late, k_late, alice_join_at)
            .unwrap();
        let split_at = rb.effective_at + 60;
        assert!(split_at < alice_join_at + PASSKEY_REMOVAL_WAIT_SECONDS);
        // Trigger trim_kept_expired_passkeys while k_late is expired (and BEFORE Alice's own 72h
        // have elapsed): keep_expired_passkey MUST keep k_late!
        let mut trigger_dev = device(seed + 1);
        let k_trigger = second(&mut register, &mut k0_dev, &mut trigger_dev, split_at - 10);
        // Split Bob: k_good MUST return usable, k_late MUST return for a full 72h, and none of
        // the 10 doubly-retired keys return!
        register
            .split_merge_at(&adjudicator(), split_bob, split_at, None, &BTreeMap::new())
            .unwrap();
        assert_eq!(
            numbers(&register, split_at),
            [k0, k_good, k_extra, k_late, k_trigger]
        );
        let late_rec = &register.passkeys.get(&subject("alice")).unwrap().passkeys[&k_late];
        assert_eq!(
            late_rec.removal.unwrap().effective_at,
            split_at + PASSKEY_REMOVAL_WAIT_SECONDS
        );
    }

    #[test]
    fn merge_and_split_with_full_groups_preserve_every_groups_records() {
        // Part 1: Split with full groups (10 live + 10 kept in unmerged group + 10 kept in Carol's
        // group = 30 total). Splitting Bob restores all 20 kept keys -> 30 usable keys, zero drops!
        {
            let mut register = core_register();
            login_settled(&mut register, "carol", "sub-carol");
            let mut k0_dev = device(1);
            first(&mut register, &mut k0_dev);
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let _split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
            let mut now = SETTLED + 100;
            let mut seed: u8 = 2;
            // Fill unmerged group to 10 kept records (removed by Bob).
            for _ in 0..10 {
                let mut dev = device(seed);
                seed += 1;
                let ord = second(&mut register, &mut k0_dev, &mut dev, now);
                let rem_cap = confirm_through(
                    &mut register,
                    "sub-bob",
                    &mut k0_dev,
                    StepUpAction::RemovePasskey,
                    now,
                )
                .unwrap();
                let r = register
                    .request_passkey_removal(&rem_cap, ord, now)
                    .unwrap();
                now = r.effective_at + 60;
            }
            // Fill Carol's group to 10 kept records (added through sub-carol, removed by Bob).
            for _ in 0..10 {
                let add_cap = confirm_through(
                    &mut register,
                    "sub-carol",
                    &mut k0_dev,
                    StepUpAction::AddPasskey,
                    now,
                )
                .unwrap();
                let mut dev = device(seed);
                seed += 1;
                let ord = register
                    .add_passkey(&add_cap, &new_passkey(&mut dev, HANDLE), "carol-k", now)
                    .unwrap();
                let rem_cap = confirm_through(
                    &mut register,
                    "sub-bob",
                    &mut k0_dev,
                    StepUpAction::RemovePasskey,
                    now,
                )
                .unwrap();
                let r = register
                    .request_passkey_removal(&rem_cap, ord, now)
                    .unwrap();
                now = r.effective_at + 60;
            }
            // Fill up to 10 live keys -> 30 stored keys total!
            while numbers(&register, now).len() < MAX_PASSKEYS {
                let mut dev = device(seed);
                seed += 1;
                second(&mut register, &mut k0_dev, &mut dev, now);
            }
            assert_eq!(
                register
                    .passkeys
                    .get(&subject("alice"))
                    .unwrap()
                    .passkeys
                    .len(),
                30
            );
            assert_whole_state_eq(&rows_roundtrip(&register), &register);
            // Bob splits -> 30 usable keys restored, zero dropped, roundtrip passes!
            register
                .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
                .unwrap();
            assert_eq!(numbers(&register, now).len(), 30);
            assert_whole_state_eq(&rows_roundtrip(&register), &register);
        }

        // Part 2: Merge of two people who both have full kept groups (Alice has 10 kept records
        // removed by Bob and 0 live keys; Dave has 10 live + 10 kept records removed by Carol).
        // Merging Alice into Dave drops neither person's records; each split restores its own!
        {
            let mut register = core_register();
            login_settled(&mut register, "carol", "sub-carol");
            login_settled(&mut register, "dave", "sub-dave");
            let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
            let split_carol = merge_into(&mut register, "dave", "carol", "sub-carol");
            let mut now = SETTLED + 100;
            let mut seed: u8 = 2;
            // Give Alice 10 kept expired records (removed by Bob) and 0 live keys (via a temporary
            // Bob key that Bob's later split would end — here use Eve->Alice so Alice ends up with
            // 0 live keys after Eve splits while Bob still stands!).
            login_settled(&mut register, "eve", "sub-eve");
            let split_eve = merge_into(&mut register, "alice", "eve", "sub-eve");
            let eve_cap = stepped_through_at(&register, "sub-eve", StepUpAction::AddPasskey, now);
            let mut eve_dev = device(1);
            register
                .add_passkey_when(
                    true,
                    &eve_cap,
                    &new_passkey(&mut eve_dev, HANDLE),
                    "eve",
                    now,
                )
                .unwrap();
            now += NEW_PASSKEY_WAIT_SECONDS + 60;
            for _ in 0..10 {
                let mut dev = device(seed);
                seed += 1;
                let ord = second(&mut register, &mut eve_dev, &mut dev, now);
                let rem_cap = confirm_through(
                    &mut register,
                    "sub-bob",
                    &mut eve_dev,
                    StepUpAction::RemovePasskey,
                    now,
                )
                .unwrap();
                let r = register
                    .request_passkey_removal(&rem_cap, ord, now)
                    .unwrap();
                now = r.effective_at + 60;
            }
            // Eve splits -> Alice has 0 live keys and 10 kept expired records!
            register
                .split_merge_at(&adjudicator(), split_eve, now, None, &BTreeMap::new())
                .unwrap();
            assert_eq!(
                register
                    .passkeys
                    .get(&subject("alice"))
                    .unwrap()
                    .passkeys
                    .len(),
                10
            );
            // Give Dave 10 kept expired records (removed by Carol) + 10 live keys = 20 total.
            let dave_cap0 =
                stepped_through_at(&register, "sub-dave", StepUpAction::AddPasskey, now);
            let mut dave_dev = device(seed);
            seed += 1;
            let dave_handle = [0x22; 16];
            register
                .add_passkey_when(
                    true,
                    &dave_cap0,
                    &new_passkey(&mut dave_dev, dave_handle),
                    "dave-0",
                    now,
                )
                .unwrap();
            now += NEW_PASSKEY_WAIT_SECONDS + 60;
            for _ in 0..10 {
                let add_cap = confirm_through(
                    &mut register,
                    "sub-dave",
                    &mut dave_dev,
                    StepUpAction::AddPasskey,
                    now,
                )
                .unwrap();
                let mut dev = device(seed);
                seed += 1;
                let ord = register
                    .add_passkey(
                        &add_cap,
                        &new_passkey(&mut dev, dave_handle),
                        "dave-old",
                        now,
                    )
                    .unwrap();
                let rem_cap = confirm_through(
                    &mut register,
                    "sub-carol",
                    &mut dave_dev,
                    StepUpAction::RemovePasskey,
                    now,
                )
                .unwrap();
                let r = register
                    .request_passkey_removal(&rem_cap, ord, now)
                    .unwrap();
                now = r.effective_at + 60;
            }
            for _ in 0..9 {
                let add_cap = confirm_through(
                    &mut register,
                    "sub-dave",
                    &mut dave_dev,
                    StepUpAction::AddPasskey,
                    now,
                )
                .unwrap();
                let mut dev = device(seed);
                seed += 1;
                register
                    .add_passkey(
                        &add_cap,
                        &new_passkey(&mut dev, dave_handle),
                        "dave-live",
                        now,
                    )
                    .unwrap();
            }
            assert_eq!(
                register
                    .passkeys
                    .get(&subject("dave"))
                    .unwrap()
                    .passkeys
                    .len(),
                20
            );
            // Merge Alice into Dave: neither person's full group loses a record!
            let merge_case = case("merge-alice-full-into-dave-full");
            register
                .open_resolution_case(
                    &adjudicator(),
                    &subject("alice"),
                    merge_case.clone(),
                    DuplicateRiskDecision::SuspectedDuplicate,
                    "suspected-duplicate",
                )
                .unwrap();
            register
                .merge_persons_at(
                    &adjudicator(),
                    MergeAuthorization {
                        case: merge_case,
                        continuing: subject("dave"),
                        duplicate: subject("alice"),
                        rebind: BTreeSet::new(),
                    },
                    now,
                )
                .unwrap();
            assert_eq!(
                register
                    .passkeys
                    .get(&subject("alice"))
                    .unwrap()
                    .passkeys
                    .len(),
                10
            );
            assert_eq!(
                register
                    .passkeys
                    .get(&subject("dave"))
                    .unwrap()
                    .passkeys
                    .len(),
                20
            );
            assert_whole_state_eq(&rows_roundtrip(&register), &register);
            // Both splits still restore every single record!
            register
                .split_merge_at(&adjudicator(), split_bob, now + 10, None, &BTreeMap::new())
                .unwrap();
            register
                .split_merge_at(
                    &adjudicator(),
                    split_carol,
                    now + 20,
                    None,
                    &BTreeMap::new(),
                )
                .unwrap();
            assert_eq!(
                register
                    .passkeys
                    .get(&subject("alice"))
                    .unwrap()
                    .live(now + 20)
                    .count(),
                10
            );
            assert_eq!(
                register
                    .passkeys
                    .get(&subject("dave"))
                    .unwrap()
                    .live(now + 20)
                    .count(),
                20
            );
            assert_whole_state_eq(&rows_roundtrip(&register), &register);
        }
    }

    #[test]
    fn load_check_enforces_per_group_total_bound_and_accepts_full_group_after_split() {
        let mut register = core_register();
        login_settled(&mut register, "carol", "sub-carol");
        let mut k0_dev = device(1);
        first(&mut register, &mut k0_dev);
        let split_bob = merge_into(&mut register, "alice", "bob", "sub-bob");
        let _split_carol = merge_into(&mut register, "alice", "carol", "sub-carol");
        let mut now = SETTLED + 100;
        let mut seed: u8 = 2;
        // Build 10 kept in unmerged group + 10 kept in Carol's group + 10 live = 30 keys total
        // (with S = 2 standing merges, then Bob splits -> S = 1 standing merge, total bound = 30).
        for _ in 0..10 {
            let mut dev = device(seed);
            seed += 1;
            let ord = second(&mut register, &mut k0_dev, &mut dev, now);
            let rem_cap = confirm_through(
                &mut register,
                "sub-bob",
                &mut k0_dev,
                StepUpAction::RemovePasskey,
                now,
            )
            .unwrap();
            let r = register
                .request_passkey_removal(&rem_cap, ord, now)
                .unwrap();
            now = r.effective_at + 60;
        }
        for _ in 0..10 {
            let add_cap = confirm_through(
                &mut register,
                "sub-carol",
                &mut k0_dev,
                StepUpAction::AddPasskey,
                now,
            )
            .unwrap();
            let mut dev = device(seed);
            seed += 1;
            let ord = register
                .add_passkey(&add_cap, &new_passkey(&mut dev, HANDLE), "carol-k", now)
                .unwrap();
            let rem_cap = confirm_through(
                &mut register,
                "sub-bob",
                &mut k0_dev,
                StepUpAction::RemovePasskey,
                now,
            )
            .unwrap();
            let r = register
                .request_passkey_removal(&rem_cap, ord, now)
                .unwrap();
            now = r.effective_at + 60;
        }
        while numbers(&register, now).len() < MAX_PASSKEYS {
            let mut dev = device(seed);
            seed += 1;
            second(&mut register, &mut k0_dev, &mut dev, now);
        }
        register
            .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
            .unwrap();
        // Now S = 1 (Carol stands), unmerged group has 20 live keys (full restored group after
        // split!), Carol group has 10 live keys -> total = 30 = exact bound for S = 1!
        assert_eq!(
            register
                .passkeys
                .get(&subject("alice"))
                .unwrap()
                .passkeys
                .len(),
            30
        );
        assert_whole_state_eq(&rows_roundtrip(&register), &register);

        // One above the total bound (31 with S = 1) MUST be refused at load!
        let mut tampered = register.clone();
        let set = tampered.passkeys.get_mut(&subject("alice")).unwrap();
        let template = set.passkeys.values().next().unwrap().clone();
        let mut extra_dev = device(seed);
        let extra_pk = new_passkey(&mut extra_dev, HANDLE);
        let next_ord = set.next_ordinal;
        set.next_ordinal += 1;
        set.passkeys.insert(
            next_ord,
            PasskeyRecord {
                key: extra_pk.passkey().clone(),
                credential_id: extra_pk.credential_id().to_owned(),
                name: "over-bound".to_owned(),
                ..template
            },
        );
        assert_eq!(set.passkeys.len(), 31);
        let bytes = serde_json::to_vec(&tampered).unwrap();
        let err = IdentityRegister::restore(&bytes).unwrap_err();
        assert!(
            err.to_string().contains("passkey set exceeds stored limit"),
            "expected stored limit refusal, got {err}"
        );
    }

    #[test]
    fn owner_request_broken_by_cancel_is_kept_when_restarted_by_merged_sign_in() {
        let mut register = core_register();
        let mut d1 = device(1);
        let k1 = first(&mut register, &mut d1);
        let mut d2 = device(2);
        let k2 = second(&mut register, &mut d1, &mut d2, NOW);
        let split_bob = merge_with_rebound_login(&mut register);
        let t0 = SETTLED + 100;
        // Alice asks to remove k2 (order 1), Bob cancels (order 2), Bob asks again (order 3,
        // started_order = 3), and Bob's removal runs out (after BOTH Alice's and Bob's 72h).
        let a_rem = confirm(&mut register, &mut d1, StepUpAction::RemovePasskey, t0).unwrap();
        register.request_passkey_removal(&a_rem, k2, t0).unwrap();
        let b_cancel = stepped_through_at(
            &register,
            "sub-bob",
            StepUpAction::CancelPasskeyRemoval,
            t0 + 60,
        );
        register
            .cancel_passkey_removal(&b_cancel, k2, t0 + 60)
            .unwrap();
        let b_rem = confirm_through(
            &mut register,
            "sub-bob",
            &mut d1,
            StepUpAction::RemovePasskey,
            t0 + 120,
        )
        .unwrap();
        let rb = register
            .request_passkey_removal(&b_rem, k2, t0 + 120)
            .unwrap();
        let after_exp = rb.effective_at + 60;
        // Trigger trim_kept_expired_passkeys: k2 MUST be kept because Alice's earlier request
        // (order 1 < started_order 3) was broken by Bob's cancel!
        let mut d3 = device(3);
        let k3 = second(&mut register, &mut d1, &mut d3, after_exp);
        // Bob's split must give k2 back for a full 72 hours so Alice can cancel it.
        let split_at = after_exp + 60;
        register
            .split_merge_at(&adjudicator(), split_bob, split_at, None, &BTreeMap::new())
            .unwrap();
        assert_eq!(numbers(&register, split_at), [k1, k2, k3]);
        let k2_rec = &register.passkeys.get(&subject("alice")).unwrap().passkeys[&k2];
        assert_eq!(
            k2_rec.removal.unwrap().effective_at,
            split_at + PASSKEY_REMOVAL_WAIT_SECONDS
        );
    }

    #[test]
    fn owner_only_expired_removal_with_late_second_owner_sign_in_is_not_kept() {
        let mut register = core_register();
        let alice = subject("alice");
        // Give Alice a second unmerged sign-in (`sub-alice-two`).
        let link_cap = stepped_through(&register, "sub-alice", StepUpAction::Link);
        let login2 = fresh_login(&register, APP_A, "sub-alice-two");
        register
            .link_binding_from_login(&link_cap, &alice, login2, NOW)
            .unwrap();
        let mut d1 = device(1);
        let k1 = first(&mut register, &mut d1);
        let split_bob = merge_with_rebound_login(&mut register);
        let mut now = SETTLED + 100;
        let mut seed: u8 = 2;
        // Bob removes Alice's good key k_good -> kept in Alice's own group.
        let mut good_dev = device(seed);
        seed += 1;
        let k_good = second(&mut register, &mut d1, &mut good_dev, now);
        let bob_rem = confirm_through(
            &mut register,
            "sub-bob",
            &mut d1,
            StepUpAction::RemovePasskey,
            now,
        )
        .unwrap();
        let rg = register
            .request_passkey_removal(&bob_rem, k_good, now)
            .unwrap();
        now = rg.effective_at + 60;
        // Ten keys removed ONLY by Alice's two unmerged sign-ins (`sub-alice` asks, then
        // `sub-alice-two` joins 20h later; expires at 72h+60 while `sub-alice-two`'s own 72h has
        // not elapsed yet). Because NO standing merge requested removal of any of these 10 keys,
        // NONE of them may be kept or push out k_good!
        for _ in 0..10 {
            let mut dev = device(seed);
            seed += 1;
            let ord = second(&mut register, &mut d1, &mut dev, now);
            let a1_rem = confirm(&mut register, &mut d1, StepUpAction::RemovePasskey, now).unwrap();
            let ra = register.request_passkey_removal(&a1_rem, ord, now).unwrap();
            let join_at = now + 20 * 3600;
            let a2_rem = confirm_through(
                &mut register,
                "sub-alice-two",
                &mut d1,
                StepUpAction::RemovePasskey,
                join_at,
            )
            .unwrap();
            register
                .request_passkey_removal(&a2_rem, ord, join_at)
                .unwrap();
            now = ra.effective_at + 60;
            assert!(now < join_at + PASSKEY_REMOVAL_WAIT_SECONDS);
        }
        // Trigger trim_kept_expired_passkeys: all 10 owner-only expired keys drop, k_good stays!
        let mut d_trig = device(seed);
        let k_trig = second(&mut register, &mut d1, &mut d_trig, now);
        assert_eq!(
            register.passkeys.get(&alice).unwrap().passkeys.len(),
            3,
            "only k1, k_good (kept), and k_trig may remain stored"
        );
        register
            .split_merge_at(&adjudicator(), split_bob, now + 60, None, &BTreeMap::new())
            .unwrap();
        assert_eq!(numbers(&register, now + 60), [k1, k_good, k_trig]);
    }
}
