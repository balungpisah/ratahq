//! End-to-end journeys across the whole crate, driven only through its public API.
//!
//! The unit suites prove each module's rules in isolation. These journeys prove that the
//! modules compose the way the contract describes: a provider assertion becomes declared
//! control facts, those facts become a session, revocation propagates to that session, and
//! recovery revokes and bounds rather than restoring or upgrading anything.

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};

use ratahq_authn::{
    AdapterSigner, ApplicationId, AssuranceCatalog, AssuranceProfile, AssuranceProfileId,
    AuthenticationFact, AuthnError, AuthnEventKind, CeremonyId, CredentialHandle, FactorClass,
    IssuedSession, PROVIDER_ASSERTION_SCHEMA_VERSION, ProviderAssertion, ProviderIssuerId,
    ProviderNamespaceId, ProviderRoute, ProviderRouteRegistry, ProviderRouteWire,
    ProviderVerificationOutcome, RecoveryAttemptId, RecoveryCeremony, RecoveryFactor,
    RecoveryPolicy, RevocationCause, SessionAuthority, SessionId, SessionRejection, SessionSigner,
    SessionVerificationKey, SigningKeyId, StepUpBoundary, SubjectBinding, TenantId, UnixSeconds,
};
use ratahq_engine::SubjectId;
use sha2::{Digest, Sha256};

const APPLICATION: &str = "app.membership-console";
const TENANT: &str = "tenant.singleton";
const ISSUER: &str = "issuer.first-party-relying-party";
const NAMESPACE_PASSKEY: &str = "namespace.first-party";
const NAMESPACE_RECOVERY: &str = "namespace.recovery";
const PROFILE_PASSKEY: &str = "assurance.passkey-verified.v1";
const PROFILE_RECOVERY: &str = "assurance.recovery-bounded.v1";
/// The weakest declared profile. It exists so a recovery whose factors established no user
/// verification has an honest place to land instead of being restored under a profile whose
/// `requires_user_verification` it never met.
const PROFILE_RECOVERY_PRESENCE: &str = "assurance.recovery-presence.v1";
const KEY_ID: &str = "session-signing-key.v1";
/// The deployment's declared window for spending a ceremony's evidence on a session.
const MAX_FACT_AGE_SECONDS: u64 = 300;
const EVIDENCE_DIGEST: &str =
    "sha256:2222222222222222222222222222222222222222222222222222222222222222";

const AUTHENTICATED_AT: UnixSeconds = UnixSeconds::new(1_000);
const ISSUE_AT: UnixSeconds = UnixSeconds::new(1_010);

fn application() -> ApplicationId {
    ApplicationId::new(APPLICATION).unwrap()
}

fn tenant() -> TenantId {
    TenantId::new(TENANT).unwrap()
}

fn namespace(value: &str) -> ProviderNamespaceId {
    ProviderNamespaceId::new(value).unwrap()
}

fn profile_id(value: &str) -> AssuranceProfileId {
    AssuranceProfileId::new(value).unwrap()
}

