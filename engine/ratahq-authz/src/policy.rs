//! Versioned, immutable policy sets and the policy administration point.
//!
//! A policy set is scoped to exactly one application and to exactly one version. Activation
//! is explicit and forward-only; content is frozen at activation and content-addressed, so a
//! set that is read back from a store and no longer matches its own digest is refused rather
//! than evaluated. Retirement leaves an application with no active policy, and no active
//! policy denies everything — silence is never a permit.
//!
//! # One trusted construction path
//!
//! A policy set confers authority: a rule in it is what turns a request into a permit. Under
//! this crate's governing rule, such a type has exactly one trusted construction path and does
//! **not** derive public `Deserialize`, because deriving it would make untrusted bytes a second
//! construction path that skips every check the first one performs.
//!
//! So [`PolicySet`], [`ActivatedPolicySet`], [`ApplicationPolicyHistory`] and [`PolicyRegistry`]
//! are `Serialize`-only. Stored bytes come back through [`PolicyRegistry::restore`], which
//! decodes into private wire structs and then re-checks every invariant the live constructors
//! enforce before anything becomes usable:
//!
//! - keyed collections decode through [`crate::wire::entries`], so a repeated rule identifier,
//!   version, or application survives decoding instead of silently collapsing to its last
//!   occurrence (see that module for why decoding straight into a `BTreeMap` is unsafe here);
//! - a repeated or misfiled rule identifier refuses the set, exactly as [`PolicySet::new`] does;
//! - placement is re-verified by [`PolicyRegistry::verify_placement`].
//!
//! Content integrity is deliberately *not* a restore-time refusal: it is re-checked on every
//! evaluation and every delegation grant instead, so a set whose bytes no longer match its
//! digest produces an auditable per-decision deny naming the version that failed, rather than
//! an unexplained refusal to start. Such a set can never confer authority, so it never reaches
//! a live authority position either way.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    digest::digest_of_value,
    domain::{
        ActionId, ActorId, ApplicationId, ObligationId, PolicySetId, PolicyVersion, PurposeId,
        ResourceClass, ResourceInstance, RuleId,
    },
    error::AuthzError,
    wire,
};

/// How far below `u64::MAX` the activation ceiling sits.
///
/// This band keeps activated versions off the cache's saturated policy-version axis (`u64::MAX`).
/// It does **not** leave a successor after [`POLICY_VERSION_LAST_ORDINARY`]: that value is still
/// a terminal ordinary version in a finite strictly ordered domain. Lowering this constant by
/// one merely moves the same lockout; continued rotation after exhaustion requires a new
/// versioned authority (a new snapshot/schema generation), not a smaller ceiling on the same u64.
pub const POLICY_VERSION_HEADROOM: u64 = 1024;

/// The activation ceiling: activation is refused **at or above** this version.
///
/// The last ordinary activatable version is [`POLICY_VERSION_LAST_ORDINARY`]. Installing it
/// exhausts the domain: every successor is at or above this ceiling and is refused. The
/// exclusive boundary still matters for a premature jump *into* the forbidden band before the
/// last ordinary version has been used — that is [`crate::error::AuthzError::PolicyVersionAtCeiling`], not
/// a promise that `ceiling - 1` leaves future rotation room.
///
/// Activating near `u64::MAX` is a self-inflicted denial of service on the cache axis: a
/// saturated freshness axis is never-fresh, so every lookup would evict and re-evaluate.
/// Versions in this band are refused with a typed error rather than accepted as an operator's
/// prerogative.
pub const POLICY_VERSION_ACTIVATION_CEILING: PolicyVersion =
    PolicyVersion(u64::MAX - POLICY_VERSION_HEADROOM);

/// The last version this u64 policy-version domain can activate.
///
/// After this version is in history, the next activation is
/// [`crate::error::AuthzError::PolicyVersionDomainExhausted`]. Retirement of this version leaves
/// the application with no activatable successor in this domain.
pub const POLICY_VERSION_LAST_ORDINARY: PolicyVersion =
    PolicyVersion(u64::MAX - POLICY_VERSION_HEADROOM - 1);

/// What a rule does when it matches.
///
/// Prohibitions are evaluated before permissions and cannot be overridden, so a lower
/// authority can narrow a higher one but never widen it.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleEffect {
    Permit,
    Prohibit,
}

