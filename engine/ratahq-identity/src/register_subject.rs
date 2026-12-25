//! Subject-capability minting and the checks every subject command applies
//! (`docs/plans/end-person-authentication.md` §1, P1).

use sha2::{Digest, Sha256};

use super::*;
use crate::{
    domain::ActorRef,
    provider_verify::CLOCK_SKEW_SECONDS,
    subject::{STEP_UP_MAX_AGE_SECONDS, StepUp, StepUpAction, StepUpProof, SubjectOrigin},
};

/// Journal actor for a subject acting through a login: a digest of the presented principal,
/// never the canonical subject id.
pub(super) fn login_actor_ref(
    key: &BindingKey,
    application: &ApplicationId,
) -> Result<ActorRef, IdentityError> {
    let digest = Sha256::digest(format!("{}|{}", application, key.canonical()).as_bytes());
    ActorRef::new(format!("subject-login-{}", &hex::encode(digest)[..32]))
}

fn refused(reason: &'static str) -> IdentityError {
    IdentityError::SubjectCapabilityRefused { reason }
}

/// Card `authentication-session-and-recovery.md:53,74`: an ordinary session needs an active
/// binding, an `active`/`provisional`/`restricted` membership, current person control and no
/// suspected-duplicate or contested case.
fn ordinary_admits(
    binding: &BindingRecord,
    membership: &MembershipRecord,
    person: &PersonRecord,
) -> bool {
    binding.state == BindingState::Active
        && matches!(
            membership.state,
            MembershipState::Active | MembershipState::Provisional | MembershipState::Restricted
        )
        && person.control.is_current()
        && person.admits_relation()
        && !matches!(
            person.uncertainty(),
            Some(UncertaintyState::SuspectedDuplicate | UncertaintyState::Contested)
        )
}

/// The read-only rights class (plan §5): the login still resolves through an active binding
/// into a non-terminal, non-leaving membership of a person with a controller, but something
/// keeps it from an ordinary session — a suspended membership, recovery-held control, or an
/// open uncertainty case. Compromised control is refused here: the account that logs in may be
/// the attacker's, so a compromised person reaches the rights class only through the
/// recovery-code origin (plan P4). (`record_compromise` also quarantines every binding; this is
/// the second, independent refusal.)
fn rights_admits(
    binding: &BindingRecord,
    membership: &MembershipRecord,
    person: &PersonRecord,
) -> bool {
    binding.state == BindingState::Active
        && matches!(
            membership.state,
            MembershipState::Active
                | MembershipState::Provisional
                | MembershipState::Restricted
                | MembershipState::Suspended
        )
        && !matches!(
            person.control,
            ControlState::Uncontrolled | ControlState::Compromised
        )
        && person.admits_relation()
}

/// A departure session lives only while its membership is `leaving`; the binding it names is
/// the one the leave revoked, unless something else has ended it since.
fn departure_admits(
    binding: &BindingRecord,
    membership: &MembershipRecord,
    person: &PersonRecord,
) -> bool {
    binding.membership_id == membership.membership_id
        && binding.fenced_by == Some(BindingFence::Departure)
        && membership.state == MembershipState::Leaving
        && person.admits_relation()
}

fn class_admits(
    class: SubjectSessionClass,
    binding: &BindingRecord,
    membership: &MembershipRecord,
    person: &PersonRecord,
) -> bool {
    match class {
        SubjectSessionClass::Ordinary => ordinary_admits(binding, membership, person),
        SubjectSessionClass::RightsRecovery => rights_admits(binding, membership, person),
        SubjectSessionClass::Departure => departure_admits(binding, membership, person),
    }
}

fn step_up_required(action: StepUpAction) -> IdentityError {
    IdentityError::SubjectStepUpRequired {
        action: action.as_token(),
    }
}

impl IdentityRegister {
    /// A verified login is current only while the route that verified it is still
    /// registered, active, at the same key-set version and owned by the application's
    /// tenant, and only for [`crate::provider_verify::MAX_LOGIN_AGE_SECONDS`] after
    /// verification. Uncertainty refuses.
    pub(crate) fn require_current_login(
        &self,
        verified: &VerifiedProviderLogin,
        now: u64,
    ) -> Result<(), IdentityError> {
        let route_changed = IdentityError::ProviderLoginRefused {
            reason: "route-changed",
        };
        let route = self
            .provider_route(&verified.application, verified.route())
            .ok_or(route_changed.clone())?;
        if route.is_withdrawn()
            || route.key_set_version() != verified.key_set_version
            || self.applications.get(&verified.application) != Some(route.tenant())
        {
            return Err(route_changed);
        }
        if now.saturating_add(crate::provider_verify::CLOCK_SKEW_SECONDS) < verified.verified_at
            || now.saturating_sub(verified.verified_at)
                > crate::provider_verify::MAX_LOGIN_AGE_SECONDS
        {
            return Err(IdentityError::ProviderLoginRefused {
                reason: "login-stale",
            });
        }
        Ok(())
    }
}

impl IdentityRegister {
    /// Mint the session capability a verified login earns: ordinary when the card `:53`
    /// predicate holds, otherwise the read-only rights class when the login still resolves
    /// through an active binding into a non-terminal, non-leaving membership (plan §5).
    /// Anything else — no binding, a leaving or terminal membership, an uncontrolled, refused,
    /// retired or superseded person — refuses with the same reason as an unbound principal.
    /// The register resolves principal key -> binding -> membership -> person; the caller
    /// names no subject, and no login mints a departure class here except through
    /// a binding the departure fence revoked.
    ///
    /// The verified login is consumed by value (it is not `Clone`), and the route that
    /// verified it is re-checked at mint: still registered, not withdrawn, at the same
    /// key-set version, and the login no older than
    /// [`crate::provider_verify::MAX_LOGIN_AGE_SECONDS`] at `now`.
    pub fn login_session_capability(
        &self,
        verified: VerifiedProviderLogin,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        self.require_current_login(&verified, now)?;
        let authenticated_at = verified.authenticated_at;
        let used = verified.sign_in_route.clone();
        let principal = AuthenticatedPrincipal::from_provider_login(
            verified.principal,
            verified.application,
            authenticated_at,
            verified.sign_in_route,
        );
        let no_session = || refused("no ordinary session for this login");
        let key = principal.key().canonical();
        let Some(binding) = self
            .key_reservations
            .get(&key)
            .and_then(|binding_id| self.bindings.get(binding_id))
        else {
            // The principal holds no reservation: it may be the account of a membership its
            // person left but never closed (a lost leave response). That sign-in earns only a
            // departure session.
            return self.departure_login(principal, used, authenticated_at);
        };
        let membership = self
            .memberships
            .get(&binding.membership_id)
            .filter(|membership| &membership.application == principal.application())
            .ok_or_else(no_session)?;
        if !self.sign_in_route_admits(binding, &membership.application, Some(&used)) {
            return Err(no_session());
        }
        let person = self
            .persons
            .get(&membership.subject)
            .ok_or_else(no_session)?;
        let class = if ordinary_admits(binding, membership, person) {
            SubjectSessionClass::Ordinary
        } else if rights_admits(binding, membership, person) {
            SubjectSessionClass::RightsRecovery
        } else {
            return Err(no_session());
        };
        Ok(SubjectCapability {
            role: RoleCapability::subject_controller(login_actor_ref(
                principal.key(),
                principal.application(),
            )?),
            subject: membership.subject.clone(),
            person_epoch: person.person_epoch,
            relation: Some(SubjectRelation {
                application: membership.application.clone(),
                membership: membership.membership_id.clone(),
                binding: Some(binding.binding_id.clone()),
                sign_in_route: Some(used),
                membership_epoch: membership.membership_epoch,
            }),
            class,
            authenticated_at,
            step_up: StepUpProof::None,
            origin: SubjectOrigin::ProviderLogin,
        })
    }

    /// A sign-in by an account whose binding the leave fence of a still-`leaving` membership
    /// revoked: a departure-class capability, which permits only closing that departure.
    /// Bounded: the binding must have been revoked by the departure fence (not unlinked
    /// earlier), exactly one such leaving membership of this application may match, and the
    /// person must still admit a session.
    fn departure_login(
        &self,
        principal: AuthenticatedPrincipal,
        used: SignInRoute,
        authenticated_at: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        let no_session = || refused("no ordinary session for this login");
        let binding = self
            .leaving_sign_in(principal.key(), principal.application())
            .filter(|binding| {
                self.sign_in_route_admits(binding, principal.application(), Some(&used))
            })
            .ok_or_else(no_session)?;
        let membership = self
            .memberships
            .get(&binding.membership_id)
            .ok_or_else(no_session)?;
        let person = self
            .persons
            .get(&membership.subject)
            .ok_or_else(no_session)?;
        // A compromised or recovery-held person's leftover account never resumes a departure. It
        // may object to a return, and [`Self::close_departure`] refuses it meanwhile.
        if !departure_admits(binding, membership, person)
            || !(person.control.is_current() || self.leaving_may_object(&membership.subject))
        {
            return Err(no_session());
        }
        Ok(SubjectCapability {
            role: RoleCapability::subject_controller(login_actor_ref(
                principal.key(),
                principal.application(),
            )?),
            subject: membership.subject.clone(),
            person_epoch: person.person_epoch,
            relation: Some(SubjectRelation {
                application: membership.application.clone(),
                membership: membership.membership_id.clone(),
                binding: Some(binding.binding_id.clone()),
                sign_in_route: Some(used),
                membership_epoch: membership.membership_epoch,
            }),
            class: SubjectSessionClass::Departure,
            authenticated_at,
            step_up: StepUpProof::None,
            origin: SubjectOrigin::ProviderLogin,
        })
    }

