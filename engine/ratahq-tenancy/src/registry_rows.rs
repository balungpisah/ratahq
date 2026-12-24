//! The registry as authority rows (R8, `docs/plans/2026-11-10-authority-rows-design.md`
//! section 1, Tenancy table): a full export, the change set of the commands since a base, and a
//! loader that rebuilds the registry from rows through the registry's cross-record checks.
//!
//! Row values are JSON through the records' existing codecs (lead decision 10). A row's tenant
//! is the owning tenant where the entity has exactly one; registry-wide rows (meta, attempt)
//! carry none. The credential ledger's reference bindings are derived and have no rows.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_state::{CowMap, Depth, RowChange};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{ApplicationRegistry, cow_map};
use crate::{
    credential::{ApplicationCredential, CredentialLedger},
    domain::{ApplicationId, ApplicationLifecycleState, AttemptId, TenantId, UnixSeconds},
    error::TenancyError,
    genesis::GenesisRegistryState,
    lifecycle::{LifecycleHistory, LifecycleHistoryWire, LifecycleTransition},
    record::{ApplicationRecord, TenantRecord},
};

/// The completed genesis disposition with its plan. Key `-`. Absent before genesis.
pub const META_ROWS: &str = "tenancy/meta";
pub const TENANT_ROWS: &str = "tenancy/tenant";
pub const APPLICATION_ROWS: &str = "tenancy/application";
/// Current state, last effective time and transition count of one application's history.
pub const LIFECYCLE_ROWS: &str = "tenancy/lifecycle";
/// One transition, keyed `application|{ordinal:010}`. Append-only.
pub const LIFECYCLE_TRANSITION_ROWS: &str = "tenancy/lifecycle-transition";
/// The one credential of an application, keyed by the application.
pub const CREDENTIAL_ROWS: &str = "tenancy/credential";
pub const ATTEMPT_ROWS: &str = "tenancy/attempt";
/// The one application of a system-created singleton tenant.
pub const SINGLETON_ROWS: &str = "tenancy/singleton";

const META_KEY: &str = "-";

#[derive(PartialEq, Serialize)]
struct LifecycleRow<'a> {
    application: &'a ApplicationId,
    current: ApplicationLifecycleState,
    last_effective_at: Option<UnixSeconds>,
    transition_count: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LifecycleRowWire {
    application: ApplicationId,
    current: ApplicationLifecycleState,
    last_effective_at: Option<UnixSeconds>,
    transition_count: u64,
}

#[derive(PartialEq, Serialize)]
struct AttemptRow<'a> {
    attempt: &'a AttemptId,
    digest: &'a str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AttemptRowWire {
    attempt: AttemptId,
    digest: String,
}

#[derive(PartialEq, Serialize)]
struct SingletonRow<'a> {
    tenant: &'a TenantId,
    owner: &'a ApplicationId,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SingletonRowWire {
    tenant: TenantId,
    owner: ApplicationId,
}