/// Which instances of a resource class a rule reaches.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields, tag = "scope", rename_all = "kebab-case")]
pub enum ResourceScope {
    /// Every instance of the rule's resource class, present and future.
    AnyInstance,
    /// Exactly one named instance.
    Instance { instance: ResourceInstance },
}

impl ResourceScope {
    /// Does this scope cover `instance`?
    pub fn covers_instance(&self, instance: &ResourceInstance) -> bool {
        match self {
            ResourceScope::AnyInstance => true,
            ResourceScope::Instance { instance: named } => named == instance,
        }
    }

    /// Is `self` no broader than `other`? Used to prove a delegation narrows its parent.
    pub fn is_within(&self, other: &ResourceScope) -> bool {
        match (self, other) {
            (_, ResourceScope::AnyInstance) => true,
            (ResourceScope::AnyInstance, ResourceScope::Instance { .. }) => false,
            (
                ResourceScope::Instance { instance: mine },
                ResourceScope::Instance { instance: theirs },
            ) => mine == theirs,
        }
    }
}

/// One rule. Every dimension is required: an omitted dimension is not a wildcard, so there is
/// no way to write a rule that matches "any purpose" or "any action" by leaving a field out.
/// The only breadth a rule can express is [`ResourceScope::AnyInstance`], and that breadth is
/// written down explicitly.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyRule {
    pub rule: RuleId,
    pub effect: RuleEffect,
    pub actor: ActorId,
    pub application: ApplicationId,
    pub resource_class: ResourceClass,
    pub resource_scope: ResourceScope,
    pub action: ActionId,
    pub purpose: PurposeId,
    /// Obligations the enforcement point must discharge. Empty is allowed and means the
    /// permit carries none — not that obligations were unknown.
    pub obligations: BTreeSet<ObligationId>,
}

/// A drafted policy set, before activation. Construction validates internal consistency; a
/// set that cannot be evaluated honestly never becomes activatable.
///
/// Deliberately **not** `Deserialize`: see this module's "one trusted construction path". The
/// only ways to obtain one are [`PolicySet::new`] and, from stored bytes,
/// [`PolicyRegistry::restore`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PolicySet {
    pub policy_set: PolicySetId,
    pub application: ApplicationId,
    pub version: PolicyVersion,
    pub rules: BTreeMap<RuleId, PolicyRule>,
}

impl PolicySet {
    /// Build a set from its rules, refusing an empty set, a rule filed under the wrong key,
    /// or a rule scoped to another application.
    pub fn new(
        policy_set: PolicySetId,
        application: ApplicationId,
        version: PolicyVersion,
        rules: impl IntoIterator<Item = PolicyRule>,
    ) -> Result<Self, AuthzError> {
        let mut indexed = BTreeMap::new();
        for rule in rules {
            if rule.application != application {
                return Err(AuthzError::PolicyRuleApplicationMismatch {
                    rule: rule.rule.to_string(),
                    expected: application.to_string(),
                    found: rule.application.to_string(),
                });
            }
            // A duplicate identifier must never silently win by insertion order: overwriting
            // would let a second rule (say a permit) replace the first (say a prohibition). The
            // set is refused instead.
            if indexed.contains_key(&rule.rule) {
                return Err(AuthzError::DuplicateRuleId {
                    rule: rule.rule.to_string(),
                });
            }
            indexed.insert(rule.rule.clone(), rule);
        }
        let set = Self {
            policy_set,
            application,
            version,
            rules: indexed,
        };
        set.validate()?;
        Ok(set)
    }

    fn validate(&self) -> Result<(), AuthzError> {
        if self.rules.is_empty() {
            return Err(AuthzError::EmptyPolicySet {
                policy_set: self.policy_set.to_string(),
                application: self.application.to_string(),
            });
        }
        for (key, rule) in &self.rules {
            if key != &rule.rule {
                return Err(AuthzError::PolicyRuleKeyMismatch {
                    key: key.to_string(),
                    rule: rule.rule.to_string(),
                });
            }
            if rule.application != self.application {
                return Err(AuthzError::PolicyRuleApplicationMismatch {
                    rule: rule.rule.to_string(),
                    expected: self.application.to_string(),
                    found: rule.application.to_string(),
                });
            }
        }
        Ok(())
    }
}

