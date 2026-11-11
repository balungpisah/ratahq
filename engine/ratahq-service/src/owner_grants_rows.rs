//! Owner grants as authority rows (R8, `docs/plans/2026-11-10-authority-rows-design.md`
//! section 1, "Owner grants" table): a full export, the change set of the commands since a
//! base, and a loader that rebuilds the authority through the same checks as the sealed
//! restore. Both kinds of row carry their tenant. The byte ledger and the membership index are
//! derived and have no rows.

use ratahq_state::RowChange;

use super::*;
use crate::client_auth::{AuthorityRowRefused, rows_refuse as refuse};

pub const GRANT_ROWS: &str = "grants/grant";
/// Keyed `{tenant}\u{1f}{application}\u{1f}{subject-handle}`.
pub const CONSENT_REVISION_ROWS: &str = "grants/consent-revision";

#[derive(PartialEq, Serialize)]
struct RevisionRow {
    revision: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevisionRowWire {
    revision: u64,
}

#[derive(PartialEq, Serialize)]
#[serde(untagged)]
enum RowValue<'a> {
    Grant(&'a StoredOwnerPresentationGrant),
    Revision(RevisionRow),
}

struct Row<'a> {
    collection: &'static str,
    key: String,
    tenant: &'a str,
    value: RowValue<'a>,
}

impl Row<'_> {
    fn same_as(&self, other: &Self) -> bool {
        let shared = match (&self.value, &other.value) {
            (RowValue::Grant(left), RowValue::Grant(right)) => std::ptr::eq(*left, *right),
            _ => false,
        };
        self.tenant == other.tenant && (shared || self.value == other.value)
    }

    fn encode(&self) -> Result<RowChange, AuthorityRowRefused> {
        let value = serde_json::to_vec(&self.value).map_err(|error| {
            refuse(format!(
                "row {} {} does not encode: {error}",
                self.collection, self.key
            ))
        })?;
        Ok(RowChange {
            collection: self.collection,
            key: self.key.clone(),
            tenant: Some(self.tenant.to_owned()),
            value: Some(value),
        })
    }

    fn deletion(&self) -> RowChange {
        RowChange {
            collection: self.collection,
            key: self.key.clone(),
            tenant: Some(self.tenant.to_owned()),
            value: None,
        }
    }
}

