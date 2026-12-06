//! Calls made with a caller-supplied assertion: one exchange, one request, no retry.

use ratahq_contract::HistoryFilter;
use serde_json::Value;
use std::time::Duration;
use url::Url;

use crate::{
    AssertionBearer, AssertionGrant, Error, PassportQuery, SignedEvidence, endpoints,
    evidence::EvidenceRoute,
    transport::{
        ExchangedToken, PostHeaders, build_http_client, exchange_assertion, now, send_get,
        send_post, send_public_post, write_key,
    },
    validate::{
        validate_caller, validate_history_filter, validate_membership_account_ref,
        validate_membership_handle, validate_origin, validate_status_challenge_body,
        validate_status_check_body,
    },
};

impl AssertionBearer {
    /// Exchange one supplied assertion and read a live trust opinion without an idempotency header.
    pub async fn get_trust_opinion(
        &self,
        client_id: &str,
        assertion: &str,
        body: &Value,
    ) -> Result<Value, Error> {
        let url = endpoints::trust_opinion_url(&self.origin)?;
        self.post_once(client_id, assertion, &url, body, PostHeaders::default())
            .await
    }

    pub fn new(origin: &str, timeout: Duration) -> Result<Self, Error> {
        let origin = validate_origin(origin)?;
        let http = build_http_client(timeout)?;
        Ok(Self { http, origin })
    }

