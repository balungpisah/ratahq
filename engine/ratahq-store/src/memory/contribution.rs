use std::collections::BTreeMap;

use super::InMemoryStore;
use ratahq_engine::OperatorPrincipal;

use crate::{
    ContributionChainHead, ContributionLedgerStore, ContributionProjectionCounts,
    ContributionProjectionPage, ContributionProjectionQuery, ContributionProjectionState,
    ContributionRecordKind, StoreError, StoredContributionRecord,
    check_contribution_projection_query, check_contribution_record_chain,
    check_contribution_record_key, check_stored_contribution_record,
    contribution_projection_row_admitted,
};

impl ContributionLedgerStore for InMemoryStore {
    async fn list_contribution_records(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        self.with_state(|state| {
            let Some(rows) = state.contribution_records.get(operator.as_str()) else {
                return Ok(Vec::new());
            };
            for row in rows {
                check_stored_contribution_record(row)?;
            }
            check_contribution_record_chain(rows)?;
            Ok(rows.clone())
        })?
    }

    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ContributionChainHead>, StoreError> {
        self.with_state(|state| {
            state
                .contribution_records
                .get(operator.as_str())
                .and_then(|rows| rows.last())
                .map(|row| {
                    check_stored_contribution_record(row)?;
                    Ok(ContributionChainHead {
                        sequence: row.sequence,
                        chain_sha256: row.chain_sha256.clone(),
                    })
                })
                .transpose()
        })?
    }

    async fn latest_contribution_record(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        record_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(record_key)?;
        self.with_state(|state| {
            state
                .contribution_records
                .get(operator.as_str())
                .and_then(|rows| {
                    rows.iter()
                        .rev()
                        .find(|row| row.kind == kind && row.record_key == record_key)
                })
                .map(|row| {
                    check_stored_contribution_record(row)?;
                    Ok(row.clone())
                })
                .transpose()
        })?
    }

    async fn first_contribution_record_in_scope(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        scope_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(scope_key)?;
        self.with_state(|state| {
            state
                .contribution_records
                .get(operator.as_str())
                .and_then(|rows| {
                    rows.iter()
                        .find(|row| row.kind == kind && row.scope_key == scope_key)
                })
                .map(|row| {
                    check_stored_contribution_record(row)?;
                    Ok(row.clone())
                })
                .transpose()
        })?
    }

    async fn contribution_scope_claims(
        &self,
        operator: &OperatorPrincipal,
        scope_key: &str,
        limit: u16,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(scope_key)?;
        if limit == 0 {
            return Err(StoreError::Backend {
                reason: "contribution scope read limit must be positive".to_owned(),
            });
        }
        self.with_state(|state| {
            let mut latest = BTreeMap::new();
            if let Some(rows) = state.contribution_records.get(operator.as_str()) {
                for row in rows.iter().filter(|row| {
                    row.kind == ContributionRecordKind::Claim && row.scope_key == scope_key
                }) {
                    latest.insert(row.record_key.as_str(), row);
                }
            }
            let mut newest: Vec<&StoredContributionRecord> = latest.into_values().collect();
            newest.sort_by_key(|row| {
                (
                    std::cmp::Reverse(
                        row.projection
                            .as_ref()
                            .map_or(0, |fields| fields.activity_at),
                    ),
                    std::cmp::Reverse(row.sequence),
                )
            });
            newest
                .into_iter()
                .take(usize::from(limit) + 1)
                .map(|row| {
                    check_stored_contribution_record(row)?;
                    Ok(row.clone())
                })
                .collect()
        })?
    }

    async fn contribution_projection(
        &self,
        operator: &OperatorPrincipal,
        query: &ContributionProjectionQuery,
    ) -> Result<ContributionProjectionPage, StoreError> {
        check_contribution_projection_query(query)?;
        self.with_state(|state| {
            let mut latest = BTreeMap::new();
            if let Some(rows) = state.contribution_records.get(operator.as_str()) {
                for row in rows.iter().filter(|row| {
                    row.kind == ContributionRecordKind::Claim
                        && query.scope_keys.iter().any(|scope| scope == &row.scope_key)
                }) {
                    latest.insert(row.record_key.as_str(), row);
                }
            }
            let mut page = ContributionProjectionPage {
                snapshot_revision: state
                    .service_snapshots
                    .get(operator.as_str())
                    .map(|snapshot| snapshot.revision),
                ..ContributionProjectionPage::default()
            };
            let mut counts_by_type: BTreeMap<&str, ContributionProjectionCounts> = BTreeMap::new();
            let maximum = usize::from(query.limit) + 1;
            let mut page_bytes = 0_usize;
            for row in latest.into_values() {
                let fields = row.projection.as_ref().ok_or_else(|| StoreError::Backend {
                    reason: format!(
                        "stored contribution claim {} has no projection",
                        row.sequence
                    ),
                })?;
                if fields.grant_id != query.grant_id
                    || fields.purpose != query.purpose
                    || fields.recipient != query.recipient
                    || fields.consent_start > query.period_end
                    || fields.consent_end < query.period_start
                {
                    continue;
                }
                page.matched_grant = true;
                if fields.state == ContributionProjectionState::Ineligible
                    || fields.activity_at < query.period_start
                    || fields.activity_at > query.period_end
                    || (fields.confidential && query.purpose != "safety")
                {
                    continue;
                }
                let counts = counts_by_type
                    .entry(fields.signal_type.as_str())
                    .or_default();
                let count = if fields.state == ContributionProjectionState::Disputed {
                    &mut counts.disputed
                } else {
                    &mut counts.active
                };
                *count = count.checked_add(1).ok_or_else(|| StoreError::Backend {
                    reason: "contribution projection count is exhausted".to_owned(),
                })?;
                if page.records.len() < maximum
                    && contribution_projection_row_admitted(page.records.len(), page_bytes)
                    && query
                        .after_record_key
                        .as_deref()
                        .is_none_or(|cursor| row.record_key.as_str() > cursor)
                {
                    check_stored_contribution_record(row)?;
                    page_bytes = page_bytes.saturating_add(row.record_bytes.len());
                    page.records.push(row.clone());
                }
            }
            page.counts_by_type = counts_by_type
                .into_iter()
                .map(|(signal_type, counts)| (signal_type.to_owned(), counts))
                .collect();
            Ok(page)
        })?
    }
}
