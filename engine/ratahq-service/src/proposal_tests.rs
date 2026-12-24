//! Service tests for Phase C dual-control merge and split
//! (`docs/plans/identity-adjudication-api.md`, "Phase C: merge and split under dual control").
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU8, Ordering};

use super::*;
use crate::{
    client_auth::{ClientAuthError, RegisteredWorkloadClient, WorkloadGrant},
    consumer::{
        ADJUDICATION_SCOPE, DecideProposalCommand, InitialAdjudicationAuthority,
        OpenResolutionCaseCommand, ProposalDecision, ProposeMergeCommand, ProposeSplitCommand,
    },
    persistence::PersistedService,
    test_fixtures::*,
};
use ratahq_identity::{DuplicateRiskDecision, IdentityEventKind, SplitAssignment};
use ratahq_store::InMemoryStore;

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
    service
        .commit(|owner| {
            owner.provision_identity_membership(IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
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
    open_case(service, first).await;
}

async fn open_case<S: ratahq_store::Store>(service: &mut PersistedService<S>, first: &str) {
    open_case_as(service, first, "case-7m1").await;
}

async fn open_case_as<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    first: &str,
    case: &str,
) {
    service
        .open_identity_resolution_case(
            first,
            OpenResolutionCaseCommand {
                idempotency_key: key(&format!("open-{case}")),
                created_at_unix_seconds: NOW,
                subject: "bob".to_owned(),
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
        IdentityEventKind::DualControlApproved { proposal: id, action, case, proposer, proposer_reason_class }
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
    let route = if sub == INVITED {
        INVITED_ROUTE
    } else {
        LOGIN_ROUTE
    };
    identity
        .verify_provider_login(
            &consumer_application(),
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
            sign_up(owner, "alice", "sub-alice")?;
            sign_up(owner, "bob", "sub-bob")
        })
        .await
        .unwrap();
    open_case(service, first).await;
    moved
}

const DECLARED: [&str; 2] = ["application-declared-one", "application-declared-two"];

fn test_actor() -> ratahq_identity::domain::ActorRef {
    ratahq_identity::domain::ActorRef::new("test-operator").unwrap()
}

/// Invite somebody to alice's membership, who redeems it.
fn invite(owner: &mut RataHqService) -> Result<ratahq_identity::domain::BindingId, ServiceError> {
    let provisioner = owner
        .bootstrap
        .grant(IdentityActorRole::IdentityProvisioner, test_actor())?;
    let membership = owner
        .identity()
        .pair_reserving_membership(&SubjectId::new("alice").unwrap(), &consumer_application())
        .unwrap()
        .membership_id
        .clone();
    let secret = ratahq_identity::InvitationSecret::from_csprng_bytes([1; 32]);
    let login = login(owner.identity(), INVITED);
    let identity = owner.touch_identity();
    identity.issue_invitation(&provisioner, &membership, &secret, NOW)?;
    Ok(identity
        .redeem_invitation(&secret.expose_once(), login, NOW)?
        .binding)
}

/// Whoever signs in with `sub` claims the membership declared in `application`.
fn claim(
    owner: &mut RataHqService,
    sub: &str,
    application: &str,
    now: u64,
) -> Result<ratahq_identity::domain::MembershipId, ServiceError> {
    let cap = signed_in(owner.identity(), sub)?;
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
async fn split_moved<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    first: &str,
    second: &str,
    record: &ratahq_identity::MergeRecord,
) {
    let split = service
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
        .proposal_id;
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
/// end it: the split is refused on no other ground, unless he also begins a recovery.
async fn split_ends_moved_access<S: ratahq_store::Store + Clone>(store: S, recovery: bool) {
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
    service.subject_session(&session, NOW).await.unwrap();
    assert_eq!(open(&service), [true; 7]);
    assert_eq!(codes_open(&service), !recovery);
    let first = token(&mut service, FIRST).await;
    let second = token(&mut service, SECOND).await;
    split_moved(&mut service, &first, &second, &record).await;
    assert_eq!(open(&service), [false; 7]);
    assert!(!codes_open(&service));
    drop(service);

    let mut service = two_adjudicators(store).await;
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
    assert!(service.subject_session(&session, NOW).await.is_err());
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

    open_case_as(&mut service, &first, "case-7m2").await;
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
async fn a_split_ends_access_added_through_a_moved_sign_in() {
    for recovery in [false, true] {
        split_ends_moved_access(InMemoryStore::new(), recovery).await;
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
    for (name, old) in [("split", false), ("split_old", true)] {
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
        if old {
            split_dates_an_old_merge(store).await;
        } else {
            split_ends_moved_access(store, false).await;
        }
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
            .execute(&admin)
            .await
            .unwrap();
    }
}