    /// The one sign-in with `key` that the leave of a still open departure of `application`
    /// fenced, where nobody holds the key since.
    pub(super) fn leaving_sign_in(
        &self,
        key: &BindingKey,
        application: &ApplicationId,
    ) -> Option<&BindingRecord> {
        let key = key.canonical();
        if self.key_reservations.contains_key(&key) {
            return None;
        }
        let mut candidates = self
            .indexes
            .bindings_with_key(&key)
            .filter_map(|binding| self.bindings.get(binding))
            .filter(|binding| {
                binding.state == BindingState::Revoked
                    && binding.fenced_by == Some(BindingFence::Departure)
                    && self
                        .memberships
                        .get(&binding.membership_id)
                        .is_some_and(|membership| {
                            // One already quarantined when the leave began opens nothing now.
                            membership.state == MembershipState::Leaving
                                && &membership.application == application
                                && membership.departure.as_ref().is_some_and(|leave| {
                                    leave.bindings.get(&binding.binding_id)
                                        == Some(&BindingState::Active)
                                })
                        })
            });
        let one = candidates.next()?;
        candidates.next().is_none().then_some(one)
    }

    /// Whether a return is open that a sign-in of this person may object to: they had control
    /// when it was approved, and it overrules no earlier objection.
    fn leaving_may_object(&self, subject: &SubjectId) -> bool {
        self.recovery_attempts.get(subject).is_some_and(|attempt| {
            attempt.contested_at.is_none() && attempt.prior_control.is_current()
        }) && self
            .open_return(subject)
            .is_some_and(|open| open.overrules.is_none())
    }

    /// The departure anchor for an ordinary session whose own leave committed but whose
    /// response was lost (the service calls this only when that session's exact leave
    /// operation replays). The anchor must verify, be ordinary, and name a membership that is
    /// now `leaving` with the same person at the same person epoch, through a binding of that
    /// membership. The new anchor carries no step-up.
    pub fn resume_departure(
        &self,
        anchor: &SubjectSessionAnchor,
    ) -> Result<SubjectSessionAnchor, IdentityError> {
        let refuse = || refused("no departure to resume");
        let tag = hex::decode(&anchor.tag).map_err(|_| refuse())?;
        ring::hmac::verify(&self.anchor_key(), &anchor.signing_message(), &tag)
            .map_err(|_| refuse())?;
        let membership = self
            .memberships
            .get(&anchor.membership)
            .ok_or_else(refuse)?;
        let binding = anchor
            .binding
            .as_ref()
            .and_then(|binding| self.bindings.get(binding))
            .ok_or_else(refuse)?;
        let person = self.persons.get(&anchor.subject).ok_or_else(refuse)?;
        if anchor.class != SubjectSessionClass::Ordinary
            || membership.subject != anchor.subject
            || membership.application != anchor.application
            || person.person_epoch != anchor.person_epoch
            || !departure_admits(binding, membership, person)
            || !self.sign_in_route_admits(
                binding,
                &anchor.application,
                anchor.sign_in_route.as_ref(),
            )
        {
            return Err(refuse());
        }
        let cap = SubjectCapability {
            role: RoleCapability::subject_controller(ActorRef::new(format!(
                "subject-session-{}",
                &anchor.tag[..32]
            ))?),
            subject: anchor.subject.clone(),
            person_epoch: person.person_epoch,
            relation: Some(SubjectRelation {
                application: membership.application.clone(),
                membership: membership.membership_id.clone(),
                binding: Some(binding.binding_id.clone()),
                sign_in_route: anchor.sign_in_route.clone(),
                membership_epoch: membership.membership_epoch,
            }),
            class: SubjectSessionClass::Departure,
            authenticated_at: anchor.authenticated_at,
            step_up: StepUpProof::None,
            origin: SubjectOrigin::ProviderLogin,
        };
        self.session_anchor(&cap)
    }

    /// A recovery-code session lives only while its own recovery is pending: control
    /// recovery-held, the person's uncontested attempt begun through this membership, and the
    /// membership neither terminal nor leaving.
    fn recovery_admits(&self, subject: &SubjectId, membership: &MembershipRecord) -> bool {
        self.persons
            .get(subject)
            .is_some_and(|person| person.control == ControlState::RecoveryHeld)
            && self.recovery_attempts.get(subject).is_some_and(|attempt| {
                attempt.contested_at.is_none()
                    && attempt
                        .code()
                        .is_some_and(|(begun, _)| begun == &membership.membership_id)
            })
            && &membership.subject == subject
            && !membership.state.is_terminal()
            && membership.state != MembershipState::Leaving
    }

    fn recovery_session_anchor(
        &self,
        cap: &SubjectCapability,
        relation: &SubjectRelation,
    ) -> Result<SubjectSessionAnchor, IdentityError> {
        let unanchorable = || refused("the capability cannot anchor a session");
        let membership = self
            .memberships
            .get(&relation.membership)
            .ok_or_else(unanchorable)?;
        let person = self.persons.get(&cap.subject).ok_or_else(unanchorable)?;
        if cap.class != SubjectSessionClass::RightsRecovery
            || relation.binding.is_some()
            || membership.membership_epoch != relation.membership_epoch
            || person.person_epoch != cap.person_epoch
            || !self.recovery_admits(&cap.subject, membership)
        {
            return Err(unanchorable());
        }
        let mut anchor = SubjectSessionAnchor {
            subject: cap.subject.clone(),
            application: relation.application.clone(),
            membership: relation.membership.clone(),
            binding: None,
            person_epoch: cap.person_epoch,
            membership_epoch: relation.membership_epoch,
            binding_epoch: membership.binding_epoch,
            class: SubjectSessionClass::RightsRecovery,
            authenticated_at: cap.authenticated_at,
            step_up: None,
            recovery_code: true,
            sign_in_route: None,
            tag: String::new(),
        };
        anchor.tag = hex::encode(ring::hmac::sign(
            &self.anchor_key(),
            &anchor.signing_message(),
        ));
        Ok(anchor)
    }

    fn recovery_capability_from_anchor(
        &self,
        anchor: &SubjectSessionAnchor,
    ) -> Result<SubjectCapability, IdentityError> {
        let stale = || refused("session-stale");
        let membership = self.memberships.get(&anchor.membership).ok_or_else(stale)?;
        let person = self.persons.get(&anchor.subject).ok_or_else(stale)?;
        if anchor.class != SubjectSessionClass::RightsRecovery
            || anchor.binding.is_some()
            || anchor.sign_in_route.is_some()
            || membership.application != anchor.application
            || membership.membership_epoch != anchor.membership_epoch
            || person.person_epoch != anchor.person_epoch
            || !self.recovery_admits(&anchor.subject, membership)
        {
            return Err(stale());
        }
        Ok(SubjectCapability {
            role: RoleCapability::subject_controller(ActorRef::new(format!(
                "subject-session-{}",
                &anchor.tag[..32]
            ))?),
            subject: anchor.subject.clone(),
            person_epoch: anchor.person_epoch,
            relation: Some(SubjectRelation {
                application: anchor.application.clone(),
                membership: anchor.membership.clone(),
                binding: None,
                sign_in_route: None,
                membership_epoch: anchor.membership_epoch,
            }),
            class: SubjectSessionClass::RightsRecovery,
            authenticated_at: anchor.authenticated_at,
            step_up: StepUpProof::None,
            origin: SubjectOrigin::RecoveryCode,
        })
    }

    pub(super) fn anchor_key(&self) -> ring::hmac::Key {
        ring::hmac::Key::new(ring::hmac::HMAC_SHA256, self.handle_key.as_str().as_bytes())
    }

    /// The durable anchor for a session minted from `cap`: a capability with a relation and
    /// the binding its login resolved through, whose class the current state still admits.
    /// A completed step-up on `cap` is recorded in the anchor.
    pub fn session_anchor(
        &self,
        cap: &SubjectCapability,
    ) -> Result<SubjectSessionAnchor, IdentityError> {
        let unanchorable = || refused("the capability cannot anchor a session");
        let relation = cap.relation.as_ref().ok_or_else(unanchorable)?;
        if cap.origin == SubjectOrigin::RecoveryCode {
            return self.recovery_session_anchor(cap, relation);
        }
        let binding_id = relation.binding.clone().ok_or_else(unanchorable)?;
        let binding = self.bindings.get(&binding_id).ok_or_else(unanchorable)?;
        let membership = self
            .memberships
            .get(&relation.membership)
            .ok_or_else(unanchorable)?;
        let person = self.persons.get(&cap.subject).ok_or_else(unanchorable)?;
        if binding.membership_id != relation.membership
            || membership.subject != cap.subject
            || membership.membership_epoch != relation.membership_epoch
            || person.person_epoch != cap.person_epoch
            || !class_admits(cap.class, binding, membership, person)
            || !self.sign_in_route_admits(
                binding,
                &relation.application,
                relation.sign_in_route.as_ref(),
            )
        {
            return Err(unanchorable());
        }
        let mut anchor = SubjectSessionAnchor {
            subject: cap.subject.clone(),
            application: relation.application.clone(),
            membership: relation.membership.clone(),
            binding: Some(binding_id),
            person_epoch: cap.person_epoch,
            membership_epoch: relation.membership_epoch,
            binding_epoch: binding.binding_epoch,
            class: cap.class,
            authenticated_at: cap.authenticated_at,
            step_up: cap.step_up.recorded(),
            recovery_code: false,
            sign_in_route: relation.sign_in_route.clone(),
            tag: String::new(),
        };
        anchor.tag = hex::encode(ring::hmac::sign(
            &self.anchor_key(),
            &anchor.signing_message(),
        ));
        Ok(anchor)
    }