/// The wire form of a [`PolicySet`]. Private to the crate: it exists only so stored bytes have
/// somewhere to land *before* they are checked, and it can never be handed out as a policy set.
///
/// `rules` decodes through [`wire::entries`], so a JSON object repeating a rule identifier
/// arrives here with both occurrences intact. That is the whole point: decoding into a
/// `BTreeMap` would keep only the last one, so a prohibition followed by a same-identifier
/// permit would already have become a permit before any check could run.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PolicySetWire {
    policy_set: PolicySetId,
    application: ApplicationId,
    version: PolicyVersion,
    #[serde(deserialize_with = "wire::entries")]
    rules: Vec<(RuleId, PolicyRule)>,
}

impl PolicySetWire {
    /// Re-check every invariant [`PolicySet::new`] enforces, plus the key/identifier agreement
    /// that only a stored set can violate, and only then produce a usable policy set.
    pub(crate) fn accept(self) -> Result<PolicySet, AuthzError> {
        let mut seen: BTreeSet<RuleId> = BTreeSet::new();
        let mut rules = Vec::with_capacity(self.rules.len());
        for (key, rule) in self.rules {
            if key != rule.rule {
                return Err(AuthzError::PolicyRuleKeyMismatch {
                    key: key.to_string(),
                    rule: rule.rule.to_string(),
                });
            }
            if !seen.insert(key.clone()) {
                return Err(AuthzError::DuplicateRuleId {
                    rule: key.to_string(),
                });
            }
            rules.push(rule);
        }
        PolicySet::new(self.policy_set, self.application, self.version, rules)
    }
}

/// An activated, immutable policy set together with the digest of its own content.
///
/// The digest exists because a set read back from a store, a queue, or a replica can arrive
/// corrupted or tampered with. [`Self::verify_integrity`] is re-checked on *every* evaluation,
/// not only at activation, and a mismatch produces a deny — never a panic, and never a fallback
/// to some other version.
///
/// Not `Deserialize`: stored bytes reach this type only through [`PolicyRegistry::restore`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ActivatedPolicySet {
    pub set: PolicySet,
    /// `sha256:<hex>` over the canonical JSON bytes of [`Self::set`].
    pub content_digest: String,
}

impl ActivatedPolicySet {
    /// Freeze a validated set and content-address it.
    pub fn activate(set: PolicySet) -> Result<Self, AuthzError> {
        set.validate()?;
        let content_digest = digest_of_value(&set)?;
        Ok(Self {
            set,
            content_digest,
        })
    }

    /// Recompute the digest and compare, then re-run structural validation. Any failure is
    /// an integrity failure; the set is unusable.
    pub fn verify_integrity(&self) -> Result<(), AuthzError> {
        let recomputed = digest_of_value(&self.set)?;
        if recomputed != self.content_digest {
            return Err(AuthzError::PolicyIntegrityMismatch {
                declared: self.content_digest.clone(),
                recomputed,
            });
        }
        self.set.validate()
    }

    pub fn version(&self) -> PolicyVersion {
        self.set.version
    }

    pub fn policy_set(&self) -> &PolicySetId {
        &self.set.policy_set
    }
}

/// The wire form of an [`ActivatedPolicySet`].
///
/// The declared digest is carried through unverified *on purpose*: integrity is re-checked at
/// every evaluation and every delegation grant, where a mismatch becomes an auditable deny that
/// names the version it could not evaluate. Refusing here instead would replace that record
/// with a process that will not start.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActivatedPolicySetWire {
    set: PolicySetWire,
    content_digest: String,
}

impl ActivatedPolicySetWire {
    fn accept(self) -> Result<ActivatedPolicySet, AuthzError> {
        Ok(ActivatedPolicySet {
            set: self.set.accept()?,
            content_digest: self.content_digest,
        })
    }
}

/// One application's policy history: every version ever activated, which one is active now,
/// and which have been retired.
///
/// Not `Deserialize`: stored bytes reach it only through [`PolicyRegistry::restore`].
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct ApplicationPolicyHistory {
    pub versions: BTreeMap<PolicyVersion, ActivatedPolicySet>,
    pub active: Option<PolicyVersion>,
    pub retired: BTreeSet<PolicyVersion>,
}

/// The wire form of an [`ApplicationPolicyHistory`]. `versions` preserves repeated keys so a
/// stored history cannot file two different sets under one version number and have the second
/// silently win.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplicationPolicyHistoryWire {
    #[serde(deserialize_with = "wire::entries")]
    versions: Vec<(PolicyVersion, ActivatedPolicySetWire)>,
    active: Option<PolicyVersion>,
    retired: BTreeSet<PolicyVersion>,
}

