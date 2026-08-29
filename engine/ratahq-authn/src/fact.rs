//! What a successful login actually proves: a typed set of declared account-control facts.
//!
//! # The narrow question
//!
//! Authentication answers one question — did an actor demonstrate control of an approved
//! authenticator, of a named factor class, in a named provider namespace, under a named
//! assurance profile, at a named time? An [`AuthenticationFact`] is exactly that answer and
//! nothing more.
//!
//! It is **not** identity truth, **not** proof that the controller is a new or unique
//! human, and **not** authorization. Those are other modules' facts, and the separation is
//! enforced here by types rather than by comment:
//!
//! - the struct's fields are enumerated and closed; there is no `subject_id`, no
//!   `is_unique_human`, no `permissions`, no `roles`, no `trust_score`, and no provider
//!   attribute (email, name, phone, groups) anywhere in it;
//! - the only subject identity it carries is the per-application
//!   [`SubjectBindingHandle`](crate::domain::SubjectBindingHandle), which is a digest and
//!   cannot be reversed to the canonical subject or correlated across applications;
//! - there is no public constructor. A fact exists only via
//!   [`AuthenticationFact::from_verified_assertion`], which requires a
//!   [`VerifiedProviderAssertion`] that a registered route already admitted, or via the
//!   recovery state machine, which produces a strictly bounded fact.
//!
//! An [`AccountControlFact`] is likewise a bounded protocol observation. `UserVerification`
//! means the authenticator reported verification; it does not mean the human is honest,
//! unique, or entitled to anything.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    assurance::AssuranceCatalog,
    domain::{
        ApplicationId, AssuranceProfileId, CeremonyId, CredentialHandle, FactorClass,
        ProviderNamespaceId, RecoveryAttemptId, SubjectBinding, SubjectBindingHandle, TenantId,
        UnixSeconds, digest_of,
    },
    error::{
        AuthnError, REASON_PROFILE_FACTOR_CLASS_MISMATCH, REASON_PROFILE_NAMESPACE_NOT_PERMITTED,
        REASON_PROFILE_USER_VERIFICATION_MISSING, REASON_SESSION_BINDING_MISMATCH,
    },
    provider::VerifiedProviderAssertion,
};

/// Domain separator for the authentication-fact digest.
pub const AUTHENTICATION_FACT_DIGEST_DOMAIN: &str = "ratahq:authn:authentication-fact:v1";

/// One bounded, declared control fact.
///
/// Every arm names something a ceremony *observed*. No arm names a conclusion about the
/// human behind it.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields, tag = "fact", rename_all = "kebab-case")]
pub enum AccountControlFact {
    /// Control of the named credential, of the named factor class, in the named provider
    /// namespace, was demonstrated. This is a statement about a credential, not a person.
    AuthenticatorControlDemonstrated {
        factor_class: FactorClass,
        provider_namespace: ProviderNamespaceId,
        credential_handle: CredentialHandle,
    },
    /// The authenticator reported user presence.
    UserPresenceObserved,
    /// The authenticator reported user verification, which is strictly more than presence
    /// and still strictly less than an identity claim.
    UserVerificationObserved,
    /// Control was established by the bounded recovery state machine rather than by an
    /// ordinary ceremony. It is recorded distinctly so no consumer can mistake a recovered
    /// session for an ordinary one.
    BoundedRecoveryControlEstablished { recovery_attempt: RecoveryAttemptId },
}

impl AccountControlFact {
    /// The stable tag pair this fact contributes to a digest.
    fn identity_fields(&self) -> (&'static str, String) {
        match self {
            Self::AuthenticatorControlDemonstrated {
                factor_class,
                provider_namespace,
                credential_handle,
            } => (
                "authenticator-control-demonstrated",
                format!("{factor_class}|{provider_namespace}|{credential_handle}"),
            ),
            Self::UserPresenceObserved => ("user-presence-observed", String::new()),
            Self::UserVerificationObserved => ("user-verification-observed", String::new()),
            Self::BoundedRecoveryControlEstablished { recovery_attempt } => (
                "bounded-recovery-control-established",
                recovery_attempt.to_string(),
            ),
        }
    }
}

/// Where a fact came from. Both arms are bounded; neither is a claim of truth.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields, tag = "origin", rename_all = "kebab-case")]
pub enum FactOrigin {
    /// A registered provider route admitted an externally verified assertion.
    ProviderCeremony {
        route_fingerprint: String,
        assertion_digest: String,
    },
    /// The recovery state machine established bounded control.
    BoundedRecovery { recovery_attempt: RecoveryAttemptId },
}

