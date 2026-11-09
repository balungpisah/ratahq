use std::collections::BTreeMap;

use super::{InMemoryStore, append};

use crate::{
    EvidenceDeliveryKey, EvidenceErasureRequest, EvidencePayload, EvidencePutOutcome,
    EvidenceRecordEnvelope, EvidenceTransitionEnvelope, EvidenceV2Store,
    MAX_EVIDENCE_LIFECYCLE_REVISION, MAX_JOURNAL_PAGE, SealedContinuityRoster, SnapshotRevision,
    StoreError, StoreEvent, StoredContinuityRoster, StoredEvidenceRecord,
    StoredEvidenceRecordCoordinate, StoredEvidenceTransition, StoredEvidenceTransitionCoordinate,
    TenantJournalRecord, bytes_sha256, check_continuity_roster, check_evidence_delivery_key,
    check_evidence_erasure_request, check_evidence_record_envelope,
    check_evidence_transition_envelope, check_sha256, check_store_key,
    evidence_record_witnesses_match, evidence_tombstone_witness,
    evidence_transition_witness_matches,
};

fn verify_evidence_record_digests(stored: &StoredEvidenceRecord) -> Result<(), StoreError> {
    if evidence_record_witnesses_match(stored) {
        return Ok(());
    }
    match &stored.payload {
        EvidencePayload::Available { record_bytes } => {
            if bytes_sha256(record_bytes) != stored.record_sha256 {
                return Err(StoreError::Backend {
                    reason: format!(
                        "stored evidence record {}/{} digest mismatch",
                        stored.record_kind, stored.record_id
                    ),
                });
            }
            if stored.tombstone_sha256.is_some() {
                return Err(StoreError::Backend {
                    reason: format!(
                        "available evidence record {}/{} carries a tombstone witness",
                        stored.record_kind, stored.record_id
                    ),
                });
            }
        }
        EvidencePayload::Erased { .. } => {
            let Some(witness) = &stored.tombstone_sha256 else {
                return Err(StoreError::Backend {
                    reason: format!(
                        "erased evidence record {}/{} has no tombstone witness",
                        stored.record_kind, stored.record_id
                    ),
                });
            };
            if evidence_tombstone_witness(&stored.payload).as_deref() != Some(witness) {
                return Err(StoreError::Backend {
                    reason: format!(
                        "stored evidence record {}/{} tombstone digest mismatch",
                        stored.record_kind, stored.record_id
                    ),
                });
            }
        }
    }
    Ok(())
}

/// Fail closed on a corrupted transition row, on every read path (`get` and `list` alike).
fn verify_evidence_transition_digests(stored: &StoredEvidenceTransition) -> Result<(), StoreError> {
    if evidence_transition_witness_matches(stored) {
        return Ok(());
    }
    if bytes_sha256(&stored.transition_bytes) != stored.transition_sha256 {
        return Err(StoreError::Backend {
            reason: format!(
                "stored evidence transition {} digest mismatch",
                stored.transition_id
            ),
        });
    }
    Ok(())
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
            // Delivery identity is judged first: a bound key with this exact content is an
            // idempotent no-op even when the record identity it names was later erased,
            // because the binding exists for invalidation safety, not for content.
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
                // Fail closed on a corrupted row: whichever payload the row holds must still
                // re-derive its witness digest. Erasure replaces the content witness with a
                // tombstone witness, so a disposition record cannot be rewritten in place
                // without detection either.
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
            // The list path verifies every row's digest exactly like the get path and the
            // PostgreSQL adapter: a rebuild cross-check over an unverified list would trust
            // corrupted bytes the single-row read refuses.
            let mut rows = Vec::with_capacity(state.evidence_records.len());
            for stored in state.evidence_records.values() {
                if stored.tenant_id != tenant_id {
                    continue;
                }
                verify_evidence_record_digests(stored)?;
                rows.push(stored.clone());
            }
            Ok(rows)
        })?
    }

    async fn list_evidence_record_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecordCoordinate>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            let mut rows = Vec::with_capacity(state.evidence_records.len());
            for stored in state.evidence_records.values() {
                if stored.tenant_id != tenant_id {
                    continue;
                }
                verify_evidence_record_digests(stored)?;
                rows.push(StoredEvidenceRecordCoordinate::from(stored));
            }
            Ok(rows)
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
            // The list path verifies every row's digest exactly like the get path and the
            // PostgreSQL adapter.
            let mut rows = Vec::with_capacity(state.evidence_transitions.len());
            for stored in state.evidence_transitions.values() {
                if stored.tenant_id != tenant_id {
                    continue;
                }
                verify_evidence_transition_digests(stored)?;
                rows.push(stored.clone());
            }
            Ok(rows)
        })?
    }

    async fn list_evidence_transition_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransitionCoordinate>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            let mut rows = Vec::with_capacity(state.evidence_transitions.len());
            for stored in state.evidence_transitions.values() {
                if stored.tenant_id != tenant_id {
                    continue;
                }
                verify_evidence_transition_digests(stored)?;
                rows.push(StoredEvidenceTransitionCoordinate::from(stored));
            }
            Ok(rows)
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
                    // The tombstone is digest-witnessed like the content it replaced, so a
                    // later read fails closed if the disposition record is tampered with.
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
            for (key, bound) in &state.evidence_deliveries {
                if key.tenant_id != tenant_id {
                    continue;
                }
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
        // Shared shape gate first: a malformed signature is RecordRefused here, never a
        // later backend surprise, and never a compare-and-set outcome.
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
}
