//! Local input rules: every refusal here happens before a token exchange or any transport.

use ratahq_contract::{HistoryFilter, HistoryQueryError};
use serde::Deserialize as _;
use serde_json::Value;
use url::Url;

use crate::Error;

const MAX_SUPPLIED_ASSERTION_BYTES: usize = 4096;
const MAX_PASSPORT_SOURCES: usize = 8;

/// Canonical opaque consumer idempotency-key profile shared by transport and service.
pub fn validate_idempotency_key(value: &str) -> Result<(), Error> {
    if !ratahq_contract::valid_idempotency_key(value) {
        return Err(Error::InvalidIdempotencyKey);
    }
    Ok(())
}

/// Canonical configured/workload identifier profile.
pub fn validate_consumer_identifier(value: &str) -> Result<(), Error> {
    if !ratahq_contract::valid_consumer_identifier(value) {
        return Err(Error::InvalidClientId);
    }
    Ok(())
}

/// Stable application-local account reference accepted by workload member enrolment.
pub fn validate_membership_account_ref(value: &str) -> Result<(), Error> {
    if !ratahq_contract::valid_consumer_identifier(value) {
        return Err(Error::InvalidMembershipAccountRef);
    }
    Ok(())
}

/// Canonical application-scoped membership handle used by membership reads.
pub fn validate_membership_handle(value: &str) -> Result<(), Error> {
    if value.len() != 32
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(Error::InvalidMembershipHandle);
    }
    Ok(())
}

/// Shape-check a caller-supplied assertion before it travels: bounded, no control characters,
/// three dot-separated parts. The service remains the cryptographic authority; this only keeps
/// malformed input off the wire.
pub fn validate_supplied_assertion(assertion: &str) -> Result<(), Error> {
    if assertion.is_empty()
        || assertion.len() > MAX_SUPPLIED_ASSERTION_BYTES
        || assertion.chars().any(char::is_control)
    {
        return Err(Error::InvalidCredential);
    }
    let mut parts = assertion.split('.');
    let shaped = matches!(
        (parts.next(), parts.next(), parts.next(), parts.next()),
        (Some(h), Some(c), Some(s), None) if !h.is_empty() && !c.is_empty() && !s.is_empty()
    );
    if !shaped {
        return Err(Error::InvalidCredential);
    }
    Ok(())
}

/// A caller of [`crate::AssertionBearer`]: a canonical client id and a shaped assertion. Both
/// refusals are `InvalidCredential` because together they are the caller's credential.
pub(crate) fn validate_caller(client_id: &str, assertion: &str) -> Result<(), Error> {
    validate_consumer_identifier(client_id).map_err(|_| Error::InvalidCredential)?;
    validate_supplied_assertion(assertion)
}

/// Complete binding for one authorized Passport projection page.
///
/// Identifiers are opaque. In particular, `after_claim_id` is sent exactly as
/// the service returned it; the SDK does not parse or assign meaning to it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PassportQuery<'a> {
    pub subject: &'a str,
    pub owner_presentation_grant_id: &'a str,
    pub purpose: &'a str,
    pub recipient: &'a str,
    pub period_starts_at_unix_seconds: u64,
    pub period_ends_at_unix_seconds: u64,
    pub after_claim_id: Option<&'a str>,
    pub limit: Option<u16>,
    /// Explicit source applications for cross-application selection. Sent on the wire as one
    /// comma-separated `sources` query parameter, so each entry must be a canonical
    /// application id (which can never contain a comma). Empty reads the caller's own scope
    /// only.
    /// Until sharing is published, any application but the caller's own is refused.
    pub sources: &'a [&'a str],
}

