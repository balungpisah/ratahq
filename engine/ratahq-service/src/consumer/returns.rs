//! The adjudicators' side of an account's return: the proposal that one files and another
//! approves, the notice, the stop, and what they see before and after
//! ([`ratahq_identity::account_return`] has the rules).
//!
//! The proposal runs through `proposals.rs` like a merge or a split. Each adjudicator gets the
//! request code from the person, not from the other one: the proposal's view says that there is
//! one and never which.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_identity::{
    IdentityError, IdentityRegister, OpenReturn, PersonCheck, ReturnApproval, ReturnCommitment,
    ReturnContact, ReturnGround, ReturnHold, ReturnRefusal, RoleCapability, StoppedReturn,
    WaitBegan,
    domain::{ActorRef, BindingId, MembershipId, ReturnId},
};
use serde::{Deserialize, Serialize};

use super::{
    ADJUDICATION_SCOPE, AffectedHistoryScope, IdentityProposalFiledResult,
    OperationHistoryDescriptor, OperationView, PreparedConsumerOperation, SUBJECT_ACTOR_CLIENT_ID,
    adjudication::{RETURN_REQUEST_CODE_MISMATCH, identity_refusal},
    history::AdjudicationSummary,
    operation::{ConsumerOperationIntent, check_command, fingerprint, store_view},
    proposals::{
        MAX_PROPOSAL_ENTRIES, check_fields, malformed, parse_subject, prepared, refusal,
        valid_proposal_id,
    },
};
use crate::{
    client_auth::{
        AuthorizedWorkload, IdentityProposalPayload, ReturnProposal, StoredIdentityProposal,
    },
    consumer::ConsumerOperationResult,
    error::ServiceError,
    return_codes::{RequestCodeRefusal, ReturnObjectionCode},
    service::{RataHqService, ReadCore},
};

/// File the return of `subject`'s account. `request_code` is what the person gave this
/// adjudicator.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProposeReturnCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub subject: String,
    pub request_code: String,
    /// The memberships that come back besides the RataHQ account itself.
    pub memberships: Vec<String>,
    /// Exactly the memberships that one person alone superseded, as the person's candidate view
    /// lists them. None of them comes back.
    pub superseded: Vec<String>,
    /// The holds that end with the return, by membership.
    pub lifted: BTreeMap<String, BTreeSet<ReturnHold>>,
    pub contact: ReturnContact,
    pub person_check: Option<PersonCheck>,
    /// The stopped return this one goes on after.
    pub overrules: Option<String>,
    pub reason_class: String,
    pub operator_principal: String,
}

impl ProposeReturnCommand {
    pub fn with_operator_principal(mut self, operator_principal: String) -> Self {
        self.operator_principal = operator_principal;
        self
    }
}

/// What the approver of a return adds: the code the person gave them, and their own check.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReturnConfirmation {
    pub request_code: String,
    pub person_check: Option<PersonCheck>,
}

/// Make the notice of an approved return, record that it was sent, or stop the return.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecideReturnCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub return_id: String,
    pub reason_class: String,
    pub operator_principal: String,
}

impl DecideReturnCommand {
    pub fn with_operator_principal(mut self, operator_principal: String) -> Self {
        self.operator_principal = operator_principal;
        self
    }
}

/// The receipt of one step that an adjudicator took with an approved return.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityReturnOutcome {
    pub operation_id: String,
    pub return_id: String,
    pub subject: String,
    /// Of the return, right after the step.
    pub state: String,
    pub wait_until_unix_seconds: Option<u64>,
    pub use_until_unix_seconds: Option<u64>,
    pub reason_class: String,
    pub adjudicator_client_id: String,
    pub operator_principal: String,
}

