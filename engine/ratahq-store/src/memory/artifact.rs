//! Engine artifacts, observation snapshots, rosters and the store-global journal.

use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};

use super::{InMemoryStore, append};
use crate::{
    EngineArtifactStore, JournalRecord, MAX_JOURNAL_PAGE, StoreError, StoreEvent, content_sha256,
};

impl EngineArtifactStore for InMemoryStore {
    async fn put_roster(&self, roster: &FirstPartyControlRoster) -> Result<(), StoreError> {
        let digest = content_sha256(roster)?;
        let recorded_at = self.now_unix_seconds()?;
        self.with_state(|state| {
            state
                .rosters
                .insert(roster.operator_principal.to_string(), roster.clone());
            append(
                state,
                recorded_at,
                StoreEvent::RosterReplaced {
                    operator_principal: roster.operator_principal.to_string(),
                    roster_sha256: digest,
                },
            );
        })
    }

    async fn get_roster(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<FirstPartyControlRoster>, StoreError> {
        self.with_state(|state| state.rosters.get(operator.as_str()).cloned())
    }

    async fn put_snapshot(&self, snapshot: &ObservationSnapshot) -> Result<(), StoreError> {
        snapshot
            .validate_structure()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let digest = content_sha256(snapshot)?;
        let recorded_at = self.now_unix_seconds()?;
        let key = (
            snapshot.consumer_id.to_string(),
            snapshot.snapshot_epoch.to_string(),
        );
        self.with_state(|state| match state.snapshots.get(&key) {
            Some((existing_digest, _)) if existing_digest == &digest => Ok(()),
            Some(_) => Err(StoreError::ImmutableConflict {
                key: format!("snapshot {}/{}", key.0, key.1),
            }),
            None => {
                state
                    .snapshots
                    .insert(key.clone(), (digest.clone(), snapshot.clone()));
                append(
                    state,
                    recorded_at,
                    StoreEvent::SnapshotStored {
                        consumer_id: key.0,
                        snapshot_epoch: key.1,
                        snapshot_sha256: digest,
                    },
                );
                Ok(())
            }
        })?
    }

    async fn get_snapshot(
        &self,
        consumer_id: &str,
        snapshot_epoch: &str,
    ) -> Result<Option<ObservationSnapshot>, StoreError> {
        let key = (consumer_id.to_owned(), snapshot_epoch.to_owned());
        self.with_state(|state| {
            state
                .snapshots
                .get(&key)
                .map(|(_, snapshot)| snapshot.clone())
        })
    }

    async fn put_manifest(&self, manifest: &MechanismManifest) -> Result<(), StoreError> {
        manifest
            .verify_digest()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let recorded_at = self.now_unix_seconds()?;
        let key = manifest.mechanism_sha256.clone();
        self.with_state(|state| match state.manifests.get(&key) {
            Some(existing) if existing == manifest => Ok(()),
            Some(_) => Err(StoreError::ImmutableConflict {
                key: format!("manifest {key}"),
            }),
            None => {
                state.manifests.insert(key.clone(), manifest.clone());
                append(
                    state,
                    recorded_at,
                    StoreEvent::ManifestStored {
                        mechanism_sha256: key,
                    },
                );
                Ok(())
            }
        })?
    }

    async fn get_manifest(
        &self,
        mechanism_sha256: &str,
    ) -> Result<Option<MechanismManifest>, StoreError> {
        self.with_state(|state| state.manifests.get(mechanism_sha256).cloned())
    }

    async fn put_artifact(&self, artifact: &ExecutionArtifact) -> Result<String, StoreError> {
        artifact
            .validate()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let manifest = self
            .with_state(|state| state.manifests.get(&artifact.manifest_sha256).cloned())?
            .ok_or_else(|| StoreError::RecordRefused {
                reason: format!(
                    "artifact references manifest {} which is not stored",
                    artifact.manifest_sha256
                ),
            })?;
        artifact
            .verify_binding(&manifest)
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let digest = content_sha256(artifact)?;
        let recorded_at = self.now_unix_seconds()?;
        let key = digest.clone();
        self.with_state(|state| match state.artifacts.get(&key) {
            Some(existing) if existing == artifact => Ok(key.clone()),
            Some(_) => Err(StoreError::ImmutableConflict {
                key: format!("artifact {key}"),
            }),
            None => {
                state.artifacts.insert(key.clone(), artifact.clone());
                append(
                    state,
                    recorded_at,
                    StoreEvent::ArtifactStored {
                        artifact_sha256: key.clone(),
                        manifest_sha256: artifact.manifest_sha256.clone(),
                    },
                );
                Ok(key.clone())
            }
        })?
    }

    async fn get_artifact(
        &self,
        artifact_sha256: &str,
    ) -> Result<Option<ExecutionArtifact>, StoreError> {
        self.with_state(|state| state.artifacts.get(artifact_sha256).cloned())
    }

    async fn journal(
        &self,
        after_sequence: u64,
        limit: usize,
    ) -> Result<Vec<JournalRecord>, StoreError> {
        self.with_state(|state| {
            let start = state
                .journal
                .partition_point(|record| record.sequence <= after_sequence);
            state.journal[start..]
                .iter()
                .take(limit.min(MAX_JOURNAL_PAGE))
                .cloned()
                .collect()
        })
    }

    async fn journal_high_water(&self) -> Result<u64, StoreError> {
        self.with_state(|state| {
            // Incremental gapless check over sequences only: no event loads, no clone.
            // (Row count alone would miss a duplicate sequence the test seam can
            // leave behind; PostgreSQL gets uniqueness from its primary key.)
            for (index, record) in state.journal.iter().enumerate() {
                if record.sequence != index as u64 + 1 {
                    return Err(StoreError::JournalNotGapless {
                        rows: state.journal.len() as u64,
                        high_water: state.journal.last().map_or(0, |last| last.sequence),
                    });
                }
            }
            Ok(state.journal.last().map_or(0, |record| record.sequence))
        })?
    }

    async fn journal_head(&self) -> Result<u64, StoreError> {
        self.with_state(|state| state.journal.last().map_or(0, |record| record.sequence))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::super::InMemoryStore;
    use crate::*;
    use ratahq_engine::{ControllerId, FirstPartyControlRoster, OperatorPrincipal, SubjectId};

    fn subject(value: &str) -> SubjectId {
        SubjectId::new(value).unwrap()
    }

    fn roster() -> FirstPartyControlRoster {
        FirstPartyControlRoster {
            operator_principal: OperatorPrincipal::new("operator-principal").unwrap(),
            entries: [(subject("alice"), ControllerId::new("carol").unwrap())].into(),
        }
    }

    #[tokio::test]
    async fn journal_clamps_limit_to_max_page() {
        let store = InMemoryStore::new();
        for _ in 0..MAX_JOURNAL_PAGE + 5 {
            store.put_roster(&roster()).await.unwrap();
        }
        let page = store.journal(0, usize::MAX).await.unwrap();
        assert_eq!(page.len(), MAX_JOURNAL_PAGE);
        assert_eq!(page[0].sequence, 1);
        // The remainder pages on from the last returned sequence.
        let rest = store
            .journal(page.last().unwrap().sequence, usize::MAX)
            .await
            .unwrap();
        assert_eq!(rest.len(), 5);
    }
}
