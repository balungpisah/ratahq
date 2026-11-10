//! Workload evidence submission: the public request shapes and their authorization against
//! the published read authority.
//!
//! The authenticated workload's tenant and application must equal the record envelope's, the
//! acting membership handle must be an Active membership of that application (the same
//! admission claim submission uses), and the signature must verify under the submitting
//! client's currently registered key. Every record, transition, and upstream-fact identifier a
//! workload submits lives in its application's namespace — it begins with
//! `<application_id>:` — because the ledger's identities are tenant-wide: without the
//! namespace, a refused duplicate identity or a grounded dependency would tell one application
//! that another application's evidence exists.

use serde::{Deserialize, Serialize};

use ratahq_tenancy::domain::{ApplicationId, TenantId};

use super::SUBMISSION_SCOPE;
use crate::{
    client_auth::{AuthorizedWorkload, ClientAuthError},
    error::ServiceError,
    evidence_contracts::{
        AssessmentWire, BoundaryActionWire, EvidenceLifecycleTransitionWire, EvidenceRecordRef,
        OutcomeWire, PortableClaimWire, ResolutionWire, SafetyReportWire,
        TypedInteractionEventWire,
    },
    evidence_intake::EvidenceRecordSubmission,
    evidence_persistence::{
        EvidenceProvenance, EvidenceSigner, ObservationOpportunityId, PersistedRecord,
        ProtectedContentReference, ProvenanceChannel, RecordAuthorityDeclaration, RetentionPolicy,
        TransitionSubmission, WorkloadSigningKey,
    },
    service::ReadCore,
};

/// One signed evidence record of any of the seven kinds, tagged by `kind`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum SubmittedEvidenceRecord {
    Event { wire: TypedInteractionEventWire },
    Assessment { wire: AssessmentWire },
    Outcome { wire: OutcomeWire },
    Resolution { wire: ResolutionWire },
    BoundaryAction { wire: BoundaryActionWire },
    SafetyReport { wire: SafetyReportWire },
    PortableClaim { wire: PortableClaimWire },
}

impl From<SubmittedEvidenceRecord> for PersistedRecord {
    fn from(record: SubmittedEvidenceRecord) -> Self {
        match record {
            SubmittedEvidenceRecord::Event { wire } => Self::Event { wire },
            SubmittedEvidenceRecord::Assessment { wire } => Self::Assessment { wire },
            SubmittedEvidenceRecord::Outcome { wire } => Self::Outcome { wire },
            SubmittedEvidenceRecord::Resolution { wire } => Self::Resolution { wire },
            SubmittedEvidenceRecord::BoundaryAction { wire } => Self::BoundaryAction { wire },
            SubmittedEvidenceRecord::SafetyReport { wire } => Self::SafetyReport { wire },
            SubmittedEvidenceRecord::PortableClaim { wire } => Self::PortableClaim { wire },
        }
    }
}

/// The provenance a platform declares. The source application is stamped from the
/// authenticated workload, never read from the request.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubmittedProvenance {
    pub channel: ProvenanceChannel,
    pub observation_opportunity_id: ObservationOpportunityId,
}

/// A digest-only reference to content the submitting platform keeps. The custodian is
/// stamped as the authenticated workload's application.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubmittedProtectedReference {
    pub content_sha256: String,
}

/// `POST /api/v1/evidence/records`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRecordRequest {
    pub record: SubmittedEvidenceRecord,
    pub signature_hex: String,
    pub provenance: SubmittedProvenance,
    pub authority: RecordAuthorityDeclaration,
    pub protected_references: Vec<SubmittedProtectedReference>,
    pub retention: RetentionPolicy,
}

/// `POST /api/v1/evidence/transitions`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceTransitionRequest {
    pub transition: EvidenceLifecycleTransitionWire,
    pub signature_hex: String,
    pub provenance: SubmittedProvenance,
}

/// One authorized record submission, frozen against the published authority.
pub(crate) struct EvidenceRecordPlan {
    pub tenant: TenantId,
    pub submission: EvidenceRecordSubmission,
    pub signer: EvidenceSigner,
}

