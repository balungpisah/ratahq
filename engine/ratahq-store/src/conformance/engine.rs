//! Engine artifacts, observation snapshots, rosters and the store-global journal.
//!
//! Every suite here expects a store with an empty journal.

use ratahq_engine::{
    AnchorDesignation, ConsumerId, ControlDisposition, ControllerId, DependencyId,
    EXECUTION_ARTIFACT_SCHEMA_VERSION, ExecutionArtifact, FirstPartyControlRoster,
    MechanismManifest, NodeTerminal, Observation, ObservationSnapshot, Rational, SnapshotEpoch,
    SourceHopReceipt, SubjectId, TraceAtom,
};

use super::support::{Ctx, Outcome, operator};
use crate::{EngineArtifactStore, MAX_JOURNAL_PAGE, StoreError, StoreEvent};

/// Every store-global journal row, paged through the adapter's own clamp.
async fn journal_all<S: EngineArtifactStore>(
    store: &S,
) -> Result<Vec<crate::JournalRecord>, String> {
    let mut rows: Vec<crate::JournalRecord> = Vec::new();
    loop {
        let after = rows.last().map_or(0, |row| row.sequence);
        let page = store
            .journal(after, MAX_JOURNAL_PAGE)
            .await
            .ctx("journal page")?;
        let short = page.len() < MAX_JOURNAL_PAGE;
        rows.extend(page);
        if short {
            return Ok(rows);
        }
    }
}

fn subject(value: &str) -> Result<SubjectId, String> {
    SubjectId::new(value).ctx("subject id")
}

pub(super) fn roster() -> Result<FirstPartyControlRoster, String> {
    Ok(FirstPartyControlRoster {
        operator_principal: operator("operator-principal")?,
        entries: [(
            subject("alice")?,
            ControllerId::new("carol").ctx("controller")?,
        )]
        .into(),
    })
}

fn roster_with_bob() -> Result<FirstPartyControlRoster, String> {
    let mut value = roster()?;
    value.entries.insert(
        subject("bob")?,
        ControllerId::new("dave").ctx("controller")?,
    );
    Ok(value)
}

fn snapshot(epoch: &str, affirmative: u32) -> Result<ObservationSnapshot, String> {
    Ok(ObservationSnapshot {
        consumer_id: ConsumerId::new("consumer.makeup").ctx("consumer id")?,
        snapshot_epoch: SnapshotEpoch::new(epoch).ctx("snapshot epoch")?,
        subjects: vec![subject("alice")?, subject("bob")?],
        anchors: vec![AnchorDesignation {
            subject: subject("alice")?,
            raw_weight: Rational::one(),
        }],
        observations: vec![Observation {
            source: subject("alice")?,
            target: subject("bob")?,
            dependency: DependencyId::new("review.a.b").ctx("dependency")?,
            affirmative,
            adverse: 0,
        }],
        display: Default::default(),
    })
}

fn manifest() -> Result<MechanismManifest, String> {
    snapshot("epoch.1", 2)?
        .to_mechanism_manifest(&roster_with_bob()?)
        .ctx("manifest")
}

/// A structurally valid artifact bound to `manifest_sha256`, with one anchor group carrying
/// the whole restart weight and one traced terminal.
fn artifact(manifest_sha256: &str, mass: Rational) -> Result<ExecutionArtifact, String> {
    Ok(ExecutionArtifact {
        schema_version: EXECUTION_ARTIFACT_SCHEMA_VERSION.to_owned(),
        manifest_sha256: manifest_sha256.to_owned(),
        publication_state: "quarantined-internal-experiment".to_owned(),
        production_authorized: false,
        anchor_vector: [("anchor-group:alice".to_owned(), Rational::one())].into(),
        nodes: vec![NodeTerminal {
            subject: subject("bob")?,
            value: mass.clone(),
            atoms: vec![TraceAtom {
                mass,
                anchor_group: "anchor-group:alice".to_owned(),
                hops: vec![SourceHopReceipt {
                    source: subject("alice")?,
                    target: subject("bob")?,
                    influence_principal: "principal:alice".to_owned(),
                    control_disposition: ControlDisposition::KnownIndependent,
                    budget_key: "principal:alice".to_owned(),
                    source_participation_epoch: "participation.alice".to_owned(),
                    source_person_provenance_epoch: "provenance.alice".to_owned(),
                    dependency: DependencyId::new("review.a.b").ctx("dependency")?,
                }],
            }],
        }],
        sinks: Vec::new(),
        principal_budget_sinks: Vec::new(),
    })
}

/// A roster put replaces the operator's roster whole and journals each replacement.
pub async fn check_rosters_replace_and_journal<S: EngineArtifactStore>(store: &S) -> Outcome {
    store.put_roster(&roster()?).await.ctx("first roster")?;
    let second = roster_with_bob()?;
    store.put_roster(&second).await.ctx("second roster")?;
    let read = store
        .get_roster(&operator("operator-principal")?)
        .await
        .ctx("roster read")?
        .ctx("stored roster")?;
    ensure_eq!(read, second, "a roster is replaced whole, not merged");
    let journal = store.journal(0, 10).await.ctx("journal")?;
    ensure_eq!(
        journal.iter().map(|row| row.sequence).collect::<Vec<_>>(),
        vec![1, 2],
        "roster journal sequences"
    );
    ensure!(
        journal
            .iter()
            .all(|row| matches!(row.event, StoreEvent::RosterReplaced { .. })),
        "roster replacements journal RosterReplaced: {journal:?}"
    );
    Ok(())
}

