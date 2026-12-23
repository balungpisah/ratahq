//! Every version-one URL the client builds.
//!
//! Authentication stays with the role that owns it (`AssertionBearer` performs a single
//! assertion exchange while `ConsumerClient` caches and refreshes its own bearer), but the
//! paths and query serialization are one implementation, so the two roles cannot drift apart.
//! Path coordinates are appended with `path_segments_mut().push`, which percent-encodes each one
//! as a single segment.

use serde_json::{Value, json};
use url::Url;

use crate::{
    Error, PassportQuery,
    evidence::EvidenceRoute,
    validate::{validate_claim_identifier, validate_event_id, validate_idempotency_key},
};

fn api_url(origin: &Url, path: &str) -> Result<Url, Error> {
    origin.join(path).map_err(|_| Error::InvalidOrigin)
}

/// `base` (ending in `/`) followed by one encoded path segment per element of `segments`.
fn api_url_with_segments(origin: &Url, base: &str, segments: &[&str]) -> Result<Url, Error> {
    let mut url = api_url(origin, base)?;
    {
        let mut path = url.path_segments_mut().map_err(|_| Error::InvalidOrigin)?;
        path.pop_if_empty();
        for segment in segments {
            path.push(segment);
        }
    }
    Ok(url)
}

pub(crate) fn token_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/token")
}

pub(crate) fn contribution_typed_claims_url(
    origin: &Url,
    expected_participation_epoch: u64,
    owner_presentation_grant_id: &str,
) -> Result<Url, Error> {
    validate_participation_epoch(expected_participation_epoch)?;
    validate_idempotency_key(owner_presentation_grant_id)
        .map_err(|_| Error::InvalidProjectionBinding)?;
    api_url(origin, "api/v1/contribution/typed-claims")
}

pub(crate) fn contribution_lifecycle_events_url(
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

pub(crate) fn evidence_url(origin: &Url, route: EvidenceRoute) -> Result<Url, Error> {
    api_url(
        origin,
        match route {
            EvidenceRoute::Record => "api/v1/evidence/records",
            EvidenceRoute::Transition => "api/v1/evidence/transitions",
        },
    )
}

pub(crate) fn access_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/access")
}

pub(crate) fn evidence_platform_handle_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/evidence/platform-handle")
}

pub(crate) fn membership_enrolment_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/memberships")
}

pub(crate) fn trust_opinion_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/passport/trust-opinion")
}

pub(crate) fn membership_url(origin: &Url, handle: &str) -> Result<Url, Error> {
    crate::validate::validate_membership_handle(handle)?;
    api_url_with_segments(origin, "api/v1/memberships/", &[handle])
}

pub(crate) fn membership_invitations_url(origin: &Url, handle: &str) -> Result<Url, Error> {
    crate::validate::validate_membership_handle(handle)?;
    api_url_with_segments(origin, "api/v1/memberships/", &[handle, "invitations"])
}

pub(crate) fn contribution_dispute_url(origin: &Url, claim_id: &str) -> Result<Url, Error> {
    validate_claim_identifier(claim_id)?;
    api_url_with_segments(
        origin,
        "api/v1/contribution/claims/",
        &[claim_id, "dispute-state"],
    )
}

pub(crate) fn passport_projection_url(
    origin: &Url,
    query: &PassportQuery<'_>,
) -> Result<Url, Error> {
    query.validate()?;
    let mut url = api_url_with_segments(
        origin,
        "api/v1/passport/subjects/",
        &[query.subject, "projection"],
    )?;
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

pub(crate) fn passport_grants_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/passport/grants")
}

/// One grant (`action` `None`) or one of its lifecycle actions.
pub(crate) fn passport_grant_url(
    origin: &Url,
    owner_presentation_grant_id: &str,
    action: Option<&str>,
) -> Result<Url, Error> {
    validate_idempotency_key(owner_presentation_grant_id)
        .map_err(|_| Error::InvalidProjectionBinding)?;
    match action {
        None => api_url_with_segments(
            origin,
            "api/v1/passport/grants/",
            &[owner_presentation_grant_id],
        ),
        Some(action) => api_url_with_segments(
            origin,
            "api/v1/passport/grants/",
            &[owner_presentation_grant_id, action],
        ),
    }
}

pub(crate) fn passport_reliability_derivation_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/passport/reliability-derivation")
}

pub(crate) fn passport_room_moderation_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/passport/room-moderation-projection")
}

pub(crate) fn history_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/history")
}

