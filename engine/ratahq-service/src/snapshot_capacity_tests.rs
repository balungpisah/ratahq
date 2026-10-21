//! State-based refusal/recovery tests and a release-only capacity ramp.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::{persistence::PersistedService, test_fixtures::*};
use ratahq_store::{InMemoryStore, ServiceStateStore};

async fn seeded() -> (PersistedService<InMemoryStore>, InMemoryStore) {
    let store = InMemoryStore::new();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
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
    (service, store)
}

/// Grow real registry, identity event history, policy state, and token/replay ledgers.
/// No fabricated sealed bytes: every accepted fixture must survive production restore.
fn grow(owner: &mut RataHqService, start: usize, count: usize) -> Result<(), ServiceError> {
    // This fixture reaches `owner.pdp`, `owner.registry`, and `owner.identity` directly rather
    // than through a tracked seam, so the checkpoint seal must not reuse anything.
    owner.dirty = ComponentTracker::all();
    use ratahq_tenancy::{domain as td, record, registry::RegisterApplication};
    let cap = owner.bootstrap.grant(
        ratahq_identity::event::IdentityActorRole::TenantAdministrator,
        ratahq_identity::domain::ActorRef::new("capacity-admin").unwrap(),
    );
    use ratahq_authz as az;
    if start == 0 {
        owner.pdp.registry_mut().register_actor(
            az::ActorId::new("capacity-actor").unwrap(),
            az::IdentityCertainty::Canonical,
        )?;
        owner.pdp.registry_mut().register_resource(
            az::ResourceClass::new("capacity-resource").unwrap(),
            az::ResourceInstance::new("capacity-instance").unwrap(),
        )?;
        owner
            .pdp
            .registry_mut()
            .register_action(az::ActionId::new("capacity-read").unwrap());
        owner
            .pdp
            .registry_mut()
            .register_purpose(az::PurposeId::new("capacity-test").unwrap());
    }
    for index in start..start + count {
        let id = format!("capacity-application-{index:05}");
        let mut record: record::ApplicationRecordWire = plan().application().clone().into();
        record.application = td::ApplicationId::new(&id).unwrap();
        let credential =
            td::CredentialReference::new(format!("capacity-credential-{index:05}")).unwrap();
        record.credential_references = std::collections::BTreeSet::from([credential.clone()]);
        owner.registry.register_application(RegisterApplication {
            record: record::ApplicationRecord::new(record)?,
            attempt: td::AttemptId::new(format!("capacity-attempt-{index:05}")).unwrap(),
            credential,
            credential_expires_at: None,
            now: td::UnixSeconds(NOW),
            actor_role: td::RegistryRole::TenantApplicationAdministrator,
        })?;
        owner.identity.register_application(
            &cap,
            ratahq_identity::domain::ApplicationId::new(&id).unwrap(),
            ratahq_identity::domain::TenantId::new("tenant-management").unwrap(),
        )?;
        let app = ratahq_authz::ApplicationId::new(&id).unwrap();
        owner.pdp.registry_mut().register_application(
            app.clone(),
            ratahq_authz::TenantId::new("tenant-management").unwrap(),
        )?;
        owner.pdp.activate_policy(ratahq_authz::PolicySet::new(
            ratahq_authz::PolicySetId::new(format!("capacity-policy-{index:05}")).unwrap(),
            app.clone(),
            ratahq_authz::PolicyVersion(1),
            vec![az::PolicyRule {
                rule: az::RuleId::new("capacity-deny").unwrap(),
                effect: az::RuleEffect::Prohibit,
                actor: az::ActorId::new("capacity-actor").unwrap(),
                application: app,
                resource_class: az::ResourceClass::new("capacity-resource").unwrap(),
                resource_scope: az::ResourceScope::AnyInstance,
                action: az::ActionId::new("capacity-read").unwrap(),
                purpose: az::PurposeId::new("capacity-test").unwrap(),
                obligations: std::collections::BTreeSet::new(),
            }],
        )?)?;
        if index < 400 {
            let jwt = assertion(
                MANAGEMENT_CLIENT,
                MANAGEMENT_KEY,
                MANAGEMENT_SEED,
                &format!("capacity-jti-{index:05}"),
            );
            let mut bytes = [7; 32];
            bytes[..8].copy_from_slice(&(index as u64 + 10).to_le_bytes());
            owner.exchange_client_assertion(
                crate::client_auth::ClientAssertionRequest {
                    client_id: MANAGEMENT_CLIENT,
                    client_assertion_type: crate::client_auth::CLIENT_ASSERTION_TYPE,
                    client_assertion: &jwt,
                },
                crate::client_auth::TokenEntropy::from_csprng(bytes)?,
                NOW,
            )?;
        }
    }
    Ok(())
}

