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

/// Whose use of an account counts for the person who holds it now.
#[derive(Clone, Copy)]
pub(super) enum History {
    /// Anybody's, whoever held it then.
    Anybody,
    /// Not that of whoever held it by a mistake that a split undid by name. What they added is
    /// their own.
    NotGivenBack,
}

impl IdentityRegister {
    /// Whether an invitation may let somebody in: only for a true first sign-in. An
    /// application issues invitations by itself, so one must never give an account back.
    ///
    /// The membership takes bindings and is not suspended, its person is in control, nobody
    /// ever signed in to its account (whoever held it then, and whatever became of that sign-in
    /// or of a merge), its person did not lose every sign-in to what they hold, and they did not
    /// link an account in this application.
    pub fn awaits_first_sign_in(&self, membership: &MembershipRecord) -> bool {
        if !membership.state.admits_attach_or_restore_binding()
            || membership.state == MembershipState::Suspended
            || !self
                .persons
                .get(&membership.subject)
                .is_some_and(|person| person.control.is_current())
            || self.product_sign_in_ended(&membership.subject, &membership.application)
        {
            return false;
        }
        let signs_in = self
            .memberships_of(&membership.subject)
            .flat_map(|held| self.provider_bindings_of(&held.membership_id))
            .any(|binding| self.sign_in_works(binding));
        if !signs_in
            && !self
                .sign_ins_behind(&membership.subject, History::Anybody)
                .is_empty()
        {
            return false;
        }
        self.account_history(
            &membership.subject,
            &membership.application,
            History::Anybody,
        )
        .into_iter()
        .all(|id| self.provider_bindings_of(id).next().is_none())
    }

