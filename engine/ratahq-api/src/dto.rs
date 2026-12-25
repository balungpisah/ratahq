//! Version-one wire shapes that are independent of domain orchestration.
//!
//! Domain commands and outcomes remain service types. Every request is decoded into an adapter-
//! owned wire value and is explicitly converted into the owning service's command. The committed
//! OpenAPI/JSON Schema bundle is authoritative; serde derives are implementation checks, not the
//! public contract.

use std::fmt;

use axum::{
    body::Body,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use ratahq_service::{
    AffectedParties, ApplicationLifecycleAction, ApplicationLifecycleCommand,
    ClientLifecycleAction, ClientLifecycleCommand, ContributionClaimType, ContributionDomain,
    ContributionIncentiveContext, ContributionLifecycleEvent, ContributionOrigin,
    ContributionPeriod, ContributionPurpose, ContributionSensitivity, ManagementOnboardingCommand,
    NarrowOwnerPresentationGrantCommand, OwnerPresentedProjectionRequest,
    RegisterOwnerPresentationGrantCommand, RegistrationDecision, RegistrationDecisionCommand,
    RegistrationFilingCommand, SubmitLifecycleEventCommand, SubmitTypedClaimCommand,
    SupersedeOwnerPresentationGrantCommand, TestimonyVantage, UnstampedContributionClaimEnvelope,
    UnstampedTypedClaim, WithdrawOwnerPresentationGrantCommand,
};

/// History filters are deliberately separate from operation commands. A cursor is an opaque
/// adapter token; the API handler decodes and binds it to these filters after authenticating the
/// workload or management tenant.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessHistoryRequest {
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub limit: Option<u16>,
    #[serde(default)]
    pub from_unix_seconds: Option<u64>,
    #[serde(default)]
    pub to_unix_seconds: Option<u64>,
    #[serde(default)]
    pub kind: Option<ratahq_store::BusinessEventKind>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default, rename = "query")]
    pub identifier: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessHistoryDetailRequest {
    pub event_id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationStatusChallengeRequest {
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub application_id: String,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub key_id: String,
    #[serde(with = "ed25519_public_key")]
    pub verifying_key: [u8; 32],
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationStatusRequest {
    pub challenge_id: String,
    pub proof: String,
}

pub type RegistrationStatusChallengeResponse = ratahq_service::RegistrationStatusChallengeView;
pub type RegistrationStatusResponse = ratahq_service::RegistrationStatusView;

#[derive(Clone, Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessHistoryResponse {
    pub events: Vec<ratahq_store::BusinessHistoryEvent>,
    pub next_cursor: Option<String>,
    pub upper_revision: u64,
    pub has_more: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessHistoryDetailResponse {
    pub event: ratahq_store::BusinessHistoryEvent,
    pub detail: ratahq_store::BusinessEventSummary,
}

/// `GET /api/v1/evidence/platform-handle` answer.
#[derive(Clone, Debug, Serialize)]
pub struct PlatformHandleResponse {
    pub result: ratahq_service::PlatformHandleAnswer,
}

/// `GET /api/v1/access` answer.
#[derive(Clone, Debug, Serialize)]
pub struct AccessResponse {
    pub result: ratahq_service::AccessAnswer,
}

/// `POST /api/v1/evidence/records` answer.
#[derive(Clone, Debug, Serialize)]
pub struct EvidenceRecordResponse {
    pub result: ratahq_service::EvidenceRecordReceipt,
}

/// `POST /api/v1/evidence/transitions` answer.
#[derive(Clone, Debug, Serialize)]
pub struct EvidenceTransitionResponse {
    pub result: ratahq_service::EvidenceTransitionReceipt,
}

#[derive(Clone, Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClientInventoryResponse {
    pub clients: Vec<ratahq_service::ClientInventoryRow>,
    pub observed_at_unix_seconds: u64,
}

#[derive(Clone, Deserialize, Eq, PartialEq)]
#[serde(try_from = "TokenRequestWire")]
pub struct TokenRequest {
    pub client_id: String,
    pub client_assertion_type: String,
    pub client_assertion: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TokenRequestWire {
    client_id: String,
    client_assertion_type: String,
    client_assertion: String,
}

impl TryFrom<TokenRequestWire> for TokenRequest {
    type Error = String;

    fn try_from(value: TokenRequestWire) -> Result<Self, Self::Error> {
        ratahq_service::validate_consumer_identifier(&value.client_id)
            .map_err(|_| "client_id is not a canonical consumer identifier".to_owned())?;
        if value.client_assertion_type != ratahq_service::client_auth::CLIENT_ASSERTION_TYPE {
            return Err("client_assertion_type is unsupported".to_owned());
        }
        if value.client_assertion.is_empty() || value.client_assertion.chars().count() > 8_192 {
            return Err("client_assertion must contain 1 through 8192 characters".to_owned());
        }
        Ok(Self {
            client_id: value.client_id,
            client_assertion_type: value.client_assertion_type,
            client_assertion: value.client_assertion,
        })
    }
}

impl fmt::Debug for TokenRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TokenRequest")
            .field("client_id", &self.client_id)
            .field("client_assertion_type", &self.client_assertion_type)
            .field("client_assertion", &"[REDACTED]")
            .finish()
    }
}

