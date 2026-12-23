//! Identity vocabulary: validated identifiers, external keys, and bounded authentication.
//!
//! Identifiers follow the engine's canonical rule exactly — nonempty, at most 128 bytes,
//! ASCII alphanumeric plus `-`, `_`, `.`, never starting or ending with a separator — so one
//! identifier vocabulary is in force across both crates. The canonical human is
//! [`ratahq_engine::SubjectId`]; this crate does not define a second subject type.
//!
//! # Tenant and application identifiers are consumed, not owned
//!
//! [`TenantId`] and [`ApplicationId`] are validated here because memberships must reference
//! them, but the Tenant/application registry exclusively owns `ApplicationId -> TenantId`.
//! This crate consumes that mapping through
//! [`crate::register::IdentityRegister::register_application`] and can neither invent nor
//! override it. The registry aggregate itself — application records, lifecycle, credentials,
//! quotas, genesis — is a later wave and is entirely absent here.
//!
//! # Authentication is not identity
//!
//! [`AuthenticatedPrincipal`] is the whole result of a login: bounded control of one
//! presented principal or account, scoped to one application. It has no accessor that yields
//! a [`ratahq_engine::SubjectId`], no accessor that yields a membership, and no way to
//! become either except by passing through the create-or-bind ceremony, which records the
//! branch it took. Authentication does not prove that the controller is a new human, does
//! not establish civil identity, does not admit evidence, and confers no authorization.
//! That sentence is enforced by the shape of this type, not only written down.
//!
//! # The whole mint chain is gated, not just its last link
//!
//! A capability is unforgeable only if every input to its mint is also unforgeable. Removing
//! `Deserialize` from a token while its source record stays publicly constructible closes
//! nothing, so the chain here is gated end to end:
//!
//! - [`AuthenticatedPrincipal`] has no public constructor at all. Its two mints are
//!   `pub(crate)` and are reachable only through
//!   the register's crate-private provider-login mint (a consumed verified ID token)
//!   and [`crate::register::IdentityRegister::authenticate_account_login`] (provisioning).
//! - [`ExternalPrincipalRef`] is minted only by `ProviderAdapter::principal`, which is
//!   `pub(crate)`, and a [`ProviderAdapter`] itself has no public constructor and no
//!   `Deserialize`. The only way to hold one is to read it back out of a register where a
//!   tenant administrator or the constitutional policy authority registered it from a
//!   [`ProviderAdapterConfig`]. A caller therefore chooses neither the namespace scope kind,
//!   the canonical issuer, the sector, nor the canonicalization version.
//! - The tenant a `tenant`-scoped namespace uses is resolved by the register from the
//!   registry-consumed `ApplicationId -> TenantId` fact, never supplied by the caller.
//!
//! ## The remaining trust assumption, stated plainly
//!
//! What is left at the true boundary is this: the register cannot tell whether the caller
//! that presents a [`ProviderSubject`] actually completed an honest cryptographic exchange
//! with the named provider. No signature, token, PKCE challenge, issuer-metadata fetch, or
//! nonce is verified anywhere in this crate. Registering the adapter fixes *which namespace*
//! a subject lands in and *who* decided that namespace; it does not, and cannot at this
//! layer, establish that the provider ever said anything. A caller that can reach the
//! register's authentication mints can still assert an arbitrary provider subject inside a
//! registered namespace. Closing that requires a verifying human-authentication protocol and
//! a receipt type only it can mint; no such protocol exists in this workspace, and this crate
//! claims nothing about it.

use std::fmt;

use ratahq_identifiers::{
    IdentifierValidation, validate_identifier as validate_canonical_identifier,
};
use serde::{Deserialize, Serialize};

use crate::{error::IdentityError, provider_route::SignInRoute};

pub const MAX_IDENTIFIER_BYTES: usize = ratahq_identifiers::MAX_IDENTIFIER_BYTES;

