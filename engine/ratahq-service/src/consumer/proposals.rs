//! Phase C of `docs/plans/identity-adjudication-api.md`: dual-control merge and split.
//!
//! One adjudicator files a proposal with a frozen payload. A second, distinct, currently
//! enabled adjudicator approves it. The same command records both decisions and applies the
//! payload through `merge_persons_with_id` or `split_merge_at`. The proposer may withdraw it.
//! Any other adjudicator may refuse it. Proposals expire
//! after [`crate::client_auth::IDENTITY_PROPOSAL_TTL_SECONDS`].
//!
//! Authority rules: `knowledge/governance/decision-rights.md` and
//! `knowledge/architecture/identity-context-and-external-account-binding.md` (merge and split
//! need a separately accountable, independent adjudicator).

use std::collections::{BTreeMap, BTreeSet};

use ratahq_contract::case_embeds_subject;
use ratahq_engine::{OperatorPrincipal, SubjectId};
use ratahq_identity::{
    DualControlApproval, IdentityError, MergeAuthorization, MergeRecord, SplitAssignment,
    SplitAuthorization,
    domain::{ActorRef, BindingId, MembershipId, ResolutionCaseId},
};
use serde::{Deserialize, Serialize};

use super::{
    ADJUDICATION_SCOPE, AffectedHistoryScope, ConsumerOperationResult, OperationHistoryDescriptor,
    OperationView, PreparedConsumerOperation,
    adjudication::{identity_refusal, valid_reason_class},
    history::AdjudicationSummary,
    operation::{
        ConsumerOperationIntent, check_command, consumer_refusal, fingerprint, store_view,
    },
};
use crate::{
    client_auth::{
        IDENTITY_PROPOSAL_TTL_SECONDS, IdentityProposalOutcome, IdentityProposalPayload,
        StoredIdentityProposal, StoredIdentityProposalDecision,
    },
    error::ServiceError,
    service::{RataHqService, ReadCore},
};

/// Upper bound on bindings a merge may name for rebinding, and on split assignments.
pub const MAX_PROPOSAL_ENTRIES: usize = 256;

/// File a merge proposal: `duplicate` is merged into `continuing` under the duplicate's open
/// resolution `case`; `rebind` names the bindings individually authorized to be rebound.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProposeMergeCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub case: String,
    pub continuing: String,
    pub duplicate: String,
    pub rebind: Vec<String>,
    pub reason_class: String,
    pub operator_principal: String,
}

/// File a split proposal repairing the erroneous merge `merge_case`. Every membership the
/// merge recorded must be assigned; the register re-checks that at approval.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProposeSplitCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub case: String,
    pub merge_case: String,
    pub assignments: BTreeMap<String, SplitAssignment>,
    pub reason_class: String,
    pub operator_principal: String,
}

/// Which decision a [`DecideProposalCommand`] makes.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProposalDecision {
    Approve,
    Withdraw,
    Refuse,
}

/// Approve, withdraw or refuse one proposal. `kind` is the route's proposal kind (`merge` or
/// `split`); a proposal of the other kind is unknown on that route.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecideProposalCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub kind: String,
    pub proposal_id: String,
    pub decision: ProposalDecision,
    pub reason_class: String,
    /// Optional `sha256:` digest of the payload the decider reviewed. When present it must
    /// equal the proposal's frozen digest, so a decision binds to exactly what was read.
    pub expected_payload_digest: Option<String>,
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

with_operator_principal!(
    ProposeMergeCommand,
    ProposeSplitCommand,
    DecideProposalCommand
);