#[derive(Clone, Eq, PartialEq, Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_at: u64,
    pub scope: Vec<String>,
}

/// Public onboarding JSON. The idempotency key is deliberately absent: consequential request
/// identity is carried only by the `Idempotency-Key` header.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ManagementOnboardingRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub application_id: String,
}

impl ManagementOnboardingRequest {
    pub fn into_command(self, idempotency_key: String) -> ManagementOnboardingCommand {
        ManagementOnboardingCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            application_id: self.application_id,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationFilingRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub application_id: String,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub key_id: String,
    #[serde(with = "ed25519_public_key")]
    pub verifying_key: [u8; 32],
    pub contact: String,
    #[serde(deserialize_with = "consumer_identifier_list::deserialize")]
    pub subjects: Vec<String>,
}

impl RegistrationFilingRequest {
    pub fn into_command(self, idempotency_key: String) -> RegistrationFilingCommand {
        RegistrationFilingCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            application_id: self.application_id,
            key_id: self.key_id,
            verifying_key: self.verifying_key,
            contact: self.contact,
            subjects: self.subjects,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationDecisionRequest {
    pub created_at_unix_seconds: u64,
    pub reason: Option<String>,
}

impl RegistrationDecisionRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        request_id: String,
        decision: RegistrationDecision,
    ) -> RegistrationDecisionCommand {
        RegistrationDecisionCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            request_id,
            decision,
            reason: self.reason,
        }
    }
}

/// Body of `POST /management/identity/persons/{subject}/resolution-cases`. The subject is a
/// path coordinate only; the role is never on the wire.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OpenResolutionCaseRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub case: String,
    pub decision: ratahq_identity::DuplicateRiskDecision,
    #[serde(deserialize_with = "reason_class::deserialize")]
    pub reason_class: String,
}

impl OpenResolutionCaseRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        subject: String,
    ) -> ratahq_service::OpenResolutionCaseCommand {
        ratahq_service::OpenResolutionCaseCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            subject,
            case: self.case,
            decision: self.decision,
            reason_class: self.reason_class,
            // The persistence layer fills the service operator; the request never carries it.
            operator_principal: String::new(),
        }
    }
}

/// Body of `POST /management/identity/applications/{application}/provider-routes`. The
/// application is a path coordinate; the caller's tenant comes from its credential.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterProviderRouteRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub route: String,
    pub issuer: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jwks_uri: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "ratahq_identity::TokenEndpointAuthMethod::is_none"
    )]
    pub token_endpoint_auth_method: ratahq_identity::TokenEndpointAuthMethod,
    pub namespace_scope_kind: ratahq_identity::NamespaceScopeKind,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub namespace_version: String,
    pub keys: Vec<ratahq_identity::PinnedKey>,
}

impl RegisterProviderRouteRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        application: String,
    ) -> ratahq_service::RegisterProviderRouteCommand {
        ratahq_service::RegisterProviderRouteCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            application,
            route: self.route,
            issuer: self.issuer,
            client_id: self.client_id,
            redirect_uri: self.redirect_uri,
            authorization_endpoint: self.authorization_endpoint,
            token_endpoint: self.token_endpoint,
            jwks_uri: self.jwks_uri,
            token_endpoint_auth_method: self.token_endpoint_auth_method,
            namespace_scope_kind: self.namespace_scope_kind,
            namespace_version: self.namespace_version,
            keys: self.keys,
        }
    }
}

/// Body of `POST /management/identity/applications/{application}/provider-routes/{route}/keys`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RotateProviderRouteKeysRequest {
    pub created_at_unix_seconds: u64,
    pub keys: Vec<ratahq_identity::PinnedKey>,
}

impl RotateProviderRouteKeysRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        application: String,
        route: String,
    ) -> ratahq_service::RotateProviderRouteKeysCommand {
        ratahq_service::RotateProviderRouteKeysCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            application,
            route,
            keys: self.keys,
        }
    }
}

/// Body of `POST /management/identity/applications/{application}/provider-routes/{route}/withdraw`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WithdrawProviderRouteRequest {
    pub created_at_unix_seconds: u64,
}

impl WithdrawProviderRouteRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        application: String,
        route: String,
    ) -> ratahq_service::WithdrawProviderRouteCommand {
        ratahq_service::WithdrawProviderRouteCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            application,
            route,
        }
    }
}

/// Body of `POST /management/identity/merge-proposals`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProposeMergeRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub case: String,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub continuing: String,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub duplicate: String,
    pub rebind: Vec<String>,
    #[serde(deserialize_with = "reason_class::deserialize")]
    pub reason_class: String,
}

impl ProposeMergeRequest {
    pub fn into_command(self, idempotency_key: String) -> ratahq_service::ProposeMergeCommand {
        ratahq_service::ProposeMergeCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            case: self.case,
            continuing: self.continuing,
            duplicate: self.duplicate,
            rebind: self.rebind,
            reason_class: self.reason_class,
            operator_principal: String::new(),
        }
    }
}

/// Body of `POST /management/identity/split-proposals`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProposeSplitRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub case: String,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub merge_case: String,
    pub assignments: std::collections::BTreeMap<String, ratahq_identity::SplitAssignment>,
    #[serde(deserialize_with = "reason_class::deserialize")]
    pub reason_class: String,
}

impl ProposeSplitRequest {
    pub fn into_command(self, idempotency_key: String) -> ratahq_service::ProposeSplitCommand {
        ratahq_service::ProposeSplitCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            case: self.case,
            merge_case: self.merge_case,
            assignments: self.assignments,
            reason_class: self.reason_class,
            operator_principal: String::new(),
        }
    }
}

/// Body of `POST /management/identity/return-proposals`.
#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProposeReturnRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "consumer_identifier::deserialize")]
    pub subject: String,
    /// What the person gave this adjudicator.
    pub request_code: String,
    #[serde(default)]
    pub memberships: Vec<String>,
    #[serde(default)]
    pub superseded: Vec<String>,
    #[serde(default)]
    pub lifted:
        std::collections::BTreeMap<String, std::collections::BTreeSet<ratahq_identity::ReturnHold>>,
    pub contact: ratahq_identity::ReturnContact,
    #[serde(default)]
    pub person_check: Option<ratahq_identity::PersonCheck>,
    #[serde(default)]
    pub overrules: Option<String>,
    #[serde(deserialize_with = "reason_class::deserialize")]
    pub reason_class: String,
}

impl ProposeReturnRequest {
    pub fn into_command(self, idempotency_key: String) -> ratahq_service::ProposeReturnCommand {
        ratahq_service::ProposeReturnCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            subject: self.subject,
            request_code: self.request_code,
            memberships: self.memberships,
            superseded: self.superseded,
            lifted: self.lifted,
            contact: self.contact,
            person_check: self.person_check,
            overrules: self.overrules,
            reason_class: self.reason_class,
            operator_principal: String::new(),
        }
    }
}

/// Body of `POST /management/identity/return-proposals/{proposal_id}/approve`.
#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApproveReturnRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "reason_class::deserialize")]
    pub reason_class: String,
    /// The digest of the proposal as this adjudicator read it.
    pub expected_payload_digest: String,
    /// What the person gave this adjudicator, not what the proposer passed on.
    pub request_code: String,
    #[serde(default)]
    pub person_check: Option<ratahq_identity::PersonCheck>,
}

impl ApproveReturnRequest {
    pub fn into_decision_command(
        self,
        idempotency_key: String,
        proposal_id: String,
    ) -> ratahq_service::DecideProposalCommand {
        ratahq_service::DecideProposalCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            kind: "return".to_owned(),
            proposal_id,
            decision: ratahq_service::ProposalDecision::Approve,
            reason_class: self.reason_class,
            expected_payload_digest: Some(self.expected_payload_digest),
            confirmation: Some(ratahq_service::ReturnConfirmation {
                request_code: self.request_code,
                person_check: self.person_check,
            }),
            operator_principal: String::new(),
        }
    }
}

