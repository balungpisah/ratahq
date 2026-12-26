use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{
    AffectedHistoryScope, ClaimSummaryBindings, ConsumerOperationResult,
    OperationHistoryDescriptor, OperationView, PreparedConsumerOperation, SUBMISSION_SCOPE,
    operation::{
        ConsumerOperationIntent, check_command, consumer_refusal, encode, fingerprint, store_view,
        store_view_with_summary,
    },
};
use crate::{
    client_auth::AuthorizedWorkload,
    error::ServiceError,
    service::{RataHqService, ReadCore},
};

/// Lifecycle events one claim may accumulate. Every event re-appends the whole claim row with its
/// event-id list, so an unbounded history would grow each row towards the store's row cap.
pub const MAX_LIFECYCLE_EVENTS_PER_CLAIM: usize = 64;

/// Reusable signal categories. A category constrains source/evidence semantics; the separately
/// persisted `signal_type` carries each platform's versioned local meaning.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionClaimType {
    Participation,
    Affirmation,
    Attestation,
    ExpertVoucher,
    VoucherVerification,
    SafetyReport,
    Role,
    ReviewedOutcome,
    Acknowledgment,
    TaskCompletion,
    Fulfilment,
    Observation,
    Reaction,
    SelfDeclaration,
    Credential,
    Interpretation,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContributionEvidenceKind {
    AppWitnessedActivity,
    HumanTestimony,
    HumanTestimonyReviewed,
    ReviewedOutcome,
    SelfDeclared,
    PlatformIssuedCredential,
    DerivedInterpretation,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContributionOrigin {
    App,
    Human,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TestimonyVantage {
    Direct,
    Hearsay,
    Opinion,
    Unstated,
    Witnessed,
    Inferred,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionPurpose {
    LivingRecord,
    StandingEvidence,
    Safety,
}

impl ContributionPurpose {
    /// Canonical snake_case spelling used in persisted summary bindings and error text.
    /// The enum's serde rename produces the same literals — this exists for call sites
    /// that need the string without serializing.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::LivingRecord => "living_record",
            Self::StandingEvidence => "standing_evidence",
            Self::Safety => "safety",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContributionSensitivity {
    MemberVisible,
    Confidential,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionPeriod {
    pub starts_at_unix_seconds: u64,
    pub ends_at_unix_seconds: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionDomain {
    pub id: String,
    pub version: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionIncentiveContext {
    pub mechanisms: Vec<String>,
    pub description: String,
}

/// Affected parties are never guessed. A platform that cannot derive them records that
/// unavailability explicitly instead of turning absence into an empty fact.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub enum AffectedParties {
    Available(Vec<String>),
    Unavailable { unavailable: String },
}

/// Public realization of the fifteen-field claim envelope as admitted and stored. Compound
/// conceptual fields are represented explicitly so absence can never be confused with an
/// omitted transport value. The three authority fields are stamped by the service at admission.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionClaimEnvelope {
    pub actor: String,
    pub subject: String,
    pub protected_origin_attribution: String,
    pub activity_context: String,
    pub witness_source: String,
    pub vantage: Option<TestimonyVantage>,
    pub authority: String,
    pub audience_purpose: ContributionPurpose,
    pub evidence_uris: Vec<String>,
    pub known_gaps: String,
    pub activity_at_unix_seconds: u64,
    pub observed_at_unix_seconds: u64,
    pub claimed_at_unix_seconds: u64,
    pub book_open_at_unix_seconds: u64,
    pub consent_grant_id: String,
    pub consent_recipient: String,
    pub consent_period: ContributionPeriod,
    pub contest_path: String,
    pub sensitivity: ContributionSensitivity,
    pub processing_basis: String,
    pub jurisdiction: String,
    pub affected_parties: AffectedParties,
    pub accountable_operator: String,
}

/// The caller-supplied envelope. It carries no origin attribution, witness source, or
/// accountable operator: those name the authenticated workload and only admission sets them.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UnstampedContributionClaimEnvelope {
    pub actor: String,
    pub subject: String,
    pub activity_context: String,
    pub vantage: Option<TestimonyVantage>,
    pub authority: String,
    pub audience_purpose: ContributionPurpose,
    pub evidence_uris: Vec<String>,
    pub known_gaps: String,
    pub activity_at_unix_seconds: u64,
    pub observed_at_unix_seconds: u64,
    pub claimed_at_unix_seconds: u64,
    pub book_open_at_unix_seconds: u64,
    pub consent_grant_id: String,
    pub consent_recipient: String,
    pub consent_period: ContributionPeriod,
    pub contest_path: String,
    pub sensitivity: ContributionSensitivity,
    pub processing_basis: String,
    pub jurisdiction: String,
    pub affected_parties: AffectedParties,
}

/// A submitted claim before admission. Evidence kind is derived from the category by the
/// service, so a submission cannot state it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UnstampedTypedClaim {
    pub claim_id: String,
    pub signal_type: String,
    pub category: ContributionClaimType,
    pub origin: ContributionOrigin,
    pub envelope: UnstampedContributionClaimEnvelope,
    pub domain: Option<ContributionDomain>,
    pub claim_text: Option<String>,
    pub basis: Option<String>,
    pub modifier: Option<String>,
    pub stake: Option<u32>,
    pub outcome: Option<String>,
    pub criteria: Option<String>,
    pub role_label: Option<String>,
    pub period: Option<ContributionPeriod>,
    pub assisted_by: Option<String>,
    pub supersedes: Option<String>,
    pub value: Option<serde_json::Value>,
    pub incentive_context: Option<ContributionIncentiveContext>,
}

/// An admitted contribution record: the submitted claim plus service-derived evidence kind and
/// workload provenance. Field order is part of durable fingerprints and stored bytes.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StampedContributionClaim {
    pub claim_id: String,
    pub signal_type: String,
    pub evidence_kind: ContributionEvidenceKind,
    pub category: ContributionClaimType,
    pub origin: ContributionOrigin,
    pub envelope: ContributionClaimEnvelope,
    pub domain: Option<ContributionDomain>,
    pub claim_text: Option<String>,
    pub basis: Option<String>,
    pub modifier: Option<String>,
    pub stake: Option<u32>,
    pub outcome: Option<String>,
    pub criteria: Option<String>,
    pub role_label: Option<String>,
    pub period: Option<ContributionPeriod>,
    pub assisted_by: Option<String>,
    pub supersedes: Option<String>,
    pub value: Option<serde_json::Value>,
    pub incentive_context: Option<ContributionIncentiveContext>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitTypedClaimCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub expected_participation_epoch: u64,
    pub claim: UnstampedTypedClaim,
}

/// The submission after admission stamping. Its serialization is the bounded and
/// fingerprinted shape; it is never deserialized.
#[derive(Debug, Serialize)]
pub(crate) struct AdmittedTypedClaimCommand {
    pub(crate) idempotency_key: String,
    pub(crate) created_at_unix_seconds: u64,
    pub(crate) expected_participation_epoch: u64,
    pub(crate) claim: StampedContributionClaim,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContributionClaimState {
    Active,
    Withdrawn,
    Corrected,
    Superseded,
    Disputed,
    Revoked,
    Expired,
    Final,
}

impl ContributionClaimState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Withdrawn => "withdrawn",
            Self::Corrected => "corrected",
            Self::Superseded => "superseded",
            Self::Disputed => "disputed",
            Self::Revoked => "revoked",
            Self::Expired => "expired",
            Self::Final => "final",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoredContributionClaim {
    pub(super) claim: StampedContributionClaim,
    pub(super) participation_epoch: u64,
    pub(super) state: ContributionClaimState,
    /// Orthogonal to substantive eligibility: `true` means a Finality event has been applied and
    /// the application changes the record no more, except that it may withdraw it while it is
    /// disputed. Its person may still dispute it. `state ==
    /// Final` is only ever written together with `finalized == true`; a record that says otherwise
    /// is not this format.
    pub(super) finalized: bool,
    /// This claim, or one that it replaces, was disputed, and nobody has settled that. It stays
    /// whatever the application does to the claim. Nothing ends a dispute yet.
    pub(super) disputed: bool,
    /// The claim that replaced this one, whatever happened to this one since. There is only one,
    /// so that a dispute about it cannot be passed by naming another.
    pub(super) replaced_by: Option<String>,
    pub(super) lifecycle_event_ids: Vec<String>,
}

impl StoredContributionClaim {
    fn projection_fields(&self) -> ratahq_store::ContributionProjectionFields {
        let envelope = &self.claim.envelope;
        ratahq_store::ContributionProjectionFields {
            grant_id: envelope.consent_grant_id.clone(),
            purpose: envelope.audience_purpose.as_str().to_owned(),
            recipient: envelope.consent_recipient.clone(),
            consent_start: envelope.consent_period.starts_at_unix_seconds,
            consent_end: envelope.consent_period.ends_at_unix_seconds,
            activity_at: envelope.activity_at_unix_seconds,
            confidential: envelope.sensitivity == ContributionSensitivity::Confidential,
            signal_type: self.claim.signal_type.clone(),
            state: match self.state {
                ContributionClaimState::Active | ContributionClaimState::Final => {
                    ratahq_store::ContributionProjectionState::Active
                }
                ContributionClaimState::Disputed => {
                    ratahq_store::ContributionProjectionState::Disputed
                }
                ContributionClaimState::Withdrawn
                | ContributionClaimState::Corrected
                | ContributionClaimState::Superseded
                | ContributionClaimState::Revoked
                | ContributionClaimState::Expired => {
                    ratahq_store::ContributionProjectionState::Ineligible
                }
            },
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypedClaimResult {
    pub operation_id: String,
    pub claim_id: String,
    pub participation_epoch: u64,
    pub state: ContributionClaimState,
}

impl ConsumerOperationResult for TypedClaimResult {
    const OPERATION_KIND: &'static str = "typed-claim";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::ClaimSubmitted,
            target_id: Some(self.claim_id.clone()),
            target_secondary_id: None,
            state: self.state.as_str(),
            epoch: Some(self.participation_epoch),
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ContributionLifecycleKind {
    Withdrawal,
    Correction,
    Supersession,
    Dispute,
    Revocation,
    Expiry,
    Finality,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionLifecycleEvent {
    pub event_id: String,
    pub target_claim_id: String,
    pub kind: ContributionLifecycleKind,
    pub actor: String,
    pub reason: String,
    pub occurred_at_unix_seconds: u64,
    pub replacement_claim_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredContributionLifecycleEvent {
    event: ContributionLifecycleEvent,
    participation_epoch: u64,
    resulting_state: ContributionClaimState,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitLifecycleEventCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub expected_participation_epoch: u64,
    pub event: ContributionLifecycleEvent,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LifecycleEventResult {
    pub operation_id: String,
    pub event_id: String,
    pub claim_id: String,
    pub participation_epoch: u64,
    pub state: ContributionClaimState,
}

impl ConsumerOperationResult for LifecycleEventResult {
    const OPERATION_KIND: &'static str = "lifecycle-event";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.event_id.clone()),
            target_secondary_id: Some(self.claim_id.clone()),
            state: self.state.as_str(),
            epoch: Some(self.participation_epoch),
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

pub(crate) struct TypedClaimRows {
    pub claim_key: String,
    pub subject_key: String,
    pub claim: Option<ratahq_store::StoredContributionRecord>,
    pub first_subject_claim: Option<ratahq_store::StoredContributionRecord>,
}

pub(crate) struct LifecycleEventRows {
    pub claim_key: String,
    pub event_key: String,
    pub claim: Option<ratahq_store::StoredContributionRecord>,
    pub event: Option<ratahq_store::StoredContributionRecord>,
    pub replacement_claim: Option<ratahq_store::StoredContributionRecord>,
    /// The claim's person sent it from their own page, and not the application.
    pub by_person: bool,
}

impl RataHqService {
    pub(crate) fn submit_typed_claim(
        &mut self,
        prepared: PreparedConsumerOperation<AdmittedTypedClaimCommand>,
        rows: TypedClaimRows,
        now: u64,
    ) -> Result<OperationView<TypedClaimResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let operation_id = &intent.operation_id;
        // Re-admit at commit so a membership suspended after preparation never lands a claim.
        self.core
            .admit_membership_subject(&intent.workload, &command.claim.envelope.subject)?;
        let subject_epoch = rows
            .first_subject_claim
            .as_ref()
            .map(decode_contribution_claim)
            .transpose()?
            .map(|claim| claim.participation_epoch);
        if command.expected_participation_epoch == 0
            || subject_epoch.is_some_and(|epoch| epoch != command.expected_participation_epoch)
        {
            return consumer_refusal(
                "participation-epoch-mismatch",
                "the expected participation epoch is not current",
            );
        }
        if rows.claim.is_some() {
            return consumer_refusal(
                "claim-conflict",
                "claim identifier already names a different admitted claim",
            );
        }
        let stored = StoredContributionClaim {
            claim: command.claim.clone(),
            participation_epoch: command.expected_participation_epoch,
            state: ContributionClaimState::Active,
            finalized: false,
            disputed: false,
            replaced_by: None,
            lifecycle_event_ids: Vec::new(),
        };
        self.client_authority_mut().stage_contribution_record(
            ratahq_store::ContributionRecordKind::Claim,
            rows.claim_key,
            rows.subject_key,
            encode(&stored)?,
            Some(stored.projection_fields()),
        )?;
        let result = TypedClaimResult {
            operation_id: operation_id.clone(),
            claim_id: command.claim.claim_id.clone(),
            participation_epoch: command.expected_participation_epoch,
            state: ContributionClaimState::Active,
        };
        let purpose = command.claim.envelope.audience_purpose.as_str();
        store_view_with_summary(
            self,
            intent,
            now,
            now,
            result,
            Some(ClaimSummaryBindings {
                signal_type: command.claim.signal_type,
                subject: command.claim.envelope.subject,
                owner_presentation_grant_id: command.claim.envelope.consent_grant_id,
                purpose: purpose.to_owned(),
                recipient: command.claim.envelope.consent_recipient,
            }),
        )
    }

    pub(crate) fn submit_contribution_lifecycle_event(
        &mut self,
        prepared: PreparedConsumerOperation<SubmitLifecycleEventCommand>,
        rows: LifecycleEventRows,
        now: u64,
    ) -> Result<OperationView<LifecycleEventResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        let operation_id = &intent.operation_id;
        let stored_row = rows
            .claim
            .as_ref()
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "claim-not-found",
                detail: "target claim is not admitted for this workload".to_owned(),
            })?;
        let mut stored = decode_contribution_claim(stored_row)?;
        if stored.participation_epoch != command.expected_participation_epoch {
            return consumer_refusal(
                "participation-epoch-mismatch",
                "the expected participation epoch is not current",
            );
        }

        if rows.event.is_some() {
            return consumer_refusal(
                "lifecycle-event-conflict",
                "event identifier already names a different lifecycle event",
            );
        }
        let mut replacement = rows
            .replacement_claim
            .as_ref()
            .map(decode_contribution_claim)
            .transpose()?;
        let next_state = lifecycle_next_state(
            &mut stored,
            &command.event,
            replacement.as_ref(),
            rows.by_person,
        )?;
        // What replaces a claim that was ever disputed is held with it. A later replacement finds
        // the mark there, so a chain is held too.
        let held = replacement.as_mut().filter(|_| stored.disputed);
        if let (Some(held), Some(row)) = (held, rows.replacement_claim) {
            held.state = ContributionClaimState::Disputed;
            held.disputed = true;
            held.lifecycle_event_ids
                .push(command.event.event_id.clone());
            self.client_authority_mut().stage_contribution_record(
                ratahq_store::ContributionRecordKind::Claim,
                row.record_key,
                row.scope_key,
                encode(held)?,
                Some(held.projection_fields()),
            )?;
        }
        stored
            .lifecycle_event_ids
            .push(command.event.event_id.clone());
        let event = StoredContributionLifecycleEvent {
            event: command.event.clone(),
            participation_epoch: command.expected_participation_epoch,
            resulting_state: next_state,
        };
        self.client_authority_mut().stage_contribution_record(
            ratahq_store::ContributionRecordKind::Event,
            rows.event_key,
            rows.claim_key.clone(),
            encode(&event)?,
            None,
        )?;
        self.client_authority_mut().stage_contribution_record(
            ratahq_store::ContributionRecordKind::Claim,
            rows.claim_key,
            contribution_key(workload, &stored.claim.envelope.subject),
            encode(&stored)?,
            Some(stored.projection_fields()),
        )?;
        let result = LifecycleEventResult {
            operation_id: operation_id.clone(),
            event_id: command.event.event_id,
            claim_id: command.event.target_claim_id,
            participation_epoch: command.expected_participation_epoch,
            state: next_state,
        };
        store_view(self, intent, now, now, result)
    }
}

impl ReadCore {
    pub(crate) fn prepare_typed_claim(
        &self,
        presented_token: &str,
        command: SubmitTypedClaimCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<AdmittedTypedClaimCommand>, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let SubmitTypedClaimCommand {
            idempotency_key,
            created_at_unix_seconds,
            expected_participation_epoch,
            claim,
        } = command;
        let command = super::AdmittedTypedClaimCommand {
            idempotency_key,
            created_at_unix_seconds,
            expected_participation_epoch,
            claim: stamp_typed_claim(claim, &workload),
        };
        // The bound applies to the admitted shape, service stamps included.
        check_command(&command.idempotency_key, &command)?;
        // The envelope subject must name an admitted membership in this workload's
        // application: unknown or stale identities never reach the ledger.
        self.admit_membership_subject(&workload, &command.claim.envelope.subject)?;
        validate_typed_claim(&command.claim)?;
        // Receipt time is transport metadata; provenance and semantic claim content are bound.
        let fingerprint = fingerprint(&(command.expected_participation_epoch, &command.claim))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            TypedClaimResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn prepare_contribution_lifecycle_event(
        &self,
        presented_token: &str,
        command: SubmitLifecycleEventCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<SubmitLifecycleEventCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        validate_lifecycle_event(&command.event)?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let intent = ConsumerOperationIntent::new(
            workload,
            LifecycleEventResult::OPERATION_KIND,
            &command.idempotency_key,
            lifecycle_fingerprint(&command)?,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }
}

fn contribution_prefix(workload: &AuthorizedWorkload) -> String {
    super::contribution_prefix_from(&workload.tenant_id, &workload.application_id)
}

/// The single derivation of evidence kind from claim category, used for admission and for
/// revalidating stored records.
fn evidence_kind_for(category: ContributionClaimType) -> ContributionEvidenceKind {
    match category {
        ContributionClaimType::Participation
        | ContributionClaimType::Role
        | ContributionClaimType::Acknowledgment
        | ContributionClaimType::TaskCompletion
        | ContributionClaimType::Fulfilment
        | ContributionClaimType::Observation => ContributionEvidenceKind::AppWitnessedActivity,
        ContributionClaimType::Affirmation
        | ContributionClaimType::Attestation
        | ContributionClaimType::ExpertVoucher
        | ContributionClaimType::Reaction => ContributionEvidenceKind::HumanTestimony,
        ContributionClaimType::SafetyReport => ContributionEvidenceKind::HumanTestimonyReviewed,
        ContributionClaimType::VoucherVerification | ContributionClaimType::ReviewedOutcome => {
            ContributionEvidenceKind::ReviewedOutcome
        }
        ContributionClaimType::SelfDeclaration => ContributionEvidenceKind::SelfDeclared,
        ContributionClaimType::Credential => ContributionEvidenceKind::PlatformIssuedCredential,
        ContributionClaimType::Interpretation => ContributionEvidenceKind::DerivedInterpretation,
    }
}

/// Admits a submitted claim: derives its evidence kind and stamps the authenticated workload
/// as origin attribution, witness source, and accountable operator.
fn stamp_typed_claim(
    claim: UnstampedTypedClaim,
    workload: &AuthorizedWorkload,
) -> StampedContributionClaim {
    let UnstampedTypedClaim {
        claim_id,
        signal_type,
        category,
        origin,
        envelope,
        domain,
        claim_text,
        basis,
        modifier,
        stake,
        outcome,
        criteria,
        role_label,
        period,
        assisted_by,
        supersedes,
        value,
        incentive_context,
    } = claim;
    let UnstampedContributionClaimEnvelope {
        actor,
        subject,
        activity_context,
        vantage,
        authority,
        audience_purpose,
        evidence_uris,
        known_gaps,
        activity_at_unix_seconds,
        observed_at_unix_seconds,
        claimed_at_unix_seconds,
        book_open_at_unix_seconds,
        consent_grant_id,
        consent_recipient,
        consent_period,
        contest_path,
        sensitivity,
        processing_basis,
        jurisdiction,
        affected_parties,
    } = envelope;
    let platform_authority = format!(
        "tenant:{}/application:{}",
        workload.tenant_id, workload.application_id
    );
    StampedContributionClaim {
        claim_id,
        signal_type,
        evidence_kind: evidence_kind_for(category),
        category,
        origin,
        envelope: ContributionClaimEnvelope {
            actor,
            subject,
            protected_origin_attribution: platform_authority.clone(),
            activity_context,
            witness_source: workload.application_id.clone(),
            vantage,
            authority,
            audience_purpose,
            evidence_uris,
            known_gaps,
            activity_at_unix_seconds,
            observed_at_unix_seconds,
            claimed_at_unix_seconds,
            book_open_at_unix_seconds,
            consent_grant_id,
            consent_recipient,
            consent_period,
            contest_path,
            sensitivity,
            processing_basis,
            jurisdiction,
            affected_parties,
            accountable_operator: platform_authority,
        },
        domain,
        claim_text,
        basis,
        modifier,
        stake,
        outcome,
        criteria,
        role_label,
        period,
        assisted_by,
        supersedes,
        value,
        incentive_context,
    }
}

pub(crate) fn contribution_key(workload: &AuthorizedWorkload, identifier: &str) -> String {
    format!("{}{identifier}", contribution_prefix(workload))
}

/// The complete scope coordinate of one membership's contribution records.
pub(crate) fn contribution_scope_key(
    tenant_id: &str,
    application_id: &str,
    subject: &str,
) -> String {
    format!("{tenant_id}\u{1f}{application_id}\u{1f}{subject}")
}

/// The `{tenant}\u{1f}{application}\u{1f}` prefix every contribution record key in that
/// application scope starts with.
pub(crate) fn contribution_prefix_from(tenant_id: &str, application_id: &str) -> String {
    format!("{tenant_id}\u{1f}{application_id}\u{1f}")
}

/// Split one contribution record key back into its tenant, application, and identifier
/// segments; `None` when the key does not carry exactly two separators.
pub(crate) fn parse_contribution_key(key: &str) -> Option<(&str, &str, &str)> {
    let (prefix, identifier) = key.rsplit_once('\u{1f}')?;
    let (tenant_id, application_id) = prefix.split_once('\u{1f}')?;
    (!identifier.is_empty() && !application_id.is_empty()).then_some((
        tenant_id,
        application_id,
        identifier,
    ))
}

pub(super) fn decode_contribution_claim(
    row: &ratahq_store::StoredContributionRecord,
) -> Result<StoredContributionClaim, ServiceError> {
    let invalid = || ServiceError::DurableStateUnreadable {
        detail: "a stored contribution claim has invalid content or coordinates".to_owned(),
    };
    let stored: StoredContributionClaim =
        serde_json::from_slice(&row.record_bytes).map_err(|_| invalid())?;
    let (tenant_id, application_id, identifier) =
        parse_contribution_key(&row.record_key).ok_or_else(invalid)?;
    let platform_authority = format!("tenant:{tenant_id}/application:{application_id}");
    if row.kind != ratahq_store::ContributionRecordKind::Claim
        || identifier != stored.claim.claim_id
        || row.scope_key
            != contribution_scope_key(tenant_id, application_id, &stored.claim.envelope.subject)
        || stored.participation_epoch == 0
        || (stored.state == ContributionClaimState::Final && !stored.finalized)
        || !marks_fit(&stored)
        || validate_typed_claim(&stored.claim).is_err()
        || stored.claim.envelope.protected_origin_attribution != platform_authority
        || stored.claim.envelope.accountable_operator != platform_authority
        || stored.claim.envelope.witness_source != application_id
        || stored
            .lifecycle_event_ids
            .iter()
            .collect::<BTreeSet<_>>()
            .len()
            != stored.lifecycle_event_ids.len()
    {
        return Err(invalid());
    }
    if row.projection.as_ref() != Some(&stored.projection_fields()) {
        return Err(invalid());
    }
    Ok(stored)
}

pub(super) fn validate_text(
    _field: &'static str,
    value: &str,
    max: usize,
) -> Result<(), ServiceError> {
    if value.is_empty() || value.len() > max || value.chars().any(char::is_control) {
        return consumer_refusal(
            "typed-claim-invalid",
            "a required claim field must be non-empty, bounded UTF-8 without control characters",
        );
    }
    Ok(())
}

fn validate_typed_claim(claim: &StampedContributionClaim) -> Result<(), ServiceError> {
    validate_text("claim_id", &claim.claim_id, 128)?;
    validate_signal_type(&claim.signal_type)?;
    for (field, value, max) in [
        ("actor", claim.envelope.actor.as_str(), 512),
        ("subject", claim.envelope.subject.as_str(), 512),
        (
            "protected_origin_attribution",
            claim.envelope.protected_origin_attribution.as_str(),
            512,
        ),
        (
            "activity_context",
            claim.envelope.activity_context.as_str(),
            2048,
        ),
        (
            "witness_source",
            claim.envelope.witness_source.as_str(),
            512,
        ),
        ("authority", claim.envelope.authority.as_str(), 2048),
        ("known_gaps", claim.envelope.known_gaps.as_str(), 4096),
        (
            "consent_grant_id",
            claim.envelope.consent_grant_id.as_str(),
            512,
        ),
        (
            "consent_recipient",
            claim.envelope.consent_recipient.as_str(),
            512,
        ),
        ("contest_path", claim.envelope.contest_path.as_str(), 2048),
        (
            "processing_basis",
            claim.envelope.processing_basis.as_str(),
            512,
        ),
        ("jurisdiction", claim.envelope.jurisdiction.as_str(), 128),
        (
            "accountable_operator",
            claim.envelope.accountable_operator.as_str(),
            2048,
        ),
    ] {
        validate_text(field, value, max)?;
    }
    if claim.envelope.evidence_uris.is_empty()
        || claim.envelope.evidence_uris.len() > 256
        || claim.envelope.evidence_uris.iter().any(|value| {
            value.is_empty() || value.len() > 2048 || value.chars().any(char::is_control)
        })
        || claim.envelope.activity_at_unix_seconds > claim.envelope.observed_at_unix_seconds
        || claim.envelope.observed_at_unix_seconds > claim.envelope.claimed_at_unix_seconds
        || claim.envelope.book_open_at_unix_seconds > claim.envelope.claimed_at_unix_seconds
        || claim.envelope.consent_period.starts_at_unix_seconds
            > claim.envelope.consent_period.ends_at_unix_seconds
        || claim.envelope.activity_at_unix_seconds
            < claim.envelope.consent_period.starts_at_unix_seconds
        || claim.envelope.activity_at_unix_seconds
            > claim.envelope.consent_period.ends_at_unix_seconds
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "claim envelope collections or timestamps are invalid",
        );
    }
    match &claim.envelope.affected_parties {
        AffectedParties::Available(parties)
            if parties.len() <= 256
                && parties.iter().all(|value| {
                    !value.is_empty() && value.len() <= 2048 && !value.chars().any(char::is_control)
                }) => {}
        AffectedParties::Unavailable { unavailable }
            if unavailable == "not derived at echo time" => {}
        _ => {
            return consumer_refusal(
                "typed-claim-invalid",
                "affected parties must be values or explicitly unavailable at echo time",
            );
        }
    }

    let vantage_valid = if claim.category == ContributionClaimType::Interpretation {
        claim.envelope.vantage == Some(TestimonyVantage::Inferred)
    } else {
        matches!(
            (claim.origin, claim.envelope.vantage),
            (ContributionOrigin::App, Some(TestimonyVantage::Witnessed))
                | (
                    ContributionOrigin::Human,
                    Some(
                        TestimonyVantage::Direct
                            | TestimonyVantage::Hearsay
                            | TestimonyVantage::Opinion
                            | TestimonyVantage::Unstated,
                    ),
                )
        )
    };
    if !vantage_valid {
        return consumer_refusal(
            "typed-claim-invalid",
            "source authority, category, and vantage do not describe the same kind of signal",
        );
    }
    let relation_valid = match claim.category {
        ContributionClaimType::Participation
        | ContributionClaimType::Role
        | ContributionClaimType::Acknowledgment
        | ContributionClaimType::TaskCompletion
        | ContributionClaimType::Fulfilment
        | ContributionClaimType::Observation
        | ContributionClaimType::VoucherVerification
        | ContributionClaimType::Credential => claim.origin == ContributionOrigin::App,
        ContributionClaimType::Affirmation
        | ContributionClaimType::Attestation
        | ContributionClaimType::ExpertVoucher
        | ContributionClaimType::Reaction
        | ContributionClaimType::SafetyReport => claim.origin == ContributionOrigin::Human,
        ContributionClaimType::SelfDeclaration => {
            claim.origin == ContributionOrigin::Human
                && claim.envelope.actor == claim.envelope.subject
        }
        ContributionClaimType::ReviewedOutcome | ContributionClaimType::Interpretation => true,
    };
    let mapping_valid = claim.evidence_kind == evidence_kind_for(claim.category) && relation_valid;
    if !mapping_valid {
        return consumer_refusal(
            "typed-claim-invalid",
            "category, evidence kind, source authority, and subject relation do not match",
        );
    }
    if (claim.category == ContributionClaimType::SafetyReport)
        != (claim.envelope.audience_purpose == ContributionPurpose::Safety
            && claim.envelope.sensitivity == ContributionSensitivity::Confidential)
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "only a reviewed safety report uses the confidential safety channel",
        );
    }
    if let Some(period) = &claim.period
        && period.starts_at_unix_seconds > period.ends_at_unix_seconds
    {
        return consumer_refusal("typed-claim-invalid", "claim period is reversed");
    }
    if let Some(domain) = &claim.domain {
        validate_text("domain.id", &domain.id, 256)?;
        validate_text("domain.version", &domain.version, 128)?;
    }
    if matches!(
        claim.category,
        ContributionClaimType::Attestation | ContributionClaimType::ExpertVoucher
    ) && claim.domain.is_none()
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "attestation and expert voucher claims require a versioned domain",
        );
    }
    if claim.category == ContributionClaimType::ExpertVoucher
        && claim.basis.as_deref().is_none_or(str::is_empty)
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "expert voucher claims require a stated basis",
        );
    }
    if claim.category == ContributionClaimType::Role
        && (claim.role_label.as_deref().is_none_or(str::is_empty) || claim.period.is_none())
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "role claims require a stated role and period",
        );
    }
    if claim.category == ContributionClaimType::ReviewedOutcome
        && (claim.claim_text.as_deref().is_none_or(str::is_empty)
            || claim.outcome.as_deref().is_none_or(str::is_empty)
            || claim.criteria.as_deref().is_none_or(str::is_empty))
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "reviewed outcomes require a stated claim, outcome, and criteria",
        );
    }
    if claim.category == ContributionClaimType::VoucherVerification
        && (claim.outcome.as_deref().is_none_or(str::is_empty)
            || claim.basis.as_deref().is_none_or(str::is_empty))
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "voucher verification requires outcome and basis",
        );
    }
    if claim.category == ContributionClaimType::Credential
        && claim.claim_text.as_deref().is_none_or(str::is_empty)
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "credential signals require stated credential meaning and evidence links",
        );
    }
    if claim.category == ContributionClaimType::Interpretation
        && (claim.basis.as_deref().is_none_or(str::is_empty)
            || claim.criteria.as_deref().is_none_or(str::is_empty))
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "interpretations require stated method or basis, criteria, and evidence links",
        );
    }
    for (field, value, max) in [
        ("claim", claim.claim_text.as_deref(), 8192),
        ("basis", claim.basis.as_deref(), 8192),
        ("modifier", claim.modifier.as_deref(), 512),
        ("outcome", claim.outcome.as_deref(), 2048),
        ("criteria", claim.criteria.as_deref(), 8192),
        ("role", claim.role_label.as_deref(), 512),
        ("assistance", claim.assisted_by.as_deref(), 2048),
        ("supersedes", claim.supersedes.as_deref(), 2048),
    ] {
        if let Some(value) = value {
            validate_text(field, value, max)?;
        }
    }
    if let Some(value) = &claim.value {
        validate_signal_value(value)?;
    }
    if let Some(context) = &claim.incentive_context
        && (context.mechanisms.len() > 16
            || context.mechanisms.iter().any(|mechanism| {
                mechanism.is_empty()
                    || mechanism.len() > 64
                    || mechanism.chars().any(char::is_control)
            })
            || context.description.len() > 2048)
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "incentive context exceeds its bounded descriptive provenance",
        );
    }
    Ok(())
}

