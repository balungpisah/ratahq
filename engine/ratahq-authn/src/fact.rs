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
//!   [`SubjectBindingHandle`](crate::domain::SubjectBindingHandle), which is a per-application
//!   digest and does not retain the canonical subject (unkeyed handles are not
//!   dictionary-resistant; see [`SubjectBinding`](crate::domain::SubjectBinding));
//! - there is no public constructor. A fact exists only via
//!   [`AuthenticationFact::from_verified_assertion`], which requires a
//!   [`VerifiedProviderAssertion`] that a registered route already admitted, or via the
//!   recovery state machine, which produces a strictly bounded fact.
//!
//! An [`AccountControlFact`] is likewise a bounded protocol observation. `UserVerification`
//! means the authenticator reported verification; it does not mean the human is honest,
//! unique, or entitled to anything.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        ApplicationId, AssuranceProfileId, CeremonyId, CredentialHandle, FactorClass,
        ProviderNamespaceId, RecoveryAttemptId, SessionEpoch, SubjectBinding, SubjectBindingHandle,
        TenantId, UnixSeconds, digest_of,
    },
    error::{
        AuthnError, REASON_PROFILE_FACTOR_CLASS_MISMATCH, REASON_PROFILE_NAMESPACE_NOT_PERMITTED,
        REASON_PROFILE_USER_VERIFICATION_MISSING, REASON_SESSION_BINDING_MISMATCH,
    },
    provider::VerifiedProviderAssertion,
    session::SessionAuthority,
};

