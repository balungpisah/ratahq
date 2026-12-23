//! First-binding invitations: issued by operator provisioning, redeemed by the person with a
//! fresh verified IdP login (`docs/plans/end-person-authentication.md`, decision 1, P2).

use sha2::{Digest, Sha256};

use super::*;
use crate::{
    domain::ActorRef,
    invitation::{
        INVITATION_TTL_SECONDS, InvitationRedemption, InvitationSecret, presented_verifier,
    },
};

fn refused(reason: &'static str) -> IdentityError {
    IdentityError::InvitationRefused { reason }
}

impl IdentityRegister {
    /// Issue a single-use invitation for one membership. Provisioning only. A membership has
    /// at most one outstanding invitation: issuing again replaces (and so invalidates) the
    /// previous one. Expired invitations are purged here. Returns the expiry.
    pub fn issue_invitation(
        &mut self,
        cap: &RoleCapability,
        membership_id: &MembershipId,
        secret: &InvitationSecret,
        now: u64,
    ) -> Result<u64, IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::IdentityProvisioner],
                "issue-invitation",
            )?;
            let membership = register.memberships.get(membership_id).ok_or_else(|| {
                IdentityError::UnknownMembership {
                    membership: membership_id.to_string(),
                }
            })?;
            if !membership.state.admits_attach_or_restore_binding() {
                return Err(refused("the membership cannot take a new binding"));
            }
            let expires_at = now
                .checked_add(INVITATION_TTL_SECONDS)
                .ok_or(refused("the invitation expiry overflows"))?;
            let (application, tenant, membership_epoch) = (
                membership.application.clone(),
                membership.tenant.clone(),
                membership.membership_epoch,
            );
            register.require_sequence_headroom(1)?;
            let kept = |invitation: &InvitationRecord| {
                invitation.expires_at > now && &invitation.membership != membership_id
            };
            register
                .invitations
                .retain(|_, invitation| kept(invitation));
            register.invitations.insert(
                secret.verifier(),
                InvitationRecord {
                    membership: membership_id.clone(),
                    application: application.clone(),
                    issued_at: now,
                    expires_at,
                },
            );
            register.append(
                cap,
                IdentityEventKind::InvitationIssued { expires_at },
                EventRefs {
                    application: Some(application),
                    tenant: Some(tenant),
                    membership: Some(membership_id.clone()),
                    membership_epoch: Some(membership_epoch),
                    ..EventRefs::default()
                },
                "invitation-issued",
                DependencyFence::NONE,
            )?;
            Ok(expires_at)
        })
    }

    /// Redeem an invitation with a fresh verified login: the login's principal is linked into
    /// exactly the invited membership, and the invitation is consumed in the same mutation.
    ///
    /// Refused, without effect and with one non-enumerating error: an unknown, expired or
    /// already consumed invitation; a login for another application than the invitation's;
    /// a login that is no longer current (route, key-set version, tenant, age); a membership
    /// that can no longer take a binding; a principal already bound elsewhere
    /// ([`IdentityError::BindingKeyReserved`], which names nothing but the presented key).
    pub fn redeem_invitation(
        &mut self,
        presented: &str,
        verified: VerifiedProviderLogin,
        now: u64,
    ) -> Result<InvitationRedemption, IdentityError> {
        self.preflighted(|register| {
            let unusable = || refused("the invitation is not redeemable");
            let verifier = presented_verifier(presented).ok_or_else(unusable)?;
            let invitation = register
                .invitations
                .get(&verifier)
                .filter(|invitation| invitation.expires_at > now)
                .cloned()
                .ok_or_else(unusable)?;
            register.require_current_login(&verified, now)?;
            if verified.application != invitation.application {
                return Err(unusable());
            }
            let membership = register
                .memberships
                .get(&invitation.membership)
                .ok_or_else(unusable)?;
            let subject = membership.subject.clone();
            let person_epoch = register
                .persons
                .get(&subject)
                .map(PersonRecord::person_epoch)
                .ok_or_else(unusable)?;
            let digest = Sha256::digest(verifier.as_bytes());
            let cap = SubjectCapability {
                role: RoleCapability::subject_controller(ActorRef::new(format!(
                    "subject-invitation-{}",
                    &hex::encode(digest)[..32]
                ))?),
                subject: subject.clone(),
                person_epoch,
                relation: Some(SubjectRelation {
                    application: membership.application.clone(),
                    membership: membership.membership_id.clone(),
                    binding: None,
                    sign_in_route: Some(verified.sign_in_route.clone()),
                    membership_epoch: membership.membership_epoch,
                }),
                class: SubjectSessionClass::Ordinary,
                authenticated_at: verified.authenticated_at,
                step_up: crate::subject::StepUpProof::InvitationRedemption,
                origin: crate::subject::SubjectOrigin::ProviderLogin,
            };
            let principal = AuthenticatedPrincipal::from_invitation_redemption(
                verified.principal,
                verified.application,
                verified.authenticated_at,
                verified.sign_in_route,
            );
            // The redemption event and the binding it creates; every link refusal is proved
            // before the invitation is consumed.
            register.require_sequence_headroom(2)?;
            register.link_target(&cap, &subject, &invitation.application, &principal)?;
            register.invitations.remove(&verifier);
            register.append(
                &cap.role,
                IdentityEventKind::InvitationRedeemed,
                EventRefs {
                    subject: Some(subject.clone()),
                    application: Some(invitation.application.clone()),
                    membership: Some(invitation.membership.clone()),
                    proof_class: Some(ProofClass::InvitationRedemption),
                    ..EventRefs::default()
                },
                "invitation-redeemed",
                DependencyFence::NONE,
            )?;
            let binding =
                register.link_principal(&cap, &subject, &invitation.application, &principal)?;
            Ok(InvitationRedemption {
                membership: invitation.membership,
                application: invitation.application,
                binding,
            })
        })
    }

    /// Whether an outstanding, unexpired invitation exists for the membership.
    pub fn has_outstanding_invitation(&self, membership: &MembershipId, now: u64) -> bool {
        // Order-insensitive `any`.
        self.invitations.unordered_iter().any(|(_, invitation)| {
            &invitation.membership == membership && invitation.expires_at > now
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use crate::register::test_support::*;

    #[test]
    fn an_invitation_links_a_fresh_login_into_exactly_its_membership_once() {
        let mut register = register();
        let membership = provisioned_bob(&mut register);
        let invitation = secret(1);
        let expires = register
            .issue_invitation(&provisioner(), &membership, &invitation, tokens::NOW)
            .unwrap();
        assert_eq!(
            expires,
            tokens::NOW + crate::invitation::INVITATION_TTL_SECONDS
        );
        // Before redemption bob's IdP login resolves no session.
        assert!(
            register
                .login_session_capability(fresh_login(&register, APP_A, "sub-bob"), tokens::NOW)
                .is_err()
        );
        let redeemed = register
            .redeem_with(&invitation.expose_once(), APP_A, "sub-bob", tokens::NOW)
            .unwrap();
        assert_eq!(redeemed.membership, membership);
        let binding = register.binding(&redeemed.binding).unwrap();
        assert_eq!(binding.membership_id, membership);
        assert_eq!(binding.proof_class, ProofClass::InvitationRedemption);
        // Now the same IdP subject logs in as bob.
        let cap = register
            .login_session_capability(fresh_login(&register, APP_A, "sub-bob"), tokens::NOW)
            .unwrap();
        assert_eq!(cap.subject(), &subject("bob"));
        // Single use: a second redemption refuses without effect.
        let before = register.register.clone();
        assert_eq!(
            register
                .redeem_with(&invitation.expose_once(), APP_A, "sub-other", tokens::NOW)
                .unwrap_err(),
            IdentityError::InvitationRefused {
                reason: "the invitation is not redeemable"
            }
        );
        assert_whole_state_eq(&before, &register);
        // The journal never carries the secret or its verifier.
        let journal = serde_json::to_string(register.events()).unwrap();
        assert!(!journal.contains(&invitation.expose_once()[5..]));
        assert!(!journal.contains(&invitation.verifier()));
    }

    #[test]
    fn an_invitation_refuses_when_expired_replaced_foreign_or_stale_without_effect() {
        let mut register = register();
        let membership = provisioned_bob(&mut register);
        with_route(&mut register, APP_B);
        let unusable = IdentityError::InvitationRefused {
            reason: "the invitation is not redeemable",
        };
        // Expired.
        let old = secret(2);
        register
            .issue_invitation(
                &provisioner(),
                &membership,
                &old,
                tokens::NOW - crate::invitation::INVITATION_TTL_SECONDS,
            )
            .unwrap();
        let before = register.register.clone();
        assert_eq!(
            register
                .redeem_with(&old.expose_once(), APP_A, "sub-bob", tokens::NOW)
                .unwrap_err(),
            unusable
        );
        assert_whole_state_eq(&before, &register);
        // Replaced: a newer issue invalidates the older one.
        let first = secret(3);
        let second = secret(4);
        register
            .issue_invitation(&provisioner(), &membership, &first, tokens::NOW)
            .unwrap();
        register
            .issue_invitation(&provisioner(), &membership, &second, tokens::NOW)
            .unwrap();
        assert_eq!(
            register
                .redeem_with(&first.expose_once(), APP_A, "sub-bob", tokens::NOW)
                .unwrap_err(),
            unusable
        );
        // Foreign: a login for another application cannot redeem this membership's invitation.
        assert_eq!(
            register
                .redeem_with(&second.expose_once(), APP_B, "sub-bob", tokens::NOW)
                .unwrap_err(),
            unusable
        );
        // Stale login.
        assert!(matches!(
            register
                .redeem_with(
                    &second.expose_once(),
                    APP_A,
                    "sub-bob",
                    tokens::NOW + crate::provider_verify::MAX_LOGIN_AGE_SECONDS + 1
                )
                .unwrap_err(),
            IdentityError::ProviderLoginRefused { .. }
        ));
        // Garbage never parses.
        assert_eq!(
            register
                .redeem_with("inv1_nope", APP_A, "sub-bob", tokens::NOW)
                .unwrap_err(),
            unusable
        );
        // The surviving invitation still works after all of that.
        register
            .redeem_with(&second.expose_once(), APP_A, "sub-bob", tokens::NOW)
            .unwrap();
        // Only provisioning issues invitations.
        for cap in [adjudicator(), registry(), controller()] {
            assert!(matches!(
                register
                    .issue_invitation(&cap, &membership, &secret(5), tokens::NOW)
                    .unwrap_err(),
                IdentityError::AuthorityInsufficient { .. }
            ));
        }
    }

    #[test]
    fn an_invitation_cannot_bind_a_principal_already_bound_elsewhere() {
        let mut register = register();
        login_settled_alice(&mut register);
        let bob = settled_person(&mut register, "bob", APP_A, "user-bob");
        let invitation = secret(6);
        register
            .issue_invitation(&provisioner(), &bob, &invitation, tokens::NOW)
            .unwrap();
        let before = register.register.clone();
        // Alice's IdP subject is already bound to alice: redeeming bob's invitation with it
        // refuses and reveals nothing about alice.
        let refused = register
            .redeem_with(&invitation.expose_once(), APP_A, "sub-alice", tokens::NOW)
            .unwrap_err();
        assert!(
            matches!(refused, IdentityError::BindingKeyReserved { .. }),
            "{refused:?}"
        );
        assert!(!refused.to_string().contains("alice"));
        assert_whole_state_eq(&before, &register);
    }

    #[test]
    fn invitations_survive_sealed_restore_and_a_dangling_one_is_refused() {
        let mut register = register();
        let membership = provisioned_bob(&mut register);
        register
            .issue_invitation(&provisioner(), &membership, &secret(7), tokens::NOW)
            .unwrap();
        // The sealed snapshot is gone: the invitation survives the rows a restart loads.
        let restored = rows_roundtrip(&register);
        assert_whole_state_eq(&register, &restored);
        assert!(restored.has_outstanding_invitation(&membership, tokens::NOW));
        let verifier = secret(7).verifier();
        let error = load_patched_row(&register, "identity/invitation", &verifier, |record, _| {
            record["membership"] = serde_json::json!("membership-nowhere");
        })
        .unwrap_err();
        assert_eq!(
            error,
            IdentityError::RestoreInvariantViolated {
                detail: "an invitation fails revalidation".to_owned()
            }
        );
    }

    /// Issuing replaces a membership's previous invitation, so a membership never holds two;
    /// that is what bounds invitations by population now the register-wide ceiling is gone.
    #[test]
    fn two_invitations_for_one_membership_are_refused_on_load() {
        let mut register = register();
        let membership = provisioned_bob(&mut register);
        register
            .issue_invitation(&provisioner(), &membership, &secret(7), tokens::NOW)
            .unwrap();
        register
            .issue_invitation(&provisioner(), &membership, &secret(8), tokens::NOW)
            .unwrap();
        let mut rows = stored_rows(&register);
        let invitations: Vec<_> = rows
            .iter()
            .filter(|row| row.collection == "identity/invitation")
            .cloned()
            .collect();
        assert_eq!(invitations.len(), 1, "issuing again replaced the first");
        let mut second = invitations[0].clone();
        second.key = secret(7).verifier();
        assert_ne!(second.key, invitations[0].key);
        rows.push(second);
        let error = load_rows(&register, rows).unwrap_err();
        assert!(
            error.to_string().contains("holds more than one invitation"),
            "{error}"
        );
    }
}
