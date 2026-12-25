//! Trusted offline/operator subcommands for `ratahq-api`.
//!
//! These commands expose no HTTP surface. Each performs one custody-gated, durable action
//! against the same PostgreSQL store the served process uses, then prints a bounded JSON
//! receipt to stdout. Every input file is a bounded (≤ [`OPERATOR_INPUT_MAX_BYTES`]) JSON file with
//! unknown fields refused; every refusal exits nonzero and writes detail to stderr. These
//! commands never mint authority, never bypass the Section 6 gates, and never sign under a key
//! the declared custody does not hold.
//!
//! # Commands
//!
//! | Command | Action |
//! | --- | --- |
//! | `ratahq-api evidence admit --file bundle.json` | Admit a signed Phase 2 evidence bundle through `EvidenceIntake::admit_record`, the path the public evidence routes use, under the configured trusted signers. |
//! | `ratahq-api evidence transition --file transitions.json` | Submit signed lifecycle transitions (including erasure) through `EvidenceIntake::submit_transition`, the path the public evidence routes use. |
//! | `ratahq-api evidence retention --file query.json` | Check retention under the command lock. Opening the ledger can finish a pending erasure. |
//! | `ratahq-api grouping sign --file content.json` | Sign a `RoomInfluenceGroupingContent` under the tenant's custody governor seed and emit the POST-ready wire (the request body's `grouping` field). |
//! | `ratahq-api trust-release sign --file content.json` | Check a `TrustReleaseContent` (the engine's parameter admission plus the release bounds), sign it under the tenant's custody governor seed and emit the wire for the runtime catalog's `contextual_evidence.trust_releases`. |
//! | `ratahq-api roster publish --file roster.json` | Resolve a roster's entries through the live identity register (tenant-checked), sign under custody, publish durably. |
//! | `ratahq-api membership invite --file invite.json` | DEVELOPMENT BUILDS ONLY (`dev-identity`): issue or replace one membership's first-binding invitation, printed once. Release builds refuse: applications issue invitations through `POST /api/v1/memberships/{handle}/invitations`. |
//! | `ratahq-api operator-access renew` | Give the operator's own client one more year, in the last 60 days before its access ends. No route does this. Takes no input file. |
//! | `ratahq-api membership transition --file transition.json` | Apply one operator membership lifecycle transition (never `leave` or `close-termination`, which are subject actions) through the sealed service commit path. The file names as `actor` who decided it. |
//! | `ratahq-api removals init` | Create the removals list at the configured `removals_file` from the departures and erasures the database holds. An existing list is never replaced. |

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};

use ed25519_dalek::{Signer, SigningKey};
use ratahq_engine::SubjectId;
use ratahq_service::{
    CANONICAL_CONTINUITY_ROSTER_SCHEMA, CanonicalContinuityRosterContent,
    CanonicalContinuityRosterWire, ContinuityEntry, ControlGroupId, DeliveryOutcome,
    DurableEvidenceLedger, EvidenceIntake, EvidenceKeyRegistry, EvidenceProvenance,
    EvidenceRecordRef, EvidenceRecordSubmission, EvidenceRetentionPolicy, EvidenceSigner,
    MAX_CONTINUITY_ENTRIES, MAX_GROUP_IDENTIFIER_BYTES, MAX_ROOM_PARTICIPANTS, MembershipHandle,
    PersistedRecord, PersistedService, ProtectedContentReference, RecordAuthorityDeclaration,
    RoomInfluenceGrouping, RoomInfluenceGroupingContent, ServiceConfig, TransitionSubmission,
    TrustRelease, TrustReleaseContent, publish_continuity_roster,
};
use ratahq_store::{EvidenceV2Store, Store};
use ratahq_store_postgres::{PostgresStore, ProcessLock};
use ratahq_tenancy::{
    GenesisRegistryPlan,
    domain::{AttemptId, UnixSeconds},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{
    runtime_config::LoadedRuntime,
    seed::{SeedRoster, sha256_prefixed},
};

/// Every operator input file is bounded the same way the seed file is: a missing, unreadable,
/// non-file, or oversize input refuses before any parse.
pub(crate) const OPERATOR_INPUT_MAX_BYTES: u64 = 1_048_576;
/// A bundle is a batch admission; the bound keeps one process invocation from spending its
/// lifetime inside one ledger while still covering any realistic single delivery.
const MAX_BUNDLE_RECORDS: usize = 1_024;
const MAX_BUNDLE_TRANSITIONS: usize = 1_024;
/// Bound on the readiness audit `serve` runs too: connectivity, migrations, privilege shape.
const READINESS_AUDIT_TIMEOUT: Duration = Duration::from_secs(10);
/// `reason_class` is recorded verbatim on the identity journal; bound it so one input cannot
/// grow one journal entry without limit.
const MAX_REASON_CLASS_BYTES: usize = 512;

pub(crate) const OPERATOR_USAGE: &str = "trusted offline commands:\n  ratahq-api evidence admit --file <bundle.json>\n  ratahq-api evidence transition --file <transitions.json>\n  ratahq-api evidence retention --file <query.json>\n  ratahq-api grouping sign --file <content.json>\n  ratahq-api trust-release sign --file <content.json>\n  ratahq-api roster publish --file <roster.json>\n  ratahq-api membership transition --file <transition.json>\n  ratahq-api membership invite --file <invite.json>\n  ratahq-api removals init\n  ratahq-api operator-access renew";

/// One parsed operator invocation. `main::parse_mode` recognizes the leading tokens and hands
/// the whole argument vector here; only `parse` knows the subcommand grammar.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum OperatorCommand {
    EvidenceAdmit(PathBuf),
    EvidenceTransition(PathBuf),
    EvidenceRetention(PathBuf),
    GroupingSign(PathBuf),
    TrustReleaseSign(PathBuf),
    RosterPublish(PathBuf),
    MembershipTransition(PathBuf),
    MembershipInvite(PathBuf),
    RemovalsInit,
    OperatorAccessRenew,
    Help,
}

