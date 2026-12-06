//! Governed trust releases (`docs/plans/2026-11-10-platform-trust-api.md` §4).
//!
//! A trust opinion is computed for one (tenant, application, context) only under a release the
//! tenant's continuity governor signed: `ratahq-trust-release/1` carries the complete
//! evidence-flow parameter set, the community view's anchors and, optionally, the verifiers —
//! the members whose resolutions count when an outcome confirms or refutes an assessment (the
//! anchors when the release names none; verification is governance, like anchoring). The wire
//! follows the room
//! influence grouping exactly: `content_digest` is the `sha256:` digest of the content's JSON
//! bytes, the governor's Ed25519 signature covers those same bytes, and `signature_sha256` binds
//! the signature. Verification uses the same governor keys and
//! `EvidenceKeyRegistry::verify_governor_signature`; there is no second scheme.
//!
//! Admission happens once, when the service starts: a configured release that is malformed,
//! digest-mismatched, unsigned or inadmissible refuses start. The effective window and the
//! current standing of the anchors and verifiers are checked per request, because both depend
//! on `now`, on membership and on the continuity roster; failing either answers the typed
//! abstention `release-unavailable`.
//!
//! A release is optional (design §4, "Zero configuration by default"): with none configured for
//! an (application, context), the built-in parameter set [`TRUST_DEFAULTS_ID`] serves, the
//! application's platform handle is the one anchor (one group, weight 1) and the one verifier.

use std::{collections::BTreeSet, sync::Arc};

use ratahq_engine::{
    Rational,
    trust::{
        parameters::{
            BandThresholds, ClassBudgets, ClassTable, ResourceCeilings, TimeDecay,
            TrustParameterSet, TrustParameters,
        },
        signal::{EvidenceClass, SeedGroupId},
    },
};
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    context_contracts::ContextId, evidence_contracts::MembershipHandle,
    evidence_persistence::EvidenceKeyRegistry,
};

