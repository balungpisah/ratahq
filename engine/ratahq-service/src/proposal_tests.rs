//! Service tests for Phase C dual-control merge and split
//! (`docs/plans/identity-adjudication-api.md`, "Phase C: merge and split under dual control").
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU8, Ordering};

use super::*;
use crate::{
    client_auth::{ClientAuthError, RegisteredWorkloadClient, WorkloadGrant},
    consumer::{
        ADJUDICATION_SCOPE, DecideProposalCommand, IdentityProposalView,
        InitialAdjudicationAuthority, OpenResolutionCaseCommand, ProposalDecision,
        ProposeMergeCommand, ProposeSplitCommand,
    },
    persistence::PersistedService,
    test_fixtures::*,
};
use ratahq_identity::{
    BindingId, DuplicateRiskDecision, IdentityEventKind, MembershipId, SplitAssignment,
};
use ratahq_store::InMemoryStore;

#[path = "return_tests.rs"]
mod returns;

const FIRST: (&str, &str, u8) = (
    "client-adjudicator-one-write-path",
    "adjudicator-one-key",
    23,
);
const SECOND: (&str, &str, u8) = (
    "client-adjudicator-two-write-path",
    "adjudicator-two-key",
    28,
);
static ENTROPY: AtomicU8 = AtomicU8::new(100);

fn adjudicator((client_id, key_id, seed): (&str, &str, u8)) -> InitialAdjudicationAuthority {
    InitialAdjudicationAuthority {
        registration: RegisteredWorkloadClient {
            client_id: client_id.to_owned(),
            token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
            key_id: key_id.to_owned(),
            verifying_key: signing_key(seed).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: format!("workload-{client_id}"),
            application_id: "application-management".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-management-v1".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: client_id.to_owned(),
            workload_id: format!("workload-{client_id}"),
            application_id: "application-management".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            audience: "ratahq-consumer-api".to_owned(),
            purpose: "identity-adjudication".to_owned(),
            scopes: vec![ADJUDICATION_SCOPE.to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: 3_000,
        },
    }
}

async fn seeded_with<S: ratahq_store::Store>(
    store: S,
    adjudicators: Vec<InitialAdjudicationAuthority>,
) -> PersistedService<S> {
    let mut service = PersistedService::start(config(), store).await.unwrap();
    service
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            ratahq_tenancy::domain::UnixSeconds(NOW),
        )
        .await
        .unwrap();
    service
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await
        .unwrap();
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(adjudicators))
        .await
        .unwrap();
    service
}

async fn two_adjudicators<S: ratahq_store::Store>(store: S) -> PersistedService<S> {
    seeded_with(store, vec![adjudicator(FIRST), adjudicator(SECOND)]).await
}

async fn try_token<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    (client, kid, seed): (&str, &str, u8),
) -> Result<String, ServiceError> {
    let entropy = ENTROPY.fetch_add(1, Ordering::Relaxed);
    let jwt = assertion(
        client,
        kid,
        seed,
        &format!("proposal-jti-{client}-{entropy}"),
    );
    let mut bytes = [entropy; 32];
    bytes[0] = 0xA5;
    service
        .exchange_client_assertion(
            crate::client_auth::ClientAssertionRequest {
                client_id: client,
                client_assertion_type: crate::client_auth::CLIENT_ASSERTION_TYPE,
                client_assertion: &jwt,
            },
            crate::client_auth::TokenEntropy::from_csprng(bytes).unwrap(),
            NOW,
        )
        .await
        .map(|outcome| outcome.access_token)
}

async fn token<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    who: (&str, &str, u8),
) -> String {
    try_token(service, who).await.unwrap()
}

async fn provision<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    subject: &str,
) -> String {
    provision_in(service, CONSUMER_APPLICATION, subject).await
}

async fn provision_in<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    application: &str,
    subject: &str,
) -> String {
    service
        .commit(|owner| {
            owner.provision_identity_membership(IdentityMembershipProvisioning {
                application: application.to_owned(),
                tenant: "tenant-management".to_owned(),
                subject: subject.to_owned(),
                participation_epoch: format!("epoch-{subject}"),
                account_user: format!("user-{subject}"),
            })
        })
        .await
        .unwrap()
        .membership
}

fn key(label: &str) -> String {
    format!("proposal_{label:_<22}")
}

fn refusal_code(error: ServiceError) -> &'static str {
    match error {
        ServiceError::ConsumerRefused { code, .. } => code,
        other => panic!("expected a typed refusal, got {other:?}"),
    }
}

/// Alice (continuing) and Bob (duplicate) with Bob's suspected-duplicate case `case-7m1` open.
async fn merge_ready<S: ratahq_store::Store>(service: &mut PersistedService<S>, first: &str) {
    provision(service, "alice").await;
    provision(service, "bob").await;
    open_bobs_case(service, first).await;
}

async fn open_bobs_case<S: ratahq_store::Store>(service: &mut PersistedService<S>, first: &str) {
    open_bobs_case_as(service, first, "case-7m1").await;
}

async fn open_bobs_case_as<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    first: &str,
    case: &str,
) {
    open_case_for(service, first, "bob", case).await;
}

async fn open_case_for<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    first: &str,
    who: &str,
    case: &str,
) {
    service
        .open_identity_resolution_case(
            first,
            OpenResolutionCaseCommand {
                idempotency_key: key(&format!("open-{case}")),
                created_at_unix_seconds: NOW,
                subject: who.to_owned(),
                case: case.to_owned(),
                decision: DuplicateRiskDecision::SuspectedDuplicate,
                reason_class: "duplicate-signal".to_owned(),
                operator_principal: String::new(),
            },
            NOW,
        )
        .await
        .unwrap();
}

fn propose_merge(label: &str) -> ProposeMergeCommand {
    ProposeMergeCommand {
        idempotency_key: key(label),
        created_at_unix_seconds: NOW,
        case: "case-7m1".to_owned(),
        continuing: "alice".to_owned(),
        duplicate: "bob".to_owned(),
        rebind: Vec::new(),
        reason_class: "same-human-evidence".to_owned(),
        operator_principal: String::new(),
    }
}

fn decide(
    label: &str,
    kind: &str,
    proposal_id: &str,
    decision: ProposalDecision,
) -> DecideProposalCommand {
    DecideProposalCommand {
        idempotency_key: key(label),
        created_at_unix_seconds: NOW,
        kind: kind.to_owned(),
        proposal_id: proposal_id.to_owned(),
        decision,
        reason_class: "second-review-concurs".to_owned(),
        expected_payload_digest: None,
        confirmation: None,
        operator_principal: String::new(),
    }
}

async fn file_merge(
    service: &mut PersistedService<InMemoryStore>,
    first: &str,
    label: &str,
) -> String {
    service
        .propose_identity_merge(first, propose_merge(label), NOW)
        .await
        .unwrap()
        .result
        .0
        .proposal
        .proposal_id
}

#[tokio::test]
async fn two_adjudicators_merge_and_then_split_the_merge_under_dual_control() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    merge_ready(&mut service, &first).await;
    let events_before = service.service().identity().events().len();

    // Proposing changes nothing in the register.
    let filed = service
        .propose_identity_merge(&first, propose_merge("merge-1"), NOW)
        .await
        .unwrap();
    let proposal = filed.result.0.proposal.clone();
    assert_eq!(proposal.state, "pending");
    assert_eq!(proposal.kind, "merge");
    assert_eq!(proposal.proposer_client_id, FIRST.0);
    assert_eq!(
        proposal.expires_at_unix_seconds,
        NOW + crate::client_auth::IDENTITY_PROPOSAL_TTL_SECONDS
    );
    assert!(proposal.payload_digest.starts_with("sha256:"));
    assert_eq!(service.service().identity().events().len(), events_before);
    assert!(
        service
            .service()
            .identity()
            .merge_record(&ratahq_identity::domain::ResolutionCaseId::new("case-7m1").unwrap())
            .is_none()
    );

    // The second adjudicator approves: the frozen merge applies and the dual control is
    // journalled first, under the approver, with the proposer and both reasons.
    let approved = service
        .approve_identity_proposal(
            &second,
            decide(
                "approve-1",
                "merge",
                &proposal.proposal_id,
                ProposalDecision::Approve,
            ),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(approved.result.0.proposal.state, "approved");
    assert_eq!(
        approved.result.0.proposal.decided_by_client_id.as_deref(),
        Some(SECOND.0)
    );
    let merge_record = approved
        .result
        .0
        .merge_record
        .clone()
        .expect("merge record");
    assert_eq!(merge_record.continuing.as_str(), "alice");
    let events: Vec<_> = service
        .service()
        .identity()
        .events()
        .iter()
        .skip(events_before)
        .collect();
    let approval = events
        .iter()
        .find(|event| matches!(event.kind, IdentityEventKind::DualControlApproved { .. }))
        .expect("dual control journalled");
    assert!(matches!(
        &approval.kind,
        IdentityEventKind::DualControlApproved { proposal: id, action, case: Some(case), proposer, proposer_reason_class }
            if id == &proposal.proposal_id && action == "merge" && case.as_str() == "case-7m1"
                && proposer.as_str() == FIRST.0 && proposer_reason_class == "same-human-evidence"
    ));
    assert_eq!(approval.actor.actor_ref.as_str(), SECOND.0);
    assert_eq!(approval.actor.role, IdentityActorRole::IdentityAdjudicator);
    assert_eq!(approval.reason_class, "second-review-concurs");
    assert!(
        events
            .iter()
            .any(|event| matches!(event.kind, IdentityEventKind::PersonsMerged { .. }))
    );

    // Split the merge just applied, again proposer then a distinct approver.
    let assignments: BTreeMap<String, SplitAssignment> = merge_record
        .memberships
        .iter()
        .map(|merged| {
            let assignment = if merged.origin_subject.as_str() == "alice" {
                SplitAssignment::RemainsWith {
                    subject: merged.origin_subject.clone(),
                }
            } else {
                SplitAssignment::AssignTo {
                    subject: merged.origin_subject.clone(),
                }
            };
            (merged.origin_membership.to_string(), assignment)
        })
        .collect();
    let split = service
        .propose_identity_split(
            &second,
            ProposeSplitCommand {
                idempotency_key: key("split-1"),
                created_at_unix_seconds: NOW,
                case: "case-7s1".to_owned(),
                merge_case: "case-7m1".to_owned(),
                assignments,
                reason_class: "erroneous-merge".to_owned(),
                operator_principal: String::new(),
            },
            NOW,
        )
        .await
        .unwrap()
        .result
        .0
        .proposal;
    assert_eq!(split.kind, "split");
    // Both adjudicators are told who the split leaves without a sign-in, before it is applied:
    // the proposer in the answer to filing it, the approver on reading it.
    assert_eq!(
        split.left_without_sign_in,
        BTreeSet::from([SubjectId::new("bob").unwrap()])
    );
    let read = service
        .read_authority()
        .identity_proposal(&first, "split", &split.proposal_id, NOW)
        .unwrap();
    assert_eq!(read, split);
    assert!(split.not_restored.is_none());
    let read = service
        .read_authority()
        .identity_proposal(&first, "merge", &proposal.proposal_id, NOW)
        .unwrap();
    assert!(
        serde_json::to_value(read)
            .unwrap()
            .get("left_without_sign_in")
            .is_none()
    );
    // A split proposal is unknown on the merge route.
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(
                    &first,
                    decide(
                        "approve-wrong-kind",
                        "merge",
                        &split.proposal_id,
                        ProposalDecision::Approve
                    ),
                    NOW,
                )
                .await
                .unwrap_err()
        ),
        "identity-proposal-unknown"
    );
    let applied = service
        .approve_identity_proposal(
            &first,
            decide(
                "approve-split",
                "split",
                &split.proposal_id,
                ProposalDecision::Approve,
            ),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(applied.result.0.proposal.state, "approved");
    assert!(applied.result.0.merge_record.is_none());
    assert!(
        service
            .service()
            .identity()
            .events()
            .iter()
            .any(|event| matches!(event.kind, IdentityEventKind::ErroneousMergeSplit { .. }))
    );
    assert_eq!(
        service
            .service()
            .identity()
            .merge_record(&ratahq_identity::domain::ResolutionCaseId::new("case-7m1").unwrap())
            .unwrap()
            .split_repaired_by
            .as_ref()
            .map(ToString::to_string)
            .as_deref(),
        Some("case-7s1")
    );

    // Business history records proposer, approver, both reasons and the case, never a
    // canonical subject id.
    let manager = token(
        &mut service,
        (MANAGEMENT_CLIENT, MANAGEMENT_KEY, MANAGEMENT_SEED),
    )
    .await;
    let page = service
        .read_authority_handle()
        .management_business_history(&manager, crate::BusinessHistoryRequest::default(), NOW)
        .await
        .unwrap();
    let approvals: Vec<_> = page
        .events
        .iter()
        .filter(|event| event.kind == ratahq_store::BusinessEventKind::IdentityProposalApproved)
        .collect();
    assert_eq!(approvals.len(), 2);
    let merge_approval = approvals
        .iter()
        .find(|event| event.target.resource_id == proposal.proposal_id)
        .unwrap();
    assert_eq!(merge_approval.actor_client_id, SECOND.0);
    assert_eq!(
        merge_approval.target.secondary_id.as_deref(),
        Some("case-7m1")
    );
    assert_eq!(
        merge_approval.summary.reason_class.as_deref(),
        Some("second-review-concurs")
    );
    assert_eq!(
        merge_approval.summary.adjudicator_client_id.as_deref(),
        Some(SECOND.0)
    );
    assert_eq!(
        merge_approval.summary.proposer_client_id.as_deref(),
        Some(FIRST.0)
    );
    assert_eq!(
        merge_approval.summary.proposer_reason_class.as_deref(),
        Some("same-human-evidence")
    );
    for event in page
        .events
        .iter()
        .filter(|event| event.actor_client_id == FIRST.0 || event.actor_client_id == SECOND.0)
    {
        let encoded = serde_json::to_string(event).unwrap();
        assert!(
            !encoded.contains("alice") && !encoded.contains("\"bob"),
            "{encoded}"
        );
    }
}

#[tokio::test]
async fn every_closed_or_unauthorized_decision_is_refused_and_leaves_the_proposal_unchanged() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    merge_ready(&mut service, &first).await;
    let id = file_merge(&mut service, &first, "file-refusals").await;

    // Self-approval and self-refusal.
    for (label, decision) in [
        ("self-approve", ProposalDecision::Approve),
        ("self-refuse", ProposalDecision::Refuse),
    ] {
        let error = match decision {
            ProposalDecision::Approve => service
                .approve_identity_proposal(&first, decide(label, "merge", &id, decision), NOW)
                .await
                .map(|_| ())
                .unwrap_err(),
            _ => service
                .refuse_identity_proposal(&first, decide(label, "merge", &id, decision), NOW)
                .await
                .map(|_| ())
                .unwrap_err(),
        };
        assert_eq!(
            refusal_code(error),
            "identity-proposal-self-approval",
            "{label}"
        );
    }
    // Only the proposer withdraws.
    assert_eq!(
        refusal_code(
            service
                .withdraw_identity_proposal(
                    &second,
                    decide("other-withdraw", "merge", &id, ProposalDecision::Withdraw),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "identity-authority-insufficient"
    );
    // An unknown proposal id.
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(
                    &second,
                    decide(
                        "unknown",
                        "merge",
                        &"0".repeat(64),
                        ProposalDecision::Approve
                    ),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "identity-proposal-unknown"
    );
    // A second open proposal for the same case.
    assert_eq!(
        refusal_code(
            service
                .propose_identity_merge(&second, propose_merge("duplicate-case"), NOW)
                .await
                .unwrap_err()
        ),
        "identity-case-already-open"
    );
    let state = service
        .read_authority()
        .identity_proposal(&second, "merge", &id, NOW)
        .unwrap();
    assert_eq!(state.state, "pending");

    // Withdrawn by the proposer, then closed to every decision.
    service
        .withdraw_identity_proposal(
            &first,
            decide("withdraw", "merge", &id, ProposalDecision::Withdraw),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(
                    &second,
                    decide("approve-withdrawn", "merge", &id, ProposalDecision::Approve),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "identity-proposal-closed"
    );

    // Refused by another adjudicator, then closed.
    let refused = file_merge(&mut service, &first, "file-refused").await;
    service
        .refuse_identity_proposal(
            &second,
            decide("refuse", "merge", &refused, ProposalDecision::Refuse),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(
        service
            .read_authority()
            .identity_proposal(&first, "merge", &refused, NOW)
            .unwrap()
            .state,
        "refused"
    );

    // Approved once; a second approval (new key) is closed.
    let approved = file_merge(&mut service, &first, "file-approved").await;
    service
        .approve_identity_proposal(
            &second,
            decide(
                "approve-once",
                "merge",
                &approved,
                ProposalDecision::Approve,
            ),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(
                    &second,
                    decide(
                        "approve-twice",
                        "merge",
                        &approved,
                        ProposalDecision::Approve
                    ),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "identity-proposal-closed"
    );
}

#[tokio::test]
async fn an_expired_proposal_cannot_be_decided() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    merge_ready(&mut service, &first).await;
    let id = file_merge(&mut service, &first, "file-expiring").await;
    service
        .commit(|owner| {
            owner
                .client_authority_mut()
                .expire_identity_proposal_for_test(&id, NOW);
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(
        service
            .read_authority()
            .identity_proposal(&second, "merge", &id, NOW)
            .unwrap()
            .state,
        "expired"
    );
    for decision in [ProposalDecision::Approve, ProposalDecision::Refuse] {
        let error = match decision {
            ProposalDecision::Approve => service
                .approve_identity_proposal(
                    &second,
                    decide("approve-expired", "merge", &id, decision),
                    NOW,
                )
                .await
                .map(|_| ())
                .unwrap_err(),
            _ => service
                .refuse_identity_proposal(
                    &second,
                    decide("refuse-expired", "merge", &id, decision),
                    NOW,
                )
                .await
                .map(|_| ())
                .unwrap_err(),
        };
        assert_eq!(refusal_code(error), "identity-proposal-expired");
    }
    // The case is free again once its proposal expired.
    file_merge(&mut service, &first, "file-after-expiry").await;
}

#[tokio::test]
async fn a_changed_precondition_refuses_approval_and_keeps_the_proposal_pending() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    merge_ready(&mut service, &first).await;
    let id = file_merge(&mut service, &first, "file-precondition").await;
    // The duplicate's case is closed after proposing, so the frozen merge no longer applies.
    service
        .close_identity_resolution_case(
            &first,
            crate::consumer::CloseResolutionCaseCommand {
                idempotency_key: key("close-bob"),
                created_at_unix_seconds: NOW,
                subject: "bob".to_owned(),
                case: "case-7m1".to_owned(),
                reason_class: "duplicate-dismissed".to_owned(),
                operator_principal: String::new(),
            },
            NOW,
        )
        .await
        .unwrap();
    let events = service.service().identity().events().len();
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(
                    &second,
                    decide("approve-stale", "merge", &id, ProposalDecision::Approve),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "identity-transition-refused"
    );
    // Nothing was journalled (not even the dual-control event) and the proposal stays pending.
    assert_eq!(service.service().identity().events().len(), events);
    assert_eq!(
        service
            .read_authority()
            .identity_proposal(&second, "merge", &id, NOW)
            .unwrap()
            .state,
        "pending"
    );
}

#[tokio::test]
async fn a_revoked_proposer_or_approver_cannot_complete_a_proposal() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    merge_ready(&mut service, &first).await;
    let id = file_merge(&mut service, &first, "file-revoked").await;

    // The proposer is revoked after proposing and even rotated back in: not approvable.
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(vec![adjudicator(SECOND)]))
        .await
        .unwrap();
    let mut rotated = adjudicator((
        "client-adjudicator-one-write-path",
        "adjudicator-one-key-2",
        29,
    ));
    rotated.registration.key_epoch = 2;
    service
        .commit(|owner| {
            owner.reconcile_adjudication_authorities(vec![rotated.clone(), adjudicator(SECOND)])
        })
        .await
        .unwrap();
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(
                    &second,
                    decide(
                        "approve-revoked-proposer",
                        "merge",
                        &id,
                        ProposalDecision::Approve
                    ),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "identity-proposal-closed"
    );

    // A disabled approver's token is refused before any proposal rule.
    let fresh_first = token(
        &mut service,
        (
            "client-adjudicator-one-write-path",
            "adjudicator-one-key-2",
            29,
        ),
    )
    .await;
    let other = service
        .propose_identity_merge(&fresh_first, propose_merge("file-after-rotation"), NOW)
        .await;
    // The case still has an open (unapprovable) proposal, so a new one is refused; withdraw it.
    assert_eq!(
        refusal_code(other.unwrap_err()),
        "identity-case-already-open"
    );
    service
        .withdraw_identity_proposal(
            &fresh_first,
            decide("withdraw-old", "merge", &id, ProposalDecision::Withdraw),
            NOW,
        )
        .await
        .unwrap();
    let next = file_merge(&mut service, &fresh_first, "file-next").await;
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(vec![rotated]))
        .await
        .unwrap();
    assert!(matches!(
        service
            .approve_identity_proposal(
                &second,
                decide(
                    "approve-by-disabled",
                    "merge",
                    &next,
                    ProposalDecision::Approve
                ),
                NOW
            )
            .await
            .unwrap_err(),
        ServiceError::ClientAuth(_)
    ));
    assert!(try_token(&mut service, SECOND).await.is_err());
}

#[tokio::test]
async fn a_single_adjudicator_deployment_can_propose_but_never_approve() {
    let mut service = seeded_with(InMemoryStore::new(), vec![adjudicator(FIRST)]).await;
    let first = token(&mut service, FIRST).await;
    merge_ready(&mut service, &first).await;
    let id = file_merge(&mut service, &first, "file-single").await;
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(
                    &first,
                    decide("approve-single", "merge", &id, ProposalDecision::Approve),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "identity-proposal-self-approval"
    );
    // Management and consumer workloads hold no adjudication scope.
    let manager = token(
        &mut service,
        (MANAGEMENT_CLIENT, MANAGEMENT_KEY, MANAGEMENT_SEED),
    )
    .await;
    assert!(matches!(
        service
            .approve_identity_proposal(
                &manager,
                decide("approve-manager", "merge", &id, ProposalDecision::Approve),
                NOW
            )
            .await
            .unwrap_err(),
        ServiceError::ClientAuth(ClientAuthError::InsufficientScope)
    ));
    assert!(matches!(
        service
            .propose_identity_merge(&manager, propose_merge("propose-manager"), NOW)
            .await
            .unwrap_err(),
        ServiceError::ClientAuth(ClientAuthError::InsufficientScope)
    ));
    assert_eq!(
        service
            .read_authority()
            .identity_proposal(&first, "merge", &id, NOW)
            .unwrap()
            .state,
        "pending"
    );
}

#[tokio::test]
async fn proposal_writes_replay_exactly_and_refuse_a_changed_meaning() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    merge_ready(&mut service, &first).await;
    let filed = service
        .propose_identity_merge(&first, propose_merge("replay-file"), NOW)
        .await
        .unwrap();
    let replay = service
        .propose_identity_merge(&first, propose_merge("replay-file"), NOW)
        .await
        .unwrap();
    assert_eq!(replay.result_bytes, filed.result_bytes);
    let mut changed = propose_merge("replay-file");
    changed.reason_class = "different-evidence".to_owned();
    assert_eq!(
        refusal_code(
            service
                .propose_identity_merge(&first, changed, NOW)
                .await
                .unwrap_err()
        ),
        "idempotency-conflict"
    );
    let id = filed.result.0.proposal.proposal_id.clone();
    let approved = service
        .approve_identity_proposal(
            &second,
            decide("replay-approve", "merge", &id, ProposalDecision::Approve),
            NOW,
        )
        .await
        .unwrap();
    let events = service.service().identity().events().len();
    let again = service
        .approve_identity_proposal(
            &second,
            decide("replay-approve", "merge", &id, ProposalDecision::Approve),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(again.result_bytes, approved.result_bytes);
    assert_eq!(service.service().identity().events().len(), events);
    let mut changed = decide("replay-approve", "merge", &id, ProposalDecision::Approve);
    changed.reason_class = "another-reason".to_owned();
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(&second, changed, NOW)
                .await
                .unwrap_err()
        ),
        "idempotency-conflict"
    );
}

