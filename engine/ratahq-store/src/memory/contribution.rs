use std::collections::BTreeMap;

use super::{InMemoryStore, State};
use ratahq_engine::OperatorPrincipal;

use crate::{
    ContributionChainHead, ContributionLedgerStore, ContributionProjectionCounts,
    ContributionProjectionPage, ContributionProjectionQuery, ContributionProjectionState,
    ContributionRecordKind, ContributionScopePosition, StoreError, StoredContributionRecord,
    check_contribution_projection_query, check_contribution_record_chain,
    check_contribution_record_key, check_contribution_scope_claims_read,
    check_stored_contribution_record, contribution_kind_tag, contribution_projection_row_admitted,
};

/// The row at `index` of an operator's ledger, digest-checked.
fn verified(
    state: &State,
    operator: &OperatorPrincipal,
    index: Option<&usize>,
) -> Result<Option<StoredContributionRecord>, StoreError> {
    index
        .and_then(|index| {
            state
                .contribution_records
                .get(operator.as_str())
                .and_then(|rows| rows.get(*index))
        })
        .map(|row| {
            check_stored_contribution_record(row)?;
            Ok(row.clone())
        })
        .transpose()
}

/// The latest claim version of every record key in `scope`, by record key.
fn scope_claims<'a>(
    state: &'a State,
    operator: &OperatorPrincipal,
    scope: &str,
) -> impl Iterator<Item = (&'a str, &'a StoredContributionRecord)> + 'a {
    let rows = state
        .contribution_records
        .get(operator.as_str())
        .map_or(&[][..], Vec::as_slice);
    state
        .contribution_scope_claims
        .get(&(operator.to_string(), scope.to_owned()))
        .into_iter()
        .flat_map(|claims| claims.iter())
        .filter_map(move |(key, index)| rows.get(*index).map(|row| (key.as_str(), row)))
}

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
            verified(
                state,
                operator,
                state.contribution_latest.get(&(
                    operator.to_string(),
                    contribution_kind_tag(kind),
                    record_key.to_owned(),
                )),
            )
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
            verified(
                state,
                operator,
                state.contribution_first_in_scope.get(&(
                    operator.to_string(),
                    contribution_kind_tag(kind),
                    scope_key.to_owned(),
                )),
            )
        })?
    }

    async fn contribution_scope_claims(
        &self,
        operator: &OperatorPrincipal,
        scope_key: &str,
        after: Option<ContributionScopePosition>,
        limit: u16,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        check_contribution_scope_claims_read(scope_key, limit)?;
        self.with_state(|state| {
            let order = |position: ContributionScopePosition| {
                std::cmp::Reverse((position.activity_at, position.sequence))
            };
            let mut newest = scope_claims(state, operator, scope_key)
                .map(|(_, row)| (order(ContributionScopePosition::of(row)), row))
                .filter(|(place, _)| after.is_none_or(|after| *place > order(after)))
                .collect::<Vec<_>>();
            newest.sort_by_key(|(place, _)| *place);
            newest
                .into_iter()
                .take(usize::from(limit) + 1)
                .map(|(_, row)| {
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
            // The contract binds a record key to one scope, so the union over the authorized
            // scopes holds each key at most once.
            let latest = query
                .scope_keys
                .iter()
                .flat_map(|scope| scope_claims(state, operator, scope))
                .collect::<BTreeMap<_, _>>();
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeMap;

    use super::super::InMemoryStore;
    use crate::conformance::support::{
        commit_operation, operation, projection_query, publish_head, record, sealed, write,
    };
    use crate::*;
    use ratahq_engine::OperatorPrincipal;

    fn operator(value: &str) -> OperatorPrincipal {
        OperatorPrincipal::new(value).unwrap()
    }

    #[tokio::test]
    async fn contribution_reads_select_scope_versions_and_refuse_corruption() {
        let store = InMemoryStore::new();
        crate::conformance::check_contribution_reads_select_scope_versions(&store)
            .await
            .unwrap();
        let principal = operator("read-scopes");
        let rows = store.list_contribution_records(&principal).await.unwrap();
        assert_eq!(rows.len(), 5);
        // Payload digests are checked only for rows a read returns.
        store
            .with_state(|state| {
                let stored = state
                    .contribution_records
                    .get_mut(principal.as_str())
                    .unwrap();
                for index in [0, 2, 3] {
                    stored[index].record_bytes = b"corrupt-unselected-payload".to_vec();
                }
            })
            .unwrap();
        assert_eq!(
            store
                .contribution_projection(&principal, &projection_query("subject"))
                .await
                .unwrap()
                .records,
            vec![rows[1].clone(), rows[4].clone()]
        );
        assert!(matches!(
            store.list_contribution_records(&principal).await,
            Err(StoreError::Backend { .. })
        ));
        store
            .with_state(|state| {
                state
                    .contribution_records
                    .get_mut(principal.as_str())
                    .unwrap()[1]
                    .record_bytes = b"corrupt-before-cursor".to_vec();
            })
            .unwrap();
        let mut cursor_query = projection_query("subject");
        cursor_query.after_record_key = Some("alpha".to_owned());
        let cursor_page = store
            .contribution_projection(&principal, &cursor_query)
            .await
            .unwrap();
        assert_eq!(cursor_page.records, vec![rows[4].clone()]);
        assert_eq!(
            cursor_page.counts_by_type,
            BTreeMap::from([(
                "work:review".to_owned(),
                ContributionProjectionCounts {
                    active: 2,
                    disputed: 0
                },
            )])
        );
        assert!(matches!(
            store
                .contribution_projection(&principal, &projection_query("subject"))
                .await,
            Err(StoreError::Backend { .. })
        ));

        let damaged = operator("damaged");
        let snapshot = sealed(b"sealed");
        let update = [record(
            ContributionRecordKind::Claim,
            "zeta",
            "subject",
            b"zeta-v2",
        )];
        publish_head(&store, &damaged, &snapshot, None)
            .await
            .unwrap();
        commit_operation(
            &store,
            &damaged,
            write(
                &snapshot,
                1,
                &operation("second", "second", 'b', 100),
                0,
                &update,
                0,
            ),
        )
        .await
        .unwrap();
        store
            .with_state(|state| {
                state
                    .contribution_records
                    .get_mut(damaged.as_str())
                    .unwrap()[0]
                    .record_bytes = b"tampered".to_vec();
            })
            .unwrap();
        assert!(matches!(
            store.contribution_chain_head(&damaged).await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store
                .latest_contribution_record(&damaged, ContributionRecordKind::Claim, "zeta")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store
                .first_contribution_record_in_scope(
                    &damaged,
                    ContributionRecordKind::Claim,
                    "subject"
                )
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store
                .contribution_projection(&damaged, &projection_query("subject"))
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_contribution_records(&damaged).await,
            Err(StoreError::Backend { .. })
        ));
        store
            .with_state(|state| {
                let row = &mut state
                    .contribution_records
                    .get_mut(damaged.as_str())
                    .unwrap()[0];
                row.record_bytes = update[0].record_bytes.clone();
                row.chain_sha256 = contribution_chain_genesis_sha256();
            })
            .unwrap();
        assert!(matches!(
            store.list_contribution_records(&damaged).await,
            Err(StoreError::Backend { .. })
        ));
        store
            .with_state(|state| {
                state
                    .contribution_records
                    .get_mut(damaged.as_str())
                    .unwrap()[0]
                    .projection = None;
            })
            .unwrap();
        assert!(matches!(
            store
                .latest_contribution_record(&damaged, ContributionRecordKind::Claim, "zeta")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store
                .contribution_projection(&damaged, &projection_query("subject"))
                .await,
            Err(StoreError::Backend { .. })
        ));
    }
}
