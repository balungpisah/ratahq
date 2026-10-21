//! Release-mode timing harness for the durable write path. Not part of any binary.
//!
//! Compiled only on request, so it never runs (or is ignored) in ordinary test suites:
//! `RUSTFLAGS="--cfg ratahq_write_path_profile" cargo test --release -p ratahq-service --lib \
//!  write_path_profile -- --nocapture`
//! Optional: `RATAHQ_PROFILE_TOKENS` (default 256) extra issued tokens and assertion replays in
//! sealed client authority, `RATAHQ_PROFILE_ITERS` (default 300) timed typed-claim writes.

#![allow(clippy::unwrap_used, clippy::print_stdout)]

use std::time::{Duration, Instant};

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

#[derive(Default)]
struct Samples(Vec<Duration>);

impl Samples {
    fn push(&mut self, value: Duration) {
        self.0.push(value);
    }
    fn median_us(&self) -> f64 {
        let mut values = self.0.clone();
        values.sort();
        values
            .get(values.len() / 2)
            .map_or(0.0, |value| value.as_secs_f64() * 1e6)
    }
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
    let prepared = service.prepare_typed_claim(token, claim_command(index, subject_handle), NOW)?;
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

    // End-to-end persisted typed-claim writes against the in-memory store, alternating the
    // original staging path and the checkpoint-reusing path on the same growing state.
    let (mut end_to_end_reference, mut end_to_end_checkpoint) =
        (Samples::default(), Samples::default());
    for index in 0..iterations {
        let reference = index % 2 == 0;
        persisted.set_reference_staging(reference);
        let started = Instant::now();
        persisted
            .submit_typed_claim(
                &consumer,
                claim_command(1_000_000 + index, &subject_handle),
                NOW,
            )
            .await
            .unwrap();
        if reference {
            end_to_end_reference.push(started.elapsed());
        } else {
            end_to_end_checkpoint.push(started.elapsed());
        }
    }
    persisted.set_reference_staging(false);

    // A detached owned copy to time each staging step in isolation.
    let mut revision = persisted.revision().unwrap();
    let sealed = persisted.service().seal(revision).unwrap();
    let mut service = RataHqService::restore_sealed(config(), &sealed, revision).unwrap();
    let bytes = sealed.to_bytes().unwrap();
    if let Ok(path) = std::env::var("RATAHQ_PROFILE_SNAPSHOT_OUT") {
        std::fs::write(path, &bytes).unwrap();
    }
    println!(
        "state: tokens+replays filler={tokens}, snapshot_bytes={} identity={} sessions={} \
         decisions={} directory={} registry={} client_authority={}",
        bytes.len(),
        sealed.identity.snapshot.len(),
        sealed.sessions.snapshot.len(),
        sealed.decisions.snapshot.len(),
        sealed.directory.snapshot.len(),
        sealed.registry.snapshot.len(),
        sealed.client_authority.len(),
    );

    let (mut checkpoint_seal, mut command, mut candidate_seal, mut reinstall) = (
        Samples::default(),
        Samples::default(),
        Samples::default(),
        Samples::default(),
    );
    let (mut to_bytes, mut preflight, mut install) =
        (Samples::default(), Samples::default(), Samples::default());
    let mut last_candidate = None;
    for index in 0..iterations {
        let candidate_revision = SnapshotRevision(revision.0 + 1);
        let started = Instant::now();
        let checkpoint = service.seal(revision).unwrap();
        checkpoint_seal.push(started.elapsed());
        service.pending_operation = None;

        let started = Instant::now();
        run_claim(&mut service, &consumer, index, &subject_handle).unwrap();
        command.push(started.elapsed());

        let started = Instant::now();
        let candidate = service.seal(candidate_revision).unwrap();
        candidate_seal.push(started.elapsed());
        let records = service.client_auth.take_pending();
        let _pending = service.pending_operation.take();

        let started = Instant::now();
        service.reinstall_checkpoint(&checkpoint, revision).unwrap();
        reinstall.push(started.elapsed());

        let started = Instant::now();
        let stored = SealedServiceSnapshot {
            snapshot_bytes: candidate.to_bytes().unwrap(),
        };
        to_bytes.push(started.elapsed());
        let started = Instant::now();
        ratahq_store::check_sealed_service_snapshot(&stored).unwrap();
        for record in &records {
            ratahq_store::check_contribution_record(record).unwrap();
        }
        preflight.push(started.elapsed());

        let started = Instant::now();
        service
            .install_sealed_candidate(&candidate, candidate_revision)
            .unwrap();
        install.push(started.elapsed());
        revision = candidate_revision;
        last_candidate = Some(candidate);
    }

    // The checkpoint-reusing path on the same state: live memory is the decode of the last
    // installed candidate, which is therefore the checkpoint.
    let mut checkpoint = last_candidate.unwrap();
    let (mut staged, mut staged_to_bytes, mut staged_install) =
        (Samples::default(), Samples::default(), Samples::default());
    for index in iterations..2 * iterations {
        let candidate_revision = SnapshotRevision(revision.0 + 1);
        let started = Instant::now();
        let (_, staged_cmd, _) = service
            .stage_command_on_checkpoint(&mut checkpoint, candidate_revision, |owner| {
                run_claim(owner, &consumer, index, &subject_handle)
            })
            .unwrap();
        staged.push(started.elapsed());
        let started = Instant::now();
        drop(staged_cmd.candidate.to_bytes().unwrap());
        staged_to_bytes.push(started.elapsed());
        let started = Instant::now();
        let candidate = service
            .install_staged_candidate(staged_cmd, candidate_revision)
            .unwrap();
        staged_install.push(started.elapsed());
        revision = candidate_revision;
        checkpoint = candidate;
    }