async fn token(
    service: &mut PersistedService<InMemoryStore>,
    client: &str,
    kid: &str,
    seed: u8,
    nonce: &str,
    entropy: u8,
) -> String {
    let jwt = assertion(client, kid, seed, nonce);
    service
        .exchange_client_assertion(
            crate::client_auth::ClientAssertionRequest {
                client_id: client,
                client_assertion_type: crate::client_auth::CLIENT_ASSERTION_TYPE,
                client_assertion: &jwt,
            },
            crate::client_auth::TokenEntropy::from_csprng([entropy; 32]).unwrap(),
            NOW,
        )
        .await
        .unwrap()
        .access_token
}

#[tokio::test]
async fn ordinary_authority_and_grants_use_independent_budgets_through_commit_and_restore() {
    let (mut service, store) = seeded().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "mixed-cap-manager",
        81,
    )
    .await;
    service
        .onboard_workload(
            &manager,
            crate::ManagementOnboardingCommand {
                idempotency_key: "mixed-cap-onboard-consumer".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: CONSUMER_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        CONSUMER_KEY,
        CONSUMER_SEED,
        "mixed-cap-consumer",
        82,
    )
    .await;
    let member = service
        .commit(|owner| {
            owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: "tenant-management".to_owned(),
                subject: "mixed-cap-owner".to_owned(),
                participation_epoch: "mixed-cap-owner-epoch".to_owned(),
                account_user: "mixed-cap-owner-account".to_owned(),
            })
        })
        .await
        .unwrap();
    fn add_members(
        owner: &mut RataHqService,
        start: usize,
        count: usize,
    ) -> Result<(), ServiceError> {
        for index in start..start + count {
            owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: "tenant-management".to_owned(),
                subject: format!("mixed-cap-subject-{index:05}"),
                participation_epoch: format!("mixed-cap-epoch-{index:05}"),
                account_user: format!("mixed-cap-account-{index:05}"),
            })?;
        }
        Ok(())
    }
    // Both maps grow only in the staged candidate. Metering the restored live grant
    // partition instead would charge these bytes against the ordinary budget.
    service
        .commit(|owner| {
            let prepared = owner.prepare_owner_presentation_grant(
                &consumer,
                crate::RegisterOwnerPresentationGrantCommand {
                    idempotency_key: "mixed_capacity_key_000000".to_owned(),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: "mixed_capacity_grant_000000".to_owned(),
                    subject: member.handle.clone(),
                    purpose: crate::ContributionPurpose::LivingRecord,
                    recipient: "r".repeat(512),
                    period: crate::ContributionPeriod {
                        starts_at_unix_seconds: 1,
                        ends_at_unix_seconds: NOW,
                    },
                    expected_consent_revision: 0,
                },
                NOW,
            )?;
            owner.register_owner_presentation_grant(prepared, NOW)?;
            let template = owner
                .client_auth
                .inspect_owner_presentation_grant(
                    "tenant-management",
                    CONSUMER_APPLICATION,
                    "mixed_capacity_grant_000000",
                    &member.handle,
                )
                .0
                .cloned()
                .unwrap();
            // Populate the authority partition inside this same staged candidate, without
            // pretending one service command can publish multiple operation receipts.
            for index in 1..200 {
                let mut grant = template.clone();
                grant.grant_id = format!("mixed_capacity_grant_{index:06}");
                owner
                    .client_auth
                    .insert_owner_presentation_grant(grant, index)?;
            }
            let partition = owner.client_auth.owner_grant_partition_bytes().unwrap();
            let ordinary_bytes = |owner: &RataHqService| {
                owner
                    .check_snapshot_capacity(
                        owner.registry(),
                        crate::snapshot_capacity::MAX_AUTHORITY_BYTES,
                    )
                    .unwrap()
                    - partition
            };
            let before = ordinary_bytes(owner);
            add_members(owner, 0, 10)?;
            let after = ordinary_bytes(owner);
            let per_member = (after - before) / 10;
            let remaining = crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES - 64 * 1024 - after;
            add_members(owner, 10, remaining / per_member)?;
            let ordinary = ordinary_bytes(owner);
            assert!(ordinary <= crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES);
            assert!(ordinary + partition > crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES);
            assert!(partition <= crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES);
            Ok(())
        })
        .await
        .unwrap();
    service.commit(|_| Ok(())).await.unwrap();
    let restored = PersistedService::start(config(), store).await.unwrap();
    let (grant, revision) = restored
        .service()
        .client_authority()
        .inspect_owner_presentation_grant(
            "tenant-management",
            CONSUMER_APPLICATION,
            "mixed_capacity_grant_000199",
            &member.handle,
        );
    assert_eq!(revision, 200);
    assert_eq!(grant.unwrap().recipient, "r".repeat(512));
}

