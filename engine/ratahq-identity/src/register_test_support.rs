//! Shared fixtures for the register's test modules: a harness with two registered
//! applications, role and subject capabilities, logins, and the
//! person-building flows every family of commands starts from.

#![allow(clippy::unwrap_used)]

pub(super) use std::collections::{BTreeMap, BTreeSet};

pub(super) use super::*;
pub(super) use crate::domain::{
    AccountNamespace, ActorRef, ApplicationUserId, NamespaceScopeId, NamespaceScopeKind,
    ProviderIssuer, ProviderSubject,
};
pub(super) use crate::event::IdentityActor;
pub(super) use crate::provider_verify::test_tokens as tokens;
pub(super) use crate::subject::{StepUp, StepUpAction, StepUpProof, SubjectSessionClass};

pub(super) const TENANT: &str = "tenant-one";

pub(super) const APP_A: &str = "app-one";

pub(super) const APP_B: &str = "app-two";

pub(super) fn subject(value: &str) -> SubjectId {
    SubjectId::new(value).unwrap()
}

pub(super) fn application(value: &str) -> ApplicationId {
    ApplicationId::new(value).unwrap()
}

pub(super) fn epoch(value: &str) -> ParticipationEpochId {
    ParticipationEpochId::new(value).unwrap()
}

pub(super) fn case(value: &str) -> ResolutionCaseId {
    ResolutionCaseId::new(value).unwrap()
}

pub(super) const TEST_ACTOR_REF: &str = "actor-1";

pub(super) fn test_bootstrap() -> &'static ConstitutionalBootstrap {
    static BOOT: std::sync::OnceLock<ConstitutionalBootstrap> = std::sync::OnceLock::new();
    BOOT.get_or_init(ConstitutionalBootstrap::new)
}

/// Unchecked role mint for role-gate tests. The bootstrap itself refuses
/// `SubjectController`; see `bootstrap_cannot_mint_the_subject_controller_role`.
pub(super) fn mint(role: IdentityActorRole) -> RoleCapability {
    RoleCapability::for_test(role, ActorRef::new(TEST_ACTOR_REF).unwrap())
}

/// A forged subject-controller role capability. Only role-table gates still accept a
/// role capability; every subject command takes a `SubjectCapability` instead.
pub(super) fn controller() -> RoleCapability {
    mint(IdentityActorRole::SubjectController)
}

pub(super) fn provisioner() -> RoleCapability {
    mint(IdentityActorRole::IdentityProvisioner)
}

/// The person-mediated commands, each run with a subject capability minted for exactly
/// the subject/relation the call names (test support: no login), so every test that used
/// to present one universal subject-controller role now presents that person's own
/// capability.
pub(super) trait SubjectActs {
    fn cap_for(
        &self,
        subject: &SubjectId,
        application: Option<&ApplicationId>,
        class: SubjectSessionClass,
    ) -> SubjectCapability;
    fn leave_as(
        &mut self,
        subject: &SubjectId,
        application: &ApplicationId,
    ) -> Result<MembershipId, IdentityError>;
    fn close_departure_as(&mut self, membership: &MembershipId) -> Result<(), IdentityError>;
    fn link_as(
        &mut self,
        subject: &SubjectId,
        application: &ApplicationId,
        authenticated: &AuthenticatedPrincipal,
    ) -> Result<BindingId, IdentityError>;
    fn unlink_as(&mut self, binding: &BindingId) -> Result<(), IdentityError>;
    fn begin_recovery_as(&mut self, subject: &SubjectId) -> Result<(), IdentityError>;
}

impl SubjectActs for IdentityRegister {
    fn cap_for(
        &self,
        subject: &SubjectId,
        application: Option<&ApplicationId>,
        class: SubjectSessionClass,
    ) -> SubjectCapability {
        self.test_subject_capability(subject, application, class)
            .or_else(|_| self.test_subject_capability(subject, None, class))
            .unwrap_or_else(|_| {
                // An unknown person: a capability naming it can only be refused.
                SubjectCapability {
                    role: RoleCapability::subject_controller(
                        ActorRef::new("subject-test-unknown").unwrap(),
                    ),
                    subject: subject.clone(),
                    person_epoch: 0,
                    relation: None,
                    class,
                    authenticated_at: 0,
                    step_up: crate::subject::StepUpProof::TestSupport,
                    origin: crate::subject::SubjectOrigin::TestSupport,
                }
            })
    }