macro_rules! canonical_identifier {
    ($(#[$doc:meta])* $name:ident, $field:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, IdentityError> {
                let value = value.into();
                validate_identifier($field, &value)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

canonical_identifier!(
    /// The registry-owned administrative and isolation namespace. Consumed here, never
    /// authored here.
    TenantId,
    "tenant_id"
);
canonical_identifier!(
    /// One independently registered integration and authorization audience, belonging to
    /// exactly one immutable owning [`TenantId`].
    ApplicationId,
    "application_id"
);
canonical_identifier!(
    /// The internal canonical identifier of one application membership. It is never sent to
    /// an application; applications receive only a [`MembershipHandle`].
    MembershipId,
    "membership_id"
);
canonical_identifier!(
    /// The immutable, non-reassigned identifier of one external-principal or
    /// application-account binding.
    BindingId,
    "binding_id"
);
canonical_identifier!(
    /// One participation epoch of one canonical human. The epoch aggregate itself lives in
    /// the participation-epoch card and is modeled here only as an identifier plus a status.
    ParticipationEpochId,
    "participation_epoch_id"
);
canonical_identifier!(
    /// A separately keyed identity-resolution case: suspected duplicate, contest, merge, or
    /// erroneous-merge split.
    ResolutionCaseId,
    "resolution_case_id"
);
canonical_identifier!(
    /// The versioned provider adapter's kind, for example `oidc` or `passkey`.
    ProviderKind,
    "provider_kind"
);
canonical_identifier!(
    /// The provider's canonical issuer, compared exactly after only provider-mandated
    /// canonicalization recorded by the namespace version.
    ProviderIssuer,
    "canonical_issuer"
);
canonical_identifier!(
    /// The canonical value of the adapter-selected namespace scope.
    NamespaceScopeId,
    "namespace_scope_id"
);
canonical_identifier!(
    /// The provider's subject within its namespace scope. Not an email, telephone number,
    /// display name, username, device ID, or access token — those are attributes or proofs.
    ProviderSubject,
    "provider_subject"
);
canonical_identifier!(
    /// The adapter's canonicalization version. Two keys that differ only in namespace
    /// version are different keys.
    NamespaceVersion,
    "namespace_version"
);
canonical_identifier!(
    /// The application's own account namespace.
    AccountNamespace,
    "account_namespace"
);
canonical_identifier!(
    /// The application-local user identifier inside its account namespace.
    ApplicationUserId,
    "application_user_id"
);
canonical_identifier!(
    /// A name or pseudonym scoped to one membership. Its relation to a person's other
    /// aliases is protected identity-linkage data and never appears in an application view
    /// other than its own.
    PresentationAlias,
    "presentation_alias"
);
canonical_identifier!(
    /// A role or member state asserted by the application about its own member. It is the
    /// application's assertion and never RataHQ authority.
    ApplicationRole,
    "application_role"
);
canonical_identifier!(
    /// The accountable principal behind an acting role, recorded on every event.
    ActorRef,
    "actor_ref"
);
canonical_identifier!(
    /// One tenant-registered provider route of one application, unique per application.
    ProviderRouteId,
    "provider_route_id"
);

/// Floor on operator-held handle-derivation material.
///
/// This rejects accidental empty or tiny secrets. It is not a claim that 16 identifier
/// bytes are high-entropy: operators must supply high-entropy custody material.
pub const MIN_HANDLE_DERIVATION_KEY_BYTES: usize = 16;

/// Operator-held secret from which membership handles are derived.
///
/// This is a dedicated secret type: `Debug` and `Display` redact the material, and the
/// public type does not implement `Serialize` or `Deserialize`. The register's rows carry only
/// a keyed commitment to it; the loader takes the key from configuration and re-derives every
/// handle with it.
#[derive(Clone, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct HandleDerivationKey(String);

impl HandleDerivationKey {
    pub fn new(value: impl Into<String>) -> Result<Self, IdentityError> {
        let value = value.into();
        validate_handle_derivation_key(&value)?;
        Ok(Self(value))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for HandleDerivationKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("HandleDerivationKey")
            .field(&"<redacted>")
            .finish()
    }
}

impl fmt::Display for HandleDerivationKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("<redacted>")
    }
}

pub(crate) fn serialize_handle_derivation_key<S: serde::Serializer>(
    key: &HandleDerivationKey,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(key.as_str())
}

/// Test-only: the register's serialized form is decoded only by the test restore harness.
#[cfg(test)]
pub(crate) fn deserialize_handle_derivation_key<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<HandleDerivationKey, D::Error> {
    let value = String::deserialize(deserializer)?;
    HandleDerivationKey::new(value).map_err(serde::de::Error::custom)
}

fn validate_handle_derivation_key(value: &str) -> Result<(), IdentityError> {
    validate_identifier("handle_derivation_key", value)?;
    if value.len() < MIN_HANDLE_DERIVATION_KEY_BYTES {
        return Err(IdentityError::InvalidIdentifier {
            field: "handle_derivation_key",
            reason: format!(
                "must be at least {MIN_HANDLE_DERIVATION_KEY_BYTES} bytes of custody material"
            ),
        });
    }
    let bytes = value.as_bytes();
    if bytes.iter().all(|byte| *byte == bytes[0]) {
        return Err(IdentityError::InvalidIdentifier {
            field: "handle_derivation_key",
            reason: "must not be a repeated single character".to_owned(),
        });
    }
    Ok(())
}

/// The single application-visible address of one membership.
///
/// It is unpredictable without the operator's [`HandleDerivationKey`], scoped to exactly one
/// [`ApplicationId`], never reassigned, and replaced for every post-terminal rejoin or
/// successor. It cannot be compared or resolved across applications. There is no separate
/// stable subject handle: this is the only application-visible subject or member address.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct MembershipHandle(String);

impl MembershipHandle {
    /// Derive the handle for one membership. Private to the crate: an application, a caller,
    /// or a deserializer can never choose a handle, only read one.
    pub(crate) fn derive(
        key: &HandleDerivationKey,
        application: &ApplicationId,
        membership: &MembershipId,
        rejoin_ordinal: u64,
    ) -> Self {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(b"ratahq-identity/membership-handle/v1");
        for part in [
            key.as_str(),
            application.as_str(),
            membership.as_str(),
            &rejoin_ordinal.to_string(),
        ] {
            hasher.update((part.len() as u64).to_be_bytes());
            hasher.update(part.as_bytes());
        }
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(32);
        for byte in digest.iter().take(16) {
            hex.push_str(&format!("{byte:02x}"));
        }
        Self(hex)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MembershipHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for MembershipHandle {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        // The grammar must match the claim exactly: `derive` emits 32 LOWERCASE hex digits, so
        // an uppercase form is not a handle this register ever issued and must not parse.
        // Accepting it would let two textually different strings denote the same derived
        // handle, which is a non-reassignment defect, not a formatting nicety.
        let canonical = value.len() == 32
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if !canonical {
            return Err(serde::de::Error::custom(
                "membership handle must be 32 lowercase hex characters",
            ));
        }
        Ok(Self(value))
    }
}

/// The adapter contract that selects the namespace tag. Callers never choose it.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NamespaceScopeKind {
    ProviderPublic,
    PairwiseSector,
    Tenant,
    Application,
}

impl NamespaceScopeKind {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::ProviderPublic => "provider-public",
            Self::PairwiseSector => "pairwise-sector",
            Self::Tenant => "tenant",
            Self::Application => "application",
        }
    }
}