/// A successful authentication, as the closed set of facts it declares.
///
/// No public constructor and no `Deserialize`: the only paths in are
/// [`AuthenticationFact::from_verified_assertion`] and the recovery state machine.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AuthenticationFact {
    subject_binding: SubjectBindingHandle,
    application: ApplicationId,
    tenant: TenantId,
    assurance_profile: AssuranceProfileId,
    factor_class: FactorClass,
    provider_namespace: ProviderNamespaceId,
    ceremony: CeremonyId,
    authenticated_at: UnixSeconds,
    control_facts: BTreeSet<AccountControlFact>,
    origin: FactOrigin,
    /// Fingerprint of the exact assurance catalog this fact was validated under. Session
    /// issuance refuses when the issuing authority's catalog fingerprint differs, so the
    /// factor-class/namespace/user-verification agreement checked at construction cannot be
    /// laundered into a different catalog that merely reuses the profile name.
    catalog_fingerprint: String,
}

impl AuthenticationFact {
    /// Derive a fact from an assertion a registered route already admitted, under one
    /// declared assurance profile.
    ///
    /// Every check here is about *declaration agreement*, not about the human:
    ///
    /// - the subject binding must be for the same application the assertion was bound to;
    /// - the profile must be declared — an unknown name refuses;
    /// - the profile's factor class must be the class the ceremony exercised, so a
    ///   password-equivalent ceremony can never be recorded under a passkey profile;
    /// - the profile must permit the assertion's provider namespace;
    /// - a profile requiring user verification refuses an assertion carrying only presence.
    pub fn from_verified_assertion(
        verified: &VerifiedProviderAssertion,
        binding: &SubjectBinding,
        catalog: &AssuranceCatalog,
        requested_profile: &AssuranceProfileId,
    ) -> Result<Self, AuthnError> {
        let assertion = verified.assertion();
        let refuse = |reason_class: &'static str, detail: String| {
            Err(AuthnError::AuthenticationFactRefused {
                reason_class,
                detail,
            })
        };
        if binding.application() != &assertion.application {
            return refuse(
                REASON_SESSION_BINDING_MISMATCH,
                format!(
                    "binding is for {} but the assertion is for {}",
                    binding.application(),
                    assertion.application
                ),
            );
        }
        let profile = catalog.resolve(requested_profile)?;
        if profile.factor_class != assertion.factor_class {
            return refuse(
                REASON_PROFILE_FACTOR_CLASS_MISMATCH,
                format!(
                    "profile {requested_profile} declares {} but the ceremony exercised {}",
                    profile.factor_class, assertion.factor_class
                ),
            );
        }
        if !profile
            .permitted_provider_namespaces
            .contains(&assertion.provider_namespace)
        {
            return refuse(
                REASON_PROFILE_NAMESPACE_NOT_PERMITTED,
                format!(
                    "profile {requested_profile} does not permit namespace {}",
                    assertion.provider_namespace
                ),
            );
        }
        if profile.requires_user_verification && !assertion.user_verification {
            return refuse(
                REASON_PROFILE_USER_VERIFICATION_MISSING,
                format!("profile {requested_profile} requires user verification"),
            );
        }

        let mut control_facts =
            BTreeSet::from([AccountControlFact::AuthenticatorControlDemonstrated {
                factor_class: assertion.factor_class,
                provider_namespace: assertion.provider_namespace.clone(),
                credential_handle: assertion.credential_handle.clone(),
            }]);
        if assertion.user_presence {
            control_facts.insert(AccountControlFact::UserPresenceObserved);
        }
        if assertion.user_verification {
            control_facts.insert(AccountControlFact::UserVerificationObserved);
        }