impl PassportQuery<'_> {
    pub fn validate(&self) -> Result<(), Error> {
        validate_subject_identifier(self.subject)?;
        validate_projection_binding(self.owner_presentation_grant_id)?;
        validate_projection_binding(self.purpose)?;
        validate_projection_binding(self.recipient)?;
        if self.period_starts_at_unix_seconds > self.period_ends_at_unix_seconds {
            return Err(Error::InvalidProjectionBinding);
        }
        if let Some(after_claim_id) = self.after_claim_id {
            // `after_claim_id` carries the service's opaque composite cursor (URL-safe
            // base64 of a complete record key), bounded well past a bare claim id.
            validate_projection_cursor(after_claim_id)?;
        }
        if self.limit.is_some_and(|limit| !(1..=200).contains(&limit)) {
            return Err(Error::InvalidPassportLimit);
        }
        if self.sources.len() > MAX_PASSPORT_SOURCES
            || !self
                .sources
                .iter()
                .all(|source| ratahq_contract::valid_consumer_identifier(source))
        {
            return Err(Error::InvalidPassportSources);
        }
        Ok(())
    }
}

pub(crate) fn validate_claim_identifier(value: &str) -> Result<(), Error> {
    validate_contribution_reference(value, 128)
}

/// The projection continuation cursor is the service's opaque `next_cursor`: URL-safe
/// base64 of a complete `{tenant}\u{1f}{application}\u{1f}{claim_id}` record key, bounded
/// to what the service itself validates (768 bytes covers any in-spec key).
fn validate_projection_cursor(value: &str) -> Result<(), Error> {
    validate_contribution_reference(value, 768)
}

pub(crate) fn validate_event_id(value: &str) -> Result<(), Error> {
    if !ratahq_contract::valid_history_event_id(value) {
        return Err(Error::InvalidHistoryCursor);
    }
    Ok(())
}

fn history_error(error: HistoryQueryError) -> Error {
    match error {
        HistoryQueryError::InvalidCursor => Error::InvalidHistoryCursor,
        HistoryQueryError::QueryTooLong
        | HistoryQueryError::DuplicateParameter
        | HistoryQueryError::InvalidQuery
        | HistoryQueryError::InvalidLimit
        | HistoryQueryError::InvalidTimestamp
        | HistoryQueryError::InvalidRange => Error::InvalidHistoryQuery,
    }
}

pub(crate) fn validate_management_history_query(query: &str) -> Result<String, Error> {
    ratahq_contract::validate_management_history_query(query).map_err(history_error)
}

pub(crate) fn validate_history_filter(filter: &HistoryFilter) -> Result<(), Error> {
    filter.validate().map_err(history_error)
}

/// Read the JSON form of a business-history filter (`business-history-request.schema.json`):
/// exactly the schema's fields, each within the contract's bounds.
pub fn normalize_consumer_history_query(query: &Value) -> Result<HistoryFilter, Error> {
    // serde also reads a struct from a JSON array; the wire form is an object only.
    if !query.is_object() {
        return Err(Error::InvalidHistoryQuery);
    }
    let filter = HistoryFilter::deserialize(query).map_err(|_| Error::InvalidHistoryQuery)?;
    validate_history_filter(&filter)?;
    Ok(filter)
}

pub(crate) fn validate_status_challenge_body(body: &Value) -> Result<(), Error> {
    let object = body
        .as_object()
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    for key in object.keys() {
        if !matches!(key.as_str(), "application_id" | "key_id" | "verifying_key") {
            return Err(Error::InvalidRegistrationStatusRequest);
        }
    }
    let application_id = object
        .get("application_id")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    let key_id = object
        .get("key_id")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    validate_consumer_identifier(application_id)
        .map_err(|_| Error::InvalidRegistrationStatusRequest)?;
    validate_consumer_identifier(key_id).map_err(|_| Error::InvalidRegistrationStatusRequest)?;
    let encoded = object
        .get("verifying_key")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    if !ratahq_contract::valid_verifying_key(encoded) {
        return Err(Error::InvalidRegistrationStatusRequest);
    }
    Ok(())
}

pub(crate) fn validate_status_check_body(body: &Value) -> Result<(), Error> {
    let object = body
        .as_object()
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "challenge_id" | "proof"))
    {
        return Err(Error::InvalidRegistrationStatusRequest);
    }
    let challenge_id = object
        .get("challenge_id")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    let proof = object
        .get("proof")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    if challenge_id.is_empty()
        || challenge_id.len() > 256
        || challenge_id.chars().any(char::is_control)
        || proof.is_empty()
        || proof.len() > 16 * 1024
        || proof.chars().any(char::is_control)
        || proof.split('.').count() != 3
    {
        return Err(Error::InvalidRegistrationStatusRequest);
    }
    Ok(())
}

