//! Key custody for the owning service.
//!
//! Every signing key the service uses is built here, from secrets supplied at startup, and is
//! never handed back out. [`ServiceCustody`] is not `Clone`, not `Deserialize`, and its `Debug`
//! carries no secret material. A caller that wants a signature must ask the service to perform
//! the operation; it cannot obtain the signer and perform its own.
//!
//! # What this does not establish
//!
//! The secrets live in this process's memory. There is no hardware security module, no key
//! management service, no separation between the party that runs the service and the party that
//! holds the keys, and no rotation ceremony. Closing that is deployment work, not library work:
//! see the crate documentation's residual-floor section.

use ratahq_tenancy::domain::TenantId;

use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};

use std::{collections::BTreeMap, sync::Arc};

pub use crate::state_binding::{CustodySigner, InMemoryEd25519Signer};
use crate::{
    error::ServiceError,
    state_binding::{StateBindingSigner, StateBindingVerifyingKey},
};

/// Overwrite secret bytes in place with zeros, using [`core::hint::black_box`] to inhibit
/// dead-store elimination without `unsafe`.
pub(crate) fn zeroize_bytes(bytes: &mut [u8]) {
    for byte in bytes.iter_mut() {
        *byte = 0;
    }
    core::hint::black_box(bytes);
}

pub(crate) fn zeroize_option_key(secret: &mut Option<[u8; 32]>) {
    if let Some(bytes) = secret.as_mut() {
        zeroize_bytes(bytes);
    }
}

/// True when an evidence attestation or master secret is weak: all zero or one repeated byte.
/// Shared by [`ServiceCustody::establish`] and [`crate::EvidenceKeyRegistry`] so startup custody
/// and ledger key-registry checks enforce the exact same rule (R5 C19).
pub(crate) fn is_weak_evidence_secret(secret: &[u8; 32]) -> bool {
    secret.iter().all(|byte| *byte == secret[0])
}

/// The independent secrets the service needs, supplied by the operator at startup.
///
/// They must differ from one another. Reusing one secret across two domains would let a
/// signature minted for one purpose verify for another, which is the exact confusion the
/// domain-separated signing in the wave-one crates exists to prevent — so this type refuses it
/// rather than trusting the operator to notice.
pub struct CustodyMaterial {
    pub history_cursor_secret: [u8; 32],
    pub state_binding: [u8; 32],
    /// Custody for the served contextual-evidence derivation boundary: the ledger
    /// attestation secret plus each tenant's continuity-governor signing seed.
    /// `EvidenceCustodyMaterial::default()` means the derivation routes are not
    /// configured and must refuse rather than fake an authority.
    pub evidence: EvidenceCustodyMaterial,
    /// The authority-row integrity secret (design `docs/plans/2026-11-10-authority-rows-design.md`
    /// section 4 as amended by section 12, F7). `ratahq-api init` generates it. A persisted
    /// service requires it: with `None`, start-up refuses (`integrity-secret`) because the
    /// authority rows can be neither written nor verified. The type stays an `Option` so the
    /// custody bundle can be read and that refusal named.
    pub authority_integrity: Option<[u8; 32]>,
    /// The client secrets sign-in providers issued to RataHQ, one per provider route.
    pub provider_client_secrets: Vec<ProviderClientSecret>,
}

/// Longest accepted provider client secret.
const MAX_PROVIDER_CLIENT_SECRET_BYTES: usize = 1024;

/// The client secret one sign-in provider issued for one provider route.
///
/// The operator names the client and the token endpoint it belongs to, and the service sends
/// it nowhere else: a route registered under the same name with another client or endpoint does
/// not receive it. Its `Debug` carries no secret, and it is not serializable.
#[derive(Clone, Eq, PartialEq)]
pub struct ProviderClientSecret {
    pub application: String,
    pub route: String,
    pub client_id: String,
    pub token_endpoint: String,
    secret: Vec<u8>,
}

impl ProviderClientSecret {
    /// Refuses an empty, oversized or non-printable secret, never echoing it.
    pub fn new(
        application: String,
        route: String,
        client_id: String,
        token_endpoint: String,
        secret: String,
    ) -> Result<Self, ServiceError> {
        let held = Self {
            application,
            route,
            client_id,
            token_endpoint,
            secret: secret.into_bytes(),
        };
        if held.secret.is_empty()
            || held.secret.len() > MAX_PROVIDER_CLIENT_SECRET_BYTES
            || !held.secret.iter().all(u8::is_ascii_graphic)
        {
            return Err(ServiceError::CustodyRefused {
                detail: "a provider client secret must be 1 to 1024 visible ASCII bytes".to_owned(),
            });
        }
        Ok(held)
    }

    /// The secret, for the one request that authenticates to the token endpoint.
    pub fn expose(&self) -> &[u8] {
        &self.secret
    }
}

impl Drop for ProviderClientSecret {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.secret);
    }
}

impl std::fmt::Debug for ProviderClientSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProviderClientSecret")
            .field("application", &self.application)
            .field("route", &self.route)
            .field("secret", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl Drop for CustodyMaterial {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.history_cursor_secret);
        zeroize_bytes(&mut self.state_binding);
        zeroize_option_key(&mut self.authority_integrity);
    }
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

impl Drop for GovernorSeedMaterial {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.seed);
    }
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
/// verifies its continuity artifacts. A tenant without an explicit entry takes both from
/// `master_secret`: HKDF-SHA-256 with the salt `ratahq:evidence-custody-hkdf-salt:v1` and the
/// `info` `ratahq:evidence-attestation-secret:v1` or `ratahq:evidence-continuity-governor-seed:v1`,
/// a zero byte, and the tenant id. An explicit entry always wins for signing/writing, while
/// [`crate::EvidenceKeyRegistry`] retains both active and master-derived (and any registered
/// historical) verifying keys so adding an explicit entry or rotating a master never bricks
/// historical evidence rows. An empty value disables the boundary: routes that need it then
/// refuse as unconfigured instead of minting authority.
#[derive(Clone, Default)]
pub struct EvidenceCustodyMaterial {
    /// Service-held metadata attestation secret, 32 bytes, used for every tenant when set.
    pub attestation_secret: Option<[u8; 32]>,
    /// Per-tenant continuity-governor signing seeds.
    pub governor_signing_seeds: Vec<GovernorSeedMaterial>,
    /// Master secret for the tenants without an explicit entry: never a key itself, only the
    /// input of one domain-separated derivation per purpose and tenant. `None` means such a
    /// tenant has no evidence custody and its routes refuse as unconfigured.
    pub master_secret: Option<[u8; 32]>,
}