/// Parse the operator command surface. `arguments` is the process argument vector minus the
/// executable name; `parse_mode` calls here only when `arguments[0]` is one of the
/// top-level words below. The grammar is `<top> <subcommand> --file <path>`; only
/// `operator-access renew` reads no file.
pub(crate) fn parse(arguments: &[String]) -> Result<OperatorCommand, &'static str> {
    fn file_only(rest: &[String]) -> Result<PathBuf, &'static str> {
        match rest {
            [flag, path] if flag == "--file" => Ok(PathBuf::from(path)),
            _ => Err(OPERATOR_USAGE),
        }
    }
    fn helpish(rest: &[String]) -> bool {
        rest.is_empty()
            || rest
                .iter()
                .all(|argument| argument == "--help" || argument == "help")
    }
    match arguments {
        [top, rest @ ..] if top == "evidence" => match rest {
            [sub, tail @ ..] if sub == "admit" => {
                file_only(tail).map(OperatorCommand::EvidenceAdmit)
            }
            [sub, tail @ ..] if sub == "transition" => {
                file_only(tail).map(OperatorCommand::EvidenceTransition)
            }
            [sub, tail @ ..] if sub == "retention" => {
                file_only(tail).map(OperatorCommand::EvidenceRetention)
            }
            _ if helpish(rest) => Ok(OperatorCommand::Help),
            _ => Err(OPERATOR_USAGE),
        },
        [top, rest @ ..] if top == "grouping" => match rest {
            [sub, tail @ ..] if sub == "sign" => file_only(tail).map(OperatorCommand::GroupingSign),
            _ if helpish(rest) => Ok(OperatorCommand::Help),
            _ => Err(OPERATOR_USAGE),
        },
        [top, rest @ ..] if top == "trust-release" => match rest {
            [sub, tail @ ..] if sub == "sign" => {
                file_only(tail).map(OperatorCommand::TrustReleaseSign)
            }
            _ if helpish(rest) => Ok(OperatorCommand::Help),
            _ => Err(OPERATOR_USAGE),
        },
        [top, rest @ ..] if top == "roster" => match rest {
            [sub, tail @ ..] if sub == "publish" => {
                file_only(tail).map(OperatorCommand::RosterPublish)
            }
            _ if helpish(rest) => Ok(OperatorCommand::Help),
            _ => Err(OPERATOR_USAGE),
        },
        [top, rest @ ..] if top == "membership" => match rest {
            [sub, tail @ ..] if sub == "transition" => {
                file_only(tail).map(OperatorCommand::MembershipTransition)
            }
            [sub, tail @ ..] if sub == "invite" => {
                file_only(tail).map(OperatorCommand::MembershipInvite)
            }
            _ if helpish(rest) => Ok(OperatorCommand::Help),
            _ => Err(OPERATOR_USAGE),
        },
        [top, rest @ ..] if top == "removals" => match rest {
            [sub] if sub == "init" => Ok(OperatorCommand::RemovalsInit),
            _ if helpish(rest) => Ok(OperatorCommand::Help),
            _ => Err(OPERATOR_USAGE),
        },
        [top, rest @ ..] if top == "operator-access" => match rest {
            [sub] if sub == "renew" => Ok(OperatorCommand::OperatorAccessRenew),
            _ if helpish(rest) => Ok(OperatorCommand::Help),
            _ => Err(OPERATOR_USAGE),
        },
        _ => Err(OPERATOR_USAGE),
    }
}

/// Execute one parsed operator command. Diagnostics carry the same text to stderr and in the
/// returned detail, so `main::run` only collapses this to its static refusal shape.
pub(crate) async fn run(runtime: LoadedRuntime, command: OperatorCommand) -> Result<(), String> {
    match command {
        OperatorCommand::EvidenceAdmit(path) => evidence_admit(runtime, &path).await,
        OperatorCommand::EvidenceTransition(path) => evidence_transition(runtime, &path).await,
        OperatorCommand::EvidenceRetention(path) => evidence_retention(runtime, &path).await,
        OperatorCommand::GroupingSign(path) => grouping_sign(&runtime, &path).await,
        OperatorCommand::TrustReleaseSign(path) => trust_release_sign(&runtime, &path),
        OperatorCommand::RosterPublish(path) => roster_publish(runtime, &path).await,
        OperatorCommand::MembershipTransition(path) => membership_transition(runtime, &path).await,
        OperatorCommand::OperatorAccessRenew => operator_access_renew(runtime).await,
        OperatorCommand::MembershipInvite(path) => membership_invite(runtime, &path).await,
        OperatorCommand::RemovalsInit => removals_init(runtime).await,
        OperatorCommand::Help => Ok(()),
    }
}

/// Read one bounded JSON file into `T`. Every failure collapses to one refusal: the operator
/// gets `is missing or too large` vs `is invalid`, which is all the diagnosis a bounded file
/// can support without leaking structure.
fn read_input<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    use std::io::Read as _;
    let file =
        std::fs::File::open(path).map_err(|_| "operator input file cannot be read".to_owned())?;
    if !file
        .metadata()
        .map(|metadata| metadata.is_file())
        .unwrap_or(false)
    {
        return Err("operator input file is missing or too large".to_owned());
    }
    let mut bytes = Vec::new();
    file.take(OPERATOR_INPUT_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "operator input file cannot be read".to_owned())?;
    if bytes.len() as u64 > OPERATOR_INPUT_MAX_BYTES {
        return Err("operator input file is missing or too large".to_owned());
    }
    serde_json::from_slice(&bytes).map_err(|_| "operator input file is invalid".to_owned())
}

/// Print one pretty JSON receipt. An unencodable receipt refuses rather than printing
/// partial output.
fn print_receipt(receipt: Value) -> Result<(), String> {
    let output = serde_json::to_string_pretty(&receipt)
        .map_err(|_| "operator receipt encoding failed".to_owned())?;
    println!("{output}");
    Ok(())
}

/// Connect to the runtime database and run the same one-time readiness audit `serve` and
/// `seed` perform before any write: connectivity, migration state, least-privilege shape.
async fn connect_checked_store(database_url: &str) -> Result<PostgresStore, String> {
    let store = PostgresStore::connect_runtime(database_url)
        .await
        .map_err(|_| "runtime database connection or migration verification failed".to_owned())?;
    tokio::time::timeout(READINESS_AUDIT_TIMEOUT, store.check_runtime_readiness())
        .await
        .map_err(|_| "runtime database readiness verification timed out".to_owned())?
        .map_err(|_| "runtime database readiness verification failed".to_owned())?;
    Ok(store)
}

/// Start the durable service for one command and settle its removals list, exactly as `serve`
/// does before it answers anybody. A restored database can lack departures and erasures; what a
/// command wrote on top of it could stand in their way, so every command that writes opens the
/// database here. The process lock is held as long as the returned value lives; the store clone
/// reaches the evidence tables without a second pool.
pub(crate) async fn open_started_service(runtime: LoadedRuntime) -> Result<StartedService, String> {
    let removals = runtime.removals_file.clone();
    let mut started = open_unsettled_service(runtime).await?;
    settle(&mut started.service, removals.as_deref()).await?;
    Ok(started)
}

/// [`open_started_service`] before its removals list is settled, for `removals init` alone.
async fn open_unsettled_service(runtime: LoadedRuntime) -> Result<StartedService, String> {
    let store = connect_checked_store(&runtime.database_url).await?;
    let lock = command_lock(&runtime).await?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "system clock is before the Unix epoch".to_owned())?
        .as_secs();
    let service = start_service(
        runtime.service_config,
        (runtime.genesis_plan, runtime.genesis_attempt),
        runtime.removals_file.as_deref(),
        store.clone(),
        now,
    )
    .await?;
    Ok(StartedService {
        service,
        store,
        _lock: lock,
    })
}

async fn start_service<S: Store + 'static>(
    config: ServiceConfig,
    (plan, attempt): (GenesisRegistryPlan, AttemptId),
    removals: Option<&Path>,
    store: S,
    now: u64,
) -> Result<PersistedService<S>, String> {
    let mut service = PersistedService::start(config, store)
        .await
        .map_err(|_| "durable service restore failed".to_owned())?;
    if let Some(path) = removals {
        service
            .begin_removals(path)
            .map_err(|error| error.to_string())?;
    }
    service
        .genesis(plan, attempt, UnixSeconds(now))
        .await
        .map_err(|_| "durable genesis failed".to_owned())?;
    Ok(service)
}

async fn settle<S: Store + 'static>(
    service: &mut PersistedService<S>,
    removals: Option<&Path>,
) -> Result<(), String> {
    if let Some(path) = removals {
        service
            .settle_removals(path)
            .await
            .map_err(|error| crate::removals_refused(error).to_owned())?;
    }
    Ok(())
}

pub(crate) struct StartedService {
    pub(crate) service: PersistedService<PostgresStore>,
    pub(crate) store: PostgresStore,
    _lock: ProcessLock,
}

