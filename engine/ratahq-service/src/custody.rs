//! Key custody for the owning service.
//!
//! Every signing key the service uses is built here, from secrets supplied at startup, and is
//! never handed back out. [`ServiceCustody`] is not `Clone`, not `Deserialize`, and its `Debug`
//! shows key identifiers only. A caller that wants a signature must ask the service to perform
//! the operation; it cannot obtain the signer and perform its own.
//!
//! # What this does not establish
//!
//! The secrets live in this process's memory. There is no hardware security module, no key
//! management service, no separation between the party that runs the service and the party that
//! holds the keys, and no rotation ceremony. Closing that is deployment work, not library work:
//! see the crate documentation's residual-floor section.

use ratahq_authn::{
    authority_snapshot::AuthoritySnapshotSigner,
    domain::SigningKeyId,
    session::{SessionSigner, SessionVerificationKey},
};
use ratahq_authz::snapshot::SnapshotSigner as AuthzSnapshotSigner;
use ratahq_identity::snapshot::SnapshotSigner as IdentitySnapshotSigner;
use ratahq_tenancy::snapshot::{RegistrySnapshotSigner, RegistrySnapshotVerifyingKey};

use crate::{
    directory_snapshot::{DirectorySnapshotSigner, DirectorySnapshotVerifyingKey},
    error::ServiceError,
};

/// The six independent secrets the service needs, supplied by the operator at startup.
///
/// They must differ from one another. Reusing one secret across two domains would let a
/// signature minted for one purpose verify for another, which is the exact confusion the
/// domain-separated signing in the wave-one crates exists to prevent — so this type refuses it
/// rather than trusting the operator to notice.
pub struct CustodyMaterial {
    pub identity_snapshot: [u8; 32],
    pub authn_snapshot: [u8; 32],
    pub authz_snapshot: [u8; 32],
    pub session_signing: [u8; 32],
    pub directory_snapshot: [u8; 32],
    pub registry_snapshot: [u8; 32],
    pub session_signing_key_id: String,
}

impl std::fmt::Debug for CustodyMaterial {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CustodyMaterial")
            .field("session_signing_key_id", &self.session_signing_key_id)
            .finish_non_exhaustive()
    }
}

/// The service's held signing keys.
pub struct ServiceCustody {
    identity_snapshot: IdentitySnapshotSigner,
    authn_snapshot: AuthoritySnapshotSigner,
    authz_snapshot: AuthzSnapshotSigner,
    directory_snapshot: DirectorySnapshotSigner,
    registry_snapshot: RegistrySnapshotSigner,
    session_signer: SessionSigner,
    session_verification: SessionVerificationKey,
    session_signing_key_id: SigningKeyId,
}

impl ServiceCustody {
    /// Build custody from operator-supplied material.
    ///
    /// Refuses an all-zero secret and any secret reused across two domains. Both are operator
    /// mistakes that silently weaken every signature the service later makes, so they are
    /// refused at startup rather than diagnosed after a compromise.
    pub fn establish(material: CustodyMaterial) -> Result<Self, ServiceError> {
        let secrets = [
            ("identity-snapshot", material.identity_snapshot),
            ("authn-snapshot", material.authn_snapshot),
            ("authz-snapshot", material.authz_snapshot),
            ("session-signing", material.session_signing),
            ("directory-snapshot", material.directory_snapshot),
            ("registry-snapshot", material.registry_snapshot),
        ];

        for (domain, secret) in &secrets {
            if secret.iter().all(|byte| *byte == 0) {
                return Err(ServiceError::CustodyRefused {
                    detail: format!("the {domain} secret is all zero bytes"),
                });
            }
        }

        for (index, (domain, secret)) in secrets.iter().enumerate() {
            for (other_domain, other_secret) in secrets.iter().skip(index + 1) {
                if secret == other_secret {
                    return Err(ServiceError::CustodyRefused {
                        detail: format!(
                            "the {domain} and {other_domain} secrets are identical; \
                             each signing domain requires its own key"
                        ),
                    });
                }
            }
        }

        let session_signing_key_id = SigningKeyId::new(material.session_signing_key_id.clone())
            .map_err(|error| ServiceError::CustodyRefused {
                detail: format!("the session signing key identifier is unusable: {error}"),
            })?;

        let session_signer = SessionSigner::from_custody_secret(
            material.session_signing,
            session_signing_key_id.clone(),
        );
        let session_verification = SessionVerificationKey::from_configured_hex(
            &session_signer.verification_key_hex(),
            session_signing_key_id.clone(),
        )
        .map_err(|error| ServiceError::CustodyRefused {
            detail: format!("the session verification key did not round-trip: {error}"),
        })?;

        Ok(Self {
            identity_snapshot: IdentitySnapshotSigner::from_custody_secret(
                material.identity_snapshot,
            ),
            authn_snapshot: AuthoritySnapshotSigner::from_custody_secret(material.authn_snapshot),
            authz_snapshot: AuthzSnapshotSigner::from_custody_secret(material.authz_snapshot),
            directory_snapshot: DirectorySnapshotSigner::from_custody_secret(
                material.directory_snapshot,
            ),
            registry_snapshot: RegistrySnapshotSigner::from_custody_secret(
                material.registry_snapshot,
            ),
            session_signer,
            session_verification,
            session_signing_key_id,
        })
    }

