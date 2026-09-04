#![allow(clippy::unwrap_used)]

use ratahq_service::{ContributionClaimType, derive_contribution_counts};

#[test]
fn typed_claims_are_authoritative_and_pair_counts_are_derived() {
    let counts = derive_contribution_counts([
        ContributionClaimType::Affirmation,
        ContributionClaimType::Attestation,
        ContributionClaimType::ExpertVoucher,
        ContributionClaimType::Participation,
        ContributionClaimType::Role,
        ContributionClaimType::ReviewedOutcome,
    ])
    .unwrap();

    assert_eq!(counts.affirmation, 1);
    assert_eq!(counts.attestation, 1);
    assert_eq!(counts.endorsement, 1);
    assert_eq!(counts.participation, 1);

    let serialized = serde_json::to_string(&counts).unwrap();
    assert!(!serialized.contains("adverse"));
    assert!(!serialized.contains("whole_person"));
}