fn validate_signal_type(signal_type: &str) -> Result<(), ServiceError> {
    validate_text("signal_type", signal_type, 256)?;
    let valid = signal_type
        .split_once(':')
        .is_some_and(|(namespace, local_name)| !namespace.is_empty() && !local_name.is_empty());
    if !valid {
        return consumer_refusal(
            "typed-claim-invalid",
            "signal_type must contain a non-empty namespace and local name separated by ':'",
        );
    }
    Ok(())
}

fn validate_signal_value(value: &serde_json::Value) -> Result<(), ServiceError> {
    if !signal_value_shape_is_valid(value, 0) {
        return consumer_refusal(
            "typed-claim-invalid",
            "signal value exceeds nesting depth or contains a control-character object key",
        );
    }
    let mut counter = BoundedJsonSize::default();
    if serde_json::to_writer(&mut counter, value).is_err() {
        return consumer_refusal(
            "typed-claim-invalid",
            "signal value exceeds 16384 serialized bytes",
        );
    }
    Ok(())
}

fn signal_value_shape_is_valid(value: &serde_json::Value, container_depth: u8) -> bool {
    match value {
        serde_json::Value::Array(values) => {
            let next_depth = container_depth.saturating_add(1);
            next_depth <= 16
                && values
                    .iter()
                    .all(|value| signal_value_shape_is_valid(value, next_depth))
        }
        serde_json::Value::Object(values) => {
            let next_depth = container_depth.saturating_add(1);
            next_depth <= 16
                && values.iter().all(|(key, value)| {
                    !key.chars().any(char::is_control)
                        && signal_value_shape_is_valid(value, next_depth)
                })
        }
        _ => true,
    }
}

