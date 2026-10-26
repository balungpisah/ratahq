use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

use super::{
    ClaimSummaryBindings, OperationHistoryDescriptor, history::build_operation_history_event,
};
use crate::{client_auth::AuthorizedWorkload, error::ServiceError, service::RataHqService};

const MAX_COMMAND_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OperationView<T> {
    pub result: T,
    /// Exact canonical bytes durably sealed for this operation. Exact replay returns these
    /// bytes, not a newly formatted approximation.
    pub result_bytes: Vec<u8>,
}

/// An authorized, validated command and its canonical durable intent. Only this module can
/// construct one; persistence checks its immutable operation row before staging the command.
type ReplayFingerprint<C> = fn(&C, u64) -> Result<String, ServiceError>;

pub(crate) struct PreparedConsumerOperation<C> {
    pub(super) command: C,
    pub(super) intent: ConsumerOperationIntent,
    pub(super) replay_fingerprint: Option<ReplayFingerprint<C>>,
}

impl<C> PreparedConsumerOperation<C> {
    pub(crate) fn key(&self) -> &ratahq_store::OperationKey {
        &self.intent.key
    }

    pub(crate) fn fingerprint(&self) -> &str {
        &self.intent.fingerprint
    }

    pub(crate) fn command(&self) -> &C {
        &self.command
    }

    pub(crate) fn workload(&self) -> &AuthorizedWorkload {
        &self.intent.workload
    }

    /// Registration HTTP wrappers may stamp a fresh server-side creation time when a client
    /// retries after losing the response. The durable command fingerprint remains authoritative;
    /// this helper permits only the one documented timestamp substitution when comparing an old
    /// registration operation and never changes the stored fingerprint.
    pub(crate) fn fingerprint_with_created_at(
        &self,
        created_at_unix_seconds: u64,
    ) -> Result<String, ServiceError> {
        self.replay_fingerprint
            .ok_or_else(|| ServiceError::StartRefused {
                detail: "operation does not support timestamp-only replay".to_owned(),
            })?(&self.command, created_at_unix_seconds)
    }
}

/// The durable result shape of exactly one consumer operation kind. Receipt reads filter by this
/// kind, so an operation id presented through another operation's route is simply absent.
pub trait ConsumerOperationResult: DeserializeOwned {
    const OPERATION_KIND: &'static str;
    #[doc(hidden)]
    fn history_descriptor(&self) -> OperationHistoryDescriptor;
    /// Identity adjudication writes record the caller's reason and the adjudicator client in
    /// the durable business-history summary. Every other operation records neither.
    #[doc(hidden)]
    fn history_adjudication(&self) -> Option<super::history::AdjudicationSummary> {
        None
    }
}

pub(super) struct ConsumerOperationIntent {
    pub(super) workload: AuthorizedWorkload,
    key: ratahq_store::OperationKey,
    pub(super) operation_id: String,
    fingerprint: String,
}

impl ConsumerOperationIntent {
    pub(super) fn new(
        workload: AuthorizedWorkload,
        kind: &str,
        idempotency_key: &str,
        fingerprint: String,
    ) -> Self {
        let operation_id = operation_key(&workload, kind, idempotency_key, &fingerprint);
        let key = ratahq_store::OperationKey {
            client_id: workload.client_id.clone(),
            application_id: workload.application_id.clone(),
            tenant_id: workload.tenant_id.clone(),
            api_major: "1".to_owned(),
            operation_kind: kind.to_owned(),
            idempotency_key: idempotency_key.to_owned(),
        };
        Self {
            workload,
            key,
            operation_id,
            fingerprint,
        }
    }
}

pub(super) fn check_command<T: Serialize>(
    idempotency_key: &str,
    value: &T,
) -> Result<(), ServiceError> {
    if crate::client_auth::validate_idempotency_key(idempotency_key).is_err() {
        return consumer_refusal(
            "idempotency-key-invalid",
            "idempotency key is not canonical",
        );
    }
    if encode(value)?.len() > MAX_COMMAND_BYTES {
        return consumer_refusal("input-bound-exceeded", "canonical command exceeds one MiB");
    }
    Ok(())
}

