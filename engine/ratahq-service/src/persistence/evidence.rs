//! Evidence submission against the published read authority. Authorization reads one
//! immutable publication; the write goes through the tenant's ledger handle in
//! [`crate::evidence_intake::EvidenceIntake`], never through the sealed-state commit.

use std::sync::Arc;

use ratahq_store::Store;

use super::ReadAuthority;
use crate::{
    ServiceError,
    consumer::{EvidenceRecordRequest, EvidenceTransitionRequest},
    evidence_intake::{
        EvidenceIntake, EvidenceRecordReceipt, EvidenceTransitionReceipt, evidence_refusal,
    },
};

/// An authorized record submission bound to this instance's evidence intake.
pub struct PreparedEvidenceRecord<S: Store> {
    intake: Arc<EvidenceIntake<S>>,
    plan: crate::consumer::EvidenceRecordPlan,
}

/// An authorized lifecycle transition bound to this instance's evidence intake.
pub struct PreparedEvidenceTransition<S: Store> {
    intake: Arc<EvidenceIntake<S>>,
    plan: crate::consumer::EvidenceTransitionPlan,
}

impl<S: Store> ReadAuthority<S> {
    /// Authorize one record submission. `idempotency_key` is the request's `Idempotency-Key`
    /// header value.
    pub fn prepare_evidence_record(
        &self,
        presented_token: &str,
        idempotency_key: &str,
        request: EvidenceRecordRequest,
        now: u64,
    ) -> Result<PreparedEvidenceRecord<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let plan =
            self.core
                .prepare_evidence_record(presented_token, idempotency_key, request, now)?;
        self.require_evidence_intake()?;
        Ok(PreparedEvidenceRecord {
            intake: Arc::clone(&self.evidence),
            plan,
        })
    }

    /// Authorize one lifecycle transition submission.
    pub fn prepare_evidence_transition(
        &self,
        presented_token: &str,
        idempotency_key: &str,
        request: EvidenceTransitionRequest,
        now: u64,
    ) -> Result<PreparedEvidenceTransition<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let plan = self.core.prepare_evidence_transition(
            presented_token,
            idempotency_key,
            request,
            now,
        )?;
        self.require_evidence_intake()?;
        Ok(PreparedEvidenceTransition {
            intake: Arc::clone(&self.evidence),
            plan,
        })
    }

    fn require_evidence_intake(&self) -> Result<(), ServiceError> {
        if self.evidence.is_configured() {
            Ok(())
        } else {
            Err(ServiceError::ConsumerRefused {
                code: "contextual-evidence-unconfigured",
                detail: "no evidence attestation custody is configured for this service".to_owned(),
            })
        }
    }
}

impl<S: Store> PreparedEvidenceRecord<S> {
    /// Admit the record into the tenant's ledger. Holds no service lock.
    pub async fn submit(self) -> Result<EvidenceRecordReceipt, ServiceError> {
        let plan = self.plan;
        self.intake
            .admit_record(&plan.tenant, plan.submission, &plan.signer)
            .await
            .map_err(evidence_refusal)
    }
}

impl<S: Store> PreparedEvidenceTransition<S> {
    /// Apply the transition in the tenant's ledger. Holds no service lock.
    pub async fn submit(self) -> Result<EvidenceTransitionReceipt, ServiceError> {
        let plan = self.plan;
        self.intake
            .submit_transition(&plan.tenant, plan.submission, &plan.signer)
            .await
            .map_err(evidence_refusal)
    }
}