#[derive(Default)]
struct BoundedJsonSize {
    bytes: usize,
}

impl std::io::Write for BoundedJsonSize {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.bytes = self
            .bytes
            .checked_add(bytes.len())
            .filter(|size| *size <= 16 * 1024)
            .ok_or_else(|| std::io::Error::other("bounded JSON size exceeded"))?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn validate_lifecycle_event(event: &ContributionLifecycleEvent) -> Result<(), ServiceError> {
    // Identifiers become store keys, so they share the admitted claim_id bound rather than the
    // free-text bound; a longer value would otherwise surface as a store refusal (503).
    for (field, value) in [
        ("event_id", event.event_id.as_str()),
        ("target_claim_id", event.target_claim_id.as_str()),
    ] {
        validate_text(field, value, 128)?;
    }
    if let Some(replacement_claim_id) = &event.replacement_claim_id {
        validate_text("replacement_claim_id", replacement_claim_id, 128)?;
    }
    for (field, value) in [
        ("actor", event.actor.as_str()),
        ("reason", event.reason.as_str()),
    ] {
        validate_text(field, value, 2048)?;
    }
    if (event.kind == ContributionLifecycleKind::Supersession)
        != event.replacement_claim_id.is_some()
    {
        return consumer_refusal(
            "lifecycle-transition-invalid",
            "only Supersession requires replacement_claim_id",
        );
    }
    Ok(())
}

/// A disputed claim always has the mark, and one that counts never does. A replaced claim names what
/// replaced it.
fn marks_fit(stored: &StoredContributionClaim) -> bool {
    match stored.state {
        ContributionClaimState::Disputed => stored.disputed,
        ContributionClaimState::Active | ContributionClaimState::Final => !stored.disputed,
        ContributionClaimState::Superseded => stored.replaced_by.is_some(),
        _ => true,
    }
}

fn lifecycle_next_state(
    stored: &mut StoredContributionClaim,
    event: &ContributionLifecycleEvent,
    replacement: Option<&StoredContributionClaim>,
    by_person: bool,
) -> Result<ContributionClaimState, ServiceError> {
    // Taking a claim back while it is disputed is in the person's favour, so "final" does not stop
    // that. Only a person can have disputed a final claim.
    let taken_back = event.kind == ContributionLifecycleKind::Withdrawal
        && stored.state == ContributionClaimState::Disputed;
    if stored.finalized && !by_person && !taken_back {
        return consumer_refusal(
            "lifecycle-transition-invalid",
            "the application made this claim final and no longer changes it",
        );
    }
    // The application fills this history, so its bound must never stop the person, nor whoever will
    // decide about a dispute.
    if !by_person && stored.lifecycle_event_ids.len() >= MAX_LIFECYCLE_EVENTS_PER_CLAIM {
        return consumer_refusal(
            "input-bound-exceeded",
            "the claim has reached its bounded lifecycle event history",
        );
    }
    match event.kind {
        ContributionLifecycleKind::Withdrawal => {
            stored.state = ContributionClaimState::Withdrawn;
        }
        ContributionLifecycleKind::Correction => {
            stored.state = ContributionClaimState::Corrected;
        }
        ContributionLifecycleKind::Supersession => {
            let replacement_id = event.replacement_claim_id.as_deref().unwrap_or_default();
            // The replacement must itself be currently eligible (Active, or finalized while
            // Active) for the same subject. An ineligible replacement would silently drop credit;
            // a replacement already superseded (for example by this target) would form a cycle.
            let eligible_replacement = replacement.is_some_and(|replacement| {
                matches!(
                    replacement.state,
                    ContributionClaimState::Active | ContributionClaimState::Final
                ) && replacement.claim.envelope.subject == stored.claim.envelope.subject
            });
            if replacement_id == event.target_claim_id || !eligible_replacement {
                return consumer_refusal(
                    "lifecycle-transition-invalid",
                    "Supersession requires a distinct eligible replacement claim for the same subject",
                );
            }
            if stored.replaced_by.is_some() {
                return consumer_refusal(
                    "lifecycle-transition-invalid",
                    "this claim was replaced before; replace the claim that replaced it",
                );
            }
            // It would be held as disputed, and the application no longer changes a final claim.
            if stored.disputed && replacement.is_some_and(|replacement| replacement.finalized) {
                return consumer_refusal(
                    "lifecycle-transition-invalid",
                    "a final claim cannot replace one that was disputed",
                );
            }
            stored.replaced_by = Some(replacement_id.to_owned());
            stored.state = ContributionClaimState::Superseded;
        }
        ContributionLifecycleKind::Dispute => {
            // Only an eligible claim can be contested. Disputed payloads are disclosed, so a
            // Dispute must never move a withdrawn, corrected, superseded, revoked, or expired
            // claim back into view; a repeat Dispute adds nothing but history.
            if !matches!(
                stored.state,
                ContributionClaimState::Active | ContributionClaimState::Final
            ) {
                return consumer_refusal(
                    "lifecycle-transition-invalid",
                    "Dispute applies only to an active or final claim",
                );
            }
            stored.state = ContributionClaimState::Disputed;
            stored.disputed = true;
        }
        ContributionLifecycleKind::Revocation => {
            stored.state = ContributionClaimState::Revoked;
        }
        ContributionLifecycleKind::Expiry => {
            stored.state = ContributionClaimState::Expired;
        }
        ContributionLifecycleKind::Finality => {
            if stored.disputed {
                return consumer_refusal(
                    "lifecycle-transition-invalid",
                    "a claim whose dispute is not settled cannot be made final",
                );
            }
            stored.finalized = true;
            if stored.state == ContributionClaimState::Active {
                stored.state = ContributionClaimState::Final;
            }
        }
    }
    Ok(stored.state)
}

fn lifecycle_fingerprint(command: &SubmitLifecycleEventCommand) -> Result<String, ServiceError> {
    fingerprint(&(command.expected_participation_epoch, &command.event))
}

#[cfg(test)]
mod lifecycle_wire_tests {
    use super::*;
    use crate::consumer::{
        RegistrationDecision, RegistrationDecisionCommand, RegistrationFilingCommand,
        operation::operation_key,
        registration::{
            registration_decision_fingerprint_with_created_at,
            registration_filing_fingerprint_with_created_at,
        },
    };

