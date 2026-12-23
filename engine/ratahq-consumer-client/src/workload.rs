//! Contribution, presentation grants, projection and workload history operations.

use ratahq_contract::HistoryFilter;
use serde_json::Value;

use crate::{
    ConsumerClient, Error, PassportQuery, SignedEvidence, endpoints,
    validate::validate_history_filter,
};

impl ConsumerClient {
    /// Read a live trust opinion. The JSON body carries the passport presentation bindings;
    /// this read sends no Idempotency-Key and preserves abstentions and absent values.
    pub async fn get_trust_opinion(&self, body: &Value) -> Result<Value, Error> {
        let url = endpoints::trust_opinion_url(&self.origin)?;
        self.post_read_url(&url, body).await
    }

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

    /// Enrol one stable account reference from this application's workload.
    /// The service returns the application-scoped membership handle; `account_ref`
    /// is sent only in the JSON body and idempotency stays in its header.
    pub async fn enrol_member(
        &self,
        account_ref: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        crate::validate::validate_membership_account_ref(account_ref)?;
        let url = endpoints::membership_enrolment_url(&self.origin)?;
        self.post_url(
            &url,
            &serde_json::json!({"account_ref": account_ref}),
            idempotency,
            None,
            None,
        )
        .await
    }

    /// Read one membership in the authenticated workload's own application.
    pub async fn get_membership(&self, handle: &str) -> Result<Value, Error> {
        let url = endpoints::membership_url(&self.origin, handle)?;
        self.get_with_retry(&url).await
    }

    /// Issue a first-binding invitation for an unclaimed membership in this application.
    /// The body carries `{created_at_unix_seconds}` and idempotency stays in its header.
    pub async fn issue_membership_invitation(
        &self,
        handle: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::membership_invitations_url(&self.origin, handle)?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Sign one evidence record with this client's credential and submit it. `unsigned` is
    /// `{kind, content, provenance, authority, protected_references, retention}`; the
    /// `Idempotency-Key` is the content's own `envelope.idempotency_key`.
    pub async fn submit_evidence_record(&self, unsigned: &Value) -> Result<Value, Error> {
        let signed = SignedEvidence::sign_record(&self.credential, unsigned)?;
        self.submit_signed_evidence(&signed).await
    }

    /// Sign one evidence lifecycle transition and submit it. `unsigned` is
    /// `{content, provenance}`; the `Idempotency-Key` is the content's own `idempotency_key`.
    pub async fn submit_evidence_transition(&self, unsigned: &Value) -> Result<Value, Error> {
        let signed = SignedEvidence::sign_transition(&self.credential, unsigned)?;
        self.submit_signed_evidence(&signed).await
    }

    async fn submit_signed_evidence(&self, signed: &SignedEvidence) -> Result<Value, Error> {
        let url = endpoints::evidence_url(&self.origin, signed.route())?;
        self.post_url(
            &url,
            signed.body(),
            Some(signed.idempotency_key()),
            None,
            None,
        )
        .await
    }

    /// `GET /api/v1/access`: when this workload's access ends, and whether it is in the last 60
    /// days (`renewal_due`). Only the operator can renew it.
    pub async fn get_access(&self) -> Result<Value, Error> {
        let url = endpoints::access_url(&self.origin)?;
        self.get_with_retry(&url).await
    }

    /// `GET /api/v1/evidence/platform-handle`: this application's platform handle, as the
    /// service derives it (equal to [`crate::platform_handle`] of the workload's tenant and
    /// application).
    pub async fn get_platform_handle(&self) -> Result<Value, Error> {
        let url = endpoints::evidence_platform_handle_url(&self.origin)?;
        self.get_with_retry(&url).await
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
        crate::validate::validate_idempotency_key(owner_presentation_grant_id)
            .map_err(|_| Error::InvalidProjectionBinding)?;
        let url = endpoints::passport_grants_url(&self.origin)?;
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
        let mut url =
            endpoints::passport_grant_url(&self.origin, owner_presentation_grant_id, None)?;
        url.query_pairs_mut().append_pair("subject", subject);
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
        let url = endpoints::passport_reliability_derivation_url(&self.origin)?;
        self.post_read_url(&url, body).await
    }

    /// Project Contextual Passport v2 room moderation. The body is
    /// `{room_id, grouping, input}`; the room declaration and moderation policy are
    /// catalog-owned, and the grouping must name the caller's own tenant/application/room.
    pub async fn project_passport_room_moderation(&self, body: &Value) -> Result<Value, Error> {
        let url = endpoints::passport_room_moderation_url(&self.origin)?;
        self.post_read_url(&url, body).await
    }

    pub async fn get_passport_projection(&self, query: &PassportQuery<'_>) -> Result<Value, Error> {
        let url = endpoints::passport_projection_url(&self.origin, query)?;
        self.get_with_retry(&url).await
    }

    /// Read the workload's own committed business history.
    pub async fn get_consumer_history(&self, filter: &HistoryFilter) -> Result<Value, Error> {
        validate_history_filter(filter)?;
        let body = serde_json::to_value(filter).map_err(|_| Error::InvalidHistoryQuery)?;
        let url = endpoints::history_url(&self.origin)?;
        self.post_read_url(&url, &body).await
    }

    /// Read one history event under the workload's own authorization.
    pub async fn get_consumer_history_detail(&self, event_id: &str) -> Result<Value, Error> {
        let (url, body) = endpoints::history_detail_request(&self.origin, event_id)?;
        self.post_read_url(&url, &body).await
    }

    /// File a self-service registration request. The body carries public key material only;
    /// applicant secrets never leave the applicant.
    pub async fn file_registration_request(
        &self,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::registration_filing_url(&self.origin)?;
        self.post_url(&url, body, idempotency, None, None).await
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
        let url =
            endpoints::passport_grant_url(&self.origin, owner_presentation_grant_id, Some(action))?;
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