        Ok(Self {
            subject_binding: binding.handle().clone(),
            application: assertion.application.clone(),
            tenant: assertion.tenant.clone(),
            assurance_profile: requested_profile.clone(),
            factor_class: assertion.factor_class,
            provider_namespace: assertion.provider_namespace.clone(),
            ceremony: assertion.ceremony.clone(),
            authenticated_at: assertion.authenticated_at,
            control_facts,
            origin: FactOrigin::ProviderCeremony {
                route_fingerprint: verified.route_fingerprint().to_owned(),
                assertion_digest: assertion.assertion_digest(),
            },
            catalog_fingerprint: catalog.fingerprint(),
        })
    }

    /// The recovery state machine's constructor. Crate-private, so a caller cannot forge a
    /// recovery-origin fact without going through the recovery transitions.
    ///
    /// `user_verification_established` is derived by the recovery state machine from the
    /// factors it actually challenged; recovery never manufactures a
    /// [`AccountControlFact::UserVerificationObserved`] the presented factors did not
    /// establish. `catalog_fingerprint` binds the fact to the catalog whose recovery ceiling
    /// bounded it, exactly as a provider-origin fact is bound to its validating catalog.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_bounded_recovery(
        binding: &SubjectBinding,
        tenant: TenantId,
        assurance_profile: AssuranceProfileId,
        provider_namespace: ProviderNamespaceId,
        ceremony: CeremonyId,
        recovery_attempt: RecoveryAttemptId,
        established_at: UnixSeconds,
        user_verification_established: bool,
        catalog_fingerprint: String,
    ) -> Self {
        let mut control_facts =
            BTreeSet::from([AccountControlFact::BoundedRecoveryControlEstablished {
                recovery_attempt: recovery_attempt.clone(),
            }]);
        if user_verification_established {
            control_facts.insert(AccountControlFact::UserVerificationObserved);
        }
        Self {
            subject_binding: binding.handle().clone(),
            application: binding.application().clone(),
            tenant,
            assurance_profile,
            factor_class: FactorClass::RecoveryCredential,
            provider_namespace,
            ceremony,
            authenticated_at: established_at,
            control_facts,
            origin: FactOrigin::BoundedRecovery { recovery_attempt },
            catalog_fingerprint,
        }
    }

    pub fn subject_binding(&self) -> &SubjectBindingHandle {
        &self.subject_binding
    }

    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn tenant(&self) -> &TenantId {
        &self.tenant
    }

    pub fn assurance_profile(&self) -> &AssuranceProfileId {
        &self.assurance_profile
    }

    pub fn factor_class(&self) -> FactorClass {
        self.factor_class
    }

    pub fn provider_namespace(&self) -> &ProviderNamespaceId {
        &self.provider_namespace
    }

    pub fn ceremony(&self) -> &CeremonyId {
        &self.ceremony
    }

    pub fn authenticated_at(&self) -> UnixSeconds {
        self.authenticated_at
    }

    /// The declared control facts. This is the whole of what the login proved.
    pub fn control_facts(&self) -> &BTreeSet<AccountControlFact> {
        &self.control_facts
    }

    pub fn origin(&self) -> &FactOrigin {
        &self.origin
    }

    /// Fingerprint of the assurance catalog this fact was validated under.
    pub fn catalog_fingerprint(&self) -> &str {
        &self.catalog_fingerprint
    }

    /// Whether this fact was established by recovery rather than by an ordinary ceremony.
    pub fn is_recovery_established(&self) -> bool {
        matches!(self.origin, FactOrigin::BoundedRecovery { .. })
    }

    /// The fact's content-derived identity, `sha256:<hex>`. A session claim binds this
    /// digest, so a session can never be pointed at a different fact than the one that
    /// issued it.
    pub fn digest(&self) -> String {
        let (origin_kind, origin_detail) = match &self.origin {
            FactOrigin::ProviderCeremony {
                route_fingerprint,
                assertion_digest,
            } => (
                "provider-ceremony",
                format!("{route_fingerprint}|{assertion_digest}"),
            ),
            FactOrigin::BoundedRecovery { recovery_attempt } => {
                ("bounded-recovery", recovery_attempt.to_string())
            }
        };
        let authenticated_at = self.authenticated_at.to_string();
        let mut fields: Vec<String> = vec![
            self.subject_binding.as_str().to_owned(),
            self.application.to_string(),
            self.tenant.to_string(),
            self.assurance_profile.to_string(),
            self.factor_class.tag().to_owned(),
            self.provider_namespace.to_string(),
            self.ceremony.to_string(),
            authenticated_at,
            origin_kind.to_owned(),
            origin_detail,
            self.catalog_fingerprint.clone(),
        ];
        for fact in &self.control_facts {
            let (tag, detail) = fact.identity_fields();
            fields.push(tag.to_owned());
            fields.push(detail);
        }
        digest_of(
            AUTHENTICATION_FACT_DIGEST_DOMAIN,
            fields.iter().map(String::as_str),
        )
    }
}

#[cfg(test)]
pub(crate) mod fixture {
    #![allow(clippy::unwrap_used)]

    use ratahq_engine::SubjectId;

    use super::*;
    use crate::{
        assurance::fixture::{PROFILE_PASSKEY, catalog, profile_id},
        provider::fixture::{assertion, route},
    };