    /// Re-derive the session's capability at use. Refuses (`session-stale`) when the tag does
    /// not verify, or the binding, membership or person no longer matches the anchor exactly
    /// or no longer admits the session class. The caller revokes the session on refusal.
    pub fn capability_from_anchor(
        &self,
        anchor: &SubjectSessionAnchor,
    ) -> Result<SubjectCapability, IdentityError> {
        let stale = || refused("session-stale");
        let tag = hex::decode(&anchor.tag).map_err(|_| stale())?;
        ring::hmac::verify(&self.anchor_key(), &anchor.signing_message(), &tag)
            .map_err(|_| stale())?;
        if anchor.recovery_code {
            return self.recovery_capability_from_anchor(anchor);
        }
        let binding = anchor
            .binding
            .as_ref()
            .and_then(|binding| self.bindings.get(binding))
            .ok_or_else(stale)?;
        let membership = self.memberships.get(&anchor.membership).ok_or_else(stale)?;
        let person = self.persons.get(&anchor.subject).ok_or_else(stale)?;
        if !class_admits(anchor.class, binding, membership, person)
            || binding.membership_id != anchor.membership
            || binding.binding_epoch != anchor.binding_epoch
            || membership.subject != anchor.subject
            || membership.application != anchor.application
            || membership.membership_epoch != anchor.membership_epoch
            || person.person_epoch != anchor.person_epoch
            || !self.sign_in_route_admits(
                binding,
                &anchor.application,
                anchor.sign_in_route.as_ref(),
            )
        {
            return Err(stale());
        }
        Ok(SubjectCapability {
            role: RoleCapability::subject_controller(ActorRef::new(format!(
                "subject-session-{}",
                &anchor.tag[..32]
            ))?),
            subject: anchor.subject.clone(),
            person_epoch: anchor.person_epoch,
            relation: Some(SubjectRelation {
                application: anchor.application.clone(),
                membership: anchor.membership.clone(),
                binding: anchor.binding.clone(),
                sign_in_route: anchor.sign_in_route.clone(),
                membership_epoch: anchor.membership_epoch,
            }),
            class: anchor.class,
            authenticated_at: anchor.authenticated_at,
            // A session refresh never carries a step-up: only
            // [`Self::stepped_up_capability_from_anchor`] does, checked fresh at use.
            step_up: StepUpProof::None,
            origin: SubjectOrigin::ProviderLogin,
        })
    }

    /// Re-derive the session's capability carrying its recorded step-up for `action`, which
    /// must be for exactly that action and no older than [`STEP_UP_MAX_AGE_SECONDS`] at
    /// `now`, and still count ([`Self::step_up_counts`]). Otherwise `subject-step-up-required`.
    pub fn stepped_up_capability_from_anchor(
        &self,
        anchor: &SubjectSessionAnchor,
        action: StepUpAction,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        let mut cap = self.capability_from_anchor(anchor)?;
        let step_up = anchor
            .step_up
            .filter(|step_up| {
                step_up.action == action
                    && self.step_up_counts(&cap, *step_up, now)
                    // One that names another account confirms nothing for this one. A link and an
                    // unlink name the account they are about, which is checked with them.
                    && (matches!(action, StepUpAction::LinkAccount | StepUpAction::UnlinkAccount)
                        || step_up.account.is_none()
                        || step_up.account == membership_ordinal(&anchor.membership))
            })
            .ok_or_else(|| step_up_required(action))?;
        cap.step_up = StepUpProof::Fresh(step_up);
        Ok(cap)
    }

    /// Whether the session's recorded step-up still confirms its action at `now`. One made with
    /// a passkey ends with that passkey. Where a passkey confirms the account's actions, a
    /// provider sign-in only cancels a passkey removal.
    pub fn step_up_counts(&self, cap: &SubjectCapability, step_up: StepUp, now: u64) -> bool {
        step_up_fresh(step_up, step_up.action, now)
            && (!self.awaits_replacement(cap) || self.is_ratahq_core_session(cap))
            && match step_up.passkey {
                Some(ordinal) => self.live_passkey(&cap.subject, ordinal, now).is_ok(),
                None => {
                    step_up.action == StepUpAction::CancelPasskeyRemoval
                        || !self.confirms_with_passkey(cap, now)
                }
            }
    }

    /// Complete a step-up for `action` with a fresh `purpose=step-up` login (plan §4).
    ///
    /// The login must verify against a current route of the capability's own application,
    /// carry `auth_time`, have authenticated no earlier than `started_at` (the step-up
    /// transaction's start, less clock skew) and no more than [`STEP_UP_MAX_AGE_SECONDS`]
    /// before `now`, and resolve to the capability's own membership: through an active
    /// binding for an ordinary session, or through the binding a departure's leave revoked.
    /// A departure session steps up only for `Leave` (its close); a rights-recovery session
    /// never steps up. Consumes the capability and the login.
    pub fn step_up(
        &self,
        cap: SubjectCapability,
        verified: VerifiedProviderLogin,
        action: StepUpAction,
        started_at: u64,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        let refuse = || refused("step-up-refused");
        match (cap.class, action) {
            (SubjectSessionClass::Ordinary, _)
            | (SubjectSessionClass::Departure, StepUpAction::Leave) => {}
            _ => return Err(refuse()),
        }
        self.require_current_login(&verified, now)?;
        let relation = cap.relation.as_ref().ok_or_else(refuse)?;
        if verified.application != relation.application {
            return Err(refuse());
        }
        let authenticated_at = verified.authenticated_at;
        if !verified.auth_time_present
            || authenticated_at.saturating_add(CLOCK_SKEW_SECONDS) < started_at
            || !step_up_fresh(
                StepUp {
                    action,
                    authenticated_at,
                    passkey: None,
                    account: None,
                },
                action,
                now,
            )
        {
            return Err(step_up_required(action));
        }
        let used = verified.sign_in_route.clone();
        let principal = AuthenticatedPrincipal::from_provider_login(
            verified.principal,
            verified.application,
            authenticated_at,
            verified.sign_in_route,
        );
        // A RataHQ-level session is re-proved only at that level.
        let core_session = relation
            .sign_in_route
            .as_ref()
            .is_some_and(|session| session.scope.is_ratahq_core());
        if self.awaits_replacement(&cap) && !self.is_ratahq_core_session(&cap) {
            return Err(refuse());
        }
        if core_session && !used.scope.is_ratahq_core() {
            return Err(refuse());
        }
        let key = principal.key().canonical();
        let resolves = match cap.class {
            SubjectSessionClass::Ordinary => self
                .key_reservations
                .get(&key)
                .and_then(|binding_id| self.bindings.get(binding_id))
                .is_some_and(|binding| {
                    binding.state == BindingState::Active
                        && binding.membership_id == relation.membership
                        && self.sign_in_route_admits(binding, &relation.application, Some(&used))
                }),
            // A departure re-proves exactly the account its session was issued for (the
            // binding the leave revoked), never any binding the membership ever had.
            _ => relation
                .binding
                .as_ref()
                .and_then(|binding_id| self.bindings.get(binding_id))
                .is_some_and(|binding| {
                    binding.membership_id == relation.membership
                        && binding.key.canonical() == key
                        && self.sign_in_route_admits(binding, &relation.application, Some(&used))
                }),
        };
        if !resolves {
            return Err(refuse());
        }
        Ok(SubjectCapability {
            step_up: StepUpProof::Fresh(StepUp {
                action,
                authenticated_at,
                passkey: None,
                account: None,
            }),
            authenticated_at,
            ..cap
        })
    }

    /// The memberships the capability's own person holds, in every application and state,
    /// for that person's self-view (plan, "Self-view"). Requires a capability of exactly this
    /// person at the current person epoch; nothing about any other person is reachable.
    pub fn subject_memberships(
        &self,
        cap: &SubjectCapability,
    ) -> Result<Vec<&MembershipRecord>, IdentityError> {
        self.require_subject(cap, "self-view", &cap.subject)?;
        let mut held: Vec<&MembershipRecord> = self.memberships_of(&cap.subject).collect();
        held.sort_by(|left, right| {
            (left.application.as_str(), left.membership_id.as_str())
                .cmp(&(right.application.as_str(), right.membership_id.as_str()))
        });
        Ok(held)
    }

    /// The active provider-login bindings of the capability's own membership: the sign-in
    /// methods the person may unlink. Application-account bindings are the application's own
    /// account mapping and are not listed.
    pub fn subject_bindings(
        &self,
        cap: &SubjectCapability,
    ) -> Result<Vec<&BindingRecord>, IdentityError> {
        let relation = cap
            .relation
            .as_ref()
            .ok_or(IdentityError::SubjectMismatch {
                action: "list-bindings",
                reason: "the capability names no membership",
            })?;
        self.require_subject(cap, "list-bindings", &cap.subject)?;
        self.require_relation(cap, "list-bindings", &relation.membership, cap.class)?;
        Ok(self
            .indexes
            .bindings_of(&relation.membership)
            .filter_map(|binding| self.bindings.get(binding))
            .filter(|binding| {
                binding.state == BindingState::Active
                    && matches!(binding.key, BindingKey::ExternalPrincipal(_))
            })
            .collect())
    }

