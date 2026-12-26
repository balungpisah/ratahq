//! Identity adjudication commands for the separately accountable adjudicator principal.
//!
//! Phase A of `docs/plans/identity-adjudication-api.md`: open and close a resolution case,
//! canonicalize a provisional person, and read one person's identity state. Every command
//! authorizes the `identity-adjudication` scope, which only a startup-installed adjudicator
//! client holds; the service then mints the identity-adjudicator role itself. No request field
//! names a role. Authority rules live in `knowledge/governance/decision-rights.md` and
//! `knowledge/architecture/identity-context-and-external-account-binding.md`.
//!
//! `subject` is always the canonical person identifier. A consumer membership handle is never
//! resolved here, so presenting one names no person.

use ratahq_contract::case_embeds_subject;
use ratahq_engine::{OperatorPrincipal, SubjectId};
use ratahq_identity::{
    DuplicateRiskDecision, IdentityError, PersonRecord, ReturnRefusal, UncertaintyState,
    domain::ResolutionCaseId,
};
use serde::{Deserialize, Serialize};

use super::{
    ADJUDICATION_SCOPE, AffectedHistoryScope, ConsumerOperationResult, OperationHistoryDescriptor,
    OperationView, PreparedConsumerOperation,
    operation::{
        ConsumerOperationIntent, check_command, consumer_refusal, fingerprint, store_view,
    },
};
use crate::{
    client_auth::AuthorizedWorkload,
    error::ServiceError,
    service::{RataHqService, ReadCore},
};

/// Upper bound of the mandatory `reason_class` category.
pub const MAX_REASON_CLASS_BYTES: usize = 64;

/// Open a suspected-duplicate or contested case against one canonical person.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OpenResolutionCaseCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub subject: String,
    pub case: String,
    pub decision: DuplicateRiskDecision,
    pub reason_class: String,
    /// Service operator principal, filled by the persistence layer from its own configuration
    /// and never from the HTTP request.
    pub operator_principal: String,
}

/// Close the person's open case (dismiss or settle). The person returns to `settled`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CloseResolutionCaseCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub subject: String,
    pub case: String,
    pub reason_class: String,
    pub operator_principal: String,
}

/// Adjudicate a provisional person as canonical after duplicate review.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalizePersonCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub subject: String,
    pub reason_class: String,
    pub operator_principal: String,
}

macro_rules! with_operator_principal {
    ($($command:ty),+) => {$(
        impl $command {
            pub fn with_operator_principal(mut self, operator_principal: String) -> Self {
                self.operator_principal = operator_principal;
                self
            }
        }
    )+};
}

/// Record a compromise of one person's control (Phase B): control becomes `compromised`, every
/// membership is suspended and every binding quarantined. Narrowing only; recovery is not
/// exposed here because it must begin with the subject's own authenticated ceremony.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompromisePersonCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub subject: String,
    pub reason_class: String,
    pub operator_principal: String,
}

/// Complete a person's begun recovery (P4): after its quarantine, uncontested, by an
/// adjudicator who did not record the compromise it answers.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompleteRecoveryCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub subject: String,
    pub reason_class: String,
    pub operator_principal: String,
}

with_operator_principal!(
    OpenResolutionCaseCommand,
    CloseResolutionCaseCommand,
    CanonicalizePersonCommand,
    CompromisePersonCommand,
    CompleteRecoveryCommand
);

/// The durable result of one adjudication write: who adjudicated, under which operator and
/// reason, and the person's identity state immediately after the command.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityAdjudicationOutcome {
    pub operation_id: String,
    pub subject: String,
    /// The case the command named, if it named one.
    pub case: Option<String>,
    pub disposition: String,
    pub control: String,
    pub resolution: String,
    pub open_case: Option<String>,
    pub person_epoch: u64,
    pub reason_class: String,
    pub adjudicator_client_id: String,
    pub operator_principal: String,
}