pub(super) fn store_view<T: Serialize + ConsumerOperationResult>(
    service: &mut RataHqService,
    intent: ConsumerOperationIntent,
    created_at_unix_seconds: u64,
    now: u64,
    result: T,
) -> Result<OperationView<T>, ServiceError> {
    store_view_with_summary(service, intent, created_at_unix_seconds, now, result, None)
}

pub(super) fn store_view_with_summary<T: Serialize + ConsumerOperationResult>(
    service: &mut RataHqService,
    intent: ConsumerOperationIntent,
    created_at_unix_seconds: u64,
    now: u64,
    result: T,
    claim_bindings: Option<ClaimSummaryBindings>,
) -> Result<OperationView<T>, ServiceError> {
    let bytes = encode(&result)?;
    let descriptor = result.history_descriptor();
    let mut event = build_operation_history_event(
        service,
        &intent.operation_id,
        &intent.key,
        descriptor,
        now,
        claim_bindings,
    );
    if let Some(adjudication) = result.history_adjudication() {
        event.summary.reason_class = Some(adjudication.reason_class);
        event.summary.adjudicator_client_id = Some(adjudication.adjudicator_client_id);
        if let Some((proposer, proposer_reason)) = adjudication.proposer {
            event.summary.proposer_client_id = Some(proposer);
            event.summary.proposer_reason_class = Some(proposer_reason);
        }
    }
    let prune_before_unix_seconds = service
        .client_authority_mut()
        .prepare_operation(created_at_unix_seconds, now)?;
    service.stage_pending_operation(crate::service::PendingOperation {
        record: ratahq_store::OperationRecord {
            key: intent.key,
            operation_id: intent.operation_id,
            semantic_fingerprint_sha256: intent.fingerprint,
            created_at_unix_seconds,
            result_bytes: bytes.clone(),
        },
        prune_before_unix_seconds,
        records: Vec::new(),
        expected_record_count: service.core.client_authority().contribution_record_count(),
        history: ratahq_store::BusinessHistoryWrite {
            events: vec![event],
            retention_before_unix_seconds: now
                .saturating_sub(service.core.history_retention_seconds()),
            registration_archive: None,
        },
    })?;
    Ok(OperationView {
        result,
        result_bytes: bytes,
    })
}

fn decode_view<T: DeserializeOwned>(bytes: Vec<u8>) -> Result<OperationView<T>, ServiceError> {
    let result = decode(&bytes)?;
    Ok(OperationView {
        result,
        result_bytes: bytes,
    })
}

pub(crate) fn decode_operation_view<T: DeserializeOwned>(
    bytes: Vec<u8>,
) -> Result<OperationView<T>, ServiceError> {
    decode_view(bytes)
}

pub(super) fn operation_key(
    workload: &AuthorizedWorkload,
    kind: &str,
    idempotency_key: &str,
    semantic_fingerprint: &str,
) -> String {
    let scoped_key = digest(&[
        workload.client_id.as_str(),
        workload.application_id.as_str(),
        workload.tenant_id.as_str(),
        "v1",
        kind,
        idempotency_key,
    ]);
    // OperationKey is the durable lookup identity and remains unchanged so a surviving receipt
    // always replays its stored operation ID/fingerprint. A newly staged generation also binds
    // its opaque operation/event/archive identity to canonical meaning. After receipt pruning a
    // changed command can therefore coexist with retained history under the same client key;
    // semantically identical typed claim/lifecycle retries keep the same generation identity.
    digest(&[
        "ratahq-operation-generation-v2",
        scoped_key.as_str(),
        semantic_fingerprint,
    ])
    .trim_start_matches("sha256:")
    .to_owned()
}

pub(super) fn fingerprint<T: Serialize>(value: &T) -> Result<String, ServiceError> {
    Ok(format!("sha256:{:x}", Sha256::digest(encode(value)?)))
}

fn digest(fields: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for field in fields {
        hasher.update((field.len() as u64).to_be_bytes());
        hasher.update(field.as_bytes());
    }
    format!("sha256:{:x}", hasher.finalize())
}

pub(super) fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, ServiceError> {
    serde_json::to_vec(value).map_err(|error| ServiceError::StartRefused {
        detail: format!("consumer value did not serialize canonically: {error}"),
    })
}

pub(super) fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, ServiceError> {
    serde_json::from_slice(bytes).map_err(|error| ServiceError::StartRefused {
        detail: format!("sealed consumer value did not decode: {error}"),
    })
}