/// Refuse a command that writes while another process serves or writes the same records.
async fn command_lock(runtime: &LoadedRuntime) -> Result<ProcessLock, String> {
    crate::take_process_lock(
        &runtime.database_url,
        &runtime.service_config.operator,
        crate::PROCESS_LOCK_COMMAND_WAIT,
    )
    .await
    .map_err(str::to_owned)
}

/// Build the `EvidenceKeyRegistry` for one process invocation the same way
/// `ContextualEvidence::establish` builds the served one: the explicit attestation secret, the
/// evidence master for tenants without an explicit entry, the explicit governor keys, and every
/// declared trusted signer. Neither an attestation secret nor a master refuses when
/// `require_attestation` holds, because every ledger mutation MACs its entry and a keyless
/// mutation is a defect, not a mode.
fn evidence_key_registry(
    custody: &ratahq_service::EvidenceCustodyMaterial,
    catalog: &ratahq_service::ContextualEvidenceCatalog,
    require_attestation: bool,
) -> Result<EvidenceKeyRegistry, String> {
    let mut keys = custody
        .key_registry()
        .map_err(|_| "custody evidence keys are refused".to_owned())?;
    if require_attestation && !keys.has_attestation_secret() {
        return Err("evidence custody has no attestation secret".to_owned());
    }
    for signer in &catalog.trusted_signers {
        let verifying = decode_verifying_key(&signer.verifying_key_hex)?;
        keys.establish_signer(
            signer.tenant_id.clone(),
            signer.actor_handle.clone(),
            verifying,
        )
        .map_err(|_| "trusted evidence signer is refused".to_owned())?;
    }
    Ok(keys)
}

/// Hex ed25519 verifying key, exactly 64 ASCII hex characters, as trusted-signer config
/// expresses it. Non-hex or mistimed input refuses before it can become an identity.
fn decode_verifying_key(value: &str) -> Result<[u8; 32], String> {
    const INVALID: &str = "trusted signer verifying key is invalid";
    let bytes = value.as_bytes();
    if bytes.len() != 64 || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return Err(INVALID.to_owned());
    }
    let mut key = [0u8; 32];
    for (index, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16)
            .map_err(|_| INVALID.to_owned())?;
    }
    Ok(key)
}

// --------------------------------------------------------------------------
// evidence admit / transition / retention
// --------------------------------------------------------------------------

/// One bundle file: a tenant partition identity plus the signed records to admit into it.
/// `tenant_id` is a string here because the tenant check is the typed partition the ledger
/// enforces on every admission; the file-level value only picks that partition.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EvidenceBundleFile {
    tenant_id: String,
    records: Vec<EvidenceBundleRecord>,
}

/// One signed record admission. `EvidenceSubmission` deliberately does not deserialize, so
/// this mirrors its field classes exactly: propagated provenance, empty purposes, and
/// unbounded collections are refused inside `admit`, while shape/unknown-field refusal is
/// refused here.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EvidenceBundleRecord {
    signature_hex: String,
    provenance: EvidenceProvenance,
    authority: RecordAuthorityDeclaration,
    protected_references: Vec<ProtectedContentReference>,
    retention: EvidenceRetentionPolicy,
    record: PersistedRecord,
}

async fn evidence_admit(runtime: LoadedRuntime, path: &Path) -> Result<(), String> {
    let bundle: EvidenceBundleFile = read_input(path)?;
    if bundle.records.is_empty() || bundle.records.len() > MAX_BUNDLE_RECORDS {
        return Err("evidence bundle record count is out of bounds".to_owned());
    }
    let started = open_started_service(runtime).await?;
    let (intake, tenant) =
        operator_evidence_intake(&started.service, &bundle.tenant_id, "bundle").await?;
    let mut rows = Vec::with_capacity(bundle.records.len());
    for (index, record) in bundle.records.into_iter().enumerate() {
        let (outcome, reference) = admit_bundle_record(&intake, &tenant, record)
            .await
            .map_err(|detail| format!("evidence bundle record {index}: {detail}"))?;
        rows.push(serde_json::json!({
            "index": index,
            "outcome": outcome,
            "record": reference,
        }));
    }
    print_receipt(serde_json::json!({
        "tenant_id": bundle.tenant_id,
        "records": rows,
    }))
}

/// Submit one bundle record through the shared intake as a trusted operator signer.
async fn admit_bundle_record<S: EvidenceV2Store + 'static>(
    intake: &EvidenceIntake<S>,
    tenant: &ratahq_tenancy::domain::TenantId,
    record: EvidenceBundleRecord,
) -> Result<(&'static str, Value), String> {
    let receipt = intake
        .admit_record(
            tenant,
            EvidenceRecordSubmission {
                record: record.record,
                signature_hex: record.signature_hex,
                provenance: record.provenance,
                authority: record.authority,
                protected_references: record.protected_references,
                retention: record.retention,
            },
            &EvidenceSigner::TrustedActor,
        )
        .await
        .map_err(|error| format!("{error}"))?;
    let outcome = match receipt.outcome {
        DeliveryOutcome::Accepted => "accepted",
        DeliveryOutcome::DuplicateDelivery => "duplicate-delivery",
    };
    let reference = serde_json::to_value(&receipt.record)
        .map_err(|_| "record reference does not encode".to_owned())?;
    Ok((outcome, reference))
}

/// The intake of the started service, the same one the public evidence routes submit through.
/// The tenant's ledger is opened before any submission so an unopenable ledger refuses with one
/// message.
async fn operator_evidence_intake<S: Store + 'static>(
    service: &PersistedService<S>,
    tenant_id: &str,
    input: &str,
) -> Result<
    (
        std::sync::Arc<EvidenceIntake<S>>,
        ratahq_tenancy::domain::TenantId,
    ),
    String,
> {
    let intake = service.evidence_intake();
    if !intake.is_configured() {
        return Err("evidence custody has no attestation secret".to_owned());
    }
    let tenant = ratahq_tenancy::domain::TenantId::new(tenant_id.to_owned())
        .map_err(|_| format!("evidence {input} tenant id is invalid"))?;
    intake
        .prepare_tenant(&tenant)
        .await
        .map_err(|_| "evidence ledger open refused".to_owned())?;
    Ok((intake, tenant))
}

/// One transition bundle file: signed lifecycle transitions for one tenant partition.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TransitionBundleFile {
    tenant_id: String,
    transitions: Vec<TransitionBundleEntry>,
}

/// `TransitionSubmission` does not deserialize; this mirrors its three fields.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TransitionBundleEntry {
    signature_hex: String,
    provenance: EvidenceProvenance,
    wire: ratahq_service::EvidenceLifecycleTransitionWire,
}

async fn evidence_transition(runtime: LoadedRuntime, path: &Path) -> Result<(), String> {
    let bundle: TransitionBundleFile = read_input(path)?;
    if bundle.transitions.is_empty() || bundle.transitions.len() > MAX_BUNDLE_TRANSITIONS {
        return Err("evidence transition count is out of bounds".to_owned());
    }
    let started = open_started_service(runtime).await?;
    print_receipt(submit_transitions(&started.service, bundle).await?)
}

/// Submit every transition of one bundle in order and return the receipt.
async fn submit_transitions<S: Store + 'static>(
    service: &PersistedService<S>,
    bundle: TransitionBundleFile,
) -> Result<Value, String> {
    let (intake, tenant) =
        operator_evidence_intake(service, &bundle.tenant_id, "transition").await?;
    let mut rows = Vec::with_capacity(bundle.transitions.len());
    for (index, entry) in bundle.transitions.into_iter().enumerate() {
        let receipt = intake
            .submit_transition(
                &tenant,
                TransitionSubmission {
                    wire: entry.wire,
                    signature_hex: entry.signature_hex,
                    provenance: entry.provenance,
                },
                &EvidenceSigner::TrustedActor,
            )
            .await
            .map_err(|error| format!("evidence transition {index}: {error}"))?;
        rows.push(serde_json::json!({
            "index": index,
            "transition_id": receipt.transition_id.as_str(),
            "status": receipt.lifecycle_status,
        }));
    }
    Ok(serde_json::json!({
        "tenant_id": bundle.tenant_id,
        "transitions": rows,
    }))
}

