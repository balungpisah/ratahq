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

/// Grow real registry, identity event history, and token/replay ledgers.
/// No fabricated sealed bytes: every accepted fixture must survive production restore.
fn grow(owner: &mut RataHqService, start: usize, count: usize) -> Result<(), ServiceError> {
    // Preserve the fixture's all-component checkpoint backup before growing authority.
    owner.backup_all_for_test()?;
    use ratahq_tenancy::{domain as td, record, registry::RegisterApplication};
    let cap = owner.bootstrap.grant(
        ratahq_identity::event::IdentityActorRole::TenantAdministrator,
        ratahq_identity::domain::ActorRef::new("capacity-admin").unwrap(),
    )?;
    for index in start..start + count {
        let id = format!("capacity-application-{index:05}");
        let mut record: record::ApplicationRecordWire = plan().application().clone().into();
        record.application = td::ApplicationId::new(&id).unwrap();
        let credential =
            td::CredentialReference::new(format!("capacity-credential-{index:05}")).unwrap();
        record.credential_references = std::collections::BTreeSet::from([credential.clone()]);
        owner
            .touch_registry()
            .register_application(RegisterApplication {
                record: record::ApplicationRecord::new(record)?,
                attempt: td::AttemptId::new(format!("capacity-attempt-{index:05}")).unwrap(),
                credential,
                credential_expires_at: None,
                now: td::UnixSeconds(NOW),
                actor_role: td::RegistryRole::TenantApplicationAdministrator,
            })?;
        owner.touch_identity().register_application(
            &cap,
            ratahq_identity::domain::ApplicationId::new(&id).unwrap(),
            ratahq_identity::domain::TenantId::new("tenant-management").unwrap(),
        )?;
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
    // Both owner-grant maps grow only in the staged candidate. Metering the restored live
    // owner component instead would charge these bytes to the wrong budget.
    service
        .commit(|owner| {
            let prepared = owner.core.prepare_owner_presentation_grant(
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
                .core
                .owner_grants()
                .inspect_owner_presentation_grant(
                    "tenant-management",
                    CONSUMER_APPLICATION,
                    "mixed_capacity_grant_000000",
                    &member.handle,
                )
                .0
                .cloned()
                .unwrap();
            // Populate the owner-grant component inside this same staged candidate, without
            // pretending one service command can publish multiple operation receipts. One
            // membership holds at most `MAX_LIVE_OWNER_GRANTS_PER_MEMBERSHIP` grants, so the
            // rest go to further holders.
            let per_membership = crate::owner_grants::MAX_LIVE_OWNER_GRANTS_PER_MEMBERSHIP;
            for index in 1..200 {
                let mut grant = template.clone();
                grant.grant_id = format!("mixed_capacity_grant_{index:06}");
                let holder = index / per_membership;
                if holder > 0 {
                    grant.subject = format!("mixed-capacity-holder-{holder:02}");
                }
                owner
                    .owner_grants_mut()
                    .insert_owner_presentation_grant(grant, (index % per_membership) as u64)?;
            }
            let owner_bytes = owner.core.owner_grants().serialized_len();
            // Identity + registry + client authority: the four-component total minus the
            // owner component's exact length.
            let ordinary_bytes = |owner: &RataHqService| {
                owner
                    .core
                    .check_snapshot_capacity(
                        owner.registry(),
                        crate::snapshot_capacity::MAX_AUTHORITY_BYTES,
                    )
                    .unwrap()
                    - owner.core.owner_grants().serialized_len()
            };
            let before = ordinary_bytes(owner);
            add_members(owner, 0, 10)?;
            let after = ordinary_bytes(owner);
            let per_member = (after - before) / 10;
            let remaining = crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES - 64 * 1024 - after;
            add_members(owner, 10, remaining / per_member)?;
            let ordinary = ordinary_bytes(owner);
            assert!(ordinary <= crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES);
            assert!(ordinary + owner_bytes > crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES);
            assert!(owner_bytes <= crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES);
            Ok(())
        })
        .await
        .unwrap();
    service.commit(|_| Ok(())).await.unwrap();
    let restored = PersistedService::start(config(), store).await.unwrap();
    let per_membership = crate::owner_grants::MAX_LIVE_OWNER_GRANTS_PER_MEMBERSHIP;
    let (grant, revision) = restored
        .service()
        .core
        .owner_grants()
        .inspect_owner_presentation_grant(
            "tenant-management",
            CONSUMER_APPLICATION,
            &format!("mixed_capacity_grant_{:06}", per_membership - 1),
            &member.handle,
        );
    assert_eq!(revision, per_membership as u64);
    assert_eq!(grant.unwrap().recipient, "r".repeat(512));
    let last_holder = format!("mixed-capacity-holder-{:02}", 199 / per_membership);
    let (grant, revision) = restored
        .service()
        .core
        .owner_grants()
        .inspect_owner_presentation_grant(
            "tenant-management",
            CONSUMER_APPLICATION,
            "mixed_capacity_grant_000199",
            &last_holder,
        );
    assert_eq!(revision, (199 % per_membership + 1) as u64);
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
        matches!(
            result,
            Err(ServiceError::ConsumerRefused {
                code: "registration-capacity-exhausted",
                ..
            })
        ),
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
        .core
        .client_authority()
        .grant(CONSUMER_CLIENT)
        .unwrap()
        .scopes[0]
        .clone();
    assert!(service.service().authorize(&consumer, &scope, NOW).is_ok());
    // The trusted recovery seam can cross the normal limit but not the hard one.
    service
        .commit_recovery(|owner| grow(owner, 0, 2_300))
        .await
        .unwrap();
    let bytes = service
        .service()
        .core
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
    assert_eq!(restarted.service().registry().application_count(), 2_302);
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
        .core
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