fn catalog() -> AssuranceCatalog {
    let passkey = AssuranceProfile {
        profile: profile_id(PROFILE_PASSKEY),
        factor_class: FactorClass::Passkey,
        permitted_provider_namespaces: BTreeSet::from([namespace(NAMESPACE_PASSKEY)]),
        requires_user_verification: true,
        absolute_session_lifetime_seconds: 3_600,
        idle_session_lifetime_seconds: 900,
        rank: 30,
        step_up_boundaries: BTreeSet::from([StepUpBoundary::Export]),
    };
    let recovery = AssuranceProfile {
        profile: profile_id(PROFILE_RECOVERY),
        factor_class: FactorClass::RecoveryCredential,
        permitted_provider_namespaces: BTreeSet::from([namespace(NAMESPACE_RECOVERY)]),
        requires_user_verification: true,
        absolute_session_lifetime_seconds: 600,
        idle_session_lifetime_seconds: 300,
        rank: 10,
        step_up_boundaries: BTreeSet::from([
            StepUpBoundary::Export,
            StepUpBoundary::ExternalAccountBinding,
            StepUpBoundary::CredentialManagement,
            StepUpBoundary::RecoveryChange,
        ]),
    };
    let recovery_presence = AssuranceProfile {
        profile: profile_id(PROFILE_RECOVERY_PRESENCE),
        factor_class: FactorClass::RecoveryCredential,
        permitted_provider_namespaces: BTreeSet::from([namespace(NAMESPACE_RECOVERY)]),
        requires_user_verification: false,
        absolute_session_lifetime_seconds: 300,
        idle_session_lifetime_seconds: 150,
        rank: 5,
        step_up_boundaries: BTreeSet::from([
            StepUpBoundary::Export,
            StepUpBoundary::ExternalAccountBinding,
            StepUpBoundary::CredentialManagement,
            StepUpBoundary::RecoveryChange,
        ]),
    };
    AssuranceCatalog::new(
        BTreeMap::from([
            (profile_id(PROFILE_PASSKEY), passkey),
            (profile_id(PROFILE_RECOVERY), recovery),
            (profile_id(PROFILE_RECOVERY_PRESENCE), recovery_presence),
        ]),
        profile_id(PROFILE_RECOVERY),
    )
    .unwrap()
}

fn route() -> ProviderRoute {
    let adapter = adapter_signer();
    ProviderRoute::new(ProviderRouteWire {
        provider_namespace: namespace(NAMESPACE_PASSKEY),
        issuer: ProviderIssuerId::new(ISSUER).unwrap(),
        application: application(),
        tenant: tenant(),
        audience: application(),
        permitted_factor_classes: BTreeSet::from([FactorClass::Passkey]),
        require_user_verification: true,
        max_assertion_age_seconds: 120,
        accepted_clock_skew_seconds: 5,
        adapter_verifying_key_hex: adapter.verifying_key_hex(),
    })
    .unwrap()
}

fn adapter_signer() -> AdapterSigner {
    AdapterSigner::from_custody_secret([4u8; 32])
}

fn assertion(ceremony: &str, credential: &str) -> ProviderAssertion {
    ProviderAssertion {
        schema_version: PROVIDER_ASSERTION_SCHEMA_VERSION.to_owned(),
        provider_namespace: namespace(NAMESPACE_PASSKEY),
        issuer: ProviderIssuerId::new(ISSUER).unwrap(),
        application: application(),
        tenant: tenant(),
        audience: application(),
        factor_class: FactorClass::Passkey,
        ceremony: CeremonyId::new(ceremony).unwrap(),
        credential_handle: CredentialHandle::new(credential).unwrap(),
        authenticated_at: AUTHENTICATED_AT,
        assertion_expiry: UnixSeconds::new(1_300),
        user_presence: true,
        user_verification: true,
        verification_outcome: ProviderVerificationOutcome::VerifiedByExternalVerifier,
        verifier_evidence_digest: EVIDENCE_DIGEST.to_owned(),
    }
}

fn binding(subject: &str) -> SubjectBinding {
    SubjectBinding::new(SubjectId::new(subject).unwrap(), application())
}

fn signer() -> SessionSigner {
    let secret: [u8; 32] = Sha256::digest(b"journey-custody-secret").into();
    SessionSigner::from_custody_secret(secret, SigningKeyId::new(KEY_ID).unwrap())
}

fn authority(signer: &SessionSigner) -> SessionAuthority {
    let key = SessionVerificationKey::from_configured_hex(
        &signer.verification_key_hex(),
        SigningKeyId::new(KEY_ID).unwrap(),
    )
    .unwrap();
    SessionAuthority::new(
        key,
        catalog(),
        MAX_FACT_AGE_SECONDS,
        ProviderRouteRegistry::from_iter([route()]),
    )
    .unwrap()
}

