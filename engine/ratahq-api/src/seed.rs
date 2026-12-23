//! Trusted operator seeding for the served contextual-evidence boundary.
//!
//! `seed` runs inside the owning process against the already-configured store and custody:
//! it provisions identity memberships through the same trusted `commit` channel the startup
//! path uses for the initial management authority, then publishes the canonical continuity
//! roster signed under the tenant governor seed the service already holds. No HTTP surface is
//! involved, so none of this material is request-selected. Roster entries name a membership
//! provisioned by a membership declaration in the same seed file; the derived handle comes
//! from that declaration's provisioning receipt, never from the document or a stored lookup.
//!
//! Ordering: all memberships in a `seed` file commit in one batch and roster publication is
//! a separate write, so a `seed` run is two durable steps at most — re-running the same file
//! re-commits already-provisioned memberships (each returns its derived handle unchanged)
//! and then replays the roster publication, which the store accepts only when
//! `roster_version` still strictly advances.

use std::path::{Path, PathBuf};

use ed25519_dalek::{Signer, SigningKey};
use ratahq_service::{
    CANONICAL_CONTINUITY_ROSTER_SCHEMA, CanonicalContinuityRosterContent,
    CanonicalContinuityRosterWire, ContinuityDisposition, ContinuityEntry, ControlGroupId,
    IdentityMembershipProvisioning, MembershipHandle,
};
use ratahq_store_postgres::PostgresStore;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::runtime_config::LoadedRuntime;

/// Largest accepted seed document.
const SEED_MAX_BYTES: u64 = 1024 * 1024;

/// Bound on the same bounded runtime-readiness/least-privilege audit `serve` runs; seeding
/// never bypasses it.
const SEED_AUDIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const SUMMARY_FILE: &str = "bootstrap-summary.json";

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct SeedOptions {
    pub file: PathBuf,
    pub bootstrap_summary: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SeedFile {
    /// Memberships to provision. Re-seeding an existing (application, subject) pair returns the
    /// same derived handle and changes nothing.
    #[serde(default)]
    pub memberships: Vec<SeedMembership>,
    /// Optional canonical continuity roster to publish for one tenant. The roster version must
    /// strictly advance past any stored version; a re-run of the same file refuses.
    #[serde(default)]
    pub continuity_roster: Option<SeedRoster>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SeedMembership {
    pub application: String,
    pub tenant: String,
    pub subject: String,
    pub participation_epoch: String,
    pub account_user: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SeedRoster {
    pub tenant_id: String,
    pub roster_version: u64,
    pub entries: Vec<SeedRosterEntry>,
}

/// One roster row. `subject` must be provisioned by a `memberships` entry in the same seed
/// file under `application` **and** under the roster's `tenant_id` — handles resolve from
/// this run's receipts only, so a roster entry can reference neither an earlier `seed` run,
/// nor an externally provisioned membership, nor a same-application membership that belongs
/// to another tenant.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SeedRosterEntry {
    pub application: String,
    pub subject: String,
    pub control_group_id: String,
    pub disposition: ContinuityDisposition,
}

fn read_seed(path: &Path) -> Result<SeedFile, &'static str> {
    let metadata = std::fs::metadata(path).map_err(|_| "seed file cannot be read")?;
    if !metadata.is_file() || metadata.len() > SEED_MAX_BYTES {
        return Err("seed file is missing or too large");
    }
    let bytes = std::fs::read(path).map_err(|_| "seed file cannot be read")?;
    serde_json::from_slice(&bytes).map_err(|_| "seed file is invalid")
}

pub(crate) fn sha256_prefixed(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// The cross-tenant fence for roster resolution: a receipt row qualifies only when the
/// membership it records was provisioned under the roster's own `tenant_id`, not merely under
/// the same `(application, subject)` pair. A same-pair membership for a different tenant is
/// a different identity's handle, and signing it into this roster would let one tenant's
/// handle carry another tenant's continuity — exactly the leak D08 closes.
pub(crate) fn find_provisioned<'a>(
    provisioned: &'a [Value],
    roster_tenant: &str,
    entry: &SeedRosterEntry,
) -> Option<&'a Value> {
    provisioned.iter().find(|record| {
        record["subject"].as_str() == Some(entry.subject.as_str())
            && record["application"].as_str() == Some(entry.application.as_str())
            && record["tenant"].as_str() == Some(roster_tenant)
    })
}

