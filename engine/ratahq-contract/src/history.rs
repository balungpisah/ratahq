//! Business-history vocabulary and the history filter grammar shared by persistence and
//! consumer transports.

use serde::{Deserialize, Serialize};

use crate::{
    HistoryQueryError, MAX_HISTORY_LIMIT, valid_business_event_kind, valid_history_cursor,
};

/// Bound on the `state` and `query` text filters, in bytes.
pub const MAX_HISTORY_TEXT_BYTES: usize = 512;

/// The JSON form of a business-history filter (`business-history-request.schema.json`). The
/// management query string carries the same fields as `cursor`, `limit`, `from`, `to`, `kind`,
/// `state` and `query`; both forms are checked by the same field rules. `null` and an absent
/// field mean the same thing and serialise as absent.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_unix_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_unix_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}

impl HistoryFilter {
    pub fn validate(&self) -> Result<(), HistoryQueryError> {
        if let Some(cursor) = &self.cursor {
            check_cursor(cursor)?;
        }
        if let Some(limit) = self.limit {
            check_limit(limit)?;
        }
        if let Some(kind) = &self.kind {
            check_kind(kind)?;
        }
        for text in [&self.state, &self.query].into_iter().flatten() {
            check_text(text)?;
        }
        check_range(self.from_unix_seconds, self.to_unix_seconds)
    }
}

pub(crate) fn check_cursor(value: &str) -> Result<(), HistoryQueryError> {
    if valid_history_cursor(value) {
        Ok(())
    } else {
        Err(HistoryQueryError::InvalidCursor)
    }
}

pub(crate) fn check_limit(value: u16) -> Result<(), HistoryQueryError> {
    if (1..=MAX_HISTORY_LIMIT).contains(&value) {
        Ok(())
    } else {
        Err(HistoryQueryError::InvalidLimit)
    }
}

pub(crate) fn check_kind(value: &str) -> Result<(), HistoryQueryError> {
    if valid_business_event_kind(value) {
        Ok(())
    } else {
        Err(HistoryQueryError::InvalidQuery)
    }
}

pub(crate) fn check_text(value: &str) -> Result<(), HistoryQueryError> {
    if value.is_empty()
        || value.len() > MAX_HISTORY_TEXT_BYTES
        || value.chars().any(char::is_control)
    {
        Err(HistoryQueryError::InvalidQuery)
    } else {
        Ok(())
    }
}

pub(crate) fn check_range(from: Option<u64>, to: Option<u64>) -> Result<(), HistoryQueryError> {
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        Err(HistoryQueryError::InvalidRange)
    } else {
        Ok(())
    }
}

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
    ClientRenewed => "client-renewed",
    ApplicationSuspended => "application-suspended",
    ApplicationReactivated => "application-reactivated",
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
    MembershipEnrolled => "membership-enrolled",
    SubjectLeft => "subject-left",
    SubjectLeaveCancelled => "subject-leave-cancelled",
    SubjectBindingLinked => "subject-binding-linked",
    SubjectBindingUnlinked => "subject-binding-unlinked",
    SubjectRecoveryCodesEnrolled => "subject-recovery-codes-enrolled",
    SubjectRecoveryBegun => "subject-recovery-begun",
    SubjectRecoveryContested => "subject-recovery-contested",
    IdentityRecoveryCompleted => "identity-recovery-completed",
    SubjectPasskeyAdded => "subject-passkey-added",
    SubjectPasskeyRemovalRequested => "subject-passkey-removal-requested",
    SubjectPasskeyRemovalCancelled => "subject-passkey-removal-cancelled",
    IdentityReturnNoticeMade => "identity-return-notice-made",
    IdentityReturnNoticeRecorded => "identity-return-notice-recorded",
    IdentityReturnStopped => "identity-return-stopped",
    IdentityReturnObjected => "identity-return-objected",
    SubjectReturnCompleted => "subject-return-completed",
    SubjectOpenLeaveDecided => "subject-open-leave-decided",
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn filter(value: serde_json::Value) -> Result<HistoryFilter, HistoryQueryError> {
        let filter: HistoryFilter =
            serde_json::from_value(value).map_err(|_| HistoryQueryError::InvalidQuery)?;
        filter.validate().map(|()| filter)
    }

    #[test]
    fn history_filter_accepts_the_schema_shape_and_drops_nulls() {
        let accepted = filter(serde_json::json!({
            "cursor": "abc-_09",
            "limit": 200,
            "from_unix_seconds": 5,
            "to_unix_seconds": 5,
            "kind": "claim-submitted",
            "state": "active",
            "query": "a".repeat(MAX_HISTORY_TEXT_BYTES),
        }))
        .unwrap();
        assert_eq!(accepted.limit, Some(200));
        let nulls = filter(serde_json::json!({
            "cursor": null, "from_unix_seconds": null, "to_unix_seconds": null,
            "kind": null, "state": null, "query": null,
        }))
        .unwrap();
        assert_eq!(nulls, HistoryFilter::default());
        assert_eq!(serde_json::to_value(&nulls).unwrap(), serde_json::json!({}));
    }

    #[test]
    fn history_filter_refusals_use_the_query_grammar_classes() {
        use HistoryQueryError::*;
        let long = "a".repeat(MAX_HISTORY_TEXT_BYTES + 1);
        for (value, expected) in [
            (serde_json::json!({"cursor": ""}), InvalidCursor),
            (serde_json::json!({"cursor": "a/b"}), InvalidCursor),
            (serde_json::json!({"limit": 0}), InvalidLimit),
            (serde_json::json!({"limit": 201}), InvalidLimit),
            (
                serde_json::json!({"kind": "claim-reinstated"}),
                InvalidQuery,
            ),
            (serde_json::json!({"state": ""}), InvalidQuery),
            (serde_json::json!({"query": "a\nb"}), InvalidQuery),
            (serde_json::json!({"query": long}), InvalidQuery),
            (
                serde_json::json!({"from_unix_seconds": 2, "to_unix_seconds": 1}),
                InvalidRange,
            ),
            (serde_json::json!({"client_id": "client-one"}), InvalidQuery),
            (serde_json::json!({"from_unix_seconds": -1}), InvalidQuery),
        ] {
            assert_eq!(filter(value.clone()), Err(expected), "{value}");
        }
    }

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