    /// Whether the principal of a verified login already holds a binding reservation
    /// anywhere. Only the holder of a fresh verified login of that exact principal can ask, so
    /// it reveals nothing about any account the asker does not control; the answer names no
    /// person, membership or application.
    pub fn provider_principal_bound(&self, verified: &VerifiedProviderLogin) -> bool {
        self.key_reservations
            .contains_key(&BindingKey::ExternalPrincipal(verified.principal.clone()).canonical())
    }

    /// The capability carries a fresh step-up for `action` (plan §4).
    pub(crate) fn require_step_up(
        &self,
        cap: &SubjectCapability,
        action: StepUpAction,
    ) -> Result<(), IdentityError> {
        if cap.step_up.permits(action) {
            Ok(())
        } else {
            Err(step_up_required(action))
        }
    }

    /// Degrade the ordinary capability that just left its membership into the departure
    /// class, which permits only [`Self::close_departure`] for that membership. Consumes the
    /// ordinary capability.
    pub fn departure_capability(
        &self,
        cap: SubjectCapability,
    ) -> Result<SubjectCapability, IdentityError> {
        let refuse = || refused("no departure is pending for this capability");
        let relation = cap.relation.as_ref().ok_or_else(refuse)?;
        if cap.class != SubjectSessionClass::Ordinary {
            return Err(refuse());
        }
        let membership = self
            .memberships
            .get(&relation.membership)
            .ok_or_else(refuse)?;
        let person = self.persons.get(&cap.subject).ok_or_else(refuse)?;
        if membership.state != MembershipState::Leaving
            || membership.subject != cap.subject
            || person.person_epoch != cap.person_epoch
        {
            return Err(refuse());
        }
        Ok(SubjectCapability {
            relation: Some(SubjectRelation {
                application: relation.application.clone(),
                membership: relation.membership.clone(),
                // The binding the leave revoked: a departure session names the account that
                // left, and a departure step-up re-proves that same account.
                binding: relation.binding.clone(),
                sign_in_route: relation.sign_in_route.clone(),
                membership_epoch: membership.membership_epoch,
            }),
            class: SubjectSessionClass::Departure,
            role: cap.role,
            subject: cap.subject,
            person_epoch: cap.person_epoch,
            authenticated_at: cap.authenticated_at,
            // The leave consumed its step-up: closing needs a new one (single use).
            step_up: match cap.step_up {
                #[cfg(any(test, feature = "test-support"))]
                StepUpProof::TestSupport => StepUpProof::TestSupport,
                _ => StepUpProof::None,
            },
            origin: cap.origin,
        })
    }

    /// The capability names exactly this subject at the person's current epoch.
    pub(crate) fn require_subject(
        &self,
        cap: &SubjectCapability,
        action: &'static str,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        if &cap.subject != subject {
            return Err(IdentityError::SubjectMismatch {
                action,
                reason: "the capability names a different person",
            });
        }
        let current = self
            .persons
            .get(subject)
            .map(PersonRecord::person_epoch)
            .ok_or(IdentityError::SubjectMismatch {
                action,
                reason: "the capability names a different person",
            })?;
        if current != cap.person_epoch {
            return Err(IdentityError::SubjectMismatch {
                action,
                reason: "the person epoch moved since the capability was minted",
            });
        }
        Ok(())
    }

    /// The capability was minted through exactly this membership, in `class`, at the
    /// membership's current epoch.
    pub(crate) fn require_relation(
        &self,
        cap: &SubjectCapability,
        action: &'static str,
        membership_id: &MembershipId,
        class: SubjectSessionClass,
    ) -> Result<(), IdentityError> {
        if cap.class != class {
            return Err(IdentityError::SubjectMismatch {
                action,
                reason: "the capability's session class does not permit this action",
            });
        }
        let relation = cap
            .relation
            .as_ref()
            .ok_or(IdentityError::SubjectMismatch {
                action,
                reason: "the capability names no membership",
            })?;
        if &relation.membership != membership_id {
            return Err(IdentityError::SubjectMismatch {
                action,
                reason: "the capability names a different membership",
            });
        }
        let current = self
            .memberships
            .get(membership_id)
            .map(|membership| membership.membership_epoch)
            .ok_or(IdentityError::SubjectMismatch {
                action,
                reason: "the capability names a different membership",
            })?;
        if current != relation.membership_epoch {
            return Err(IdentityError::SubjectMismatch {
                action,
                reason: "the membership epoch moved since the capability was minted",
            });
        }
        Ok(())
    }

    /// Test support: somebody whom a split restored proves the sign-in of `login` to their account
    /// there again. Answers which account that is.
    #[cfg(any(test, feature = "test-support"))]
    pub fn test_signs_in_again(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        login: VerifiedProviderLogin,
    ) -> Result<MembershipId, IdentityError> {
        self.preflighted(|register| {
            register.transact(|working| {
                working.person_mut(subject)?.control = ControlState::Controlled;
                let own = working
                    .pair_reserving_membership(subject, &login.application)
                    .map(|own| own.membership_id.clone())
                    .ok_or_else(|| IdentityError::UnknownSubject {
                        subject: subject.to_string(),
                    })?;
                let key = BindingKey::ExternalPrincipal(login.principal);
                let before = working
                    .indexes
                    .bindings_with_key(&key.canonical())
                    .max()
                    .and_then(|id| working.bindings.get(id))
                    .cloned()
                    .ok_or_else(|| IdentityError::UnknownSubject {
                        subject: subject.to_string(),
                    })?;
                working.attach_binding(
                    cap,
                    &own,
                    before.key,
                    before.sign_in_route,
                    before.proof_class,
                    before.cause,
                    BindingState::Active,
                )?;
                Ok(own)
            })
        })
    }

    /// TEST SUPPORT ONLY — forges a subject capability with no login.
    ///
    /// Compiled only for this crate's tests or with the `test-support` feature, which other
    /// workspace crates enable solely in `[dev-dependencies]`. It resolves the relation and
    /// epochs from current state exactly like the real mint, so subject-mismatch and stale
    /// epoch checks still apply to what it returns.
    #[cfg(any(test, feature = "test-support"))]
    pub fn test_subject_capability(
        &self,
        subject: &SubjectId,
        application: Option<&ApplicationId>,
        class: SubjectSessionClass,
    ) -> Result<SubjectCapability, IdentityError> {
        let person = self
            .persons
            .get(subject)
            .ok_or_else(|| IdentityError::UnknownSubject {
                subject: subject.to_string(),
            })?;
        let relation = match application {
            None => None,
            Some(application) => {
                let membership_id = self
                    .pair_reservations
                    .get(&pair_key(subject, application))
                    .ok_or_else(|| IdentityError::UnknownMembership {
                        membership: pair_key(subject, application),
                    })?;
                let membership = self.memberships.get(membership_id).ok_or_else(|| {
                    IdentityError::UnknownMembership {
                        membership: membership_id.to_string(),
                    }
                })?;
                let binding = self
                    .indexes
                    .bindings_of(membership_id)
                    .find(|binding| {
                        self.bindings
                            .get(*binding)
                            .is_some_and(|binding| binding.state == BindingState::Active)
                    })
                    .cloned();
                Some(SubjectRelation {
                    application: application.clone(),
                    membership: membership_id.clone(),
                    sign_in_route: binding
                        .as_ref()
                        .and_then(|binding| self.bindings.get(binding))
                        .and_then(|binding| binding.sign_in_route.clone()),
                    binding,
                    membership_epoch: membership.membership_epoch,
                })
            }
        };
        let digest = Sha256::digest(subject.as_str().as_bytes());
        Ok(SubjectCapability {
            role: RoleCapability::subject_controller(ActorRef::new(format!(
                "subject-test-{}",
                &hex::encode(digest)[..32]
            ))?),
            subject: subject.clone(),
            person_epoch: person.person_epoch,
            relation,
            class,
            authenticated_at: 0,
            step_up: StepUpProof::TestSupport,
            origin: SubjectOrigin::TestSupport,
        })
    }
}

