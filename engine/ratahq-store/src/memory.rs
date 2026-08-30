//! In-memory reference store.
//!
//! This is the semantic reference every adapter is tested against, and the store used by
//! local tooling and tests. It is process-local and unsynchronized across processes; it is
//! not a durability claim.

use std::{
    collections::BTreeMap,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};

use crate::{
    JournalRecord, SealedRegistrySnapshot, SnapshotRevision, Store, StoreError, StoreEvent,
    StoredRegistrySnapshot, bytes_sha256, check_sealed_registry_snapshot, content_sha256,
};

#[derive(Default)]
struct State {
    rosters: BTreeMap<String, FirstPartyControlRoster>,
    registry_snapshots: BTreeMap<String, StoredRegistrySnapshot>,
    snapshots: BTreeMap<(String, String), (String, ObservationSnapshot)>,
    manifests: BTreeMap<String, MechanismManifest>,
    artifacts: BTreeMap<String, ExecutionArtifact>,
    journal: Vec<JournalRecord>,
}

/// Process-local reference implementation of [`Store`].
#[derive(Default)]
pub struct InMemoryStore {
    state: Mutex<State>,
}

impl InMemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn with_state<R>(&self, apply: impl FnOnce(&mut State) -> R) -> Result<R, StoreError> {
        self.state
            .lock()
            .map(|mut state| apply(&mut state))
            .map_err(|_| StoreError::Backend {
                reason: "in-memory store lock poisoned".to_owned(),
            })
    }
}

fn now_unix_seconds() -> Result<u64, StoreError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| StoreError::Backend {
            reason: "system wall clock is before the Unix epoch".to_owned(),
        })
}

fn append(state: &mut State, recorded_at: u64, event: StoreEvent) {
    let sequence = state.journal.len() as u64 + 1;
    state.journal.push(JournalRecord {
        sequence,
        recorded_at_unix_seconds: recorded_at,
        event,
    });
}