/// The whole deployment, as a caller of this crate would hold it: one authority owning every
/// piece of live state, and the custody signer that matches its configured key.
struct Journey {
    authority: SessionAuthority,
    signer: SessionSigner,
}

impl Journey {
    fn new() -> Self {
        let signer = signer();
        Self {
            authority: authority(&signer),
            signer,
        }
    }

    fn login(&mut self, subject: &str, ceremony: &str, id_byte: u8) -> IssuedSession {
        let fact = self.authenticate(subject, ceremony);
        self.issue(&fact, id_byte, ISSUE_AT)
    }

    fn authenticate(&self, subject: &str, ceremony: &str) -> AuthenticationFact {
        let route = route();
        let adapter = adapter_signer();
        let assertion = assertion(ceremony, "credential.aaa-001");
        let signature = adapter.sign_assertion(&assertion);
        let verified = route.accept(&assertion, &signature, ISSUE_AT).unwrap();
        AuthenticationFact::from_verified_assertion(
            verified,
            &binding(subject),
            &self.authority,
            &profile_id(PROFILE_PASSKEY),
        )
        .unwrap()
    }

    fn recovery_passkey_assertion(
        &self,
        ceremony: &str,
        at: UnixSeconds,
    ) -> ratahq_authn::VerifiedProviderAssertion {
        let route = route();
        let adapter = adapter_signer();
        let mut assertion = assertion(ceremony, "credential.recovery-passkey");
        assertion.authenticated_at = at;
        assertion.assertion_expiry = UnixSeconds::new(at.as_u64() + 10_000);
        let signature = adapter.sign_assertion(&assertion);
        route.accept(&assertion, &signature, at).unwrap()
    }
    fn enroll_recovery_passkey(&mut self, subject: &str, at: UnixSeconds) {
        self.authority
            .enroll_recovery_passkey(
                &binding(subject),
                namespace(NAMESPACE_PASSKEY),
                ProviderIssuerId::new(ISSUER).unwrap(),
                CredentialHandle::new("credential.recovery-passkey").unwrap(),
                at,
            )
            .unwrap();
    }

    fn challenge_recovery(
        &mut self,
        ceremony: &RecoveryCeremony,
        attempt: &mut ratahq_authn::RecoveryAttempt,
        factors: BTreeSet<RecoveryFactor>,
        at: UnixSeconds,
    ) {
        let passkey = if factors.contains(&RecoveryFactor::AdditionalPasskey) {
            Some(self.recovery_passkey_assertion("recovery.passkey.journey", at))
        } else {
            None
        };
        ceremony
            .challenge_factors(attempt, factors, passkey, &mut self.authority, at)
            .unwrap();
    }

    fn issue(&mut self, fact: &AuthenticationFact, id_byte: u8, at: UnixSeconds) -> IssuedSession {
        self.try_issue(fact, id_byte, at).unwrap()
    }

    fn try_issue(
        &mut self,
        fact: &AuthenticationFact,
        id_byte: u8,
        at: UnixSeconds,
    ) -> Result<IssuedSession, AuthnError> {
        self.authority.issue(
            &self.signer,
            fact,
            SessionId::from_csprng_bytes([id_byte; 32]),
            at,
        )
    }

    fn verify(
        &mut self,
        issued: &IssuedSession,
        at: u64,
    ) -> Result<ratahq_authn::VerifiedSession, SessionRejection> {
        self.authority
            .verify(&issued.session_id, UnixSeconds::new(at))
    }
}

