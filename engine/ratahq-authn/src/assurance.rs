//! Assurance profiles as declared configuration.
//!
//! An assurance profile is an operator-declared record, never something an actor, an
//! adapter, or a provider payload can name into existence. It fixes, for one named
//! ceremony class:
//!
//! - which [`FactorClass`] may satisfy it and which provider namespaces are permitted;
//! - whether user verification (not merely user presence) is required;
//! - the absolute and idle session lifetimes issued under it;
//! - its step-up **rank**, and which action boundaries demand a step-up.
//!
//! Two rules are enforced by construction rather than by discipline:
//!
//! 1. **An unknown profile refuses.** [`AssuranceCatalog::resolve`] has no default arm.
//!    There is no "closest match", no lowest profile, and no implicit profile for an
//!    unrecognised name.
//! 2. **Ranks are a total order.** Two profiles with the same rank would make "at least as
//!    strong as" ambiguous, so the catalog refuses at construction. A step-up comparison
//!    is then a plain rank comparison with no tie-breaking policy hidden inside it.
//!
//! The numeric lifetimes are deliberately *inputs*. The stack decision leaves exact
//! session lifetimes to deployment, so hard-coding a number here would invent evidence the
//! decision does not have.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    domain::{AssuranceProfileId, FactorClass, ProviderNamespaceId},
    error::{
        AuthnError, REASON_ASSURANCE_CATALOG_EMPTY, REASON_ASSURANCE_LIFETIME_INCOHERENT,
        REASON_ASSURANCE_NAMESPACE_SET_EMPTY, REASON_ASSURANCE_PROFILE_KEY_MISMATCH,
        REASON_ASSURANCE_PROFILE_UNKNOWN, REASON_ASSURANCE_RANK_COLLISION,
        REASON_ASSURANCE_RECOVERY_CEILING_UNKNOWN,
    },
};

/// A policy-classified action boundary that requires a fresh, sufficiently strong
/// ceremony. A recent low-assurance login is never silently upgraded into one of these.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StepUpBoundary {
    /// Binding or unlinking an external account.
    ExternalAccountBinding,
    /// Enrolling or removing an authenticator.
    CredentialManagement,
    /// Changing recovery factors.
    RecoveryChange,
    /// Membership transfer or leave.
    MembershipTransfer,
    /// Bulk export of subject data.
    Export,
    /// A disclosure the contract classifies as consequential.
    ConsequentialDisclosure,
    /// Operator impersonation of a subject.
    OperatorImpersonation,
    /// Security settings changes.
    SecuritySettings,
}

/// One declared assurance profile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AssuranceProfile {
    /// The profile's own name. It must equal the key it is filed under.
    pub profile: AssuranceProfileId,
    /// The only factor class that can satisfy this profile.
    pub factor_class: FactorClass,
    /// Provider namespaces permitted to satisfy it. An empty set is refused: a profile
    /// nothing can satisfy would fail every login for a configuration reason nobody named.
    pub permitted_provider_namespaces: BTreeSet<ProviderNamespaceId>,
    /// Whether user verification is required, as distinct from user presence.
    pub requires_user_verification: bool,
    /// Absolute session lifetime in seconds. Must be nonzero.
    pub absolute_session_lifetime_seconds: u64,
    /// Idle session lifetime in seconds. Must be nonzero and at most the absolute bound.
    pub idle_session_lifetime_seconds: u64,
    /// Step-up rank. Higher is stronger. Unique across the catalog.
    pub rank: u32,
    /// The action boundaries this profile is *not* sufficient for without a fresh,
    /// strictly stronger ceremony.
    pub step_up_boundaries: BTreeSet<StepUpBoundary>,
}

/// Serialized form of an [`AssuranceCatalog`]. Deserializing goes through
/// [`AssuranceCatalog::new`], so an incoherent catalog cannot be parsed into existence.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AssuranceCatalogWire {
    pub profiles: BTreeMap<AssuranceProfileId, AssuranceProfile>,
    /// The strongest profile any recovery ceremony may establish. Recovery is bounded by
    /// this ceiling *and* separately by the pre-recovery profile, whichever is weaker.
    pub recovery_assurance_ceiling: AssuranceProfileId,
}

