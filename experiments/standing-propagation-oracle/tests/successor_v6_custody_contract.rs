#[path = "../src/successor_v6_custody.rs"]
mod successor_v6_custody;

use successor_v6_custody::conformance::ConformanceCustodian;
use successor_v6_custody::{
    ApprovalReceipt, CheckpointEvidence, CheckpointTracker, CustodyError, CustodyReceipt,
    CustodyState, CustodyTransition, verify_claim, verify_committed_history, verify_terminal,
};

fn setup() -> (
    ConformanceCustodian,
    successor_v6_custody::TrustedCustodyPolicy,
    successor_v6_custody::VerifiedApproval,
) {
    let custodian = ConformanceCustodian::new();
    let lineage = custodian.lineage();
    let policy = custodian.policy(lineage.clone());
    let approval = custodian.approval(lineage);
    let verified = policy.verify_approval(&approval).unwrap();
    (custodian, policy, verified)
}

#[test]
fn exact_approval_and_campaign_lineage_are_required() {
    let custodian = ConformanceCustodian::new();
    let lineage = custodian.lineage();
    let policy = custodian.policy(lineage.clone());

    let approve = custodian.approval(lineage.clone());
    let parsed = ApprovalReceipt::from_json(&approve.to_json().unwrap()).unwrap();
    let verified = policy.verify_approval(&parsed).unwrap();
    assert_eq!(verified.lineage().review_target_commit(), "3".repeat(40));
    assert_eq!(
        verified.lineage().preregistration_fixture_sha256(),
        "1".repeat(64)
    );
    assert_eq!(
        verified.lineage().frozen_implementation_commit(),
        "2".repeat(40)
    );
    assert_eq!(
        verified.lineage().tracked_review_report_sha256(),
        "4".repeat(64)
    );
    assert_eq!(
        verified.lineage().canonical_heldout_cell_set_sha256(),
        "5".repeat(64)
    );
    assert_eq!(verified.lineage().seed_commitment_sha256(), "6".repeat(64));
    assert_eq!(
        verified.lineage().match_seed_commitment_manifest_sha256(),
        "8".repeat(64)
    );
    assert_eq!(
        verified.lineage().interpretation_manifest_sha256(),
        "7".repeat(64)
    );
    assert_eq!(verified.campaign_digest_sha256().len(), 64);

    for (verdict, blockers, majors) in [("REFUSE", 0, 0), ("APPROVE", 1, 0), ("APPROVE", 0, 1)] {
        let receipt =
            custodian.approval_with_disposition(lineage.clone(), verdict, blockers, majors);
        assert_eq!(
            policy.verify_approval(&receipt).err(),
            Some(CustodyError::ApprovalRefused)
        );
    }

    let lineage_json = serde_json::to_value(&lineage).unwrap();
    let alternate_lineage = successor_v6_custody::CampaignLineage::new(
        &"1".repeat(64),
        &"2".repeat(40),
        &"9".repeat(40),
        &"8".repeat(64),
        &"5".repeat(64),
        &"6".repeat(64),
        &"8".repeat(64),
        &"7".repeat(64),
        // Retain trusted role identities while mutating both review target and report.
        lineage_json["approver_key_sha256"].as_str().unwrap(),
        lineage_json["custodian_key_sha256"].as_str().unwrap(),
        lineage_json["witness_policy_sha256"].as_str().unwrap(),
    )
    .unwrap();
    let alternate = custodian.approval(alternate_lineage);
    assert_eq!(
        policy.verify_approval(&alternate).err(),
        Some(CustodyError::ApprovalRefused)
    );

    let mut signature_mutation = approve.to_json().unwrap();
    let signature_digit = signature_mutation.len() - 3;
    signature_mutation[signature_digit] = if signature_mutation[signature_digit] == b'0' {
        b'1'
    } else {
        b'0'
    };
    let mutated = ApprovalReceipt::from_json(&signature_mutation).unwrap();
    assert_eq!(
        policy.verify_approval(&mutated).err(),
        Some(CustodyError::SignatureRefused)
    );
}