/// Provision every listed membership in one batch through the trusted commit channel,
/// publish the optional roster under custody's own governor key, record derived handles in
/// `bootstrap-summary.json` when present (or explicitly supplied), and print one JSON
/// receipt: each derived handle, and the published roster version when present.
pub(crate) async fn seed(
    runtime: LoadedRuntime,
    options: &SeedOptions,
) -> Result<(), &'static str> {
    let seed = read_seed(&options.file)?;
    if seed.memberships.is_empty() && seed.continuity_roster.is_none() {
        return Err("seed file declares nothing to do");
    }
    let mut explicit_summary = match &options.bootstrap_summary {
        Some(path) => Some((path.as_path(), read_bootstrap_summary_file(path)?)),
        None => None,
    };
    let config_path = runtime.config_path.clone();
    let evidence_custody = runtime.service_config.custody.evidence.clone();
    let store = PostgresStore::connect_runtime(&runtime.database_url)
        .await
        .map_err(|_| "runtime database connection or migration verification failed")?;
    // Same one-time audit serve performs before any restore or publication: runtime
    // connectivity, migration state, and least-privilege shape over the serving pool.
    tokio::time::timeout(SEED_AUDIT_TIMEOUT, store.check_runtime_readiness())
        .await
        .map_err(|_| "runtime database readiness verification timed out")?
        .map_err(|_| "runtime database readiness verification failed")?;
    let _lock = crate::take_process_lock(
        &runtime.database_url,
        &runtime.service_config.operator,
        crate::PROCESS_LOCK_COMMAND_WAIT,
    )
    .await?;
    let mut service =
        ratahq_service::PersistedService::start(runtime.service_config, store.clone())
            .await
            .map_err(|_| "durable service restore failed")?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "system clock is before the Unix epoch")?
        .as_secs();
    if let Some(path) = &runtime.removals_file {
        service
            .begin_removals(path)
            .map_err(crate::removals_refused)?;
    }
    service
        .genesis(
            runtime.genesis_plan,
            runtime.genesis_attempt,
            ratahq_tenancy::domain::UnixSeconds(now),
        )
        .await
        .map_err(|_| "durable genesis failed")?;

    let provisioned = provision_memberships(&mut service, &seed.memberships)
        .await
        .map_err(|error| match error {
            // The reason gives the position in the file and names no person.
            ratahq_service::ServiceError::ConsumerRefused { code, detail } => {
                eprintln!("{code}: {detail}");
                "membership provisioning refused"
            }
            _ => "membership provisioning failed",
        })?;
    // Owner decision 1: an invitation secret goes to the application's own workload
    // credential (`POST /api/v1/memberships/{handle}/invitations`), never to the operator.
    // Only a `dev-identity` development build lets `seed` print them, once, for local work;
    // they are never written to the bootstrap summary file.
    #[cfg(feature = "dev-identity")]
    let invitations = issue_invitations(&mut service, &provisioned, now)
        .await
        .map_err(|_| "membership invitation issue failed")?;
    #[cfg(not(feature = "dev-identity"))]
    let invitations: Vec<Value> = Vec::new();
    let roster_report = match &seed.continuity_roster {
        None => Value::Null,
        Some(roster) => {
            let tenant = ratahq_tenancy::domain::TenantId::new(roster.tenant_id.clone())
                .map_err(|_| "seed roster tenant id is invalid")?;
            let seed = evidence_custody
                .governor_seed(&tenant)
                .ok_or("seed roster tenant has no governor seed in custody")?;
            let signing = SigningKey::from_bytes(&seed);
            let keys = evidence_custody
                .key_registry()
                .map_err(|_| "custody evidence keys are refused")?;

            let mut entries = Vec::with_capacity(roster.entries.len());
            for entry in &roster.entries {
                let handle = find_provisioned(&provisioned, &roster.tenant_id, entry)
                    .and_then(|record| record["handle"].as_str())
                    .ok_or("seed roster entry names no membership declared in this file")?;
                entries.push(ContinuityEntry {
                    membership_handle: MembershipHandle::new(handle.to_owned())
                        .map_err(|_| "seed roster handle is invalid")?,
                    control_group_id: ControlGroupId::new(entry.control_group_id.clone())
                        .map_err(|_| "seed roster control group is invalid")?,
                    disposition: entry.disposition,
                });
            }
            let content = CanonicalContinuityRosterContent {
                tenant_id: tenant,
                roster_version: roster.roster_version,
                entries,
            };
            let content_bytes =
                serde_json::to_vec(&content).map_err(|_| "roster content does not encode")?;
            let signature = signing.sign(&content_bytes).to_bytes();
            let wire = CanonicalContinuityRosterWire {
                schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.to_owned(),
                content_digest: sha256_prefixed(&content_bytes),
                content,
                signature_sha256: sha256_prefixed(&signature),
            };
            ratahq_service::publish_continuity_roster(
                &store,
                &keys,
                wire,
                &ratahq_canonical::encode_hex(&signature),
            )
            .await
            .map_err(|_| "continuity roster publication refused")?;
            serde_json::json!({
                "tenant_id": roster.tenant_id,
                "roster_version": roster.roster_version,
                "entries": roster.entries.len(),
            })
        }
    };

    let output = serde_json::to_string_pretty(&serde_json::json!({
        "memberships": provisioned,
        "invitations": invitations,
        "continuity_roster": roster_report,
    }))
    .map_err(|_| "seed receipt encoding failed")?;

    if let Some((summary_path, mut summary)) = explicit_summary.take() {
        apply_provisioned_to_summary(&mut summary, &provisioned)?;
        write_bootstrap_summary_file(summary_path, &summary)?;
    } else if let Some(parent) = config_path.parent() {
        let default_summary = parent.join(SUMMARY_FILE);
        if default_summary.is_file() {
            let _ = update_bootstrap_summary_file(&default_summary, &provisioned);
        }
    }

    println!("{output}");
    Ok(())
}