    fn leave_as(
        &mut self,
        subject: &SubjectId,
        application: &ApplicationId,
    ) -> Result<MembershipId, IdentityError> {
        let cap = self.cap_for(subject, Some(application), SubjectSessionClass::Ordinary);
        self.leave_application(&cap, subject, application)
    }

    fn close_departure_as(&mut self, membership: &MembershipId) -> Result<(), IdentityError> {
        let cap = match self.membership(membership) {
            Some(record) => {
                let (subject, application) = (record.subject.clone(), record.application.clone());
                let mut cap =
                    self.cap_for(&subject, Some(&application), SubjectSessionClass::Departure);
                // A terminal relation has left the pair reservation; name it directly.
                if cap.relation.is_none() {
                    cap.relation = Some(SubjectRelation {
                        application,
                        membership: membership.clone(),
                        binding: None,
                        sign_in_route: None,
                        membership_epoch: record.membership_epoch,
                    });
                }
                cap
            }
            None => self.cap_for(
                &SubjectId::new("unknown-subject").unwrap(),
                None,
                SubjectSessionClass::Departure,
            ),
        };
        self.close_departure(&cap, membership)
    }

    fn link_as(
        &mut self,
        subject: &SubjectId,
        application: &ApplicationId,
        authenticated: &AuthenticatedPrincipal,
    ) -> Result<BindingId, IdentityError> {
        let cap = self.cap_for(subject, Some(application), SubjectSessionClass::Ordinary);
        self.link_binding(&cap, subject, application, authenticated)
    }

    fn unlink_as(&mut self, binding: &BindingId) -> Result<(), IdentityError> {
        let owner = self.binding(binding).and_then(|record| {
            self.membership(&record.membership_id)
                .map(|membership| (membership.subject.clone(), membership.application.clone()))
        });
        let cap = match owner {
            Some((subject, application)) => {
                self.cap_for(&subject, Some(&application), SubjectSessionClass::Ordinary)
            }
            None => self.cap_for(
                &SubjectId::new("unknown-subject").unwrap(),
                None,
                SubjectSessionClass::Ordinary,
            ),
        };
        self.unlink_binding(&cap, binding)
    }

    fn begin_recovery_as(&mut self, subject: &SubjectId) -> Result<(), IdentityError> {
        let cap = self.cap_for(subject, None, SubjectSessionClass::RightsRecovery);
        self.begin_recovery(&cap, subject, RECOVERY_BEGUN_AT)
    }
}

/// When test recoveries begin, and the first instant their quarantine allows completion.
pub(super) const RECOVERY_BEGUN_AT: u64 = 1_000;

pub(super) const AFTER_QUARANTINE: u64 =
    RECOVERY_BEGUN_AT + crate::recovery::RECOVERY_QUARANTINE_SECONDS;

/// An adjudicator other than the one that records compromises in these tests (P4: the
/// compromise recorder may not complete the recovery that answers it).
pub(super) fn other_adjudicator() -> RoleCapability {
    RoleCapability::for_test(
        IdentityActorRole::IdentityAdjudicator,
        ActorRef::new("adjudicator-second").unwrap(),
    )
}

pub(super) fn adjudicator() -> RoleCapability {
    mint(IdentityActorRole::IdentityAdjudicator)
}

pub(super) fn policy() -> RoleCapability {
    mint(IdentityActorRole::ConstitutionalPolicyAuthority)
}

pub(super) fn registry() -> RoleCapability {
    mint(IdentityActorRole::TenantAdministrator)
}

pub(super) fn authorized_for(transition: MembershipTransition) -> RoleCapability {
    mint(required_membership_roles(transition)[0])
}

pub(super) struct RegisterHarness {
    pub(super) register: IdentityRegister,
    pub(super) _bootstrap: ConstitutionalBootstrap,
}

impl RegisterHarness {
    pub(super) fn new() -> Self {
        let (mut register, bootstrap) = IdentityRegister::new(
            OperatorPrincipal::new("operator-principal").unwrap(),
            HandleDerivationKey::new("operator-handle-key").unwrap(),
        );
        for app in [APP_A, APP_B] {
            register
                .register_application(
                    &registry(),
                    application(app),
                    TenantId::new(TENANT).unwrap(),
                )
                .unwrap();
        }
        Self {
            register,
            _bootstrap: bootstrap,
        }
    }