pub(super) fn engine_refusal(error: ratahq_engine::EngineError) -> ServiceError {
    use ratahq_engine::EngineError;

    let code = match &error {
        EngineError::InvalidIdentifier { .. } => "engine-invalid-identifier",
        EngineError::RosterIncomplete { .. } => "first-party-roster-entry-absent",
        EngineError::DuplicateSubject { .. } => "engine-duplicate-subject",
        EngineError::EmptySubjectSet => "engine-empty-subject-set",
        EngineError::ArtifactRefused { .. } => "engine-artifact-refused",
        EngineError::AuthorityPolicyRefused { reason_class, .. } => reason_class,
        EngineError::AdmissionRefused { reason_class, .. } => match reason_class.as_str() {
            ratahq_engine::REASON_ADMISSION_NO_ADMISSIBLE_EVIDENCE => {
                ratahq_engine::REASON_ADMISSION_NO_ADMISSIBLE_EVIDENCE
            }
            ratahq_engine::REASON_ADMISSION_POLICY_ABSENT => {
                ratahq_engine::REASON_ADMISSION_POLICY_ABSENT
            }
            ratahq_engine::REASON_ADMISSION_THRESHOLD_UNMET => {
                ratahq_engine::REASON_ADMISSION_THRESHOLD_UNMET
            }
            ratahq_engine::REASON_ADMISSION_VACUOUS_THRESHOLD => {
                ratahq_engine::REASON_ADMISSION_VACUOUS_THRESHOLD
            }
            ratahq_engine::REASON_ADMISSION_AMBIGUOUS_ISSUER => {
                ratahq_engine::REASON_ADMISSION_AMBIGUOUS_ISSUER
            }
            ratahq_engine::REASON_ADMISSION_MALFORMED_KEY => {
                ratahq_engine::REASON_ADMISSION_MALFORMED_KEY
            }
            ratahq_engine::REASON_ADMISSION_POLICY_SUBJECT_MISMATCH => {
                ratahq_engine::REASON_ADMISSION_POLICY_SUBJECT_MISMATCH
            }
            ratahq_engine::REASON_OPERATOR_PRINCIPAL_DISAGREEMENT => {
                ratahq_engine::REASON_OPERATOR_PRINCIPAL_DISAGREEMENT
            }
            _ => "engine-admission-refused",
        },
        EngineError::EmptyAnchorSet => "engine-empty-anchor-set",
        EngineError::UnknownAnchorSubject { .. } => "engine-unknown-anchor-subject",
        EngineError::DuplicateAnchorDesignation { .. } => "engine-duplicate-anchor-designation",
        EngineError::NonPositiveAnchorWeight { .. } => "engine-non-positive-anchor-weight",
        EngineError::UnknownObservationEndpoint { .. } => "engine-unknown-observation-endpoint",
        EngineError::SelfObservation { .. } => "engine-self-observation",
        EngineError::UnobservedCount { .. } => "engine-unobserved-count",
        EngineError::ConflictingDuplicateObservation { .. } => {
            "engine-conflicting-duplicate-observation"
        }
        EngineError::ExclusionAccountingUnbalanced { .. } => {
            "engine-exclusion-accounting-unbalanced"
        }
        EngineError::ManifestSerialization { .. } => "engine-manifest-serialization",
        EngineError::ManifestDigestMismatch { .. } => "engine-manifest-digest-mismatch",
        EngineError::AttributionUnconserved { .. } => "engine-attribution-unconserved",
        EngineError::SubjectNotDesignatedAnchor { .. } => "engine-subject-not-designated-anchor",
        EngineError::LastAnchorRevocation { .. } => "engine-last-anchor-revocation",
        EngineError::RevocationResidue { .. } => "engine-revocation-residue",
        EngineError::AnchorGroupAbsent { .. } => "engine-anchor-group-absent",
        EngineError::DerivedValueUnencodable { .. } => "engine-derived-value-unencodable",
    };
    ServiceError::ConsumerRefused {
        code,
        detail: error.to_string(),
    }
}

pub(super) fn consumer_refusal<T>(
    code: &'static str,
    detail: &'static str,
) -> Result<T, ServiceError> {
    Err(ServiceError::ConsumerRefused {
        code,
        detail: detail.to_owned(),
    })
}