impl ApplicationPolicyHistoryWire {
    fn accept(self, application: &ApplicationId) -> Result<ApplicationPolicyHistory, AuthzError> {
        let mut versions = BTreeMap::new();
        for (version, set) in self.versions {
            if versions.contains_key(&version) {
                return Err(AuthzError::PolicyRegistryPlacementMismatch {
                    application: application.to_string(),
                    detail: format!("version {} is declared more than once", version.value()),
                });
            }
            versions.insert(version, set.accept()?);
        }
        Ok(ApplicationPolicyHistory {
            versions,
            active: self.active,
            retired: self.retired,
        })
    }
}

/// The policy administration point.
///
/// It holds activated versions per application. It performs no authorization of its own
/// callers: who may activate or retire a policy is an administrative-access question that
/// this wave does not answer (see the crate documentation's limitations).
///
/// Not `Deserialize`. The only construction paths are [`PolicyRegistry::new`] plus
/// [`PolicyRegistry::activate`], and [`PolicyRegistry::restore`] for stored bytes.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct PolicyRegistry {
    applications: BTreeMap<ApplicationId, ApplicationPolicyHistory>,
}

/// The wire form of a [`PolicyRegistry`]. `applications` preserves repeated keys so one
/// application cannot appear twice with the second history silently winning.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyRegistryWire {
    #[serde(deserialize_with = "wire::entries")]
    applications: Vec<(ApplicationId, ApplicationPolicyHistoryWire)>,
}