/// The versioned canonical external key.
///
/// Its fields are private, it has no public constructor, and it deliberately does not derive
/// `Deserialize`: the only in-process way to obtain one is `ProviderAdapter::principal`, so
/// the namespace tag and value are always the adapter's choice and a caller can neither build
/// a struct literal nor parse one out of JSON. It keeps `Serialize` so a store adapter can
/// journal what this crate wrote; rehydration goes back through the crate-private
/// `StoredExternalPrincipalRef`, which is not reachable outside this crate.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ExternalPrincipalRef {
    provider_kind: ProviderKind,
    canonical_issuer: ProviderIssuer,
    namespace_scope_kind: NamespaceScopeKind,
    namespace_scope_id: NamespaceScopeId,
    provider_subject: ProviderSubject,
    namespace_version: NamespaceVersion,
}

impl ExternalPrincipalRef {
    /// The key a verified route login reserves. Only the route chooses the namespace tag and
    /// value; the subject is the verified `sub`.
    pub(crate) fn from_route(
        canonical_issuer: ProviderIssuer,
        namespace_scope_kind: NamespaceScopeKind,
        namespace_scope_id: NamespaceScopeId,
        provider_subject: ProviderSubject,
        namespace_version: NamespaceVersion,
    ) -> Result<Self, IdentityError> {
        Ok(Self {
            provider_kind: ProviderKind::new(crate::provider_route::ROUTE_PROVIDER_KIND)?,
            canonical_issuer,
            namespace_scope_kind,
            namespace_scope_id,
            provider_subject,
            namespace_version,
        })
    }
}

/// Crate-private deserialization mirror of [`ExternalPrincipalRef`], used only when a store
/// adapter rehydrates an [`crate::register::IdentityRegister`] this crate previously wrote.
/// It is `pub(crate)`, so it is not a caller-facing construction path, and the register's
/// `restore` revalidates every rehydrated key against the reservations that reference it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StoredExternalPrincipalRef {
    provider_kind: ProviderKind,
    canonical_issuer: ProviderIssuer,
    namespace_scope_kind: NamespaceScopeKind,
    namespace_scope_id: NamespaceScopeId,
    provider_subject: ProviderSubject,
    namespace_version: NamespaceVersion,
}

impl StoredExternalPrincipalRef {
    pub(crate) fn into_ref(self) -> ExternalPrincipalRef {
        ExternalPrincipalRef {
            provider_kind: self.provider_kind,
            canonical_issuer: self.canonical_issuer,
            namespace_scope_kind: self.namespace_scope_kind,
            namespace_scope_id: self.namespace_scope_id,
            provider_subject: self.provider_subject,
            namespace_version: self.namespace_version,
        }
    }
}

impl ExternalPrincipalRef {
    pub fn provider_kind(&self) -> &ProviderKind {
        &self.provider_kind
    }

    pub fn canonical_issuer(&self) -> &ProviderIssuer {
        &self.canonical_issuer
    }

    pub fn namespace_scope_kind(&self) -> NamespaceScopeKind {
        self.namespace_scope_kind
    }

    pub fn namespace_scope_id(&self) -> &NamespaceScopeId {
        &self.namespace_scope_id
    }

    pub fn provider_subject(&self) -> &ProviderSubject {
        &self.provider_subject
    }

    pub fn namespace_version(&self) -> &NamespaceVersion {
        &self.namespace_version
    }
}

/// The application-local account key. Direct signup binds this; OAuth signup may bind both
/// this and the exact external principal. Neither path creates a second kind of person.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationAccountRef {
    application: ApplicationId,
    account_namespace: AccountNamespace,
    application_user_id: ApplicationUserId,
    namespace_version: NamespaceVersion,
}

impl ApplicationAccountRef {
    pub fn new(
        application: ApplicationId,
        account_namespace: AccountNamespace,
        application_user_id: ApplicationUserId,
        namespace_version: NamespaceVersion,
    ) -> Self {
        Self {
            application,
            account_namespace,
            application_user_id,
            namespace_version,
        }
    }

    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn account_namespace(&self) -> &AccountNamespace {
        &self.account_namespace
    }

    pub fn application_user_id(&self) -> &ApplicationUserId {
        &self.application_user_id
    }

    pub fn namespace_version(&self) -> &NamespaceVersion {
        &self.namespace_version
    }
}

/// Either kind of key a binding may reserve. Reservation is exact per namespace.
///
/// It does not derive `Deserialize`: its `ExternalPrincipal` variant carries the unforgeable
/// [`ExternalPrincipalRef`], and deriving `Deserialize` here would reopen exactly the forgery
/// that removing it from `ExternalPrincipalRef` closed. Rehydration goes through the
/// crate-private `StoredBindingKey`. `ApplicationAccount` keys stay caller-constructible by
/// design — direct signup binds one — so the enum variants remain public; only the external
/// payload is gated.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BindingKey {
    ExternalPrincipal(ExternalPrincipalRef),
    ApplicationAccount(ApplicationAccountRef),
}

