//! End-to-end journeys across the whole crate, driven only through its public API.
//!
//! The unit suites prove each module's rules in isolation. These journeys prove that the
//! modules compose the way the contract describes: a provider assertion becomes declared
//! control facts, those facts become a session, revocation propagates to that session, and
//! recovery revokes and bounds rather than restoring or upgrading anything.

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};

use ratahq_authn::{
    ApplicationId, AssuranceCatalog, AssuranceProfile, AssuranceProfileId, AuthenticationFact,
    AuthnError, AuthnEventKind, AuthnJournal, CeremonyId, CredentialHandle, FactorClass,
    IssuedSession, PROVIDER_ASSERTION_SCHEMA_VERSION, ProviderAssertion, ProviderIssuerId,
    ProviderNamespaceId, ProviderRoute, ProviderRouteWire, ProviderVerificationOutcome,
    RecoveryAttemptId, RecoveryCeremony, RecoveryFactor, RecoveryPolicy, RevocationCause,
    RevocationState, SessionAuthority, SessionId, SessionRejection, SessionSigner, SessionStore,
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
const KEY_ID: &str = "session-signing-key.v1";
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
    AssuranceCatalog::new(
        BTreeMap::from([
            (profile_id(PROFILE_PASSKEY), passkey),
            (profile_id(PROFILE_RECOVERY), recovery),
        ]),
        profile_id(PROFILE_RECOVERY),
    )
    .unwrap()
}

fn route() -> ProviderRoute {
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
    })
    .unwrap()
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
    SessionAuthority::new(key, catalog())
}

struct Journey {
    authority: SessionAuthority,
    signer: SessionSigner,
    store: SessionStore,
    revocations: RevocationState,
    journal: AuthnJournal,
}

impl Journey {
    fn new() -> Self {
        let signer = signer();
        Self {
            authority: authority(&signer),
            signer,
            store: SessionStore::new(),
            revocations: RevocationState::new(),
            journal: AuthnJournal::new(),
        }
    }

    fn login(&mut self, subject: &str, ceremony: &str, id_byte: u8) -> IssuedSession {
        let fact = self.authenticate(subject, ceremony);
        self.issue(&fact, id_byte, ISSUE_AT)
    }

    fn authenticate(&self, subject: &str, ceremony: &str) -> AuthenticationFact {
        let verified = route()
            .accept(&assertion(ceremony, "credential.aaa-001"), ISSUE_AT)
            .unwrap();
        AuthenticationFact::from_verified_assertion(
            &verified,
            &binding(subject),
            self.authority.catalog(),
            &profile_id(PROFILE_PASSKEY),
        )
        .unwrap()
    }

    fn issue(&mut self, fact: &AuthenticationFact, id_byte: u8, at: UnixSeconds) -> IssuedSession {
        self.authority
            .issue(
                &self.signer,
                fact,
                SessionId::from_csprng_bytes([id_byte; 32]),
                &mut self.store,
                &self.revocations,
                at,
                &mut self.journal,
            )
            .unwrap()
    }

    fn verify(
        &mut self,
        issued: &IssuedSession,
        at: u64,
    ) -> Result<ratahq_authn::VerifiedSession, SessionRejection> {
        self.authority.verify(
            &issued.session_id,
            &mut self.store,
            &self.revocations,
            UnixSeconds::new(at),
            &mut self.journal,
        )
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
        journey.journal.kinds(),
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
        &journey.store,
        &mut journey.revocations,
        UnixSeconds::new(1_050),
        &mut journey.journal,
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
        &mut journey.revocations,
        UnixSeconds::new(1_070),
        &mut journey.journal,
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
        &mut journey.revocations,
        UnixSeconds::new(1_090),
        &mut journey.journal,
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

    let ceremony = RecoveryCeremony::new(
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
            RecoveryAttemptId::new("recovery.0001").unwrap(),
            &binding,
            tenant(),
            profile_id(PROFILE_PASSKEY),
            UnixSeconds::new(2_000),
            &mut journey.journal,
        )
        .unwrap();
    ceremony
        .challenge_factors(
            &mut attempt,
            BTreeSet::from([
                RecoveryFactor::PreEnrolledRecoveryCode,
                RecoveryFactor::DelayedManualReview,
            ]),
            UnixSeconds::new(2_010),
            &mut journey.journal,
        )
        .unwrap();
    ceremony
        .quarantine(
            &mut attempt,
            &journey.authority,
            &mut journey.revocations,
            UnixSeconds::new(2_020),
            &mut journey.journal,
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
                UnixSeconds::new(2_400),
                &mut journey.journal,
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
            UnixSeconds::new(2_400),
            &mut journey.journal,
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
        &mut journey.revocations,
        UnixSeconds::new(1_050),
        &mut journey.journal,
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
    assert_eq!(fresh.claim.session_epoch.as_u64(), 1);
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

    let ceremony = RecoveryCeremony::new(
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
            UnixSeconds::new(2_000),
            &mut journey.journal,
        )
        .unwrap();
    ceremony
        .challenge_factors(
            &mut attempt,
            // Neither factor is a user-verifying authenticator.
            BTreeSet::from([
                RecoveryFactor::PreEnrolledRecoveryCode,
                RecoveryFactor::DelayedManualReview,
            ]),
            UnixSeconds::new(2_010),
            &mut journey.journal,
        )
        .unwrap();
    ceremony
        .quarantine(
            &mut attempt,
            &journey.authority,
            &mut journey.revocations,
            UnixSeconds::new(2_020),
            &mut journey.journal,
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
                UnixSeconds::new(2_400),
                &mut journey.journal,
            )
            .unwrap_err(),
        AuthnError::RecoveryRefused { .. }
    ));

    // The bounded profile restores, and its fact carries no manufactured user verification.
    let restored = ceremony
        .restore_control(
            &mut attempt,
            &binding,
            profile_id(PROFILE_RECOVERY),
            CeremonyId::new("ceremony.recovery-51").unwrap(),
            UnixSeconds::new(2_400),
            &mut journey.journal,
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
    assert_eq!(recovered.claim.assurance_profile.as_str(), PROFILE_RECOVERY);
    assert!(journey.verify(&recovered, 2_500).is_ok());

    // The recovered session's profile does not satisfy the strong profile, and it faces
    // every step-up boundary the strong profile would have cleared.
    let catalog = catalog();
    assert!(
        !catalog
            .satisfies(&profile_id(PROFILE_RECOVERY), &profile_id(PROFILE_PASSKEY))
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
fn the_whole_journey_is_deterministic_and_leaks_no_session_identifier() {
    let run = || {
        let mut journey = Journey::new();
        let issued = journey.login("canonical-subject-0001", "ceremony.0001", 0x41);
        journey.verify(&issued, 1_100).unwrap();
        journey.authority.revoke_session(
            &issued.verifier,
            RevocationCause::Logout,
            &journey.store,
            &mut journey.revocations,
            UnixSeconds::new(1_200),
            &mut journey.journal,
        );
        let _ = journey.verify(&issued, 1_300);
        (
            journey.journal.head_digest().to_owned(),
            serde_json::to_string(journey.journal.events()).unwrap(),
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