impl OwnerGrantAuthority {
    fn grant_row(&self, key: &str) -> Option<Row<'_>> {
        let grant = self.state.grants.get(key)?;
        Some(Row {
            collection: GRANT_ROWS,
            key: key.to_owned(),
            tenant: &grant.tenant_id,
            value: RowValue::Grant(grant),
        })
    }

    fn revision_row<'a>(&self, key: &'a str) -> Option<Row<'a>> {
        let revision = *self.state.consent_revisions.get(key)?;
        // Restore and the loader refuse a key that does not parse, so every held key does.
        let (tenant, _, _) = parse_owner_grant_consent_key(key)?;
        Some(Row {
            collection: CONSENT_REVISION_ROWS,
            key: key.to_owned(),
            tenant,
            value: RowValue::Revision(RevisionRow { revision }),
        })
    }

    fn each_row<'a>(
        &'a self,
        mut visit: impl FnMut(Row<'a>) -> Result<(), AuthorityRowRefused>,
    ) -> Result<(), AuthorityRowRefused> {
        for (key, _) in self.state.grants.sorted_iter() {
            if let Some(row) = self.grant_row(key) {
                visit(row)?;
            }
        }
        for (key, _) in self.state.consent_revisions.sorted_iter() {
            match self.revision_row(key) {
                Some(row) => visit(row)?,
                None => {
                    return Err(refuse(format!(
                        "consent revision key {key:?} names no tenant, application and subject"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Every row of the owner grants: genesis, tests and the change-capture oracle.
    pub fn rows(&self, mut emit: impl FnMut(RowChange)) -> Result<(), AuthorityRowRefused> {
        self.each_row(|row| {
            emit(row.encode()?);
            Ok(())
        })
    }

    /// The rows written and deleted since `base`, draining the touched keys; as
    /// [`crate::client_auth::ClientAuthAuthority::take_changes`].
    pub fn take_changes(
        &mut self,
        base: &Self,
        mut emit: impl FnMut(RowChange),
    ) -> Result<(), AuthorityRowRefused> {
        self.take_changes_with_base(base, |row, _| emit(row))
    }

    /// [`Self::take_changes`], also reporting whether `base` held each emitted row's key.
    pub(crate) fn take_changes_with_base(
        &mut self,
        base: &Self,
        mut emit: impl FnMut(RowChange, bool),
    ) -> Result<(), AuthorityRowRefused> {
        let grants = self.state.grants.take_dirty();
        let revisions = self.state.consent_revisions.take_dirty();
        self.memberships.take_dirty();
        let this = &*self;
        let mut compare = |before: Option<Row<'_>>, after: Option<Row<'_>>| {
            match (before, after) {
                (Some(before), Some(after)) if before.same_as(&after) => {}
                (before, Some(after)) => emit(after.encode()?, before.is_some()),
                (Some(before), None) => emit(before.deletion(), true),
                (None, None) => {}
            }
            Ok::<(), AuthorityRowRefused>(())
        };
        for key in &grants {
            compare(base.grant_row(key), this.grant_row(key))?;
        }
        for key in &revisions {
            compare(base.revision_row(key), this.revision_row(key))?;
        }
        Ok(())
    }
}

/// Rebuilds the owner grants from rows presented in any order. [`Self::accept`] refuses an
/// undecodable value, a key or tenant that disagrees with the content, a duplicate, an unknown
/// collection and a deletion; [`Self::finish`] runs the sealed restore's checks through the
/// same code (`OwnerGrantAuthority::restore`), which refuses a grant whose membership has no
/// consent-revision row and rebuilds the byte ledger and the membership index.
pub struct OwnerGrantLoader {
    state: OwnerGrantState,
}

impl Default for OwnerGrantLoader {
    fn default() -> Self {
        Self::new()
    }
}

fn require_tenant(row: &RowChange, expected: &str) -> Result<(), AuthorityRowRefused> {
    if row.tenant.as_deref() != Some(expected) {
        return Err(refuse(format!(
            "row {} {} carries tenant {:?} but its content belongs to {expected:?}",
            row.collection, row.key, row.tenant
        )));
    }
    Ok(())
}

impl OwnerGrantLoader {
    pub fn new() -> Self {
        Self {
            state: OwnerGrantState::default(),
        }
    }

    pub fn accept(&mut self, row: &RowChange) -> Result<(), AuthorityRowRefused> {
        let Some(value) = row.value.as_deref() else {
            return Err(refuse(format!(
                "row {} {} is a deletion, not a row",
                row.collection, row.key
            )));
        };
        let undecodable = |error: serde_json::Error| {
            refuse(format!(
                "row {} {} does not decode: {error}",
                row.collection, row.key
            ))
        };
        let duplicate = || {
            refuse(format!(
                "row {} {} is presented twice",
                row.collection, row.key
            ))
        };
        match row.collection {
            GRANT_ROWS => {
                let grant: StoredOwnerPresentationGrant =
                    serde_json::from_slice(value).map_err(undecodable)?;
                if row.key != owner_grant_key(&grant) {
                    return Err(refuse(format!(
                        "row {} {:?} holds a grant keyed {:?}",
                        row.collection,
                        row.key,
                        owner_grant_key(&grant)
                    )));
                }
                require_tenant(row, &grant.tenant_id)?;
                if self.state.grants.insert(row.key.clone(), grant).is_some() {
                    return Err(duplicate());
                }
            }
            CONSENT_REVISION_ROWS => {
                let revision: RevisionRowWire =
                    serde_json::from_slice(value).map_err(undecodable)?;
                let (tenant, _, _) = parse_owner_grant_consent_key(&row.key).ok_or_else(|| {
                    refuse(format!(
                        "row {} key {:?} names no tenant, application and subject",
                        row.collection, row.key
                    ))
                })?;
                require_tenant(row, tenant)?;
                if self
                    .state
                    .consent_revisions
                    .insert(row.key.clone(), revision.revision)
                    .is_some()
                {
                    return Err(duplicate());
                }
            }
            other => {
                return Err(refuse(format!(
                    "row collection {other} does not belong to the owner grants"
                )));
            }
        }
        Ok(())
    }

    pub fn finish(self) -> Result<OwnerGrantAuthority, AuthorityRowRefused> {
        let mut state = self.state;
        state.grants.take_dirty();
        state.consent_revisions.take_dirty();
        OwnerGrantAuthority::restore(state)
            .map_err(|error| refuse(format!("owner grant rows do not restore: {}", error.code())))
    }
}

#[cfg(test)]
type RowMap = std::collections::BTreeMap<(&'static str, String), RowChange>;

#[cfg(test)]
const FULL_CHECK_EVERY_COMMAND_UP_TO: usize = 512;
#[cfg(test)]
const FULL_CHECK_STRIDE: usize = 64;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
impl OwnerGrantAuthority {
    pub(crate) fn row_map(&self) -> RowMap {
        let mut rows = RowMap::new();
        self.rows(|row| {
            let key = (row.collection, row.key.clone());
            assert!(rows.insert(key, row).is_none(), "a row is emitted twice");
        })
        .unwrap();
        rows
    }

    pub(crate) fn full_row_diff(&self, base: &Self) -> RowMap {
        let mut before = std::collections::BTreeMap::new();
        base.each_row(|row| {
            before.insert((row.collection, row.key.clone()), row);
            Ok(())
        })
        .unwrap();
        let mut diff = RowMap::new();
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

    pub(crate) fn targeted_changes(&self, base: &Self) -> RowMap {
        let mut probe = self.clone();
        let mut changes = RowMap::new();
        probe
            .take_changes(base, |change| {
                let key = (change.collection, change.key.clone());
                assert!(
                    changes.insert(key, change).is_none(),
                    "a change is emitted twice"
                );
            })
            .unwrap();
        changes
    }

    pub(crate) fn load_from_rows(&self) -> Result<Self, AuthorityRowRefused> {
        let mut loader = OwnerGrantLoader::new();
        for row in self.row_map().values() {
            loader.accept(row)?;
        }
        loader.finish()
    }

    pub(crate) fn assert_rows_load_as_restore(&self) {
        let loaded = self.load_from_rows();
        let restored = Self::restore(self.state.clone());
        match (loaded, restored) {
            (Ok(loaded), Ok(restored)) => {
                assert_eq!(loaded, restored, "the row loader differs from the restore");
            }
            (Err(refused), Err(error)) => assert!(
                refused.detail.ends_with(error.code()),
                "the row loader refused for {refused} but the restore for {error:?}"
            ),
            (loaded, restored) => panic!(
                "the row loader and the restore disagree: {:?} against {:?}",
                loaded.map(|_| ()),
                restored.map(|_| ())
            ),
        }
    }

    pub(crate) fn assert_indexes_match_a_rebuild(&self) {
        assert!(
            self.memberships == membership_index(&self.state),
            "the membership index drifted from the grants"
        );
    }

    /// As the client authority's oracle; additionally, a refusal must have written nothing
    /// because every owner-grant command proves its refusals before its first write.
    pub(super) fn assert_change_capture(&self, before: &Self, refusal: Option<&ClientAuthError>) {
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
                let size = self.state.grants.len() + self.state.consent_revisions.len();
                if size <= FULL_CHECK_EVERY_COMMAND_UP_TO || size.is_multiple_of(FULL_CHECK_STRIDE)
                {
                    assert_eq!(
                        self.targeted_changes(before),
                        self.full_row_diff(before),
                        "the targeted change set differs from the full row diff"
                    );
                    self.assert_indexes_match_a_rebuild();
                    self.assert_rows_load_as_restore();
                }
            }
        }
    }
}