/// Crate-private deserialization mirror of [`BindingKey`] for store rehydration only.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "kebab-case")]
pub(crate) enum StoredBindingKey {
    ExternalPrincipal(StoredExternalPrincipalRef),
    ApplicationAccount(ApplicationAccountRef),
}

impl StoredBindingKey {
    pub(crate) fn into_key(self) -> BindingKey {
        match self {
            Self::ExternalPrincipal(principal) => {
                BindingKey::ExternalPrincipal(principal.into_ref())
            }
            Self::ApplicationAccount(account) => BindingKey::ApplicationAccount(account),
        }
    }
}

impl BindingKey {
    /// The exact canonical reservation string. Field separators are `|`, which the canonical
    /// identifier charset excludes, so two different tuples can never collide into one key
    /// and one tuple always produces one key.
    pub fn canonical(&self) -> String {
        match self {
            Self::ExternalPrincipal(principal) => format!(
                "external|{}|{}|{}|{}|{}|{}",
                principal.provider_kind,
                principal.canonical_issuer,
                principal.namespace_scope_kind.as_token(),
                principal.namespace_scope_id,
                principal.provider_subject,
                principal.namespace_version,
            ),
            Self::ApplicationAccount(account) => format!(
                "account|{}|{}|{}|{}",
                account.application,
                account.account_namespace,
                account.application_user_id,
                account.namespace_version,
            ),
        }
    }
}

/// The declared configuration of one provider adapter, as an operator registers it.
///
/// This is plain configuration and is deliberately caller-constructible and deserializable: it
/// is *not* in a mint position. It only becomes a usable [`ProviderAdapter`] by passing through
/// [`crate::register::IdentityRegister::register_provider_adapter`], which requires the tenant
/// administrator or the constitutional policy authority and validates the declaration. A caller
/// holding a config can mint nothing.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderAdapterConfig {
    pub provider_kind: ProviderKind,
    pub canonical_issuer: ProviderIssuer,
    pub namespace_scope_kind: NamespaceScopeKind,
    pub namespace_version: NamespaceVersion,
    /// The sector value a `pairwise-sector` provider assigns. The provider decides it, so it
    /// is declared once at registration and can never be chosen per login.
    pub sector: Option<NamespaceScopeId>,
}

/// A registered, validated provider adapter. It owns the namespace tag, the sector, and the
/// canonicalization version.
///
/// Its fields are private, it has no public constructor, and it deliberately does not derive
/// `Deserialize`. The only way to hold one is to read it back out of an
/// [`crate::register::IdentityRegister`] that a privileged actor registered it into, so a
/// caller can neither declare its own namespace scope nor parse an adapter into a mint
/// position. It keeps `Serialize` so a store adapter can journal the register; rehydration
/// goes through the crate-private `StoredProviderAdapter`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProviderAdapter {
    provider_kind: ProviderKind,
    canonical_issuer: ProviderIssuer,
    namespace_scope_kind: NamespaceScopeKind,
    namespace_version: NamespaceVersion,
    sector: Option<NamespaceScopeId>,
}

/// Crate-private deserialization mirror of [`ProviderAdapter`] for store rehydration only. The
/// register's `restore` revalidates every rehydrated adapter against its registry key.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StoredProviderAdapter {
    provider_kind: ProviderKind,
    canonical_issuer: ProviderIssuer,
    namespace_scope_kind: NamespaceScopeKind,
    namespace_version: NamespaceVersion,
    sector: Option<NamespaceScopeId>,
}

impl StoredProviderAdapter {
    pub(crate) fn into_adapter(self) -> ProviderAdapter {
        ProviderAdapter {
            provider_kind: self.provider_kind,
            canonical_issuer: self.canonical_issuer,
            namespace_scope_kind: self.namespace_scope_kind,
            namespace_version: self.namespace_version,
            sector: self.sector,
        }
    }
}

impl ProviderAdapter {
    /// Validate a declared configuration into a registered adapter. Crate-private: only the
    /// register's authorized registration command calls it.
    ///
    /// A `pairwise-sector` declaration without a sector is refused here, at registration, so a
    /// half-declared adapter never reaches a login at all.
    pub(crate) fn from_config(config: ProviderAdapterConfig) -> Result<Self, IdentityError> {
        let ProviderAdapterConfig {
            provider_kind,
            canonical_issuer,
            namespace_scope_kind,
            namespace_version,
            sector,
        } = config;
        if namespace_scope_kind == NamespaceScopeKind::PairwiseSector && sector.is_none() {
            return Err(IdentityError::NamespaceUnsupported {
                detail: format!(
                    "adapter {canonical_issuer} is declared pairwise-sector but declares no sector"
                ),
            });
        }
        if namespace_scope_kind != NamespaceScopeKind::PairwiseSector && sector.is_some() {
            return Err(IdentityError::NamespaceUnsupported {
                detail: format!(
                    "adapter {canonical_issuer} declares a sector but is {}, which does not use one",
                    namespace_scope_kind.as_token()
                ),
            });
        }
        Ok(Self {
            provider_kind,
            canonical_issuer,
            namespace_scope_kind,
            namespace_version,
            sector,
        })
    }

    pub fn provider_kind(&self) -> &ProviderKind {
        &self.provider_kind
    }

    pub fn canonical_issuer(&self) -> &ProviderIssuer {
        &self.canonical_issuer
    }

    pub fn namespace_scope_kind(&self) -> NamespaceScopeKind {
        self.namespace_scope_kind
    }

    pub fn namespace_version(&self) -> &NamespaceVersion {
        &self.namespace_version
    }