/// Create the removals list for a database that already has a history. Creating it says that no
/// older list exists: removals that only a lost list knew stay unknown.
async fn removals_init(runtime: LoadedRuntime) -> Result<(), String> {
    let path = runtime
        .removals_file
        .clone()
        .ok_or_else(|| "removals_file is not configured".to_owned())?;
    if path.exists() {
        return Err("a removals list already exists at this path".to_owned());
    }
    let mut started = open_unsettled_service(runtime).await?;
    let service = &mut started.service;
    // Opening a database that never held anything already created it.
    if !path.exists() {
        service
            .create_removals(&path)
            .map_err(|error| error.to_string())?;
    }
    let settled = service
        .settle_removals(&path)
        .await
        .map_err(|error| error.to_string())?;
    print_receipt(serde_json::json!({ "listed": settled.listed }))
}

/// One retention disposition query: a tenant partition plus the record reference to look up.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RetentionQueryFile {
    tenant_id: String,
    record: EvidenceRecordRef,
}

/// Retention may finish an erasure, but it never initializes an operator.
async fn restore_for_retention<S: Store + 'static>(
    config: ServiceConfig,
    store: S,
    removals: Option<&Path>,
) -> Result<PersistedService<S>, String> {
    let mut service = PersistedService::start(config, store)
        .await
        .map_err(|_| "durable service restore failed".to_owned())?;
    if service.revision().is_none() || service.service().registry().requires_genesis() {
        return Err("retention requires an existing database with completed genesis".to_owned());
    }
    settle(&mut service, removals).await?;
    Ok(service)
}

async fn evidence_retention(runtime: LoadedRuntime, path: &Path) -> Result<(), String> {
    let query: RetentionQueryFile = read_input(path)?;
    let keys = evidence_key_registry(
        &runtime.service_config.custody.evidence,
        &runtime.service_config.contextual_evidence,
        true,
    )?;
    let tenant = ratahq_tenancy::domain::TenantId::new(query.tenant_id.clone())
        .map_err(|_| "retention query tenant id is invalid".to_owned())?;
    // Opening the ledger can complete an interrupted erasure. Keep the command
    // lock through the query and settle any completion before reporting success.
    let store = connect_checked_store(&runtime.database_url).await?;
    let _lock = command_lock(&runtime).await?;
    let removals = runtime.removals_file.as_deref();
    let mut service =
        restore_for_retention(runtime.service_config, store.clone(), removals).await?;
    let ledger =
        DurableEvidenceLedger::open(store, keys, tenant, ratahq_service::system_evidence_clock())
            .await
            .map_err(|_| "evidence ledger open refused".to_owned())?;
    settle(&mut service, removals).await?;
    let disposition = ledger
        .retention_disposition(&query.record)
        .await
        .map_err(|error| format!("{error}"))?;
    print_receipt(serde_json::json!({
        "tenant_id": query.tenant_id,
        "record": query.record,
        "disposition": disposition,
    }))
}

// --------------------------------------------------------------------------
// grouping sign
// --------------------------------------------------------------------------

/// A group identifier is the served shape's own rule: nonempty, ≤
/// [`MAX_GROUP_IDENTIFIER_BYTES`], ASCII alphanumeric plus `-`, `_`, `.`, `:`. Pre-signing
/// validation refuses a grouping the served side could never accept, so a signed artifact is
/// always serviceable.
fn valid_group_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_GROUP_IDENTIFIER_BYTES
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
}

/// Mirror of `RoomInfluenceGrouping::validate_shape` applied to the content alone, so the
/// signature is only ever placed over content that would pass served admission.
fn check_grouping_content(content: &RoomInfluenceGroupingContent) -> Result<(), String> {
    if content.projection_epoch == 0
        || content.frozen_at_unix_seconds == 0
        || content.entries.is_empty()
        || content.entries.len() > MAX_ROOM_PARTICIPANTS
    {
        return Err("grouping content is out of bounds".to_owned());
    }
    let mut handles = BTreeSet::new();
    for entry in &content.entries {
        if !handles.insert(entry.membership_handle.as_str())
            || !valid_group_identifier(&entry.principal_group_id)
            || !valid_group_identifier(&entry.reciprocal_group_id)
        {
            return Err("grouping entries are invalid".to_owned());
        }
    }
    Ok(())
}

/// Refuse signing a grouping for a room the governed catalog does not declare. The contract
/// is governed-room-only: a signed grouping for an undeclared (application, room) — including
/// any grouping at all under a catalog with no rooms — is guaranteed-refused at serving, so
/// signing one here would mint an artifact with no admissible use.
fn check_grouping_room_declared(
    catalog: &ratahq_service::ContextualEvidenceCatalog,
    content: &RoomInfluenceGroupingContent,
) -> Result<(), String> {
    let declared = catalog.rooms.iter().any(|served| {
        served.declaration.application_id.as_str() == content.application_id.as_str()
            && served.declaration.room_id.as_str() == content.room_id.as_str()
    });
    if declared {
        Ok(())
    } else {
        Err("grouping names no room declared in the governed catalog".to_owned())
    }
}

/// Sign one `RoomInfluenceGroupingContent` under the custody governor seed for
/// `content.tenant_id`. No store access: the only authority needed is the seed, and finding
/// none refuses rather than searching for any other signing path.
async fn grouping_sign(runtime: &LoadedRuntime, path: &Path) -> Result<(), String> {
    let content: RoomInfluenceGroupingContent = read_input(path)?;
    check_grouping_content(&content)?;
    check_grouping_room_declared(&runtime.service_config.contextual_evidence, &content)?;
    let seed = runtime
        .service_config
        .custody
        .evidence
        .governor_seed(&content.tenant_id)
        .ok_or_else(|| "grouping tenant has no governor seed in custody".to_owned())?;
    let signing = SigningKey::from_bytes(&seed);
    let content_bytes =
        serde_json::to_vec(&content).map_err(|_| "grouping content does not encode".to_owned())?;
    let signature = signing.sign(&content_bytes).to_bytes();
    let grouping = RoomInfluenceGrouping {
        schema_version: ratahq_service::ROOM_INFLUENCE_GROUPING_SCHEMA.to_owned(),
        content,
        content_digest: sha256_prefixed(&content_bytes),
        signature_sha256: sha256_prefixed(&signature),
        signature_hex: ratahq_canonical::encode_hex(&signature),
    };
    let value =
        serde_json::to_value(&grouping).map_err(|_| "grouping wire does not encode".to_owned())?;
    print_receipt(value)
}

// --------------------------------------------------------------------------
// trust-release sign
// --------------------------------------------------------------------------

