//! One-use, fail-closed execution boundary for the concealed synthetic held-out campaign.
//!
//! This is an internal process boundary, not independent custody. The seed is private and is only
//! borrowed by the campaign callback after exact-lineage verification and irreversible consume.

use std::{
    fs::OpenOptions,
    io::Write,
    path::Path,
    sync::atomic::{AtomicU8, Ordering},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{
    rational::Rational, two_channel_passport::run_selected_synthetic_heldout,
    two_channel_preregistration::TwoChannelPreregistration,
};

const AVAILABLE: u8 = 0;
const CONSUMED: u8 = 1;

/// Unforgeable outside this module; created only after the one-use custody boundary is consumed.
pub(crate) struct HeldoutRunCapability(());

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum SyntheticExecutionError {
    #[error("synthetic internal authority, custody, or lineage refused")]
    AuthorityRefused,
    #[error("held-out capability was already consumed")]
    AlreadyConsumed,
    #[error("held-out campaign failed after capability consumption: {0}")]
    CampaignFailed(String),
    #[error("held-out result violates immutable preregistered interpretation")]
    InterpretationFailed,
}

/// The only scientific values an executor may return to the interpretation boundary.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HeldoutMeasurements {
    pub direct_evidence_before_sha256: String,
    pub direct_evidence_after_sha256: String,
    pub eligible_publication_count: u32,
    pub published_count: u32,
    pub publications_without_positive_trace_raw_credit: u32,
    pub maximum_aggregate_brier_harm: Rational,
    pub maximum_cohort_brier_harm: Rational,
    pub worst_matched_cell_brier_harm: Rational,
    pub all_anchor_counts_executed: bool,
    pub canonical_cell_set_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ImmutableInterpretation {
    pub preregistration_sha256: String,
    pub verdict: String,
    pub disposition: String,
    pub representative_validity_authorized: bool,
    pub external_pilot_authorized: bool,
    pub production_authorized: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SyntheticHeldoutResult {
    pub measurements: HeldoutMeasurements,
    pub interpretation: ImmutableInterpretation,
}

#[derive(Serialize)]
struct DurableConsumption<'a> {
    schema_version: &'static str,
    preregistration_sha256: &'a str,
    authority_sha256: &'a str,
    state: &'static str,
}

/// In-memory synthetic custodian. It deliberately has no seed getter, clone, reset, or retry API.
pub struct SyntheticHeldoutCustody {
    preregistration_sha256: String,
    authority_sha256: String,
    seed_secret: String,
    state: AtomicU8,
}

impl SyntheticHeldoutCustody {
    pub fn seal(
        preregistration: &TwoChannelPreregistration,
        authority_document: &[u8],
        seed_secret: String,
    ) -> Result<Self, SyntheticExecutionError> {
        preregistration
            .validate()
            .map_err(|_| SyntheticExecutionError::AuthorityRefused)?;
        if authority_document.is_empty()
            || sha256(seed_secret.as_bytes()) != preregistration.heldout.seed_commitment_sha256
        {
            return Err(SyntheticExecutionError::AuthorityRefused);
        }
        Ok(Self {
            preregistration_sha256: preregistration
                .canonical_sha256()
                .map_err(|_| SyntheticExecutionError::AuthorityRefused)?,
            authority_sha256: sha256(authority_document),
            seed_secret,
            state: AtomicU8::new(AVAILABLE),
        })
    }

    pub fn execute_once<F>(
        &self,
        preregistration: &TwoChannelPreregistration,
        authority_document: &[u8],
        campaign: F,
    ) -> Result<ImmutableInterpretation, SyntheticExecutionError>
    where
        F: FnOnce(&str) -> Result<HeldoutMeasurements, SyntheticExecutionError>,
    {
        preregistration
            .validate()
            .map_err(|_| SyntheticExecutionError::AuthorityRefused)?;
        let digest = preregistration
            .canonical_sha256()
            .map_err(|_| SyntheticExecutionError::AuthorityRefused)?;
        if digest != self.preregistration_sha256
            || authority_document.is_empty()
            || sha256(authority_document) != self.authority_sha256
        {
            return Err(SyntheticExecutionError::AuthorityRefused);
        }

        // Consumption precedes seed access and campaign invocation. Every subsequent error burns
        // the capability permanently; there is no outcome-dependent retry surface.
        self.state
            .compare_exchange(AVAILABLE, CONSUMED, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| SyntheticExecutionError::AlreadyConsumed)?;
        let measurements = campaign(&self.seed_secret)?;
        interpret(preregistration, digest, measurements)
    }

    pub fn execute_selected_campaign_once(
        &self,
        preregistration: &TwoChannelPreregistration,
        authority_document: &[u8],
    ) -> Result<ImmutableInterpretation, SyntheticExecutionError> {
        self.execute_once(preregistration, authority_document, |seed| {
            let capability = HeldoutRunCapability(());
            let result = run_selected_synthetic_heldout(seed, &capability)
                .map_err(|error| SyntheticExecutionError::CampaignFailed(error.to_string()))?;
            Ok(HeldoutMeasurements {
                direct_evidence_before_sha256: result.direct_evidence_before_sha256,
                direct_evidence_after_sha256: result.direct_evidence_after_sha256,
                eligible_publication_count: result.eligible_publication_count,
                published_count: result.published_count,
                publications_without_positive_trace_raw_credit: result
                    .publications_without_positive_trace_raw_credit,
                maximum_aggregate_brier_harm: result.maximum_aggregate_brier_harm,
                maximum_cohort_brier_harm: result.maximum_cohort_brier_harm,
                worst_matched_cell_brier_harm: result.worst_matched_cell_brier_harm,
                all_anchor_counts_executed: result.all_anchor_counts_executed,
                canonical_cell_set_sha256: result.canonical_cell_set_sha256,
            })
        })
    }

    /// Atomically persist consumption before seed access or candidate execution. The marker is
    /// never removed, including on campaign or interpretation failure, so process restart cannot
    /// recreate the one-use capability.
    pub fn execute_selected_campaign_once_durable(
        &self,
        preregistration: &TwoChannelPreregistration,
        authority_document: &[u8],
        consumption_marker: &Path,
    ) -> Result<SyntheticHeldoutResult, SyntheticExecutionError> {
        preregistration
            .validate()
            .map_err(|_| SyntheticExecutionError::AuthorityRefused)?;
        let digest = preregistration
            .canonical_sha256()
            .map_err(|_| SyntheticExecutionError::AuthorityRefused)?;
        if digest != self.preregistration_sha256
            || authority_document.is_empty()
            || sha256(authority_document) != self.authority_sha256
        {
            return Err(SyntheticExecutionError::AuthorityRefused);
        }
        self.state
            .compare_exchange(AVAILABLE, CONSUMED, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| SyntheticExecutionError::AlreadyConsumed)?;
        let marker = DurableConsumption {
            schema_version: "ratahq.two-channel.synthetic-heldout-consumption.v1",
            preregistration_sha256: &digest,
            authority_sha256: &self.authority_sha256,
            state: "consumed-before-seed-access",
        };
        let marker_bytes =
            serde_json::to_vec(&marker).map_err(|_| SyntheticExecutionError::AuthorityRefused)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(consumption_marker)
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    SyntheticExecutionError::AlreadyConsumed
                } else {
                    SyntheticExecutionError::AuthorityRefused
                }
            })?;
        file.write_all(&marker_bytes)
            .and_then(|()| file.sync_all())
            .map_err(|_| SyntheticExecutionError::AuthorityRefused)?;

        let capability = HeldoutRunCapability(());
        let result = run_selected_synthetic_heldout(&self.seed_secret, &capability)
            .map_err(|error| SyntheticExecutionError::CampaignFailed(error.to_string()))?;
        let measurements = HeldoutMeasurements {
            direct_evidence_before_sha256: result.direct_evidence_before_sha256,
            direct_evidence_after_sha256: result.direct_evidence_after_sha256,
            eligible_publication_count: result.eligible_publication_count,
            published_count: result.published_count,
            publications_without_positive_trace_raw_credit: result
                .publications_without_positive_trace_raw_credit,
            maximum_aggregate_brier_harm: result.maximum_aggregate_brier_harm,
            maximum_cohort_brier_harm: result.maximum_cohort_brier_harm,
            worst_matched_cell_brier_harm: result.worst_matched_cell_brier_harm,
            all_anchor_counts_executed: result.all_anchor_counts_executed,
            canonical_cell_set_sha256: result.canonical_cell_set_sha256,
        };
        let interpretation = interpret(preregistration, digest, measurements.clone())?;
        Ok(SyntheticHeldoutResult {
            measurements,
            interpretation,
        })
    }
}