    pub fn sector(&self) -> Option<&NamespaceScopeId> {
        self.sector.as_ref()
    }

    /// Construct the exact versioned principal key for one provider subject.
    ///
    /// Crate-private: minting an [`ExternalPrincipalRef`] requires a registered adapter, and a
    /// registered adapter can only be reached through the register, so this is not a
    /// caller-facing entry point. The tenant is the register's registry-resolved owning tenant,
    /// never a caller-supplied one.
    ///
    /// A `pairwise-sector` adapter with no sector value fails closed with
    /// [`IdentityError::NamespaceUnsupported`]; it never falls back to the issuer, tenant, or
    /// application, because a fallback would silently merge two distinct namespaces.
    /// Adapter-declared principal derivation. No production login reaches it: provider
    /// logins derive their key from a verified ID token through a per-application
    /// [`crate::provider_route::ProviderRoute`]. Kept for this crate's own tests of adapter
    /// namespace semantics.
    #[cfg(test)]
    pub(crate) fn principal(
        &self,
        tenant: &TenantId,
        application: &ApplicationId,
        provider_subject: ProviderSubject,
    ) -> Result<ExternalPrincipalRef, IdentityError> {
        let namespace_scope_id = match self.namespace_scope_kind {
            NamespaceScopeKind::ProviderPublic => {
                NamespaceScopeId::new(self.canonical_issuer.as_str())?
            }
            NamespaceScopeKind::PairwiseSector => {
                self.sector
                    .clone()
                    .ok_or_else(|| IdentityError::NamespaceUnsupported {
                        detail: format!(
                            "adapter {} is pairwise-sector but no sector was supplied",
                            self.canonical_issuer
                        ),
                    })?
            }
            NamespaceScopeKind::Tenant => NamespaceScopeId::new(tenant.as_str())?,
            NamespaceScopeKind::Application => NamespaceScopeId::new(application.as_str())?,
        };
        Ok(ExternalPrincipalRef {
            provider_kind: self.provider_kind.clone(),
            canonical_issuer: self.canonical_issuer.clone(),
            namespace_scope_kind: self.namespace_scope_kind,
            namespace_scope_id,
            provider_subject,
            namespace_version: self.namespace_version.clone(),
        })
    }

    /// Advance the adapter's canonicalization version, as provider-subject recycling or a
    /// namespace change requires. Keys minted before and after are different keys, so the old
    /// reservation is never silently reused by a new controller.
    ///
    /// Crate-private: only the register's authorized version-advance command calls it, so a
    /// caller cannot re-version a registered adapter into a namespace of its own choosing.
    pub(crate) fn with_namespace_version(&self, namespace_version: NamespaceVersion) -> Self {
        Self {
            namespace_version,
            ..self.clone()
        }
    }

    /// The registry key an adapter is filed under: one adapter per (kind, canonical issuer).
    pub(crate) fn registry_key(kind: &ProviderKind, issuer: &ProviderIssuer) -> String {
        format!("{kind}|{issuer}")
    }

    pub(crate) fn own_registry_key(&self) -> String {
        Self::registry_key(&self.provider_kind, &self.canonical_issuer)
    }
}

/// What a login actually proved. Never a uniqueness, truth, or authorization class.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProofClass {
    /// Declared by an application; never a verified proof class.
    ApplicationDeclaration,
    /// A verified provider assertion from a versioned adapter.
    ProviderAssertion,
    /// An application-local credential check.
    ApplicationCredential,
    /// A recovery challenge answered under the recovery contract.
    RecoveryChallenge,
    /// A single-use invitation redeemed inside the ceremony.
    InvitationRedemption,
}

impl ProofClass {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::ApplicationDeclaration => "application-declaration",
            Self::ProviderAssertion => "provider-assertion",
            Self::ApplicationCredential => "application-credential",
            Self::RecoveryChallenge => "recovery-challenge",
            Self::InvitationRedemption => "invitation-redemption",
        }
    }
}

/// The claim state of an application membership.
///
/// - [`Self::Unclaimed`]: declared by an application workload (`ProofClass::ApplicationDeclaration`),
///   not yet claimed by a human via a RataHQ-level claim ceremony.
/// - [`Self::OperatorDeclared`]: provisioned directly by an operator or direct signup without an
///   unverified workload declaration.
/// - [`Self::Claimed`]: claimed by a human via the two-sided RataHQ-level claim ceremony
///   (workload-initiated claim link accepted by a RataHQ-core authenticated human on `/me`).
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum MembershipClaimState {
    Unclaimed,
    OperatorDeclared,
    Claimed {
        claimed_at: u64,
        ceremony_id: String,
    },
}

impl MembershipClaimState {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::Unclaimed => "unclaimed",
            Self::OperatorDeclared => "operator-declared",
            Self::Claimed { .. } => "claimed",
        }
    }

    pub fn is_claimed(&self) -> bool {
        matches!(self, Self::Claimed { .. })
    }

    pub fn is_unclaimed(&self) -> bool {
        matches!(self, Self::Unclaimed)
    }
}