/// Snapshots and manifests are immutable: identical content is an idempotent no-op that does
/// not journal twice, and different content under an existing key is a conflict.
pub async fn check_immutable_records_are_idempotent_and_conflict_refused<S: EngineArtifactStore>(
    store: &S,
) -> Outcome {
    store
        .put_snapshot(&snapshot("epoch.1", 2)?)
        .await
        .ctx("snapshot")?;
    store
        .put_snapshot(&snapshot("epoch.1", 2)?)
        .await
        .ctx("identical snapshot")?;
    let conflict = store.put_snapshot(&snapshot("epoch.1", 3)?).await;
    ensure!(
        matches!(conflict, Err(StoreError::ImmutableConflict { .. })),
        "different snapshot content under one key must conflict: {conflict:?}"
    );
    ensure_eq!(
        store.journal(0, 10).await.ctx("journal")?.len(),
        1,
        "idempotent snapshot repeats do not journal"
    );
    ensure_eq!(
        store
            .get_snapshot("consumer.makeup", "epoch.1")
            .await
            .ctx("snapshot read")?,
        Some(snapshot("epoch.1", 2)?),
        "the first snapshot content stays stored"
    );

    let manifest = manifest()?;
    store.put_manifest(&manifest).await.ctx("manifest")?;
    store
        .put_manifest(&manifest)
        .await
        .ctx("identical manifest")?;
    let mut tampered = manifest.clone();
    tampered.mechanism_sha256 = format!("sha256:{}", "0".repeat(64));
    let refused = store.put_manifest(&tampered).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a manifest whose digest does not verify is refused: {refused:?}"
    );
    ensure_eq!(
        store
            .get_manifest(&manifest.mechanism_sha256)
            .await
            .ctx("manifest read")?,
        Some(manifest),
        "manifest round trip"
    );
    ensure_eq!(
        store.journal(0, 10).await.ctx("journal")?.len(),
        2,
        "one snapshot and one manifest event"
    );
    Ok(())
}

/// Artifacts are keyed by their own digest and admitted only against a stored manifest whose
/// binding verifies; records the engine would not accept are refused before storage.
pub async fn check_artifact_admission<S: EngineArtifactStore>(store: &S) -> Outcome {
    let manifest = manifest()?;
    let first = artifact(&manifest.mechanism_sha256, Rational::new(1, 8))?;
    let unbound = store.put_artifact(&first).await;
    ensure!(
        matches!(unbound, Err(StoreError::RecordRefused { .. })),
        "an artifact whose manifest is not stored is refused: {unbound:?}"
    );
    store.put_manifest(&manifest).await.ctx("manifest")?;
    let digest = store.put_artifact(&first).await.ctx("artifact")?;
    ensure!(digest.starts_with("sha256:"), "artifact digest {digest}");
    ensure_eq!(
        store.put_artifact(&first).await.ctx("identical artifact")?,
        digest,
        "identical artifacts share one digest"
    );
    ensure_eq!(
        store.get_artifact(&digest).await.ctx("artifact read")?,
        Some(first.clone()),
        "artifact round trip"
    );
    let second = artifact(&manifest.mechanism_sha256, Rational::new(1, 4))?;
    let second_digest = store.put_artifact(&second).await.ctx("second artifact")?;
    ensure!(
        second_digest != digest,
        "different content is a different record"
    );
    let journal = store.journal(0, 10).await.ctx("journal")?;
    ensure_eq!(journal.len(), 3, "manifest and two artifact events");
    ensure!(
        matches!(journal[2].event, StoreEvent::ArtifactStored { .. }),
        "artifact journal event: {:?}",
        journal[2].event
    );

    let mut misbound = first.clone();
    misbound.manifest_sha256 = format!("sha256:{}", "a".repeat(64));
    let refused = store.put_artifact(&misbound).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a binding to an unstored digest refuses: {refused:?}"
    );
    let mut nul = snapshot("epoch.2", 2)?;
    nul.display
        .subject_labels
        .insert("alice".into(), "nul\u{0}label".into());
    let refused = store.put_snapshot(&nul).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "U+0000 refuses as unstorable, never as a backend failure: {refused:?}"
    );
    let mut invalid = snapshot("epoch.3", 2)?;
    invalid.anchors.clear();
    let refused = store.put_snapshot(&invalid).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a structurally invalid snapshot refuses: {refused:?}"
    );
    ensure_eq!(
        store.journal(0, 10).await.ctx("journal")?.len(),
        3,
        "refused records journal nothing"
    );
    Ok(())
}