#[tokio::test]
async fn a_pending_proposal_survives_restart_and_is_approvable_after_it() {
    let store = InMemoryStore::new();
    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    merge_ready(&mut service, &first).await;
    let id = file_merge(&mut service, &first, "file-restart").await;
    drop(service);

    let mut restarted = two_adjudicators(store).await;
    let second = token(&mut restarted, SECOND).await;
    let view = restarted
        .read_authority()
        .identity_proposal(&second, "merge", &id, NOW)
        .unwrap();
    assert_eq!(view.state, "pending");
    assert_eq!(view.proposer_client_id, FIRST.0);
    restarted
        .approve_identity_proposal(
            &second,
            decide(
                "approve-after-restart",
                "merge",
                &id,
                ProposalDecision::Approve,
            ),
            NOW,
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn restore_refuses_a_tampered_or_incoherent_sealed_proposal() {
    use crate::client_auth::{ClientAuthAuthority, ClientAuthState};
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    merge_ready(&mut service, &first).await;
    let id = file_merge(&mut service, &first, "file-tamper").await;
    let sealed =
        serde_json::to_value(service.service().core.client_authority().snapshot()).unwrap();
    let restore = |value: &serde_json::Value| {
        ClientAuthAuthority::restore(
            serde_json::from_value::<ClientAuthState>(value.clone()).unwrap(),
        )
    };
    assert!(restore(&sealed).is_ok());
    let mut retargeted = sealed.clone();
    retargeted["identity_proposals"][&id]["payload"]["payload"]["continuing"] =
        serde_json::json!("mallory");
    assert!(restore(&retargeted).is_err());
    let mut foreign = sealed.clone();
    foreign["identity_proposals"][&id]["proposer_client_id"] = serde_json::json!(MANAGEMENT_CLIENT);
    assert!(restore(&foreign).is_err());
    let mut longer = sealed.clone();
    longer["identity_proposals"][&id]["expires_at_unix_seconds"] = serde_json::json!(u64::MAX);
    assert!(restore(&longer).is_err());
    let mut self_approved = sealed;
    self_approved["identity_proposals"][&id]["decision"] = serde_json::json!({
        "outcome": "approved",
        "decided_by_client_id": FIRST.0,
        "reason_class": "self",
        "decided_at_unix_seconds": NOW,
        "operation_id": "1".repeat(64),
    });
    assert!(restore(&self_approved).is_err());
}

/// Freeze `bob`'s control: `compromised` through the Phase B route, or `recovery-held`
/// through the subject's own ceremony step (not exposed over HTTP), driven directly here.
async fn freeze_bob(service: &mut PersistedService<InMemoryStore>, first: &str, frozen: &str) {
    if frozen == "compromised" {
        service
            .compromise_identity_person(
                first,
                crate::consumer::CompromisePersonCommand {
                    idempotency_key: key("compromise-bob"),
                    created_at_unix_seconds: NOW,
                    subject: "bob".to_owned(),
                    reason_class: "account-takeover".to_owned(),
                    operator_principal: String::new(),
                },
                NOW,
            )
            .await
            .unwrap();
    } else {
        service
            .commit(|owner| {
                // Recovery begins only with the subject's own rights-recovery capability; the
                // bootstrap cannot grant the role. Test support forges that capability here.
                let subject = SubjectId::new("bob").unwrap();
                let controller = owner.identity().test_subject_capability(
                    &subject,
                    None,
                    ratahq_identity::SubjectSessionClass::RightsRecovery,
                )?;
                owner
                    .touch_identity()
                    .begin_recovery(&controller, &subject, 1_000)?;
                Ok(())
            })
            .await
            .unwrap();
    }
    assert_eq!(
        service
            .service()
            .identity()
            .person(&SubjectId::new("bob").unwrap())
            .unwrap()
            .control()
            .as_token(),
        frozen
    );
}

/// High-risk recovery and compromise freeze merge and split (Recovery contract in
/// knowledge/architecture/authentication-session-and-recovery.md). Frozen after proposing:
/// the register refuses the approval, nothing is journalled, and the proposal stays pending.
#[tokio::test]
async fn a_frozen_person_refuses_merge_approval_and_the_proposal_stays_pending() {
    for frozen in ["compromised", "recovery-held"] {
        let mut service = two_adjudicators(InMemoryStore::new()).await;
        let first = token(&mut service, FIRST).await;
        let second = token(&mut service, SECOND).await;
        merge_ready(&mut service, &first).await;
        let id = file_merge(&mut service, &first, "file-frozen").await;
        freeze_bob(&mut service, &first, frozen).await;
        let events = service.service().identity().events().len();
        assert_eq!(
            refusal_code(
                service
                    .approve_identity_proposal(
                        &second,
                        decide("approve-frozen", "merge", &id, ProposalDecision::Approve),
                        NOW,
                    )
                    .await
                    .unwrap_err()
            ),
            "identity-transition-refused",
            "{frozen}"
        );
        assert_eq!(service.service().identity().events().len(), events);
        assert_eq!(
            service
                .read_authority()
                .identity_proposal(&second, "merge", &id, NOW)
                .unwrap()
                .state,
            "pending"
        );
    }
}

/// Frozen before proposing: the cheap propose-time check refuses the proposal itself.
#[tokio::test]
async fn a_frozen_person_cannot_be_proposed_for_merge() {
    for frozen in ["compromised", "recovery-held"] {
        let mut service = two_adjudicators(InMemoryStore::new()).await;
        let first = token(&mut service, FIRST).await;
        merge_ready(&mut service, &first).await;
        freeze_bob(&mut service, &first, frozen).await;
        assert_eq!(
            refusal_code(
                service
                    .propose_identity_merge(&first, propose_merge("propose-frozen"), NOW)
                    .await
                    .unwrap_err()
            ),
            "identity-transition-refused",
            "{frozen}"
        );
    }
}

/// Somebody who was merged away takes part in no other merge, whether that merge is filed after or
/// was filed before. The adjudicators read who stands for them now, and the service starts again.
#[tokio::test]
async fn somebody_merged_away_takes_part_in_no_other_merge() {
    let store = InMemoryStore::new();
    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    signed_up_ready(&mut service, &first).await;
    let (account, _) = service
        .commit(|owner| {
            let there = declare_there(owner, &somebody_else(), INVITED)?;
            claim(owner, "sub-alice", DECLARED[0], NOW)?;
            Ok(there)
        })
        .await
        .unwrap();
    open_case_for(&mut service, &first, "alice", "case-8m1").await;
    let alice_into_bob = |label: &str| ProposeMergeCommand {
        continuing: "bob".to_owned(),
        duplicate: "alice".to_owned(),
        case: "case-8m1".to_owned(),
        ..propose_merge(label)
    };
    let filed_before = service
        .propose_identity_merge(&first, alice_into_bob("alice-early"), NOW)
        .await
        .unwrap()
        .result
        .0
        .proposal;
    let bob_away = ProposeMergeCommand {
        continuing: somebody_else().to_string(),
        ..propose_merge("bob-away")
    };
    let bob_away = service
        .propose_identity_merge(&first, bob_away, NOW)
        .await
        .unwrap()
        .result
        .0
        .proposal;
    let approve = |label: &str, id: &str| decide(label, "merge", id, ProposalDecision::Approve);
    service
        .approve_identity_proposal(&second, approve("approve-away", &bob_away.proposal_id), NOW)
        .await
        .unwrap();

    let named = format!(
        "subject bob is superseded; {} stands for them now",
        somebody_else()
    );
    let events = service.service().identity().events().len();
    let approval = service
        .approve_identity_proposal(
            &second,
            approve("approve-early", &filed_before.proposal_id),
            NOW,
        )
        .await
        .map(|_| ());
    let filing = service
        .propose_identity_merge(&first, alice_into_bob("alice-late"), NOW)
        .await
        .map(|_| ());
    for (step, refused) in [("approval", approval), ("filing", filing)] {
        match refused {
            Err(ServiceError::ConsumerRefused { code, detail }) => {
                assert_eq!((code, &detail), ("identity-transition-refused", &named));
            }
            other => panic!("{step}: {other:?}"),
        }
    }
    assert_eq!(service.service().identity().events().len(), events);
    let pending = service
        .read_authority()
        .identity_proposal(&second, "merge", &filed_before.proposal_id, NOW)
        .unwrap();
    assert_eq!(pending.state, "pending");
    let account = service.service().identity().membership(&account).unwrap();
    assert_eq!(account.subject, somebody_else());
    PersistedService::start(config(), store.detached_copy_for_test())
        .await
        .unwrap();
}

/// A compromise is recorded for whoever stands, not for somebody merged into them: that would stop
/// no sign-in and block the split.
#[tokio::test]
async fn a_compromise_of_somebody_merged_away_is_refused_and_names_who_stands() {
    let compromise = |who: &str| crate::consumer::CompromisePersonCommand {
        idempotency_key: key(&format!("compromise-{who}")),
        created_at_unix_seconds: NOW,
        subject: who.to_owned(),
        reason_class: "account-takeover".to_owned(),
        operator_principal: String::new(),
    };
    for split in [true, false] {
        let mut service = two_adjudicators(InMemoryStore::new()).await;
        let first = token(&mut service, FIRST).await;
        let second = token(&mut service, SECOND).await;
        let moved = signed_up_ready(&mut service, &first).await;
        let record = merge_moving(&mut service, &first, &second, &moved).await;
        let events = service.service().identity().events().len();
        let refused = service
            .compromise_identity_person(&first, compromise("bob"), NOW)
            .await
            .map(|_| ());
        match refused {
            Err(ServiceError::ConsumerRefused { code, detail }) => assert_eq!(
                (code, detail.as_str()),
                (
                    "identity-transition-refused",
                    "subject bob is superseded; alice stands for them now"
                )
            ),
            other => panic!("{other:?}"),
        }
        let identity = service.service().identity();
        assert_eq!(identity.events().len(), events);
        assert!(signed_in(identity, "sub-bob").is_ok());
        if split {
            let id = file_repair(&mut service, &second, &record).await;
            let approve = decide("approve-split", "split", &id, ProposalDecision::Approve);
            service
                .approve_identity_proposal(&first, approve, NOW)
                .await
                .unwrap();
        } else {
            service
                .compromise_identity_person(&first, compromise("alice"), NOW)
                .await
                .unwrap();
            assert!(signed_in(service.service().identity(), "sub-bob").is_err());
        }
    }
}

/// A split is frozen the same way, at propose time and at approval.
#[tokio::test]
async fn a_frozen_person_refuses_a_split_at_proposal_and_at_approval() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    merge_ready(&mut service, &first).await;
    let merge_id = file_merge(&mut service, &first, "file-split-frozen").await;
    let record = service
        .approve_identity_proposal(
            &second,
            decide(
                "approve-merge",
                "merge",
                &merge_id,
                ProposalDecision::Approve,
            ),
            NOW,
        )
        .await
        .unwrap()
        .result
        .0
        .merge_record
        .unwrap();
    let split_command = |label: &str| ProposeSplitCommand {
        idempotency_key: key(label),
        created_at_unix_seconds: NOW,
        case: "case-7s1".to_owned(),
        merge_case: "case-7m1".to_owned(),
        assignments: record
            .memberships
            .iter()
            .map(|merged| {
                let subject = merged.origin_subject.clone();
                let assignment = if subject.as_str() == "alice" {
                    SplitAssignment::RemainsWith { subject }
                } else {
                    SplitAssignment::AssignTo { subject }
                };
                (merged.origin_membership.to_string(), assignment)
            })
            .collect(),
        reason_class: "erroneous-merge".to_owned(),
        operator_principal: String::new(),
    };
    let split_id = service
        .propose_identity_split(&second, split_command("split-before-freeze"), NOW)
        .await
        .unwrap()
        .result
        .0
        .proposal
        .proposal_id;
    // Alice (the continuing person) enters recovery after the split was proposed.
    service
        .commit(|owner| {
            // Recovery begins only with the subject's own rights-recovery capability; the
            // bootstrap cannot grant the role. Test support forges that capability here.
            let subject = SubjectId::new("alice").unwrap();
            let controller = owner.identity().test_subject_capability(
                &subject,
                None,
                ratahq_identity::SubjectSessionClass::RightsRecovery,
            )?;
            owner
                .touch_identity()
                .begin_recovery(&controller, &subject, 1_000)?;
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(
                    &first,
                    decide(
                        "approve-split-frozen",
                        "split",
                        &split_id,
                        ProposalDecision::Approve
                    ),
                    NOW,
                )
                .await
                .unwrap_err()
        ),
        "identity-transition-refused"
    );
    assert_eq!(
        service
            .read_authority()
            .identity_proposal(&first, "split", &split_id, NOW)
            .unwrap()
            .state,
        "pending"
    );
    // With the earlier split still open its case is taken; withdraw it, then a new proposal is
    // refused at propose time.
    service
        .withdraw_identity_proposal(
            &second,
            decide(
                "withdraw-split",
                "split",
                &split_id,
                ProposalDecision::Withdraw,
            ),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(
        refusal_code(
            service
                .propose_identity_split(&second, split_command("split-after-freeze"), NOW)
                .await
                .unwrap_err()
        ),
        "identity-transition-refused"
    );
}

#[tokio::test]
async fn the_adjudicator_set_reconciles_each_member_and_refuses_duplicates() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    // Dropping one member disables only that one.
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(vec![adjudicator(FIRST)]))
        .await
        .unwrap();
    let authority = service.service().core.client_authority();
    assert!(authority.registration(FIRST.0).unwrap().enabled);
    assert!(!authority.registration(SECOND.0).unwrap().enabled);
    assert!(try_token(&mut service, SECOND).await.is_err());
    assert!(try_token(&mut service, FIRST).await.is_ok());
    // Duplicate ids or keys inside one configured set refuse startup.
    let mut same_key = adjudicator(("client-adjudicator-three-write-path", "three-key", 30));
    same_key.registration.verifying_key = signing_key(FIRST.2).verifying_key().to_bytes();
    for set in [
        vec![adjudicator(FIRST), adjudicator(FIRST)],
        vec![adjudicator(FIRST), same_key],
    ] {
        assert!(
            service
                .commit(|owner| owner.reconcile_adjudication_authorities(set))
                .await
                .is_err()
        );
    }
}

/// One proposer cannot fill the global bound: at its own cap the other adjudicator still files.
#[tokio::test]
async fn one_adjudicator_at_its_open_proposal_cap_does_not_lock_out_the_other() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    merge_ready(&mut service, &first).await;
    let merge_id = file_merge(&mut service, &first, "cap-merge").await;
    let record = service
        .approve_identity_proposal(
            &second,
            decide("cap-approve", "merge", &merge_id, ProposalDecision::Approve),
            NOW,
        )
        .await
        .unwrap()
        .result
        .0
        .merge_record
        .unwrap();
    let membership = record.memberships[0].origin_membership.to_string();
    let split = |label: &str, case: &str| ProposeSplitCommand {
        idempotency_key: key(label),
        created_at_unix_seconds: NOW,
        case: case.to_owned(),
        merge_case: "case-7m1".to_owned(),
        assignments: BTreeMap::from([(membership.clone(), SplitAssignment::Ambiguous)]),
        reason_class: "erroneous-merge".to_owned(),
        operator_principal: String::new(),
    };
    let cap = crate::client_auth::MAX_OPEN_IDENTITY_PROPOSALS_PER_PROPOSER;
    for index in 0..cap {
        service
            .propose_identity_split(
                &first,
                split(&format!("cap-{index}"), &format!("case-c{index}")),
                NOW,
            )
            .await
            .unwrap();
    }
    assert_eq!(
        refusal_code(
            service
                .propose_identity_split(&first, split("cap-over", "case-cover"), NOW)
                .await
                .unwrap_err()
        ),
        "identity-proposal-capacity-exhausted"
    );
    service
        .propose_identity_split(&second, split("cap-other", "case-cother"), NOW)
        .await
        .unwrap();
}

/// A rotated-away or disabled adjudicator key is remembered and never reused by any client.
#[tokio::test]
async fn retired_adjudicator_keys_are_never_reused_by_any_client() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    // Rotate the first adjudicator away from its key, and disable the second.
    let mut rotated = adjudicator((
        "client-adjudicator-one-write-path",
        "adjudicator-one-key-2",
        29,
    ));
    rotated.registration.key_epoch = 2;
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(vec![rotated.clone()]))
        .await
        .unwrap();
    for retired_seed in [FIRST.2, SECOND.2] {
        let retired = signing_key(retired_seed).verifying_key().to_bytes();
        assert!(
            service
                .service()
                .core
                .client_authority()
                .is_retired_adjudicator_key(&retired)
        );
        // A new adjudicator may not take a retired key.
        let mut third = adjudicator(("client-adjudicator-three-write-path", "three-key", 30));
        third.registration.verifying_key = retired;
        assert!(
            service
                .commit(
                    |owner| owner.reconcile_adjudication_authorities(vec![rotated.clone(), third])
                )
                .await
                .is_err()
        );
        // Nor may an ordinary registration.
        let ordinary = RegisteredWorkloadClient {
            client_id: "client-ordinary".to_owned(),
            token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
            key_id: "ordinary-key".to_owned(),
            verifying_key: retired,
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: "workload-ordinary".to_owned(),
            application_id: "application-ordinary".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-ordinary".to_owned(),
        };
        let grant = WorkloadGrant {
            client_id: "client-ordinary".to_owned(),
            workload_id: "workload-ordinary".to_owned(),
            application_id: "application-ordinary".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            audience: "ratahq-consumer-api".to_owned(),
            purpose: "trust-computation".to_owned(),
            scopes: vec!["trust-submit".to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: 3_000,
        };
        assert!(matches!(
            service
                .commit(|owner| {
                    owner
                        .client_authority_mut()
                        .register(ordinary, grant)
                        .map_err(ServiceError::from)
                })
                .await,
            Err(ServiceError::ClientAuth(
                ClientAuthError::RegistrationConflict
            ))
        ));
    }
    // The management client cannot rotate a client onto a retired key either.
    let manager = token(
        &mut service,
        (MANAGEMENT_CLIENT, MANAGEMENT_KEY, MANAGEMENT_SEED),
    )
    .await;
    let onboarded = service
        .onboard_workload(
            &manager,
            crate::consumer::ManagementOnboardingCommand {
                idempotency_key: key("onboard-consumer"),
                created_at_unix_seconds: NOW,
                application_id: CONSUMER_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let rotation = |label: &str, seed: u8| crate::consumer::ClientLifecycleCommand {
        idempotency_key: key(label),
        created_at_unix_seconds: NOW,
        client_id: onboarded.result.client_id.clone(),
        expected_client_epoch: 1,
        expected_key_epoch: 1,
        expected_grant_epoch: 1,
        action: crate::consumer::ClientLifecycleAction::RotateKey {
            key_id: "consumer-key-2".to_owned(),
            verifying_key: signing_key(seed).verifying_key().to_bytes(),
        },
    };
    assert!(matches!(
        service
            .manage_client_lifecycle(&manager, rotation("rotate-retired", FIRST.2), NOW)
            .await
            .unwrap_err(),
        ServiceError::ClientAuth(ClientAuthError::RegistrationConflict)
    ));
    // The same rotation to a fresh key succeeds, so the refusal is the retirement.
    service
        .manage_client_lifecycle(&manager, rotation("rotate-fresh", 41), NOW)
        .await
        .unwrap();
    // The set is sealed and restored; a restore that makes a retired key live refuses.
    use crate::client_auth::{ClientAuthAuthority, ClientAuthState};
    let sealed =
        serde_json::to_value(service.service().core.client_authority().snapshot()).unwrap();
    assert_eq!(
        sealed["retired_adjudicator_keys"].as_array().unwrap().len(),
        2
    );
    let restored = ClientAuthAuthority::restore(
        serde_json::from_value::<ClientAuthState>(sealed.clone()).unwrap(),
    )
    .unwrap();
    assert!(restored.is_retired_adjudicator_key(&signing_key(FIRST.2).verifying_key().to_bytes()));
    let mut live = sealed;
    live["retired_adjudicator_keys"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::to_value(signing_key(29).verifying_key().to_bytes()).unwrap());
    assert!(
        ClientAuthAuthority::restore(serde_json::from_value::<ClientAuthState>(live).unwrap())
            .is_err()
    );
    // A state that never retired a key seals without the field.
    let plain = seeded_with(InMemoryStore::new(), vec![adjudicator(FIRST)]).await;
    let plain = serde_json::to_value(plain.service().core.client_authority().snapshot()).unwrap();
    assert!(plain.get("retired_adjudicator_keys").is_none());
}

/// A decision may bind to the reviewed payload digest: absent is accepted, a match applies, a
/// mismatch is refused and leaves the proposal pending. The digest is part of the fingerprint.
#[tokio::test]
async fn a_decision_can_bind_to_the_reviewed_payload_digest() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    merge_ready(&mut service, &first).await;
    let id = file_merge(&mut service, &first, "digest-file").await;
    let digest = service
        .read_authority()
        .identity_proposal(&second, "merge", &id, NOW)
        .unwrap()
        .payload_digest;
    let with = |label: &str, expected: Option<String>| {
        let mut command = decide(label, "merge", &id, ProposalDecision::Approve);
        command.expected_payload_digest = expected;
        command
    };
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(
                    &second,
                    with("digest-wrong", Some(format!("sha256:{}", "0".repeat(64)))),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "identity-proposal-digest-mismatch"
    );
    assert_eq!(
        service
            .read_authority()
            .identity_proposal(&second, "merge", &id, NOW)
            .unwrap()
            .state,
        "pending"
    );
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(
                    &second,
                    with("digest-malformed", Some("sha256:XYZ".to_owned())),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "malformed-request"
    );
    let approved = service
        .approve_identity_proposal(&second, with("digest-match", Some(digest.clone())), NOW)
        .await
        .unwrap();
    assert_eq!(approved.result.0.proposal.state, "approved");
    // Same key, different digest field: a different meaning.
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(&second, with("digest-match", None), NOW)
                .await
                .unwrap_err()
        ),
        "idempotency-conflict"
    );
}

