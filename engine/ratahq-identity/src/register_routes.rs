//! Per-application provider routes: tenant-administrator registration, key rotation and
//! withdrawal (`docs/plans/end-person-authentication.md` §2, P1). In the RataHQ application
//! the same commands belong to the operator alone.

use super::*;
use crate::{
    provider_keys::ProviderKeyRefresh,
    provider_route::{PinnedKey, ProviderRouteConfig},
};

/// The roles that may present a route command at all. Which of them one application needs is
/// checked only once the caller's tenant is known to own it, so a foreign tenant learns nothing.
const ROUTE_AUTHORITIES: [IdentityActorRole; 2] = [
    IdentityActorRole::TenantAdministrator,
    IdentityActorRole::ConstitutionalPolicyAuthority,
];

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

    /// The one role that may change `application`'s routes, after the caller's tenant is
    /// known to own it: the operator's constitutional policy authority for the RataHQ
    /// application, the tenant administrator for a product's.
    fn require_route_authority(
        &self,
        cap: &RoleCapability,
        application: &ApplicationId,
        action: &'static str,
    ) -> Result<(), IdentityError> {
        let required: &'static [IdentityActorRole] = if self.is_ratahq_application(application) {
            &[IdentityActorRole::ConstitutionalPolicyAuthority]
        } else {
            &[IdentityActorRole::TenantAdministrator]
        };
        require_capability(cap, required, action)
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
    /// application its own tenant owns; the operator only, for the RataHQ application. A route
    /// id is never re-registered.
    pub fn register_provider_route(
        &mut self,
        cap: &RoleCapability,
        caller_tenant: &TenantId,
        config: ProviderRouteConfig,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(cap, &ROUTE_AUTHORITIES, "register-provider-route")?;
            let tenant = register.require_tenant_application(caller_tenant, &config.application)?;
            register.require_route_authority(
                cap,
                &config.application,
                "register-provider-route",
            )?;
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
            require_capability(cap, &ROUTE_AUTHORITIES, "rotate-provider-route-keys")?;
            let tenant = register.require_tenant_application(caller_tenant, application)?;
            register.require_route_authority(cap, application, "rotate-provider-route-keys")?;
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
    /// service acts for the operator on the RataHQ application and for the tenant
    /// administrator on a product application. Recently confirmed, unchanged keys leave
    /// the register as it was. Previously dropped keys are skipped and recorded once.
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
            require_capability(cap, &ROUTE_AUTHORITIES, "refresh-provider-route-keys")?;
            let tenant = register.require_tenant_application(caller_tenant, application)?;
            register.require_route_authority(cap, application, "refresh-provider-route-keys")?;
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
    /// Refused in the RataHQ application while a member could sign in no other way.
    pub fn withdraw_provider_route(
        &mut self,
        cap: &RoleCapability,
        caller_tenant: &TenantId,
        application: &ApplicationId,
        route: &ProviderRouteId,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(cap, &ROUTE_AUTHORITIES, "withdraw-provider-route")?;
            let tenant = register.require_tenant_application(caller_tenant, application)?;
            register.require_route_authority(cap, application, "withdraw-provider-route")?;
            register.require_sequence_headroom(1)?;
            let mut working = register.route_mut(application, route)?.clone();
            working.withdraw()?;
            if register.withdrawal_locks_out(application, route) {
                return Err(IdentityError::ProviderRouteConflict {
                    reason: "members sign in only through this route",
                });
            }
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
    #[test]
    fn refresh_requires_the_authority_for_the_routes_application() {
        let mut register = register();
        let config = |app| crate::ProviderRouteConfig {
            key_source: Some(crate::ProviderKeySource {
                jwks_uri: "https://idp.example/jwks".to_owned(),
                keys_valid_until: tokens::NOW + crate::KEY_SET_MAX_AGE_SECONDS,
            }),
            ..tokens::route_config(app, "refresh")
        };
        register
            .register_provider_route(&registry(), &tenant_one(), config(APP_A))
            .unwrap();
        register
            .register_ratahq_core_provider_route(&policy(), &tenant_one(), config(APP_B))
            .unwrap();
        let route = ProviderRouteId::new("refresh").unwrap();
        for (app, allowed, refused) in
            [(APP_B, policy(), registry()), (APP_A, registry(), policy())]
        {
            let keys = || vec![tokens::ed_pinned("ed-2", 9)];
            let before = register.register.clone();
            assert!(matches!(
                register.refresh_provider_route_keys(
                    &refused,
                    &tenant_one(),
                    &application(app),
                    &route,
                    keys(),
                    tokens::NOW,
                ),
                Err(IdentityError::AuthorityInsufficient { .. })
            ));
            assert_whole_state_eq(&before, &register);
            register
                .refresh_provider_route_keys(
                    &allowed,
                    &tenant_one(),
                    &application(app),
                    &route,
                    keys(),
                    tokens::NOW,
                )
                .unwrap();
        }
    }

    #[test]
    fn only_the_operator_changes_routes_in_the_ratahq_application() {
        let mut register = register();
        let core = |route: &str| tokens::route_config(APP_B, route);
        let insufficient = |result: Result<(), IdentityError>| {
            assert!(
                matches!(result, Err(IdentityError::AuthorityInsufficient { .. })),
                "{result:?}"
            );
        };
        // A tenant administrator cannot create the application's first RataHQ-level route.
        let before = register.register.clone();
        for cap in [registry(), provisioner(), adjudicator(), controller()] {
            insufficient(register.register_ratahq_core_provider_route(
                &cap,
                &tenant_one(),
                core("core"),
            ));
        }
        assert_whole_state_eq(&before, &register);
        register
            .register_ratahq_core_provider_route(&policy(), &tenant_one(), core("core"))
            .unwrap();

        // Nor add, rotate or withdraw any route there afterwards, of either kind.
        let before = register.register.clone();
        let route = ProviderRouteId::new("core").unwrap();
        let keys = || vec![tokens::ed_pinned("ed-2", 9)];
        insufficient(register.register_provider_route(&registry(), &tenant_one(), core("primary")));
        insufficient(register.register_ratahq_core_provider_route(
            &registry(),
            &tenant_one(),
            core("second"),
        ));
        insufficient(
            register
                .rotate_provider_route_keys(
                    &registry(),
                    &tenant_one(),
                    &application(APP_B),
                    &route,
                    keys(),
                    tokens::NOW,
                )
                .map(|_| ()),
        );
        insufficient(register.withdraw_provider_route(
            &registry(),
            &tenant_one(),
            &application(APP_B),
            &route,
        ));
        assert_whole_state_eq(&before, &register);

        // The operator can do each, and the restriction outlives the withdrawal and a restart.
        register
            .register_provider_route(&policy(), &tenant_one(), core("primary"))
            .unwrap();
        register
            .rotate_provider_route_keys(
                &policy(),
                &tenant_one(),
                &application(APP_B),
                &route,
                keys(),
                tokens::NOW,
            )
            .unwrap();
        register
            .withdraw_provider_route(&policy(), &tenant_one(), &application(APP_B), &route)
            .unwrap();
        let mut restored = rows_roundtrip(&register);
        insufficient(restored.register_provider_route(&registry(), &tenant_one(), core("third")));
        // Every other application still belongs to its tenant administrator.
        with_route(&mut register, APP_A);
    }

    #[test]
    fn an_application_with_product_routes_never_becomes_the_ratahq_application() {
        let mut register = register();
        with_route(&mut register, APP_A);
        let before = register.register.clone();
        assert!(matches!(
            register
                .register_ratahq_core_provider_route(
                    &policy(),
                    &tenant_one(),
                    tokens::route_config(APP_A, "core"),
                )
                .unwrap_err(),
            IdentityError::ProviderRouteConflict { .. }
        ));
        assert_whole_state_eq(&before, &register);
    }
}