pub(crate) fn validate_subject_identifier(value: &str) -> Result<(), Error> {
    validate_contribution_reference(value, 512)
}

/// Claim and subject references are opaque contribution vocabulary, not workload identifiers.
/// Mirror the service boundary: bounded, non-empty UTF-8 without control characters. In
/// particular, URI-shaped values are valid and `Url::path_segments_mut().push` safely encodes
/// the embedded slashes as one HTTP path segment. The dot segments "." and ".." are the
/// exception: `push` drops them (it resolves them against the path), so they are refused.
fn validate_contribution_reference(value: &str, max_bytes: usize) -> Result<(), Error> {
    if !ratahq_contract::valid_contribution_reference(value, max_bytes) {
        return Err(Error::InvalidContributionIdentifier);
    }
    Ok(())
}

fn validate_projection_binding(value: &str) -> Result<(), Error> {
    if value.is_empty() || value.len() > 512 || value.chars().any(char::is_control) {
        return Err(Error::InvalidProjectionBinding);
    }
    Ok(())
}

pub(crate) fn validate_operation_id(operation_id: &str) -> Result<(), Error> {
    if !ratahq_contract::valid_operation_id(operation_id) {
        return Err(Error::InvalidOperationId);
    }
    Ok(())
}

/// `Url::parse` trims surrounding whitespace and control characters and strips embedded
/// tabs and newlines; refuse such input instead of letting the parser repair it.
fn has_whitespace_or_control(input: &str) -> bool {
    input
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
}