/// No client may take a key an adjudicator currently holds (enabled or not): otherwise a
/// management rotation could make revoking that adjudicator retire a live ordinary key.
#[tokio::test]
async fn no_client_may_take_a_key_an_adjudicator_currently_holds() {
    let agreed_before = crate::authority_rows::oracle::agreed_refusals();
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let manager = token(
        &mut service,
        (MANAGEMENT_CLIENT, MANAGEMENT_KEY, MANAGEMENT_SEED),
    )
    .await;
    let consumer = service
        .onboard_workload(
            &manager,
            crate::consumer::ManagementOnboardingCommand {
                idempotency_key: key("onboard-live-key"),
                created_at_unix_seconds: NOW,
                application_id: CONSUMER_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap()
        .result
        .client_id;
    let rotation = |label: &str, seed: u8| crate::consumer::ClientLifecycleCommand {
        idempotency_key: key(label),
        created_at_unix_seconds: NOW,
        client_id: consumer.clone(),
        expected_client_epoch: 1,
        expected_key_epoch: 1,
        expected_grant_epoch: 1,
        action: crate::consumer::ClientLifecycleAction::RotateKey {
            key_id: "consumer-key-2".to_owned(),
            verifying_key: signing_key(seed).verifying_key().to_bytes(),
        },
    };
    // Management rotation onto a live adjudicator key is refused.
    assert!(matches!(
        service
            .manage_client_lifecycle(&manager, rotation("rotate-onto-live", FIRST.2), NOW)
            .await
            .unwrap_err(),
        ServiceError::ClientAuth(ClientAuthError::RegistrationConflict)
    ));
    // An ordinary registration with a live adjudicator key is refused; the same registration
    // with a fresh key is accepted, and re-registering it identically stays idempotent.
    let ordinary = |seed: u8| RegisteredWorkloadClient {
        client_id: "client-ordinary-live".to_owned(),
        token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
        key_id: "ordinary-key".to_owned(),
        verifying_key: signing_key(seed).verifying_key().to_bytes(),
        enabled: true,
        client_epoch: 1,
        key_epoch: 1,
        workload_id: "workload-ordinary-live".to_owned(),
        application_id: "application-ordinary-live".to_owned(),
        tenant_id: "tenant-management".to_owned(),
        environment: "production".to_owned(),
        credential_reference: "credential-ordinary-live".to_owned(),
    };
    let grant = WorkloadGrant {
        client_id: "client-ordinary-live".to_owned(),
        workload_id: "workload-ordinary-live".to_owned(),
        application_id: "application-ordinary-live".to_owned(),
        tenant_id: "tenant-management".to_owned(),
        environment: "production".to_owned(),
        audience: "ratahq-consumer-api".to_owned(),
        purpose: "trust-computation".to_owned(),
        scopes: vec!["trust-submit".to_owned()],
        mandate_epoch: 1,
        grant_epoch: 1,
        policy_root_epoch: 1,
        expires_at: 3_000,
    };
    let register = |registration: RegisteredWorkloadClient, grant: WorkloadGrant| {
        move |owner: &mut RataHqService| {
            owner
                .client_authority_mut()
                .register(registration, grant)
                .map_err(ServiceError::from)
        }
    };
    assert!(matches!(
        service
            .commit(register(ordinary(SECOND.2), grant.clone()))
            .await,
        Err(ServiceError::ClientAuth(
            ClientAuthError::RegistrationConflict
        ))
    ));
    service
        .commit(register(ordinary(42), grant.clone()))
        .await
        .unwrap();
    service
        .commit(register(ordinary(42), grant.clone()))
        .await
        .unwrap();
    // A disabled adjudicator still holds its key: it stays unavailable (and is now retired).
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(vec![adjudicator(FIRST)]))
        .await
        .unwrap();
    assert!(matches!(
        service
            .manage_client_lifecycle(&manager, rotation("rotate-onto-disabled", SECOND.2), NOW)
            .await
            .unwrap_err(),
        ServiceError::ClientAuth(ClientAuthError::RegistrationConflict)
    ));
    // The consumer can still rotate to a fresh key.
    service
        .manage_client_lifecycle(&manager, rotation("rotate-fresh-live", 43), NOW)
        .await
        .unwrap();
    assert!(crate::authority_rows::oracle::agreed_refusals() > agreed_before);
}

/// A person can leave a membership that a merge made or added to. A copy of the store from before
/// the merge holds the relation under the merged membership, which must end there too.
#[tokio::test]
async fn a_departure_after_a_merge_is_applied_to_a_copy_from_before_it() {
    use ratahq_identity::{DepartureStage, MembershipState};

    let directory = std::env::temp_dir().join(format!(
        "ratahq-merged-departure-{}-{}",
        std::process::id(),
        ENTROPY.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&directory).unwrap();
    // Alice already has a membership in Bob's application, or the merge gives her a new one.
    for (alice_in, applied) in [(CONSUMER_APPLICATION, 2), ("application-management", 1)] {
        let list = directory.join(alice_in);
        let store = InMemoryStore::new();
        let mut service = two_adjudicators(store.clone()).await;
        let first = token(&mut service, FIRST).await;
        let second = token(&mut service, SECOND).await;
        provision_in(&mut service, alice_in, "alice").await;
        let bobs =
            ratahq_identity::MembershipId::new(provision(&mut service, "bob").await).unwrap();
        open_bobs_case(&mut service, &first).await;
        let older = store.detached_copy_for_test();

        let proposal = file_merge(&mut service, &first, "merge-then-leave").await;
        service
            .approve_identity_proposal(
                &second,
                decide("approve", "merge", &proposal, ProposalDecision::Approve),
                NOW,
            )
            .await
            .unwrap();
        let left = service
            .service()
            .identity()
            .pair_reserving_membership(
                &ratahq_engine::SubjectId::new("alice").unwrap(),
                &ratahq_identity::ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
            )
            .unwrap()
            .membership_id
            .clone();
        assert_ne!(left, bobs);
        service
            .commit(|owner| owner.reapply_departure(&left, DepartureStage::Closed))
            .await
            .unwrap();
        service.create_removals(&list).unwrap();
        let settled = service.settle_removals(&list).await.unwrap();
        assert_eq!((settled.listed, settled.appended), (1, 1));
        let text = std::fs::read_to_string(&list).unwrap();
        assert!(!text.contains("alice") && !text.contains("bob"), "{text}");

        let mut restored = PersistedService::start(config(), older.clone())
            .await
            .unwrap();
        assert_eq!(
            restored
                .service()
                .identity()
                .membership(&bobs)
                .unwrap()
                .state,
            MembershipState::Active
        );
        let settled = restored.settle_removals(&list).await.unwrap();
        assert_eq!(
            (settled.departures_applied, settled.not_present),
            (applied, 0),
            "{alice_in}"
        );
        assert_eq!(
            restored
                .service()
                .identity()
                .membership(&bobs)
                .unwrap()
                .state,
            MembershipState::Terminated
        );
        // The next start finds nothing to do.
        let mut again = PersistedService::start(config(), older).await.unwrap();
        let settled = again.settle_removals(&list).await.unwrap();
        assert_eq!((settled.departures_applied, settled.appended), (0, 0));
    }
    std::fs::remove_dir_all(&directory).unwrap();
}

#[tokio::test]
async fn a_split_keeps_a_departure_with_its_owner_across_restore() {
    check_split_departures(SplitDepartures::Original).await;
    check_split_departures(SplitDepartures::Replacement).await;
}

#[tokio::test]
async fn repeated_split_restores_the_duplicate_when_only_the_continuing_person_left() {
    check_split_departures(SplitDepartures::LaterJoin).await;
}

#[tokio::test]
async fn repeated_split_preserves_a_departure_with_an_existing_continuing_membership() {
    check_split_departures(SplitDepartures::SharedApplication).await;
}

#[tokio::test]
async fn repeated_split_preserves_both_departures() {
    check_split_departures(SplitDepartures::Both).await;
}

#[tokio::test]
async fn repeated_split_separates_people_after_a_direct_departure() {
    check_split_departures(SplitDepartures::Direct).await;
}

#[tokio::test]
async fn repeated_split_separates_people_after_replaying_a_direct_departure() {
    check_split_departures(SplitDepartures::ReplayedDirect).await;
}

#[tokio::test]
async fn repeated_split_handles_a_departure_listed_before_the_split() {
    check_split_departures(SplitDepartures::Before).await;
}

#[tokio::test]
async fn repeated_split_keeps_a_known_duplicate_departure_despite_an_unknown_one() {
    check_split_departures(SplitDepartures::WithDuplicate).await;
}

#[tokio::test]
async fn repeated_split_keeps_uncertainty_when_only_the_continuing_departure_is_known() {
    check_split_departures(SplitDepartures::WithContinuing).await;
}

#[tokio::test]
async fn repeated_split_follows_a_claim_then_a_merge() {
    check_split_departures(SplitDepartures::ClaimMerge).await;
}

#[tokio::test]
async fn repeated_split_follows_a_second_mistaken_merge_and_split() {
    check_split_departures(SplitDepartures::SecondSplit).await;
}

#[tokio::test]
async fn repeated_split_follows_a_later_merge_into_another_person() {
    check_split_departures(SplitDepartures::Third).await;
}

#[tokio::test]
async fn repeated_split_follows_a_later_merge_into_the_continuing_person() {
    check_split_departures(SplitDepartures::Continuing).await;
}

#[tokio::test]
async fn repeated_split_cannot_reassign_a_departed_current_relation() {
    check_split_departures(SplitDepartures::ReassignCurrent).await;
}

async fn merge_replacement(
    service: &mut PersistedService<InMemoryStore>,
    first: &str,
    second: &str,
    continuing: &str,
    duplicate: &str,
) -> ratahq_identity::MergeRecord {
    merge_later(service, first, second, continuing, duplicate, Vec::new()).await
}

async fn merge_later(
    service: &mut PersistedService<InMemoryStore>,
    first: &str,
    second: &str,
    continuing: &str,
    duplicate: &str,
    rebind: Vec<String>,
) -> ratahq_identity::MergeRecord {
    service
        .open_identity_resolution_case(
            first,
            OpenResolutionCaseCommand {
                idempotency_key: key("later-case"),
                created_at_unix_seconds: NOW,
                subject: duplicate.to_owned(),
                case: "case-8m2".to_owned(),
                decision: DuplicateRiskDecision::SuspectedDuplicate,
                reason_class: "duplicate-signal".to_owned(),
                operator_principal: String::new(),
            },
            NOW,
        )
        .await
        .unwrap();
    let mut command = propose_merge("later-merge");
    command.case = "case-8m2".to_owned();
    command.duplicate = duplicate.to_owned();
    command.continuing = continuing.to_owned();
    command.rebind = rebind;
    let id = service
        .propose_identity_merge(first, command, NOW)
        .await
        .unwrap()
        .result
        .0
        .proposal
        .proposal_id;
    service
        .approve_identity_proposal(
            second,
            decide("later-approve", "merge", &id, ProposalDecision::Approve),
            NOW,
        )
        .await
        .unwrap()
        .result
        .0
        .merge_record
        .unwrap()
}

#[tokio::test]
async fn repeated_split_follows_a_claim_then_a_rejoin_and_another_departure() {
    check_split_departures(SplitDepartures::Claim).await;
}

async fn claim_replacement(
    service: &mut PersistedService<InMemoryStore>,
    replacement: &ratahq_identity::MembershipId,
) {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD as b64};
    use ed25519_dalek::Signer as _;
    use ratahq_identity::{
        ApplicationId, LoginExpectation, MembershipTransition, NamespaceScopeKind,
        NamespaceVersion, PinnedKey, ProviderRouteConfig, ProviderRouteId,
    };
    use serde_json::json;
    let core = ApplicationId::new("application-management").unwrap();
    let route = ProviderRouteId::new("core").unwrap();
    let person = SubjectId::new("claimant").unwrap();
    let key = signing_key(77);
    let after_recovery = NOW + ratahq_identity::recovery::RECOVERY_QUARANTINE_SECONDS;
    let nonce = "nonce-claim-0123456789abcdef";
    let header = json!({"alg": "EdDSA", "kid": "key"});
    let claims = json!({
        "iss": "https://idp.example",
        "aud": "claim-client",
        "sub": "claimant",
        "iat": after_recovery,
        "exp": after_recovery + 300,
        "auth_time": after_recovery,
        "nonce": nonce,
    });
    let input = format!(
        "{}.{}",
        b64.encode(header.to_string()),
        b64.encode(claims.to_string())
    );
    let token = format!(
        "{input}.{}",
        b64.encode(key.sign(input.as_bytes()).to_bytes())
    );
    service
        .commit(|owner| {
            let policy =
                owner.operator_for_test(IdentityActorRole::ConstitutionalPolicyAuthority)?;
            owner.touch_identity().register_ratahq_core_provider_route(
                &policy,
                &ratahq_identity::domain::TenantId::new("tenant-management")?,
                ProviderRouteConfig {
                    application: core.clone(),
                    route: route.clone(),
                    issuer: "https://idp.example".to_owned(),
                    client_id: "claim-client".to_owned(),
                    redirect_uri: "https://app.example/callback".to_owned(),
                    authorization_endpoint: "https://idp.example/authorize".to_owned(),
                    token_endpoint: "https://idp.example/token".to_owned(),
                    namespace_scope_kind: NamespaceScopeKind::Application,
                    namespace_version: NamespaceVersion::new("v1")?,
                    keys: vec![PinnedKey::Okp {
                        kid: "key".to_owned(),
                        crv: "Ed25519".to_owned(),
                        x: b64.encode(key.verifying_key().as_bytes()),
                    }],
                    key_source: None,
                    token_endpoint_auth_method: Default::default(),
                },
            )?;

            let verify = |owner: &RataHqService| {
                owner.identity().verify_provider_login(
                    &core,
                    &route,
                    &token,
                    &LoginExpectation {
                        nonce,
                        now_unix_seconds: after_recovery,
                        max_age_seconds: None,
                    },
                )
            };
            let verified = verify(owner)?;
            let membership = owner
                .touch_identity()
                .create_or_bind_from_login(
                    verified,
                    after_recovery,
                    ratahq_identity::CreationRoute::Oauth,
                    ratahq_identity::CeremonyBranch::CreateProvisionalPerson {
                        subject: person.clone(),
                        participation_epoch: ratahq_identity::ParticipationEpochId::new(
                            "epoch-claimant",
                        )?,
                    },
                )?
                .membership
                .unwrap();
            let adjudicator = owner.operator_for_test(IdentityActorRole::IdentityAdjudicator)?;
            owner
                .touch_identity()
                .activate_participation_epoch(&policy, &person)?;
            owner.touch_identity().canonicalize_person(
                &adjudicator,
                &person,
                "duplicate-review-complete",
            )?;
            owner.transition_identity_membership(
                MANAGEMENT_CLIENT,
                membership.as_str(),
                MembershipTransition::Activate,
                "approved",
            )?;
            // A split leaves the original person uncontrolled. Exercise the
            // recovery transitions with a test recovery capability before claiming.
            let original = owner
                .identity()
                .membership(replacement)
                .unwrap()
                .subject
                .clone();
            let recorder = owner.bootstrap.grant(
                IdentityActorRole::IdentityAdjudicator,
                ratahq_identity::domain::ActorRef::new("reviewer")?,
            )?;
            owner
                .touch_identity()
                .record_compromise(&recorder, &original, "control-review")?;
            let rights = owner.identity().test_subject_capability(
                &original,
                None,
                ratahq_identity::SubjectSessionClass::RightsRecovery,
            )?;
            owner
                .touch_identity()
                .begin_recovery(&rights, &original, NOW)?;
            owner
                .touch_identity()
                .complete_recovery(&adjudicator, &original, after_recovery)?;
            owner.transition_identity_membership(
                MANAGEMENT_CLIENT,
                replacement.as_str(),
                MembershipTransition::Reactivate,
                "approved",
            )?;
            let cap = owner
                .identity()
                .login_session_capability(verify(owner)?, after_recovery)?;
            let cap = owner
                .touch_identity()
                .test_confirmed_to_link(cap, after_recovery)?;
            owner.subject_claim_membership(&cap, replacement, "ceremony-001", after_recovery)?;
            Ok(())
        })
        .await
        .unwrap();
}

async fn rejoin_after_claim(
    service: &mut PersistedService<InMemoryStore>,
    replacement: &ratahq_identity::MembershipId,
    stage: ratahq_identity::DepartureStage,
) {
    service
        .commit(|owner| {
            owner.reapply_departure(replacement, ratahq_identity::DepartureStage::Closed)
        })
        .await
        .unwrap();
    let joined = service
        .commit(|owner| {
            owner.provision_joined_membership(IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: "tenant-management".to_owned(),
                subject: "claimant".to_owned(),
                participation_epoch: "epoch-claimant".to_owned(),
                account_user: "user-claimant".to_owned(),
            })
        })
        .await
        .unwrap();
    let id = ratahq_identity::MembershipId::new(joined.membership).unwrap();
    assert_eq!(
        service
            .service()
            .identity()
            .membership(&id)
            .unwrap()
            .predecessor
            .as_ref(),
        Some(replacement)
    );
    service
        .commit(|owner| owner.reapply_departure(&id, stage))
        .await
        .unwrap();
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SplitDepartures {
    Original,
    Replacement,
    LaterJoin,
    SharedApplication,
    Direct,
    ReplayedDirect,
    Before,
    WithDuplicate,
    WithContinuing,
    ClaimMerge,
    SecondSplit,
    Third,
    Claim,
    Continuing,
    ReassignCurrent,
    Both,
}

#[tokio::test]
async fn closing_a_replayed_departure_keeps_the_continuing_owner() {
    check_closed_replay(SplitDepartures::LaterJoin).await;
}

#[tokio::test]
async fn closing_a_replayed_departure_keeps_the_duplicate_owner() {
    check_closed_replay(SplitDepartures::Replacement).await;
}

#[tokio::test]
async fn closing_a_replayed_departure_keeps_an_unknown_owner_undecided() {
    check_closed_replay(SplitDepartures::Before).await;
}

#[tokio::test]
async fn closing_a_replayed_departure_keeps_mixed_evidence_across_restores() {
    // A direct leave on the merged relation and an independent departure
    // are replayed together. Close that leave, then restore the backup again.
    // Only the duplicate's own departure resolves the disputed relation.
    for scenario in [
        SplitDepartures::WithContinuing,
        SplitDepartures::WithDuplicate,
    ] {
        check_split_replay(scenario, ReplayClosure::RestoreBackup).await;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReplayClosure {
    None,
    Restart,
    RestoreBackup,
}

async fn check_closed_replay(scenario: SplitDepartures) {
    for mode in [ReplayClosure::Restart, ReplayClosure::RestoreBackup] {
        check_split_replay(scenario, mode).await;
    }
}

async fn check_split_departures(scenario: SplitDepartures) {
    check_split_replay(scenario, ReplayClosure::None).await;
}

async fn check_split_replay(scenario: SplitDepartures, closure: ReplayClosure) {
    use ratahq_identity::{DepartureStage, MembershipId, MembershipState};

    async fn depart_directly(
        service: &mut PersistedService<InMemoryStore>,
        continuing: &SubjectId,
        app: &ratahq_identity::ApplicationId,
        stage: DepartureStage,
    ) {
        let cap = service
            .service()
            .identity()
            .test_subject_capability(
                continuing,
                Some(app),
                ratahq_identity::SubjectSessionClass::Ordinary,
            )
            .unwrap();
        let leaving = service
            .commit(|owner| owner.subject_leave_application(cap))
            .await
            .unwrap();
        if stage == DepartureStage::Closed {
            service
                .commit(|owner| owner.subject_close_departure(&leaving))
                .await
                .unwrap();
        }
    }

    async fn repair(
        service: &mut PersistedService<InMemoryStore>,
        first: &str,
        second: &str,
        command: ProposeSplitCommand,
    ) -> Result<(), ServiceError> {
        let approval = if command.case == "case-8s2" {
            "approve-second"
        } else if command.case == "case-7s2" {
            "approve-resolved"
        } else {
            "approve-repair"
        };
        let proposal = service
            .propose_identity_split(second, command, NOW)
            .await
            .unwrap()
            .result
            .0
            .proposal;
        let read = |service: &PersistedService<InMemoryStore>| {
            service
                .read_authority()
                .identity_proposal(first, "split", &proposal.proposal_id, NOW)
                .unwrap()
        };
        assert_eq!(read(service), proposal);
        let approved = service
            .approve_identity_proposal(
                first,
                decide(
                    approval,
                    "split",
                    &proposal.proposal_id,
                    ProposalDecision::Approve,
                ),
                NOW,
            )
            .await?
            .result
            .0
            .proposal;
        // Both people are separated here, by name or because it is unknown who left.
        for view in [&proposal, &approved, &read(service)] {
            assert_eq!(view.not_restored, None);
            assert_eq!(view.left_without_sign_in, proposal.left_without_sign_in);
            assert!(!view.left_without_sign_in.is_empty());
        }
        Ok(())
    }

    let existing = matches!(
        scenario,
        SplitDepartures::Original
            | SplitDepartures::SharedApplication
            | SplitDepartures::Continuing
            | SplitDepartures::ReassignCurrent
    );
    let close_replayed = closure != ReplayClosure::None;
    let cases: &[_] = if close_replayed {
        &[(true, Some(DepartureStage::Left))]
    } else if scenario == SplitDepartures::Original {
        &[(false, None), (true, None)]
    } else {
        &[
            (true, Some(DepartureStage::Closed)),
            (true, Some(DepartureStage::Left)),
        ]
    };
    for &(split_first, replay) in cases {
        let directory = std::env::temp_dir().join(format!(
            "ratahq-split-departure-{}-{}",
            std::process::id(),
            ENTROPY.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&directory).unwrap();
        let list = directory.join("list");
        let store = InMemoryStore::new();
        let mut service = two_adjudicators(store.clone()).await;
        service.create_removals(&list).unwrap();
        service.settle_removals(&list).await.unwrap();
        let first = token(&mut service, FIRST).await;
        let second = token(&mut service, SECOND).await;
        let alice_in = if !existing {
            "application-management"
        } else {
            CONSUMER_APPLICATION
        };
        let alice = MembershipId::new(provision_in(&mut service, alice_in, "alice").await).unwrap();
        let mut merge_command = propose_merge("merge-then-split");
        let claimed = matches!(
            scenario,
            SplitDepartures::Claim | SplitDepartures::ClaimMerge
        );
        let bob = if claimed {
            let subject = format!("enr-{}", ratahq_canonical::encode_hex(&[9; 16]));
            merge_command.duplicate = subject.clone();
            let id = service
                .commit(|owner| {
                    let app = ratahq_identity::ApplicationId::new(CONSUMER_APPLICATION)?;
                    let tenant = ratahq_identity::domain::TenantId::new("tenant-management")?;
                    let role = owner.operator_for_test(IdentityActorRole::TenantAdministrator)?;
                    owner.touch_identity().register_application(
                        &role,
                        app.clone(),
                        tenant.clone(),
                    )?;
                    let cap = owner.bootstrap.grant_enrolment(
                        tenant,
                        app,
                        ratahq_identity::domain::ActorRef::new("client")?,
                        ratahq_identity::EnrolmentOrigin::Workload,
                    );
                    Ok(owner
                        .touch_identity()
                        .enrol_application_account(
                            &cap,
                            ratahq_identity::domain::ApplicationUserId::new("user-bob")?,
                            SubjectId::new(subject.clone()).unwrap(),
                            ratahq_identity::ParticipationEpochId::new("epoch-bob")?,
                        )?
                        .membership
                        .unwrap())
                })
                .await
                .unwrap();
            service
                .open_identity_resolution_case(
                    &first,
                    OpenResolutionCaseCommand {
                        idempotency_key: key("open-bob"),
                        created_at_unix_seconds: NOW,
                        subject,
                        case: "case-7m1".to_owned(),
                        decision: DuplicateRiskDecision::SuspectedDuplicate,
                        reason_class: "duplicate-signal".to_owned(),
                        operator_principal: String::new(),
                    },
                    NOW,
                )
                .await
                .unwrap();
            id
        } else {
            let id = MembershipId::new(provision(&mut service, "bob").await).unwrap();
            open_bobs_case(&mut service, &first).await;
            id
        };
        let backup = store.detached_copy_for_test();
        let proposal = service
            .propose_identity_merge(&first, merge_command, NOW)
            .await
            .unwrap()
            .result
            .0
            .proposal
            .proposal_id;
        let merge = service
            .approve_identity_proposal(
                &second,
                decide("approve", "merge", &proposal, ProposalDecision::Approve),
                NOW,
            )
            .await
            .unwrap()
            .result
            .0
            .merge_record
            .unwrap();
        let between = store.detached_copy_for_test();
        let repair_command = ProposeSplitCommand {
            idempotency_key: key("split-repair"),
            created_at_unix_seconds: NOW,
            case: "case-7s1".to_owned(),
            merge_case: merge.case.to_string(),
            assignments: merge
                .memberships
                .iter()
                .map(|entry| {
                    let subject = entry.origin_subject.clone();
                    let assignment = if entry.origin_membership == alice {
                        SplitAssignment::RemainsWith { subject }
                    } else {
                        SplitAssignment::AssignTo { subject }
                    };
                    (entry.origin_membership.to_string(), assignment)
                })
                .collect(),
            reason_class: "erroneous-merge".to_owned(),
            operator_principal: String::new(),
        };
        let app = ratahq_identity::ApplicationId::new(CONSUMER_APPLICATION).unwrap();
        if let Some(stage) = replay {
            let continuing = service
                .service()
                .identity()
                .person(&merge.continuing)
                .unwrap()
                .disposition()
                .clone();
            let created = service
                .service()
                .identity()
                .pair_reserving_membership(&merge.continuing, &app)
                .unwrap()
                .membership_id
                .clone();
            assert_ne!(created, bob);
            let unknown = matches!(
                scenario,
                SplitDepartures::Before
                    | SplitDepartures::Direct
                    | SplitDepartures::ReplayedDirect
                    | SplitDepartures::WithContinuing
            );
            if matches!(
                scenario,
                SplitDepartures::Before
                    | SplitDepartures::WithDuplicate
                    | SplitDepartures::WithContinuing
            ) {
                // A different copy recorded a direct departure before the split was listed.
                let mut earlier =
                    PersistedService::start(config(), between.detached_copy_for_test())
                        .await
                        .unwrap();
                depart_directly(&mut earlier, &merge.continuing, &app, stage).await;
                earlier.settle_removals(&list).await.unwrap();
            }

            repair(&mut service, &first, &second, repair_command.clone())
                .await
                .unwrap();
            let replacement = service
                .service()
                .identity()
                .pair_reserving_membership(&merge.duplicate, &app)
                .unwrap()
                .membership_id
                .clone();
            assert_ne!(replacement, created);
            let bob_left = !matches!(
                scenario,
                SplitDepartures::LaterJoin | SplitDepartures::ReassignCurrent
            );
            if matches!(
                scenario,
                SplitDepartures::Third
                    | SplitDepartures::Continuing
                    | SplitDepartures::ReassignCurrent
            ) {
                let person = if scenario == SplitDepartures::Third {
                    provision(&mut service, "carol").await;
                    "carol"
                } else {
                    "alice"
                };
                if scenario != SplitDepartures::ReassignCurrent {
                    merge_replacement(&mut service, &first, &second, person, "bob").await;
                }
                let id = service
                    .service()
                    .identity()
                    .pair_reserving_membership(&SubjectId::new(person).unwrap(), &app)
                    .unwrap()
                    .membership_id
                    .clone();
                service
                    .commit(|owner| owner.reapply_departure(&id, stage))
                    .await
                    .unwrap();
            } else if matches!(
                scenario,
                SplitDepartures::ClaimMerge | SplitDepartures::SecondSplit
            ) {
                let duplicate = if claimed {
                    claim_replacement(&mut service, &replacement).await;
                    "claimant"
                } else {
                    "bob"
                };
                provision(&mut service, "carol").await;
                let later =
                    merge_replacement(&mut service, &first, &second, "carol", duplicate).await;
                let departing = if scenario == SplitDepartures::SecondSplit {
                    let mut command = repair_command.clone();
                    command.idempotency_key = key("second-split");
                    command.case = "case-8s2".to_owned();
                    command.merge_case = later.case.to_string();
                    command.assignments = later
                        .memberships
                        .iter()
                        .map(|row| {
                            let subject = row.origin_subject.clone();
                            let assignment = if subject == later.continuing {
                                SplitAssignment::RemainsWith { subject }
                            } else {
                                SplitAssignment::AssignTo { subject }
                            };
                            (row.origin_membership.to_string(), assignment)
                        })
                        .collect();
                    repair(&mut service, &first, &second, command)
                        .await
                        .unwrap();
                    &later.duplicate
                } else {
                    &later.continuing
                };
                let id = service
                    .service()
                    .identity()
                    .pair_reserving_membership(departing, &app)
                    .unwrap()
                    .membership_id
                    .clone();
                service
                    .commit(|owner| owner.reapply_departure(&id, stage))
                    .await
                    .unwrap();
            } else if scenario == SplitDepartures::Claim {
                claim_replacement(&mut service, &replacement).await;
                rejoin_after_claim(&mut service, &replacement, stage).await;
            } else if bob_left && !unknown {
                service
                    .commit(|owner| owner.reapply_departure(&replacement, stage))
                    .await
                    .unwrap();
            }
            if matches!(
                scenario,
                SplitDepartures::LaterJoin
                    | SplitDepartures::Both
                    | SplitDepartures::WithContinuing
            ) {
                let joined = service
                    .commit(|owner| {
                        owner.provision_joined_membership(IdentityMembershipProvisioning {
                            application: CONSUMER_APPLICATION.to_owned(),
                            tenant: "tenant-management".to_owned(),
                            subject: "alice".to_owned(),
                            participation_epoch: "epoch-alice".to_owned(),
                            account_user: "user-alice".to_owned(),
                        })
                    })
                    .await
                    .unwrap();
                let joined = MembershipId::new(joined.membership).unwrap();
                assert_eq!(
                    service
                        .service()
                        .identity()
                        .membership(&joined)
                        .unwrap()
                        .predecessor
                        .as_ref(),
                    Some(&created)
                );
                service
                    .commit(|owner| owner.reapply_departure(&joined, stage))
                    .await
                    .unwrap();
            }
            service.settle_removals(&list).await.unwrap();
            // Exercise both orders using the same authenticated entries.
            let list = if stage == DepartureStage::Left
                && matches!(
                    scenario,
                    SplitDepartures::WithDuplicate | SplitDepartures::WithContinuing
                ) {
                use crate::removals::RemovalsList;
                let reverse = directory.join("reverse");
                service.create_removals(&reverse).unwrap();
                let open = |path: &std::path::Path| {
                    RemovalsList::open(path, &config().operator, service.service().core.custody())
                        .unwrap()
                };
                let (_, entries) = open(&list);
                let target = std::sync::Arc::new(open(&reverse).0);
                for entry in entries.into_iter().rev() {
                    target.append(entry).await.unwrap();
                }
                reverse
            } else {
                list
            };
            drop(service);

            let initial = if scenario == SplitDepartures::ReplayedDirect
                || closure == ReplayClosure::RestoreBackup
            {
                between.detached_copy_for_test()
            } else {
                between.clone()
            };
            let mut restored = PersistedService::start(config(), initial).await.unwrap();
            assert_eq!(
                restored
                    .settle_removals(&list)
                    .await
                    .unwrap()
                    .splits_pending,
                1
            );
            if matches!(
                scenario,
                SplitDepartures::Direct | SplitDepartures::ReplayedDirect
            ) {
                depart_directly(&mut restored, &merge.continuing, &app, stage).await;
                restored.settle_removals(&list).await.unwrap();
            }
            let stage = if close_replayed {
                let cap = restored
                    .service()
                    .identity()
                    .test_subject_capability(
                        &merge.continuing,
                        Some(&app),
                        ratahq_identity::SubjectSessionClass::Departure,
                    )
                    .unwrap();
                restored
                    .commit(|owner| owner.subject_close_departure(&cap))
                    .await
                    .unwrap();
                assert_eq!(restored.settle_removals(&list).await.unwrap().appended, 1);
                DepartureStage::Closed
            } else {
                stage
            };
            let listed = std::fs::read_to_string(&list).unwrap();
            if close_replayed
                || (stage == DepartureStage::Closed
                    && matches!(
                        scenario,
                        SplitDepartures::Direct | SplitDepartures::ReplayedDirect
                    ))
            {
                let last: serde_json::Value =
                    serde_json::from_str(listed.lines().last().unwrap()).unwrap();
                assert_eq!(last["removal"]["stage"], "closed");
                assert_eq!(last["removal"]["replayed_close"], close_replayed);
            }
            assert_eq!(
                DepartureStage::of(restored.service().identity().membership(&created).unwrap()),
                (!claimed
                    && (!existing
                        || matches!(
                            scenario,
                            SplitDepartures::Continuing | SplitDepartures::ReassignCurrent
                        )))
                .then_some(stage)
            );
            if scenario != SplitDepartures::Direct {
                drop(restored);
                restored = PersistedService::start(config(), between.clone())
                    .await
                    .unwrap();
                let settled = restored.settle_removals(&list).await.unwrap();
                if close_replayed {
                    assert_eq!(settled.splits_pending, 1);
                    assert_eq!(settled.appended, 0);
                    assert_eq!(
                        restored
                            .service()
                            .identity()
                            .membership(&created)
                            .unwrap()
                            .state,
                        MembershipState::Terminated
                    );
                }
            }
            let mut refusal = None;
            let mut repair_command = repair_command;
            if unknown || scenario == SplitDepartures::ReassignCurrent {
                let mut refused = repair_command.clone();
                if scenario == SplitDepartures::ReassignCurrent {
                    refused.assignments.insert(
                        alice.to_string(),
                        SplitAssignment::AssignTo {
                            subject: merge.continuing.clone(),
                        },
                    );
                }
                let error = repair(&mut restored, &first, &second, refused)
                    .await
                    .unwrap_err();
                if unknown {
                    refusal = Some(error.to_string());
                    repair_command
                        .assignments
                        .insert(bob.to_string(), SplitAssignment::Ambiguous);
                }
                repair_command.idempotency_key = key("resolve-repair");
                repair_command.case = "case-7s2".to_owned();
            }
            repair(&mut restored, &first, &second, repair_command)
                .await
                .unwrap();
            drop(restored);

            for _ in 0..2 {
                let mut restarted = PersistedService::start(config(), between.clone())
                    .await
                    .unwrap();
                assert_eq!(
                    restarted
                        .settle_removals(&list)
                        .await
                        .unwrap()
                        .splits_pending,
                    0
                );
                let identity = restarted.service().identity();
                assert!(
                    identity
                        .merge_record(&merge.case)
                        .unwrap()
                        .split_repaired_by
                        .is_some()
                );
                assert_eq!(
                    identity.person(&merge.continuing).unwrap().disposition(),
                    &continuing
                );
                assert_eq!(
                    identity.person(&merge.duplicate).unwrap().disposition(),
                    &ratahq_identity::PersonDisposition::Canonical
                );
                let restored_bob = identity.pair_reserving_membership(&merge.duplicate, &app);
                if bob_left {
                    assert!(
                        restored_bob.is_none(),
                        "a departed replacement was reopened"
                    );
                } else {
                    assert_eq!(
                        restored_bob.expect("Bob never left").state,
                        MembershipState::Provisional
                    );
                }
                let restored_alice = identity.pair_reserving_membership(&merge.continuing, &app);
                if matches!(
                    scenario,
                    SplitDepartures::Continuing | SplitDepartures::ReassignCurrent
                ) {
                    assert_eq!(
                        DepartureStage::of(identity.membership(&alice).unwrap()),
                        Some(stage)
                    );
                } else if existing {
                    assert_eq!(restored_alice.unwrap().membership_id, alice);
                    assert_eq!(
                        identity.membership(&alice).unwrap().state,
                        MembershipState::Active
                    );
                } else {
                    assert!(restored_alice.is_none());
                    assert_eq!(
                        identity.membership(&created).unwrap().state,
                        match stage {
                            _ if claimed => MembershipState::Superseded,
                            DepartureStage::Closed => MembershipState::Terminated,
                            DepartureStage::Left => MembershipState::Superseded,
                        }
                    );
                }
                assert_eq!(std::fs::read_to_string(&list).unwrap(), listed);
                assert!(!merge.bindings.is_empty());
                for binding in &merge.bindings {
                    let state = &identity.binding(&binding.origin_binding).unwrap().state;
                    assert!(state.is_terminal());
                    assert!(!state.holds_reservation());
                }
            }
            if let Some(detail) = refusal {
                for text in [
                    "unknown who left",
                    "ambiguous",
                    "separates",
                    "without opening a membership",
                ] {
                    assert!(detail.contains(text), "{detail}");
                }
            }
            std::fs::remove_dir_all(directory).unwrap();
            continue;
        }
        for split in [split_first, !split_first] {
            if split {
                repair(&mut service, &first, &second, repair_command.clone())
                    .await
                    .unwrap();
                if split_first {
                    // Roll back to the open case while retaining its cancellation.
                    let retry = directory.join("same-case");
                    std::fs::copy(&list, &retry).unwrap();
                    let mut again =
                        PersistedService::start(config(), backup.detached_copy_for_test())
                            .await
                            .unwrap();
                    again.settle_removals(&retry).await.unwrap();
                    let proposal = file_merge(&mut again, &first, "merge-then-split").await;
                    again
                        .approve_identity_proposal(
                            &second,
                            decide("approve", "merge", &proposal, ProposalDecision::Approve),
                            NOW,
                        )
                        .await
                        .unwrap();
                    again
                        .commit(|owner| owner.reapply_departure(&alice, DepartureStage::Closed))
                        .await
                        .unwrap();
                    again.settle_removals(&retry).await.unwrap();
                    assert_eq!(std::fs::read_to_string(&retry).unwrap().lines().count(), 3);
                    let mut older =
                        PersistedService::start(config(), backup.detached_copy_for_test())
                            .await
                            .unwrap();
                    older.settle_removals(&retry).await.unwrap();
                    assert_eq!(
                        older.service().identity().membership(&bob).unwrap().state,
                        MembershipState::Terminated
                    );
                }
            } else {
                service
                    .commit(|owner| owner.reapply_departure(&alice, DepartureStage::Closed))
                    .await
                    .unwrap();
                service.settle_removals(&list).await.unwrap();
            }
        }
        let complete = std::fs::read_to_string(&list).unwrap();
        assert_eq!(complete.lines().count(), 3);
        assert!(!complete.contains("case-7m1"));
        drop(service);
        for _ in 0..2 {
            let mut restored = PersistedService::start(config(), between.clone())
                .await
                .unwrap();
            let settled = restored.settle_removals(&list).await.unwrap();
            let identity = restored.service().identity();
            assert_eq!(
                identity
                    .events()
                    .iter()
                    .filter(|event| event.reason_class == "listed-split-access-ended")
                    .count(),
                1
            );
            assert!(
                identity
                    .merge_record(&merge.case)
                    .unwrap()
                    .split_repaired_by
                    .is_none()
            );
            assert_eq!(settled.splits_pending, 1);
        }
        for copy in [backup.detached_copy_for_test(), backup] {
            let mut restored = PersistedService::start(config(), copy).await.unwrap();
            let settled = restored.settle_removals(&list).await.unwrap();
            assert_eq!(settled.appended, 0);
            let identity = restored.service().identity();
            assert_eq!(
                identity.membership(&alice).unwrap().state,
                MembershipState::Terminated
            );
            assert_eq!(
                identity.membership(&bob).unwrap().state,
                MembershipState::Active
            );
            if !split_first {
                // Crash after committing the split, before appending its line.
                let end = complete.trim_end().rfind('\n').unwrap() + 1;
                std::fs::write(&list, &complete[..end]).unwrap();
                let mut live = PersistedService::start(config(), store.clone())
                    .await
                    .unwrap();
                assert_eq!(live.settle_removals(&list).await.unwrap().appended, 1);
                assert_eq!(std::fs::read_to_string(&list).unwrap(), complete);
            }
        }
        std::fs::remove_dir_all(directory).unwrap();
    }
}

const LOGIN_ROUTE: &str = "primary";
/// A second route of the same application, not RataHQ-level: an invitation takes no
/// RataHQ-level login.
const INVITED_ROUTE: &str = "product";
const INVITED: &str = "sub-invited";
const LOGIN_NONCE: &str = "nonce-0123456789abcdef";
const LOGIN_SEED: u8 = 77;

fn consumer_application() -> ratahq_identity::domain::ApplicationId {
    ratahq_identity::domain::ApplicationId::new(CONSUMER_APPLICATION).unwrap()
}

fn base64url(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// An ID token of `sub` for the consumer application's login route.
fn id_token(sub: &str) -> String {
    use ed25519_dalek::Signer as _;
    let input = format!(
        "{}.{}",
        base64url(br#"{"alg":"EdDSA","kid":"login-key","typ":"JWT"}"#),
        base64url(
            serde_json::json!({
                "iss": "https://issuer.example",
                "aud": "client-1",
                "sub": sub,
                "iat": NOW - 5,
                "exp": NOW + 300,
                "auth_time": NOW - 10,
                "nonce": LOGIN_NONCE,
            })
            .to_string()
            .as_bytes()
        )
    );
    let signature = signing_key(LOGIN_SEED).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

fn login(identity: &IdentityRegister, sub: &str) -> ratahq_identity::VerifiedProviderLogin {
    let route = if sub.starts_with(INVITED) {
        INVITED_ROUTE
    } else {
        LOGIN_ROUTE
    };
    login_at(identity, &consumer_application(), route, sub)
}

fn login_at(
    identity: &IdentityRegister,
    application: &ratahq_identity::domain::ApplicationId,
    route: &str,
    sub: &str,
) -> ratahq_identity::VerifiedProviderLogin {
    identity
        .verify_provider_login(
            application,
            &ratahq_identity::domain::ProviderRouteId::new(route).unwrap(),
            &id_token(sub),
            &ratahq_identity::LoginExpectation {
                nonce: LOGIN_NONCE,
                now_unix_seconds: NOW,
                max_age_seconds: None,
            },
        )
        .unwrap()
}

fn signed_in(
    identity: &IdentityRegister,
    sub: &str,
) -> Result<ratahq_identity::SubjectCapability, ServiceError> {
    Ok(identity.login_session_capability(login(identity, sub), NOW)?)
}

fn stepped_up(
    identity: &IdentityRegister,
    sub: &str,
    action: ratahq_identity::StepUpAction,
) -> Result<ratahq_identity::SubjectCapability, ServiceError> {
    let session = signed_in(identity, sub)?;
    Ok(identity.step_up(session, login(identity, sub), action, NOW - 60, NOW)?)
}

fn login_route(route: &str) -> ratahq_identity::ProviderRouteConfig {
    use ratahq_identity::domain::{NamespaceScopeKind, NamespaceVersion, ProviderRouteId};
    ratahq_identity::ProviderRouteConfig {
        route: ProviderRouteId::new(route).unwrap(),
        application: consumer_application(),
        issuer: "https://issuer.example".to_owned(),
        client_id: "client-1".to_owned(),
        redirect_uri: "https://app.example/me/callback".to_owned(),
        authorization_endpoint: "https://issuer.example/authorize".to_owned(),
        token_endpoint: "https://issuer.example/token".to_owned(),
        namespace_scope_kind: NamespaceScopeKind::Application,
        namespace_version: NamespaceVersion::new("v1").unwrap(),
        keys: vec![ratahq_identity::PinnedKey::Okp {
            kid: "login-key".to_owned(),
            crv: "Ed25519".to_owned(),
            x: base64url(signing_key(LOGIN_SEED).verifying_key().as_bytes()),
        }],
        key_source: None,
        token_endpoint_auth_method: Default::default(),
    }
}

/// `who` signs up through the RataHQ-level route. Returns the sign-in.
fn sign_up(
    owner: &mut RataHqService,
    who: &str,
    sub: &str,
) -> Result<ratahq_identity::domain::BindingId, ServiceError> {
    let grant = |role| owner.bootstrap.grant(role, test_actor());
    let provisioner = grant(IdentityActorRole::IdentityProvisioner)?;
    let policy = grant(IdentityActorRole::ConstitutionalPolicyAuthority)?;
    let adjudicator = grant(IdentityActorRole::IdentityAdjudicator)?;
    let subject = SubjectId::new(who).unwrap();
    let login = login(owner.identity(), sub);
    let identity = owner.touch_identity();
    let signed_up = identity.create_or_bind_from_login(
        login,
        NOW,
        ratahq_identity::CreationRoute::Oauth,
        ratahq_identity::CeremonyBranch::CreateProvisionalPerson {
            subject: subject.clone(),
            participation_epoch: ratahq_identity::domain::ParticipationEpochId::new(format!(
                "epoch-{who}"
            ))
            .unwrap(),
        },
    )?;
    identity.activate_participation_epoch(&policy, &subject)?;
    identity.canonicalize_person(&adjudicator, &subject, "duplicate-review-complete")?;
    identity.transition_membership(
        &provisioner,
        &signed_up.membership.unwrap(),
        ratahq_identity::MembershipTransition::Activate,
        "provisioning-activated",
    )?;
    Ok(signed_up.binding.unwrap())
}

/// Alice and Bob as in [`merge_ready`], each signed up through a RataHQ-level route. Two
/// memberships are declared in further applications, for them to claim. Returns bob's sign-in.
async fn signed_up_ready<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    first: &str,
) -> ratahq_identity::domain::BindingId {
    signed_up_with(service, first, true).await
}

/// As [`signed_up_ready`]; without `shared`, alice only has a membership in another application,
/// so merging bob into her creates a successor.
async fn signed_up_with<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    first: &str,
    shared: bool,
) -> ratahq_identity::domain::BindingId {
    if !shared {
        provision_in(service, "application-management", "alice").await;
    }
    let moved = service
        .commit(|owner| {
            let tenant = ratahq_identity::domain::TenantId::new("tenant-management").unwrap();
            let operator = owner.bootstrap.grant(
                IdentityActorRole::ConstitutionalPolicyAuthority,
                test_actor(),
            )?;
            let administrator = owner
                .bootstrap
                .grant(IdentityActorRole::TenantAdministrator, test_actor())?;
            let identity = owner.touch_identity();
            identity.register_application(
                &administrator,
                consumer_application(),
                tenant.clone(),
            )?;
            identity.register_ratahq_core_provider_route(
                &operator,
                &tenant,
                login_route(LOGIN_ROUTE),
            )?;
            identity.register_provider_route(&operator, &tenant, login_route(INVITED_ROUTE))?;
            for (index, declared) in DECLARED.into_iter().enumerate() {
                let application = ratahq_identity::domain::ApplicationId::new(declared).unwrap();
                let enrolment = owner.bootstrap.grant_enrolment(
                    tenant.clone(),
                    application.clone(),
                    test_actor(),
                    ratahq_identity::EnrolmentOrigin::Workload,
                );
                let identity = owner.touch_identity();
                identity.register_application(&administrator, application, tenant.clone())?;
                identity.enrol_application_account(
                    &enrolment,
                    ratahq_identity::domain::ApplicationUserId::new("declared").unwrap(),
                    SubjectId::new(format!("enr-{index:032x}")).unwrap(),
                    ratahq_identity::domain::ParticipationEpochId::new(format!(
                        "epoch-declared-{index}"
                    ))
                    .unwrap(),
                )?;
            }
            if shared {
                sign_up(owner, "alice", "sub-alice")?;
            }
            sign_up(owner, "bob", "sub-bob")
        })
        .await
        .unwrap();
    open_bobs_case(service, first).await;
    moved
}

const DECLARED: [&str; 2] = ["application-declared-one", "application-declared-two"];

fn test_actor() -> ratahq_identity::domain::ActorRef {
    ratahq_identity::domain::ActorRef::new("test-operator").unwrap()
}

/// Somebody an invitation let in to alice's membership.
fn invite(owner: &mut RataHqService) -> Result<ratahq_identity::domain::BindingId, ServiceError> {
    invite_as(owner, "alice", INVITED)
}

/// `sub`, whom an invitation let in to the membership of `who`.
fn invite_as(
    owner: &mut RataHqService,
    who: &str,
    sub: &str,
) -> Result<ratahq_identity::domain::BindingId, ServiceError> {
    let membership = owner
        .identity()
        .pair_reserving_membership(&SubjectId::new(who).unwrap(), &consumer_application())
        .unwrap()
        .membership_id
        .clone();
    let login = login(owner.identity(), sub);
    Ok(owner
        .touch_identity()
        .test_let_in_by_invitation(&membership, login)?)
}

/// Whoever signs in with `sub` claims the membership declared in `application`.
fn claim(
    owner: &mut RataHqService,
    sub: &str,
    application: &str,
    now: u64,
) -> Result<ratahq_identity::domain::MembershipId, ServiceError> {
    let cap = signed_in(owner.identity(), sub)?;
    let cap = owner.touch_identity().test_confirmed_to_link(cap, now)?;
    let index = DECLARED
        .iter()
        .position(|declared| *declared == application)
        .unwrap();
    let declared = owner
        .identity()
        .pair_reserving_membership(
            &SubjectId::new(format!("enr-{index:032x}")).unwrap(),
            &ratahq_identity::domain::ApplicationId::new(application).unwrap(),
        )
        .unwrap()
        .membership_id
        .clone();
    owner.subject_claim_membership(&cap, &declared, "ceremony-001", now)?;
    Ok(declared)
}

fn recovery_codes(seed: u8) -> ratahq_identity::recovery::RecoveryCodeMaterial {
    ratahq_identity::recovery::RecoveryCodeMaterial::from_csprng_bytes(
        (0..10).map(|index| [seed + index; 32]).collect(),
    )
    .unwrap()
}

/// Bob is merged into alice by mistake with his sign-in `moved`, under dual control.
async fn merge_moving<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    first: &str,
    second: &str,
    moved: &ratahq_identity::domain::BindingId,
) -> ratahq_identity::MergeRecord {
    let merge = service
        .propose_identity_merge(
            first,
            ProposeMergeCommand {
                rebind: vec![moved.to_string()],
                ..propose_merge("merge-moved")
            },
            NOW,
        )
        .await
        .unwrap()
        .result
        .0
        .proposal
        .proposal_id;
    service
        .approve_identity_proposal(
            second,
            decide("approve-moved", "merge", &merge, ProposalDecision::Approve),
            NOW,
        )
        .await
        .unwrap()
        .result
        .0
        .merge_record
        .unwrap()
}

/// Split that merge again under dual control: each relation back to its recorded origin.
async fn file_repair<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    second: &str,
    record: &ratahq_identity::MergeRecord,
) -> String {
    service
        .propose_identity_split(
            second,
            ProposeSplitCommand {
                idempotency_key: key("split-moved"),
                created_at_unix_seconds: NOW,
                case: "case-7s1".to_owned(),
                merge_case: "case-7m1".to_owned(),
                assignments: record
                    .memberships
                    .iter()
                    .map(|merged| {
                        let subject = merged.origin_subject.clone();
                        let assignment = if subject.as_str() == "alice" {
                            SplitAssignment::RemainsWith { subject }
                        } else {
                            SplitAssignment::AssignTo { subject }
                        };
                        (merged.origin_membership.to_string(), assignment)
                    })
                    .collect(),
                reason_class: "erroneous-merge".to_owned(),
                operator_principal: String::new(),
            },
            NOW,
        )
        .await
        .unwrap()
        .result
        .0
        .proposal
        .proposal_id
}

async fn split_moved<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    first: &str,
    second: &str,
    record: &ratahq_identity::MergeRecord,
) {
    let split = file_repair(service, second, record).await;
    service
        .approve_identity_proposal(
            first,
            decide(
                "approve-split-moved",
                "split",
                &split,
                ProposalDecision::Approve,
            ),
            NOW,
        )
        .await
        .unwrap();
}

async fn link_through<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    from: &str,
    to: &str,
) -> ratahq_identity::domain::BindingId {
    service
        .commit(|owner| {
            let cap = stepped_up(owner.identity(), from, ratahq_identity::StepUpAction::Link)?;
            let login = login(owner.identity(), to);
            Ok(owner.subject_link_binding(&cap, login, NOW)?)
        })
        .await
        .unwrap()
}

/// Bob is merged into alice by mistake with his sign-in moved. There he links another sign-in,
/// enrols codes, claims a membership and grants a read, and somebody redeems an invitation. The
/// split ends all of it and keeps what alice linked, each side of a restart. Nothing else would
/// end it: the split is refused on no other ground, unless he also begins a recovery. Where the
/// database is a copy from before the split, the removals list ends the same.
async fn split_ends_moved_access<S: ratahq_store::Store + Clone + 'static>(
    store: S,
    recovery: bool,
    listed: bool,
) {
    use crate::owner_grants::{
        OwnerPresentationGrantQuery, StoredGrantIdentityBinding, StoredOwnerPresentationGrant,
    };
    use ratahq_identity::{BindingState, MembershipState, StepUpAction, SubjectSessionClass};

    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    let moved = signed_up_ready(&mut service, &first).await;
    let record = merge_moving(&mut service, &first, &second, &moved).await;
    // The register's own bookkeeping never reaches the response.
    assert!(
        serde_json::to_value(&record)
            .unwrap()
            .get("bindings_since")
            .is_none()
    );

    let own = link_through(&mut service, "sub-alice", "sub-alice-second").await;
    let added = link_through(&mut service, "sub-bob", "sub-bob-second").await;
    let codes = recovery_codes(0);
    let (redeemed, claimed) = service
        .commit(|owner| {
            let cap = stepped_up(
                owner.identity(),
                "sub-bob-second",
                StepUpAction::RecoveryCodes,
            )?;
            owner.subject_enroll_recovery_codes(&cap, &codes, NOW)?;
            let redeemed = invite(owner)?;
            let claimed = claim(owner, "sub-bob-second", DECLARED[0], NOW)?;
            let membership = owner
                .identity()
                .membership(cap.membership().unwrap())
                .unwrap()
                .clone();
            owner.owner_grants_mut().insert_owner_presentation_grant(
                StoredOwnerPresentationGrant {
                    grant_id: key("grant-moved"),
                    tenant_id: membership.tenant.to_string(),
                    application_id: membership.application.to_string(),
                    subject: membership.handle.as_str().to_owned(),
                    purpose: crate::consumer::ContributionPurpose::LivingRecord,
                    recipient: "recipient".to_owned(),
                    period_start: NOW - 100,
                    period_end: NOW + 100,
                    registered_at_unix_seconds: NOW,
                    identity: StoredGrantIdentityBinding {
                        membership_epoch: membership.membership_epoch,
                        binding_epoch: membership.binding_epoch,
                    },
                },
                0,
            )?;
            Ok((redeemed, claimed))
        })
        .await
        .unwrap();
    let granted = |service: &PersistedService<S>| {
        let owner = service.service();
        let membership = owner
            .identity()
            .pair_reserving_membership(&SubjectId::new("alice").unwrap(), &consumer_application())
            .unwrap();
        owner
            .core
            .owner_grants()
            .matches_owner_presentation_grant(OwnerPresentationGrantQuery {
                tenant_id: membership.tenant.as_str(),
                application_id: membership.application.as_str(),
                subject: membership.handle.as_str(),
                grant_id: &key("grant-moved"),
                purpose: crate::consumer::ContributionPurpose::LivingRecord,
                recipient: "recipient",
                period: (NOW, NOW),
                membership_epoch: membership.membership_epoch,
                binding_epoch: membership.binding_epoch,
                made_after: None,
            })
    };
    let shown = codes.expose_once();
    let open = |service: &PersistedService<S>| {
        let identity = service.service().identity();
        [
            signed_in(identity, "sub-bob").is_ok(),
            signed_in(identity, "sub-bob-second").is_ok(),
            identity.binding(&added).unwrap().state == BindingState::Active,
            signed_in(identity, INVITED).is_ok(),
            identity.binding(&redeemed).unwrap().state == BindingState::Active,
            identity.membership(&claimed).unwrap().state == MembershipState::Active,
            granted(service),
        ]
    };
    let codes_open = |service: &PersistedService<S>| {
        service
            .service()
            .identity()
            .recovery_code_membership(&shown[0])
            .is_some()
    };
    assert_eq!(open(&service), [true; 7]);
    assert!(codes_open(&service));
    if recovery {
        service
            .begin_subject_recovery(CONSUMER_APPLICATION, &shown[0], None, NOW)
            .await
            .unwrap();
    }
    let session = service
        .complete_subject_login(
            CONSUMER_APPLICATION,
            LOGIN_ROUTE,
            &id_token("sub-bob-second"),
            LOGIN_NONCE,
            None,
            NOW,
        )
        .await
        .unwrap()
        .handle;
    drop(service);

    let mut service = two_adjudicators(store.clone()).await;
    service
        .read_authority()
        .subject_session(&session, NOW)
        .await
        .unwrap();
    assert_eq!(open(&service), [true; 7]);
    assert_eq!(codes_open(&service), !recovery);
    if listed {
        let list = std::env::temp_dir().join(format!(
            "ratahq-listed-access-{}-{}",
            std::process::id(),
            ENTROPY.fetch_add(1, Ordering::Relaxed)
        ));
        service.create_removals(&list).unwrap();
        let (target, _) = crate::removals::RemovalsList::open(
            &list,
            &config().operator,
            service.service().core.custody(),
        )
        .unwrap();
        let merge = service
            .service()
            .identity()
            .merge_record(&record.case)
            .unwrap();
        let entry = crate::removals::Removal::Split {
            merge: target.merge_tag(merge),
            cancelled: BTreeSet::new(),
            kept: BTreeSet::new(),
        };
        std::sync::Arc::new(target).append(entry).await.unwrap();
        let settled = service.settle_removals(&list).await.unwrap();
        assert_eq!(settled.splits_pending, 1);
        assert_eq!(open(&service), [false; 7]);
        assert!(!codes_open(&service));
        std::fs::remove_file(list).unwrap();
    }
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    split_moved(&mut service, &first, &second, &record).await;
    assert_eq!(open(&service), [false; 7]);
    assert!(!codes_open(&service));
    drop(service);

    let service = two_adjudicators(store).await;
    assert_eq!(open(&service), [false; 7]);
    assert!(!codes_open(&service));
    let identity = service.service().identity();
    assert_eq!(identity.binding(&own).unwrap().state, BindingState::Active);
    for kept in ["sub-alice", "sub-alice-second"] {
        assert_eq!(
            signed_in(identity, kept).unwrap().class(),
            SubjectSessionClass::Ordinary
        );
    }
    assert!(
        service
            .read_authority()
            .subject_session(&session, NOW)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_split_proposal_names_who_it_gives_no_account_back() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    let moved = signed_up_ready(&mut service, &first).await;
    let record = merge_moving(&mut service, &first, &second, &moved).await;
    let split = |label: &str, case: &str| ProposeSplitCommand {
        idempotency_key: key(label),
        created_at_unix_seconds: NOW,
        case: case.to_owned(),
        merge_case: "case-7m1".to_owned(),
        assignments: record
            .memberships
            .iter()
            .map(|merged| {
                (
                    merged.origin_membership.to_string(),
                    SplitAssignment::Ambiguous,
                )
            })
            .collect(),
        reason_class: "erroneous-merge".to_owned(),
        operator_principal: String::new(),
    };
    let bob = SubjectId::new("bob").unwrap();

    // The proposer in the answer to filing it, the approver on reading it and in the answer to
    // approving it.
    let filed = service
        .propose_identity_split(&first, split("split-ambiguous", "case-7s1"), NOW)
        .await
        .unwrap()
        .result
        .0
        .proposal;
    let read = service
        .read_authority()
        .identity_proposal(&second, "split", &filed.proposal_id, NOW)
        .unwrap();
    assert_eq!(read, filed);
    let approved = service
        .approve_identity_proposal(
            &second,
            decide(
                "approve-ambiguous",
                "split",
                &filed.proposal_id,
                ProposalDecision::Approve,
            ),
            NOW,
        )
        .await
        .unwrap()
        .result
        .0
        .proposal;
    for view in [&filed, &approved] {
        assert_eq!(view.not_restored.as_ref(), Some(&bob));
        assert!(view.left_without_sign_in.is_empty());
    }

    // As it says: he has no account, and the merge cannot be split again.
    let identity = service.service().identity();
    assert!(matches!(
        identity.person(&bob).unwrap().disposition(),
        ratahq_identity::PersonDisposition::Superseded { .. }
    ));
    assert_eq!(
        refusal_code(
            service
                .propose_identity_split(&first, split("split-again", "case-7s2"), NOW)
                .await
                .unwrap_err()
        ),
        "identity-transition-refused"
    );
}

#[tokio::test]
async fn only_two_adjudicators_can_merge_a_separated_person_again() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    let moved = signed_up_ready(&mut service, &first).await;
    let record = merge_moving(&mut service, &first, &second, &moved).await;
    split_moved(&mut service, &first, &second, &record).await;
    let bob = SubjectId::new("bob").unwrap();
    let person = |service: &PersistedService<InMemoryStore>| {
        service.service().identity().person(&bob).unwrap().clone()
    };
    let superseded = |service: &PersistedService<InMemoryStore>| {
        matches!(
            person(service).disposition(),
            ratahq_identity::PersonDisposition::Superseded { .. }
        )
    };

    open_bobs_case_as(&mut service, &first, "case-7m2").await;
    let merge = |label: &str| ProposeMergeCommand {
        case: "case-7m2".to_owned(),
        ..propose_merge(label)
    };
    // Nobody but an adjudicator files it, and the one who filed it cannot approve it.
    let manager = token(
        &mut service,
        (MANAGEMENT_CLIENT, MANAGEMENT_KEY, MANAGEMENT_SEED),
    )
    .await;
    assert!(matches!(
        service
            .propose_identity_merge(&manager, merge("again-manager"), NOW)
            .await
            .unwrap_err(),
        ServiceError::ClientAuth(ClientAuthError::InsufficientScope)
    ));
    let before = person(&service);
    let id = service
        .propose_identity_merge(&first, merge("again-file"), NOW)
        .await
        .unwrap()
        .result
        .0
        .proposal
        .proposal_id;
    let approve = |label: &str| decide(label, "merge", &id, ProposalDecision::Approve);
    assert_eq!(
        refusal_code(
            service
                .approve_identity_proposal(&first, approve("again-self"), NOW)
                .await
                .unwrap_err()
        ),
        "identity-proposal-self-approval"
    );
    assert_eq!(person(&service), before);
    assert!(!superseded(&service));
    service
        .approve_identity_proposal(&second, approve("again-second"), NOW)
        .await
        .unwrap();
    assert!(superseded(&service));
}