/// Provision all declared memberships in a single `PersistedService::commit` so seeding `K`
/// memberships persists one commit instead of `K`.
pub(crate) async fn provision_memberships<S: ratahq_store::Store>(
    service: &mut ratahq_service::PersistedService<S>,
    memberships: &[SeedMembership],
) -> Result<Vec<Value>, ratahq_service::ServiceError> {
    if memberships.is_empty() {
        return Ok(Vec::new());
    }
    let batch: Vec<(String, String, String, IdentityMembershipProvisioning)> = memberships
        .iter()
        .map(|membership| {
            (
                membership.application.clone(),
                membership.subject.clone(),
                membership.tenant.clone(),
                IdentityMembershipProvisioning {
                    application: membership.application.clone(),
                    tenant: membership.tenant.clone(),
                    subject: membership.subject.clone(),
                    participation_epoch: membership.participation_epoch.clone(),
                    account_user: membership.account_user.clone(),
                },
            )
        })
        .collect();
    service
        .commit(move |owner| {
            let mut provisioned = Vec::with_capacity(batch.len());
            for (index, (application, subject, tenant, provisioning)) in
                batch.into_iter().enumerate()
            {
                let outcome = owner.provision_identity_membership(provisioning).map_err(
                    |error| match error {
                        ratahq_service::ServiceError::ConsumerRefused { code, detail } => {
                            ratahq_service::ServiceError::ConsumerRefused {
                                code,
                                detail: format!("membership {}: {detail}", index + 1),
                            }
                        }
                        other => other,
                    },
                )?;
                provisioned.push(serde_json::json!({
                    "application": application,
                    "subject": subject,
                    "tenant": tenant,
                    "membership": outcome.membership,
                    "handle": outcome.handle,
                }));
            }
            Ok(provisioned)
        })
        .await
}

