//! Additive Contextual Passport Phase 5 room-moderation projection.
//!
//! This module consumes only prior verified reliability snapshots and emits an in-memory internal
//! projection. It has no vote input, ledger write, persistence, API, or production activation path.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::Rational;
use ratahq_store::Store;
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{
    context_contracts::{
        ROOM_CONTEXT_DECLARATION_SCHEMA, RegisteredEventType, RoomContextDeclaration,
        RoomContextDeclarationWire, RoomId,
    },
    evidence_contracts::MembershipHandle,
    evidence_persistence::{
        AuthenticatedDerivationCut, CanonicalContinuityRosterWire, DurableEvidenceLedger,
        EvidenceKeyRegistry, EvidencePersistenceError, derivation_control_group_id,
    },
    reliability_derivation::{
        DerivedReliability, PassportDerivationParameterSet, RELIABILITY_SNAPSHOT_SCHEMA,
        ReliabilitySnapshot, verify_snapshot_from_cut,
    },
};

pub const ROOM_MODERATION_POLICY_SCHEMA: &str = "ratahq-room-moderation-policy/1";
pub const ROOM_INFLUENCE_GROUPING_SCHEMA: &str = "ratahq-room-influence-grouping/1";
pub const ROOM_MODERATION_PROJECTION_SCHEMA: &str = "ratahq-room-moderation-projection/1";
pub const ROOM_MODERATION_METHOD_ID: &str = "bounded-prior-room-influence/1";
pub const MAX_ROOM_PARTICIPANTS: usize = 1_024;
pub const MAX_GROUP_IDENTIFIER_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectionPresentation {
    Compact,
    Standard,
    Detailed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModerationWorkflow {
    Ordering,
    CollapseAndReview,
    ReviewOnly,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomModerationPolicyContent {
    pub policy_id: String,
    pub version: u64,
    pub application_id: ApplicationId,
    pub room_id: RoomId,
    pub supported_event_types: BTreeSet<RegisteredEventType>,
    pub ordering_threshold: Rational,
    pub collapse_threshold: Rational,
    pub review_queue_threshold: Rational,
    pub presentation: ProjectionPresentation,
    pub workflow: ModerationWorkflow,
    pub newcomer_baseline: Rational,
    pub maximum_total_multiplier: Rational,
    pub effective_at_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomModerationPolicy {
    pub schema_version: String,
    pub content: RoomModerationPolicyContent,
    pub content_digest: String,
}

impl RoomModerationPolicy {
    pub fn build(
        content: RoomModerationPolicyContent,
    ) -> Result<Self, RoomModerationProjectionError> {
        let content_digest = digest_value(&content)?;
        Self::admit(Self {
            schema_version: ROOM_MODERATION_POLICY_SCHEMA.to_owned(),
            content,
            content_digest,
        })
    }

    pub fn admit(wire: Self) -> Result<Self, RoomModerationProjectionError> {
        if wire.schema_version != ROOM_MODERATION_POLICY_SCHEMA {
            return Err(RoomModerationProjectionError::PolicySchemaRefused);
        }
        if wire.content_digest != digest_value(&wire.content)? {
            return Err(RoomModerationProjectionError::PolicyDigestMismatch);
        }
        validate_policy(&wire.content)?;
        Ok(wire)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomInfluenceGroupingEntry {
    pub membership_handle: MembershipHandle,
    pub principal_group_id: String,
    pub reciprocal_group_id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomInfluenceGroupingContent {
    pub tenant_id: TenantId,
    pub application_id: ApplicationId,
    pub room_id: RoomId,
    pub projection_epoch: u64,
    pub frozen_at_unix_seconds: u64,
    pub entries: Vec<RoomInfluenceGroupingEntry>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomInfluenceGrouping {
    pub schema_version: String,
    pub content: RoomInfluenceGroupingContent,
    pub content_digest: String,
    pub signature_sha256: String,
    pub signature_hex: String,
}

impl RoomInfluenceGrouping {
    fn validate_shape(&self) -> Result<Vec<u8>, RoomModerationProjectionError> {
        if self.schema_version != ROOM_INFLUENCE_GROUPING_SCHEMA {
            return Err(RoomModerationProjectionError::GroupingRefused);
        }
        let bytes = serde_json::to_vec(&self.content)
            .map_err(|error| RoomModerationProjectionError::Serialization(error.to_string()))?;
        if self.content_digest != digest_bytes(&bytes)
            || !is_sha256_digest(&self.signature_sha256)
            || self.content.projection_epoch == 0
            || self.content.frozen_at_unix_seconds == 0
            || self.content.entries.is_empty()
            || self.content.entries.len() > MAX_ROOM_PARTICIPANTS
        {
            return Err(RoomModerationProjectionError::GroupingRefused);
        }
        let mut handles = BTreeSet::new();
        for entry in &self.content.entries {
            if !handles.insert(entry.membership_handle.clone())
                || !valid_group_identifier(&entry.principal_group_id)
                || !valid_group_identifier(&entry.reciprocal_group_id)
            {
                return Err(RoomModerationProjectionError::GroupingRefused);
            }
        }
        Ok(bytes)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomModerationProjectionInput {
    pub projection_epoch: u64,
    pub weights_frozen_at_unix_seconds: u64,
    pub voting_opens_at_unix_seconds: u64,
    pub participants: Vec<MembershipHandle>,
    pub snapshots: Vec<ReliabilitySnapshot>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum InfluenceBasis {
    NewcomerBaseline,
    PriorReliability,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ParticipantInfluence {
    pub membership_handle: MembershipHandle,
    pub baseline_allocation: Rational,
    pub reliability_bonus: Rational,
    pub stewardship_bonus: Rational,
    pub total_influence: Rational,
    pub basis: InfluenceBasis,
    pub reliability_snapshot_digest: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomModerationProjectionContent {
    pub method_identifier: String,
    pub application_id: ApplicationId,
    pub room_id: RoomId,
    pub projection_epoch: u64,
    pub weights_frozen_at_unix_seconds: u64,
    pub voting_opens_at_unix_seconds: u64,
    pub policy: RoomModerationPolicy,
    pub policy_digest: String,
    pub room_context_declaration_digest: String,
    pub evidence_state_manifest_digest: String,
    pub continuity_roster_digest: String,
    pub continuity_roster_version: u64,
    pub influence_grouping_digest: String,
    pub influence_grouping_signature_sha256: String,
    pub snapshot_digests: Vec<String>,
    pub participant_influence: Vec<ParticipantInfluence>,
    pub total_influence: Rational,
    pub replay_input: RoomModerationProjectionInput,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomModerationProjection {
    pub schema_version: String,
    pub content: RoomModerationProjectionContent,
    pub content_digest: String,
}

#[derive(Debug, Error)]
pub enum RoomModerationProjectionError {
    #[error("unknown room moderation policy schema")]
    PolicySchemaRefused,
    #[error("room moderation policy digest does not bind its content")]
    PolicyDigestMismatch,
    #[error("room moderation policy is outside the governed Phase 5 bounds: {0}")]
    PolicyBound(&'static str),
    #[error("room influence grouping is malformed, incomplete, or digest-mismatched")]
    GroupingRefused,
    #[error("room influence grouping is not authenticated by the continuity governor")]
    GroupingUnauthenticated,
    #[error("projection input is stale, current-epoch, foreign-room, or incomplete")]
    ProjectionInputRefused,
    #[error("a prior snapshot is malformed, duplicated, stale, or context-ineligible")]
    SnapshotRefused,
    #[error("participant continuity is unavailable")]
    ContinuityUnavailable,
    #[error("a projection does not reproduce exactly")]
    ProjectionReplayMismatch,
    #[error("bounded arithmetic could not produce an encodable projection")]
    ArithmeticUnavailable,
    #[error(transparent)]
    Persistence(#[from] EvidencePersistenceError),
    #[error("serialization failed: {0}")]
    Serialization(String),
}

/// Verify all durable inputs and derive one in-memory projection. Current votes are deliberately
/// absent from this interface, and the ledger is borrowed read-only. `parameters` is the
/// governed derivation parameter set for the workload: every supplied snapshot must carry
/// exactly that set, and the reliability-bonus ceiling applied below comes from it, never
/// from snapshot bytes. Cheap snapshot-admissibility refusals run before any durable read.
pub async fn project_room_moderation<S: Store>(
    ledger: &DurableEvidenceLedger<S>,
    manifest_bytes: &[u8],
    room: &RoomContextDeclaration,
    parameters: &PassportDerivationParameterSet,
    policy: RoomModerationPolicy,
    grouping: RoomInfluenceGrouping,
    input: RoomModerationProjectionInput,
) -> Result<RoomModerationProjection, RoomModerationProjectionError> {
    let policy = RoomModerationPolicy::admit(policy)?;
    let grouping_bytes = grouping.validate_shape()?;
    validate_projection_input(room.wire(), &policy, &grouping, &input)?;
    check_snapshot_admissibility(room.wire(), parameters, &input)?;
    ledger.verify_state_manifest(manifest_bytes).await?;
    ledger
        .verify_derivation_governor_artifact(
            &grouping.content.tenant_id,
            &grouping_bytes,
            &grouping.signature_hex,
            &grouping.signature_sha256,
        )
        .map_err(|_| RoomModerationProjectionError::GroupingUnauthenticated)?;
    // One authenticated durable cut serves every snapshot replay and the projection below:
    // the opening manifest check bounds this window and the closing check refuses a run that
    // straddled a cooperative write. While snapshots remain unverified, durable-load failures
    // keep the replay path's opaque SnapshotRefused; with no snapshots supplied, no record cut
    // is needed at all and the roster load keeps its top-level reporting.
    let manifest_digest = digest_bytes(manifest_bytes);
    let snapshots_pending = !input.snapshots.is_empty();
    let records = if snapshots_pending {
        ledger
            .derivation_records()
            .await
            .map_err(|_| RoomModerationProjectionError::SnapshotRefused)?
    } else {
        Vec::new()
    };
    let roster = ledger
        .derivation_continuity_roster()
        .await
        .map_err(|error| {
            if snapshots_pending {
                RoomModerationProjectionError::SnapshotRefused
            } else {
                RoomModerationProjectionError::Persistence(error)
            }
        })?
        .ok_or(if snapshots_pending {
            RoomModerationProjectionError::SnapshotRefused
        } else {
            RoomModerationProjectionError::ContinuityUnavailable
        })?;
    for snapshot in &input.snapshots {
        verify_snapshot_from_cut(
            &records,
            &roster,
            manifest_digest.clone(),
            &room.wire().application_id,
            snapshot,
            parameters,
        )
        .map_err(|_| RoomModerationProjectionError::SnapshotRefused)?;
    }
    let projection = project_from_cut(
        room.wire(),
        manifest_digest,
        &roster,
        parameters,
        policy,
        grouping,
        input,
    )?;
    ledger.verify_state_manifest(manifest_bytes).await?;
    Ok(projection)
}

/// Derive one in-memory room-moderation projection directly from an already-authenticated
/// derivation cut, preserving the exact validation and refusal precedence of
/// [`project_room_moderation`].
pub(crate) fn project_room_moderation_from_cut(
    cut: &AuthenticatedDerivationCut,
    keys: &EvidenceKeyRegistry,
    room: &RoomContextDeclarationWire,
    parameters: &PassportDerivationParameterSet,
    policy: RoomModerationPolicy,
    grouping: RoomInfluenceGrouping,
    input: RoomModerationProjectionInput,
) -> Result<RoomModerationProjection, RoomModerationProjectionError> {
    let policy = RoomModerationPolicy::admit(policy)?;
    let grouping_bytes = grouping.validate_shape()?;
    validate_projection_input(room, &policy, &grouping, &input)?;
    check_snapshot_admissibility(room, parameters, &input)?;
    if grouping.content.tenant_id != cut.tenant_id {
        return Err(RoomModerationProjectionError::GroupingUnauthenticated);
    }
    keys.verify_governor_signature(
        &grouping.content.tenant_id,
        &grouping_bytes,
        &grouping.signature_hex,
        &grouping.signature_sha256,
    )
    .map_err(|_| RoomModerationProjectionError::GroupingUnauthenticated)?;
    let snapshots_pending = !input.snapshots.is_empty();
    let roster = cut.roster.as_ref().ok_or(if snapshots_pending {
        RoomModerationProjectionError::SnapshotRefused
    } else {
        RoomModerationProjectionError::ContinuityUnavailable
    })?;
    for snapshot in &input.snapshots {
        verify_snapshot_from_cut(
            &cut.records,
            roster,
            cut.manifest_digest.clone(),
            &room.application_id,
            snapshot,
            parameters,
        )
        .map_err(|_| RoomModerationProjectionError::SnapshotRefused)?;
    }
    project_from_cut(
        room,
        cut.manifest_digest.clone(),
        roster,
        parameters,
        policy,
        grouping,
        input,
    )
}

/// Re-verify every declared durable input and require byte-identical projection replay.
pub async fn verify_room_moderation_projection<S: Store>(
    ledger: &DurableEvidenceLedger<S>,
    manifest_bytes: &[u8],
    room: &RoomContextDeclaration,
    parameters: &PassportDerivationParameterSet,
    grouping: RoomInfluenceGrouping,
    projection: &RoomModerationProjection,
) -> Result<(), RoomModerationProjectionError> {
    if projection.schema_version != ROOM_MODERATION_PROJECTION_SCHEMA
        || projection.content_digest != digest_value(&projection.content)?
    {
        return Err(RoomModerationProjectionError::ProjectionReplayMismatch);
    }
    let replayed = project_room_moderation(
        ledger,
        manifest_bytes,
        room,
        parameters,
        projection.content.policy.clone(),
        grouping,
        projection.content.replay_input.clone(),
    )
    .await?;
    if replayed != *projection {
        return Err(RoomModerationProjectionError::ProjectionReplayMismatch);
    }
    Ok(())
}

/// Cheap, durable-independent snapshot admissibility (D07): refuses an oversized list,
/// snapshots for non-participants, duplicates, malformed or unauthenticated snapshots, and
/// any snapshot whose embedded parameter set diverges from the governed set — all before
/// the caller commits durable replay work. Returns the per-participant snapshot index.
pub(crate) fn check_snapshot_admissibility<'a>(
    room: &RoomContextDeclarationWire,
    parameters: &PassportDerivationParameterSet,
    input: &'a RoomModerationProjectionInput,
) -> Result<BTreeMap<MembershipHandle, &'a ReliabilitySnapshot>, RoomModerationProjectionError> {
    let participant_set: BTreeSet<_> = input.participants.iter().collect();
    if input.snapshots.len() > input.participants.len() {
        return Err(RoomModerationProjectionError::SnapshotRefused);
    }
    let mut snapshot_index = BTreeMap::new();
    let mut cohort_snapshot: Option<&ReliabilitySnapshot> = None;
    for snapshot in &input.snapshots {
        let cohort_mismatch = cohort_snapshot.is_some_and(|first| {
            first.content.parameter_set_digest != snapshot.content.parameter_set_digest
                || first.content.key.assessment_meaning != snapshot.content.key.assessment_meaning
                || first.content.key.direction != snapshot.content.key.direction
                || first.content.key.mapping_set_id != snapshot.content.key.mapping_set_id
                || first.content.key.mapping_set_version != snapshot.content.key.mapping_set_version
                || first.content.key.outcome_type != snapshot.content.key.outcome_type
                || first.content.key.protocol_id != snapshot.content.key.protocol_id
        });
        if snapshot.schema_version != RELIABILITY_SNAPSHOT_SCHEMA
            || snapshot.content_digest != digest_value(&snapshot.content)?
            || PassportDerivationParameterSet::admit(snapshot.content.parameter_set.clone())
                .map(|admitted| admitted != *parameters)
                .unwrap_or(true)
            || snapshot.content.parameter_set_digest != parameters.content_digest
            || cohort_mismatch
            || !participant_set.contains(&snapshot.content.key.source_continuity)
            || snapshot.content.calculation_epoch >= input.projection_epoch
            || snapshot.content.calculation_cutoff_unix_seconds
                > input.weights_frozen_at_unix_seconds
            || snapshot.content.key.context_id != room.primary_context.context_id
            || snapshot.content.key.vocabulary_pack_id != room.primary_context.vocabulary_pack_id
            || snapshot.content.key.vocabulary_pack_version
                != room.primary_context.vocabulary_pack_version
            || !snapshot.content.stewardship.bonus.is_zero()
            || !snapshot
                .content
                .parameter_set
                .content
                .stewardship_bonus_ceiling
                .is_zero()
            || snapshot_index
                .insert(snapshot.content.key.source_continuity.clone(), snapshot)
                .is_some()
        {
            return Err(RoomModerationProjectionError::SnapshotRefused);
        }
        cohort_snapshot = Some(snapshot);
    }
    Ok(snapshot_index)
}

fn project_from_cut(
    room: &RoomContextDeclarationWire,
    manifest_digest: String,
    roster: &CanonicalContinuityRosterWire,
    parameters: &PassportDerivationParameterSet,
    policy: RoomModerationPolicy,
    grouping: RoomInfluenceGrouping,
    input: RoomModerationProjectionInput,
) -> Result<RoomModerationProjection, RoomModerationProjectionError> {
    let room_digest = digest_value(room)?;
    validate_projection_input(room, &policy, &grouping, &input)?;
    if grouping.content.tenant_id != roster.content.tenant_id {
        return Err(RoomModerationProjectionError::GroupingRefused);
    }

    let participant_set: BTreeSet<_> = input.participants.iter().cloned().collect();
    let grouping_set: BTreeSet<_> = grouping
        .content
        .entries
        .iter()
        .map(|entry| entry.membership_handle.clone())
        .collect();
    if participant_set != grouping_set {
        return Err(RoomModerationProjectionError::GroupingRefused);
    }
    let grouping_index: BTreeMap<_, _> = grouping
        .content
        .entries
        .iter()
        .map(|entry| (entry.membership_handle.clone(), entry))
        .collect();

    let snapshot_index = check_snapshot_admissibility(room, parameters, &input)?;
    let baseline = &policy.content.newcomer_baseline;
    let total_cap = baseline * &policy.content.maximum_total_multiplier;
    require_room_encodable(&total_cap)?;
    let bonus_headroom = &total_cap - baseline;
    require_room_encodable(&bonus_headroom)?;
    let mut control_ids = BTreeMap::new();
    let mut control_sizes: BTreeMap<String, u64> = BTreeMap::new();
    for handle in &input.participants {
        let control = derivation_control_group_id(roster, handle)
            .map_err(|_| RoomModerationProjectionError::ContinuityUnavailable)?
            .as_str()
            .to_owned();
        *control_sizes.entry(control.clone()).or_default() += 1;
        control_ids.insert(handle.clone(), control);
    }

    let mut influences = Vec::with_capacity(input.participants.len());
    for handle in &input.participants {
        let control = control_ids
            .get(handle)
            .ok_or(RoomModerationProjectionError::ContinuityUnavailable)?;
        let baseline_allocation = baseline
            .checked_div(&Rational::new(control_sizes[control] as i64, 1))
            .ok_or(RoomModerationProjectionError::ArithmeticUnavailable)?;
        require_room_encodable(&baseline_allocation)?;
        let snapshot = snapshot_index.get(handle).copied();
        let reliability_bonus = match snapshot {
            Some(snapshot) => match &snapshot.content.reliability {
                DerivedReliability::Published { estimate } => {
                    // Governed ceiling only: admissibility guarantees the snapshot carries
                    // this exact set, so reading it from snapshot bytes would be equivalent
                    // here but must never be the authority.
                    let product = &estimate.conservative_lower_quantile
                        * &parameters.content.reliability_bonus_ceiling;
                    require_room_encodable(&product)?;
                    product.min_ref(&bonus_headroom)
                }
                DerivedReliability::Abstained { .. } => Rational::zero(),
            },
            None => Rational::zero(),
        };
        require_room_encodable(&reliability_bonus)?;
        influences.push(ParticipantInfluence {
            membership_handle: handle.clone(),
            baseline_allocation: baseline_allocation.clone(),
            reliability_bonus,
            stewardship_bonus: Rational::zero(),
            total_influence: baseline_allocation,
            basis: if snapshot.is_some_and(|snapshot| {
                matches!(
                    snapshot.content.reliability,
                    DerivedReliability::Published { .. }
                )
            }) {
                InfluenceBasis::PriorReliability
            } else {
                InfluenceBasis::NewcomerBaseline
            },
            reliability_snapshot_digest: snapshot.map(|snapshot| snapshot.content_digest.clone()),
        });
    }

    cap_bonus_groups(
        &mut influences,
        &input.participants,
        &control_ids,
        &bonus_headroom,
    )?;
    let principal_ids: BTreeMap<_, _> = input
        .participants
        .iter()
        .map(|handle| {
            (
                handle.clone(),
                grouping_index[handle].principal_group_id.clone(),
            )
        })
        .collect();
    cap_bonus_groups(
        &mut influences,
        &input.participants,
        &principal_ids,
        &bonus_headroom,
    )?;
    let reciprocal_ids: BTreeMap<_, _> = input
        .participants
        .iter()
        .map(|handle| {
            (
                handle.clone(),
                grouping_index[handle].reciprocal_group_id.clone(),
            )
        })
        .collect();
    cap_bonus_groups(
        &mut influences,
        &input.participants,
        &reciprocal_ids,
        &bonus_headroom,
    )?;

    for influence in &mut influences {
        influence.total_influence = &(&influence.baseline_allocation
            + &influence.reliability_bonus)
            + &influence.stewardship_bonus;
        require_room_encodable(&influence.total_influence)?;
        if influence.total_influence <= Rational::zero() || influence.total_influence > total_cap {
            return Err(RoomModerationProjectionError::ArithmeticUnavailable);
        }
    }
    influences.sort_by(|left, right| left.membership_handle.cmp(&right.membership_handle));
    let total_influence = influences
        .iter()
        .fold(Rational::zero(), |total, influence| {
            &total + &influence.total_influence
        });
    require_room_encodable(&total_influence)?;
    require_projection_encodable(&influences, &total_influence, &policy.content)?;
    let mut snapshot_digests: Vec<_> = input
        .snapshots
        .iter()
        .map(|snapshot| snapshot.content_digest.clone())
        .collect();
    snapshot_digests.sort();
    let continuity_roster_digest = digest_value(roster)?;
    let content = RoomModerationProjectionContent {
        method_identifier: ROOM_MODERATION_METHOD_ID.to_owned(),
        application_id: room.application_id.clone(),
        room_id: room.room_id.clone(),
        projection_epoch: input.projection_epoch,
        weights_frozen_at_unix_seconds: input.weights_frozen_at_unix_seconds,
        voting_opens_at_unix_seconds: input.voting_opens_at_unix_seconds,
        policy_digest: policy.content_digest.clone(),
        policy,
        room_context_declaration_digest: room_digest,
        evidence_state_manifest_digest: manifest_digest,
        continuity_roster_digest,
        continuity_roster_version: roster.content.roster_version,
        influence_grouping_digest: grouping.content_digest,
        influence_grouping_signature_sha256: grouping.signature_sha256,
        snapshot_digests,
        participant_influence: influences,
        total_influence,
        replay_input: input,
    };
    let projection = RoomModerationProjection {
        schema_version: ROOM_MODERATION_PROJECTION_SCHEMA.to_owned(),
        content_digest: digest_value(&content)?,
        content,
    };
    ensure_projection_wire_closed(&projection)?;
    Ok(projection)
}

fn cap_bonus_groups(
    influences: &mut [ParticipantInfluence],
    participants: &[MembershipHandle],
    group_ids: &BTreeMap<MembershipHandle, String>,
    per_control_headroom: &Rational,
) -> Result<(), RoomModerationProjectionError> {
    let mut members: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, handle) in participants.iter().enumerate() {
        members
            .entry(group_ids[handle].as_str())
            .or_default()
            .push(index);
    }
    for indices in members.values() {
        let bonus = indices.iter().fold(Rational::zero(), |total, index| {
            &total + &influences[*index].reliability_bonus
        });
        require_room_encodable(&bonus)?;
        if bonus > *per_control_headroom && !bonus.is_zero() {
            let scale = per_control_headroom
                .checked_div(&bonus)
                .ok_or(RoomModerationProjectionError::ArithmeticUnavailable)?;
            require_room_encodable(&scale)?;
            for index in indices {
                let scaled = &influences[*index].reliability_bonus * &scale;
                require_room_encodable(&scaled)?;
                influences[*index].reliability_bonus = scaled;
            }
        }
    }
    Ok(())
}

fn validate_policy(
    value: &RoomModerationPolicyContent,
) -> Result<(), RoomModerationProjectionError> {
    if value.policy_id.is_empty()
        || value.version == 0
        || value.supported_event_types.is_empty()
        || value.newcomer_baseline != Rational::one()
        || ![
            Rational::one(),
            Rational::new(5, 4),
            Rational::new(3, 2),
            Rational::new(2, 1),
        ]
        .contains(&value.maximum_total_multiplier)
        || value.effective_at_unix_seconds == 0
        || value.effective_at_unix_seconds >= value.expires_at_unix_seconds
    {
        return Err(RoomModerationProjectionError::PolicyBound("identity"));
    }
    for threshold in [
        &value.ordering_threshold,
        &value.collapse_threshold,
        &value.review_queue_threshold,
    ] {
        if !threshold.checked_unit_interval() || !threshold.is_encodable() {
            return Err(RoomModerationProjectionError::PolicyBound("threshold"));
        }
    }
    if !value.newcomer_baseline.is_encodable() || !value.maximum_total_multiplier.is_encodable() {
        return Err(RoomModerationProjectionError::PolicyBound("identity"));
    }
    Ok(())
}

fn validate_projection_input(
    room: &RoomContextDeclarationWire,
    policy: &RoomModerationPolicy,
    grouping: &RoomInfluenceGrouping,
    input: &RoomModerationProjectionInput,
) -> Result<(), RoomModerationProjectionError> {
    if room.schema_version != ROOM_CONTEXT_DECLARATION_SCHEMA
        || policy.content.application_id != room.application_id
        || policy.content.room_id != room.room_id
        || !policy
            .content
            .supported_event_types
            .is_subset(&room.supported_event_types)
        || input.projection_epoch == 0
        || input.weights_frozen_at_unix_seconds == 0
        || input.weights_frozen_at_unix_seconds >= input.voting_opens_at_unix_seconds
        || room.effective_at > input.weights_frozen_at_unix_seconds
        || room.expires_at <= input.voting_opens_at_unix_seconds
        || policy.content.effective_at_unix_seconds > input.weights_frozen_at_unix_seconds
        || policy.content.expires_at_unix_seconds <= input.voting_opens_at_unix_seconds
        || input.participants.is_empty()
        || input.participants.len() > MAX_ROOM_PARTICIPANTS
        || input.participants.iter().collect::<BTreeSet<_>>().len() != input.participants.len()
        || grouping.content.application_id != room.application_id
        || grouping.content.room_id != room.room_id
        || grouping.content.projection_epoch != input.projection_epoch
        || grouping.content.frozen_at_unix_seconds != input.weights_frozen_at_unix_seconds
    {
        return Err(RoomModerationProjectionError::ProjectionInputRefused);
    }
    Ok(())
}

fn require_room_encodable(value: &Rational) -> Result<(), RoomModerationProjectionError> {
    if value.is_encodable() {
        Ok(())
    } else {
        Err(RoomModerationProjectionError::ArithmeticUnavailable)
    }
}

fn require_projection_encodable(
    influences: &[ParticipantInfluence],
    total_influence: &Rational,
    policy: &RoomModerationPolicyContent,
) -> Result<(), RoomModerationProjectionError> {
    require_room_encodable(total_influence)?;
    require_room_encodable(&policy.ordering_threshold)?;
    require_room_encodable(&policy.collapse_threshold)?;
    require_room_encodable(&policy.review_queue_threshold)?;
    require_room_encodable(&policy.newcomer_baseline)?;
    require_room_encodable(&policy.maximum_total_multiplier)?;
    for influence in influences {
        require_room_encodable(&influence.baseline_allocation)?;
        require_room_encodable(&influence.reliability_bonus)?;
        require_room_encodable(&influence.stewardship_bonus)?;
        require_room_encodable(&influence.total_influence)?;
    }
    Ok(())
}

fn ensure_projection_wire_closed(
    projection: &RoomModerationProjection,
) -> Result<(), RoomModerationProjectionError> {
    let bytes = serde_json::to_vec(projection)
        .map_err(|error| RoomModerationProjectionError::Serialization(error.to_string()))?;
    let parsed: RoomModerationProjection = serde_json::from_slice(&bytes)
        .map_err(|_| RoomModerationProjectionError::ArithmeticUnavailable)?;
    if parsed != *projection {
        return Err(RoomModerationProjectionError::ArithmeticUnavailable);
    }
    Ok(())
}

fn valid_group_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_GROUP_IDENTIFIER_BYTES
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
}

fn is_sha256_digest(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn digest_value<T: Serialize>(value: &T) -> Result<String, RoomModerationProjectionError> {
    let bytes = serde_json::to_vec(value)
        .map_err(|error| RoomModerationProjectionError::Serialization(error.to_string()))?;
    Ok(digest_bytes(&bytes))
}

fn digest_bytes(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::{
        AssessmentDirection, AssessmentMeaning, BaselineMode, CANONICAL_CONTINUITY_ROSTER_SCHEMA,
        CanonicalContinuityRosterContent, ContextDescriptorWire, ContextId, ContinuityDisposition,
        ContinuityEntry, ControlGroupId, DerivationCaps, MappingLineage, MappingSetId,
        OutcomeTypeId, PassportDerivationParameterSet, PassportDerivationParameterSetContent,
        PortabilityDefault, PublishedReliability, RELIABILITY_METHOD_ID, RegisteredPurposeId,
        ReliabilityComparators, ReliabilityCounts, ReliabilityDerivationInput, ReliabilityKey,
        ReliabilitySnapshotContent, RoomDeclarationId, RoomDiscoverability, StewardshipSummary,
        VisibilityDefault, VocabularyConceptId, VocabularyPackId,
    };

    fn handle(value: &str) -> MembershipHandle {
        MembershipHandle::new(value).unwrap()
    }

    fn digest64(character: char) -> String {
        format!("sha256:{}", character.to_string().repeat(64))
    }

    fn room() -> RoomContextDeclarationWire {
        RoomContextDeclarationWire {
            schema_version: ROOM_CONTEXT_DECLARATION_SCHEMA.into(),
            declaration_id: RoomDeclarationId::new("room-declaration-1").unwrap(),
            application_id: ApplicationId::new("application-1").unwrap(),
            room_id: RoomId::new("room-1").unwrap(),
            notice_version: crate::NoticeVersion::new("notice-1").unwrap(),
            discoverability: RoomDiscoverability::Listed,
            primary_context: ContextDescriptorWire {
                schema_version: crate::CONTEXT_DESCRIPTOR_SCHEMA.into(),
                context_id: ContextId::new("context-1").unwrap(),
                vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
                vocabulary_pack_version: 1,
                concept_id: VocabularyConceptId::new("concept-1").unwrap(),
                purposes: [RegisteredPurposeId::new("moderation").unwrap()]
                    .into_iter()
                    .collect(),
                mapping_path: Vec::new(),
                mapped_target: None,
            },
            secondary_contexts: Vec::new(),
            supported_event_types: [RegisteredEventType::new("typed-vote").unwrap()]
                .into_iter()
                .collect(),
            visibility_default: VisibilityDefault::PurposeBoundRecipient,
            portability_default: PortabilityDefault::ApplicationLocal,
            effective_at: 10,
            expires_at: 10_000,
        }
    }

    fn policy(multiplier: Rational) -> RoomModerationPolicy {
        RoomModerationPolicy::build(RoomModerationPolicyContent {
            policy_id: "policy-1".into(),
            version: 1,
            application_id: ApplicationId::new("application-1").unwrap(),
            room_id: RoomId::new("room-1").unwrap(),
            supported_event_types: [RegisteredEventType::new("typed-vote").unwrap()]
                .into_iter()
                .collect(),
            ordering_threshold: Rational::new(1, 2),
            collapse_threshold: Rational::new(1, 4),
            review_queue_threshold: Rational::new(3, 4),
            presentation: ProjectionPresentation::Standard,
            workflow: ModerationWorkflow::CollapseAndReview,
            newcomer_baseline: Rational::one(),
            maximum_total_multiplier: multiplier,
            effective_at_unix_seconds: 10,
            expires_at_unix_seconds: 10_000,
        })
        .unwrap()
    }

    fn grouping(handles: &[MembershipHandle]) -> RoomInfluenceGrouping {
        let content = RoomInfluenceGroupingContent {
            tenant_id: TenantId::new("tenant-1").unwrap(),
            application_id: ApplicationId::new("application-1").unwrap(),
            room_id: RoomId::new("room-1").unwrap(),
            projection_epoch: 2,
            frozen_at_unix_seconds: 500,
            entries: handles
                .iter()
                .map(|membership_handle| RoomInfluenceGroupingEntry {
                    membership_handle: membership_handle.clone(),
                    principal_group_id: "principal-1".into(),
                    reciprocal_group_id: "reciprocal-1".into(),
                })
                .collect(),
        };
        RoomInfluenceGrouping {
            schema_version: ROOM_INFLUENCE_GROUPING_SCHEMA.into(),
            content_digest: digest_value(&content).unwrap(),
            content,
            signature_sha256: digest64('1'),
            signature_hex: "00".repeat(64),
        }
    }

    fn roster(entries: &[(&str, &str)]) -> CanonicalContinuityRosterWire {
        let content = CanonicalContinuityRosterContent {
            tenant_id: TenantId::new("tenant-1").unwrap(),
            roster_version: 1,
            entries: entries
                .iter()
                .map(|(membership, control)| ContinuityEntry {
                    membership_handle: handle(membership),
                    control_group_id: ControlGroupId::new(*control).unwrap(),
                    disposition: ContinuityDisposition::Established,
                })
                .collect(),
        };
        CanonicalContinuityRosterWire {
            schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.into(),
            content_digest: digest_value(&content).unwrap(),
            content,
            signature_sha256: digest64('2'),
        }
    }

    fn input(handles: &[MembershipHandle]) -> RoomModerationProjectionInput {
        RoomModerationProjectionInput {
            projection_epoch: 2,
            weights_frozen_at_unix_seconds: 500,
            voting_opens_at_unix_seconds: 600,
            participants: handles.to_vec(),
            snapshots: Vec::new(),
        }
    }

    fn parameter_set(bonus_ceiling: Rational) -> PassportDerivationParameterSet {
        PassportDerivationParameterSet::build(PassportDerivationParameterSetContent {
            parameter_set_id: "phase5-test".into(),
            version: 1,
            prior_family: "contextual-beta".into(),
            prior_strength: Rational::new(2, 1),
            baseline_mode: BaselineMode::LocalNeutral,
            context_baseline: Rational::new(1, 2),
            lower_tail_probability: Rational::new(1, 20),
            central_interval_tail_probability: Rational::new(1, 40),
            wilson_z_squared: Rational::new(2_401, 625),
            minimum_eligible_trials: 1,
            minimum_effective_clusters: 1,
            minimum_favorable_support: Rational::zero(),
            minimum_adverse_support: Rational::zero(),
            maximum_interval_width: Rational::one(),
            minimum_mature_resolution_rate: Rational::zero(),
            caps: DerivationCaps {
                individual: Rational::one(),
                dependency: Rational::one(),
                reciprocal_group: Rational::one(),
                principal: Rational::one(),
                control_group: Rational::one(),
            },
            reliability_bonus_ceiling: bonus_ceiling,
            stewardship_bonus_ceiling: Rational::zero(),
            maximum_mapping_hops: 1,
            quantile_decimal_places: 6,
            quantile_max_iterations: 128,
        })
        .unwrap()
    }

    fn snapshot(source: &str, lower: Rational, bonus_ceiling: Rational) -> ReliabilitySnapshot {
        let parameter_set = parameter_set(bonus_ceiling);
        let mapping_set_id = MappingSetId::new("mapping-1").unwrap();
        let key = ReliabilityKey {
            source_continuity: handle(source),
            assessment_meaning: AssessmentMeaning::Observation,
            direction: AssessmentDirection::Favorable,
            context_id: ContextId::new("context-1").unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
            mapping_set_id: mapping_set_id.clone(),
            mapping_set_version: 1,
            outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
            protocol_id: "protocol-1".into(),
            calculation_epoch: 1,
        };
        let replay_input = ReliabilityDerivationInput {
            key: key.clone(),
            declarations: Vec::new(),
            mapping_lineage: MappingLineage {
                mapping_set_id: mapping_set_id.clone(),
                mapping_set_version: 1,
                mapping_set_digest: digest64('3'),
                mapping_hops: 1,
            },
            vocabulary_pack_digest: digest64('4'),
            calculation_cutoff_unix_seconds: 400,
        };
        let content = ReliabilitySnapshotContent {
            method_identifier: RELIABILITY_METHOD_ID.into(),
            parameter_set_digest: parameter_set.content_digest.clone(),
            parameter_set,
            evidence_state_manifest_digest: digest64('5'),
            vocabulary_pack_digest: digest64('4'),
            mapping_lineage: replay_input.mapping_lineage.clone(),
            continuity_roster_digest: digest64('6'),
            continuity_roster_version: 1,
            input_records: Vec::new(),
            dependency_cluster_digests: Vec::new(),
            calculation_cutoff_unix_seconds: 400,
            calculation_epoch: 1,
            key,
            counts: ReliabilityCounts {
                raw_favorable: 1,
                raw_unfavorable: 0,
                effective_favorable: Rational::one(),
                effective_unfavorable: Rational::zero(),
                effective_independent_clusters: 1,
                distinct_control_groups: 1,
                maximum_control_group_share: Rational::one(),
                mature_resolution_rate: Rational::one(),
                mature_unresolved_count: 0,
            },
            reliability: DerivedReliability::Published {
                estimate: Box::new(PublishedReliability {
                    posterior_mean: Rational::new(3, 4),
                    baseline_distance_from_prior: Rational::new(1, 4),
                    conservative_lower_quantile: lower,
                    central_interval_lower: Rational::new(1, 4),
                    central_interval_upper: Rational::new(9, 10),
                }),
            },
            comparators: ReliabilityComparators {
                no_publication: true,
                direct_only_resolved_count: 1,
                local_unpooled_beta_mean: Rational::new(2, 3),
                wilson_lower_bound: Rational::new(1, 5),
                wilson_only_available: true,
            },
            stewardship: StewardshipSummary {
                eligible_records: Vec::new(),
                bonus: Rational::zero(),
            },
            adverse_material: crate::AdverseMaterialSummary {
                corroborated_records: Vec::new(),
                numeric_score: None,
            },
            replay_input,
        };
        ReliabilitySnapshot {
            schema_version: RELIABILITY_SNAPSHOT_SCHEMA.into(),
            content_digest: digest_value(&content).unwrap(),
            content,
        }
    }

    fn project(
        parameters: &PassportDerivationParameterSet,
        handles: &[MembershipHandle],
        roster: CanonicalContinuityRosterWire,
        policy: RoomModerationPolicy,
        grouping: RoomInfluenceGrouping,
        mut input: RoomModerationProjectionInput,
        snapshots: Vec<ReliabilitySnapshot>,
    ) -> Result<RoomModerationProjection, RoomModerationProjectionError> {
        input.snapshots = snapshots;
        project_from_cut(
            &room(),
            digest64('8'),
            &roster,
            parameters,
            policy,
            grouping,
            input,
        )
        .inspect(|projection| {
            assert_eq!(
                projection.content.participant_influence.len(),
                handles.len()
            );
        })
    }

    #[test]
    fn newcomer_without_history_receives_nonzero_equal_control_baseline() {
        let handles = [handle("source-1"), handle("source-2")];
        let projection = project(
            &parameter_set(Rational::one()),
            &handles,
            roster(&[("source-1", "control-1"), ("source-2", "control-2")]),
            policy(Rational::new(2, 1)),
            grouping(&handles),
            input(&handles),
            Vec::new(),
        )
        .unwrap();
        for influence in projection.content.participant_influence {
            assert_eq!(influence.baseline_allocation, Rational::one());
            assert_eq!(influence.total_influence, Rational::one());
            assert_eq!(influence.basis, InfluenceBasis::NewcomerBaseline);
        }
    }

    #[test]
    fn shared_control_handles_split_one_positive_baseline_without_group_disclosure() {
        let handles = [handle("source-1"), handle("source-2")];
        let projection = project(
            &parameter_set(Rational::one()),
            &handles,
            roster(&[("source-1", "control-1"), ("source-2", "control-1")]),
            policy(Rational::new(2, 1)),
            grouping(&handles),
            input(&handles),
            Vec::new(),
        )
        .unwrap();
        let total_baseline = projection.content.participant_influence.iter().fold(
            Rational::zero(),
            |total, value| {
                assert!(value.baseline_allocation > Rational::zero());
                &total + &value.baseline_allocation
            },
        );
        assert_eq!(total_baseline, Rational::one());
        let encoded = serde_json::to_string(&projection).unwrap();
        assert!(!encoded.contains("control-1"));
        assert!(!encoded.contains("principal-1"));
        assert!(!encoded.contains("reciprocal-1"));
    }

    #[test]
    fn prior_reliability_bonus_is_exact_and_capped_by_policy() {
        let handles = [handle("source-1")];
        let projection = project(
            &parameter_set(Rational::one()),
            &handles,
            roster(&[("source-1", "control-1")]),
            policy(Rational::new(5, 4)),
            grouping(&handles),
            input(&handles),
            vec![snapshot("source-1", Rational::one(), Rational::one())],
        )
        .unwrap();
        let influence = &projection.content.participant_influence[0];
        assert_eq!(influence.reliability_bonus, Rational::new(1, 4));
        assert_eq!(influence.total_influence, Rational::new(5, 4));
        assert_eq!(influence.stewardship_bonus, Rational::zero());
    }

    #[test]
    fn shared_control_cannot_multiply_bonus_budget() {
        let handles = [handle("source-1"), handle("source-2")];
        let projection = project(
            &parameter_set(Rational::one()),
            &handles,
            roster(&[("source-1", "control-1"), ("source-2", "control-1")]),
            policy(Rational::new(3, 2)),
            grouping(&handles),
            input(&handles),
            vec![
                snapshot("source-1", Rational::one(), Rational::one()),
                snapshot("source-2", Rational::one(), Rational::one()),
            ],
        )
        .unwrap();
        let total = projection
            .content
            .participant_influence
            .iter()
            .fold(Rational::zero(), |sum, value| &sum + &value.total_influence);
        assert_eq!(total, Rational::new(3, 2));
    }

    #[test]
    fn principal_group_cannot_multiply_bonus_across_distinct_controls() {
        let handles = [handle("source-1"), handle("source-2")];
        let mut grouping = grouping(&handles);
        grouping.content.entries[0].reciprocal_group_id = "reciprocal-1".into();
        grouping.content.entries[1].reciprocal_group_id = "reciprocal-2".into();
        grouping.content_digest = digest_value(&grouping.content).unwrap();
        let projection = project(
            &parameter_set(Rational::one()),
            &handles,
            roster(&[("source-1", "control-1"), ("source-2", "control-2")]),
            policy(Rational::new(3, 2)),
            grouping,
            input(&handles),
            vec![
                snapshot("source-1", Rational::one(), Rational::one()),
                snapshot("source-2", Rational::one(), Rational::one()),
            ],
        )
        .unwrap();
        assert_eq!(projection.content.total_influence, Rational::new(5, 2));
    }

    #[test]
    fn reciprocal_group_cannot_multiply_bonus_across_distinct_controls() {
        let handles = [handle("source-1"), handle("source-2")];
        let mut grouping = grouping(&handles);
        grouping.content.entries[0].principal_group_id = "principal-1".into();
        grouping.content.entries[1].principal_group_id = "principal-2".into();
        grouping.content_digest = digest_value(&grouping.content).unwrap();
        let projection = project(
            &parameter_set(Rational::one()),
            &handles,
            roster(&[("source-1", "control-1"), ("source-2", "control-2")]),
            policy(Rational::new(3, 2)),
            grouping,
            input(&handles),
            vec![
                snapshot("source-1", Rational::one(), Rational::one()),
                snapshot("source-2", Rational::one(), Rational::one()),
            ],
        )
        .unwrap();
        assert_eq!(projection.content.total_influence, Rational::new(5, 2));
    }

    #[test]
    fn current_epoch_or_post_freeze_snapshot_refuses() {
        let handles = [handle("source-1")];
        let mut current = snapshot("source-1", Rational::one(), Rational::one());
        current.content.calculation_epoch = 2;
        current.content.key.calculation_epoch = 2;
        current.content_digest = digest_value(&current.content).unwrap();
        assert!(matches!(
            project(
                &parameter_set(Rational::one()),
                &handles,
                roster(&[("source-1", "control-1")]),
                policy(Rational::new(2, 1)),
                grouping(&handles),
                input(&handles),
                vec![current],
            ),
            Err(RoomModerationProjectionError::SnapshotRefused)
        ));
    }

    #[test]
    fn consumer_policy_cannot_change_passport_parameters_or_bounds() {
        let mut invalid = policy(Rational::new(2, 1)).content;
        invalid.newcomer_baseline = Rational::new(2, 1);
        assert!(RoomModerationPolicy::build(invalid).is_err());
        let mut invalid = policy(Rational::new(2, 1)).content;
        invalid.maximum_total_multiplier = Rational::new(3, 1);
        assert!(RoomModerationPolicy::build(invalid).is_err());
        let mut invalid = policy(Rational::new(2, 1)).content;
        invalid.ordering_threshold = Rational::new(2, 1);
        assert!(RoomModerationPolicy::build(invalid).is_err());
    }

    #[test]
    fn incomplete_or_duplicate_governed_grouping_refuses() {
        let handles = [handle("source-1"), handle("source-2")];
        let incomplete = grouping(&handles[..1]);
        assert!(matches!(
            project(
                &parameter_set(Rational::one()),
                &handles,
                roster(&[("source-1", "control-1"), ("source-2", "control-2")]),
                policy(Rational::new(2, 1)),
                incomplete,
                input(&handles),
                Vec::new(),
            ),
            Err(RoomModerationProjectionError::GroupingRefused)
        ));
        let mut duplicate = grouping(&handles);
        duplicate.content.entries[1].membership_handle = handles[0].clone();
        duplicate.content_digest = digest_value(&duplicate.content).unwrap();
        assert!(duplicate.validate_shape().is_err());
    }

    #[test]
    fn projection_replay_is_byte_identical_and_tampering_refuses() {
        let handles = [handle("source-1")];
        let roster = roster(&[("source-1", "control-1")]);
        let grouping = grouping(&handles);
        let projection = project(
            &parameter_set(Rational::one()),
            &handles,
            roster.clone(),
            policy(Rational::new(2, 1)),
            grouping.clone(),
            input(&handles),
            Vec::new(),
        )
        .unwrap();
        let replay = project_from_cut(
            &room(),
            digest64('8'),
            &roster,
            &parameter_set(Rational::one()),
            projection.content.policy.clone(),
            grouping,
            projection.content.replay_input.clone(),
        )
        .unwrap();
        assert_eq!(projection, replay);
        let mut tampered = projection;
        tampered.content.participant_influence[0].total_influence = Rational::new(99, 1);
        assert_ne!(
            tampered.content_digest,
            digest_value(&tampered.content).unwrap()
        );
    }

    fn power_of_ten(zeros: usize) -> String {
        format!("1{}", "0".repeat(zeros))
    }

    fn parse_rational(value: &str) -> Rational {
        value.parse().unwrap()
    }

    fn assert_projection_rationals_round_trip(projection: &RoomModerationProjection) {
        let encoded = serde_json::to_vec(projection).unwrap();
        let decoded: RoomModerationProjection = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded, *projection);
        fn walk(value: &serde_json::Value) {
            match value {
                serde_json::Value::String(text) => {
                    if let Ok(rational) = text.parse::<Rational>() {
                        assert!(
                            rational.is_encodable(),
                            "projection emitted unencodable rational {text}"
                        );
                    }
                }
                serde_json::Value::Array(values) => values.iter().for_each(walk),
                serde_json::Value::Object(map) => map.values().for_each(walk),
                _ => {}
            }
        }
        walk(&serde_json::from_slice(&encoded).unwrap());
    }

    #[test]
    fn remediation_math_06_room_unencodable_product_refuses() {
        let handles = [handle("source-1")];
        let lower = parse_rational(&format!("1/{}", power_of_ten(32)));
        let ceiling = parse_rational(&format!("1/{}", power_of_ten(33)));
        assert!(lower.is_encodable());
        assert!(ceiling.is_encodable());
        assert!(!(&lower * &ceiling).is_encodable());
        assert!(matches!(
            project(
                &parameter_set(ceiling.clone()),
                &handles,
                roster(&[("source-1", "control-1")]),
                policy(Rational::new(2, 1)),
                grouping(&handles),
                input(&handles),
                vec![snapshot("source-1", lower, ceiling)],
            ),
            Err(RoomModerationProjectionError::ArithmeticUnavailable)
        ));
    }

    #[test]
    fn remediation_math_06_room_adjacent_64_digit_product_round_trips() {
        let handles = [handle("source-1")];
        let lower = parse_rational(&format!("1/{}", power_of_ten(31)));
        let ceiling = parse_rational(&format!("1/{}", power_of_ten(32)));
        let expected_bonus = &lower * &ceiling;
        assert!(expected_bonus.is_encodable());
        let projection = project(
            &parameter_set(ceiling.clone()),
            &handles,
            roster(&[("source-1", "control-1")]),
            policy(Rational::new(2, 1)),
            grouping(&handles),
            input(&handles),
            vec![snapshot("source-1", lower, ceiling)],
        )
        .unwrap();
        assert_eq!(
            projection.content.participant_influence[0].reliability_bonus,
            expected_bonus
        );
        assert_projection_rationals_round_trip(&projection);
    }

    #[test]
    fn remediation_math_06_room_projection_rationals_round_trip() {
        let handles = [handle("source-1"), handle("source-2")];
        let mut grouping = grouping(&handles);
        grouping.content.entries[0].principal_group_id = "principal-1".into();
        grouping.content.entries[1].principal_group_id = "principal-2".into();
        grouping.content.entries[0].reciprocal_group_id = "reciprocal-1".into();
        grouping.content.entries[1].reciprocal_group_id = "reciprocal-2".into();
        grouping.content_digest = digest_value(&grouping.content).unwrap();
        let coprime = [
            Rational::new(2, 3),
            Rational::new(3, 5),
            Rational::new(5, 7),
            Rational::new(8, 13),
        ];
        for lower in coprime {
            let projection = project(
                &parameter_set(Rational::one()),
                &handles,
                roster(&[("source-1", "control-1"), ("source-2", "control-1")]),
                policy(Rational::new(5, 4)),
                grouping.clone(),
                input(&handles),
                vec![
                    snapshot("source-1", lower.clone(), Rational::one()),
                    snapshot("source-2", Rational::new(3, 4), Rational::one()),
                ],
            )
            .unwrap();
            assert_projection_rationals_round_trip(&projection);
        }
    }

    /// A08 (computation-F1): a snapshot whose embedded parameter set was re-admitted with a
    /// forged `reliability_bonus_ceiling` — still reporting the governed digest — is refused
    /// by the cheap admissibility gate before any durable replay.
    #[test]
    fn forged_snapshot_parameter_set_refuses() {
        let handles = [handle("source-1")];
        let governed = parameter_set(Rational::one());
        let mut forged = snapshot("source-1", Rational::new(3, 4), Rational::one());
        forged
            .content
            .parameter_set
            .content
            .reliability_bonus_ceiling = Rational::new(1_000, 1);
        forged.content_digest = digest_value(&forged.content).unwrap();
        // Forging only the embedded set while keeping the governed digest fails admission.
        assert!(matches!(
            project(
                &governed,
                &handles,
                roster(&[("source-1", "control-1")]),
                policy(Rational::new(2, 1)),
                grouping(&handles),
                input(&handles),
                vec![forged],
            ),
            Err(RoomModerationProjectionError::SnapshotRefused)
        ));
        // A fully self-consistent forged set (valid digest, re-admittable content, ceiling
        // outside the governed value) is still refused: it is not the governed set.
        let mut forged = snapshot("source-1", Rational::new(3, 4), Rational::one());
        forged
            .content
            .parameter_set
            .content
            .reliability_bonus_ceiling = Rational::new(1_000, 1);
        let forged_set =
            PassportDerivationParameterSet::build(forged.content.parameter_set.content.clone())
                .unwrap();
        forged.content.parameter_set = forged_set.clone();
        forged.content.parameter_set_digest = forged_set.content_digest.clone();
        forged.content_digest = digest_value(&forged.content).unwrap();
        assert!(matches!(
            project(
                &governed,
                &handles,
                roster(&[("source-1", "control-1")]),
                policy(Rational::new(2, 1)),
                grouping(&handles),
                input(&handles),
                vec![forged],
            ),
            Err(RoomModerationProjectionError::SnapshotRefused)
        ));
    }

    /// D07 (computation-F6): oversized, duplicated, and non-participant snapshot lists are
    /// refused by the pure admissibility gate — no ledger or roster is consulted.
    #[test]
    fn inadmissible_snapshot_lists_refuse_cheaply() {
        let handles = [handle("source-1"), handle("source-2")];
        let admitted = parameter_set(Rational::one());
        let first_snapshot = snapshot("source-1", Rational::one(), Rational::one());
        // Duplicate source_continuity.
        assert!(matches!(
            check_snapshot_admissibility(
                &room(),
                &admitted,
                &RoomModerationProjectionInput {
                    snapshots: vec![first_snapshot.clone(), first_snapshot],
                    ..input(&handles)
                },
            ),
            Err(RoomModerationProjectionError::SnapshotRefused)
        ));
        // More snapshots than participants.
        assert!(matches!(
            check_snapshot_admissibility(
                &room(),
                &admitted,
                &RoomModerationProjectionInput {
                    snapshots: vec![
                        snapshot("source-1", Rational::one(), Rational::one()),
                        snapshot("source-2", Rational::one(), Rational::one()),
                        snapshot("source-3", Rational::one(), Rational::one()),
                    ],
                    ..input(&handles)
                },
            ),
            Err(RoomModerationProjectionError::SnapshotRefused)
        ));
        // Snapshot for a non-participant.
        assert!(matches!(
            check_snapshot_admissibility(
                &room(),
                &admitted,
                &RoomModerationProjectionInput {
                    snapshots: vec![snapshot("source-9", Rational::one(), Rational::one())],
                    ..input(&handles)
                },
            ),
            Err(RoomModerationProjectionError::SnapshotRefused)
        ));
    }

    #[test]
    fn project_room_moderation_from_cut_preserves_projection_and_governor_auth() {
        use ed25519_dalek::{Signer, SigningKey};

        let handles = [handle("source-1"), handle("source-2")];
        let governor = SigningKey::from_bytes(&[7u8; 32]);
        let mut keys = EvidenceKeyRegistry::new();
        keys.establish_continuity_governor(
            TenantId::new("tenant-1").unwrap(),
            governor.verifying_key().to_bytes(),
        )
        .unwrap();
        let mut signed_grouping = grouping(&handles);
        let grouping_bytes = serde_json::to_vec(&signed_grouping.content).unwrap();
        let sig = governor.sign(&grouping_bytes).to_bytes();
        signed_grouping.signature_hex = hex::encode(sig);
        signed_grouping.signature_sha256 = digest_bytes(&sig);

        let cut = AuthenticatedDerivationCut {
            tenant_id: TenantId::new("tenant-1").unwrap(),
            tenant_evidence_revision: 0,
            records: Vec::new(),
            roster: Some(roster(&[
                ("source-1", "control-1"),
                ("source-2", "control-2"),
            ])),
            manifest_digest: digest64('8'),
        };
        let room_wire = room();
        let params = parameter_set(Rational::one());
        let actual = project_room_moderation_from_cut(
            &cut,
            &keys,
            &room_wire,
            &params,
            policy(Rational::new(2, 1)),
            signed_grouping.clone(),
            input(&handles),
        )
        .unwrap();
        let expected = project(
            &params,
            &handles,
            cut.roster.unwrap(),
            policy(Rational::new(2, 1)),
            signed_grouping,
            input(&handles),
            Vec::new(),
        )
        .unwrap();
        assert_eq!(actual, expected);
    }
}