#[test]
fn campaign_global_claim_is_independent_of_nonce_and_terminal_recovery_is_idempotent() {
    let (mut custodian, policy, approval) = setup();
    let genesis = custodian.genesis(approval.campaign_digest_sha256());
    let mut tracker =
        CheckpointTracker::bootstrap(&genesis, approval.campaign_digest_sha256(), &policy).unwrap();

    let (claim_receipt, claim_checkpoint) = custodian
        .claim(&approval, &"a".repeat(64), 1_000, 1_300)
        .unwrap();
    assert_eq!(
        custodian
            .claim(&approval, &"b".repeat(64), 1_001, 1_301)
            .err(),
        Some(CustodyError::AlreadyClaimed)
    );
    let verified_claim = verify_claim(
        &approval,
        &claim_receipt,
        &claim_checkpoint,
        &mut tracker,
        &policy,
        1_010,
    )
    .unwrap();
    assert_eq!(
        verified_claim.campaign_digest_sha256(),
        approval.campaign_digest_sha256()
    );
    assert_eq!(verified_claim.claim_receipt_sha256().len(), 64);
    verified_claim.ensure_live(1_020).unwrap();
    assert_eq!(
        verified_claim.ensure_live(1_300).err(),
        Some(CustodyError::TimeRefused)
    );

    let envelope = "c".repeat(64);
    let first = custodian
        .commit(approval.campaign_digest_sha256(), &envelope, 1_100)
        .unwrap();
    let recovered = custodian
        .commit(approval.campaign_digest_sha256(), &envelope, 1_200)
        .unwrap();
    assert_eq!(first, recovered);
    assert_eq!(
        custodian
            .commit(approval.campaign_digest_sha256(), &"d".repeat(64), 1_200)
            .err(),
        Some(CustodyError::RecoveryConflict)
    );
    assert_eq!(
        custodian
            .burn(approval.campaign_digest_sha256(), 1_200)
            .err(),
        Some(CustodyError::RecoveryConflict)
    );

    let terminal = verify_terminal(
        verified_claim,
        &first.0,
        &first.1,
        &mut tracker,
        &policy,
        1_100,
    )
    .unwrap();
    assert_eq!(terminal.state, CustodyState::Committed);
    assert_eq!(first.0.state(), CustodyState::Committed);
    assert_eq!(terminal.envelope_sha256, Some(envelope));
    assert_eq!(tracker_size(&first.1), 2);
}

#[test]
fn remediation_custody_02_checkpoint_fork_advances_without_consuming_the_original() {
    let (mut custodian, policy, approval) = setup();
    let genesis = custodian.genesis(approval.campaign_digest_sha256());
    let mut original =
        CheckpointTracker::bootstrap(&genesis, approval.campaign_digest_sha256(), &policy).unwrap();
    let mut speculative = original.fork();
    let (claim_receipt, claim_checkpoint) = custodian
        .claim(&approval, &"a".repeat(64), 1_000, 1_300)
        .unwrap();

    let speculative_claim = verify_claim(
        &approval,
        &claim_receipt,
        &claim_checkpoint,
        &mut speculative,
        &policy,
        1_010,
    )
    .unwrap();
    let original_claim = verify_claim(
        &approval,
        &claim_receipt,
        &claim_checkpoint,
        &mut original,
        &policy,
        1_010,
    )
    .unwrap();

    assert_eq!(
        speculative_claim.claim_receipt_sha256(),
        original_claim.claim_receipt_sha256()
    );
}

#[test]
fn stored_claim_evidence_replays_into_two_live_process_capabilities() {
    let mut custodian = ConformanceCustodian::new();
    let lineage = custodian.lineage();
    let policy = custodian.policy(lineage.clone());
    let approval_receipt = custodian.approval(lineage);
    let first_approval = policy.verify_approval(&approval_receipt).unwrap();
    let second_approval = policy.verify_approval(&approval_receipt).unwrap();
    let genesis = custodian.genesis(first_approval.campaign_digest_sha256());
    let (claim_receipt, claim_checkpoint) = custodian
        .claim(&first_approval, &"a".repeat(64), 1_000, 1_300)
        .unwrap();

    let mut first_tracker =
        CheckpointTracker::bootstrap(&genesis, first_approval.campaign_digest_sha256(), &policy)
            .unwrap();
    let mut replay_tracker =
        CheckpointTracker::bootstrap(&genesis, second_approval.campaign_digest_sha256(), &policy)
            .unwrap();

    let first = verify_claim(
        &first_approval,
        &claim_receipt,
        &claim_checkpoint,
        &mut first_tracker,
        &policy,
        1_010,
    )
    .unwrap();
    let replay = verify_claim(
        &second_approval,
        &claim_receipt,
        &claim_checkpoint,
        &mut replay_tracker,
        &policy,
        1_010,
    )
    .unwrap();

    assert_eq!(first.claim_receipt_sha256(), replay.claim_receipt_sha256());
    first.ensure_live(1_020).unwrap();
    replay.ensure_live(1_020).unwrap();
}

