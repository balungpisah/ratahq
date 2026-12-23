//! R8 Phase 7 authority-rows scale benchmark.
//!
//! Populates `N` persons (default `100_000`, configurable via `--persons <N>`) with memberships
//! and account bindings through [`PersistedService::commit`] on [`InMemoryStore`], then measures:
//! - Total persons and total persisted authority entity rows
//! - Per-command single-person staging & commit latency at `N/100` vs `N` (microseconds)
//! - Read-authority publication clone latency (nanoseconds)
//! - Cold [`PersistedService::start`] row load + MAC / set-digest verification time (milliseconds)
//! - Peak RSS (`VmHWM` from `/proc/self/status` on Linux)

use std::collections::BTreeSet;
use std::error::Error;
use std::hint::black_box;
use std::time::{Duration, Instant};

use ratahq_engine::OperatorPrincipal;
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    ContextualEvidenceCatalog, EvidenceCustodyMaterial, IdentityMembershipProvisioning,
    LocalGenesisApproval, PersistedService, ServiceConfig, custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store::{
    AuthoritySnapshotLimits, AuthoritySnapshotRead, InMemoryStore, ServiceStateStore,
};
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, AssuranceTierId, AttemptId, ConsequenceClass,
        CredentialReference, Environment, IntegrationCapabilityId, OperatorReference,
        PolicyVersion, QuotaClass, QuotaProfileId, ResidencyProfileId, TenantId, TenantKind,
        UnixSeconds,
    },
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, QuotaProfileWire, TenantRecord, TenantRecordWire,
    },
};

const OPERATOR: &str = "operator-scale-bench";
const ATTEMPT: &str = "attempt-scale-bench";
const TENANT: &str = "tenant-scale";
const APPLICATION: &str = "application-scale";
const CREDENTIAL: &str = "credential-scale";
const NOW: u64 = 1_750_000_000;
const DEFAULT_PERSONS: usize = 100_000;
const BATCH_SIZE: usize = 500;
const LATENCY_SAMPLES: usize = 15;
const CLONE_ITERATIONS: u64 = 100_000;

fn parse_persons_arg() -> Result<usize, Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut persons = DEFAULT_PERSONS;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--persons" => {
                let value = args
                    .next()
                    .ok_or("--persons requires a positive integer argument")?;
                persons = value.parse::<usize>()?;
                if persons < 100 {
                    return Err("--persons must be at least 100".into());
                }
            }
            other => {
                return Err(format!("unknown argument: {other} (supported: --persons <N>)").into());
            }
        }
    }
    Ok(persons)
}

fn display(name: &str) -> Result<DisplayMetadata, Box<dyn Error>> {
    Ok(DisplayMetadata::new(DisplayMetadataWire {
        display_name: name.to_owned(),
        description: String::new(),
    })?)
}

fn genesis_plan() -> Result<GenesisRegistryPlan, Box<dyn Error>> {
    let credential = CredentialReference::new(CREDENTIAL)?;
    let tenant = TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new(TENANT)?,
        kind: TenantKind::Ordinary,
        display: display("Scale Benchmark Tenant")?,
        accountable_operator: OperatorReference::new("operator-custodian")?,
        created_at: UnixSeconds(NOW - 100),
    })?;
    let quota_profile = QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new("quota-scale")?,
        ceilings: QuotaClass::ALL
            .into_iter()
            .map(|class| (class, 1_000))
            .collect(),
    })?;
    let application = ApplicationRecord::new(ApplicationRecordWire {
        application: ApplicationId::new(APPLICATION)?,
        owning_tenant: TenantId::new(TENANT)?,
        environment: Environment::Production,
        display: display("Scale Benchmark Application")?,
        verified_operator: OperatorReference::new("operator-custodian")?,
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: BTreeSet::from([IntegrationCapabilityId::new("registry-admin")?]),
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile,
        residency_profile: ResidencyProfileId::new("global")?,
        assurance_tier: AssuranceTierId::new("tier-one")?,
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([credential.clone()]),
        predecessor: None,
    })?;
    Ok(GenesisRegistryPlan::new(
        GenesisDeploymentId::new("deployment-scale-bench")?,
        GenesisIdentity::new("identity-scale-bench")?,
        tenant,
        application,
        credential,
        None,
        UnixSeconds(NOW + 10_000),
    )?)
}

fn service_config(plan: &GenesisRegistryPlan) -> Result<ServiceConfig, Box<dyn Error>> {
    Ok(ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR)?,
        instance_id: InstanceId::new("instance-scale-bench")?,
        local_genesis_approval: Some(LocalGenesisApproval::new(AttemptId::new(ATTEMPT)?, plan)?),
        handle_key: HandleDerivationKey::new("scale-bench-handle-key")?,
        custody: CustodyMaterial {
            history_cursor_secret: [4_u8; 32],
            state_binding: [5_u8; 32],
            evidence: EvidenceCustodyMaterial::default(),
            authority_integrity: Some([0xa1_u8; 32]),
            provider_client_secrets: Vec::new(),
        },
        contextual_evidence: ContextualEvidenceCatalog::default(),
    })
}