/// Domain separator for the authentication-fact digest.
pub const AUTHENTICATION_FACT_DIGEST_DOMAIN: &str = "ratahq:authn:authentication-fact:v2";
/// Recorded schema of an authentication fact. Version 2 binds both family epochs at mint.
pub const AUTHENTICATION_FACT_SCHEMA_VERSION: &str = "ratahq-authentication-fact/2";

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
///
/// # A fact is single-use evidence, not a standing capability
///
/// A fact is the value that mints sessions, so it is governed by the same rule as a session
/// identifier rather than by a weaker one:
///
/// - it is **not `Clone`**, so a holder cannot keep a copy while spending one;
/// - it records both family [`SessionEpoch`]s **in force at the instant it was minted**, and
///   [`issue`](crate::session::SessionAuthority::issue) requires each recorded epoch to be at
///   least the live epoch of that family, so a compromise, logout-all, quarantine, or
///   application suspension displaces the fact itself and not merely the sessions it already
///   produced;
/// - it is consumed at issue against the [`FactConsumptionLedger`] **owned by the issuing
///   [`SessionAuthority`]**, so the ceremony (and, for a recovery-origin fact, the recovery
///   attempt) can mint at most one session per authority. Sealing and restoring that authority
///   preserves spends across restart; separate live authorities remain separate ledgers;
/// - it carries its authentication instant, and issuance refuses a fact older than the
///   authority's declared maximum accepted age.
///
/// Recording agreement at mint time is not enough for any of these: every one of them is
/// re-checked against live state at the moment the fact is used.
#[derive(Debug, Eq, PartialEq, Serialize)]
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
    /// The application-family epoch in force when this fact was minted.
    application_epoch: SessionEpoch,
    /// The subject-binding family epoch in force when this fact was minted.
    binding_epoch: SessionEpoch,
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
    ///
    /// # The admitted assertion is consumed, and the authority supplies the live state
    ///
    /// `verified` is taken **by value** and [`VerifiedProviderAssertion`] is not `Clone`, so
    /// one admitted assertion mints at most one fact. Borrowing it — the previous signature —
    /// let a single admission mint arbitrarily many facts.
    ///
    /// The catalog and the live revocation state are read from the
    /// [`SessionAuthority`] rather than accepted as arguments. A caller-supplied revocation
    /// snapshot was a forgery surface: passing a state whose family epoch was *higher* than
    /// the live one stamped the fact with an epoch no revocation would displace, which is the
    /// exact check the fact exists to be subject to. There is now no constructor that lets a
    /// caller choose the state a fact is minted against.
    ///
    /// One admission, one fact:
    ///
    /// ```
    #[doc = include_str!("../doc/mint_fixture.rs")]
    /// let signature = adapter.sign_assertion(&assertion);
    /// let admitted = route.accept(&assertion, &signature, UnixSeconds::new(1_010)).unwrap();
    /// let fact = AuthenticationFact::from_verified_assertion(
    ///     admitted, &binding, &authority, &profile,
    /// )
    /// .unwrap();
    /// assert_eq!(fact.assurance_profile(), &profile);
    /// ```
    ///
    /// A second mint from the same admission is not expressible — the admission was moved
    /// into the first one, and [`VerifiedProviderAssertion`] is not `Clone`:
    ///
    /// ```compile_fail
    #[doc = include_str!("../doc/mint_fixture.rs")]
    /// let signature = adapter.sign_assertion(&assertion);
    /// let admitted = route.accept(&assertion, &signature, UnixSeconds::new(1_010)).unwrap();
    /// let first = AuthenticationFact::from_verified_assertion(
    ///     admitted, &binding, &authority, &profile,
    /// )
    /// .unwrap();
    /// // error[E0382]: use of moved value: `admitted`
    /// let second = AuthenticationFact::from_verified_assertion(
    ///     admitted, &binding, &authority, &profile,
    /// )
    /// .unwrap();
    /// ```
    pub fn from_verified_assertion(
        verified: VerifiedProviderAssertion,
        binding: &SubjectBinding,
        authority: &SessionAuthority,
        requested_profile: &AssuranceProfileId,
    ) -> Result<Self, AuthnError> {
        let catalog = authority.catalog();
        let revocations = authority.revocations();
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

        let application_epoch = revocations.application_family_epoch(&assertion.application);
        let binding_epoch = revocations.binding_family_epoch(binding.handle());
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
            application_epoch,
            binding_epoch,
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
        application_epoch: SessionEpoch,
        binding_epoch: SessionEpoch,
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
            application_epoch,
            binding_epoch,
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

    /// The application-family epoch in force when this fact was minted.
    pub fn application_epoch(&self) -> SessionEpoch {
        self.application_epoch
    }

    /// The subject-binding family epoch in force when this fact was minted.
    pub fn binding_epoch(&self) -> SessionEpoch {
        self.binding_epoch
    }

    /// Whether the ceremony that produced this fact established user verification, as
    /// distinct from mere presence. Issuance compares this against the requested profile's
    /// `requires_user_verification`, so a profile's requirement is enforced at the moment a
    /// session is minted and not only where the fact happened to be built.
    pub fn establishes_user_verification(&self) -> bool {
        self.control_facts
            .contains(&AccountControlFact::UserVerificationObserved)
    }

    /// Whether this fact was established by recovery rather than by an ordinary ceremony.
    pub fn is_recovery_established(&self) -> bool {
        matches!(self.origin, FactOrigin::BoundedRecovery { .. })
    }

    /// The keys under which this fact is spent in a [`FactConsumptionLedger`].
    ///
    /// The digest is the exact-fact key. The ceremony key is broader on purpose: it refuses
    /// a *second* fact built from the same single-use ceremony even when some other field
    /// differs, which is what a replay of an admitted assertion would look like. A
    /// recovery-origin fact additionally spends its recovery attempt, so one attempt cannot
    /// be made to mint two facts under two ceremony names.
    fn consumption_keys(&self) -> Vec<String> {
        let mut keys = vec![
            format!("digest|{}|{}", self.application, self.digest()),
            format!("ceremony|{}|{}", self.application, self.ceremony),
        ];
        if let FactOrigin::BoundedRecovery { recovery_attempt } = &self.origin {
            keys.push(format!("recovery|{}|{recovery_attempt}", self.application));
        }
        keys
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
            AUTHENTICATION_FACT_SCHEMA_VERSION.to_owned(),
            self.catalog_fingerprint.clone(),
            self.application_epoch.to_string(),
            self.binding_epoch.to_string(),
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

/// The live record of which authentication facts have already been spent.
///
/// A fact is single-use. This is the state that makes that true across calls: session
/// issuance consults it before minting and records the spend only once every other check has
/// passed, so a refused issue never burns a fact and an accepted one can never be repeated.
///
/// # One authority, one ledger — enforced structurally
///
/// This type is deliberately **not `Clone`**, has **no public constructor**, and is **not
/// accepted as an argument anywhere**. It exists only as a private field of a
/// [`SessionAuthority`], created when that authority is created and dropped with it.
///
/// The previous design was the amplification this closes: the ledger was public, `Clone`, and
/// `Default`, and `issue` spent the fact against *whichever ledger the caller passed*. A
/// caller could therefore hold two ledgers — or clone one before spending — and mint two
/// sessions from one fact inside a single process, with both sessions verifying. Single use
/// was a property of the caller's discipline, not of the authority.
///
/// # Limitation — preserved, not solved
///
/// Like the session store and revocation state, this is an in-memory `BTreeMap` while the
/// authority is live. [`SessionAuthority::seal`](crate::session::SessionAuthority::seal) includes
/// it in the signed authority snapshot, so restoring that snapshot preserves spends across a
/// restart. It does not coordinate two concurrently live authorities or make an empty new
/// authority inherit another authority's spends. Shared cross-process single use requires an
/// owning service with one durable authoritative record and serialized mutation.
#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct FactConsumptionLedger {
    /// Key → the instant the fact was spent.
    consumed: BTreeMap<String, UnixSeconds>,
}

impl FactConsumptionLedger {
    /// Crate-private: only a [`SessionAuthority`] creates one, exactly one, for itself.
    pub(crate) fn new() -> Self {
        Self {
            consumed: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.consumed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.consumed.is_empty()
    }

    /// The instant at which this fact was already spent, if it was.
    pub(crate) fn spent_at(&self, fact: &AuthenticationFact) -> Option<UnixSeconds> {
        fact.consumption_keys()
            .into_iter()
            .find_map(|key| self.consumed.get(&key).copied())
    }

    /// Whether this fact has already been spent.
    pub fn is_spent(&self, fact: &AuthenticationFact) -> bool {
        self.spent_at(fact).is_some()
    }

    /// Spend the fact under every key it occupies.
    pub(crate) fn consume(&mut self, fact: &AuthenticationFact, at: UnixSeconds) {
        for key in fact.consumption_keys() {
            self.consumed.insert(key, at);
        }
    }

    pub(crate) fn consumed_map(&self) -> &BTreeMap<String, UnixSeconds> {
        &self.consumed
    }

    pub(crate) fn from_consumed_map(consumed: BTreeMap<String, UnixSeconds>) -> Self {
        Self { consumed }
    }
}

#[cfg(test)]
pub(crate) mod fixture {
    #![allow(clippy::unwrap_used)]

    use ratahq_engine::SubjectId;

    use super::*;
    use crate::{
        assurance::fixture::{PROFILE_PASSKEY, profile_id},
        provider::fixture::{assertion, route},
        session::fixture::{KEY_ID, authority_for, signer},
    };

    pub(crate) const CANONICAL_SUBJECT: &str = "canonical-subject-0001";

    pub(crate) fn binding() -> SubjectBinding {
        SubjectBinding::new(
            SubjectId::new(CANONICAL_SUBJECT).unwrap(),
            crate::provider::fixture::application(),
        )
    }

    /// A fact from the fixture ceremony, minted against a throwaway authority whose state is
    /// untouched. Tests that care about the epoch a fact records mint against their own
    /// authority with [`fact_from`] instead.
    pub(crate) fn fact() -> AuthenticationFact {
        fact_from(&authority_for(&signer("primary", KEY_ID)), "ceremony.0001")
    }

    /// A fact from a named ceremony, minted against the live state of the supplied authority
    /// so a test can express "this fact predates that epoch bump" honestly.
    pub(crate) fn fact_from(
        authority: &crate::session::SessionAuthority,
        ceremony: &str,
    ) -> AuthenticationFact {
        let route = route();
        let mut assertion = assertion();
        assertion.ceremony = CeremonyId::new(ceremony).unwrap();
        let verified =
            crate::provider::fixture::accept_assertion(&route, &assertion, UnixSeconds::new(1_010));
        AuthenticationFact::from_verified_assertion(
            verified,
            &binding(),
            authority,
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
        session::{
            SessionAuthority,
            fixture::{KEY_ID, authority_for, signer},
        },
    };

    const NOW: UnixSeconds = UnixSeconds::new(1_010);

    fn authority() -> SessionAuthority {
        authority_for(&signer("primary", KEY_ID))
    }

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
                "application_epoch",
                "assurance_profile",
                "authenticated_at",
                "binding_epoch",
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
             binds the fact to its validating catalog and binding_epoch binds it to the \
             revocation state in force when it was minted, and neither is any of those"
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
        let authority = authority();
        let binding = binding();
        // One admitted assertion mints at most one fact, so each refusal below is exercised
        // against its own admission rather than against a shared borrow.
        let admitted = || crate::provider::fixture::accept_assertion(&route, &assertion(), NOW);

        // Declared factor class must be the class the ceremony exercised.
        assert!(matches!(
            AuthenticationFact::from_verified_assertion(
                admitted(),
                &binding,
                &authority,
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
                admitted(),
                &binding,
                &authority,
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
                admitted(),
                &foreign,
                &authority,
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
    fn an_admitted_assertion_mints_at_most_one_authentication_fact() {
        // Regression (third adversarial review, amplification arm): `VerifiedProviderAssertion`
        // was `Clone` and `from_verified_assertion` only BORROWED it, so one admitted
        // assertion minted arbitrarily many facts. Minting now CONSUMES the admission, so a
        // second mint from the same value does not compile — the negative case is proved by
        // the `compile_fail` doctest on `AuthenticationFact::from_verified_assertion`, which
        // this test is the positive half of.
        let route = route();
        let authority = authority();
        let verified = crate::provider::fixture::accept_assertion(&route, &assertion(), NOW);
        let first = AuthenticationFact::from_verified_assertion(
            verified,
            &binding(),
            &authority,
            &profile_id(crate::assurance::fixture::PROFILE_PASSKEY),
        )
        .unwrap();
        // `verified` is gone here: the line below is the compile error the doctest pins.
        //   let _second = AuthenticationFact::from_verified_assertion(verified, ..);

        // Re-admitting the same assertion is possible — it is the same single-use ceremony —
        // and the second fact is refused at issue by the ceremony key of the authority's
        // ledger, not by chance.
        let readmitted = crate::provider::fixture::accept_assertion(&route, &assertion(), NOW);
        let second = AuthenticationFact::from_verified_assertion(
            readmitted,
            &binding(),
            &authority,
            &profile_id(crate::assurance::fixture::PROFILE_PASSKEY),
        )
        .unwrap();
        assert_eq!(
            first.digest(),
            second.digest(),
            "both facts are the same single-use ceremony, so the ledger spends them together"
        );
        assert_eq!(first.ceremony(), second.ceremony());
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
        let verified = permissive
            .accept(
                &presence_only,
                &crate::provider::fixture::sign_assertion(&presence_only),
                NOW,
            )
            .unwrap();

        assert!(matches!(
            AuthenticationFact::from_verified_assertion(
                verified,
                &binding(),
                &authority(),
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
        let verified = route
            .accept(
                &federated,
                &crate::provider::fixture::sign_assertion(&federated),
                NOW,
            )
            .unwrap();

        assert!(matches!(
            AuthenticationFact::from_verified_assertion(
                verified,
                &binding(),
                &authority(),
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
            SessionEpoch::GENESIS,
            SessionEpoch::GENESIS,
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
            SessionEpoch::GENESIS,
            SessionEpoch::GENESIS,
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
            SessionEpoch::GENESIS,
            SessionEpoch::GENESIS,
        );
        assert!(
            with_uv
                .control_facts()
                .contains(&AccountControlFact::UserVerificationObserved)
        );
        assert_ne!(without_uv.digest(), with_uv.digest());
    }
}
