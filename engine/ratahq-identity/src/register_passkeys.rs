//! Adding, using and removing the passkeys of a person's RataHQ account.
//!
//! Every command needs an ordinary session signed in to RataHQ itself. The public key and the
//! checks behind a [`NewPasskey`] or a [`PasskeyUse`] are `ratahq_passkey`'s.

use ratahq_passkey::{NewPasskey, PasskeyUse, StoredPasskey};

use super::*;
use crate::{
    passkey::{
        MAX_PASSKEYS, PASSKEY_REMOVAL_WAIT_SECONDS, PasskeyAddition, PasskeyRecord, PasskeyRefusal,
        PasskeyRemoval, PasskeySet, valid_name,
    },
    subject::{StepUp, StepUpAction, StepUpProof},
};

/// Whether a fresh provider sign-in may add an account's first passkey. A test setting: off by
/// default, and refused in release graphs by `scripts/security/check_release_features.py`.
const FIRST_PASSKEY_BY_SIGN_IN: bool = cfg!(feature = "first-passkey-by-sign-in");

fn refused<T>(refusal: PasskeyRefusal) -> Result<T, IdentityError> {
    Err(IdentityError::PasskeyRefused { refusal })
}

impl IdentityRegister {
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
            .map(|(_, passkey)| passkey.key.clone())
            .collect();
        if usable.is_empty() {
            return refused(PasskeyRefusal::New);
        }
        Ok(usable)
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
            StepUpAction::AddPasskey
            | StepUpAction::RemovePasskey
            | StepUpAction::CancelPasskeyRemoval => {}
        }
        self.require_core_session(cap, action.as_token())?;
        match action {
            StepUpAction::CancelPasskeyRemoval => Ok(()),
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

    /// Whether the capability may add a passkey now: a fresh `add-passkey` step-up made with
    /// one of the person's own passkeys. The first passkey has none to confirm it, so it needs
    /// `first_by_sign_in`.
    fn require_passkey_addition(
        &self,
        cap: &SubjectCapability,
        first_by_sign_in: bool,
        now: u64,
    ) -> Result<Option<&PasskeySet>, IdentityError> {
        self.require_core_session(cap, "add-passkey")?;
        self.require_step_up(cap, StepUpAction::AddPasskey)?;
        let Some(set) = self.passkeys.get(&cap.subject) else {
            return if first_by_sign_in {
                Ok(None)
            } else {
                refused(PasskeyRefusal::FirstPasskey)
            };
        };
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
        Ok(Some(set))
    }

    /// Check that the capability may add a passkey, before the device is asked for one.
    pub fn passkey_addition(
        &self,
        cap: &SubjectCapability,
        now: u64,
    ) -> Result<PasskeyAddition, IdentityError> {
        let set = self.require_passkey_addition(cap, FIRST_PASSKEY_BY_SIGN_IN, now)?;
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
            let set = register.require_passkey_addition(cap, first_by_sign_in, now)?;
            if !valid_name(name) {
                return refused(PasskeyRefusal::Name);
            }
            let user_handle = hex::encode(new.user_handle());
            let mut set = set.cloned().unwrap_or_else(|| PasskeySet {
                user_handle: user_handle.clone(),
                next_ordinal: 1,
                passkeys: BTreeMap::new(),
            });
            // The device was asked before this person's handle existed or changed hands.
            if set.user_handle != user_handle {
                return refused(PasskeyRefusal::NotFound);
            }
            // Removals that took effect leave the set here, which frees their credential ids.
            set.passkeys.retain(|_, passkey| passkey.is_live(now));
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
            set.passkeys.insert(
                ordinal,
                PasskeyRecord {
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
                },
            );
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
    /// not being removed always remains.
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
            if register
                .live_passkey(&cap.subject, ordinal, now)?
                .removal
                .is_some()
            {
                return refused(PasskeyRefusal::RemovalPending);
            }
            let remains = register.passkeys.get(&cap.subject).is_some_and(|set| {
                set.passkeys
                    .iter()
                    .any(|(other, passkey)| *other != ordinal && passkey.removal.is_none())
            });
            if !remains {
                return refused(PasskeyRefusal::Last);
            }
            let removal = PasskeyRemoval {
                requested_at: now,
                effective_at: now.saturating_add(PASSKEY_REMOVAL_WAIT_SECONDS),
            };
            register.require_sequence_headroom(1)?;
            register.set_passkey_removal(&cap.subject, ordinal, Some(removal));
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
            if register
                .live_passkey(&cap.subject, ordinal, now)?
                .removal
                .is_none()
            {
                return refused(PasskeyRefusal::NoRemoval);
            }
            register.require_sequence_headroom(1)?;
            register.set_passkey_removal(&cap.subject, ordinal, None);
            register.append_passkey_event(
                cap,
                IdentityEventKind::PasskeyRemovalCancelled { passkey: ordinal },
                "passkey-removal-cancelled",
            )
        })
    }

    fn set_passkey_removal(
        &mut self,
        subject: &SubjectId,
        ordinal: u64,
        removal: Option<PasskeyRemoval>,
    ) {
        if let Some(passkey) = self
            .passkeys
            .get_mut(subject)
            .and_then(|set| set.passkeys.get_mut(&ordinal))
        {
            passkey.removal = removal;
        }
    }

    /// A replay of an old departure must leave a returning person's new account alone.
    pub(super) fn has_departing_passkeys(&self, membership: &MembershipRecord) -> bool {
        self.passkeys.contains_key(&membership.subject)
            && self.is_ratahq_application(&membership.application)
            && !self.memberships_of(&membership.subject).any(|other| {
                other.membership_id != membership.membership_id
                    && other.state.admits_attach_or_restore_binding()
                    && self.is_ratahq_application(&other.application)
            })
    }

    /// End every passkey of the person, including one whose removal was pending.
    pub(super) fn end_passkeys(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        let Some(set) = self.passkeys.remove(subject) else {
            return Ok(());
        };
        self.indexes.forget_passkeys(&set);
        self.append(
            cap,
            IdentityEventKind::PasskeysEnded,
            EventRefs {
                subject: Some(subject.clone()),
                ..EventRefs::default()
            },
            reason_class,
            DependencyFence::NONE,
        )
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

    const ORIGIN: &str = "https://me.example";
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

    fn device(seed: u8) -> SoftwarePasskey {
        SoftwarePasskey::new(ORIGIN, seed)
    }

    fn new_passkey(device: &mut SoftwarePasskey, handle: [u8; 16]) -> NewPasskey {
        let site = PasskeySite::new(ORIGIN).unwrap();
        let (options, pending) = site.start_adding(handle, "RataHQ account", &[]).unwrap();
        site.finish_adding(pending, &device.create(&options))
            .unwrap()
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
        let site = PasskeySite::new(ORIGIN).unwrap();
        let cap = alice_cap(register);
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
    fn split_ends_only_passkeys_added_through_the_rebound_login() {
        let mut register = core_register();
        let alice = subject("alice");
        let bob = subject("bob");
        let login = |register: &IdentityRegister| {
            register
                .login_session_capability(fresh_login(register, APP_A, "sub-bob"), NOW)
                .unwrap()
        };
        let original = login(&register).binding().unwrap().clone();
        register
            .open_resolution_case(
                &adjudicator(),
                &bob,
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
                    duplicate: bob.clone(),
                    rebind: BTreeSet::from([original]),
                },
            )
            .unwrap();
        let cap = register
            .step_up(
                login(&register),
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
        let assignments = merge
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
            .collect();
        let split = SplitAuthorization {
            case: case("split-case"),
            merge_case: merge.case,
            assignments,
        };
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
                Some(&BTreeMap::new()),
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
                    Some(&BTreeMap::new()),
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
        // An older writer could have saved the leave without deleting the keys.
        let mut stale = serde_json::to_value(&register.register).unwrap();
        stale["passkeys"] =
            serde_json::from_slice::<serde_json::Value>(&backup).unwrap()["passkeys"].clone();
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
}
