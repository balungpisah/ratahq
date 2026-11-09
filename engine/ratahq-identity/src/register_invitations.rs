//! First-binding invitations: issued by operator provisioning, redeemed by the person with a
//! fresh verified IdP login (`docs/plans/end-person-authentication.md`, decision 1, P2).

use sha2::{Digest, Sha256};

use super::*;
use crate::{
    domain::ActorRef,
    invitation::{
        INVITATION_TTL_SECONDS, InvitationRedemption, InvitationSecret,
        MAX_OUTSTANDING_INVITATIONS, presented_verifier,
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
        require_capability(
            cap,
            &[IdentityActorRole::IdentityProvisioner],
            "issue-invitation",
        )?;
        let membership = self.memberships.get(membership_id).ok_or_else(|| {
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
        self.require_sequence_headroom(1)?;
        self.transact(|working| {
            working.invitations.retain(|_, invitation| {
                invitation.expires_at > now && &invitation.membership != membership_id
            });
            if working.invitations.len() >= MAX_OUTSTANDING_INVITATIONS {
                return Err(refused("too many outstanding invitations"));
            }
            working.invitations.insert(
                secret.verifier(),
                InvitationRecord {
                    membership: membership_id.clone(),
                    application: application.clone(),
                    issued_at: now,
                    expires_at,
                },
            );
            working.append(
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
        let unusable = || refused("the invitation is not redeemable");
        let verifier = presented_verifier(presented).ok_or_else(unusable)?;
        let invitation = self
            .invitations
            .get(&verifier)
            .filter(|invitation| invitation.expires_at > now)
            .cloned()
            .ok_or_else(unusable)?;
        self.require_current_login(&verified, now)?;
        if verified.application != invitation.application {
            return Err(unusable());
        }
        let membership = self
            .memberships
            .get(&invitation.membership)
            .ok_or_else(unusable)?;
        let subject = membership.subject.clone();
        let person_epoch = self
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
        );
        self.transact(|working| {
            working.invitations.remove(&verifier);
            working.require_sequence_headroom(1)?;
            working.append(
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
                working.link_principal(&cap, &subject, &invitation.application, &principal)?;
            Ok(InvitationRedemption {
                membership: invitation.membership,
                application: invitation.application,
                binding,
            })
        })
    }

    /// Whether an outstanding, unexpired invitation exists for the membership.
    pub fn has_outstanding_invitation(&self, membership: &MembershipId, now: u64) -> bool {
        self.invitations
            .values()
            .any(|invitation| &invitation.membership == membership && invitation.expires_at > now)
    }
}