/// Sign one `TrustReleaseContent` under the custody governor seed for `content.tenant_id`, the
/// same seed and byte rule as `grouping sign`. The content is checked first with the served
/// admission's own checks, so a signed release always admits at start. No store access.
fn trust_release_sign(runtime: &LoadedRuntime, path: &Path) -> Result<(), String> {
    let content: TrustReleaseContent = read_input(path)?;
    content
        .check()
        .map_err(|error| format!("trust release content refused: {error}"))?;
    let seed = runtime
        .service_config
        .custody
        .evidence
        .governor_seed(&content.tenant_id)
        .ok_or_else(|| "trust release tenant has no governor seed in custody".to_owned())?;
    let signing = SigningKey::from_bytes(&seed);
    let content_bytes = content
        .signed_bytes()
        .map_err(|_| "trust release content does not encode".to_owned())?;
    let signature = signing.sign(&content_bytes).to_bytes();
    let release = TrustRelease {
        schema_version: ratahq_service::TRUST_RELEASE_SCHEMA.to_owned(),
        content,
        content_digest: sha256_prefixed(&content_bytes),
        signature_sha256: sha256_prefixed(&signature),
        signature_hex: ratahq_canonical::encode_hex(&signature),
    };
    let value = serde_json::to_value(&release)
        .map_err(|_| "trust release wire does not encode".to_owned())?;
    print_receipt(value)
}

// --------------------------------------------------------------------------
// roster publish
// --------------------------------------------------------------------------

/// Resolve one roster entry through the live identity register and enforce the tenant
/// partition before anything is signed: the resolved membership's declared tenant must equal
/// the roster's tenant, or the entry is refused. This is the same cross-tenant fence the
/// seed path enforces, applied to a roster the operator authors outside seed time.
fn resolve_roster_entry(
    register: &ratahq_identity::IdentityRegister,
    roster_tenant: &str,
    entry: &crate::seed::SeedRosterEntry,
) -> Result<ContinuityEntry, String> {
    let application = ratahq_identity::ApplicationId::new(entry.application.clone())
        .map_err(|_| "roster entry application is invalid".to_owned())?;
    let subject = SubjectId::new(entry.subject.clone())
        .map_err(|_| "roster entry subject is invalid".to_owned())?;
    let record = register
        .pair_reserving_membership(&subject, &application)
        .ok_or_else(|| {
            "roster entry names no pair-reserving membership for this application and subject"
                .to_owned()
        })?;
    if record.tenant.as_str() != roster_tenant {
        return Err("roster entry resolves outside the roster tenant".to_owned());
    }
    Ok(ContinuityEntry {
        membership_handle: MembershipHandle::new(record.handle.as_str().to_owned())
            .map_err(|_| "resolved membership handle is invalid".to_owned())?,
        control_group_id: ControlGroupId::new(entry.control_group_id.clone())
            .map_err(|_| "roster entry control group is invalid".to_owned())?,
        disposition: entry.disposition,
    })
}

/// Publish one canonical continuity roster authored outside `seed`: same input contract as
/// `seed`'s `continuity_roster` object, resolved against the durable identity register,
/// tenant-checked per entry, signed under the roster tenant's custody governor, and published
/// through `publish_continuity_roster` (strictly advancing version, revision CAS).
async fn roster_publish(runtime: LoadedRuntime, path: &Path) -> Result<(), String> {
    let roster: SeedRoster = read_input(path)?;
    if roster.entries.is_empty() || roster.entries.len() > MAX_CONTINUITY_ENTRIES {
        return Err("roster entry count is out of bounds".to_owned());
    }
    let custody = runtime.service_config.custody.evidence.clone();
    let catalog = runtime.service_config.contextual_evidence.clone();
    let tenant = ratahq_tenancy::domain::TenantId::new(roster.tenant_id.clone())
        .map_err(|_| "roster tenant id is invalid".to_owned())?;
    let seed = custody
        .governor_seed(&tenant)
        .ok_or_else(|| "roster tenant has no governor seed in custody".to_owned())?;
    let keys = evidence_key_registry(&custody, &catalog, false)?;
    let signing = SigningKey::from_bytes(&seed);

    let StartedService {
        service,
        store,
        _lock,
    } = open_started_service(runtime).await?;
    let mut entries = Vec::with_capacity(roster.entries.len());
    for entry in &roster.entries {
        entries.push(resolve_roster_entry(
            service.service().identity(),
            &roster.tenant_id,
            entry,
        )?);
    }
    let content = CanonicalContinuityRosterContent {
        tenant_id: tenant,
        roster_version: roster.roster_version,
        entries,
    };
    let content_bytes =
        serde_json::to_vec(&content).map_err(|_| "roster content does not encode".to_owned())?;
    let signature = signing.sign(&content_bytes).to_bytes();
    let wire = CanonicalContinuityRosterWire {
        schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.to_owned(),
        content_digest: sha256_prefixed(&content_bytes),
        content,
        signature_sha256: sha256_prefixed(&signature),
    };
    publish_continuity_roster(
        &store,
        &keys,
        wire,
        &ratahq_canonical::encode_hex(&signature),
    )
    .await
    .map_err(|_| "continuity roster publication refused".to_owned())?;
    print_receipt(serde_json::json!({
        "tenant_id": roster.tenant_id,
        "roster_version": roster.roster_version,
        "entries": roster.entries.len(),
    }))
}

// --------------------------------------------------------------------------
// membership transition
// --------------------------------------------------------------------------

/// One membership lifecycle transition. Exactly one addressing shape is valid:
/// `membership` alone (required once a membership left the pair reservation, e.g. for
/// tombstone), or `application` + `subject` resolving through the pair reservation.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MembershipTransitionFile {
    /// The client id of whoever decided this: the operator, or an identity adjudicator.
    actor: String,
    #[serde(default)]
    membership: Option<String>,
    #[serde(default)]
    application: Option<String>,
    #[serde(default)]
    subject: Option<String>,
    transition: ratahq_identity::MembershipTransition,
    reason_class: String,
}

/// How one transition file addresses its membership. The shape check is pure so neither a
/// malformed nor an ambiguous input ever reaches the register.
enum MembershipAddressing {
    Direct(String),
    Pair {
        application: String,
        subject: String,
    },
}

fn membership_addressing(file: &MembershipTransitionFile) -> Result<MembershipAddressing, String> {
    match (&file.membership, &file.application, &file.subject) {
        (Some(membership), None, None) => Ok(MembershipAddressing::Direct(membership.clone())),
        (None, Some(application), Some(subject)) => Ok(MembershipAddressing::Pair {
            application: application.clone(),
            subject: subject.clone(),
        }),
        _ => Err(
            "transition requires exactly one addressing shape: membership, or application \
             plus subject"
                .to_owned(),
        ),
    }
}

/// Resolve the addressing shape to a membership id string without mutating anything. Direct
/// ids are validated and returned verbatim; pair addresses resolve through the register's
/// pair reservation, which is the only (application, subject) → membership mapping the
/// service maintains — and terminal memberships have left it, which is exactly why the
/// direct shape exists.
fn resolve_membership_id(
    register: &ratahq_identity::IdentityRegister,
    file: &MembershipTransitionFile,
) -> Result<String, String> {
    match membership_addressing(file)? {
        MembershipAddressing::Direct(membership) => {
            let id = ratahq_identity::MembershipId::new(membership)
                .map_err(|_| "membership id is invalid".to_owned())?;
            Ok(id.as_str().to_owned())
        }
        MembershipAddressing::Pair {
            application,
            subject,
        } => {
            let application = ratahq_identity::ApplicationId::new(application)
                .map_err(|_| "transition application is invalid".to_owned())?;
            let subject =
                SubjectId::new(subject).map_err(|_| "transition subject is invalid".to_owned())?;
            let record = register
                .pair_reserving_membership(&subject, &application)
                .ok_or_else(|| {
                    "transition names no pair-reserving membership for this application and \
                     subject; address the membership directly if it is terminal"
                        .to_owned()
                })?;
            Ok(record.membership_id.as_str().to_owned())
        }
    }
}