#[test]
fn the_login_journey_turns_a_verified_assertion_into_declared_control_facts_and_a_session() {
    let mut journey = Journey::new();
    let fact = journey.authenticate("canonical-subject-0001", "ceremony.0001");

    // What the login proved: control facts only.
    assert_eq!(fact.control_facts().len(), 3);
    assert_eq!(fact.factor_class(), FactorClass::Passkey);
    assert_eq!(fact.assurance_profile().as_str(), PROFILE_PASSKEY);
    assert!(!fact.is_recovery_established());
    let encoded = serde_json::to_string(&fact).unwrap();
    assert!(!encoded.contains("canonical-subject-0001"));

    let issued = journey.issue(&fact, 0x01, ISSUE_AT);
    let verified = journey.verify(&issued, 1_100).unwrap();
    assert_eq!(verified.subject_binding(), fact.subject_binding());
    assert_eq!(verified.assurance_profile().as_str(), PROFILE_PASSKEY);
    assert_eq!(
        verified.claim().authentication_fact_digest,
        fact.digest(),
        "the session names the exact fact that issued it"
    );
    assert_eq!(
        journey.authority.journal().kinds(),
        vec![
            AuthnEventKind::SessionIssued,
            AuthnEventKind::SessionVerified
        ]
    );
}

#[test]
fn the_revocation_journey_propagates_to_one_session_and_to_a_whole_family() {
    let mut journey = Journey::new();
    let one = journey.login("canonical-subject-0001", "ceremony.0001", 0x11);
    let two = journey.login("canonical-subject-0001", "ceremony.0002", 0x12);
    let other_subject = {
        let fact = journey.authenticate("canonical-subject-0002", "ceremony.0003");
        journey.issue(&fact, 0x13, ISSUE_AT)
    };

    // One session: revoked, and only that one.
    journey.authority.revoke_session(
        &one.verifier,
        RevocationCause::Logout,
        UnixSeconds::new(1_050),
    );
    assert_eq!(
        journey.verify(&one, 1_060).unwrap_err(),
        SessionRejection::Revoked(RevocationCause::Logout)
    );
    assert!(journey.verify(&two, 1_060).is_ok());

    // The whole binding family: one epoch bump displaces every session of that subject and
    // leaves another subject's session alone.
    let binding = binding("canonical-subject-0001");
    journey.authority.revoke_binding_family(
        &application(),
        binding.handle(),
        RevocationCause::LogoutAll,
        UnixSeconds::new(1_070),
    );
    assert_eq!(
        journey.verify(&two, 1_080).unwrap_err(),
        SessionRejection::EpochDisplaced
    );
    assert!(journey.verify(&other_subject, 1_080).is_ok());

    // And the application family displaces everyone.
    journey.authority.revoke_application_family(
        &application(),
        RevocationCause::ApplicationSuspension,
        UnixSeconds::new(1_090),
    );
    assert_eq!(
        journey.verify(&other_subject, 1_100).unwrap_err(),
        SessionRejection::EpochDisplaced
    );
}