pub const TRUST_RELEASE_SCHEMA: &str = "ratahq-trust-release/1";
/// Anchors one release may name. The community view seeds one chain entry per anchor.
pub const MAX_TRUST_RELEASE_ANCHORS: usize = 1_024;
pub const MAX_TRUST_RELEASE_VERIFIERS: usize = 1_024;
/// Maximum number of governed `area_mapping` entries a single trust release may declare.
pub const MAX_TRUST_RELEASE_AREA_MAPPINGS: usize = 64;
/// Maximum directed hop depth permitted in a release's `area_mapping` graph (bounded hop attenuation).
pub const MAX_AREA_MAPPING_HOPS: usize = 2;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustReleaseAnchor {
    pub membership_handle: MembershipHandle,
    pub anchor_group: SeedGroupId,
    /// Strictly positive.
    pub raw_weight: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustReleaseContent {
    pub tenant_id: TenantId,
    pub application_id: ApplicationId,
    pub context_id: ContextId,
    pub parameters: TrustParameterSet,
    pub anchors: Vec<TrustReleaseAnchor>,
    /// Membership handles whose resolutions count (`docs/plans/2026-11-10-platform-trust-api.md`
    /// §3). Absent means the anchors; absent is not serialized, so a release without verifiers
    /// signs the same bytes it did before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verifiers: Option<Vec<MembershipHandle>>,
    /// The release serves requests at `effective_at ≤ now < expires_at`.
    pub effective_at_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustRelease {
    pub schema_version: String,
    pub content: TrustReleaseContent,
    pub content_digest: String,
    pub signature_sha256: String,
    pub signature_hex: String,
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum TrustReleaseError {
    #[error("trust release schema is not {TRUST_RELEASE_SCHEMA}")]
    SchemaRefused,
    #[error("trust release content digest does not bind its content")]
    DigestMismatch,
    #[error("trust release signature digest is malformed")]
    SignatureDigestMalformed,
    #[error("trust release is not authenticated by the tenant's continuity governor")]
    Unauthenticated,
    #[error("trust release content is out of bounds: {0}")]
    Bound(String),
    #[error("trust release parameter set refused: {0}")]
    Parameters(String),
    #[error("serialization failed: {0}")]
    Serialization(String),
}

fn bound(reason: impl Into<String>) -> TrustReleaseError {
    TrustReleaseError::Bound(reason.into())
}

impl TrustReleaseContent {
    /// The exact bytes the governor signs and `content_digest` binds.
    pub fn signed_bytes(&self) -> Result<Vec<u8>, TrustReleaseError> {
        serde_json::to_vec(self)
            .map_err(|error| TrustReleaseError::Serialization(error.to_string()))
    }

    /// Every check that needs no key: the parameter set passes the engine's admission, and
    /// the release can serve both views. The operator signing command runs this before
    /// signing, so a signed release is always admissible.
    ///
    /// Beyond the engine's own bounds: `clip_cap ≥ restart`, the personal view's seed bound
    /// (one seed of share 1, `docs/plans/2026-11-10-trust-math-v2.md` §3), which also covers
    /// every community share; and `area_mapping` is bounded in cardinality, acyclic, and
    /// limited to at most [`MAX_AREA_MAPPING_HOPS`] directed hops.
    pub fn check(&self) -> Result<TrustParameters, TrustReleaseError> {
        if self.effective_at_unix_seconds >= self.expires_at_unix_seconds {
            return Err(bound("effective_at must precede expires_at"));
        }
        if self.anchors.is_empty() || self.anchors.len() > MAX_TRUST_RELEASE_ANCHORS {
            return Err(bound(format!(
                "a release names 1..={MAX_TRUST_RELEASE_ANCHORS} anchors"
            )));
        }
        let mut handles = BTreeSet::new();
        for anchor in &self.anchors {
            if !handles.insert(&anchor.membership_handle) {
                return Err(bound("an anchor is named twice"));
            }
            if anchor.raw_weight.is_zero() || anchor.raw_weight.is_negative() {
                return Err(bound("an anchor weight is not positive"));
            }
        }
        if Rational::checked_sum(self.anchors.iter().map(|anchor| &anchor.raw_weight)).is_none() {
            return Err(bound("anchor weights sum past the running-size bound"));
        }
        if let Some(verifiers) = &self.verifiers {
            if verifiers.is_empty() || verifiers.len() > MAX_TRUST_RELEASE_VERIFIERS {
                return Err(bound(format!(
                    "a release names 1..={MAX_TRUST_RELEASE_VERIFIERS} verifiers, or none to \
                     let the anchors verify"
                )));
            }
            let distinct: BTreeSet<&MembershipHandle> = verifiers.iter().collect();
            if distinct.len() != verifiers.len() {
                return Err(bound("a verifier is named twice"));
            }
        }
        if self.parameters.area_mapping.len() > MAX_TRUST_RELEASE_AREA_MAPPINGS {
            return Err(bound(format!(
                "area_mapping exceeds the limit of {MAX_TRUST_RELEASE_AREA_MAPPINGS} entries"
            )));
        }
        check_area_mapping_hops(&self.parameters.area_mapping)?;
        if self.parameters.clip_cap < self.parameters.restart {
            return Err(bound(
                "clip_cap must be at least restart so a personal view can be seeded",
            ));
        }
        self.parameters
            .clone()
            .validate()
            .map_err(|error| TrustReleaseError::Parameters(error.to_string()))
    }
}

/// Verify that `area_mapping` is acyclic and has directed path length at most
/// [`MAX_AREA_MAPPING_HOPS`] (bounded hop attenuation).
fn check_area_mapping_hops(
    mappings: &[ratahq_engine::trust::parameters::AreaMapping],
) -> Result<(), TrustReleaseError> {
    if mappings.is_empty() {
        return Ok(());
    }
    let mut adj: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
    for mapping in mappings {
        adj.entry(mapping.from.as_str())
            .or_default()
            .push(mapping.to.as_str());
    }
    for start in adj.keys().copied() {
        let mut stack: Vec<(&str, usize, Vec<&str>)> = vec![(start, 0, vec![start])];
        while let Some((node, depth, path)) = stack.pop() {
            if let Some(neighbors) = adj.get(node) {
                for &next in neighbors {
                    if path.contains(&next) {
                        return Err(bound("area_mapping must be acyclic"));
                    }
                    let next_depth = depth + 1;
                    if next_depth > MAX_AREA_MAPPING_HOPS {
                        return Err(bound(format!(
                            "area_mapping exceeds the bounded hop limit of {MAX_AREA_MAPPING_HOPS}"
                        )));
                    }
                    let mut next_path = path.clone();
                    next_path.push(next);
                    stack.push((next, next_depth, next_path));
                }
            }
        }
    }
    Ok(())
}

/// `sha256:` digest of `bytes`, the digest-string rule of every governor artifact.
fn digest(bytes: &[u8]) -> String {
    ratahq_canonical::sha256_digest(bytes)
}

/// A release that passed admission at start.
#[derive(Debug)]
pub(crate) struct AdmittedTrustRelease {
    pub release: TrustRelease,
    pub parameters: TrustParameters,
    /// `sha256:` digest of the parameter set's JSON bytes.
    pub parameter_digest: String,
    /// The smallest `bucket_seconds` of any enabled decay, `None` when every decay is disabled.
    pub decay_bucket_seconds: Option<u64>,
}

impl TrustReleaseContent {
    pub fn anchor_handles(&self) -> Vec<&MembershipHandle> {
        self.anchors
            .iter()
            .map(|anchor| &anchor.membership_handle)
            .collect()
    }

    /// The members whose resolutions count: the named verifiers, else the anchors.
    pub fn verifier_handles(&self) -> Vec<&MembershipHandle> {
        match &self.verifiers {
            Some(verifiers) => verifiers.iter().collect(),
            None => self.anchor_handles(),
        }
    }
}

impl AdmittedTrustRelease {
    /// Schema, digest, signature and content admission, in that order.
    pub fn admit(
        release: TrustRelease,
        keys: &EvidenceKeyRegistry,
    ) -> Result<Self, TrustReleaseError> {
        if release.schema_version != TRUST_RELEASE_SCHEMA {
            return Err(TrustReleaseError::SchemaRefused);
        }
        let bytes = release.content.signed_bytes()?;
        if release.content_digest != digest(&bytes) {
            return Err(TrustReleaseError::DigestMismatch);
        }
        if !ratahq_canonical::is_sha256_digest(&release.signature_sha256) {
            return Err(TrustReleaseError::SignatureDigestMalformed);
        }
        keys.verify_governor_signature(
            &release.content.tenant_id,
            &bytes,
            &release.signature_hex,
            &release.signature_sha256,
        )
        .map_err(|_| TrustReleaseError::Unauthenticated)?;
        let parameters = release.content.check()?;
        let parameter_bytes = serde_json::to_vec(&release.content.parameters)
            .map_err(|error| TrustReleaseError::Serialization(error.to_string()))?;
        let decay_bucket_seconds = smallest_decay_bucket(&release.content.parameters);
        Ok(Self {
            parameter_digest: digest(&parameter_bytes),
            parameters,
            decay_bucket_seconds,
            release,
        })
    }

    pub fn in_effect(&self, now: u64) -> bool {
        self.release.content.effective_at_unix_seconds <= now
            && now < self.release.content.expires_at_unix_seconds
    }
}

/// The version id of the built-in parameter set. A change of any value is a new version,
/// never an edit of this one (design §4).
pub const TRUST_DEFAULTS_ID: &str = "ratahq-trust-defaults/1";
/// The one anchor group of the default community view: the platform handle alone.
pub const PLATFORM_ANCHOR_GROUP: &str = "platform";
const THIRTY_DAYS_SECONDS: u64 = 30 * 24 * 60 * 60;

/// `ratahq-trust-defaults/1`: exactly the table of `docs/plans/2026-11-10-platform-trust-api.md`
/// §4 (first values, untuned). The table does not fix `area_mapping` (empty: the served area is
/// one context), `quantile_series_terms` (4,096, the value every trust test runs at) or the
/// resource ceilings (200,000 members, 2,000,000 atoms, 2,000,000 edges, 64 seed groups: the
/// largest scale measured in design §6).
fn default_parameter_set() -> TrustParameterSet {
    let monthly = |numerator, denominator| TimeDecay::Retention {
        retention: Rational::new(numerator, denominator),
        bucket_seconds: THIRTY_DAYS_SECONDS,
    };
    TrustParameterSet {
        restart: Rational::new(1, 4),
        decay: Rational::one(),
        depth: 3,
        prior_weight: Rational::from_integer(2),
        base_rate: Rational::new(1, 2),
        judge_prior: Rational::new(1, 4),
        judge_prior_weight: Rational::from_integer(2),
        class_weights: ClassTable {
            outcome_verified: Rational::one(),
            activity_attested: Rational::new(3, 4),
            vouch: Rational::new(1, 2),
            hearsay: Rational::new(1, 8),
            interaction: Rational::new(1, 20),
        },
        endorsement_weight: Rational::new(1, 2),
        time_decay: ClassTable {
            outcome_verified: monthly(17, 18),
            activity_attested: monthly(17, 18),
            vouch: monthly(17, 18),
            hearsay: monthly(17, 18),
            interaction: monthly(3, 4),
        },
        endorsement_decay: monthly(17, 18),
        area_mapping: Vec::new(),
        pair_cap: Rational::from_integer(5),
        budgets: ClassBudgets {
            independent: Rational::one(),
            common_control: Rational::new(1, 2),
            provisional: Rational::new(1, 4),
        },
        clip_cap: Rational::one(),
        anchor_quorum: 1,
        publication_floor: Rational::new(1, 4),
        bands: BandThresholds {
            weak: Rational::new(1, 2),
            moderate: Rational::from_integer(3),
            strong: Rational::from_integer(10),
        },
        lower_tail: Rational::new(1, 10),
        decimal_places: 4,
        quantile_series_terms: 4_096,
        ceilings: ResourceCeilings {
            members: 200_000,
            atoms: 2_000_000,
            edges: 2_000_000,
            seed_groups: 64,
        },
    }
}

/// The built-in parameter set, admitted by the same checks a release's set passes.
#[derive(Debug)]
pub(crate) struct TrustDefaults {
    pub parameters: TrustParameters,
    /// `sha256:` digest of the parameter set's JSON bytes, as for a release.
    pub parameter_digest: String,
    pub decay_bucket_seconds: Option<u64>,
}

static TRUST_DEFAULTS: std::sync::LazyLock<Result<TrustDefaults, TrustReleaseError>> =
    std::sync::LazyLock::new(|| {
        let set = default_parameter_set();
        if !set.area_mapping.is_empty() || set.clip_cap < set.restart {
            return Err(bound("the built-in parameter set cannot serve both views"));
        }
        let bytes = serde_json::to_vec(&set)
            .map_err(|error| TrustReleaseError::Serialization(error.to_string()))?;
        let decay_bucket_seconds = smallest_decay_bucket(&set);
        let parameters = set
            .validate()
            .map_err(|error| TrustReleaseError::Parameters(error.to_string()))?;
        Ok(TrustDefaults {
            parameters,
            parameter_digest: digest(&bytes),
            decay_bucket_seconds,
        })
    });

/// The admitted built-in parameter set; the service refuses start when it does not admit.
pub(crate) fn trust_defaults() -> Result<&'static TrustDefaults, TrustReleaseError> {
    TRUST_DEFAULTS.as_ref().map_err(Clone::clone)
}

/// What one (application, context) is served under: its configured release, or the defaults.
#[derive(Debug)]
pub(crate) enum TrustGovernance {
    Release(Arc<AdmittedTrustRelease>),
    Defaults {
        defaults: &'static TrustDefaults,
        /// The platform handle as the one anchor, group [`PLATFORM_ANCHOR_GROUP`], weight 1.
        anchors: Vec<TrustReleaseAnchor>,
    },
}

impl TrustGovernance {
    /// The defaults with `platform` as the one anchor and the one verifier.
    pub(crate) fn defaults(platform: MembershipHandle) -> Result<Self, TrustReleaseError> {
        Ok(Self::Defaults {
            defaults: trust_defaults()?,
            anchors: vec![TrustReleaseAnchor {
                membership_handle: platform,
                anchor_group: SeedGroupId::new(PLATFORM_ANCHOR_GROUP)
                    .map_err(|error| bound(error.to_string()))?,
                raw_weight: Rational::one(),
            }],
        })
    }

    /// Tells the cache entries of one governance from another's: the release's content
    /// digest, or the defaults' version id (a digest never equals it).
    pub(crate) fn key(&self) -> &str {
        match self {
            Self::Release(release) => &release.release.content_digest,
            Self::Defaults { .. } => TRUST_DEFAULTS_ID,
        }
    }

    pub(crate) fn release(&self) -> Option<&Arc<AdmittedTrustRelease>> {
        match self {
            Self::Release(release) => Some(release),
            Self::Defaults { .. } => None,
        }
    }

    pub(crate) fn parameters(&self) -> &TrustParameters {
        match self {
            Self::Release(release) => &release.parameters,
            Self::Defaults { defaults, .. } => &defaults.parameters,
        }
    }

    pub(crate) fn parameter_digest(&self) -> &str {
        match self {
            Self::Release(release) => &release.parameter_digest,
            Self::Defaults { defaults, .. } => &defaults.parameter_digest,
        }
    }

    pub(crate) fn decay_bucket_seconds(&self) -> Option<u64> {
        match self {
            Self::Release(release) => release.decay_bucket_seconds,
            Self::Defaults { defaults, .. } => defaults.decay_bucket_seconds,
        }
    }

    pub(crate) fn anchors(&self) -> &[TrustReleaseAnchor] {
        match self {
            Self::Release(release) => &release.release.content.anchors,
            Self::Defaults { anchors, .. } => anchors,
        }
    }

    pub(crate) fn anchor_handles(&self) -> Vec<&MembershipHandle> {
        self.anchors()
            .iter()
            .map(|anchor| &anchor.membership_handle)
            .collect()
    }

    /// The release's verifiers (its anchors when it names none); under the defaults, the
    /// platform handle.
    pub(crate) fn verifier_handles(&self) -> Vec<&MembershipHandle> {
        match self {
            Self::Release(release) => release.release.content.verifier_handles(),
            Self::Defaults { .. } => self.anchor_handles(),
        }
    }
}

fn smallest_decay_bucket(set: &TrustParameterSet) -> Option<u64> {
    EvidenceClass::ALL
        .iter()
        .map(|class| set.time_decay.get(*class))
        .chain(std::iter::once(&set.endorsement_decay))
        .filter_map(|decay| match decay {
            TimeDecay::Disabled => None,
            TimeDecay::Retention { bucket_seconds, .. } => Some(*bucket_seconds),
        })
        .min()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::trust_opinion::tests_support::{parameter_set, release_content, sign_release};
    use ed25519_dalek::SigningKey;

    fn keys(governor: &SigningKey) -> EvidenceKeyRegistry {
        let mut keys = EvidenceKeyRegistry::new();
        keys.establish_continuity_governor(
            TenantId::new("tenant-release").unwrap(),
            governor.verifying_key().to_bytes(),
        )
        .unwrap();
        keys
    }

    fn content() -> TrustReleaseContent {
        release_content(
            "tenant-release",
            "application-release",
            "context-release",
            &[&"a".repeat(32)],
            parameter_set(),
            (100, 200),
        )
    }

    #[test]
    fn a_signed_release_admits_with_its_digests() {
        let governor = SigningKey::from_bytes(&[7; 32]);
        let release = sign_release(content(), &governor);
        let admitted = AdmittedTrustRelease::admit(release.clone(), &keys(&governor)).unwrap();
        assert_eq!(
            admitted.parameter_digest,
            digest(&serde_json::to_vec(&release.content.parameters).unwrap())
        );
        assert_eq!(admitted.decay_bucket_seconds, None);
        assert!(!admitted.in_effect(99));
        assert!(admitted.in_effect(100));
        assert!(admitted.in_effect(199));
        assert!(!admitted.in_effect(200));
    }

    #[test]
    fn a_release_signed_by_another_key_is_refused() {
        let governor = SigningKey::from_bytes(&[7; 32]);
        let release = sign_release(content(), &SigningKey::from_bytes(&[8; 32]));
        assert_eq!(
            AdmittedTrustRelease::admit(release, &keys(&governor)).unwrap_err(),
            TrustReleaseError::Unauthenticated
        );
    }

    #[test]
    fn a_release_whose_content_changed_after_signing_is_refused() {
        let governor = SigningKey::from_bytes(&[7; 32]);
        let mut release = sign_release(content(), &governor);
        release.content.expires_at_unix_seconds += 1;
        assert_eq!(
            AdmittedTrustRelease::admit(release.clone(), &keys(&governor)).unwrap_err(),
            TrustReleaseError::DigestMismatch
        );
        release.content_digest = digest(&release.content.signed_bytes().unwrap());
        assert_eq!(
            AdmittedTrustRelease::admit(release, &keys(&governor)).unwrap_err(),
            TrustReleaseError::Unauthenticated
        );
    }

    #[test]
    fn content_checks_refuse_what_could_never_serve() {
        let mut reversed = content();
        reversed.expires_at_unix_seconds = reversed.effective_at_unix_seconds;
        assert!(matches!(reversed.check(), Err(TrustReleaseError::Bound(_))));

        let mut no_anchor = content();
        no_anchor.anchors.clear();
        assert!(matches!(
            no_anchor.check(),
            Err(TrustReleaseError::Bound(_))
        ));

        let mut twice = content();
        twice.anchors.push(twice.anchors[0].clone());
        assert!(matches!(twice.check(), Err(TrustReleaseError::Bound(_))));

        let mut zero = content();
        zero.anchors[0].raw_weight = Rational::zero();
        assert!(matches!(zero.check(), Err(TrustReleaseError::Bound(_))));

        let mut clipped = content();
        clipped.parameters.clip_cap = Rational::new(1, 4);
        assert!(matches!(clipped.check(), Err(TrustReleaseError::Bound(_))));

        let mut mapped = content();
        mapped
            .parameters
            .area_mapping
            .push(ratahq_engine::trust::parameters::AreaMapping {
                from: ratahq_engine::trust::signal::AreaId::new("other").unwrap(),
                to: ratahq_engine::trust::signal::AreaId::new("this").unwrap(),
                factor: Rational::new(1, 2),
            });
        assert!(mapped.check().is_ok(), "bounded 1-hop area_mapping admits");

        // Cyclic area_mapping is refused.
        let mut cyclic = mapped.clone();
        cyclic
            .parameters
            .area_mapping
            .push(ratahq_engine::trust::parameters::AreaMapping {
                from: ratahq_engine::trust::signal::AreaId::new("this").unwrap(),
                to: ratahq_engine::trust::signal::AreaId::new("other").unwrap(),
                factor: Rational::new(1, 2),
            });
        assert!(matches!(cyclic.check(), Err(TrustReleaseError::Bound(_))));

        // Exceeding MAX_AREA_MAPPING_HOPS (3-hop chain) is refused.
        let mut deep = mapped;
        deep.parameters
            .area_mapping
            .push(ratahq_engine::trust::parameters::AreaMapping {
                from: ratahq_engine::trust::signal::AreaId::new("this").unwrap(),
                to: ratahq_engine::trust::signal::AreaId::new("third").unwrap(),
                factor: Rational::new(1, 2),
            });
        deep.parameters
            .area_mapping
            .push(ratahq_engine::trust::parameters::AreaMapping {
                from: ratahq_engine::trust::signal::AreaId::new("third").unwrap(),
                to: ratahq_engine::trust::signal::AreaId::new("fourth").unwrap(),
                factor: Rational::new(1, 2),
            });
        assert!(matches!(deep.check(), Err(TrustReleaseError::Bound(_))));

        let mut inadmissible = content();
        inadmissible.parameters.depth = 0;
        assert!(matches!(
            inadmissible.check(),
            Err(TrustReleaseError::Parameters(_))
        ));
    }

    #[test]
    fn verifiers_default_to_the_anchors_and_are_checked_when_named() {
        let anchors = content();
        assert_eq!(anchors.verifier_handles(), anchors.anchor_handles());
        let bytes = String::from_utf8(anchors.signed_bytes().unwrap()).unwrap();
        assert!(
            !bytes.contains("verifiers"),
            "absent verifiers sign the bytes of a release without the field"
        );

        let mut named = content();
        let verifier = MembershipHandle::new("b".repeat(32)).unwrap();
        named.verifiers = Some(vec![verifier.clone()]);
        assert_eq!(named.verifier_handles(), vec![&verifier]);
        named.check().unwrap();

        let mut empty = content();
        empty.verifiers = Some(Vec::new());
        assert!(matches!(empty.check(), Err(TrustReleaseError::Bound(_))));
        let mut twice = content();
        twice.verifiers = Some(vec![verifier.clone(), verifier]);
        assert!(matches!(twice.check(), Err(TrustReleaseError::Bound(_))));
    }

    #[test]
    fn release_content_parsing_stays_strict() {
        let mut value = serde_json::to_value(content()).unwrap();
        value["verifiers"] = serde_json::json!(["b".repeat(32)]);
        let parsed: TrustReleaseContent = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(parsed.verifiers.unwrap().len(), 1);
        value["verifier"] = serde_json::json!(["c".repeat(32)]);
        assert!(serde_json::from_value::<TrustReleaseContent>(value).is_err());
    }

    /// The digest of `ratahq-trust-defaults/1`, computed outside Rust from the design §4 table
    /// (`json.dumps` of the same fields, compact, in declaration order). A silent edit of any
    /// default value fails here; a deliberate change is a new version id and a new pin.
    const TRUST_DEFAULTS_DIGEST: &str =
        "sha256:d72131c852ac5d05b8e4e0516a3569709bd473fd1c177007b8e72c4766ee95f8";

    #[test]
    fn the_built_in_defaults_are_the_design_table_and_their_digest_is_pinned() {
        let defaults = trust_defaults().unwrap();
        assert_eq!(defaults.parameter_digest, TRUST_DEFAULTS_DIGEST);
        assert_eq!(
            defaults.parameter_digest,
            digest(&serde_json::to_vec(defaults.parameters.set()).unwrap())
        );
        assert_eq!(defaults.decay_bucket_seconds, Some(2_592_000));
        let set = defaults.parameters.set();
        assert_eq!(set.restart, Rational::new(1, 4));
        assert_eq!(set.depth, 3);
        assert_eq!(set.judge_prior, Rational::new(1, 4));
        assert_eq!(set.class_weights.interaction, Rational::new(1, 20));
        assert_eq!(set.pair_cap, Rational::from_integer(5));
        assert_eq!(set.budgets.common_control, Rational::new(1, 2));
        assert_eq!(set.publication_floor, Rational::new(1, 4));
        assert_eq!(set.bands.strong, Rational::from_integer(10));
        assert_eq!(set.lower_tail, Rational::new(1, 10));
        assert_eq!(
            set.time_decay.interaction,
            TimeDecay::Retention {
                retention: Rational::new(3, 4),
                bucket_seconds: 2_592_000
            }
        );
        assert_eq!(TRUST_DEFAULTS_ID, "ratahq-trust-defaults/1");
    }

    #[test]
    fn default_governance_anchors_and_verifies_at_the_platform_handle_alone() {
        let platform = MembershipHandle::new("f".repeat(32)).unwrap();
        let governance = TrustGovernance::defaults(platform.clone()).unwrap();
        assert_eq!(governance.key(), TRUST_DEFAULTS_ID);
        assert!(governance.release().is_none());
        assert_eq!(governance.anchor_handles(), vec![&platform]);
        assert_eq!(governance.verifier_handles(), vec![&platform]);
        let anchor = &governance.anchors()[0];
        assert_eq!(anchor.anchor_group.as_str(), PLATFORM_ANCHOR_GROUP);
        assert_eq!(anchor.raw_weight, Rational::one());
        assert_eq!(governance.parameter_digest(), TRUST_DEFAULTS_DIGEST);

        let governor = SigningKey::from_bytes(&[7; 32]);
        let release =
            AdmittedTrustRelease::admit(sign_release(content(), &governor), &keys(&governor))
                .unwrap();
        let digest = release.release.content_digest.clone();
        let governance = TrustGovernance::Release(Arc::new(release));
        assert_eq!(governance.key(), digest);
        assert_ne!(governance.key(), TRUST_DEFAULTS_ID);
    }

    #[test]
    fn the_smallest_enabled_decay_bucket_quantises_serving_time() {
        let mut set = parameter_set();
        set.time_decay.vouch = TimeDecay::Retention {
            retention: Rational::new(1, 2),
            bucket_seconds: 600,
        };
        set.endorsement_decay = TimeDecay::Retention {
            retention: Rational::new(1, 2),
            bucket_seconds: 60,
        };
        assert_eq!(smallest_decay_bucket(&set), Some(60));
        assert_eq!(smallest_decay_bucket(&parameter_set()), None);
    }
}