    fn filing_command(created_at_unix_seconds: u64) -> RegistrationFilingCommand {
        RegistrationFilingCommand {
            idempotency_key: "registration-replay-key-1234567890".to_owned(),
            created_at_unix_seconds,
            application_id: "application-replay".to_owned(),
            key_id: "key-replay".to_owned(),
            verifying_key: [7; 32],
            contact: "applicant@example.test".to_owned(),
            subjects: vec!["subject-replay".to_owned()],
        }
    }

    fn decision_command(created_at_unix_seconds: u64) -> RegistrationDecisionCommand {
        RegistrationDecisionCommand {
            idempotency_key: "decision-replay-key-1234567890".to_owned(),
            created_at_unix_seconds,
            request_id: "request-replay".to_owned(),
            decision: RegistrationDecision::Approve,
            reason: None,
        }
    }

    fn command(created_at_unix_seconds: u64) -> SubmitLifecycleEventCommand {
        SubmitLifecycleEventCommand {
            idempotency_key: "abcdefghijklmnopqrstuvwxyz123456".to_owned(),
            created_at_unix_seconds,
            expected_participation_epoch: 1,
            event: ContributionLifecycleEvent {
                event_id: "event-static-fixture".to_owned(),
                target_claim_id: "claim-static-fixture".to_owned(),
                kind: ContributionLifecycleKind::Dispute,
                actor: "example://member/ayu".to_owned(),
                reason: "subject filed case".to_owned(),
                occurred_at_unix_seconds: 4,
                replacement_claim_id: None,
            },
        }
    }