/// A row's value, typed, so a change is found by comparing values and only changed rows are
/// encoded.
#[derive(PartialEq, Serialize)]
#[serde(untagged)]
enum RowValue<'a> {
    Meta(&'a GenesisRegistryState),
    Tenant(&'a TenantRecord),
    Application(&'a ApplicationRecord),
    Lifecycle(LifecycleRow<'a>),
    Transition(&'a LifecycleTransition),
    Credential(&'a ApplicationCredential),
    Attempt(AttemptRow<'a>),
    Singleton(SingletonRow<'a>),
}

struct Row<'a> {
    collection: &'static str,
    key: String,
    tenant: Option<&'a TenantId>,
    value: RowValue<'a>,
}

impl RowValue<'_> {
    /// Equal values; a value both states share (the same allocation) is equal without a
    /// field-by-field comparison.
    fn same_as(&self, other: &Self) -> bool {
        let shared = match (self, other) {
            (Self::Meta(left), Self::Meta(right)) => std::ptr::eq(*left, *right),
            (Self::Tenant(left), Self::Tenant(right)) => std::ptr::eq(*left, *right),
            (Self::Application(left), Self::Application(right)) => std::ptr::eq(*left, *right),
            (Self::Transition(left), Self::Transition(right)) => std::ptr::eq(*left, *right),
            (Self::Credential(left), Self::Credential(right)) => std::ptr::eq(*left, *right),
            _ => false,
        };
        shared || self == other
    }
}

impl Row<'_> {
    fn same_as(&self, other: &Self) -> bool {
        self.tenant == other.tenant && self.value.same_as(&other.value)
    }

    fn encode(&self) -> Result<RowChange, TenancyError> {
        let value =
            serde_json::to_vec(&self.value).map_err(|error| TenancyError::RecordSerialization {
                reason: error.to_string(),
            })?;
        Ok(RowChange {
            collection: self.collection,
            key: self.key.clone(),
            tenant: self.tenant.map(|tenant| tenant.as_str().to_owned()),
            value: Some(value),
        })
    }

    fn deletion(&self) -> RowChange {
        RowChange {
            collection: self.collection,
            key: self.key.clone(),
            tenant: self.tenant.map(|tenant| tenant.as_str().to_owned()),
            value: None,
        }
    }
}

fn ordinal_key(application: &ApplicationId, ordinal: u64) -> String {
    format!("{application}|{ordinal:010}")
}

impl ApplicationRegistry {
    /// The tenant an application belongs to.
    fn owner_of(&self, application: &ApplicationId) -> Option<&TenantId> {
        self.applications
            .get(application)
            .map(ApplicationRecord::owning_tenant)
    }

    fn meta_row(&self) -> Option<Row<'_>> {
        match &self.genesis {
            GenesisRegistryState::Completed(_) => Some(Row {
                collection: META_ROWS,
                key: META_KEY.to_owned(),
                tenant: None,
                value: RowValue::Meta(&self.genesis),
            }),
            GenesisRegistryState::NeverAttempted => None,
        }
    }

    fn tenant_row(&self, tenant: &TenantId) -> Option<Row<'_>> {
        let record = self.tenants.get(tenant)?;
        let tenant = record.tenant();
        Some(Row {
            collection: TENANT_ROWS,
            key: tenant.as_str().to_owned(),
            tenant: Some(tenant),
            value: RowValue::Tenant(record),
        })
    }

    fn application_row(&self, application: &ApplicationId) -> Option<Row<'_>> {
        let record = self.applications.get(application)?;
        Some(Row {
            collection: APPLICATION_ROWS,
            key: application.as_str().to_owned(),
            tenant: Some(record.owning_tenant()),
            value: RowValue::Application(record),
        })
    }

    fn lifecycle_row(&self, application: &ApplicationId) -> Option<Row<'_>> {
        let history = self.histories.get(application)?;
        Some(Row {
            collection: LIFECYCLE_ROWS,
            key: application.as_str().to_owned(),
            tenant: self.owner_of(application),
            value: RowValue::Lifecycle(LifecycleRow {
                application: history.application(),
                current: history.current_state(),
                last_effective_at: history.last_effective_at(),
                transition_count: history.transitions().len() as u64,
            }),
        })
    }

    fn transition_row(&self, application: &ApplicationId, ordinal: u64) -> Option<Row<'_>> {
        let history = self.histories.get(application)?;
        let transition = history.transitions().get(usize::try_from(ordinal).ok()?)?;
        Some(Row {
            collection: LIFECYCLE_TRANSITION_ROWS,
            key: ordinal_key(application, ordinal),
            tenant: self.owner_of(application),
            value: RowValue::Transition(transition),
        })
    }

    fn credential_row(&self, application: &ApplicationId) -> Option<Row<'_>> {
        let credential = self.credentials.credential(application)?;
        Some(Row {
            collection: CREDENTIAL_ROWS,
            key: application.as_str().to_owned(),
            tenant: self.owner_of(application),
            value: RowValue::Credential(credential),
        })
    }

    fn attempt_row<'a>(&'a self, attempt: &'a AttemptId) -> Option<Row<'a>> {
        let digest = self.attempts.get(attempt)?.as_str();
        Some(Row {
            collection: ATTEMPT_ROWS,
            key: attempt.as_str().to_owned(),
            tenant: None,
            value: RowValue::Attempt(AttemptRow { attempt, digest }),
        })
    }

    fn singleton_row<'a>(&'a self, tenant: &'a TenantId) -> Option<Row<'a>> {
        let owner = self.singleton_owner.get(tenant)?;
        Some(Row {
            collection: SINGLETON_ROWS,
            key: tenant.as_str().to_owned(),
            tenant: Some(tenant),
            value: RowValue::Singleton(SingletonRow { tenant, owner }),
        })
    }

    /// Visit every row, collection by collection, each in its entity's key order.
    fn each_row<'a>(
        &'a self,
        mut visit: impl FnMut(Row<'a>) -> Result<(), TenancyError>,
    ) -> Result<(), TenancyError> {
        if let Some(row) = self.meta_row() {
            visit(row)?;
        }
        for (tenant, _) in self.tenants.sorted_iter() {
            if let Some(row) = self.tenant_row(tenant) {
                visit(row)?;
            }
        }
        for (application, _) in self.applications.sorted_iter() {
            if let Some(row) = self.application_row(application) {
                visit(row)?;
            }
        }
        let histories: Vec<(&ApplicationId, &LifecycleHistory)> =
            self.histories.sorted_iter().collect();
        for (application, _) in &histories {
            if let Some(row) = self.lifecycle_row(application) {
                visit(row)?;
            }
        }
        for (application, history) in &histories {
            for ordinal in 0..history.transitions().len() as u64 {
                if let Some(row) = self.transition_row(application, ordinal) {
                    visit(row)?;
                }
            }
        }
        for credential in self.credentials.sorted_iter() {
            if let Some(row) = self.credential_row(credential.application()) {
                visit(row)?;
            }
        }
        for (attempt, _) in self.attempts.sorted_iter() {
            if let Some(row) = self.attempt_row(attempt) {
                visit(row)?;
            }
        }
        for (tenant, _) in self.singleton_owner.sorted_iter() {
            if let Some(row) = self.singleton_row(tenant) {
                visit(row)?;
            }
        }
        Ok(())
    }

    /// Every row of the registry, as a genesis commit writes them. Refused, emitting nothing,
    /// unless [`Self::check_committable`] passes.
    pub fn rows(&self, mut emit: impl FnMut(RowChange)) -> Result<(), TenancyError> {
        self.check_committable()?;
        self.each_row(|row| {
            emit(row.encode()?);
            Ok(())
        })
    }

    /// The rows written and deleted since `base`, draining the touched keys.
    ///
    /// Correct when `base` is the registry as it stood when the touched keys were last drained
    /// (or a registry they were never set on, such as one just restored or loaded): only a
    /// touched key is compared, and a touched key whose value is unchanged yields nothing. The
    /// keys are drained even if encoding fails, so the caller must then discard this registry.
    pub fn take_changes(
        &mut self,
        base: &Self,
        mut emit: impl FnMut(RowChange),
    ) -> Result<(), TenancyError> {
        self.take_changes_with_base(base, |row, _| emit(row))
    }

    /// [`Self::take_changes`], also reporting whether `base` held the emitted row's exact key.
    /// Presence is independent of the witness index: `true` means replacement or deletion,
    /// and `false` means insertion.
    ///
    /// This is the change capture a commit writes, so it first runs
    /// [`Self::check_committable`]; a refusal emits nothing and drains nothing.
    pub fn take_changes_with_base(
        &mut self,
        base: &Self,
        emit: impl FnMut(RowChange, bool),
    ) -> Result<(), TenancyError> {
        self.check_committable()?;
        self.capture_changes(base, emit)
    }

    /// The change capture itself, without the commit checks: the test oracle compares it
    /// against a full row diff after every command, including the in-memory transients a
    /// commit refuses.
    pub(crate) fn capture_changes(
        &mut self,
        base: &Self,
        mut emit: impl FnMut(RowChange, bool),
    ) -> Result<(), TenancyError> {
        let tenants = self.tenants.take_dirty();
        let applications = self.applications.take_dirty();
        let histories = self.histories.take_dirty();
        let credentials = self.credentials.take_touched_applications();
        let attempts = self.attempts.take_dirty();
        let singletons = self.singleton_owner.take_dirty();

        let this = &*self;
        let mut compare = |before: Option<Row<'_>>, after: Option<Row<'_>>| {
            match (before, after) {
                (Some(before), Some(after)) if before.same_as(&after) => {}
                (before, Some(after)) => emit(after.encode()?, before.is_some()),
                (Some(before), None) => emit(before.deletion(), true),
                (None, None) => {}
            }
            Ok::<(), TenancyError>(())
        };

        compare(base.meta_row(), this.meta_row())?;
        for tenant in &tenants {
            compare(base.tenant_row(tenant), this.tenant_row(tenant))?;
        }
        for application in &applications {
            compare(
                base.application_row(application),
                this.application_row(application),
            )?;
        }
        // Lifecycle, transition and credential rows carry the application's owner as their tenant,
        // so they are compared wherever the owner may have changed too.
        let history_keys: BTreeSet<&ApplicationId> =
            histories.iter().chain(&applications).collect();
        let credential_keys: BTreeSet<&ApplicationId> =
            credentials.iter().chain(&applications).collect();
        for application in &history_keys {
            compare(
                base.lifecycle_row(application),
                this.lifecycle_row(application),
            )?;
        }
        for application in &history_keys {
            let before = base.histories.get(*application);
            let after = this.histories.get(*application);
            if let (Some(before), Some(after)) = (before, after)
                && std::ptr::eq(before, after)
                && base.owner_of(application) == this.owner_of(application)
            {
                continue;
            }
            let length = |history: Option<&LifecycleHistory>| {
                history.map_or(0, |history| history.transitions().len())
            };
            for ordinal in 0..length(before).max(length(after)) as u64 {
                compare(
                    base.transition_row(application, ordinal),
                    this.transition_row(application, ordinal),
                )?;
            }
        }
        for application in &credential_keys {
            compare(
                base.credential_row(application),
                this.credential_row(application),
            )?;
        }
        for attempt in &attempts {
            compare(base.attempt_row(attempt), this.attempt_row(attempt))?;
        }
        for tenant in &singletons {
            compare(base.singleton_row(tenant), this.singleton_row(tenant))?;
        }
        Ok(())
    }
}