    /// Route each ceremony through the authority production uses for it: the verified login
    /// for a provider principal, and operator provisioning for an application-local account.
    pub(super) fn create_or_bind(
        &mut self,
        request: CreateOrBindRequest,
    ) -> Result<CeremonyRecord, IdentityError> {
        if request.authenticated.proof_class() == ProofClass::ProviderAssertion {
            let cap = RoleCapability::subject_controller(
                login_actor_ref(request.authenticated.key(), &request.application).unwrap(),
            );
            return self
                .register
                .preflighted(|register| register.run_create_or_bind(&cap, request));
        }
        self.register.create_or_bind(&provisioner(), request)
    }

    /// A fixture for one person in two applications: the provisioning role joins the person,
    /// and the person links the account into that new membership with its own capability.
    pub(super) fn join_existing(
        &mut self,
        who: &str,
        app: &str,
        user: &str,
    ) -> Result<(MembershipId, BindingId), IdentityError> {
        let membership = self.register.join_application(
            &provisioner(),
            &subject(who),
            &application(app),
            CreationRoute::DirectSignup,
        )?;
        let principal = account_login(&self.register, app, user, ProofClass::ApplicationCredential);
        let binding = self
            .register
            .link_as(&subject(who), &application(app), &principal)?;
        Ok((membership, binding))
    }
}

impl std::ops::Deref for RegisterHarness {
    type Target = IdentityRegister;
    fn deref(&self) -> &Self::Target {
        &self.register
    }
}

impl std::ops::DerefMut for RegisterHarness {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.register
    }
}

/// Every row of the register, as the owning service stores them.
pub(super) fn stored_rows(register: &IdentityRegister) -> Vec<ratahq_state::RowChange> {
    let mut rows = Vec::new();
    register.rows(&mut |row| rows.push(row)).unwrap();
    rows
}

/// Load `rows` the way production does: [`RegisterLoader`] under the register's configured
/// handle-derivation key.
pub(super) fn load_rows(
    register: &IdentityRegister,
    rows: Vec<ratahq_state::RowChange>,
) -> Result<IdentityRegister, IdentityError> {
    let mut loader = RegisterLoader::new(register.handle_key.clone());
    for row in rows {
        loader.accept(row)?;
    }
    loader.finish()
}

/// Whether somebody holds an invitation to `membership`.
pub(super) fn invited_to(register: &IdentityRegister, membership: &MembershipId) -> bool {
    register
        .invitations
        .sorted_iter()
        .any(|(_, invitation)| &invitation.membership == membership)
}

/// The register written to rows and loaded back, as a restart does.
pub(super) fn rows_roundtrip(register: &IdentityRegister) -> IdentityRegister {
    load_rows(register, stored_rows(register)).unwrap()
}

/// Load the register's rows after `patch` edits the decoded value and the tenant column of the
/// one row filed under `collection` and `key`: a stored row tampered with in place.
pub(super) fn load_patched_row(
    register: &IdentityRegister,
    collection: &str,
    key: &str,
    patch: impl FnOnce(&mut serde_json::Value, &mut Option<String>),
) -> Result<IdentityRegister, IdentityError> {
    let mut rows = stored_rows(register);
    let row = rows
        .iter_mut()
        .find(|row| row.collection == collection && row.key == key)
        .unwrap_or_else(|| panic!("no {collection} row {key}"));
    let mut value: serde_json::Value =
        serde_json::from_slice(row.value.as_deref().unwrap()).unwrap();
    patch(&mut value, &mut row.tenant);
    row.value = Some(serde_json::to_vec(&value).unwrap());
    load_rows(register, rows)
}

pub(super) fn restore_patched(
    register: &IdentityRegister,
    patch: impl FnOnce(&mut serde_json::Value),
) -> IdentityRegister {
    let mut snapshot = serde_json::to_value(register).unwrap();
    patch(&mut snapshot);
    IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap()
}

pub(super) fn assert_whole_state_eq(left: &IdentityRegister, right: &IdentityRegister) {
    assert_eq!(left, right);
}

pub(super) fn account_ref(app: &str, user: &str) -> ApplicationAccountRef {
    ApplicationAccountRef::new(
        application(app),
        AccountNamespace::new("local").unwrap(),
        ApplicationUserId::new(user).unwrap(),
        NamespaceVersion::new("v1").unwrap(),
    )
}

/// An application-local account key: the direct-signup route. A key on its own confers
/// nothing; only the register's login mint turns one into an `AuthenticatedPrincipal`.
pub(super) fn account_key(app: &str, user: &str) -> BindingKey {
    BindingKey::ApplicationAccount(account_ref(app, user))
}