fn is_loopback_host(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(domain)) => domain == "localhost",
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Validate a RataHQ origin: `https://host[:port]`, or `http://` to a loopback host (a local
/// proxy or SSH tunnel). The input must already be canonical — `Url::parse` would otherwise
/// silently repair it (empty userinfo, `https:host`, dot segments, case, default port) — and
/// may omit only the trailing `/`.
pub fn validate_origin(input: &str) -> Result<Url, Error> {
    if has_whitespace_or_control(input) {
        return Err(Error::InvalidOrigin);
    }
    let url = Url::parse(input).map_err(|_| Error::InvalidOrigin)?;
    if url.username() != ""
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
        || url.host().is_none()
        || url.port() == Some(0)
        || input.strip_suffix('/').unwrap_or(input) != url.as_str().trim_end_matches('/')
    {
        return Err(Error::InvalidOrigin);
    }
    if url.scheme() != "https" && !(url.scheme() == "http" && is_loopback_host(&url)) {
        return Err(Error::InvalidOrigin);
    }
    Ok(url)
}

fn parse_token_audience(input: &str) -> Result<Url, Error> {
    if has_whitespace_or_control(input) {
        return Err(Error::InvalidTokenAudience);
    }
    let url = Url::parse(input).map_err(|_| Error::InvalidTokenAudience)?;
    if url.scheme() != "https"
        || url.username() != ""
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/api/v1/token"
        || url.host().is_none()
        || url.port() == Some(0)
        || url.as_str() != input
    {
        return Err(Error::InvalidTokenAudience);
    }
    Ok(url)
}

/// Bind the audience to the origin. An assertion names the edge that may accept it, so for
/// an `https` origin the audience must be that origin's own token endpoint; otherwise an
/// assertion replayable at another edge would be handed to this one. The only supported
/// split is an `http` loopback origin (SSH tunnel or local proxy to the edge, as the operator
/// shell's management client uses), whose audience names the public edge it reaches.
///
/// Public so configuration layers (the shell) refuse exactly what [`crate::ConsumerClient::new`]
/// would, at configuration time, instead of mirroring these rules.
pub fn validate_token_audience_for(origin: &Url, input: &str) -> Result<String, Error> {
    let audience = parse_token_audience(input)?;
    if origin.scheme() == "https"
        && (audience.host() != origin.host()
            || audience.port_or_known_default() != origin.port_or_known_default())
    {
        return Err(Error::InvalidTokenAudience);
    }
    Ok(audience.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_must_already_be_canonical() {
        for good in [
            "https://example.test/",
            "https://example.test:8443",
            "http://[::1]:8080",
            "http://[::1]:8080/",
        ] {
            assert!(validate_origin(good).is_ok(), "{good}");
        }
        for bad in [
            " https://example.test",
            "https://example.test ",
            "https://example.test\n",
            "https://example.test/\n",
            "https://exa\tmple.test",
            "\u{0}https://example.test",
            "https://@example.test",
            "https://:@example.test",
            "https://example.test:0",
            "http://127.0.0.1:0",
            "https:example.test",
            "https:\\\\example.test",
            "https://example.test/a/..",
            "https://example.test/./",
            "https://example.test//",
            "https://EXAMPLE.test",
            "http://[::2]:8080",
        ] {
            assert!(validate_origin(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn origin_policy_is_fail_closed() {
        for good in [
            "https://example.test",
            "http://localhost:8080",
            "http://127.0.0.1:9",
        ] {
            assert!(validate_origin(good).is_ok(), "{good}");
        }
        assert!(parse_token_audience("https://example.test/api/v1/token").is_ok());
        for bad in [
            "http://example.test/api/v1/token",
            "https://example.test/api/v1/token/",
            "https://example.test/api/v1/contribution/typed-claims",
        ] {
            assert!(parse_token_audience(bad).is_err(), "{bad}");
        }
        for bad in [
            "http://example.test",
            "https://u:p@example.test",
            "https://example.test/x",
            "https://example.test?q=1",
            "ftp://example.test",
        ] {
            assert!(validate_origin(bad).is_err(), "{bad}");
        }
    }

    fn passport(sources: &[&str]) -> Result<(), Error> {
        PassportQuery {
            subject: "member-one",
            owner_presentation_grant_id: "owner-grant-client-001",
            purpose: "living_record",
            recipient: "community-room-one",
            period_starts_at_unix_seconds: 1,
            period_ends_at_unix_seconds: 2,
            after_claim_id: None,
            limit: None,
            sources,
        }
        .validate()
    }

    #[test]
    fn passport_sources_are_canonical_application_ids() {
        passport(&[]).unwrap();
        passport(&["application-one", "application.two"]).unwrap();
        passport(&["a"; MAX_PASSPORT_SOURCES]).unwrap();
        for refused in [
            &["a"; MAX_PASSPORT_SOURCES + 1][..],
            &[""],
            &["a,b"],
            &["application one"],
            &["-application"],
            &["app/one"],
        ] {
            assert!(
                matches!(passport(refused), Err(Error::InvalidPassportSources)),
                "{refused:?}"
            );
        }
    }

    #[test]
    fn management_history_accepts_both_leave_events() {
        for kind in ["subject-left", "subject-leave-cancelled"] {
            validate_management_history_query(&format!("kind={kind}")).unwrap();
        }
    }

    #[test]
    fn history_json_form_takes_only_schema_fields_and_maps_cursor_refusals() {
        let accepted = normalize_consumer_history_query(&serde_json::json!({
            "cursor": null, "limit": 7, "kind": "claim-submitted", "query": "member-one",
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(&accepted).unwrap(),
            serde_json::json!({"limit": 7, "kind": "claim-submitted", "query": "member-one"})
        );
        for coordinate in ["client_id", "client_assertion"] {
            assert!(matches!(
                normalize_consumer_history_query(&serde_json::json!({coordinate: "x"})),
                Err(Error::InvalidHistoryQuery)
            ));
        }
        assert!(matches!(
            normalize_consumer_history_query(&serde_json::json!({"cursor": "a/b"})),
            Err(Error::InvalidHistoryCursor)
        ));
        assert!(matches!(
            normalize_consumer_history_query(&serde_json::json!([])),
            Err(Error::InvalidHistoryQuery)
        ));
    }
}
