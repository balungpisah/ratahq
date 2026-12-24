//! The credential ledger: the one credential reference of each application.
//!
//! # What it establishes
//!
//! - An application holds at most one credential, and it is never replaced. Only its expiry can
//!   move, and only later ([`CredentialLedger::extend`]).
//! - One [`CredentialReference`] is bound to exactly one [`ApplicationId`], in that
//!   application's one [`Environment`], for all time.
//! - A credential is not accepted after its expiry.
//!
//! There is no revocation here. An application is stopped by suspending it (its lifecycle
//! state), and a leaked client key by rotating or disabling that client.
//!
//! # Secrets
//!
//! The ledger stores no secret material and returns none. A [`CredentialReference`] names
//! approved custody; it is not a credential and cannot be presented as one.
//!
//! # What this module does NOT establish
//!
//! - **It does not know what an application is.** There is no owning tenant and no lifecycle
//!   state here. The registry checks that every credential belongs to a registered application.
//! - **It does not audit.** No actor, approval or reason is recorded here.
//! - **It is one process's memory.** The owning service persists it.

use ratahq_state::{CowMap, Depth};
use serde::{Deserialize, Serialize};

use crate::domain::{ApplicationId, CredentialReference, Environment, UnixSeconds};
use crate::error::TenancyError;

/// The credential of one application: a reference to custody, never a secret.
///
/// It deserializes only through the checked [`ApplicationCredentialWire`] conversion.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "ApplicationCredentialWire")]
pub struct ApplicationCredential {
    application: ApplicationId,
    environment: Environment,
    reference: CredentialReference,
    created_at: UnixSeconds,
    expires_at: Option<UnixSeconds>,
}

/// The wire form of an [`ApplicationCredential`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationCredentialWire {
    pub application: ApplicationId,
    pub environment: Environment,
    pub reference: CredentialReference,
    pub created_at: UnixSeconds,
    pub expires_at: Option<UnixSeconds>,
}

impl TryFrom<ApplicationCredentialWire> for ApplicationCredential {
    type Error = TenancyError;

    fn try_from(wire: ApplicationCredentialWire) -> Result<Self, Self::Error> {
        let ApplicationCredentialWire {
            application,
            environment,
            reference,
            created_at,
            expires_at,
        } = wire;
        if let Some(expiry) = expires_at
            && expiry <= created_at
        {
            return Err(TenancyError::CredentialExpiryInvalid {
                detail: format!(
                    "expiry {expiry} is not after creation {created_at}; the credential could \
                     never be accepted"
                ),
            });
        }
        Ok(Self {
            application,
            environment,
            reference,
            created_at,
            expires_at,
        })
    }
}

impl ApplicationCredential {
    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn environment(&self) -> Environment {
        self.environment
    }

    /// The reference to approved custody. Not a secret, and not exchangeable for one here.
    pub fn reference(&self) -> &CredentialReference {
        &self.reference
    }

    pub fn created_at(&self) -> UnixSeconds {
        self.created_at
    }

    pub fn expires_at(&self) -> Option<UnixSeconds> {
        self.expires_at
    }

    fn is_accepted_at(&self, at: UnixSeconds) -> bool {
        self.expires_at.is_none_or(|expiry| at <= expiry)
    }
}

/// The credential of each application.
///
/// `bindings` is derived from the credentials (`Self::from_credentials`) and is not serialized.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(PartialEq, Eq))]
#[serde(transparent)]
pub struct CredentialLedger {
    credentials: CowMap<ApplicationId, ApplicationCredential>,
    #[serde(skip)]
    bindings: CowMap<CredentialReference, ApplicationId>,
}

impl Default for CredentialLedger {
    fn default() -> Self {
        Self {
            credentials: CowMap::with_depth(Depth::Two),
            bindings: CowMap::with_depth(Depth::Two),
        }
    }
}

