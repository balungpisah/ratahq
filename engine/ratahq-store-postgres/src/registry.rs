//! Rosters, continuity rosters, observation snapshots, manifests, and artifacts.

use crate::PostgresStore;
use crate::journal::append_journal;
use crate::rows::{
    from_json, now_unix_seconds, read_failed, revision_for_row, revision_from_row, to_json,
    verify_bytes_digest, verify_content_digest,
};
use crate::transaction::AttemptError;
use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};
use ratahq_store::{
    SealedContinuityRoster, SnapshotRevision, StoreError, StoreEvent, StoredContinuityRoster,
    bytes_sha256, check_continuity_roster, content_sha256,
};
use serde_json::Value;
use sqlx::Row;

impl PostgresStore {
    pub(crate) async fn put_roster_impl(
        &self,
        roster: &FirstPartyControlRoster,
    ) -> Result<(), StoreError> {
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

    pub(crate) async fn get_roster_impl(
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

    pub(crate) async fn put_snapshot_impl(
        &self,
        snapshot: &ObservationSnapshot,
    ) -> Result<(), StoreError> {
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

    pub(crate) async fn get_snapshot_impl(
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

    pub(crate) async fn put_manifest_impl(
        &self,
        manifest: &MechanismManifest,
    ) -> Result<(), StoreError> {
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

    pub(crate) async fn get_manifest_impl(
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

    pub(crate) async fn put_artifact_impl(
        &self,
        artifact: &ExecutionArtifact,
    ) -> Result<String, StoreError> {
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

    pub(crate) async fn get_artifact_impl(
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

    pub(crate) async fn put_continuity_roster_impl(
        &self,
        tenant_id: &str,
        roster: &SealedContinuityRoster,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        // Shared shape gate first: a malformed signature is RecordRefused here, never a
        // PostgreSQL CHECK failure mapped to Backend, and never a compare-and-set outcome.
        check_continuity_roster(tenant_id, roster)?;
        let digest = bytes_sha256(&roster.roster_bytes);
        let recorded_at = now_unix_seconds()?;
        let tenant_id = tenant_id.to_owned();
        let roster = roster.clone();

        self.in_serializable_transaction(move |connection| {
            let (tenant_id, digest, roster) = (tenant_id.clone(), digest.clone(), roster.clone());
            Box::pin(async move {
                // The compare half of the compare-and-set, read inside the same SERIALIZABLE
                // transaction as the write so no concurrent publisher can slip a revision in
                // between the read and the replace — the unfenced read-compare-write this
                // shape closes. `FOR UPDATE` locks an existing row outright; when absent the
                // insert below collides on the primary key or SSI aborts the loser, and the
                // retry re-reads and resolves to a conflict rather than a clobber.
                let current: Option<i64> = sqlx::query_scalar(
                    "SELECT revision FROM continuity_rosters WHERE tenant_id = $1 FOR UPDATE",
                )
                .bind(&tenant_id)
                .fetch_optional(&mut *connection)
                .await?;
                let current = current.map(revision_from_row).transpose()?;
                if current != expected {
                    // A LOGICAL refusal, not a serialization failure: the caller's belief
                    // about the row is wrong, and re-running would only find the same wrong
                    // belief. Nothing is written and nothing is journalled.
                    return Err(AttemptError::Refused(StoreError::RevisionConflict {
                        expected: expected.map(|revision| revision.0),
                        found: current.map(|revision| revision.0),
                    }));
                }
                let next = SnapshotRevision(match current {
                    Some(revision) => {
                        revision
                            .0
                            .checked_add(1)
                            .ok_or_else(|| StoreError::Backend {
                                reason: "continuity roster revision numbering is exhausted"
                                    .to_owned(),
                            })?
                    }
                    None => 1,
                });
                let next_column = revision_for_row(next)?;
                // Whole replacement, like control rosters: history is in the journal, not
                // in the overwritten row. Only the revision carries over, as `current + 1`.
                sqlx::query("DELETE FROM continuity_rosters WHERE tenant_id = $1")
                    .bind(&tenant_id)
                    .execute(&mut *connection)
                    .await?;
                sqlx::query(
                    "INSERT INTO continuity_rosters \
                     (tenant_id, roster_bytes, roster_sha256, roster_signature, revision) \
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(&tenant_id)
                .bind(&roster.roster_bytes)
                .bind(&digest)
                .bind(&roster.signature_hex)
                .bind(next_column)
                .execute(&mut *connection)
                .await?;
                append_journal(
                    connection,
                    recorded_at,
                    StoreEvent::ContinuityRosterReplaced {
                        tenant_id,
                        roster_sha256: digest,
                    },
                )
                .await?;
                Ok(next)
            })
        })
        .await
    }

    pub(crate) async fn get_continuity_roster_impl(
        &self,
        tenant_id: &str,
    ) -> Result<Option<StoredContinuityRoster>, StoreError> {
        let row = sqlx::query(
            "SELECT roster_bytes, roster_sha256, roster_signature, revision \
             FROM continuity_rosters WHERE tenant_id = $1",
        )
        .bind(tenant_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let bytes: Vec<u8> = row.try_get("roster_bytes").map_err(read_failed)?;
        let digest: String = row.try_get("roster_sha256").map_err(read_failed)?;
        let signature_hex: String = row.try_get("roster_signature").map_err(read_failed)?;
        let stored_revision: i64 = row.try_get("revision").map_err(read_failed)?;
        verify_bytes_digest(&bytes, &digest, "continuity roster")?;
        Ok(Some(StoredContinuityRoster {
            roster: SealedContinuityRoster {
                roster_bytes: bytes,
                signature_hex,
            },
            revision: revision_from_row(stored_revision)?,
        }))
    }
}
