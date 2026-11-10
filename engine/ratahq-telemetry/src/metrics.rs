//! Names and histogram bounds of the series `ratahq-api` exports on `/metrics`, shared with
//! the shell console that scrapes and reduces them.

pub const BUILD_INFO: &str = "ratahq_build_info";
pub const PROCESS_START_TIME_SECONDS: &str = "ratahq_process_start_time_seconds";
pub const READINESS: &str = "ratahq_readiness";
pub const CLOCK_DRIFT_SECONDS: &str = "ratahq_clock_drift_seconds";
pub const CLOCK_STEPS_TOTAL: &str = "ratahq_clock_steps_total";
pub const HTTP_REQUESTS_TOTAL: &str = "ratahq_http_requests_total";
pub const HTTP_PROBLEMS_TOTAL: &str = "ratahq_http_problems_total";
pub const HTTP_REQUEST_DURATION_SECONDS: &str = "ratahq_http_request_duration_seconds";
pub const HTTP_REQUEST_DURATION_SECONDS_BUCKET: &str =
    "ratahq_http_request_duration_seconds_bucket";
pub const HTTP_REQUEST_DURATION_SECONDS_SUM: &str = "ratahq_http_request_duration_seconds_sum";
pub const HTTP_REQUEST_DURATION_SECONDS_COUNT: &str = "ratahq_http_request_duration_seconds_count";
pub const WORK_DURATION_SECONDS: &str = "ratahq_work_duration_seconds";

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
}
