//! Per-application provider routes: tenant-administrator registration, key rotation and
//! withdrawal (`docs/plans/end-person-authentication.md` §2, P1).

use super::*;
use crate::{
    provider_keys::ProviderKeyRefresh,
    provider_route::{PinnedKey, ProviderRouteConfig},
};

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
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::TenantAdministrator],
                "register-provider-route",
            )?;
            let tenant = register.require_tenant_application(caller_tenant, &config.application)?;
            let key = ProviderRoute::registry_key(&config.application, &config.route);
            if register.provider_routes.contains_key(&key) {
                return Err(IdentityError::ProviderRouteConflict {
                    reason: "the route id is already registered for this application",
                });
            }
            let route = ProviderRoute::from_config(config, tenant.clone())?;
            register.require_sequence_headroom(1)?;
            let kind = IdentityEventKind::ProviderRouteRegistered {
                route: route.route().to_string(),
                canonical_issuer: route.canonical_issuer().clone(),
                namespace_scope_kind: route.namespace_scope_kind(),
                namespace_version: route.namespace_version().clone(),
                key_set_version: route.key_set_version(),
                key_ids: route.key_ids(),
            };
            let application = route.application().clone();
            register.provider_routes.insert(key, route);
            register.append(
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
        })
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
        now: u64,
    ) -> Result<u64, IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::TenantAdministrator],
                "rotate-provider-route-keys",
            )?;
            let tenant = register.require_tenant_application(caller_tenant, application)?;
            register.require_sequence_headroom(1)?;
            let mut working = register.route_mut(application, route)?.clone();
            // Confirming the current keys withdraws nothing.
            let fence = if working.same_keys(&keys) {
                DependencyFence::NONE
            } else {
                DependencyFence::BINDING_ONLY
            };
            let version = working.rotate(keys, now)?;
            let kind = IdentityEventKind::ProviderRouteKeysRotated {
                route: route.to_string(),
                key_set_version: version,
                key_ids: working.key_ids(),
            };
            *register.route_mut(application, route)? = working;
            register.append(
                cap,
                kind,
                EventRefs {
                    application: Some(application.clone()),
                    tenant: Some(tenant),
                    ..EventRefs::default()
                },
                "provider-route-keys-rotated",
                fence,
            )?;
            Ok(version)
        })
    }

    /// Take over the keys the provider published at the route's registered address. The
    /// service performs it for the tenant administrator who registered that address. Keys
    /// confirmed recently and unchanged leave the register as it was. Keys an administrator
    /// dropped are left out, which is recorded once.
    pub fn refresh_provider_route_keys(
        &mut self,
        cap: &RoleCapability,
        caller_tenant: &TenantId,
        application: &ApplicationId,
        route: &ProviderRouteId,
        keys: Vec<PinnedKey>,
        now: u64,
    ) -> Result<ProviderKeyRefresh, IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::TenantAdministrator],
                "refresh-provider-route-keys",
            )?;
            let tenant = register.require_tenant_application(caller_tenant, application)?;
            register.require_sequence_headroom(2)?;
            let mut working = register.route_mut(application, route)?.clone();
            let (refresh, skipped) = working.refresh(keys, now)?;
            let refs = EventRefs {
                application: Some(application.clone()),
                tenant: Some(tenant),
                ..EventRefs::default()
            };
            *register.route_mut(application, route)? = working.clone();
            if !skipped.is_empty() {
                register.append(
                    cap,
                    IdentityEventKind::ProviderRouteDroppedKeysSkipped {
                        route: route.to_string(),
                        key_ids: skipped,
                    },
                    refs.clone(),
                    "provider-route-dropped-keys-skipped",
                    DependencyFence::NONE,
                )?;
            }
            if !refresh.changes_route() {
                return Ok(refresh);
            }
            let kind = IdentityEventKind::ProviderRouteKeysRefreshed {
                route: route.to_string(),
                key_set_version: working.key_set_version(),
                key_ids: working.key_ids(),
                keys_changed: matches!(refresh, ProviderKeyRefresh::Changed { .. }),
                keys_valid_until: working.keys_valid_until().unwrap_or(now),
            };
            register.append(
                cap,
                kind,
                refs,
                "provider-route-keys-refreshed",
                DependencyFence::NONE,
            )?;
            Ok(refresh)
        })
    }

    /// Every active route whose keys the service refreshes.
    pub fn refreshable_provider_routes(&self) -> impl Iterator<Item = &ProviderRoute> {
        self.provider_routes
            .sorted_iter()
            .map(|(_, route)| route)
            .filter(|route| !route.is_withdrawn() && route.jwks_uri().is_some())
    }

    /// The route, when refreshing its keys could let this token verify: the keys reached
    /// their time limit, or the token names one that is not pinned.
    pub fn provider_login_key_refresh(
        &self,
        application: &ApplicationId,
        route: &ProviderRouteId,
        id_token: &str,
        now: u64,
    ) -> Option<&ProviderRoute> {
        self.provider_route(application, route).filter(|route| {
            !route.is_withdrawn()
                && route.jwks_uri().is_some()
                && crate::provider_verify::needs_key_refresh(route, id_token, now)
        })
    }

    /// Withdraw a route. Terminal: no login verifies against it again.
    pub fn withdraw_provider_route(
        &mut self,
        cap: &RoleCapability,
        caller_tenant: &TenantId,
        application: &ApplicationId,
        route: &ProviderRouteId,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::TenantAdministrator],
                "withdraw-provider-route",
            )?;
            let tenant = register.require_tenant_application(caller_tenant, application)?;
            register.require_sequence_headroom(1)?;
            let mut working = register.route_mut(application, route)?.clone();
            working.withdraw()?;
            *register.route_mut(application, route)? = working;
            register.append(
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
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use crate::register::test_support::*;

    #[test]
    fn a_tenant_administrator_registers_routes_only_for_its_own_applications() {
        let mut register = register();
        let before = register.events().len();
        with_route(&mut register, APP_A);
        let event = register.events().last().unwrap();
        assert_eq!(register.events().len(), before + 1);
        assert_eq!(event.actor.role, IdentityActorRole::TenantAdministrator);
        assert!(matches!(
            &event.kind,
            IdentityEventKind::ProviderRouteRegistered { route, key_set_version: 1, key_ids, .. }
                if route == "primary" && key_ids == &["ed-1".to_owned(), "rsa-1".to_owned()]
        ));
        // Another tenant cannot register, and an unknown application refuses identically.
        for (tenant, app) in [("tenant-two", APP_B), (TENANT, "app-unknown")] {
            assert!(matches!(
                register
                    .register_provider_route(
                        &registry(),
                        &TenantId::new(tenant).unwrap(),
                        tokens::route_config(app, "primary"),
                    )
                    .unwrap_err(),
                IdentityError::ProviderRouteForeignTenant { .. }
            ));
        }
        assert!(matches!(
            register
                .rotate_provider_route_keys(
                    &registry(),
                    &TenantId::new("tenant-two").unwrap(),
                    &application(APP_A),
                    &ProviderRouteId::new("primary").unwrap(),
                    vec![tokens::ed_pinned("ed-2", 9)],
                    tokens::NOW,
                )
                .unwrap_err(),
            IdentityError::ProviderRouteForeignTenant { .. }
        ));
        // Only the tenant administrator role registers trust material.
        for cap in [provisioner(), adjudicator(), policy(), controller()] {
            assert!(matches!(
                register
                    .register_provider_route(
                        &cap,
                        &tenant_one(),
                        tokens::route_config(APP_B, "primary"),
                    )
                    .unwrap_err(),
                IdentityError::AuthorityInsufficient { .. }
            ));
        }
        // A route id is never re-registered.
        assert!(matches!(
            register
                .register_provider_route(
                    &registry(),
                    &tenant_one(),
                    tokens::route_config(APP_A, "primary"),
                )
                .unwrap_err(),
            IdentityError::ProviderRouteConflict { .. }
        ));
        assert_eq!(register.events().len(), before + 1);
    }

    #[test]
    fn provider_routes_survive_sealed_restore_and_a_foreign_tenant_route_is_refused() {
        let mut register = register();
        with_route(&mut register, APP_A);
        // The sealed snapshot is gone: the route survives the rows a restart loads.
        let restored = rows_roundtrip(&register);
        assert_whole_state_eq(&register, &restored);
        // The route row moved to another tenant, its tenant column with it: only the
        // application's owning tenant disagrees.
        let error = load_patched_row(
            &register,
            "identity/provider-route",
            "app-one|primary",
            |route, tenant| {
                route["tenant"] = serde_json::json!("tenant-two");
                *tenant = Some("tenant-two".to_owned());
            },
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("names an application not owned by its tenant"),
            "{error}"
        );
        let error = load_patched_row(
            &register,
            "identity/provider-route",
            "app-one|primary",
            |route, _| route["keys"] = serde_json::json!([]),
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("provider route failed revalidation"),
            "{error}"
        );
    }

    #[test]
    fn a_login_verified_before_rotation_or_withdrawal_no_longer_authenticates() {
        let mut register = register();
        with_route(&mut register, APP_A);
        let route = ProviderRouteId::new("primary").unwrap();
        let verify = |register: &IdentityRegister| {
            register
                .verify_provider_login(
                    &application(APP_A),
                    &route,
                    &tokens::valid_ed_token("sub-alice"),
                    &login_expectation(),
                )
                .unwrap()
        };
        let before_rotation = verify(&register);
        register
            .rotate_provider_route_keys(
                &registry(),
                &tenant_one(),
                &application(APP_A),
                &route,
                vec![tokens::ed_pinned("ed-1", 7), tokens::ed_pinned("ed-2", 9)],
                tokens::NOW,
            )
            .unwrap();
        assert_eq!(
            register
                .authenticate_provider_login(before_rotation, tokens::NOW)
                .unwrap_err(),
            IdentityError::ProviderLoginRefused {
                reason: "route-changed"
            }
        );
        let after_rotation = verify(&register);
        register
            .withdraw_provider_route(&registry(), &tenant_one(), &application(APP_A), &route)
            .unwrap();
        assert!(
            register
                .authenticate_provider_login(after_rotation, tokens::NOW)
                .is_err()
        );
        assert_eq!(
            register
                .verify_provider_login(
                    &application(APP_A),
                    &route,
                    &tokens::valid_ed_token("sub-alice"),
                    &login_expectation(),
                )
                .unwrap_err(),
            IdentityError::ProviderLoginRefused {
                reason: "route-withdrawn"
            }
        );
    }
}