impl Drop for EvidenceCustodyMaterial {
    fn drop(&mut self) {
        zeroize_option_key(&mut self.attestation_secret);
        zeroize_option_key(&mut self.master_secret);
    }
}

impl EvidenceCustodyMaterial {
    /// The continuity-governor signing seed of `tenant_id`: its explicit entry, else the one
    /// derived from the master secret, else none.
    pub fn governor_seed(&self, tenant_id: &TenantId) -> Option<[u8; 32]> {
        self.governor_signing_seeds
            .iter()
            .find(|material| material.tenant_id == *tenant_id)
            .map(|material| material.seed)
            .or_else(|| {
                self.master_secret.map(|master| {
                    derive_tenant_evidence_key(&master, EvidenceKeyPurpose::GovernorSeed, tenant_id)
                })
            })
    }

    /// The key registry an offline process opens ledgers with, built exactly like the served
    /// one: the explicit attestation secret, the master for derived keys, and every explicit
    /// governor. Trusted signers come from the catalog and are added by the caller.
    pub fn key_registry(
        &self,
    ) -> Result<crate::EvidenceKeyRegistry, crate::EvidencePersistenceError> {
        let mut keys = crate::EvidenceKeyRegistry::new();
        if let Some(secret) = self.attestation_secret {
            keys.establish_attestation_secret(secret)?;
        }
        if let Some(master) = self.master_secret {
            keys.establish_derivation_master(master)?;
        }
        for governor in &self.governor_signing_seeds {
            keys.establish_continuity_governor(
                governor.tenant_id.clone(),
                SigningKey::from_bytes(&governor.seed)
                    .verifying_key()
                    .to_bytes(),
            )?;
        }
        Ok(keys)
    }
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
            .field("master_secret", &self.master_secret.map(|_| "<redacted>"))
            .finish()
    }
}

impl std::fmt::Debug for CustodyMaterial {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CustodyMaterial")
            .finish_non_exhaustive()
    }
}

/// The service's held signing keys.
pub struct ServiceCustody {
    state_binding: StateBindingSigner,
    /// A deployment-stable MAC key derived from the custody-held history-cursor secret for
    /// the consumer history cursor domain. It is never serialized or returned directly by
    /// custody; the owning service exposes only the narrow API seam that needs to verify
    /// its cursors.
    history_cursor_key: [u8; 32],
    /// Keys the HMAC-SHA-256 lookup verifier of subject-session cookie handles (and their
    /// per-session CSRF tokens). HKDF-SHA-256 from the history-cursor custody secret with a
    /// distinct `info`, versioned by [`SUBJECT_SESSION_KEY_VERSION`]; never serialized or
    /// returned.
    subject_session_key: [u8; 32],
    /// The explicit metadata attestation secret for the served derivation boundary's evidence
    /// ledger. `None` when none is configured (tenants then derive theirs from the master).
    evidence_attestation: Option<[u8; 32]>,
    /// Per-tenant continuity-governor signing keys for the served derivation boundary,
    /// derived at startup from the operator's seeds. `Arc` so a detached ledger fetch can
    /// hold the key without extending a custody borrow past the service lock.
    evidence_governors: BTreeMap<TenantId, Arc<SigningKey>>,
    /// Held, not expanded at startup: tenants are onboarded while the service runs, and each
    /// derives its keys on first use.
    evidence_master: Option<[u8; 32]>,
    /// Historical attestation secrets retained for verifying legacy evidence rows after rotation.
    historical_evidence_attestations: Vec<[u8; 32]>,
    /// Historical evidence masters retained for verifying legacy derived evidence rows/rosters.
    historical_evidence_masters: Vec<[u8; 32]>,
    /// Historical per-tenant governor verifying keys retained for verifying legacy rosters/seals.
    historical_evidence_governors: BTreeMap<TenantId, Vec<[u8; 32]>>,
    /// `None` when the custody bundle carries no `authority_integrity` secret: a persisted
    /// service then refuses to start (`integrity-secret`), because the authority rows can be
    /// neither written nor verified without it.
    authority_integrity: Option<crate::authority_integrity::AuthorityIntegrityKeys>,
    provider_client_secrets: Vec<ProviderClientSecret>,
}

impl Drop for ServiceCustody {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.history_cursor_key);
        zeroize_bytes(&mut self.subject_session_key);
        zeroize_option_key(&mut self.evidence_attestation);
        zeroize_option_key(&mut self.evidence_master);
        for secret in &mut self.historical_evidence_attestations {
            zeroize_bytes(secret);
        }
        for master in &mut self.historical_evidence_masters {
            zeroize_bytes(master);
        }
    }
}

/// A capability for authenticating opaque consumer-history cursor material.
///
/// The key never leaves this type, is never serialized, and has no `Clone` implementation. The
/// HTTP adapter receives this narrow MAC operation rather than an accessor for custody bytes.
pub struct ConsumerHistoryCursorMac {
    key: [u8; 32],
}