impl Store for InMemoryStore {
    async fn put_roster(&self, roster: &FirstPartyControlRoster) -> Result<(), StoreError> {
        let digest = content_sha256(roster)?;
        let recorded_at = now_unix_seconds()?;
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

    async fn put_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedRegistrySnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        check_sealed_registry_snapshot(snapshot)?;
        // Over the sealed bytes as given: the store has no opinion about their content.
        let digest = bytes_sha256(&snapshot.snapshot_bytes);
        let recorded_at = now_unix_seconds()?;
        let operator = operator.to_string();
        self.with_state(|state| {
            let current = state
                .registry_snapshots
                .get(&operator)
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
                        reason: "registry snapshot revision numbering is exhausted".to_owned(),
                    })?,
                None => 1,
            });
            state.registry_snapshots.insert(
                operator.clone(),
                StoredRegistrySnapshot {
                    snapshot: snapshot.clone(),
                    revision: next,
                },
            );
            append(
                state,
                recorded_at,
                StoreEvent::RegistrySnapshotReplaced {
                    operator_principal: operator,
                    registry_snapshot_sha256: digest,
                },
            );
            Ok(next)
        })?
    }

    async fn get_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredRegistrySnapshot>, StoreError> {
        self.with_state(|state| state.registry_snapshots.get(operator.as_str()).cloned())
    }

    async fn put_snapshot(&self, snapshot: &ObservationSnapshot) -> Result<(), StoreError> {
        snapshot
            .validate_structure()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let digest = content_sha256(snapshot)?;
        let recorded_at = now_unix_seconds()?;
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
        let recorded_at = now_unix_seconds()?;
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
        let recorded_at = now_unix_seconds()?;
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
            state
                .journal
                .iter()
                .filter(|record| record.sequence > after_sequence)
                .take(limit)
                .cloned()
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ratahq_engine::{
        AnchorDesignation, ConsumerId, ControllerId, DependencyId, Observation, Rational,
        SnapshotEpoch, SubjectId,
    };

    use super::*;

    fn subject(value: &str) -> SubjectId {
        SubjectId::new(value).unwrap()
    }

    fn roster() -> FirstPartyControlRoster {
        FirstPartyControlRoster {
            operator_principal: OperatorPrincipal::new("operator-principal").unwrap(),
            entries: [(subject("alice"), ControllerId::new("carol").unwrap())].into(),
        }
    }

    fn snapshot(epoch: &str, affirmative: u32) -> ObservationSnapshot {
        ObservationSnapshot {
            consumer_id: ConsumerId::new("consumer.makeup").unwrap(),
            snapshot_epoch: SnapshotEpoch::new(epoch).unwrap(),
            subjects: vec![subject("alice"), subject("bob")],
            anchors: vec![AnchorDesignation {
                subject: subject("alice"),
                raw_weight: Rational::one(),
            }],
            observations: vec![Observation {
                source: subject("alice"),
                target: subject("bob"),
                dependency: DependencyId::new("review.a.b").unwrap(),
                affirmative,
                adverse: 0,
            }],
            display: Default::default(),
        }
    }

    #[tokio::test]
    async fn rosters_replace_and_journal() {
        let store = InMemoryStore::new();
        store.put_roster(&roster()).await.unwrap();
        let mut second = roster();
        second
            .entries
            .insert(subject("bob"), ControllerId::new("carol").unwrap());
        store.put_roster(&second).await.unwrap();
        let read = store
            .get_roster(&OperatorPrincipal::new("operator-principal").unwrap())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read, second);
        let journal = store.journal(0, 10).await.unwrap();
        assert_eq!(journal.len(), 2);
        assert_eq!(journal[0].sequence, 1);
        assert_eq!(journal[1].sequence, 2);
    }

    #[tokio::test]
    async fn immutable_records_are_idempotent_and_conflict_refused() {
        let store = InMemoryStore::new();
        store.put_snapshot(&snapshot("epoch.1", 2)).await.unwrap();
        store.put_snapshot(&snapshot("epoch.1", 2)).await.unwrap();
        assert!(matches!(
            store.put_snapshot(&snapshot("epoch.1", 3)).await,
            Err(StoreError::ImmutableConflict { .. })
        ));
        assert_eq!(store.journal(0, 10).await.unwrap().len(), 1);

        let manifest = snapshot("epoch.1", 2)
            .to_mechanism_manifest(&roster_with_bob())
            .unwrap();
        store.put_manifest(&manifest).await.unwrap();
        store.put_manifest(&manifest).await.unwrap();
        let mut tampered = manifest.clone();
        tampered.mechanism_sha256 = format!("sha256:{}", "0".repeat(64));
        assert!(matches!(
            store.put_manifest(&tampered).await,
            Err(StoreError::RecordRefused { .. })
        ));
        assert_eq!(
            store
                .get_manifest(&manifest.mechanism_sha256)
                .await
                .unwrap()
                .unwrap(),
            manifest
        );
    }

    fn roster_with_bob() -> FirstPartyControlRoster {
        let mut value = roster();
        value
            .entries
            .insert(subject("bob"), ControllerId::new("dave").unwrap());
        value
    }

    #[tokio::test]
    async fn artifacts_require_their_stored_manifest_and_nul_content_refuses() {
        let store = InMemoryStore::new();
        // An artifact whose manifest the store has never seen is refused, not archived.
        let manifest = snapshot("epoch.1", 2)
            .to_mechanism_manifest(&roster_with_bob())
            .unwrap();
        let mut artifact = ratahq_engine::ExecutionArtifact {
            schema_version: ratahq_engine::EXECUTION_ARTIFACT_SCHEMA_VERSION.to_owned(),
            manifest_sha256: manifest.mechanism_sha256.clone(),
            publication_state: "quarantined-internal-experiment".to_owned(),
            production_authorized: false,
            anchor_vector: [("anchor-group:alice".to_owned(), Rational::one())].into(),
            nodes: vec![],
            sinks: vec![],
            principal_budget_sinks: vec![],
        };
        assert!(matches!(
            store.put_artifact(&artifact).await,
            Err(StoreError::RecordRefused { .. })
        ));
        // With the manifest stored and the binding coherent, it is accepted.
        store.put_manifest(&manifest).await.unwrap();
        let digest = store.put_artifact(&artifact).await.unwrap();
        assert!(digest.starts_with("sha256:"));
        // A binding to a different digest refuses even when a manifest exists.
        artifact.manifest_sha256 = format!("sha256:{}", "a".repeat(64));
        assert!(matches!(
            store.put_artifact(&artifact).await,
            Err(StoreError::RecordRefused { .. })
        ));

        // U+0000 anywhere in a record refuses as unstorable, never as a backend failure.
        let mut nul = snapshot("epoch.2", 2);
        nul.display
            .subject_labels
            .insert("alice".into(), "nul\u{0}label".into());
        assert!(matches!(
            store.put_snapshot(&nul).await,
            Err(StoreError::RecordRefused { .. })
        ));

        // A structurally invalid snapshot refuses at ingestion.
        let mut invalid = snapshot("epoch.3", 2);
        invalid.anchors.clear();
        assert!(matches!(
            store.put_snapshot(&invalid).await,
            Err(StoreError::RecordRefused { .. })
        ));
    }

    fn sealed(bytes: &[u8], signature: &str) -> SealedRegistrySnapshot {
        SealedRegistrySnapshot {
            snapshot_bytes: bytes.to_vec(),
            signature_hex: signature.to_owned(),
        }
    }

    fn operator(value: &str) -> OperatorPrincipal {
        OperatorPrincipal::new(value).unwrap()
    }

    #[tokio::test]
    async fn registry_snapshots_replace_whole_and_journal() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        assert!(
            store
                .get_registry_snapshot(&principal)
                .await
                .unwrap()
                .is_none()
        );

        // Binary, including a NUL byte: `bytea` is byte-transparent, so the U+0000 rule that
        // applies to jsonb records must not apply here.
        let first = sealed(b"sealed\x00registry-v1", "aa11");
        let revision = store
            .put_registry_snapshot(&principal, &first, None)
            .await
            .unwrap();
        assert_eq!(revision, SnapshotRevision(1));
        let read = store
            .get_registry_snapshot(&principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.snapshot, first);
        assert_eq!(read.revision, SnapshotRevision(1));

        // The newest snapshot wins whole, signature included.
        let second = sealed(b"sealed-registry-v2", "bb22");
        assert_eq!(
            store
                .put_registry_snapshot(&principal, &second, Some(SnapshotRevision(1)))
                .await
                .unwrap(),
            SnapshotRevision(2)
        );
        let read = store
            .get_registry_snapshot(&principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.snapshot, second);
        assert_eq!(read.snapshot.signature_hex, "bb22");
        assert_eq!(read.revision, SnapshotRevision(2));

        let journal = store.journal(0, 10).await.unwrap();
        assert_eq!(journal.len(), 2);
        assert!(matches!(
            &journal[1].event,
            StoreEvent::RegistrySnapshotReplaced {
                operator_principal,
                registry_snapshot_sha256,
            } if operator_principal == "operator-principal"
                && registry_snapshot_sha256 == &crate::bytes_sha256(b"sealed-registry-v2")
        ));
    }

    #[tokio::test]
    async fn unverifiable_registry_snapshots_refuse_and_operators_are_isolated() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");

        // No bytes, or no signature: nothing that could ever be verified is stored.
        assert!(matches!(
            store
                .put_registry_snapshot(&principal, &sealed(b"", "aa11"), None)
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        assert!(matches!(
            store
                .put_registry_snapshot(&principal, &sealed(b"sealed", ""), None)
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        assert!(
            store
                .get_registry_snapshot(&principal)
                .await
                .unwrap()
                .is_none()
        );
        assert!(store.journal(0, 10).await.unwrap().is_empty());

        // One operator's snapshot is not another's.
        let other = operator("other-operator");
        store
            .put_registry_snapshot(&principal, &sealed(b"mine", "aa11"), None)
            .await
            .unwrap();
        assert!(store.get_registry_snapshot(&other).await.unwrap().is_none());
        store
            .put_registry_snapshot(&other, &sealed(b"theirs", "bb22"), None)
            .await
            .unwrap();
        assert_eq!(
            store
                .get_registry_snapshot(&principal)
                .await
                .unwrap()
                .unwrap()
                .snapshot,
            sealed(b"mine", "aa11")
        );
        assert_eq!(
            store
                .get_registry_snapshot(&other)
                .await
                .unwrap()
                .unwrap()
                .snapshot,
            sealed(b"theirs", "bb22")
        );
        // Revisions are per operator, so the second operator's first write is also revision 1.
        assert_eq!(
            store
                .get_registry_snapshot(&other)
                .await
                .unwrap()
                .unwrap()
                .revision,
            SnapshotRevision(1)
        );
    }

    #[tokio::test]
    async fn a_stale_expected_revision_refuses_and_changes_nothing() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        store
            .put_registry_snapshot(&principal, &sealed(b"first", "aa11"), None)
            .await
            .unwrap();
        store
            .put_registry_snapshot(
                &principal,
                &sealed(b"second", "bb22"),
                Some(SnapshotRevision(1)),
            )
            .await
            .unwrap();

        // A writer that still believes the row is at revision 1.
        assert_eq!(
            store
                .put_registry_snapshot(
                    &principal,
                    &sealed(b"clobber", "cc33"),
                    Some(SnapshotRevision(1))
                )
                .await,
            Err(StoreError::RevisionConflict {
                expected: Some(1),
                found: Some(2),
            })
        );

        let read = store
            .get_registry_snapshot(&principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.snapshot, sealed(b"second", "bb22"));
        assert_eq!(read.revision, SnapshotRevision(2));
        // A refused write must not journal: a half-write is worse than a refusal.
        assert_eq!(store.journal(0, 10).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_fresh_writer_may_not_clobber_an_existing_row_and_a_stale_one_may_not_invent_it() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");

        // `Some(_)` against an absent row: the writer believes in state that is not there.
        assert_eq!(
            store
                .put_registry_snapshot(&principal, &sealed(b"x", "aa11"), Some(SnapshotRevision(1)))
                .await,
            Err(StoreError::RevisionConflict {
                expected: Some(1),
                found: None,
            })
        );

        store
            .put_registry_snapshot(&principal, &sealed(b"x", "aa11"), None)
            .await
            .unwrap();

        // `None` against an existing row: a fresh writer that would overwrite blindly.
        assert_eq!(
            store
                .put_registry_snapshot(&principal, &sealed(b"y", "bb22"), None)
                .await,
            Err(StoreError::RevisionConflict {
                expected: None,
                found: Some(1),
            })
        );
    }

    #[tokio::test]
    async fn identical_bytes_written_twice_still_advance_the_revision() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        let same = sealed(b"identical", "aa11");
        assert_eq!(
            store
                .put_registry_snapshot(&principal, &same, None)
                .await
                .unwrap(),
            SnapshotRevision(1)
        );
        // The fence tracks writes, not changes: two writers with identical content still need
        // to know whether one of them was overtaken.
        assert_eq!(
            store
                .put_registry_snapshot(&principal, &same, Some(SnapshotRevision(1)))
                .await
                .unwrap(),
            SnapshotRevision(2)
        );
    }

    /// Guarantee probe: performs the forbidden write and asserts what the store HOLDS — never
    /// which error came back. `scripts/falsify_guards.py` reruns it with the fence disabled.
    #[tokio::test]
    async fn probe_a_stale_writer_changes_neither_bytes_nor_revision() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        store
            .put_registry_snapshot(&principal, &sealed(b"first", "aa11"), None)
            .await
            .unwrap();
        store
            .put_registry_snapshot(
                &principal,
                &sealed(b"second", "bb22"),
                Some(SnapshotRevision(1)),
            )
            .await
            .unwrap();

        // The attack: a writer that still believes the row is at revision 1. Outcome ignored.
        let _ = store
            .put_registry_snapshot(
                &principal,
                &sealed(b"clobber", "cc33"),
                Some(SnapshotRevision(1)),
            )
            .await;

        let read = store
            .get_registry_snapshot(&principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            read.snapshot,
            sealed(b"second", "bb22"),
            "a stale write must not have replaced the bytes"
        );
        assert_eq!(
            read.revision,
            SnapshotRevision(2),
            "a stale write must not have advanced the revision"
        );
    }

    #[tokio::test]
    async fn journal_pages_by_sequence() {
        let store = InMemoryStore::new();
        store.put_roster(&roster()).await.unwrap();
        store.put_roster(&roster()).await.unwrap();
        store.put_roster(&roster()).await.unwrap();
        let page = store.journal(1, 1).await.unwrap();
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].sequence, 2);
        assert!(store.journal(3, 10).await.unwrap().is_empty());
    }
}
