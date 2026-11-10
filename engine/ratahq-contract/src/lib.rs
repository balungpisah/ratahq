//! The RataHQ consumer wire contract shared by the API, its browser adapter, and the
//! consumer client: the closed problem registry and the syntactic grammars every
//! layer enforces on the same input. Rules here are syntax only; authentication,
//! custody, and transport stay with their owners.
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

mod history;
mod platform;
pub mod problem;

pub use history::{BUSINESS_EVENT_KINDS, BusinessEventKind, HistoryFilter, MAX_HISTORY_TEXT_BYTES};
pub use platform::{PLATFORM_HANDLE_DOMAIN, is_platform_handle, platform_handle};

use base64::{
    DecodeError, DecodeSliceError, Engine as _, engine::general_purpose::URL_SAFE_NO_PAD,
};

pub const CLIENT_ASSERTION_TYPE: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";
pub const MIN_IDEMPOTENCY_KEY_BYTES: usize = 22;
pub const MAX_IDEMPOTENCY_KEY_BYTES: usize = 128;
pub const MAX_CONSUMER_IDENTIFIER_BYTES: usize = ratahq_identifiers::MAX_IDENTIFIER_BYTES;
pub const MAX_HISTORY_CURSOR_BYTES: usize = 4096;
pub const MAX_HISTORY_LIMIT: u16 = 200;

const MAX_HISTORY_EVENT_ID_BYTES: usize = 256;
const MAX_MANAGEMENT_HISTORY_QUERY_BYTES: usize = 4096;
/// Allowed management-history parameters; a parameter's index is its bit in the
/// duplicate-tracking mask, so this list must stay within eight entries.
const MANAGEMENT_HISTORY_PARAMETERS: [&str; 7] =
    ["cursor", "limit", "from", "to", "kind", "state", "query"];