    pub(crate) const CANONICAL_SUBJECT: &str = "canonical-subject-0001";

    pub(crate) fn binding() -> SubjectBinding {
        SubjectBinding::new(
            SubjectId::new(CANONICAL_SUBJECT).unwrap(),
            crate::provider::fixture::application(),
        )
    }

    pub(crate) fn fact() -> AuthenticationFact {
        let route = route();
        let verified = route.accept(&assertion(), UnixSeconds::new(1_010)).unwrap();
        AuthenticationFact::from_verified_assertion(
            &verified,
            &binding(),
            &catalog(),
            &profile_id(PROFILE_PASSKEY),
        )
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::{fixture::*, *};
    use crate::{
        assurance::fixture::{PROFILE_PROVIDER, PROFILE_RECOVERY, catalog, profile_id},
        provider::fixture::{assertion, route},
    };

    const NOW: UnixSeconds = UnixSeconds::new(1_010);

    #[test]
    fn a_fact_declares_account_control_and_nothing_else() {
        let fact = fact();
        let encoded = serde_json::to_value(&fact).unwrap();
        let object = encoded.as_object().unwrap();
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec![
                "application",
                "assurance_profile",
                "authenticated_at",
                "catalog_fingerprint",
                "ceremony",
                "control_facts",
                "factor_class",
                "origin",
                "provider_namespace",
                "subject_binding",
                "tenant",
            ],
            "the fact's field set is closed: no identity truth, uniqueness, authorization, \
             role, score, or provider-attribute field may appear here; catalog_fingerprint \
             binds the fact to its validating catalog and is not any of those"
        );

        // Every declared fact is a bounded observation about a credential or a ceremony.
        assert_eq!(
            fact.control_facts(),
            &BTreeSet::from([
                AccountControlFact::AuthenticatorControlDemonstrated {
                    factor_class: FactorClass::Passkey,
                    provider_namespace: fact.provider_namespace().clone(),
                    credential_handle: CredentialHandle::new("credential.aaa-001").unwrap(),
                },
                AccountControlFact::UserPresenceObserved,
                AccountControlFact::UserVerificationObserved,
            ])
        );

        // The canonical subject is nowhere in what a consumer can read.
        let serialized = serde_json::to_string(&fact).unwrap();
        assert!(!serialized.contains(CANONICAL_SUBJECT));
        assert!(fact.subject_binding().as_str().starts_with("sha256:"));
    }

    #[test]
    fn a_fact_requires_agreement_between_the_profile_and_the_ceremony() {
        let route = route();
        let verified = route.accept(&assertion(), NOW).unwrap();
        let catalog = catalog();
        let binding = binding();

        // Declared factor class must be the class the ceremony exercised.
        assert!(matches!(
            AuthenticationFact::from_verified_assertion(
                &verified,
                &binding,
                &catalog,
                &profile_id(PROFILE_PROVIDER),
            )
            .unwrap_err(),
            AuthnError::AuthenticationFactRefused {
                reason_class: REASON_PROFILE_FACTOR_CLASS_MISMATCH,
                ..
            }
        ));

        // An unknown profile refuses rather than defaulting to anything.
        assert!(matches!(
            AuthenticationFact::from_verified_assertion(
                &verified,
                &binding,
                &catalog,
                &profile_id("assurance.undeclared.v1"),
            )
            .unwrap_err(),
            AuthnError::AuthenticationFactRefused {
                reason_class: crate::error::REASON_ASSURANCE_PROFILE_UNKNOWN,
                ..
            }
        ));

        // A binding for another application cannot be attached to this ceremony.
        let foreign = SubjectBinding::new(
            ratahq_engine::SubjectId::new(CANONICAL_SUBJECT).unwrap(),
            ApplicationId::new("app.elsewhere").unwrap(),
        );
        assert!(matches!(
            AuthenticationFact::from_verified_assertion(
                &verified,
                &foreign,
                &catalog,
                &profile_id(crate::assurance::fixture::PROFILE_PASSKEY),
            )
            .unwrap_err(),
            AuthnError::AuthenticationFactRefused {
                reason_class: REASON_SESSION_BINDING_MISMATCH,
                ..
            }
        ));
    }

