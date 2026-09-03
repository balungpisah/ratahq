//! The shell's problem-code mirror must equal the canonical consumer table.

#[test]
fn problem_code_mirror_matches_consumer_table() {
    assert_eq!(
        ratahq_shell::error::CONSUMER_PROBLEM_CODES,
        ratahq_api::consumer::CONSUMER_PROBLEM_CODES
    );
}