/// Body of a dual-control proposal decision (approve, withdraw, refuse).
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProposalDecisionRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "reason_class::deserialize")]
    pub reason_class: String,
    /// The `sha256:` payload digest the decider reviewed; refused with 409 when it differs.
    #[serde(default)]
    pub expected_payload_digest: Option<String>,
}

impl ProposalDecisionRequest {
    pub fn into_decision_command(
        self,
        idempotency_key: String,
        kind: &str,
        proposal_id: String,
        decision: ratahq_service::ProposalDecision,
    ) -> ratahq_service::DecideProposalCommand {
        ratahq_service::DecideProposalCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            kind: kind.to_owned(),
            proposal_id,
            decision,
            reason_class: self.reason_class,
            expected_payload_digest: self.expected_payload_digest,
            confirmation: None,
            operator_principal: String::new(),
        }
    }
}

/// Body of the identity adjudication writes that name no further coordinate: closing the
/// person's open case and canonicalizing a provisional person.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityAdjudicationRequest {
    pub created_at_unix_seconds: u64,
    #[serde(deserialize_with = "reason_class::deserialize")]
    pub reason_class: String,
}

impl IdentityAdjudicationRequest {
    pub fn into_close_command(
        self,
        idempotency_key: String,
        subject: String,
        case: String,
    ) -> ratahq_service::CloseResolutionCaseCommand {
        ratahq_service::CloseResolutionCaseCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            subject,
            case,
            reason_class: self.reason_class,
            operator_principal: String::new(),
        }
    }

    pub fn into_return_command(
        self,
        idempotency_key: String,
        return_id: String,
    ) -> ratahq_service::DecideReturnCommand {
        ratahq_service::DecideReturnCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            return_id,
            reason_class: self.reason_class,
            operator_principal: String::new(),
        }
    }

    pub fn into_complete_recovery_command(
        self,
        idempotency_key: String,
        subject: String,
    ) -> ratahq_service::CompleteRecoveryCommand {
        ratahq_service::CompleteRecoveryCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            subject,
            reason_class: self.reason_class,
            operator_principal: String::new(),
        }
    }

    pub fn into_compromise_command(
        self,
        idempotency_key: String,
        subject: String,
    ) -> ratahq_service::CompromisePersonCommand {
        ratahq_service::CompromisePersonCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            subject,
            reason_class: self.reason_class,
            operator_principal: String::new(),
        }
    }

    pub fn into_canonicalize_command(
        self,
        idempotency_key: String,
        subject: String,
    ) -> ratahq_service::CanonicalizePersonCommand {
        ratahq_service::CanonicalizePersonCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            subject,
            reason_class: self.reason_class,
            operator_principal: String::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RegistrationListQuery {
    pub status: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "action", rename_all = "kebab-case")]
pub enum ClientLifecycleActionRequest {
    RotateKey {
        #[serde(deserialize_with = "consumer_identifier::deserialize")]
        key_id: String,
        #[serde(with = "ed25519_public_key")]
        verifying_key: [u8; 32],
    },
    DisableAuthority,
    RenewAccess,
}

mod reason_class {
    use serde::{Deserialize, Deserializer, de::Error as _};

    pub fn deserialize<'de, D>(deserializer: D) -> Result<String, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        if !ratahq_service::valid_reason_class(&value) {
            return Err(D::Error::custom("reason_class is not a bounded category"));
        }
        Ok(value)
    }
}

mod consumer_identifier {
    use serde::{Deserialize, Deserializer, de::Error as _};

    pub fn deserialize<'de, D>(deserializer: D) -> Result<String, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        ratahq_service::validate_consumer_identifier(&value)
            .map_err(|_| D::Error::custom("identifier is not canonical"))?;
        Ok(value)
    }
}

mod consumer_identifier_list {
    use serde::{Deserialize, Deserializer, de::Error as _};

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let values = Vec::<String>::deserialize(deserializer)?;
        for value in &values {
            ratahq_service::validate_consumer_identifier(value)
                .map_err(|_| D::Error::custom("identifier is not canonical"))?;
        }
        Ok(values)
    }
}

mod ed25519_public_key {
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use serde::{Deserialize, Deserializer, Serializer, de::Error as _};

    pub fn serialize<S>(value: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&URL_SAFE_NO_PAD.encode(value))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[u8; 32], D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = String::deserialize(deserializer)?;
        ratahq_contract::decode_verifying_key_base64url(&encoded).map_err(D::Error::custom)
    }
}