impl Drop for ConsumerHistoryCursorMac {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.key);
    }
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
    let out: [u8; 32] = outer.finalize().into();
    zeroize_bytes(&mut key_block);
    zeroize_bytes(&mut ipad);
    zeroize_bytes(&mut opad);
    out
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
    /// Build custody from operator-supplied material.
    ///
    /// Refuses an all-zero secret, weak single-repeated-byte evidence secrets (R5 C19), and any
    /// secret reused across two domains. Both are operator mistakes that silently weaken every
    /// signature the service later makes, so they are refused at startup rather than diagnosed
    /// after a compromise.
    pub fn establish(material: CustodyMaterial) -> Result<Self, ServiceError> {
        let state_binding = StateBindingSigner::from_custody_secret(material.state_binding);
        Self::establish_with_state_binding(material, state_binding)
    }

    /// Build custody with an explicit [`CustodySigner`] for state bindings (e.g. a KMS/HSM
    /// adapter), while keeping the same domain-separation and strength checks on all other
    /// secrets.
    pub fn establish_with_state_binding_signer(
        material: CustodyMaterial,
        signer: Arc<dyn CustodySigner>,
    ) -> Result<Self, ServiceError> {
        Self::establish_with_state_binding(material, StateBindingSigner::from_signer(signer))
    }

    fn establish_with_state_binding(
        material: CustodyMaterial,
        state_binding: StateBindingSigner,
    ) -> Result<Self, ServiceError> {
        let mut secrets: Vec<(&'static str, [u8; 32])> = vec![
            ("history-cursor-secret", material.history_cursor_secret),
            ("state-binding", material.state_binding),
        ];
        if let Some(attestation) = material.evidence.attestation_secret {
            secrets.push(("evidence-attestation", attestation));
        }
        if let Some(master) = material.evidence.master_secret {
            secrets.push(("evidence-master", master));
        }
        secrets.extend(
            material
                .evidence
                .governor_signing_seeds
                .iter()
                .map(|seed| ("evidence-continuity-governor", seed.seed)),
        );
        if let Some(authority_integrity) = material.authority_integrity {
            secrets.push(("authority-integrity", authority_integrity));
        }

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

        for (domain, secret) in &secrets {
            if matches!(*domain, "evidence-attestation" | "evidence-master")
                && is_weak_evidence_secret(secret)
            {
                return Err(ServiceError::CustodyRefused {
                    detail: format!(
                        "the {domain} secret is weak (single repeated byte); \
                         evidence attestation and master secrets require full entropy"
                    ),
                });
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

        let mut secret_routes = std::collections::BTreeSet::new();
        for held in &material.provider_client_secrets {
            if !secret_routes.insert((&held.application, &held.route)) {
                return Err(ServiceError::CustodyRefused {
                    detail: format!(
                        "provider route {} of application {} holds two client secrets",
                        held.route, held.application
                    ),
                });
            }
        }

        let history_cursor_key = derive_history_cursor_key(material.history_cursor_secret);
        let subject_session_key = derive_subject_session_key(material.history_cursor_secret);
        let authority_integrity = material
            .authority_integrity
            .as_ref()
            .map(crate::authority_integrity::AuthorityIntegrityKeys::from_secret);

        Ok(Self {
            state_binding,
            history_cursor_key,
            subject_session_key,
            evidence_attestation: material.evidence.attestation_secret,
            evidence_governors,
            evidence_master: material.evidence.master_secret,
            historical_evidence_attestations: Vec::new(),
            historical_evidence_masters: Vec::new(),
            historical_evidence_governors: BTreeMap::new(),
            authority_integrity,
            provider_client_secrets: material.provider_client_secrets.clone(),
        })
    }

    /// The client secret held for exactly this route, client and token endpoint.
    pub(crate) fn provider_client_secret(
        &self,
        route: &ratahq_identity::ProviderRoute,
    ) -> Option<&ProviderClientSecret> {
        self.provider_client_secrets.iter().find(|held| {
            held.application == route.application().as_str()
                && held.route == route.route().as_str()
                && held.client_id == route.client_id()
                && held.token_endpoint == route.token_endpoint()
        })
    }

    /// Register a retired evidence attestation secret so historical evidence rows MACed under it
    /// continue to verify after rotation.
    pub fn register_historical_evidence_attestation(
        &mut self,
        secret: [u8; 32],
    ) -> Result<(), ServiceError> {
        if is_weak_evidence_secret(&secret) {
            return Err(ServiceError::CustodyRefused {
                detail: "historical evidence-attestation secret is weak".to_owned(),
            });
        }
        if !self.historical_evidence_attestations.contains(&secret) {
            self.historical_evidence_attestations.push(secret);
        }
        Ok(())
    }

    /// Register a retired evidence master secret so historical tenant rows and governor signatures
    /// derived from it continue to verify after master rotation or explicit tenant overrides.
    pub fn register_historical_evidence_master(
        &mut self,
        master: [u8; 32],
    ) -> Result<(), ServiceError> {
        if is_weak_evidence_secret(&master) {
            return Err(ServiceError::CustodyRefused {
                detail: "historical evidence-master secret is weak".to_owned(),
            });
        }
        if !self.historical_evidence_masters.contains(&master) {
            self.historical_evidence_masters.push(master);
        }
        Ok(())
    }

    /// Register a retired per-tenant continuity-governor verifying key so historical rosters,
    /// manifests, and trust releases signed under it continue to verify after key rotation.
    pub fn register_historical_evidence_governor(
        &mut self,
        tenant_id: TenantId,
        verifying_key: [u8; 32],
    ) -> Result<(), ServiceError> {
        if verifying_key.iter().all(|byte| *byte == 0)
            || ed25519_dalek::VerifyingKey::from_bytes(&verifying_key).is_err()
        {
            return Err(ServiceError::CustodyRefused {
                detail: "historical evidence governor verifying key is not a canonical ed25519 key"
                    .to_owned(),
            });
        }
        let ring = self
            .historical_evidence_governors
            .entry(tenant_id)
            .or_default();
        if !ring.contains(&verifying_key) {
            ring.push(verifying_key);
        }
        Ok(())
    }

    /// All verifying keys valid for `tenant_id`'s continuity governor: active explicit key,
    /// active master-derived key (if configured), and all historical keys from both rings.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn evidence_governor_verifying_keys(&self, tenant_id: &TenantId) -> Vec<[u8; 32]> {
        let mut keys = Vec::new();
        if let Some(explicit) = self.evidence_governors.get(tenant_id) {
            keys.push(explicit.verifying_key().to_bytes());
        }
        if let Some(master) = self.evidence_master {
            let derived = SigningKey::from_bytes(&derive_tenant_evidence_key(
                &master,
                EvidenceKeyPurpose::GovernorSeed,
                tenant_id,
            ))
            .verifying_key()
            .to_bytes();
            if !keys.contains(&derived) {
                keys.push(derived);
            }
        }
        if let Some(historical) = self.historical_evidence_governors.get(tenant_id) {
            for key in historical {
                if !keys.contains(key) {
                    keys.push(*key);
                }
            }
        }
        for master in &self.historical_evidence_masters {
            let derived = SigningKey::from_bytes(&derive_tenant_evidence_key(
                master,
                EvidenceKeyPurpose::GovernorSeed,
                tenant_id,
            ))
            .verifying_key()
            .to_bytes();
            if !keys.contains(&derived) {
                keys.push(derived);
            }
        }
        keys
    }

    pub(crate) fn authority_integrity(
        &self,
    ) -> Option<&crate::authority_integrity::AuthorityIntegrityKeys> {
        self.authority_integrity.as_ref()
    }

    pub(crate) fn state_binding_signer(&self) -> &StateBindingSigner {
        &self.state_binding
    }

    /// The state binding verification key, for verifying the authority head on start-up.
    pub(crate) fn state_binding_verifying_key(
        &self,
    ) -> Result<StateBindingVerifyingKey, ServiceError> {
        StateBindingVerifyingKey::from_configured_hex(&self.state_binding.verification_key_hex())
    }

    /// The MAC key for consumer history cursors. This key is derived from operator-supplied
    /// custody material, so every replica configured with the same custody can verify a cursor
    /// emitted by another replica. Rotation of that custody material intentionally invalidates
    /// outstanding cursors, just like rotation of the other service-held secrets.
    /// The stored lookup verifier of one raw subject-session handle.
    pub(crate) fn subject_session_verifier(&self, raw_handle: &[u8]) -> String {
        hex::encode(hmac_sha256(
            &self.subject_session_key,
            &[SUBJECT_SESSION_VERIFIER_LABEL, raw_handle].concat(),
        ))
    }

    /// The CSRF token bound to one raw subject-session handle. Recomputed, never stored.
    pub(crate) fn subject_session_csrf(&self, raw_handle: &[u8]) -> [u8; 32] {
        hmac_sha256(
            &self.subject_session_key,
            &[SUBJECT_SESSION_CSRF_LABEL, raw_handle].concat(),
        )
    }

    /// The opaque, per-session reference to one binding shown to its person: never the
    /// `BindingId`, and different in every session (plan §7). Recomputed, never stored.
    pub(crate) fn subject_binding_ref(&self, raw_handle: &[u8], binding_id: &str) -> [u8; 32] {
        hmac_sha256(
            &self.subject_session_key,
            &[
                SUBJECT_BINDING_REF_LABEL,
                raw_handle,
                b":",
                binding_id.as_bytes(),
            ]
            .concat(),
        )
    }

    pub(crate) fn history_cursor_mac(&self) -> ConsumerHistoryCursorMac {
        ConsumerHistoryCursorMac::from_key(self.history_cursor_key)
    }

    /// The evidence-ledger metadata attestation secret, when the served derivation
    /// boundary is configured. Held (not returned as a signer) because the ledger uses it
    /// directly for MAC verification rather than through a domain signer type.
    pub(crate) fn evidence_attestation(&self) -> Option<[u8; 32]> {
        self.evidence_attestation
    }

    /// The continuity-governor signing key for `tenant_id`: its explicit seed, else the one
    /// derived from the evidence master, else none. The `Arc` lets a detached ledger fetch
    /// hold the key after the service lock is released.
    pub(crate) fn evidence_governor(&self, tenant_id: &TenantId) -> Option<Arc<SigningKey>> {
        self.evidence_governors.get(tenant_id).cloned().or_else(|| {
            self.evidence_master.map(|master| {
                Arc::new(SigningKey::from_bytes(&derive_tenant_evidence_key(
                    &master,
                    EvidenceKeyPurpose::GovernorSeed,
                    tenant_id,
                )))
            })
        })
    }

    /// The evidence master secret, when configured, for the ledger key registry.
    pub(crate) fn evidence_master(&self) -> Option<[u8; 32]> {
        self.evidence_master
    }

    /// Every explicitly configured evidence governor, for building the ledger key registry.
    pub(crate) fn evidence_governors(&self) -> &BTreeMap<TenantId, Arc<SigningKey>> {
        &self.evidence_governors
    }

    /// Historical evidence attestation secrets for populating the ledger key registry.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn historical_evidence_attestations(&self) -> &[[u8; 32]] {
        &self.historical_evidence_attestations
    }

    /// Historical evidence master secrets for populating the ledger key registry.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn historical_evidence_masters(&self) -> &[[u8; 32]] {
        &self.historical_evidence_masters
    }

    /// Historical per-tenant evidence governor verifying keys for populating the ledger key registry.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn historical_evidence_governors(&self) -> &BTreeMap<TenantId, Vec<[u8; 32]>> {
        &self.historical_evidence_governors
    }

    /// The public verification keys, for an operator to record out of band.
    ///
    /// Public halves only. There is no accessor for any secret, and none may be added: a
    /// caller that can read a signing key can mint every artifact the service seals.
    pub fn published_verification_keys(&self) -> PublishedVerificationKeys {
        PublishedVerificationKeys {
            state_binding_hex: self.state_binding.verification_key_hex(),
        }
    }
}