pub(crate) fn history_detail_request(origin: &Url, event_id: &str) -> Result<(Url, Value), Error> {
    validate_event_id(event_id)?;
    Ok((
        api_url(origin, "api/v1/history/detail")?,
        json!({"event_id": event_id}),
    ))
}

pub(crate) fn registration_filing_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/registration-requests")
}

pub(crate) fn registration_status_challenge_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/registration-status/challenge")
}

pub(crate) fn registration_status_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/registration-status")
}

pub(crate) fn management_applications_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/management/applications")
}

/// `api/v1/management/applications/{application_id}/{rest...}`.
pub(crate) fn management_application_url(
    origin: &Url,
    application_id: &str,
    rest: &[&str],
) -> Result<Url, Error> {
    let mut segments = vec![application_id];
    segments.extend_from_slice(rest);
    api_url_with_segments(origin, "api/v1/management/applications/", &segments)
}

pub(crate) fn management_clients_url(origin: &Url) -> Result<Url, Error> {
    api_url(origin, "api/v1/management/clients")
}

pub(crate) fn management_client_lifecycle_url(origin: &Url, client_id: &str) -> Result<Url, Error> {
    api_url_with_segments(
        origin,
        "api/v1/management/clients/",
        &[client_id, "lifecycle"],
    )
}

pub(crate) fn management_operation_url(origin: &Url, operation_id: &str) -> Result<Url, Error> {
    api_url_with_segments(origin, "api/v1/management/operations/", &[operation_id])
}

pub(crate) fn client_lifecycle_operation_url(
    origin: &Url,
    operation_id: &str,
) -> Result<Url, Error> {
    api_url_with_segments(
        origin,
        "api/v1/management/client-lifecycle-operations/",
        &[operation_id],
    )
}

/// The management history page; `query` is a validated, already-encoded query component.
pub(crate) fn management_history_url(origin: &Url, query: &str) -> Result<Url, Error> {
    let mut url = api_url(origin, "api/v1/management/history")?;
    if !query.is_empty() {
        url.set_query(Some(query));
    }
    Ok(url)
}

pub(crate) fn management_history_detail_url(origin: &Url, event_id: &str) -> Result<Url, Error> {
    api_url_with_segments(origin, "api/v1/management/history/", &[event_id])
}

pub(crate) fn registration_requests_url(origin: &Url, status: &str) -> Result<Url, Error> {
    let mut url = api_url(origin, "api/v1/management/registration-requests")?;
    url.query_pairs_mut().append_pair("status", status);
    Ok(url)
}

/// One registration request (`decision` `None`) or its `approve`/`refuse` action.
pub(crate) fn registration_request_url(
    origin: &Url,
    request_id: &str,
    decision: Option<&str>,
) -> Result<Url, Error> {
    match decision {
        None => api_url_with_segments(
            origin,
            "api/v1/management/registration-requests/",
            &[request_id],
        ),
        Some(decision) => api_url_with_segments(
            origin,
            "api/v1/management/registration-requests/",
            &[request_id, decision],
        ),
    }
}

/// `api/v1/management/identity/{segments...}`.
pub(crate) fn identity_url(origin: &Url, segments: &[&str]) -> Result<Url, Error> {
    api_url_with_segments(origin, "api/v1/management/identity/", segments)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin() -> Url {
        Url::parse("https://example.test/").unwrap()
    }

    #[test]
    fn path_coordinates_are_single_encoded_segments() {
        assert_eq!(
            contribution_dispute_url(&origin(), "example://member/alex/event/3")
                .unwrap()
                .as_str(),
            "https://example.test/api/v1/contribution/claims/example:%2F%2Fmember%2Falex%2Fevent%2F3/dispute-state"
        );
        assert_eq!(
            management_application_url(
                &origin(),
                "application-one",
                &["claims", "a b", "dispute-state"]
            )
            .unwrap()
            .as_str(),
            "https://example.test/api/v1/management/applications/application-one/claims/a%20b/dispute-state"
        );
        assert_eq!(
            registration_requests_url(&origin(), "pending")
                .unwrap()
                .as_str(),
            "https://example.test/api/v1/management/registration-requests?status=pending"
        );
        assert_eq!(
            identity_url(&origin(), &["merge-proposals"])
                .unwrap()
                .as_str(),
            "https://example.test/api/v1/management/identity/merge-proposals"
        );
        assert_eq!(
            management_history_url(&origin(), "").unwrap().as_str(),
            "https://example.test/api/v1/management/history"
        );
    }
}