macro_rules! adjudication_result {
    ($(#[$doc:meta])* $name:ident, $kind:literal, $event:ident, $state:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
        #[serde(transparent)]
        pub struct $name(pub IdentityAdjudicationOutcome);

        impl ConsumerOperationResult for $name {
            const OPERATION_KIND: &'static str = $kind;

            // The canonical subject never enters business history: tenant management reads
            // that history, and only the adjudicator may see canonical person ids. The target
            // is the operation itself; the case id is the adjudicator-chosen reference.
            fn history_descriptor(&self) -> OperationHistoryDescriptor {
                OperationHistoryDescriptor {
                    kind: ratahq_store::BusinessEventKind::$event,
                    target_id: None,
                    target_secondary_id: self.0.case.clone(),
                    state: $state,
                    epoch: Some(self.0.person_epoch),
                    affected_scope: AffectedHistoryScope::CallerWorkload,
                }
            }

            fn history_adjudication(&self) -> Option<super::history::AdjudicationSummary> {
                Some(super::history::AdjudicationSummary {
                    reason_class: self.0.reason_class.clone(),
                    adjudicator_client_id: self.0.adjudicator_client_id.clone(),
                    proposer: None,
                })
            }
        }
    };
}

adjudication_result!(
    /// A resolution case was opened.
    ResolutionCaseOpenedResult,
    "identity-resolution-case-open",
    IdentityCaseOpened,
    "opened"
);
adjudication_result!(
    /// A resolution case was closed.
    ResolutionCaseClosedResult,
    "identity-resolution-case-close",
    IdentityCaseClosed,
    "closed"
);
adjudication_result!(
    /// A provisional person was adjudicated canonical.
    PersonCanonicalizedResult,
    "identity-person-canonicalize",
    IdentityPersonCanonicalized,
    "canonical"
);
adjudication_result!(
    /// A person's control was recorded as compromised.
    PersonCompromisedResult,
    "identity-person-compromise",
    IdentityPersonCompromised,
    "compromised"
);
adjudication_result!(
    /// A person's begun recovery was completed: control is current again.
    RecoveryCompletedResult,
    "identity-recovery-complete",
    IdentityRecoveryCompleted,
    "controlled"
);

/// One person's identity state as the adjudicator sees it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityPersonState {
    pub subject: String,
    pub disposition: String,
    pub control: String,
    pub resolution: String,
    /// The explicit uncertainty state; `None` means a settled non-provisional record.
    pub uncertainty: Option<String>,
    pub open_case: Option<String>,
    pub person_epoch: u64,
    pub participation_epoch_status: String,
    /// Sign-ins that the person had removed and that open an account of theirs again, because the
    /// service was restored from an older backup and nothing else opens that account.
    pub removed_sign_ins_open: u64,
}

impl IdentityPersonState {
    fn of(register: &ratahq_identity::IdentityRegister, person: &PersonRecord) -> Self {
        Self {
            subject: person.subject().as_str().to_owned(),
            disposition: person.disposition().as_token().to_owned(),
            control: person.control().as_token().to_owned(),
            resolution: person.resolution().as_token().to_owned(),
            uncertainty: person.uncertainty().map(|state| {
                match state {
                    UncertaintyState::Provisional => "provisional",
                    UncertaintyState::SuspectedDuplicate => "suspected-duplicate",
                    UncertaintyState::Contested => "contested",
                }
                .to_owned()
            }),
            open_case: person.resolution().case().map(ToString::to_string),
            person_epoch: person.person_epoch(),
            participation_epoch_status: person.participation().status().as_token().to_owned(),
            removed_sign_ins_open: register.removed_sign_ins_open_of(person.subject()) as u64,
        }
    }
}

/// The adjudicator did not get a request code from the person that fits: a wrong one, one that
/// has expired, or not the one the other adjudicator got.
pub(crate) const RETURN_REQUEST_CODE_MISMATCH: &str = "identity-return-request-code-mismatch";