/// DEVELOPMENT ONLY (`dev-identity`). Issue one invitation per provisioned membership in a
/// single commit. Secrets come from
/// the operating-system CSPRNG before the commit so staging stays deterministic.
#[cfg(feature = "dev-identity")]
pub(crate) async fn issue_invitations<S: ratahq_store::Store>(
    service: &mut ratahq_service::PersistedService<S>,
    provisioned: &[Value],
    now: u64,
) -> Result<Vec<Value>, ratahq_service::ServiceError> {
    let mut batch = Vec::with_capacity(provisioned.len());
    for record in provisioned {
        let mut bytes = [0_u8; 32];
        getrandom::fill(&mut bytes).map_err(|_| ratahq_service::ServiceError::StartRefused {
            detail: "the operating-system CSPRNG is unavailable".to_owned(),
        })?;
        batch.push((
            record["membership"].as_str().unwrap_or_default().to_owned(),
            record["handle"].as_str().unwrap_or_default().to_owned(),
            ratahq_identity::InvitationSecret::from_csprng_bytes(bytes),
        ));
    }
    if batch.is_empty() {
        return Ok(Vec::new());
    }
    service
        .commit(move |owner| {
            let mut issued = Vec::with_capacity(batch.len());
            for (membership, handle, secret) in batch {
                let expires_at = owner.issue_identity_invitation(&membership, &secret, now)?;
                issued.push(serde_json::json!({
                    "handle": handle,
                    "invitation": secret.expose_once(),
                    "expires_at_unix_seconds": expires_at,
                }));
            }
            Ok(issued)
        })
        .await
}

/// Record provisioned membership handles in a `bootstrap-summary.json` object, preserving
/// `demo_subject` as the human display alias while populating `demo_subject_handle` for the
/// matching demo membership and `seeded_memberships` for all seeded memberships.
pub(crate) fn apply_provisioned_to_summary(
    summary: &mut Value,
    provisioned: &[Value],
) -> Result<(), &'static str> {
    let object = summary
        .as_object_mut()
        .ok_or("bootstrap summary is not a JSON object")?;
    let demo_app = object
        .get("demo_application_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let demo_tenant = object
        .get("management_tenant_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let demo_subject = object
        .get("demo_subject")
        .and_then(Value::as_str)
        .map(str::to_owned);

    let matched_handle = provisioned
        .iter()
        .find(|record| {
            demo_app
                .as_deref()
                .is_some_and(|app| record["application"].as_str() == Some(app))
                && demo_tenant
                    .as_deref()
                    .is_none_or(|tenant| record["tenant"].as_str() == Some(tenant))
                && demo_subject
                    .as_deref()
                    .is_some_and(|subject| record["subject"].as_str() == Some(subject))
        })
        .and_then(|record| record["handle"].as_str())
        .map(str::to_owned);

    if let Some(handle) = matched_handle {
        object.insert("demo_subject_handle".to_owned(), Value::String(handle));
    }
    object.insert(
        "seeded_memberships".to_owned(),
        Value::Array(provisioned.to_vec()),
    );
    Ok(())
}

pub(crate) fn read_bootstrap_summary_file(path: &Path) -> Result<Value, &'static str> {
    let metadata = std::fs::metadata(path).map_err(|_| "bootstrap summary file cannot be read")?;
    if !metadata.is_file() || metadata.len() > SEED_MAX_BYTES {
        return Err("bootstrap summary file is missing or too large");
    }
    let bytes = std::fs::read(path).map_err(|_| "bootstrap summary file cannot be read")?;
    let summary: Value =
        serde_json::from_slice(&bytes).map_err(|_| "bootstrap summary file is invalid")?;
    if !summary.is_object() {
        return Err("bootstrap summary is not a JSON object");
    }
    Ok(summary)
}

pub(crate) fn write_bootstrap_summary_file(
    path: &Path,
    summary: &Value,
) -> Result<(), &'static str> {
    let mut encoded = serde_json::to_vec_pretty(summary)
        .map_err(|_| "bootstrap summary file could not be encoded")?;
    encoded.push(b'\n');
    std::fs::write(path, encoded).map_err(|_| "bootstrap summary file could not be written")
}