/// An earlier version settled a listed split: it ended the moved sign-in alone. The next start
/// ends the rest, and a later one nothing that alice has added since.
async fn an_upgrade_completes_a_listed_split<S: ratahq_store::Store + Clone + 'static>(store: S) {
    use ratahq_identity::{BindingState, MembershipState, StepUpAction};

    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    let moved = signed_up_ready(&mut service, &first).await;
    let record = merge_moving(&mut service, &first, &second, &moved).await;
    let added = link_through(&mut service, "sub-bob", "sub-bob-second").await;
    let codes = recovery_codes(0);
    let (redeemed, claimed) = service
        .commit(|owner| {
            let cap = stepped_up(
                owner.identity(),
                "sub-bob-second",
                StepUpAction::RecoveryCodes,
            )?;
            owner.subject_enroll_recovery_codes(&cap, &codes, NOW)?;
            let redeemed = invite(owner)?;
            let claimed = claim(owner, "sub-bob-second", DECLARED[0], NOW)?;
            let actor = owner.bootstrap.grant(
                IdentityActorRole::ConstitutionalPolicyAuthority,
                test_actor(),
            )?;
            let identity = owner.touch_identity();
            identity.test_forget_added_through();
            identity.test_end_moved_sign_ins_only(&actor, &record.case)?;
            Ok((redeemed, claimed))
        })
        .await
        .unwrap();
    let list = std::env::temp_dir().join(format!(
        "ratahq-listed-upgrade-{}-{}",
        std::process::id(),
        ENTROPY.fetch_add(1, Ordering::Relaxed)
    ));
    service.create_removals(&list).unwrap();
    let (target, _) = crate::removals::RemovalsList::open(
        &list,
        &config().operator,
        service.service().core.custody(),
    )
    .unwrap();
    let merge = target.merge_tag(
        service
            .service()
            .identity()
            .merge_record(&record.case)
            .unwrap(),
    );
    std::sync::Arc::new(target)
        .append(crate::removals::Removal::Split {
            merge,
            cancelled: BTreeSet::new(),
            kept: BTreeSet::new(),
        })
        .await
        .unwrap();
    let shown = codes.expose_once();
    let open = |service: &PersistedService<S>| {
        let identity = service.service().identity();
        [
            identity.binding(&added).unwrap().state == BindingState::Active,
            identity.binding(&redeemed).unwrap().state == BindingState::Active,
            identity.membership(&claimed).unwrap().state == MembershipState::Active,
            identity.recovery_code_membership(&shown[0]).is_some(),
        ]
    };
    assert!(signed_in(service.service().identity(), "sub-bob").is_err());
    assert_eq!(open(&service), [true; 4]);
    drop(service);

    let mut service = two_adjudicators(store.clone()).await;
    assert_eq!(
        service.settle_removals(&list).await.unwrap().splits_pending,
        1
    );
    assert_eq!(open(&service), [false; 4]);

    // Alice is back on her own: a second sign-in, codes, a claim and an invitation.
    let own = link_through(&mut service, "sub-alice", "sub-alice-second").await;
    let codes = recovery_codes(100);
    let (invited, kept) = service
        .commit(|owner| {
            let cap = stepped_up(owner.identity(), "sub-alice", StepUpAction::RecoveryCodes)?;
            owner.subject_enroll_recovery_codes(&cap, &codes, NOW)?;
            Ok((invite(owner)?, claim(owner, "sub-alice", DECLARED[1], NOW)?))
        })
        .await
        .unwrap();
    let shown = codes.expose_once();
    let journal = service.service().identity().events().len();
    drop(service);
    for _ in 0..2 {
        let mut service = two_adjudicators(store.clone()).await;
        assert_eq!(
            service.settle_removals(&list).await.unwrap().splits_pending,
            1
        );
        assert_eq!(open(&service), [false; 4]);
        let identity = service.service().identity();
        assert_eq!(identity.events().len(), journal);
        for binding in [&own, &invited] {
            assert_eq!(
                identity.binding(binding).unwrap().state,
                BindingState::Active
            );
        }
        assert_eq!(
            identity.membership(&kept).unwrap().state,
            MembershipState::Active
        );
        assert!(identity.recovery_code_membership(&shown[0]).is_some());
    }
    std::fs::remove_file(list).unwrap();
}