fn interpret(
    preregistration: &TwoChannelPreregistration,
    preregistration_sha256: String,
    m: HeldoutMeasurements,
) -> Result<ImmutableInterpretation, SyntheticExecutionError> {
    let pass = m.canonical_cell_set_sha256 == preregistration.heldout.canonical_cell_set_sha256
        && m.direct_evidence_before_sha256 == m.direct_evidence_after_sha256
        && m.publications_without_positive_trace_raw_credit == 0
        && m.eligible_publication_count > 0
        && u64::from(m.published_count) * 371 >= u64::from(m.eligible_publication_count) * 28
        && m.maximum_aggregate_brier_harm <= Rational::zero()
        && m.maximum_cohort_brier_harm <= Rational::zero()
        && m.worst_matched_cell_brier_harm <= Rational::new(1, 40)
        && m.all_anchor_counts_executed;
    Ok(ImmutableInterpretation {
        preregistration_sha256,
        verdict: if pass { "pass" } else { "fail" }.into(),
        disposition: if pass {
            "technical-advancement-package"
        } else {
            "terminal-rejection-no-tuning-no-rerun"
        }
        .into(),
        representative_validity_authorized: false,
        external_pilot_authorized: false,
        production_authorized: false,
    })
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::two_channel_preregistration::TwoChannelPreregistration;

    fn prereg(seed: &str) -> TwoChannelPreregistration {
        let z = "0".repeat(64);
        TwoChannelPreregistration::from_digests(
            &"1".repeat(40),
            &z,
            &z,
            &z,
            &"2".repeat(64),
            &sha256(seed.as_bytes()),
        )
        .unwrap()
    }

    fn passing(cell: String) -> HeldoutMeasurements {
        HeldoutMeasurements {
            direct_evidence_before_sha256: "3".repeat(64),
            direct_evidence_after_sha256: "3".repeat(64),
            eligible_publication_count: 371,
            published_count: 28,
            publications_without_positive_trace_raw_credit: 0,
            maximum_aggregate_brier_harm: Rational::zero(),
            maximum_cohort_brier_harm: Rational::zero(),
            worst_matched_cell_brier_harm: Rational::new(1, 40),
            all_anchor_counts_executed: true,
            canonical_cell_set_sha256: cell,
        }
    }

    #[test]
    fn consumes_before_outcome_and_refuses_replay() {
        let p = prereg("concealed");
        let custody =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        let result = custody
            .execute_once(&p, b"internal approval", |_| Ok(passing("2".repeat(64))))
            .unwrap();
        assert_eq!(result.disposition, "technical-advancement-package");
        assert_eq!(
            custody.execute_once(&p, b"internal approval", |_| unreachable!()),
            Err(SyntheticExecutionError::AlreadyConsumed)
        );
        assert!(!result.production_authorized && !result.external_pilot_authorized);
    }

    #[test]
    fn failure_burns_and_tampering_fails_closed_without_consuming() {
        let p = prereg("concealed");
        let custody =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        assert_eq!(
            custody.execute_once(&p, b"tampered", |_| unreachable!()),
            Err(SyntheticExecutionError::AuthorityRefused)
        );
        assert_eq!(
            custody.execute_once(&p, b"internal approval", |_| Err(
                SyntheticExecutionError::CampaignFailed("diagnostic failure".into())
            )),
            Err(SyntheticExecutionError::CampaignFailed(
                "diagnostic failure".into()
            ))
        );
        assert_eq!(
            custody.execute_once(&p, b"internal approval", |_| unreachable!()),
            Err(SyntheticExecutionError::AlreadyConsumed)
        );
    }

    #[test]
    fn immutable_rules_fail_positive_credit_and_direct_preservation() {
        let p = prereg("concealed");
        let custody =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        let result = custody
            .execute_once(&p, b"internal approval", |_| {
                let mut m = passing("2".repeat(64));
                m.publications_without_positive_trace_raw_credit = 1;
                m.direct_evidence_after_sha256 = "4".repeat(64);
                Ok(m)
            })
            .unwrap();
        assert_eq!(result.verdict, "fail");
        assert_eq!(result.disposition, "terminal-rejection-no-tuning-no-rerun");
    }

    #[test]
    fn selected_runner_completes_for_a_public_non_evaluation_smoke_seed() {
        run_selected_synthetic_heldout("public-runner-smoke-seed-v1", &HeldoutRunCapability(()))
            .unwrap();
    }
}
