use std::collections::BTreeMap;
use std::ops::Bound;

use super::{InMemoryStore, State, append};

use crate::{
    EvidenceDeliveryKey, EvidenceDeliveryPage, EvidenceErasureRequest, EvidencePayload,
    EvidencePutOutcome, EvidenceRecordEnvelope, EvidenceRecordKey, EvidenceRecordPage,
    EvidenceSnapshotCut, EvidenceTransitionEnvelope, EvidenceTransitionPage, EvidenceV2Store,
    MAX_EVIDENCE_LIFECYCLE_REVISION, MAX_JOURNAL_PAGE, SealedContinuityRoster, SnapshotRevision,
    StoreError, StoreEvent, StoredContinuityRoster, StoredEvidenceRecord,
    StoredEvidenceRecordCoordinate, StoredEvidenceTransition, StoredEvidenceTransitionCoordinate,
    TenantJournalRecord, bytes_sha256, check_continuity_roster, check_evidence_delivery_key,
    check_evidence_erasure_request, check_evidence_page_limit, check_evidence_record_envelope,
    check_evidence_record_key, check_evidence_transition_envelope, check_sha256, check_store_key,
    evidence_transition_witness_mismatch, stored_evidence_record_witness_mismatch,
};

fn verify_evidence_record_digests(stored: &StoredEvidenceRecord) -> Result<(), StoreError> {
    match stored_evidence_record_witness_mismatch(stored) {
        None => Ok(()),
        Some(mismatch) => {
            Err(mismatch.into_store_error(&format!("{}/{}", stored.record_kind, stored.record_id)))
        }
    }
}

fn verify_evidence_transition_digests(stored: &StoredEvidenceTransition) -> Result<(), StoreError> {
    match evidence_transition_witness_mismatch(
        &stored.transition_sha256,
        &bytes_sha256(&stored.transition_bytes),
    ) {
        None => Ok(()),
        Some(mismatch) => Err(mismatch.into_store_error(&stored.transition_id)),
    }
}

fn tenant_records<'a>(
    state: &'a State,
    tenant_id: &'a str,
) -> impl Iterator<Item = &'a StoredEvidenceRecord> + 'a {
    state
        .evidence_records
        .range((tenant_id.to_owned(), String::new(), String::new())..)
        .take_while(move |((tenant, _, _), _)| tenant == tenant_id)
        .map(|(_, stored)| stored)
}

fn tenant_transitions<'a>(
    state: &'a State,
    tenant_id: &'a str,
) -> impl Iterator<Item = &'a StoredEvidenceTransition> + 'a {
    state
        .evidence_transitions
        .range((tenant_id.to_owned(), String::new())..)
        .take_while(move |((tenant, _), _)| tenant == tenant_id)
        .map(|(_, stored)| stored)
}

impl EvidenceV2Store for InMemoryStore {
    async fn put_evidence_record(
        &self,
        envelope: &EvidenceRecordEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        check_evidence_record_envelope(envelope)?;
        let digest = bytes_sha256(&envelope.record_bytes);
        let recorded_at = self.now_unix_seconds()?;
        let envelope = envelope.clone();
        self.with_state(|state| {
            if let Some(bound) = state.evidence_deliveries.get(&envelope.delivery) {
                if bound == &digest {
                    return Ok(EvidencePutOutcome::DuplicateDelivery);
                }
                return Err(StoreError::IdempotencyConflict {
                    key: envelope.delivery.idempotency_key.clone(),
                });
            }
            let identity = (
                envelope.delivery.tenant_id.clone(),
                envelope.record_kind.clone(),
                envelope.record_id.clone(),
            );
            if let Some(existing) = state.evidence_records.get(&identity) {
                return match &existing.payload {
                    EvidencePayload::Available { .. } if existing.record_sha256 == digest => {
                        Err(StoreError::RecordRefused {
                            reason: format!(
                                "evidence record {}/{}/{} is already admitted under a different \
                                 delivery identity",
                                identity.0, identity.1, identity.2
                            ),
                        })
                    }
                    EvidencePayload::Available { .. } => Err(StoreError::ImmutableConflict {
                        key: format!(
                            "evidence record {}/{}/{}",
                            identity.0, identity.1, identity.2
                        ),
                    }),
                    EvidencePayload::Erased { .. } => Err(StoreError::RecordRefused {
                        reason: format!(
                            "erased evidence record {}/{}/{} cannot be re-admitted",
                            identity.0, identity.1, identity.2
                        ),
                    }),
                };
            }
            state.evidence_records.insert(
                identity.clone(),
                StoredEvidenceRecord {
                    tenant_id: identity.0.clone(),
                    record_kind: identity.1.clone(),
                    record_id: identity.2.clone(),
                    record_sha256: digest.clone(),
                    delivery: envelope.delivery.clone(),
                    payload: EvidencePayload::Available {
                        record_bytes: envelope.record_bytes,
                    },
                    tombstone_sha256: None,
                    lifecycle_revision: 0,
                },
            );
            state
                .evidence_deliveries
                .insert(envelope.delivery, digest.clone());
            append(
                state,
                recorded_at,
                StoreEvent::EvidenceRecordStored {
                    tenant_id: identity.0,
                    record_kind: identity.1,
                    record_id: identity.2,
                    record_sha256: digest.clone(),
                },
            );
            Ok(EvidencePutOutcome::Stored {
                record_sha256: digest,
            })
        })?
    }

