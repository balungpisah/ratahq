//! Release-mode timing harness for the durable write path (R8 phase 5: the single staging path
//! of stage, change capture, integrity advance, store commit and install). Not part of any
//! binary.
//!
//! CI and the local static gate compile this opt-in configuration without running it.
//! Execute explicitly with:
//! `RUSTFLAGS="--cfg ratahq_write_path_profile" cargo test --release -p ratahq-service --lib \
//!  write_path_profile -- --nocapture`
//! Optional: `RATAHQ_PROFILE_TOKENS` (default 256) extra issued tokens and assertion replays in
//! client authority, `RATAHQ_PROFILE_ITERS` (default 300) timed typed-claim writes.

#![allow(clippy::unwrap_used, clippy::print_stdout)]

use ratahq_telemetry::Samples;
use std::time::Instant;

use ratahq_store::{InMemoryStore, SealedServiceSnapshot, SnapshotRevision};

use super::*;
use crate::{
    ManagementOnboardingCommand, SubmitTypedClaimCommand,
    client_auth::{CLIENT_ASSERTION_TYPE, ClientAssertionRequest, TokenEntropy},
    consumer::{TypedClaimRows, contribution_key},
    persistence::PersistedService,
    test_fixtures::*,
};

fn entropy(index: u64) -> TokenEntropy {
    let mut bytes = [7_u8; 32];
    bytes[..8].copy_from_slice(&index.to_le_bytes());
    TokenEntropy::from_csprng(bytes).unwrap()
}

async fn exchange(
    service: &mut PersistedService<InMemoryStore>,
    client: &str,
    kid: &str,
    seed: u8,
    jti: &str,
    index: u64,
) -> String {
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
        .unwrap()
        .access_token
}

/// Genesis, management authority, onboarding, a consumer token, `tokens` further exchanges.
pub(crate) async fn populated(tokens: u64) -> (PersistedService<InMemoryStore>, String) {
    let mut service = PersistedService::start(config(), InMemoryStore::new())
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
    let manager = exchange(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "manager-jti",
        1,
    )
    .await;
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: "write-path-onboard-consumer".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: CONSUMER_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    service
        .commit(|owner| {
            owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: "tenant-management".to_owned(),
                subject: "subject-profile".to_owned(),
                participation_epoch: "epoch-subject-profile".to_owned(),
                account_user: "account-subject-profile".to_owned(),
            })
        })
        .await
        .unwrap();
    let consumer = exchange(
        &mut service,
        CONSUMER_CLIENT,
        CONSUMER_KEY,
        CONSUMER_SEED,
        "consumer-jti",
        2,
    )
    .await;
    for index in 0..tokens {
        exchange(
            &mut service,
            CONSUMER_CLIENT,
            CONSUMER_KEY,
            CONSUMER_SEED,
            &format!("filler-jti-{index}"),
            1_000 + index,
        )
        .await;
    }
    (service, consumer)
}

fn claim_command(index: usize, subject_handle: &str) -> SubmitTypedClaimCommand {
    SubmitTypedClaimCommand {
        idempotency_key: format!("profile-claim-key-{index:08}"),
        created_at_unix_seconds: NOW,
        expected_participation_epoch: 1,
        claim: typed_claim(&format!("profile-claim-{index}"), subject_handle),
    }
}

fn run_claim(
    service: &mut RataHqService,
    token: &str,
    index: usize,
    subject_handle: &str,
) -> Result<crate::consumer::OperationView<crate::TypedClaimResult>, ServiceError> {
    let prepared =
        service
            .core
            .prepare_typed_claim(token, claim_command(index, subject_handle), NOW)?;
    let rows = TypedClaimRows {
        claim_key: contribution_key(prepared.workload(), &prepared.command().claim.claim_id),
        subject_key: contribution_key(
            prepared.workload(),
            &prepared.command().claim.envelope.subject,
        ),
        claim: None,
        first_subject_claim: None,
    };
    service.submit_typed_claim(prepared, rows, NOW)
}