    #[test]
    fn lifecycle_fingerprint_excludes_service_receipt_time() -> Result<(), ServiceError> {
        let first = command(10);
        let eight_days_later = command(10 + 8 * 24 * 60 * 60);
        assert_eq!(
            lifecycle_fingerprint(&first)?,
            lifecycle_fingerprint(&eight_days_later)?,
            "service receipt time must not age a byte-identical semantic event body"
        );

        let mut different_epoch = eight_days_later.clone();
        different_epoch.expected_participation_epoch = 2;
        assert_ne!(
            lifecycle_fingerprint(&first)?,
            lifecycle_fingerprint(&different_epoch)?
        );
        let mut different_event = eight_days_later;
        different_event.event.reason = "different semantic event".to_owned();
        assert_ne!(
            lifecycle_fingerprint(&first)?,
            lifecycle_fingerprint(&different_event)?
        );
        Ok(())
    }

    fn stored_claim(
        state: &str,
        events: &[String],
    ) -> Result<StoredContributionClaim, ServiceError> {
        let period = serde_json::json!({"starts_at_unix_seconds": 1, "ends_at_unix_seconds": 9});
        serde_json::from_value(serde_json::json!({
            "claim": {
                "claim_id": "claim-static-fixture",
                "signal_type": "test:affirmation/v1",
                "evidence_kind": ContributionEvidenceKind::HumanTestimony,
                "category": ContributionClaimType::Affirmation,
                "origin": ContributionOrigin::Human,
                "envelope": {
                    "actor": "actor", "subject": "member", "activity_context": "context",
                    "protected_origin_attribution": "origin", "witness_source": "source",
                    "vantage": null, "authority": "authority",
                    "audience_purpose": ContributionPurpose::LivingRecord,
                    "evidence_uris": [], "known_gaps": "none",
                    "activity_at_unix_seconds": 1, "observed_at_unix_seconds": 1,
                    "claimed_at_unix_seconds": 1, "book_open_at_unix_seconds": 1,
                    "consent_grant_id": "grant", "consent_recipient": "recipient",
                    "consent_period": period, "contest_path": "path",
                    "sensitivity": ContributionSensitivity::MemberVisible,
                    "processing_basis": "basis", "jurisdiction": "place",
                    "affected_parties": [], "accountable_operator": "operator",
                },
                "domain": null, "claim_text": null, "basis": null, "modifier": null,
                "stake": null, "outcome": null, "criteria": null, "role_label": null,
                "period": null, "assisted_by": null, "supersedes": null, "value": null,
                "incentive_context": null,
            },
            "participation_epoch": 1,
            "state": state,
            "finalized": state == "final",
            "disputed": false,
            "replaced_by": null,
            "lifecycle_event_ids": events,
        }))
        .map_err(|error| ServiceError::DurableStateUnreadable {
            detail: error.to_string(),
        })
    }