fn provisioning_for(index: usize) -> IdentityMembershipProvisioning {
    IdentityMembershipProvisioning {
        application: APPLICATION.to_owned(),
        tenant: TENANT.to_owned(),
        subject: format!("person-{index:07}"),
        participation_epoch: format!("epoch-{index:07}"),
        account_user: format!("user-{index:07}"),
    }
}

async fn populate_range(
    service: &mut PersistedService<InMemoryStore>,
    mut start: usize,
    end: usize,
) -> Result<(), Box<dyn Error>> {
    while start < end {
        let batch_end = (start + BATCH_SIZE).min(end);
        service
            .commit(|owner| {
                for index in start..batch_end {
                    owner.provision_identity_membership(provisioning_for(index))?;
                }
                Ok(())
            })
            .await?;
        start = batch_end;
    }
    Ok(())
}

/// Measure single-person staging & commit latency, skipping revisions divisible by 16 so the
/// dev-dependency `authority-shadow-oracle` full-table recomputation stride does not pollute
/// production per-command timing.
async fn measure_single_commits(
    service: &mut PersistedService<InMemoryStore>,
    next_index: &mut usize,
) -> Result<(Duration, Duration), Box<dyn Error>> {
    let mut samples = Vec::with_capacity(LATENCY_SAMPLES);
    while samples.len() < LATENCY_SAMPLES {
        let next_rev = service.revision().map_or(1, |r| r.0 + 1);
        let idx = *next_index;
        *next_index += 1;
        let started = Instant::now();
        service
            .commit(|owner| {
                owner.provision_identity_membership(provisioning_for(idx))?;
                Ok(())
            })
            .await?;
        let elapsed = started.elapsed();
        if !next_rev.is_multiple_of(16) {
            samples.push(elapsed);
        }
    }
    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    let p95 = samples[(samples.len() * 95) / 100];
    Ok((median, p95))
}

fn peak_rss_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kib = rest.split_whitespace().next()?;
            return kib.parse::<u64>().ok();
        }
    }
    None
}

async fn run() -> Result<(), Box<dyn Error>> {
    let persons = parse_persons_arg()?;
    let early_mark = (persons / 100).max(100);
    let plan = genesis_plan()?;
    let store = InMemoryStore::new_with_clock(NOW);
    let operator = OperatorPrincipal::new(OPERATOR)?;

    let mut service = PersistedService::start(service_config(&plan)?, store.clone()).await?;
    service
        .genesis(plan.clone(), AttemptId::new(ATTEMPT)?, UnixSeconds(NOW))
        .await?;

    let populate_started = Instant::now();
    populate_range(&mut service, 0, early_mark).await?;
    let mut next_index = early_mark;
    let (early_median, early_p95) = measure_single_commits(&mut service, &mut next_index).await?;

    if next_index < persons {
        populate_range(&mut service, next_index, persons).await?;
        next_index = persons;
    }
    let populate_elapsed = populate_started.elapsed();

    let (full_median, full_p95) = measure_single_commits(&mut service, &mut next_index).await?;
    let total_persons = next_index;

    // Measure read-authority publication clone latency.
    let reads = service.read_authority_handle();
    let clone_started = Instant::now();
    for _ in 0..CLONE_ITERATIONS {
        black_box(reads.read_authority());
    }
    let clone_ns = clone_started.elapsed().as_nanos() as f64 / CLONE_ITERATIONS as f64;

    // Count persisted authority entity rows.
    let entity_rows = match store
        .authority_snapshot(
            &operator,
            AuthoritySnapshotLimits {
                max_entity_rows: u64::MAX,
                max_token_rows: u64::MAX,
            },
        )
        .await?
    {
        AuthoritySnapshotRead::Complete(snapshot) => snapshot.entities.len(),
        other => return Err(format!("unexpected authority_snapshot result: {other:?}").into()),
    };

    drop(reads);
    drop(service);

    // Measure cold start-up row load + MAC & set-digest verification.
    let start_begin = Instant::now();
    let restarted = PersistedService::start(service_config(&plan)?, store).await?;
    let start_ms = start_begin.elapsed().as_secs_f64() * 1_000.0;
    let final_revision = restarted.revision().map_or(0, |r| r.0);

    let peak_rss_mib = peak_rss_kib().map(|kib| kib as f64 / 1024.0);

    println!("=== RataHQ Authority Scale Benchmark ===");
    println!("persons:                    {total_persons}");
    println!("authority_entity_rows:      {entity_rows}");
    println!("final_revision:             {final_revision}");
    println!(
        "populate_elapsed_s:         {:.2}",
        populate_elapsed.as_secs_f64()
    );
    println!(
        "commit_at_{early_mark}_persons_us:  median={:.1} p95={:.1}",
        early_median.as_secs_f64() * 1_000_000.0,
        early_p95.as_secs_f64() * 1_000_000.0
    );
    println!(
        "commit_at_{persons}_persons_us: median={:.1} p95={:.1}",
        full_median.as_secs_f64() * 1_000_000.0,
        full_p95.as_secs_f64() * 1_000_000.0
    );
    println!("read_authority_clone_ns:    {clone_ns:.1}");
    println!("cold_startup_verify_ms:     {start_ms:.2}");
    match peak_rss_mib {
        Some(mib) => println!("peak_rss_mib:               {mib:.1}"),
        None => println!("peak_rss_mib:               unavailable"),
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(run())
}
