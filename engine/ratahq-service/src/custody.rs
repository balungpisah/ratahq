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
use ratahq_tenancy::{
    domain::TenantId,
    snapshot::{RegistrySnapshotSigner, RegistrySnapshotVerifyingKey},
};

use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};

use std::{collections::BTreeMap, sync::Arc};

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
    /// Custody for the served contextual-evidence derivation boundary: the ledger
    /// attestation secret plus each tenant's continuity-governor signing seed.
    /// `EvidenceCustodyMaterial::default()` means the derivation routes are not
    /// configured and must refuse rather than fake an authority.
    pub evidence: EvidenceCustodyMaterial,
}

/// One tenant's continuity-governor signing seed, supplied by the operator at startup.
///
/// The service seals state manifests and authenticates derivation artifacts under this
/// key; the same seed must be configured on every replica that serves the tenant's
/// derivation routes.
#[derive(Clone)]
pub struct GovernorSeedMaterial {
    pub tenant_id: TenantId,
    pub seed: [u8; 32],
}

impl std::fmt::Debug for GovernorSeedMaterial {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GovernorSeedMaterial")
            .field("tenant_id", &self.tenant_id)
            .field("seed", &"<redacted>")
            .finish()
    }
}

/// Custody material for the served derivation boundary.
///
/// The attestation secret authenticates stored evidence metadata; each governor seed
/// derives the ed25519 key that seals that tenant's evidence state manifests and
/// verifies its continuity artifacts. An empty value disables the boundary: routes
/// that need it then refuse as unconfigured instead of minting authority.
#[derive(Clone, Default)]
pub struct EvidenceCustodyMaterial {
    /// Service-held metadata attestation secret, 32 bytes, required to open an
    /// authenticated ledger view. `None` leaves the boundary unconfigured.
    pub attestation_secret: Option<[u8; 32]>,
    /// Per-tenant continuity-governor signing seeds. A tenant absent here has no
    /// governor and its derivation routes refuse as unconfigured.
    pub governor_signing_seeds: Vec<GovernorSeedMaterial>,
}

impl std::fmt::Debug for EvidenceCustodyMaterial {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EvidenceCustodyMaterial")
            .field(
                "attestation_secret",
                &self.attestation_secret.map(|_| "<redacted>"),
            )
            .field("governor_signing_seeds", &self.governor_signing_seeds)
            .finish()
    }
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
    /// A deployment-stable MAC key derived from the custody-held session secret for the
    /// consumer history cursor domain. It is never serialized or returned directly by custody;
    /// the owning service exposes only the narrow API seam that needs to verify its cursors.
    history_cursor_key: [u8; 32],
    /// The metadata attestation secret for the served derivation boundary's evidence
    /// ledger. `None` when the boundary is not configured.
    evidence_attestation: Option<[u8; 32]>,
    /// Per-tenant continuity-governor signing keys for the served derivation boundary,
    /// derived at startup from the operator's seeds. `Arc` so a detached ledger fetch can
    /// hold the key without extending a custody borrow past the service lock.
    evidence_governors: BTreeMap<TenantId, Arc<SigningKey>>,
    /// The maintenance-token binding for THIS running instance: a digest over the key
    /// authority and the operator-supplied instance id. Held here — not recomputed from the
    /// token — so the administration check compares against the instance this custody was
    /// established for, never against whatever identity the token claims.
    instance_binding: String,
}

/// A capability for authenticating opaque consumer-history cursor material.
///
/// The key never leaves this type, is never serialized, and has no `Clone` implementation. The
/// HTTP adapter receives this narrow MAC operation rather than an accessor for custody bytes.
pub struct ConsumerHistoryCursorMac {
    key: [u8; 32],
}

impl ConsumerHistoryCursorMac {
    fn from_key(key: [u8; 32]) -> Self {
        Self { key }
    }