#[test]
fn the_recovery_journey_revokes_existing_sessions_and_refuses_an_assurance_upgrade() {
    let mut journey = Journey::new();
    let pre_recovery = journey.login("canonical-subject-0001", "ceremony.0001", 0x21);
    assert!(journey.verify(&pre_recovery, 1_050).is_ok());

    let mut ceremony = RecoveryCeremony::new(
        RecoveryPolicy {
            quarantine_delay_seconds: 300,
            required_independent_factors: 2,
            recovery_namespace: namespace(NAMESPACE_RECOVERY),
        },
        catalog(),
    )
    .unwrap();
    journey.enroll_recovery_passkey("canonical-subject-0001", UnixSeconds::new(1_999));
    let binding = binding("canonical-subject-0001");
    let mut attempt = ceremony
        .open(
            RecoveryAttemptId::new("recovery.0001").unwrap(),
            &binding,
            tenant(),
            profile_id(PROFILE_PASSKEY),
            &mut journey.authority,
            UnixSeconds::new(2_000),
        )
        .unwrap();
    journey.challenge_recovery(
        &ceremony,
        &mut attempt,
        BTreeSet::from([
            RecoveryFactor::AdditionalPasskey,
            RecoveryFactor::PreEnrolledRecoveryCode,
        ]),
        UnixSeconds::new(2_010),
    );
    ceremony
        .quarantine(
            &mut attempt,
            &mut journey.authority,
            UnixSeconds::new(2_020),
        )
        .unwrap();

    // Recovery revoked the pre-recovery session.
    assert_eq!(
        journey.verify(&pre_recovery, 2_030).unwrap_err(),
        SessionRejection::EpochDisplaced
    );

    // Restoring at the pre-recovery strength is refused, not clamped.
    assert!(matches!(
        ceremony
            .restore_control(
                &mut attempt,
                &binding,
                profile_id(PROFILE_PASSKEY),
                CeremonyId::new("ceremony.recovery-1").unwrap(),
                &mut journey.authority,
                UnixSeconds::new(2_400),
            )
            .unwrap_err(),
        AuthnError::RecoveryRefused { .. }
    ));

    // The bounded profile succeeds, and its session is bounded too.
    let restored = ceremony
        .restore_control(
            &mut attempt,
            &binding,
            profile_id(PROFILE_RECOVERY),
            CeremonyId::new("ceremony.recovery-1").unwrap(),
            &mut journey.authority,
            UnixSeconds::new(2_400),
        )
        .unwrap();
    assert!(restored.is_recovery_established());
    let recovered_session = journey.issue(&restored, 0x22, UnixSeconds::new(2_400));
    assert_eq!(
        recovered_session.claim.assurance_profile.as_str(),
        PROFILE_RECOVERY
    );
    assert_eq!(
        recovered_session.claim.absolute_expiry,
        UnixSeconds::new(3_000)
    );
    assert!(journey.verify(&recovered_session, 2_500).is_ok());
    assert!(journey.verify(&pre_recovery, 2_500).is_err());
}

#[test]
fn the_compromise_journey_revokes_the_named_session_and_the_subjects_whole_family() {
    let mut journey = Journey::new();
    let stolen = journey.login("canonical-subject-0001", "ceremony.0001", 0x31);
    let sibling = journey.login("canonical-subject-0001", "ceremony.0002", 0x32);
    let binding = binding("canonical-subject-0001");

    journey.authority.record_compromise(
        &application(),
        binding.handle(),
        Some(&stolen.verifier),
        UnixSeconds::new(1_050),
    );
    assert_eq!(
        journey.verify(&stolen, 1_060).unwrap_err(),
        SessionRejection::Revoked(RevocationCause::CredentialCompromise)
    );
    assert_eq!(
        journey.verify(&sibling, 1_060).unwrap_err(),
        SessionRejection::EpochDisplaced
    );
    // A fresh login after the compromise works and carries the advanced epoch.
    let fresh = journey.login("canonical-subject-0001", "ceremony.0003", 0x33);
    assert_eq!(fresh.claim.binding_epoch.as_u64(), 1);
    assert!(journey.verify(&fresh, 1_060).is_ok());
}

