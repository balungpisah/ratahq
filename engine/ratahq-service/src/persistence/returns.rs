//! The adjudicators' commands of an account's return, and the objection by code.
//!
//! Each write that ends access is listed in the removals list right after its commit.

use ratahq_engine::SubjectId;
use ratahq_store::Store;

use super::{PersistedService, ReadAuthority};
use crate::{
    consumer::{
        DecideReturnCommand, IdentityProposalFiledResult, IdentityReturnCandidateView,
        IdentityReturnNotice, IdentityReturnView, OperationView, ProposeReturnCommand,
        ReturnNoticeMadeResult, ReturnNoticeRecordedResult, ReturnStoppedResult, parse_return,
        subject_refused,
    },
    error::ServiceError,
    service::RataHqService,
};

impl<S: Store> ReadAuthority<S> {
    /// What an adjudicator sees of a person before they file a return.
    pub fn identity_return_candidate(
        &self,
        presented_token: &str,
        subject: &str,
        now: u64,
    ) -> Result<IdentityReturnCandidateView, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core
            .identity_return_candidate(presented_token, subject, now)
    }

    /// One approved return with its deadlines. Its objection code is shown only by
    /// [`PersistedService::make_identity_return_notice`].
    pub fn identity_return(
        &self,
        presented_token: &str,
        return_id: &str,
        now: u64,
    ) -> Result<IdentityReturnView, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core
            .identity_return_view(presented_token, return_id, now)
    }
}

impl<S: Store> PersistedService<S> {
    /// File the return of a person's account as one adjudicator. Nothing in the register changes.
    pub async fn propose_identity_return(
        &mut self,
        presented_token: &str,
        command: ProposeReturnCommand,
        now: u64,
    ) -> Result<OperationView<IdentityProposalFiledResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_propose_return(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        self.run_consumer_operation(prepared, now, RataHqService::propose_identity_return)
            .await
    }

    /// Make the notice of an open return: the one answer that shows its objection code, after it
    /// is on record who was shown it, and when. The receipt has no code.
    pub async fn make_identity_return_notice(
        &mut self,
        presented_token: &str,
        command: DecideReturnCommand,
        now: u64,
    ) -> Result<IdentityReturnNotice, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .core
            .prepare_return_decision::<ReturnNoticeMadeResult>(
                presented_token,
                command.with_operator_principal(self.operator.to_string()),
                now,
            )?;
        let objection_code = self
            .service
            .core
            .objection_code(&parse_return(&prepared.command().return_id)?)?;
        let view = self
            .run_consumer_operation(prepared, now, RataHqService::make_identity_return_notice)
            .await?;
        Ok(IdentityReturnNotice {
            receipt: view.result,
            objection_code,
        })
    }

    /// Record that the person was told of the return. The wait starts now.
    pub async fn record_identity_return_notice(
        &mut self,
        presented_token: &str,
        command: DecideReturnCommand,
        now: u64,
    ) -> Result<OperationView<ReturnNoticeRecordedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .core
            .prepare_return_decision::<ReturnNoticeRecordedResult>(
                presented_token,
                command.with_operator_principal(self.operator.to_string()),
                now,
            )?;
        self.run_consumer_operation(prepared, now, RataHqService::record_identity_return_notice)
            .await
    }

    /// Stop an open return. One adjudicator is enough: it gives nobody access.
    pub async fn stop_identity_return(
        &mut self,
        presented_token: &str,
        command: DecideReturnCommand,
        now: u64,
    ) -> Result<OperationView<ReturnStoppedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .core
            .prepare_return_decision::<ReturnStoppedResult>(
                presented_token,
                command.with_operator_principal(self.operator.to_string()),
                now,
            )?;
        let view = self
            .run_consumer_operation(prepared, now, RataHqService::stop_identity_return)
            .await?;
        let subject = SubjectId::new(view.result.0.subject.clone()).map_err(|error| {
            ServiceError::PersistenceFailed {
                detail: format!("a stopped return names nobody: {error}"),
            }
        })?;
        self.list_closed_access(&subject).await?;
        Ok(view)
    }

    /// Stop an open return with the code its notice carried. Public: no sign-in of a compromised
    /// person works. Every refusal is the same, whatever the code was.
    pub async fn object_to_return(&mut self, code: &str, now: u64) -> Result<(), ServiceError> {
        self.ensure_command_ready()?;
        let core = &self.service.core;
        let id = core
            .custody()
            .return_codes()
            .read_objection(code)
            .ok_or_else(subject_refused)?;
        let (subject, approved_by) = core
            .identity()
            .open_return_by_id(&id)
            .map(|(subject, open)| (subject.clone(), open.approved_by.to_string()))
            .ok_or_else(subject_refused)?;
        let prepared = core.prepare_return_objection(&id, &approved_by)?;
        self.run(move |service| service.object_to_return(prepared, approved_by, now))
            .await
            .map_err(refused_to_the_person)?;
        self.list_closed_access(&subject).await
    }
}

/// The one answer to every refusal. What may have been committed is never called refused.
pub(super) fn refused_to_the_person(error: ServiceError) -> ServiceError {
    match error {
        ServiceError::ConsumerRefused { .. } | ServiceError::Identity(_) => subject_refused(),
        other => other,
    }
}
