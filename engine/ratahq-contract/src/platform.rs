//! The reserved platform handle (`docs/plans/2026-11-10-platform-trust-api.md` §4): one per
//! (tenant, application), derived, never provisioned and never in identity.
//!
//! `platform_handle(t, a)` = the first 16 bytes, as 32 lowercase hex digits, of
//! `SHA-256(signing_message("ratahq-platform-handle/1", [t, a]))`, where `signing_message` is
//! `ratahq_canonical`'s domain-separated length-prefixed encoding (each field: `u64` big-endian
//! byte length, then its bytes; the domain is the first field).
//!
//! It has the syntax of an identity-minted membership handle on purpose: it travels in the same
//! wire fields. Code never tells the two apart by syntax or by a lookup; it recomputes the
//! platform handle of the authenticated application and compares.

pub const PLATFORM_HANDLE_DOMAIN: &str = "ratahq-platform-handle/1";

/// The platform handle of `application_id` in `tenant_id`.
pub fn platform_handle(tenant_id: &str, application_id: &str) -> String {
    let message =
        ratahq_canonical::signing_message(PLATFORM_HANDLE_DOMAIN, [tenant_id, application_id]);
    ratahq_canonical::encode_hex(&ratahq_canonical::sha256(&message)[..16])
}

/// Whether `handle` is the platform handle of `application_id` in `tenant_id`.
pub fn is_platform_handle(handle: &str, tenant_id: &str, application_id: &str) -> bool {
    handle == platform_handle(tenant_id, application_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The published response fixture of `GET /api/v1/evidence/platform-handle`: the pin both
    /// clients test their derivation against.
    const FIXTURE: &str = include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/platform-handle-response.json"
    );

    #[test]
    fn the_derivation_matches_the_published_fixture() {
        let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
        let result = &fixture["result"];
        assert_eq!(
            platform_handle(
                result["tenant_id"].as_str().unwrap(),
                result["application_id"].as_str().unwrap()
            ),
            result["platform_handle"].as_str().unwrap()
        );
        assert_eq!(
            platform_handle("tenant-a", "application-b"),
            "fb303ffbafb3388a8e8764962bccf4d6"
        );
    }

    #[test]
    fn the_derivation_is_the_length_prefixed_domain_separated_sha256_prefix() {
        let mut message = Vec::new();
        for field in [PLATFORM_HANDLE_DOMAIN, "tenant-a", "application-b"] {
            message.extend_from_slice(&(field.len() as u64).to_be_bytes());
            message.extend_from_slice(field.as_bytes());
        }
        let full = ratahq_canonical::sha256_hex(&message);
        let handle = platform_handle("tenant-a", "application-b");
        assert_eq!(handle, full[..32]);
        assert_eq!(handle.len(), 32);
        assert!(
            handle
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        );
    }

    #[test]
    fn each_coordinate_changes_the_handle_and_fields_cannot_shift() {
        let base = platform_handle("tenant-a", "application-b");
        assert_ne!(base, platform_handle("tenant-a", "application-c"));
        assert_ne!(base, platform_handle("tenant-x", "application-b"));
        // The length prefix keeps "ab" + "c" apart from "a" + "bc".
        assert_ne!(platform_handle("ab", "c"), platform_handle("a", "bc"));
        assert!(is_platform_handle(&base, "tenant-a", "application-b"));
        assert!(!is_platform_handle(&base, "tenant-a", "application-c"));
    }
}
