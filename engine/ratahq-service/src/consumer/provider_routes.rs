//! Tenant-administrator management of per-application provider routes
//! (`docs/plans/end-person-authentication.md` §2, P1).
//!
//! A `management-onboard` client is its tenant's administrator. It may register, rotate and
//! withdraw provider routes only for applications its own tenant owns; the register refuses
//! every other application identically, so one tenant learns nothing about another's. The
//! service mints the tenant-administrator role itself from the authenticated scope; no
//! request names a role or a tenant.

use ratahq_identity::{
    IdentityActorRole, IdentityError, KEY_SET_MAX_AGE_SECONDS, NamespaceScopeKind, PinnedKey,
    ProviderKeyRefresh, ProviderKeySource, ProviderRoute, ProviderRouteConfig,
    TokenEndpointAuthMethod,
    domain::{ActorRef, ApplicationId, NamespaceVersion, ProviderRouteId},
};
use serde::{Deserialize, Serialize};

use super::{
    AffectedHistoryScope, ConsumerOperationResult, MANAGEMENT_SCOPE, OperationHistoryDescriptor,
    OperationView, PreparedConsumerOperation,
    operation::{ConsumerOperationIntent, check_command, fingerprint, store_view},
};
use crate::{
    client_auth::AuthorizedWorkload,
    error::ServiceError,
    service::{RataHqService, ReadCore},
};

/// Register one provider route for an application the caller's tenant owns.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterProviderRouteCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub application: String,
    pub route: String,
    pub issuer: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    #[serde(default, skip_serializing_if = "TokenEndpointAuthMethod::is_none")]
    pub token_endpoint_auth_method: TokenEndpointAuthMethod,
    /// The provider's key-set address. With one, the service refreshes the keys itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jwks_uri: Option<String>,
    pub namespace_scope_kind: NamespaceScopeKind,
    pub namespace_version: String,
    pub keys: Vec<PinnedKey>,
}

/// Replace a route's pinned key set with a new version.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RotateProviderRouteKeysCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub application: String,
    pub route: String,
    pub keys: Vec<PinnedKey>,
}

/// Withdraw a route. Terminal.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WithdrawProviderRouteCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub application: String,
    pub route: String,
}

/// The tenant-visible state of one route. Key material is public verification keys only.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderRouteView {
    pub application: String,
    pub route: String,
    pub issuer: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    #[serde(default, skip_serializing_if = "TokenEndpointAuthMethod::is_none")]
    pub token_endpoint_auth_method: TokenEndpointAuthMethod,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jwks_uri: Option<String>,
    pub namespace_scope_kind: NamespaceScopeKind,
    pub namespace_version: String,
    pub key_set_version: u64,
    pub key_ids: Vec<String>,
    /// The keys an administrator dropped from a route with `jwks_uri`; no refresh takes them
    /// over again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped_key_ids: Vec<String>,
    /// Present with `jwks_uri`: when the current keys stop working unless confirmed again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys_valid_until_unix_seconds: Option<u64>,
    pub state: String,
}

impl ProviderRouteView {
    fn of(route: &ProviderRoute) -> Self {
        Self {
            application: route.application().to_string(),
            route: route.route().to_string(),
            issuer: route.issuer().to_owned(),
            client_id: route.client_id().to_owned(),
            redirect_uri: route.redirect_uri().to_owned(),
            authorization_endpoint: route.authorization_endpoint().to_owned(),
            token_endpoint: route.token_endpoint().to_owned(),
            token_endpoint_auth_method: route.token_endpoint_auth_method(),
            jwks_uri: route.jwks_uri().map(str::to_owned),
            namespace_scope_kind: route.namespace_scope_kind(),
            namespace_version: route.namespace_version().to_string(),
            key_set_version: route.key_set_version(),
            key_ids: route.key_ids(),
            dropped_key_ids: route.dropped_key_ids(),
            keys_valid_until_unix_seconds: route.keys_valid_until(),
            state: if route.is_withdrawn() {
                "withdrawn"
            } else {
                "active"
            }
            .to_owned(),
        }
    }
}

/// The durable result of one route write.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderRouteOutcome {
    pub operation_id: String,
    pub route: ProviderRouteView,
}

