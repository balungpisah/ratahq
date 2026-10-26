//! Subject-capability minting and the checks every subject command applies
//! (`docs/plans/end-person-authentication.md` §1, P1).

use sha2::{Digest, Sha256};

use super::*;
use crate::domain::ActorRef;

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
        })
    }

    fn anchor_key(&self) -> ring::hmac::Key {
        ring::hmac::Key::new(ring::hmac::HMAC_SHA256, self.handle_key.as_str().as_bytes())
    }

    /// The durable anchor for a session minted from `cap`. Requires a login capability: an
    /// ordinary class minted through an active binding.
    pub fn session_anchor(
        &self,
        cap: &SubjectCapability,
    ) -> Result<SubjectSessionAnchor, IdentityError> {
        let unanchorable = || refused("the capability cannot anchor a session");
        let relation = cap.relation.as_ref().ok_or_else(unanchorable)?;
        let binding_id = relation.binding.clone().ok_or_else(unanchorable)?;
        let binding = self.bindings.get(&binding_id).ok_or_else(unanchorable)?;
        if cap.class != SubjectSessionClass::Ordinary
            || binding.membership_id != relation.membership
        {
            return Err(unanchorable());
        }
        let mut anchor = SubjectSessionAnchor {
            subject: cap.subject.clone(),
            application: relation.application.clone(),
            membership: relation.membership.clone(),
            binding: binding_id,
            person_epoch: cap.person_epoch,
            membership_epoch: relation.membership_epoch,
            binding_epoch: binding.binding_epoch,
            class: cap.class,
            authenticated_at: cap.authenticated_at,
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
        let binding = self.bindings.get(&anchor.binding).ok_or_else(stale)?;
        let membership = self.memberships.get(&anchor.membership).ok_or_else(stale)?;
        let person = self.persons.get(&anchor.subject).ok_or_else(stale)?;
        let class_admits = match anchor.class {
            SubjectSessionClass::Ordinary => {
                binding.state == BindingState::Active
                    && matches!(
                        membership.state,
                        MembershipState::Active
                            | MembershipState::Provisional
                            | MembershipState::Restricted
                    )
                    && person.control.is_current()
                    && !matches!(
                        person.disposition,
                        PersonDisposition::Superseded { .. }
                            | PersonDisposition::Refused
                            | PersonDisposition::Retired
                    )
                    && !matches!(
                        person.uncertainty(),
                        Some(UncertaintyState::SuspectedDuplicate | UncertaintyState::Contested)
                    )
            }
            // Departure and rights-recovery sessions have no durable mint in P2.
            SubjectSessionClass::Departure | SubjectSessionClass::RightsRecovery => false,
        };
        if !class_admits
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
                binding: Some(anchor.binding.clone()),
                membership_epoch: anchor.membership_epoch,
            }),
            class: anchor.class,
            authenticated_at: anchor.authenticated_at,
        })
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
                binding: None,
                membership_epoch: membership.membership_epoch,
            }),
            class: SubjectSessionClass::Departure,
            role: cap.role,
            subject: cap.subject,
            person_epoch: cap.person_epoch,
            authenticated_at: cap.authenticated_at,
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
        })
    }
}