#[test]
fn a_recovered_session_still_faces_every_step_up_boundary_it_did_not_earn() {
    // A real recovery, end to end: the subject holds a strong passkey session, recovers with
    // non-user-verifying factors, and the recovered session must be bounded to the recovery
    // profile — revoking the old session, refusing an upgrade, asserting no user verification
    // it did not establish, and still facing every step-up boundary it did not earn.
    let mut journey = Journey::new();
    let pre_recovery = journey.login("canonical-subject-0001", "ceremony.0001", 0x51);
    assert!(journey.verify(&pre_recovery, 1_050).is_ok());

    let mut ceremony = RecoveryCeremony::new(
        RecoveryPolicy {
            quarantine_delay_seconds: 300,
            required_independent_factors: 2,
            recovery_namespace: namespace(NAMESPACE_RECOVERY),
        },
        catalog(),
    )
    .unwrap();
    let binding = binding("canonical-subject-0001");
    let mut attempt = ceremony
        .open(
            RecoveryAttemptId::new("recovery.0051").unwrap(),
            &binding,
            tenant(),
            profile_id(PROFILE_PASSKEY),
            &mut journey.authority,
            UnixSeconds::new(2_000),
        )
        .unwrap();
    journey.challenge_recovery(
        &ceremony,
        &mut attempt,
        BTreeSet::from([
            RecoveryFactor::PreEnrolledRecoveryCode,
            RecoveryFactor::DelayedManualReview,
        ]),
        UnixSeconds::new(2_010),
    );
    ceremony
        .quarantine(
            &mut attempt,
            &mut journey.authority,
            UnixSeconds::new(2_020),
        )
        .unwrap();

    // Recovery revoked the pre-recovery session.
    assert_eq!(
        journey.verify(&pre_recovery, 2_030).unwrap_err(),
        SessionRejection::EpochDisplaced
    );

    // An upgrade back to the strong profile is refused, not clamped.
    assert!(matches!(
        ceremony
            .restore_control(
                &mut attempt,
                &binding,
                profile_id(PROFILE_PASSKEY),
                CeremonyId::new("ceremony.recovery-51").unwrap(),
                &mut journey.authority,
                UnixSeconds::new(2_400),
            )
            .unwrap_err(),
        AuthnError::RecoveryRefused { .. }
    ));

    // Regression (blocker 2): this journey used to CODIFY the hole — it restored under
    // PROFILE_RECOVERY, whose requires_user_verification is true, from factors that verified
    // no user at all, and then issued a session under it. Both halves must refuse: the
    // restoration, because recovery may not bound itself to a requirement it did not meet.
    let error = ceremony
        .restore_control(
            &mut attempt,
            &binding,
            profile_id(PROFILE_RECOVERY),
            CeremonyId::new("ceremony.recovery-51").unwrap(),
            &mut journey.authority,
            UnixSeconds::new(2_400),
        )
        .unwrap_err();
    assert!(
        matches!(error, AuthnError::RecoveryRefused { .. }),
        "a profile requiring user verification must refuse a recovery that established none,          got {error:?}"
    );

    // The presence-bounded profile declares no such requirement, so this recovery lands
    // there — weaker still, and honest about what it proved.
    let restored = ceremony
        .restore_control(
            &mut attempt,
            &binding,
            profile_id(PROFILE_RECOVERY_PRESENCE),
            CeremonyId::new("ceremony.recovery-51").unwrap(),
            &mut journey.authority,
            UnixSeconds::new(2_400),
        )
        .unwrap();
    assert!(restored.is_recovery_established());
    assert!(
        !restored
            .control_facts()
            .contains(&ratahq_authn::AccountControlFact::UserVerificationObserved),
        "the presented factors did not establish user verification, so the fact must not claim it"
    );

    let recovered = journey.issue(&restored, 0x52, UnixSeconds::new(2_400));
    assert_eq!(
        recovered.claim.assurance_profile.as_str(),
        PROFILE_RECOVERY_PRESENCE
    );
    assert!(journey.verify(&recovered, 2_500).is_ok());

    // The recovered session's profile does not satisfy the strong profile, and it faces
    // every step-up boundary the strong profile would have cleared.
    let catalog = catalog();
    assert!(
        !catalog
            .satisfies(
                &profile_id(PROFILE_RECOVERY_PRESENCE),
                &profile_id(PROFILE_PASSKEY)
            )
            .unwrap()
    );
    for boundary in [
        StepUpBoundary::ExternalAccountBinding,
        StepUpBoundary::CredentialManagement,
        StepUpBoundary::RecoveryChange,
    ] {
        assert!(
            catalog
                .step_up_required(&recovered.claim.assurance_profile, boundary)
                .unwrap()
        );
        assert!(
            !catalog
                .step_up_required(&profile_id(PROFILE_PASSKEY), boundary)
                .unwrap()
        );
    }
}