    async fn get_evidence_record(
        &self,
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
    ) -> Result<Option<StoredEvidenceRecord>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        crate::check_key(record_kind, "evidence record kind")?;
        crate::check_key(record_id, "evidence record id")?;
        let identity = (
            tenant_id.to_owned(),
            record_kind.to_owned(),
            record_id.to_owned(),
        );
        self.with_state(|state| match state.evidence_records.get(&identity) {
            Some(stored) => {
                verify_evidence_record_digests(stored)?;
                Ok(Some(stored.clone()))
            }
            None => Ok(None),
        })?
    }

    async fn list_evidence_records(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecord>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            tenant_records(state, tenant_id)
                .map(|stored| {
                    verify_evidence_record_digests(stored)?;
                    Ok(stored.clone())
                })
                .collect()
        })?
    }

    async fn list_evidence_record_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecordCoordinate>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            tenant_records(state, tenant_id)
                .map(|stored| {
                    verify_evidence_record_digests(stored)?;
                    Ok(StoredEvidenceRecordCoordinate::from(stored))
                })
                .collect()
        })?
    }

    async fn put_evidence_transition(
        &self,
        envelope: &EvidenceTransitionEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        check_evidence_transition_envelope(envelope)?;
        let digest = bytes_sha256(&envelope.transition_bytes);
        let recorded_at = self.now_unix_seconds()?;
        let envelope = envelope.clone();
        self.with_state(|state| {
            if let Some(bound) = state.evidence_deliveries.get(&envelope.delivery) {
                if bound == &digest {
                    return Ok(EvidencePutOutcome::DuplicateDelivery);
                }
                return Err(StoreError::IdempotencyConflict {
                    key: envelope.delivery.idempotency_key.clone(),
                });
            }
            // The partition is part of the target identity: a transition can only ever
            // resolve a record inside its own tenant partition, so a foreign-tenant
            // target id simply resolves to "not stored" here.
            let target = (
                envelope.delivery.tenant_id.clone(),
                envelope.target_kind.clone(),
                envelope.target_id.clone(),
            );
            let Some(found) = state
                .evidence_records
                .get(&target)
                .map(|record| record.lifecycle_revision)
            else {
                return Err(StoreError::RecordRefused {
                    reason: format!(
                        "evidence transition targets record {}/{}/{} which is not stored",
                        target.0, target.1, target.2
                    ),
                });
            };
            if found != envelope.expected_lifecycle_revision {
                return Err(StoreError::RevisionConflict {
                    expected: Some(envelope.expected_lifecycle_revision),
                    found: Some(found),
                });
            }
            if found == MAX_EVIDENCE_LIFECYCLE_REVISION {
                return Err(StoreError::Backend {
                    reason: format!(
                        "evidence lifecycle revision numbering is exhausted for {}/{}/{}",
                        target.0, target.1, target.2
                    ),
                });
            }
            let transition_key = (
                envelope.delivery.tenant_id.clone(),
                envelope.transition_id.clone(),
            );
            if let Some(existing) = state.evidence_transitions.get(&transition_key) {
                return if existing.transition_sha256 == digest {
                    Err(StoreError::RecordRefused {
                        reason: format!(
                            "evidence transition {}/{} is already admitted under a different \
                             delivery identity",
                            transition_key.0, transition_key.1
                        ),
                    })
                } else {
                    Err(StoreError::ImmutableConflict {
                        key: format!(
                            "evidence transition {}/{}",
                            transition_key.0, transition_key.1
                        ),
                    })
                };
            }
            state.evidence_transitions.insert(
                transition_key,
                StoredEvidenceTransition {
                    tenant_id: envelope.delivery.tenant_id.clone(),
                    transition_id: envelope.transition_id.clone(),
                    target_kind: target.1.clone(),
                    target_id: target.2.clone(),
                    transition_sha256: digest.clone(),
                    delivery: envelope.delivery.clone(),
                    transition_bytes: envelope.transition_bytes,
                },
            );
            state
                .evidence_deliveries
                .insert(envelope.delivery, digest.clone());
            state
                .evidence_records
                .get_mut(&target)
                .ok_or_else(|| StoreError::Backend {
                    reason: format!(
                        "locked evidence record {}/{}/{} disappeared during transition",
                        target.0, target.1, target.2
                    ),
                })?
                .lifecycle_revision = found + 1;
            append(
                state,
                recorded_at,
                StoreEvent::EvidenceTransitionStored {
                    tenant_id: target.0,
                    transition_id: envelope.transition_id,
                    target_kind: target.1,
                    target_id: target.2,
                    transition_sha256: digest.clone(),
                },
            );
            Ok(EvidencePutOutcome::Stored {
                record_sha256: digest,
            })
        })?
    }

    async fn get_evidence_transition(
        &self,
        tenant_id: &str,
        transition_id: &str,
    ) -> Result<Option<StoredEvidenceTransition>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        crate::check_key(transition_id, "evidence transition id")?;
        let key = (tenant_id.to_owned(), transition_id.to_owned());
        self.with_state(|state| match state.evidence_transitions.get(&key) {
            Some(stored) => {
                verify_evidence_transition_digests(stored)?;
                Ok(Some(stored.clone()))
            }
            None => Ok(None),
        })?
    }

    async fn list_evidence_transitions(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransition>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            tenant_transitions(state, tenant_id)
                .map(|stored| {
                    verify_evidence_transition_digests(stored)?;
                    Ok(stored.clone())
                })
                .collect()
        })?
    }

    async fn list_evidence_transition_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransitionCoordinate>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            tenant_transitions(state, tenant_id)
                .map(|stored| {
                    verify_evidence_transition_digests(stored)?;
                    Ok(StoredEvidenceTransitionCoordinate::from(stored))
                })
                .collect()
        })?
    }

    async fn erase_evidence_record(
        &self,
        request: &EvidenceErasureRequest,
    ) -> Result<(), StoreError> {
        check_evidence_erasure_request(request)?;
        let recorded_at = self.now_unix_seconds()?;
        let request = request.clone();
        self.with_state(|state| {
            // Partition keys resolve the transition and the record inside
            // `request.tenant_id`'s partition only: a foreign-tenant transition id or
            // record identity simply does not exist here.
            let transition_key = (
                request.tenant_id.clone(),
                request.erasure_transition_id.clone(),
            );
            let transition = state
                .evidence_transitions
                .get(&transition_key)
                .ok_or_else(|| StoreError::RecordRefused {
                    reason: format!(
                        "erasure transition {}/{} is not stored",
                        transition_key.0, transition_key.1
                    ),
                })?;
            if transition.target_kind != request.record_kind
                || transition.target_id != request.record_id
            {
                return Err(StoreError::RecordRefused {
                    reason: format!(
                        "erasure transition {} targets record {}/{} but the erasure names {}/{}",
                        request.erasure_transition_id,
                        transition.target_kind,
                        transition.target_id,
                        request.record_kind,
                        request.record_id
                    ),
                });
            }
            let identity = (
                request.tenant_id.clone(),
                request.record_kind.clone(),
                request.record_id.clone(),
            );
            let record = state.evidence_records.get_mut(&identity).ok_or_else(|| {
                StoreError::RecordRefused {
                    reason: format!(
                        "evidence record {}/{}/{} is not stored",
                        identity.0, identity.1, identity.2
                    ),
                }
            })?;
            let tombstone_sha256 = bytes_sha256(&request.tombstone_bytes);
            match &record.payload {
                EvidencePayload::Erased { tombstone_bytes }
                    if tombstone_bytes == &request.tombstone_bytes =>
                {
                    Ok(())
                }
                EvidencePayload::Erased { .. } => Err(StoreError::ImmutableConflict {
                    key: format!(
                        "evidence record {}/{}/{}",
                        identity.0, identity.1, identity.2
                    ),
                }),
                EvidencePayload::Available { .. } => {
                    record.payload = EvidencePayload::Erased {
                        tombstone_bytes: request.tombstone_bytes,
                    };
                    record.tombstone_sha256 = Some(tombstone_sha256.clone());
                    append(
                        state,
                        recorded_at,
                        StoreEvent::EvidenceRecordErased {
                            tenant_id: identity.0,
                            record_kind: identity.1,
                            record_id: identity.2,
                            erasure_transition_id: request.erasure_transition_id,
                            tombstone_sha256,
                        },
                    );
                    Ok(())
                }
            }
        })?
    }

    async fn get_evidence_delivery(
        &self,
        delivery: &EvidenceDeliveryKey,
    ) -> Result<Option<String>, StoreError> {
        check_evidence_delivery_key(delivery)?;
        self.with_state(|state| Ok(state.evidence_deliveries.get(delivery).cloned()))?
    }

    async fn list_evidence_deliveries(
        &self,
        tenant_id: &str,
    ) -> Result<BTreeMap<EvidenceDeliveryKey, String>, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            let mut deliveries = BTreeMap::new();
            let first = EvidenceDeliveryKey {
                tenant_id: tenant_id.to_owned(),
                key_epoch: 0,
                idempotency_key: String::new(),
            };
            for (key, bound) in state
                .evidence_deliveries
                .range(first..)
                .take_while(|(key, _)| key.tenant_id == tenant_id)
            {
                check_evidence_delivery_key(key).map_err(|error| StoreError::Backend {
                    reason: format!("stored evidence delivery key is corrupt: {error}"),
                })?;
                check_sha256(bound, "evidence delivery bound digest").map_err(|error| {
                    StoreError::Backend {
                        reason: format!("stored evidence delivery digest is corrupt: {error}"),
                    }
                })?;
                deliveries.insert(key.clone(), bound.clone());
            }
            Ok(deliveries)
        })?
    }

    async fn put_continuity_roster(
        &self,
        tenant_id: &str,
        roster: &SealedContinuityRoster,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        check_continuity_roster(tenant_id, roster)?;
        let digest = bytes_sha256(&roster.roster_bytes);
        let recorded_at = self.now_unix_seconds()?;
        let tenant_id = tenant_id.to_owned();
        let roster = roster.clone();
        self.with_state(|state| {
            // The compare half of the compare-and-set, under the same lock as the write, so
            // no publisher can slip a roster in between a stale reader and this write.
            let current = state
                .continuity_rosters
                .get(&tenant_id)
                .map(|stored| stored.revision);
            if current != expected {
                return Err(StoreError::RevisionConflict {
                    expected: expected.map(|revision| revision.0),
                    found: current.map(|revision| revision.0),
                });
            }
            let next = SnapshotRevision(match current {
                Some(revision) => revision
                    .0
                    .checked_add(1)
                    .ok_or_else(|| StoreError::Backend {
                        reason: "continuity roster revision numbering is exhausted".to_owned(),
                    })?,
                None => 1,
            });
            state.continuity_rosters.insert(
                tenant_id.clone(),
                StoredContinuityRoster {
                    roster,
                    revision: next,
                },
            );
            append(
                state,
                recorded_at,
                StoreEvent::ContinuityRosterReplaced {
                    tenant_id,
                    roster_sha256: digest,
                },
            );
            Ok(next)
        })?
    }

    async fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> Result<Option<StoredContinuityRoster>, StoreError> {
        self.with_state(|state| Ok(state.continuity_rosters.get(tenant_id).cloned()))?
    }

    async fn tenant_journal(
        &self,
        tenant_id: &str,
        after_tenant_sequence: u64,
        limit: usize,
    ) -> Result<Vec<TenantJournalRecord>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            Ok(state
                .tenant_journal
                .get(tenant_id)
                .into_iter()
                .flat_map(|stream| stream.iter())
                .filter(|(tenant_sequence, _)| **tenant_sequence > after_tenant_sequence)
                .take(limit.min(MAX_JOURNAL_PAGE))
                .map(|(tenant_sequence, record)| TenantJournalRecord {
                    tenant_sequence: *tenant_sequence,
                    record: record.clone(),
                })
                .collect())
        })?
    }

    async fn tenant_journal_high_water(&self, tenant_id: &str) -> Result<u64, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            let Some(stream) = state.tenant_journal.get(tenant_id) else {
                return Ok(0);
            };
            let rows = stream.len() as u64;
            // Key order plus the successor-assignment rule makes `last == rows`
            // equivalent to gapless from 1, matching the PostgreSQL count-equals-max
            // probe without loading a single event.
            let high_water = stream.last_key_value().map_or(0, |(tail, _)| *tail);
            if rows == high_water {
                Ok(high_water)
            } else {
                Err(StoreError::JournalNotGapless { rows, high_water })
            }
        })?
    }

    async fn tenant_journal_head(&self, tenant_id: &str) -> Result<u64, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            Ok(state
                .tenant_journal
                .get(tenant_id)
                .and_then(|stream| stream.last_key_value())
                .map_or(0, |(tail, _)| *tail))
        })?
    }

    async fn tenant_journal_high_water_since(
        &self,
        tenant_id: &str,
        verified_floor: u64,
    ) -> Result<u64, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            let Some(stream) = state.tenant_journal.get(tenant_id) else {
                return if verified_floor == 0 {
                    Ok(0)
                } else {
                    Err(StoreError::JournalNotGapless {
                        rows: 0,
                        high_water: verified_floor,
                    })
                };
            };
            let tail_count = stream
                .range((Bound::Excluded(verified_floor), Bound::Unbounded))
                .count() as u64;
            let high_water = stream.last_key_value().map_or(0, |(tail, _)| *tail);
            if high_water < verified_floor {
                return Err(StoreError::JournalNotGapless {
                    rows: high_water,
                    high_water: verified_floor,
                });
            }
            let expected = verified_floor.saturating_add(tail_count);
            if expected == high_water {
                Ok(high_water)
            } else {
                Err(StoreError::JournalNotGapless {
                    rows: expected,
                    high_water,
                })
            }
        })?
    }

    async fn evidence_records_page(
        &self,
        tenant_id: &str,
        after: Option<&EvidenceRecordKey>,
        limit: usize,
    ) -> Result<EvidenceRecordPage, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        check_evidence_page_limit(limit)?;
        if let Some(cursor) = after {
            check_evidence_record_key(cursor)?;
        }
        let tenant = tenant_id.to_owned();
        let start = match after {
            Some(cursor) => Bound::Excluded((
                tenant.clone(),
                cursor.record_kind.clone(),
                cursor.record_id.clone(),
            )),
            None => Bound::Included((tenant.clone(), String::new(), String::new())),
        };
        self.with_state(|state| {
            let journal_head = state
                .tenant_journal
                .get(tenant_id)
                .and_then(|stream| stream.last_key_value())
                .map_or(0, |(tail, _)| *tail);
            let rows = state
                .evidence_records
                .range((start, Bound::Unbounded))
                .take_while(|((owner, _, _), _)| *owner == tenant)
                .take(limit)
                .map(|(_, stored)| {
                    verify_evidence_record_digests(stored)?;
                    Ok(stored.clone())
                })
                .collect::<Result<Vec<_>, StoreError>>()?;
            Ok(EvidenceRecordPage { rows, journal_head })
        })?
    }

    async fn evidence_transitions_page(
        &self,
        tenant_id: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<EvidenceTransitionPage, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        check_evidence_page_limit(limit)?;
        if let Some(cursor) = after {
            crate::check_key(cursor, "evidence transition id")?;
        }
        let tenant = tenant_id.to_owned();
        let start = match after {
            Some(cursor) => Bound::Excluded((tenant.clone(), cursor.to_owned())),
            None => Bound::Included((tenant.clone(), String::new())),
        };
        self.with_state(|state| {
            let journal_head = state
                .tenant_journal
                .get(tenant_id)
                .and_then(|stream| stream.last_key_value())
                .map_or(0, |(tail, _)| *tail);
            let rows = state
                .evidence_transitions
                .range((start, Bound::Unbounded))
                .take_while(|((owner, _), _)| *owner == tenant)
                .take(limit)
                .map(|(_, stored)| {
                    verify_evidence_transition_digests(stored)?;
                    Ok(stored.clone())
                })
                .collect::<Result<Vec<_>, StoreError>>()?;
            Ok(EvidenceTransitionPage { rows, journal_head })
        })?
    }

    async fn evidence_deliveries_page(
        &self,
        tenant_id: &str,
        after: Option<&EvidenceDeliveryKey>,
        limit: usize,
    ) -> Result<EvidenceDeliveryPage, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        check_evidence_page_limit(limit)?;
        if let Some(cursor) = after {
            check_evidence_delivery_key(cursor)?;
            if cursor.tenant_id != tenant_id {
                return Err(StoreError::RecordRefused {
                    reason: "evidence delivery cursor belongs to another tenant".to_owned(),
                });
            }
        }
        let start = match after {
            Some(cursor) => Bound::Excluded(cursor.clone()),
            None => Bound::Included(EvidenceDeliveryKey {
                tenant_id: tenant_id.to_owned(),
                key_epoch: 0,
                idempotency_key: String::new(),
            }),
        };
        self.with_state(|state| {
            let journal_head = state
                .tenant_journal
                .get(tenant_id)
                .and_then(|stream| stream.last_key_value())
                .map_or(0, |(tail, _)| *tail);
            let mut rows = Vec::new();
            for (key, bound) in state
                .evidence_deliveries
                .range((start, Bound::Unbounded))
                .take_while(|(key, _)| key.tenant_id == tenant_id)
                .take(limit)
            {
                check_evidence_delivery_key(key).map_err(|error| StoreError::Backend {
                    reason: format!("stored evidence delivery key is corrupt: {error}"),
                })?;
                check_sha256(bound, "evidence delivery bound digest").map_err(|error| {
                    StoreError::Backend {
                        reason: format!("stored evidence delivery digest is corrupt: {error}"),
                    }
                })?;
                rows.push((key.clone(), bound.clone()));
            }
            Ok(EvidenceDeliveryPage { rows, journal_head })
        })?
    }

    async fn evidence_snapshot_cut(
        &self,
        tenant_id: &str,
    ) -> Result<EvidenceSnapshotCut, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            let journal_high_water = match state.tenant_journal.get(tenant_id) {
                None => 0,
                Some(stream) => {
                    let rows = stream.len() as u64;
                    let high_water = stream.last_key_value().map_or(0, |(tail, _)| *tail);
                    if rows != high_water {
                        return Err(StoreError::JournalNotGapless { rows, high_water });
                    }
                    high_water
                }
            };
            let records = tenant_records(state, tenant_id)
                .map(|stored| {
                    verify_evidence_record_digests(stored)?;
                    Ok(stored.clone())
                })
                .collect::<Result<Vec<_>, StoreError>>()?;
            let transitions = tenant_transitions(state, tenant_id)
                .map(|stored| {
                    verify_evidence_transition_digests(stored)?;
                    Ok(stored.clone())
                })
                .collect::<Result<Vec<_>, StoreError>>()?;
            let mut deliveries = BTreeMap::new();
            let first = EvidenceDeliveryKey {
                tenant_id: tenant_id.to_owned(),
                key_epoch: 0,
                idempotency_key: String::new(),
            };
            for (key, bound) in state
                .evidence_deliveries
                .range(first..)
                .take_while(|(key, _)| key.tenant_id == tenant_id)
            {
                check_evidence_delivery_key(key).map_err(|error| StoreError::Backend {
                    reason: format!("stored evidence delivery key is corrupt: {error}"),
                })?;
                check_sha256(bound, "evidence delivery bound digest").map_err(|error| {
                    StoreError::Backend {
                        reason: format!("stored evidence delivery digest is corrupt: {error}"),
                    }
                })?;
                deliveries.insert(key.clone(), bound.clone());
            }
            let continuity_roster = state.continuity_rosters.get(tenant_id).cloned();
            Ok(EvidenceSnapshotCut {
                journal_high_water,
                records,
                transitions,
                deliveries,
                continuity_roster,
            })
        })?
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::super::InMemoryStore;
    use crate::*;

    fn delivery_key_for(tenant: &str, key: &str) -> EvidenceDeliveryKey {
        EvidenceDeliveryKey {
            tenant_id: tenant.to_owned(),
            key_epoch: 1,
            idempotency_key: key.to_owned(),
        }
    }

    fn evidence_envelope_in(
        tenant: &str,
        id: &str,
        key: &str,
        bytes: &[u8],
    ) -> EvidenceRecordEnvelope {
        EvidenceRecordEnvelope {
            record_kind: "typed-interaction-event".to_owned(),
            record_id: id.to_owned(),
            delivery: delivery_key_for(tenant, key),
            record_bytes: bytes.to_vec(),
        }
    }

    fn evidence_envelope(id: &str, key: &str, bytes: &[u8]) -> EvidenceRecordEnvelope {
        evidence_envelope_in("tenant-1", id, key, bytes)
    }

    fn transition_envelope_in(
        tenant: &str,
        id: &str,
        key: &str,
        target_id: &str,
        expected_lifecycle_revision: u64,
        bytes: &[u8],
    ) -> EvidenceTransitionEnvelope {
        EvidenceTransitionEnvelope {
            transition_id: id.to_owned(),
            target_kind: "typed-interaction-event".to_owned(),
            target_id: target_id.to_owned(),
            delivery: delivery_key_for(tenant, key),
            expected_lifecycle_revision,
            transition_bytes: bytes.to_vec(),
        }
    }

    fn transition_envelope(
        id: &str,
        key: &str,
        target_id: &str,
        expected_lifecycle_revision: u64,
        bytes: &[u8],
    ) -> EvidenceTransitionEnvelope {
        transition_envelope_in(
            "tenant-1",
            id,
            key,
            target_id,
            expected_lifecycle_revision,
            bytes,
        )
    }

    #[tokio::test]
    async fn remediation_persist_03_transition_cas_is_atomic_and_duplicate_first() {
        let store = InMemoryStore::new();
        store
            .put_evidence_record(&evidence_envelope("event-cas", "idem-record", b"wire"))
            .await
            .unwrap();
        let left = transition_envelope("transition-left", "idem-left", "event-cas", 0, b"left");
        let right = transition_envelope("transition-right", "idem-right", "event-cas", 0, b"right");

        let (left_result, right_result) = tokio::join!(
            store.put_evidence_transition(&left),
            store.put_evidence_transition(&right)
        );
        let (winner, loser_delivery) = match (&left_result, &right_result) {
            (
                Ok(EvidencePutOutcome::Stored { .. }),
                Err(StoreError::RevisionConflict {
                    expected: Some(0),
                    found: Some(1),
                }),
            ) => (&left, &right.delivery),
            (
                Err(StoreError::RevisionConflict {
                    expected: Some(0),
                    found: Some(1),
                }),
                Ok(EvidencePutOutcome::Stored { .. }),
            ) => (&right, &left.delivery),
            unexpected => panic!("expected one CAS winner and one stale loser, got {unexpected:?}"),
        };

        assert_eq!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-cas")
                .await
                .unwrap()
                .unwrap()
                .lifecycle_revision,
            1
        );
        assert_eq!(
            store
                .list_evidence_transitions("tenant-1")
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            store
                .tenant_journal("tenant-1", 0, 100)
                .await
                .unwrap()
                .len(),
            2
        );
        // The whole journal, every tenant: the record and the winning transition only.
        assert_eq!(store.journal_len_for_test().unwrap(), (2, 2));
        assert_eq!(
            store.get_evidence_delivery(loser_delivery).await.unwrap(),
            None
        );

        let duplicate = EvidenceTransitionEnvelope {
            expected_lifecycle_revision: MAX_EVIDENCE_LIFECYCLE_REVISION,
            ..winner.clone()
        };
        assert_eq!(
            store.put_evidence_transition(&duplicate).await.unwrap(),
            EvidencePutOutcome::DuplicateDelivery
        );
        let stale = transition_envelope("transition-stale", "idem-stale", "event-cas", 0, b"stale");
        assert!(matches!(
            store.put_evidence_transition(&stale).await,
            Err(StoreError::RevisionConflict {
                expected: Some(0),
                found: Some(1),
            })
        ));
        assert_eq!(
            store.get_evidence_delivery(&stale.delivery).await.unwrap(),
            None
        );
        assert_eq!(
            store
                .list_evidence_transitions("tenant-1")
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            store
                .tenant_journal("tenant-1", 0, 100)
                .await
                .unwrap()
                .len(),
            2
        );
        // The whole journal, every tenant: the record and the winning transition only.
        assert_eq!(store.journal_len_for_test().unwrap(), (2, 2));

        store
            .set_evidence_lifecycle_revision_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-cas",
                MAX_EVIDENCE_LIFECYCLE_REVISION,
            )
            .unwrap();
        let exhausted = transition_envelope(
            "transition-exhausted",
            "idem-exhausted",
            "event-cas",
            MAX_EVIDENCE_LIFECYCLE_REVISION,
            b"exhausted",
        );
        assert!(matches!(
            store.put_evidence_transition(&exhausted).await,
            Err(StoreError::Backend { .. })
        ));
        assert_eq!(
            store
                .get_evidence_delivery(&exhausted.delivery)
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            store
                .list_evidence_transitions("tenant-1")
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            store
                .tenant_journal("tenant-1", 0, 100)
                .await
                .unwrap()
                .len(),
            2
        );
        // The whole journal, every tenant: the record and the winning transition only.
        assert_eq!(store.journal_len_for_test().unwrap(), (2, 2));
    }

    /// A tenant journal page is clamped to `MAX_JOURNAL_PAGE` whatever the caller asks for,
    /// and the remainder pages on from the last returned tenant sequence.
    #[tokio::test]
    async fn tenant_journal_clamps_limit_to_max_page() {
        let store = InMemoryStore::new();
        let signature = "ab".repeat(64);
        let mut expected = None;
        for index in 0..MAX_JOURNAL_PAGE + 5 {
            let roster = SealedContinuityRoster {
                roster_bytes: format!("roster-{index}").into_bytes(),
                signature_hex: signature.clone(),
            };
            expected = Some(
                store
                    .put_continuity_roster("tenant-1", &roster, expected)
                    .await
                    .unwrap(),
            );
        }
        let page = store
            .tenant_journal("tenant-1", 0, usize::MAX)
            .await
            .unwrap();
        assert_eq!(page.len(), MAX_JOURNAL_PAGE);
        assert_eq!(page[0].tenant_sequence, 1);
        let rest = store
            .tenant_journal("tenant-1", page.last().unwrap().tenant_sequence, usize::MAX)
            .await
            .unwrap();
        assert_eq!(rest.len(), 5);
        assert_eq!(rest[0].tenant_sequence, MAX_JOURNAL_PAGE as u64 + 1);
    }

    #[tokio::test]
    async fn continuity_rosters_replace_whole_and_journal() {
        let store = InMemoryStore::new();
        // A stand-in governor signature: the store never verifies it, but it must be the
        // shared 128-lowercase-hex shape every adapter accepts.
        let signature = "ab".repeat(64);
        assert!(
            store
                .get_continuity_roster("tenant-1")
                .await
                .unwrap()
                .is_none()
        );
        // Empty bytes are no roster.
        assert!(matches!(
            store
                .put_continuity_roster(
                    "tenant-1",
                    &SealedContinuityRoster {
                        roster_bytes: Vec::new(),
                        signature_hex: signature.clone(),
                    },
                    None
                )
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        // An empty signature is no roster either: it could never be re-verified on open.
        assert!(matches!(
            store
                .put_continuity_roster(
                    "tenant-1",
                    &SealedContinuityRoster {
                        roster_bytes: b"continuity-v1".to_vec(),
                        signature_hex: String::new(),
                    },
                    None
                )
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        let first = SealedContinuityRoster {
            roster_bytes: b"continuity-v1".to_vec(),
            signature_hex: signature.clone(),
        };
        // The first write fences against "no row yet" and is assigned revision 1.
        assert_eq!(
            store
                .put_continuity_roster("tenant-1", &first, None)
                .await
                .unwrap(),
            SnapshotRevision(1)
        );
        let second = SealedContinuityRoster {
            roster_bytes: b"continuity-v2".to_vec(),
            signature_hex: signature.clone(),
        };
        // A stale write — one that still believes there is no row — is refused and writes
        // nothing: the compare-and-set fence that makes publication non-clobbering.
        assert!(matches!(
            store.put_continuity_roster("tenant-1", &second, None).await,
            Err(StoreError::RevisionConflict {
                expected: None,
                found: Some(1)
            })
        ));
        // The correct fence advances the roster whole and is assigned revision 2.
        assert_eq!(
            store
                .put_continuity_roster("tenant-1", &second, Some(SnapshotRevision(1)))
                .await
                .unwrap(),
            SnapshotRevision(2)
        );
        // The newest roster wins whole; history is in the journal.
        assert_eq!(
            store
                .get_continuity_roster("tenant-1")
                .await
                .unwrap()
                .unwrap(),
            StoredContinuityRoster {
                roster: second,
                revision: SnapshotRevision(2)
            }
        );
        // Tenants are isolated.
        assert!(
            store
                .get_continuity_roster("tenant-2")
                .await
                .unwrap()
                .is_none()
        );
        let journal = store.tenant_journal("tenant-1", 0, 100).await.unwrap();
        assert_eq!(journal.len(), 2);
        // No extra write anywhere: the whole journal is exactly tenant-1's two replacements.
        assert_eq!(store.journal_len_for_test().unwrap(), (2, 2));
        assert!(matches!(
            &journal[1].record.event,
            StoreEvent::ContinuityRosterReplaced {
                tenant_id,
                roster_sha256,
            } if tenant_id == "tenant-1"
                && roster_sha256 == &bytes_sha256(b"continuity-v2")
        ));
    }

    #[tokio::test]
    async fn evidence_reads_fail_closed_on_corrupted_bytes_get_and_list() {
        // The store-contract digest witness: corrupting a row's bytes is refused on BOTH the
        // single-row get and the whole-set list, for records and transitions alike. This is
        // the parity the PostgreSQL adapter already enforced on its list paths.
        let store = InMemoryStore::new();
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap();
        store
            .put_evidence_transition(&transition_envelope(
                "transition-1",
                "idem-t1",
                "event-1",
                0,
                b"transition-bytes",
            ))
            .await
            .unwrap();

        // Payload-free coordinates are exactly the full listing without the bytes.
        let records = store.list_evidence_records("tenant-1").await.unwrap();
        assert_eq!(
            store
                .list_evidence_record_coordinates("tenant-1")
                .await
                .unwrap(),
            records
                .iter()
                .map(StoredEvidenceRecordCoordinate::from)
                .collect::<Vec<_>>()
        );
        let transitions = store.list_evidence_transitions("tenant-1").await.unwrap();
        assert_eq!(
            store
                .list_evidence_transition_coordinates("tenant-1")
                .await
                .unwrap(),
            transitions
                .iter()
                .map(StoredEvidenceTransitionCoordinate::from)
                .collect::<Vec<_>>()
        );

        // Corrupt the record's bytes behind the store's back, leaving its witness intact.
        {
            let mut state = store.state.lock().unwrap();
            let record = state
                .evidence_records
                .get_mut(&(
                    "tenant-1".to_owned(),
                    "typed-interaction-event".to_owned(),
                    "event-1".to_owned(),
                ))
                .unwrap();
            record.payload = EvidencePayload::Available {
                record_bytes: b"tampered-bytes".to_vec(),
            };
            let transition = state
                .evidence_transitions
                .get_mut(&("tenant-1".to_owned(), "transition-1".to_owned()))
                .unwrap();
            transition.transition_bytes = b"tampered-transition".to_vec();
        }
        assert!(matches!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_records("tenant-1").await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store
                .get_evidence_transition("tenant-1", "transition-1")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_transitions("tenant-1").await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_record_coordinates("tenant-1").await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_transition_coordinates("tenant-1").await,
            Err(StoreError::Backend { .. })
        ));
    }

    #[tokio::test]
    async fn corrupted_tombstone_bytes_are_refused_on_read() {
        // A tombstone is non-reconstructing but still digest-witnessed: rewriting the
        // disposition record in place is refused on read, exactly like content bytes.
        let store = InMemoryStore::new();
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap();
        store
            .put_evidence_transition(&transition_envelope(
                "transition-erase",
                "idem-t1",
                "event-1",
                0,
                b"erasure-wire",
            ))
            .await
            .unwrap();
        store
            .erase_evidence_record(&EvidenceErasureRequest {
                tenant_id: "tenant-1".to_owned(),
                record_kind: "typed-interaction-event".to_owned(),
                record_id: "event-1".to_owned(),
                erasure_transition_id: "transition-erase".to_owned(),
                tombstone_bytes: b"tombstone-coordinates".to_vec(),
            })
            .await
            .unwrap();
        // The honest tombstone reads back with its witness satisfied.
        let erased = store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            erased.tombstone_sha256.as_deref(),
            Some(bytes_sha256(b"tombstone-coordinates").as_str())
        );
        // Corrupt the tombstone bytes behind the store's back, leaving the witness intact.
        {
            let mut state = store.state.lock().unwrap();
            let record = state
                .evidence_records
                .get_mut(&(
                    "tenant-1".to_owned(),
                    "typed-interaction-event".to_owned(),
                    "event-1".to_owned(),
                ))
                .unwrap();
            record.payload = EvidencePayload::Erased {
                tombstone_bytes: b"a-different-tombstone".to_vec(),
            };
        }
        assert!(matches!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_records("tenant-1").await,
            Err(StoreError::Backend { .. })
        ));
    }

    #[tokio::test]
    async fn evidence_identities_are_tenant_partitioned() {
        // Tenant partition is part of every evidence identity: the same
        // `(record_kind, record_id)` and `transition_id` under two tenants are
        // independent rows with independent lifecycle revisions, reads and lists
        // never cross partitions, and foreign-target writes resolve as "not stored".
        let store = InMemoryStore::new();
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap();
        // The same record identity under a different tenant is a different record, not a
        // second admission of the first.
        assert_eq!(
            store
                .put_evidence_record(&evidence_envelope_in(
                    "tenant-2",
                    "event-1",
                    "idem-1",
                    b"other-wire"
                ))
                .await
                .unwrap(),
            EvidencePutOutcome::Stored {
                record_sha256: bytes_sha256(b"other-wire")
            }
        );
        // Reads and lists are partition-scoped.
        let one = store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        let two = store
            .get_evidence_record("tenant-2", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(one.tenant_id, "tenant-1");
        assert_eq!(two.tenant_id, "tenant-2");
        assert_eq!(one.record_sha256, bytes_sha256(b"wire-bytes"));
        assert_eq!(two.record_sha256, bytes_sha256(b"other-wire"));
        assert_eq!(
            store.list_evidence_records("tenant-1").await.unwrap().len(),
            1
        );
        assert!(
            store
                .list_evidence_records("tenant-3")
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            store
                .get_evidence_record("tenant-3", "typed-interaction-event", "event-1")
                .await
                .unwrap(),
            None
        );

        // The same transition id under a different tenant is a different transition;
        // lifecycle revisions are partition-local.
        store
            .put_evidence_transition(&transition_envelope(
                "transition-1",
                "idem-t1",
                "event-1",
                0,
                b"transition-bytes",
            ))
            .await
            .unwrap();
        assert_eq!(
            store
                .put_evidence_transition(&transition_envelope_in(
                    "tenant-2",
                    "transition-1",
                    "idem-t1",
                    "event-1",
                    0,
                    b"other-transition"
                ))
                .await
                .unwrap(),
            EvidencePutOutcome::Stored {
                record_sha256: bytes_sha256(b"other-transition")
            }
        );
        let one = store
            .get_evidence_transition("tenant-1", "transition-1")
            .await
            .unwrap()
            .unwrap();
        let two = store
            .get_evidence_transition("tenant-2", "transition-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(one.transition_bytes, b"transition-bytes".to_vec());
        assert_eq!(two.transition_bytes, b"other-transition".to_vec());
        assert_eq!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .lifecycle_revision,
            1
        );
        assert_eq!(
            store
                .get_evidence_record("tenant-2", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .lifecycle_revision,
            1
        );

        // A transition can only resolve a record inside its own partition: a foreign
        // target id resolves as "not stored", never as a cross-tenant CAS.
        assert!(matches!(
            store
                .put_evidence_transition(&transition_envelope_in(
                    "tenant-2",
                    "transition-foreign",
                    "idem-tf",
                    "event-foreign",
                    0,
                    b"x"
                ))
                .await,
            Err(StoreError::RecordRefused { .. })
        ));

        // Erasure resolves inside the named tenant partition only: naming a transition
        // that exists in another tenant refuses rather than tombstoning foreign content.
        store
            .put_evidence_transition(&transition_envelope(
                "transition-erase",
                "idem-erase",
                "event-1",
                1,
                b"erasure-wire",
            ))
            .await
            .unwrap();
        assert!(matches!(
            store
                .erase_evidence_record(&EvidenceErasureRequest {
                    tenant_id: "tenant-2".to_owned(),
                    record_kind: "typed-interaction-event".to_owned(),
                    record_id: "event-1".to_owned(),
                    erasure_transition_id: "transition-erase".to_owned(),
                    tombstone_bytes: b"cross-tenant-tombstone".to_vec(),
                })
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        store
            .erase_evidence_record(&EvidenceErasureRequest {
                tenant_id: "tenant-1".to_owned(),
                record_kind: "typed-interaction-event".to_owned(),
                record_id: "event-1".to_owned(),
                erasure_transition_id: "transition-erase".to_owned(),
                tombstone_bytes: b"tombstone-coordinates".to_vec(),
            })
            .await
            .unwrap();
        // Tenant-1's record is tombstoned; tenant-2's same-identified record is untouched.
        assert!(matches!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Erased { .. }
        ));
        assert!(matches!(
            store
                .get_evidence_record("tenant-2", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Available { .. }
        ));
    }
}