/// The declared catalog for one deployment.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "AssuranceCatalogWire", into = "AssuranceCatalogWire")]
pub struct AssuranceCatalog {
    wire: AssuranceCatalogWire,
}

impl From<AssuranceCatalog> for AssuranceCatalogWire {
    fn from(catalog: AssuranceCatalog) -> Self {
        catalog.wire
    }
}

impl TryFrom<AssuranceCatalogWire> for AssuranceCatalog {
    type Error = AuthnError;

    fn try_from(wire: AssuranceCatalogWire) -> Result<Self, Self::Error> {
        Self::new(wire.profiles, wire.recovery_assurance_ceiling)
    }
}

impl AssuranceCatalog {
    /// Build a catalog, refusing every configuration that could not be applied honestly.
    pub fn new(
        profiles: BTreeMap<AssuranceProfileId, AssuranceProfile>,
        recovery_assurance_ceiling: AssuranceProfileId,
    ) -> Result<Self, AuthnError> {
        let refuse = |reason_class: &'static str, detail: String| {
            Err(AuthnError::AssuranceCatalogRefused {
                reason_class,
                detail,
            })
        };
        if profiles.is_empty() {
            return refuse(
                REASON_ASSURANCE_CATALOG_EMPTY,
                "a catalog with no profiles would refuse every login".to_owned(),
            );
        }
        let mut ranks = BTreeMap::<u32, AssuranceProfileId>::new();
        for (key, profile) in &profiles {
            if &profile.profile != key {
                return refuse(
                    REASON_ASSURANCE_PROFILE_KEY_MISMATCH,
                    format!("profile {} is filed under key {key}", profile.profile),
                );
            }
            if profile.absolute_session_lifetime_seconds == 0
                || profile.idle_session_lifetime_seconds == 0
                || profile.idle_session_lifetime_seconds > profile.absolute_session_lifetime_seconds
            {
                return refuse(
                    REASON_ASSURANCE_LIFETIME_INCOHERENT,
                    format!(
                        "profile {key} declares idle {} and absolute {}",
                        profile.idle_session_lifetime_seconds,
                        profile.absolute_session_lifetime_seconds
                    ),
                );
            }
            if profile.permitted_provider_namespaces.is_empty() {
                return refuse(
                    REASON_ASSURANCE_NAMESPACE_SET_EMPTY,
                    format!("profile {key} permits no provider namespace"),
                );
            }
            if let Some(other) = ranks.insert(profile.rank, key.clone()) {
                return refuse(
                    REASON_ASSURANCE_RANK_COLLISION,
                    format!("profiles {other} and {key} share rank {}", profile.rank),
                );
            }
        }
        if !profiles.contains_key(&recovery_assurance_ceiling) {
            return refuse(
                REASON_ASSURANCE_RECOVERY_CEILING_UNKNOWN,
                format!("recovery ceiling {recovery_assurance_ceiling} is not a declared profile"),
            );
        }
        Ok(Self {
            wire: AssuranceCatalogWire {
                profiles,
                recovery_assurance_ceiling,
            },
        })
    }

    /// The only way to turn a profile name into a profile. An unknown name refuses; there
    /// is no default arm and no fallback profile.
    pub fn resolve(&self, profile: &AssuranceProfileId) -> Result<&AssuranceProfile, AuthnError> {
        self.wire
            .profiles
            .get(profile)
            .ok_or_else(|| AuthnError::AuthenticationFactRefused {
                reason_class: REASON_ASSURANCE_PROFILE_UNKNOWN,
                detail: format!("{profile} is not a declared assurance profile"),
            })
    }

    pub fn recovery_assurance_ceiling(&self) -> &AssuranceProfileId {
        &self.wire.recovery_assurance_ceiling
    }

    /// Content fingerprint of this exact catalog configuration, `sha256:<hex>`. Deterministic
    /// because the wire form is built from ordered `BTreeMap`/`BTreeSet` collections.
    ///
    /// A fact validated under this catalog records this fingerprint, and session issuance
    /// refuses when the issuing authority's catalog fingerprint differs, so a fact's
    /// factor-class/namespace/user-verification agreement can never be laundered into a
    /// different catalog that merely reuses a profile name.
    pub fn fingerprint(&self) -> String {
        let bytes = serde_json::to_vec(&self.wire).unwrap_or_default();
        format!("sha256:{:x}", Sha256::digest(bytes))
    }

    pub fn profile_names(&self) -> impl Iterator<Item = &AssuranceProfileId> {
        self.wire.profiles.keys()
    }

    /// Whether `held` is at least as strong as `required`, by declared rank. Both names
    /// must be declared; an unknown name refuses rather than comparing as weaker.
    pub fn satisfies(
        &self,
        held: &AssuranceProfileId,
        required: &AssuranceProfileId,
    ) -> Result<bool, AuthnError> {
        Ok(self.resolve(held)?.rank >= self.resolve(required)?.rank)
    }

    /// Whether a session held at `profile` must step up before crossing `boundary`.
    pub fn step_up_required(
        &self,
        profile: &AssuranceProfileId,
        boundary: StepUpBoundary,
    ) -> Result<bool, AuthnError> {
        Ok(self
            .resolve(profile)?
            .step_up_boundaries
            .contains(&boundary))
    }
}

