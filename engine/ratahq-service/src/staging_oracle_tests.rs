//! Regression oracle for checkpoint-reusing staging.
//!
//! Two persisted services over separate in-memory stores run one scripted command sequence:
//! `fast` stages through `stage_command_on_checkpoint`/`install_staged_candidate`, and
//! `reference` is forced through the original seal → reinstall → install path. Sealing is
//! deterministic (canonical JSON over ordered maps, deterministic Ed25519, caller-supplied
//! token entropy and clock), so after every step the two must agree exactly on the returned
//! outcome, the durable snapshot bytes and revision, every operation receipt, every
//! contribution row, the chain head, and the journal events — and on every live in-memory
//! component, including the decision cache and event log that no seal covers. The fast
//! service's cached checkpoint must also be byte-identical to its durable snapshot and decode
//! to exactly its live state.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use ratahq_authz::{
    decision::DecisionRequest,
    domain::{
        ActionId, ActorId, ApplicationId as AuthzApplicationId, ContextEpoch, IdentityCertainty,
        PurposeId, ResourceClass, ResourceInstance, TenantId as AuthzTenantId,
    },
};
use ratahq_store::{
    ContributionLedgerStore, EngineArtifactStore, InMemoryStore, MAX_JOURNAL_PAGE,
    ServiceStateStore,
};
use ratahq_tenancy::{
    domain::{OperatorReference, TenantId, TenantKind, UnixSeconds},
    record::{DisplayMetadata, DisplayMetadataWire, TenantRecord, TenantRecordWire},
};

use super::*;
use crate::{
    ClientLifecycleAction, ClientLifecycleCommand, ContributionLifecycleEvent,
    ContributionLifecycleKind, ManagementOnboardingCommand, RegistrationDecision,
    RegistrationDecisionCommand, RegistrationFilingCommand, SubmitLifecycleEventCommand,
    SubmitTypedClaimCommand,
    client_auth::{CLIENT_ASSERTION_TYPE, ClientAssertionRequest, TokenEntropy},
    service::MaintenanceToken,
    test_fixtures::*,
};

struct Pair {
    fast: PersistedService<InMemoryStore>,
    reference: PersistedService<InMemoryStore>,
    fast_store: InMemoryStore,
    reference_store: InMemoryStore,
    operation_ids: BTreeSet<String>,
}

impl Pair {
    async fn start(fast_store: InMemoryStore, reference_store: InMemoryStore) -> Self {
        let fast = PersistedService::start(config(), fast_store.clone())
            .await
            .unwrap();
        let mut reference = PersistedService::start(config(), reference_store.clone())
            .await
            .unwrap();
        reference.reference_staging = true;
        Self {
            fast,
            reference,
            fast_store,
            reference_store,
            operation_ids: BTreeSet::new(),
        }
    }

    async fn restart(self) -> Self {
        let mut restarted = Self::start(self.fast_store, self.reference_store).await;
        restarted.operation_ids = self.operation_ids;
        restarted
    }

    /// Everything durable, with journal timestamps (wall clock) excluded.
    async fn durable(&self, store: &InMemoryStore) -> String {
        let operator = ratahq_engine::OperatorPrincipal::new(OPERATOR).unwrap();
        let snapshot = store.get_service_snapshot(&operator).await.unwrap();
        let records = store.list_contribution_records(&operator).await.unwrap();
        let head = store.contribution_chain_head(&operator).await.unwrap();
        let journal: Vec<_> = store
            .journal(0, MAX_JOURNAL_PAGE)
            .await
            .unwrap()
            .into_iter()
            .map(|record| (record.sequence, record.event))
            .collect();
        let mut operations = Vec::new();
        for id in &self.operation_ids {
            operations.push(store.get_operation_by_id(&operator, id).await.unwrap());
        }
        format!("{snapshot:?}\n{records:?}\n{head:?}\n{journal:?}\n{operations:?}")
    }

    fn collect_operation_ids(&mut self, outcome: &str) {
        let marker = "operation_id: \"";
        let mut rest = outcome;
        while let Some(start) = rest.find(marker) {
            rest = &rest[start + marker.len()..];
            let end = rest.find('"').unwrap();
            self.operation_ids.insert(rest[..end].to_owned());
            rest = &rest[end..];
        }
    }

