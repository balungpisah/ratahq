//! Which provider route a sign-in method and a session were made through.
//!
//! A binding's principal is built from the provider's issuer and subject, not from the route,
//! so two routes with one issuer yield one principal. The route that verified the login is
//! therefore recorded on the binding and on the session. In the RataHQ application a login
//! counts only through the route its binding records.

use super::*;
use crate::subject::SubjectOrigin;

impl IdentityRegister {
    /// Whether `application` is the RataHQ application: it has, or once had, a RataHQ-level
    /// route. A route is never deleted, so withdrawing one does not change the answer.
    pub(super) fn is_ratahq_application(&self, application: &ApplicationId) -> bool {
        // Order-insensitive `any`.
        self.provider_routes
            .unordered_iter()
            .any(|(_, route)| route.is_ratahq_core() && route.application() == application)
    }

    /// Whether a login or session that used `used` counts for `binding`. In the RataHQ
    /// application only the exact route the binding records does, and a binding stored before
    /// routes were recorded never does. A product's application answers to its own
    /// administrator, who may replace a route: there any of its routes that yields the
    /// binding's principal counts.
    pub(super) fn sign_in_route_admits(
        &self,
        binding: &BindingRecord,
        application: &ApplicationId,
        used: Option<&SignInRoute>,
    ) -> bool {
        !self.is_ratahq_application(application)
            || (used.is_some() && used == binding.sign_in_route.as_ref())
    }

    /// Whether withdrawing `route` in the RataHQ application would leave a member with no way
    /// to sign in, or to finish leaving: a method recorded on it, and none on another live route.
    /// For a RataHQ-level route the other one must be RataHQ-level too: a member without such a
    /// session cannot link such a login again. Nothing moves a method to another route yet.
    pub(super) fn withdrawal_locks_out(
        &self,
        application: &ApplicationId,
        route: &ProviderRouteId,
    ) -> bool {
        if !self.is_ratahq_application(application) {
            return false;
        }
        let core = self
            .provider_route(application, route)
            .is_some_and(ProviderRoute::is_ratahq_core);
        let recorded_on = |binding: &BindingRecord| {
            binding
                .sign_in_route
                .as_ref()
                .is_some_and(|used| &used.route == route)
        };
        // A member who is leaving finishes through a method the leave fenced.
        let finishes = |binding: &BindingRecord| binding.fenced_by == Some(BindingFence::Departure);
        let live_elsewhere = |binding: &BindingRecord| {
            (binding.state == BindingState::Active || finishes(binding))
                && binding.sign_in_route.as_ref().is_some_and(|used| {
                    &used.route != route
                        && (!core || used.scope.is_ratahq_core())
                        && self
                            .provider_route(application, &used.route)
                            .is_some_and(|other| !other.is_withdrawn())
                })
        };
        // Order-insensitive `any`.
        self.bindings.unordered_iter().any(|(_, binding)| {
            recorded_on(binding)
                && (binding.state.holds_reservation() || finishes(binding))
                && self
                    .memberships
                    .get(&binding.membership_id)
                    .is_some_and(|membership| {
                        &membership.application == application && !membership.state.is_terminal()
                    })
                && !self
                    .indexes
                    .bindings_of(&binding.membership_id)
                    .filter_map(|other| self.bindings.get(other))
                    .any(live_elsewhere)
        })
    }

    /// Whether a session may link a login made through `login`. A RataHQ-level login links only
    /// from a RataHQ-level session; otherwise a session of a lower level could raise itself.
    pub fn sign_in_route_links(
        &self,
        cap: &SubjectCapability,
        login: Option<&SignInRoute>,
    ) -> bool {
        login.is_none_or(|route| !route.scope.is_ratahq_core()) || self.is_ratahq_core_session(cap)
    }

