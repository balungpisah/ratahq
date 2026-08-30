# // Shared, hidden fixture for the doctests on `AuthenticationFact::from_verified_assertion`.
# // It builds the smallest honest world: one declared profile, one registered route, one
# // authority, and one adapter-supplied assertion.
# use std::collections::{BTreeMap, BTreeSet};
# use ratahq_authn::*;
# use ratahq_engine::SubjectId;
# let app = ApplicationId::new("app.one").unwrap();
# let tenant = TenantId::new("tenant.singleton").unwrap();
# let namespace = ProviderNamespaceId::new("namespace.first-party").unwrap();
# let profile = AssuranceProfileId::new("assurance.passkey-verified.v1").unwrap();
# let key_id = SigningKeyId::new("session-signing-key.v1").unwrap();
# let declared = AssuranceProfile {
#     profile: profile.clone(),
#     factor_class: FactorClass::Passkey,
#     permitted_provider_namespaces: BTreeSet::from([namespace.clone()]),
#     requires_user_verification: true,
#     absolute_session_lifetime_seconds: 3_600,
#     idle_session_lifetime_seconds: 900,
#     rank: 30,
#     step_up_boundaries: BTreeSet::new(),
# };
# let catalog = AssuranceCatalog::new(
#     BTreeMap::from([(profile.clone(), declared)]),
#     profile.clone(),
# )
# .unwrap();
# let adapter = AdapterSigner::from_custody_secret([7u8; 32]);
# let route = ProviderRoute::new(ProviderRouteWire {
#     provider_namespace: namespace.clone(),
#     issuer: ProviderIssuerId::new("issuer.one").unwrap(),
#     application: app.clone(),
#     tenant: tenant.clone(),
#     audience: app.clone(),
#     permitted_factor_classes: BTreeSet::from([FactorClass::Passkey]),
#     require_user_verification: true,
#     max_assertion_age_seconds: 120,
#     accepted_clock_skew_seconds: 5,
#     adapter_verifying_key_hex: adapter.verifying_key_hex(),
# })
# .unwrap();
# let signer = SessionSigner::from_custody_secret([7u8; 32], key_id.clone());
# let verification_key =
#     SessionVerificationKey::from_configured_hex(&signer.verification_key_hex(), key_id)
#         .unwrap();
# let authority = SessionAuthority::new(
#     verification_key,
#     catalog,
#     300,
#     ProviderRouteRegistry::from_iter([route.clone()]),
# )
# .unwrap();
# let assertion = ProviderAssertion {
#     schema_version: PROVIDER_ASSERTION_SCHEMA_VERSION.to_owned(),
#     provider_namespace: namespace,
#     issuer: ProviderIssuerId::new("issuer.one").unwrap(),
#     application: app.clone(),
#     tenant,
#     audience: app.clone(),
#     factor_class: FactorClass::Passkey,
#     ceremony: CeremonyId::new("ceremony.0001").unwrap(),
#     credential_handle: CredentialHandle::new("credential.aaa-001").unwrap(),
#     authenticated_at: UnixSeconds::new(1_000),
#     assertion_expiry: UnixSeconds::new(1_300),
#     user_presence: true,
#     user_verification: true,
#     verification_outcome: ProviderVerificationOutcome::VerifiedByExternalVerifier,
#     verifier_evidence_digest:
#         "sha256:1111111111111111111111111111111111111111111111111111111111111111".to_owned(),
# };
# let binding = SubjectBinding::new(SubjectId::new("canonical-subject-0001").unwrap(), app);