#[cfg(test)]
pub(crate) mod fixture {
    #![allow(clippy::unwrap_used)]

    use super::*;

    pub(crate) const NAMESPACE_FIRST_PARTY: &str = "namespace.first-party";
    pub(crate) const NAMESPACE_PARTNER_OIDC: &str = "namespace.partner-oidc";
    pub(crate) const NAMESPACE_RECOVERY: &str = "namespace.recovery";
    pub(crate) const PROFILE_PASSKEY: &str = "assurance.passkey-verified.v1";
    pub(crate) const PROFILE_PROVIDER: &str = "assurance.external-provider.v1";
    pub(crate) const PROFILE_RECOVERY: &str = "assurance.recovery-bounded.v1";
    /// The weakest declared profile: bounded recovery that requires only presence. It exists
    /// so a recovery whose factors established no user verification has somewhere honest to
    /// land, instead of being restored under a profile whose requirement it never met.
    pub(crate) const PROFILE_RECOVERY_PRESENCE: &str = "assurance.recovery-presence.v1";

    pub(crate) fn namespace(value: &str) -> ProviderNamespaceId {
        ProviderNamespaceId::new(value).unwrap()
    }

    pub(crate) fn profile_id(value: &str) -> AssuranceProfileId {
        AssuranceProfileId::new(value).unwrap()
    }

    #[allow(clippy::too_many_arguments)]
    fn profile(
        name: &str,
        factor_class: FactorClass,
        namespace_name: &str,
        requires_user_verification: bool,
        rank: u32,
        absolute: u64,
        idle: u64,
        boundaries: &[StepUpBoundary],
    ) -> AssuranceProfile {
        AssuranceProfile {
            profile: profile_id(name),
            factor_class,
            permitted_provider_namespaces: BTreeSet::from([namespace(namespace_name)]),
            requires_user_verification,
            absolute_session_lifetime_seconds: absolute,
            idle_session_lifetime_seconds: idle,
            rank,
            step_up_boundaries: boundaries.iter().copied().collect(),
        }
    }