#[tokio::test]
async fn write_path_profile() {
    let tokens = std::env::var("RATAHQ_PROFILE_TOKENS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(256);
    let iterations: usize = std::env::var("RATAHQ_PROFILE_ITERS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(300);
    let (mut persisted, consumer) = populated(tokens).await;
    let subject_handle = persisted
        .service()
        .identity()
        .pair_reserving_membership(
            &ratahq_engine::SubjectId::new("subject-profile").unwrap(),
            &ratahq_identity::domain::ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
        )
        .unwrap()
        .handle
        .as_str()
        .to_owned();

    // End-to-end persisted typed-claim writes against the in-memory store: stage, capture,
    // advance, one `commit_authority` and install, on the same growing state.
    let mut end_to_end = Samples::default();
    for index in 0..iterations {
        let started = Instant::now();
        persisted
            .submit_typed_claim(
                &consumer,
                claim_command(1_000_000 + index, &subject_handle),
                NOW,
            )
            .await
            .unwrap();
        end_to_end.push(started.elapsed());
    }

    // The in-memory steps of the same path in isolation, on the final state. Nothing is
    // committed or installed: each staged command is discarded, so live state stays fixed.
    let operator = config().operator;
    let revision = persisted.revision().unwrap();
    let candidate = SnapshotRevision(revision.0 + 1);
    let (mut command, mut capture, mut advance, mut gate) = (
        Samples::default(),
        Samples::default(),
        Samples::default(),
        Samples::default(),
    );
    let (mut entity_writes, mut head_bytes) = (0, 0);
    for index in 0..iterations {
        let started = Instant::now();
        let (_, mut components, _pending) = persisted
            .service_mut_for_profile()
            .stage_command(|owner| run_claim(owner, &consumer, index, &subject_handle))
            .unwrap();
        command.push(started.elapsed());

        let started = Instant::now();
        let core = &persisted.service().core;
        let scalars = components
            .client_auth
            .as_deref()
            .unwrap_or(core.client_authority())
            .head_scalars();
        let changes = crate::authority_rows::take_changes(
            &crate::authority_rows::ComponentBases::of(core),
            crate::authority_rows::WorkingComponents {
                identity: components.identity.as_mut(),
                registry: components.registry.as_mut(),
                client_auth: components.client_auth.as_mut(),
                owner_grants: components.owner_grants.as_mut(),
            },
        );
        capture.push(started.elapsed());

        let started = Instant::now();
        let staged = persisted
            .authority_shadow()
            .stage(
                core.custody(),
                &operator,
                candidate,
                crate::authority_rows::CommitInput { changes, scalars },
            )
            .unwrap();
        advance.push(started.elapsed());

        let started = Instant::now();
        let head = SealedServiceSnapshot {
            snapshot_bytes: staged.head_bytes().to_vec(),
        };
        let durable = staged.durable();
        let entities = durable.entity_writes();
        ratahq_store::check_authority_commit(&ratahq_store::AuthorityCommit {
            head: &head,
            expected: Some(revision),
            entities: &entities,
            token_inserts: durable.token_rows(),
            token_deletes: durable.token_deletes(),
            operation: None,
        })
        .unwrap();
        gate.push(started.elapsed());
        entity_writes = entities.len();
        head_bytes = head.snapshot_bytes.len();
    }

    println!(
        "state: tokens+replays filler={tokens}, typed-claim entity writes={entity_writes}, \
         head bytes={head_bytes}"
    );
    println!("typed-claim write, median (microseconds):");
    println!(
        "  end-to-end PersistedService, in-memory store  {:>9.1}",
        end_to_end.median_us()
    );
    println!(
        "  command on working copies (stage_command)     {:>9.1}",
        command.median_us()
    );
    println!(
        "  change capture (take_changes)                 {:>9.1}",
        capture.median_us()
    );
    println!(
        "  integrity advance and head (stage)            {:>9.1}",
        advance.median_us()
    );
    println!(
        "  store input gate (check_authority_commit)     {:>9.1}",
        gate.median_us()
    );
}