/// The application-local login, minted by the register against its registry-consumed
/// `ApplicationId -> TenantId` fact.
pub(super) fn account_login(
    register: &IdentityRegister,
    app: &str,
    user: &str,
    proof: ProofClass,
) -> AuthenticatedPrincipal {
    register
        .authenticate_account_login(
            &provisioner(),
            account_ref(app, user),
            &application(app),
            proof,
        )
        .unwrap()
}

/// A provider login without a token, in the application-scoped namespace the test route
/// declares.
pub(super) fn oauth_login(app: &str, provider_subject: &str) -> AuthenticatedPrincipal {
    let principal = crate::domain::ExternalPrincipalRef::from_route(
        ProviderIssuer::new("issuer.example").unwrap(),
        NamespaceScopeKind::Application,
        NamespaceScopeId::new(app).unwrap(),
        ProviderSubject::new(provider_subject).unwrap(),
        NamespaceVersion::new("v1").unwrap(),
    )
    .unwrap();
    AuthenticatedPrincipal::from_provider_assertion(principal, application(app))
}

/// The key that login reserves, for the resolution-side assertions.
pub(super) fn oauth_key(app: &str, provider_subject: &str) -> BindingKey {
    oauth_login(app, provider_subject).key().clone()
}

pub(super) fn register() -> RegisterHarness {
    RegisterHarness::new()
}

/// Direct signup: create a provisional person plus its first provisional membership.
pub(super) fn direct_signup(
    harness: &mut RegisterHarness,
    who: &str,
    app: &str,
    user: &str,
) -> CeremonyRecord {
    let authenticated = account_login(harness, app, user, ProofClass::ApplicationCredential);
    harness
        .create_or_bind(CreateOrBindRequest {
            authenticated,
            application: application(app),
            route: CreationRoute::DirectSignup,
            branch: CeremonyBranch::CreateProvisionalPerson {
                subject: subject(who),
                participation_epoch: epoch(&format!("epoch-{who}")),
            },
        })
        .unwrap()
}

/// Carry a freshly created provisional person all the way to an active membership.
pub(super) fn activate_person(harness: &mut RegisterHarness, who: &str, membership: &MembershipId) {
    harness
        .activate_participation_epoch(&policy(), &subject(who))
        .unwrap();
    harness
        .canonicalize_person(&adjudicator(), &subject(who), "duplicate-review-complete")
        .unwrap();
    harness
        .transition_membership(
            &controller(),
            membership,
            MembershipTransition::Activate,
            "epoch-activated",
        )
        .unwrap();
}

pub(super) fn settled_person(
    harness: &mut RegisterHarness,
    who: &str,
    app: &str,
    user: &str,
) -> MembershipId {
    let record = direct_signup(harness, who, app, user);
    let membership = record.membership.clone().unwrap();
    activate_person(harness, who, &membership);
    membership
}

/// Two canonical records for one human: `alice` in both applications, `alias` in APP_B
/// only, with `alias` under an open suspected-duplicate case.
pub(super) fn merge_fixture() -> (RegisterHarness, MembershipId, MembershipId, MembershipId) {
    let mut register = register();
    let alice_a = settled_person(&mut register, "alice", APP_A, "user-1");
    let (alice_b, _) = register.join_existing("alice", APP_B, "user-1b").unwrap();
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
    (register, alice_a, alice_b, alias_b)
}

pub(super) fn merge(harness: &mut RegisterHarness, rebind: BTreeSet<BindingId>) -> MergeRecord {
    harness
        .merge_persons(
            &adjudicator(),
            MergeAuthorization {
                case: case("case-merge"),
                continuing: subject("alice"),
                duplicate: subject("alias"),
                rebind,
            },
        )
        .unwrap()
}

/// A departed relation: the membership is `terminated` and its binding `revoked`, so
/// neither holds a reservation and neither is reachable through `pair_reservations` or
/// `key_reservations`. That is exactly the shape in which a key/record identity mismatch
/// escapes every OTHER structural check, which is why the map-key test uses it.
pub(super) fn departed_fixture() -> (RegisterHarness, MembershipId, BindingId) {
    let mut register = register();
    let record = direct_signup(&mut register, "alice", APP_A, "user-1");
    let membership = record.membership.clone().unwrap();
    let binding = record.binding.clone().unwrap();
    activate_person(&mut register, "alice", &membership);
    register
        .leave_as(&subject("alice"), &application(APP_A))
        .unwrap();
    register.close_departure_as(&membership).unwrap();
    (register, membership, binding)
}