    /// Whether `cap` is an ordinary provider-login session made through a live RataHQ-level
    /// route: the session and its binding both record that exact route. An application route,
    /// a recovery code, and a record without a route never count.
    pub fn is_ratahq_core_session(&self, cap: &SubjectCapability) -> bool {
        if cap.class != SubjectSessionClass::Ordinary || cap.origin != SubjectOrigin::ProviderLogin
        {
            return false;
        }
        let Some(relation) = cap.relation.as_ref() else {
            return false;
        };
        let Some(used) = relation.sign_in_route.as_ref() else {
            return false;
        };
        used.scope.is_ratahq_core()
            && relation
                .binding
                .as_ref()
                .and_then(|binding| self.bindings.get(binding))
                .is_some_and(|binding| binding.sign_in_route.as_ref() == Some(used))
            && self
                .provider_route(&relation.application, &used.route)
                .is_some_and(|route| !route.is_withdrawn() && route.is_ratahq_core())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use crate::{
        capability::EnrolmentOrigin, domain::MembershipClaimState, register::test_support::*,
    };

    const CORE_CLIENT: &str = "core-client";

    /// Who changes routes in the RataHQ application.
    fn route_operator() -> RoleCapability {
        policy()
    }

    /// Give `app` a RataHQ-level route `core` and an application route `primary`: one issuer,
    /// two client ids, two key sets.
    fn with_core_and_application_route(register: &mut RegisterHarness, app: &str) {
        let mut core = tokens::route_config(app, "core");
        core.client_id = CORE_CLIENT.to_owned();
        core.keys = vec![tokens::ed_pinned("core-key", 22)];
        register
            .register_ratahq_core_provider_route(&route_operator(), &tenant_one(), core)
            .unwrap();
        register
            .register_provider_route(
                &route_operator(),
                &tenant_one(),
                tokens::route_config(app, "primary"),
            )
            .unwrap();
    }

    /// A fresh login of `sub` through `app`'s RataHQ-level route.
    fn core_login(register: &IdentityRegister, app: &str, sub: &str) -> VerifiedProviderLogin {
        let mut claims = tokens::claims(sub);
        claims["aud"] = serde_json::json!(CORE_CLIENT);
        register
            .verify_provider_login(
                &application(app),
                &ProviderRouteId::new("core").unwrap(),
                &tokens::ed_token(&tokens::ed_header("core-key"), &claims, 22),
                &login_expectation(),
            )
            .unwrap()
    }

    /// Give `app` a second RataHQ-level route `core-two` with its own client id and key.
    fn with_second_core_route(register: &mut RegisterHarness, app: &str) {
        let mut second = tokens::route_config(app, "core-two");
        second.client_id = "core-two-client".to_owned();
        second.keys = vec![tokens::ed_pinned("core-two-key", 23)];
        register
            .register_ratahq_core_provider_route(&route_operator(), &tenant_one(), second)
            .unwrap();
    }

    fn second_core_login(
        register: &IdentityRegister,
        app: &str,
        sub: &str,
    ) -> VerifiedProviderLogin {
        let mut claims = tokens::claims(sub);
        claims["aud"] = serde_json::json!("core-two-client");
        register
            .verify_provider_login(
                &application(app),
                &ProviderRouteId::new("core-two").unwrap(),
                &tokens::ed_token(&tokens::ed_header("core-two-key"), &claims, 23),
                &login_expectation(),
            )
            .unwrap()
    }

    /// Bob's session through `core`, confirmed again for `action`.
    fn core_stepped_up(register: &IdentityRegister, action: StepUpAction) -> SubjectCapability {
        let session = register
            .login_session_capability(core_login(register, APP_B, "sub-bob"), tokens::NOW)
            .unwrap();
        let again = core_login(register, APP_B, "sub-bob");
        register
            .step_up(session, again, action, STEP_UP_STARTED, tokens::NOW)
            .unwrap()
    }

    fn link_from_core(register: &mut RegisterHarness, login: VerifiedProviderLogin) {
        let cap = core_stepped_up(register, StepUpAction::Link);
        register
            .link_binding_from_login(&cap, &subject("bob"), login, tokens::NOW)
            .unwrap();
    }

    /// `who` signs up with `login` and is settled to an active membership.
    fn sign_up(
        register: &mut RegisterHarness,
        who: &str,
        login: VerifiedProviderLogin,
    ) -> (MembershipId, BindingId) {
        let record = register
            .create_or_bind_from_login(
                login,
                tokens::NOW,
                CreationRoute::Oauth,
                CeremonyBranch::CreateProvisionalPerson {
                    subject: subject(who),
                    participation_epoch: epoch(&format!("epoch-{who}")),
                },
            )
            .unwrap();
        let membership = record.membership.unwrap();
        activate_person(register, who, &membership);
        (membership, record.binding.unwrap())
    }

    /// An unclaimed membership a workload enrolled in APP_A.
    fn unclaimed(register: &mut RegisterHarness) -> MembershipId {
        let capability = test_bootstrap().grant_enrolment(
            tenant_one(),
            application(APP_A),
            ActorRef::new(TEST_ACTOR_REF).unwrap(),
            EnrolmentOrigin::Workload,
        );
        register
            .enrol_application_account(
                &capability,
                ApplicationUserId::new("declared-user").unwrap(),
                subject("enr-0123456789abcdef0123456789abcdef"),
                epoch("epoch-declared"),
            )
            .unwrap()
            .membership
            .unwrap()
    }

    fn no_session() -> IdentityError {
        IdentityError::SubjectCapabilityRefused {
            reason: "no ordinary session for this login",
        }
    }

    #[test]
    fn only_a_session_through_the_core_route_itself_counts_as_ratahq_level() {
        let mut register = register();
        with_core_and_application_route(&mut register, APP_B);
        let declared = unclaimed(&mut register);
        let login = fresh_login(&register, APP_B, "sub-alice");
        sign_up(&mut register, "alice", login);
        let login = core_login(&register, APP_B, "sub-bob");
        sign_up(&mut register, "bob", login);

        let application_session = register
            .login_session_capability(fresh_login(&register, APP_B, "sub-alice"), tokens::NOW)
            .unwrap();
        assert!(!register.is_ratahq_core_session(&application_session));
        assert!(
            register
                .claim_unclaimed_membership(
                    &application_session,
                    &declared,
                    "ceremony-1",
                    tokens::NOW
                )
                .is_err()
        );
        assert_eq!(
            register.membership_claim_state(&declared),
            Some(MembershipClaimState::Unclaimed)
        );

        let core_session = register
            .login_session_capability(core_login(&register, APP_B, "sub-bob"), tokens::NOW)
            .unwrap();
        assert!(register.is_ratahq_core_session(&core_session));
        register
            .claim_unclaimed_membership(&core_session, &declared, "ceremony-2", tokens::NOW)
            .unwrap();
    }

    #[test]
    fn a_sign_in_method_answers_only_to_the_route_that_made_it() {
        let mut register = register();
        with_core_and_application_route(&mut register, APP_B);
        let login = core_login(&register, APP_B, "sub-bob");
        sign_up(&mut register, "bob", login);
        // The same issuer and subject through the other route is not bob.
        assert_eq!(
            register
                .login_session_capability(fresh_login(&register, APP_B, "sub-bob"), tokens::NOW)
                .unwrap_err(),
            no_session()
        );
        let session = || {
            register
                .login_session_capability(core_login(&register, APP_B, "sub-bob"), tokens::NOW)
                .unwrap()
        };
        let step_up = |login| {
            register.step_up(
                session(),
                login,
                StepUpAction::Leave,
                STEP_UP_STARTED,
                tokens::NOW,
            )
        };
        assert_eq!(
            step_up(fresh_login(&register, APP_B, "sub-bob")).unwrap_err(),
            IdentityError::SubjectCapabilityRefused {
                reason: "step-up-refused"
            }
        );
        // Through its own route both work, and a departure resumes only through it too.
        let leaving = step_up(core_login(&register, APP_B, "sub-bob")).unwrap();
        register
            .leave_application(&leaving, &subject("bob"), &application(APP_B))
            .unwrap();
        assert_eq!(
            register
                .login_session_capability(fresh_login(&register, APP_B, "sub-bob"), tokens::NOW)
                .unwrap_err(),
            no_session()
        );
        assert_eq!(
            register
                .login_session_capability(core_login(&register, APP_B, "sub-bob"), tokens::NOW)
                .unwrap()
                .class(),
            SubjectSessionClass::Departure
        );
    }
    const BINDING: &str = "identity/binding";

    /// The register loaded from its rows with `binding` stored as it was before routes were
    /// recorded.
    fn before_routes_were_recorded(
        register: &IdentityRegister,
        binding: &BindingId,
    ) -> IdentityRegister {
        load_patched_row(register, BINDING, binding.as_str(), |row, _| {
            row.as_object_mut()
                .unwrap()
                .remove("sign_in_route")
                .unwrap();
        })
        .unwrap()
    }

    /// `anchor` as a session stored before routes were recorded: no route, tag to match.
    fn anchor_without_route(
        register: &IdentityRegister,
        anchor: &SubjectSessionAnchor,
    ) -> SubjectSessionAnchor {
        let mut old = anchor.clone();
        old.sign_in_route = None;
        retagged(register, old)
    }

    /// `anchor` with the tag the register would give it.
    fn retagged(
        register: &IdentityRegister,
        mut anchor: SubjectSessionAnchor,
    ) -> SubjectSessionAnchor {
        anchor.tag = hex::encode(ring::hmac::sign(
            &register.anchor_key(),
            &anchor.signing_message(),
        ));
        anchor
    }

    #[test]
    fn the_recorded_route_and_a_core_session_survive_a_restart() {
        let mut register = register();
        with_core_and_application_route(&mut register, APP_B);
        let login = core_login(&register, APP_B, "sub-bob");
        let (_, binding) = sign_up(&mut register, "bob", login);
        assert_eq!(
            serde_json::to_value(register.binding(&binding).unwrap()).unwrap()["sign_in_route"],
            serde_json::json!({"route": "core", "scope": "ratahq-core"})
        );
        let session = register
            .login_session_capability(core_login(&register, APP_B, "sub-bob"), tokens::NOW)
            .unwrap();
        let anchor = register.session_anchor(&session).unwrap();
        let stored = serde_json::to_vec(&anchor).unwrap();

        let restored = rows_roundtrip(&register);
        assert_whole_state_eq(&register, &restored);
        let anchor: SubjectSessionAnchor = serde_json::from_slice(&stored).unwrap();
        let session = restored.capability_from_anchor(&anchor).unwrap();
        assert!(restored.is_ratahq_core_session(&session));
        assert!(
            restored
                .login_session_capability(fresh_login(&restored, APP_B, "sub-bob"), tokens::NOW)
                .is_err()
        );

        // The stored route is covered by the tag: edited or removed, the session is stale.
        for route in [
            None,
            Some(SignInRoute {
                route: ProviderRouteId::new("primary").unwrap(),
                scope: crate::provider_route::ProviderScope::Application,
            }),
        ] {
            let mut edited = anchor.clone();
            edited.sign_in_route = route;
            assert_eq!(
                restored.capability_from_anchor(&edited).unwrap_err(),
                IdentityError::SubjectCapabilityRefused {
                    reason: "session-stale"
                }
            );
        }
    }

    #[test]
    fn rows_without_a_route_never_count_as_ratahq_level() {
        let mut register = register();
        with_core_and_application_route(&mut register, APP_B);
        let login = core_login(&register, APP_B, "sub-bob");
        let (_, binding) = sign_up(&mut register, "bob", login);
        let session = register
            .login_session_capability(core_login(&register, APP_B, "sub-bob"), tokens::NOW)
            .unwrap();
        let anchor = register.session_anchor(&session).unwrap();

        // An old session, a current session of an old binding, and a new login: all refused.
        let old = before_routes_were_recorded(&register, &binding);
        for (register, anchor) in [
            (&*register, &anchor_without_route(&register, &anchor)),
            (&old, &anchor),
            (&old, &anchor_without_route(&old, &anchor)),
        ] {
            assert!(register.capability_from_anchor(anchor).is_err());
        }
        assert_eq!(
            old.login_session_capability(core_login(&old, APP_B, "sub-bob"), tokens::NOW)
                .unwrap_err(),
            no_session()
        );
        // Nothing fills the missing route in.
        assert_whole_state_eq(&old, &rows_roundtrip(&old));
        assert_eq!(old.binding(&binding).unwrap().sign_in_route, None);
    }

    #[test]
    fn an_old_row_still_signs_in_to_a_products_own_application() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let binding = alice_binding(&register, &membership);
        let anchor = register.session_anchor(&alice_cap(&register)).unwrap();
        let old = before_routes_were_recorded(&register, &binding);

        // Only the tag tells here that a session's stored route was edited.
        let mut edited = anchor.clone();
        edited.sign_in_route = None;
        assert!(old.capability_from_anchor(&edited).is_err());
        for anchor in [&anchor, &anchor_without_route(&old, &anchor)] {
            let session = old.capability_from_anchor(anchor).unwrap();
            assert!(!old.is_ratahq_core_session(&session));
        }
        let session = alice_cap(&old);
        assert!(!old.is_ratahq_core_session(&session));
        alice_stepped_up(&old, StepUpAction::Leave);
    }