    /// The application has filled the history of its claim. That is its own limit, and the person
    /// can still dispute the claim.
    #[test]
    fn a_full_history_stops_only_the_application() -> Result<(), ServiceError> {
        let events: Vec<_> = (0..MAX_LIFECYCLE_EVENTS_PER_CLAIM)
            .map(|index| format!("event-{index}"))
            .collect();
        let full = |state: &str| stored_claim(state, &events);
        let event = command(1).event;
        for state in ["active", "final"] {
            assert!(matches!(
                lifecycle_next_state(&mut full(state)?, &event, None, false),
                Err(ServiceError::ConsumerRefused { .. })
            ));
            assert_eq!(
                lifecycle_next_state(&mut full(state)?, &event, None, true)?,
                ContributionClaimState::Disputed
            );
        }
        Ok(())
    }

    #[test]
    fn a_replaced_claim_names_its_replacement() -> Result<(), ServiceError> {
        let mut replaced = stored_claim("superseded", &[])?;
        assert!(!marks_fit(&replaced));
        replaced.replaced_by = Some("claim-replacement".to_owned());
        assert!(marks_fit(&replaced));
        Ok(())
    }

    #[test]
    fn registration_timestamp_replay_uses_typed_field_order() -> Result<(), ServiceError> {
        let filing = filing_command(10);
        let later_filing = filing_command(20);
        assert_eq!(
            registration_filing_fingerprint_with_created_at(&filing, 20)?,
            fingerprint(&later_filing)?,
            "timestamp-only filing replay must use the original typed serializer"
        );
        let decision = decision_command(10);
        let later_decision = decision_command(20);
        assert_eq!(
            registration_decision_fingerprint_with_created_at(&decision, 20)?,
            fingerprint(&later_decision)?,
            "timestamp-only decision replay must use the original typed serializer"
        );
        let mut changed = later_filing;
        changed.subjects.push("different-subject".to_owned());
        assert_ne!(
            registration_filing_fingerprint_with_created_at(&filing, 20)?,
            fingerprint(&changed)?,
            "semantic filing changes remain idempotency conflicts"
        );
        Ok(())
    }