pub(super) fn tenant_one() -> TenantId {
    TenantId::new(TENANT).unwrap()
}

pub(super) fn with_route(register: &mut RegisterHarness, app: &str) {
    register
        .register_provider_route(
            &registry(),
            &tenant_one(),
            tokens::route_config(app, "primary"),
        )
        .unwrap();
}

pub(super) fn login_expectation() -> LoginExpectation<'static> {
    LoginExpectation {
        nonce: tokens::NONCE,
        now_unix_seconds: tokens::NOW,
        max_age_seconds: None,
    }
}

/// A real login: an Ed25519-signed ID token verified against the pinned route key.
pub(super) fn verified_login(
    register: &IdentityRegister,
    app: &str,
    sub: &str,
) -> AuthenticatedPrincipal {
    let verified = register
        .verify_provider_login(
            &application(app),
            &ProviderRouteId::new("primary").unwrap(),
            &tokens::valid_ed_token(sub),
            &login_expectation(),
        )
        .unwrap();
    register
        .authenticate_provider_login(verified, tokens::NOW)
        .unwrap()
}

/// A fresh verified login, not yet consumed.
pub(super) fn fresh_login(
    register: &IdentityRegister,
    app: &str,
    sub: &str,
) -> VerifiedProviderLogin {
    register
        .verify_provider_login(
            &application(app),
            &ProviderRouteId::new("primary").unwrap(),
            &tokens::valid_ed_token(sub),
            &login_expectation(),
        )
        .unwrap()
}

/// Alice signs up through her own verified login and is settled to an active membership.
pub(super) fn login_settled_alice(register: &mut RegisterHarness) -> MembershipId {
    with_route(register, APP_A);
    let login = fresh_login(register, APP_A, "sub-alice");
    let record = register
        .create_or_bind_from_login(
            login,
            tokens::NOW,
            CreationRoute::Oauth,
            CeremonyBranch::CreateProvisionalPerson {
                subject: subject("alice"),
                participation_epoch: epoch("epoch-alice"),
            },
        )
        .unwrap();
    let membership = record.membership.unwrap();
    activate_person(register, "alice", &membership);
    membership
}

/// Alice's ordinary session capability, minted from her verified login.
pub(super) fn alice_cap(register: &IdentityRegister) -> SubjectCapability {
    let cap = register
        .login_session_capability(fresh_login(register, APP_A, "sub-alice"), tokens::NOW)
        .unwrap();
    assert_eq!(cap.class(), SubjectSessionClass::Ordinary);
    cap
}

/// The step-up transaction started a minute before [`tokens::NOW`]; the test token's
/// `auth_time` is `NOW - 10`.
pub(super) const STEP_UP_STARTED: u64 = tokens::NOW - 60;

/// Step a departure capability up again with alice's account (the leave consumed its own).
pub(super) fn step_up_departure(
    register: &IdentityRegister,
    departure: SubjectCapability,
) -> SubjectCapability {
    register
        .step_up(
            departure,
            fresh_login(register, APP_A, "sub-alice"),
            crate::subject::StepUpAction::Leave,
            STEP_UP_STARTED,
            tokens::NOW,
        )
        .unwrap()
}

/// Alice's login capability, stepped up for `action` with a fresh login (P3).
pub(super) fn alice_stepped_up(
    register: &IdentityRegister,
    action: crate::subject::StepUpAction,
) -> SubjectCapability {
    register
        .step_up(
            alice_cap(register),
            fresh_login(register, APP_A, "sub-alice"),
            action,
            STEP_UP_STARTED,
            tokens::NOW,
        )
        .unwrap()
}

impl RegisterHarness {
    /// Verify a fresh login, then redeem with it (two steps: the borrow checker cannot
    /// verify against the register while redeeming into it).
    pub(super) fn redeem_with(
        &mut self,
        invitation: &str,
        app: &str,
        sub: &str,
        now: u64,
    ) -> Result<crate::invitation::InvitationRedemption, IdentityError> {
        let login = fresh_login(&self.register, app, sub);
        self.register.redeem_invitation(invitation, login, now)
    }
}

pub(super) fn secret(byte: u8) -> crate::invitation::InvitationSecret {
    crate::invitation::InvitationSecret::from_csprng_bytes([byte; 32])
}