    async fn compare(&mut self, label: &str, fast_outcome: String, reference_outcome: String) {
        assert_eq!(
            fast_outcome, reference_outcome,
            "outcome diverged at {label}"
        );
        self.collect_operation_ids(&fast_outcome);
        assert_eq!(
            self.fast.revision(),
            self.reference.revision(),
            "revision diverged at {label}"
        );
        assert_eq!(
            self.fast.health().status(),
            self.reference.health().status(),
            "health diverged at {label}"
        );
        assert_eq!(
            self.fast.service.debug_components(),
            self.reference.service.debug_components(),
            "live components diverged at {label}"
        );
        assert_eq!(
            self.durable(&self.fast_store).await,
            self.durable(&self.reference_store).await,
            "durable state diverged at {label}"
        );
        // The fast path's checkpoint is the durable snapshot and live memory is its decode.
        if let (Some(checkpoint), Some(revision)) = (&self.fast.checkpoint, self.fast.revision) {
            let operator = ratahq_engine::OperatorPrincipal::new(OPERATOR).unwrap();
            let stored = self
                .fast_store
                .get_service_snapshot(&operator)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(stored.revision, revision, "checkpoint revision at {label}");
            assert_eq!(
                stored.snapshot.snapshot_bytes,
                checkpoint.to_bytes().unwrap(),
                "checkpoint bytes differ from the durable snapshot at {label}"
            );
            let decoded = RataHqService::restore_sealed(config(), checkpoint, revision).unwrap();
            assert_eq!(
                decoded.debug_components(),
                self.fast.service.debug_components(),
                "live memory is not the checkpoint's decode at {label}"
            );
        }
    }
}

/// Run one async step on both services and compare everything afterwards.
macro_rules! step {
    ($pair:ident, $label:expr, |$service:ident| $body:expr) => {{
        let fast_outcome = {
            let $service = &mut $pair.fast;
            format!("{:?}", $body)
        };
        let reference_outcome = {
            let $service = &mut $pair.reference;
            format!("{:?}", $body)
        };
        $pair
            .compare($label, fast_outcome.clone(), reference_outcome)
            .await;
        fast_outcome
    }};
}

fn entropy(index: u8) -> TokenEntropy {
    let mut bytes = [3_u8; 32];
    bytes[0] = index;
    TokenEntropy::from_csprng(bytes).unwrap()
}

async fn exchange(
    service: &mut PersistedService<InMemoryStore>,
    client: &str,
    kid: &str,
    seed: u8,
    jti: &str,
    index: u8,
) -> Result<String, ServiceError> {
    let assertion = assertion(client, kid, seed, jti);
    service
        .commit(|owner| {
            owner.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: client,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                entropy(index),
                NOW,
            )
        })
        .await
        .map(|outcome| outcome.access_token)
}

fn claim(
    service: &PersistedService<InMemoryStore>,
    key: &str,
    claim_id: &str,
    subject: &str,
    epoch: u64,
) -> SubmitTypedClaimCommand {
    let subject = ratahq_engine::SubjectId::new(subject).unwrap();
    let application = ratahq_identity::domain::ApplicationId::new(CONSUMER_APPLICATION).unwrap();
    let membership = service
        .service()
        .identity()
        .pair_reserving_membership(&subject, &application)
        .unwrap();
    SubmitTypedClaimCommand {
        idempotency_key: format!("oracle-claim-{key:_<12}"),
        created_at_unix_seconds: NOW,
        expected_participation_epoch: epoch,
        claim: typed_claim(claim_id, membership.handle.as_str()),
    }
}

fn lifecycle(
    event_id: &str,
    claim_id: &str,
    kind: ContributionLifecycleKind,
    replacement_claim_id: Option<&str>,
) -> SubmitLifecycleEventCommand {
    SubmitLifecycleEventCommand {
        idempotency_key: format!("oracle-event-{event_id:_<12}"),
        created_at_unix_seconds: NOW,
        expected_participation_epoch: 1,
        event: ContributionLifecycleEvent {
            event_id: event_id.to_owned(),
            target_claim_id: claim_id.to_owned(),
            kind,
            actor: "actor".to_owned(),
            reason: "oracle".to_owned(),
            occurred_at_unix_seconds: NOW,
            replacement_claim_id: replacement_claim_id.map(str::to_owned),
        },
    }
}

fn filing(key: &str, application: &str, seed: u8) -> RegistrationFilingCommand {
    RegistrationFilingCommand {
        idempotency_key: format!("oracle-file-{key:_<12}"),
        created_at_unix_seconds: NOW,
        application_id: application.to_owned(),
        key_id: format!("{application}-key"),
        verifying_key: signing_key(seed).verifying_key().to_bytes(),
        contact: "oracle@example.test".to_owned(),
        subjects: vec![format!("{application}-subject")],
    }
}