#[tokio::test]
async fn excessive_growth_preserves_live_and_durable_authority_and_does_not_poison() {
    let (mut service, store) = seeded().await;
    let operator = config().operator;
    let before = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    let before_revision = service.revision();
    let result = service.commit(|owner| grow(owner, 0, 2_500)).await;
    assert!(
        matches!(result, Err(ServiceError::PersistenceFailed { .. })),
        "{result:?}"
    );
    assert_eq!(service.revision(), before_revision);
    assert_eq!(service.service().registry().application_count(), 1);
    assert_eq!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap(),
        before
    );
    // Refusal has not poisoned or changed authority: an ordinary valid command works.
    service.commit(|owner| grow(owner, 0, 1)).await.unwrap();
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.service().registry().application_count(), 2);
}

#[tokio::test]
async fn recovery_reserve_remains_available_after_ordinary_admission_stops() {
    let (mut service, store) = seeded().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "before-cap-manager",
        88,
    )
    .await;
    service
        .onboard_workload(
            &manager,
            crate::ManagementOnboardingCommand {
                idempotency_key: "capacity-onboard-consumer".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: CONSUMER_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        CONSUMER_KEY,
        CONSUMER_SEED,
        "before-cap-consumer",
        89,
    )
    .await;
    let scope = service
        .service()
        .client_authority()
        .grant(CONSUMER_CLIENT)
        .unwrap()
        .scopes[0]
        .clone();
    assert!(service.service().authorize(&consumer, &scope, NOW).is_ok());
    // The trusted recovery seam can cross the normal limit but not the hard one.
    service
        .commit_recovery(|owner| grow(owner, 0, 1_700))
        .await
        .unwrap();
    let bytes = service
        .service()
        .check_snapshot_capacity(
            service.service().registry(),
            crate::snapshot_capacity::MAX_AUTHORITY_BYTES,
        )
        .unwrap();
    assert!(
        bytes > crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES,
        "fixture has only {bytes} bytes"
    );
    let revision = service.revision();
    assert!(
        service
            .commit(|_| -> Result<(), ServiceError> {
                panic!("over-capacity normal command must not run")
            })
            .await
            .is_err()
    );
    assert_eq!(service.revision(), revision);
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "recovery-manager",
        99,
    )
    .await;
    service
        .manage_client_lifecycle(
            &manager,
            crate::ClientLifecycleCommand {
                idempotency_key: "capacity-disable-consumer".to_owned(),
                created_at_unix_seconds: NOW,
                client_id: CONSUMER_CLIENT.to_owned(),
                expected_client_epoch: 1,
                expected_key_epoch: 1,
                expected_grant_epoch: 1,
                action: crate::ClientLifecycleAction::DisableAuthority,
            },
            NOW,
        )
        .await
        .unwrap();
    assert!(service.service().authorize(&consumer, &scope, NOW).is_err());
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), service.revision());
    assert_eq!(restarted.service().registry().application_count(), 1_702);
    assert!(
        restarted
            .service()
            .authorize(&consumer, &scope, NOW)
            .is_err()
    );
}