macro_rules! return_result {
    ($(#[$doc:meta])* $name:ident, $kind:literal, $event:ident, $state:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
        #[serde(transparent)]
        pub struct $name(pub IdentityReturnOutcome);

        impl ConsumerOperationResult for $name {
            const OPERATION_KIND: &'static str = $kind;

            // The target is the opaque return id, never a canonical subject.
            fn history_descriptor(&self) -> OperationHistoryDescriptor {
                OperationHistoryDescriptor {
                    kind: ratahq_store::BusinessEventKind::$event,
                    target_id: Some(self.0.return_id.clone()),
                    target_secondary_id: None,
                    state: $state,
                    epoch: None,
                    affected_scope: AffectedHistoryScope::CallerWorkload,
                }
            }

            fn history_adjudication(&self) -> Option<AdjudicationSummary> {
                Some(AdjudicationSummary {
                    reason_class: self.0.reason_class.clone(),
                    adjudicator_client_id: self.0.adjudicator_client_id.clone(),
                    proposer: None,
                })
            }
        }
    };
}

return_result!(
    /// An adjudicator made the notice and was shown the objection code. The receipt has none.
    ReturnNoticeMadeResult,
    "identity-return-notice-make",
    IdentityReturnNoticeMade,
    "notice-made"
);
return_result!(
    /// An adjudicator recorded that the person was told. The wait began.
    ReturnNoticeRecordedResult,
    "identity-return-notice-record",
    IdentityReturnNoticeRecorded,
    "waiting"
);
return_result!(
    /// An adjudicator stopped the return.
    ReturnStoppedResult,
    "identity-return-stop",
    IdentityReturnStopped,
    "stopped"
);

/// The receipt of an objection by code. Whoever objected is not known, and nobody reads it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReturnObjectedResult {
    pub operation_id: String,
    pub return_id: String,
    pub approved_by_client_id: String,
}

impl ConsumerOperationResult for ReturnObjectedResult {
    const OPERATION_KIND: &'static str = "identity-return-object";

    // It is read where the approval is.
    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::IdentityReturnObjected,
            target_id: Some(self.return_id.clone()),
            target_secondary_id: None,
            state: "stopped",
            epoch: None,
            affected_scope: AffectedHistoryScope::RegisteredClient {
                client_id: self.approved_by_client_id.clone(),
            },
        }
    }
}

/// One membership that a return can bring back.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReturnableMembership {
    pub membership: MembershipId,
    pub application: String,
    /// The RataHQ account itself. It comes back with every return.
    pub ratahq_account: bool,
    /// Whether the person linked it. Its product's sign-in ended with the link, so nobody opens
    /// the account unless it comes back.
    pub linked: bool,
    /// Each stays unless the approval names it.
    pub holds: BTreeSet<ReturnHold>,
    /// The account names that a separate decision quarantined. No return restores them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub names_held: BTreeSet<BindingId>,
}

/// What both adjudicators see of a person whose account could be returned.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityReturnCandidate {
    /// Absent where the account cannot be returned now.
    pub ground: Option<ReturnGround>,
    /// Whether both adjudicators have to record how they checked the person, even where there is
    /// a contact on record.
    pub needs_both_checks: bool,
    pub returnable: Vec<ReturnableMembership>,
    /// The memberships that one person alone superseded. None comes back, and an approval names
    /// them all.
    pub superseded_alone: BTreeSet<MembershipId>,
    /// The last return of this person that was stopped.
    pub last_stopped: Option<StoppedReturn>,
}

/// The answer to whoever looks at a person before they file.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct IdentityReturnCandidateView {
    #[serde(flatten)]
    pub account: IdentityReturnCandidate,
    /// The proposal or the return that is in the way of another filing. No list names either.
    pub open_proposal_id: Option<String>,
    pub open_return_id: Option<ReturnId>,
}

impl IdentityReturnCandidate {
    pub(super) fn of(core: &ReadCore, subject: &ratahq_engine::SubjectId) -> Self {
        let identity = core.identity();
        let ground = identity.return_ground(subject).ok();
        Self {
            ground,
            needs_both_checks: ground.is_some_and(|ground| {
                identity.needs_both_checks(subject, ReturnContact::ApplicationRecord, ground)
            }),
            returnable: identity
                .returnable_memberships(subject)
                .into_iter()
                .filter_map(|returned| {
                    let account = identity.membership(&returned.membership)?;
                    let application = &account.application;
                    Some(ReturnableMembership {
                        application: application.to_string(),
                        ratahq_account: identity.is_ratahq_application(application),
                        linked: identity.is_linked_account(account),
                        membership: returned.membership,
                        holds: returned.holds,
                        names_held: returned.names_held,
                    })
                })
                .collect(),
            superseded_alone: identity.superseded_alone(subject),
            last_stopped: identity
                .person(subject)
                .and_then(|person| person.stopped_return())
                .cloned(),
        }
    }
}

