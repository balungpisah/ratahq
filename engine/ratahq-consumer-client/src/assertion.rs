use serde_json::Value;
use std::time::Duration;
use url::Url;

use super::endpoints::{
    api_url, contribution_dispute_url, contribution_lifecycle_events_url,
    contribution_typed_claims_url, history_detail_request, history_url, passport_projection_url,
    token_url,
};
use super::{
    AssertionBearer, AssertionGrant, Error, build_http_client, exchange_assertion,
    normalize_consumer_history_query, now, random_id, send_get, send_post, send_public_post,
    validate_consumer_identifier, validate_idempotency_key, validate_origin,
    validate_status_challenge_body, validate_status_check_body, validate_supplied_assertion,
};

impl AssertionBearer {
    pub fn new(origin: &str, timeout: Duration) -> Result<Self, Error> {
        let origin = validate_origin(origin)?;
        let http = build_http_client(timeout)?;
        Ok(Self { http, origin })
    }

    /// Exchange for metadata only. Proves the assertion is live without
    /// disclosing anything bearer-shaped to the caller.
    pub async fn verify(&self, client_id: &str, assertion: &str) -> Result<AssertionGrant, Error> {
        validate_consumer_identifier(client_id).map_err(|_| Error::InvalidCredential)?;
        validate_supplied_assertion(assertion)?;
        let current = now()?;
        let exchanged = exchange_assertion(
            &self.http,
            &token_url(&self.origin)?,
            client_id,
            assertion,
            current,
        )
        .await?;
        Ok(AssertionGrant {
            expires_at: exchanged.expires_at,
            scope: exchanged.scope,
        })
    }

    pub async fn submit_typed_claim(
        &self,
        client_id: &str,
        assertion: &str,
        body: &Value,
        expected_participation_epoch: u64,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = contribution_typed_claims_url(
            &self.origin,
            expected_participation_epoch,
            owner_presentation_grant_id,
        )?;
        self.post_once(
            client_id,
            assertion,
            &url,
            body,
            idempotency,
            Some(expected_participation_epoch),
            Some(owner_presentation_grant_id),
        )
        .await
    }

    pub async fn submit_lifecycle_event(
        &self,
        client_id: &str,
        assertion: &str,
        body: &Value,
        expected_participation_epoch: u64,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = contribution_lifecycle_events_url(&self.origin, expected_participation_epoch)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            body,
            idempotency,
            Some(expected_participation_epoch),
            None,
        )
        .await
    }

    pub async fn get_dispute_state(
        &self,
        client_id: &str,
        assertion: &str,
        claim_id: &str,
    ) -> Result<Value, Error> {
        let url = contribution_dispute_url(&self.origin, claim_id)?;
        self.get_once(client_id, assertion, &url).await
    }

    pub async fn get_passport_projection(
        &self,
        client_id: &str,
        assertion: &str,
        query: &super::PassportQuery<'_>,
    ) -> Result<Value, Error> {
        let url = passport_projection_url(&self.origin, query)?;
        self.get_once(client_id, assertion, &url).await
    }

    /// Read the authenticated workload's committed business history. The browser bridge may
    /// pass its request envelope through unchanged; only the history filter fields are forwarded
    /// to the versioned API, so browser assertions and identifiers can never become API body
    /// fields. One supplied assertion is exchanged exactly once and the resulting bearer is
    /// used for exactly one history request.
    pub async fn get_consumer_history(
        &self,
        client_id: &str,
        assertion: &str,
        query: &Value,
    ) -> Result<Value, Error> {
        let body = normalize_consumer_history_query(query)?;
        let url = history_url(&self.origin)?;
        self.post_once(client_id, assertion, &url, &body, None, None, None)
            .await
    }

    /// Read one history event under the same workload authorization as its page query.
    pub async fn get_consumer_history_detail(
        &self,
        client_id: &str,
        assertion: &str,
        event_id: &str,
    ) -> Result<Value, Error> {
        let (url, body) = history_detail_request(&self.origin, event_id)?;
        self.post_once(client_id, assertion, &url, &body, None, None, None)
            .await
    }

    /// Issue a public applicant status challenge. This deliberately bypasses token exchange:
    /// status proof is a separate capability domain and must never be converted into a workload
    /// bearer. The body is validated before it leaves the process.
    pub async fn issue_status_challenge(&self, body: &Value) -> Result<Value, Error> {
        validate_status_challenge_body(body)?;
        let url = api_url(&self.origin, "api/v1/registration-status/challenge")?;
        send_public_post(&self.http, &url, body).await
    }

    /// Consume a dedicated applicant status proof. No token exchange or workload credential is
    /// involved. The endpoint can only return the public registration status envelope.
    pub async fn check_registration_status(&self, body: &Value) -> Result<Value, Error> {
        validate_status_check_body(body)?;
        let url = api_url(&self.origin, "api/v1/registration-status")?;
        send_public_post(&self.http, &url, body).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn post_once(
        &self,
        client_id: &str,
        assertion: &str,
        url: &Url,
        body: &Value,
        supplied: Option<&str>,
        expected_epoch: Option<u64>,
        owner_presentation_grant_id: Option<&str>,
    ) -> Result<Value, Error> {
        validate_consumer_identifier(client_id).map_err(|_| Error::InvalidCredential)?;
        validate_supplied_assertion(assertion)?;
        let key = match supplied {
            Some(value) => {
                validate_idempotency_key(value).map_err(|_| Error::InvalidIdempotencyKey)?;
                value.to_owned()
            }
            None => random_id()?,
        };
        let current = now()?;
        let exchanged = exchange_assertion(
            &self.http,
            &token_url(&self.origin)?,
            client_id,
            assertion,
            current,
        )
        .await?;
        send_post(
            &self.http,
            url,
            body,
            &key,
            expected_epoch,
            owner_presentation_grant_id,
            &exchanged.access_token,
        )
        .await
    }

    async fn get_once(&self, client_id: &str, assertion: &str, url: &Url) -> Result<Value, Error> {
        validate_consumer_identifier(client_id).map_err(|_| Error::InvalidCredential)?;
        validate_supplied_assertion(assertion)?;
        let current = now()?;
        let exchanged = exchange_assertion(
            &self.http,
            &token_url(&self.origin)?,
            client_id,
            assertion,
            current,
        )
        .await?;
        send_get(&self.http, url, &exchanged.access_token).await
    }
}
