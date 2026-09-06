#[tokio::test]
async fn audit_finality_resurrects_revoked_projection_count() {
    use ratahq_service::*;
    let (mut service, token) = onboarded().await;
    let period = ContributionPeriod { starts_at_unix_seconds: NOW - 100, ends_at_unix_seconds: NOW + 100 };
    let claim = TypedContributionClaim {
        claim_id: "audit-claim".into(), evidence_kind: ContributionEvidenceKind::HumanTestimony,
        claim_type: ContributionClaimType::Affirmation, origin: ContributionOrigin::Human,
        envelope: ContributionClaimEnvelope {
            actor: "actor".into(), subject: "subject".into(), protected_origin_attribution: "origin".into(),
            activity_context: "context".into(), witness_source: "source".into(), vantage: Some(TestimonyVantage::Direct),
            authority: "authority".into(), audience_purpose: ContributionPurpose::LivingRecord, evidence_uris: vec![],
            known_gaps: "none".into(), activity_at_unix_seconds: NOW - 10, observed_at_unix_seconds: NOW - 9,
            claimed_at_unix_seconds: NOW - 8, book_open_at_unix_seconds: NOW - 20,
            consent_grant_id: "grant".into(), consent_recipient: "recipient".into(), consent_period: period.clone(),
            contest_path: "contest".into(), sensitivity: ContributionSensitivity::MemberVisible,
            processing_basis: "basis".into(), jurisdiction: "jurisdiction".into(),
            affected_parties: AffectedParties::Available(vec![]), accountable_operator: "operator".into(),
        },
        domain: None, claim_text: None, basis: None, modifier: None, stake: None, outcome: None,
        criteria: None, role_label: None, period: None, assisted_by: None, supersedes: None,
    };
    service.commit(|svc| svc.submit_typed_claim(&token, SubmitTypedClaimCommand {
        idempotency_key: "audit-claim-key-00000000000000001".into(), created_at_unix_seconds: NOW,
        expected_participation_epoch: 1, claim,
    }, NOW)).await.unwrap();
    let projection = OwnerPresentedProjectionRequest { subject: "subject".into(), owner_presentation_grant_id: "grant".into(),
        purpose: ContributionPurpose::LivingRecord, recipient: "recipient".into(), period };
    for (event_id, kind, expected_count) in [
        ("audit-revoke", ContributionLifecycleKind::Revocation, 0),
        ("audit-finalize", ContributionLifecycleKind::Finality, 1),
    ] {
        let idempotency_key = format!("{event_id}-000000000000000000000000000");
        service.commit(|svc| svc.submit_contribution_lifecycle_event(&token, SubmitLifecycleEventCommand {
            idempotency_key, created_at_unix_seconds: NOW, expected_participation_epoch: 1,
            event: ContributionLifecycleEvent { event_id: event_id.into(), target_claim_id: "audit-claim".into(), kind,
                actor: "actor".into(), reason: "audit".into(), occurred_at_unix_seconds: NOW, replacement_claim_id: None },
        }, NOW)).await.unwrap();
        let result = service.owner_presented_passport_projection(&token, projection.clone(), NOW).unwrap();
        let count: u32 = result.counts_by_domain.values().map(|counts| counts.affirmation).sum();
        assert_eq!(count, expected_count);
    }
    eprintln!("AUDIT CONFIRMED: revoked claim count 0 becomes count 1 after Finality");
}