    // Per-component seal and verified decode, on the final state.
    let custody = &service.custody;
    let component = |label: &str, seal: &mut dyn FnMut(), decode: &mut dyn FnMut()| {
        let (mut sealed_us, mut decoded_us) = (Samples::default(), Samples::default());
        for _ in 0..50 {
            let started = Instant::now();
            seal();
            sealed_us.push(started.elapsed());
            let started = Instant::now();
            decode();
            decoded_us.push(started.elapsed());
        }
        println!(
            "component {label:<17} seal {:>8.1} us   verified decode {:>8.1} us",
            sealed_us.median_us(),
            decoded_us.median_us()
        );
    };
    let sealed = service.seal(revision).unwrap();
    component(
        "identity",
        &mut || drop(service.identity.seal(custody.identity_snapshot()).unwrap()),
        &mut || {
            drop(
                IdentityRegister::restore_sealed(
                    &sealed.identity,
                    &ratahq_identity::snapshot::SnapshotVerifyingKey::from_configured_hex(
                        &custody.identity_snapshot().verification_key_hex(),
                    )
                    .unwrap(),
                )
                .unwrap(),
            )
        },
    );
    component(
        "sessions",
        &mut || drop(service.sessions.seal(custody.authn_snapshot()).unwrap()),
        &mut || {
            drop(
                SessionAuthority::restore_sealed(
                    &sealed.sessions,
                    &ratahq_authn::authority_snapshot::AuthoritySnapshotVerifyingKey::from_configured_hex(
                        &custody.authn_snapshot().verification_key_hex(),
                    )
                    .unwrap(),
                )
                .unwrap(),
            )
        },
    );
    component(
        "decisions",
        &mut || drop(service.pdp.seal(custody.authz_snapshot()).unwrap()),
        &mut || {
            drop(
                PolicyDecisionPoint::restore_sealed(
                    &sealed.decisions,
                    &ratahq_authz::snapshot::SnapshotVerifyingKey::from_configured_hex(
                        &custody.authz_snapshot().verification_key_hex(),
                    )
                    .unwrap(),
                )
                .unwrap(),
            )
        },
    );
    component(
        "registry",
        &mut || drop(service.registry.seal(custody.registry_snapshot()).unwrap()),
        &mut || {
            drop(
                ApplicationRegistry::restore_sealed(
                    &sealed.registry,
                    &custody.registry_verifying().unwrap(),
                )
                .unwrap(),
            )
        },
    );
    component(
        "client_authority",
        &mut || drop(serde_json::to_vec(&service.client_auth.snapshot()).unwrap()),
        &mut || drop(restore_client_authority(&sealed.client_authority).unwrap()),
    );
    component(
        "composite binding",
        &mut || {
            drop(
                custody
                    .directory_snapshot()
                    .sign_message(&composite_binding_message(
                        &sealed.identity.snapshot,
                        &sealed.sessions.snapshot,
                        &sealed.decisions.snapshot,
                        &sealed.directory.snapshot,
                        &sealed.registry.snapshot,
                        &sealed.client_authority,
                        revision,
                    )),
            )
        },
        &mut || {
            custody
                .directory_verifying()
                .unwrap()
                .verify_message(
                    &composite_binding_message(
                        &sealed.identity.snapshot,
                        &sealed.sessions.snapshot,
                        &sealed.decisions.snapshot,
                        &sealed.directory.snapshot,
                        &sealed.registry.snapshot,
                        &sealed.client_authority,
                        sealed.revision,
                    ),
                    &sealed.binding_signature_hex,
                )
                .unwrap()
        },
    );

    let staged_total = checkpoint_seal.median_us()
        + command.median_us()
        + candidate_seal.median_us()
        + reinstall.median_us()
        + to_bytes.median_us()
        + preflight.median_us()
        + install.median_us();
    println!("typed-claim write, median (microseconds):");
    println!(
        "  end-to-end PersistedService, in-memory store: original path {:>9.1}, checkpoint path {:>9.1}",
        end_to_end_reference.median_us(),
        end_to_end_checkpoint.median_us()
    );
    println!("original staging path:");
    println!(
        "  checkpoint seal                               {:>9.1}",
        checkpoint_seal.median_us()
    );
    println!(
        "  command                                       {:>9.1}",
        command.median_us()
    );
    println!(
        "  candidate seal                                {:>9.1}",
        candidate_seal.median_us()
    );
    println!(
        "  checkpoint reinstall (verify+decode)          {:>9.1}",
        reinstall.median_us()
    );
    println!(
        "  to_bytes                                      {:>9.1}",
        to_bytes.median_us()
    );
    println!(
        "  publication preflight                         {:>9.1}",
        preflight.median_us()
    );
    println!(
        "  candidate install (verify+decode)             {:>9.1}",
        install.median_us()
    );
    println!("  sum of staged steps                           {staged_total:>9.1}");
    let checkpoint_total =
        staged.median_us() + staged_to_bytes.median_us() + staged_install.median_us();
    println!("checkpoint staging path:");
    println!(
        "  stage (copies + command + one seal)           {:>9.1}",
        staged.median_us()
    );
    println!(
        "  to_bytes                                      {:>9.1}",
        staged_to_bytes.median_us()
    );
    println!(
        "  install changed components                    {:>9.1}",
        staged_install.median_us()
    );
    println!("  sum of staged steps                           {checkpoint_total:>9.1}");
}