/// One authorized transition submission, frozen against the published authority.
pub(crate) struct EvidenceTransitionPlan {
    pub tenant: TenantId,
    pub submission: TransitionSubmission,
    pub signer: EvidenceSigner,
}

impl ReadCore {
    /// Authorize one workload record submission. `idempotency_key` is the request's
    /// `Idempotency-Key` header, which must equal the envelope's delivery key: one key, not two.
    pub(crate) fn prepare_evidence_record(
        &self,
        presented_token: &str,
        idempotency_key: &str,
        request: EvidenceRecordRequest,
        now: u64,
    ) -> Result<EvidenceRecordPlan, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let (tenant, application) = workload_scope(&workload)?;
        let record = PersistedRecord::from(request.record);
        let envelope = record.envelope();
        if envelope.idempotency_key.as_str() != idempotency_key {
            return Err(header_key_mismatch());
        }
        if envelope.tenant_id != tenant || envelope.application_id != application {
            return Err(scope_refused(
                "the record envelope names another tenant or application than this workload",
            ));
        }
        let mut identifiers = record_identifiers(&record);
        identifiers.extend(
            request
                .authority
                .independence_dependencies
                .iter()
                .map(|dependency| ("independence_dependencies", dependency.as_str().to_owned())),
        );
        require_namespace(&application, identifiers)?;
        self.admit_membership_subject(&workload, envelope.actor_handle.as_str())?;
        let signer = self.workload_signer(&workload, &tenant, &application)?;
        let submission = EvidenceRecordSubmission {
            record,
            signature_hex: request.signature_hex,
            provenance: stamped_provenance(request.provenance, &application),
            authority: request.authority,
            protected_references: request
                .protected_references
                .into_iter()
                .map(|reference| ProtectedContentReference {
                    content_sha256: reference.content_sha256,
                    custodian_application_id: application.clone(),
                })
                .collect(),
            retention: request.retention,
        };
        Ok(EvidenceRecordPlan {
            tenant,
            submission,
            signer,
        })
    }

    /// Authorize one workload lifecycle transition under the same rules.
    pub(crate) fn prepare_evidence_transition(
        &self,
        presented_token: &str,
        idempotency_key: &str,
        request: EvidenceTransitionRequest,
        now: u64,
    ) -> Result<EvidenceTransitionPlan, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let (tenant, application) = workload_scope(&workload)?;
        let content = &request.transition.content;
        if content.idempotency_key.as_str() != idempotency_key {
            return Err(header_key_mismatch());
        }
        let mut identifiers = vec![
            ("transition_id", content.transition_id.as_str().to_owned()),
            ("target", record_local_id(&content.target)),
        ];
        if let Some(successor) = &content.successor {
            identifiers.push(("successor", record_local_id(&successor.record)));
        }
        require_namespace(&application, identifiers)?;
        self.admit_membership_subject(&workload, content.actor_handle.as_str())?;
        let signer = self.workload_signer(&workload, &tenant, &application)?;
        Ok(EvidenceTransitionPlan {
            tenant,
            submission: TransitionSubmission {
                wire: request.transition,
                signature_hex: request.signature_hex,
                provenance: stamped_provenance(request.provenance, &application),
            },
            signer,
        })
    }

    /// The submitting client's currently registered verifying key, scoped to its own tenant and
    /// application. A rotated key is no longer the registered one; a disabled client never
    /// authorizes, so its key is never reached.
    fn workload_signer(
        &self,
        workload: &AuthorizedWorkload,
        tenant: &TenantId,
        application: &ApplicationId,
    ) -> Result<EvidenceSigner, ServiceError> {
        let registration = self
            .client_authority()
            .registration(&workload.client_id)
            .filter(|registration| {
                registration.enabled
                    && registration.tenant_id == tenant.as_str()
                    && registration.application_id == application.as_str()
            })
            .ok_or(ServiceError::ClientAuth(ClientAuthError::InvalidToken))?;
        Ok(EvidenceSigner::WorkloadClient(WorkloadSigningKey {
            tenant_id: tenant.clone(),
            application_id: application.clone(),
            verifying_key: registration.verifying_key,
        }))
    }
}