impl From<ClientLifecycleActionRequest> for ClientLifecycleAction {
    fn from(value: ClientLifecycleActionRequest) -> Self {
        match value {
            ClientLifecycleActionRequest::RotateKey {
                key_id,
                verifying_key,
            } => Self::RotateKey {
                key_id,
                verifying_key,
            },
            ClientLifecycleActionRequest::DisableAuthority => Self::DisableAuthority,
            ClientLifecycleActionRequest::RenewAccess => Self::RenewAccess,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClientLifecycleRequest {
    pub created_at_unix_seconds: u64,
    pub expected_client_epoch: u64,
    pub expected_key_epoch: u64,
    pub expected_grant_epoch: u64,
    pub action: ClientLifecycleActionRequest,
}

impl ClientLifecycleRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        client_id: String,
    ) -> ClientLifecycleCommand {
        ClientLifecycleCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            client_id,
            expected_client_epoch: self.expected_client_epoch,
            expected_key_epoch: self.expected_key_epoch,
            expected_grant_epoch: self.expected_grant_epoch,
            action: self.action.into(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationLifecycleRequest {
    pub created_at_unix_seconds: u64,
    pub action: ApplicationLifecycleAction,
}

impl ApplicationLifecycleRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        application_id: String,
    ) -> ApplicationLifecycleCommand {
        ApplicationLifecycleCommand {
            idempotency_key,
            created_at_unix_seconds: self.created_at_unix_seconds,
            application_id,
            action: self.action,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitTypedClaimRequest {
    pub signal_type: String,
    pub category: ContributionClaimType,
    pub intended_use: ContributionPurpose,
    pub authority: SignalAuthority,
    pub subject: String,
    pub actor: String,
    pub recorded_at: String,
    pub receipt: String,
    pub context_ref: String,
    pub entitlement: String,
    pub vantage: TestimonyVantage,
    #[serde(default)]
    pub assistance: Option<String>,
    pub known_gaps: String,
    pub contest_path: String,
    pub sensitivity: ContributionSensitivity,
    pub evidence: Vec<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub period: Option<SignalIsoPeriod>,
    #[serde(default)]
    pub claim: Option<String>,
    #[serde(default)]
    pub outcome: Option<String>,
    #[serde(default)]
    pub claimed_at: Option<String>,
    #[serde(default)]
    pub observed_at: Option<String>,
    #[serde(default)]
    pub domain: Option<ContributionDomain>,
    #[serde(default)]
    pub basis: Option<String>,
    #[serde(default)]
    pub modifier: Option<String>,
    #[serde(default)]
    pub stake: Option<u32>,
    #[serde(default)]
    pub criteria: Option<String>,
    #[serde(default)]
    pub supersedes: Option<String>,
    #[serde(default)]
    pub value: Option<serde_json::Value>,
    #[serde(default)]
    pub incentive_context: Option<ContributionIncentiveContext>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SignalAuthority {
    App,
    Human,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignalIsoPeriod {
    pub from: String,
    pub to: String,
}

impl SubmitTypedClaimRequest {
    pub fn try_into_command(
        self,
        idempotency_key: String,
        expected_participation_epoch: u64,
        owner_presentation_grant_id: String,
        received_at_unix_seconds: u64,
    ) -> Result<SubmitTypedClaimCommand, String> {
        let recorded_at = parse_iso8601(&self.recorded_at)?;
        let (observed_at, claimed_at) = match (&self.observed_at, &self.claimed_at) {
            (Some(observed), None) => {
                let observed = parse_iso8601(observed)?;
                (observed, observed)
            }
            (None, Some(claimed)) => (recorded_at, parse_iso8601(claimed)?),
            _ => {
                return Err(
                    "exactly one of observed_at or claimed_at must accompany a signal".to_owned(),
                );
            }
        };
        let period = self
            .period
            .map(|period| {
                Ok::<ContributionPeriod, String>(ContributionPeriod {
                    starts_at_unix_seconds: parse_iso8601(&period.from)?,
                    ends_at_unix_seconds: parse_iso8601(&period.to)?,
                })
            })
            .transpose()?;
        let origin = match self.authority {
            SignalAuthority::App => ContributionOrigin::App,
            SignalAuthority::Human => ContributionOrigin::Human,
        };
        let consent_period = period.clone().unwrap_or(ContributionPeriod {
            starts_at_unix_seconds: recorded_at,
            ends_at_unix_seconds: claimed_at.max(observed_at),
        });
        let claim = UnstampedTypedClaim {
            claim_id: self.receipt.clone(),
            signal_type: self.signal_type,
            category: self.category,
            origin,
            envelope: UnstampedContributionClaimEnvelope {
                actor: self.actor,
                subject: self.subject,
                activity_context: self.context_ref.clone(),
                vantage: Some(self.vantage),
                authority: self.entitlement,
                audience_purpose: self.intended_use,
                evidence_uris: self.evidence,
                known_gaps: self.known_gaps,
                activity_at_unix_seconds: recorded_at,
                observed_at_unix_seconds: observed_at,
                claimed_at_unix_seconds: claimed_at,
                book_open_at_unix_seconds: recorded_at,
                consent_grant_id: owner_presentation_grant_id,
                consent_recipient: self.context_ref,
                consent_period,
                contest_path: self.contest_path,
                sensitivity: self.sensitivity,
                processing_basis: "platform-declared-consent".to_owned(),
                jurisdiction: "unavailable:platform-wire".to_owned(),
                affected_parties: AffectedParties::Unavailable {
                    unavailable: "not derived at echo time".to_owned(),
                },
            },
            domain: self.domain,
            claim_text: self.claim,
            basis: self.basis,
            modifier: self.modifier,
            stake: self.stake,
            outcome: self.outcome,
            criteria: self.criteria,
            role_label: self.role,
            period,
            assisted_by: self.assistance,
            supersedes: self.supersedes,
            value: self.value,
            incentive_context: self.incentive_context,
        };
        Ok(SubmitTypedClaimCommand {
            idempotency_key,
            created_at_unix_seconds: received_at_unix_seconds,
            expected_participation_epoch,
            claim,
        })
    }
}

fn parse_iso8601(value: &str) -> Result<u64, String> {
    let (date, rest) = value
        .split_once('T')
        .or_else(|| value.split_once('t'))
        .ok_or_else(|| "timestamp must be ISO-8601 date-time".to_owned())?;
    let mut date_parts = date.split('-');
    let year = parse_time_part(date_parts.next(), "year")? as i64;
    let month = parse_time_part(date_parts.next(), "month")?;
    let day = parse_time_part(date_parts.next(), "day")?;
    if date_parts.next().is_some() || year < 1970 || !(1..=12).contains(&month) {
        return Err("timestamp has an invalid calendar date".to_owned());
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if day == 0 || day > days_in_month[(month - 1) as usize] {
        return Err("timestamp has an invalid calendar date".to_owned());
    }
    let (clock, offset_seconds) = if let Some(clock) =
        rest.strip_suffix('Z').or_else(|| rest.strip_suffix('z'))
    {
        (clock, 0_i64)
    } else {
        let offset_index = rest
            .char_indices()
            .rev()
            .find_map(|(index, character)| (character == '+' || character == '-').then_some(index))
            .ok_or_else(|| "timestamp must include Z or a numeric offset".to_owned())?;
        let (clock, offset) = rest.split_at(offset_index);
        let sign = if offset.starts_with('+') {
            1_i64
        } else {
            -1_i64
        };
        let (hours, minutes) = offset[1..]
            .split_once(':')
            .ok_or_else(|| "timestamp offset must be ±HH:MM".to_owned())?;
        let hours = hours
            .parse::<i64>()
            .map_err(|_| "timestamp offset hour is invalid".to_owned())?;
        let minutes = minutes
            .parse::<i64>()
            .map_err(|_| "timestamp offset minute is invalid".to_owned())?;
        if hours > 23 || minutes > 59 {
            return Err("timestamp offset is out of range".to_owned());
        }
        (clock, sign * (hours * 3_600 + minutes * 60))
    };
    let clock = clock.split_once('.').map_or(clock, |(whole, fraction)| {
        if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
            ""
        } else {
            whole
        }
    });
    if clock.is_empty() {
        return Err("timestamp fractional seconds are invalid".to_owned());
    }
    let mut time_parts = clock.split(':');
    let hour = parse_time_part(time_parts.next(), "hour")?;
    let minute = parse_time_part(time_parts.next(), "minute")?;
    let second = parse_time_part(time_parts.next(), "second")?;
    if time_parts.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return Err("timestamp clock is out of range".to_owned());
    }
    let adjusted_year = year - i64::from(month <= 2);
    let era = if adjusted_year >= 0 {
        adjusted_year
    } else {
        adjusted_year - 399
    } / 400;
    let year_of_era = adjusted_year - era * 400;
    let shifted_month = i64::from(month) + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    let seconds = i128::from(days) * 86_400
        + i128::from(hour) * 3_600
        + i128::from(minute) * 60
        + i128::from(second)
        - i128::from(offset_seconds);
    u64::try_from(seconds).map_err(|_| "timestamp precedes the Unix epoch".to_owned())
}

fn parse_time_part(value: Option<&str>, field: &str) -> Result<u32, String> {
    value
        .ok_or_else(|| format!("timestamp {field} is absent"))?
        .parse::<u32>()
        .map_err(|_| format!("timestamp {field} is invalid"))
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitLifecycleEventRequest {
    pub event: ContributionLifecycleEvent,
}

impl SubmitLifecycleEventRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        expected_participation_epoch: u64,
        received_at_unix_seconds: u64,
    ) -> SubmitLifecycleEventCommand {
        SubmitLifecycleEventCommand {
            idempotency_key,
            created_at_unix_seconds: received_at_unix_seconds,
            expected_participation_epoch,
            event: self.event,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PassportProjectionQuery {
    pub owner_presentation_grant_id: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period_starts_at_unix_seconds: u64,
    pub period_ends_at_unix_seconds: u64,
    #[serde(default)]
    pub after_claim_id: Option<String>,
    #[serde(default)]
    pub limit: Option<u16>,
    /// Explicit source applications for cross-application selection, sent as one
    /// comma-separated `sources=<application_id>[,<application_id>...]` query parameter
    /// (`serde_urlencoded` cannot repeat a key). Canonical application ids never contain
    /// commas. Empty or absent reads the caller's own scope only.
    /// Until sharing is published, any application but the caller's own is refused.
    #[serde(default)]
    pub sources: Option<String>,
}

impl PassportProjectionQuery {
    pub fn into_request(self, subject: String) -> OwnerPresentedProjectionRequest {
        OwnerPresentedProjectionRequest {
            subject,
            sources: self
                .sources
                .as_deref()
                .map(|sources| sources.split(',').map(str::to_owned).collect())
                .unwrap_or_default(),
            owner_presentation_grant_id: self.owner_presentation_grant_id,
            purpose: self.purpose,
            recipient: self.recipient,
            period: ContributionPeriod {
                starts_at_unix_seconds: self.period_starts_at_unix_seconds,
                ends_at_unix_seconds: self.period_ends_at_unix_seconds,
            },
            after_claim_id: self.after_claim_id,
            limit: self.limit,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterOwnerPresentationGrantRequest {
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period_starts_at_unix_seconds: u64,
    pub period_ends_at_unix_seconds: u64,
    /// The membership consent revision this registration expects — compare-and-swap
    /// against concurrent lifecycle mutations.
    pub expected_consent_revision: u64,
}

impl RegisterOwnerPresentationGrantRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        owner_presentation_grant_id: String,
        received_at_unix_seconds: u64,
    ) -> RegisterOwnerPresentationGrantCommand {
        RegisterOwnerPresentationGrantCommand {
            idempotency_key,
            created_at_unix_seconds: received_at_unix_seconds,
            owner_presentation_grant_id,
            subject: self.subject,
            purpose: self.purpose,
            recipient: self.recipient,
            period: ContributionPeriod {
                starts_at_unix_seconds: self.period_starts_at_unix_seconds,
                ends_at_unix_seconds: self.period_ends_at_unix_seconds,
            },
            expected_consent_revision: self.expected_consent_revision,
        }
    }
}

/// The read filter for `GET /passport/grants/{grant_id}`: subject selects the membership
/// whose consent state the inspection returns.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantInspectQuery {
    pub subject: String,
}

/// Withdrawal body: the caller names the membership and the consent revision it read.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WithdrawOwnerPresentationGrantRequest {
    pub subject: String,
    pub expected_consent_revision: u64,
}

impl WithdrawOwnerPresentationGrantRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        owner_presentation_grant_id: String,
        received_at_unix_seconds: u64,
    ) -> WithdrawOwnerPresentationGrantCommand {
        WithdrawOwnerPresentationGrantCommand {
            idempotency_key,
            created_at_unix_seconds: received_at_unix_seconds,
            owner_presentation_grant_id,
            subject: self.subject,
            expected_consent_revision: self.expected_consent_revision,
        }
    }
}

/// Supersession body: replacement terms plus the consent revision compare-and-swap.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SupersedeOwnerPresentationGrantRequest {
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period_starts_at_unix_seconds: u64,
    pub period_ends_at_unix_seconds: u64,
    pub expected_consent_revision: u64,
}

impl SupersedeOwnerPresentationGrantRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        owner_presentation_grant_id: String,
        received_at_unix_seconds: u64,
    ) -> SupersedeOwnerPresentationGrantCommand {
        SupersedeOwnerPresentationGrantCommand {
            idempotency_key,
            created_at_unix_seconds: received_at_unix_seconds,
            owner_presentation_grant_id,
            subject: self.subject,
            purpose: self.purpose,
            recipient: self.recipient,
            period: ContributionPeriod {
                starts_at_unix_seconds: self.period_starts_at_unix_seconds,
                ends_at_unix_seconds: self.period_ends_at_unix_seconds,
            },
            expected_consent_revision: self.expected_consent_revision,
        }
    }
}

/// Narrowing body: a strictly contained replacement period plus the consent revision
/// compare-and-swap.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NarrowOwnerPresentationGrantRequest {
    pub subject: String,
    pub period_starts_at_unix_seconds: u64,
    pub period_ends_at_unix_seconds: u64,
    pub expected_consent_revision: u64,
}

impl NarrowOwnerPresentationGrantRequest {
    pub fn into_command(
        self,
        idempotency_key: String,
        owner_presentation_grant_id: String,
        received_at_unix_seconds: u64,
    ) -> NarrowOwnerPresentationGrantCommand {
        NarrowOwnerPresentationGrantCommand {
            idempotency_key,
            created_at_unix_seconds: received_at_unix_seconds,
            owner_presentation_grant_id,
            subject: self.subject,
            period: ContributionPeriod {
                starts_at_unix_seconds: self.period_starts_at_unix_seconds,
                ends_at_unix_seconds: self.period_ends_at_unix_seconds,
            },
            expected_consent_revision: self.expected_consent_revision,
        }
    }
}
impl fmt::Debug for TokenResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TokenResponse")
            .field("access_token", &"[REDACTED]")
            .field("token_type", &self.token_type)
            .field("expires_at", &self.expires_at)
            .field("scope", &self.scope)
            .finish()
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct CanonicalOperationResponse {
    body: Vec<u8>,
}

impl<T> From<ratahq_service::OperationView<T>> for CanonicalOperationResponse {
    fn from(value: ratahq_service::OperationView<T>) -> Self {
        let mut body = Vec::with_capacity(value.result_bytes.len().saturating_add(11));
        body.extend_from_slice(b"{\"result\":");
        body.extend_from_slice(&value.result_bytes);
        body.push(b'}');
        Self { body }
    }
}

impl fmt::Debug for CanonicalOperationResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CanonicalOperationResponse")
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

impl IntoResponse for CanonicalOperationResponse {
    fn into_response(self) -> Response {
        let mut response = Response::new(Body::from(self.body));
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        response
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use super::*;
    use base64::Engine;
    use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

    #[test]
    fn remediation_sec_risk_03_verifying_key_uses_unpadded_url_safe_base64url() {
        let key = [7_u8; 32];
        let encoded = URL_SAFE_NO_PAD.encode(key);
        assert_eq!(encoded.len(), 43);
        let parsed: ClientLifecycleActionRequest = serde_json::from_value(serde_json::json!({
            "action": "rotate-key",
            "key_id": "workload-key-7",
            "verifying_key": encoded,
        }))
        .expect("canonical verifying_key must parse");
        match parsed {
            ClientLifecycleActionRequest::RotateKey { verifying_key, .. } => {
                assert_eq!(verifying_key, key);
            }
            other => {
                panic!("rotate-key fixture must not parse as {other:?}")
            }
        }

        let wire = serde_json::to_value(&ClientLifecycleActionRequest::RotateKey {
            key_id: "workload-key-7".to_owned(),
            verifying_key: key,
        })
        .expect("rotate-key must serialize");
        assert_eq!(wire["verifying_key"], encoded);

        let mut leftover = encoded.clone();
        leftover.replace_range(42.., "B");
        let standard = STANDARD.encode(key);
        for refused in [leftover, standard] {
            assert!(
                serde_json::from_value::<ClientLifecycleActionRequest>(serde_json::json!({
                    "action": "rotate-key",
                    "key_id": "workload-key-7",
                    "verifying_key": refused,
                }))
                .is_err(),
                "noncanonical tail bits and padded standard base64 must refuse: {refused}"
            );
        }
    }
}