pub(crate) const HISTORY_CURSOR_MAC_DOMAIN: &[u8] = b"ratahq:consumer-history-cursor-mac:v1";
pub(crate) const SUBJECT_SESSION_VERIFIER_LABEL: &[u8] = b"ratahq:subject-session-verifier:v1:";
pub(crate) const SUBJECT_SESSION_CSRF_LABEL: &[u8] = b"ratahq:subject-session-csrf:v1:";
pub(crate) const SUBJECT_BINDING_REF_LABEL: &[u8] = b"ratahq:subject-binding-ref:v1:";

#[cfg(test)]
mod subject_session_key_tests {
    use super::*;

    /// RFC 5869 Appendix A.1 test vector (L = 32), proving the HKDF construction.
    #[test]
    fn hkdf_matches_rfc5869_case_one() {
        let ikm = [0x0b_u8; 22];
        let salt: Vec<u8> = (0x00_u8..=0x0c).collect();
        let info: Vec<u8> = (0xf0_u8..=0xf9).collect();
        let prk = hmac_sha256(&salt, &ikm);
        let okm = hmac_sha256(&prk, &[info.as_slice(), &[1_u8]].concat());
        assert_eq!(
            hex::encode(okm),
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf"
        );
    }

    #[test]
    fn the_session_key_differs_from_the_cursor_key_of_the_same_secret() {
        let secret = [7_u8; 32];
        assert_ne!(
            derive_subject_session_key(secret),
            derive_history_cursor_key(secret)
        );
        assert_ne!(
            derive_subject_session_key(secret),
            derive_subject_session_key([8_u8; 32])
        );
    }
}