pub(crate) fn update_bootstrap_summary_file(
    path: &Path,
    provisioned: &[Value],
) -> Result<(), &'static str> {
    let mut summary = read_bootstrap_summary_file(path)?;
    apply_provisioned_to_summary(&mut summary, provisioned)?;
    write_bootstrap_summary_file(path, &summary)
}
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn roster_entry(subject: &str, application: &str) -> SeedRosterEntry {
        SeedRosterEntry {
            application: application.to_owned(),
            subject: subject.to_owned(),
            control_group_id: "control-1".to_owned(),
            disposition: ContinuityDisposition::Established,
        }
    }

    fn provisioned_record(subject: &str, application: &str, tenant: &str, handle: &str) -> Value {
        serde_json::json!({
            "application": application,
            "subject": subject,
            "tenant": tenant,
            "membership": "membership-1",
            "handle": handle,
        })
    }

    /// The D08 regression in its minimal form: a seed file can declare the same
    /// `(application, subject)` pair under two different tenants (the second provision
    /// refuses inside the register when the application is already bound to its first
    /// tenant, but a receipt list containing the foreign-tenant row must still never resolve
    /// into this roster).
    #[test]
    fn roster_lookup_refuses_membership_from_another_tenant() {
        let provisioned = vec![provisioned_record(
            "subject-1",
            "app-1",
            "tenant-beta",
            "aaaa",
        )];
        assert!(
            find_provisioned(
                &provisioned,
                "tenant-alpha",
                &roster_entry("subject-1", "app-1")
            )
            .is_none()
        );
    }

    #[test]
    fn roster_lookup_accepts_same_tenant_membership() {
        let provisioned = vec![provisioned_record(
            "subject-1",
            "app-1",
            "tenant-alpha",
            "aaaa",
        )];
        let found = find_provisioned(
            &provisioned,
            "tenant-alpha",
            &roster_entry("subject-1", "app-1"),
        );
        assert_eq!(found.unwrap()["handle"].as_str(), Some("aaaa"));
    }

    /// Two rows differing only by tenant: the roster tenant must pick its own row, never
    /// the first textual match.
    #[test]
    fn roster_lookup_picks_the_roster_tenants_row() {
        let provisioned = vec![
            provisioned_record("subject-1", "app-1", "tenant-beta", "bbbb"),
            provisioned_record("subject-1", "app-1", "tenant-alpha", "aaaa"),
        ];
        let found = find_provisioned(
            &provisioned,
            "tenant-alpha",
            &roster_entry("subject-1", "app-1"),
        );
        assert_eq!(found.unwrap()["handle"].as_str(), Some("aaaa"));
    }

    fn test_service_config() -> ratahq_service::ServiceConfig {
        use ratahq_engine::OperatorPrincipal;
        use ratahq_identity::HandleDerivationKey;
        use ratahq_service::{
            LocalGenesisApproval, ServiceConfig, custody::CustodyMaterial, service::InstanceId,
        };

        let plan = test_genesis_plan();
        ServiceConfig {
            operator: OperatorPrincipal::new("operator-seed-test").unwrap(),
            instance_id: InstanceId::new("instance-seed-test").unwrap(),
            local_genesis_approval: Some(
                LocalGenesisApproval::new(
                    ratahq_tenancy::domain::AttemptId::new("attempt-seed-1").unwrap(),
                    &plan,
                )
                .unwrap(),
            ),
            handle_key: HandleDerivationKey::new("10".repeat(32)).unwrap(),
            custody: CustodyMaterial {
                history_cursor_secret: [14; 32],
                state_binding: [15; 32],
                evidence: ratahq_service::EvidenceCustodyMaterial::default(),
                authority_integrity: Some([0xa1; 32]),
                provider_client_secrets: Vec::new(),
            },
            contextual_evidence: ratahq_service::ContextualEvidenceCatalog::default(),
        }
    }

    fn test_genesis_plan() -> ratahq_tenancy::GenesisRegistryPlan {
        use ratahq_tenancy::{
            GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
            domain::{
                ApplicationId, ApplicationLifecycleState, AssuranceTierId, ConsequenceClass,
                CredentialReference, Environment, IntegrationCapabilityId, OperatorReference,
                PolicyVersion, QuotaClass, QuotaProfileId, ResidencyProfileId, TenantId,
                TenantKind, UnixSeconds,
            },
            record::{
                ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
                QuotaProfile, QuotaProfileWire, TenantRecord, TenantRecordWire,
            },
        };
        use std::collections::BTreeSet;

        let credential = CredentialReference::new("credential-seed-control").unwrap();
        let quota = QuotaProfile::new(QuotaProfileWire {
            profile: QuotaProfileId::new("quota-seed-v1").unwrap(),
            ceilings: QuotaClass::ALL
                .into_iter()
                .map(|class| (class, 100))
                .collect(),
        })
        .unwrap();
        let tenant = TenantRecord::new(TenantRecordWire {
            tenant: TenantId::new("tenant-alpha").unwrap(),
            kind: TenantKind::Ordinary,
            display: DisplayMetadata::new(DisplayMetadataWire {
                display_name: "Seed tenant".to_owned(),
                description: String::new(),
            })
            .unwrap(),
            accountable_operator: OperatorReference::new("operator-seed-test").unwrap(),
            created_at: UnixSeconds(1_700_000_000),
        })
        .unwrap();
        let application = ApplicationRecord::new(ApplicationRecordWire {
            application: ApplicationId::new("app-control").unwrap(),
            owning_tenant: TenantId::new("tenant-alpha").unwrap(),
            environment: Environment::Development,
            display: DisplayMetadata::new(DisplayMetadataWire {
                display_name: "Seed control app".to_owned(),
                description: String::new(),
            })
            .unwrap(),
            verified_operator: OperatorReference::new("operator-seed-test").unwrap(),
            accountable_contacts: BTreeSet::new(),
            declared_endpoints: BTreeSet::new(),
            declared_capabilities: BTreeSet::from([
                IntegrationCapabilityId::new("trust-submit").unwrap()
            ]),
            consequence_ceiling: ConsequenceClass::Informational,
            quota_profile: quota,
            residency_profile: ResidencyProfileId::new("local").unwrap(),
            assurance_tier: AssuranceTierId::new("tier-seed").unwrap(),
            effective_policy_version: PolicyVersion(1),
            lifecycle_state: ApplicationLifecycleState::Proposed,
            credential_references: BTreeSet::from([credential.clone()]),
            predecessor: None,
        })
        .unwrap();
        GenesisRegistryPlan::new(
            GenesisDeploymentId::new("deployment-seed").unwrap(),
            GenesisIdentity::new("genesis-seed").unwrap(),
            tenant,
            application,
            credential,
            None,
            UnixSeconds(1_700_010_000),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn provision_memberships_batches_multiple_declarations_into_one_commit() {
        let store = ratahq_store::InMemoryStore::new();
        let mut service = ratahq_service::PersistedService::start(test_service_config(), store)
            .await
            .unwrap();
        service
            .genesis(
                test_genesis_plan(),
                ratahq_tenancy::domain::AttemptId::new("attempt-seed-1").unwrap(),
                ratahq_tenancy::domain::UnixSeconds(1_700_000_100),
            )
            .await
            .unwrap();
        let revision_before = service.revision().unwrap();
        assert_eq!(revision_before, ratahq_store::SnapshotRevision(1));

        let memberships = (0..5)
            .map(|index| SeedMembership {
                application: "application-local-demo".to_owned(),
                tenant: "tenant-alpha".to_owned(),
                subject: format!("subject-demo-{index}"),
                participation_epoch: format!("epoch-demo-{index}"),
                account_user: format!("user-demo-{index}"),
            })
            .collect::<Vec<_>>();
        let provisioned = provision_memberships(&mut service, &memberships)
            .await
            .unwrap();
        assert_eq!(provisioned.len(), 5);
        // All 5 memberships committed in a single durable revision step (1 -> 2), not 5 steps.
        assert_eq!(service.revision(), Some(ratahq_store::SnapshotRevision(2)));
        for (index, row) in provisioned.iter().enumerate() {
            assert_eq!(
                row["subject"].as_str(),
                Some(format!("subject-demo-{index}").as_str())
            );
            let handle = row["handle"].as_str().unwrap();
            assert_eq!(handle.len(), 32);
            assert!(handle.chars().all(|ch| ch.is_ascii_hexdigit()));
        }
    }

    /// Provisioning creates people and repeats itself safely, but it never puts a person who
    /// already exists into a further application, and a refused file leaves nothing behind.
    #[tokio::test]
    async fn provision_memberships_refuses_to_add_an_existing_person_to_another_application() {
        let store = ratahq_store::InMemoryStore::new();
        let mut service = ratahq_service::PersistedService::start(test_service_config(), store)
            .await
            .unwrap();
        service
            .genesis(
                test_genesis_plan(),
                ratahq_tenancy::domain::AttemptId::new("attempt-seed-1").unwrap(),
                ratahq_tenancy::domain::UnixSeconds(1_700_000_100),
            )
            .await
            .unwrap();
        let declare = |application: &str, subject: &str| SeedMembership {
            application: application.to_owned(),
            tenant: "tenant-alpha".to_owned(),
            subject: subject.to_owned(),
            participation_epoch: "epoch-demo".to_owned(),
            account_user: format!("user-{subject}"),
        };
        let first = [declare("application-local-demo", "subject-demo")];
        let provisioned = provision_memberships(&mut service, &first).await.unwrap();
        let revision = service.revision();

        let refused = provision_memberships(
            &mut service,
            &[
                declare("application-second", "subject-new"),
                declare("application-second", "subject-demo"),
            ],
        )
        .await
        .unwrap_err();
        assert!(
            matches!(
                &refused,
                ratahq_service::ServiceError::ConsumerRefused {
                    code: "identity-provisioning-refused",
                    detail,
                } if detail.starts_with("membership 2: ")
                    && detail.contains("does not add an existing person")
            ),
            "{refused:?}"
        );
        assert_eq!(service.revision(), revision);
        assert!(
            service
                .service()
                .identity()
                .person(&ratahq_engine::SubjectId::new("subject-new").unwrap())
                .is_none()
        );

        // Repeating the first file still returns the same membership.
        assert_eq!(
            provision_memberships(&mut service, &first).await.unwrap(),
            provisioned
        );
    }

    #[test]
    fn apply_provisioned_to_summary_preserves_demo_alias_and_records_handles() {
        let mut summary = serde_json::json!({
            "summary_version": 1,
            "management_tenant_id": "tenant-local-demo",
            "demo_application_id": "application-local-demo",
            "demo_subject": "subject-demo-alex",
        });
        let provisioned = vec![
            provisioned_record(
                "subject-other",
                "application-local-demo",
                "tenant-local-demo",
                "11111111111111111111111111111111",
            ),
            provisioned_record(
                "subject-demo-alex",
                "application-local-demo",
                "tenant-local-demo",
                "bc1432c1d2cee0edfe4373a48d807a17",
            ),
        ];
        apply_provisioned_to_summary(&mut summary, &provisioned).unwrap();
        assert_eq!(summary["demo_subject"].as_str(), Some("subject-demo-alex"));
        assert_eq!(
            summary["demo_subject_handle"].as_str(),
            Some("bc1432c1d2cee0edfe4373a48d807a17")
        );
        assert_eq!(summary["seeded_memberships"].as_array().unwrap().len(), 2);

        let mut non_matching = serde_json::json!({
            "summary_version": 1,
            "management_tenant_id": "tenant-local-demo",
            "demo_application_id": "application-local-demo",
            "demo_subject": "subject-demo-alex",
        });
        apply_provisioned_to_summary(&mut non_matching, &provisioned[..1]).unwrap();
        assert!(non_matching.get("demo_subject_handle").is_none());
        assert_eq!(
            non_matching["seeded_memberships"].as_array().unwrap().len(),
            1
        );
    }
}