/// Rebuilds a registry from rows presented in any order.
///
/// [`Self::accept`] decodes each row through its record's checked codec and refuses a row whose
/// key or tenant disagrees with its content, a duplicate, an unknown collection and a deletion.
/// [`Self::finish`] reassembles the histories (transition rows gapless from ordinal 0 to the
/// count in the lifecycle row), derives the credential bindings, and runs every cross-record
/// check of the registry. Nothing here bounds the number of rows.
pub struct RegistryLoader {
    genesis: Option<GenesisRegistryState>,
    tenants: CowMap<TenantId, TenantRecord>,
    applications: CowMap<ApplicationId, ApplicationRecord>,
    lifecycles: BTreeMap<ApplicationId, LifecycleRowWire>,
    transitions: BTreeMap<ApplicationId, BTreeMap<u64, LifecycleTransition>>,
    credentials: CowMap<ApplicationId, ApplicationCredential>,
    attempts: CowMap<AttemptId, String>,
    singleton_owner: CowMap<TenantId, ApplicationId>,
    /// The tenant column of each application-scoped row (lifecycle, transition, credential), checked
    /// against the application's owner once every row is in.
    claimed_tenants: BTreeMap<ApplicationId, Option<String>>,
}

impl Default for RegistryLoader {
    fn default() -> Self {
        Self::new()
    }
}