/// The rows of an earlier version, which recorded none of this, are split after a restart. The
/// approved proposal alone tells when the merge was.
async fn split_dates_an_old_merge<S: ratahq_store::Store + Clone>(store: S) {
    use ratahq_identity::{BindingState, MembershipState, StepUpAction};

    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    let moved = signed_up_ready(&mut service, &first).await;
    // Alice's own, from before the merge.
    let codes = recovery_codes(0);
    let own = link_through(&mut service, "sub-alice", "sub-alice-second").await;
    let kept = service
        .commit(|owner| {
            let cap = stepped_up(owner.identity(), "sub-alice", StepUpAction::RecoveryCodes)?;
            owner.subject_enroll_recovery_codes(&cap, &codes, NOW - 1)?;
            claim(owner, "sub-alice", DECLARED[0], NOW - 1)
        })
        .await
        .unwrap();
    let record = merge_moving(&mut service, &first, &second, &moved).await;
    let added = link_through(&mut service, "sub-bob", "sub-bob-second").await;
    let ended = service
        .commit(|owner| {
            let ended = claim(owner, "sub-bob-second", DECLARED[1], NOW)?;
            owner.touch_identity().test_forget_added_through();
            Ok(ended)
        })
        .await
        .unwrap();
    drop(service);

    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    split_moved(&mut service, &first, &second, &record).await;
    drop(service);

    let service = two_adjudicators(store).await;
    let identity = service.service().identity();
    let state = |membership| identity.membership(membership).unwrap().state;
    assert_eq!(state(&kept), MembershipState::Active);
    assert_eq!(state(&ended), MembershipState::Suspended);
    assert_eq!(identity.binding(&own).unwrap().state, BindingState::Active);
    assert_eq!(
        identity.binding(&added).unwrap().state,
        BindingState::Revoked
    );
    assert!(
        identity
            .recovery_code_membership(&codes.expose_once()[0])
            .is_some()
    );
    assert!(signed_in(identity, "sub-bob").is_err());
}

#[tokio::test]
async fn a_split_dates_an_old_merge_by_its_approved_proposal() {
    split_dates_an_old_merge(InMemoryStore::new()).await;
}

#[tokio::test]
async fn a_start_completes_a_listed_split_an_earlier_version_settled() {
    an_upgrade_completes_a_listed_split(InMemoryStore::new()).await;
}

#[tokio::test]
async fn a_split_ends_access_added_through_a_moved_sign_in() {
    for recovery in [false, true] {
        for listed in [false, true] {
            split_ends_moved_access(InMemoryStore::new(), recovery, listed).await;
        }
    }
}

#[tokio::test]
async fn a_split_ends_moved_access_across_a_postgres_restart() {
    // postgres-gate.sh runs this by name with a database and refuses the skip below.
    let Ok(url) = std::env::var("RATAHQ_TEST_DATABASE_URL") else {
        assert!(
            std::env::var_os("RATAHQ_REQUIRE_POSTGRES").is_none(),
            "RATAHQ_REQUIRE_POSTGRES is set without RATAHQ_TEST_DATABASE_URL"
        );
        eprintln!("skipped: RATAHQ_TEST_DATABASE_URL unset");
        return;
    };
    let admin = sqlx::PgPool::connect(&url).await.unwrap();
    for name in [
        "split",
        "split_listed",
        "split_upgrade",
        "split_old",
        "repair_first",
        "close_first",
    ] {
        let schema = format!("{name}_{}", std::process::id());
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
            .execute(&admin)
            .await
            .unwrap();
        let options = url
            .parse::<sqlx::postgres::PgConnectOptions>()
            .unwrap()
            .options([("search_path", schema.as_str())]);
        let store = ratahq_store_postgres::PostgresStore::connect_with_options(options)
            .await
            .unwrap();
        if matches!(name, "repair_first" | "close_first") {
            repair_order(store, name == "close_first", true).await;
        } else if name == "split_old" {
            split_dates_an_old_merge(store).await;
        } else if name == "split_upgrade" {
            an_upgrade_completes_a_listed_split(store).await;
        } else {
            split_ends_moved_access(store, false, name == "split_listed").await;
        }
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
            .execute(&admin)
            .await
            .unwrap();
    }
}

