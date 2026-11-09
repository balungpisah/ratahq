//! Identity-adjudication role methods.
//!
//! These endpoints use the same cached management bearer as the other operator methods, but
//! their coordinate validation and route vocabulary are distinct. Keeping them together makes
//! the separate adjudicator surface auditable without changing `ConsumerClient`'s public type.

use serde_json::Value;
use url::Url;

use super::{ConsumerClient, Error, validate_operation_id};

impl ConsumerClient {
    /// Read one canonical person's identity state. `subject` is the canonical person id, never
    /// a membership handle.
    pub async fn get_identity_person(&self, subject: &str) -> Result<Value, Error> {
        let url = self.identity_url(&format!("persons/{}", identity_segment(subject)?))?;
        self.get_with_retry(&url).await
    }

    /// Open a suspected-duplicate or contested resolution case against one person.
    pub async fn open_identity_resolution_case(
        &self,
        subject: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = self.identity_url(&format!(
            "persons/{}/resolution-cases",
            identity_segment(subject)?
        ))?;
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
        let url = self.identity_url(&format!(
            "persons/{}/resolution-cases/{}/close",
            identity_segment(subject)?,
            identity_segment(case)?
        ))?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Canonicalize a provisional person.
    pub async fn canonicalize_identity_person(
        &self,
        subject: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = self.identity_url(&format!(
            "persons/{}/canonicalize",
            identity_segment(subject)?
        ))?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Record a compromise of the person's control (the emergency fence).
    pub async fn compromise_identity_person(
        &self,
        subject: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = self.identity_url(&format!(
            "persons/{}/compromise",
            identity_segment(subject)?
        ))?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// File a dual-control `merge` or `split` proposal.
    pub async fn propose_identity_change(
        &self,
        kind: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        let url = self.identity_url(&format!("{}-proposals", proposal_kind(kind)?))?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    /// Read one dual-control proposal of `kind`.
    pub async fn get_identity_proposal(
        &self,
        kind: &str,
        proposal_id: &str,
    ) -> Result<Value, Error> {
        validate_operation_id(proposal_id)?;
        let url =
            self.identity_url(&format!("{}-proposals/{proposal_id}", proposal_kind(kind)?))?;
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
        let url = self.identity_url(&format!(
            "{}-proposals/{proposal_id}/{decision}",
            proposal_kind(kind)?
        ))?;
        self.post_url(&url, body, idempotency, None, None).await
    }

    fn identity_url(&self, path: &str) -> Result<Url, Error> {
        self.origin
            .join(&format!("api/v1/management/identity/{path}"))
            .map_err(|_| Error::InvalidOrigin)
    }
}

/// A canonical identity path coordinate (subject or case id). The consumer identifier grammar
/// has no `/`, `%`, `?` or `#`, so the value is one literal path segment.
fn identity_segment(value: &str) -> Result<&str, Error> {
    if ratahq_contract::valid_consumer_identifier(value) {
        Ok(value)
    } else {
        Err(Error::InvalidIdentityCoordinate)
    }
}

fn proposal_kind(kind: &str) -> Result<&str, Error> {
    if matches!(kind, "merge" | "split") {
        Ok(kind)
    } else {
        Err(Error::InvalidIdentityCoordinate)
    }
}
