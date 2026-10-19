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
//! Ordering: memberships commit one at a time and roster publication is a separate write, so
//! a `seed` run is not atomic — re-running the same file re-commits already-provisioned
//! memberships (each returns its derived handle unchanged) and then replays the roster
//! publication, which the store accepts only when `roster_version` still strictly advances.

use std::path::Path;

use ed25519_dalek::{Signer, SigningKey};
use ratahq_service::{
    CANONICAL_CONTINUITY_ROSTER_SCHEMA, CanonicalContinuityRosterContent,
    CanonicalContinuityRosterWire, ContinuityDisposition, ContinuityEntry, ControlGroupId,
    EvidenceKeyRegistry, IdentityMembershipProvisioning, MembershipHandle,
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

/// Provision every listed membership through the trusted commit channel, publish the optional
/// roster under custody's own governor key, and print one JSON receipt: each derived handle,
/// and the published roster version when present.
pub(crate) async fn seed(runtime: LoadedRuntime, path: &Path) -> Result<(), &'static str> {
    let seed = read_seed(path)?;
    if seed.memberships.is_empty() && seed.continuity_roster.is_none() {
        return Err("seed file declares nothing to do");
    }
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
    let mut service =
        ratahq_service::PersistedService::start(runtime.service_config, store.clone())
            .await
            .map_err(|_| "durable service restore failed")?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "system clock is before the Unix epoch")?
        .as_secs();
    service
        .genesis(
            runtime.genesis_plan,
            runtime.genesis_attempt,
            ratahq_tenancy::domain::UnixSeconds(now),
        )
        .await
        .map_err(|_| "durable genesis failed")?;

    let mut provisioned: Vec<Value> = Vec::with_capacity(seed.memberships.len());
    for membership in &seed.memberships {
        let provisioning = IdentityMembershipProvisioning {
            application: membership.application.clone(),
            tenant: membership.tenant.clone(),
            subject: membership.subject.clone(),
            participation_epoch: membership.participation_epoch.clone(),
            account_user: membership.account_user.clone(),
        };
        let application = membership.application.clone();
        let subject = membership.subject.clone();
        let outcome = service
            .commit(move |owner| owner.provision_identity_membership(provisioning))
            .await
            .map_err(|_| "membership provisioning failed")?;
        provisioned.push(serde_json::json!({
            "application": application,
            "subject": subject,
            "tenant": membership.tenant.clone(),
            "membership": outcome.membership,
            "handle": outcome.handle,
        }));
    }

    let roster_report = match &seed.continuity_roster {
        None => Value::Null,
        Some(roster) => {
            let tenant = ratahq_tenancy::domain::TenantId::new(roster.tenant_id.clone())
                .map_err(|_| "seed roster tenant id is invalid")?;
            let governor = evidence_custody
                .governor_signing_seeds
                .iter()
                .find(|material| material.tenant_id == tenant)
                .ok_or("seed roster tenant has no governor seed in custody")?;
            let signing = SigningKey::from_bytes(&governor.seed);
            let mut keys = EvidenceKeyRegistry::new();
            if let Some(secret) = evidence_custody.attestation_secret {
                keys.establish_attestation_secret(secret)
                    .map_err(|_| "custody attestation secret is refused")?;
            }
            keys.establish_continuity_governor(tenant.clone(), signing.verifying_key().to_bytes())
                .map_err(|_| "custody governor key is refused")?;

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
                &crate::hex::encode(&signature),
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
        "continuity_roster": roster_report,
    }))
    .map_err(|_| "seed receipt encoding failed")?;
    println!("{output}");
    Ok(())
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
}