    pub(crate) fn identity_snapshot(&self) -> &IdentitySnapshotSigner {
        &self.identity_snapshot
    }

    pub(crate) fn authn_snapshot(&self) -> &AuthoritySnapshotSigner {
        &self.authn_snapshot
    }

    pub(crate) fn authz_snapshot(&self) -> &AuthzSnapshotSigner {
        &self.authz_snapshot
    }

    pub(crate) fn directory_snapshot(&self) -> &DirectorySnapshotSigner {
        &self.directory_snapshot
    }

    /// The directory verification key, for verifying a sealed directory on restore.
    pub(crate) fn directory_verifying(
        &self,
    ) -> Result<DirectorySnapshotVerifyingKey, ServiceError> {
        DirectorySnapshotVerifyingKey::from_configured_hex(
            &self.directory_snapshot.verification_key_hex(),
        )
    }

    pub(crate) fn registry_snapshot(&self) -> &RegistrySnapshotSigner {
        &self.registry_snapshot
    }

    /// The registry verification key, for verifying a sealed registry on restore.
    pub(crate) fn registry_verifying(&self) -> Result<RegistrySnapshotVerifyingKey, ServiceError> {
        Ok(RegistrySnapshotVerifyingKey::from_configured_hex(
            &self.registry_snapshot.verification_key_hex(),
        )?)
    }

    pub(crate) fn session_signer(&self) -> &SessionSigner {
        &self.session_signer
    }

    /// The session verification key, cloned for handing to the session authority at startup.
    pub(crate) fn session_verification(&self) -> Result<SessionVerificationKey, ServiceError> {
        SessionVerificationKey::from_configured_hex(
            &self.session_verification.verification_key_hex(),
            self.session_signing_key_id.clone(),
        )
        .map_err(|error| ServiceError::CustodyRefused {
            detail: format!("the session verification key did not round-trip: {error}"),
        })
    }

    /// Refuse a maintenance token minted for a different authority.
    pub(crate) fn check_authority(
        &self,
        token: &crate::service::MaintenanceToken,
    ) -> Result<(), ServiceError> {
        if token.authority() == self.authority_id() {
            return Ok(());
        }
        Err(ServiceError::MaintenanceTokenForeign)
    }

    /// A digest over this custody's public keys, identifying the authority it represents.
    ///
    /// Two services started from the same secrets are the same authority and share this; two
    /// started from different secrets do not. Derived from public halves only, so it discloses
    /// nothing a caller could not already read.
    pub(crate) fn authority_id(&self) -> String {
        let published = self.published_verification_keys();
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        for part in [
            published.identity_snapshot_hex.as_str(),
            published.authn_snapshot_hex.as_str(),
            published.authz_snapshot_hex.as_str(),
            published.directory_snapshot_hex.as_str(),
            published.registry_snapshot_hex.as_str(),
            published.session_hex.as_str(),
        ] {
            hasher.update((part.len() as u64).to_be_bytes());
            hasher.update(part.as_bytes());
        }
        format!("sha256:{:x}", hasher.finalize())
    }

    /// The public verification keys, for an operator to record out of band.
    ///
    /// Public halves only. There is no accessor for any secret, and none may be added: a
    /// caller that can read a signing key can mint every artifact the service seals.
    pub fn published_verification_keys(&self) -> PublishedVerificationKeys {
        PublishedVerificationKeys {
            identity_snapshot_hex: self.identity_snapshot.verification_key_hex(),
            authn_snapshot_hex: self.authn_snapshot.verification_key_hex(),
            authz_snapshot_hex: self.authz_snapshot.verification_key_hex(),
            directory_snapshot_hex: self.directory_snapshot.verification_key_hex(),
            registry_snapshot_hex: self.registry_snapshot.verification_key_hex(),
            session_hex: self.session_signer.verification_key_hex(),
            session_key_id: self.session_signing_key_id.to_string(),
        }
    }
}