    #[test]
    fn a_profile_that_requires_verification_refuses_a_presence_only_ceremony() {
        // The route here permits presence-only so the refusal under test is the profile's,
        // not the route's.
        let mut wire: crate::provider::ProviderRouteWire = route().into();
        wire.require_user_verification = false;
        let permissive = crate::provider::ProviderRoute::new(wire).unwrap();
        let mut presence_only = assertion();
        presence_only.user_verification = false;
        let verified = permissive.accept(&presence_only, NOW).unwrap();

        assert!(matches!(
            AuthenticationFact::from_verified_assertion(
                &verified,
                &binding(),
                &catalog(),
                &profile_id(crate::assurance::fixture::PROFILE_PASSKEY),
            )
            .unwrap_err(),
            AuthnError::AuthenticationFactRefused {
                reason_class: REASON_PROFILE_USER_VERIFICATION_MISSING,
                ..
            }
        ));
    }

    #[test]
    fn a_profile_refuses_a_namespace_it_does_not_permit() {
        // The recovery profile permits only the recovery namespace, and its factor class is
        // the recovery credential, so a first-party passkey ceremony fails the class check
        // before the namespace check. Build the mismatch directly against the provider
        // profile instead, whose class matches but whose namespace does not.
        let mut wire: crate::provider::ProviderRouteWire = route().into();
        wire.permitted_factor_classes = BTreeSet::from([FactorClass::ExternalProvider]);
        let route = crate::provider::ProviderRoute::new(wire).unwrap();
        let mut federated = assertion();
        federated.factor_class = FactorClass::ExternalProvider;
        let verified = route.accept(&federated, NOW).unwrap();

        assert!(matches!(
            AuthenticationFact::from_verified_assertion(
                &verified,
                &binding(),
                &catalog(),
                &profile_id(PROFILE_PROVIDER),
            )
            .unwrap_err(),
            AuthnError::AuthenticationFactRefused {
                reason_class: REASON_PROFILE_NAMESPACE_NOT_PERMITTED,
                ..
            }
        ));
    }

    #[test]
    fn a_fact_digest_tracks_every_identity_field_and_is_deterministic() {
        let established = fact();
        assert_eq!(established.digest(), fact().digest());
        assert!(established.digest().starts_with("sha256:"));
        assert!(!established.is_recovery_established());

        let recovery = AuthenticationFact::from_bounded_recovery(
            &binding(),
            crate::provider::fixture::tenant(),
            profile_id(PROFILE_RECOVERY),
            crate::assurance::fixture::namespace(crate::assurance::fixture::NAMESPACE_RECOVERY),
            CeremonyId::new("ceremony.recovery-0001").unwrap(),
            RecoveryAttemptId::new("recovery.0001").unwrap(),
            UnixSeconds::new(2_000),
            false,
            catalog().fingerprint(),
        );
        assert!(recovery.is_recovery_established());
        assert_ne!(established.digest(), recovery.digest());
        assert!(
            recovery.control_facts().iter().any(|entry| matches!(
                entry,
                AccountControlFact::BoundedRecoveryControlEstablished { .. }
            )),
            "a recovered fact must be distinguishable from an ordinary one"
        );
    }

    #[test]
    fn a_recovery_fact_asserts_user_verification_only_when_the_factors_established_it() {
        // With no user-verifying factor presented, recovery does not manufacture a
        // UserVerificationObserved control fact.
        let without_uv = AuthenticationFact::from_bounded_recovery(
            &binding(),
            crate::provider::fixture::tenant(),
            profile_id(PROFILE_RECOVERY),
            crate::assurance::fixture::namespace(crate::assurance::fixture::NAMESPACE_RECOVERY),
            CeremonyId::new("ceremony.recovery-0002").unwrap(),
            RecoveryAttemptId::new("recovery.0002").unwrap(),
            UnixSeconds::new(2_000),
            false,
            catalog().fingerprint(),
        );
        assert!(
            !without_uv
                .control_facts()
                .contains(&AccountControlFact::UserVerificationObserved),
            "recovery must never assert user verification the factors did not establish"
        );

        // When a user-verifying factor was established, the fact records it — and nothing
        // else changes about its bounded, recovery-distinct shape.
        let with_uv = AuthenticationFact::from_bounded_recovery(
            &binding(),
            crate::provider::fixture::tenant(),
            profile_id(PROFILE_RECOVERY),
            crate::assurance::fixture::namespace(crate::assurance::fixture::NAMESPACE_RECOVERY),
            CeremonyId::new("ceremony.recovery-0002").unwrap(),
            RecoveryAttemptId::new("recovery.0002").unwrap(),
            UnixSeconds::new(2_000),
            true,
            catalog().fingerprint(),
        );
        assert!(
            with_uv
                .control_facts()
                .contains(&AccountControlFact::UserVerificationObserved)
        );
        assert_ne!(without_uv.digest(), with_uv.digest());
    }
}