#[test]
fn burned_is_terminal_and_never_carries_an_envelope() {
    let (mut custodian, policy, approval) = setup();
    let genesis = custodian.genesis(approval.campaign_digest_sha256());
    let mut tracker =
        CheckpointTracker::bootstrap(&genesis, approval.campaign_digest_sha256(), &policy).unwrap();
    let (claim_receipt, claim_checkpoint) = custodian
        .claim(&approval, &"a".repeat(64), 2_000, 2_300)
        .unwrap();
    let claim = verify_claim(
        &approval,
        &claim_receipt,
        &claim_checkpoint,
        &mut tracker,
        &policy,
        2_010,
    )
    .unwrap();
    let burned = custodian
        .burn(approval.campaign_digest_sha256(), 2_100)
        .unwrap();
    assert_eq!(
        custodian
            .commit(approval.campaign_digest_sha256(), &"e".repeat(64), 2_110)
            .err(),
        Some(CustodyError::RecoveryConflict)
    );
    let terminal =
        verify_terminal(claim, &burned.0, &burned.1, &mut tracker, &policy, 2_100).unwrap();
    assert_eq!(terminal.state, CustodyState::Burned);
    assert_eq!(terminal.envelope_sha256, None);
}

#[test]
fn committed_history_remains_audit_verifiable_after_claim_expiry() {
    let mut custodian = ConformanceCustodian::new();
    let lineage = custodian.lineage();
    let policy = custodian.policy(lineage.clone());
    let approval_receipt = custodian.approval(lineage.clone());
    let approval = policy.verify_approval(&approval_receipt).unwrap();
    let genesis = custodian.genesis(approval.campaign_digest_sha256());
    let (claim_receipt, claim_checkpoint) = custodian
        .claim(&approval, &"a".repeat(64), 4_000, 4_300)
        .unwrap();
    let committed_payload = "c".repeat(64);
    let (commit_receipt, commit_checkpoint) = custodian
        .commit(approval.campaign_digest_sha256(), &committed_payload, 4_299)
        .unwrap();

    // Historical verification has no wall-clock input: after a timely signed commit, expiry must
    // not make the immutable artifact unauditable or recreate a live execution claim.
    let authority = verify_committed_history(
        &approval_receipt,
        &genesis,
        CustodyTransition {
            receipt: &claim_receipt,
            checkpoint: &claim_checkpoint,
        },
        CustodyTransition {
            receipt: &commit_receipt,
            checkpoint: &commit_checkpoint,
        },
        &policy,
    )
    .unwrap();
    assert_eq!(
        authority.campaign_digest_sha256(),
        approval.campaign_digest_sha256()
    );
    assert_eq!(authority.committed_payload_sha256(), committed_payload);
    assert_eq!(authority.lineage(), &lineage);
    let (approval_digest, claim_digest, commit_digest) = authority.receipt_sha256s();
    assert!(
        [approval_digest, claim_digest, commit_digest]
            .into_iter()
            .all(|digest| digest.len() == 64)
    );

    let mutated_commit =
        CustodyReceipt::from_json(&mutate_last_signature(commit_receipt.to_json().unwrap()))
            .unwrap();
    assert_eq!(
        verify_committed_history(
            &approval_receipt,
            &genesis,
            CustodyTransition {
                receipt: &claim_receipt,
                checkpoint: &claim_checkpoint,
            },
            CustodyTransition {
                receipt: &mutated_commit,
                checkpoint: &commit_checkpoint,
            },
            &policy,
        )
        .err(),
        Some(CustodyError::SignatureRefused)
    );
}

#[test]
fn checkpoint_tracker_refuses_stale_forked_and_rollback_evidence() {
    let (mut first_custodian, policy, approval) = setup();
    let genesis = first_custodian.genesis(approval.campaign_digest_sha256());
    let mut tracker =
        CheckpointTracker::bootstrap(&genesis, approval.campaign_digest_sha256(), &policy).unwrap();
    let first_claim = first_custodian
        .claim(&approval, &"a".repeat(64), 3_000, 3_300)
        .unwrap();

    let mut fresh_tracker =
        CheckpointTracker::bootstrap(&genesis, approval.campaign_digest_sha256(), &policy).unwrap();
    let mutated_receipt =
        CustodyReceipt::from_json(&mutate_last_signature(first_claim.0.to_json().unwrap()))
            .unwrap();
    assert_eq!(
        verify_claim(
            &approval,
            &mutated_receipt,
            &first_claim.1,
            &mut fresh_tracker,
            &policy,
            3_010
        )
        .err(),
        Some(CustodyError::SignatureRefused)
    );
    let verified = verify_claim(
        &approval,
        &first_claim.0,
        &first_claim.1,
        &mut tracker,
        &policy,
        3_010,
    )
    .unwrap();

    // A deterministic second custodian has the same test keys but creates a signed sibling from
    // the same genesis. The already-advanced tracker detects the fork despite valid signatures.
    let mut fork_custodian = ConformanceCustodian::new();
    let fork = fork_custodian
        .claim(&approval, &"b".repeat(64), 3_000, 3_300)
        .unwrap();
    assert_eq!(
        verify_claim(&approval, &fork.0, &fork.1, &mut tracker, &policy, 3_010).err(),
        Some(CustodyError::CheckpointRefused)
    );

    let terminal = first_custodian
        .commit(approval.campaign_digest_sha256(), &"c".repeat(64), 3_100)
        .unwrap();
    verify_terminal(
        verified,
        &terminal.0,
        &terminal.1,
        &mut tracker,
        &policy,
        3_100,
    )
    .unwrap();

    // Old size-one evidence cannot roll a size-two tracker back.
    assert_eq!(
        verify_checkpoint_as_claim(
            &approval,
            &first_claim.0,
            &first_claim.1,
            &mut tracker,
            &policy,
            3_110
        ),
        Some(CustodyError::CheckpointRefused)
    );

    // A byte mutation keeps strict JSON valid but invalidates its witness/custodian evidence.
    let checkpoint_json = terminal.1.to_json().unwrap();
    let checkpoint_json = mutate_last_signature(checkpoint_json);
    let mutated = CheckpointEvidence::from_json(&checkpoint_json).unwrap();
    assert!(
        CheckpointTracker::bootstrap(&mutated, approval.campaign_digest_sha256(), &policy).is_err()
    );

    let mut insufficient_quorum = genesis.clone();
    insufficient_quorum.conformance_drop_last_witness();
    assert_eq!(
        CheckpointTracker::bootstrap(
            &insufficient_quorum,
            approval.campaign_digest_sha256(),
            &policy
        )
        .err(),
        Some(CustodyError::WitnessQuorumRefused)
    );
}