/// Bounded control of one presented principal or account, scoped to one application.
///
/// This is the complete output of authentication. It carries no canonical subject, no
/// membership, and no authority; there is no method on it that yields any of those. It is
/// consumed by a create-or-bind ceremony or a link, which record which branch was taken.
///
/// It is unforgeable outside the login flow, mirroring `ratahq_engine`'s
/// `VerifiedControlReceipt`: it does not derive `Deserialize`, and it has **no public
/// constructor of any kind**. Both mints below are `pub(crate)`, and the only public entry
/// points to them are
/// the register's crate-private provider-login mint and
/// [`crate::register::IdentityRegister::authenticate_account_login`], each of which requires a
/// value only the register holds — a registered, still-current provider route that verified
/// the token, and the registry-consumed `ApplicationId -> TenantId` fact respectively. A caller with no register can mint nothing;
/// a caller with a register still chooses neither the namespace nor the owning tenant.
///
/// Each mint also pins the proof class to the evidence that could produce it: a provider
/// assertion may only be minted from an adapter-minted [`ExternalPrincipalRef`], and an
/// application-local login may only be minted with an application-local proof class over an
/// [`ApplicationAccountRef`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AuthenticatedPrincipal {
    key: BindingKey,
    application: ApplicationId,
    proof_class: ProofClass,
    /// The provider's authentication instant for a verified provider login. Absent for
    /// application-local logins, which RataHQ does not verify.
    #[serde(skip_serializing_if = "Option::is_none")]
    authenticated_at: Option<u64>,
    /// The route that verified the provider login. Absent for application-local logins.
    #[serde(skip_serializing_if = "Option::is_none")]
    sign_in_route: Option<SignInRoute>,
}

impl AuthenticatedPrincipal {
    /// Mint the login result of a verified provider assertion. The only key is the
    /// adapter-minted [`ExternalPrincipalRef`], which no caller can forge, and the proof class
    /// is fixed to [`ProofClass::ProviderAssertion`].
    #[cfg(test)]
    pub(crate) fn from_provider_assertion(
        principal: ExternalPrincipalRef,
        application: ApplicationId,
    ) -> Self {
        Self {
            key: BindingKey::ExternalPrincipal(principal),
            application,
            proof_class: ProofClass::ProviderAssertion,
            authenticated_at: None,
            sign_in_route: None,
        }
    }

    /// Mint the login result of an invitation redemption: a verified provider principal whose
    /// first binding is authorized by the redeemed invitation, recorded under
    /// [`ProofClass::InvitationRedemption`].
    pub(crate) fn from_invitation_redemption(
        principal: ExternalPrincipalRef,
        application: ApplicationId,
        authenticated_at: u64,
        sign_in_route: SignInRoute,
    ) -> Self {
        Self {
            key: BindingKey::ExternalPrincipal(principal),
            application,
            proof_class: ProofClass::InvitationRedemption,
            authenticated_at: Some(authenticated_at),
            sign_in_route: Some(sign_in_route),
        }
    }

    /// Mint the login result of an ID token that
    /// [`crate::provider_verify::verify_id_token`] verified against a registered route.
    pub(crate) fn from_provider_login(
        principal: ExternalPrincipalRef,
        application: ApplicationId,
        authenticated_at: u64,
        sign_in_route: SignInRoute,
    ) -> Self {
        Self {
            key: BindingKey::ExternalPrincipal(principal),
            application,
            proof_class: ProofClass::ProviderAssertion,
            authenticated_at: Some(authenticated_at),
            sign_in_route: Some(sign_in_route),
        }
    }

    /// Mint the login result of an application-local check against one account key. The proof
    /// class must be an application-local one; pairing a provider-assertion class with a
    /// caller-built account key is refused, so this mint cannot launder an account key into a
    /// provider assertion. The account's own application must be the application the login is
    /// scoped to, so one application's account can never be presented as another's.
    pub(crate) fn from_account_login(
        account: ApplicationAccountRef,
        application: ApplicationId,
        proof_class: ProofClass,
    ) -> Result<Self, IdentityError> {
        if account.application() != &application {
            return Err(IdentityError::ApplicationScopeMismatch {
                scoped: account.application().to_string(),
                presented: application.to_string(),
            });
        }
        if matches!(proof_class, ProofClass::ProviderAssertion) {
            return Err(IdentityError::NamespaceUnsupported {
                detail: "a provider-assertion proof class cannot be minted over an \
                         application account key"
                    .to_owned(),
            });
        }
        Ok(Self {
            key: BindingKey::ApplicationAccount(account),
            application,
            proof_class,
            authenticated_at: None,
            sign_in_route: None,
        })
    }

    pub fn key(&self) -> &BindingKey {
        &self.key
    }

    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn proof_class(&self) -> ProofClass {
        self.proof_class
    }

    /// The verified provider authentication instant, when this is a provider login.
    pub fn authenticated_at(&self) -> Option<u64> {
        self.authenticated_at
    }

    /// The route that verified this provider login, when it is one.
    pub fn sign_in_route(&self) -> Option<&SignInRoute> {
        self.sign_in_route.as_ref()
    }

    pub(crate) fn require_application(
        &self,
        application: &ApplicationId,
    ) -> Result<(), IdentityError> {
        if &self.application != application {
            return Err(IdentityError::ApplicationScopeMismatch {
                scoped: self.application.to_string(),
                presented: application.to_string(),
            });
        }
        Ok(())
    }
}