impl CredentialLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build a ledger from stored credentials, deriving the reference bindings. Every credential
    /// must be filed under its own application, and no reference may have two owners.
    pub(crate) fn from_credentials(
        credentials: CowMap<ApplicationId, ApplicationCredential>,
    ) -> Result<Self, TenancyError> {
        let mut bindings: CowMap<CredentialReference, ApplicationId> =
            CowMap::with_depth(Depth::Two);
        for (application, credential) in credentials.sorted_iter() {
            if &credential.application != application {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "the credential filed under {application} names application {}",
                        credential.application
                    ),
                });
            }
            if let Some(earlier) =
                bindings.insert(credential.reference.clone(), application.clone())
            {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "reference {} belongs to {earlier} and to {application}; a reference has \
                         exactly one owner",
                        credential.reference
                    ),
                });
            }
        }
        let mut ledger = Self {
            credentials,
            bindings,
        };
        ledger.take_touched_applications();
        Ok(ledger)
    }

    /// Drain the touched keys, returning the applications whose credential was touched. The
    /// bindings derive from the credentials, so their touches carry nothing further.
    pub(crate) fn take_touched_applications(&mut self) -> Vec<ApplicationId> {
        self.bindings.take_dirty();
        self.credentials.take_dirty()
    }

    #[cfg(test)]
    pub(crate) fn bindings(&self) -> &CowMap<CredentialReference, ApplicationId> {
        &self.bindings
    }

    /// Every credential, in the order of its application.
    pub fn sorted_iter(&self) -> impl Iterator<Item = &ApplicationCredential> {
        self.credentials
            .sorted_iter()
            .map(|(_, credential)| credential)
    }

    /// Bind the first and only credential of an application.
    pub fn bind(&mut self, credential: ApplicationCredential) -> Result<(), TenancyError> {
        if let Some(owner) = self.bindings.get(&credential.reference) {
            return Err(TenancyError::CredentialSharedAcrossApplications {
                reference: credential.reference.as_str().to_owned(),
                bound_to: owner.clone(),
            });
        }
        if self.credentials.contains_key(&credential.application) {
            return Err(TenancyError::ApplicationAlreadyExists {
                application: credential.application,
            });
        }
        self.bindings
            .insert(credential.reference.clone(), credential.application.clone());
        self.credentials
            .insert(credential.application.clone(), credential);
        Ok(())
    }

    /// Move the expiry of an application's credential later. An expired credential is not brought
    /// back, and an expiry is never moved earlier. A credential without an expiry needs no change.
    pub fn extend(
        &mut self,
        application: &ApplicationId,
        now: UnixSeconds,
        until: UnixSeconds,
    ) -> Result<(), TenancyError> {
        let not_accepted = || TenancyError::NoActiveCredential {
            application: application.clone(),
        };
        let current = self
            .credential(application)
            .filter(|credential| credential.is_accepted_at(now))
            .ok_or_else(not_accepted)?;
        if current.expires_at.is_none_or(|expiry| expiry >= until) {
            return Ok(());
        }
        self.credentials
            .get_mut(application)
            .ok_or_else(not_accepted)?
            .expires_at = Some(until);
        Ok(())
    }

    /// The credential this reference names, if it is accepted at this instant.
    pub fn accepted(
        &self,
        reference: &CredentialReference,
        at: UnixSeconds,
    ) -> Option<&ApplicationCredential> {
        self.credential(self.owner(reference)?)
            .filter(|credential| credential.is_accepted_at(at))
    }

    /// The application a reference is bound to, whether or not it is still accepted.
    pub fn owner(&self, reference: &CredentialReference) -> Option<&ApplicationId> {
        self.bindings.get(reference)
    }

    pub fn credential(&self, application: &ApplicationId) -> Option<&ApplicationCredential> {
        self.credentials.get(application)
    }

    pub fn is_empty(&self) -> bool {
        self.credentials.is_empty()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use pretty_assertions::assert_eq;

    fn application(name: &str) -> ApplicationId {
        ApplicationId::new(name).unwrap()
    }

    fn reference(name: &str) -> CredentialReference {
        CredentialReference::new(name).unwrap()
    }

    fn wire(app: &str, reference_name: &str) -> ApplicationCredentialWire {
        ApplicationCredentialWire {
            application: application(app),
            environment: Environment::Production,
            reference: reference(reference_name),
            created_at: UnixSeconds(1_000),
            expires_at: None,
        }
    }

    fn credential(app: &str, reference_name: &str) -> ApplicationCredential {
        wire(app, reference_name).try_into().unwrap()
    }

    fn expiring(app: &str, reference_name: &str, expires_at: u64) -> ApplicationCredential {
        ApplicationCredentialWire {
            expires_at: Some(UnixSeconds(expires_at)),
            ..wire(app, reference_name)
        }
        .try_into()
        .unwrap()
    }

    fn accepts(ledger: &CredentialLedger, reference_name: &str, at: u64) -> bool {
        ledger
            .accepted(&reference(reference_name), UnixSeconds(at))
            .is_some()
    }

    fn ledger_with_one_credential() -> CredentialLedger {
        let mut ledger = CredentialLedger::new();
        ledger.bind(credential("app-one", "ref-one")).unwrap();
        ledger
    }

    #[test]
    fn an_applications_credential_is_never_replaced() {
        let mut ledger = ledger_with_one_credential();
        let before = ledger.clone();
        assert_eq!(
            ledger.bind(credential("app-one", "ref-two")).unwrap_err(),
            TenancyError::ApplicationAlreadyExists {
                application: application("app-one"),
            }
        );
        assert_eq!(ledger, before);
        assert_eq!(ledger.owner(&reference("ref-two")), None);
    }

    #[test]
    fn a_credential_reference_is_never_bound_twice_in_any_environment() {
        let mut ledger = CredentialLedger::new();
        ledger.bind(expiring("app-one", "ref-one", 2_000)).unwrap();
        let staging = ApplicationCredentialWire {
            environment: Environment::Staging,
            created_at: UnixSeconds(3_000),
            ..wire("app-two", "ref-one")
        };
        // The binding outlives the expiry of the credential.
        for second in [
            credential("app-two", "ref-one"),
            staging.try_into().unwrap(),
            credential("app-one", "ref-one"),
        ] {
            assert_eq!(
                ledger.bind(second).unwrap_err(),
                TenancyError::CredentialSharedAcrossApplications {
                    reference: "ref-one".to_owned(),
                    bound_to: application("app-one"),
                }
            );
        }
        assert!(ledger.credential(&application("app-two")).is_none());
    }

    #[test]
    fn a_reference_the_ledger_has_never_bound_is_not_accepted() {
        let ledger = ledger_with_one_credential();
        assert!(!accepts(&ledger, "ref-unknown", 1_000));
        assert_eq!(ledger.owner(&reference("ref-unknown")), None);
    }

    #[test]
    fn a_credential_without_an_expiry_is_always_accepted() {
        let ledger = ledger_with_one_credential();
        for at in [0, 1_000, u64::MAX] {
            assert!(accepts(&ledger, "ref-one", at), "{at}");
        }
    }

    #[test]
    fn an_expired_credential_is_accepted_at_its_expiry_and_never_after() {
        let mut ledger = CredentialLedger::new();
        ledger.bind(expiring("app-one", "ref-one", 5_000)).unwrap();
        ledger.bind(credential("app-two", "ref-two")).unwrap();
        assert!(accepts(&ledger, "ref-one", 5_000));
        assert!(!accepts(&ledger, "ref-one", 5_001));
        assert!(accepts(&ledger, "ref-two", 5_001));
    }

    #[test]
    fn a_credential_is_extended_only_forward_and_only_while_it_is_accepted() {
        let app = application("app-one");
        let mut ledger = CredentialLedger::new();
        ledger.bind(expiring("app-one", "ref-one", 2_000)).unwrap();
        ledger.bind(expiring("app-two", "ref-two", 2_000)).unwrap();
        let expiry = |ledger: &CredentialLedger| ledger.credential(&app).unwrap().expires_at();

        ledger
            .extend(&app, UnixSeconds(1_500), UnixSeconds(1_800))
            .unwrap();
        assert_eq!(expiry(&ledger), Some(UnixSeconds(2_000)));
        ledger
            .extend(&app, UnixSeconds(2_000), UnixSeconds(3_000))
            .unwrap();
        assert_eq!(expiry(&ledger), Some(UnixSeconds(3_000)));
        assert!(accepts(&ledger, "ref-one", 3_000));
        assert!(!accepts(&ledger, "ref-two", 3_000));

        assert!(matches!(
            ledger.extend(&app, UnixSeconds(3_001), UnixSeconds(4_000)),
            Err(TenancyError::NoActiveCredential { .. })
        ));
        assert_eq!(expiry(&ledger), Some(UnixSeconds(3_000)));
    }

    #[test]
    fn an_expiry_must_be_after_creation() {
        for (expiry, accepted) in [(999, false), (1_000, false), (1_001, true)] {
            let outcome = ApplicationCredential::try_from(ApplicationCredentialWire {
                expires_at: Some(UnixSeconds(expiry)),
                ..wire("app-one", "ref-one")
            });
            assert_eq!(outcome.is_ok(), accepted, "{expiry}: {outcome:?}");
        }
    }
}
