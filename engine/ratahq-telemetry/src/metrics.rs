//! Names and histogram bounds of the series `ratahq-api` exports on `/metrics`, shared with
//! the shell console that scrapes and reduces them.

use std::sync::atomic::AtomicU64;

pub const BUILD_INFO: &str = "ratahq_build_info";
pub const PROCESS_START_TIME_SECONDS: &str = "ratahq_process_start_time_seconds";
pub const READINESS: &str = "ratahq_readiness";
pub const ACCESS_REMAINING_SECONDS: &str = "ratahq_access_remaining_seconds";
pub const CLOCK_DRIFT_SECONDS: &str = "ratahq_clock_drift_seconds";
pub const CLOCK_STEPS_TOTAL: &str = "ratahq_clock_steps_total";
pub const HTTP_REQUESTS_TOTAL: &str = "ratahq_http_requests_total";
pub const HTTP_PROBLEMS_TOTAL: &str = "ratahq_http_problems_total";
pub const HTTP_REQUEST_DURATION_SECONDS: &str = "ratahq_http_request_duration_seconds";
pub const HTTP_REQUEST_DURATION_SECONDS_BUCKET: &str =
    "ratahq_http_request_duration_seconds_bucket";
pub const HTTP_REQUEST_DURATION_SECONDS_SUM: &str = "ratahq_http_request_duration_seconds_sum";
pub const HTTP_REQUEST_DURATION_SECONDS_COUNT: &str = "ratahq_http_request_duration_seconds_count";
pub const EVIDENCE_INTAKE_TOTAL: &str = "ratahq_evidence_intake_total";
pub const EVIDENCE_CUT_CACHE_TOTAL: &str = "ratahq_evidence_cut_cache_total";
pub const TRUST_OPINION_TOTAL: &str = "ratahq_trust_opinion_total";
pub const STORE_SSI_RETRIES_TOTAL: &str = "ratahq_store_ssi_retries_total";
pub const SUBJECT_RATE_LIMITED_TOTAL: &str = "ratahq_subject_rate_limited_total";
pub const IDENTITY_RETURNS: &str = "ratahq_identity_returns";
pub const IDENTITY_RETURNS_OVERRULING_NEW: &str = "ratahq_identity_returns_overruling_new";
pub const IDENTITY_RETURN_NOTICE_DUE_AGE_SECONDS: &str =
    "ratahq_identity_return_notice_due_age_seconds";
pub const IDENTITY_RETURN_OBJECTIONS_REFUSED_TOTAL: &str =
    "ratahq_identity_return_objections_refused_total";
pub const PROVIDER_KEY_ROUTES: &str = "ratahq_provider_key_routes";
pub const STARTUP_SPLITS_PENDING: &str = "ratahq_startup_splits_pending";
pub const STARTUP_REMOVED_SIGN_INS_OPEN: &str = "ratahq_startup_removed_sign_ins_open";

/// Counters whose events happen below the HTTP process. `ratahq-api` renders them; the crate
/// that sees the event increments them.
pub static EVIDENCE_CUT_CACHE_HITS: AtomicU64 = AtomicU64::new(0);
pub static EVIDENCE_CUT_CACHE_MISSES: AtomicU64 = AtomicU64::new(0);
pub static STORE_SSI_RETRIES: AtomicU64 = AtomicU64::new(0);

/// Request-duration histogram bucket upper bounds in seconds (`+Inf` is implicit).
pub const DURATION_BUCKETS: [f64; 13] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 60.0,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histogram_series_names_extend_their_base_name() {
        for (series, suffix) in [
            (HTTP_REQUEST_DURATION_SECONDS_BUCKET, "_bucket"),
            (HTTP_REQUEST_DURATION_SECONDS_SUM, "_sum"),
            (HTTP_REQUEST_DURATION_SECONDS_COUNT, "_count"),
        ] {
            assert_eq!(series, format!("{HTTP_REQUEST_DURATION_SECONDS}{suffix}"));
        }
    }

    #[test]
    fn duration_buckets_are_strictly_increasing_and_finite() {
        assert!(
            DURATION_BUCKETS
                .iter()
                .all(|bound| bound.is_finite() && *bound > 0.0)
        );
        assert!(DURATION_BUCKETS.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn domain_counter_names_are_prefixed_and_distinct() {
        let names = [
            EVIDENCE_INTAKE_TOTAL,
            EVIDENCE_CUT_CACHE_TOTAL,
            TRUST_OPINION_TOTAL,
            STORE_SSI_RETRIES_TOTAL,
            SUBJECT_RATE_LIMITED_TOTAL,
            IDENTITY_RETURN_OBJECTIONS_REFUSED_TOTAL,
        ];
        let unique: std::collections::BTreeSet<&str> = names.into_iter().collect();
        assert_eq!(unique.len(), names.len());
        assert!(names.iter().all(|name| name.starts_with("ratahq_")));
    }
}
