//! Management onboarding, lifecycle, registration and history operations.

use super::{
    ConsumerClient, Error, PreparedOnboarding, validate_claim_identifier,
    validate_consumer_identifier, validate_event_id, validate_idempotency_key,
    validate_management_history_query, validate_operation_id,
};
use serde_json::Value;

impl ConsumerClient {
    /// Onboard `application_id`.
    ///
    /// When `idempotency` is `Some`, this client reuses the first prepared
    /// request (timestamp + key) for that pair for the lifetime of `self`.
    /// Retries after a lost response therefore keep the fingerprint the
    /// service hashes. The in-memory cache does not survive process restart;
    /// persist [`PreparedOnboarding`] and call [`Self::onboard_prepared`].
    pub async fn onboard(
        &self,
        application_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.onboard_prepared(&self.reuse_or_prepare_onboarding(application_id, idempotency)?)
            .await
    }

    pub async fn onboard_prepared(&self, prepared: &PreparedOnboarding) -> Result<Value, Error> {
        prepared.validate()?;
        self.remember_prepared(prepared);
        self.post(
            "api/v1/management/applications",
            &prepared.http_body(),
            Some(prepared.idempotency_key()),
        )
        .await
    }

    fn reuse_or_prepare_onboarding(
        &self,
        application_id: &str,
        idempotency: Option<&str>,
    ) -> Result<PreparedOnboarding, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        if let Some(key) = idempotency {
            validate_idempotency_key(key).map_err(|_| Error::InvalidIdempotencyKey)?;
            let mut map = self
                .prepared_onboarding
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let cache_key = (application_id.to_owned(), key.to_owned());
            if let Some(existing) = map.get(&cache_key) {
                return Ok(existing.clone());
            }
            let prepared = PreparedOnboarding::prepare(application_id, Some(key))?;
            map.insert(cache_key, prepared.clone());
            return Ok(prepared);
        }
        PreparedOnboarding::prepare(application_id, None)
    }

    fn remember_prepared(&self, prepared: &PreparedOnboarding) {
        let mut map = self
            .prepared_onboarding
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        map.insert(
            (
                prepared.application_id.clone(),
                prepared.idempotency_key.clone(),
            ),
            prepared.clone(),
        );
    }

    /// Read one application's claim dispute state within the manager's tenant.
    pub async fn get_management_dispute_state(
        &self,
        application_id: &str,
        claim_id: &str,
    ) -> Result<Value, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        validate_claim_identifier(claim_id)?;
        let mut url = self
            .origin
            .join("api/v1/management/applications/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(application_id)
            .push("claims")
            .push(claim_id)
            .push("dispute-state");
        self.get_with_retry(&url).await
    }

    /// Read one registered application's control roster and admission policies.
    pub async fn get_application_roster(&self, application_id: &str) -> Result<Value, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        let mut url = self
            .origin
            .join("api/v1/management/applications/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(application_id)
            .push("roster");
        self.get_with_retry(&url).await
    }

    /// Apply a key rotation or authority disable request to a managed client.
    ///
    /// The request body is passed through unchanged so the SDK cannot assign
    /// platform meaning to management extensions. Client identity and
    /// idempotency are validated before token exchange or request transport.
    pub async fn manage_client_lifecycle(
        &self,
        client_id: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_consumer_identifier(client_id).map_err(|_| Error::InvalidClientId)?;
        let mut url = self
            .origin
            .join("api/v1/management/clients/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(client_id)
            .push("lifecycle");
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Read one management operation through the management origin. Same
    /// validation, bearer flow, cache, and single-401-retry as contribution reads.
    pub async fn get_management_operation(&self, operation_id: &str) -> Result<Value, Error> {
        validate_operation_id(operation_id)?;
        let url = self
            .origin
            .join(&format!("api/v1/management/operations/{operation_id}"))
            .map_err(|_| Error::InvalidOrigin)?;
        self.get_with_retry(&url).await
    }

    /// Read one client-lifecycle operation through the management origin.
    pub async fn get_client_lifecycle_operation(&self, operation_id: &str) -> Result<Value, Error> {
        validate_operation_id(operation_id)?;
        let url = self
            .origin
            .join(&format!(
                "api/v1/management/client-lifecycle-operations/{operation_id}"
            ))
            .map_err(|_| Error::InvalidOrigin)?;
        self.get_with_retry(&url).await
    }

    /// Read the manager's tenant-scoped committed business history. The query is the raw
    /// percent-encoded query component supplied by the bridge; it is validated against the
    /// endpoint's allowlist before attaching it to the origin URL.
    pub async fn get_operator_history(&self, query: &str) -> Result<Value, Error> {
        let query = validate_management_history_query(query)?;
        let mut url = self
            .origin
            .join("api/v1/management/history")
            .map_err(|_| Error::InvalidOrigin)?;
        if !query.is_empty() {
            url.set_query(Some(&query));
        }
        self.get_with_retry(&url).await
    }

    /// Read one authorized tenant history event.
    pub async fn get_operator_history_detail(&self, event_id: &str) -> Result<Value, Error> {
        validate_event_id(event_id)?;
        let url = self
            .origin
            .join("api/v1/management/history/")
            .map_err(|_| Error::InvalidOrigin)?;
        let mut url = url;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(event_id);
        self.get_with_retry(&url).await
    }

    /// Read the authoritative live client inventory. This is sourced from service authority,
    /// including clients approved through registration, rather than reconstructed from console
    /// telemetry or business history.
    pub async fn get_operator_clients(&self) -> Result<Value, Error> {
        let url = self
            .origin
            .join("api/v1/management/clients")
            .map_err(|_| Error::InvalidOrigin)?;
        self.get_with_retry(&url).await
    }

    /// Record an approval or refusal on one pending request. Request identifiers are the
    /// filing operation digests, so they validate as operation ids.
    pub async fn decide_registration_request(
        &self,
        request_id: &str,
        approve: bool,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_operation_id(request_id)?;
        let action = if approve { "approve" } else { "refuse" };
        let url = self
            .origin
            .join(&format!(
                "api/v1/management/registration-requests/{request_id}/{action}"
            ))
            .map_err(|_| Error::InvalidOrigin)?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// List registration requests in filing order, filtered by decision state.
    pub async fn list_registration_requests(&self, status: &str) -> Result<Value, Error> {
        if !matches!(status, "pending" | "approved" | "refused" | "all") {
            return Err(Error::InvalidRegistrationStatus);
        }
        let url = self
            .origin
            .join(&format!(
                "api/v1/management/registration-requests?status={status}"
            ))
            .map_err(|_| Error::InvalidOrigin)?;
        self.get_with_retry(&url).await
    }

    /// Read one registration request and its decision, if any.
    pub async fn get_registration_request(&self, request_id: &str) -> Result<Value, Error> {
        validate_operation_id(request_id)?;
        let url = self
            .origin
            .join(&format!(
                "api/v1/management/registration-requests/{request_id}"
            ))
            .map_err(|_| Error::InvalidOrigin)?;
        self.get_with_retry(&url).await
    }
}