fn decision(key: &str, request_id: &str, approve: bool) -> RegistrationDecisionCommand {
    RegistrationDecisionCommand {
        idempotency_key: format!("oracle-decide-{key:_<12}"),
        created_at_unix_seconds: NOW,
        request_id: request_id.to_owned(),
        decision: if approve {
            RegistrationDecision::Approve
        } else {
            RegistrationDecision::Refuse
        },
        reason: (!approve).then(|| "oracle rejection".to_owned()),
        operator_principal: String::new(),
    }
}

fn request_id(outcome: &str) -> String {
    let marker = "request_id:";
    let start = outcome
        .find(marker)
        .unwrap_or_else(|| panic!("registration outcome missing request id: {outcome}"))
        + marker.len();
    let value = outcome[start..].trim_start();
    let value = value
        .strip_prefix("\\\"")
        .or_else(|| value.strip_prefix('"'))
        .unwrap();
    let end = value.find('"').unwrap();
    value[..end].to_owned()
}

fn decision_request(action: &str) -> DecisionRequest {
    DecisionRequest {
        actor: ActorId::new("oracle-actor").unwrap(),
        actor_certainty: IdentityCertainty::Canonical,
        tenant: AuthzTenantId::new("tenant-control").unwrap(),
        application: AuthzApplicationId::new("application-control").unwrap(),
        resource_class: ResourceClass::new("service-command").unwrap(),
        resource_instance: ResourceInstance::new("oracle").unwrap(),
        action: ActionId::new(action).unwrap(),
        purpose: PurposeId::new("oracle-purpose").unwrap(),
        context_epoch: ContextEpoch(1),
        expected_policy_version: None,
    }
}

fn oracle_tenant() -> TenantRecord {
    TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new("tenant-oracle").unwrap(),
        kind: TenantKind::Ordinary,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Oracle tenant".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        accountable_operator: OperatorReference::new("operator-custodian").unwrap(),
        created_at: UnixSeconds(1_000),
    })
    .unwrap()
}

fn maintenance() -> MaintenanceToken {
    RataHqService::start(config()).unwrap().1
}