#[test]
fn parsers_are_capped_strict_and_do_not_grant_a_claim() {
    assert_eq!(
        ApprovalReceipt::from_json(&vec![b' '; 32 * 1024 + 1]).err(),
        Some(CustodyError::TooLarge)
    );
    assert_eq!(
        CustodyReceipt::from_json(&vec![b' '; 32 * 1024 + 1]).err(),
        Some(CustodyError::TooLarge)
    );
    assert_eq!(
        CheckpointEvidence::from_json(&vec![b' '; 64 * 1024 + 1]).err(),
        Some(CustodyError::TooLarge)
    );
    let oversized_nested_string = format!("{{\"x\":\"{}\"}}", "a".repeat(8 * 1024 + 1));
    assert_eq!(
        ApprovalReceipt::from_json(oversized_nested_string.as_bytes()).err(),
        Some(CustodyError::TooLarge)
    );
    let oversized_nested_array = format!(
        "{{\"x\":[{}]}}",
        std::iter::repeat_n("0", 17).collect::<Vec<_>>().join(",")
    );
    assert_eq!(
        CheckpointEvidence::from_json(oversized_nested_array.as_bytes()).err(),
        Some(CustodyError::TooLarge)
    );

    let custodian = ConformanceCustodian::new();
    let approval = custodian.approval(custodian.lineage());
    let mut noncanonical = approval.to_json().unwrap();
    noncanonical.push(b'\n');
    assert_eq!(
        ApprovalReceipt::from_json(&noncanonical).err(),
        Some(CustodyError::Malformed)
    );

    // The production module exposes no constructor that can yield VerifiedClaim without both a
    // valid signed external receipt and a quorum-witnessed consistency extension.
    let source = include_str!("../src/successor_v6_custody.rs");
    let production_prefix = source
        .rsplit_once("#[cfg(test)]\npub mod conformance")
        .unwrap()
        .0;
    assert!(!production_prefix.contains("SigningKey"));
    assert!(!production_prefix.contains("impl Deserialize for VerifiedClaim"));
    assert!(!production_prefix.contains("struct ProductionCustodian"));
    assert!(!production_prefix.contains("std::fs"));
    assert!(!production_prefix.contains("output_path"));
    assert!(production_prefix.contains("monotonic_deadline: Instant"));
}

fn tracker_size(evidence: &CheckpointEvidence) -> u64 {
    evidence.tree_size()
}

fn verify_checkpoint_as_claim(
    approval: &successor_v6_custody::VerifiedApproval,
    receipt: &CustodyReceipt,
    checkpoint: &CheckpointEvidence,
    tracker: &mut CheckpointTracker,
    policy: &successor_v6_custody::TrustedCustodyPolicy,
    now: u64,
) -> Option<CustodyError> {
    verify_claim(approval, receipt, checkpoint, tracker, policy, now).err()
}

fn mutate_last_signature(mut json: Vec<u8>) -> Vec<u8> {
    let marker = b"\"signature_hex\":\"";
    let start = json
        .windows(marker.len())
        .rposition(|window| window == marker)
        .unwrap()
        + marker.len();
    json[start] = if json[start] == b'0' { b'1' } else { b'0' };
    json
}
