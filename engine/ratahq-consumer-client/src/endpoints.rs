//! Shared version-one endpoint construction.
//!
//! Authentication stays with the role that owns it (`AssertionBearer` performs a single
//! assertion exchange while `ConsumerClient` caches and refreshes its own bearer), but the
//! paths and query serialization are one implementation. Keeping these builders private avoids
//! turning transport layout into another public client API while preventing the two roles from
//! drifting apart.

use super::{
    Error, PassportQuery, validate_claim_identifier, validate_event_id, validate_idempotency_key,
};
use serde_json::{Value, json};
use url::Url;

pub(super) fn api_url(origin: &Url, path: &str) -> Result<Url, Error> {
    origin.join(path).map_err(|_| Error::InvalidOrigin)
}

pub(super) fn token_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/token")
}

pub(super) fn contribution_typed_claims_url(
    origin: &Url,
    expected_participation_epoch: u64,
    owner_presentation_grant_id: &str,
) -> Result<Url, Error> {
    validate_participation_epoch(expected_participation_epoch)?;
    validate_idempotency_key(owner_presentation_grant_id)
        .map_err(|_| Error::InvalidProjectionBinding)?;
    api_url(origin, "api/v1/contribution/typed-claims")
}

pub(super) fn contribution_lifecycle_events_url(
    origin: &Url,
    expected_participation_epoch: u64,
) -> Result<Url, Error> {
    validate_participation_epoch(expected_participation_epoch)?;
    api_url(origin, "api/v1/contribution/lifecycle-events")
}

fn validate_participation_epoch(epoch: u64) -> Result<(), Error> {
    if epoch == 0 {
        return Err(Error::InvalidExpectedParticipationEpoch);
    }
    Ok(())
}

pub(super) fn contribution_dispute_url(origin: &Url, claim_id: &str) -> Result<Url, Error> {
    validate_claim_identifier(claim_id)?;
    let mut url = api_url(origin, "api/v1/contribution/claims/")?;
    url.path_segments_mut()
        .map_err(|_| Error::InvalidOrigin)?
        .pop_if_empty()
        .push(claim_id)
        .push("dispute-state");
    Ok(url)
}

pub(super) fn passport_projection_url(
    origin: &Url,
    query: &PassportQuery<'_>,
) -> Result<Url, Error> {
    query.validate()?;
    let mut url = api_url(origin, "api/v1/passport/subjects/")?;
    url.path_segments_mut()
        .map_err(|_| Error::InvalidOrigin)?
        .pop_if_empty()
        .push(query.subject)
        .push("projection");
    let mut pairs = url.query_pairs_mut();
    pairs
        .append_pair(
            "owner_presentation_grant_id",
            query.owner_presentation_grant_id,
        )
        .append_pair("purpose", query.purpose)
        .append_pair("recipient", query.recipient)
        .append_pair(
            "period_starts_at_unix_seconds",
            &query.period_starts_at_unix_seconds.to_string(),
        )
        .append_pair(
            "period_ends_at_unix_seconds",
            &query.period_ends_at_unix_seconds.to_string(),
        );
    if let Some(after_claim_id) = query.after_claim_id {
        pairs.append_pair("after_claim_id", after_claim_id);
    }
    if !query.sources.is_empty() {
        pairs.append_pair("sources", &query.sources.join(","));
    }
    if let Some(limit) = query.limit {
        pairs.append_pair("limit", &limit.to_string());
    }
    drop(pairs);
    Ok(url)
}

pub(super) fn history_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/history")
}

pub(super) fn history_detail_request(origin: &Url, event_id: &str) -> Result<(Url, Value), Error> {
    validate_event_id(event_id)?;
    Ok((
        api_url(origin, "api/v1/history/detail")?,
        json!({"event_id": event_id}),
    ))
}
