//! Consumer command names and accepted flags. Dispatch is exhaustive over `Command`.

pub(super) struct FlagContract {
    pub(super) required: &'static [&'static str],
    optional: &'static [&'static str],
}

impl FlagContract {
    pub(super) fn allows(&self, name: &str) -> bool {
        self.required.contains(&name) || self.optional.contains(&name)
    }
}

macro_rules! commands {
    ($($($variant:ident => $name:literal)|+ {
        required: [$($required:literal),* $(,)?],
        optional: [$($optional:literal),* $(,)?]
    }),+ $(,)?) => {
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub(super) enum Command {
            $($($variant,)+)+
        }

        impl Command {
            pub(super) fn parse(name: &str) -> Result<Self, String> {
                match name {
                    $($($name => Ok(Self::$variant),)+)+
                    _ => Err(format!("usage: unknown command {name}")),
                }
            }

            pub(super) fn flags(self) -> FlagContract {
                match self {
                    $($(Self::$variant)|+ => FlagContract {
                        required: &[$($required),*],
                        optional: &[$($optional),*],
                    }),+
                }
            }
        }
    };
}

commands! {
    KeyGenerate => "key generate" {
        required: ["client-id", "key-id", "output"],
        optional: []
    },
    KeyPublic => "key public" {
        required: ["credential"],
        optional: []
    },
    Onboard => "onboard" {
        required: ["base-url", "credential", "application-id"],
        optional: ["token-audience", "idempotency-key", "prepared-request"]
    },
    ManageClientLifecycle => "manage-client-lifecycle" {
        required: ["base-url", "credential", "client-id", "input"],
        optional: ["token-audience", "idempotency-key"]
    },
    ManageApplicationLifecycle => "manage-application-lifecycle" {
        required: ["base-url", "credential", "application-id", "input"],
        optional: ["token-audience", "idempotency-key"]
    },
    GetClientLifecycleOperation => "get-client-lifecycle-operation"
    | GetManagementOperation => "get-management-operation" {
        required: ["base-url", "credential", "operation-id"],
        optional: ["token-audience"]
    },
    SubmitTypedClaim => "submit-typed-claim" {
        required: ["base-url", "credential", "input", "expected-participation-epoch", "owner-presentation-grant-id"],
        optional: ["token-audience", "idempotency-key"]
    },
    SubmitLifecycleEvent => "submit-lifecycle-event" {
        required: ["base-url", "credential", "input", "expected-participation-epoch"],
        optional: ["token-audience", "idempotency-key"]
    },
    EnrolMember => "enrol-member" {
        required: ["base-url", "credential", "account-ref"],
        optional: ["token-audience", "idempotency-key"]
    },
    GetMembership => "get-membership" {
        required: ["base-url", "credential", "membership-handle"],
        optional: ["token-audience"]
    },
    IssueMembershipInvitation => "issue-membership-invitation" {
        required: ["base-url", "credential", "membership-handle", "input"],
        optional: ["token-audience", "idempotency-key"]
    },
    SubmitEvidenceRecord => "submit-evidence-record"
    | SubmitEvidenceTransition => "submit-evidence-transition" {
        required: ["base-url", "credential", "input"],
        optional: ["token-audience"]
    },
    SignEvidenceRecord => "sign-evidence-record"
    | SignEvidenceTransition => "sign-evidence-transition" {
        required: ["credential", "input"],
        optional: []
    },
    GetAccess => "get-access" {
        required: ["base-url", "credential"],
        optional: ["token-audience"]
    },
    GetPlatformHandle => "get-platform-handle" {
        required: ["base-url", "credential"],
        optional: ["token-audience"]
    },
    GetDisputeState => "get-dispute-state" {
        required: ["base-url", "credential", "claim-id"],
        optional: ["token-audience"]
    },
    GetManagementDisputeState => "get-management-dispute-state" {
        required: ["base-url", "credential", "application-id", "claim-id"],
        optional: ["token-audience"]
    },
    RegisterGrant => "register-grant"
    | WithdrawGrant => "withdraw-grant"
    | SupersedeGrant => "supersede-grant"
    | NarrowGrant => "narrow-grant" {
        required: ["base-url", "credential", "input", "owner-presentation-grant-id"],
        optional: ["token-audience", "idempotency-key"]
    },
    InspectGrant => "inspect-grant" {
        required: ["base-url", "credential", "subject", "owner-presentation-grant-id"],
        optional: ["token-audience"]
    },
    DeriveReliability => "derive-reliability"
    | ProjectRoomModeration => "project-room-moderation"
    | GetTrustOpinion => "get-trust-opinion" {
        required: ["base-url", "credential", "input"],
        optional: ["token-audience"]
    },
    GetPassportProjection => "get-passport-projection" {
        required: ["base-url", "credential", "subject", "owner-presentation-grant-id", "purpose", "recipient", "period-start", "period-end"],
        optional: ["token-audience", "after-claim-id", "sources", "limit"]
    },
    GetHistory => "get-history" {
        required: ["base-url", "credential"],
        optional: ["token-audience", "input"]
    },
    GetHistoryDetail => "get-history-detail" {
        required: ["base-url", "credential", "event-id"],
        optional: ["token-audience"]
    },
    FileRegistrationRequest => "file-registration-request" {
        required: ["base-url", "credential", "input"],
        optional: ["token-audience", "idempotency-key"]
    },
}
