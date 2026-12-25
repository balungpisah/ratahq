//! Identity-adjudication role methods.
//!
//! These endpoints use the same cached management bearer as the other operator methods, but
//! their coordinate validation and route vocabulary are distinct. Keeping them together makes
//! the separate adjudicator surface auditable without changing `ConsumerClient`'s public type.

use serde_json::Value;

use crate::{ConsumerClient, Error, endpoints, validate::validate_operation_id};

impl ConsumerClient {
    /// Read one canonical person's identity state. `subject` is the canonical person id, never
    /// a membership handle.
    pub async fn get_identity_person(&self, subject: &str) -> Result<Value, Error> {
        let url = endpoints::identity_url(&self.origin, &["persons", identity_segment(subject)?])?;
        self.get_with_retry(&url).await
    }

    /// Open a suspected-duplicate or contested resolution case against one person.
    pub async fn open_identity_resolution_case(
        &self,
        subject: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::identity_url(
            &self.origin,
            &["persons", identity_segment(subject)?, "resolution-cases"],
        )?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Close the person's open resolution case `case`.
    pub async fn close_identity_resolution_case(
        &self,
        subject: &str,
        case: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::identity_url(
            &self.origin,
            &[
                "persons",
                identity_segment(subject)?,
                "resolution-cases",
                identity_segment(case)?,
                "close",
            ],
        )?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Canonicalize a provisional person.
    pub async fn canonicalize_identity_person(
        &self,
        subject: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::identity_url(
            &self.origin,
            &["persons", identity_segment(subject)?, "canonicalize"],
        )?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Record a compromise of the person's control (the emergency fence).
    pub async fn compromise_identity_person(
        &self,
        subject: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::identity_url(
            &self.origin,
            &["persons", identity_segment(subject)?, "compromise"],
        )?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Complete a begun identity recovery after its quarantine period.
    pub async fn complete_identity_recovery(
        &self,
        subject: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::identity_url(
            &self.origin,
            &[
                "persons",
                identity_segment(subject)?,
                "recovery",
                "complete",
            ],
        )?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Register an OIDC provider route for one application within the manager's tenant.
    pub async fn register_provider_route(
        &self,
        application_id: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        crate::validate::validate_consumer_identifier(application_id)
            .map_err(|_| Error::InvalidApplicationId)?;
        let url = endpoints::identity_url(
            &self.origin,
            &["applications", application_id, "provider-routes"],
        )?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Read one registered OIDC provider route for an application.
    pub async fn get_provider_route(
        &self,
        application_id: &str,
        route: &str,
    ) -> Result<Value, Error> {
        crate::validate::validate_consumer_identifier(application_id)
            .map_err(|_| Error::InvalidApplicationId)?;
        let url = endpoints::identity_url(
            &self.origin,
            &[
                "applications",
                application_id,
                "provider-routes",
                identity_segment(route)?,
            ],
        )?;
        self.get_with_retry(&url).await
    }

    /// Rotate the verification keys of one registered OIDC provider route.
    pub async fn rotate_provider_route_keys(
        &self,
        application_id: &str,
        route: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        crate::validate::validate_consumer_identifier(application_id)
            .map_err(|_| Error::InvalidApplicationId)?;
        let url = endpoints::identity_url(
            &self.origin,
            &[
                "applications",
                application_id,
                "provider-routes",
                identity_segment(route)?,
                "keys",
            ],
        )?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Withdraw one registered OIDC provider route.
    pub async fn withdraw_provider_route(
        &self,
        application_id: &str,
        route: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        crate::validate::validate_consumer_identifier(application_id)
            .map_err(|_| Error::InvalidApplicationId)?;
        let url = endpoints::identity_url(
            &self.origin,
            &[
                "applications",
                application_id,
                "provider-routes",
                identity_segment(route)?,
                "withdraw",
            ],
        )?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Read what there is to return of one person's account.
    pub async fn get_identity_return_candidate(&self, subject: &str) -> Result<Value, Error> {
        let url = endpoints::identity_url(
            &self.origin,
            &["persons", identity_segment(subject)?, "return"],
        )?;
        self.get_with_retry(&url).await
    }

    /// Read one approved return of an account.
    pub async fn get_identity_return(&self, return_id: &str) -> Result<Value, Error> {
        validate_operation_id(return_id)?;
        let url = endpoints::identity_url(&self.origin, &["returns", return_id])?;
        self.get_with_retry(&url).await
    }

    /// Make the notice of an approved return. The answer is the only one with its objection
    /// code: put it into the notice and nowhere else.
    pub async fn make_identity_return_notice(
        &self,
        return_id: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.decide_return(return_id, &["notice"], body, idempotency)
            .await
    }

    /// Record that the person was told of the return. The wait begins.
    pub async fn record_identity_return_notice(
        &self,
        return_id: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.decide_return(return_id, &["notice", "recorded"], body, idempotency)
            .await
    }

    /// Stop an open return.
    pub async fn stop_identity_return(
        &self,
        return_id: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.decide_return(return_id, &["stop"], body, idempotency)
            .await
    }

    async fn decide_return(
        &self,
        return_id: &str,
        step: &[&str],
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_operation_id(return_id)?;
        let segments = [&["returns", return_id], step].concat();
        let url = endpoints::identity_url(&self.origin, &segments)?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// File a dual-control `merge`, `split` or `return` proposal.
    pub async fn propose_identity_change(
        &self,
        kind: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = endpoints::identity_url(&self.origin, &[proposals(kind)?])?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Read one dual-control proposal of `kind`.
    pub async fn get_identity_proposal(
        &self,
        kind: &str,
        proposal_id: &str,
    ) -> Result<Value, Error> {
        validate_operation_id(proposal_id)?;
        let url = endpoints::identity_url(&self.origin, &[proposals(kind)?, proposal_id])?;
        self.get_with_retry(&url).await
    }

    /// Approve, withdraw or refuse one dual-control proposal of `kind`.
    pub async fn decide_identity_proposal(
        &self,
        kind: &str,
        proposal_id: &str,
        decision: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_operation_id(proposal_id)?;
        if !matches!(decision, "approve" | "withdraw" | "refuse") {
            return Err(Error::InvalidIdentityCoordinate);
        }
        let url =
            endpoints::identity_url(&self.origin, &[proposals(kind)?, proposal_id, decision])?;
        self.post_url(&url, body, idempotency, None, None).await
    }
}

/// A canonical identity path coordinate (subject or case id).
fn identity_segment(value: &str) -> Result<&str, Error> {
    if ratahq_contract::valid_consumer_identifier(value) {
        Ok(value)
    } else {
        Err(Error::InvalidIdentityCoordinate)
    }
}

/// The proposal collection segment for `kind`.
fn proposals(kind: &str) -> Result<&'static str, Error> {
    match kind {
        "merge" => Ok("merge-proposals"),
        "split" => Ok("split-proposals"),
        "return" => Ok("return-proposals"),
        _ => Err(Error::InvalidIdentityCoordinate),
    }
}
