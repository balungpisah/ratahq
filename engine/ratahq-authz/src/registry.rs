//! The policy information point.
//!
//! It supplies the authoritative facts a decision is built from: which actors exist and how
//! certain their identity is, which application belongs to which tenant, which resource
//! classes and instances exist, which actions and purposes are governed, and the current
//! context epoch.
//!
//! It is deliberately a *lookup*, not a search. There is no listing method, no prefix query,
//! and no "does anything like this exist" probe, because an enumeration surface would leak
//! existence to a caller that has not been permitted anything. Every lookup answers exactly
//! one asked-about identifier.
//!
//! The policy engine is not the source of truth for identity: an actor's certainty lives
//! here, and a request that asserts a different certainty than this registry holds is denied
//! rather than reconciled.
//!
//! # One trusted construction path
//!
//! This registry *confers* authority even though it holds no rules: an actor only reaches a
//! protected action when this registry says its certainty is `canonical`, and an application is
//! only reachable by the tenant this registry says owns it. Deriving `Deserialize` on it would
//! therefore let untrusted bytes promote an actor to canonical, or move an application to
//! another tenant, without passing any of the transitions that are supposed to be the only way
//! those facts change. It is `Serialize`-only, and stored bytes come back through
//! [`ContextRegistry::restore`], which re-checks that every record is filed under its own
//! identifier, that no key is repeated, and that the context epoch is one this crate produces.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        ActionId, ActorId, ApplicationId, ContextEpoch, IdentityCertainty, PurposeId,
        ResourceClass, ResourceInstance, TenantId,
    },
    error::AuthzError,
    wire,
};

/// One actor as the identity system currently sees it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ActorRecord {
    pub actor: ActorId,
    pub certainty: IdentityCertainty,
}

/// The wire form of an [`ActorRecord`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ActorRecordWire {
    actor: ActorId,
    certainty: IdentityCertainty,
}

/// The authoritative fact source for a decision.
///
/// Not `Deserialize`; see this module's "one trusted construction path".
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ContextRegistry {
    actors: BTreeMap<ActorId, ActorRecord>,
    applications: BTreeMap<ApplicationId, TenantId>,
    resources: BTreeMap<ResourceClass, BTreeSet<ResourceInstance>>,
    actions: BTreeSet<ActionId>,
    purposes: BTreeSet<PurposeId>,
    context_epoch: ContextEpoch,
}

/// The wire form of a [`ContextRegistry`]. Every keyed collection preserves repeated keys, so a
/// stored registry cannot name one actor twice and have the second — say, a canonical record
/// shadowing a retired one — silently win.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContextRegistryWire {
    #[serde(deserialize_with = "wire::entries")]
    actors: Vec<(ActorId, ActorRecordWire)>,
    #[serde(deserialize_with = "wire::entries")]
    applications: Vec<(ApplicationId, TenantId)>,
    #[serde(deserialize_with = "wire::entries")]
    resources: Vec<(ResourceClass, BTreeSet<ResourceInstance>)>,
    actions: BTreeSet<ActionId>,
    purposes: BTreeSet<PurposeId>,
    context_epoch: ContextEpoch,
}

/// `Default` is written by hand rather than derived so that [`ContextRegistry::new`] is the one
/// construction path. A derived `Default` would produce context epoch 0, a genesis position this
/// crate never issues, and [`ContextRegistry::restore`] refuses.
impl Default for ContextRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ContextRegistry {
    /// A registry that knows nothing. Every decision against it denies, which is the correct
    /// starting state: an empty fact source is not an empty policy question, it is a fact
    /// source that cannot answer one.
    pub fn new() -> Self {
        Self {
            actors: BTreeMap::new(),
            applications: BTreeMap::new(),
            resources: BTreeMap::new(),
            actions: BTreeSet::new(),
            purposes: BTreeSet::new(),
            context_epoch: ContextEpoch(1),
        }
    }

    /// Rebuild a registry from the canonical JSON bytes of a stored one.
    ///
    /// The only path from stored bytes to a usable fact source, and a validating one: it
    /// refuses a repeated actor, application, or resource class, an actor record filed under a
    /// key that is not its own identifier (which would let a lookup of one actor return
    /// another's certainty), and a context epoch of 0, which no live registry ever holds.
    pub fn restore(stored: &str) -> Result<Self, AuthzError> {
        let wire: ContextRegistryWire =
            serde_json::from_str(stored).map_err(|error| AuthzError::RestoreDecode {
                artifact: "context registry",
                reason: error.to_string(),
            })?;
        let refuse = |detail: String| AuthzError::ContextRegistryRestoreRefused { detail };

        let mut actors = BTreeMap::new();
        for (key, record) in wire.actors {
            if key != record.actor {
                return Err(refuse(format!(
                    "actor record for {} is filed under key {key}",
                    record.actor
                )));
            }
            if actors.contains_key(&key) {
                return Err(refuse(format!("actor {key} is declared more than once")));
            }
            actors.insert(
                key.clone(),
                ActorRecord {
                    actor: key,
                    certainty: record.certainty,
                },
            );
        }

        let mut applications = BTreeMap::new();
        for (application, tenant) in wire.applications {
            if applications.contains_key(&application) {
                return Err(refuse(format!(
                    "application {application} is declared more than once"
                )));
            }
            applications.insert(application, tenant);
        }

        let mut resources = BTreeMap::new();
        for (class, instances) in wire.resources {
            if resources.contains_key(&class) {
                return Err(refuse(format!(
                    "resource class {class} is declared more than once"
                )));
            }
            resources.insert(class, instances);
        }

        if wire.context_epoch.value() == 0 {
            return Err(refuse(
                "context epoch 0 is a position no live registry holds".to_owned(),
            ));
        }

        Ok(Self {
            actors,
            applications,
            resources,
            actions: wire.actions,
            purposes: wire.purposes,
            context_epoch: wire.context_epoch,
        })
    }