fn validate_identifier(field: &'static str, value: &str) -> Result<(), IdentityError> {
    let reason = match validate_canonical_identifier(value) {
        IdentifierValidation::Valid => return Ok(()),
        IdentifierValidation::Empty => "must be nonempty",
        IdentifierValidation::ExceedsMaximumBytes => "exceeds 128 bytes",
        IdentifierValidation::NonCanonicalCharacter => "contains a non-canonical character",
        IdentifierValidation::InvalidBoundary => {
            "must start and end with an alphanumeric character"
        }
    };
    Err(IdentityError::InvalidIdentifier {
        field,
        reason: reason.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;

    fn tenant() -> TenantId {
        TenantId::new("tenant-one").unwrap()
    }

    fn app() -> ApplicationId {
        ApplicationId::new("app-one").unwrap()
    }

    fn config(kind: NamespaceScopeKind, sector: Option<&str>) -> ProviderAdapterConfig {
        ProviderAdapterConfig {
            provider_kind: ProviderKind::new("oidc").unwrap(),
            canonical_issuer: ProviderIssuer::new("issuer.example").unwrap(),
            namespace_scope_kind: kind,
            namespace_version: NamespaceVersion::new("v1").unwrap(),
            sector: sector.map(|value| NamespaceScopeId::new(value).unwrap()),
        }
    }

    /// The only construction path: a declared configuration validated into a registered
    /// adapter. In production this is reached only through the register's authorized
    /// registration command; a test may call the crate-private validator directly because it
    /// is inside the crate, which a caller is not.
    fn adapter(kind: NamespaceScopeKind) -> ProviderAdapter {
        ProviderAdapter::from_config(config(kind, None)).unwrap()
    }

    #[test]
    fn canonical_identifiers_validate_at_the_boundary() {
        assert!(ApplicationId::new("app-one").is_ok());
        for invalid in ["", "-app", "app-", "a p", "a/b", &"x".repeat(129)] {
            assert!(
                ApplicationId::new(invalid.to_owned()).is_err(),
                "{invalid:?}"
            );
        }
        let parsed: TenantId = serde_json::from_str("\"tenant-one\"").unwrap();
        assert_eq!(parsed.as_str(), "tenant-one");
        assert!(serde_json::from_str::<TenantId>("\"-bad\"").is_err());
    }

    #[test]
    fn the_adapter_selects_the_namespace_tag_and_the_caller_cannot() {
        let subject = ProviderSubject::new("provider-sub-1").unwrap();
        let application_scoped = adapter(NamespaceScopeKind::Application)
            .principal(&tenant(), &app(), subject.clone())
            .unwrap();
        assert_eq!(
            application_scoped.namespace_scope_kind(),
            NamespaceScopeKind::Application
        );
        assert_eq!(application_scoped.namespace_scope_id().as_str(), "app-one");

        let tenant_scoped = adapter(NamespaceScopeKind::Tenant)
            .principal(&tenant(), &app(), subject.clone())
            .unwrap();
        assert_eq!(tenant_scoped.namespace_scope_id().as_str(), "tenant-one");

        // The same provider subject under two scope contracts is two different keys.
        assert_ne!(
            BindingKey::ExternalPrincipal(application_scoped).canonical(),
            BindingKey::ExternalPrincipal(tenant_scoped).canonical()
        );

        // And the same key under a new namespace version is a different key again.
        let versioned = adapter(NamespaceScopeKind::Application)
            .with_namespace_version(NamespaceVersion::new("v2").unwrap())
            .principal(&tenant(), &app(), subject)
            .unwrap();
        assert_eq!(versioned.namespace_version().as_str(), "v2");

        // The sector is declared by the operator at registration and is not a per-login input:
        // a pairwise adapter always mints into the sector it was registered with.
        let pairwise = ProviderAdapter::from_config(config(
            NamespaceScopeKind::PairwiseSector,
            Some("sector-a"),
        ))
        .unwrap();
        let pairwise_key = pairwise
            .principal(
                &tenant(),
                &app(),
                ProviderSubject::new("provider-sub-1").unwrap(),
            )
            .unwrap();
        assert_eq!(pairwise_key.namespace_scope_id().as_str(), "sector-a");
    }

    #[test]
    fn a_pairwise_adapter_without_a_sector_fails_closed() {
        // Refused at registration: a half-declared adapter never reaches a login at all.
        let error = ProviderAdapter::from_config(config(NamespaceScopeKind::PairwiseSector, None))
            .unwrap_err();
        assert!(matches!(error, IdentityError::NamespaceUnsupported { .. }));
        // And a non-pairwise adapter may not smuggle a sector in either, which would otherwise
        // be a silently ignored field that looks like it scoped the namespace.
        assert!(matches!(
            ProviderAdapter::from_config(config(NamespaceScopeKind::Tenant, Some("sector-a")))
                .unwrap_err(),
            IdentityError::NamespaceUnsupported { .. }
        ));
        // Defence in depth: even if a sectorless pairwise adapter were somehow constructed, the
        // mint itself still fails closed rather than falling back to another namespace.
        let mut sectorless = ProviderAdapter::from_config(config(
            NamespaceScopeKind::PairwiseSector,
            Some("sector-a"),
        ))
        .unwrap();
        sectorless.sector = None;
        assert!(matches!(
            sectorless
                .principal(&tenant(), &app(), ProviderSubject::new("sub").unwrap())
                .unwrap_err(),
            IdentityError::NamespaceUnsupported { .. }
        ));
    }

    #[test]
    fn canonical_binding_keys_are_exact_and_unambiguous() {
        let principal = adapter(NamespaceScopeKind::Application)
            .principal(&tenant(), &app(), ProviderSubject::new("sub-1").unwrap())
            .unwrap();
        assert_eq!(
            BindingKey::ExternalPrincipal(principal).canonical(),
            "external|oidc|issuer.example|application|app-one|sub-1|v1"
        );
        let account = ApplicationAccountRef::new(
            ApplicationId::new("app-one").unwrap(),
            AccountNamespace::new("local").unwrap(),
            ApplicationUserId::new("user-7").unwrap(),
            NamespaceVersion::new("v1").unwrap(),
        );
        assert_eq!(
            BindingKey::ApplicationAccount(account).canonical(),
            "account|app-one|local|user-7|v1"
        );
    }

    #[test]
    fn handles_are_per_application_and_unpredictable_without_the_key() {
        let key = HandleDerivationKey::new("operator-handle-key").unwrap();
        let other = HandleDerivationKey::new("another-handle-key").unwrap();
        let membership = MembershipId::new("mem-000000000001").unwrap();
        let app_a = ApplicationId::new("app-one").unwrap();
        let app_b = ApplicationId::new("app-two").unwrap();
        let handle_a = MembershipHandle::derive(&key, &app_a, &membership, 0);
        let handle_b = MembershipHandle::derive(&key, &app_b, &membership, 0);
        let rejoined = MembershipHandle::derive(&key, &app_a, &membership, 1);
        assert_ne!(handle_a, handle_b);
        assert_ne!(handle_a, rejoined);
        assert_ne!(
            handle_a,
            MembershipHandle::derive(&other, &app_a, &membership, 0)
        );
        assert_eq!(handle_a.as_str().len(), 32);
        assert_eq!(
            handle_a,
            MembershipHandle::derive(&key, &app_a, &membership, 0)
        );
        assert!(serde_json::from_str::<MembershipHandle>("\"not-a-handle\"").is_err());
        // The grammar matches the documented claim exactly: 32 LOWERCASE hex characters. An
        // uppercase form of a real handle is refused, so no two textual forms can denote one
        // derived handle and slip past the issued-handle set.
        let uppercase = handle_a.as_str().to_ascii_uppercase();
        assert_ne!(uppercase, handle_a.as_str(), "fixture must contain a-f");
        assert!(
            serde_json::from_str::<MembershipHandle>(&format!("\"{uppercase}\"")).is_err(),
            "uppercase hex must not parse as a membership handle"
        );
        // The exact lowercase form the deriver emits does parse.
        assert_eq!(
            serde_json::from_str::<MembershipHandle>(&format!("\"{handle_a}\"")).unwrap(),
            handle_a
        );
    }

    #[test]
    fn remediation_sec_risk_02_handle_derivation_key_debug_and_display_omit_the_secret() {
        let secret = "operator-handle-key";
        let key = HandleDerivationKey::new(secret).unwrap();
        let debug = format!("{key:?}");
        let display = format!("{key}");
        assert_eq!(debug, "HandleDerivationKey(\"<redacted>\")");
        assert_eq!(display, "<redacted>");
        assert!(!debug.contains(secret));
        assert!(!display.contains(secret));
        assert!(HandleDerivationKey::new("short").is_err());
        assert!(HandleDerivationKey::new("aaaaaaaaaaaaaaaa").is_err());
        assert!(HandleDerivationKey::new("operator-handle-key").is_ok());
    }

    #[test]
    fn an_authenticated_principal_carries_bounded_control_only() {
        let account = ApplicationAccountRef::new(
            ApplicationId::new("app-one").unwrap(),
            AccountNamespace::new("local").unwrap(),
            ApplicationUserId::new("user-7").unwrap(),
            NamespaceVersion::new("v1").unwrap(),
        );
        let authenticated = AuthenticatedPrincipal::from_account_login(
            account,
            ApplicationId::new("app-one").unwrap(),
            ProofClass::ApplicationCredential,
        )
        .unwrap();
        assert_eq!(
            authenticated.proof_class(),
            ProofClass::ApplicationCredential
        );
        // A provider-assertion proof class cannot be minted over an account key.
        assert!(
            AuthenticatedPrincipal::from_account_login(
                ApplicationAccountRef::new(
                    ApplicationId::new("app-one").unwrap(),
                    AccountNamespace::new("local").unwrap(),
                    ApplicationUserId::new("user-7").unwrap(),
                    NamespaceVersion::new("v1").unwrap(),
                ),
                ApplicationId::new("app-one").unwrap(),
                ProofClass::ProviderAssertion,
            )
            .is_err()
        );
        assert!(
            authenticated
                .require_application(&ApplicationId::new("app-one").unwrap())
                .is_ok()
        );
        let error = authenticated
            .require_application(&ApplicationId::new("app-two").unwrap())
            .unwrap_err();
        assert_eq!(
            error,
            IdentityError::ApplicationScopeMismatch {
                scoped: "app-one".into(),
                presented: "app-two".into(),
            }
        );
        // An account belonging to one application cannot be logged in as another's.
        assert_eq!(
            AuthenticatedPrincipal::from_account_login(
                ApplicationAccountRef::new(
                    ApplicationId::new("app-one").unwrap(),
                    AccountNamespace::new("local").unwrap(),
                    ApplicationUserId::new("user-7").unwrap(),
                    NamespaceVersion::new("v1").unwrap(),
                ),
                ApplicationId::new("app-two").unwrap(),
                ProofClass::ApplicationCredential,
            )
            .unwrap_err(),
            IdentityError::ApplicationScopeMismatch {
                scoped: "app-one".into(),
                presented: "app-two".into(),
            }
        );
        // The serialized form of a login result carries no subject and no membership.
        let encoded = serde_json::to_string(&authenticated).unwrap();
        assert!(!encoded.contains("subject"), "{encoded}");
        assert!(!encoded.contains("membership"), "{encoded}");
    }
}
