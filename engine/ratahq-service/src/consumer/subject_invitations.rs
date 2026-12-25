//! End-person login routes and first-binding invitation redemption
//! (`docs/plans/end-person-authentication.md` §3 and decision 1, P2).
//!
//! Every refusal on these paths is the collapsed, non-enumerating `invalid-token`: an
//! unknown application or route, a withdrawn route, an unverifiable token, an unbound
//! principal and a refused invitation all look the same from outside.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ratahq_identity::{
    LoginExpectation, TokenEndpointAuthMethod,
    domain::{ApplicationId, ProviderRouteId},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{
    AffectedHistoryScope, ConsumerOperationResult, OperationHistoryDescriptor, OperationView,
    PreparedConsumerOperation, SUBMISSION_SCOPE,
    operation::{ConsumerOperationIntent, check_command, fingerprint, store_view},
};
use crate::{
    client_auth::AuthorizedWorkload,
    error::ServiceError,
    service::{RataHqService, ReadCore},
};

/// The synthetic actor recorded on subject-initiated operations and their history. It names
/// no person: tenant history carries the membership handle only.
pub const SUBJECT_ACTOR_CLIENT_ID: &str = "subject-self-service";

/// The one collapsed refusal for subject login and redemption.
pub(crate) fn subject_refused() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "invalid-token",
        detail: "the sign-in could not be completed".to_owned(),
    }
}

/// How the code exchange authenticates to the provider's token endpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TokenEndpointAuthentication {
    /// A public client: PKCE only.
    Public,
    /// The client secret custody holds for exactly this route.
    ClientSecret(crate::ProviderClientSecret),
    /// The route needs a client secret and custody holds none for it.
    SecretMissing,
}

/// The registered endpoints of one active route, for building the authorization request
/// and performing the code exchange. Every URL here was validated at registration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubjectLoginRoute {
    pub application: String,
    pub route: String,
    pub issuer: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub token_endpoint_authentication: TokenEndpointAuthentication,
}

pub(crate) fn parse_route_coordinates(
    application: &str,
    route: &str,
) -> Result<(ApplicationId, ProviderRouteId), ServiceError> {
    Ok((
        ApplicationId::new(application).map_err(|_| subject_refused())?,
        ProviderRouteId::new(route).map_err(|_| subject_refused())?,
    ))
}

/// Redeem one invitation with the ID token of a completed code exchange.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RedeemInvitationCommand {
    pub created_at_unix_seconds: u64,
    pub application: String,
    pub route: String,
    pub invitation: String,
    pub id_token: String,
    pub nonce: String,
}

/// The durable result of one redemption. Tenant-visible: the membership handle only.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InvitationRedeemedResult {
    pub operation_id: String,
    pub application: String,
    pub membership_handle: String,
}

impl ConsumerOperationResult for InvitationRedeemedResult {
    const OPERATION_KIND: &'static str = "identity-invitation-redeem";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::IdentityInvitationRedeemed,
            target_id: Some(self.membership_handle.clone()),
            target_secondary_id: None,
            state: "redeemed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

/// The idempotency key of a redemption: derived from the invitation itself, so a duplicate
/// delivery of the same redemption replays and a second, different redemption of the same
/// invitation is refused by the register (the invitation is consumed).
fn redemption_key(invitation: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(format!("redeem:{invitation}").as_bytes()))
}

/// Issue (or replace) the first-binding invitation of one membership of the caller's own
/// application (owner decision 1). Only the application's own workload credential reaches
/// this: the secret goes to the application, which delivers it to the person; no operator,
/// management or adjudicator path ever sees it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IssueInvitationCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub membership_handle: String,
}

/// The durable result of one issuance. Deliberately without the secret: the operation row and
/// its replay never carry it. The first response alone shows it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InvitationIssuedResult {
    pub operation_id: String,
    pub membership_handle: String,
    pub expires_at_unix_seconds: u64,
}

impl ConsumerOperationResult for InvitationIssuedResult {
    const OPERATION_KIND: &'static str = "identity-invitation-issue";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::IdentityInvitationIssued,
            target_id: Some(self.membership_handle.clone()),
            target_secondary_id: None,
            state: "issued",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

fn not_admitted() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "membership-not-admitted",
        detail: "the membership is not admitted for this workload".to_owned(),
    }
}

/// The membership a workload names by handle, inside its own application and tenant only, and
/// only while it can still take a binding. Any other case is one non-enumerating refusal. The
/// application's platform handle is recognised by recomputation before any identity lookup and
/// refused the same way: it is never a membership.
fn workload_membership(
    identity: &ratahq_identity::IdentityRegister,
    workload: &AuthorizedWorkload,
    handle: &str,
) -> Result<ratahq_identity::domain::MembershipId, ServiceError> {
    use serde::Deserialize as _;
    if super::is_workload_platform_handle(workload, handle) {
        return Err(not_admitted());
    }
    let handle =
        ratahq_identity::MembershipHandle::deserialize(serde::de::value::StrDeserializer::<
            serde::de::value::Error,
        >::new(handle))
        .map_err(|_| not_admitted())?;
    let application =
        ApplicationId::new(workload.application_id.clone()).map_err(|_| not_admitted())?;
    identity
        .membership_by_handle(&application, &handle)
        .filter(|membership| {
            membership.tenant.as_str() == workload.tenant_id
                && membership.state.admits_attach_or_restore_binding()
        })
        .map(|membership| membership.membership_id.clone())
        .ok_or_else(not_admitted)
}