/// Both writers read the same revision. Exercise both orders at the commit fence.
async fn repair_order<S: ratahq_store::Store + Clone + 'static>(
    store: S,
    close_first: bool,
    notify: bool,
) {
    use ratahq_identity::{MembershipState, StepUpAction};
    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    let moved = signed_up_ready(&mut service, &first).await;
    let merge = merge_moving(&mut service, &first, &second, &moved).await;
    let split = file_repair(&mut service, &second, &merge).await;
    let cap = stepped_up(service.service().identity(), "sub-bob", StepUpAction::Leave).unwrap();
    let id = cap.membership().unwrap().clone();
    if notify {
        let anchor = service.service().identity().session_anchor(&cap).unwrap();
        let prepared = service
            .service()
            .core
            .prepare_subject_action(
                &anchor,
                "subject-leave",
                StepUpAction::Leave,
                &key("leave-moved"),
                None,
            )
            .unwrap();
        service
            .commit(|owner| owner.subject_leave_operation(prepared, &anchor, BTreeMap::new(), NOW))
            .await
            .unwrap();
    } else {
        service
            .commit(|owner| owner.subject_leave_application(cap))
            .await
            .unwrap();
    }
    let mut other = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let close = stepped_up(other.service().identity(), "sub-bob", StepUpAction::Leave).unwrap();
    let approve = || {
        decide(
            "approve-split-moved",
            "split",
            &split,
            ProposalDecision::Approve,
        )
    };
    if close_first {
        other
            .commit(|owner| owner.subject_close_departure(&close))
            .await
            .unwrap();
        assert!(
            service
                .approve_identity_proposal(&first, approve(), NOW)
                .await
                .is_err()
        );
        service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        service
            .approve_identity_proposal(&first, approve(), NOW)
            .await
            .unwrap();
    } else {
        service
            .approve_identity_proposal(&first, approve(), NOW)
            .await
            .unwrap();
        assert!(
            other
                .commit(|owner| owner.subject_close_departure(&close))
                .await
                .is_err()
        );
    }
    for _ in 0..2 {
        let mut reader = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        let manager = token(
            &mut reader,
            (MANAGEMENT_CLIENT, MANAGEMENT_KEY, MANAGEMENT_SEED),
        )
        .await;
        let page = reader
            .read_authority_handle()
            .management_business_history(&manager, crate::BusinessHistoryRequest::default(), NOW)
            .await
            .unwrap();
        let events = |kind: &str| {
            page.events
                .iter()
                .filter(|e| e.kind.as_str() == kind)
                .collect::<Vec<_>>()
        };
        let left = events("subject-left");
        let cancelled = events("subject-leave-cancelled");
        assert_eq!(left.len(), usize::from(notify));
        assert_eq!(cancelled.len(), usize::from(notify && !close_first));
        if let Some(event) = cancelled.first() {
            assert_eq!(event.scope, left[0].scope);
            assert_eq!(event.target.resource_id, left[0].target.resource_id);
            assert!(event.summary.adjudicator_client_id.is_none());
        }
        let row = reader.service().identity().membership(&id).unwrap();
        assert_eq!(
            row.state,
            if close_first {
                MembershipState::Terminated
            } else {
                MembershipState::Active
            }
        );
    }
}
#[tokio::test]
async fn repair_notifications_follow_the_committed_order() {
    for close_first in [true, false] {
        for notify in [true, false] {
            repair_order(InMemoryStore::new(), close_first, notify).await;
        }
    }
}

#[tokio::test]
async fn repair_list_survives_either_side_of_append() {
    use ratahq_identity::{MembershipState, StepUpAction};
    for attached in [true, false] {
        let store = InMemoryStore::new();
        let mut service = two_adjudicators(store.clone()).await;
        let first = token(&mut service, FIRST).await;
        let second = token(&mut service, SECOND).await;
        let moved = signed_up_ready(&mut service, &first).await;
        let merge = merge_moving(&mut service, &first, &second, &moved).await;
        let before = store.detached_copy_for_test();
        let path = std::env::temp_dir().join(format!("repair-{}-{attached}", std::process::id()));
        service.create_removals(&path).unwrap();
        let cap = stepped_up(service.service().identity(), "sub-bob", StepUpAction::Leave).unwrap();
        let id = cap.membership().unwrap().clone();
        let anchor = service.service().identity().session_anchor(&cap).unwrap();
        let prepared = service
            .service()
            .core
            .prepare_subject_action(
                &anchor,
                "subject-leave",
                StepUpAction::Leave,
                &key("leave-moved"),
                None,
            )
            .unwrap();
        service
            .commit(|owner| owner.subject_leave_operation(prepared, &anchor, BTreeMap::new(), NOW))
            .await
            .unwrap();
        service.settle_removals(&path).await.unwrap();
        let during = store.detached_copy_for_test();
        if !attached {
            service = PersistedService::start(config(), store.clone())
                .await
                .unwrap();
        }
        split_moved(&mut service, &first, &second, &merge).await;
        drop(service);
        let mut original = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        assert_eq!(
            original.settle_removals(&path).await.unwrap().appended,
            u64::from(!attached)
        );
        let reverse = path.with_extension("reverse");
        original.create_removals(&reverse).unwrap();
        let read = |file: &std::path::Path| {
            crate::removals::RemovalsList::open(
                file,
                &config().operator,
                original.service().core.custody(),
            )
            .unwrap()
        };
        let target = std::sync::Arc::new(read(&reverse).0);
        for entry in read(&path).1.into_iter().rev() {
            target.append(entry).await.unwrap();
        }
        for backup in [&before, &during, &store] {
            let copy = backup.detached_copy_for_test();
            for _ in 0..2 {
                let mut reader = PersistedService::start(config(), copy.clone())
                    .await
                    .unwrap();
                reader
                    .settle_removals(if attached { &path } else { &reverse })
                    .await
                    .unwrap();
                let identity = reader.service().identity();
                assert_eq!(
                    identity.membership(&id).unwrap().state,
                    MembershipState::Active
                );
                assert!(signed_in(identity, "sub-alice").is_ok());
                assert!(signed_in(identity, "sub-bob").is_err());
                assert!(identity.membership(&id).unwrap().leave_cancelled);
                // Startup uses wall time, well beyond the test token's expiry.
                use ratahq_store::ServiceStateStore;
                let query = ratahq_store::BusinessHistoryQuery {
                    scope: ratahq_store::HistoryScope::Tenant {
                        tenant_id: identity.membership(&id).unwrap().tenant.to_string(),
                    },
                    cursor_position: None,
                    upper_revision: None,
                    limit: 10,
                    kind: Some(ratahq_store::BusinessEventKind::SubjectLeaveCancelled),
                    state: None,
                    from_unix_seconds: None,
                    to_unix_seconds: None,
                    identifier: None,
                    retention_before_unix_seconds: 0,
                };
                let page = copy
                    .business_history(&config().operator, &query)
                    .await
                    .unwrap();
                assert_eq!(page.events.len(), 1);
            }
        }
        // A closure in a different copy still wins over the cancellation.
        let mut closed = PersistedService::start(config(), during.detached_copy_for_test())
            .await
            .unwrap();
        let close =
            stepped_up(closed.service().identity(), "sub-bob", StepUpAction::Leave).unwrap();
        closed
            .commit(|owner| owner.subject_close_departure(&close))
            .await
            .unwrap();
        if attached {
            // The database has the closure but the append was interrupted.
            let result = closed.settle_removals(&reverse).await.unwrap();
            assert_eq!(result.appended, 1);
            let record = closed
                .service()
                .identity()
                .merge_record(&merge.case)
                .unwrap();
            assert!(record.cancelled_leaves.is_empty());
        } else {
            target
                .append(
                    target
                        .departure(
                            closed.service().identity(),
                            closed.service().identity().membership(&id).unwrap(),
                            ratahq_identity::DepartureStage::Closed,
                            true,
                            &BTreeMap::new(),
                        )
                        .unwrap(),
                )
                .await
                .unwrap();
        }
        let mut reader = PersistedService::start(config(), during.detached_copy_for_test())
            .await
            .unwrap();
        reader.settle_removals(&reverse).await.unwrap();
        assert_eq!(
            reader.service().identity().membership(&id).unwrap().state,
            MembershipState::Terminated
        );
        std::fs::remove_file(reverse).unwrap();
        let cap = stepped_up(
            original.service().identity(),
            "sub-alice",
            StepUpAction::Leave,
        )
        .unwrap();
        original
            .commit(|owner| owner.subject_leave_application(cap))
            .await
            .unwrap();
        assert_eq!(original.settle_removals(&path).await.unwrap().appended, 1);
        let mut reader = PersistedService::start(config(), during).await.unwrap();
        reader.settle_removals(&path).await.unwrap();
        assert_eq!(
            reader.service().identity().membership(&id).unwrap().state,
            MembershipState::Leaving
        );
        std::fs::remove_file(path).unwrap();
    }
}

#[tokio::test]
async fn repair_fence_lists_both_replayed_closures() {
    use ratahq_identity::{MembershipState, StepUpAction};
    let store = InMemoryStore::new();
    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    let moved = signed_up_ready(&mut service, &first).await;
    let before = store.detached_copy_for_test();
    let merge = merge_moving(&mut service, &first, &second, &moved).await;
    let path = std::env::temp_dir().join(format!("two-closures-{}", std::process::id()));
    service.create_removals(&path).unwrap();
    let cap = stepped_up(
        service.service().identity(),
        "sub-alice",
        StepUpAction::Leave,
    )
    .unwrap();
    service
        .commit(|owner| owner.subject_leave_application(cap))
        .await
        .unwrap();
    service.settle_removals(&path).await.unwrap();
    let copy = before.detached_copy_for_test();
    let mut restored = PersistedService::start(config(), copy.clone())
        .await
        .unwrap();
    assert_eq!(
        restored
            .settle_removals(&path)
            .await
            .unwrap()
            .departures_applied,
        2
    );
    for login in ["sub-alice", "sub-bob"] {
        let cap = stepped_up(restored.service().identity(), login, StepUpAction::Leave).unwrap();
        restored
            .commit(|owner| owner.subject_close_departure(&cap))
            .await
            .unwrap();
        restored = PersistedService::start(config(), copy.clone())
            .await
            .unwrap();
        restored.settle_removals(&path).await.unwrap();
    }
    let mut reader = PersistedService::start(config(), before).await.unwrap();
    reader.settle_removals(&path).await.unwrap();
    std::fs::remove_file(path).unwrap();
    for row in merge.memberships {
        assert_eq!(
            reader
                .service()
                .identity()
                .membership(&row.origin_membership)
                .unwrap()
                .state,
            MembershipState::Terminated
        );
    }
}

#[tokio::test]
async fn repair_fence_lists_new_decisions_after_restore() {
    use ratahq_identity::{MembershipState, StepUpAction};
    for attached in [true, false] {
        let store = InMemoryStore::new();
        let mut service = two_adjudicators(store.clone()).await;
        let first = token(&mut service, FIRST).await;
        let second = token(&mut service, SECOND).await;
        let moved = signed_up_ready(&mut service, &first).await;
        let merge = merge_moving(&mut service, &first, &second, &moved).await;
        let path = std::env::temp_dir().join(format!("repeat-{}-{attached}", std::process::id()));
        service.create_removals(&path).unwrap();
        let (target, _) = crate::removals::RemovalsList::open(
            &path,
            &config().operator,
            service.service().core.custody(),
        )
        .unwrap();
        let entry = crate::removals::Removal::Split {
            merge: target.merge_tag(&merge),
            cancelled: BTreeSet::new(),
            kept: BTreeSet::new(),
        };
        std::sync::Arc::new(target).append(entry).await.unwrap();
        service.settle_removals(&path).await.unwrap();
        service.commit(invite).await.unwrap();
        let cap = stepped_up(service.service().identity(), INVITED, StepUpAction::Leave).unwrap();
        let id = cap.membership().unwrap().clone();
        let anchor = service.service().identity().session_anchor(&cap).unwrap();
        let prepared = service
            .service()
            .core
            .prepare_subject_action(
                &anchor,
                "subject-leave",
                StepUpAction::Leave,
                &key("again"),
                None,
            )
            .unwrap();
        service
            .commit(|owner| owner.subject_leave_operation(prepared, &anchor, BTreeMap::new(), NOW))
            .await
            .unwrap();
        service.settle_removals(&path).await.unwrap();
        let during = store.detached_copy_for_test();
        let before_append = std::fs::metadata(&path).unwrap().len();
        split_moved(&mut service, &first, &second, &merge).await;
        use ratahq_store::ServiceStateStore;
        let query = ratahq_store::BusinessHistoryQuery {
            scope: ratahq_store::HistoryScope::Tenant {
                tenant_id: service
                    .service()
                    .identity()
                    .membership(&id)
                    .unwrap()
                    .tenant
                    .to_string(),
            },
            cursor_position: None,
            upper_revision: None,
            limit: 100,
            kind: None,
            state: None,
            from_unix_seconds: None,
            to_unix_seconds: None,
            identifier: None,
            retention_before_unix_seconds: 0,
        };
        drop(service);
        if !attached {
            // Simulate a crash after the commit and before its append. Approval
            // itself must run with a settled list on a restored database.
            std::fs::OpenOptions::new()
                .write(true)
                .open(&path)
                .unwrap()
                .set_len(before_append)
                .unwrap();
        }
        let count = |page: &ratahq_store::BusinessHistoryPage, kind: &str| {
            page.events
                .iter()
                .filter(|e| e.kind.as_str() == kind)
                .count()
        };
        for (backup, replay) in [(store, false), (during, true)] {
            let page = backup
                .business_history(&config().operator, &query)
                .await
                .unwrap();
            assert_eq!(count(&page, "subject-left"), 1);
            assert_eq!(
                count(&page, "subject-leave-cancelled"),
                usize::from(!replay)
            );
            for _ in 0..2 {
                let mut reader = PersistedService::start(config(), backup.clone())
                    .await
                    .unwrap();
                let result = reader.settle_removals(&path).await.unwrap();
                assert_eq!(result.listed, 3);
                assert_eq!(
                    reader.service().identity().membership(&id).unwrap().state,
                    MembershipState::Active
                );
                let page = backup
                    .business_history(&config().operator, &query)
                    .await
                    .unwrap();
                // Replaying the decision uses wall time, so that write expires
                // history recorded at the fixture clock (2000 seconds after epoch).
                assert_eq!(count(&page, "subject-left"), usize::from(!replay));
                assert_eq!(count(&page, "subject-leave-cancelled"), 1);
            }
        }
        std::fs::remove_file(path).unwrap();
    }
}

/// What the tests of a repeated split start from: bob, merged into alice by mistake with his
/// sign-in, an attached list, and the copies a restore may use.
struct Repeated {
    service: PersistedService<InMemoryStore>,
    store: InMemoryStore,
    path: std::path::PathBuf,
    first: String,
    second: String,
    merge: ratahq_identity::MergeRecord,
    /// The relation as the merge left it.
    joined: ratahq_identity::MembershipId,
    before: InMemoryStore,
    between: InMemoryStore,
}

const BOB: &str = "sub-invited-bob";

impl Repeated {
    async fn new(shared: bool) -> Self {
        let store = InMemoryStore::new();
        let mut service = two_adjudicators(store.clone()).await;
        let path = std::env::temp_dir().join(format!(
            "repeated-{}-{}",
            std::process::id(),
            ENTROPY.fetch_add(1, Ordering::Relaxed)
        ));
        service.create_removals(&path).unwrap();
        service.settle_removals(&path).await.unwrap();
        let first = token(&mut service, FIRST).await;
        let second = token(&mut service, SECOND).await;
        let moved = signed_up_with(&mut service, &first, shared).await;
        let before = store.detached_copy_for_test();
        let merge = merge_moving(&mut service, &first, &second, &moved).await;
        let joined = held(&service, "alice").unwrap().0;
        let between = store.detached_copy_for_test();
        Self {
            service,
            store,
            path,
            first,
            second,
            merge,
            joined,
            before,
            between,
        }
    }

    async fn split(&mut self) {
        split_moved(&mut self.service, &self.first, &self.second, &self.merge).await;
    }

    /// Go on with a copy of `backup`, settled with the list, as after a restore.
    async fn restore(&mut self, backup: &InMemoryStore) {
        self.store = backup.detached_copy_for_test();
        self.restart().await;
    }

    async fn restart(&mut self) {
        self.service = PersistedService::start(config(), self.store.clone())
            .await
            .unwrap();
        self.service.settle_removals(&self.path).await.unwrap();
    }

    /// Leave without telling the application: a restore would tell it of the cancellation at
    /// the real time, after which the fixture's clock is refused.
    async fn leave_quietly(&mut self, sub: &str) -> String {
        let action = ratahq_identity::StepUpAction::Leave;
        let cap = stepped_up(self.service.service().identity(), sub, action).unwrap();
        let id = cap.membership().unwrap().clone();
        self.service
            .commit(|owner| owner.subject_leave_application(cap))
            .await
            .unwrap();
        self.service.list_departure(&id).await.unwrap();
        self.leave_id(&id)
    }

    fn leave_id(&self, id: &ratahq_identity::MembershipId) -> String {
        let row = self.service.service().identity().membership(id).unwrap();
        row.departure_id().unwrap().to_owned()
    }

    async fn leave(&mut self, sub: &str) -> String {
        let cap = stepped_up(
            self.service.service().identity(),
            sub,
            ratahq_identity::StepUpAction::Leave,
        )
        .unwrap();
        let id = cap.membership().unwrap().clone();
        let anchor = self
            .service
            .service()
            .identity()
            .session_anchor(&cap)
            .unwrap();
        let prepared = self
            .service
            .service()
            .core
            .prepare_subject_action(
                &anchor,
                "subject-leave",
                ratahq_identity::StepUpAction::Leave,
                &key("leave-repeated"),
                None,
            )
            .unwrap();
        self.service
            .commit(|owner| owner.subject_leave_operation(prepared, &anchor, BTreeMap::new(), NOW))
            .await
            .unwrap();
        self.service.list_departure(&id).await.unwrap();
        self.leave_id(&id)
    }

    async fn close(&mut self, sub: &str) {
        let cap = stepped_up(
            self.service.service().identity(),
            sub,
            ratahq_identity::StepUpAction::Leave,
        )
        .unwrap();
        let id = cap.membership().unwrap().clone();
        self.service
            .commit(|owner| owner.subject_close_departure(&cap))
            .await
            .unwrap();
        self.service.list_departure(&id).await.unwrap();
    }

    fn state(&self, id: &ratahq_identity::MembershipId) -> ratahq_identity::MembershipState {
        self.service
            .service()
            .identity()
            .membership(id)
            .unwrap()
            .state
    }

    fn cancelled(&self) -> Vec<String> {
        self.service
            .service()
            .identity()
            .merge_record(&self.merge.case)
            .unwrap()
            .cancelled_leaves
            .keys()
            .cloned()
            .collect()
    }

    /// How many cancellations the application was told of.
    async fn told(&self) -> usize {
        self.told_of().await.len()
    }
}

