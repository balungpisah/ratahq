//! Business-history vocabulary shared by persistence and consumer transports.

use serde::{Deserialize, Serialize};

macro_rules! business_event_kinds {
    ($($variant:ident => $wire:literal),+ $(,)?) => {
        /// Business event kinds deliberately exclude reads, failed attempts, authentication and
        /// transport telemetry. A successful passport read is not an event in this ledger: history
        /// describes committed business changes, while operational telemetry remains separate.
        #[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
        pub enum BusinessEventKind {
            $(#[serde(rename = $wire)] $variant),+
        }

        impl BusinessEventKind {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $wire),+
                }
            }
        }

        pub const BUSINESS_EVENT_KINDS: &[&str] = &[$($wire),+];
    };
}

business_event_kinds! {
    ClaimSubmitted => "claim-submitted",
    LifecycleChanged => "lifecycle-changed",
    ClientOnboarded => "client-onboarded",
    ClientRotated => "client-rotated",
    ClientDisabled => "client-disabled",
    RegistrationFiled => "registration-filed",
    RegistrationApproved => "registration-approved",
    RegistrationRefused => "registration-refused",
    IdentityCaseOpened => "identity-case-opened",
    IdentityCaseClosed => "identity-case-closed",
    IdentityPersonCanonicalized => "identity-person-canonicalized",
    IdentityPersonCompromised => "identity-person-compromised",
    IdentityProposalFiled => "identity-proposal-filed",
    IdentityProposalApproved => "identity-proposal-approved",
    IdentityProposalWithdrawn => "identity-proposal-withdrawn",
    IdentityProposalRefused => "identity-proposal-refused",
    IdentityProviderRouteRegistered => "identity-provider-route-registered",
    IdentityProviderRouteKeysRotated => "identity-provider-route-keys-rotated",
    IdentityProviderRouteWithdrawn => "identity-provider-route-withdrawn",
    IdentityInvitationRedeemed => "identity-invitation-redeemed",
    IdentityInvitationIssued => "identity-invitation-issued",
    SubjectLeft => "subject-left",
    SubjectBindingLinked => "subject-binding-linked",
    SubjectBindingUnlinked => "subject-binding-unlinked",
    SubjectRecoveryCodesEnrolled => "subject-recovery-codes-enrolled",
    SubjectRecoveryBegun => "subject-recovery-begun",
    SubjectRecoveryContested => "subject-recovery-contested",
    IdentityRecoveryCompleted => "identity-recovery-completed",
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn business_history_vocabulary_matches_public_schemas() {
        let kinds = BUSINESS_EVENT_KINDS
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        for source in [
            include_str!(
                "../../../api/production-consumer-v1/schemas/business-history-event.schema.json"
            ),
            include_str!(
                "../../../api/production-consumer-v1/schemas/business-history-request.schema.json"
            ),
        ] {
            let schema: serde_json::Value = serde_json::from_str(source).unwrap();
            let declared = schema["properties"]["kind"]["enum"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(serde_json::Value::as_str)
                .collect::<BTreeSet<_>>();
            assert_eq!(kinds, declared);
            for name in declared {
                let value = serde_json::Value::String(name.to_owned());
                let kind: BusinessEventKind = serde_json::from_value(value.clone()).unwrap();
                assert_eq!(kind.as_str(), name);
                assert_eq!(serde_json::to_value(kind).unwrap(), value);
            }
        }
    }
}