/// Departure is the subject's own act: the operator channel never applies `leave` or
/// `close-termination` (`docs/plans/end-person-authentication.md`, decision 2). Refused before
/// the service is opened, so the refusal needs no runtime.
fn operator_applicable(transition: ratahq_identity::MembershipTransition) -> Result<(), String> {
    match transition {
        ratahq_identity::MembershipTransition::Leave
        | ratahq_identity::MembershipTransition::CloseTermination => Err(format!(
            "membership transition refused: {} is a subject action; the operator channel \
             cannot apply it",
            transition.as_token()
        )),
        _ => Ok(()),
    }
}

async fn membership_transition(runtime: LoadedRuntime, path: &Path) -> Result<(), String> {
    let file: MembershipTransitionFile = read_input(path)?;
    operator_applicable(file.transition)?;
    if file.reason_class.is_empty() || file.reason_class.len() > MAX_REASON_CLASS_BYTES {
        return Err("transition reason class is out of bounds".to_owned());
    }
    let mut started = open_started_service(runtime).await?;
    let service = &mut started.service;
    let membership_id = resolve_membership_id(service.service().identity(), &file)?;
    let resolved = membership_id.clone();
    let transition = file.transition;
    let actor = file.actor;
    let reason_class = file.reason_class;
    let state = service
        .commit(move |owner| {
            owner.transition_identity_membership(&actor, &resolved, transition, &reason_class)
        })
        .await
        .map_err(|error| format!("membership transition refused: {error}"))?;
    print_receipt(serde_json::json!({
        "membership": membership_id,
        "transition": transition.as_token(),
        "state": state,
    }))
}

/// Renew the operator's own access: one year from now, and only in its last 60 days.
async fn operator_access_renew(runtime: LoadedRuntime) -> Result<(), String> {
    let mut started = open_started_service(runtime).await?;
    let service = &mut started.service;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "system clock is before the Unix epoch".to_owned())?
        .as_secs();
    let renewed = service
        .renew_operator_access(now)
        .await
        .map_err(|error| format!("operator access renewal refused: {error}"))?;
    let receipt = serde_json::to_value(renewed.result)
        .map_err(|_| "operator access receipt did not encode".to_owned())?;
    print_receipt(receipt)
}

/// Issue (or replace) one membership's first-binding invitation. The same addressing shapes
/// as `membership transition`, without a transition or reason.
#[cfg(feature = "dev-identity")]
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MembershipInviteFile {
    #[serde(default)]
    membership: Option<String>,
    #[serde(default)]
    application: Option<String>,
    #[serde(default)]
    subject: Option<String>,
}

/// Release builds refuse: owner decision 1 sends an invitation secret only to the
/// application's own workload credential, never to an operator.
#[cfg(not(feature = "dev-identity"))]
async fn membership_invite(_runtime: LoadedRuntime, _path: &Path) -> Result<(), String> {
    Err(
        "membership invite is available in dev-identity development builds only; an \
         application issues invitations with POST /api/v1/memberships/{handle}/invitations"
            .to_owned(),
    )
}