#[cfg(ratahq_write_path_profile)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[allow(clippy::print_stdout)]
async fn snapshot_capacity_profile() {
    use std::time::Instant;
    let count: usize = std::env::var("RATAHQ_CAPACITY_COUNT")
        .unwrap_or_else(|_| "1000".into())
        .parse()
        .unwrap();
    // Hold/touch room for admitted bodies, their decoded forms, and Passport pages
    // while measuring authority. This is a resource-envelope stress fixture, not a
    // claim that this harness drives the full HTTP/PostgreSQL serving stack.
    let background = vec![0xa5_u8; 256 * 1024 * 1024];
    std::hint::black_box(&background);
    let (mut service, store) = seeded().await;
    let build = Instant::now();
    let admission = service.commit_recovery(|owner| grow(owner, 0, count)).await;
    println!(
        "CAPACITY count={count} admission={admission:?} build_ms={}",
        build.elapsed().as_millis()
    );
    let size = service
        .service()
        .check_snapshot_capacity(
            service.service().registry(),
            crate::snapshot_capacity::MAX_AUTHORITY_BYTES,
        )
        .unwrap();
    let encoded = store
        .get_service_snapshot(&config().operator)
        .await
        .unwrap()
        .unwrap()
        .snapshot
        .snapshot_bytes
        .len();
    let mut restarts = Vec::new();
    for _ in 0..5 {
        let start = Instant::now();
        let restored = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        restarts.push(start.elapsed().as_micros());
        assert_eq!(
            restored.service().registry().application_count(),
            service.service().registry().application_count()
        );
    }
    let owner = std::sync::Arc::new(tokio::sync::Mutex::new(service));
    let mut readers = Vec::new();
    for _ in 0..4 {
        let owner = owner.clone();
        readers.push(tokio::spawn(async move {
            let mut samples = Vec::new();
            for _ in 0..40 {
                let start = Instant::now();
                let service = owner.lock().await;
                let _ = service.service().registry().application_count();
                drop(service);
                samples.push(start.elapsed().as_micros());
                tokio::task::yield_now().await;
            }
            samples
        }));
    }
    let mut writes = Vec::new();
    for _ in 0..20 {
        let start = Instant::now();
        owner
            .lock()
            .await
            .commit_recovery(|_| Ok(()))
            .await
            .unwrap();
        writes.push(start.elapsed().as_micros());
        tokio::task::yield_now().await;
    }
    let mut reads = Vec::new();
    for reader in readers {
        reads.extend(reader.await.unwrap());
    }
    for (label, mut samples) in [("write", writes), ("read", reads), ("restart", restarts)] {
        samples.sort_unstable();
        println!(
            "CAPACITY {label}_p95_us={}",
            samples[(samples.len() * 95 / 100).min(samples.len() - 1)]
        );
    }
    println!("CAPACITY raw_bytes={size} encoded_bytes={encoded}");
    std::hint::black_box(&background);
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status
            .lines()
            .filter(|line| line.starts_with("VmHWM:") || line.starts_with("VmRSS:"))
        {
            println!("CAPACITY {line}");
        }
    }
}