macro_rules! route_result {
    ($(#[$doc:meta])* $name:ident, $kind:literal, $event:ident, $state:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
        #[serde(transparent)]
        pub struct $name(pub ProviderRouteOutcome);

        impl ConsumerOperationResult for $name {
            const OPERATION_KIND: &'static str = $kind;

            // Tenant management history: route and application ids only, no key material.
            fn history_descriptor(&self) -> OperationHistoryDescriptor {
                OperationHistoryDescriptor {
                    kind: ratahq_store::BusinessEventKind::$event,
                    target_id: Some(self.0.route.route.clone()),
                    target_secondary_id: Some(self.0.route.application.clone()),
                    state: $state,
                    epoch: Some(self.0.route.key_set_version),
                    affected_scope: AffectedHistoryScope::CallerWorkload,
                }
            }
        }
    };
}

route_result!(
    /// A provider route was registered.
    ProviderRouteRegisteredResult,
    "identity-provider-route-register",
    IdentityProviderRouteRegistered,
    "active"
);
route_result!(
    /// A provider route's key set advanced.
    ProviderRouteKeysRotatedResult,
    "identity-provider-route-rotate-keys",
    IdentityProviderRouteKeysRotated,
    "active"
);
route_result!(
    /// A provider route was withdrawn.
    ProviderRouteWithdrawnResult,
    "identity-provider-route-withdraw",
    IdentityProviderRouteWithdrawn,
    "withdrawn"
);

/// The public problem code for a route refusal.
pub(crate) fn route_problem_code(error: &IdentityError) -> Option<&'static str> {
    match error {
        IdentityError::ProviderRouteUnknown { .. }
        | IdentityError::ProviderRouteForeignTenant { .. } => {
            Some("identity-provider-route-unknown")
        }
        IdentityError::ProviderRouteConflict { .. } => Some("identity-provider-route-conflict"),
        IdentityError::ProviderRouteRefused { .. } | IdentityError::InvalidIdentifier { .. } => {
            Some("identity-provider-route-invalid")
        }
        _ => None,
    }
}

pub(crate) fn route_refusal(error: IdentityError) -> ServiceError {
    match route_problem_code(&error) {
        Some(code) => ServiceError::ConsumerRefused {
            code,
            detail: match code {
                "identity-provider-route-unknown" => {
                    "no such provider route for an application of this tenant"
                }
                "identity-provider-route-conflict" => {
                    "the provider route command conflicts with its current state"
                }
                _ => "the provider route declaration is invalid",
            }
            .to_owned(),
        },
        None => super::adjudication::identity_refusal(error),
    }
}

fn parse_application(application: &str) -> Result<ApplicationId, ServiceError> {
    ApplicationId::new(application).map_err(|_| ServiceError::ConsumerRefused {
        code: "malformed-request",
        detail: "application is not a canonical identifier".to_owned(),
    })
}

fn parse_route(route: &str) -> Result<ProviderRouteId, ServiceError> {
    ProviderRouteId::new(route).map_err(|_| ServiceError::ConsumerRefused {
        code: "malformed-request",
        detail: "route is not a canonical identifier".to_owned(),
    })
}

fn route_config(
    command: &RegisterProviderRouteCommand,
    now: u64,
) -> Result<ProviderRouteConfig, ServiceError> {
    Ok(ProviderRouteConfig {
        route: parse_route(&command.route)?,
        application: parse_application(&command.application)?,
        issuer: command.issuer.clone(),
        client_id: command.client_id.clone(),
        redirect_uri: command.redirect_uri.clone(),
        authorization_endpoint: command.authorization_endpoint.clone(),
        token_endpoint: command.token_endpoint.clone(),
        token_endpoint_auth_method: command.token_endpoint_auth_method,
        namespace_scope_kind: command.namespace_scope_kind,
        namespace_version: NamespaceVersion::new(command.namespace_version.clone())
            .map_err(route_refusal)?,
        keys: command.keys.clone(),
        key_source: command.jwks_uri.clone().map(|jwks_uri| ProviderKeySource {
            jwks_uri,
            keys_valid_until: now.saturating_add(KEY_SET_MAX_AGE_SECONDS),
        }),
    })
}

fn prepared<C: Serialize>(
    manager: AuthorizedWorkload,
    kind: &str,
    command: C,
    idempotency_key: &str,
) -> Result<PreparedConsumerOperation<C>, ServiceError> {
    let intent =
        ConsumerOperationIntent::new(manager, kind, idempotency_key, fingerprint(&command)?);
    Ok(PreparedConsumerOperation {
        command,
        intent,
        replay_fingerprint: None,
    })
}