/// DEVELOPMENT ONLY (`dev-identity`): print one invitation for local work.
#[cfg(feature = "dev-identity")]
async fn membership_invite(runtime: LoadedRuntime, path: &Path) -> Result<(), String> {
    let file: MembershipInviteFile = read_input(path)?;
    let addressing = MembershipTransitionFile {
        actor: String::new(),
        membership: file.membership,
        application: file.application,
        subject: file.subject,
        transition: ratahq_identity::MembershipTransition::Activate,
        reason_class: "invitation".to_owned(),
    };
    let mut started = open_started_service(runtime).await?;
    let service = &mut started.service;
    let membership_id = resolve_membership_id(service.service().identity(), &addressing)?;
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| "the operating-system CSPRNG is unavailable")?;
    let secret = ratahq_identity::InvitationSecret::from_csprng_bytes(bytes);
    let shown = secret.expose_once();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "system clock is before the unix epoch")?
        .as_secs();
    let resolved = membership_id.clone();
    let expires_at = service
        .commit(move |owner| owner.issue_identity_invitation(&resolved, &secret, now))
        .await
        .map_err(|error| format!("membership invitation refused: {error}"))?;
    // Shown once: deliver it through the application; it is not stored anywhere readable.
    print_receipt(serde_json::json!({
        "membership": membership_id,
        "invitation": shown,
        "expires_at_unix_seconds": expires_at,
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use ratahq_service::{
        EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA, EvidenceLifecycleTransitionContent,
        TYPED_INTERACTION_EVENT_SCHEMA, TypedInteractionEventContent,
    };
    use ratahq_store::InMemoryStore;
    use serde_json::json;

    const TENANT: &str = "tenant-alpha";
    const APPLICATION: &str = "app-alpha";
    const HANDLE: &str = "00112233445566778899aabbccddeeff";

    const SECOND_HANDLE: &str = "ffeeddccbbaa99887766554433221100";

    fn signer() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn second_signer() -> SigningKey {
        SigningKey::from_bytes(&[8u8; 32])
    }

    fn registry(signing: &SigningKey) -> EvidenceKeyRegistry {
        let mut keys = EvidenceKeyRegistry::new();
        keys.establish_attestation_secret(core::array::from_fn(|index| {
            (index as u8).wrapping_mul(31).wrapping_add(17)
        }))
        .unwrap();
        keys.establish_continuity_governor(
            ratahq_tenancy::domain::TenantId::new(TENANT).unwrap(),
            signing.verifying_key().to_bytes(),
        )
        .unwrap();
        keys.establish_signer(
            ratahq_tenancy::domain::TenantId::new(TENANT).unwrap(),
            MembershipHandle::new(HANDLE).unwrap(),
            signing.verifying_key().to_bytes(),
        )
        .unwrap();
        keys
    }

    fn clock() -> ratahq_service::EvidenceClock {
        std::sync::Arc::new(|| 1_800_000_000)
    }

    fn tenant() -> ratahq_tenancy::domain::TenantId {
        ratahq_tenancy::domain::TenantId::new(TENANT).unwrap()
    }

    async fn intake(signing: &SigningKey) -> EvidenceIntake<InMemoryStore> {
        let intake = EvidenceIntake::new(
            std::sync::Arc::new(InMemoryStore::new()),
            Some(registry(signing)),
            clock(),
        );
        intake.prepare_tenant(&tenant()).await.unwrap();
        intake
    }

    /// One signed event record inside a full bundle JSON, returned with the signature so the
    /// caller can build transitions against the same content bytes.
    fn bundle_json(signing: &SigningKey) -> (Value, Vec<u8>) {
        let content = json!({
            "event_id": "evt-01",
            "envelope": {
                "tenant_id": TENANT,
                "application_id": APPLICATION,
                "actor_handle": HANDLE,
                "idempotency_key": "idem-01",
                "key_epoch": 1,
                "contexts": [{
                    "context_id": "ctx-01",
                    "vocabulary_pack_id": "pack-01",
                    "vocabulary_pack_version": 1
                }],
                "visibility": "application-local",
                "portability": "application-local",
                "occurred_at": 1_799_000_000,
                "expires_at": 1_900_000_000
            },
            "subject_handle": HANDLE,
            "room_id": "room-01",
            "event_type": "observation",
            "upstream_fact": "upstream-01"
        });
        let typed: TypedInteractionEventContent = serde_json::from_value(content.clone()).unwrap();
        let content_bytes = serde_json::to_vec(&typed).unwrap();
        let signature = signing.sign(&content_bytes).to_bytes();
        let bundle = json!({
            "tenant_id": TENANT,
            "records": [{
                "signature_hex": ratahq_canonical::encode_hex(&signature),
                "provenance": {
                    "channel": "direct-observation",
                    "source_application_id": APPLICATION,
                    "observation_opportunity_id": "opportunity-01"
                },
                "authority": {
                    "purposes": ["service-delivery"],
                    "conflicts": [],
                    "independence_dependencies": []
                },
                "protected_references": [],
                "retention": "erasure-obligated",
                "record": {
                    "kind": "event",
                    "wire": {
                        "schema_version": TYPED_INTERACTION_EVENT_SCHEMA,
                        "content": content,
                        "signature_sha256": sha256_prefixed(&signature),
                        "content_digest": sha256_prefixed(&content_bytes)
                    }
                }
            }]
        });
        (bundle, content_bytes)
    }

    #[tokio::test(flavor = "current_thread")]
    async fn admit_accepts_signed_record_and_reports_ref() {
        let signing = signer();
        let intake = intake(&signing).await;
        let (bundle, _) = bundle_json(&signing);
        let file: EvidenceBundleFile = serde_json::from_value(bundle).unwrap();
        let record = file.records.into_iter().next().unwrap();
        let (outcome, reference) = admit_bundle_record(&intake, &tenant(), record)
            .await
            .unwrap();
        assert_eq!(outcome, "accepted");
        assert_eq!(reference["kind"], json!("event"));
        assert_eq!(reference["id"], json!("evt-01"));
    }

    /// One signed transition of the bundled event record, by the second trusted signer.
    fn transition_bundle(kind: &str, content_digest: &str) -> TransitionBundleFile {
        let content: EvidenceLifecycleTransitionContent = serde_json::from_value(json!({
            "transition_id": format!("transition-{kind}"),
            "actor_handle": SECOND_HANDLE,
            "idempotency_key": format!("idem-{kind}"),
            "key_epoch": 1,
            "target": {"kind": "event", "id": "evt-01"},
            "kind": kind,
            "predecessor_digest": content_digest,
            "occurred_at": 1_799_999_000,
            "expires_at": 1_900_000_000,
        }))
        .unwrap();
        let bytes = serde_json::to_vec(&content).unwrap();
        let signature = second_signer().sign(&bytes).to_bytes();
        serde_json::from_value(json!({
            "tenant_id": TENANT,
            "transitions": [{
                "signature_hex": ratahq_canonical::encode_hex(&signature),
                "provenance": {
                    "channel": "direct-observation",
                    "source_application_id": APPLICATION,
                    "observation_opportunity_id": "opportunity-02"
                },
                "wire": {
                    "schema_version": EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA,
                    "content": content,
                    "signature_sha256": sha256_prefixed(&signature),
                    "content_digest": sha256_prefixed(&bytes),
                },
            }],
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn retention_refuses_a_fresh_store_without_initializing_it() {
        let store = InMemoryStore::new();
        let config = crate::seed::tests::test_service_config;
        let mut random = [0; 8];
        getrandom::fill(&mut random).unwrap();
        let list =
            std::env::temp_dir().join(format!("ratahq-retention-{}", u64::from_le_bytes(random)));
        let opened = restore_for_retention(config(), store.clone(), Some(&list)).await;
        assert!(matches!(opened, Err(message) if message.contains("existing database")));
        assert!(!list.exists());
        let again = PersistedService::start(config(), store).await.unwrap();
        assert!(again.revision().is_none());
        assert!(again.service().registry().requires_genesis());
    }

    /// A record is erased, an older backup is restored, and before the first `serve` the operator
    /// revokes that record. The command applies the missing erasure first, so the revocation
    /// finds an erased record, and the service starts.
    #[tokio::test]
    async fn a_command_on_a_restored_database_applies_the_listed_erasure_first() {
        let mut random = [0_u8; 8];
        getrandom::fill(&mut random).unwrap();
        let directory =
            std::env::temp_dir().join(format!("ratahq-command-{}", u64::from_le_bytes(random)));
        std::fs::create_dir(&directory).unwrap();
        let list = directory.join("removals.jsonl");
        let open = async |store: &InMemoryStore| {
            let mut config = crate::seed::tests::test_service_config();
            config.custody.evidence.attestation_secret = Some(core::array::from_fn(|index| {
                (index as u8).wrapping_mul(31).wrapping_add(17)
            }));
            config.contextual_evidence.trusted_signers =
                [(HANDLE, signer()), (SECOND_HANDLE, second_signer())]
                    .map(|(handle, key)| ratahq_service::TrustedEvidenceSigner {
                        tenant_id: tenant(),
                        actor_handle: MembershipHandle::new(handle).unwrap(),
                        verifying_key_hex: ratahq_canonical::encode_hex(
                            &key.verifying_key().to_bytes(),
                        ),
                    })
                    .to_vec();
            let genesis = (
                crate::seed::tests::test_genesis_plan(),
                AttemptId::new("attempt-seed-1").unwrap(),
            );
            let mut service =
                start_service(config, genesis, Some(&list), store.clone(), 1_700_000_100).await?;
            service.set_evidence_clock(clock());
            settle(&mut service, Some(&list)).await?;
            Ok::<_, String>(service)
        };
        let available = async |store: &InMemoryStore| {
            let row = store
                .get_evidence_record(TENANT, "typed-interaction-event", "evt-01")
                .await
                .unwrap()
                .unwrap();
            matches!(row.payload, ratahq_store::EvidencePayload::Available { .. })
        };

        let store = InMemoryStore::new();
        let service = open(&store).await.unwrap();
        let (bundle, content_bytes) = bundle_json(&signer());
        let digest = sha256_prefixed(&content_bytes);
        let file: EvidenceBundleFile = serde_json::from_value(bundle).unwrap();
        let (intake, tenant) = operator_evidence_intake(&service, TENANT, "bundle")
            .await
            .unwrap();
        for record in file.records {
            admit_bundle_record(&intake, &tenant, record).await.unwrap();
        }
        let older = store.detached_copy_for_test();
        submit_transitions(&service, transition_bundle("erasure", &digest))
            .await
            .unwrap();
        assert!(!available(&store).await);
        assert!(available(&older).await);

        let restored = open(&older).await.unwrap();
        assert!(!available(&older).await);
        assert!(
            submit_transitions(&restored, transition_bundle("revocation", &digest))
                .await
                .is_err()
        );
        open(&older).await.unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn admit_refuses_record_for_foreign_tenant() {
        let signing = signer();
        let intake = intake(&signing).await;
        let (mut bundle, _) = bundle_json(&signing);
        bundle["records"][0]["record"]["wire"]["content"]["envelope"]["tenant_id"] =
            json!("tenant-beta");
        // Re-digest and re-sign the mutated content so the only thing wrong is the tenant
        // partition; the refusal must come from the partition fence, not a bad digest.
        let typed: TypedInteractionEventContent =
            serde_json::from_value(bundle["records"][0]["record"]["wire"]["content"].clone())
                .unwrap();
        let content_bytes = serde_json::to_vec(&typed).unwrap();
        let signature = signing.sign(&content_bytes).to_bytes();
        bundle["records"][0]["record"]["wire"]["content_digest"] =
            json!(sha256_prefixed(&content_bytes));
        bundle["records"][0]["record"]["wire"]["signature_sha256"] =
            json!(sha256_prefixed(&signature));
        bundle["records"][0]["signature_hex"] = json!(ratahq_canonical::encode_hex(&signature));
        let file: EvidenceBundleFile = serde_json::from_value(bundle).unwrap();
        let record = file.records.into_iter().next().unwrap();
        assert!(
            admit_bundle_record(&intake, &tenant(), record)
                .await
                .is_err()
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn admit_is_idempotent_on_redelivery() {
        let signing = signer();
        let intake = intake(&signing).await;
        let (bundle, _) = bundle_json(&signing);
        let file: EvidenceBundleFile = serde_json::from_value(bundle).unwrap();
        for record in file.records.into_iter() {
            let (outcome, _) = admit_bundle_record(&intake, &tenant(), record)
                .await
                .unwrap();
            assert_eq!(outcome, "accepted");
        }
        let (bundle, _) = bundle_json(&signing);
        let file: EvidenceBundleFile = serde_json::from_value(bundle).unwrap();
        for record in file.records.into_iter() {
            let (outcome, _) = admit_bundle_record(&intake, &tenant(), record)
                .await
                .unwrap();
            assert_eq!(outcome, "duplicate-delivery");
        }
    }

    #[test]
    fn grouping_shape_refuses_duplicate_handle() {
        let mut content = grouping_content();
        let duplicate = content.entries[0].clone();
        content.entries.push(duplicate);
        assert!(check_grouping_content(&content).is_err());
    }

    #[test]
    fn grouping_shape_refuses_bad_group_identifier() {
        let mut content = grouping_content();
        content.entries[0].principal_group_id = "bad group!".to_owned();
        assert!(check_grouping_content(&content).is_err());
    }

    #[test]
    fn grouping_shape_refuses_empty_entries() {
        let mut content = grouping_content();
        content.entries.clear();
        assert!(check_grouping_content(&content).is_err());
    }

    #[test]
    fn grouping_shape_refuses_zero_epoch() {
        let mut content = grouping_content();
        content.projection_epoch = 0;
        assert!(check_grouping_content(&content).is_err());
    }

    #[test]
    fn trust_release_sign_parses_like_grouping_sign() {
        let words = |words: &[&str]| {
            words
                .iter()
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            parse(&words(&["trust-release", "sign", "--file", "release.json"])),
            Ok(OperatorCommand::TrustReleaseSign(PathBuf::from(
                "release.json"
            )))
        );
        assert_eq!(parse(&words(&["trust-release"])), Ok(OperatorCommand::Help));
        assert_eq!(
            parse(&words(&["trust-release", "sign", "release.json"])),
            Err(OPERATOR_USAGE)
        );
        assert_eq!(
            parse(&words(&[
                "trust-release",
                "verify",
                "--file",
                "release.json"
            ])),
            Err(OPERATOR_USAGE)
        );
    }

    /// Governed-room-only: a catalog that declares no rooms admits no groupings at all,
    /// so signing must refuse — this is the regression for the removed empty-catalog bypass.
    #[test]
    fn grouping_sign_refuses_when_room_catalog_is_empty() {
        let catalog = ratahq_service::ContextualEvidenceCatalog::default();
        let content = grouping_content();
        assert!(check_grouping_room_declared(&catalog, &content).is_err());
    }

    fn grouping_content() -> RoomInfluenceGroupingContent {
        serde_json::from_value(json!({
            "tenant_id": TENANT,
            "application_id": APPLICATION,
            "room_id": "room-01",
            "projection_epoch": 7,
            "frozen_at_unix_seconds": 1_800_000_000,
            "entries": [{
                "membership_handle": HANDLE,
                "principal_group_id": "group-a",
                "reciprocal_group_id": "group-b"
            }]
        }))
        .unwrap()
    }

    #[test]
    fn decode_verifying_key_accepts_64_lowercase_hex() {
        let signing = signer();
        let hex = ratahq_canonical::encode_hex(&signing.verifying_key().to_bytes());
        let decoded = decode_verifying_key(&hex).unwrap();
        assert_eq!(decoded, signing.verifying_key().to_bytes());
    }

    #[test]
    fn decode_verifying_key_refuses_bad_input() {
        assert!(decode_verifying_key("abcd").is_err());
        assert!(decode_verifying_key(&"a".repeat(63)).is_err());
        assert!(decode_verifying_key(&"zz".repeat(32)).is_err());
        assert!(decode_verifying_key(&"é".repeat(16)).is_err());
    }

    #[test]
    fn evidence_bundle_refuses_unknown_fields() {
        let (mut bundle, _) = bundle_json(&signer());
        bundle["records"][0]["extra"] = json!(true);
        assert!(serde_json::from_value::<EvidenceBundleFile>(bundle).is_err());
    }

    #[test]
    fn membership_addressing_accepts_exactly_one_shape() {
        let direct = MembershipTransitionFile {
            actor: "client-management".to_owned(),
            membership: Some("mem-1".to_owned()),
            application: None,
            subject: None,
            transition: ratahq_identity::MembershipTransition::Suspend,
            reason_class: "incident".to_owned(),
        };
        assert!(matches!(
            membership_addressing(&direct),
            Ok(MembershipAddressing::Direct(_))
        ));
        let pair = MembershipTransitionFile {
            actor: "client-management".to_owned(),
            membership: None,
            application: Some(APPLICATION.to_owned()),
            subject: Some("subject-1".to_owned()),
            transition: ratahq_identity::MembershipTransition::Suspend,
            reason_class: "incident".to_owned(),
        };
        assert!(matches!(
            membership_addressing(&pair),
            Ok(MembershipAddressing::Pair { .. })
        ));
        let mixed = MembershipTransitionFile {
            actor: "client-management".to_owned(),
            membership: Some("mem-1".to_owned()),
            application: Some(APPLICATION.to_owned()),
            subject: Some("subject-1".to_owned()),
            transition: ratahq_identity::MembershipTransition::Suspend,
            reason_class: "incident".to_owned(),
        };
        assert!(membership_addressing(&mixed).is_err());
        let missing = MembershipTransitionFile {
            actor: "client-management".to_owned(),
            membership: None,
            application: Some(APPLICATION.to_owned()),
            subject: None,
            transition: ratahq_identity::MembershipTransition::Suspend,
            reason_class: "incident".to_owned(),
        };
        assert!(membership_addressing(&missing).is_err());
    }

    #[test]
    fn a_membership_transition_names_who_decided_it() {
        let named = json!({
            "actor": "client-management",
            "membership": "mem-1",
            "transition": "supersede",
            "reason_class": "incident",
        });
        serde_json::from_value::<MembershipTransitionFile>(named.clone()).unwrap();
        let mut unnamed = named;
        unnamed.as_object_mut().unwrap().remove("actor");
        assert!(serde_json::from_value::<MembershipTransitionFile>(unnamed).is_err());
    }

    #[test]
    fn the_operator_channel_refuses_subject_departure_transitions() {
        for transition in [
            ratahq_identity::MembershipTransition::Leave,
            ratahq_identity::MembershipTransition::CloseTermination,
        ] {
            let refused = operator_applicable(transition).unwrap_err();
            assert!(refused.contains("subject action"), "{refused}");
        }
        for transition in [
            ratahq_identity::MembershipTransition::Activate,
            ratahq_identity::MembershipTransition::Suspend,
            ratahq_identity::MembershipTransition::Reactivate,
            ratahq_identity::MembershipTransition::Supersede,
            ratahq_identity::MembershipTransition::Tombstone,
        ] {
            assert!(operator_applicable(transition).is_ok());
        }
    }
}