    /// Register an actor with its current identity certainty. Re-registering is refused; the
    /// certainty of an existing actor is changed through [`Self::set_certainty`], which is an
    /// explicit transition rather than a silent overwrite.
    pub fn register_actor(
        &mut self,
        actor: ActorId,
        certainty: IdentityCertainty,
    ) -> Result<(), AuthzError> {
        if self.actors.contains_key(&actor) {
            return Err(AuthzError::DuplicateActor {
                actor: actor.to_string(),
            });
        }
        self.actors
            .insert(actor.clone(), ActorRecord { actor, certainty });
        Ok(())
    }

    /// Move an existing actor to a new certainty. Advances the context epoch, because every
    /// decision cached under the old epoch was decided against a different identity fact.
    pub fn set_certainty(
        &mut self,
        actor: &ActorId,
        certainty: IdentityCertainty,
    ) -> Result<(), AuthzError> {
        let record = self
            .actors
            .get_mut(actor)
            .ok_or_else(|| AuthzError::UnknownActor {
                actor: actor.to_string(),
            })?;
        record.certainty = certainty;
        // The certainty change itself always takes effect. Advancing the epoch is how a
        // cache learns of it; when the epoch is saturated and cannot advance, it stays at its
        // last position, and the cache treats a saturated axis as never-fresh (see
        // `DecisionCache::get`), so a decision cached under it is recomputed rather than
        // served. Either way the change invalidates cached decisions for this actor.
        self.context_epoch = self
            .context_epoch
            .checked_next()
            .unwrap_or(self.context_epoch);
        Ok(())
    }

    /// Register an application and its owning tenant. The tenant is never null and is never
    /// invented by an enforcement point.
    pub fn register_application(
        &mut self,
        application: ApplicationId,
        tenant: TenantId,
    ) -> Result<(), AuthzError> {
        if self.applications.contains_key(&application) {
            return Err(AuthzError::DuplicateApplication {
                application: application.to_string(),
            });
        }
        self.applications.insert(application, tenant);
        Ok(())
    }

    pub fn register_resource(
        &mut self,
        class: ResourceClass,
        instance: ResourceInstance,
    ) -> Result<(), AuthzError> {
        let instances = self.resources.entry(class.clone()).or_default();
        if !instances.insert(instance.clone()) {
            return Err(AuthzError::DuplicateResourceInstance {
                class: class.to_string(),
                instance: instance.to_string(),
            });
        }
        Ok(())
    }

    pub fn register_action(&mut self, action: ActionId) {
        self.actions.insert(action);
    }

    /// Register a governed purpose. Only registered purposes can appear in a decision; free
    /// text is not a purpose.
    pub fn register_purpose(&mut self, purpose: PurposeId) {
        self.purposes.insert(purpose);
    }

    pub fn context_epoch(&self) -> ContextEpoch {
        self.context_epoch
    }

    /// Advance the context epoch: session, root, or lifecycle facts moved. Fail-closed at
    /// saturation: the epoch stays at its last position, which the cache treats as never-fresh
    /// so decisions are recomputed rather than served stale.
    pub fn advance_context_epoch(&mut self) -> ContextEpoch {
        self.context_epoch = self
            .context_epoch
            .checked_next()
            .unwrap_or(self.context_epoch);
        self.context_epoch
    }

    pub fn actor_certainty(&self, actor: &ActorId) -> Option<IdentityCertainty> {
        self.actors.get(actor).map(|record| record.certainty)
    }

    pub fn tenant_of(&self, application: &ApplicationId) -> Option<&TenantId> {
        self.applications.get(application)
    }

    pub fn knows_resource_class(&self, class: &ResourceClass) -> bool {
        self.resources.contains_key(class)
    }

    pub fn knows_resource_instance(
        &self,
        class: &ResourceClass,
        instance: &ResourceInstance,
    ) -> bool {
        self.resources
            .get(class)
            .is_some_and(|instances| instances.contains(instance))
    }

    pub fn knows_action(&self, action: &ActionId) -> bool {
        self.actions.contains(action)
    }

    pub fn knows_purpose(&self, purpose: &PurposeId) -> bool {
        self.purposes.contains(purpose)
    }
}