impl Drop for Repeated {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// A split leaves the separated person without control. They recover it, and their membership
/// is opened again.
fn regain_control(owner: &mut RataHqService, who: &str) -> Result<(), ServiceError> {
    let subject = SubjectId::new(who).unwrap();
    let membership = owner
        .identity()
        .pair_reserving_membership(&subject, &consumer_application())
        .unwrap()
        .membership_id
        .clone();
    let completes = owner.operator_for_test(IdentityActorRole::IdentityAdjudicator)?;
    let records = owner.bootstrap.grant(
        IdentityActorRole::IdentityAdjudicator,
        ratahq_identity::domain::ActorRef::new("reviewer")?,
    )?;
    owner
        .touch_identity()
        .record_compromise(&records, &subject, "control-review")?;
    let rights = owner.identity().test_subject_capability(
        &subject,
        None,
        ratahq_identity::SubjectSessionClass::RightsRecovery,
    )?;
    let identity = owner.touch_identity();
    identity.begin_recovery(&rights, &subject, NOW)?;
    identity.complete_recovery(
        &completes,
        &subject,
        NOW + ratahq_identity::recovery::RECOVERY_QUARANTINE_SECONDS,
    )?;
    owner.transition_identity_membership(
        MANAGEMENT_CLIENT,
        membership.as_str(),
        ratahq_identity::MembershipTransition::Reactivate,
        "approved",
    )?;
    Ok(())
}

/// The membership `who` holds in the consumer application, and its state.
fn held(
    service: &PersistedService<InMemoryStore>,
    who: &str,
) -> Option<(
    ratahq_identity::MembershipId,
    ratahq_identity::MembershipState,
)> {
    service
        .service()
        .identity()
        .pair_reserving_membership(&SubjectId::new(who).unwrap(), &consumer_application())
        .map(|row| (row.membership_id.clone(), row.state))
}

/// Bob gets a membership of his own back and leaves it. No restore and no repeated split may
/// lose that, whether he also finished leaving or was correctly merged with carol before.
#[tokio::test]
async fn a_repeated_split_keeps_the_separated_persons_own_leave() {
    keeps_the_separated_persons_leave(false, false, None).await;
}

#[tokio::test]
async fn a_repeated_split_keeps_the_separated_persons_finished_leave() {
    keeps_the_separated_persons_leave(true, false, None).await;
}

#[tokio::test]
async fn a_repeated_split_keeps_their_leave_beside_a_cancelled_one() {
    keeps_the_separated_persons_leave(false, true, None).await;
}

#[tokio::test]
async fn a_repeated_split_keeps_their_leave_after_a_correct_merge() {
    keeps_the_separated_persons_leave(false, false, Some("carol")).await;
}

/// The list then names both people for the one leave.
#[tokio::test]
async fn a_repeated_split_keeps_a_leave_that_names_both_people() {
    keeps_the_separated_persons_leave(false, false, Some("alice")).await;
}

async fn keeps_the_separated_persons_leave(
    finished: bool,
    mistaken_first: bool,
    later_merge: Option<&str>,
) {
    use ratahq_identity::MembershipState;
    let label = format!("{finished} {mistaken_first} {later_merge:?}");
    let mut run = Repeated::new(false).await;
    let undone = if mistaken_first {
        vec![run.leave_quietly("sub-bob").await]
    } else {
        Vec::new()
    };
    run.split().await;
    assert_eq!(run.cancelled(), undone, "{label}");
    let own = held(&run.service, "bob").unwrap().0;
    let binding = run
        .service
        .commit(|owner| {
            regain_control(owner, "bob")?;
            invite_as(owner, "bob", BOB)
        })
        .await
        .unwrap();
    let after = run.store.detached_copy_for_test();
    if let Some(continuing) = later_merge {
        if continuing == "carol" {
            run.service
                .commit(|owner| sign_up(owner, "carol", "sub-carol"))
                .await
                .unwrap();
        }
        merge_later(
            &mut run.service,
            &run.first,
            &run.second,
            continuing,
            "bob",
            vec![binding.to_string()],
        )
        .await;
    }
    run.leave(BOB).await;
    if finished {
        run.close(BOB).await;
    }
    let left = if finished {
        MembershipState::Terminated
    } else {
        MembershipState::Leaving
    };

    let (before, between) = (run.before.clone(), run.between.clone());
    for _ in 0..2 {
        run.restore(&between).await;
        assert_eq!(run.state(&run.joined), left, "{label}");
        let told = run.told().await;
        run.split().await;
        assert_eq!(run.cancelled(), undone, "{label}");
        assert_eq!(run.told().await, told, "{label}");
        for _ in 0..2 {
            assert_eq!(
                run.state(&run.joined),
                if finished {
                    left
                } else {
                    MembershipState::Superseded
                },
                "{label}"
            );
            assert_eq!(held(&run.service, "bob"), None, "{label}");
            assert_eq!(held(&run.service, "alice"), None, "{label}");
            run.restart().await;
        }
        // Bob stays gone in every other copy.
        let origin = run
            .merge
            .memberships
            .iter()
            .find(|row| row.origin_subject.as_str() == "bob")
            .unwrap()
            .origin_membership
            .clone();
        for (backup, id) in [(&before, &origin), (&after, &own)] {
            run.restore(backup).await;
            assert_eq!(run.state(id), left, "{label}");
        }
    }
}

/// Alice's own leave stands although the copy lacks the sign-in she left with: made before the
/// first split, which kept it, or after it.
#[tokio::test]
async fn a_repeated_split_keeps_the_continuing_persons_later_leave() {
    keeps_the_continuing_persons_leave(true).await;
}

#[tokio::test]
async fn a_repeated_split_keeps_a_leave_the_first_split_kept() {
    keeps_the_continuing_persons_leave(false).await;
}

async fn keeps_the_continuing_persons_leave(split_first: bool) {
    use ratahq_identity::MembershipState;
    for reversed in [false, true] {
        let label = format!("{split_first} {reversed}");
        let mut run = Repeated::new(true).await;
        if split_first {
            run.split().await;
        }
        link_through(&mut run.service, "sub-alice", "sub-alice-later").await;
        let leave = run.leave("sub-alice-later").await;
        if !split_first {
            run.split().await;
        }
        assert_eq!(run.state(&run.joined), MembershipState::Leaving, "{label}");
        if reversed {
            reverse_list(&run).await;
        }
        let between = run.between.clone();
        for _ in 0..2 {
            run.restore(&between).await;
            let told = run.told().await;
            run.split().await;
            for _ in 0..2 {
                assert!(!run.cancelled().contains(&leave), "{label}");
                assert_eq!(run.told().await, told, "{label}");
                assert_eq!(run.state(&run.joined), MembershipState::Leaving, "{label}");
                assert!(signed_in(run.service.service().identity(), "sub-bob").is_err());
                run.restart().await;
            }
        }
        run.close("sub-alice").await;
        run.restore(&between).await;
        assert_eq!(
            run.state(&run.joined),
            MembershipState::Terminated,
            "{label}"
        );
    }
}

/// Write the entries of the list in the opposite order.
async fn reverse_list(run: &Repeated) {
    let open = |path: &std::path::Path| {
        crate::removals::RemovalsList::open(
            path,
            &config().operator,
            run.service.service().core.custody(),
        )
        .unwrap()
    };
    let reverse = run.path.with_extension("reverse");
    run.service.create_removals(&reverse).unwrap();
    let target = std::sync::Arc::new(open(&reverse).0);
    for entry in open(&run.path).1.into_iter().rev() {
        target.append(entry).await.unwrap();
    }
    std::fs::rename(reverse, &run.path).unwrap();
}

/// A membership the merge did not touch: alice was later merged into carol, and an invitation
/// let somebody in there. Carol's own leave after the split stands.
#[tokio::test]
async fn a_repeated_split_keeps_a_leave_of_a_later_merged_person() {
    use ratahq_identity::MembershipState;
    let mut run = Repeated::new(true).await;
    run.service
        .commit(|owner| sign_up(owner, "carol", "sub-carol"))
        .await
        .unwrap();
    merge_later(
        &mut run.service,
        &run.first,
        &run.second,
        "carol",
        "alice",
        Vec::new(),
    )
    .await;
    let carol = held(&run.service, "carol").unwrap().0;
    run.service
        .commit(|owner| invite_as(owner, "carol", INVITED))
        .await
        .unwrap();
    let chained = run.store.detached_copy_for_test();
    run.split().await;
    link_through(&mut run.service, "sub-carol", "sub-carol-later").await;
    run.leave("sub-carol-later").await;
    run.restore(&chained).await;
    run.split().await;
    for _ in 0..2 {
        assert_eq!(run.cancelled(), Vec::<String>::new());
        assert_eq!(run.state(&carol), MembershipState::Leaving);
        run.restart().await;
    }
}

/// The wrong person comes in again after a restore ended his access, and leaves. The repeated
/// split cancels it and gives bob his membership, restarted before that or not, and the
/// proposal says so beforehand.
#[tokio::test]
async fn a_repeated_split_gives_a_membership_back_despite_a_leave_it_cancels() {
    gives_back_despite_a_cancelled_leave(false, false).await;
}

#[tokio::test]
async fn a_repeated_split_gives_a_membership_back_after_a_restart() {
    gives_back_despite_a_cancelled_leave(true, false).await;
}

#[tokio::test]
async fn a_repeated_split_gives_a_membership_back_after_a_restore() {
    gives_back_despite_a_cancelled_leave(false, true).await;
}

async fn gives_back_despite_a_cancelled_leave(restarted: bool, lost: bool) {
    use ratahq_identity::MembershipState;
    let mut run = Repeated::new(false).await;
    run.split().await;
    let between = run.between.clone();
    run.restore(&between).await;
    let older = run.store.detached_copy_for_test();
    run.service.commit(invite).await.unwrap();
    let leave = run.leave_quietly(INVITED).await;
    assert_eq!(run.state(&run.joined), MembershipState::Leaving);
    if restarted {
        run.restart().await;
    }
    if lost {
        run.restore(&older).await;
    }
    run.split().await;
    for _ in 0..2 {
        assert_eq!(run.cancelled(), std::slice::from_ref(&leave));
        assert_eq!(run.state(&run.joined), MembershipState::Superseded);
        assert_eq!(
            held(&run.service, "bob").unwrap().1,
            MembershipState::Provisional
        );
        run.restart().await;
    }
    // The cancelled leave is not evidence after another restore either.
    run.restore(&older).await;
    assert_ne!(run.state(&run.joined), MembershipState::Leaving);
    run.split().await;
    assert!(held(&run.service, "bob").is_some());
}

/// Carol was correctly merged into alice, so alice's successor has a sign-in of hers. A leave
/// begun with it after the listed ending is known to be alice's: it is no reason to refuse bob
/// his membership, restarted before that or not.
#[tokio::test]
async fn a_repeated_split_knows_a_leave_begun_with_the_continuing_persons_sign_in() {
    knows_the_continuing_persons_leave(false).await;
}

#[tokio::test]
async fn a_repeated_split_knows_who_finished_a_leave() {
    knows_the_continuing_persons_leave(true).await;
}

async fn knows_the_continuing_persons_leave(finished: bool) {
    use ratahq_identity::MembershipState;
    let (open, retired) = if finished {
        (MembershipState::Terminated, MembershipState::Terminated)
    } else {
        (MembershipState::Leaving, MembershipState::Superseded)
    };
    for restarted in [false, true] {
        let mut run = Repeated::new(false).await;
        let carols = run
            .service
            .commit(|owner| sign_up(owner, "carol", "sub-carol"))
            .await
            .unwrap();
        merge_later(
            &mut run.service,
            &run.first,
            &run.second,
            "alice",
            "carol",
            vec![carols.to_string()],
        )
        .await;
        let joined = run.store.detached_copy_for_test();
        run.split().await;
        run.restore(&joined).await;
        run.leave("sub-carol").await;
        if finished {
            run.close("sub-carol").await;
        }
        if restarted {
            run.restart().await;
        }
        run.split().await;
        for backup in [None, Some(&joined)] {
            if let Some(backup) = backup {
                run.restore(backup).await;
                assert_eq!(run.state(&run.joined), open);
                run.split().await;
            }
            assert_eq!(run.cancelled(), Vec::<String>::new());
            assert_eq!(run.state(&run.joined), retired);
            assert_eq!(held(&run.service, "alice"), None);
            assert_eq!(
                held(&run.service, "bob").unwrap().1,
                MembershipState::Provisional
            );
        }
    }
}

/// An ambiguous assignment gives bob nothing back once the split cancels the only leave, and
/// both adjudicators are told so before and after the approval.
#[tokio::test]
async fn a_split_proposal_does_not_count_a_leave_it_will_cancel() {
    use ratahq_identity::MembershipState;
    for restarted in [false, true] {
        let mut run = Repeated::new(false).await;
        run.split().await;
        let between = run.between.clone();
        run.restore(&between).await;
        run.service.commit(invite).await.unwrap();
        let leave = run.leave_quietly(INVITED).await;
        if restarted {
            run.restart().await;
        }
        let assignments = run
            .merge
            .memberships
            .iter()
            .map(|row| {
                let subject = row.origin_subject.clone();
                let assignment = if subject.as_str() == "bob" {
                    SplitAssignment::Ambiguous
                } else {
                    SplitAssignment::RemainsWith { subject }
                };
                (row.origin_membership.to_string(), assignment)
            })
            .collect();
        let filed = run
            .service
            .propose_identity_split(
                &run.second,
                ProposeSplitCommand {
                    idempotency_key: key("split-ambiguous"),
                    created_at_unix_seconds: NOW,
                    case: "case-7s1".to_owned(),
                    merge_case: "case-7m1".to_owned(),
                    assignments,
                    reason_class: "erroneous-merge".to_owned(),
                    operator_principal: String::new(),
                },
                NOW,
            )
            .await
            .unwrap()
            .result
            .0
            .proposal;
        let approved = run
            .service
            .approve_identity_proposal(
                &run.first,
                decide(
                    "approve-ambiguous",
                    "split",
                    &filed.proposal_id,
                    ProposalDecision::Approve,
                ),
                NOW,
            )
            .await
            .unwrap()
            .result
            .0
            .proposal;
        let bob = Some(SubjectId::new("bob").unwrap());
        assert_eq!((&filed.not_restored, &approved.not_restored), (&bob, &bob));
        assert_eq!(run.cancelled(), [leave]);
        assert_eq!(run.state(&run.joined), MembershipState::Suspended);
    }
}

impl Repeated {
    /// Merge `duplicate` into `continuing` with the sign-ins `subs`.
    async fn chain(
        &mut self,
        case: &str,
        continuing: &str,
        duplicate: &str,
        subs: &[&str],
    ) -> ratahq_identity::MergeRecord {
        let rebind = subs
            .iter()
            .map(|sub| {
                let session = signed_in(self.service.service().identity(), sub).unwrap();
                session.binding().unwrap().to_string()
            })
            .collect();
        self.service
            .open_identity_resolution_case(
                &self.first,
                OpenResolutionCaseCommand {
                    idempotency_key: key(&format!("open-{case}")),
                    created_at_unix_seconds: NOW,
                    subject: duplicate.to_owned(),
                    case: case.to_owned(),
                    decision: DuplicateRiskDecision::SuspectedDuplicate,
                    reason_class: "duplicate-signal".to_owned(),
                    operator_principal: String::new(),
                },
                NOW,
            )
            .await
            .unwrap();
        let mut command = propose_merge(&format!("merge-{case}"));
        command.case = case.to_owned();
        command.continuing = continuing.to_owned();
        command.duplicate = duplicate.to_owned();
        command.rebind = rebind;
        let id = self
            .service
            .propose_identity_merge(&self.first, command, NOW)
            .await
            .unwrap()
            .result
            .0
            .proposal
            .proposal_id;
        let approval = decide(
            &format!("approve-{case}"),
            "merge",
            &id,
            ProposalDecision::Approve,
        );
        self.service
            .approve_identity_proposal(&self.second, approval, NOW)
            .await
            .unwrap()
            .result
            .0
            .merge_record
            .unwrap()
    }

    /// Undo `merge`: each relation goes back to its recorded origin.
    async fn undo(&mut self, merge: &ratahq_identity::MergeRecord) {
        let label = format!("undo-{}", merge.case);
        let assignments = merge
            .memberships
            .iter()
            .map(|row| {
                let subject = row.origin_subject.clone();
                let assignment = if subject == merge.continuing {
                    SplitAssignment::RemainsWith { subject }
                } else {
                    SplitAssignment::AssignTo { subject }
                };
                (row.origin_membership.to_string(), assignment)
            })
            .collect();
        let id = self
            .service
            .propose_identity_split(
                &self.second,
                ProposeSplitCommand {
                    idempotency_key: key(&label),
                    created_at_unix_seconds: NOW,
                    case: format!("{}-undone", merge.case),
                    merge_case: merge.case.to_string(),
                    assignments,
                    reason_class: "erroneous-merge".to_owned(),
                    operator_principal: String::new(),
                },
                NOW,
            )
            .await
            .unwrap()
            .result
            .0
            .proposal
            .proposal_id;
        self.service
            .approve_identity_proposal(
                &self.first,
                decide(
                    &format!("approve-{label}"),
                    "split",
                    &id,
                    ProposalDecision::Approve,
                ),
                NOW,
            )
            .await
            .unwrap();
    }

    /// The memberships that carry `leave`.
    fn carriers(&self, leave: &str) -> Vec<ratahq_identity::MembershipId> {
        let identity = self.service.service().identity();
        identity
            .departures()
            .filter(|(row, _)| row.departure_id() == Some(leave))
            .map(|(row, _)| row.membership_id.clone())
            .collect()
    }

    async fn told_of(&self) -> Vec<String> {
        use ratahq_store::ServiceStateStore;
        let query = ratahq_store::BusinessHistoryQuery {
            scope: ratahq_store::HistoryScope::Tenant {
                tenant_id: "tenant-management".to_owned(),
            },
            cursor_position: None,
            upper_revision: None,
            limit: 10,
            kind: Some(ratahq_store::BusinessEventKind::SubjectLeaveCancelled),
            state: None,
            from_unix_seconds: None,
            to_unix_seconds: None,
            identifier: None,
            retention_before_unix_seconds: 0,
        };
        let page = self
            .store
            .business_history(&config().operator, &query)
            .await
            .unwrap();
        page.events
            .iter()
            .map(|event| event.target.resource_id.clone())
            .collect()
    }
}

/// Bob leaves the membership of carol, into whom alice was correctly merged. A copy from before
/// that merge holds the leave on hers and on alice's. Undoing bob's merge there cancels it on
/// both, and tells the application of the one it knew was left.
#[tokio::test]
async fn a_split_cancels_a_leave_on_every_membership_that_carries_it() {
    use ratahq_identity::MembershipState;
    for finished in [false, true] {
        let mut run = Repeated::new(true).await;
        run.service
            .commit(|owner| sign_up(owner, "carol", "sub-carol"))
            .await
            .unwrap();
        let backup = run.store.detached_copy_for_test();
        let carols = held(&run.service, "carol").unwrap().0;
        run.chain("case-8m2", "carol", "alice", &["sub-alice", "sub-bob"])
            .await;
        let leave = run.leave("sub-bob").await;
        if finished {
            run.close("sub-bob").await;
        }
        run.restore(&backup).await;
        assert_eq!(run.carriers(&leave).len(), 2);
        run.split().await;
        let handle = run
            .service
            .service()
            .identity()
            .membership(&carols)
            .unwrap()
            .handle
            .as_str()
            .to_owned();
        for _ in 0..3 {
            if finished {
                assert_eq!(run.cancelled(), Vec::<String>::new());
                assert_eq!(run.state(&carols), MembershipState::Terminated);
                assert_eq!(run.state(&run.joined), MembershipState::Terminated);
                assert_eq!(run.told_of().await, Vec::<String>::new());
            } else {
                assert_eq!(run.cancelled(), std::slice::from_ref(&leave));
                assert_eq!(run.carriers(&leave), []);
                assert_eq!(run.told_of().await, std::slice::from_ref(&handle));
                let identity = run.service.service().identity();
                for (id, sub) in [(&carols, "sub-carol"), (&run.joined, "sub-alice")] {
                    assert_eq!(run.state(id), MembershipState::Active);
                    let session = signed_in(identity, sub).unwrap();
                    assert_eq!(session.membership(), Some(id));
                }
                assert!(signed_in(identity, "sub-bob").is_err());
            }
            run.restart().await;
        }
    }
}

/// Alice links a sign-in on a restored copy that still waits for the repeated split, and leaves
/// with it. The copy is restored once more, and lacks the sign-in.
#[tokio::test]
async fn a_repeated_split_keeps_a_leave_made_while_it_was_pending() {
    use ratahq_identity::MembershipState;
    let mut run = Repeated::new(true).await;
    run.split().await;
    let between = run.between.clone();
    run.restore(&between).await;
    link_through(&mut run.service, "sub-alice", "sub-alice-later").await;
    let own = run.leave("sub-alice-later").await;
    run.restore(&between).await;
    run.split().await;
    for _ in 0..2 {
        assert_eq!(run.cancelled(), Vec::<String>::new());
        assert_eq!(run.carriers(&own), std::slice::from_ref(&run.joined));
        assert_eq!(run.state(&run.joined), MembershipState::Leaving);
        run.restart().await;
    }
    // The wrong person's leave in the same place is still cancelled.
    let mut run = Repeated::new(true).await;
    run.split().await;
    let between = run.between.clone();
    run.restore(&between).await;
    run.service.commit(invite).await.unwrap();
    let mistaken = run.leave_quietly(INVITED).await;
    run.restore(&between).await;
    run.split().await;
    assert_eq!(run.cancelled(), [mistaken]);
    assert_eq!(run.state(&run.joined), MembershipState::Active);
}

/// Bob into alice, alice into carol, carol into dave, undone in either order with a restore
/// between the steps. A leave stands until a merge is undone that brought its sign-in there,
/// and is then cancelled on every membership of every copy.
async fn undo_a_chain(starter: &str, forwards: bool, ends: &[usize]) {
    let mut run = Repeated::new(true).await;
    run.service
        .commit(|owner| {
            sign_up(owner, "carol", "sub-carol")?;
            sign_up(owner, "dave", "sub-dave")
        })
        .await
        .unwrap();
    let single = run.store.detached_copy_for_test();
    let second = run
        .chain("case-8m2", "carol", "alice", &["sub-alice", "sub-bob"])
        .await;
    let double = run.store.detached_copy_for_test();
    let third = run
        .chain(
            "case-9m3",
            "dave",
            "carol",
            &["sub-carol", "sub-alice", "sub-bob"],
        )
        .await;
    let full = run.store.detached_copy_for_test();
    let left = held(&run.service, "dave").unwrap().0;
    let leave = run.leave_quietly(starter).await;
    // A backup of a copy the leave was already replayed on.
    run.restore(&single).await;
    let replayed = run.store.detached_copy_for_test();
    assert_eq!(run.carriers(&leave).len(), 3);

    let merges = [run.merge.clone(), second, third];
    let mut order = [0, 1, 2];
    if !forwards {
        order.reverse();
    }
    let mut cancelled = false;
    for (step, merge) in order.into_iter().enumerate() {
        let label = format!("{starter} {forwards} {step}");
        run.restore(&full).await;
        // Repeat the earlier ones first on every other step.
        if step == 2 {
            for earlier in &order[..step] {
                run.undo(&merges[*earlier]).await;
            }
        }
        assert_eq!(run.carriers(&leave).is_empty(), cancelled, "{label}");
        run.undo(&merges[merge]).await;
        cancelled |= ends.contains(&merge);
        for _ in 0..2 {
            assert_eq!(run.carriers(&leave).is_empty(), cancelled, "{label}");
            if !cancelled {
                assert!(run.carriers(&leave).contains(&left), "{label}");
            }
            run.restart().await;
        }
        for (name, backup) in [
            ("full", &full),
            ("double", &double),
            ("single", &single),
            ("replayed", &replayed),
        ] {
            run.restore(backup).await;
            let carriers = run.carriers(&leave);
            assert_eq!(carriers.is_empty(), cancelled, "{label} {name}");
            assert!(cancelled || carriers.contains(&left), "{label} {name}");
        }
    }
}

#[tokio::test]
async fn a_chain_undone_cancels_the_first_persons_leave_everywhere() {
    for forwards in [true, false] {
        undo_a_chain("sub-bob", forwards, &[0, 1, 2]).await;
    }
}

#[tokio::test]
async fn a_chain_undone_cancels_the_second_persons_leave_where_they_were_merged() {
    for forwards in [true, false] {
        undo_a_chain("sub-alice", forwards, &[1, 2]).await;
    }
}

#[tokio::test]
async fn a_chain_undone_cancels_the_third_persons_leave_with_the_last_merge() {
    for forwards in [true, false] {
        undo_a_chain("sub-carol", forwards, &[2]).await;
    }
}

#[tokio::test]
async fn a_chain_undone_keeps_the_last_persons_own_leave() {
    for forwards in [true, false] {
        undo_a_chain("sub-dave", forwards, &[]).await;
    }
}

/// Declares the account of `who` in the first declared application, which gets its own sign-in,
/// and lets `sub` in to it by an invitation. Returns the account and the sign-in.
fn declare_there(
    owner: &mut RataHqService,
    who: &SubjectId,
    sub: &str,
) -> Result<(MembershipId, BindingId), ServiceError> {
    open_route_there(owner)?;
    enrol_there(owner, who, sub)
}

/// The first declared application gets its own sign-in.
fn open_route_there(owner: &mut RataHqService) -> Result<(), ServiceError> {
    let tenant = ratahq_identity::domain::TenantId::new("tenant-management").unwrap();
    let administrator = owner
        .bootstrap
        .grant(IdentityActorRole::TenantAdministrator, test_actor())?;
    let mut route = login_route(INVITED_ROUTE);
    route.application = ratahq_identity::domain::ApplicationId::new(DECLARED[0]).unwrap();
    owner
        .touch_identity()
        .register_provider_route(&administrator, &tenant, route)?;
    Ok(())
}

/// As [`declare_there`], where the application has its own sign-in already.
fn enrol_there(
    owner: &mut RataHqService,
    who: &SubjectId,
    sub: &str,
) -> Result<(MembershipId, BindingId), ServiceError> {
    let tenant = ratahq_identity::domain::TenantId::new("tenant-management").unwrap();
    let application = ratahq_identity::domain::ApplicationId::new(DECLARED[0]).unwrap();
    let enrolment = owner.bootstrap.grant_enrolment(
        tenant.clone(),
        application.clone(),
        test_actor(),
        ratahq_identity::EnrolmentOrigin::Workload,
    );
    let identity = owner.touch_identity();
    let account = identity
        .enrol_application_account(
            &enrolment,
            ratahq_identity::domain::ApplicationUserId::new(sub).unwrap(),
            who.clone(),
            ratahq_identity::domain::ParticipationEpochId::new(format!("epoch-{sub}")).unwrap(),
        )?
        .membership
        .unwrap();
    let login = login_at(identity, &application, INVITED_ROUTE, sub);
    let sign_in = identity.test_let_in_by_invitation(&account, login)?;
    Ok((account, sign_in))
}

fn somebody_else() -> SubjectId {
    SubjectId::new("enr-1123456789abcdef0123456789abcdef").unwrap()
}

/// `duplicate`, with the case `case`, is merged into [`somebody_else`] and the merge is split again. The split is filed
/// and approved; both answers are returned, and `between` runs right before.
async fn merge_and_split<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    (duplicate, case): (&str, &str),
    left_out: &BTreeSet<BindingId>,
    between: impl FnOnce(),
) -> [IdentityProposalView; 2] {
    let first = token(service, FIRST).await;
    let second = token(service, SECOND).await;
    let merge = ProposeMergeCommand {
        continuing: somebody_else().to_string(),
        duplicate: duplicate.to_owned(),
        case: case.to_owned(),
        ..propose_merge("merge-other")
    };
    let filed = service
        .propose_identity_merge(&first, merge, NOW)
        .await
        .unwrap()
        .result
        .0
        .proposal;
    assert_eq!(&filed.sign_ins_left_out, left_out);
    let approve = decide(
        "approve-other",
        "merge",
        &filed.proposal_id,
        ProposalDecision::Approve,
    );
    let record = service
        .approve_identity_proposal(&second, approve, NOW)
        .await
        .unwrap()
        .result
        .0
        .merge_record
        .unwrap();
    // No field of the register's own reaches the answer.
    let shown = serde_json::to_value(&record).unwrap();
    for own in ["sign_ins_given_back", "kept_closed_by_link", "left_unclear"] {
        assert!(shown.get(own).is_none());
    }
    between();
    let split = ProposeSplitCommand {
        idempotency_key: key("split-other"),
        created_at_unix_seconds: NOW,
        case: "case-7s1".to_owned(),
        merge_case: case.to_owned(),
        assignments: record
            .memberships
            .iter()
            .map(|merged| {
                let subject = merged.origin_subject.clone();
                let assignment = if subject == somebody_else() {
                    SplitAssignment::RemainsWith { subject }
                } else {
                    SplitAssignment::AssignTo { subject }
                };
                (merged.origin_membership.to_string(), assignment)
            })
            .collect(),
        reason_class: "erroneous-merge".to_owned(),
        operator_principal: String::new(),
    };
    let filed = service
        .propose_identity_split(&second, split, NOW)
        .await
        .unwrap()
        .result
        .0
        .proposal;
    let approve = decide(
        "approve-split-other",
        "split",
        &filed.proposal_id,
        ProposalDecision::Approve,
    );
    let approved = service
        .approve_identity_proposal(&first, approve, NOW)
        .await
        .unwrap()
        .result
        .0
        .proposal;
    [filed, approved]
}