fn refuse(detail: String) -> TenancyError {
    TenancyError::RestoreRevalidationFailed { detail }
}

fn decode<T: DeserializeOwned>(row: &RowChange, value: &[u8]) -> Result<T, TenancyError> {
    serde_json::from_slice(value).map_err(|error| {
        refuse(format!(
            "row {} {} does not decode: {error}",
            row.collection, row.key
        ))
    })
}

fn require_key(row: &RowChange, content: &str) -> Result<(), TenancyError> {
    if row.key != content {
        return Err(refuse(format!(
            "row {} {} holds content naming {content}",
            row.collection, row.key
        )));
    }
    Ok(())
}

fn require_tenant(row: &RowChange, expected: Option<&str>) -> Result<(), TenancyError> {
    if row.tenant.as_deref() != expected {
        return Err(refuse(format!(
            "row {} {} carries tenant {:?} but its content belongs to {expected:?}",
            row.collection, row.key, row.tenant
        )));
    }
    Ok(())
}

fn duplicate(row: &RowChange) -> TenancyError {
    refuse(format!(
        "row {} {} is presented twice",
        row.collection, row.key
    ))
}

/// `application|{number:010}`, exactly as [`ordinal_key`] writes it.
fn split_ordinal_key(row: &RowChange) -> Result<(ApplicationId, u64), TenancyError> {
    let malformed = || {
        refuse(format!(
            "row {} key {} is malformed",
            row.collection, row.key
        ))
    };
    let (application, number) = row.key.split_once('|').ok_or_else(malformed)?;
    if number.len() != 10 || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(malformed());
    }
    let number = number.parse::<u64>().map_err(|_| malformed())?;
    let application = ApplicationId::new(application).map_err(|_| malformed())?;
    Ok((application, number))
}