    #[test]
    fn a_stored_route_the_sign_in_method_cannot_have_used_is_refused() {
        let mut register = register();
        with_core_and_application_route(&mut register, APP_B);
        let mut elsewhere = tokens::route_config(APP_B, "elsewhere");
        elsewhere.issuer = "https://other-issuer.example".to_owned();
        register
            .register_provider_route(&route_operator(), &tenant_one(), elsewhere)
            .unwrap();
        let login = fresh_login(&register, APP_B, "sub-alice");
        let (_, binding) = sign_up(&mut register, "alice", login);
        let carol = settled_person(&mut register, "carol", APP_B, "user-carol");
        let account = alice_binding(&register, &carol);
        for (binding, route, scope) in [
            // Raised to the RataHQ level, unknown, another issuer's, and on an account.
            (&binding, "primary", "ratahq-core"),
            (&binding, "unknown", "application"),
            (&binding, "elsewhere", "application"),
            (&account, "primary", "application"),
        ] {
            refused_with(
                load_patched_row(&register, BINDING, binding.as_str(), |row, _| {
                    row["sign_in_route"] = serde_json::json!({"route": route, "scope": scope});
                }),
                "records a sign-in route it cannot have used",
            );
        }
    }

    #[test]
    fn a_core_route_is_withdrawn_only_when_nobody_depends_on_it_alone() {
        let mut register = register();
        with_core_and_application_route(&mut register, APP_B);
        let login = core_login(&register, APP_B, "sub-bob");
        sign_up(&mut register, "bob", login);
        let withdraw = |register: &mut RegisterHarness| {
            register.withdraw_provider_route(
                &route_operator(),
                &tenant_one(),
                &application(APP_B),
                &ProviderRouteId::new("core").unwrap(),
            )
        };
        let before = register.register.clone();
        assert_eq!(
            withdraw(&mut register).unwrap_err(),
            IdentityError::ProviderRouteConflict {
                reason: "members sign in only through this route"
            }
        );
        assert_whole_state_eq(&before, &register);

        // An application-route method is no replacement: from it bob could never link a
        // RataHQ-level login again.
        let login = fresh_login(&register, APP_B, "sub-bob-application");
        link_from_core(&mut register, login);
        assert!(withdraw(&mut register).is_err());

        // With a method on another live RataHQ-level route the first one can go.
        with_second_core_route(&mut register, APP_B);
        let login = second_core_login(&register, APP_B, "sub-bob-two");
        link_from_core(&mut register, login);
        let session = register
            .login_session_capability(core_login(&register, APP_B, "sub-bob"), tokens::NOW)
            .unwrap();
        withdraw(&mut register).unwrap();
        assert!(!register.is_ratahq_core_session(&session));
        let login = |login| register.login_session_capability(login, tokens::NOW);
        let kept = login(second_core_login(&register, APP_B, "sub-bob-two")).unwrap();
        assert!(register.is_ratahq_core_session(&kept));
        // The other routes do not inherit the withdrawn route's own sign-in methods.
        for other in [
            fresh_login(&register, APP_B, "sub-bob"),
            second_core_login(&register, APP_B, "sub-bob"),
        ] {
            assert_eq!(login(other).unwrap_err(), no_session());
        }
    }