#[test]
fn a_compromised_subjects_retained_authentication_fact_cannot_mint_a_replacement_session() {
    // Regression (blocker 1), end to end through the public API only.
    //
    // The attack the second adversarial review found: an attacker who holds the
    // AuthenticationFact from a login — the fact was `Clone`, carried no consumption record,
    // and was never re-checked against live state — waits for the subject to report the
    // credential compromised. The compromise advances the binding epoch and every existing
    // session dies. The attacker then presents the SAME fact with a fresh session identifier
    // and `issue` mints a session stamped with the NEW epoch, which verifies. Revocation
    // killed the sessions and left the thing that mints them untouched.
    let mut journey = Journey::new();
    let retained = journey.authenticate("canonical-subject-0001", "ceremony.0001");
    let before = journey.issue(&retained, 0x61, ISSUE_AT);
    assert!(journey.verify(&before, 1_050).is_ok());

    let binding = binding("canonical-subject-0001");
    journey.authority.record_compromise(
        &application(),
        binding.handle(),
        Some(&before.verifier),
        UnixSeconds::new(1_060),
    );
    assert_eq!(
        journey.verify(&before, 1_070).unwrap_err(),
        SessionRejection::Revoked(RevocationCause::CredentialCompromise)
    );

    // The replay refuses. Both guards independently deny it, and the first one reached wins:
    // the fact was already spent on the session above.
    let error = journey
        .try_issue(&retained, 0x62, UnixSeconds::new(1_070))
        .unwrap_err();
    assert!(
        matches!(error, AuthnError::SessionIssueRefused { .. }),
        "a retained fact must not mint a replacement session, got {error:?}"
    );
    assert_eq!(
        journey.authority.store().len(),
        1,
        "no replacement session was written"
    );

    // Even an unspent fact minted before the compromise is refused, so single use is not the
    // only thing standing between the attacker and a session.
    let mut second = Journey::new();
    let unspent = second.authenticate("canonical-subject-0001", "ceremony.0002");
    second.authority.record_compromise(
        &application(),
        binding.handle(),
        None,
        UnixSeconds::new(1_060),
    );
    assert!(
        matches!(
            second
                .try_issue(&unspent, 0x63, UnixSeconds::new(1_070))
                .unwrap_err(),
            AuthnError::SessionIssueRefused { .. }
        ),
        "a fact minted below the live epoch must not issue"
    );
    assert!(second.authority.store().is_empty());

    // The subject's own fresh ceremony after the compromise still works, so the refusal is
    // the stale evidence and not a lockout.
    let fresh = second.login("canonical-subject-0001", "ceremony.0003", 0x64);
    assert_eq!(fresh.claim.binding_epoch.as_u64(), 1);
    assert!(second.verify(&fresh, 1_080).is_ok());
}

#[test]
fn the_whole_journey_is_deterministic_and_leaks_no_session_identifier() {
    let run = || {
        let mut journey = Journey::new();
        let issued = journey.login("canonical-subject-0001", "ceremony.0001", 0x41);
        journey.verify(&issued, 1_100).unwrap();
        journey.authority.revoke_session(
            &issued.verifier,
            RevocationCause::Logout,
            UnixSeconds::new(1_200),
        );
        let _ = journey.verify(&issued, 1_300);
        (
            journey.authority.journal().head_digest().to_owned(),
            serde_json::to_string(journey.authority.journal().events()).unwrap(),
            issued.session_id.expose_transport_hex(),
        )
    };
    let (head_one, events_one, raw_one) = run();
    let (head_two, events_two, raw_two) = run();
    assert_eq!(
        head_one, head_two,
        "the same journey produces the same head"
    );
    assert_eq!(events_one, events_two);
    assert_eq!(raw_one, raw_two);
    assert!(
        !events_one.contains(&raw_one),
        "no raw session identifier may reach the journal"
    );
    assert_eq!(
        serde_json::from_str::<Vec<ratahq_authn::AuthnEvent>>(&events_one)
            .unwrap()
            .len(),
        4,
        "issue, verify, revoke, refused verify — and nothing else"
    );
}