/// The public problem code for an identity refusal, if it has one. Unlisted identity errors
/// stay the opaque `request-refused`.
pub fn identity_problem_code(error: &IdentityError) -> Option<&'static str> {
    match error {
        IdentityError::UnknownSubject { .. } => Some("identity-subject-unknown"),
        IdentityError::ResolutionCaseOpen { .. } => Some("identity-case-already-open"),
        IdentityError::ResolutionCaseAbsent { .. } => Some("identity-case-absent"),
        IdentityError::AuthorityInsufficient { .. } => Some("identity-authority-insufficient"),
        IdentityError::RecoveryQuarantineActive => Some("subject-recovery-quarantine-active"),
        IdentityError::RecoveryContested => Some("subject-recovery-contested"),
        IdentityError::RecoveryAdjudicatorConflict => {
            Some("identity-recovery-adjudicator-conflict")
        }
        IdentityError::RecoveryRefused { .. }
        | IdentityError::ControlNotCurrent { .. }
        | IdentityError::InvalidMembershipTransition { .. }
        | IdentityError::InvalidBindingTransition { .. }
        | IdentityError::ProductSignInEnded { .. }
        | IdentityError::SplitDepartureUndecided
        | IdentityError::PersonStandsNoMore { .. }
        | IdentityError::MergeCaseRefused { .. }
        | IdentityError::SplitAssignmentIncomplete { .. }
        | IdentityError::SplitAssignmentForeign { .. }
        | IdentityError::ClaimLaunderingRefused { .. } => Some("identity-transition-refused"),
        IdentityError::ReturnRefused { refusal } => Some(match refusal {
            ReturnRefusal::NotEligible | ReturnRefusal::SignInWorks => {
                "identity-return-not-eligible"
            }
            ReturnRefusal::RequestMismatch => RETURN_REQUEST_CODE_MISMATCH,
            ReturnRefusal::Cooldown => "identity-return-cooldown",
            ReturnRefusal::NotOpen => "identity-return-closed",
            ReturnRefusal::Expired => "identity-return-expired",
            ReturnRefusal::NoticeNotMade | ReturnRefusal::NoticeDue => {
                "identity-return-notice-required"
            }
            _ => "identity-transition-refused",
        }),
        _ => None,
    }
}

/// Fixed, identifier-free detail for a coded identity refusal. Error text can carry canonical
/// identifiers, so it never reaches a problem body.
fn identity_refusal_detail(code: &str) -> &'static str {
    match code {
        "identity-subject-unknown" => "the named person is unknown",
        "identity-case-already-open" => "the person already has an open resolution case",
        "identity-case-absent" => "the named case is not the person's open resolution case",
        "identity-authority-insufficient" => "the caller lacks identity adjudication authority",
        "subject-recovery-quarantine-active" => "the recovery quarantine has not ended",
        "subject-recovery-contested" => "the recovery was contested and cannot complete",
        "identity-recovery-adjudicator-conflict" => {
            "this adjudicator recorded the compromise this recovery answers"
        }
        _ => "the identity transition is refused in the person's current state",
    }
}

/// Convert one register refusal to its public code, or keep it opaque.
pub(crate) fn identity_refusal(error: IdentityError) -> ServiceError {
    match identity_problem_code(&error) {
        Some(code) => ServiceError::ConsumerRefused {
            code,
            detail: match error {
                // Only adjudicators, who named these people themselves, can cause either.
                IdentityError::SplitDepartureUndecided
                | IdentityError::PersonStandsNoMore { .. } => error.to_string(),
                // Fixed texts, each of which names what an adjudicator can do about it.
                IdentityError::ReturnRefused { refusal } => refusal.to_string(),
                _ => identity_refusal_detail(code).to_owned(),
            },
        },
        None => ServiceError::Identity(error),
    }
}

/// A syntactically invalid path coordinate names nothing: it is a malformed request, never an
/// unknown person or an absent case.
fn parse_subject(subject: &str) -> Result<SubjectId, ServiceError> {
    SubjectId::new(subject).map_err(|_| ServiceError::ConsumerRefused {
        code: "malformed-request",
        detail: "subject is not a canonical person identifier".to_owned(),
    })
}

fn parse_case(case: &str) -> Result<ResolutionCaseId, ServiceError> {
    ResolutionCaseId::new(case).map_err(|_| ServiceError::ConsumerRefused {
        code: "malformed-request",
        detail: "case is not a canonical resolution case identifier".to_owned(),
    })
}

/// `reason_class` is a bounded category token, never free text.
pub fn valid_reason_class(reason_class: &str) -> bool {
    reason_class.len() <= MAX_REASON_CLASS_BYTES
        && ratahq_contract::valid_consumer_identifier(reason_class)
}