#[tokio::test]
async fn checkpoint_staging_is_byte_identical_to_the_reference_path() {
    // The scripted service clock is intentionally historical. Use the same deterministic clock
    // for both reference stores so retention cleanup observes the service's logical time instead
    // of deleting an archive merely because the test is running today.
    let mut pair = Pair::start(
        InMemoryStore::new_with_clock(NOW),
        InMemoryStore::new_with_clock(NOW),
    )
    .await;
    let token = maintenance();

    step!(pair, "genesis", |service| service
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            UnixSeconds(NOW),
        )
        .await);
    step!(pair, "install management authority", |service| service
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await);
    step!(pair, "management token", |service| exchange(
        service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "oracle-manager",
        1,
    )
    .await);
    let manager = exchange(
        &mut pair.fast,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "oracle-manager-2",
        2,
    )
    .await
    .unwrap();
    let reference_manager = exchange(
        &mut pair.reference,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "oracle-manager-2",
        2,
    )
    .await
    .unwrap();
    assert_eq!(manager, reference_manager);
    pair.compare("second management token", String::new(), String::new())
        .await;
    step!(pair, "replayed management assertion refuses", |service| {
        exchange(
            service,
            MANAGEMENT_CLIENT,
            MANAGEMENT_KEY,
            MANAGEMENT_SEED,
            "oracle-manager",
            3,
        )
        .await
    });
    step!(pair, "unapproved onboarding refuses", |service| service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: "oracle-onboard-unapproved".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: "application-unapproved".to_owned(),
            },
            NOW,
        )
        .await);
    let onboarding = || ManagementOnboardingCommand {
        idempotency_key: "oracle-onboard-consumer".to_owned(),
        created_at_unix_seconds: NOW,
        application_id: CONSUMER_APPLICATION.to_owned(),
    };
    step!(pair, "onboard consumer", |service| service
        .onboard_workload(&manager, onboarding(), NOW)
        .await);
    step!(pair, "onboarding replay", |service| service
        .onboard_workload(&manager, onboarding(), NOW)
        .await);
    let consumer = step!(pair, "consumer token", |service| exchange(
        service,
        CONSUMER_CLIENT,
        CONSUMER_KEY,
        CONSUMER_SEED,
        "oracle-consumer",
        4,
    )
    .await);
    let consumer = consumer
        .strip_prefix("Ok(\"")
        .and_then(|rest| rest.strip_suffix("\")"))
        .unwrap()
        .to_owned();

    step!(pair, "trust submission", |service| service
        .submit_trust_input(&consumer, submission("oracle-trust"), NOW)
        .await);
    step!(pair, "trust submission replay", |service| service
        .submit_trust_input(&consumer, submission("oracle-trust"), NOW)
        .await);
    step!(pair, "trust idempotency conflict", |service| {
        let mut conflicting = submission("oracle-trust");
        conflicting.snapshot.observations[0].affirmative = 4;
        service
            .submit_trust_input(&consumer, conflicting, NOW)
            .await
    });

    for subject in [
        "subject-0",
        "subject-1",
        "subject-2",
        "subject-3",
        "subject-4",
        "subject-9",
    ] {
        step!(pair, "provision claim membership", |service| service
            .commit(|owner| owner.provision_identity_membership(
                crate::IdentityMembershipProvisioning {
                    application: CONSUMER_APPLICATION.to_owned(),
                    tenant: "tenant-management".to_owned(),
                    subject: subject.to_owned(),
                    participation_epoch: format!("epoch-{subject}"),
                    account_user: format!("account-{subject}"),
                },
            ))
            .await
            .unwrap());
    }

    for index in 0..24 {
        let label = format!("typed claim {index}");
        step!(pair, &label, |service| service
            .submit_typed_claim(
                &consumer,
                claim(
                    service,
                    &format!("bulk-{index}"),
                    &format!("claim-bulk-{index}"),
                    &format!("subject-{}", index % 5),
                    1,
                ),
                NOW,
            )
            .await
            .unwrap());
    }
    step!(pair, "typed claim replay", |service| service
        .submit_typed_claim(
            &consumer,
            claim(service, "bulk-3", "claim-bulk-3", "subject-3", 1),
            NOW
        )
        .await);
    step!(pair, "typed claim idempotency conflict", |service| service
        .submit_typed_claim(
            &consumer,
            claim(service, "bulk-3", "claim-other", "subject-3", 1),
            NOW
        )
        .await);
    step!(
        pair,
        "typed claim id conflict refuses in command",
        |service| service
            .submit_typed_claim(
                &consumer,
                claim(service, "dup-id", "claim-bulk-3", "subject-3", 1),
                NOW
            )
            .await
    );
    step!(pair, "participation epoch mismatch refuses", |service| {
        service
            .submit_typed_claim(
                &consumer,
                claim(service, "epoch", "claim-epoch", "subject-1", 2),
                NOW,
            )
            .await
    });
    step!(pair, "dispute", |service| service
        .submit_contribution_lifecycle_event(
            &consumer,
            lifecycle(
                "dispute-1",
                "claim-bulk-1",
                ContributionLifecycleKind::Dispute,
                None
            ),
            NOW,
        )
        .await);
    step!(pair, "withdrawal", |service| service
        .submit_contribution_lifecycle_event(
            &consumer,
            lifecycle(
                "withdraw-2",
                "claim-bulk-2",
                ContributionLifecycleKind::Withdrawal,
                None
            ),
            NOW,
        )
        .await);
    step!(pair, "supersession", |service| service
        .submit_contribution_lifecycle_event(
            &consumer,
            lifecycle(
                "supersede-4",
                "claim-bulk-4",
                ContributionLifecycleKind::Supersession,
                Some("claim-bulk-9"),
            ),
            NOW,
        )
        .await);
    step!(pair, "lifecycle event replay", |service| service
        .submit_contribution_lifecycle_event(
            &consumer,
            lifecycle(
                "dispute-1",
                "claim-bulk-1",
                ContributionLifecycleKind::Dispute,
                None
            ),
            NOW,
        )
        .await);
    step!(pair, "lifecycle on a missing claim refuses", |service| {
        service
            .submit_contribution_lifecycle_event(
                &consumer,
                lifecycle(
                    "missing",
                    "claim-missing",
                    ContributionLifecycleKind::Dispute,
                    None,
                ),
                NOW,
            )
            .await
    });

    let filed = step!(pair, "registration filing", |service| service
        .file_registration_request(
            &consumer,
            filing("approve", "application-oracle-approved", 81),
            NOW
        )
        .await);
    let approved = request_id(&filed);
    step!(pair, "registration approval", |service| service
        .decide_registration_request(&manager, decision("approve", &approved, true), NOW)
        .await);
    let filed = step!(pair, "second registration filing", |service| service
        .file_registration_request(
            &consumer,
            filing("reject", "application-oracle-rejected", 82),
            NOW
        )
        .await);
    let rejected = request_id(&filed);
    step!(pair, "registration rejection", |service| service
        .decide_registration_request(&manager, decision("reject", &rejected, false), NOW)
        .await);
    step!(pair, "deciding a decided request refuses", |service| {
        service
            .decide_registration_request(&manager, decision("again", &rejected, true), NOW)
            .await
    });

    step!(pair, "empty commit", |service| service
        .commit(|_| Ok(()))
        .await);
    step!(pair, "command refusal after mutation", |service| service
        .commit(|owner| {
            owner.client_authority_mut().observe_service_time(NOW)?;
            Err::<(), _>(ServiceError::ConsumerRefused {
                code: "oracle-refusal",
                detail: "refused after mutating".to_owned(),
            })
        })
        .await);
    step!(pair, "records without an operation refuse", |service| {
        service
            .commit(|owner| {
                owner
                    .client_authority_mut()
                    .stage_contribution_record(
                        ratahq_store::ContributionRecordKind::Claim,
                        "tenant\u{1f}application\u{1f}claim".to_owned(),
                        "tenant\u{1f}application\u{1f}subject".to_owned(),
                        br#"{"claim":"transaction-local"}"#.to_vec(),
                        Some(ratahq_store::ContributionProjectionFields {
                            grant_id: "grant".to_owned(),
                            purpose: "living_record".to_owned(),
                            recipient: "recipient".to_owned(),
                            consent_start: 0,
                            consent_end: 1,
                            activity_at: 0,
                            confidential: false,
                            signal_type: "test:affirmation/v1".to_owned(),
                            state: ratahq_store::ContributionProjectionState::Active,
                        }),
                    )
                    .map_err(ServiceError::from)
            })
            .await
    });
    step!(pair, "policy registry change", |service| service
        .commit(|owner| {
            owner
                .policy_administration(&token)?
                .registry_mut()
                .register_actor(
                    ActorId::new("oracle-actor").unwrap(),
                    IdentityCertainty::Canonical,
                )
                .map_err(ServiceError::from)
        })
        .await);
    step!(pair, "decision cache and log only", |service| service
        .commit(|owner| {
            let pdp = owner.policy_administration(&token)?;
            let first = format!("{:?}", pdp.authorize(&decision_request("oracle-read")));
            let second = format!("{:?}", pdp.authorize(&decision_request("oracle-read")));
            Ok((first, second, pdp.cached_decision_count()))
        })
        .await);
    step!(pair, "session authority change", |service| service
        .commit(|owner| {
            Ok(owner
                .session_administration(&token)?
                .revoke_application_family(
                    &ratahq_authn::domain::ApplicationId::new("application-oracle").unwrap(),
                    ratahq_authn::RevocationCause::CredentialCompromise,
                    ratahq_authn::domain::UnixSeconds::new(NOW),
                ))
        })
        .await);
    step!(pair, "registry change", |service| service
        .commit(|owner| {
            owner
                .registry_administration(&token)?
                .register_tenant(
                    oracle_tenant(),
                    ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator,
                )
                .map_err(ServiceError::from)
        })
        .await);
    step!(pair, "duplicate tenant refuses", |service| service
        .commit(|owner| {
            owner
                .registry_administration(&token)?
                .register_tenant(
                    oracle_tenant(),
                    ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator,
                )
                .map_err(ServiceError::from)
        })
        .await);
    step!(pair, "disable consumer authority", |service| service
        .manage_client_lifecycle(
            &manager,
            ClientLifecycleCommand {
                idempotency_key: "oracle-disable-consumer".to_owned(),
                created_at_unix_seconds: NOW,
                client_id: CONSUMER_CLIENT.to_owned(),
                expected_client_epoch: 1,
                expected_key_epoch: 1,
                expected_grant_epoch: 1,
                action: ClientLifecycleAction::DisableAuthority,
            },
            NOW,
        )
        .await);
    step!(pair, "disabled consumer refuses", |service| service
        .submit_typed_claim(
            &consumer,
            claim(service, "disabled", "claim-disabled", "subject-9", 1),
            NOW
        )
        .await);

    // Restart both from durable state: the fast service must reuse the stored snapshot as its
    // checkpoint (it reseals byte-identically) and keep agreeing with the reference path.
    let mut pair = pair.restart().await;
    assert!(
        pair.fast.checkpoint.is_some(),
        "a restored snapshot that reseals exactly must be reused as the staging checkpoint"
    );
    pair.compare("restart", String::new(), String::new()).await;
    step!(pair, "token after restart", |service| exchange(
        service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "oracle-manager-restart",
        5,
    )
    .await);
    step!(pair, "commit after restart", |service| service
        .commit(|_| Ok(()))
        .await);
    step!(pair, "decided request survives restart", |service| service
        .registration_request(&manager, &approved, NOW)
        .await);
}