impl PolicyRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuild a registry from the canonical JSON bytes of a stored one.
    ///
    /// This is the *only* way stored bytes become a policy registry, and it is a validating
    /// constructor, not a decode: it refuses a repeated application, a repeated version, a
    /// repeated or misfiled rule identifier, an empty or cross-application rule set, and any
    /// placement the live administration point could not have produced.
    pub fn restore(stored: &str) -> Result<Self, AuthzError> {
        let wire: PolicyRegistryWire =
            serde_json::from_str(stored).map_err(|error| AuthzError::RestoreDecode {
                artifact: "policy registry",
                reason: error.to_string(),
            })?;
        let mut applications = BTreeMap::new();
        for (application, history) in wire.applications {
            if applications.contains_key(&application) {
                return Err(AuthzError::PolicyRegistryPlacementMismatch {
                    application: application.to_string(),
                    detail: "application is declared more than once".to_owned(),
                });
            }
            let history = history.accept(&application)?;
            applications.insert(application, history);
        }
        let registry = Self { applications };
        registry.verify_placement()?;
        Ok(registry)
    }

    /// Activate a set. The version must exceed every version already activated for that
    /// application, which makes activation forward-only and makes a retired version
    /// permanently retired: it can never become active again.
    ///
    /// The previously active version, if any, becomes retired in the same operation.
    pub fn activate(&mut self, set: PolicySet) -> Result<PolicyVersion, AuthzError> {
        let application = set.application.clone();
        let version = set.version;
        let history = self.applications.entry(application.clone()).or_default();
        if history.versions.contains_key(&version) {
            return Err(AuthzError::PolicyVersionAlreadyActivated {
                application: application.to_string(),
                version: version.value(),
            });
        }
        if let Some(highest) = history.versions.keys().next_back().copied() {
            // The last ordinary version is terminal. A successor does not exist below the
            // ceiling; this is exhaustion, not "headroom that failed to save us."
            if highest >= POLICY_VERSION_LAST_ORDINARY {
                return Err(AuthzError::PolicyVersionDomainExhausted {
                    application: application.to_string(),
                    highest: highest.value(),
                    last_ordinary: POLICY_VERSION_LAST_ORDINARY.value(),
                });
            }
            if version <= highest {
                return Err(AuthzError::PolicyVersionNotIncreasing {
                    application: application.to_string(),
                    proposed: version.value(),
                    highest: highest.value(),
                });
            }
        }
        // A premature jump into the forbidden band, while ordinary successors still exist,
        // is still refused. This is not a rotation safeguard after last-ordinary installation.
        if version >= POLICY_VERSION_ACTIVATION_CEILING {
            return Err(AuthzError::PolicyVersionAtCeiling {
                application: application.to_string(),
                proposed: version.value(),
                ceiling: POLICY_VERSION_ACTIVATION_CEILING.value(),
            });
        }
        let activated = ActivatedPolicySet::activate(set)?;
        if let Some(previous) = history.active.replace(version) {
            history.retired.insert(previous);
        }
        history.versions.insert(version, activated);
        Ok(version)
    }

    /// Retire the application's active version. The application is then left with no active
    /// policy, and every decision for it denies with `policy-absent` until a strictly higher
    /// version is activated.
    pub fn retire(
        &mut self,
        application: &ApplicationId,
        version: PolicyVersion,
    ) -> Result<(), AuthzError> {
        let history = self.applications.get_mut(application).ok_or_else(|| {
            AuthzError::UnknownApplication {
                application: application.to_string(),
            }
        })?;
        if history.active != Some(version) {
            return Err(AuthzError::RetireVersionNotActive {
                application: application.to_string(),
                version: version.value(),
            });
        }
        history.active = None;
        history.retired.insert(version);
        Ok(())
    }

    /// The application's currently active set, if it has one.
    pub fn active(&self, application: &ApplicationId) -> Option<&ActivatedPolicySet> {
        let history = self.applications.get(application)?;
        let version = history.active?;
        history.versions.get(&version)
    }

    pub fn active_version(&self, application: &ApplicationId) -> Option<PolicyVersion> {
        self.applications.get(application)?.active
    }

    /// Has this application ever activated this version? Used to tell "retired" apart from
    /// "never existed", which are different deny reasons.
    pub fn is_known_version(&self, application: &ApplicationId, version: PolicyVersion) -> bool {
        self.applications
            .get(application)
            .is_some_and(|history| history.versions.contains_key(&version))
    }

    pub fn history(&self, application: &ApplicationId) -> Option<&ApplicationPolicyHistory> {
        self.applications.get(application)
    }

    /// The digest of the application's active set, for the event log.
    pub fn active_digest(&self, application: &ApplicationId) -> Option<&str> {
        self.active(application)
            .map(|set| set.content_digest.as_str())
    }

    /// Re-verify that a restored registry's placement is internally consistent, before it is
    /// trusted to answer decisions.
    ///
    /// A registry read back from a store is untrusted structure: the outer map keys, the active
    /// pointer, and the retired set are all deserialized, and nothing outside this check binds
    /// them to the versioned sets they index. For every application it verifies that
    ///
    /// - each activated set is filed under the version it declares (`set.version == key`), so a
    ///   set cannot be relocated under another version number;
    /// - the active pointer, if any, names a version the registry actually holds;
    /// - every retired version names one the registry actually holds; and
    /// - no version is both active and retired.
    ///
    /// Content integrity (a set whose bytes no longer match its declared digest) is a separate,
    /// stronger check that [`ActivatedPolicySet::verify_integrity`] re-runs on every evaluation
    /// and every delegation grant; this method is only about placement, the invariant the rest
    /// of the crate assumes and that deserialization alone does not guarantee.
    pub fn verify_placement(&self) -> Result<(), AuthzError> {
        for (application, history) in &self.applications {
            let mismatch = |detail: String| {
                Err(AuthzError::PolicyRegistryPlacementMismatch {
                    application: application.to_string(),
                    detail,
                })
            };
            for (key, set) in &history.versions {
                if set.version() != *key {
                    return mismatch(format!(
                        "set declaring version {} is filed under version {}",
                        set.version().value(),
                        key.value()
                    ));
                }
                // The live administration point refuses the ceiling, so a stored registry that
                // holds a version above it did not come from one.
                if *key >= POLICY_VERSION_ACTIVATION_CEILING {
                    return mismatch(format!(
                        "version {} is at or above the activation ceiling {}",
                        key.value(),
                        POLICY_VERSION_ACTIVATION_CEILING.value()
                    ));
                }
            }
            if let Some(active) = history.active
                && !history.versions.contains_key(&active)
            {
                return mismatch(format!(
                    "active pointer names version {} the registry does not hold",
                    active.value()
                ));
            }
            for retired in &history.retired {
                if !history.versions.contains_key(retired) {
                    return mismatch(format!(
                        "retired set names version {} the registry does not hold",
                        retired.value()
                    ));
                }
                if history.active == Some(*retired) {
                    return mismatch(format!(
                        "version {} is both active and retired",
                        retired.value()
                    ));
                }
            }
        }
        Ok(())
    }
}
