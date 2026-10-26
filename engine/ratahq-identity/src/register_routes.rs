//! Per-application provider routes: tenant-administrator registration, key rotation and
//! withdrawal (`docs/plans/end-person-authentication.md` §2, P1).

use super::*;
use crate::provider_route::{PinnedKey, ProviderRouteConfig};

impl IdentityRegister {
    /// The registered route, if any.
    pub fn provider_route(
        &self,
        application: &ApplicationId,
        route: &ProviderRouteId,
    ) -> Option<&ProviderRoute> {
        self.provider_routes
            .get(&ProviderRoute::registry_key(application, route))
    }

    /// The caller's tenant must own the application. An unregistered application and a
    /// foreign one refuse identically, so a tenant learns nothing about other tenants.
    fn require_tenant_application(
        &self,
        caller_tenant: &TenantId,
        application: &ApplicationId,
    ) -> Result<TenantId, IdentityError> {
        match self.applications.get(application) {
            Some(owner) if owner == caller_tenant => Ok(owner.clone()),
            _ => Err(IdentityError::ProviderRouteForeignTenant {
                application: application.to_string(),
            }),
        }
    }

    fn route_mut(
        &mut self,
        application: &ApplicationId,
        route: &ProviderRouteId,
    ) -> Result<&mut ProviderRoute, IdentityError> {
        self.provider_routes
            .get_mut(&ProviderRoute::registry_key(application, route))
            .ok_or_else(|| IdentityError::ProviderRouteUnknown {
                application: application.to_string(),
                route: route.to_string(),
            })
    }

    /// Register one application's provider route. Tenant administrator only, for an
    /// application its own tenant owns. A route id is never re-registered.
    pub fn register_provider_route(
        &mut self,
        cap: &RoleCapability,
        caller_tenant: &TenantId,
        config: ProviderRouteConfig,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::TenantAdministrator],
            "register-provider-route",
        )?;
        let tenant = self.require_tenant_application(caller_tenant, &config.application)?;
        let key = ProviderRoute::registry_key(&config.application, &config.route);
        if self.provider_routes.contains_key(&key) {
            return Err(IdentityError::ProviderRouteConflict {
                reason: "the route id is already registered for this application",
            });
        }
        let route = ProviderRoute::from_config(config, tenant.clone())?;
        self.require_sequence_headroom(1)?;
        let kind = IdentityEventKind::ProviderRouteRegistered {
            route: route.route().to_string(),
            canonical_issuer: route.canonical_issuer().clone(),
            namespace_scope_kind: route.namespace_scope_kind(),
            namespace_version: route.namespace_version().clone(),
            key_set_version: route.key_set_version(),
            key_ids: route.key_ids(),
        };
        let application = route.application().clone();
        self.provider_routes.insert(key, route);
        self.append(
            cap,
            kind,
            EventRefs {
                application: Some(application),
                tenant: Some(tenant),
                ..EventRefs::default()
            },
            "provider-route-registered",
            DependencyFence::NONE,
        )
    }

    /// Replace a route's pinned key set with a new version. Tokens verified under the old
    /// version no longer authenticate (every login entry rechecks the version at use).
    pub fn rotate_provider_route_keys(
        &mut self,
        cap: &RoleCapability,
        caller_tenant: &TenantId,
        application: &ApplicationId,
        route: &ProviderRouteId,
        keys: Vec<PinnedKey>,
    ) -> Result<u64, IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::TenantAdministrator],
            "rotate-provider-route-keys",
        )?;
        let tenant = self.require_tenant_application(caller_tenant, application)?;
        self.require_sequence_headroom(1)?;
        let mut working = self.route_mut(application, route)?.clone();
        let version = working.rotate(keys)?;
        let kind = IdentityEventKind::ProviderRouteKeysRotated {
            route: route.to_string(),
            key_set_version: version,
            key_ids: working.key_ids(),
        };
        *self.route_mut(application, route)? = working;
        self.append(
            cap,
            kind,
            EventRefs {
                application: Some(application.clone()),
                tenant: Some(tenant),
                ..EventRefs::default()
            },
            "provider-route-keys-rotated",
            DependencyFence::BINDING_ONLY,
        )?;
        Ok(version)
    }

    /// Withdraw a route. Terminal: no login verifies against it again.
    pub fn withdraw_provider_route(
        &mut self,
        cap: &RoleCapability,
        caller_tenant: &TenantId,
        application: &ApplicationId,
        route: &ProviderRouteId,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::TenantAdministrator],
            "withdraw-provider-route",
        )?;
        let tenant = self.require_tenant_application(caller_tenant, application)?;
        self.require_sequence_headroom(1)?;
        let mut working = self.route_mut(application, route)?.clone();
        working.withdraw()?;
        *self.route_mut(application, route)? = working;
        self.append(
            cap,
            IdentityEventKind::ProviderRouteWithdrawn {
                route: route.to_string(),
            },
            EventRefs {
                application: Some(application.clone()),
                tenant: Some(tenant),
                ..EventRefs::default()
            },
            "provider-route-withdrawn",
            DependencyFence::BINDING_ONLY,
        )
    }
}