impl RegistryLoader {
    pub fn new() -> Self {
        Self {
            genesis: None,
            tenants: CowMap::with_depth(Depth::Two),
            applications: CowMap::with_depth(Depth::Two),
            lifecycles: BTreeMap::new(),
            transitions: BTreeMap::new(),
            credentials: CowMap::with_depth(Depth::Two),
            attempts: CowMap::with_depth(Depth::Two),
            singleton_owner: CowMap::with_depth(Depth::Two),
            claimed_tenants: BTreeMap::new(),
        }
    }

    fn claim_tenant(
        &mut self,
        row: &RowChange,
        application: &ApplicationId,
    ) -> Result<(), TenancyError> {
        match self.claimed_tenants.get(application) {
            Some(claimed) if claimed != &row.tenant => Err(refuse(format!(
                "row {} {} carries tenant {:?} but another row of {application} carries {claimed:?}",
                row.collection, row.key, row.tenant
            ))),
            Some(_) => Ok(()),
            None => {
                self.claimed_tenants
                    .insert(application.clone(), row.tenant.clone());
                Ok(())
            }
        }
    }

    pub fn accept(&mut self, row: &RowChange) -> Result<(), TenancyError> {
        let Some(value) = row.value.as_deref() else {
            return Err(refuse(format!(
                "row {} {} is a deletion, not a row",
                row.collection, row.key
            )));
        };
        match row.collection {
            META_ROWS => {
                require_key(row, META_KEY)?;
                require_tenant(row, None)?;
                let genesis: GenesisRegistryState = decode(row, value)?;
                if genesis.requires_genesis() {
                    return Err(refuse(
                        "the tenancy meta row must record a completed genesis".to_owned(),
                    ));
                }
                if self.genesis.replace(genesis).is_some() {
                    return Err(duplicate(row));
                }
            }
            TENANT_ROWS => {
                let record: TenantRecord = decode(row, value)?;
                require_key(row, record.tenant().as_str())?;
                require_tenant(row, Some(record.tenant().as_str()))?;
                if self
                    .tenants
                    .insert(record.tenant().clone(), record)
                    .is_some()
                {
                    return Err(duplicate(row));
                }
            }
            APPLICATION_ROWS => {
                let record: ApplicationRecord = decode(row, value)?;
                require_key(row, record.application().as_str())?;
                require_tenant(row, Some(record.owning_tenant().as_str()))?;
                if self
                    .applications
                    .insert(record.application().clone(), record)
                    .is_some()
                {
                    return Err(duplicate(row));
                }
            }
            LIFECYCLE_ROWS => {
                let lifecycle: LifecycleRowWire = decode(row, value)?;
                require_key(row, lifecycle.application.as_str())?;
                let application = lifecycle.application.clone();
                self.claim_tenant(row, &application)?;
                if self.lifecycles.insert(application, lifecycle).is_some() {
                    return Err(duplicate(row));
                }
            }
            LIFECYCLE_TRANSITION_ROWS => {
                let (application, ordinal) = split_ordinal_key(row)?;
                let transition: LifecycleTransition = decode(row, value)?;
                require_key(row, &ordinal_key(&transition.application, ordinal))?;
                self.claim_tenant(row, &application)?;
                if self
                    .transitions
                    .entry(application)
                    .or_default()
                    .insert(ordinal, transition)
                    .is_some()
                {
                    return Err(duplicate(row));
                }
            }
            CREDENTIAL_ROWS => {
                let credential: ApplicationCredential = decode(row, value)?;
                let application = credential.application().clone();
                require_key(row, application.as_str())?;
                self.claim_tenant(row, &application)?;
                if self.credentials.insert(application, credential).is_some() {
                    return Err(duplicate(row));
                }
            }
            ATTEMPT_ROWS => {
                let attempt: AttemptRowWire = decode(row, value)?;
                require_key(row, attempt.attempt.as_str())?;
                require_tenant(row, None)?;
                if self
                    .attempts
                    .insert(attempt.attempt, attempt.digest)
                    .is_some()
                {
                    return Err(duplicate(row));
                }
            }
            SINGLETON_ROWS => {
                let singleton: SingletonRowWire = decode(row, value)?;
                require_key(row, singleton.tenant.as_str())?;
                require_tenant(row, Some(singleton.tenant.as_str()))?;
                if self
                    .singleton_owner
                    .insert(singleton.tenant, singleton.owner)
                    .is_some()
                {
                    return Err(duplicate(row));
                }
            }
            other => {
                return Err(refuse(format!(
                    "row collection {other} does not belong to the tenancy registry"
                )));
            }
        }
        Ok(())
    }