/// A manifest that does not verify and artifacts that fail their own validation are refused
/// with no row and no journal event.
pub async fn check_invalid_records_are_refused_before_storage<S: EngineArtifactStore>(
    store: &S,
) -> Outcome {
    let mut tampered = manifest()?;
    tampered.mechanism_sha256 = format!("sha256:{}", "0".repeat(64));
    let refused = store.put_manifest(&tampered).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "tampered manifest: {refused:?}"
    );
    ensure!(
        store
            .get_manifest(&tampered.mechanism_sha256)
            .await
            .ctx("manifest read")?
            .is_none(),
        "a refused manifest is not stored"
    );
    let mut claiming_production = artifact(&manifest()?.mechanism_sha256, Rational::new(1, 8))?;
    claiming_production.production_authorized = true;
    let refused = store.put_artifact(&claiming_production).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "production-claiming artifact: {refused:?}"
    );
    let mut unnormalized = artifact(&manifest()?.mechanism_sha256, Rational::new(1, 8))?;
    unnormalized
        .anchor_vector
        .insert("anchor-group:bob".to_owned(), Rational::new(1, 2));
    let refused = store.put_artifact(&unnormalized).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "unnormalized anchor weights: {refused:?}"
    );
    ensure!(
        store.journal(0, 10).await.ctx("journal")?.is_empty(),
        "nothing refused is journalled"
    );
    Ok(())
}

pub async fn check_absent_records_read_as_none<S: EngineArtifactStore>(store: &S) -> Outcome {
    ensure!(
        store
            .get_roster(&operator("nobody")?)
            .await
            .ctx("roster read")?
            .is_none(),
        "absent roster"
    );
    ensure!(
        store
            .get_snapshot("consumer.makeup", "epoch.absent")
            .await
            .ctx("snapshot read")?
            .is_none(),
        "absent snapshot"
    );
    let absent = format!("sha256:{}", "0".repeat(64));
    ensure!(
        store
            .get_manifest(&absent)
            .await
            .ctx("manifest read")?
            .is_none(),
        "absent manifest"
    );
    ensure!(
        store
            .get_artifact(&absent)
            .await
            .ctx("artifact read")?
            .is_none(),
        "absent artifact"
    );
    ensure!(
        store.journal(0, 10).await.ctx("journal")?.is_empty(),
        "empty journal"
    );
    Ok(())
}

/// Journal pages are exclusive of `after_sequence`, gapless from 1, and a zero limit is an
/// empty page; both probes agree with the paged journal.
pub async fn check_journal_pages_by_sequence<S: EngineArtifactStore>(store: &S) -> Outcome {
    for _ in 0..3 {
        store.put_roster(&roster()?).await.ctx("roster")?;
    }
    let page = store.journal(1, 1).await.ctx("journal page")?;
    ensure_eq!(
        page.iter().map(|row| row.sequence).collect::<Vec<_>>(),
        vec![2],
        "page after 1 limited to 1"
    );
    ensure!(
        store.journal(3, 10).await.ctx("journal tail")?.is_empty(),
        "nothing after the head"
    );
    ensure_eq!(
        journal_all(store)
            .await?
            .iter()
            .map(|row| row.sequence)
            .collect::<Vec<_>>(),
        vec![1, 2, 3],
        "gapless from 1"
    );
    ensure!(
        store.journal(0, 0).await.ctx("zero limit")?.is_empty(),
        "a zero limit is an empty page"
    );
    ensure_eq!(
        store.journal_high_water().await.ctx("high water")?,
        3,
        "verified probe"
    );
    ensure_eq!(store.journal_head().await.ctx("head")?, 3, "cheap probe");
    ensure!(
        store.journal(3, 10).await.ctx("journal")?.is_empty(),
        "nothing above the high water"
    );
    Ok(())
}

/// First half of the journal-probe suite: both probes start at 0 and track three appends.
/// The caller then removes journal sequence 2 through its adapter's own seam and runs
/// [`check_journal_probes_after_hole`].
pub async fn check_journal_probes_before_hole<S: EngineArtifactStore>(store: &S) -> Outcome {
    ensure_eq!(store.journal_head().await.ctx("head")?, 0, "empty head");
    ensure_eq!(
        store.journal_high_water().await.ctx("high water")?,
        0,
        "empty high water"
    );
    for _ in 0..3 {
        store.put_roster(&roster()?).await.ctx("roster")?;
    }
    ensure_eq!(store.journal_head().await.ctx("head")?, 3, "head");
    ensure_eq!(
        store.journal_high_water().await.ctx("high water")?,
        3,
        "high water"
    );
    Ok(())
}

/// Second half: with sequence 2 removed the cheap head still answers, and the verified probe
/// refuses with the exact row count and high water.
pub async fn check_journal_probes_after_hole<S: EngineArtifactStore>(store: &S) -> Outcome {
    ensure_eq!(
        store.journal_head().await.ctx("head")?,
        3,
        "the cheap probe does not verify"
    );
    let verified = store.journal_high_water().await;
    ensure!(
        matches!(
            verified,
            Err(StoreError::JournalNotGapless {
                rows: 2,
                high_water: 3
            })
        ),
        "a holed journal refuses the verified probe: {verified:?}"
    );
    Ok(())
}