/// One return after its approval, for the adjudicators only.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct IdentityReturnView {
    pub return_id: String,
    pub subject: String,
    /// `notice-due`, `waiting`, `ready`, `expired`, `stopped` or, for one that was completed or
    /// that was stopped before the last one, `ended`.
    pub state: String,
    /// All of it only while the return is open.
    #[serde(flatten)]
    pub open: Option<OpenReturnView>,
    /// How it was stopped, while it is the last one that was: by whom, and which adjudicators
    /// had been shown its objection code by then.
    pub stopped: Option<StoppedReturn>,
}

/// What an adjudicator gets who makes the notice of a return. History has it that they did.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct IdentityReturnNotice {
    #[serde(rename = "result")]
    pub receipt: ReturnNoticeMadeResult,
    /// For the notice. Whoever has it can stop this return.
    pub objection_code: ReturnObjectionCode,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct OpenReturnView {
    pub ground: ReturnGround,
    /// Who filed the return, while the proposal is kept.
    pub proposed_by_client_id: Option<String>,
    pub approved_by_client_id: String,
    /// The memberships that come back, each with the holds that end.
    pub memberships: BTreeMap<MembershipId, BTreeSet<ReturnHold>>,
    /// Nobody could be told, so the approval itself began the wait.
    pub approved_without_contact: bool,
    /// Who recorded that the person was told, and when. Nothing proves that the notice was sent.
    pub notice_recorded_by_client_id: Option<String>,
    pub notice_recorded_at_unix_seconds: Option<u64>,
    pub wait_until_unix_seconds: Option<u64>,
    pub use_until_unix_seconds: Option<u64>,
    pub overrules: Option<String>,
    /// The return cannot be completed any more: one person alone took a sign-in of this person
    /// away since the approval, or somebody signs in with the provider account it waits for.
    /// Stop it and approve another one.
    pub sign_in_taken: bool,
    /// The client ids of the adjudicators who were shown its objection code, each with the last
    /// time. Any of them can stop this return with it.
    pub code_shown_to: BTreeMap<String, u64>,
}

impl OpenReturnView {
    fn of(core: &ReadCore, open: &OpenReturn) -> Self {
        let recorded = match &open.wait_began {
            Some(WaitBegan::NoticeRecorded { by, at }) => Some((by.to_string(), *at)),
            _ => None,
        };
        let (notice_recorded_by_client_id, notice_recorded_at_unix_seconds) = recorded.unzip();
        Self {
            ground: open.ground,
            proposed_by_client_id: core
                .client_authority()
                .identity_proposals()
                .find(|proposal| proposal.proposal_id == open.return_id.as_str())
                .map(|proposal| proposal.proposer_client_id.clone()),
            approved_by_client_id: open.approved_by.to_string(),
            memberships: open
                .memberships
                .iter()
                .map(|(id, approved)| (id.clone(), approved.lifted.clone()))
                .collect(),
            approved_without_contact: open.wait_began == Some(WaitBegan::ApprovedWithoutContact),
            notice_recorded_by_client_id,
            notice_recorded_at_unix_seconds,
            wait_until_unix_seconds: open.wait_until,
            use_until_unix_seconds: open.use_until,
            overrules: open.overrules.as_ref().map(ToString::to_string),
            sign_in_taken: open.sign_in_taken || core.identity().request_is_in_use(&open.request),
            code_shown_to: open
                .code_shown_to
                .iter()
                .map(|(adjudicator, at)| (adjudicator.to_string(), *at))
                .collect(),
        }
    }
}