/// An invitation to `membership` that is still outstanding, whether or not one could be issued.
pub(super) fn outstanding_invitation(
    register: &mut IdentityRegister,
    membership: &MembershipId,
    seed: u8,
) {
    let application = register.membership(membership).unwrap().application.clone();
    register.invitations.insert(
        secret(seed).verifier(),
        InvitationRecord {
            membership: membership.clone(),
            application,
            issued_at: tokens::NOW,
            expires_at: tokens::NOW + crate::invitation::INVITATION_TTL_SECONDS,
        },
    );
}

/// The sign-in an invitation let in to `membership`, whether or not it was the first one there.
/// Only a first one is invited; a split ends every such sign-in all the same.
pub(super) fn let_in_by_invitation(
    register: &mut IdentityRegister,
    membership: &MembershipId,
    app: &str,
    sub: &str,
) -> BindingId {
    let login = fresh_login(register, app, sub);
    register
        .test_let_in_by_invitation(membership, login)
        .unwrap()
}

/// Bob is provisioned (account login only) in APP_A, with a route for APP_A.
pub(super) fn provisioned_bob(register: &mut RegisterHarness) -> MembershipId {
    with_route(register, APP_A);
    settled_person(register, "bob", APP_A, "user-bob")
}

/// A login of `sub` through APP_A's route whose claims `change` adjusts.
pub(super) fn login_with(
    register: &IdentityRegister,
    sub: &str,
    change: impl FnOnce(&mut serde_json::Value),
) -> VerifiedProviderLogin {
    let mut claims = tokens::claims(sub);
    change(&mut claims);
    register
        .verify_provider_login(
            &application(APP_A),
            &ProviderRouteId::new("primary").unwrap(),
            &tokens::ed_token(&tokens::ed_header(tokens::ED_KID), &claims, 7),
            &login_expectation(),
        )
        .unwrap()
}

/// A second person who signs up through APP_A's (already registered) route.
pub(super) fn login_settled(register: &mut RegisterHarness, who: &str, sub: &str) -> MembershipId {
    let login = fresh_login(register, APP_A, sub);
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
    membership
}

pub(super) fn step_up_required(action: &'static str) -> IdentityError {
    IdentityError::SubjectStepUpRequired { action }
}

pub(super) fn alice_binding(register: &IdentityRegister, membership: &MembershipId) -> BindingId {
    register
        .bindings
        .sorted_iter()
        .map(|(_, binding)| binding)
        .find(|binding| {
            &binding.membership_id == membership && binding.state == BindingState::Active
        })
        .unwrap()
        .binding_id
        .clone()
}

/// Alice links a second provider account (`sub-alice-second`) with a link step-up.
pub(super) fn alice_links_second(register: &mut RegisterHarness) -> BindingId {
    let cap = alice_stepped_up(register, StepUpAction::Link);
    let second = fresh_login(register, APP_A, "sub-alice-second");
    register
        .link_binding_from_login(&cap, &subject("alice"), second, tokens::NOW)
        .unwrap()
}

pub(super) fn codes(seed: u8) -> crate::recovery::RecoveryCodeMaterial {
    crate::recovery::RecoveryCodeMaterial::from_csprng_bytes(
        (0..crate::recovery::RECOVERY_CODES_PER_SET)
            .map(|index| {
                let mut code = [seed; 32];
                code[0] = index as u8;
                // Secret bytes in a pattern no lookup encoding contains.
                for (offset, byte) in code[16..].iter_mut().enumerate() {
                    *byte = 0xC3 ^ seed ^ (offset as u8 * 17) ^ (index as u8 * 5);
                }
                code
            })
            .collect(),
    )
    .unwrap()
}

/// Alice enrols a code set with a `recovery-codes` step-up; returns the shown codes.
pub(super) fn alice_enrols(register: &mut RegisterHarness, seed: u8) -> Vec<String> {
    let cap = alice_stepped_up(register, StepUpAction::RecoveryCodes);
    let material = codes(seed);
    register
        .enroll_recovery_codes(&cap, &material, RECOVERY_BEGUN_AT - 100)
        .unwrap();
    material.expose_once()
}

pub(super) fn recovery_refused() -> IdentityError {
    IdentityError::RecoveryRefused {
        reason: "the recovery code is not usable",
    }
}

/// Journal `count` facts that touch no person, membership, binding or recovery set.
pub(super) fn flood_journal(register: &mut IdentityRegister, count: usize) {
    let proposer = ActorRef::new("proposer-flood").unwrap();
    let flood_case = case("case-flood");
    for index in 0..count {
        let proposal = format!("proposal-{index}");
        register
            .record_dual_control_approval(
                &adjudicator(),
                crate::DualControlApproval {
                    proposal: &proposal,
                    action: "merge",
                    case: Some(&flood_case),
                    proposer: &proposer,
                    proposer_reason_class: "flood",
                },
                "flood",
            )
            .unwrap();
    }
}

