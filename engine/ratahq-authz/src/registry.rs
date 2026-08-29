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

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        ActionId, ActorId, ApplicationId, ContextEpoch, IdentityCertainty, PurposeId,
        ResourceClass, ResourceInstance, TenantId,
    },
    error::AuthzError,
};

/// One actor as the identity system currently sees it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ActorRecord {
    pub actor: ActorId,
    pub certainty: IdentityCertainty,
}

/// The authoritative fact source for a decision.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContextRegistry {
    actors: BTreeMap<ActorId, ActorRecord>,
    applications: BTreeMap<ApplicationId, TenantId>,
    resources: BTreeMap<ResourceClass, BTreeSet<ResourceInstance>>,
    actions: BTreeSet<ActionId>,
    purposes: BTreeSet<PurposeId>,
    context_epoch: ContextEpoch,
}

impl ContextRegistry {
    /// A registry that knows nothing. Every decision against it denies, which is the correct
    /// starting state: an empty fact source is not an empty policy question, it is a fact
    /// source that cannot answer one.
    pub fn new() -> Self {
        Self {
            context_epoch: ContextEpoch(1),
            ..Self::default()
        }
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