    /// The memberships that `subject`, or somebody merged into them, holds or held, and those
    /// that somebody claimed from them.
    fn memberships_ever_of<'a>(
        &'a self,
        subject: &'a SubjectId,
    ) -> impl Iterator<Item = &'a MembershipRecord> {
        self.merged_people(subject).into_iter().flat_map(|person| {
            let claimed = self.indexes.claimed_from(person);
            self.memberships_of(person)
                .chain(claimed.filter_map(|id| self.memberships.get(id)))
        })
    }

    /// Every membership that ever was the account `subject` has in `application`:
    /// [theirs](Self::memberships_ever_of), and all these came from.
    fn account_history<'a>(
        &'a self,
        subject: &'a SubjectId,
        application: &ApplicationId,
        history: History,
    ) -> BTreeSet<&'a MembershipId> {
        let own = self
            .memberships_ever_of(subject)
            .filter(|held| &held.application == application)
            .map(|held| &held.membership_id)
            .collect();
        match history {
            History::Anybody => self.ever_carried(own, None),
            History::NotGivenBack => self.ever_carried(own, Some(&self.merged_people(subject))),
        }
    }

    /// Every membership that was an account `subject` holds now, whoever held it then, or that
    /// `subject` themselves had.
    pub(super) fn memberships_behind<'a>(
        &'a self,
        subject: &'a SubjectId,
        history: History,
    ) -> BTreeSet<&'a MembershipId> {
        let mut behind = self.carried_memberships(
            self.memberships_ever_of(subject)
                .map(|held| &held.membership_id)
                .collect(),
        );
        for held in self.memberships_of(subject) {
            if held.state.is_pair_reserving() {
                behind.extend(self.account_history(subject, &held.application, history));
            }
        }
        behind
    }

    /// Every provider sign-in there ever was, in any state, to one of them.
    pub(super) fn sign_ins_behind(
        &self,
        subject: &SubjectId,
        history: History,
    ) -> Vec<&BindingRecord> {
        self.memberships_behind(subject, history)
            .into_iter()
            .flat_map(|id| self.provider_bindings_of(id))
            .collect()
    }

    /// `memberships` and every membership whose account one of them ever took on: what it was
    /// opened in place of, and what any merge put into it. A split repairs who holds an account,
    /// not who used it.
    ///
    /// What a split gave back by name was never in the account it had been put into. A sign-in
    /// that was moved there has a row of its own there, and an account that the merge opened
    /// still names its predecessor. With `mine`, what happened to an account while somebody not
    /// among them held it by such a mistake does not count either.
    pub(super) fn ever_carried<'a>(
        &'a self,
        memberships: Vec<&'a MembershipId>,
        mine: Option<&BTreeSet<&SubjectId>>,
    ) -> BTreeSet<&'a MembershipId> {
        let mut seen = BTreeSet::new();
        let mut mistaken = BTreeSet::new();
        let mut open = memberships;
        while let Some(id) = open.pop() {
            if seen.contains(id) || mistaken.contains(id) {
                continue;
            }
            let Some(membership) = self.memberships.get(id) else {
                continue;
            };
            if mine.is_some_and(|mine| !mine.contains(&membership.subject))
                && let Some(origin) = self.given_back_from(id)
            {
                mistaken.insert(id);
                open.push(origin);
                continue;
            }
            seen.insert(id);
            // A split gives a declared account back in place of the original one, so what
            // the merge opened for it meanwhile is found only from there.
            open.extend(membership.predecessor.iter().chain(&membership.successor));
            open.extend(
                self.merged_into(id)
                    .filter(|(merge, merged)| !merge.gave_back(merged))
                    .map(|(_, merged)| &merged.origin_membership),
            );
        }
        seen
    }

    /// What any merge put into the membership.
    fn merged_into<'a>(
        &'a self,
        id: &'a MembershipId,
    ) -> impl Iterator<Item = (&'a MergeRecord, &'a MergedMembership)> {
        self.indexes
            .merges_of(id)
            .filter_map(|case| self.merges.get(case))
            .flat_map(|merge| merge.memberships.iter().map(move |merged| (merge, merged)))
            .filter(move |(_, merged)| indexes::merge_target(&merged.outcome) == Some(id))
    }

    /// The membership whose account a merge continued as `id`, if a split gave it back by name.
    fn given_back_from<'a>(&'a self, id: &'a MembershipId) -> Option<&'a MembershipId> {
        self.merged_into(id)
            .find(|(merge, merged)| {
                matches!(
                    merged.outcome,
                    MergeMembershipOutcome::SupersededWithSuccessor { .. }
                ) && merge.gave_back(merged)
            })
            .map(|(_, merged)| &merged.origin_membership)
    }

    /// `memberships` and every membership a standing merge put into one of them.
    pub(super) fn carried_memberships<'a>(
        &'a self,
        memberships: Vec<&'a MembershipId>,
    ) -> BTreeSet<&'a MembershipId> {
        self.carried_memberships_by(memberships, |_| true)
    }

    /// As [`Self::carried_memberships`], by the merges for which `counts` holds.
    pub(super) fn carried_memberships_by<'a>(
        &'a self,
        memberships: Vec<&'a MembershipId>,
        counts: impl Fn(&MergeRecord) -> bool,
    ) -> BTreeSet<&'a MembershipId> {
        let mut seen = BTreeSet::new();
        let mut open = memberships;
        while let Some(id) = open.pop() {
            if !seen.insert(id) {
                continue;
            }
            open.extend(
                self.indexes
                    .merges_of(id)
                    .filter_map(|case| self.merges.get(case))
                    .filter(|merge| merge.split_repaired_by.is_none() && counts(merge))
                    .flat_map(|merge| &merge.memberships)
                    .filter(|merged| indexes::merge_target(&merged.outcome) == Some(id))
                    .map(|merged| &merged.origin_membership),
            );
        }
        seen
    }

    /// Every provider sign-in the membership ever had, in any state.
    pub(super) fn provider_bindings_of(
        &self,
        membership: &MembershipId,
    ) -> impl Iterator<Item = &BindingRecord> {
        self.indexes
            .bindings_of(membership)
            .filter_map(|binding| self.bindings.get(binding))
            .filter(|binding| matches!(binding.key, BindingKey::ExternalPrincipal(_)))
    }

    /// How many invitations to a membership of `subject` are outstanding.
    pub(super) fn outstanding_invitations_of(&self, subject: &SubjectId) -> u64 {
        self.invitations
            .unordered_iter()
            .filter(|(_, invitation)| {
                self.memberships
                    .get(&invitation.membership)
                    .is_some_and(|membership| &membership.subject == subject)
            })
            .count() as u64
    }

    /// Withdraw every outstanding invitation to a membership of `subject`. The caller has
    /// proved the journal headroom of [`Self::outstanding_invitations_of`].
    pub(super) fn withdraw_invitations_of(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        let held = self
            .memberships_of(subject)
            .map(|membership| membership.membership_id.clone())
            .collect();
        self.withdraw_invitations(cap, &held, reason_class)
    }

    pub(super) fn withdraw_invitations(
        &mut self,
        cap: &RoleCapability,
        memberships: &BTreeSet<MembershipId>,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        let withdrawn: Vec<(String, InvitationRecord)> = self
            .invitations
            .sorted_iter()
            .filter(|(_, invitation)| memberships.contains(&invitation.membership))
            .map(|(verifier, invitation)| (verifier.clone(), invitation.clone()))
            .collect();
        for (verifier, invitation) in withdrawn {
            self.invitations.remove(&verifier);
            let membership = self.memberships.get(&invitation.membership);
            let refs = EventRefs {
                subject: membership.map(|membership| membership.subject.clone()),
                application: Some(invitation.application),
                tenant: membership.map(|membership| membership.tenant.clone()),
                membership: Some(invitation.membership),
                ..EventRefs::default()
            };
            self.append(
                cap,
                IdentityEventKind::InvitationWithdrawn,
                refs,
                reason_class,
                DependencyFence::NONE,
            )?;
        }
        Ok(())
    }

    /// Issue a single-use invitation for one membership. Provisioning only. A membership has
    /// at most one outstanding invitation: issuing again replaces (and so invalidates) the
    /// previous one. Expired invitations are purged here. Refused unless the membership
    /// [awaits a first sign-in](Self::awaits_first_sign_in). Returns the expiry.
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
            if !register.awaits_first_sign_in(membership) {
                return Err(refused("the membership does not await a first sign-in"));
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
    /// that no longer [awaits a first sign-in](Self::awaits_first_sign_in); a principal already bound elsewhere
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
                .filter(|membership| register.awaits_first_sign_in(membership))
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
            register
                .link_target(&cap, &subject, &invitation.application, &principal)
                .map_err(|error| match error {
                    // Whose old account it is, is nobody's business here.
                    IdentityError::ReturnRefused { .. } => unusable(),
                    other => other,
                })?;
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

    /// TEST SUPPORT ONLY — a sign-in let in by an invitation, on a membership that may already
    /// have had one. No invitation does that any more; what ends such a sign-in still must.
    #[cfg(any(test, feature = "test-support"))]
    pub fn test_let_in_by_invitation(
        &mut self,
        membership: &MembershipId,
        verified: VerifiedProviderLogin,
    ) -> Result<BindingId, IdentityError> {
        let subject = self
            .memberships
            .get(membership)
            .map(|membership| membership.subject.clone())
            .ok_or_else(|| refused("the invitation is not redeemable"))?;
        let application = verified.application.clone();
        let mut cap = self.test_subject_capability(
            &subject,
            Some(&application),
            SubjectSessionClass::Ordinary,
        )?;
        if let Some(relation) = &mut cap.relation {
            relation.binding = None;
            relation.sign_in_route = Some(verified.sign_in_route.clone());
        }
        cap.step_up = crate::subject::StepUpProof::InvitationRedemption;
        let principal = AuthenticatedPrincipal::from_invitation_redemption(
            verified.principal,
            verified.application,
            verified.authenticated_at,
            verified.sign_in_route,
        );
        self.link_principal(&cap, &subject, &application, &principal)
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
        assert_eq!(
            restored
                .invitations
                .get(&secret(7).verifier())
                .map(|invitation| &invitation.membership),
            Some(&membership)
        );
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

    /// Somebody signs in to `membership` for the first time, by an invitation.
    fn first_sign_in(
        h: &mut RegisterHarness,
        membership: &MembershipId,
        app: &str,
        sub: &str,
    ) -> BindingId {
        h.issue_invitation(&provisioner(), membership, &secret(9), tokens::NOW)
            .unwrap();
        h.redeem_with(&secret(9).expose_once(), app, sub, tokens::NOW)
            .unwrap()
            .binding
    }

    /// Every way a person or a membership is past its first sign-in, with the membership an
    /// invitation is tried on.
    fn past_the_first_sign_in() -> Vec<(&'static str, RegisterHarness, MembershipId)> {
        let mut all = Vec::new();

        let mut h = register();
        let bob = provisioned_bob(&mut h);
        h.transition_membership(
            &adjudicator(),
            &bob,
            MembershipTransition::Suspend,
            "test-suspension",
        )
        .unwrap();
        all.push(("suspended", h, bob));

        let mut h = register();
        let alice = login_settled_alice(&mut h);
        all.push(("signed in", h, alice));

        // The account name is still active; the provider sign-in was unlinked.
        let mut h = register();
        let bob = provisioned_bob(&mut h);
        let linked = first_sign_in(&mut h, &bob, APP_A, "sub-bob");
        h.unlink_as(&linked).unwrap();
        assert_eq!(h.binding(&linked).unwrap().state, BindingState::Revoked);
        all.push(("unlinked", h, bob));

        let mut h = register();
        let bob = provisioned_bob(&mut h);
        h.record_compromise(&adjudicator(), &subject("bob"), "account-takeover")
            .unwrap();
        all.push(("compromised", h, bob));

        // Recovered from the compromise and reactivated, but the sign-in is still closed.
        let mut h = register();
        let alice = login_settled_alice(&mut h);
        let shown = alice_enrols(&mut h, 1);
        h.record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        h.begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        h.complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
        h.transition_membership(
            &adjudicator(),
            &alice,
            MembershipTransition::Reactivate,
            "post-recovery",
        )
        .unwrap();
        all.push(("recovered", h, alice));

        // Alice's only sign-in, in another application, is closed: she lost her access.
        let mut h = register();
        login_settled_alice(&mut h);
        with_route(&mut h, APP_B);
        let (elsewhere, _) = h.join_existing("alice", APP_B, "user-1b").unwrap();
        let only = alice_cap(&h).binding().unwrap().clone();
        h.transition_binding(
            &adjudicator(),
            &only,
            BindingTransition::Quarantine,
            "test-quarantine",
        )
        .unwrap();
        all.push(("no sign-in left", h, elsewhere));

        // Left and joined again: a new membership of the same person in the same application.
        let mut h = register();
        let alice = login_settled_alice(&mut h);
        with_route(&mut h, APP_B);
        let (on_b, _) = h.join_existing("alice", APP_B, "user-1b").unwrap();
        first_sign_in(&mut h, &on_b, APP_B, "sub-alice-b");
        h.leave_as(&subject("alice"), &application(APP_A)).unwrap();
        h.close_departure_as(&alice).unwrap();
        let (again, _) = h.join_existing("alice", APP_A, "user-1").unwrap();
        all.push(("joined again", h, again));

        // The merged person had signed in there; the sign-in was not moved.
        for separated_by_split in [false, true] {
            let mut h = register();
            with_route(&mut h, APP_A);
            with_route(&mut h, APP_B);
            let on_b = settled_person(&mut h, "alice", APP_B, "user-1b");
            first_sign_in(&mut h, &on_b, APP_B, "sub-alice-b");
            let other = login_settled(&mut h, "alias", "sub-alias");
            h.open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
            merge(&mut h, BTreeSet::new());
            let holder = if separated_by_split {
                h.split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-split"),
                        merge_case: case("case-merge"),
                        assignments: BTreeMap::from([(
                            other,
                            SplitAssignment::AssignTo {
                                subject: subject("alias"),
                            },
                        )]),
                    },
                )
                .unwrap();
                "alias"
            } else {
                "alice"
            };
            let membership = h
                .pair_reserving_membership(&subject(holder), &application(APP_A))
                .unwrap()
                .membership_id
                .clone();
            assert_eq!(h.indexes.bindings_of(&membership).count(), 0);
            all.push((
                if separated_by_split {
                    "restored by a split"
                } else {
                    "carried over by a merge"
                },
                h,
                membership,
            ));
        }
        all
    }

    /// Carol, who holds an account in APP_A herself if `existing`, was given the account of alias
    /// there by a merge that was repaired: with `named`, each account went to its own person,
    /// else that of alias is ambiguous and policy gave it back to carol. Alias had signed in.
    fn after_a_repaired_merge(existing: bool, named: bool) -> (RegisterHarness, MembershipId) {
        let mut h = register();
        with_core_and_application_route(&mut h, APP_B);
        with_route(&mut h, APP_A);
        let login = core_login(&h, APP_B, "sub-carol");
        sign_up(&mut h, "carol", login);
        if existing {
            h.join_existing("carol", APP_A, "user-carol").unwrap();
        }
        login_settled(&mut h, "alias", "sub-alias");
        let split = merge_and_plan_split(&mut h, "carol", "alias", named);
        let held = held_in_app_a(&h, "carol");
        if !existing {
            h.transition_membership(&provisioner(), &held, MembershipTransition::Activate, "x")
                .unwrap();
        }
        h.split_merge(&adjudicator(), split).unwrap();
        if !existing && !named {
            h.transition_membership(&adjudicator(), &held, MembershipTransition::Reactivate, "x")
                .unwrap();
        }
        (h, held)
    }

    fn held_in_app_a(h: &IdentityRegister, who: &str) -> MembershipId {
        h.pair_reserving_membership(&subject(who), &application(APP_A))
            .unwrap()
            .membership_id
            .clone()
    }

    /// Every way somebody used an account that a merge, a split, a leave or a claim then took
    /// from under it, with the account an invitation is tried on.
    fn used_before() -> Vec<(&'static str, RegisterHarness, MembershipId)> {
        let mut all = Vec::new();
        let (h, held) = after_a_repaired_merge(false, false);
        all.push(("ambiguous, new account", h, held));
        let (h, held) = after_a_repaired_merge(true, false);
        all.push(("ambiguous, existing account", h, held));

        // The new account went with the split; she joined again by herself.
        let (mut h, _) = after_a_repaired_merge(false, true);
        let (again, _) = h.join_existing("carol", APP_A, "user-carol").unwrap();
        all.push(("undone, joined later", h, again));

        // She kept the ambiguous account, ended it and joined again.
        let (mut h, held) = after_a_repaired_merge(false, false);
        h.transition_membership(
            &adjudicator(),
            &held,
            MembershipTransition::Supersede,
            "ended",
        )
        .unwrap();
        let (again, _) = h.join_existing("carol", APP_A, "user-carol").unwrap();
        all.push(("ambiguous, joined again", h, again));

        // As before, and then a later merge moved the new account on, split as ambiguous too.
        for named in [false, true] {
            let (mut h, held) = after_a_repaired_merge(false, false);
            h.transition_membership(
                &adjudicator(),
                &held,
                MembershipTransition::Supersede,
                "ended",
            )
            .unwrap();
            h.join_existing("carol", APP_A, "user-carol").unwrap();
            let login = core_login(&h, APP_B, "sub-dana");
            sign_up(&mut h, "dana", login);
            let split = merge_and_plan_split(&mut h, "dana", "carol", named);
            h.split_merge(&adjudicator(), split).unwrap();
            let who = if named { "carol" } else { "dana" };
            // As after the person's own return, or the decision about the account.
            h.person_mut(&subject(who)).unwrap().control = ControlState::Controlled;
            let held = held_in_app_a(&h, who);
            if !named {
                h.transition_membership(
                    &adjudicator(),
                    &held,
                    MembershipTransition::Reactivate,
                    "x",
                )
                .unwrap();
            }
            all.push(("ended, joined and merged on", h, held));
        }

        // The merged account was carried on by a later merge before the first one was split.
        let mut h = register();
        with_core_and_application_route(&mut h, APP_B);
        with_route(&mut h, APP_A);
        for who in ["carol", "dana"] {
            let login = core_login(&h, APP_B, &format!("sub-{who}"));
            sign_up(&mut h, who, login);
        }
        login_settled(&mut h, "alias", "sub-alias");
        let first = merge_and_plan_split(&mut h, "carol", "alias", false);
        merge_and_plan_split(&mut h, "dana", "carol", false);
        h.split_merge(&adjudicator(), first).unwrap();
        let held = held_in_app_a(&h, "dana");
        h.transition_membership(&adjudicator(), &held, MembershipTransition::Reactivate, "x")
            .unwrap();
        all.push(("ambiguous below a later merge", h, held));

        // Somebody signed in to the account while carol held it by mistake. The split gives the
        // account the application declared back to its own person.
        let mut h = register();
        with_core_and_application_route(&mut h, APP_B);
        with_route(&mut h, APP_A);
        let login = core_login(&h, APP_B, "sub-carol");
        sign_up(&mut h, "carol", login);
        let declared = unclaimed(&mut h);
        let holder = h.membership(&declared).unwrap().subject.to_string();
        let split = merge_and_plan_split(&mut h, "carol", &holder, true);
        let held = held_in_app_a(&h, "carol");
        h.transition_membership(&provisioner(), &held, MembershipTransition::Activate, "x")
            .unwrap();
        first_sign_in(&mut h, &held, APP_A, "sub-meanwhile");
        h.split_merge(&adjudicator(), split).unwrap();
        // As after the person's own return.
        h.person_mut(&subject(&holder)).unwrap().control = ControlState::Controlled;
        let held = held_in_app_a(&h, &holder);
        all.push(("used while merged", h, held));

        // Alias had left before the merge, and the person both are now joined.
        let mut h = register();
        with_core_and_application_route(&mut h, APP_B);
        with_route(&mut h, APP_A);
        let login = core_login(&h, APP_B, "sub-carol");
        sign_up(&mut h, "carol", login);
        let left = login_settled(&mut h, "alias", "sub-alias");
        h.leave_as(&subject("alias"), &application(APP_A)).unwrap();
        h.close_departure_as(&left).unwrap();
        merge_and_plan_split(&mut h, "carol", "alias", true);
        let (again, _) = h.join_existing("carol", APP_A, "user-carol").unwrap();
        all.push(("merged after leaving", h, again));

        // The earlier holder had left and joined again before somebody claimed it.
        let mut h = register();
        with_core_and_application_route(&mut h, APP_B);
        with_route(&mut h, APP_A);
        let login = core_login(&h, APP_B, "sub-dana");
        sign_up(&mut h, "dana", login);
        let declared = unclaimed(&mut h);
        let holder = h.membership(&declared).unwrap().subject.clone();
        first_sign_in(&mut h, &declared, APP_A, "sub-holder");
        h.leave_as(&holder, &application(APP_A)).unwrap();
        h.close_departure_as(&declared).unwrap();
        let again = h
            .join_application(
                &provisioner(),
                &holder,
                &application(APP_A),
                CreationRoute::DirectSignup,
            )
            .unwrap();
        let cap = h
            .login_session_capability(core_login(&h, APP_B, "sub-dana"), tokens::NOW)
            .unwrap();
        let cap = confirmed_to_link(&mut h, cap);
        h.claim_unclaimed_membership(&cap, &again, "ceremony-001", tokens::NOW)
            .unwrap();
        all.push(("used before the claimed one", h, again));

        // Somebody claimed the account the earlier holder had signed in to.
        for app in [APP_A, "app-three"] {
            let mut h = register();
            with_core_and_application_route(&mut h, APP_B);
            with_route(&mut h, APP_A);
            h.register_application(&registry(), application("app-three"), tenant_one())
                .unwrap();
            with_route(&mut h, "app-three");
            let login = core_login(&h, APP_B, "sub-dana");
            sign_up(&mut h, "dana", login);
            let declared = unclaimed(&mut h);
            let holder = h.membership(&declared).unwrap().subject.to_string();
            first_sign_in(&mut h, &declared, APP_A, "sub-holder");
            let cap = h
                .login_session_capability(core_login(&h, APP_B, "sub-dana"), tokens::NOW)
                .unwrap();
            let cap = confirmed_to_link(&mut h, cap);
            h.claim_unclaimed_membership(&cap, &declared, "ceremony-001", tokens::NOW)
                .unwrap();
            let (again, _) = h.join_existing(&holder, app, "user-again").unwrap();
            all.push(("claimed away", h, again));
        }
        all
    }

    /// The account carol had before a merge that was undone by name is hers again: whoever used
    /// the other one never signed in to hers, unless the merge moved that sign-in there. Every
    /// other combination keeps what somebody used closed to an invitation.
    #[test]
    fn a_merge_undone_by_name_leaves_the_account_that_was_there_before_it() {
        let mut wrong = Vec::new();
        for bits in 0..16 {
            let [existing, used, moved, named] = [1, 2, 4, 8].map(|bit| bits & bit != 0);
            let mut h = register();
            with_core_and_application_route(&mut h, APP_B);
            with_route(&mut h, APP_A);
            let login = core_login(&h, APP_B, "sub-carol");
            sign_up(&mut h, "carol", login);
            if existing {
                h.join_existing("carol", APP_A, "user-carol").unwrap();
            }
            let theirs = settled_person(&mut h, "alias", APP_A, "user-alias");
            let sign_in = used.then(|| first_sign_in(&mut h, &theirs, APP_A, "sub-alias"));
            let rebind = sign_in.into_iter().filter(|_| moved).collect();
            let split = merge_moving(&mut h, "carol", "alias", rebind, named);
            h.split_merge(&adjudicator(), split).unwrap();
            for who in ["carol", "alias"] {
                if who == "alias" && !named {
                    continue;
                }
                let held = match h.pair_reserving_membership(&subject(who), &application(APP_A)) {
                    Some(held) => held.membership_id.clone(),
                    None => h.join_existing(who, APP_A, "user-again").unwrap().0,
                };
                if h.membership(&held).unwrap().state == MembershipState::Suspended {
                    h.transition_membership(
                        &adjudicator(),
                        &held,
                        MembershipTransition::Reactivate,
                        "x",
                    )
                    .unwrap();
                }
                h.person_mut(&subject(who)).unwrap().control = ControlState::Controlled;
                let hers_alone = who == "carol" && existing && named && !moved;
                let mut loaded = rows_roundtrip(&h);
                let invited = loaded
                    .issue_invitation(&provisioner(), &held, &secret(1), tokens::NOW)
                    .is_ok();
                if invited != (!used || hers_alone) {
                    wrong.push(format!(
                        "{who}: existing={existing} used={used} moved={moved} named={named}"
                    ));
                }
            }
        }
        assert_eq!(wrong, [""; 0]);
    }

    #[test]
    fn restore_refuses_an_account_given_back_that_the_merge_did_not_take() {
        let (register, _) = after_a_repaired_merge(true, true);
        restore_forged(&register, |_| {}).unwrap();
        let own = held_in_app_a(&register, "carol").to_string();
        let forged = restore_forged(&register, |snapshot| {
            snapshot["merges"]["case-alias"]["given_back"] = serde_json::json!([own]);
        });
        assert!(forged.unwrap_err().to_string().contains("gives back"));
    }

    /// [`merge_moving`] no sign-in.
    fn merge_and_plan_split(
        h: &mut RegisterHarness,
        continuing: &str,
        duplicate: &str,
        named: bool,
    ) -> SplitAuthorization {
        merge_moving(h, continuing, duplicate, BTreeSet::new(), named)
    }

    /// Merge `duplicate` into `continuing` with the sign-ins in `rebind`. The split that repairs it gives
    /// each account to its own person if `named`, else what it moved is ambiguous.
    fn merge_moving(
        h: &mut RegisterHarness,
        continuing: &str,
        duplicate: &str,
        rebind: BTreeSet<BindingId>,
        named: bool,
    ) -> SplitAuthorization {
        let id = case(&format!("case-{duplicate}"));
        h.open_resolution_case(
            &adjudicator(),
            &subject(duplicate),
            id.clone(),
            DuplicateRiskDecision::SuspectedDuplicate,
            "review",
        )
        .unwrap();
        let merged = h
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: id.clone(),
                    continuing: subject(continuing),
                    duplicate: subject(duplicate),
                    rebind,
                },
            )
            .unwrap();
        let assignments = merged
            .memberships
            .into_iter()
            .map(|row| {
                let subject = row.origin_subject;
                let to = match row.outcome {
                    MergeMembershipOutcome::RemainedCurrent => {
                        SplitAssignment::RemainsWith { subject }
                    }
                    _ if named => SplitAssignment::AssignTo { subject },
                    _ => SplitAssignment::Ambiguous,
                };
                (row.origin_membership, to)
            })
            .collect();
        SplitAuthorization {
            case: case(&format!("split-{duplicate}")),
            merge_case: id,
            assignments,
        }
    }

    #[test]
    fn an_account_somebody_used_awaits_no_first_sign_in_whoever_holds_it_now() {
        let mut accepted = Vec::new();
        for (case, mut h, membership) in used_before() {
            h.register = rows_roundtrip(&h);
            let application = h.membership(&membership).unwrap().application.clone();
            let before = h.register.clone();
            if h.issue_invitation(&provisioner(), &membership, &secret(1), tokens::NOW)
                .is_ok()
            {
                accepted.push(format!("{case}: issued"));
                h.register = before;
            } else {
                assert_whole_state_eq(&before, &h);
            }
            // One from before counts no more.
            outstanding_invitation(&mut h, &membership, 1);
            let before = h.register.clone();
            if h.redeem_with(
                &secret(1).expose_once(),
                application.as_str(),
                "sub-stranger",
                tokens::NOW,
            )
            .is_ok()
            {
                accepted.push(format!("{case}: redeemed"));
            } else {
                assert_whole_state_eq(&before, &h);
            }
        }
        assert_eq!(accepted, [""; 0]);
    }

    /// Whom no invitation lets in, two adjudicators can: nobody is left without a way back.
    #[test]
    fn whoever_holds_an_account_somebody_used_can_be_returned() {
        let mut stranded = Vec::new();
        for (case, mut h, membership) in used_before() {
            let who = h.membership(&membership).unwrap().subject.clone();
            let own: Vec<_> = h
                .memberships_of(&who)
                .flat_map(|held| h.provider_bindings_of(&held.membership_id))
                .filter(|sign_in| sign_in.state == BindingState::Active)
                .map(|sign_in| sign_in.binding_id.clone())
                .collect();
            for sign_in in own {
                h.unlink_as(&sign_in).unwrap();
            }
            if h.return_ground(&who).is_err() {
                stranded.push(case);
            }
        }
        assert_eq!(stranded, [""; 0]);
    }

    /// An invitation that was open when the merge was repaired lets nobody in either.
    #[test]
    fn an_invitation_from_before_a_split_is_not_redeemed_after_it() {
        let mut h = register();
        with_core_and_application_route(&mut h, APP_B);
        with_route(&mut h, APP_A);
        let login = core_login(&h, APP_B, "sub-carol");
        sign_up(&mut h, "carol", login);
        let (own, _) = h.join_existing("carol", APP_A, "user-carol").unwrap();
        login_settled(&mut h, "alias", "sub-alias");
        h.issue_invitation(&provisioner(), &own, &secret(1), tokens::NOW)
            .unwrap();
        let split = merge_and_plan_split(&mut h, "carol", "alias", false);
        h.split_merge(&adjudicator(), split).unwrap();
        assert_eq!(h.membership(&own).unwrap().state, MembershipState::Active);
        assert!(
            h.redeem_with(&secret(1).expose_once(), APP_A, "sub-stranger", tokens::NOW)
                .is_err()
        );
    }

    #[test]
    fn an_invitation_is_issued_only_for_a_first_sign_in() {
        let mut accepted = Vec::new();
        for (case, mut h, membership) in past_the_first_sign_in() {
            let before = h.register.clone();
            if h.issue_invitation(&provisioner(), &membership, &secret(1), tokens::NOW)
                .is_ok()
            {
                accepted.push(case);
                continue;
            }
            assert_whole_state_eq(&before, &h);
        }
        assert_eq!(accepted, [""; 0]);
    }

    #[test]
    fn an_outstanding_invitation_is_redeemed_only_for_a_first_sign_in() {
        let mut accepted = Vec::new();
        for (case, mut h, membership) in past_the_first_sign_in() {
            // As if it had been issued before the person signed in, was suspended or lost access.
            let application = h.membership(&membership).unwrap().application.clone();
            outstanding_invitation(&mut h, &membership, 1);
            h.register = rows_roundtrip(&h);
            let before = h.register.clone();
            let app = application.as_str();
            for sub in ["sub-alice", "sub-stranger"] {
                if h.redeem_with(&secret(1).expose_once(), app, sub, tokens::NOW)
                    .is_ok()
                {
                    accepted.push(case);
                    break;
                }
                assert_whole_state_eq(&before, &h);
            }
        }
        assert_eq!(accepted, [""; 0]);
    }

    #[test]
    fn a_person_with_a_sign_in_is_invited_to_a_first_one_in_another_application() {
        let mut h = register();
        login_settled_alice(&mut h);
        with_route(&mut h, APP_B);
        let (elsewhere, _) = h.join_existing("alice", APP_B, "user-1b").unwrap();
        h.issue_invitation(&provisioner(), &elsewhere, &secret(1), tokens::NOW)
            .unwrap();
        let redeemed = h
            .redeem_with(&secret(1).expose_once(), APP_B, "sub-alice-b", tokens::NOW)
            .unwrap();
        assert_eq!(redeemed.membership, elsewhere);
    }

    #[test]
    fn a_compromise_withdraws_every_outstanding_invitation_of_the_person() {
        let mut h = register();
        login_settled_alice(&mut h);
        let bob = settled_person(&mut h, "bob", APP_A, "user-bob");
        let (elsewhere, _) = h.join_existing("alice", APP_B, "user-1b").unwrap();
        for (membership, seed) in [(&elsewhere, 1), (&bob, 2)] {
            h.issue_invitation(&provisioner(), membership, &secret(seed), tokens::NOW)
                .unwrap();
        }
        h.record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        let after = rows_roundtrip(&h);
        assert!(!invited_to(&after, &elsewhere));
        assert!(invited_to(&after, &bob));
        let withdrawn: Vec<_> = after
            .events()
            .iter()
            .filter(|event| event.kind == IdentityEventKind::InvitationWithdrawn)
            .map(|event| event.membership.clone())
            .collect();
        assert_eq!(withdrawn, [Some(elsewhere)]);
    }
}