/// Opaque consumer idempotency key: 22..=128 URL-safe ASCII bytes.
pub fn valid_idempotency_key(value: &str) -> bool {
    (MIN_IDEMPOTENCY_KEY_BYTES..=MAX_IDEMPOTENCY_KEY_BYTES).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// Configured/workload identifier (client, key, and application ids): 1..=128 ASCII
/// bytes, alphanumeric at both ends, `-`, `_`, `.` allowed inside.
pub fn valid_consumer_identifier(value: &str) -> bool {
    ratahq_identifiers::is_valid_identifier(value)
}

/// Operation id: exactly 64 lowercase hexadecimal characters.
pub fn valid_operation_id(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Opaque business-history cursor: 1..=4096 URL-safe base64 alphabet bytes.
pub fn valid_history_cursor(value: &str) -> bool {
    (1..=MAX_HISTORY_CURSOR_BYTES).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// Opaque contribution vocabulary (claim/subject references, event ids): non-empty
/// UTF-8 of at most `max_bytes` bytes without control characters. URI-shaped values are
/// valid; the dot segments `.` and `..` are not, because URL path building drops them.
pub fn valid_contribution_reference(value: &str, max_bytes: usize) -> bool {
    !value.is_empty()
        && value.len() <= max_bytes
        && !value.chars().any(char::is_control)
        && !matches!(value, "." | "..")
}

/// Business-history event id: a contribution reference of at most 256 bytes.
pub fn valid_history_event_id(value: &str) -> bool {
    valid_contribution_reference(value, MAX_HISTORY_EVENT_ID_BYTES)
}

/// Exact, case-sensitive member of [`BUSINESS_EVENT_KINDS`].
pub fn valid_business_event_kind(value: &str) -> bool {
    BUSINESS_EVENT_KINDS.contains(&value)
}

/// Decode an Ed25519 verifying key from exactly 43 unpadded, canonical base64url
/// characters. Syntax only: curve validity is the verifier's concern.
pub fn decode_verifying_key_base64url(encoded: &str) -> Result<[u8; 32], &'static str> {
    const SHAPE: &str = "verifying_key must be 43 unpadded base64url characters";
    if encoded.len() != 43 || encoded.ends_with('=') {
        return Err(SHAPE);
    }
    let mut bytes = [0_u8; 32];
    match URL_SAFE_NO_PAD.decode_slice(encoded, &mut bytes) {
        Ok(32) => Ok(bytes),
        Ok(_) | Err(DecodeSliceError::OutputSliceTooSmall) => Err(SHAPE),
        Err(DecodeSliceError::DecodeError(DecodeError::InvalidLastSymbol(_, _))) => {
            Err("verifying_key has noncanonical base64url tail bits")
        }
        Err(DecodeSliceError::DecodeError(_)) => Err("verifying_key is not canonical base64url"),
    }
}

/// Whether [`decode_verifying_key_base64url`] accepts `encoded`.
pub fn valid_verifying_key(encoded: &str) -> bool {
    decode_verifying_key_base64url(encoded).is_ok()
}

fn id_tokens(value: &str) -> Vec<String> {
    value
        .split(['-', '_', '.', ':'])
        .map(str::to_ascii_lowercase)
        .collect()
}

/// True when the case id carries the subject id as a run of whole `-`/`_`/`.`/`:`-separated
/// tokens (case-insensitive). Whole-token matching keeps a short subject id from refusing a
/// harmless case id that merely contains its letters.
pub fn case_embeds_subject(case: &str, subject: &str) -> bool {
    let case = id_tokens(case);
    let subject = id_tokens(subject);
    !subject.is_empty()
        && subject.len() <= case.len()
        && case
            .windows(subject.len())
            .any(|window| window == subject.as_slice())
}

/// Why a management-history query string was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryQueryError {
    QueryTooLong,
    DuplicateParameter,
    InvalidQuery,
    InvalidCursor,
    InvalidLimit,
    InvalidTimestamp,
    InvalidRange,
}

/// Validate a management-history query string (an optional leading `?` is stripped)
/// and return it unchanged otherwise: parameter order, escapes, and `+` spelling are
/// preserved so the forwarded query is exactly the one validated.
pub fn validate_management_history_query(raw: &str) -> Result<String, HistoryQueryError> {
    let query = raw.strip_prefix('?').unwrap_or(raw);
    if query.len() > MAX_MANAGEMENT_HISTORY_QUERY_BYTES {
        return Err(HistoryQueryError::QueryTooLong);
    }
    if query.chars().any(char::is_control) {
        return Err(HistoryQueryError::InvalidQuery);
    }
    if query.is_empty() {
        return Ok(String::new());
    }
    let mut seen = 0_u8;
    let mut from = None;
    let mut to = None;
    for pair in query.split('&') {
        let (raw_name, raw_value) = pair
            .split_once('=')
            .ok_or(HistoryQueryError::InvalidQuery)?;
        if raw_name.is_empty() || raw_value.contains('#') {
            return Err(HistoryQueryError::InvalidQuery);
        }
        let mut decoded = url::form_urlencoded::parse(pair.as_bytes());
        let (name, value) = decoded.next().ok_or(HistoryQueryError::InvalidQuery)?;
        if decoded.next().is_some() {
            return Err(HistoryQueryError::InvalidQuery);
        }
        let index = MANAGEMENT_HISTORY_PARAMETERS
            .iter()
            .position(|candidate| *candidate == name.as_ref())
            .ok_or(HistoryQueryError::InvalidQuery)?;
        let bit = 1_u8 << index;
        if seen & bit != 0 {
            return Err(HistoryQueryError::DuplicateParameter);
        }
        seen |= bit;
        if value.is_empty() || value.chars().any(char::is_control) {
            return Err(HistoryQueryError::InvalidQuery);
        }
        match MANAGEMENT_HISTORY_PARAMETERS[index] {
            "cursor" => history::check_cursor(&value)?,
            "limit" => history::check_limit(
                value
                    .parse::<u16>()
                    .map_err(|_| HistoryQueryError::InvalidLimit)?,
            )?,
            name @ ("from" | "to") => {
                let bound = value
                    .parse::<u64>()
                    .map_err(|_| HistoryQueryError::InvalidTimestamp)?;
                if name == "from" {
                    from = Some(bound);
                } else {
                    to = Some(bound);
                }
            }
            "kind" => history::check_kind(&value)?,
            _ => history::check_text(&value)?,
        }
    }
    history::check_range(from, to)?;
    Ok(query.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idempotency_key_bounds_and_alphabet() {
        assert!(!valid_idempotency_key(&"a".repeat(21)));
        assert!(valid_idempotency_key(&"a".repeat(22)));
        assert!(valid_idempotency_key(&"a".repeat(128)));
        assert!(!valid_idempotency_key(&"a".repeat(129)));
        assert!(valid_idempotency_key("key-with_url-safe_bytes-01"));
        for invalid in [
            "key.with.dots.000000000000",
            "key with spaces 0000000000",
            "key-with-unicode-é00000000",
        ] {
            assert!(invalid.len() >= 22, "{invalid}");
            assert!(!valid_idempotency_key(invalid), "{invalid}");
        }
    }

    #[test]
    fn consumer_identifier_bounds_and_edges() {
        assert!(valid_consumer_identifier("a"));
        assert!(valid_consumer_identifier("a-b_c.d9"));
        assert!(valid_consumer_identifier(&"a".repeat(128)));
        for invalid in ["", "-ab", "ab-", ".ab", "ab.", "_ab", "ab_", "é", "aéb"] {
            assert!(!valid_consumer_identifier(invalid), "{invalid}");
        }
        assert!(!valid_consumer_identifier(&"a".repeat(129)));
    }

    #[test]
    fn operation_id_is_exact_lowercase_hex() {
        let valid = "0123456789abcdef".repeat(4);
        assert!(valid_operation_id(&valid));
        assert!(!valid_operation_id(&valid.to_uppercase()));
        assert!(!valid_operation_id(&format!("{}g", &valid[1..])));
        assert!(!valid_operation_id(&valid[1..]));
        assert!(!valid_operation_id(&format!("{valid}a")));
    }

    #[test]
    fn history_cursor_bounds_and_alphabet() {
        assert!(valid_history_cursor("a"));
        assert!(valid_history_cursor(&"a".repeat(MAX_HISTORY_CURSOR_BYTES)));
        assert!(!valid_history_cursor(""));
        assert!(!valid_history_cursor(
            &"a".repeat(MAX_HISTORY_CURSOR_BYTES + 1)
        ));
        for invalid in ["ab=", "a+b", "a/b", "a b", "a\tb"] {
            assert!(!valid_history_cursor(invalid), "{invalid}");
        }
    }

    #[test]
    fn contribution_references_count_bytes_and_refuse_dot_segments() {
        assert!(valid_history_event_id("urn:claim/é"));
        for invalid in ["", ".", "..", "a\nb", "a\u{7f}b"] {
            assert!(!valid_history_event_id(invalid), "{invalid:?}");
        }
        // 128 two-byte characters are 256 bytes; 129 are 258 bytes.
        assert!(valid_history_event_id(&"é".repeat(128)));
        assert!(!valid_history_event_id(&"é".repeat(129)));
        assert!(valid_contribution_reference("...", 3));
        assert!(!valid_contribution_reference("abcd", 3));
        assert!(!valid_contribution_reference("a", 0));
    }

    #[test]
    fn business_event_kinds_are_exact() {
        for kind in BUSINESS_EVENT_KINDS {
            assert!(valid_business_event_kind(kind), "{kind}");
        }
        assert_eq!(BUSINESS_EVENT_KINDS.len(), 29);
        assert!(valid_business_event_kind("membership-enrolled"));
        assert!(!valid_business_event_kind("Claim-Submitted"));
        assert!(!valid_business_event_kind("CLAIM-SUBMITTED"));
        assert!(!valid_business_event_kind("claim-reinstated"));
    }

    #[test]
    fn verifying_key_decoding_is_canonical() {
        assert_eq!(decode_verifying_key_base64url(&"A".repeat(43)), Ok([0; 32]));
        assert!(valid_verifying_key(&"A".repeat(43)));
        let invalid = [
            format!("{}B", "A".repeat(42)),
            "A".repeat(42),
            "A".repeat(44),
            format!("{}=", "A".repeat(42)),
            format!("/{}", "A".repeat(42)),
        ];
        for sample in &invalid {
            assert!(decode_verifying_key_base64url(sample).is_err(), "{sample}");
            assert!(!valid_verifying_key(sample), "{sample}");
        }
        assert_ne!(
            decode_verifying_key_base64url(&invalid[0]),
            decode_verifying_key_base64url(&invalid[4]),
            "tail-bit and alphabet refusals are distinct categories"
        );
    }

    #[test]
    fn case_embeds_subject_matches_whole_tokens_ignoring_case() {
        assert!(case_embeds_subject("case-alice-1", "alice"));
        assert!(case_embeds_subject("CASE.Alice_Bob:9", "alice-bob"));
        assert!(case_embeds_subject("person-01", "person-01"));
        assert!(!case_embeds_subject("case-malice-1", "alice"));
        assert!(!case_embeds_subject("case-bob-alice", "alice-bob"));
        assert!(!case_embeds_subject("a", "a-b"));
        // An empty subject still splits into one empty token, which only an empty
        // token in the case id can match.
        assert!(case_embeds_subject("case--1", ""));
        assert!(!case_embeds_subject("case-1", ""));
    }

    #[test]
    fn history_query_preserves_accepted_spelling() {
        assert_eq!(validate_management_history_query(""), Ok(String::new()));
        assert_eq!(validate_management_history_query("?"), Ok(String::new()));
        let query = "from=1&to=2&limit=200&kind=claim-submitted&query=a%2Fb+c";
        assert_eq!(
            validate_management_history_query(&format!("?{query}")),
            Ok(query.to_owned())
        );
        for valid in [
            "from=5&to=5",
            "from=5",
            "to=5",
            "limit=1",
            "cursor=abc-_09",
            "state=active&query=x",
        ] {
            assert_eq!(
                validate_management_history_query(valid),
                Ok(valid.to_owned())
            );
        }
        let max = format!("from={}&to={}", u64::MAX, u64::MAX);
        assert_eq!(validate_management_history_query(&max), Ok(max.clone()));
    }

    #[test]
    fn history_query_refuses_reversed_ranges() {
        for reversed in ["from=2&to=1", "to=1&from=2"] {
            assert_eq!(
                validate_management_history_query(reversed),
                Err(HistoryQueryError::InvalidRange)
            );
        }
    }

    #[test]
    fn history_query_classifies_refusals() {
        use HistoryQueryError::*;
        let overflow_u64 = format!("from={}0", u64::MAX);
        let long_state = format!("state={}", "a".repeat(513));
        let long_query = format!("query={}", "a".repeat(513));
        let cases: &[(&str, HistoryQueryError)] = &[
            ("cursor=a%2Fb", InvalidCursor),
            ("cursor=", InvalidQuery),
            ("cursor=%0A", InvalidQuery),
            ("query=a&qu%65ry=b", DuplicateParameter),
            ("limit=1&limit=2", DuplicateParameter),
            ("limit=0", InvalidLimit),
            ("limit=201", InvalidLimit),
            ("limit=65536", InvalidLimit),
            ("from=-1", InvalidTimestamp),
            ("to=1.5", InvalidTimestamp),
            (&overflow_u64, InvalidTimestamp),
            ("unknown=1", InvalidQuery),
            ("kind=claim-reinstated", InvalidQuery),
            ("from", InvalidQuery),
            ("from=1&", InvalidQuery),
            ("query=a#b", InvalidQuery),
            ("=1", InvalidQuery),
            ("query=a\nb", InvalidQuery),
            ("query=a%7Fb", InvalidQuery),
            (&long_state, InvalidQuery),
            (&long_query, InvalidQuery),
        ];
        for (query, expected) in cases {
            assert_eq!(
                validate_management_history_query(query),
                Err(*expected),
                "{query}"
            );
        }
        assert!(validate_management_history_query(&format!("state={}", "a".repeat(512))).is_ok());
    }

    #[test]
    fn history_query_raw_bound_is_separate_from_cursor_bound() {
        let at_bound = format!("cursor={}", "a".repeat(4089));
        assert_eq!(at_bound.len(), 4096);
        assert_eq!(
            validate_management_history_query(&at_bound),
            Ok(at_bound.clone())
        );
        assert_eq!(
            validate_management_history_query(&format!("{at_bound}a")),
            Err(HistoryQueryError::QueryTooLong)
        );
    }
}
