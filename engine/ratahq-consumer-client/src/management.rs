//! Management lifecycle, registration and history operations.

use serde_json::Value;

use crate::{
    ConsumerClient, Error, endpoints,
    validate::{
        validate_claim_identifier, validate_consumer_identifier, validate_event_id,
        validate_management_history_query, validate_operation_id,
    },
};

impl ConsumerClient {
    /// Read one application's claim dispute state within the manager's tenant.
    pub async fn get_management_dispute_state(
        &self,
        application_id: &str,
        claim_id: &str,
    ) -> Result<Value, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        validate_claim_identifier(claim_id)?;
        let url = endpoints::management_application_url(
            &self.origin,
            application_id,
            &["claims", claim_id, "dispute-state"],
        )?;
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
        validate_consumer_identifier(client_id)?;
        let url = endpoints::management_client_lifecycle_url(&self.origin, client_id)?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Suspend or reactivate one application of the manager's tenant.
    ///
    /// The request body is passed through unchanged. A lost response can be retried with the
    /// same caller-supplied idempotency key.
    pub async fn manage_application_lifecycle(
        &self,
        application_id: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        let url =
            endpoints::management_application_url(&self.origin, application_id, &["lifecycle"])?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Read one management operation through the management origin. Same
    /// validation, bearer flow, cache, and single-401-retry as contribution reads.
    pub async fn get_management_operation(&self, operation_id: &str) -> Result<Value, Error> {
        validate_operation_id(operation_id)?;
        let url = endpoints::management_operation_url(&self.origin, operation_id)?;
        self.get_with_retry(&url).await
    }

    /// Read one client-lifecycle operation through the management origin.
    pub async fn get_client_lifecycle_operation(&self, operation_id: &str) -> Result<Value, Error> {
        validate_operation_id(operation_id)?;
        let url = endpoints::client_lifecycle_operation_url(&self.origin, operation_id)?;
        self.get_with_retry(&url).await
    }

    /// Read the manager's tenant-scoped committed business history. The query is the raw
    /// percent-encoded query component supplied by the bridge; it is validated against the
    /// endpoint's allowlist before attaching it to the origin URL.
    pub async fn get_operator_history(&self, query: &str) -> Result<Value, Error> {
        let query = validate_management_history_query(query)?;
        let url = endpoints::management_history_url(&self.origin, &query)?;
        self.get_with_retry(&url).await
    }

    /// Read one authorized tenant history event.
    pub async fn get_operator_history_detail(&self, event_id: &str) -> Result<Value, Error> {
        validate_event_id(event_id)?;
        let url = endpoints::management_history_detail_url(&self.origin, event_id)?;
        self.get_with_retry(&url).await
    }

    /// Read the authoritative live client inventory. This is sourced from service authority,
    /// including clients approved through registration, rather than reconstructed from console
    /// telemetry or business history.
    pub async fn get_operator_clients(&self) -> Result<Value, Error> {
        let url = endpoints::management_clients_url(&self.origin)?;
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
        let decision = if approve { "approve" } else { "refuse" };
        let url = endpoints::registration_request_url(&self.origin, request_id, Some(decision))?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// List registration requests in filing order, filtered by decision state.
    pub async fn list_registration_requests(&self, status: &str) -> Result<Value, Error> {
        if !matches!(status, "pending" | "approved" | "refused" | "all") {
            return Err(Error::InvalidRegistrationStatus);
        }
        let url = endpoints::registration_requests_url(&self.origin, status)?;
        self.get_with_retry(&url).await
    }

    /// Read one registration request and its decision, if any.
    pub async fn get_registration_request(&self, request_id: &str) -> Result<Value, Error> {
        validate_operation_id(request_id)?;
        let url = endpoints::registration_request_url(&self.origin, request_id, None)?;
        self.get_with_retry(&url).await
    }
}