fn workload_scope(
    workload: &AuthorizedWorkload,
) -> Result<(TenantId, ApplicationId), ServiceError> {
    let invalid = || ServiceError::ConsumerRefused {
        code: "application-context-invalid",
        detail: "workload tenant or application is not canonical".to_owned(),
    };
    Ok((
        TenantId::new(workload.tenant_id.clone()).map_err(|_| invalid())?,
        ApplicationId::new(workload.application_id.clone()).map_err(|_| invalid())?,
    ))
}

fn stamped_provenance(
    submitted: SubmittedProvenance,
    application: &ApplicationId,
) -> EvidenceProvenance {
    EvidenceProvenance {
        channel: submitted.channel,
        source_application_id: application.clone(),
        observation_opportunity_id: submitted.observation_opportunity_id,
    }
}

/// Every identifier in one record that names a ledger identity or a ledger lookup.
fn record_identifiers(record: &PersistedRecord) -> Vec<(&'static str, String)> {
    let mut identifiers = vec![("record", record_local_id(&record.record_ref()))];
    let upstream = |fact: &crate::evidence_contracts::UpstreamFactId| {
        ("upstream_fact", fact.as_str().to_owned())
    };
    match record {
        PersistedRecord::Event { wire } => identifiers.push(upstream(&wire.content.upstream_fact)),
        PersistedRecord::Assessment { wire } => {
            identifiers.push(upstream(&wire.content.upstream_fact));
        }
        PersistedRecord::Outcome { wire } => {
            identifiers.push(upstream(&wire.content.upstream_fact));
            if let Some(assessed) = &wire.content.assessed_record {
                identifiers.push(("assessed_record", assessed.as_str().to_owned()));
            }
        }
        PersistedRecord::Resolution { wire } => {
            identifiers.push((
                "assessment_id",
                wire.content.assessment_id.as_str().to_owned(),
            ));
            identifiers.push(("outcome_id", wire.content.outcome_id.as_str().to_owned()));
        }
        PersistedRecord::BoundaryAction { .. }
        | PersistedRecord::SafetyReport { .. }
        | PersistedRecord::PortableClaim { .. } => {}
    }
    identifiers
}

fn record_local_id(record: &EvidenceRecordRef) -> String {
    match record {
        EvidenceRecordRef::Event(id) => id.as_str().to_owned(),
        EvidenceRecordRef::Assessment(id) => id.as_str().to_owned(),
        EvidenceRecordRef::Outcome(id) => id.as_str().to_owned(),
        EvidenceRecordRef::Resolution(id) => id.as_str().to_owned(),
        EvidenceRecordRef::BoundaryAction(id) => id.as_str().to_owned(),
        EvidenceRecordRef::SafetyReport(id) => id.as_str().to_owned(),
        EvidenceRecordRef::PortableClaim(id) => id.as_str().to_owned(),
    }
}

/// Whether `value` is `<application_id>:<local>` with a nonempty local part.
pub(crate) fn in_evidence_namespace(application: &ApplicationId, value: &str) -> bool {
    value
        .strip_prefix(application.as_str())
        .and_then(|rest| rest.strip_prefix(':'))
        .is_some_and(|local| !local.is_empty())
}

fn require_namespace(
    application: &ApplicationId,
    identifiers: Vec<(&'static str, String)>,
) -> Result<(), ServiceError> {
    match identifiers
        .iter()
        .find(|(_, value)| !in_evidence_namespace(application, value))
    {
        Some((field, _)) => Err(ServiceError::ConsumerRefused {
            code: "evidence-scope-refused",
            detail: format!(
                "{field} must begin with this application's evidence namespace `{}:`",
                application.as_str()
            ),
        }),
        None => Ok(()),
    }
}

fn scope_refused(detail: &str) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "evidence-scope-refused",
        detail: detail.to_owned(),
    }
}

fn header_key_mismatch() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "malformed-request",
        detail: "the Idempotency-Key header must equal the submitted wire's idempotency_key"
            .to_owned(),
    }
}