impl std::fmt::Debug for ServiceCustody {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ServiceCustody")
            .field("session_signing_key_id", &self.session_signing_key_id)
            .finish_non_exhaustive()
    }
}

/// The public verification halves of the service's keys.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublishedVerificationKeys {
    pub identity_snapshot_hex: String,
    pub authn_snapshot_hex: String,
    pub authz_snapshot_hex: String,
    pub directory_snapshot_hex: String,
    pub registry_snapshot_hex: String,
    pub session_hex: String,
    pub session_key_id: String,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    pub(crate) fn material() -> CustodyMaterial {
        CustodyMaterial {
            identity_snapshot: [1u8; 32],
            authn_snapshot: [2u8; 32],
            authz_snapshot: [3u8; 32],
            session_signing: [4u8; 32],
            directory_snapshot: [5u8; 32],
            registry_snapshot: [6u8; 32],
            session_signing_key_id: "service-session-key-1".to_owned(),
        }
    }

    #[test]
    fn distinct_secrets_establish_custody() {
        let custody = ServiceCustody::establish(material()).unwrap();
        let published = custody.published_verification_keys();
        assert_eq!(published.session_key_id, "service-session-key-1");
        for hex in [
            &published.identity_snapshot_hex,
            &published.authn_snapshot_hex,
            &published.authz_snapshot_hex,
            &published.directory_snapshot_hex,
            &published.registry_snapshot_hex,
            &published.session_hex,
        ] {
            assert_eq!(hex.len(), 64, "{hex}");
        }
    }

    #[test]
    fn every_published_key_differs_from_every_other() {
        let custody = ServiceCustody::establish(material()).unwrap();
        let published = custody.published_verification_keys();
        let keys = [
            published.identity_snapshot_hex,
            published.authn_snapshot_hex,
            published.authz_snapshot_hex,
            published.directory_snapshot_hex,
            published.registry_snapshot_hex,
            published.session_hex,
        ];
        for (index, key) in keys.iter().enumerate() {
            for other in keys.iter().skip(index + 1) {
                assert_ne!(key, other);
            }
        }
    }

    #[test]
    fn a_secret_reused_across_two_domains_refuses() {
        let mut reused = material();
        reused.authz_snapshot = reused.identity_snapshot;
        let error = ServiceCustody::establish(reused).unwrap_err();
        assert!(
            matches!(error, ServiceError::CustodyRefused { ref detail } if detail.contains("identical")),
            "{error:?}"
        );
    }

    #[test]
    fn every_all_zero_secret_refuses_by_name() {
        for domain in [
            "identity",
            "authn",
            "authz",
            "session",
            "directory",
            "registry",
        ] {
            let mut zeroed = material();
            match domain {
                "identity" => zeroed.identity_snapshot = [0u8; 32],
                "authn" => zeroed.authn_snapshot = [0u8; 32],
                "authz" => zeroed.authz_snapshot = [0u8; 32],
                "session" => zeroed.session_signing = [0u8; 32],
                "directory" => zeroed.directory_snapshot = [0u8; 32],
                _ => zeroed.registry_snapshot = [0u8; 32],
            }
            let error = ServiceCustody::establish(zeroed).unwrap_err();
            assert!(
                matches!(error, ServiceError::CustodyRefused { ref detail } if detail.contains("all zero")),
                "{domain}: {error:?}"
            );
        }
    }

    #[test]
    fn an_unusable_session_key_identifier_refuses() {
        let mut bad = material();
        bad.session_signing_key_id = String::new();
        let error = ServiceCustody::establish(bad).unwrap_err();
        assert!(
            matches!(error, ServiceError::CustodyRefused { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn debug_output_carries_no_secret_material() {
        let custody = ServiceCustody::establish(material()).unwrap();
        let rendered = format!("{custody:?}");
        assert!(rendered.contains("service-session-key-1"));
        assert!(!rendered.contains("0101010101"));
        let material_rendered = format!("{:?}", material());
        assert!(!material_rendered.contains("0101010101"));
        assert!(!material_rendered.contains('['));
    }
}