/// Version of the subject-session verifier key, stored with every session row.
pub const SUBJECT_SESSION_KEY_VERSION: u16 = 1;
pub(crate) const SUBJECT_SESSION_HKDF_SALT: &[u8] = b"ratahq:custody-hkdf-salt:v1";
pub(crate) const SUBJECT_SESSION_HKDF_INFO: &[u8] = b"ratahq:subject-session-key:v1";

/// RFC 5869 HKDF-SHA-256 with one output block: extract under a fixed domain salt, expand
/// under a purpose-distinct `info`. The input is the history-cursor custody secret; the
/// distinct `info` makes the session key independent of the cursor key derived from it.
///
/// Rotation impact: rotating `history_cursor_secret` changes this key, so every live subject
/// session stops verifying (everyone signs in again) and every outstanding history cursor
/// stops verifying. [`SUBJECT_SESSION_KEY_VERSION`] is stored per session; a dual-key window
/// is not implemented.
fn derive_subject_session_key(history_cursor_secret: [u8; 32]) -> [u8; 32] {
    hkdf_sha256(
        SUBJECT_SESSION_HKDF_SALT,
        &history_cursor_secret,
        SUBJECT_SESSION_HKDF_INFO,
    )
}

/// RFC 5869 HKDF-SHA-256 with one output block (L = 32): `PRK = HMAC(salt, ikm)`, then
/// `OKM = HMAC(PRK, info || 0x01)`.
pub(crate) fn hkdf_sha256(salt: &[u8], ikm: &[u8], info: &[u8]) -> [u8; 32] {
    let mut pseudorandom = hmac_sha256(salt, ikm);
    let okm = hmac_sha256(&pseudorandom, &[info, &[1_u8]].concat());
    zeroize_bytes(&mut pseudorandom);
    okm
}

/// What one key derived from the evidence master is for. Each purpose has its own `info`
/// label, so no derived key can serve another purpose or another tenant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EvidenceKeyPurpose {
    /// The secret that MACs one tenant's stored evidence entries.
    Attestation,
    /// The ed25519 seed of one tenant's continuity governor.
    GovernorSeed,
}

pub(crate) const EVIDENCE_HKDF_SALT: &[u8] = b"ratahq:evidence-custody-hkdf-salt:v1";
pub(crate) const EVIDENCE_ATTESTATION_INFO: &[u8] = b"ratahq:evidence-attestation-secret:v1";
pub(crate) const EVIDENCE_GOVERNOR_SEED_INFO: &[u8] =
    b"ratahq:evidence-continuity-governor-seed:v1";

/// One tenant's evidence key for `purpose`: HKDF-SHA-256 over the master secret with the salt
/// `ratahq:evidence-custody-hkdf-salt:v1` and `info` = the purpose label, one zero byte, the
/// tenant id's bytes. The labels contain no zero byte, so the first zero byte ends the label
/// and distinct (purpose, tenant) pairs give distinct `info`. Deterministic: every replica and
/// every restart with the same master derives the same keys.
pub(crate) fn derive_tenant_evidence_key(
    master: &[u8; 32],
    purpose: EvidenceKeyPurpose,
    tenant_id: &TenantId,
) -> [u8; 32] {
    let label = match purpose {
        EvidenceKeyPurpose::Attestation => EVIDENCE_ATTESTATION_INFO,
        EvidenceKeyPurpose::GovernorSeed => EVIDENCE_GOVERNOR_SEED_INFO,
    };
    let info = [label, &[0_u8], tenant_id.as_str().as_bytes()].concat();
    hkdf_sha256(EVIDENCE_HKDF_SALT, master, &info)
}

fn derive_history_cursor_key(history_cursor_secret: [u8; 32]) -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(HISTORY_CURSOR_MAC_DOMAIN);
    digest.update(history_cursor_secret);
    digest.finalize().into()
}

impl std::fmt::Debug for ServiceCustody {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ServiceCustody")
            .finish_non_exhaustive()
    }
}

