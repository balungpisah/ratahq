//! Rosters, observation snapshots, manifests, artifacts and the store-global journal.

use crate::PostgresStore;
use crate::journal::append_journal;
use crate::rows::{from_json, now_unix_seconds, read_failed, to_json, verify_content_digest};
use crate::transaction::AttemptError;
use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};
use ratahq_store::{EngineArtifactStore, JournalRecord, StoreError, StoreEvent, content_sha256};
use serde_json::Value;
use sqlx::Row;

impl EngineArtifactStore for PostgresStore {
    async fn put_roster(&self, roster: &FirstPartyControlRoster) -> Result<(), StoreError> {
        let operator = roster.operator_principal.to_string();
        let digest = content_sha256(roster)?;
        let content = to_json(roster)?;
        let recorded_at = now_unix_seconds()?;

        self.in_serializable_transaction(move |connection| {
            let (operator, digest, content) = (operator.clone(), digest.clone(), content.clone());
            Box::pin(async move {
                // Whole replacement, not a merge: the previous row is removed outright.
                sqlx::query("DELETE FROM rosters WHERE operator_principal = $1")
                    .bind(&operator)
                    .execute(&mut *connection)
                    .await?;
                sqlx::query(
                    "INSERT INTO rosters (operator_principal, content, content_sha256) \
                     VALUES ($1, $2, $3)",
                )
                .bind(&operator)
                .bind(&content)
                .bind(&digest)
                .execute(&mut *connection)
                .await?;
                append_journal(
                    connection,
                    recorded_at,
                    StoreEvent::RosterReplaced {
                        operator_principal: operator,
                        roster_sha256: digest,
                    },
                )
                .await
            })
        })
        .await
    }