/// A recorded step-up is fresh for `action` at `now`: the same action, not dated after `now`
/// (plus skew), and no older than [`STEP_UP_MAX_AGE_SECONDS`].
fn step_up_fresh(step_up: StepUp, action: StepUpAction, now: u64) -> bool {
    step_up.action == action
        && step_up.authenticated_at <= now.saturating_add(CLOCK_SKEW_SECONDS)
        && now.saturating_sub(step_up.authenticated_at) <= STEP_UP_MAX_AGE_SECONDS
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use crate::register::test_support::*;

    #[test]
    fn a_verified_login_creates_and_resolves_only_its_own_subject() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let cap = alice_cap(&register);
        assert_eq!(cap.subject(), &subject("alice"));
        assert_eq!(cap.membership(), Some(&membership));
        assert_eq!(cap.authenticated_at(), tokens::NOW - 10);
        // The ceremony was journalled as the subject's own login, never as an operator.
        let created = register
            .events()
            .iter()
            .find(|event| matches!(event.kind, IdentityEventKind::PersonCreated))
            .unwrap();
        assert_eq!(created.actor.role, IdentityActorRole::SubjectController);
        assert!(
            created
                .actor
                .actor_ref
                .as_str()
                .starts_with("subject-login-")
                && !created.actor.actor_ref.as_str().contains("alice")
        );
        // A login of another provider subject resolves no session at all.
        let stranger = fresh_login(&register, APP_A, "sub-stranger");
        assert!(matches!(
            register
                .login_session_capability(stranger, tokens::NOW)
                .unwrap_err(),
            IdentityError::SubjectCapabilityRefused { .. }
        ));
    }

    #[test]
    fn a_subject_capability_refuses_every_subject_command_on_another_person() {
        let mut register = register();
        login_settled_alice(&mut register);
        let bob_membership = settled_person(&mut register, "bob", APP_A, "user-bob");
        let bob_binding = register
            .bindings
            .sorted_iter()
            .map(|(_, binding)| binding)
            .find(|binding| binding.membership_id == bob_membership)
            .unwrap()
            .binding_id
            .clone();
        let cap = alice_cap(&register);
        let before = register.register.clone();
        let link_principal = account_login(
            &register,
            APP_A,
            "user-x",
            ProofClass::ApplicationCredential,
        );
        let refusals = [
            register
                .leave_application(&cap, &subject("bob"), &application(APP_A))
                .map(|_| ()),
            register.close_departure(&cap, &bob_membership),
            register
                .link_binding(&cap, &subject("bob"), &application(APP_A), &link_principal)
                .map(|_| ()),
            register.unlink_binding(&cap, &bob_binding),
            register.begin_recovery(&cap, &subject("bob"), RECOVERY_BEGUN_AT),
        ];
        for refusal in refusals {
            assert!(
                matches!(refusal, Err(IdentityError::SubjectMismatch { .. })),
                "{refusal:?}"
            );
        }
        assert_whole_state_eq(&before, &register);
    }

    #[test]
    fn a_subject_capability_is_refused_once_its_epochs_move() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let stale = alice_cap(&register);
        register
            .transition_membership(
                &policy(),
                &membership,
                MembershipTransition::Restrict,
                "policy",
            )
            .unwrap();
        assert!(matches!(
            register
                .leave_application(&stale, &subject("alice"), &application(APP_A))
                .unwrap_err(),
            IdentityError::SubjectMismatch {
                reason: "the membership epoch moved since the capability was minted",
                ..
            }
        ));
        // A fresh login after the change still works: restricted admits an ordinary session.
        let fresh = alice_stepped_up(&register, crate::subject::StepUpAction::Leave);
        register
            .leave_application(&fresh, &subject("alice"), &application(APP_A))
            .unwrap();
    }

    #[test]
    fn only_a_verified_login_mints_a_subject_capability_and_never_a_privileged_class() {
        // The mint takes a consumed `VerifiedProviderLogin`, so an application-local account
        // principal cannot even be presented: that refusal is enforced by the type.
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        // The class is the register's decision from state, never the caller's: an active
        // membership earns exactly the ordinary class from a provider login.
        let cap = register
            .login_session_capability(fresh_login(&register, APP_A, "sub-alice"), tokens::NOW)
            .unwrap();
        assert_eq!(cap.class(), SubjectSessionClass::Ordinary);
        assert_eq!(cap.origin, crate::subject::SubjectOrigin::ProviderLogin);
        // A compromised person's quarantined binding resolves no session at all.
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        assert!(
            register
                .login_session_capability(fresh_login(&register, APP_A, "sub-alice"), tokens::NOW)
                .is_err()
        );
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Suspended
        );
    }

    #[test]
    fn a_verified_login_goes_stale_with_its_route_and_with_age() {
        let mut register = register();
        login_settled_alice(&mut register);
        let route = ProviderRouteId::new("primary").unwrap();
        let mint =
            |register: &IdentityRegister, login, now| register.login_session_capability(login, now);
        // Age: usable up to MAX_LOGIN_AGE_SECONDS after verification, never after, and never
        // from a verification clock ahead of the mint clock.
        let max = crate::provider_verify::MAX_LOGIN_AGE_SECONDS;
        assert!(
            mint(
                &register,
                fresh_login(&register, APP_A, "sub-alice"),
                tokens::NOW + max
            )
            .is_ok()
        );
        for now in [
            tokens::NOW + max + 1,
            tokens::NOW - crate::provider_verify::CLOCK_SKEW_SECONDS - 1,
        ] {
            assert_eq!(
                mint(&register, fresh_login(&register, APP_A, "sub-alice"), now).unwrap_err(),
                IdentityError::ProviderLoginRefused {
                    reason: "login-stale"
                }
            );
            assert!(
                register
                    .authenticate_provider_login(fresh_login(&register, APP_A, "sub-alice"), now)
                    .is_err()
            );
        }
        // Rotation after verification invalidates the login at mint.
        let before_rotation = fresh_login(&register, APP_A, "sub-alice");
        register
            .rotate_provider_route_keys(
                &registry(),
                &tenant_one(),
                &application(APP_A),
                &route,
                vec![tokens::ed_pinned("ed-1", 7), tokens::ed_pinned("ed-2", 9)],
                tokens::NOW,
            )
            .unwrap();
        assert_eq!(
            mint(&register, before_rotation, tokens::NOW).unwrap_err(),
            IdentityError::ProviderLoginRefused {
                reason: "route-changed"
            }
        );
        // Withdrawal after verification invalidates it too.
        let before_withdrawal = fresh_login(&register, APP_A, "sub-alice");
        register
            .withdraw_provider_route(&registry(), &tenant_one(), &application(APP_A), &route)
            .unwrap();
        assert_eq!(
            mint(&register, before_withdrawal, tokens::NOW).unwrap_err(),
            IdentityError::ProviderLoginRefused {
                reason: "route-changed"
            }
        );
    }

    #[test]
    fn no_capability_binds_a_principal_into_another_applications_membership() {
        // A session minted through application A's verified login, stepped up for the very
        // action, must not act on the same person's application-B membership: every subject
        // command that names a relation refuses B's as another membership.
        let mut register = register();
        login_settled_alice(&mut register);
        with_route(&mut register, APP_B);
        let membership_b = register
            .join_application(
                &provisioner(),
                &subject("alice"),
                &application(APP_B),
                CreationRoute::DirectSignup,
            )
            .unwrap();
        register
            .issue_invitation(&provisioner(), &membership_b, &secret(4), tokens::NOW)
            .unwrap();
        let binding_b = register
            .redeem_with(&secret(4).expose_once(), APP_B, "sub-alice-b", tokens::NOW)
            .unwrap()
            .binding;
        let before = register.register.clone();
        let another_membership = |error: IdentityError| {
            assert!(
                matches!(
                    error,
                    IdentityError::SubjectMismatch {
                        reason: "the capability names a different membership",
                        ..
                    }
                ),
                "{error:?}"
            );
        };
        let link_via_a = alice_stepped_up(&register, StepUpAction::Link);
        let foreign = fresh_login(&register, APP_B, "sub-mallory");
        another_membership(
            register
                .link_binding_from_login(&link_via_a, &subject("alice"), foreign, tokens::NOW)
                .unwrap_err(),
        );
        let account_b = account_login(
            &register,
            APP_B,
            "user-mallory",
            ProofClass::ApplicationCredential,
        );
        another_membership(
            register
                .link_binding(
                    &link_via_a,
                    &subject("alice"),
                    &application(APP_B),
                    &account_b,
                )
                .unwrap_err(),
        );
        let unlink_via_a = alice_stepped_up(&register, StepUpAction::Unlink);
        another_membership(
            register
                .unlink_binding(&unlink_via_a, &binding_b)
                .unwrap_err(),
        );
        let leave_via_a = alice_stepped_up(&register, StepUpAction::Leave);
        another_membership(
            register
                .leave_application(&leave_via_a, &subject("alice"), &application(APP_B))
                .unwrap_err(),
        );
        // Nor does any create-or-bind entry attach a principal to an existing person: the
        // ceremony has no such branch, through a verified login or operator provisioning.
        let foreign = fresh_login(&register, APP_B, "sub-mallory");
        assert!(matches!(
            register
                .create_or_bind_from_login(
                    foreign,
                    tokens::NOW,
                    CreationRoute::Oauth,
                    CeremonyBranch::CreateProvisionalPerson {
                        subject: subject("alice"),
                        participation_epoch: epoch("epoch-alice-b"),
                    },
                )
                .unwrap_err(),
            IdentityError::SubjectAlreadyExists { .. }
        ));
        assert!(matches!(
            register
                .register
                .create_or_bind(
                    &provisioner(),
                    CreateOrBindRequest {
                        authenticated: account_b,
                        application: application(APP_B),
                        route: CreationRoute::DirectSignup,
                        branch: CeremonyBranch::CreateProvisionalPerson {
                            subject: subject("alice"),
                            participation_epoch: epoch("epoch-alice-b"),
                        },
                    },
                )
                .unwrap_err(),
            IdentityError::SubjectAlreadyExists { .. }
        ));
        assert_whole_state_eq(&before, &register);
        assert!(
            register
                .login_session_capability(fresh_login(&register, APP_B, "sub-mallory"), tokens::NOW)
                .is_err()
        );
        // The same capabilities act on A's membership: what refused above was the relation.
        let own = fresh_login(&register, APP_A, "sub-alice-extra");
        register
            .link_binding_from_login(&link_via_a, &subject("alice"), own, tokens::NOW)
            .unwrap();
        register
            .leave_application(&leave_via_a, &subject("alice"), &application(APP_A))
            .unwrap();
        assert_eq!(
            register.membership(&membership_b).unwrap().state,
            MembershipState::Active
        );
    }

    #[test]
    fn only_the_departing_subject_closes_its_departure() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let cap = alice_stepped_up(&register, crate::subject::StepUpAction::Leave);
        register
            .leave_application(&cap, &subject("alice"), &application(APP_A))
            .unwrap();
        // The ordinary capability cannot close; it must first degrade to the departure class.
        assert!(matches!(
            register.close_departure(&cap, &membership).unwrap_err(),
            IdentityError::SubjectMismatch { .. }
        ));
        let departure = register.departure_capability(cap).unwrap();
        assert_eq!(departure.class(), SubjectSessionClass::Departure);
        // The leave consumed its step-up; the departure steps up again to close.
        let departure = step_up_departure(&register, departure);
        register.close_departure(&departure, &membership).unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Terminated
        );
    }

    #[test]
    fn login_entries_refuse_a_stale_withdrawn_or_rotated_login() {
        // Review finding: a login-derived principal must not outlive its route or age at
        // either create-or-bind or link. Both now consume a verified login and recheck it.
        let mut register = register();
        login_settled_alice(&mut register);
        let route = ProviderRouteId::new("primary").unwrap();
        let create = |register: &mut RegisterHarness, login, now| {
            register.create_or_bind_from_login(
                login,
                now,
                CreationRoute::Oauth,
                CeremonyBranch::CreateProvisionalPerson {
                    subject: subject("carol"),
                    participation_epoch: epoch("epoch-carol"),
                },
            )
        };
        let link = |register: &mut RegisterHarness, login, now| {
            let cap = alice_stepped_up(register, crate::subject::StepUpAction::Link);
            register.link_binding_from_login(&cap, &subject("alice"), login, now)
        };
        let stale_now = tokens::NOW + crate::provider_verify::MAX_LOGIN_AGE_SECONDS + 1;
        let stale = || IdentityError::ProviderLoginRefused {
            reason: "login-stale",
        };
        let before = register.register.clone();
        let login = fresh_login(&register, APP_A, "sub-carol");
        assert_eq!(
            create(&mut register, login, stale_now).unwrap_err(),
            stale()
        );
        let login = fresh_login(&register, APP_A, "sub-second");
        assert_eq!(link(&mut register, login, stale_now).unwrap_err(), stale());
        assert_whole_state_eq(&before, &register);
        // A login-derived principal cannot reach the account-principal link entry at all.
        let principal = verified_login(&register, APP_A, "sub-second");
        let cap = alice_cap(&register);
        assert!(matches!(
            register
                .link_binding(&cap, &subject("alice"), &application(APP_A), &principal)
                .unwrap_err(),
            IdentityError::SubjectMismatch { .. }
        ));
        // Rotation after verification refuses both entries.
        let create_login = fresh_login(&register, APP_A, "sub-carol");
        let link_login = fresh_login(&register, APP_A, "sub-second");
        register
            .rotate_provider_route_keys(
                &registry(),
                &tenant_one(),
                &application(APP_A),
                &route,
                vec![tokens::ed_pinned("ed-1", 7), tokens::ed_pinned("ed-2", 9)],
                tokens::NOW,
            )
            .unwrap();
        let changed = || IdentityError::ProviderLoginRefused {
            reason: "route-changed",
        };
        assert_eq!(
            create(&mut register, create_login, tokens::NOW).unwrap_err(),
            changed()
        );
        assert_eq!(
            link(&mut register, link_login, tokens::NOW).unwrap_err(),
            changed()
        );
        // A current login still links, then withdrawal refuses both entries.
        let current = fresh_login(&register, APP_A, "sub-second");
        link(&mut register, current, tokens::NOW).unwrap();
        let create_login = fresh_login(&register, APP_A, "sub-carol");
        let link_login = fresh_login(&register, APP_A, "sub-third");
        register
            .withdraw_provider_route(&registry(), &tenant_one(), &application(APP_A), &route)
            .unwrap();
        assert_eq!(
            create(&mut register, create_login, tokens::NOW).unwrap_err(),
            changed()
        );
        // A login capability can no longer be minted through the withdrawn route, so the
        // link check presents a test-support capability for alice's own membership.
        let cap = SubjectActs::cap_for(
            &register.register,
            &subject("alice"),
            Some(&application(APP_A)),
            SubjectSessionClass::Ordinary,
        );
        assert!(matches!(
            register
                .link_binding_from_login(&cap, &subject("alice"), link_login, tokens::NOW)
                .unwrap_err(),
            IdentityError::ProviderLoginRefused {
                reason: "route-changed"
            }
        ));
        assert!(register.person(&subject("carol")).is_none());
    }

    #[test]
    fn a_session_anchor_rederives_its_capability_until_anything_it_binds_moves() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let anchor = register.session_anchor(&alice_cap(&register)).unwrap();
        let round_trip: SubjectSessionAnchor =
            serde_json::from_value(serde_json::to_value(&anchor).unwrap()).unwrap();
        let cap = register.capability_from_anchor(&round_trip).unwrap();
        assert_eq!(cap.subject(), &subject("alice"));
        assert_eq!(cap.membership(), Some(&membership));
        // Tampering with any field, or the tag, refuses.
        let stale = IdentityError::SubjectCapabilityRefused {
            reason: "session-stale",
        };
        let mut forged = anchor.clone();
        forged.subject = subject("bob");
        assert_eq!(register.capability_from_anchor(&forged).unwrap_err(), stale);
        let mut forged = anchor.clone();
        forged.person_epoch += 1;
        assert_eq!(register.capability_from_anchor(&forged).unwrap_err(), stale);
        let mut forged = anchor.clone();
        forged.tag = "00".repeat(32);
        assert_eq!(register.capability_from_anchor(&forged).unwrap_err(), stale);
        // A membership epoch change revokes the session's authority.
        register
            .transition_membership(
                &policy(),
                &membership,
                MembershipTransition::Restrict,
                "policy",
            )
            .unwrap();
        assert_eq!(register.capability_from_anchor(&anchor).unwrap_err(), stale);
    }

    #[test]
    fn a_session_anchor_is_refused_after_compromise_or_unlink() {
        let mut register = register();
        login_settled_alice(&mut register);
        let anchor = register.session_anchor(&alice_cap(&register)).unwrap();
        let mut compromised = register.register.clone();
        compromised
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        assert!(compromised.capability_from_anchor(&anchor).is_err());
        let binding = anchor.binding.clone().unwrap();
        register.unlink_as(&binding).unwrap();
        assert!(register.capability_from_anchor(&anchor).is_err());
        // A test-support capability without a binding cannot anchor a session.
        let unbound = register.cap_for(&subject("alice"), None, SubjectSessionClass::Ordinary);
        assert!(register.session_anchor(&unbound).is_err());
    }

    #[test]
    fn every_subject_action_needs_a_fresh_step_up_for_exactly_that_action() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let binding = alice_binding(&register, &membership);
        let before = register.register.clone();
        let plain = alice_cap(&register);
        assert!(!plain.stepped_up_for(StepUpAction::Leave));
        assert_eq!(
            register
                .leave_application(&plain, &subject("alice"), &application(APP_A))
                .unwrap_err(),
            step_up_required("leave")
        );
        let second = fresh_login(&register, APP_A, "sub-alice-second");
        assert_eq!(
            register
                .link_binding_from_login(&plain, &subject("alice"), second, tokens::NOW)
                .unwrap_err(),
            step_up_required("link")
        );
        assert_eq!(
            register.unlink_binding(&plain, &binding).unwrap_err(),
            step_up_required("unlink")
        );
        // A step-up for one action never satisfies another.
        let for_link = alice_stepped_up(&register, StepUpAction::Link);
        assert_eq!(
            register
                .leave_application(&for_link, &subject("alice"), &application(APP_A))
                .unwrap_err(),
            step_up_required("leave")
        );
        assert_eq!(
            register.unlink_binding(&for_link, &binding).unwrap_err(),
            step_up_required("unlink")
        );
        let for_unlink = alice_stepped_up(&register, StepUpAction::Unlink);
        let second = fresh_login(&register, APP_A, "sub-alice-second");
        assert_eq!(
            register
                .link_binding_from_login(&for_unlink, &subject("alice"), second, tokens::NOW)
                .unwrap_err(),
            step_up_required("link")
        );
        assert_whole_state_eq(&before, &register);
        // The leave step-up leaves and, carried into the departure class, closes.
        let for_leave = alice_stepped_up(&register, StepUpAction::Leave);
        register
            .leave_application(&for_leave, &subject("alice"), &application(APP_A))
            .unwrap();
        // Single use: the leave consumed its step-up, so the departure must step up again.
        let departure = register.departure_capability(for_leave).unwrap();
        assert!(!departure.stepped_up_for(StepUpAction::Leave));
        assert_eq!(
            register
                .close_departure(&departure, &membership)
                .unwrap_err(),
            step_up_required("leave")
        );
        let mut departure = step_up_departure(&register, departure);
        let fresh = departure.step_up;
        departure.step_up = StepUpProof::Fresh(StepUp {
            action: StepUpAction::Link,
            authenticated_at: tokens::NOW - 10,
            passkey: None,
            account: None,
        });
        assert_eq!(
            register
                .close_departure(&departure, &membership)
                .unwrap_err(),
            step_up_required("leave")
        );
        departure.step_up = fresh;
        register.close_departure(&departure, &membership).unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Terminated
        );
    }

    #[test]
    fn a_step_up_needs_a_present_fresh_auth_time_after_its_start_from_the_same_account() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        login_settled(&mut register, "bob", "sub-bob");
        let step_up = |register: &IdentityRegister, login, started_at, now| {
            register.step_up(
                alice_cap(register),
                login,
                StepUpAction::Leave,
                started_at,
                now,
            )
        };
        // No auth_time: an iat fallback never proves a step-up.
        let login = login_with(&register, "sub-alice", |claims| {
            claims.as_object_mut().unwrap().remove("auth_time");
        });
        assert_eq!(
            step_up(&register, login, STEP_UP_STARTED, tokens::NOW).unwrap_err(),
            step_up_required("leave")
        );
        // An authentication from before the step-up started (beyond skew): a silent SSO.
        let login = login_with(&register, "sub-alice", |claims| {
            claims["auth_time"] =
                serde_json::json!(STEP_UP_STARTED - crate::provider_verify::CLOCK_SKEW_SECONDS - 1);
        });
        assert_eq!(
            step_up(&register, login, STEP_UP_STARTED, tokens::NOW).unwrap_err(),
            step_up_required("leave")
        );
        // Older than the step-up window at use.
        let login = fresh_login(&register, APP_A, "sub-alice");
        let late = tokens::NOW - 10 + crate::subject::STEP_UP_MAX_AGE_SECONDS + 1;
        assert_eq!(
            step_up(&register, login, STEP_UP_STARTED, late).unwrap_err(),
            step_up_required("leave")
        );
        // Another person's fresh login, an unbound principal, and another application's
        // route never step up alice's session.
        let refused = IdentityError::SubjectCapabilityRefused {
            reason: "step-up-refused",
        };
        for sub in ["sub-bob", "sub-nobody"] {
            let login = fresh_login(&register, APP_A, sub);
            assert_eq!(
                step_up(&register, login, STEP_UP_STARTED, tokens::NOW).unwrap_err(),
                refused
            );
        }
        with_route(&mut register, APP_B);
        let login = fresh_login(&register, APP_B, "sub-alice");
        assert_eq!(
            step_up(&register, login, STEP_UP_STARTED, tokens::NOW).unwrap_err(),
            refused
        );
        // The rights class never steps up; a departure steps up only for its close.
        register
            .transition_membership(
                &mint(required_membership_roles(MembershipTransition::Suspend)[0]),
                &membership,
                MembershipTransition::Suspend,
                "policy",
            )
            .unwrap();
        let rights = register
            .login_session_capability(fresh_login(&register, APP_A, "sub-alice"), tokens::NOW)
            .unwrap();
        assert_eq!(rights.class(), SubjectSessionClass::RightsRecovery);
        let login = fresh_login(&register, APP_A, "sub-alice");
        assert_eq!(
            register
                .step_up(
                    rights,
                    login,
                    StepUpAction::Leave,
                    STEP_UP_STARTED,
                    tokens::NOW
                )
                .unwrap_err(),
            refused
        );
    }

    #[test]
    fn a_session_anchor_carries_a_step_up_only_into_a_fresh_use_for_its_action() {
        let mut register = register();
        login_settled_alice(&mut register);
        let anchor = register
            .session_anchor(&alice_stepped_up(&register, StepUpAction::Leave))
            .unwrap();
        assert_eq!(
            anchor.step_up,
            Some(StepUp {
                action: StepUpAction::Leave,
                authenticated_at: tokens::NOW - 10,
                passkey: None,
                account: None,
            })
        );
        // A plain refresh carries none; a use checked fresh for its action carries it.
        let refreshed = register.capability_from_anchor(&anchor).unwrap();
        assert!(!refreshed.stepped_up_for(StepUpAction::Leave));
        let used = register
            .stepped_up_capability_from_anchor(&anchor, StepUpAction::Leave, tokens::NOW)
            .unwrap();
        assert!(used.stepped_up_for(StepUpAction::Leave));
        assert!(!used.stepped_up_for(StepUpAction::Link));
        assert_eq!(
            register
                .stepped_up_capability_from_anchor(&anchor, StepUpAction::Link, tokens::NOW)
                .unwrap_err(),
            step_up_required("link")
        );
        let late = tokens::NOW - 10 + crate::subject::STEP_UP_MAX_AGE_SECONDS + 1;
        assert_eq!(
            register
                .stepped_up_capability_from_anchor(&anchor, StepUpAction::Leave, late)
                .unwrap_err(),
            step_up_required("leave")
        );
        // The tag covers the step-up: moving it forward forges nothing.
        let mut forged = anchor.clone();
        forged.step_up = Some(StepUp {
            action: StepUpAction::Leave,
            authenticated_at: late,
            passkey: None,
            account: None,
        });
        assert_eq!(
            register.capability_from_anchor(&forged).unwrap_err(),
            IdentityError::SubjectCapabilityRefused {
                reason: "session-stale"
            }
        );
        let plain = register.session_anchor(&alice_cap(&register)).unwrap();
        assert_eq!(plain.step_up, None);
        assert_eq!(
            register
                .stepped_up_capability_from_anchor(&plain, StepUpAction::Leave, tokens::NOW)
                .unwrap_err(),
            step_up_required("leave")
        );
    }

    #[test]
    fn leave_turns_the_session_into_a_departure_that_only_closes() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let ordinary_anchor = register.session_anchor(&alice_cap(&register)).unwrap();
        let cap = alice_stepped_up(&register, StepUpAction::Leave);
        register
            .leave_application(&cap, &subject("alice"), &application(APP_A))
            .unwrap();
        // Leave fences every ordinary session of the membership.
        assert!(register.capability_from_anchor(&ordinary_anchor).is_err());
        let departure = register.departure_capability(cap).unwrap();
        let anchor = register.session_anchor(&departure).unwrap();
        assert_eq!(anchor.class, SubjectSessionClass::Departure);
        let resumed = register.capability_from_anchor(&anchor).unwrap();
        assert_eq!(resumed.class(), SubjectSessionClass::Departure);
        // The departure class cannot leave, link or unlink, even stepped up.
        let binding = anchor.binding.clone().unwrap();
        let second = fresh_login(&register, APP_A, "sub-alice-second");
        let wrong_class = |result: Result<(), IdentityError>| {
            assert!(
                matches!(result, Err(IdentityError::SubjectMismatch { .. })),
                "{result:?}"
            );
        };
        // The leave's step-up was consumed: the departure anchor carries none.
        assert_eq!(anchor.step_up, None);
        assert_eq!(
            register
                .stepped_up_capability_from_anchor(&anchor, StepUpAction::Leave, tokens::NOW)
                .unwrap_err(),
            step_up_required("leave")
        );
        let mut stepped = step_up_departure(&register, resumed);
        wrong_class(
            register
                .leave_application(&stepped, &subject("alice"), &application(APP_A))
                .map(|_| ()),
        );
        stepped.step_up = StepUpProof::Fresh(StepUp {
            action: StepUpAction::Link,
            authenticated_at: tokens::NOW - 10,
            passkey: None,
            account: None,
        });
        wrong_class(
            register
                .link_binding_from_login(&stepped, &subject("alice"), second, tokens::NOW)
                .map(|_| ()),
        );
        wrong_class(register.unlink_binding(&stepped, &binding));
        // A departure session re-proves the account that left for its close, even after the
        // first step-up aged out.
        let later = tokens::NOW + crate::subject::STEP_UP_MAX_AGE_SECONDS;
        assert_eq!(
            register
                .stepped_up_capability_from_anchor(&anchor, StepUpAction::Leave, later)
                .unwrap_err(),
            step_up_required("leave")
        );
        let relogin = register
            .step_up(
                register.capability_from_anchor(&anchor).unwrap(),
                fresh_login(&register, APP_A, "sub-alice"),
                StepUpAction::Leave,
                STEP_UP_STARTED,
                tokens::NOW,
            )
            .unwrap();
        let close_anchor = register.session_anchor(&relogin).unwrap();
        let close = register
            .stepped_up_capability_from_anchor(&close_anchor, StepUpAction::Leave, tokens::NOW)
            .unwrap();
        register.close_departure(&close, &membership).unwrap();
        assert!(register.capability_from_anchor(&close_anchor).is_err());
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Terminated
        );
    }

    #[test]
    fn a_login_earns_a_read_only_rights_session_only_while_a_restriction_blocks_ordinary() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let login = |register: &IdentityRegister| {
            register
                .login_session_capability(fresh_login(register, APP_A, "sub-alice"), tokens::NOW)
        };
        assert_eq!(
            login(&register).unwrap().class(),
            SubjectSessionClass::Ordinary
        );
        register
            .transition_membership(
                &mint(required_membership_roles(MembershipTransition::Suspend)[0]),
                &membership,
                MembershipTransition::Suspend,
                "policy",
            )
            .unwrap();
        let rights = login(&register).unwrap();
        assert_eq!(rights.class(), SubjectSessionClass::RightsRecovery);
        let anchor = register.session_anchor(&rights).unwrap();
        let resumed = register.capability_from_anchor(&anchor).unwrap();
        assert_eq!(resumed.class(), SubjectSessionClass::RightsRecovery);
        assert_eq!(register.subject_memberships(&resumed).unwrap().len(), 1);
        // It reads only: no leave, and a login-origin rights session never begins recovery.
        let before = register.register.clone();
        assert!(matches!(
            register
                .leave_application(&resumed, &subject("alice"), &application(APP_A))
                .unwrap_err(),
            IdentityError::SubjectMismatch { .. }
        ));
        assert_eq!(
            register
                .begin_recovery(&resumed, &subject("alice"), RECOVERY_BEGUN_AT)
                .unwrap_err(),
            IdentityError::SubjectMismatch {
                action: "begin-recovery",
                reason: "only a recovery-code origin may begin recovery",
            }
        );
        assert_whole_state_eq(&before, &register);
        // Recovery-held control (an attempt pending) also reads through the rights class.
        let mut held = register.register.clone();
        held.transition_membership(
            &mint(required_membership_roles(MembershipTransition::Reactivate)[0]),
            &membership,
            MembershipTransition::Reactivate,
            "policy",
        )
        .unwrap();
        held.begin_recovery_as(&subject("alice")).unwrap();
        assert_eq!(
            held.login_session_capability(fresh_login(&held, APP_A, "sub-alice"), tokens::NOW)
                .unwrap()
                .class(),
            SubjectSessionClass::RightsRecovery
        );
        // Compromised control earns no login session of any class, even through a binding of
        // an already-suspended membership that the compromise fence did not quarantine.
        let mut compromised = register.register.clone();
        compromised
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        assert!(
            compromised
                .login_session_capability(
                    fresh_login(&compromised, APP_A, "sub-alice"),
                    tokens::NOW
                )
                .is_err()
        );
        assert!(compromised.capability_from_anchor(&anchor).is_err());
    }

    #[test]
    fn the_self_view_lists_only_the_holders_own_memberships_and_sign_in_bindings() {
        let mut register = register();
        let alice_a = login_settled_alice(&mut register);
        let bob_a = login_settled(&mut register, "bob", "sub-bob");
        let alice_b = register
            .join_application(
                &provisioner(),
                &subject("alice"),
                &application(APP_B),
                CreationRoute::DirectSignup,
            )
            .unwrap();
        settled_person(&mut register, "carol", APP_B, "user-carol");
        let alice = alice_cap(&register);
        let held: Vec<MembershipId> = register
            .subject_memberships(&alice)
            .unwrap()
            .into_iter()
            .map(|membership| membership.membership_id.clone())
            .collect();
        assert_eq!(held, vec![alice_a.clone(), alice_b]);
        let bob = register
            .login_session_capability(fresh_login(&register, APP_A, "sub-bob"), tokens::NOW)
            .unwrap();
        let held: Vec<MembershipId> = register
            .subject_memberships(&bob)
            .unwrap()
            .into_iter()
            .map(|membership| membership.membership_id.clone())
            .collect();
        assert_eq!(held, vec![bob_a.clone()]);
        let bindings = register.subject_bindings(&alice).unwrap();
        assert_eq!(bindings.len(), 1);
        assert!(
            bindings
                .iter()
                .all(|binding| binding.membership_id == alice_a
                    && matches!(binding.key, BindingKey::ExternalPrincipal(_)))
        );
        // A capability from before a person-epoch change lists nothing.
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        assert!(matches!(
            register.subject_memberships(&alice).unwrap_err(),
            IdentityError::SubjectMismatch { .. }
        ));
    }

    #[test]
    fn subject_actions_journal_a_session_digest_never_the_canonical_subject() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let before = register.events().len();
        let anchor = register
            .session_anchor(&alice_stepped_up(&register, StepUpAction::Link))
            .unwrap();
        let link = register
            .stepped_up_capability_from_anchor(&anchor, StepUpAction::Link, tokens::NOW)
            .unwrap();
        let second = fresh_login(&register, APP_A, "sub-alice-second");
        let linked = register
            .link_binding_from_login(&link, &subject("alice"), second, tokens::NOW)
            .unwrap();
        let unlink = alice_stepped_up(&register, StepUpAction::Unlink);
        register.unlink_binding(&unlink, &linked).unwrap();
        let leave = alice_stepped_up(&register, StepUpAction::Leave);
        register
            .leave_application(&leave, &subject("alice"), &application(APP_A))
            .unwrap();
        let departure = register.departure_capability(leave).unwrap();
        let departure = step_up_departure(&register, departure);
        register.close_departure(&departure, &membership).unwrap();
        let actions: Vec<_> = register
            .events()
            .iter()
            .skip(before)
            .filter(|event| event.actor.role == IdentityActorRole::SubjectController)
            .collect();
        assert!(actions.len() >= 4, "{actions:?}");
        for event in actions {
            let actor = event.actor.actor_ref.as_str();
            assert!(
                actor.starts_with("subject-") && !actor.contains("alice"),
                "{actor}"
            );
        }
    }

    #[test]
    fn a_departure_steps_up_only_with_the_account_its_session_was_issued_for() {
        let mut register = register();
        login_settled_alice(&mut register);
        alice_links_second(&mut register);
        let leave = alice_stepped_up(&register, StepUpAction::Leave);
        register
            .leave_application(&leave, &subject("alice"), &application(APP_A))
            .unwrap();
        let departure = register.departure_capability(leave).unwrap();
        let anchor = register.session_anchor(&departure).unwrap();
        // The other account the membership also had is not the one this departure names.
        let other = register
            .step_up(
                register.capability_from_anchor(&anchor).unwrap(),
                fresh_login(&register, APP_A, "sub-alice-second"),
                StepUpAction::Leave,
                STEP_UP_STARTED,
                tokens::NOW,
            )
            .unwrap_err();
        assert_eq!(
            other,
            IdentityError::SubjectCapabilityRefused {
                reason: "step-up-refused"
            }
        );
        step_up_departure(&register, register.capability_from_anchor(&anchor).unwrap());
    }

    #[test]
    fn a_sign_in_into_a_leaving_membership_earns_only_a_departure_session() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        // An account unlinked before the leave never resumes the departure.
        let second = alice_links_second(&mut register);
        let unlink = alice_stepped_up(&register, StepUpAction::Unlink);
        register.unlink_binding(&unlink, &second).unwrap();
        let leave = alice_stepped_up(&register, StepUpAction::Leave);
        register
            .leave_application(&leave, &subject("alice"), &application(APP_A))
            .unwrap();
        assert!(
            register
                .login_session_capability(
                    fresh_login(&register, APP_A, "sub-alice-second"),
                    tokens::NOW
                )
                .is_err()
        );
        // The account the leave fenced signs in to a departure session, which only closes.
        let departure = register
            .login_session_capability(fresh_login(&register, APP_A, "sub-alice"), tokens::NOW)
            .unwrap();
        assert_eq!(departure.class(), SubjectSessionClass::Departure);
        let anchor = register.session_anchor(&departure).unwrap();
        assert_eq!(anchor.step_up, None);
        let resumed = register.capability_from_anchor(&anchor).unwrap();
        assert!(matches!(
            register
                .leave_application(&resumed, &subject("alice"), &application(APP_A))
                .unwrap_err(),
            IdentityError::SubjectMismatch { .. }
        ));
        assert_eq!(
            register.close_departure(&resumed, &membership).unwrap_err(),
            step_up_required("leave")
        );
        // Not while control is compromised.
        let mut compromised = register.register.clone();
        compromised
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        assert!(
            compromised
                .login_session_capability(
                    fresh_login(&compromised, APP_A, "sub-alice"),
                    tokens::NOW
                )
                .is_err()
        );
        let close = step_up_departure(&register, resumed);
        register.close_departure(&close, &membership).unwrap();
        // A terminated membership earns no session at all.
        assert!(
            register
                .login_session_capability(fresh_login(&register, APP_A, "sub-alice"), tokens::NOW)
                .is_err()
        );
    }

    #[test]
    fn resume_departure_turns_only_an_ordinary_anchor_of_a_now_leaving_membership() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let ordinary = register.session_anchor(&alice_cap(&register)).unwrap();
        let refuse = IdentityError::SubjectCapabilityRefused {
            reason: "no departure to resume",
        };
        assert_eq!(register.resume_departure(&ordinary).unwrap_err(), refuse);
        let leave = alice_stepped_up(&register, StepUpAction::Leave);
        register
            .leave_application(&leave, &subject("alice"), &application(APP_A))
            .unwrap();
        let mut forged = ordinary.clone();
        forged.tag = "00".repeat(32);
        assert_eq!(register.resume_departure(&forged).unwrap_err(), refuse);
        let resumed = register.resume_departure(&ordinary).unwrap();
        assert_eq!(resumed.class, SubjectSessionClass::Departure);
        assert_eq!(resumed.step_up, None);
        // A departure anchor is not resumable again as if it were ordinary.
        assert_eq!(register.resume_departure(&resumed).unwrap_err(), refuse);
        let close = step_up_departure(
            &register,
            register.capability_from_anchor(&resumed).unwrap(),
        );
        register.close_departure(&close, &membership).unwrap();
        assert_eq!(register.resume_departure(&ordinary).unwrap_err(), refuse);
    }

    #[test]
    fn a_departure_sign_in_still_works_after_the_journal_drops_the_fence_event() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let leave = alice_stepped_up(&register, crate::subject::StepUpAction::Leave);
        register
            .leave_application(&leave, &subject("alice"), &application(APP_A))
            .unwrap();
        flood_journal(&mut register, MAX_RETAINED_IDENTITY_EVENTS + 1);
        assert!(
            register
                .events()
                .iter()
                .all(|event| event.reason_class != BindingFence::Departure.reason_class())
        );
        let restored = rows_roundtrip(&register);
        for register in [&register.register, &restored] {
            let departure = register
                .login_session_capability(fresh_login(register, APP_A, "sub-alice"), tokens::NOW)
                .unwrap();
            assert_eq!(departure.class(), SubjectSessionClass::Departure);
            assert_eq!(departure.membership(), Some(&membership));
        }
    }
}