/// The public verification halves of the service's keys. The state-binding key signs the
/// authority head; the identity-snapshot and registry-snapshot keys retired with the sealed
/// composite (R8 phase 6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublishedVerificationKeys {
    pub state_binding_hex: String,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    pub(crate) fn material() -> CustodyMaterial {
        CustodyMaterial {
            history_cursor_secret: [4u8; 32],
            state_binding: [5u8; 32],
            evidence: EvidenceCustodyMaterial::default(),
            authority_integrity: Some([0xa1; 32]),
            provider_client_secrets: Vec::new(),
        }
    }

    #[test]
    fn a_provider_client_secret_is_bounded_unique_per_route_and_never_shown() {
        let held = |route: &str, secret: &str| {
            ProviderClientSecret::new(
                "app-one".to_owned(),
                route.to_owned(),
                "client".to_owned(),
                "https://idp.example/token".to_owned(),
                secret.to_owned(),
            )
        };
        let secret = "s3cret-value";
        for refused in ["", "with space", "line\nbreak", &"x".repeat(1025)] {
            let error = held("primary", refused).unwrap_err().to_string();
            assert!(refused.is_empty() || !error.contains(refused), "{error}");
        }
        let entry = held("primary", secret).unwrap();
        assert!(!format!("{entry:?}").contains(secret));

        let mut two = material();
        two.provider_client_secrets = vec![entry.clone(), held("other", secret).unwrap()];
        assert!(ServiceCustody::establish(two).is_ok());
        let mut twice = material();
        twice.provider_client_secrets = vec![entry, held("primary", "another").unwrap()];
        let error = ServiceCustody::establish(twice).err().unwrap().to_string();
        assert!(error.contains("two client secrets"), "{error}");
        assert!(
            !error.contains(secret) && !error.contains("another"),
            "{error}"
        );
    }

    #[test]
    fn distinct_secrets_establish_custody() {
        let custody = ServiceCustody::establish(material()).unwrap();
        let published = custody.published_verification_keys();
        let hex = &published.state_binding_hex;
        assert_eq!(hex.len(), 64, "{hex}");
        assert!(
            hex.bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
            "{hex}"
        );
        assert!(custody.authority_integrity().is_some());
    }

    /// The five authority-integrity sub-keys are derived from one secret under distinct
    /// labels, so each differs from every other, from the secret itself and from the published
    /// state-binding key: a shared label would let a row MAC stand in for a head tag.
    #[test]
    fn every_derived_authority_integrity_key_differs_from_every_other() {
        // Keys are compared by their HMAC over one fixed message: equal keys tag it alike.
        const PROBE: &[u8] = b"ratahq:custody-test:distinct-authority-integrity-keys";
        let material = material();
        let secret = material.authority_integrity.unwrap();
        let custody = ServiceCustody::establish(material).unwrap();
        let state_binding =
            hex::decode(custody.published_verification_keys().state_binding_hex).unwrap();
        // The five sub-keys production derives through custody, not a re-derivation here.
        let mut tags: Vec<[u8; 32]> = custody
            .authority_integrity()
            .unwrap()
            .sub_key_tags_for_test(PROBE)
            .to_vec();
        assert_eq!(tags.len(), 5);
        tags.push(hmac_sha256(&secret, PROBE));
        tags.push(hmac_sha256(&state_binding, PROBE));
        for (index, tag) in tags.iter().enumerate() {
            for other in tags.iter().skip(index + 1) {
                assert_ne!(tag, other, "two custody keys coincide");
            }
        }
    }

    #[test]
    fn a_secret_reused_across_two_domains_refuses() {
        let mut reused = material();
        reused.state_binding = reused.history_cursor_secret;
        let error = ServiceCustody::establish(reused).unwrap_err();
        assert!(
            matches!(error, ServiceError::CustodyRefused { ref detail } if detail.contains("identical")),
            "{error:?}"
        );
    }

    #[test]
    fn every_all_zero_secret_refuses_by_name() {
        for domain in ["history-cursor", "state-binding", "authority-integrity"] {
            let mut zeroed = material();
            match domain {
                "history-cursor" => zeroed.history_cursor_secret = [0u8; 32],
                "state-binding" => zeroed.state_binding = [0u8; 32],
                _ => zeroed.authority_integrity = Some([0u8; 32]),
            }
            let error = ServiceCustody::establish(zeroed).unwrap_err();
            assert!(
                matches!(error, ServiceError::CustodyRefused { ref detail } if detail.contains("all zero")),
                "{domain}: {error:?}"
            );
        }
    }

    /// RFC 5869 Appendix A.1, A.2 (80-byte inputs) and A.3 (empty salt and info), first 32
    /// bytes of the OKM.
    #[test]
    fn hkdf_sha256_matches_rfc5869_vectors() {
        let salt: Vec<u8> = (0x00_u8..=0x0c).collect();
        let info: Vec<u8> = (0xf0_u8..=0xf9).collect();
        assert_eq!(
            hex::encode(hkdf_sha256(&salt, &[0x0b_u8; 22], &info)),
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf"
        );
        let long_ikm: Vec<u8> = (0x00_u8..=0x4f).collect();
        let long_salt: Vec<u8> = (0x60_u8..=0xaf).collect();
        let long_info: Vec<u8> = (0xb0_u8..=0xff).collect();
        assert_eq!(
            hex::encode(hkdf_sha256(&long_salt, &long_ikm, &long_info)),
            "b11e398dc80327a1c8e7f78c596a49344f012eda2d4efad8a050cc4c19afa97c"
        );
        assert_eq!(
            hex::encode(hkdf_sha256(&[], &[0x0b_u8; 22], &[])),
            "8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d"
        );
    }

    fn master() -> [u8; 32] {
        core::array::from_fn(|index| (index as u8).wrapping_mul(13).wrapping_add(41))
    }

    fn tenant(id: &str) -> TenantId {
        TenantId::new(id).unwrap()
    }

    /// Golden values computed outside Rust (Python `hmac`): a change of label, salt or layout
    /// would change every derived key, and so lock every tenant out of its ledger.
    #[test]
    fn derived_evidence_keys_are_pinned_and_distinct_per_tenant_and_purpose() {
        let derive =
            |purpose, id| hex::encode(derive_tenant_evidence_key(&master(), purpose, &tenant(id)));
        let keys = [
            (
                derive(EvidenceKeyPurpose::Attestation, "tenant-management"),
                "c9ce841b7aab2381965b69f6491ca239559cfeee2b0b21ee962a829bde434ffc",
            ),
            (
                derive(EvidenceKeyPurpose::Attestation, "tenant-other"),
                "897e0cb53dcff6fcc906621cdb0a5d2abe6cdc0a9a172f06f9ebdf1d897cd9bf",
            ),
            (
                derive(EvidenceKeyPurpose::GovernorSeed, "tenant-management"),
                "70bf8cf295c770fdce970d066ef1dd1a04d68bccd16a2af3ef4c76007130c2eb",
            ),
            (
                derive(EvidenceKeyPurpose::GovernorSeed, "tenant-other"),
                "97e634299c3be79af28cce41799e0c04facd3d5671551b93937bdf32d17c0c44",
            ),
        ];
        for (derived, golden) in &keys {
            assert_eq!(derived, golden);
        }
        let distinct: std::collections::BTreeSet<&String> =
            keys.iter().map(|(derived, _)| derived).collect();
        assert_eq!(distinct.len(), keys.len());
        assert_ne!(
            derive_tenant_evidence_key(&master(), EvidenceKeyPurpose::Attestation, &tenant("t")),
            derive_tenant_evidence_key(&[9; 32], EvidenceKeyPurpose::Attestation, &tenant("t")),
            "another master derives other keys"
        );
    }

    fn with_master(explicit: Option<[u8; 32]>) -> CustodyMaterial {
        let mut material = material();
        material.evidence.master_secret = Some(master());
        if let Some(seed) = explicit {
            material.evidence.governor_signing_seeds = vec![GovernorSeedMaterial {
                tenant_id: tenant("tenant-explicit"),
                seed,
            }];
        }
        material
    }

    #[test]
    fn a_tenant_without_an_explicit_seed_takes_the_derived_governor_and_an_explicit_one_wins() {
        let explicit = [33_u8; 32];
        let material = with_master(Some(explicit));
        assert_eq!(
            material.evidence.governor_seed(&tenant("tenant-explicit")),
            Some(explicit)
        );
        assert_eq!(
            material.evidence.governor_seed(&tenant("tenant-derived")),
            Some(derive_tenant_evidence_key(
                &master(),
                EvidenceKeyPurpose::GovernorSeed,
                &tenant("tenant-derived")
            ))
        );
        let custody = ServiceCustody::establish(material).unwrap();
        assert_eq!(
            custody
                .evidence_governor(&tenant("tenant-explicit"))
                .unwrap()
                .to_bytes(),
            explicit
        );
        let derived = custody
            .evidence_governor(&tenant("tenant-derived"))
            .unwrap();
        assert_eq!(
            derived.to_bytes(),
            derive_tenant_evidence_key(
                &master(),
                EvidenceKeyPurpose::GovernorSeed,
                &tenant("tenant-derived")
            )
        );
        let restarted = ServiceCustody::establish(with_master(Some(explicit))).unwrap();
        assert_eq!(
            restarted
                .evidence_governor(&tenant("tenant-derived"))
                .unwrap()
                .verifying_key(),
            derived.verifying_key(),
            "the same master derives the same governor after a restart"
        );

        let without = ServiceCustody::establish(super::tests::material()).unwrap();
        assert!(
            without
                .evidence_governor(&tenant("tenant-derived"))
                .is_none()
        );
        assert!(
            EvidenceCustodyMaterial::default()
                .governor_seed(&tenant("tenant-derived"))
                .is_none()
        );
    }

    #[test]
    fn the_evidence_master_obeys_the_reuse_and_zero_rules() {
        let mut reused = with_master(None);
        reused.evidence.master_secret = Some(reused.state_binding);
        let error = ServiceCustody::establish(reused).unwrap_err();
        assert!(
            matches!(error, ServiceError::CustodyRefused { ref detail } if detail.contains("evidence-master") && detail.contains("identical")),
            "{error:?}"
        );
        let mut zero = with_master(None);
        zero.evidence.master_secret = Some([0; 32]);
        let error = ServiceCustody::establish(zero).unwrap_err();
        assert!(
            matches!(error, ServiceError::CustodyRefused { ref detail } if detail.contains("evidence-master") && detail.contains("all zero")),
            "{error:?}"
        );
    }

    #[test]
    fn the_key_registry_attests_with_the_explicit_secret_else_the_derived_one() {
        let mut derived_only = EvidenceCustodyMaterial::default();
        derived_only.master_secret = Some(master());
        assert!(
            derived_only
                .key_registry()
                .unwrap()
                .has_attestation_secret()
        );
        derived_only.master_secret = None;
        assert!(
            !derived_only
                .key_registry()
                .unwrap()
                .has_attestation_secret()
        );
    }

    #[test]
    fn debug_output_carries_no_secret_material() {
        let custody = ServiceCustody::establish(material()).unwrap();
        let rendered = format!("{custody:?}");
        assert!(!rendered.contains("a1a1a1a1a1"));
        let material_rendered = format!("{:?}", material());
        assert!(!material_rendered.contains("a1a1a1a1a1"));
        assert!(!material_rendered.contains('['));
        // Every configured secret, by its hex and its decimal byte rendering.
        for rendered in [&rendered, &material_rendered] {
            for secret in [
                "0404040404",
                "0505050505",
                "a1a1a1a1a1",
                "4, 4, 4",
                "5, 5, 5",
                "161, 161",
            ] {
                assert!(!rendered.contains(secret), "{rendered}");
            }
        }
    }

    #[test]
    fn zeroize_bytes_overwrites_secret_buffer_with_zeros() {
        let mut buf = [0xab_u8; 32];
        zeroize_bytes(&mut buf);
        assert_eq!(buf, [0_u8; 32]);
    }

    #[test]
    fn single_repeated_byte_evidence_secrets_refuse_at_custody_establish() {
        let mut weak_attest = material();
        weak_attest.evidence.attestation_secret = Some([0x77_u8; 32]);
        let err = ServiceCustody::establish(weak_attest).unwrap_err();
        assert!(
            matches!(err, ServiceError::CustodyRefused { ref detail } if detail.contains("evidence-attestation") && detail.contains("weak")),
            "{err:?}"
        );

        let mut weak_master = material();
        weak_master.evidence.master_secret = Some([0x88_u8; 32]);
        let err = ServiceCustody::establish(weak_master).unwrap_err();
        assert!(
            matches!(err, ServiceError::CustodyRefused { ref detail } if detail.contains("evidence-master") && detail.contains("weak")),
            "{err:?}"
        );
    }

    #[test]
    fn custom_custody_signer_drives_state_binding_signing_and_verification() {
        let signer = Arc::new(InMemoryEd25519Signer::from_seed([0x42_u8; 32]));
        let expected_hex = hex::encode(signer.verifying_key_bytes());
        let custody =
            ServiceCustody::establish_with_state_binding_signer(material(), signer).unwrap();
        assert_eq!(
            custody.published_verification_keys().state_binding_hex,
            expected_hex
        );
        let msg = b"custom-signer-probe";
        let sig = custody.state_binding_signer().sign_message(msg);
        let vk = custody.state_binding_verifying_key().unwrap();
        assert!(vk.verify_message(msg, &sig).is_ok());
    }

    #[test]
    fn historical_evidence_key_ring_preserves_derived_and_rotated_verifying_keys() {
        let explicit_seed = [33_u8; 32];
        let mut custody = ServiceCustody::establish(with_master(Some(explicit_seed))).unwrap();
        let t = tenant("tenant-explicit");
        // Both explicit and master-derived verifying keys are present so adding an explicit
        // tenant seed does not brick historical rows signed by the master-derived governor.
        let keys = custody.evidence_governor_verifying_keys(&t);
        assert_eq!(keys.len(), 2);
        let explicit_vk = SigningKey::from_bytes(&explicit_seed)
            .verifying_key()
            .to_bytes();
        let derived_vk = SigningKey::from_bytes(&derive_tenant_evidence_key(
            &master(),
            EvidenceKeyPurpose::GovernorSeed,
            &t,
        ))
        .verifying_key()
        .to_bytes();
        assert!(keys.contains(&explicit_vk));
        assert!(keys.contains(&derived_vk));

        let old_master: [u8; 32] =
            core::array::from_fn(|i| (i as u8).wrapping_mul(7).wrapping_add(3));
        let old_attest: [u8; 32] =
            core::array::from_fn(|i| (i as u8).wrapping_mul(5).wrapping_add(11));
        custody
            .register_historical_evidence_attestation(old_attest)
            .unwrap();
        custody
            .register_historical_evidence_master(old_master)
            .unwrap();
        let old_vk = SigningKey::from_bytes(&[99_u8; 32])
            .verifying_key()
            .to_bytes();
        custody
            .register_historical_evidence_governor(t.clone(), old_vk)
            .unwrap();
        assert_eq!(custody.historical_evidence_attestations(), &[old_attest]);
        assert_eq!(custody.historical_evidence_masters(), &[old_master]);
        assert_eq!(
            custody.historical_evidence_governors().get(&t),
            Some(&vec![old_vk])
        );
        let rotated_keys = custody.evidence_governor_verifying_keys(&t);
        assert_eq!(rotated_keys.len(), 4);
        assert!(rotated_keys.contains(&old_vk));
    }
}