/// One proposal as the adjudicators see it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityProposalView {
    pub proposal_id: String,
    pub kind: String,
    pub case: String,
    /// `pending`, `approved`, `withdrawn`, `refused` or `expired`.
    pub state: String,
    pub payload: IdentityProposalPayload,
    pub payload_digest: String,
    pub proposer_client_id: String,
    pub proposer_reason_class: String,
    pub created_at_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
    pub decided_by_client_id: Option<String>,
    pub decision_reason_class: Option<String>,
    pub decided_at_unix_seconds: Option<u64>,
    /// The people a split separates again, also where an ambiguous assignment does. Its approval leaves each of them without any
    /// sign-in, and nothing they or an application can do gives one back.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub left_without_sign_in: BTreeSet<SubjectId>,
    /// The person a merge took in whom its split gives no account back, because it neither
    /// assigns anything to them nor separates them. A merge is split only once, so its approval is final for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_restored: Option<SubjectId>,
    /// The sign-ins a merge leaves out, because a completed return closed them for one of the
    /// two people. The merge goes ahead without them and they stay closed.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub sign_ins_left_out: BTreeSet<BindingId>,
    /// The people in the merge that a split repairs who came back by a completed return since it.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub returned_since_merge: BTreeSet<SubjectId>,
    /// The sign-ins a split gives back: its merge closed them only because the other person had
    /// linked an account there.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub sign_ins_given_back: BTreeSet<BindingId>,
    /// The memberships a split assigns whose application's own sign-in stays ended because of a
    /// link. Whoever signed in there before it stays out, also where the assignment is ambiguous.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub kept_closed_by_link: BTreeSet<MembershipId>,
}

impl IdentityProposalView {
    fn of(proposal: &StoredIdentityProposal, core: &ReadCore, now: u64) -> Self {
        let identity = core.identity();
        let departures = core.split_departures();
        let decision = proposal.decision.as_ref();
        let mut sign_ins_left_out = BTreeSet::new();
        let mut returned_since_merge = BTreeSet::new();
        let mut sign_ins_given_back = BTreeSet::new();
        let mut kept_closed_by_link = BTreeSet::new();
        let (left_without_sign_in, not_restored) = match &proposal.payload {
            IdentityProposalPayload::Merge(merge) => {
                sign_ins_left_out = identity.sign_ins_left_out(merge);
                (BTreeSet::new(), None)
            }
            IdentityProposalPayload::Split(split) => {
                sign_ins_given_back = identity.sign_ins_given_back(split);
                kept_closed_by_link = identity.kept_closed_by_link(split);
                let mut restored: BTreeSet<_> = split
                    .assignments
                    .values()
                    .filter_map(|assignment| match assignment {
                        SplitAssignment::AssignTo { subject } => Some(subject.clone()),
                        SplitAssignment::RemainsWith { .. } | SplitAssignment::Ambiguous => None,
                    })
                    .collect();
                let mut not_restored = None;
                if let Some(merge) = identity.merge_record(&split.merge_case) {
                    returned_since_merge = identity.returned_since(merge);
                    let departures = departures.and_then(|merges| merges.get(&merge.merge_id));
                    let merged_at = core.merges_applied_at();
                    if identity.split_restores_duplicate(split, merge, departures, &merged_at) {
                        restored.insert(merge.duplicate.clone());
                    } else {
                        not_restored = Some(merge.duplicate.clone());
                    }
                }
                (restored, not_restored)
            }
        };
        Self {
            proposal_id: proposal.proposal_id.clone(),
            kind: proposal.payload.kind().to_owned(),
            case: proposal.payload.case().to_string(),
            state: proposal.state_at(now).to_owned(),
            payload: proposal.payload.clone(),
            payload_digest: proposal.payload_digest.clone(),
            proposer_client_id: proposal.proposer_client_id.clone(),
            proposer_reason_class: proposal.proposer_reason_class.clone(),
            created_at_unix_seconds: proposal.created_at_unix_seconds,
            expires_at_unix_seconds: proposal.expires_at_unix_seconds,
            decided_by_client_id: decision.map(|decision| decision.decided_by_client_id.clone()),
            decision_reason_class: decision.map(|decision| decision.reason_class.clone()),
            decided_at_unix_seconds: decision.map(|decision| decision.decided_at_unix_seconds),
            left_without_sign_in,
            not_restored,
            sign_ins_left_out,
            returned_since_merge,
            sign_ins_given_back,
            kept_closed_by_link,
        }
    }
}