/// The register's serialized form edited and rehydrated through the shared structural checks:
/// forged content that only revalidation stands between and a register.
pub(super) fn restore_forged(
    register: &IdentityRegister,
    patch: impl FnOnce(&mut serde_json::Value),
) -> Result<IdentityRegister, IdentityError> {
    let mut snapshot = serde_json::to_value(register).unwrap();
    patch(&mut snapshot);
    IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap())
}

/// Shown recovery codes with the membership they recover.
pub(super) type ShownCodes = Vec<(Vec<String>, MembershipId)>;

/// Twenty-four people across both applications: second memberships, departures and rejoins,
/// linked provider accounts and enrolled recovery-code sets.
pub(super) fn generated_register() -> (RegisterHarness, ShownCodes) {
    let mut register = register();
    let mut shown_codes = Vec::new();
    for index in 0..24 {
        let who = format!("person-{index:02}");
        let (home, other) = if index % 2 == 0 {
            (APP_A, APP_B)
        } else {
            (APP_B, APP_A)
        };
        let membership = settled_person(&mut register, &who, home, &format!("user-{index}"));
        if index % 3 == 0 {
            register
                .join_existing(&who, other, &format!("user-{index}-other"))
                .unwrap();
        }
        if index % 4 == 0 {
            register
                .leave_as(&subject(&who), &application(home))
                .unwrap();
            register.close_departure_as(&membership).unwrap();
            register
                .join_existing(&who, home, &format!("user-{index}"))
                .unwrap();
        }
        if index % 5 == 0 {
            let principal = oauth_login(home, &format!("provider-{index}"));
            register
                .link_as(&subject(&who), &application(home), &principal)
                .unwrap();
        }
        // Of those with one membership: codes saved there count for the whole person.
        if index % 6 == 1 {
            let cap = register.cap_for(
                &subject(&who),
                Some(&application(home)),
                SubjectSessionClass::Ordinary,
            );
            let material = codes(index as u8);
            register
                .enroll_recovery_codes(&cap, &material, RECOVERY_BEGUN_AT)
                .unwrap();
            shown_codes.push((material.expose_once(), cap.membership().unwrap().clone()));
        }
    }
    (register, shown_codes)
}

/// [`generated_register`] plus one of every remaining stored entity: a provider route, an
/// outstanding invitation, a merge with its split, a compromise and a begun recovery attempt.
pub(super) fn rich_register() -> RegisterHarness {
    let (mut register, shown_codes) = generated_register();
    // The Ed25519 key only: the test RSA key is generated per process, so its modulus would
    // make the stored bytes differ between runs.
    let mut route = tokens::route_config(APP_A, "primary");
    route
        .keys
        .retain(|key| matches!(key, crate::provider_route::PinnedKey::Okp { .. }));
    register
        .register_provider_route(&registry(), &tenant_one(), route)
        .unwrap();
    let alice_a = settled_person(&mut register, "alice", APP_A, "user-1");
    let (alice_b, _) = register.join_existing("alice", APP_B, "user-1b").unwrap();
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
    merge(&mut register, BTreeSet::new());
    register
        .split_merge(
            &adjudicator(),
            SplitAuthorization {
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
            },
        )
        .unwrap();
    register
        .issue_invitation(&provisioner(), &alice_a, &secret(9), tokens::NOW)
        .unwrap();
    let (shown, _) = &shown_codes[0];
    register
        .record_compromise(&adjudicator(), &subject("person-01"), "account-takeover")
        .unwrap();
    register
        .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
        .unwrap();
    register
}

pub(super) fn refused_with(result: Result<IdentityRegister, IdentityError>, fragment: &str) {
    match result {
        Err(IdentityError::RestoreInvariantViolated { detail }) => {
            assert!(detail.contains(fragment), "{detail}");
        }
        other => panic!("expected a restore refusal naming {fragment:?}, got {other:?}"),
    }
}

pub(super) const CORE_CLIENT: &str = "core-client";

/// Who changes routes in the RataHQ application.
pub(super) fn route_operator() -> RoleCapability {
    policy()
}