fn return_refused(refusal: ReturnRefusal) -> ServiceError {
    identity_refusal(IdentityError::ReturnRefused { refusal })
}

pub(crate) fn parse_return(value: &str) -> Result<ReturnId, ServiceError> {
    if !valid_proposal_id(value) {
        return malformed("a return id is 64 lowercase hexadecimal characters");
    }
    ReturnId::new(value).or_else(|_| malformed("a return id is not canonical"))
}

fn parse_memberships(values: &[String]) -> Result<BTreeSet<MembershipId>, ServiceError> {
    let mut memberships = BTreeSet::new();
    for value in values {
        if !memberships.insert(parse_membership(value)?) {
            return malformed("a return names one membership twice");
        }
    }
    Ok(memberships)
}

fn parse_membership(value: &str) -> Result<MembershipId, ServiceError> {
    MembershipId::new(value).or_else(|_| malformed("a membership is not canonical"))
}

/// Build the frozen payload from a syntactically checked command.
fn return_payload(command: &ProposeReturnCommand) -> Result<ReturnProposal, ServiceError> {
    if [
        command.memberships.len(),
        command.superseded.len(),
        command.lifted.len(),
    ]
    .into_iter()
    .any(|entries| entries > MAX_PROPOSAL_ENTRIES)
    {
        return refusal(
            "input-bound-exceeded",
            "a return names too many memberships",
        );
    }
    let mut lifted = BTreeMap::new();
    for (membership, holds) in &command.lifted {
        if holds.is_empty() {
            return malformed("a return names a membership without a hold to end");
        }
        lifted.insert(parse_membership(membership)?, holds.clone());
    }
    Ok(ReturnProposal {
        subject: parse_subject(&command.subject)?,
        memberships: parse_memberships(&command.memberships)?,
        superseded: parse_memberships(&command.superseded)?,
        lifted,
        contact: command.contact,
        person_check: command.person_check,
        overrules: command.overrules.as_deref().map(parse_return).transpose()?,
    })
}

/// The holds that end, as the register takes them.
fn lifted_pairs(proposal: &ReturnProposal) -> BTreeSet<(MembershipId, ReturnHold)> {
    proposal
        .lifted
        .iter()
        .flat_map(|(membership, holds)| holds.iter().map(|hold| (membership.clone(), *hold)))
        .collect()
}

impl ReadCore {
    fn read_request_code(&self, code: &str, now: u64) -> Result<ReturnCommitment, ServiceError> {
        self.custody()
            .return_codes()
            .read_request(code, now)
            .map_err(|refusal| ServiceError::ConsumerRefused {
                code: RETURN_REQUEST_CODE_MISMATCH,
                detail: match refusal {
                    RequestCodeRefusal::Invalid => "the request code is not valid",
                    RequestCodeRefusal::Expired => {
                        "the request code has expired; the person gets a new one the same way"
                    }
                }
                .to_owned(),
            })
    }

    /// Whether the removals list says that this return is over. A restored copy can hold its
    /// proposal undecided.
    fn return_is_listed(&self, return_id: &ReturnId) -> bool {
        self.returns_over
            .as_ref()
            .is_some_and(|over| over.contains(return_id))
    }