fn check_adjudication_fields(reason_class: &str, operator: &str) -> Result<(), ServiceError> {
    if !valid_reason_class(reason_class) {
        return consumer_refusal(
            "malformed-request",
            "reason_class must be a bounded category identifier",
        );
    }
    if OperatorPrincipal::new(operator).is_err() {
        return Err(ServiceError::StartRefused {
            detail: "service operator principal is not configured".to_owned(),
        });
    }
    Ok(())
}

fn prepared<C: Serialize>(
    adjudicator: AuthorizedWorkload,
    kind: &str,
    command: C,
    idempotency_key: &str,
) -> Result<PreparedConsumerOperation<C>, ServiceError> {
    let intent =
        ConsumerOperationIntent::new(adjudicator, kind, idempotency_key, fingerprint(&command)?);
    Ok(PreparedConsumerOperation {
        command,
        intent,
        replay_fingerprint: None,
    })
}

impl ReadCore {
    pub(crate) fn prepare_open_resolution_case(
        &self,
        presented_token: &str,
        command: OpenResolutionCaseCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<OpenResolutionCaseCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let adjudicator = self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        check_adjudication_fields(&command.reason_class, &command.operator_principal)?;
        parse_subject(&command.subject)?;
        parse_case(&command.case)?;
        // Case ids appear in tenant management history, which never sees canonical person
        // ids, so a new case id must be opaque: it may not equal or embed the subject id.
        if case_embeds_subject(&command.case, &command.subject) {
            return consumer_refusal(
                "malformed-request",
                "a resolution case id must be opaque and must not embed the subject id",
            );
        }
        let key = command.idempotency_key.clone();
        prepared(
            adjudicator,
            ResolutionCaseOpenedResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    pub(crate) fn prepare_close_resolution_case(
        &self,
        presented_token: &str,
        command: CloseResolutionCaseCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<CloseResolutionCaseCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let adjudicator = self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        check_adjudication_fields(&command.reason_class, &command.operator_principal)?;
        parse_subject(&command.subject)?;
        parse_case(&command.case)?;
        let key = command.idempotency_key.clone();
        prepared(
            adjudicator,
            ResolutionCaseClosedResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    pub(crate) fn prepare_canonicalize_person(
        &self,
        presented_token: &str,
        command: CanonicalizePersonCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<CanonicalizePersonCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let adjudicator = self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        check_adjudication_fields(&command.reason_class, &command.operator_principal)?;
        parse_subject(&command.subject)?;
        let key = command.idempotency_key.clone();
        prepared(
            adjudicator,
            PersonCanonicalizedResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    pub(crate) fn prepare_compromise_person(
        &self,
        presented_token: &str,
        command: CompromisePersonCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<CompromisePersonCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let adjudicator = self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        check_adjudication_fields(&command.reason_class, &command.operator_principal)?;
        parse_subject(&command.subject)?;
        let key = command.idempotency_key.clone();
        prepared(
            adjudicator,
            PersonCompromisedResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    pub(crate) fn prepare_complete_recovery(
        &self,
        presented_token: &str,
        command: CompleteRecoveryCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<CompleteRecoveryCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let adjudicator = self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        check_adjudication_fields(&command.reason_class, &command.operator_principal)?;
        parse_subject(&command.subject)?;
        let key = command.idempotency_key.clone();
        prepared(
            adjudicator,
            RecoveryCompletedResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    /// Read one canonical person's identity state. Adjudicator scope only; a consumer
    /// membership handle names no person here.
    pub(crate) fn identity_person_state(
        &self,
        presented_token: &str,
        subject: &str,
        now: u64,
    ) -> Result<IdentityPersonState, ServiceError> {
        self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        let subject = parse_subject(subject)?;
        self.identity()
            .person(&subject)
            .map(|person| IdentityPersonState::of(self.identity(), person))
            .ok_or_else(|| {
                identity_refusal(IdentityError::UnknownSubject {
                    subject: subject.to_string(),
                })
            })
    }
}

impl RataHqService {
    fn adjudication_outcome(
        &self,
        intent: &ConsumerOperationIntent,
        subject: &SubjectId,
        case: Option<&ResolutionCaseId>,
        reason_class: &str,
        operator_principal: &str,
    ) -> Result<IdentityAdjudicationOutcome, ServiceError> {
        let person = self.identity().person(subject).ok_or_else(|| {
            identity_refusal(IdentityError::UnknownSubject {
                subject: subject.to_string(),
            })
        })?;
        let state = IdentityPersonState::of(self.identity(), person);
        Ok(IdentityAdjudicationOutcome {
            operation_id: intent.operation_id.clone(),
            subject: state.subject,
            case: case.map(ToString::to_string),
            disposition: state.disposition,
            control: state.control,
            resolution: state.resolution,
            open_case: state.open_case,
            person_epoch: state.person_epoch,
            reason_class: reason_class.to_owned(),
            adjudicator_client_id: intent.workload.client_id.clone(),
            operator_principal: operator_principal.to_owned(),
        })
    }

    pub(crate) fn open_identity_resolution_case(
        &mut self,
        prepared: PreparedConsumerOperation<OpenResolutionCaseCommand>,
        now: u64,
    ) -> Result<OperationView<ResolutionCaseOpenedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let subject = parse_subject(&command.subject)?;
        let case = parse_case(&command.case)?;
        let (capability, identity) = self.identity_adjudication(&intent.workload)?;
        identity
            .open_resolution_case(
                &capability,
                &subject,
                case.clone(),
                command.decision,
                &command.reason_class,
            )
            .map_err(identity_refusal)?;
        let result = ResolutionCaseOpenedResult(self.adjudication_outcome(
            &intent,
            &subject,
            Some(&case),
            &command.reason_class,
            &command.operator_principal,
        )?);
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    pub(crate) fn close_identity_resolution_case(
        &mut self,
        prepared: PreparedConsumerOperation<CloseResolutionCaseCommand>,
        now: u64,
    ) -> Result<OperationView<ResolutionCaseClosedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let subject = parse_subject(&command.subject)?;
        let case = parse_case(&command.case)?;
        let (capability, identity) = self.identity_adjudication(&intent.workload)?;
        identity
            .close_resolution_case(&capability, &subject, &case, &command.reason_class)
            .map_err(identity_refusal)?;
        let result = ResolutionCaseClosedResult(self.adjudication_outcome(
            &intent,
            &subject,
            Some(&case),
            &command.reason_class,
            &command.operator_principal,
        )?);
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    pub(crate) fn canonicalize_identity_person(
        &mut self,
        prepared: PreparedConsumerOperation<CanonicalizePersonCommand>,
        now: u64,
    ) -> Result<OperationView<PersonCanonicalizedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let subject = parse_subject(&command.subject)?;
        let (capability, identity) = self.identity_adjudication(&intent.workload)?;
        identity
            .canonicalize_person(&capability, &subject, &command.reason_class)
            .map_err(identity_refusal)?;
        let result = PersonCanonicalizedResult(self.adjudication_outcome(
            &intent,
            &subject,
            None,
            &command.reason_class,
            &command.operator_principal,
        )?);
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    pub(crate) fn compromise_identity_person(
        &mut self,
        prepared: PreparedConsumerOperation<CompromisePersonCommand>,
        now: u64,
    ) -> Result<OperationView<PersonCompromisedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let subject = parse_subject(&command.subject)?;
        // The register refuses a second compromise (`ControlNotCurrent`), which maps to
        // `identity-transition-refused`.
        let (capability, identity) = self.identity_adjudication(&intent.workload)?;
        identity
            .record_compromise(&capability, &subject, &command.reason_class)
            .map_err(identity_refusal)?;
        let result = PersonCompromisedResult(self.adjudication_outcome(
            &intent,
            &subject,
            None,
            &command.reason_class,
            &command.operator_principal,
        )?);
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    pub(crate) fn complete_identity_recovery(
        &mut self,
        prepared: PreparedConsumerOperation<CompleteRecoveryCommand>,
        now: u64,
    ) -> Result<OperationView<RecoveryCompletedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let subject = parse_subject(&command.subject)?;
        let (capability, identity) = self.identity_adjudication(&intent.workload)?;
        identity
            .complete_recovery(&capability, &subject, now)
            .map_err(identity_refusal)?;
        let result = RecoveryCompletedResult(self.adjudication_outcome(
            &intent,
            &subject,
            None,
            &command.reason_class,
            &command.operator_principal,
        )?);
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }
}