    /// Compute the domain-specific HMAC-SHA256 tag for opaque cursor material.
    pub fn tag(&self, message: &[u8]) -> [u8; 32] {
        hmac_sha256(&self.key, message)
    }
}

/// RFC 2104 HMAC-SHA256 over `message` with `key`.
pub(crate) fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut key_block = [0_u8; BLOCK];
    if key.len() > BLOCK {
        let hashed = Sha256::digest(key);
        key_block[..32].copy_from_slice(hashed.as_slice());
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36_u8; BLOCK];
    let mut opad = [0x5c_u8; BLOCK];
    for index in 0..BLOCK {
        ipad[index] ^= key_block[index];
        opad[index] ^= key_block[index];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(message);
    let inner_digest = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_digest);
    outer.finalize().into()
}

impl std::fmt::Debug for ConsumerHistoryCursorMac {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ConsumerHistoryCursorMac")
            .field("key", &"<redacted>")
            .finish()
    }
}

impl ServiceCustody {
    /// Build custody from operator-supplied material, bound to one running instance.
    ///
    /// Refuses an all-zero secret and any secret reused across two domains. Both are operator
    /// mistakes that silently weaken every signature the service later makes, so they are
    /// refused at startup rather than diagnosed after a compromise.
    ///
    /// `instance_id` names the running instance, not the key authority. Two services started
    /// from the same secrets are the same authority but distinct instances; folding the id
    /// into `Self::instance_binding` is what keeps their maintenance tokens apart. The id
    /// must be unique per running instance — that uniqueness is deployment-held, and this
    /// type cannot check it.
    pub fn establish(
        material: CustodyMaterial,
        instance_id: &crate::service::InstanceId,
    ) -> Result<Self, ServiceError> {
        let mut secrets: Vec<(&'static str, [u8; 32])> = vec![
            ("identity-snapshot", material.identity_snapshot),
            ("authn-snapshot", material.authn_snapshot),
            ("authz-snapshot", material.authz_snapshot),
            ("session-signing", material.session_signing),
            ("directory-snapshot", material.directory_snapshot),
            ("registry-snapshot", material.registry_snapshot),
        ];
        if let Some(attestation) = material.evidence.attestation_secret {
            secrets.push(("evidence-attestation", attestation));
        }
        secrets.extend(
            material
                .evidence
                .governor_signing_seeds
                .iter()
                .map(|seed| ("evidence-continuity-governor", seed.seed)),
        );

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

        let mut evidence_governors: BTreeMap<TenantId, Arc<SigningKey>> = BTreeMap::new();
        for governor_seed in &material.evidence.governor_signing_seeds {
            if evidence_governors
                .insert(
                    governor_seed.tenant_id.clone(),
                    Arc::new(SigningKey::from_bytes(&governor_seed.seed)),
                )
                .is_some()
            {
                return Err(ServiceError::CustodyRefused {
                    detail: format!(
                        "tenant {} holds two evidence continuity-governor seeds",
                        governor_seed.tenant_id.as_str()
                    ),
                });
            }
        }

        let session_signing_key_id = SigningKeyId::new(material.session_signing_key_id.clone())
            .map_err(|error| ServiceError::CustodyRefused {
                detail: format!("the session signing key identifier is unusable: {error}"),
            })?;

        let identity_snapshot =
            IdentitySnapshotSigner::from_custody_secret(material.identity_snapshot);
        let authn_snapshot = AuthoritySnapshotSigner::from_custody_secret(material.authn_snapshot);
        let authz_snapshot = AuthzSnapshotSigner::from_custody_secret(material.authz_snapshot);
        let directory_snapshot =
            DirectorySnapshotSigner::from_custody_secret(material.directory_snapshot);
        let registry_snapshot =
            RegistrySnapshotSigner::from_custody_secret(material.registry_snapshot);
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
        let history_cursor_key = derive_history_cursor_key(material.session_signing);

        // The maintenance-token binding: the key authority AND this instance's configured id,
        // digested together. Identical custody secrets alone would give two running instances
        // the same binding — the instance id is what separates them.
        let published = PublishedVerificationKeys {
            identity_snapshot_hex: identity_snapshot.verification_key_hex(),
            authn_snapshot_hex: authn_snapshot.verification_key_hex(),
            authz_snapshot_hex: authz_snapshot.verification_key_hex(),
            directory_snapshot_hex: directory_snapshot.verification_key_hex(),
            registry_snapshot_hex: registry_snapshot.verification_key_hex(),
            session_hex: session_signer.verification_key_hex(),
            session_key_id: session_signing_key_id.to_string(),
        };
        let instance_binding =
            instance_binding_digest(&authority_digest(&published), instance_id.as_str());

        Ok(Self {
            identity_snapshot,
            authn_snapshot,
            authz_snapshot,
            directory_snapshot,
            registry_snapshot,
            session_signer,
            session_verification,
            session_signing_key_id,
            history_cursor_key,
            evidence_attestation: material.evidence.attestation_secret,
            evidence_governors,
            instance_binding,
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

    /// Refuse a maintenance token that is not bound to THIS running instance.
    ///
    /// The comparison is against the instance binding this custody was established with —
    /// authority digest AND configured instance id — so a token minted by another instance is
    /// foreign even when that instance holds identical custody secrets.
    pub(crate) fn check_authority(
        &self,
        token: &crate::service::MaintenanceToken,
    ) -> Result<(), ServiceError> {
        if token.binding() == self.instance_binding() {
            return Ok(());
        }
        Err(ServiceError::MaintenanceTokenForeign)
    }

    /// The maintenance-token binding for this running instance.
    ///
    /// A digest over [`Self::authority_id`] and the configured instance id. Distinct instance
    /// ids over identical custody secrets derive distinct bindings — distinct inputs to the
    /// digest cannot collide — which is the whole of what code can hold: that two deployments
    /// were actually handed distinct ids is deployment-held.
    pub(crate) fn instance_binding(&self) -> &str {
        &self.instance_binding
    }

    /// A digest over this custody's public keys, identifying the key AUTHORITY it represents.
    ///
    /// Two services started from the same secrets are the same authority and share this
    /// digest; two started from different secrets do not. Derived from public halves only, so
    /// it discloses nothing a caller could not already read.
    ///
    /// This identifies the authority, not a running instance, and is no longer what a
    /// maintenance token binds to: services that share an authority still hold distinct
    /// tokens when their instance ids differ — see `Self::instance_binding`. Two services
    /// sharing both secrets and instance id still share a token; that half is deployment-held.
    pub fn authority_id(&self) -> String {
        authority_digest(&self.published_verification_keys())
    }

    /// The MAC key for consumer history cursors. This key is derived from operator-supplied
    /// custody material, so every replica configured with the same custody can verify a cursor
    /// emitted by another replica. Rotation of that custody material intentionally invalidates
    /// outstanding cursors, just like rotation of the other service-held secrets.
    pub(crate) fn history_cursor_mac(&self) -> ConsumerHistoryCursorMac {
        ConsumerHistoryCursorMac::from_key(self.history_cursor_key)
    }

    /// The evidence-ledger metadata attestation secret, when the served derivation
    /// boundary is configured. Held (not returned as a signer) because the ledger uses it
    /// directly for MAC verification rather than through a domain signer type.
    pub(crate) fn evidence_attestation(&self) -> Option<[u8; 32]> {
        self.evidence_attestation
    }

    /// The continuity-governor signing key for `tenant_id`, if configured. The `Arc` lets a
    /// detached ledger fetch hold the key after the service lock is released.
    pub(crate) fn evidence_governor(&self, tenant_id: &TenantId) -> Option<Arc<SigningKey>> {
        self.evidence_governors.get(tenant_id).cloned()
    }

    /// Every configured evidence governor, for building the ledger key registry.
    pub(crate) fn evidence_governors(&self) -> &BTreeMap<TenantId, Arc<SigningKey>> {
        &self.evidence_governors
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

const HISTORY_CURSOR_MAC_DOMAIN: &[u8] = b"ratahq:consumer-history-cursor-mac:v1";

fn derive_history_cursor_key(session_secret: [u8; 32]) -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(HISTORY_CURSOR_MAC_DOMAIN);
    digest.update(session_secret);
    digest.finalize().into()
}

/// The digest over the six published verification keys: the identity of the key authority.
///
/// Length-prefixes each part so one key cannot bleed into the next's bytes.
fn authority_digest(published: &PublishedVerificationKeys) -> String {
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

/// The maintenance-token binding: the authority digest and the instance id, digested as one.
///
/// Both parts length-prefixed, so neither can bleed into the other. This is the value a
/// maintenance token carries and what [`ServiceCustody::check_authority`] compares against.
fn instance_binding_digest(authority_id: &str, instance_id: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update((authority_id.len() as u64).to_be_bytes());
    hasher.update(authority_id.as_bytes());
    hasher.update((instance_id.len() as u64).to_be_bytes());
    hasher.update(instance_id.as_bytes());
    format!("sha256:{:x}", hasher.finalize())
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
    use crate::service::InstanceId;

    pub(crate) fn material() -> CustodyMaterial {
        CustodyMaterial {
            identity_snapshot: [1u8; 32],
            authn_snapshot: [2u8; 32],
            authz_snapshot: [3u8; 32],
            session_signing: [4u8; 32],
            directory_snapshot: [5u8; 32],
            registry_snapshot: [6u8; 32],
            session_signing_key_id: "service-session-key-1".to_owned(),
            evidence: EvidenceCustodyMaterial::default(),
        }
    }

    fn instance(name: &str) -> InstanceId {
        InstanceId::new(name).unwrap()
    }

    #[test]
    fn distinct_secrets_establish_custody() {
        let custody = ServiceCustody::establish(material(), &instance("instance-unit-1")).unwrap();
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
        let custody = ServiceCustody::establish(material(), &instance("instance-unit-1")).unwrap();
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
        let error = ServiceCustody::establish(reused, &instance("instance-unit-1")).unwrap_err();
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
            let error =
                ServiceCustody::establish(zeroed, &instance("instance-unit-1")).unwrap_err();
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
        let error = ServiceCustody::establish(bad, &instance("instance-unit-1")).unwrap_err();
        assert!(
            matches!(error, ServiceError::CustodyRefused { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn identical_secrets_with_distinct_instance_ids_derive_distinct_bindings() {
        let one = ServiceCustody::establish(material(), &instance("instance-unit-1")).unwrap();
        let two = ServiceCustody::establish(material(), &instance("instance-unit-2")).unwrap();
        // Same secrets: the SAME authority...
        assert_eq!(one.authority_id(), two.authority_id());
        // ...but distinct instances: distinct maintenance-token bindings.
        assert_ne!(one.instance_binding(), two.instance_binding());
    }

    #[test]
    fn identical_secrets_and_instance_id_derive_the_same_binding() {
        let one = ServiceCustody::establish(material(), &instance("instance-unit-1")).unwrap();
        let two = ServiceCustody::establish(material(), &instance("instance-unit-1")).unwrap();
        assert_eq!(one.instance_binding(), two.instance_binding());
    }

    #[test]
    fn debug_output_carries_no_secret_material() {
        let custody = ServiceCustody::establish(material(), &instance("instance-unit-1")).unwrap();
        let rendered = format!("{custody:?}");
        assert!(rendered.contains("service-session-key-1"));
        assert!(!rendered.contains("0101010101"));
        let material_rendered = format!("{:?}", material());
        assert!(!material_rendered.contains("0101010101"));
        assert!(!material_rendered.contains('['));
    }
}