    async fn get_roster(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<FirstPartyControlRoster>, StoreError> {
        let row = sqlx::query(
            "SELECT content, content_sha256 FROM rosters WHERE operator_principal = $1",
        )
        .bind(operator.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let content: Value = row.try_get("content").map_err(read_failed)?;
        let digest: String = row.try_get("content_sha256").map_err(read_failed)?;
        let roster: FirstPartyControlRoster = from_json(content, "roster")?;
        verify_content_digest(&roster, &digest, "roster")?;
        Ok(Some(roster))
    }

    async fn put_snapshot(&self, snapshot: &ObservationSnapshot) -> Result<(), StoreError> {
        snapshot
            .validate_structure()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let consumer_id = snapshot.consumer_id.to_string();
        let epoch = snapshot.snapshot_epoch.to_string();
        let digest = content_sha256(snapshot)?;
        let content = to_json(snapshot)?;
        let recorded_at = now_unix_seconds()?;

        self.in_serializable_transaction(move |connection| {
            let (consumer_id, epoch, digest, content) = (
                consumer_id.clone(),
                epoch.clone(),
                digest.clone(),
                content.clone(),
            );
            Box::pin(async move {
                let existing: Option<String> = sqlx::query_scalar(
                    "SELECT content_sha256 FROM snapshots \
                     WHERE consumer_id = $1 AND snapshot_epoch = $2",
                )
                .bind(&consumer_id)
                .bind(&epoch)
                .fetch_optional(&mut *connection)
                .await?;
                match existing {
                    Some(stored) if stored == digest => Ok(()),
                    Some(_) => Err(AttemptError::Refused(StoreError::ImmutableConflict {
                        key: format!("snapshot {consumer_id}/{epoch}"),
                    })),
                    None => {
                        sqlx::query(
                            "INSERT INTO snapshots \
                             (consumer_id, snapshot_epoch, content, content_sha256) \
                             VALUES ($1, $2, $3, $4)",
                        )
                        .bind(&consumer_id)
                        .bind(&epoch)
                        .bind(&content)
                        .bind(&digest)
                        .execute(&mut *connection)
                        .await?;
                        append_journal(
                            connection,
                            recorded_at,
                            StoreEvent::SnapshotStored {
                                consumer_id,
                                snapshot_epoch: epoch,
                                snapshot_sha256: digest,
                            },
                        )
                        .await
                    }
                }
            })
        })
        .await
    }

    async fn get_snapshot(
        &self,
        consumer_id: &str,
        snapshot_epoch: &str,
    ) -> Result<Option<ObservationSnapshot>, StoreError> {
        let row = sqlx::query(
            "SELECT content, content_sha256 FROM snapshots \
             WHERE consumer_id = $1 AND snapshot_epoch = $2",
        )
        .bind(consumer_id)
        .bind(snapshot_epoch)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let content: Value = row.try_get("content").map_err(read_failed)?;
        let digest: String = row.try_get("content_sha256").map_err(read_failed)?;
        let snapshot: ObservationSnapshot = from_json(content, "snapshot")?;
        verify_content_digest(&snapshot, &digest, "snapshot")?;
        Ok(Some(snapshot))
    }

    async fn put_manifest(&self, manifest: &MechanismManifest) -> Result<(), StoreError> {
        // Refused before storage: the store persists only what the engine itself accepts.
        manifest
            .verify_digest()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let key = manifest.mechanism_sha256.clone();
        let content = to_json(manifest)?;
        let recorded_at = now_unix_seconds()?;
        // Owned so an attempt future outlives the borrow of the caller's manifest; a retry
        // must be able to re-run the complete attempt.
        let manifest = manifest.clone();

        self.in_serializable_transaction(move |connection| {
            // Compared by value, not by key: the key is the *mechanism* digest, and a
            // manifest also carries a display annex outside that digest. Two manifests
            // sharing a mechanism digest but differing in the annex are different content
            // and must conflict, exactly as the in-memory reference decides it.
            let (key, content, manifest) = (key.clone(), content.clone(), manifest.clone());
            Box::pin(async move {
                let existing: Option<Value> =
                    sqlx::query_scalar("SELECT content FROM manifests WHERE mechanism_sha256 = $1")
                        .bind(&key)
                        .fetch_optional(&mut *connection)
                        .await?;
                match existing {
                    Some(stored) => {
                        let stored: MechanismManifest = from_json(stored, "manifest")?;
                        if stored == manifest {
                            Ok(())
                        } else {
                            Err(AttemptError::Refused(StoreError::ImmutableConflict {
                                key: format!("manifest {key}"),
                            }))
                        }
                    }
                    None => {
                        sqlx::query(
                            "INSERT INTO manifests (mechanism_sha256, content) VALUES ($1, $2)",
                        )
                        .bind(&key)
                        .bind(&content)
                        .execute(&mut *connection)
                        .await?;
                        append_journal(
                            connection,
                            recorded_at,
                            StoreEvent::ManifestStored {
                                mechanism_sha256: key,
                            },
                        )
                        .await
                    }
                }
            })
        })
        .await
    }

    async fn get_manifest(
        &self,
        mechanism_sha256: &str,
    ) -> Result<Option<MechanismManifest>, StoreError> {
        let content: Option<Value> =
            sqlx::query_scalar("SELECT content FROM manifests WHERE mechanism_sha256 = $1")
                .bind(mechanism_sha256)
                .fetch_optional(&self.pool)
                .await
                .map_err(read_failed)?;
        let Some(content) = content else {
            return Ok(None);
        };
        let manifest: MechanismManifest = from_json(content, "manifest")?;
        // Fail closed on a corrupted row: the digest must still re-derive from the content,
        // and it must still be the key the row was filed under.
        manifest
            .verify_digest()
            .map_err(|error| StoreError::Backend {
                reason: format!("stored manifest row fails its own digest: {error}"),
            })?;
        if manifest.mechanism_sha256 != mechanism_sha256 {
            return Err(StoreError::Backend {
                reason: format!(
                    "stored manifest row is filed under {mechanism_sha256} but declares {}",
                    manifest.mechanism_sha256
                ),
            });
        }
        Ok(Some(manifest))
    }

    async fn put_artifact(&self, artifact: &ExecutionArtifact) -> Result<String, StoreError> {
        // Refused before storage, same rule as manifests.
        artifact
            .validate()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let key = content_sha256(artifact)?;
        let manifest_sha256 = artifact.manifest_sha256.clone();
        let content = to_json(artifact)?;
        let recorded_at = now_unix_seconds()?;
        // Owned for the same reason as `put_manifest`: a retry re-runs the whole attempt.
        let artifact = artifact.clone();

        self.in_serializable_transaction(move |connection| {
            let (key, manifest_sha256, content, artifact) = (
                key.clone(),
                manifest_sha256.clone(),
                content.clone(),
                artifact.clone(),
            );
            Box::pin(async move {
                // The manifest the artifact binds must already be stored, and the binding
                // must verify, read inside the same serializable transaction as the
                // insert so the pair is judged against one consistent state.
                let manifest_row: Option<Value> =
                    sqlx::query_scalar("SELECT content FROM manifests WHERE mechanism_sha256 = $1")
                        .bind(&manifest_sha256)
                        .fetch_optional(&mut *connection)
                        .await?;
                let manifest: MechanismManifest = match manifest_row {
                    Some(row) => from_json(row, "manifest")?,
                    None => {
                        return Err(AttemptError::Refused(StoreError::RecordRefused {
                            reason: format!(
                                "artifact references manifest {manifest_sha256} which is not stored"
                            ),
                        }));
                    }
                };
                if let Err(error) = artifact.verify_binding(&manifest) {
                    return Err(AttemptError::Refused(StoreError::RecordRefused {
                        reason: error.to_string(),
                    }));
                }
                let existing: Option<Value> =
                    sqlx::query_scalar("SELECT content FROM artifacts WHERE artifact_sha256 = $1")
                        .bind(&key)
                        .fetch_optional(&mut *connection)
                        .await?;
                match existing {
                    Some(stored) => {
                        let stored: ExecutionArtifact = from_json(stored, "artifact")?;
                        if stored == artifact {
                            Ok(key)
                        } else {
                            Err(AttemptError::Refused(StoreError::ImmutableConflict {
                                key: format!("artifact {key}"),
                            }))
                        }
                    }
                    None => {
                        sqlx::query(
                            "INSERT INTO artifacts (artifact_sha256, manifest_sha256, content) \
                             VALUES ($1, $2, $3)",
                        )
                        .bind(&key)
                        .bind(&manifest_sha256)
                        .bind(&content)
                        .execute(&mut *connection)
                        .await?;
                        append_journal(
                            connection,
                            recorded_at,
                            StoreEvent::ArtifactStored {
                                artifact_sha256: key.clone(),
                                manifest_sha256,
                            },
                        )
                        .await?;
                        Ok(key)
                    }
                }
            })
        })
        .await
    }

    async fn get_artifact(
        &self,
        artifact_sha256: &str,
    ) -> Result<Option<ExecutionArtifact>, StoreError> {
        let content: Option<Value> =
            sqlx::query_scalar("SELECT content FROM artifacts WHERE artifact_sha256 = $1")
                .bind(artifact_sha256)
                .fetch_optional(&self.pool)
                .await
                .map_err(read_failed)?;
        let Some(content) = content else {
            return Ok(None);
        };
        let artifact: ExecutionArtifact = from_json(content, "artifact")?;
        verify_content_digest(&artifact, artifact_sha256, "artifact")?;
        Ok(Some(artifact))
    }

    async fn journal(
        &self,
        after_sequence: u64,
        limit: usize,
    ) -> Result<Vec<JournalRecord>, StoreError> {
        self.journal_impl(after_sequence, limit).await
    }

    async fn journal_high_water(&self) -> Result<u64, StoreError> {
        self.journal_high_water_impl().await
    }

    async fn journal_head(&self) -> Result<u64, StoreError> {
        self.journal_head_impl().await
    }
}