fn sign_in_state<S: ratahq_store::Store>(
    service: &PersistedService<S>,
    sign_in: &BindingId,
) -> ratahq_identity::BindingState {
    service.service().identity().binding(sign_in).unwrap().state
}

/// Alice linked an account and is merged by mistake into somebody who signs in there themselves.
#[tokio::test]
async fn a_split_proposal_names_what_a_link_ended_and_what_comes_back() {
    let mut service = two_adjudicators(InMemoryStore::new()).await;
    let first = token(&mut service, FIRST).await;
    signed_up_ready(&mut service, &first).await;
    let (linked, theirs) = service
        .commit(|owner| {
            let (_, theirs) = declare_there(owner, &somebody_else(), INVITED)?;
            Ok((claim(owner, "sub-alice", DECLARED[0], NOW)?, theirs))
        })
        .await
        .unwrap();
    open_case_for(&mut service, &first, "alice", "case-7m2").await;
    let theirs_only = BTreeSet::from([theirs.clone()]);
    for view in merge_and_split(&mut service, ("alice", "case-7m2"), &theirs_only, || ()).await {
        assert_eq!(view.sign_ins_given_back, theirs_only);
        assert_eq!(view.kept_closed_by_link, BTreeSet::from([linked.clone()]));
    }
    assert_eq!(
        sign_in_state(&service, &theirs),
        ratahq_identity::BindingState::Active
    );
}

/// The backup is from between a mistaken merge and its split, and the account that the split gave
/// back was linked afterwards. In the other order the link would close the sign-in of the person
/// whom the merge joined by mistake.
#[tokio::test]
async fn a_start_repeats_a_split_before_the_link_that_came_after_it() {
    let directory = std::env::temp_dir().join(format!(
        "ratahq-split-then-link-{}-{}",
        std::process::id(),
        ENTROPY.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&directory).unwrap();
    let list = directory.join("removals.jsonl");
    let store = InMemoryStore::new();
    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    signed_up_ready(&mut service, &first).await;
    let application = ratahq_identity::domain::ApplicationId::new(DECLARED[0]).unwrap();
    let declared = SubjectId::new(format!("enr-{:032x}", 0)).unwrap();
    let theirs = service
        .commit(|owner| Ok(declare_there(owner, &somebody_else(), INVITED)?.1))
        .await
        .unwrap();
    open_case_for(&mut service, &first, declared.as_str(), "case-7m2").await;
    service.create_removals(&list).unwrap();
    service.settle_removals(&list).await.unwrap();
    let mut older = None;
    merge_and_split(
        &mut service,
        (declared.as_str(), "case-7m2"),
        &BTreeSet::new(),
        || {
            older = Some(store.detached_copy_for_test());
        },
    )
    .await;
    let given_back = service
        .service()
        .identity()
        .pair_reserving_membership(&declared, &application)
        .unwrap()
        .membership_id
        .clone();
    // The split left the declared person without control, so a review settles it first.
    service
        .commit(|owner| {
            let adjudicator = owner.operator_for_test(IdentityActorRole::IdentityAdjudicator)?;
            let recorder = owner.bootstrap.grant(
                IdentityActorRole::IdentityAdjudicator,
                ratahq_identity::domain::ActorRef::new("reviewer")?,
            )?;
            owner
                .touch_identity()
                .record_compromise(&recorder, &declared, "control-review")?;
            let rights = owner.identity().test_subject_capability(
                &declared,
                None,
                ratahq_identity::SubjectSessionClass::RightsRecovery,
            )?;
            let later = NOW + ratahq_identity::recovery::RECOVERY_QUARANTINE_SECONDS;
            let identity = owner.touch_identity();
            identity.begin_recovery(&rights, &declared, NOW)?;
            identity.complete_recovery(&adjudicator, &declared, later)?;
            owner.transition_identity_membership(
                MANAGEMENT_CLIENT,
                given_back.as_str(),
                ratahq_identity::MembershipTransition::Reactivate,
                "approved",
            )?;
            Ok(())
        })
        .await
        .unwrap();
    service
        .commit(|owner| {
            let cap = signed_in(owner.identity(), "sub-alice")?;
            let cap = owner.touch_identity().test_confirmed_to_link(cap, NOW)?;
            Ok(owner.subject_claim_membership(&cap, &given_back, "ceremony-001", NOW)?)
        })
        .await
        .unwrap();
    service.list_link(&given_back).await.unwrap();

    let older = older.unwrap();
    let mut restored = PersistedService::start(config(), older.clone())
        .await
        .unwrap();
    let settled = restored.settle_removals(&list).await.unwrap();
    assert_eq!((settled.splits_pending, settled.links_applied), (1, 1));
    // The next start accepts what this one left, and finds nothing more to do.
    let mut again = PersistedService::start(config(), older).await.unwrap();
    let settled = again.settle_removals(&list).await.unwrap();
    assert_eq!(
        (
            settled.splits_pending,
            settled.links_applied,
            settled.appended
        ),
        (1, 0, 0)
    );
    let identity = again.service().identity();
    assert!(identity.product_sign_in_ended(&declared, &application));
    assert!(!identity.product_sign_in_ended(&somebody_else(), &application));
    assert_eq!(
        sign_in_state(&again, &theirs),
        ratahq_identity::BindingState::Active
    );
    std::fs::remove_dir_all(&directory).unwrap();
}

/// A service with alice signed up, a removals list and a directory for that.
async fn with_alice_and_a_list(
    name: &str,
) -> (
    InMemoryStore,
    PersistedService<InMemoryStore>,
    std::path::PathBuf,
) {
    let directory = std::env::temp_dir().join(format!(
        "ratahq-{name}-{}-{}",
        std::process::id(),
        ENTROPY.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&directory).unwrap();
    let store = InMemoryStore::new();
    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    signed_up_ready(&mut service, &first).await;
    let list = directory.join("removals.jsonl");
    service.create_removals(&list).unwrap();
    service.settle_removals(&list).await.unwrap();
    (store, service, list)
}

async fn links(service: &mut PersistedService<InMemoryStore>, there: &str) -> MembershipId {
    let account = service
        .commit(|owner| claim(owner, "sub-alice", there, NOW))
        .await
        .unwrap();
    service.list_link(&account).await.unwrap();
    account
}

async fn unlinks(service: &mut PersistedService<InMemoryStore>, account: &MembershipId) {
    service
        .commit(|owner| {
            let cap = signed_in(owner.identity(), "sub-alice")?;
            let cap = owner.touch_identity().test_confirmed_to_link(cap, NOW)?;
            owner.touch_identity().unlink_account(&cap, account, NOW)?;
            owner.end_unlinked_permissions(account, cap.subject())
        })
        .await
        .unwrap();
    service.list_link(account).await.unwrap();
}

async fn starts(
    copy: &InMemoryStore,
    list: &std::path::Path,
) -> (
    PersistedService<InMemoryStore>,
    crate::removals::RemovalsSettled,
) {
    let mut service = PersistedService::start(config(), copy.clone())
        .await
        .unwrap();
    let settled = service.settle_removals(list).await.unwrap();
    (service, settled)
}

/// Alice linked an account and was merged by mistake. The split gave her another one in its place,
/// which she unlinks. The backup is from just before that.
#[tokio::test]
async fn a_start_repeats_the_unlink_of_an_account_that_a_split_gave_back() {
    let (store, mut service, list) = with_alice_and_a_list("split-then-unlink").await;
    let first = token(&mut service, FIRST).await;
    let account = links(&mut service, DECLARED[0]).await;
    open_case_for(&mut service, &first, "alice", "case-7m2").await;
    let merge = ("alice", "case-7m2");
    let theirs = service
        .commit(|owner| Ok(declare_there(owner, &somebody_else(), INVITED)?.1))
        .await
        .unwrap();
    merge_and_split(&mut service, merge, &BTreeSet::from([theirs]), || ()).await;
    let alice = SubjectId::new("alice").unwrap();
    let application = ratahq_identity::domain::ApplicationId::new(DECLARED[0]).unwrap();
    let given_back = service
        .commit(|owner| {
            regain_control(owner, "alice")?;
            let provisioner = owner
                .bootstrap
                .grant(IdentityActorRole::IdentityProvisioner, test_actor())?;
            let again = login(owner.identity(), "sub-alice");
            owner
                .touch_identity()
                .test_signs_in_again(&provisioner, &alice, again)?;
            let held = owner
                .identity()
                .pair_reserving_membership(&alice, &application);
            let given_back = held.unwrap().membership_id.clone();
            owner.transition_identity_membership(
                MANAGEMENT_CLIENT,
                given_back.as_str(),
                ratahq_identity::MembershipTransition::Reactivate,
                "approved",
            )?;
            Ok(given_back)
        })
        .await
        .unwrap();
    assert_ne!(given_back, account);
    let older = store.detached_copy_for_test();
    unlinks(&mut service, &given_back).await;
    let (restored, settled) = starts(&older, &list).await;
    assert_eq!((settled.unlinks_applied, settled.unlinks_waiting), (1, 0));
    let row = restored
        .service()
        .identity()
        .membership(&given_back)
        .unwrap();
    assert_eq!(row.subject.as_str(), format!("enr-{:032x}", 0));
    std::fs::remove_dir_all(list.parent().unwrap()).unwrap();
}

/// A permission on `account` for `recipient`.
async fn permits(
    service: &mut PersistedService<InMemoryStore>,
    account: &MembershipId,
    grant_id: &str,
    recipient: &str,
) {
    let revision = permitted(service, account).len() as u64;
    service
        .commit(|owner| {
            let row = owner.identity().membership(account).unwrap().clone();
            let grant = crate::owner_grants::StoredOwnerPresentationGrant {
                grant_id: grant_id.to_owned(),
                tenant_id: row.tenant.to_string(),
                application_id: row.application.to_string(),
                subject: row.handle.as_str().to_owned(),
                purpose: crate::consumer::ContributionPurpose::LivingRecord,
                recipient: recipient.to_owned(),
                period_start: NOW,
                period_end: NOW + 1000,
                registered_at_unix_seconds: NOW,
                identity: crate::owner_grants::StoredGrantIdentityBinding {
                    membership_epoch: row.membership_epoch,
                    binding_epoch: row.binding_epoch,
                },
            };
            owner
                .owner_grants_mut()
                .insert_owner_presentation_grant(grant, revision)?;
            Ok(())
        })
        .await
        .unwrap();
}

/// Whom the permissions on `account` are for.
fn permitted(service: &PersistedService<InMemoryStore>, account: &MembershipId) -> Vec<String> {
    let core = &service.service().core;
    let row = core.identity().membership(account).unwrap();
    let (tenant, application) = (row.tenant.as_str(), row.application.as_str());
    core.owner_grants()
        .membership_grants(tenant, application, row.handle.as_str())
        .map(|grant| grant.recipient.clone())
        .collect()
}

/// Alice leaves RataHQ and the account she linked. A further account of hers, which she never
/// linked, goes on, and so does what it permits others, but not what it permits the product whose
/// account she leaves.
#[tokio::test]
async fn leaving_ratahq_ends_what_a_further_account_permits_the_product_that_is_left() {
    let (_, mut service, list) = with_alice_and_a_list("leave-with-a-further-account").await;
    let one = links(&mut service, DECLARED[0]).await;
    let further = service
        .commit(|owner| {
            let provisioner = owner
                .bootstrap
                .grant(IdentityActorRole::IdentityProvisioner, test_actor())?;
            Ok(owner.touch_identity().join_application(
                &provisioner,
                &SubjectId::new("alice").unwrap(),
                &ratahq_identity::domain::ApplicationId::new(DECLARED[1]).unwrap(),
                ratahq_identity::CreationRoute::DirectSignup,
            )?)
        })
        .await
        .unwrap();
    let somebody_else = "example://room/one";
    permits(
        &mut service,
        &further,
        "grant-for-the-product-01",
        DECLARED[0],
    )
    .await;
    permits(
        &mut service,
        &further,
        "grant-for-somebody-else-1",
        somebody_else,
    )
    .await;
    service
        .commit(|owner| {
            let cap = signed_in(owner.identity(), "sub-alice")?;
            let cap = owner.touch_identity().test_confirmed_to_link(cap, NOW)?;
            let leave = ratahq_identity::register::DepartureId::fresh()?;
            let choice = (ratahq_identity::LinkedAccountChoice::Leave, leave);
            owner.leave_with_choices(&cap, BTreeMap::from([(one.clone(), choice)]), NOW)
        })
        .await
        .unwrap();
    let state = |id| service.service().identity().membership(id).unwrap().state;
    assert_eq!(state(&one), ratahq_identity::MembershipState::Leaving);
    assert!(state(&further).is_pair_reserving());
    assert_ne!(state(&further), ratahq_identity::MembershipState::Leaving);
    assert_eq!(permitted(&service, &further), [somebody_else]);
    std::fs::remove_dir_all(list.parent().unwrap()).unwrap();
}

/// Alice's second account permits the first one's product something. That ended when she unlinked
/// the first one, and linking it again gave nothing back.
#[tokio::test]
async fn a_start_ends_the_permissions_that_an_unlink_ended_before_a_new_link() {
    for again in [false, true] {
        let (store, mut service, list) = with_alice_and_a_list("permission-then-unlink").await;
        let one = links(&mut service, DECLARED[0]).await;
        let two = links(&mut service, DECLARED[1]).await;
        permits(&mut service, &two, "grant-for-the-product-01", DECLARED[0]).await;
        let count = |service: &PersistedService<InMemoryStore>| permitted(service, &two).len();
        assert_eq!(count(&service), 1);
        let older = store.detached_copy_for_test();
        unlinks(&mut service, &one).await;
        if again {
            links(&mut service, DECLARED[0]).await;
        }
        let (restored, _) = starts(&older, &list).await;
        assert_eq!(
            [count(&service), count(&restored)],
            [0, 0],
            "again: {again}"
        );
        std::fs::remove_dir_all(list.parent().unwrap()).unwrap();
    }
}

/// The person from before the link was being checked for a merge when the backup was made. Each
/// start says that the unlink waits, and the end of the check gives the account back.
#[tokio::test]
async fn an_unlink_that_a_start_cannot_repeat_yet_is_counted_and_done_later() {
    let (store, mut service, list) = with_alice_and_a_list("check-then-unlink").await;
    let first = token(&mut service, FIRST).await;
    let declared = format!("enr-{:032x}", 0);
    open_case_for(&mut service, &first, &declared, "case-9c1").await;
    let account = links(&mut service, DECLARED[0]).await;
    let older = store.detached_copy_for_test();
    let ends = || crate::consumer::CloseResolutionCaseCommand {
        idempotency_key: key("no-duplicate"),
        created_at_unix_seconds: NOW,
        subject: declared.clone(),
        case: "case-9c1".to_owned(),
        reason_class: "no-duplicate".to_owned(),
        operator_principal: String::new(),
    };
    service
        .close_identity_resolution_case(&first, ends(), NOW)
        .await
        .unwrap();
    unlinks(&mut service, &account).await;

    let holder = |service: &PersistedService<InMemoryStore>| {
        let row = service.service().identity().membership(&account).unwrap();
        row.subject.to_string()
    };
    for _ in 0..2 {
        let (restored, settled) = starts(&older, &list).await;
        assert_eq!((settled.unlinks_applied, settled.unlinks_waiting), (0, 1));
        assert_eq!(holder(&restored), "alice");
    }
    let (mut restored, _) = starts(&older, &list).await;
    let first = token(&mut restored, FIRST).await;
    restored
        .close_identity_resolution_case(&first, ends(), NOW)
        .await
        .unwrap();
    assert_eq!(holder(&restored), declared);
    let (restored, settled) = starts(&older, &list).await;
    assert_eq!((settled.unlinks_applied, settled.unlinks_waiting), (0, 0));
    assert_eq!(settled.appended, 0);
    assert_eq!(holder(&restored), declared);
    std::fs::remove_dir_all(list.parent().unwrap()).unwrap();
}

/// Two accounts of one application were merged for good, and then the one that stays was linked.
/// On a backup from in between, the earlier account ends the product for the same person as the
/// linked one, whose sign-in still works there. Neither the order of the ids nor the number of
/// links before these two may leave the start with only half of it.
#[tokio::test]
async fn a_start_ends_a_linked_account_together_with_what_was_merged_into_it() {
    for others in [0, 99] {
        for earlier_first in [true, false] {
            let directory = std::env::temp_dir().join(format!(
                "ratahq-merged-then-link-{}-{}",
                std::process::id(),
                ENTROPY.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&directory).unwrap();
            let list = directory.join("removals.jsonl");
            let store = InMemoryStore::new();
            let mut service = two_adjudicators(store.clone()).await;
            let first = token(&mut service, FIRST).await;
            signed_up_ready(&mut service, &first).await;
            service.create_removals(&list).unwrap();
            service.settle_removals(&list).await.unwrap();

            let mut links = service
                .commit(|owner| {
                    open_route_there(owner)?;
                    (0..others)
                        .map(|index| {
                            let (who, sub) = (format!("other-{index}"), format!("sub-o-{index}"));
                            sign_up(owner, &who, &sub)?;
                            let named =
                                SubjectId::new(format!("enr-{:032x}", 1000 + index)).unwrap();
                            Ok((
                                sub.clone(),
                                enrol_there(owner, &named, &format!("in-{sub}"))?.0,
                            ))
                        })
                        .collect::<Result<Vec<_>, ServiceError>>()
                })
                .await
                .unwrap();
            let people = [7, 8].map(|n| SubjectId::new(format!("enr-{n:032x}")).unwrap());
            let (stays, gone) = if earlier_first { (1, 0) } else { (0, 1) };
            let (accounts, sign_in) = service
                .commit(|owner| {
                    let made = [
                        enrol_there(owner, &people[0], "sub-first")?,
                        enrol_there(owner, &people[1], "sub-second")?,
                    ];
                    let adjudicator =
                        owner.operator_for_test(IdentityActorRole::IdentityAdjudicator)?;
                    let case = ratahq_identity::domain::ResolutionCaseId::new("case-pair").unwrap();
                    let identity = owner.touch_identity();
                    identity.open_resolution_case(
                        &adjudicator,
                        &people[gone],
                        case.clone(),
                        DuplicateRiskDecision::SuspectedDuplicate,
                        "suspected-duplicate",
                    )?;
                    identity.merge_persons_with_id(
                        &adjudicator,
                        ratahq_identity::MergeAuthorization {
                            case,
                            continuing: people[stays].clone(),
                            duplicate: people[gone].clone(),
                            rebind: BTreeSet::new(),
                        },
                        [9; 32],
                        NOW,
                    )?;
                    let sign_in = made[stays].1.clone();
                    Ok((made.map(|(account, _)| account), sign_in))
                })
                .await
                .unwrap();
            assert!(accounts[0] < accounts[1]);
            let older = store.detached_copy_for_test();
            links.push(("sub-alice".to_owned(), accounts[stays].clone()));
            service
                .commit(|owner| {
                    for (sub, account) in &links {
                        let cap = signed_in(owner.identity(), sub)?;
                        let cap = owner.touch_identity().test_confirmed_to_link(cap, NOW)?;
                        owner.subject_claim_membership(&cap, account, "ceremony-001", NOW)?;
                    }
                    Ok(())
                })
                .await
                .unwrap();
            for (_, account) in &links {
                service.list_link(account).await.unwrap();
            }

            let case = format!("{others} others, earlier first: {earlier_first}");
            let mut restored = PersistedService::start(config(), older.clone())
                .await
                .unwrap();
            assert_eq!(
                sign_in_state(&restored, &sign_in),
                ratahq_identity::BindingState::Active
            );
            let settled = restored
                .settle_removals(&list)
                .await
                .unwrap_or_else(|error| panic!("{case}: {error}"));
            assert_eq!(settled.links_applied, others + 2, "{case}");
            // The next start accepts what this one left, and finds nothing more to do.
            let mut again = PersistedService::start(config(), older).await.unwrap();
            let settled = again.settle_removals(&list).await.unwrap();
            assert_eq!((settled.links_applied, settled.appended), (0, 0), "{case}");
            assert_eq!(
                sign_in_state(&again, &sign_in),
                ratahq_identity::BindingState::Revoked,
                "{case}"
            );
            for account in links.iter().map(|(_, account)| account).chain(&accounts) {
                let row = again.service().identity().membership(account).unwrap();
                assert!(row.sign_in_ended_by_link(), "{case}: {account:?}");
            }
            std::fs::remove_dir_all(&directory).unwrap();
        }
    }
}

/// A database that went on without its list gave the id of the linked account to somebody else.
/// Applying the entry would end their sign-in, and skipping it could bring an ended one back.
#[tokio::test]
async fn a_link_listed_for_another_person_refuses_the_start() {
    let directory = std::env::temp_dir().join(format!(
        "ratahq-foreign-link-{}-{}",
        std::process::id(),
        ENTROPY.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&directory).unwrap();
    let list = directory.join("removals.jsonl");
    let store = InMemoryStore::new();
    let mut service = two_adjudicators(store.clone()).await;
    let first = token(&mut service, FIRST).await;
    signed_up_ready(&mut service, &first).await;
    let older = store.detached_copy_for_test();
    service.create_removals(&list).unwrap();
    service.settle_removals(&list).await.unwrap();
    let (linked, _) = service
        .commit(|owner| declare_there(owner, &somebody_else(), INVITED))
        .await
        .unwrap();
    service
        .commit(|owner| {
            let cap = signed_in(owner.identity(), "sub-alice")?;
            let cap = owner.touch_identity().test_confirmed_to_link(cap, NOW)?;
            Ok(owner.subject_claim_membership(&cap, &linked, "ceremony-001", NOW)?)
        })
        .await
        .unwrap();
    service.list_link(&linked).await.unwrap();

    let mut other = PersistedService::start(config(), older.clone())
        .await
        .unwrap();
    let third = SubjectId::new("enr-2123456789abcdef0123456789abcdef").unwrap();
    let (reused, theirs) = other
        .commit(|owner| declare_there(owner, &third, INVITED))
        .await
        .unwrap();
    assert_eq!(reused, linked);
    let before = other.service().identity().clone();
    let written = std::fs::read(&list).unwrap();
    let error = other.settle_removals(&list).await.unwrap_err().to_string();
    assert!(
        error.contains("line 2 is the link of a membership whose id this database holds"),
        "{error}"
    );
    assert_eq!(*other.service().identity(), before);
    assert_eq!(std::fs::read(&list).unwrap(), written);
    let again = PersistedService::start(config(), older).await.unwrap();
    assert_eq!(*again.service().identity(), before);
    assert_eq!(
        sign_in_state(&again, &theirs),
        ratahq_identity::BindingState::Active
    );
    std::fs::remove_dir_all(&directory).unwrap();
}