impl ReadCore {
    pub(crate) fn prepare_register_provider_route(
        &self,
        presented_token: &str,
        command: RegisterProviderRouteCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<RegisterProviderRouteCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        route_config(&command, now)?;
        let key = command.idempotency_key.clone();
        prepared(
            manager,
            ProviderRouteRegisteredResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    pub(crate) fn prepare_rotate_provider_route_keys(
        &self,
        presented_token: &str,
        command: RotateProviderRouteKeysCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<RotateProviderRouteKeysCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        parse_application(&command.application)?;
        parse_route(&command.route)?;
        let key = command.idempotency_key.clone();
        prepared(
            manager,
            ProviderRouteKeysRotatedResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    pub(crate) fn prepare_withdraw_provider_route(
        &self,
        presented_token: &str,
        command: WithdrawProviderRouteCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<WithdrawProviderRouteCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        parse_application(&command.application)?;
        parse_route(&command.route)?;
        let key = command.idempotency_key.clone();
        prepared(
            manager,
            ProviderRouteWithdrawnResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    /// Read one route of an application the caller's tenant owns.
    pub(crate) fn provider_route_view(
        &self,
        presented_token: &str,
        application: &str,
        route: &str,
        now: u64,
    ) -> Result<ProviderRouteView, ServiceError> {
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        let application = parse_application(application)?;
        let route = parse_route(route)?;
        let unknown = || {
            route_refusal(IdentityError::ProviderRouteUnknown {
                application: application.to_string(),
                route: route.to_string(),
            })
        };
        let owned = self
            .identity()
            .provider_route(&application, &route)
            .filter(|found| found.tenant().as_str() == manager.tenant_id)
            .ok_or_else(unknown)?;
        Ok(ProviderRouteView::of(owned))
    }
}

/// The service refreshes keys only at the address the operator or tenant administrator
/// registered for this application.
const KEY_REFRESH_ACTOR: &str = "provider-key-refresh";

/// One active route whose keys the service refreshes. The address comes from the registered
/// route only.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderKeyRefreshTarget {
    pub application: String,
    pub route: String,
    pub jwks_uri: String,
    /// Whether the current keys already reached their time limit.
    pub expired: bool,
}

impl ProviderKeyRefreshTarget {
    fn of(route: &ProviderRoute, now: u64) -> Option<Self> {
        Some(Self {
            application: route.application().to_string(),
            route: route.route().to_string(),
            jwks_uri: route.jwks_uri()?.to_owned(),
            expired: route.keys_expired(now),
        })
    }
}

impl ReadCore {
    pub(crate) fn provider_key_refresh_targets(&self, now: u64) -> Vec<ProviderKeyRefreshTarget> {
        self.identity()
            .refreshable_provider_routes()
            .filter_map(|route| ProviderKeyRefreshTarget::of(route, now))
            .collect()
    }

    /// The route to refresh, when that could let this ID token sign its person in.
    pub(crate) fn login_key_refresh(
        &self,
        application: &str,
        route: &str,
        id_token: &str,
        now: u64,
    ) -> Option<ProviderKeyRefreshTarget> {
        let (application, route) = (
            parse_application(application).ok()?,
            parse_route(route).ok()?,
        );
        self.identity()
            .provider_login_key_refresh(&application, &route, id_token, now)
            .and_then(|route| ProviderKeyRefreshTarget::of(route, now))
    }

    /// What a refresh with these published keys comes to when it leaves the route as it is.
    pub(crate) fn provider_key_refresh_without_change(
        &self,
        application: &str,
        route: &str,
        keys: &[PinnedKey],
        now: u64,
    ) -> Result<Option<ProviderKeyRefresh>, ServiceError> {
        let (application, route) = (parse_application(application)?, parse_route(route)?);
        Ok(self
            .identity()
            .provider_route(&application, &route)
            .and_then(|found| found.refresh_without_change(keys, now)))
    }
}

impl RataHqService {
    /// Record the keys the provider published at a route's registered address.
    pub(crate) fn refresh_provider_route_keys(
        &mut self,
        application: &str,
        route: &str,
        keys: Vec<PinnedKey>,
        now: u64,
    ) -> Result<ProviderKeyRefresh, ServiceError> {
        self.client_authority_mut().observe_service_time(now)?;
        let (application, route) = (parse_application(application)?, parse_route(route)?);
        let role = if self.identity().is_ratahq_application(&application) {
            IdentityActorRole::ConstitutionalPolicyAuthority
        } else {
            IdentityActorRole::TenantAdministrator
        };
        let (capability, identity) = self.identity_service_role(
            role,
            ActorRef::new(KEY_REFRESH_ACTOR).map_err(ServiceError::Identity)?,
        )?;
        let tenant = identity
            .provider_route(&application, &route)
            .map(|found| found.tenant().clone())
            .ok_or_else(|| {
                route_refusal(IdentityError::ProviderRouteUnknown {
                    application: application.to_string(),
                    route: route.to_string(),
                })
            })?;
        identity
            .refresh_provider_route_keys(&capability, &tenant, &application, &route, keys, now)
            .map_err(route_refusal)
    }

    fn route_outcome(
        &self,
        intent: &ConsumerOperationIntent,
        application: &ApplicationId,
        route: &ProviderRouteId,
    ) -> Result<ProviderRouteOutcome, ServiceError> {
        let found = self
            .identity()
            .provider_route(application, route)
            .ok_or_else(|| {
                route_refusal(IdentityError::ProviderRouteUnknown {
                    application: application.to_string(),
                    route: route.to_string(),
                })
            })?;
        Ok(ProviderRouteOutcome {
            operation_id: intent.operation_id.clone(),
            route: ProviderRouteView::of(found),
        })
    }

    pub(crate) fn register_provider_route(
        &mut self,
        prepared: PreparedConsumerOperation<RegisterProviderRouteCommand>,
        now: u64,
    ) -> Result<OperationView<ProviderRouteRegisteredResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let config = route_config(&command, now)?;
        let (application, route) = (config.application.clone(), config.route.clone());
        let (capability, tenant, identity) =
            self.identity_tenant_administration(&intent.workload, &application)?;
        identity
            .register_provider_route(&capability, &tenant, config)
            .map_err(route_refusal)?;
        let result =
            ProviderRouteRegisteredResult(self.route_outcome(&intent, &application, &route)?);
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    /// Test hook: register a RataHQ-core route. No supported operation does so yet, and only a
    /// session from such a route can accept a claim link.
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    #[doc(hidden)]
    pub fn register_core_provider_route_for_test(
        &mut self,
        manager: &crate::client_auth::AuthorizedWorkload,
        command: &RegisterProviderRouteCommand,
    ) -> Result<(), ServiceError> {
        let config = route_config(command, command.created_at_unix_seconds)?;
        let application = config.application.clone();
        let operator = self
            .operator_for_test(ratahq_identity::IdentityActorRole::ConstitutionalPolicyAuthority)?;
        let (_, tenant, identity) = self.identity_tenant_administration(manager, &application)?;
        identity
            .register_ratahq_core_provider_route(&operator, &tenant, config)
            .map_err(route_refusal)
    }

    pub(crate) fn rotate_provider_route_keys(
        &mut self,
        prepared: PreparedConsumerOperation<RotateProviderRouteKeysCommand>,
        now: u64,
    ) -> Result<OperationView<ProviderRouteKeysRotatedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let application = parse_application(&command.application)?;
        let route = parse_route(&command.route)?;
        let (capability, tenant, identity) =
            self.identity_tenant_administration(&intent.workload, &application)?;
        identity
            .rotate_provider_route_keys(
                &capability,
                &tenant,
                &application,
                &route,
                command.keys.clone(),
                now,
            )
            .map_err(route_refusal)?;
        let result =
            ProviderRouteKeysRotatedResult(self.route_outcome(&intent, &application, &route)?);
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    pub(crate) fn withdraw_provider_route(
        &mut self,
        prepared: PreparedConsumerOperation<WithdrawProviderRouteCommand>,
        now: u64,
    ) -> Result<OperationView<ProviderRouteWithdrawnResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let application = parse_application(&command.application)?;
        let route = parse_route(&command.route)?;
        let (capability, tenant, identity) =
            self.identity_tenant_administration(&intent.workload, &application)?;
        identity
            .withdraw_provider_route(&capability, &tenant, &application, &route)
            .map_err(route_refusal)?;
        let result =
            ProviderRouteWithdrawnResult(self.route_outcome(&intent, &application, &route)?);
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }
}