    #[test]
    fn a_member_who_is_leaving_holds_a_core_route_only_without_another_way_to_finish() {
        for has_second in [false, true] {
            let mut register = register();
            with_core_and_application_route(&mut register, APP_B);
            with_second_core_route(&mut register, APP_B);
            let login = core_login(&register, APP_B, "sub-bob");
            sign_up(&mut register, "bob", login);
            if has_second {
                let login = second_core_login(&register, APP_B, "sub-bob-two");
                link_from_core(&mut register, login);
            }
            let leave = core_stepped_up(&register, StepUpAction::Leave);
            register
                .leave_application(&leave, &subject("bob"), &application(APP_B))
                .unwrap();
            let withdrawn = register.withdraw_provider_route(
                &route_operator(),
                &tenant_one(),
                &application(APP_B),
                &ProviderRouteId::new("core").unwrap(),
            );
            assert_eq!(withdrawn.is_ok(), has_second);
            let login = if has_second {
                second_core_login(&register, APP_B, "sub-bob-two")
            } else {
                core_login(&register, APP_B, "sub-bob")
            };
            let resumed = register
                .login_session_capability(login, tokens::NOW)
                .unwrap();
            assert_eq!(resumed.class(), SubjectSessionClass::Departure);
        }
    }

    #[test]
    fn a_product_replaces_its_route_and_its_people_still_sign_in() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let session = register.session_anchor(&alice_cap(&register)).unwrap();
        let mut replacement = tokens::route_config(APP_A, "second");
        replacement.client_id = "client-2".to_owned();
        replacement.keys = vec![tokens::ed_pinned("second-key", 33)];
        register
            .register_provider_route(&registry(), &tenant_one(), replacement)
            .unwrap();
        register
            .withdraw_provider_route(
                &registry(),
                &tenant_one(),
                &application(APP_A),
                &ProviderRouteId::new("primary").unwrap(),
            )
            .unwrap();
        let login = || {
            let mut claims = tokens::claims("sub-alice");
            claims["aud"] = serde_json::json!("client-2");
            register
                .verify_provider_login(
                    &application(APP_A),
                    &ProviderRouteId::new("second").unwrap(),
                    &tokens::ed_token(&tokens::ed_header("second-key"), &claims, 33),
                    &login_expectation(),
                )
                .unwrap()
        };
        let signed_in = register
            .login_session_capability(login(), tokens::NOW)
            .unwrap();
        assert_eq!(signed_in.membership(), Some(&membership));
        // The session names the route it used, renews, and is never RataHQ-level.
        let anchor = register.session_anchor(&signed_in).unwrap();
        assert_eq!(
            anchor.sign_in_route.as_ref().unwrap().route.as_str(),
            "second"
        );
        for anchor in [&anchor, &session] {
            let renewed = register.capability_from_anchor(anchor).unwrap();
            assert!(!register.is_ratahq_core_session(&renewed));
        }
        assert!(!register.is_ratahq_core_session(&signed_in));
        register
            .step_up(
                signed_in,
                login(),
                StepUpAction::Leave,
                STEP_UP_STARTED,
                tokens::NOW,
            )
            .unwrap();
    }

    #[test]
    fn an_invitation_records_the_route_it_was_redeemed_through() {
        let mut register = register();
        with_core_and_application_route(&mut register, APP_B);
        let membership = settled_person(&mut register, "bob", APP_B, "user-bob");
        register
            .issue_invitation(&provisioner(), &membership, &secret(1), tokens::NOW)
            .unwrap();
        let redeemed = register
            .redeem_with(&secret(1).expose_once(), APP_B, "sub-bob", tokens::NOW)
            .unwrap();
        let recorded = register
            .binding(&redeemed.binding)
            .unwrap()
            .sign_in_route
            .clone()
            .unwrap();
        assert_eq!(recorded.route.as_str(), "primary");
        let session = register
            .login_session_capability(fresh_login(&register, APP_B, "sub-bob"), tokens::NOW)
            .unwrap();
        assert!(!register.is_ratahq_core_session(&session));
        assert!(
            register
                .login_session_capability(core_login(&register, APP_B, "sub-bob"), tokens::NOW)
                .is_err()
        );
    }

    #[test]
    fn a_recovery_code_session_records_no_route_and_never_counts_as_ratahq_level() {
        let mut register = register();
        with_core_and_application_route(&mut register, APP_B);
        let login = core_login(&register, APP_B, "sub-bob");
        sign_up(&mut register, "bob", login);
        let enrol = |register: &IdentityRegister, login| {
            register.step_up(
                register
                    .login_session_capability(core_login(register, APP_B, "sub-bob"), tokens::NOW)
                    .unwrap(),
                login,
                StepUpAction::RecoveryCodes,
                STEP_UP_STARTED,
                tokens::NOW,
            )
        };
        // Codes are enrolled only through the recorded route.
        assert!(enrol(&register, fresh_login(&register, APP_B, "sub-bob")).is_err());
        let cap = enrol(&register, core_login(&register, APP_B, "sub-bob")).unwrap();
        let material = codes(5);
        register
            .enroll_recovery_codes(&cap, &material, RECOVERY_BEGUN_AT - 100)
            .unwrap();

        let session = register
            .begin_recovery_with_code(&material.expose_once()[0], RECOVERY_BEGUN_AT)
            .unwrap();
        assert!(!register.is_ratahq_core_session(&session));
        let anchor = register.session_anchor(&session).unwrap();
        assert_eq!(anchor.sign_in_route, None);
        let restored = rows_roundtrip(&register);
        let session = restored.capability_from_anchor(&anchor).unwrap();
        assert!(!restored.is_ratahq_core_session(&session));
        // Not even a correctly tagged recovery-code session may name one.
        let mut routed = anchor;
        routed.sign_in_route = Some(SignInRoute {
            route: ProviderRouteId::new("core").unwrap(),
            scope: crate::provider_route::ProviderScope::RataHqCore,
        });
        assert!(
            restored
                .capability_from_anchor(&retagged(&restored, routed))
                .is_err()
        );
    }

    #[test]
    fn a_core_login_is_linked_only_from_a_core_session() {
        let mut register = register();
        with_core_and_application_route(&mut register, APP_B);
        let login = fresh_login(&register, APP_B, "sub-bob");
        let (membership, _) = sign_up(&mut register, "bob", login);
        let session = register
            .login_session_capability(fresh_login(&register, APP_B, "sub-bob"), tokens::NOW)
            .unwrap();
        let cap = register
            .step_up(
                session,
                fresh_login(&register, APP_B, "sub-bob"),
                StepUpAction::Link,
                STEP_UP_STARTED,
                tokens::NOW,
            )
            .unwrap();
        let before = register.register.clone();
        let login = core_login(&register, APP_B, "sub-other");
        // The service asks this first, before it ends the session.
        assert!(!register.sign_in_route_links(&cap, Some(login.sign_in_route())));
        assert!(matches!(
            register
                .link_binding_from_login(&cap, &subject("bob"), login, tokens::NOW)
                .unwrap_err(),
            IdentityError::SubjectMismatch { action: "link", .. }
        ));
        assert_whole_state_eq(&before, &register);

        // An invitation is no way round it, and stays unused.
        register
            .issue_invitation(&provisioner(), &membership, &secret(1), tokens::NOW)
            .unwrap();
        let before = register.register.clone();
        let login = core_login(&register, APP_B, "sub-other");
        assert!(
            register
                .redeem_invitation(&secret(1).expose_once(), login, tokens::NOW)
                .is_err()
        );
        assert_whole_state_eq(&before, &register);
    }

    #[test]
    fn a_core_session_steps_up_and_links_only_at_its_own_level() {
        let mut register = register();
        with_core_and_application_route(&mut register, APP_B);
        let login = core_login(&register, APP_B, "sub-bob");
        sign_up(&mut register, "bob", login);
        let step_up = |register: &IdentityRegister, login| {
            register.step_up(
                register
                    .login_session_capability(core_login(register, APP_B, "sub-bob"), tokens::NOW)
                    .unwrap(),
                login,
                StepUpAction::Link,
                STEP_UP_STARTED,
                tokens::NOW,
            )
        };
        for login in [
            fresh_login(&register, APP_B, "sub-bob-application"),
            core_login(&register, APP_B, "sub-bob-second"),
        ] {
            let cap = step_up(&register, core_login(&register, APP_B, "sub-bob")).unwrap();
            register
                .link_binding_from_login(&cap, &subject("bob"), login, tokens::NOW)
                .unwrap();
        }
        // Bob's own application-route method does not re-prove his core session.
        let login = fresh_login(&register, APP_B, "sub-bob-application");
        assert!(step_up(&register, login).is_err());
        assert!(step_up(&register, core_login(&register, APP_B, "sub-bob-second")).is_ok());
    }

    #[test]
    fn a_merge_carries_the_recorded_route_to_the_rebound_sign_in_method() {
        let mut register = register();
        with_route(&mut register, APP_B);
        settled_person(&mut register, "alice", APP_A, "user-1");
        let login = fresh_login(&register, APP_B, "sub-alias");
        let (_, binding) = sign_up(&mut register, "alias", login);
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        merge(&mut register, BTreeSet::from([binding.clone()]));
        let old = register.binding(&binding).unwrap();
        let rebound = register.binding(old.successor.as_ref().unwrap()).unwrap();
        assert!(old.sign_in_route.is_some());
        assert_eq!(rebound.sign_in_route, old.sign_in_route);
    }
}
