//! Fail-closed release authority for the deferred contextual-orientation channel.
//!
//! This module can validate a future release packet, but is intentionally not connected to a
//! consumer request or to contextual execution. A technical result is evidence, never authority.

use serde::{Deserialize, Serialize};

pub const TWO_CHANNEL_PREREGISTRATION_SCHEMA: &str =
    "ratahq.two-channel.synthetic-heldout-preregistration.v1";
pub const TWO_CHANNEL_CANDIDATE_ID: &str = "social-r1of2-d1-l4-trim2--confidence-n4-delta1of20";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FrozenTechnicalAdvancement {
    pub preregistration_schema: String,
    pub candidate_id: String,
    pub preregistration_sha256: String,
    pub implementation_commit: String,
    pub heldout_result_sha256: String,
    pub interpretation_sha256: String,
    pub passed: bool,
    pub direct_evidence_byte_preserved: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExternalAuthorizationLifecycle {
    Active,
    RolledBack,
    Revoked,
    Deleted,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalProductionAuthorization {
    pub authorization_id: String,
    pub technical_advancement_sha256: String,
    pub authority_epoch: u64,
    pub not_before_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
    pub lifecycle: ExternalAuthorizationLifecycle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContextualReleaseRefusal {
    TechnicalPackageAbsent,
    TechnicalPackageMismatch,
    TechnicalResultFailed,
    ExternalAuthorizationAbsent,
    ExternalAuthorizationMismatch,
    ExternalAuthorizationStale,
    ExternalAuthorizationInactive,
    AuthorityEpochStale,
    MonitoringRollback,
    UnknownControl,
}

/// Process-owned expectation frozen before a held-out result is inspected. It is not constructible
/// from a consumer submission. A later production integration must authenticate both artifacts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContextualReleaseAuthority {
    expected_technical: FrozenTechnicalAdvancement,
    expected_technical_sha256: String,
    minimum_authority_epoch: u64,
}

impl ContextualReleaseAuthority {
    pub fn from_frozen_expectation(
        expected_technical: FrozenTechnicalAdvancement,
        expected_technical_sha256: String,
        minimum_authority_epoch: u64,
    ) -> Self {
        Self {
            expected_technical,
            expected_technical_sha256,
            minimum_authority_epoch,
        }
    }

    pub fn authorize(
        &self,
        technical: Option<&FrozenTechnicalAdvancement>,
        technical_sha256: Option<&str>,
        external: Option<&ExternalProductionAuthorization>,
        now: u64,
        monitoring_rollback: bool,
        control_is_known: bool,
    ) -> Result<(), ContextualReleaseRefusal> {
        if monitoring_rollback {
            return Err(ContextualReleaseRefusal::MonitoringRollback);
        }
        if !control_is_known {
            return Err(ContextualReleaseRefusal::UnknownControl);
        }
        let technical = technical.ok_or(ContextualReleaseRefusal::TechnicalPackageAbsent)?;
        let digest = technical_sha256.ok_or(ContextualReleaseRefusal::TechnicalPackageAbsent)?;
        if !technical.passed {
            return Err(ContextualReleaseRefusal::TechnicalResultFailed);
        }
        if technical != &self.expected_technical
            || digest != self.expected_technical_sha256
            || technical.preregistration_schema != TWO_CHANNEL_PREREGISTRATION_SCHEMA
            || technical.candidate_id != TWO_CHANNEL_CANDIDATE_ID
            || !is_sha256(&technical.preregistration_sha256)
            || !is_sha256(&technical.heldout_result_sha256)
            || !is_sha256(&technical.interpretation_sha256)
            || !is_commit(&technical.implementation_commit)
            || !technical.direct_evidence_byte_preserved
        {
            return Err(ContextualReleaseRefusal::TechnicalPackageMismatch);
        }
        let external = external.ok_or(ContextualReleaseRefusal::ExternalAuthorizationAbsent)?;
        if external.technical_advancement_sha256 != digest || external.authorization_id.is_empty() {
            return Err(ContextualReleaseRefusal::ExternalAuthorizationMismatch);
        }
        if external.lifecycle != ExternalAuthorizationLifecycle::Active {
            return Err(ContextualReleaseRefusal::ExternalAuthorizationInactive);
        }
        if external.authority_epoch < self.minimum_authority_epoch {
            return Err(ContextualReleaseRefusal::AuthorityEpochStale);
        }
        if now < external.not_before_unix_seconds || now >= external.expires_at_unix_seconds {
            return Err(ContextualReleaseRefusal::ExternalAuthorizationStale);
        }
        Ok(())
    }
}

fn is_sha256(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_commit(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(passed: bool) -> FrozenTechnicalAdvancement {
        FrozenTechnicalAdvancement {
            preregistration_schema: TWO_CHANNEL_PREREGISTRATION_SCHEMA.into(),
            candidate_id: TWO_CHANNEL_CANDIDATE_ID.into(),
            preregistration_sha256: format!("sha256:{}", "1".repeat(64)),
            implementation_commit: "2".repeat(40),
            heldout_result_sha256: format!("sha256:{}", "3".repeat(64)),
            interpretation_sha256: format!("sha256:{}", "4".repeat(64)),
            passed,
            direct_evidence_byte_preserved: true,
        }
    }

    fn external(lifecycle: ExternalAuthorizationLifecycle) -> ExternalProductionAuthorization {
        ExternalProductionAuthorization {
            authorization_id: "external-release-1".into(),
            technical_advancement_sha256: format!("sha256:{}", "5".repeat(64)),
            authority_epoch: 7,
            not_before_unix_seconds: 100,
            expires_at_unix_seconds: 200,
            lifecycle,
        }
    }

    #[test]
    fn exact_package_and_separate_current_external_authority_are_both_required() {
        let expected = package(true);
        let digest = format!("sha256:{}", "5".repeat(64));
        let authority = ContextualReleaseAuthority::from_frozen_expectation(
            expected.clone(),
            digest.clone(),
            7,
        );
        assert_eq!(
            authority.authorize(
                Some(&expected),
                Some(&digest),
                Some(&external(ExternalAuthorizationLifecycle::Active)),
                150,
                false,
                true
            ),
            Ok(())
        );
        assert_eq!(
            authority.authorize(Some(&expected), Some(&digest), None, 150, false, true),
            Err(ContextualReleaseRefusal::ExternalAuthorizationAbsent)
        );
        assert_eq!(
            authority.authorize(
                None,
                None,
                Some(&external(ExternalAuthorizationLifecycle::Active)),
                150,
                false,
                true
            ),
            Err(ContextualReleaseRefusal::TechnicalPackageAbsent)
        );
    }

    #[test]
    fn failure_staleness_digest_drift_rollback_unknown_control_and_inactive_lifecycle_refuse() {
        let expected = package(true);
        let digest = format!("sha256:{}", "5".repeat(64));
        let authority = ContextualReleaseAuthority::from_frozen_expectation(
            expected.clone(),
            digest.clone(),
            7,
        );
        let active = external(ExternalAuthorizationLifecycle::Active);
        let failed = package(false);
        assert_eq!(
            authority.authorize(
                Some(&failed),
                Some(&digest),
                Some(&active),
                150,
                false,
                true
            ),
            Err(ContextualReleaseRefusal::TechnicalResultFailed)
        );
        assert_eq!(
            authority.authorize(
                Some(&expected),
                Some("sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
                Some(&active),
                150,
                false,
                true
            ),
            Err(ContextualReleaseRefusal::TechnicalPackageMismatch)
        );
        assert_eq!(
            authority.authorize(
                Some(&expected),
                Some(&digest),
                Some(&active),
                200,
                false,
                true
            ),
            Err(ContextualReleaseRefusal::ExternalAuthorizationStale)
        );
        assert_eq!(
            authority.authorize(
                Some(&expected),
                Some(&digest),
                Some(&active),
                150,
                true,
                true
            ),
            Err(ContextualReleaseRefusal::MonitoringRollback)
        );
        assert_eq!(
            authority.authorize(
                Some(&expected),
                Some(&digest),
                Some(&active),
                150,
                false,
                false
            ),
            Err(ContextualReleaseRefusal::UnknownControl)
        );
        for lifecycle in [
            ExternalAuthorizationLifecycle::RolledBack,
            ExternalAuthorizationLifecycle::Revoked,
            ExternalAuthorizationLifecycle::Deleted,
        ] {
            assert_eq!(
                authority.authorize(
                    Some(&expected),
                    Some(&digest),
                    Some(&external(lifecycle)),
                    150,
                    false,
                    true
                ),
                Err(ContextualReleaseRefusal::ExternalAuthorizationInactive)
            );
        }
    }
}