/// Give `app` a RataHQ-level route `core` and an application route `primary`: one issuer,
/// two client ids, two key sets.
pub(super) fn with_core_and_application_route(register: &mut RegisterHarness, app: &str) {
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
pub(super) fn core_login(
    register: &IdentityRegister,
    app: &str,
    sub: &str,
) -> VerifiedProviderLogin {
    core_login_at(register, app, sub, tokens::NOW)
}

/// [`core_login`] at a later time.
pub(super) fn core_login_at(
    register: &IdentityRegister,
    app: &str,
    sub: &str,
    now: u64,
) -> VerifiedProviderLogin {
    let mut claims = tokens::claims(sub);
    claims["aud"] = serde_json::json!(CORE_CLIENT);
    claims["iat"] = serde_json::json!(now - 5);
    claims["exp"] = serde_json::json!(now + 300);
    claims["auth_time"] = serde_json::json!(now - 10);
    register
        .verify_provider_login(
            &application(app),
            &ProviderRouteId::new("core").unwrap(),
            &tokens::ed_token(&tokens::ed_header("core-key"), &claims, 22),
            &LoginExpectation {
                now_unix_seconds: now,
                ..login_expectation()
            },
        )
        .unwrap()
}

/// `who` signs up with `login` and is settled to an active membership.
pub(super) fn sign_up(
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
pub(super) fn unclaimed(register: &mut RegisterHarness) -> MembershipId {
    let capability = test_bootstrap().grant_enrolment(
        tenant_one(),
        application(APP_A),
        ActorRef::new(TEST_ACTOR_REF).unwrap(),
        crate::capability::EnrolmentOrigin::Workload,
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

pub(super) const ORIGIN: &str = "https://me.example";

pub(super) fn device(seed: u8) -> ratahq_test_idp::passkey::SoftwarePasskey {
    ratahq_test_idp::passkey::SoftwarePasskey::new(ORIGIN, seed)
}

pub(super) fn new_passkey(
    device: &mut ratahq_test_idp::passkey::SoftwarePasskey,
    handle: [u8; 16],
) -> ratahq_passkey::NewPasskey {
    let site = ratahq_passkey::PasskeySite::new(ORIGIN).unwrap();
    let (options, pending) = site.start_adding(handle, "RataHQ account", &[]).unwrap();
    site.finish_adding(pending, &device.create(&options))
        .unwrap()
}

/// The session of `login`'s person, ready to link an account: they have saved recovery codes
/// and a passkey, both made through this sign-in, and confirmed linking `account` with that
/// passkey.
pub(super) fn ready_to_link(
    register: &mut IdentityRegister,
    login: impl Fn(&IdentityRegister) -> VerifiedProviderLogin,
    account: &MembershipId,
) -> SubjectCapability {
    let session = |register: &IdentityRegister, action, now| {
        let mut cap = register
            .login_session_capability(login(register), now)
            .unwrap();
        cap.step_up = StepUpProof::Fresh(StepUp {
            action,
            authenticated_at: now,
            passkey: None,
            account: None,
        });
        cap
    };
    let now = login(register).verified_at;
    let mut cap = session(register, StepUpAction::RecoveryCodes, now);
    // The codes and the passkey differ between people.
    let seed = cap
        .subject
        .as_str()
        .bytes()
        .fold(0_u8, |seed, byte| seed.wrapping_mul(31).wrapping_add(byte));
    if !register
        .recovery_codes
        .contains_key(cap.membership().unwrap())
    {
        register
            .enroll_recovery_codes(&cap, &codes(seed), now)
            .unwrap();
    }
    if !register.has_passkeys(&cap.subject, now) {
        let adds = session(register, StepUpAction::AddPasskey, now);
        let new = new_passkey(&mut device(seed), [seed; 16]);
        register
            .add_passkey_when(true, &adds, &new, "phone", now)
            .unwrap();
    }
    let passkey = register
        .passkeys
        .get(&cap.subject)
        .and_then(|set| set.passkeys.keys().next())
        .copied();
    cap.step_up = StepUpProof::Fresh(StepUp {
        action: StepUpAction::LinkAccount,
        authenticated_at: now,
        passkey,
        account: membership_ordinal(account),
    });
    cap
}

/// [`ready_to_link`] for tests of what follows a link: `cap` without a passkey, whose person
/// can be merged into somebody else.
pub(super) fn confirmed_to_link(
    register: &mut IdentityRegister,
    cap: SubjectCapability,
) -> SubjectCapability {
    register.test_confirmed_to_link(cap, tokens::NOW).unwrap()
}
