use super::{SUBMISSION_SCOPE, operation::consumer_refusal};
use crate::{
    client_auth::{AuthorizedWorkload, ClientAssertionRequest, TokenEntropy, TokenOutcome},
    error::ServiceError,
    service::{RataHqService, ReadCore},
};
use ratahq_tenancy::{
    domain::{CredentialReference, UnixSeconds},
    registry::ResolutionOutcome,
};

impl RataHqService {
    /// Read-only preverification against the owning service's live authority.
    pub fn preverify_client_assertion(
        &self,
        request: ClientAssertionRequest<'_>,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.core.preverify_client_assertion(request, now)
    }

    /// Authorize against the owning service's live authority.
    pub fn authorize(
        &self,
        token: &str,
        scope: &str,
        now: u64,
    ) -> Result<AuthorizedWorkload, ServiceError> {
        self.core.authorize(token, scope, now)
    }

    /// Authenticate and issue a short-lived opaque token as one state transition. A caller must
    /// run this through `PersistedService::commit` before returning the token.
    pub fn exchange_client_assertion(
        &mut self,
        request: ClientAssertionRequest<'_>,
        entropy: TokenEntropy,
        now: u64,
    ) -> Result<TokenOutcome, ServiceError> {
        crate::client_auth::validate_consumer_identifier(request.client_id)?;
        self.core
            .require_serving_registration(request.client_id, now)?;
        let authenticated = self
            .client_authority_mut()
            .authenticate_registered(request, now)?;
        Ok(self
            .client_authority_mut()
            .issue_registered_token(&authenticated, entropy, now)?)
    }
}

impl ReadCore {
    /// Read-only token-exchange filter: the same registration, serving, and assertion checks
    /// as `exchange_client_assertion` without replay capacity, mutation, or sealing. A caller
    /// may refuse early on its error; success authorizes nothing.
    pub fn preverify_client_assertion(
        &self,
        request: ClientAssertionRequest<'_>,
        now: u64,
    ) -> Result<(), ServiceError> {
        crate::client_auth::validate_consumer_identifier(request.client_id)?;
        self.require_serving_registration(request.client_id, now)?;
        Ok(self.client_authority().preverify_registered(request, now)?)
    }

    pub(super) fn check_frozen_workload(
        &self,
        presented_token: &str,
        frozen: &AuthorizedWorkload,
        now: u64,
    ) -> Result<(), ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        if (
            &workload.client_id,
            &workload.application_id,
            &workload.tenant_id,
        ) != (&frozen.client_id, &frozen.application_id, &frozen.tenant_id)
        {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "derivation authorization changed its workload during fetch".to_owned(),
            });
        }
        Ok(())
    }

    pub fn authorize(
        &self,
        token: &str,
        scope: &str,
        now: u64,
    ) -> Result<AuthorizedWorkload, ServiceError> {
        // Audience and purpose are service-held grant values. A protected request never chooses
        // either coordinate; it only proves possession of the token bound to them.
        let registration_client = self
            .client_authority()
            .authorize_registered_any_context(token, scope, now)?;
        self.require_serving_registration(&registration_client.client_id, now)?;
        Ok(registration_client)
    }

    pub(crate) fn token_client(&self, token: &str, now: u64) -> Result<String, ServiceError> {
        let client = self.client_authority().token_client(token, now)?;
        self.require_serving_registration(&client, now)?;
        Ok(client)
    }

    pub(crate) fn require_serving_registration(
        &self,
        client_id: &str,
        now: u64,
    ) -> Result<(), ServiceError> {
        let registration =
            self.client_authority()
                .registration(client_id)
                .ok_or(ServiceError::ClientAuth(
                    crate::client_auth::ClientAuthError::UnknownClient,
                ))?;
        let environment = match registration.environment.as_str() {
            "production" => ratahq_tenancy::domain::Environment::Production,
            "staging" => ratahq_tenancy::domain::Environment::Staging,
            "development" => ratahq_tenancy::domain::Environment::Development,
            "local" => ratahq_tenancy::domain::Environment::Local,
            _ => {
                return consumer_refusal(
                    "application-context-invalid",
                    "registered environment is unknown",
                );
            }
        };
        let credential = CredentialReference::new(registration.credential_reference.clone())?;
        match self
            .registry()
            .resolve_application(&credential, environment, UnixSeconds(now))?
        {
            ResolutionOutcome::Resolved(context)
                if context.application().as_str() == registration.application_id
                    && context.owning_tenant().as_str() == registration.tenant_id =>
            {
                Ok(())
            }
            ResolutionOutcome::Resolved(_) => consumer_refusal(
                "application-context-mismatch",
                "registry ownership differs from workload authority",
            ),
            ResolutionOutcome::NotYetServing { .. } | ResolutionOutcome::Suspended { .. } => {
                consumer_refusal(
                    "application-not-active",
                    "registered application is not serving",
                )
            }
        }
    }
}