    /// Exchange for metadata only. Proves the assertion is live without
    /// disclosing anything bearer-shaped to the caller.
    pub async fn verify(&self, client_id: &str, assertion: &str) -> Result<AssertionGrant, Error> {
        validate_caller(client_id, assertion)?;
        let exchanged = self.exchange(client_id, assertion).await?;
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
        let url = endpoints::contribution_typed_claims_url(
            &self.origin,
            expected_participation_epoch,
            owner_presentation_grant_id,
        )?;
        let key = write_key(idempotency)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            body,
            PostHeaders {
                idempotency_key: Some(&key),
                expected_epoch: Some(expected_participation_epoch),
                owner_presentation_grant_id: Some(owner_presentation_grant_id),
            },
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
        let url = endpoints::contribution_lifecycle_events_url(
            &self.origin,
            expected_participation_epoch,
        )?;
        let key = write_key(idempotency)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            body,
            PostHeaders {
                idempotency_key: Some(&key),
                expected_epoch: Some(expected_participation_epoch),
                owner_presentation_grant_id: None,
            },
        )
        .await
    }

    /// Enrol one stable account reference with the supplied workload assertion.
    pub async fn enrol_member(
        &self,
        client_id: &str,
        assertion: &str,
        account_ref: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_membership_account_ref(account_ref)?;
        let url = endpoints::membership_enrolment_url(&self.origin)?;
        let key = write_key(idempotency)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            &serde_json::json!({"account_ref": account_ref}),
            PostHeaders {
                idempotency_key: Some(&key),
                expected_epoch: None,
                owner_presentation_grant_id: None,
            },
        )
        .await
    }

    /// Read one membership in the authenticated workload's own application.
    pub async fn get_membership(
        &self,
        client_id: &str,
        assertion: &str,
        handle: &str,
    ) -> Result<Value, Error> {
        validate_membership_handle(handle)?;
        let url = endpoints::membership_url(&self.origin, handle)?;
        self.get_once(client_id, assertion, &url).await
    }

    /// Issue a first-binding invitation for an unclaimed membership with the supplied assertion.
    pub async fn issue_membership_invitation(
        &self,
        client_id: &str,
        assertion: &str,
        handle: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::membership_invitations_url(&self.origin, handle)?;
        let key = write_key(idempotency)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            body,
            PostHeaders {
                idempotency_key: Some(&key),
                expected_epoch: None,
                owner_presentation_grant_id: None,
            },
        )
        .await
    }

    /// Submit an evidence record signed where the seed lives (see
    /// [`SignedEvidence::from_signed_record`]). One exchange, one request, no retry.
    pub async fn submit_evidence_record(
        &self,
        client_id: &str,
        assertion: &str,
        signed: &SignedEvidence,
    ) -> Result<Value, Error> {
        self.submit_evidence(client_id, assertion, signed, EvidenceRoute::Record)
            .await
    }

    /// Submit an evidence lifecycle transition signed where the seed lives.
    pub async fn submit_evidence_transition(
        &self,
        client_id: &str,
        assertion: &str,
        signed: &SignedEvidence,
    ) -> Result<Value, Error> {
        self.submit_evidence(client_id, assertion, signed, EvidenceRoute::Transition)
            .await
    }

    async fn submit_evidence(
        &self,
        client_id: &str,
        assertion: &str,
        signed: &SignedEvidence,
        route: EvidenceRoute,
    ) -> Result<Value, Error> {
        if signed.route() != route {
            return Err(Error::InvalidEvidence(match route {
                EvidenceRoute::Record => "a transition request is not an evidence record".into(),
                EvidenceRoute::Transition => {
                    "a record request is not an evidence transition".into()
                }
            }));
        }
        let url = endpoints::evidence_url(&self.origin, route)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            signed.body(),
            PostHeaders {
                idempotency_key: Some(signed.idempotency_key()),
                expected_epoch: None,
                owner_presentation_grant_id: None,
            },
        )
        .await
    }

    /// `GET /api/v1/evidence/platform-handle` with a caller-supplied assertion.
    pub async fn get_platform_handle(
        &self,
        client_id: &str,
        assertion: &str,
    ) -> Result<Value, Error> {
        let url = endpoints::evidence_platform_handle_url(&self.origin)?;
        self.get_once(client_id, assertion, &url).await
    }

    pub async fn get_dispute_state(
        &self,
        client_id: &str,
        assertion: &str,
        claim_id: &str,
    ) -> Result<Value, Error> {
        let url = endpoints::contribution_dispute_url(&self.origin, claim_id)?;
        self.get_once(client_id, assertion, &url).await
    }

    pub async fn get_passport_projection(
        &self,
        client_id: &str,
        assertion: &str,
        query: &PassportQuery<'_>,
    ) -> Result<Value, Error> {
        let url = endpoints::passport_projection_url(&self.origin, query)?;
        self.get_once(client_id, assertion, &url).await
    }

    /// Register a standalone owner presentation grant using a caller-supplied assertion.
    pub async fn register_owner_presentation_grant(
        &self,
        client_id: &str,
        assertion: &str,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        crate::validate::validate_idempotency_key(owner_presentation_grant_id)
            .map_err(|_| Error::InvalidProjectionBinding)?;
        let url = endpoints::passport_grants_url(&self.origin)?;
        let key = write_key(idempotency)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            body,
            PostHeaders {
                idempotency_key: Some(&key),
                expected_epoch: None,
                owner_presentation_grant_id: Some(owner_presentation_grant_id),
            },
        )
        .await
    }

    /// Read one owner presentation grant for a membership using a caller-supplied assertion.
    pub async fn inspect_owner_presentation_grant(
        &self,
        client_id: &str,
        assertion: &str,
        owner_presentation_grant_id: &str,
        subject: &str,
    ) -> Result<Value, Error> {
        let mut url =
            endpoints::passport_grant_url(&self.origin, owner_presentation_grant_id, None)?;
        url.query_pairs_mut().append_pair("subject", subject);
        self.get_once(client_id, assertion, &url).await
    }

    /// Withdraw one owner presentation grant using a caller-supplied assertion.
    pub async fn withdraw_owner_presentation_grant(
        &self,
        client_id: &str,
        assertion: &str,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post_owner_grant_lifecycle(
            client_id,
            assertion,
            "withdraw",
            body,
            owner_presentation_grant_id,
            idempotency,
        )
        .await
    }

    /// Supersede one owner presentation grant using a caller-supplied assertion.
    pub async fn supersede_owner_presentation_grant(
        &self,
        client_id: &str,
        assertion: &str,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post_owner_grant_lifecycle(
            client_id,
            assertion,
            "supersede",
            body,
            owner_presentation_grant_id,
            idempotency,
        )
        .await
    }

    /// Narrow one owner presentation grant using a caller-supplied assertion.
    pub async fn narrow_owner_presentation_grant(
        &self,
        client_id: &str,
        assertion: &str,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post_owner_grant_lifecycle(
            client_id,
            assertion,
            "narrow",
            body,
            owner_presentation_grant_id,
            idempotency,
        )
        .await
    }

    async fn post_owner_grant_lifecycle(
        &self,
        client_id: &str,
        assertion: &str,
        action: &str,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url =
            endpoints::passport_grant_url(&self.origin, owner_presentation_grant_id, Some(action))?;
        let key = write_key(idempotency)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            body,
            PostHeaders {
                idempotency_key: Some(&key),
                expected_epoch: None,
                owner_presentation_grant_id: Some(owner_presentation_grant_id),
            },
        )
        .await
    }

    /// Read the authenticated workload's committed business history. One supplied assertion is
    /// exchanged exactly once and the resulting bearer is used for exactly one history request.
    pub async fn get_consumer_history(
        &self,
        client_id: &str,
        assertion: &str,
        filter: &HistoryFilter,
    ) -> Result<Value, Error> {
        validate_history_filter(filter)?;
        let body = serde_json::to_value(filter).map_err(|_| Error::InvalidHistoryQuery)?;
        let url = endpoints::history_url(&self.origin)?;
        self.post_once(client_id, assertion, &url, &body, PostHeaders::default())
            .await
    }

    /// Read one history event under the same workload authorization as its page query.
    pub async fn get_consumer_history_detail(
        &self,
        client_id: &str,
        assertion: &str,
        event_id: &str,
    ) -> Result<Value, Error> {
        let (url, body) = endpoints::history_detail_request(&self.origin, event_id)?;
        self.post_once(client_id, assertion, &url, &body, PostHeaders::default())
            .await
    }

    /// Issue a public applicant status challenge. This deliberately bypasses token exchange:
    /// status proof is a separate capability domain and must never be converted into a workload
    /// bearer. The body is validated before it leaves the process.
    pub async fn issue_status_challenge(&self, body: &Value) -> Result<Value, Error> {
        validate_status_challenge_body(body)?;
        let url = endpoints::registration_status_challenge_url(&self.origin)?;
        send_public_post(&self.http, &url, body).await
    }

    /// Consume a dedicated applicant status proof. No token exchange or workload credential is
    /// involved. The endpoint can only return the public registration status envelope.
    pub async fn check_registration_status(&self, body: &Value) -> Result<Value, Error> {
        validate_status_check_body(body)?;
        let url = endpoints::registration_status_url(&self.origin)?;
        send_public_post(&self.http, &url, body).await
    }

    async fn exchange(&self, client_id: &str, assertion: &str) -> Result<ExchangedToken, Error> {
        let current = now()?;
        exchange_assertion(
            &self.http,
            &endpoints::token_url(&self.origin)?,
            client_id,
            assertion,
            current,
        )
        .await
    }

    async fn post_once(
        &self,
        client_id: &str,
        assertion: &str,
        url: &Url,
        body: &Value,
        headers: PostHeaders<'_>,
    ) -> Result<Value, Error> {
        validate_caller(client_id, assertion)?;
        let exchanged = self.exchange(client_id, assertion).await?;
        send_post(&self.http, url, body, headers, &exchanged.access_token).await
    }

    async fn get_once(&self, client_id: &str, assertion: &str, url: &Url) -> Result<Value, Error> {
        validate_caller(client_id, assertion)?;
        let exchanged = self.exchange(client_id, assertion).await?;
        send_get(&self.http, url, &exchanged.access_token).await
    }
}