impl ReadCore {
    pub(crate) fn prepare_issue_invitation(
        &self,
        presented_token: &str,
        command: IssueInvitationCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<IssueInvitationCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        workload_membership(self.identity(), &workload, &command.membership_handle)?;
        let key = command.idempotency_key.clone();
        let intent = ConsumerOperationIntent::new(
            workload,
            InvitationIssuedResult::OPERATION_KIND,
            &key,
            fingerprint(&command)?,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    /// The active route of `application`, or the collapsed refusal.
    pub(crate) fn subject_login_route(
        &self,
        application: &str,
        route: &str,
    ) -> Result<SubjectLoginRoute, ServiceError> {
        let (application_id, route_id) = parse_route_coordinates(application, route)?;
        let found = self
            .identity()
            .provider_route(&application_id, &route_id)
            .filter(|found| !found.is_withdrawn())
            .ok_or_else(subject_refused)?;
        Ok(SubjectLoginRoute {
            application: application_id.to_string(),
            route: route_id.to_string(),
            issuer: found.issuer().to_owned(),
            client_id: found.client_id().to_owned(),
            redirect_uri: found.redirect_uri().to_owned(),
            authorization_endpoint: found.authorization_endpoint().to_owned(),
            token_endpoint: found.token_endpoint().to_owned(),
            token_endpoint_authentication: match found.token_endpoint_auth_method() {
                TokenEndpointAuthMethod::None => TokenEndpointAuthentication::Public,
                TokenEndpointAuthMethod::ClientSecretBasic => self
                    .custody()
                    .provider_client_secret(found)
                    .map_or(TokenEndpointAuthentication::SecretMissing, |held| {
                        TokenEndpointAuthentication::ClientSecret(held.clone())
                    }),
            },
        })
    }

    /// A route through which an account can be returned: a RataHQ-level one.
    pub(crate) fn return_login_route(
        &self,
        application: &str,
        route: &str,
    ) -> Result<SubjectLoginRoute, ServiceError> {
        let (application_id, route_id) = parse_route_coordinates(application, route)?;
        self.identity()
            .provider_route(&application_id, &route_id)
            .filter(|found| found.is_ratahq_core())
            .ok_or_else(subject_refused)?;
        self.subject_login_route(application, route)
    }

    pub(crate) fn prepare_redeem_invitation(
        &self,
        command: RedeemInvitationCommand,
    ) -> Result<PreparedConsumerOperation<RedeemInvitationCommand>, ServiceError> {
        let (application, _) = parse_route_coordinates(&command.application, &command.route)?;
        let tenant = self
            .identity()
            .application_tenant(&application)
            .ok_or_else(subject_refused)?
            .to_string();
        let workload = AuthorizedWorkload {
            client_id: SUBJECT_ACTOR_CLIENT_ID.to_owned(),
            workload_id: SUBJECT_ACTOR_CLIENT_ID.to_owned(),
            application_id: application.to_string(),
            tenant_id: tenant,
            environment: "subject".to_owned(),
            audience: "subject".to_owned(),
            purpose: "invitation-redemption".to_owned(),
            scope: "subject".to_owned(),
        };
        let key = redemption_key(&command.invitation);
        let intent = ConsumerOperationIntent::new(
            workload,
            InvitationRedeemedResult::OPERATION_KIND,
            &key,
            fingerprint(&command)?,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }
}

impl RataHqService {
    pub(crate) fn issue_membership_invitation(
        &mut self,
        prepared: PreparedConsumerOperation<IssueInvitationCommand>,
        secret: ratahq_identity::InvitationSecret,
        now: u64,
    ) -> Result<OperationView<InvitationIssuedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let membership = workload_membership(
            self.identity(),
            &intent.workload,
            &command.membership_handle,
        )?;
        // Asked here and not while preparing: an exact replay still answers after the sign-in.
        // The answer is the one for any membership that takes no invitation.
        if !self
            .identity()
            .membership(&membership)
            .is_some_and(|membership| self.identity().awaits_first_sign_in(membership))
        {
            return Err(not_admitted());
        }
        let expires_at =
            self.issue_workload_invitation(&intent.workload.client_id, &membership, &secret, now)?;
        let result = InvitationIssuedResult {
            operation_id: intent.operation_id.clone(),
            membership_handle: command.membership_handle.clone(),
            expires_at_unix_seconds: expires_at,
        };
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    pub(crate) fn redeem_subject_invitation(
        &mut self,
        prepared: PreparedConsumerOperation<RedeemInvitationCommand>,
        now: u64,
    ) -> Result<OperationView<InvitationRedeemedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let (application, route) = parse_route_coordinates(&command.application, &command.route)?;
        let verified = self
            .identity()
            .verify_provider_login(
                &application,
                &route,
                &command.id_token,
                &LoginExpectation {
                    nonce: &command.nonce,
                    now_unix_seconds: now,
                    max_age_seconds: None,
                },
            )
            .map_err(|_| subject_refused())?;
        let redeemed = self
            .redeem_identity_invitation(&command.invitation, verified, now)
            .map_err(|_| subject_refused())?;
        let handle = self
            .identity()
            .membership(&redeemed.membership)
            .map(|membership| membership.handle.as_str().to_owned())
            .ok_or_else(subject_refused)?;
        let result = InvitationRedeemedResult {
            operation_id: intent.operation_id.clone(),
            application: redeemed.application.to_string(),
            membership_handle: handle,
        };
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }
}