/// The durable result of one proposal write.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityProposalResult {
    pub operation_id: String,
    pub proposal: IdentityProposalView,
    pub operator_principal: String,
    /// The applied merge's complete record, on a merge approval only. It names the
    /// memberships a later split must assign. Adjudicator-only: never in business history.
    pub merge_record: Option<MergeRecord>,
}

macro_rules! proposal_result {
    ($(#[$doc:meta])* $name:ident, $kind:literal, $event:ident, $state:literal, $decided:expr) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
        #[serde(transparent)]
        pub struct $name(pub IdentityProposalResult);

        impl ConsumerOperationResult for $name {
            const OPERATION_KIND: &'static str = $kind;

            // The target is the opaque proposal id and the case id; never a canonical subject.
            fn history_descriptor(&self) -> OperationHistoryDescriptor {
                OperationHistoryDescriptor {
                    kind: ratahq_store::BusinessEventKind::$event,
                    target_id: Some(self.0.proposal.proposal_id.clone()),
                    target_secondary_id: Some(self.0.proposal.case.clone()),
                    state: $state,
                    epoch: None,
                    affected_scope: AffectedHistoryScope::CallerWorkload,
                }
            }

            fn history_adjudication(&self) -> Option<AdjudicationSummary> {
                let proposal = &self.0.proposal;
                let decided: bool = $decided;
                Some(if decided {
                    AdjudicationSummary {
                        reason_class: proposal.decision_reason_class.clone().unwrap_or_default(),
                        adjudicator_client_id: proposal
                            .decided_by_client_id
                            .clone()
                            .unwrap_or_default(),
                        proposer: Some((
                            proposal.proposer_client_id.clone(),
                            proposal.proposer_reason_class.clone(),
                        )),
                    }
                } else {
                    AdjudicationSummary {
                        reason_class: proposal.proposer_reason_class.clone(),
                        adjudicator_client_id: proposal.proposer_client_id.clone(),
                        proposer: None,
                    }
                })
            }
        }
    };
}

proposal_result!(
    /// A merge or split proposal was filed.
    IdentityProposalFiledResult,
    "identity-proposal-file",
    IdentityProposalFiled,
    "pending",
    false
);
proposal_result!(
    /// A proposal was approved by a second adjudicator and applied.
    IdentityProposalApprovedResult,
    "identity-proposal-approve",
    IdentityProposalApproved,
    "approved",
    true
);
proposal_result!(
    /// A proposal was withdrawn by its proposer.
    IdentityProposalWithdrawnResult,
    "identity-proposal-withdraw",
    IdentityProposalWithdrawn,
    "withdrawn",
    true
);
proposal_result!(
    /// A proposal was refused by another adjudicator.
    IdentityProposalRefusedResult,
    "identity-proposal-refuse",
    IdentityProposalRefused,
    "refused",
    true
);

fn refusal<T>(code: &'static str, detail: &'static str) -> Result<T, ServiceError> {
    consumer_refusal(code, detail)
}

fn malformed<T>(detail: &'static str) -> Result<T, ServiceError> {
    refusal("malformed-request", detail)
}

fn parse_case(value: &str) -> Result<ResolutionCaseId, ServiceError> {
    ResolutionCaseId::new(value).or_else(|_| malformed("a case is not a canonical identifier"))
}

fn parse_subject(value: &str) -> Result<SubjectId, ServiceError> {
    SubjectId::new(value).or_else(|_| malformed("a subject is not a canonical person identifier"))
}

fn check_fields(reason_class: &str, operator: &str) -> Result<(), ServiceError> {
    if !valid_reason_class(reason_class) {
        return malformed("reason_class must be a bounded category identifier");
    }
    if OperatorPrincipal::new(operator).is_err() {
        return Err(ServiceError::StartRefused {
            detail: "service operator principal is not configured".to_owned(),
        });
    }
    Ok(())
}

fn valid_payload_digest(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(valid_proposal_id)
}

fn valid_proposal_id(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Build the frozen merge payload from a syntactically checked command.
fn merge_payload(command: &ProposeMergeCommand) -> Result<MergeAuthorization, ServiceError> {
    if command.rebind.len() > MAX_PROPOSAL_ENTRIES {
        return refusal(
            "input-bound-exceeded",
            "a merge names too many bindings to rebind",
        );
    }
    let case = parse_case(&command.case)?;
    let continuing = parse_subject(&command.continuing)?;
    let duplicate = parse_subject(&command.duplicate)?;
    if continuing == duplicate {
        return malformed("a merge names one subject as both continuing and duplicate");
    }
    let mut rebind = BTreeSet::new();
    for binding in &command.rebind {
        let binding =
            BindingId::new(binding).or_else(|_| malformed("a binding is not canonical"))?;
        if !rebind.insert(binding) {
            return malformed("a merge names one binding to rebind twice");
        }
    }
    for subject in [&command.continuing, &command.duplicate] {
        if case_embeds_subject(&command.case, subject) {
            return malformed(
                "a resolution case id must be opaque and must not embed a subject id",
            );
        }
    }
    Ok(MergeAuthorization {
        case,
        continuing,
        duplicate,
        rebind,
    })
}

/// Build the frozen split payload from a syntactically checked command.
fn split_payload(command: &ProposeSplitCommand) -> Result<SplitAuthorization, ServiceError> {
    if command.assignments.is_empty() {
        return malformed("a split must assign every membership the merge recorded");
    }
    if command.assignments.len() > MAX_PROPOSAL_ENTRIES {
        return refusal("input-bound-exceeded", "a split names too many assignments");
    }
    let case = parse_case(&command.case)?;
    let merge_case = parse_case(&command.merge_case)?;
    if case == merge_case {
        return malformed("a split needs its own case, distinct from the merge it repairs");
    }
    let mut assignments = BTreeMap::new();
    for (membership, assignment) in &command.assignments {
        let membership = MembershipId::new(membership)
            .or_else(|_| malformed("a membership is not canonical"))?;
        if let SplitAssignment::RemainsWith { subject } | SplitAssignment::AssignTo { subject } =
            assignment
            && case_embeds_subject(&command.case, subject.as_str())
        {
            return malformed(
                "a resolution case id must be opaque and must not embed a subject id",
            );
        }
        assignments.insert(membership, assignment.clone());
    }
    Ok(SplitAuthorization {
        case,
        merge_case,
        assignments,
    })
}

fn prepared<C: Serialize>(
    adjudicator: crate::client_auth::AuthorizedWorkload,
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
    /// When each merge was applied, by its case, while its approved proposal is retained.
    pub(crate) fn merges_applied_at(&self) -> BTreeMap<ResolutionCaseId, u64> {
        self.client_authority()
            .identity_proposals()
            .filter_map(|proposal| {
                let IdentityProposalPayload::Merge(merge) = &proposal.payload else {
                    return None;
                };
                proposal
                    .decision
                    .as_ref()
                    .filter(|decision| decision.outcome == IdentityProposalOutcome::Approved)
                    .map(|decision| (merge.case.clone(), decision.decided_at_unix_seconds))
            })
            .collect()
    }

    pub(crate) fn prepare_propose_merge(
        &self,
        presented_token: &str,
        command: ProposeMergeCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<ProposeMergeCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let adjudicator = self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        check_fields(&command.reason_class, &command.operator_principal)?;
        merge_payload(&command)?;
        let key = command.idempotency_key.clone();
        prepared(
            adjudicator,
            IdentityProposalFiledResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    pub(crate) fn prepare_propose_split(
        &self,
        presented_token: &str,
        command: ProposeSplitCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<ProposeSplitCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let adjudicator = self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        check_fields(&command.reason_class, &command.operator_principal)?;
        split_payload(&command)?;
        let key = command.idempotency_key.clone();
        prepared(
            adjudicator,
            IdentityProposalFiledResult::OPERATION_KIND,
            command,
            &key,
        )
    }

    pub(crate) fn prepare_decide_proposal(
        &self,
        presented_token: &str,
        command: DecideProposalCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<DecideProposalCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let adjudicator = self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        check_fields(&command.reason_class, &command.operator_principal)?;
        if !valid_proposal_id(&command.proposal_id) {
            return malformed("a proposal id is 64 lowercase hexadecimal characters");
        }
        if !matches!(command.kind.as_str(), "merge" | "split") {
            return malformed("a proposal kind is merge or split");
        }
        if command
            .expected_payload_digest
            .as_deref()
            .is_some_and(|digest| !valid_payload_digest(digest))
        {
            return malformed("expected_payload_digest is sha256: and 64 lowercase hexadecimal");
        }
        let kind = match command.decision {
            ProposalDecision::Approve => IdentityProposalApprovedResult::OPERATION_KIND,
            ProposalDecision::Withdraw => IdentityProposalWithdrawnResult::OPERATION_KIND,
            ProposalDecision::Refuse => IdentityProposalRefusedResult::OPERATION_KIND,
        };
        let key = command.idempotency_key.clone();
        prepared(adjudicator, kind, command, &key)
    }

    /// Read one proposal, adjudicators only. A proposal of another kind than the route's is
    /// unknown on that route.
    pub(crate) fn identity_proposal_view(
        &self,
        presented_token: &str,
        kind: &str,
        proposal_id: &str,
        now: u64,
    ) -> Result<IdentityProposalView, ServiceError> {
        self.authorize(presented_token, ADJUDICATION_SCOPE, now)?;
        if !valid_proposal_id(proposal_id) {
            return malformed("a proposal id is 64 lowercase hexadecimal characters");
        }
        self.client_authority()
            .identity_proposal(proposal_id)
            .filter(|proposal| proposal.payload.kind() == kind)
            .map(|proposal| IdentityProposalView::of(proposal, self, now))
            .ok_or_else(unknown_proposal)
    }
}

/// Cheap propose-time mirror of the register's freeze: a compromised or recovery-held person
/// takes part in no merge or split (the register re-checks at approval).
fn refuse_frozen(
    identity: &ratahq_identity::IdentityRegister,
    subject: &SubjectId,
) -> Result<(), ServiceError> {
    if identity.person(subject).is_some_and(|person| {
        matches!(
            person.control(),
            ratahq_identity::ControlState::Compromised
                | ratahq_identity::ControlState::RecoveryHeld
        )
    }) {
        return refusal(
            "identity-transition-refused",
            "a compromised or recovery-held person takes part in no merge or split",
        );
    }
    Ok(())
}

fn unknown_proposal() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "identity-proposal-unknown",
        detail: "no proposal of this kind has that id".to_owned(),
    }
}

impl RataHqService {
    /// Cheap propose-time preconditions; the register re-checks everything at approval.
    fn check_merge_preconditions(
        &self,
        payload: &MergeAuthorization,
        now: u64,
    ) -> Result<(), ServiceError> {
        let identity = self.identity();
        for subject in [&payload.continuing, &payload.duplicate] {
            if identity.person(subject).is_none() {
                return Err(identity_refusal(IdentityError::UnknownSubject {
                    subject: subject.to_string(),
                }));
            }
        }
        for subject in [&payload.continuing, &payload.duplicate] {
            identity
                .require_standing(subject)
                .map_err(identity_refusal)?;
        }
        for subject in [&payload.continuing, &payload.duplicate] {
            refuse_frozen(identity, subject)?;
        }
        let duplicate_case = identity
            .person(&payload.duplicate)
            .and_then(|person| person.resolution().case());
        if duplicate_case != Some(&payload.case) {
            return refusal(
                "identity-case-absent",
                "the merge case is not the duplicate's open resolution case",
            );
        }
        if identity.merge_record(&payload.case).is_some() {
            return refusal(
                "identity-transition-refused",
                "a merge under this case was already applied",
            );
        }
        self.check_no_open_proposal_for(&payload.case, now)
    }

    fn check_split_preconditions(
        &self,
        payload: &SplitAuthorization,
        now: u64,
    ) -> Result<(), ServiceError> {
        let Some(merge) = self.identity().merge_record(&payload.merge_case) else {
            return refusal(
                "identity-case-absent",
                "no merge was applied under the named merge case",
            );
        };
        if merge.split_repaired_by.is_some() {
            return refusal(
                "identity-transition-refused",
                "the merge was already repaired by a split",
            );
        }
        let mut touched = vec![merge.continuing.clone(), merge.duplicate.clone()];
        for assignment in payload.assignments.values() {
            if let SplitAssignment::RemainsWith { subject }
            | SplitAssignment::AssignTo { subject } = assignment
            {
                touched.push(subject.clone());
            }
        }
        let merged_at = self.merges_applied_at();
        for subject in &touched {
            // The split itself ends a recovery begun through a sign-in the merge moved.
            if subject == &merge.continuing && self.identity().split_ends_hold(merge, &merged_at) {
                continue;
            }
            refuse_frozen(self.identity(), subject)?;
        }
        for subject in [&merge.continuing, &merge.duplicate] {
            if case_embeds_subject(payload.case.as_str(), subject.as_str()) {
                return malformed(
                    "a resolution case id must be opaque and must not embed a subject id",
                );
            }
        }
        self.check_no_open_proposal_for(&payload.case, now)
    }

    pub(crate) fn merges_applied_at(&self) -> BTreeMap<ResolutionCaseId, u64> {
        self.core.merges_applied_at()
    }

    fn check_no_open_proposal_for(
        &self,
        case: &ResolutionCaseId,
        now: u64,
    ) -> Result<(), ServiceError> {
        if self
            .core
            .client_authority()
            .identity_proposals()
            .any(|proposal| proposal.is_open_at(now) && proposal.payload.case() == case)
        {
            return refusal(
                "identity-case-already-open",
                "an open proposal already names this case",
            );
        }
        Ok(())
    }

    fn file_identity_proposal(
        &mut self,
        intent: ConsumerOperationIntent,
        payload: IdentityProposalPayload,
        reason_class: &str,
        operator_principal: &str,
        created_at_unix_seconds: u64,
        now: u64,
    ) -> Result<OperationView<IdentityProposalFiledResult>, ServiceError> {
        // The proposer must be an installed, enabled adjudicator; the scope was authorized.
        let proposer = self
            .core
            .client_authority()
            .registration(&intent.workload.client_id)
            .filter(|registration| {
                registration.enabled
                    && self
                        .core
                        .client_authority()
                        .is_adjudication_client(&registration.client_id)
            })
            .cloned()
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "identity-authority-insufficient",
                detail: "the caller lacks identity adjudication authority".to_owned(),
            })?;
        let proposal = StoredIdentityProposal {
            proposal_id: intent.operation_id.clone(),
            payload_digest: payload.digest(),
            payload,
            proposer_client_id: proposer.client_id.clone(),
            proposer_client_epoch: proposer.client_epoch,
            proposer_reason_class: reason_class.to_owned(),
            created_at_unix_seconds: now,
            expires_at_unix_seconds: now.saturating_add(IDENTITY_PROPOSAL_TTL_SECONDS),
            decision: None,
        };
        let view = IdentityProposalView::of(&proposal, &self.core, now);
        self.client_authority_mut()
            .insert_identity_proposal(proposal, now)
            .map_err(|_| ServiceError::ConsumerRefused {
                code: "identity-proposal-capacity-exhausted",
                detail: "the bounded set of open identity proposals is full".to_owned(),
            })?;
        let result = IdentityProposalFiledResult(IdentityProposalResult {
            operation_id: intent.operation_id.clone(),
            proposal: view,
            operator_principal: operator_principal.to_owned(),
            merge_record: None,
        });
        store_view(self, intent, created_at_unix_seconds, now, result)
    }

    pub(crate) fn propose_identity_merge(
        &mut self,
        prepared: PreparedConsumerOperation<ProposeMergeCommand>,
        now: u64,
    ) -> Result<OperationView<IdentityProposalFiledResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let payload = merge_payload(&command)?;
        self.check_merge_preconditions(&payload, now)?;
        self.file_identity_proposal(
            intent,
            IdentityProposalPayload::Merge(payload),
            &command.reason_class,
            &command.operator_principal,
            command.created_at_unix_seconds,
            now,
        )
    }

    pub(crate) fn propose_identity_split(
        &mut self,
        prepared: PreparedConsumerOperation<ProposeSplitCommand>,
        now: u64,
    ) -> Result<OperationView<IdentityProposalFiledResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let payload = split_payload(&command)?;
        self.check_split_preconditions(&payload, now)?;
        self.file_identity_proposal(
            intent,
            IdentityProposalPayload::Split(payload),
            &command.reason_class,
            &command.operator_principal,
            command.created_at_unix_seconds,
            now,
        )
    }

    /// Decide one proposal. Every refusal here leaves it exactly as it was: a refused approval
    /// (including one the register refuses because a precondition changed) keeps the proposal
    /// pending until it is withdrawn, refused or expires.
    fn decide_identity_proposal(
        &mut self,
        intent: &ConsumerOperationIntent,
        command: &DecideProposalCommand,
        now: u64,
    ) -> Result<(IdentityProposalResult, IdentityProposalOutcome), ServiceError> {
        self.client_authority_mut().observe_service_time(now)?;
        let proposal = self
            .core
            .client_authority()
            .identity_proposal(&command.proposal_id)
            .filter(|proposal| proposal.payload.kind() == command.kind)
            .cloned()
            .ok_or_else(unknown_proposal)?;
        if proposal.decision.is_some() {
            return refusal(
                "identity-proposal-closed",
                "the proposal was already approved, withdrawn or refused",
            );
        }
        if now >= proposal.expires_at_unix_seconds {
            return refusal("identity-proposal-expired", "the proposal has expired");
        }
        if command
            .expected_payload_digest
            .as_ref()
            .is_some_and(|expected| expected != &proposal.payload_digest)
        {
            return refusal(
                "identity-proposal-digest-mismatch",
                "the proposal's frozen payload is not the one the decider reviewed",
            );
        }
        let actor = intent.workload.client_id.clone();
        let by_proposer = actor == proposal.proposer_client_id;
        let mut merge_record = None;
        let outcome = match command.decision {
            ProposalDecision::Withdraw => {
                if !by_proposer {
                    return refusal(
                        "identity-authority-insufficient",
                        "only the proposer may withdraw a proposal",
                    );
                }
                IdentityProposalOutcome::Withdrawn
            }
            ProposalDecision::Refuse => {
                if by_proposer {
                    return refusal(
                        "identity-proposal-self-approval",
                        "the proposer withdraws its own proposal; another adjudicator refuses it",
                    );
                }
                self.require_enabled_adjudicator(&actor)?;
                IdentityProposalOutcome::Refused
            }
            ProposalDecision::Approve => {
                if by_proposer {
                    return refusal(
                        "identity-proposal-self-approval",
                        "a proposal needs a second, distinct adjudicator to approve it",
                    );
                }
                // A proposer revoked (disabled, even if later rotated back in) after proposing
                // no longer backs its proposal: disabling advances the client epoch.
                let proposer_current = self
                    .core
                    .client_authority()
                    .registration(&proposal.proposer_client_id)
                    .is_some_and(|registration| {
                        registration.enabled
                            && registration.client_epoch == proposal.proposer_client_epoch
                    });
                if !proposer_current {
                    return refusal(
                        "identity-proposal-closed",
                        "the proposer's adjudication authority was revoked after it proposed",
                    );
                }
                if proposal.payload.digest() != proposal.payload_digest {
                    return Err(ServiceError::DurableStateUnreadable {
                        detail: "a sealed proposal no longer matches its frozen digest".to_owned(),
                    });
                }
                let proposer = ActorRef::new(proposal.proposer_client_id.clone())
                    .map_err(ServiceError::Identity)?;
                let merged_at = self.merges_applied_at();
                let departures = self.core.split_departures.clone();
                let (capability, identity) = self.identity_adjudication(&intent.workload)?;
                identity
                    .record_dual_control_approval(
                        &capability,
                        DualControlApproval {
                            proposal: &proposal.proposal_id,
                            action: proposal.payload.kind(),
                            case: Some(proposal.payload.case()),
                            proposer: &proposer,
                            proposer_reason_class: &proposal.proposer_reason_class,
                        },
                        &command.reason_class,
                    )
                    .map_err(identity_refusal)?;
                match proposal.payload.clone() {
                    IdentityProposalPayload::Merge(merge) => {
                        let mut random_id = [0; 32];
                        getrandom::fill(&mut random_id).map_err(|error| {
                            ServiceError::PersistenceFailed {
                                detail: format!(
                                    "operating-system randomness unavailable for merge: {error}"
                                ),
                            }
                        })?;
                        merge_record = Some(
                            identity
                                .merge_persons_with_id(&capability, merge, random_id, now)
                                .map_err(identity_refusal)?,
                        );
                    }
                    IdentityProposalPayload::Split(split) => {
                        let owners = identity
                            .merge_record(&split.merge_case)
                            .and_then(|merge| departures.as_ref()?.get(&merge.merge_id));
                        identity
                            .split_merge_at(&capability, split, now, owners, &merged_at)
                            .map_err(identity_refusal)?;
                    }
                }
                IdentityProposalOutcome::Approved
            }
        };
        self.client_authority_mut().decide_identity_proposal(
            &proposal.proposal_id,
            StoredIdentityProposalDecision {
                outcome,
                decided_by_client_id: actor,
                reason_class: command.reason_class.clone(),
                decided_at_unix_seconds: now,
                operation_id: intent.operation_id.clone(),
            },
            now,
        )?;
        let decided = self
            .core
            .client_authority()
            .identity_proposal(&proposal.proposal_id)
            .map(|proposal| IdentityProposalView::of(proposal, &self.core, now))
            .ok_or_else(|| ServiceError::DurableStateUnreadable {
                detail: "a decided proposal was pruned in its own command".to_owned(),
            })?;
        Ok((
            IdentityProposalResult {
                operation_id: intent.operation_id.clone(),
                proposal: decided,
                operator_principal: command.operator_principal.clone(),
                merge_record,
            },
            outcome,
        ))
    }

    fn require_enabled_adjudicator(&self, client_id: &str) -> Result<(), ServiceError> {
        let enabled = self
            .core
            .client_authority()
            .is_adjudication_client(client_id)
            && self
                .core
                .client_authority()
                .registration(client_id)
                .is_some_and(|registration| registration.enabled);
        if enabled {
            Ok(())
        } else {
            refusal(
                "identity-authority-insufficient",
                "the caller lacks identity adjudication authority",
            )
        }
    }

    pub(crate) fn approve_identity_proposal(
        &mut self,
        prepared: PreparedConsumerOperation<DecideProposalCommand>,
        now: u64,
    ) -> Result<OperationView<IdentityProposalApprovedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        let recorded = self
            .core
            .client_authority()
            .identity_proposal(&command.proposal_id)
            .and_then(|proposal| match &proposal.payload {
                IdentityProposalPayload::Split(split) => {
                    self.identity().merge_record(&split.merge_case)
                }
                _ => None,
            })
            .map(|merge| merge.cancelled_leaves.clone())
            .unwrap_or_default();
        let (result, _) = self.decide_identity_proposal(&intent, &command, now)?;
        let view = store_view(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            IdentityProposalApprovedResult(result),
        )?;
        if let IdentityProposalPayload::Split(split) = &view.result.0.proposal.payload {
            self.record_leave_cancellations(&split.merge_case, &recorded, now)?;
        }
        Ok(view)
    }

    pub(crate) fn withdraw_identity_proposal(
        &mut self,
        prepared: PreparedConsumerOperation<DecideProposalCommand>,
        now: u64,
    ) -> Result<OperationView<IdentityProposalWithdrawnResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        let (result, _) = self.decide_identity_proposal(&intent, &command, now)?;
        store_view(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            IdentityProposalWithdrawnResult(result),
        )
    }

    pub(crate) fn refuse_identity_proposal(
        &mut self,
        prepared: PreparedConsumerOperation<DecideProposalCommand>,
        now: u64,
    ) -> Result<OperationView<IdentityProposalRefusedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        let (result, _) = self.decide_identity_proposal(&intent, &command, now)?;
        store_view(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            IdentityProposalRefusedResult(result),
        )
    }
}