    pub(crate) fn prepare_propose_return(
        &self,
        presented_token: &str,
        command: ProposeReturnCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<ProposeReturnCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let adjudicator = self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        check_fields(&command.reason_class, &command.operator_principal)?;
        return_payload(&command)?;
        let key = command.idempotency_key.clone();
        prepared(
            adjudicator,
            IdentityProposalFiledResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    /// What an adjudicator sees of a person before they file or approve a return.
    pub(crate) fn identity_return_candidate(
        &self,
        presented_token: &str,
        subject: &str,
        now: u64,
    ) -> Result<IdentityReturnCandidateView, ServiceError> {
        self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        let subject = parse_subject(subject)?;
        if self.identity().person(&subject).is_none() {
            return Err(identity_refusal(IdentityError::UnknownSubject {
                subject: subject.to_string(),
            }));
        }
        Ok(IdentityReturnCandidateView {
            account: IdentityReturnCandidate::of(self, &subject),
            open_proposal_id: self
                .open_return_proposal(&subject, now)
                .map(|open| open.proposal_id.clone()),
            open_return_id: self
                .identity()
                .open_return(&subject)
                .map(|open| open.return_id.clone()),
        })
    }

    fn open_return_proposal(
        &self,
        subject: &ratahq_engine::SubjectId,
        now: u64,
    ) -> Option<&StoredIdentityProposal> {
        self.client_authority().identity_proposals().find(|open| {
            open.is_open_at(now)
                && matches!(&open.payload, IdentityProposalPayload::Return(other)
                    if &other.subject == subject)
        })
    }

    /// One approved return, without its objection code.
    pub(crate) fn identity_return_view(
        &self,
        presented_token: &str,
        return_id: &str,
        now: u64,
    ) -> Result<IdentityReturnView, ServiceError> {
        self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        let return_id = parse_return(return_id)?;
        let identity = self.identity();
        let subject =
            identity
                .person_of_return(&return_id)
                .ok_or_else(|| ServiceError::ConsumerRefused {
                    code: "identity-proposal-unknown",
                    detail: "no return with that id was approved".to_owned(),
                })?;
        let status = identity
            .return_status(subject, now)
            .filter(|status| status.return_id == return_id);
        Ok(IdentityReturnView {
            return_id: return_id.to_string(),
            subject: subject.to_string(),
            state: status
                .map_or("ended", |status| status.state.as_token())
                .to_owned(),
            open: identity
                .open_return_by_id(&return_id)
                .map(|(_, open)| OpenReturnView::of(self, open)),
            stopped: identity
                .person(subject)
                .and_then(|person| person.stopped_return())
                .filter(|stopped| stopped.return_id == return_id)
                .cloned(),
        })
    }

    /// The code that stops this return, proved to do so: no return is approved without one.
    pub(crate) fn objection_code(
        &self,
        return_id: &ReturnId,
    ) -> Result<ReturnObjectionCode, ServiceError> {
        let codes = self.custody().return_codes();
        codes
            .objection_code(return_id)
            .filter(|code| codes.read_objection(code.expose()).as_ref() == Some(return_id))
            .ok_or_else(|| return_refused(ReturnRefusal::NotEligible))
    }

    /// One step of an adjudicator with an approved return.
    pub(crate) fn prepare_return_decision<T: ConsumerOperationResult>(
        &self,
        presented_token: &str,
        command: DecideReturnCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<DecideReturnCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let adjudicator = self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        check_fields(&command.reason_class, &command.operator_principal)?;
        parse_return(&command.return_id)?;
        let key = command.idempotency_key.clone();
        prepared(adjudicator, T::OPERATION_KIND, command, &key)
    }

    /// The objection to `return_id` by whoever has its code. It is told where the client that
    /// approved the return is registered.
    pub(crate) fn prepare_return_objection(
        &self,
        return_id: &ReturnId,
        approved_by: &str,
    ) -> Result<PreparedConsumerOperation<ReturnId>, ServiceError> {
        let approver = self.client_authority().registration(approved_by);
        let workload = AuthorizedWorkload {
            client_id: SUBJECT_ACTOR_CLIENT_ID.to_owned(),
            workload_id: SUBJECT_ACTOR_CLIENT_ID.to_owned(),
            application_id: approver.map_or(SUBJECT_ACTOR_CLIENT_ID.to_owned(), |approver| {
                approver.application_id.clone()
            }),
            tenant_id: approver.map_or(SUBJECT_ACTOR_CLIENT_ID.to_owned(), |approver| {
                approver.tenant_id.clone()
            }),
            environment: "subject".to_owned(),
            audience: "subject".to_owned(),
            purpose: "return".to_owned(),
            scope: "subject".to_owned(),
        };
        Ok(PreparedConsumerOperation {
            intent: ConsumerOperationIntent::new(
                workload,
                ReturnObjectedResult::OPERATION_KIND,
                return_id.as_str(),
                fingerprint(return_id)?,
            ),
            command: return_id.clone(),
            replay_fingerprint: None,
        })
    }
}

impl RataHqService {
    pub(crate) fn propose_identity_return(
        &mut self,
        prepared: PreparedConsumerOperation<ProposeReturnCommand>,
        now: u64,
    ) -> Result<OperationView<IdentityProposalFiledResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let payload = return_payload(&command)?;
        let request = self.core.read_request_code(&command.request_code, now)?;
        let return_id = parse_return(&intent.operation_id)?;
        if self.core.return_is_listed(&return_id) {
            return Err(return_refused(ReturnRefusal::IdUsed));
        }
        if let Some(open) = self.identity().open_return(&payload.subject) {
            return Err(ServiceError::ConsumerRefused {
                code: "identity-transition-refused",
                detail: format!(
                    "a return of this person is already open: {}",
                    open.return_id
                ),
            });
        }
        let proposer = ActorRef::new(intent.workload.client_id.clone())?;
        self.identity()
            .check_return_proposal(
                &ReturnApproval {
                    return_id: &return_id,
                    subject: &payload.subject,
                    request: &request,
                    confirmed_request: &request,
                    memberships: &payload.memberships,
                    superseded: &payload.superseded,
                    lifted: &lifted_pairs(&payload),
                    contact: payload.contact,
                    proposer: &proposer,
                    proposer_reason_class: &command.reason_class,
                    proposer_check: payload.person_check,
                    approver_check: None,
                    overrules: payload.overrules.as_ref(),
                },
                now,
            )
            .map_err(identity_refusal)?;
        if let Some(open) = self.core.open_return_proposal(&payload.subject, now) {
            return Err(ServiceError::ConsumerRefused {
                code: "identity-transition-refused",
                detail: format!(
                    "an open proposal already names this person: {}",
                    open.proposal_id
                ),
            });
        }
        self.file_identity_proposal(
            intent,
            IdentityProposalPayload::Return(payload),
            Some(request),
            &command.reason_class,
            &command.operator_principal,
            command.created_at_unix_seconds,
            now,
        )
    }

    /// Approve the return `proposal` as `approver`, who presents what the person gave them.
    /// The register records the dual control itself.
    pub(super) fn approve_proposed_return(
        &mut self,
        approver: &AuthorizedWorkload,
        proposal: &StoredIdentityProposal,
        payload: &ReturnProposal,
        confirmation: Option<&ReturnConfirmation>,
        reason_class: &str,
        now: u64,
    ) -> Result<(), ServiceError> {
        let Some(confirmation) = confirmation else {
            return refusal(
                RETURN_REQUEST_CODE_MISMATCH,
                "the approver of a return presents the request code the person gave them",
            );
        };
        let confirmed = self
            .core
            .read_request_code(&confirmation.request_code, now)?;
        let request =
            proposal
                .request
                .as_ref()
                .ok_or_else(|| ServiceError::DurableStateUnreadable {
                    detail: "a sealed return proposal names no request".to_owned(),
                })?;
        let return_id = parse_return(&proposal.proposal_id)?;
        if self.core.return_is_listed(&return_id) {
            return Err(return_refused(ReturnRefusal::IdUsed));
        }
        self.core.objection_code(&return_id)?;
        let proposer = ActorRef::new(proposal.proposer_client_id.clone())?;
        let (capability, identity) = self.identity_adjudication(approver)?;
        identity
            .approve_return(
                &capability,
                ReturnApproval {
                    return_id: &return_id,
                    subject: &payload.subject,
                    request,
                    confirmed_request: &confirmed,
                    memberships: &payload.memberships,
                    superseded: &payload.superseded,
                    lifted: &lifted_pairs(payload),
                    contact: payload.contact,
                    proposer: &proposer,
                    proposer_reason_class: &proposal.proposer_reason_class,
                    proposer_check: payload.person_check,
                    approver_check: confirmation.person_check,
                    overrules: payload.overrules.as_ref(),
                },
                reason_class,
                now,
            )
            .map_err(|error| match error {
                IdentityError::RecoveryAdjudicatorConflict => ServiceError::ConsumerRefused {
                    code: "identity-recovery-adjudicator-conflict",
                    detail: "this adjudicator recorded the compromise or ended access of this \
                             person"
                        .to_owned(),
                },
                error => identity_refusal(error),
            })
    }

    /// Record that this adjudicator makes the notice.
    pub(crate) fn make_identity_return_notice(
        &mut self,
        prepared: PreparedConsumerOperation<DecideReturnCommand>,
        now: u64,
    ) -> Result<OperationView<ReturnNoticeMadeResult>, ServiceError> {
        self.decide_return(
            prepared,
            now,
            |identity, capability, subject, return_id, _| {
                identity.make_return_notice(capability, subject, return_id, now)
            },
            ReturnNoticeMadeResult,
        )
    }

    /// Record that the person was told. The wait starts now.
    pub(crate) fn record_identity_return_notice(
        &mut self,
        prepared: PreparedConsumerOperation<DecideReturnCommand>,
        now: u64,
    ) -> Result<OperationView<ReturnNoticeRecordedResult>, ServiceError> {
        self.decide_return(
            prepared,
            now,
            |identity, capability, subject, return_id, _| {
                identity.record_return_notice(capability, subject, return_id, now)
            },
            ReturnNoticeRecordedResult,
        )
    }

    /// Stop an open return as one adjudicator.
    pub(crate) fn stop_identity_return(
        &mut self,
        prepared: PreparedConsumerOperation<DecideReturnCommand>,
        now: u64,
    ) -> Result<OperationView<ReturnStoppedResult>, ServiceError> {
        self.decide_return(
            prepared,
            now,
            |identity, capability, subject, return_id, reason_class| {
                identity.stop_return(capability, subject, return_id, reason_class, now)
            },
            ReturnStoppedResult,
        )
    }

    fn decide_return<T: ConsumerOperationResult + Serialize>(
        &mut self,
        prepared: PreparedConsumerOperation<DecideReturnCommand>,
        now: u64,
        step: impl FnOnce(
            &mut IdentityRegister,
            &RoleCapability,
            &ratahq_engine::SubjectId,
            &ReturnId,
            &str,
        ) -> Result<(), IdentityError>,
        result: impl FnOnce(IdentityReturnOutcome) -> T,
    ) -> Result<OperationView<T>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let return_id = parse_return(&command.return_id)?;
        let subject = self
            .identity()
            .open_return_by_id(&return_id)
            .map(|(subject, _)| subject.clone())
            .ok_or_else(|| return_refused(ReturnRefusal::NotOpen))?;
        let (capability, identity) = self.identity_adjudication(&intent.workload)?;
        step(
            identity,
            &capability,
            &subject,
            &return_id,
            &command.reason_class,
        )
        .map_err(identity_refusal)?;
        let status = self
            .identity()
            .return_status(&subject, now)
            .filter(|status| status.return_id == return_id)
            .ok_or_else(|| return_refused(ReturnRefusal::NotOpen))?;
        let outcome = IdentityReturnOutcome {
            operation_id: intent.operation_id.clone(),
            return_id: return_id.to_string(),
            subject: subject.to_string(),
            state: status.state.as_token().to_owned(),
            wait_until_unix_seconds: status.wait_until,
            use_until_unix_seconds: status.use_until,
            reason_class: command.reason_class,
            adjudicator_client_id: intent.workload.client_id.clone(),
            operator_principal: command.operator_principal,
        };
        store_view(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            result(outcome),
        )
    }

    /// Stop the return whose objection code was presented and checked.
    pub(crate) fn object_to_return(
        &mut self,
        prepared: PreparedConsumerOperation<ReturnId>,
        approved_by_client_id: String,
        now: u64,
    ) -> Result<OperationView<ReturnObjectedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command: return_id,
            intent,
            ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        self.object_to_open_return(&return_id, now)?;
        let result = ReturnObjectedResult {
            operation_id: intent.operation_id.clone(),
            return_id: return_id.to_string(),
            approved_by_client_id,
        };
        store_view(self, intent, now, now, result)
    }
}