    /// Four declared profiles: a strong first-party passkey profile, a weaker federated
    /// profile, the recovery-bounded profile that is also the ceiling, and a weaker still
    /// presence-only recovery profile.
    pub(crate) fn catalog() -> AssuranceCatalog {
        let profiles = BTreeMap::from([
            (
                profile_id(PROFILE_PASSKEY),
                profile(
                    PROFILE_PASSKEY,
                    FactorClass::Passkey,
                    NAMESPACE_FIRST_PARTY,
                    true,
                    30,
                    3_600,
                    900,
                    &[StepUpBoundary::Export],
                ),
            ),
            (
                profile_id(PROFILE_PROVIDER),
                profile(
                    PROFILE_PROVIDER,
                    FactorClass::ExternalProvider,
                    NAMESPACE_PARTNER_OIDC,
                    true,
                    20,
                    1_800,
                    600,
                    &[
                        StepUpBoundary::Export,
                        StepUpBoundary::ExternalAccountBinding,
                        StepUpBoundary::CredentialManagement,
                    ],
                ),
            ),
            (
                profile_id(PROFILE_RECOVERY),
                profile(
                    PROFILE_RECOVERY,
                    FactorClass::RecoveryCredential,
                    NAMESPACE_RECOVERY,
                    true,
                    10,
                    600,
                    300,
                    &[
                        StepUpBoundary::Export,
                        StepUpBoundary::ExternalAccountBinding,
                        StepUpBoundary::CredentialManagement,
                        StepUpBoundary::RecoveryChange,
                        StepUpBoundary::MembershipTransfer,
                        StepUpBoundary::ConsequentialDisclosure,
                        StepUpBoundary::OperatorImpersonation,
                        StepUpBoundary::SecuritySettings,
                    ],
                ),
            ),
            (
                profile_id(PROFILE_RECOVERY_PRESENCE),
                profile(
                    PROFILE_RECOVERY_PRESENCE,
                    FactorClass::RecoveryCredential,
                    NAMESPACE_RECOVERY,
                    false,
                    5,
                    300,
                    150,
                    &[
                        StepUpBoundary::Export,
                        StepUpBoundary::ExternalAccountBinding,
                        StepUpBoundary::CredentialManagement,
                        StepUpBoundary::RecoveryChange,
                        StepUpBoundary::MembershipTransfer,
                        StepUpBoundary::ConsequentialDisclosure,
                        StepUpBoundary::OperatorImpersonation,
                        StepUpBoundary::SecuritySettings,
                    ],
                ),
            ),
        ]);
        AssuranceCatalog::new(profiles, profile_id(PROFILE_RECOVERY)).unwrap()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::{fixture::*, *};

    #[test]
    fn an_unknown_assurance_profile_refuses_rather_than_defaulting() {
        let catalog = catalog();
        let unknown = profile_id("assurance.not-declared.v9");
        let error = catalog.resolve(&unknown).unwrap_err();
        assert_eq!(
            error,
            AuthnError::AuthenticationFactRefused {
                reason_class: REASON_ASSURANCE_PROFILE_UNKNOWN,
                detail: "assurance.not-declared.v9 is not a declared assurance profile".to_owned(),
            }
        );
        // And it refuses in every derived question too, rather than comparing as weakest.
        assert!(
            catalog
                .satisfies(&unknown, &profile_id(PROFILE_RECOVERY))
                .is_err()
        );
        assert!(
            catalog
                .step_up_required(&unknown, StepUpBoundary::Export)
                .is_err()
        );
    }

    #[test]
    fn incoherent_catalogs_are_refused_at_construction() {
        let base = catalog();
        let wire: AssuranceCatalogWire = base.clone().into();

        let empty = AssuranceCatalog::new(BTreeMap::new(), profile_id(PROFILE_RECOVERY));
        assert!(matches!(
            empty.unwrap_err(),
            AuthnError::AssuranceCatalogRefused {
                reason_class: REASON_ASSURANCE_CATALOG_EMPTY,
                ..
            }
        ));

        let mut misfiled = wire.profiles.clone();
        let moved = misfiled.remove(&profile_id(PROFILE_PASSKEY)).unwrap();
        misfiled.insert(profile_id("assurance.other-key.v1"), moved);
        assert!(matches!(
            AssuranceCatalog::new(misfiled, profile_id(PROFILE_RECOVERY)).unwrap_err(),
            AuthnError::AssuranceCatalogRefused {
                reason_class: REASON_ASSURANCE_PROFILE_KEY_MISMATCH,
                ..
            }
        ));

        let mut zero_lifetime = wire.profiles.clone();
        if let Some(entry) = zero_lifetime.get_mut(&profile_id(PROFILE_PASSKEY)) {
            entry.absolute_session_lifetime_seconds = 0;
        }
        assert!(matches!(
            AssuranceCatalog::new(zero_lifetime, profile_id(PROFILE_RECOVERY)).unwrap_err(),
            AuthnError::AssuranceCatalogRefused {
                reason_class: REASON_ASSURANCE_LIFETIME_INCOHERENT,
                ..
            }
        ));

        let mut idle_above_absolute = wire.profiles.clone();
        if let Some(entry) = idle_above_absolute.get_mut(&profile_id(PROFILE_PASSKEY)) {
            entry.idle_session_lifetime_seconds = entry.absolute_session_lifetime_seconds + 1;
        }
        assert!(matches!(
            AssuranceCatalog::new(idle_above_absolute, profile_id(PROFILE_RECOVERY)).unwrap_err(),
            AuthnError::AssuranceCatalogRefused {
                reason_class: REASON_ASSURANCE_LIFETIME_INCOHERENT,
                ..
            }
        ));

        let mut no_namespace = wire.profiles.clone();
        if let Some(entry) = no_namespace.get_mut(&profile_id(PROFILE_PASSKEY)) {
            entry.permitted_provider_namespaces.clear();
        }
        assert!(matches!(
            AssuranceCatalog::new(no_namespace, profile_id(PROFILE_RECOVERY)).unwrap_err(),
            AuthnError::AssuranceCatalogRefused {
                reason_class: REASON_ASSURANCE_NAMESPACE_SET_EMPTY,
                ..
            }
        ));

        let mut collided = wire.profiles.clone();
        if let Some(entry) = collided.get_mut(&profile_id(PROFILE_PROVIDER)) {
            entry.rank = 30;
        }
        assert!(matches!(
            AssuranceCatalog::new(collided, profile_id(PROFILE_RECOVERY)).unwrap_err(),
            AuthnError::AssuranceCatalogRefused {
                reason_class: REASON_ASSURANCE_RANK_COLLISION,
                ..
            }
        ));

        assert!(matches!(
            AssuranceCatalog::new(wire.profiles, profile_id("assurance.absent.v1")).unwrap_err(),
            AuthnError::AssuranceCatalogRefused {
                reason_class: REASON_ASSURANCE_RECOVERY_CEILING_UNKNOWN,
                ..
            }
        ));
    }

    #[test]
    fn step_up_boundaries_and_rank_order_come_from_declared_configuration() {
        let catalog = catalog();
        let passkey = profile_id(PROFILE_PASSKEY);
        let provider = profile_id(PROFILE_PROVIDER);
        let recovery = profile_id(PROFILE_RECOVERY);

        assert!(catalog.satisfies(&passkey, &provider).unwrap());
        assert!(!catalog.satisfies(&provider, &passkey).unwrap());
        assert!(catalog.satisfies(&passkey, &passkey).unwrap());

        // The weakest profile is fenced off from every declared boundary; the strongest is
        // fenced off only from the one its configuration names.
        assert!(
            catalog
                .step_up_required(&recovery, StepUpBoundary::ExternalAccountBinding)
                .unwrap()
        );
        assert!(
            !catalog
                .step_up_required(&passkey, StepUpBoundary::ExternalAccountBinding)
                .unwrap()
        );
        assert!(
            catalog
                .step_up_required(&passkey, StepUpBoundary::Export)
                .unwrap()
        );
    }

    #[test]
    fn a_catalog_round_trips_through_serde_and_validates_on_the_way_in() {
        let catalog = catalog();
        let encoded = serde_json::to_string(&catalog).unwrap();
        let decoded: AssuranceCatalog = serde_json::from_str(&encoded).unwrap();
        assert_eq!(catalog, decoded);
        assert_eq!(encoded, serde_json::to_string(&decoded).unwrap());

        // An incoherent catalog cannot be parsed into existence.
        let broken = encoded.replace(
            "\"absolute_session_lifetime_seconds\":3600",
            "\"absolute_session_lifetime_seconds\":0",
        );
        assert!(serde_json::from_str::<AssuranceCatalog>(&broken).is_err());
        // Unknown fields are refused rather than ignored.
        let extra = encoded.replace("{\"profiles\"", "{\"surprise\":1,\"profiles\"");
        assert!(serde_json::from_str::<AssuranceCatalog>(&extra).is_err());
    }
}
