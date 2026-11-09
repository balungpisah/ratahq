//! Contribution, presentation grants, projection and workload history operations.

use super::{
    ConsumerClient, Error, PassportQuery, endpoints, normalize_consumer_history_query,
    validate_idempotency_key,
};
use serde_json::Value;

impl ConsumerClient {
    pub async fn submit_typed_claim(
        &self,
        body: &Value,
        expected_participation_epoch: u64,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::contribution_typed_claims_url(
            &self.origin,
            expected_participation_epoch,
            owner_presentation_grant_id,
        )?;
        self.post_url(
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
        body: &Value,
        expected_participation_epoch: u64,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::contribution_lifecycle_events_url(
            &self.origin,
            expected_participation_epoch,
        )?;
        self.post_url(
            &url,
            body,
            idempotency,
            Some(expected_participation_epoch),
            None,
        )
        .await
    }

    pub async fn get_dispute_state(&self, claim_id: &str) -> Result<Value, Error> {
        let url = endpoints::contribution_dispute_url(&self.origin, claim_id)?;
        self.get_with_retry(&url).await
    }

    /// Register a standalone owner presentation grant for passport projection reads.
    pub async fn register_owner_presentation_grant(
        &self,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_idempotency_key(owner_presentation_grant_id)
            .map_err(|_| Error::InvalidProjectionBinding)?;
        let url = endpoints::api_url(&self.origin, "api/v1/passport/grants")?;
        self.post_url(
            &url,
            body,
            idempotency,
            None,
            Some(owner_presentation_grant_id),
        )
        .await
    }

    /// Read one grant id for a membership: the stored terms when the grant exists, and
    /// always the membership's current consent revision for compare-and-swap mutation.
    pub async fn inspect_owner_presentation_grant(
        &self,
        owner_presentation_grant_id: &str,
        subject: &str,
    ) -> Result<Value, Error> {
        validate_idempotency_key(owner_presentation_grant_id)
            .map_err(|_| Error::InvalidProjectionBinding)?;
        let mut url = self
            .origin
            .join("api/v1/passport/grants/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(owner_presentation_grant_id);
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("subject", subject);
        }
        self.get_with_retry(&url).await
    }

    /// Withdraw one owner presentation grant. The body carries `{subject,
    /// expected_consent_revision}`; the path grant id is also echoed in the
    /// owner-presentation-grant-id header for binding.
    pub async fn withdraw_owner_presentation_grant(
        &self,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post_owner_grant_lifecycle("withdraw", body, owner_presentation_grant_id, idempotency)
            .await
    }

    /// Supersede one owner presentation grant with replacement terms. The body carries
    /// `{subject, purpose, recipient, period_starts_at_unix_seconds,
    /// period_ends_at_unix_seconds, expected_consent_revision}`.
    pub async fn supersede_owner_presentation_grant(
        &self,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post_owner_grant_lifecycle("supersede", body, owner_presentation_grant_id, idempotency)
            .await
    }

    /// Narrow one owner presentation grant to a strictly contained period. The body
    /// carries `{subject, period_starts_at_unix_seconds, period_ends_at_unix_seconds,
    /// expected_consent_revision}`.
    pub async fn narrow_owner_presentation_grant(
        &self,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post_owner_grant_lifecycle("narrow", body, owner_presentation_grant_id, idempotency)
            .await
    }

    /// Derive a Contextual Passport v2 reliability snapshot from governed evidence. The body
    /// names only `{key, declarations, mapping_hops}`; the parameter set, ledger keys, and
    /// manifest governor are service-held governed configuration.
    pub async fn derive_passport_reliability(&self, body: &Value) -> Result<Value, Error> {
        self.post("api/v1/passport/reliability-derivation", body, None)
            .await
    }

    /// Project Contextual Passport v2 room moderation. The body is
    /// `{room_id, grouping, input}`; the room declaration and moderation policy are
    /// catalog-owned, and the grouping must name the caller's own tenant/application/room.
    pub async fn project_passport_room_moderation(&self, body: &Value) -> Result<Value, Error> {
        self.post("api/v1/passport/room-moderation-projection", body, None)
            .await
    }

    pub async fn get_passport_projection(&self, query: &PassportQuery<'_>) -> Result<Value, Error> {
        let url = endpoints::passport_projection_url(&self.origin, query)?;
        self.get_with_retry(&url).await
    }

    /// Read the workload's own committed business history.
    pub async fn get_consumer_history(&self, query: &Value) -> Result<Value, Error> {
        let body = normalize_consumer_history_query(query)?;
        let url = endpoints::history_url(&self.origin)?;
        self.post_url(&url, &body, None, None, None).await
    }

    /// Read one history event under the workload's own authorization.
    pub async fn get_consumer_history_detail(&self, event_id: &str) -> Result<Value, Error> {
        let (url, body) = endpoints::history_detail_request(&self.origin, event_id)?;
        self.post_url(&url, &body, None, None, None).await
    }

    /// File a self-service registration request. The body carries public key material only;
    /// applicant secrets never leave the applicant. Any submission-scoped credential files.
    pub async fn file_registration_request(
        &self,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post("api/v1/registration-requests", body, idempotency)
            .await
    }

    /// Shared POST for the grant lifecycle routes: the grant id lives in the path segment
    /// and is echoed in the owner-presentation-grant-id header for binding.
    async fn post_owner_grant_lifecycle(
        &self,
        action: &str,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_idempotency_key(owner_presentation_grant_id)
            .map_err(|_| Error::InvalidProjectionBinding)?;
        let mut url = self
            .origin
            .join("api/v1/passport/grants/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(owner_presentation_grant_id)
            .push(action);
        self.post_url(
            &url,
            body,
            idempotency,
            None,
            Some(owner_presentation_grant_id),
        )
        .await
    }
}