    pub fn finish(self) -> Result<ApplicationRegistry, TenancyError> {
        let Self {
            genesis,
            tenants,
            applications,
            lifecycles,
            mut transitions,
            credentials,
            attempts,
            singleton_owner,
            claimed_tenants,
        } = self;

        let mut histories = BTreeMap::new();
        for (application, lifecycle) in lifecycles {
            let mut recorded = transitions.remove(&application).unwrap_or_default();
            let mut ordered = Vec::with_capacity(recorded.len());
            for ordinal in 0..lifecycle.transition_count {
                let Some(transition) = recorded.remove(&ordinal) else {
                    return Err(refuse(format!(
                        "the lifecycle of {application} counts {} transitions but ordinal \
                         {ordinal} has no row",
                        lifecycle.transition_count
                    )));
                };
                ordered.push(transition);
            }
            if let Some((ordinal, _)) = recorded.first_key_value() {
                return Err(refuse(format!(
                    "transition ordinal {ordinal} of {application} lies beyond the {} its \
                     lifecycle counts",
                    lifecycle.transition_count
                )));
            }
            let history = LifecycleHistory::replay(LifecycleHistoryWire {
                application: lifecycle.application,
                current: lifecycle.current,
                last_effective_at: lifecycle.last_effective_at,
                transitions: ordered,
            })?;
            histories.insert(application, history);
        }
        if let Some((application, _)) = transitions.first_key_value() {
            return Err(refuse(format!(
                "transition rows name {application}, which has no lifecycle row"
            )));
        }

        let registry = ApplicationRegistry::validated(ApplicationRegistry {
            tenants,
            applications,
            histories: cow_map(histories),
            credentials: CredentialLedger::from_credentials(credentials)?,
            attempts,
            singleton_owner,
            genesis: genesis.unwrap_or_default(),
        })?;

        for (application, claimed) in claimed_tenants {
            let owner = registry.owner_of(&application).map(TenantId::as_str);
            if owner != claimed.as_deref() {
                return Err(refuse(format!(
                    "rows of {application} carry tenant {claimed:?} but it belongs to {owner:?}"
                )));
            }
        }
        Ok(registry)
    }
}

#[cfg(test)]
const FULL_DIFF_EVERY_COMMAND_UP_TO: usize = 512;
#[cfg(test)]
const FULL_DIFF_STRIDE: usize = 64;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
impl ApplicationRegistry {
    /// Every row, keyed by collection and key.
    pub(crate) fn row_map(&self) -> BTreeMap<(&'static str, String), RowChange> {
        let mut rows = BTreeMap::new();
        self.each_row(|row| {
            let row = row.encode()?;
            let key = (row.collection, row.key.clone());
            assert!(rows.insert(key, row).is_none(), "a row is emitted twice");
            Ok(())
        })
        .unwrap();
        rows
    }

