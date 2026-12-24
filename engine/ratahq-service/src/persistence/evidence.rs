//! Evidence submission against the published read authority. Authorization reads one
//! immutable publication; the write goes through the tenant's ledger handle in
//! [`crate::evidence_intake::EvidenceIntake`], never through the sealed-state commit.

use std::sync::Arc;

use ratahq_store::Store;

use super::{ReadAuthority, ReadAuthorityHandle};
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
    /// The calling application's platform handle: a pure derivation, authorized like every
    /// evidence route (workload bearer, submission scope).
    pub fn platform_handle(
        &self,
        presented_token: &str,
        now: u64,
    ) -> Result<crate::consumer::PlatformHandleAnswer, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core.platform_handle(presented_token, now)
    }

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

impl<S: Store + 'static> PreparedEvidenceRecord<S> {
    /// Admit the record into the tenant's ledger. Holds no service lock. Once the tenant's
    /// ledger is locked, the signing key and the application are checked again against the latest
    /// publication of `latest`: a key rotated, a client disabled or an application suspended while
    /// the write waited refuses it.
    pub async fn submit(
        self,
        latest: ReadAuthorityHandle<S>,
    ) -> Result<EvidenceRecordReceipt, ServiceError> {
        let plan = self.plan;
        let signer = plan.signer.clone();
        self.intake
            .admit_record_confirmed(&plan.tenant, plan.submission, &plan.signer, move || {
                latest
                    .read_authority()
                    .core
                    .confirm_evidence_signer(&signer, plan.authorized_at)
            })
            .await
            .map_err(evidence_refusal)
    }
}

impl<S: Store + 'static> PreparedEvidenceTransition<S> {
    /// Apply the transition in the tenant's ledger under the same post-lock check as
    /// [`PreparedEvidenceRecord::submit`]. Holds no service lock.
    pub async fn submit(
        self,
        latest: ReadAuthorityHandle<S>,
    ) -> Result<EvidenceTransitionReceipt, ServiceError> {
        let plan = self.plan;
        let signer = plan.signer.clone();
        self.intake
            .submit_transition_confirmed(&plan.tenant, plan.submission, &plan.signer, move || {
                latest
                    .read_authority()
                    .core
                    .confirm_evidence_signer(&signer, plan.authorized_at)
            })
            .await
            .map_err(evidence_refusal)
    }
}
