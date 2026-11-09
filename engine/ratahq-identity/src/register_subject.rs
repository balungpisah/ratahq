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

fn disposition_admits_session(person: &PersonRecord) -> bool {
    !matches!(
        person.disposition,
        PersonDisposition::Superseded { .. }
            | PersonDisposition::Refused
            | PersonDisposition::Retired
    )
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
        && disposition_admits_session(person)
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
        && disposition_admits_session(person)
}

/// A departure session lives only while its membership is `leaving`; the binding it names is
/// the one the leave revoked.
fn departure_admits(
    binding: &BindingRecord,
    membership: &MembershipRecord,
    person: &PersonRecord,
) -> bool {
    binding.membership_id == membership.membership_id
        && membership.state == MembershipState::Leaving
        && disposition_admits_session(person)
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
            .provider_route(&verified.application, &verified.route)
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
    /// Mint an ordinary-class capability for the subject a verified provider login resolves
    /// to. The register resolves principal key -> active binding -> membership -> person; the
    /// caller names no subject. The membership must be `active`, `provisional` or
    /// `restricted`, person control current, the person not superseded, refused or retired,
    /// and no suspected-duplicate or contested case open (card
    /// `authentication-session-and-recovery.md:53,74`).
    ///
    /// `RightsRecovery` is refused: its only origin is a verified recovery code (plan P4).
    /// `Departure` comes only from [`Self::departure_capability`].
    ///
    /// The verified login is consumed by value (it is not `Clone`), and the route that
    /// verified it is re-checked at mint: still registered, not withdrawn, at the same
    /// key-set version, and the login no older than
    /// [`crate::provider_verify::MAX_LOGIN_AGE_SECONDS`] at `now`.
    pub fn subject_capability(
        &self,
        verified: VerifiedProviderLogin,
        class: SubjectSessionClass,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        if class != SubjectSessionClass::Ordinary {
            return Err(refused(
                "only an ordinary session class is mintable from a login",
            ));
        }
        self.require_current_login(&verified, now)?;
        let authenticated_at = verified.authenticated_at;
        let principal = AuthenticatedPrincipal::from_provider_login(
            verified.principal,
            verified.application,
            authenticated_at,
        );
        let principal = &principal;
        let no_session = || refused("no ordinary session for this login");
        let binding_id = self
            .key_reservations
            .get(&principal.key().canonical())
            .ok_or_else(no_session)?;
        let binding = self.bindings.get(binding_id).ok_or_else(no_session)?;
        if binding.state != BindingState::Active {
            return Err(no_session());
        }
        let membership = self
            .memberships
            .get(&binding.membership_id)
            .ok_or_else(no_session)?;
        if &membership.application != principal.application()
            || !matches!(
                membership.state,
                MembershipState::Active
                    | MembershipState::Provisional
                    | MembershipState::Restricted
            )
        {
            return Err(no_session());
        }
        let person = self
            .persons
            .get(&membership.subject)
            .ok_or_else(no_session)?;
        if !person.control.is_current()
            || matches!(
                person.disposition,
                PersonDisposition::Superseded { .. }
                    | PersonDisposition::Refused
                    | PersonDisposition::Retired
            )
            || matches!(
                person.uncertainty(),
                Some(UncertaintyState::SuspectedDuplicate | UncertaintyState::Contested)
            )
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
                membership_epoch: membership.membership_epoch,
            }),
            class,
            authenticated_at,
            step_up: StepUpProof::None,
            origin: SubjectOrigin::ProviderLogin,
        })
    }

    /// Mint the session capability a verified login earns: ordinary when the card `:53`
    /// predicate holds, otherwise the read-only rights class when the login still resolves
    /// through an active binding into a non-terminal, non-leaving membership (plan §5).
    /// Anything else — no binding, a leaving or terminal membership, an uncontrolled, refused,
    /// retired or superseded person — refuses with the same reason as an unbound principal.
    pub fn login_session_capability(
        &self,
        verified: VerifiedProviderLogin,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        self.require_current_login(&verified, now)?;
        let authenticated_at = verified.authenticated_at;
        let principal = AuthenticatedPrincipal::from_provider_login(
            verified.principal,
            verified.application,
            authenticated_at,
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
            return self.departure_login(principal, authenticated_at);
        };
        let membership = self
            .memberships
            .get(&binding.membership_id)
            .filter(|membership| &membership.application == principal.application())
            .ok_or_else(no_session)?;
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
        authenticated_at: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        let no_session = || refused("no ordinary session for this login");
        let key = principal.key().canonical();
        let mut candidates = self.bindings.values().filter(|binding| {
            binding.state == BindingState::Revoked
                && binding.key.canonical() == key
                && self
                    .memberships
                    .get(&binding.membership_id)
                    .is_some_and(|membership| {
                        membership.state == MembershipState::Leaving
                            && &membership.application == principal.application()
                    })
                && self.events.iter().rev().any(|event| {
                    event.binding.as_ref() == Some(&binding.binding_id)
                        && event.reason_class == "departure-fence"
                })
        });
        let binding = candidates.next().ok_or_else(no_session)?;
        if candidates.next().is_some() {
            return Err(no_session());
        }
        let membership = self
            .memberships
            .get(&binding.membership_id)
            .ok_or_else(no_session)?;
        let person = self
            .persons
            .get(&membership.subject)
            .ok_or_else(no_session)?;
        // A compromised or recovery-held person's leftover account never resumes a departure.
        if !departure_admits(binding, membership, person) || !person.control.is_current() {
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
                membership_epoch: membership.membership_epoch,
            }),
            class: SubjectSessionClass::Departure,
            authenticated_at,
            step_up: StepUpProof::None,
            origin: SubjectOrigin::ProviderLogin,
        })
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
                attempt.membership == membership.membership_id && attempt.contested_at.is_none()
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
                membership_epoch: anchor.membership_epoch,
            }),
            class: SubjectSessionClass::RightsRecovery,
            authenticated_at: anchor.authenticated_at,
            step_up: StepUpProof::None,
            origin: SubjectOrigin::RecoveryCode,
        })
    }

    fn anchor_key(&self) -> ring::hmac::Key {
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
    /// `now`. Otherwise `subject-step-up-required`.
    pub fn stepped_up_capability_from_anchor(
        &self,
        anchor: &SubjectSessionAnchor,
        action: StepUpAction,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        let mut cap = self.capability_from_anchor(anchor)?;
        let step_up = anchor
            .step_up
            .filter(|step_up| step_up_fresh(*step_up, action, now))
            .ok_or_else(|| step_up_required(action))?;
        cap.step_up = StepUpProof::Fresh(step_up);
        Ok(cap)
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
                },
                action,
                now,
            )
        {
            return Err(step_up_required(action));
        }
        let principal = AuthenticatedPrincipal::from_provider_login(
            verified.principal,
            verified.application,
            authenticated_at,
        );
        let key = principal.key().canonical();
        let resolves = match cap.class {
            SubjectSessionClass::Ordinary => self
                .key_reservations
                .get(&key)
                .and_then(|binding_id| self.bindings.get(binding_id))
                .is_some_and(|binding| {
                    binding.state == BindingState::Active
                        && binding.membership_id == relation.membership
                }),
            // A departure re-proves exactly the account its session was issued for (the
            // binding the leave revoked), never any binding the membership ever had.
            _ => relation
                .binding
                .as_ref()
                .and_then(|binding_id| self.bindings.get(binding_id))
                .is_some_and(|binding| {
                    binding.membership_id == relation.membership && binding.key.canonical() == key
                }),
        };
        if !resolves {
            return Err(refuse());
        }
        Ok(SubjectCapability {
            step_up: StepUpProof::Fresh(StepUp {
                action,
                authenticated_at,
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
        let mut held: Vec<&MembershipRecord> = self
            .memberships
            .values()
            .filter(|membership| membership.subject == cap.subject)
            .collect();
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
            .bindings
            .values()
            .filter(|binding| {
                binding.membership_id == relation.membership
                    && binding.state == BindingState::Active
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
                    .bindings
                    .values()
                    .find(|binding| {
                        &binding.membership_id == membership_id
                            && binding.state == BindingState::Active
                    })
                    .map(|binding| binding.binding_id.clone());
                Some(SubjectRelation {
                    application: application.clone(),
                    membership: membership_id.clone(),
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