    /// The change set from `base` to `self` computed by brute force over every row.
    pub(crate) fn full_row_diff(&self, base: &Self) -> BTreeMap<(&'static str, String), RowChange> {
        let mut before: BTreeMap<(&'static str, String), Row<'_>> = BTreeMap::new();
        base.each_row(|row| {
            before.insert((row.collection, row.key.clone()), row);
            Ok(())
        })
        .unwrap();
        let mut diff = BTreeMap::new();
        self.each_row(|after| {
            let key = (after.collection, after.key.clone());
            match before.remove(&key) {
                Some(previous) if previous.same_as(&after) => {}
                _ => {
                    diff.insert(key, after.encode()?);
                }
            }
            Ok(())
        })
        .unwrap();
        for (key, removed) in before {
            diff.insert(key, removed.deletion());
        }
        diff
    }

    /// The targeted change set from `base`, taken from a copy so the live touched keys stay.
    pub(crate) fn targeted_changes(
        &self,
        base: &Self,
    ) -> BTreeMap<(&'static str, String), RowChange> {
        let mut probe = self.clone();
        let mut changes = BTreeMap::new();
        probe
            .capture_changes(base, |change, _| {
                let key = (change.collection, change.key.clone());
                assert!(
                    changes.insert(key, change).is_none(),
                    "a change is emitted twice"
                );
            })
            .unwrap();
        changes
    }

    /// After every refused command: no state and no change set. After a successful command: the
    /// targeted change set equals the full row diff. The full diff is O(registry), so above
    /// [`FULL_DIFF_EVERY_COMMAND_UP_TO`] entities it runs at every [`FULL_DIFF_STRIDE`]th size,
    /// which keeps a test that registers thousands of applications linear while still checking
    /// large registries.
    pub(super) fn assert_change_capture(&self, before: &Self, refusal: Option<&TenancyError>) {
        match refusal {
            Some(error) => {
                assert!(
                    self == before,
                    "a refused command ({error:?}) wrote state before refusing"
                );
                let targeted = self.targeted_changes(before);
                assert!(
                    targeted.is_empty(),
                    "a refused command ({error:?}) left a change set: {targeted:?}"
                );
            }
            None => {
                let size = self.tenants.len() + self.applications.len();
                if size <= FULL_DIFF_EVERY_COMMAND_UP_TO || size.is_multiple_of(FULL_DIFF_STRIDE) {
                    let mut base_keys = BTreeSet::new();
                    before
                        .each_row(|row| {
                            base_keys.insert((row.collection, row.key));
                            Ok(())
                        })
                        .unwrap();
                    self.clone()
                        .capture_changes(before, |row, held| {
                            assert_eq!(
                                held,
                                base_keys.contains(&(row.collection, row.key)),
                                "incorrect base presence"
                            );
                        })
                        .unwrap();
                    assert_eq!(
                        self.targeted_changes(before),
                        self.full_row_diff(before),
                        "the targeted change set differs from the full row diff"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod capture_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn capture_reports_exact_base_presence_and_preserves_the_wrapper() {
        // A committable base: the commit capture refuses a pre-genesis registry that holds
        // anything.
        let mut base = crate::registry::tests::registry_after_genesis();
        let old = AttemptId::new("old").unwrap();
        let deleted = AttemptId::new("deleted").unwrap();
        let new = AttemptId::new("new").unwrap();
        let transient = AttemptId::new("transient").unwrap();
        base.attempts.insert(old.clone(), "before".to_owned());
        base.attempts.insert(deleted.clone(), "before".to_owned());
        base.take_changes(&base.clone(), |_| {}).unwrap();
        let mut live = base.clone();
        live.attempts.insert(old, "after".to_owned());
        live.attempts.remove(&deleted);
        live.attempts.insert(new, "after".to_owned());
        live.attempts
            .insert(transient.clone(), "temporary".to_owned());
        live.attempts.remove(&transient);
        let mut legacy = Vec::new();
        live.clone()
            .take_changes(&base, |row| legacy.push(row))
            .unwrap();
        let mut captured = Vec::new();
        live.take_changes_with_base(&base, |row, held| captured.push((row, held)))
            .unwrap();
        assert_eq!(
            legacy,
            captured
                .iter()
                .map(|(row, _)| row.clone())
                .collect::<Vec<_>>()
        );
        assert_eq!(captured.len(), 3);
        for (row, held) in &captured {
            assert_eq!(*held, row.key != "new");
            assert_eq!(row.value.is_none(), row.key == "deleted");
        }
        live.take_changes_with_base(&base, |_, _| panic!("touches were not drained"))
            .unwrap();
        let base = live.clone();
        live.attempts
            .insert(AttemptId::new("old").unwrap(), "after".to_owned());
        live.take_changes_with_base(&base, |_, _| panic!("unchanged touch emitted a row"))
            .unwrap();
    }
}