#[cfg(test)]
mod authority_integrity_custody_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// RFC 4231 section 4, HMAC-SHA-256, test cases 1, 2, 3, 4, 6 and 7 (case 5 is a truncated
    /// output and does not apply).
    #[test]
    fn hmac_sha256_matches_rfc4231() {
        let long_key = [0xaa_u8; 131];
        let cases: [(&[u8], &[u8], &str); 6] = [
            (
                &[0x0b; 20],
                b"Hi There",
                "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
            ),
            (
                b"Jefe",
                b"what do ya want for nothing?",
                "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
            ),
            (
                &[0xaa; 20],
                &[0xdd; 50],
                "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe",
            ),
            (
                &[
                    0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
                    0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19,
                ],
                &[0xcd; 50],
                "82558a389a443c0ea4cc819899f2083a85f0faa3e578f8077a2e3ff46729665b",
            ),
            (
                &long_key,
                b"Test Using Larger Than Block-Size Key - Hash Key First",
                "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54",
            ),
            (
                &long_key,
                b"This is a test using a larger than block-size key and a larger than \
                  block-size data. The key needs to be hashed before being used by the HMAC \
                  algorithm.",
                "9b09ffa71b942fcb27635fbcd5b0e944bfdc63644f0713938a7f51535c3a35e2",
            ),
        ];
        for (index, (key, data, expected)) in cases.iter().enumerate() {
            assert_eq!(
                hex::encode(hmac_sha256(key, data)),
                *expected,
                "case {index}"
            );
        }
    }

    #[test]
    fn an_all_zero_authority_integrity_secret_refuses_by_name() {
        let mut zeroed = tests::material();
        zeroed.authority_integrity = Some([0u8; 32]);
        let error = ServiceCustody::establish(zeroed).unwrap_err();
        assert!(
            matches!(error, ServiceError::CustodyRefused { ref detail }
                if detail.contains("authority-integrity") && detail.contains("all zero")),
            "{error:?}"
        );
    }

    #[test]
    fn an_authority_integrity_secret_reused_from_another_domain_refuses() {
        let mut reused = tests::material();
        reused.authority_integrity = Some(reused.state_binding);
        let error = ServiceCustody::establish(reused).unwrap_err();
        assert!(
            matches!(error, ServiceError::CustodyRefused { ref detail }
                if detail.contains("authority-integrity") && detail.contains("identical")),
            "{error:?}"
        );
    }

    /// R8 phase 5: there is no process-local key any more. Custody without the secret holds no
    /// integrity keys at all, which a persisted start refuses as `integrity-secret`
    /// (`tests/authority_dual_write.rs`); configured keys stay redacted.
    #[test]
    fn an_absent_authority_integrity_secret_holds_no_keys_and_refuses() {
        let mut absent = tests::material();
        absent.authority_integrity = None;
        let first = ServiceCustody::establish(absent).unwrap();
        assert!(first.authority_integrity().is_none());
        assert!(matches!(
            crate::authority_rows::integrity_keys(&first),
            Err(ServiceError::AuthorityRowsRefused {
                check: "integrity-secret",
                ..
            })
        ));
        let configured = ServiceCustody::establish(tests::material()).unwrap();
        assert!(configured.authority_integrity().is_some());
        let rendered = format!("{:?}", configured.authority_integrity());
        assert!(rendered.contains("<redacted>"), "{rendered}");
    }
}