    #[test]
    fn operation_generation_identity_is_semantic_and_scope_bound() -> Result<(), ServiceError> {
        let workload = AuthorizedWorkload {
            client_id: "client-operation-generation".to_owned(),
            workload_id: "workload-operation-generation".to_owned(),
            application_id: "application-operation-generation".to_owned(),
            tenant_id: "tenant-operation-generation".to_owned(),
            environment: "production".to_owned(),
            audience: "https://api.ratahq.test/v1".to_owned(),
            purpose: "consumer-trust".to_owned(),
            scope: SUBMISSION_SCOPE.to_owned(),
        };
        let first_fingerprint = lifecycle_fingerprint(&command(10))?;
        let same_semantic_fingerprint = lifecycle_fingerprint(&command(10 + 8 * 24 * 60 * 60))?;
        assert_eq!(first_fingerprint, same_semantic_fingerprint);
        assert_eq!(
            operation_key(
                &workload,
                LifecycleEventResult::OPERATION_KIND,
                "operation-generation-key",
                &first_fingerprint,
            ),
            operation_key(
                &workload,
                LifecycleEventResult::OPERATION_KIND,
                "operation-generation-key",
                &same_semantic_fingerprint,
            ),
            "receipt-time-only lifecycle retries remain one semantic generation"
        );

        let mut changed = command(10);
        changed.event.reason = "different semantic event".to_owned();
        let changed_fingerprint = lifecycle_fingerprint(&changed)?;
        assert_ne!(first_fingerprint, changed_fingerprint);
        assert_ne!(
            operation_key(
                &workload,
                LifecycleEventResult::OPERATION_KIND,
                "operation-generation-key",
                &first_fingerprint,
            ),
            operation_key(
                &workload,
                LifecycleEventResult::OPERATION_KIND,
                "operation-generation-key",
                &changed_fingerprint,
            ),
            "a changed semantic generation receives a distinct retained-history identity"
        );
        Ok(())
    }
}
