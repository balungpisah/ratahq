//! Single owning transaction for one claimed v6 campaign run.
//!
//! This module is the frozen owning v6 path: it alone turns a verified custody chain plus a
//! commitment-matching runtime seed into one `PreparedV6AuditPayload`. Every binding identity
//! comes from the independently signed approval lineage rather than the caller, custody is
//! verified before the seed is touched, and the produced report is byte-identical to the
//! committed-audit recomputation an offline verifier later performs.
//!
//! In-flight expiry policy: this owner rechecks liveness before each claimed held-out seed
//! generation, runner execution, calibration, and final assembly. An expired claim cannot start
//! that next unit of work. Already-started training or an in-flight seam is not cancelled; the
//! contract is boundary refusal, not hard real-time interruption.

use crate::{
    OracleError,
    replacement_preregistration_v6::{
        FROZEN_V6_IMPLEMENTATION_BASELINE, ReplacementPreregistrationV6,
    },
    successor_runner::{
        ExecutedCellBundle, RunnerBinding, SuccessorReport, analyze_claimed_campaign,
    },
    successor_v6_audit::PreparedV6AuditPayload,
    successor_v6_custody::{
        ApprovalReceipt, CampaignLineage, CheckpointEvidence, CheckpointTracker, CustodyReceipt,
        TrustedCustodyPolicy, VerifiedApproval, VerifiedClaim, verify_claim,
    },
    successor_world::{
        CanonicalMechanismView, CellIdentity, ControlIdentity, EvaluatorControlShell,
        ImplementationIdentity, MatchIdentity, MatchSeedCommitmentManifest, SplitIdentity,
        TrackedSeedPlan, TreatmentFamily, VerifiedRuntimeSeed, canonical_heldout_cell_set_sha256,
        canonical_match_id, claimed_campaign_match_seed_manifest,
        generate_claimed_campaign_heldout_world, generate_nonheldout_world,
    },
};

/// Evidence of exactly one claimed run: the prepared payload plus the live claim and checkpoint
/// tracker the external payload-digest commit must consume next.
#[allow(dead_code)]
pub(crate) struct ClaimedCampaignRun {
    pub(crate) prepared: PreparedV6AuditPayload,
    pub(crate) claim: VerifiedClaim,
    pub(crate) tracker: CheckpointTracker,
}

/// Deterministic scientific artifacts separated from the one-use custody handles that own
/// publication. Tests clone these artifacts to exercise publication transitions without rerunning
/// the same synthetic campaign for every transport outcome.
#[cfg_attr(test, derive(Clone))]
struct ClaimedCampaignArtifacts {
    match_seed_commitment_manifest: MatchSeedCommitmentManifest,
    training: Vec<ExecutedCellBundle>,
    heldout: Vec<ExecutedCellBundle>,
    report: SuccessorReport,
}

/// Execute one complete claimed campaign. The custody chain is verified first, the frozen lineage
/// supplies every scientific binding, and no seed byte is interpreted before the claim is live.
///
/// Wall time is sampled from the trusted clock inside this function: a caller cannot supply a
/// timestamp, so no caller can shift the signed claim interval or inflate the monotonic deadline
/// the seam checks enforce. Tests steer the same clock through `FakeUnixClock`.
#[allow(dead_code)]
pub(crate) fn run_claimed_campaign(
    signed_approval_receipt_json: &[u8],
    genesis_checkpoint_json: &[u8],
    signed_claim_receipt_json: &[u8],
    claim_checkpoint_json: &[u8],
    policy: &TrustedCustodyPolicy,
    seed_secret: &str,
) -> Result<ClaimedCampaignRun, OracleError> {
    run_claimed_campaign_with_after_training(
        signed_approval_receipt_json,
        genesis_checkpoint_json,
        signed_claim_receipt_json,
        claim_checkpoint_json,
        policy,
        seed_secret,
        &mut || Ok(()),
    )
}

/// Same owning path, with a test hook after each training cell so a fake clock can expire before
/// the next held-out seed generation.
#[allow(dead_code)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_claimed_campaign_with_after_training(
    signed_approval_receipt_json: &[u8],
    genesis_checkpoint_json: &[u8],
    signed_claim_receipt_json: &[u8],
    claim_checkpoint_json: &[u8],
    policy: &TrustedCustodyPolicy,
    seed_secret: &str,
    after_training: &mut dyn FnMut() -> Result<(), OracleError>,
) -> Result<ClaimedCampaignRun, OracleError> {
    let approval_receipt =
        ApprovalReceipt::from_json(signed_approval_receipt_json).map_err(custody_refused)?;
    let approval = policy
        .verify_approval(&approval_receipt)
        .map_err(custody_refused)?;
    let genesis =
        CheckpointEvidence::from_json(genesis_checkpoint_json).map_err(custody_refused)?;
    let mut tracker =
        CheckpointTracker::bootstrap(&genesis, approval.campaign_digest_sha256(), policy)
            .map_err(custody_refused)?;
    let claim_receipt =
        CustodyReceipt::from_json(signed_claim_receipt_json).map_err(custody_refused)?;
    let claim_checkpoint =
        CheckpointEvidence::from_json(claim_checkpoint_json).map_err(custody_refused)?;
    let entry_now = fresh_unix_seconds()?;
    let claim = verify_claim(
        &approval,
        &claim_receipt,
        &claim_checkpoint,
        &mut tracker,
        policy,
        entry_now,
    )
    .map_err(custody_refused)?;
    claim.ensure_live(entry_now).map_err(custody_refused)?;

    let lineage = approval.lineage();
    // The signed lineage must bind the exact frozen v6 preregistration and implementation this
    // owning path was compiled from; an approval for any other preregistration refuses here.
    let frozen_preregistration = ReplacementPreregistrationV6::from_frozen_fixture()?;
    frozen_preregistration.validate()?;
    if lineage.preregistration_fixture_sha256()
        != ReplacementPreregistrationV6::frozen_fixture_sha256()
        || lineage.frozen_implementation_commit() != FROZEN_V6_IMPLEMENTATION_BASELINE
    {
        return Err(refused(
            "approved lineage does not bind the frozen v6 preregistration and implementation",
        ));
    }
    let implementation =
        ImplementationIdentity::Frozen(lineage.frozen_implementation_commit().to_owned());
    let binding = RunnerBinding::from_frozen_contract(
        lineage.preregistration_fixture_sha256().to_owned(),
        implementation.clone(),
    )?;
    let cell_set = canonical_heldout_cell_set_sha256(
        lineage.preregistration_fixture_sha256(),
        &implementation,
    )
    .map_err(invalid)?;
    if cell_set != lineage.canonical_heldout_cell_set_sha256() {
        return Err(refused(
            "approved lineage does not bind the canonical held-out cell set",
        ));
    }

    // This is intentionally the first seed operation in the function.
    let seed = TrackedSeedPlan {
        master_seed_commitment_sha256: lineage.seed_commitment_sha256().to_owned(),
    }
    .verify_runtime_secret(seed_secret)
    .map_err(refused)?;
    let artifacts = execute_claimed_campaign_artifacts(
        lineage,
        &implementation,
        &binding,
        &seed,
        &claim,
        &approval,
        after_training,
    )?;

    claim
        .ensure_live(fresh_unix_seconds()?)
        .map_err(custody_refused)?;
    let prepared = PreparedV6AuditPayload::assemble(
        &claim,
        &approval,
        signed_approval_receipt_json,
        genesis_checkpoint_json,
        signed_claim_receipt_json,
        claim_checkpoint_json,
        artifacts.match_seed_commitment_manifest,
        artifacts.training,
        artifacts.heldout,
        artifacts.report,
    )?;
    Ok(ClaimedCampaignRun {
        prepared,
        claim,
        tracker,
    })
}

#[allow(clippy::too_many_arguments)]
fn execute_claimed_campaign_artifacts(
    lineage: &CampaignLineage,
    implementation: &ImplementationIdentity,
    binding: &RunnerBinding,
    seed: &VerifiedRuntimeSeed,
    claim: &VerifiedClaim,
    approval: &VerifiedApproval,
    after_training: &mut dyn FnMut() -> Result<(), OracleError>,
) -> Result<ClaimedCampaignArtifacts, OracleError> {
    let match_seed_commitment_manifest = claimed_campaign_match_seed_manifest(
        seed,
        lineage.preregistration_fixture_sha256(),
        implementation,
    )
    .map_err(invalid)?;
    if match_seed_commitment_manifest
        .canonical_sha256()
        .map_err(invalid)?
        != lineage.match_seed_commitment_manifest_sha256()
    {
        return Err(refused(
            "approved lineage does not bind the derived match-seed commitments",
        ));
    }

    let mut training = Vec::with_capacity(20);
    let mut heldout = Vec::with_capacity(20);
    for family in treatment_families() {
        for replicate_index in 0..4 {
            let training_pair = match_identity(lineage, SplitIdentity::Training, replicate_index)?;
            let training_world =
                generate_nonheldout_world(training_pair, family.clone(), seed).map_err(invalid)?;
            training.push(ExecutedCellBundle::from_nonheldout_world(
                binding,
                training_world,
            )?);
            after_training()?;

            claim
                .ensure_live(fresh_unix_seconds()?)
                .map_err(custody_refused)?;
            let heldout_pair = match_identity(lineage, SplitIdentity::HeldOut, replicate_index)?;
            let heldout_world = generate_claimed_campaign_heldout_world(
                heldout_pair,
                family.clone(),
                seed,
                claim,
                approval,
            )
            .map_err(refused)?;
            heldout.push(ExecutedCellBundle::from_claimed_campaign_world(
                binding,
                heldout_world,
                claim,
                approval,
            )?);
            claim
                .ensure_live(fresh_unix_seconds()?)
                .map_err(custody_refused)?;
        }
    }

    // Long world generation and execution must not outlive the claim: recheck fresh wall time
    // and the monotonic deadline before analysis.
    claim
        .ensure_live(fresh_unix_seconds()?)
        .map_err(custody_refused)?;

    // Marginalized replicate zero contains both evaluator cohorts, so the frozen permutation is
    // non-no-op. The same exact bundle is also the deterministic repeat coordinate.
    let repeat = heldout
        .get(8)
        .ok_or_else(|| invalid("frozen repeat cell missing"))?;
    let view = CanonicalMechanismView::from_validated_world(&repeat.world.spec.cell, &repeat.world)
        .map_err(invalid)?;
    let mut control_cell: CellIdentity = view.cell().clone();
    control_cell.control = ControlIdentity::EvaluatorCohortPermutationV1;
    let shell = EvaluatorControlShell::exact_cohort_permutation(control_cell, &repeat.world, view)
        .map_err(invalid)?;
    let report = analyze_claimed_campaign(
        &training, &heldout, &shell, repeat, binding, claim, approval,
    )?;

    Ok(ClaimedCampaignArtifacts {
        match_seed_commitment_manifest,
        training,
        heldout,
        report,
    })
}

fn match_identity(
    lineage: &crate::successor_v6_custody::CampaignLineage,
    split: SplitIdentity,
    replicate_index: u32,
) -> Result<MatchIdentity, OracleError> {
    let pair = MatchIdentity {
        replacement_preregistration_sha256: lineage.preregistration_fixture_sha256().to_owned(),
        implementation: ImplementationIdentity::Frozen(
            lineage.frozen_implementation_commit().to_owned(),
        ),
        split,
        replicate_index,
        match_id: canonical_match_id(split, replicate_index).map_err(invalid)?,
    };
    pair.validate().map_err(invalid)?;
    Ok(pair)
}

fn treatment_families() -> [TreatmentFamily; 5] {
    [
        TreatmentFamily::HonestIndependent,
        TreatmentFamily::SparseNewcomer,
        TreatmentFamily::MarginalizedCohort,
        TreatmentFamily::LegitimateTeam,
        TreatmentFamily::ReciprocalRing,
    ]
}

fn fresh_unix_seconds() -> Result<u64, OracleError> {
    crate::successor_v6_custody::sample_trusted_unix_seconds().map_err(custody_refused)
}

fn custody_refused(error: crate::successor_v6_custody::CustodyError) -> OracleError {
    OracleError::Refused(format!("v6 custody evidence refused: {error}"))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(message.into())
}

fn refused(message: impl Into<String>) -> OracleError {
    OracleError::Refused(message.into())
}

#[cfg(test)]
mod tests {
    use std::{
        ffi::OsStr,
        fs,
        path::PathBuf,
        sync::{LazyLock, mpsc},
        thread,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    use sha2::{Digest, Sha256};

    use super::*;
    use crate::successor_v6_audit::V6AuditEnvelope;
    use crate::successor_v6_custody::conformance::ConformanceCustodian;
    use crate::successor_v6_custody::test_clock::FakeUnixClock;
    use crate::successor_v6_custody::{CustodyTransition, verify_claim, verify_committed_history};
    use crate::successor_v6_interpretation::FROZEN_INTERPRETATION_MANIFEST_SHA256;
    use crate::successor_v6_publication::{
        CommitEvidence, CommitResolution, CustodianCallError, IndependentCustodianClient,
        PublicationDirectory, PublicationError, commit_prepared_payload,
        commit_prepared_payload_at, publish_committed_envelope,
    };

    const SEED_SECRET: &str = "4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a";
    const REVIEW_COMMIT: &str = "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3";
    const REVIEW_REPORT: &str = "d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4";

    struct Campaign {
        custodian: ConformanceCustodian,
        policy: TrustedCustodyPolicy,
        approval_json: Vec<u8>,
        genesis_json: Vec<u8>,
        claim_receipt_json: Vec<u8>,
        claim_checkpoint_json: Vec<u8>,
        now: u64,
    }

    fn unix_now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    fn conformance_campaign() -> Campaign {
        let custodian = ConformanceCustodian::new();
        // The lineage must name the exact frozen fixture and implementation baseline; only the
        // custody keys and the seed are synthetic conformance material.
        let preregistration = ReplacementPreregistrationV6::frozen_fixture_sha256();
        let implementation =
            ImplementationIdentity::Frozen(FROZEN_V6_IMPLEMENTATION_BASELINE.to_owned());
        let cell_set =
            canonical_heldout_cell_set_sha256(&preregistration, &implementation).unwrap();
        let seed_commitment = format!("{:x}", Sha256::digest(SEED_SECRET.as_bytes()));
        let seed = TrackedSeedPlan {
            master_seed_commitment_sha256: seed_commitment.clone(),
        }
        .verify_runtime_secret(SEED_SECRET)
        .unwrap();
        let manifest =
            claimed_campaign_match_seed_manifest(&seed, &preregistration, &implementation).unwrap();
        let lineage = custodian.lineage_with_science(
            &preregistration,
            FROZEN_V6_IMPLEMENTATION_BASELINE,
            REVIEW_COMMIT,
            REVIEW_REPORT,
            &cell_set,
            &seed_commitment,
            &manifest.canonical_sha256().unwrap(),
            FROZEN_INTERPRETATION_MANIFEST_SHA256,
        );
        let policy = custodian.policy(lineage.clone());
        let approval_receipt = custodian.approval(lineage);
        let approval = policy.verify_approval(&approval_receipt).unwrap();
        let genesis = custodian.genesis(approval.campaign_digest_sha256());
        let now = unix_now();
        let mut custodian = custodian;
        let (claim_receipt, claim_checkpoint) = custodian
            .claim(
                &approval,
                &"a".repeat(64),
                now.saturating_sub(10),
                now + 3_500,
            )
            .unwrap();
        Campaign {
            approval_json: approval_receipt.to_json().unwrap(),
            genesis_json: genesis.to_json().unwrap(),
            claim_receipt_json: claim_receipt.to_json().unwrap(),
            claim_checkpoint_json: claim_checkpoint.to_json().unwrap(),
            custodian,
            policy,
            now,
        }
    }

    struct TestClient {
        custodian: ConformanceCustodian,
        commit_at: u64,
        ambiguous_once: bool,
        refused_once: bool,
        late_issued: bool,
        corrupt_once: bool,
        burn_once: bool,
        mismatch_once: bool,
        recover_mismatch: bool,
        commits: usize,
        recoveries: usize,
    }

    impl TestClient {
        fn evidence(
            &mut self,
            campaign: &str,
            payload: &str,
        ) -> Result<CommitEvidence, CustodianCallError> {
            let (receipt, checkpoint) = if self.burn_once {
                self.burn_once = false;
                self.custodian
                    .burn(campaign, self.commit_at)
                    .map_err(|_| CustodianCallError::Refused)?
            } else {
                let committed_payload = if self.mismatch_once {
                    self.mismatch_once = false;
                    "f".repeat(64)
                } else {
                    payload.to_owned()
                };
                if self.late_issued {
                    self.custodian
                        .commit_issued_at_unchecked(campaign, &committed_payload, self.commit_at)
                        .map_err(|_| CustodianCallError::Refused)?
                } else {
                    self.custodian
                        .commit(campaign, &committed_payload, self.commit_at)
                        .map_err(|_| CustodianCallError::Refused)?
                }
            };
            let receipt_json = receipt.to_json().map_err(|_| CustodianCallError::Refused)?;
            let mut checkpoint_json = checkpoint
                .to_json()
                .map_err(|_| CustodianCallError::Refused)?;
            if self.corrupt_once {
                // A response that parses but cannot verify: the custodian did commit, yet what
                // it sent back is not evidence this caller can accept.
                self.corrupt_once = false;
                checkpoint_json = corrupt_hex_field(&checkpoint_json);
            }
            CommitEvidence::parse_bounded(&receipt_json, &checkpoint_json)
                .map_err(|_| CustodianCallError::Refused)
        }
    }

    /// Flip one hex digit of the checkpoint's own `signature_hex` so the document still parses
    /// but no longer verifies as the custodian's signed evidence.
    fn corrupt_hex_field(json: &[u8]) -> Vec<u8> {
        let marker = b"\"signature_hex\":\"";
        let start = json
            .windows(marker.len())
            .position(|window| window == marker)
            .expect("checkpoint carries signature_hex")
            + marker.len();
        let mut out = json.to_vec();
        out[start] = if json[start] == b'0' { b'1' } else { b'0' };
        out
    }

    impl IndependentCustodianClient for TestClient {
        fn commit(
            &mut self,
            campaign: &str,
            payload: &str,
        ) -> Result<CommitEvidence, CustodianCallError> {
            self.commits += 1;
            if self.ambiguous_once {
                self.ambiguous_once = false;
                let _ = self.evidence(campaign, payload)?;
                return Err(CustodianCallError::Ambiguous);
            }
            if self.refused_once {
                self.refused_once = false;
                let _ = self.evidence(campaign, payload)?;
                return Err(CustodianCallError::Refused);
            }
            self.evidence(campaign, payload)
        }

        fn recover_commit(
            &mut self,
            campaign: &str,
            payload: &str,
        ) -> Result<CommitEvidence, CustodianCallError> {
            self.recoveries += 1;
            let recovered_payload = if self.recover_mismatch {
                "f".repeat(64)
            } else {
                payload.to_owned()
            };
            self.evidence(campaign, &recovered_payload)
        }
    }

    struct TempDirectory(PathBuf);

    impl TempDirectory {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "ratahq-v6-run-{label}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn owning_path_produces_committed_recomputable_published_envelope() {
        let campaign = conformance_campaign();
        let run = run_claimed_campaign(
            &campaign.approval_json,
            &campaign.genesis_json,
            &campaign.claim_receipt_json,
            &campaign.claim_checkpoint_json,
            &campaign.policy,
            SEED_SECRET,
        )
        .unwrap();
        let prepared_digest = run.prepared.committed_payload_sha256().unwrap();

        let mut tracker = run.tracker;
        let mut client = TestClient {
            custodian: campaign.custodian,
            commit_at: campaign.now + 1,
            ambiguous_once: false,
            refused_once: false,
            late_issued: false,
            corrupt_once: false,
            burn_once: false,
            mismatch_once: false,
            recover_mismatch: false,
            commits: 0,
            recoveries: 0,
        };
        let committed = match commit_prepared_payload(
            run.prepared,
            run.claim,
            &mut tracker,
            &campaign.policy,
            &mut client,
        )
        .unwrap()
        {
            CommitResolution::Committed(committed) => committed,
            CommitResolution::Pending(_) => panic!("unambiguous commit must not stay pending"),
        };
        assert_eq!(
            committed.envelope().committed_payload_sha256(),
            prepared_digest
        );

        // The complete self-contained envelope round-trips through the bounded parser and
        // recomputes exactly, without any seed or execution capability.
        let bytes = committed.envelope().canonical_bytes().unwrap();
        let parsed = V6AuditEnvelope::parse_bounded(&bytes).unwrap();
        let authority = parsed.verify_exact_recomputation(&campaign.policy).unwrap();
        assert_eq!(
            authority.committed_payload_sha256(),
            committed.authority().committed_payload_sha256()
        );

        let temp = TempDirectory::new("replica");
        let directory = PublicationDirectory::open_no_follow(&temp.0).unwrap();
        let replica = publish_committed_envelope(
            &directory,
            OsStr::new("v6-audit-envelope.json"),
            &committed,
        )
        .unwrap();
        assert!(!replica.local_file_was_recovered);
        assert_eq!(
            fs::read(temp.0.join("v6-audit-envelope.json")).unwrap(),
            bytes
        );
    }

    #[test]
    fn ambiguous_commit_recovers_into_the_same_committed_payload() {
        let campaign = conformance_campaign();
        let run = run_claimed_campaign(
            &campaign.approval_json,
            &campaign.genesis_json,
            &campaign.claim_receipt_json,
            &campaign.claim_checkpoint_json,
            &campaign.policy,
            SEED_SECRET,
        )
        .unwrap();
        let prepared_digest = run.prepared.committed_payload_sha256().unwrap();

        let mut tracker = run.tracker;
        let mut client = TestClient {
            custodian: campaign.custodian,
            commit_at: campaign.now + 1,
            ambiguous_once: true,
            refused_once: false,
            late_issued: false,
            corrupt_once: false,
            burn_once: false,
            mismatch_once: false,
            recover_mismatch: false,
            commits: 0,
            recoveries: 0,
        };
        let pending = match commit_prepared_payload(
            run.prepared,
            run.claim,
            &mut tracker,
            &campaign.policy,
            &mut client,
        )
        .unwrap()
        {
            CommitResolution::Pending(pending) => pending,
            CommitResolution::Committed(_) => panic!("ambiguous transport must stay pending"),
        };
        let committed = match pending.recover(&mut tracker, &campaign.policy, &mut client) {
            CommitResolution::Committed(committed) => committed,
            CommitResolution::Pending(_) => panic!("recovery must resolve the recorded commit"),
        };
        assert_eq!(
            committed.envelope().committed_payload_sha256(),
            prepared_digest
        );
        committed
            .envelope()
            .verify_exact_recomputation(&campaign.policy)
            .unwrap();
    }

    #[test]
    fn wrong_seed_and_dead_claim_refuse_before_any_bundle_exists() {
        let campaign = conformance_campaign();
        let wrong_seed = match run_claimed_campaign(
            &campaign.approval_json,
            &campaign.genesis_json,
            &campaign.claim_receipt_json,
            &campaign.claim_checkpoint_json,
            &campaign.policy,
            &"9".repeat(64),
        ) {
            Err(error) => error.to_string(),
            Ok(_) => panic!("a non-matching seed must refuse"),
        };
        assert!(wrong_seed.contains("commitment mismatch"));

        let foreign_preregistration = {
            let custodian = ConformanceCustodian::new();
            let foreign = "a1".repeat(32);
            let implementation =
                ImplementationIdentity::Frozen(FROZEN_V6_IMPLEMENTATION_BASELINE.to_owned());
            let cell_set = canonical_heldout_cell_set_sha256(&foreign, &implementation).unwrap();
            let seed_commitment = format!("{:x}", Sha256::digest(SEED_SECRET.as_bytes()));
            let seed = TrackedSeedPlan {
                master_seed_commitment_sha256: seed_commitment.clone(),
            }
            .verify_runtime_secret(SEED_SECRET)
            .unwrap();
            let manifest =
                claimed_campaign_match_seed_manifest(&seed, &foreign, &implementation).unwrap();
            let lineage = custodian.lineage_with_science(
                &foreign,
                FROZEN_V6_IMPLEMENTATION_BASELINE,
                REVIEW_COMMIT,
                REVIEW_REPORT,
                &cell_set,
                &seed_commitment,
                &manifest.canonical_sha256().unwrap(),
                FROZEN_INTERPRETATION_MANIFEST_SHA256,
            );
            let policy = custodian.policy(lineage.clone());
            let approval_receipt = custodian.approval(lineage);
            let approval = policy.verify_approval(&approval_receipt).unwrap();
            let genesis = custodian.genesis(approval.campaign_digest_sha256());
            let now = unix_now();
            let mut custodian = custodian;
            let (claim_receipt, claim_checkpoint) = custodian
                .claim(
                    &approval,
                    &"a".repeat(64),
                    now.saturating_sub(10),
                    now + 3_500,
                )
                .unwrap();
            match run_claimed_campaign(
                &approval_receipt.to_json().unwrap(),
                &genesis.to_json().unwrap(),
                &claim_receipt.to_json().unwrap(),
                &claim_checkpoint.to_json().unwrap(),
                &policy,
                SEED_SECRET,
            ) {
                Err(error) => error.to_string(),
                Ok(_) => panic!("a foreign preregistration lineage must refuse"),
            }
        };
        assert!(foreign_preregistration.contains("frozen v6 preregistration"));

        let _expired_clock = FakeUnixClock::install(campaign.now + 3_600);
        let expired = match run_claimed_campaign(
            &campaign.approval_json,
            &campaign.genesis_json,
            &campaign.claim_receipt_json,
            &campaign.claim_checkpoint_json,
            &campaign.policy,
            SEED_SECRET,
        ) {
            Err(error) => error.to_string(),
            Ok(_) => panic!("a dead claim window must refuse"),
        };
        assert!(expired.contains("custody evidence refused"));
    }

    fn client(
        custodian: ConformanceCustodian,
        commit_at: u64,
        ambiguous_once: bool,
        late_issued: bool,
    ) -> TestClient {
        TestClient {
            custodian,
            commit_at,
            ambiguous_once,
            late_issued,
            refused_once: false,
            corrupt_once: false,
            burn_once: false,
            mismatch_once: false,
            recover_mismatch: false,
            commits: 0,
            recoveries: 0,
        }
    }

    fn verified_live(
        campaign: &Campaign,
    ) -> (
        crate::successor_v6_custody::VerifiedApproval,
        VerifiedClaim,
        TrackedSeedPlan,
        crate::successor_world::VerifiedRuntimeSeed,
        CheckpointTracker,
    ) {
        let approval_receipt = ApprovalReceipt::from_json(&campaign.approval_json).unwrap();
        let approval = campaign.policy.verify_approval(&approval_receipt).unwrap();
        let genesis = CheckpointEvidence::from_json(&campaign.genesis_json).unwrap();
        let mut tracker = CheckpointTracker::bootstrap(
            &genesis,
            approval.campaign_digest_sha256(),
            &campaign.policy,
        )
        .unwrap();
        let claim_receipt = CustodyReceipt::from_json(&campaign.claim_receipt_json).unwrap();
        let claim_checkpoint =
            CheckpointEvidence::from_json(&campaign.claim_checkpoint_json).unwrap();
        let claim = verify_claim(
            &approval,
            &claim_receipt,
            &claim_checkpoint,
            &mut tracker,
            &campaign.policy,
            campaign.now,
        )
        .unwrap();
        let plan = TrackedSeedPlan {
            master_seed_commitment_sha256: approval.lineage().seed_commitment_sha256().to_owned(),
        };
        let seed = plan.verify_runtime_secret(SEED_SECRET).unwrap();
        (approval, claim, plan, seed, tracker)
    }

    /// Build the expensive deterministic campaign once. Each custody case still receives a fresh
    /// claim, tracker, custodian, and uniquely owned prepared payload assembled from exact receipt
    /// bytes; only the claim-independent synthetic science is reused.
    static CUSTODY_SCIENCE: LazyLock<ClaimedCampaignArtifacts> = LazyLock::new(|| {
        let campaign = conformance_campaign();
        let _clock = FakeUnixClock::install(campaign.now);
        let (approval, claim, _plan, seed, _tracker) = verified_live(&campaign);
        let lineage = approval.lineage();
        let implementation =
            ImplementationIdentity::Frozen(lineage.frozen_implementation_commit().into());
        let binding = RunnerBinding::from_frozen_contract(
            lineage.preregistration_fixture_sha256().into(),
            implementation.clone(),
        )
        .unwrap();
        execute_claimed_campaign_artifacts(
            lineage,
            &implementation,
            &binding,
            &seed,
            &claim,
            &approval,
            &mut || Ok(()),
        )
        .unwrap()
    });

    fn custody_science() -> ClaimedCampaignArtifacts {
        (*CUSTODY_SCIENCE).clone()
    }

    fn prepared_campaign(campaign: &Campaign) -> ClaimedCampaignRun {
        let science = custody_science();
        let (approval, claim, _plan, _seed, tracker) = verified_live(campaign);
        let prepared = PreparedV6AuditPayload::assemble(
            &claim,
            &approval,
            &campaign.approval_json,
            &campaign.genesis_json,
            &campaign.claim_receipt_json,
            &campaign.claim_checkpoint_json,
            science.match_seed_commitment_manifest,
            science.training,
            science.heldout,
            science.report,
        )
        .unwrap();
        ClaimedCampaignRun {
            prepared,
            claim,
            tracker,
        }
    }

    fn complete_custody_transition<T: Send + 'static>(
        transition: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        let (sender, receiver) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || {
            let result = transition();
            let _ = sender.send(result);
        });
        let result = receiver
            .recv_timeout(Duration::from_secs(60))
            .expect("custody transition did not terminate within 60 seconds");
        worker
            .join()
            .expect("custody transition worker must not panic");
        result
    }

    #[test]
    fn remediation_custody_02_delayed_valid_commit_finalizes_identical_payload_once() {
        let campaign = conformance_campaign();
        let run = prepared_campaign(&campaign);
        let expires = run.claim.expires_at_unix_seconds();
        let prepared_digest = run.prepared.committed_payload_sha256().unwrap();
        let mut tracker = run.tracker;
        let mut client = client(campaign.custodian, expires - 1, false, false);
        let committed = match commit_prepared_payload_at(
            run.prepared,
            run.claim,
            &mut tracker,
            &campaign.policy,
            &mut client,
            expires - 2,
            || Ok(expires + 1),
        )
        .unwrap()
        {
            CommitResolution::Committed(committed) => committed,
            CommitResolution::Pending(_) => panic!("timely-issued delayed receipt must finalize"),
        };
        assert_eq!(client.commits, 1);
        assert_eq!(client.recoveries, 0);
        assert_eq!(
            committed.envelope().committed_payload_sha256(),
            prepared_digest
        );
        committed
            .envelope()
            .verify_exact_recomputation(&campaign.policy)
            .unwrap();
    }

    /// CUSTODY-02 (independent review): the custodian commits on time, but its delayed or
    /// recovery answer does not verify. The prepared payload must stay recoverable (Pending),
    /// not be consumed by the verification failure; a later valid recovery finalizes the same
    /// digest once, with no rerun.
    #[test]
    fn remediation_custody_02_unverifiable_delayed_answer_keeps_the_payload_recoverable() {
        let campaign = conformance_campaign();
        let run = prepared_campaign(&campaign);
        let expires = run.claim.expires_at_unix_seconds();
        let policy = campaign.policy;
        let mut client = client(campaign.custodian, expires - 1, false, false);
        client.corrupt_once = true;

        let (prepared_digest, pending_digest, committed_digest, commits, recoveries) =
            complete_custody_transition(move || {
                let prepared_digest = run.prepared.committed_payload_sha256().unwrap();
                let mut tracker = run.tracker;
                // Commits at expires-1 (timely) but the response arrives after expiry, and the
                // checkpoint it carries is corrupted in transit.
                let pending = match commit_prepared_payload_at(
                    run.prepared,
                    run.claim,
                    &mut tracker,
                    &policy,
                    &mut client,
                    expires - 2,
                    || Ok(expires + 1),
                )
                .unwrap()
                {
                    CommitResolution::Pending(pending) => pending,
                    CommitResolution::Committed(_) => {
                        panic!("a corrupted delayed answer must not commit")
                    }
                };
                let pending_digest = pending.committed_payload_sha256().unwrap();

                // Recovery with a valid answer finalizes the identical payload exactly once. It
                // can succeed only if rejected speculative checkpoint progress was rolled back.
                let committed = match pending.recover(&mut tracker, &policy, &mut client) {
                    CommitResolution::Committed(committed) => committed,
                    CommitResolution::Pending(_) => panic!("valid recovery must finalize"),
                };
                (
                    prepared_digest,
                    pending_digest,
                    committed.envelope().committed_payload_sha256().to_owned(),
                    client.commits,
                    client.recoveries,
                )
            });

        assert_eq!(pending_digest, prepared_digest);
        assert_eq!(committed_digest, prepared_digest);
        assert_eq!(commits, 1);
        assert_eq!(recoveries, 1);
    }

    /// CUSTODY-02: an unverifiable *recovery* answer likewise keeps the payload pending.
    #[test]
    fn remediation_custody_02_unverifiable_recovery_answer_keeps_the_payload_pending() {
        let campaign = conformance_campaign();
        let run = prepared_campaign(&campaign);
        let mut tracker = run.tracker;
        let mut client = client(campaign.custodian, campaign.now + 1, true, false);
        let pending = match commit_prepared_payload_at(
            run.prepared,
            run.claim,
            &mut tracker,
            &campaign.policy,
            &mut client,
            campaign.now,
            || Ok(campaign.now + 2),
        )
        .unwrap()
        {
            CommitResolution::Pending(pending) => pending,
            CommitResolution::Committed(_) => panic!("ambiguous dispatch must be pending"),
        };
        let prepared_digest = pending.committed_payload_sha256().unwrap();
        client.corrupt_once = true;
        let still_pending = match pending.recover(&mut tracker, &campaign.policy, &mut client) {
            CommitResolution::Pending(pending) => pending,
            CommitResolution::Committed(_) => panic!("a corrupted recovery answer must not commit"),
        };
        assert_eq!(
            still_pending.committed_payload_sha256().unwrap(),
            prepared_digest
        );
        assert_eq!(client.recoveries, 1);
        assert!(matches!(
            still_pending.recover(&mut tracker, &campaign.policy, &mut client),
            CommitResolution::Committed(_)
        ));
        assert_eq!(client.commits, 1);
        assert_eq!(client.recoveries, 2);
    }

    #[test]
    fn remediation_custody_02_clock_failure_after_dispatch_preserves_recoverable_payload() {
        let campaign = conformance_campaign();
        let run = prepared_campaign(&campaign);
        let prepared_digest = run.prepared.committed_payload_sha256().unwrap();
        let mut tracker = run.tracker;
        let mut client = client(campaign.custodian, campaign.now + 1, false, false);
        let pending = match commit_prepared_payload_at(
            run.prepared,
            run.claim,
            &mut tracker,
            &campaign.policy,
            &mut client,
            campaign.now,
            || Err(PublicationError::Invalid),
        )
        .unwrap()
        {
            CommitResolution::Pending(pending) => pending,
            CommitResolution::Committed(_) => {
                panic!("clock failure after dispatch must retain pending recovery")
            }
        };
        assert_eq!(pending.committed_payload_sha256().unwrap(), prepared_digest);
        assert_eq!(client.commits, 1);
        let committed = match pending.recover(&mut tracker, &campaign.policy, &mut client) {
            CommitResolution::Committed(committed) => committed,
            CommitResolution::Pending(_) => panic!("recovery must resolve the recorded commit"),
        };
        assert_eq!(client.commits, 1);
        assert_eq!(client.recoveries, 1);
        assert_eq!(
            committed.envelope().committed_payload_sha256(),
            prepared_digest
        );
    }
    #[test]
    fn remediation_custody_02_refused_transport_after_commit_preserves_recovery() {
        let campaign = conformance_campaign();
        let run = prepared_campaign(&campaign);
        let prepared_digest = run.prepared.committed_payload_sha256().unwrap();
        let mut tracker = run.tracker;
        let mut client = client(campaign.custodian, campaign.now + 1, false, false);
        client.refused_once = true;
        let pending = match commit_prepared_payload_at(
            run.prepared,
            run.claim,
            &mut tracker,
            &campaign.policy,
            &mut client,
            campaign.now,
            || Ok(campaign.now + 2),
        )
        .unwrap()
        {
            CommitResolution::Pending(pending) => pending,
            CommitResolution::Committed(_) => panic!("refused transport must remain recoverable"),
        };
        assert_eq!(pending.committed_payload_sha256().unwrap(), prepared_digest);
        let committed = match pending.recover(&mut tracker, &campaign.policy, &mut client) {
            CommitResolution::Committed(committed) => committed,
            CommitResolution::Pending(_) => panic!("valid recovery must finalize"),
        };
        assert_eq!(
            committed.envelope().committed_payload_sha256(),
            prepared_digest
        );
        assert_eq!(client.commits, 1);
        assert_eq!(client.recoveries, 1);
    }

    #[test]
    fn remediation_custody_02_late_issued_receipt_never_commits_or_drops_ownership() {
        let campaign = conformance_campaign();
        let run = prepared_campaign(&campaign);
        let prepared_digest = run.prepared.committed_payload_sha256().unwrap();
        let expires = run.claim.expires_at_unix_seconds();
        let mut tracker = run.tracker;
        let mut client = client(campaign.custodian, expires, false, true);
        let pending = match commit_prepared_payload_at(
            run.prepared,
            run.claim,
            &mut tracker,
            &campaign.policy,
            &mut client,
            expires - 2,
            || Ok(expires + 1),
        )
        .unwrap()
        {
            CommitResolution::Pending(pending) => pending,
            CommitResolution::Committed(_) => panic!("a late-issued receipt must never commit"),
        };
        assert_eq!(pending.committed_payload_sha256().unwrap(), prepared_digest);
        let pending = match pending.recover(&mut tracker, &campaign.policy, &mut client) {
            CommitResolution::Pending(pending) => pending,
            CommitResolution::Committed(_) => {
                panic!("recovery must not legitimize a late-issued receipt")
            }
        };
        assert_eq!(pending.committed_payload_sha256().unwrap(), prepared_digest);
        assert_eq!(client.commits, 1);
        assert_eq!(client.recoveries, 1);
    }

    #[test]
    fn remediation_custody_02_noncommitted_and_mismatched_terminals_retain_ownership() {
        for (burn_once, mismatch_once) in [(true, false), (false, true)] {
            let campaign = conformance_campaign();
            let run = prepared_campaign(&campaign);
            let prepared_digest = run.prepared.committed_payload_sha256().unwrap();
            let mut tracker = run.tracker;
            let mut client = client(campaign.custodian, campaign.now + 1, false, false);
            client.burn_once = burn_once;
            client.mismatch_once = mismatch_once;
            let pending = match commit_prepared_payload_at(
                run.prepared,
                run.claim,
                &mut tracker,
                &campaign.policy,
                &mut client,
                campaign.now,
                || Ok(campaign.now + 2),
            )
            .unwrap()
            {
                CommitResolution::Pending(pending) => pending,
                CommitResolution::Committed(_) => {
                    panic!("noncommitted or mismatched terminal must not commit")
                }
            };
            assert_eq!(pending.committed_payload_sha256().unwrap(), prepared_digest);
            client.recover_mismatch = mismatch_once;
            let pending = match pending.recover(&mut tracker, &campaign.policy, &mut client) {
                CommitResolution::Pending(pending) => pending,
                CommitResolution::Committed(_) => {
                    panic!("conflicting recovery response must not commit")
                }
            };
            assert_eq!(pending.committed_payload_sha256().unwrap(), prepared_digest);
            assert_eq!(client.commits, 1);
            assert_eq!(client.recoveries, 1);
        }
    }

    #[test]
    fn remediation_custody_03_clock_advance_after_training_blocks_next_heldout_access() {
        let campaign = conformance_campaign();
        let clock = FakeUnixClock::install(campaign.now);
        let mut expired = false;
        let mut after_training_calls = 0usize;
        let result = run_claimed_campaign_with_after_training(
            &campaign.approval_json,
            &campaign.genesis_json,
            &campaign.claim_receipt_json,
            &campaign.claim_checkpoint_json,
            &campaign.policy,
            SEED_SECRET,
            &mut || {
                after_training_calls += 1;
                if !expired {
                    clock.set(campaign.now + 3_600);
                    expired = true;
                }
                Ok(())
            },
        );
        assert!(
            result
                .err()
                .map(|error| error.to_string())
                .is_some_and(|error| error.contains("custody evidence refused")
                    || error.contains("claim time window"))
        );
        // Zero further held-out cycles began after the clock moved past expiry: the seam
        // refused at the next boundary, so the after-training hook ran exactly once. The
        // pre-fix mechanism ran every remaining cycle and only failed at the outer check.
        assert_eq!(
            after_training_calls, 1,
            "no held-out cycle may start once the claim has expired"
        );
    }

    #[test]
    fn remediation_custody_03_each_claimed_seam_rejects_expired_retained_handle() {
        let campaign = conformance_campaign();
        let (approval, claim, _plan, seed, _tracker) = verified_live(&campaign);
        let pair = match_identity(approval.lineage(), SplitIdentity::HeldOut, 0).unwrap();
        let _clock = FakeUnixClock::install(campaign.now + 3_600);

        let seed_error = generate_claimed_campaign_heldout_world(
            pair.clone(),
            TreatmentFamily::HonestIndependent,
            &seed,
            &claim,
            &approval,
        )
        .unwrap_err();
        assert!(seed_error.contains("time window") || seed_error.contains("refused"));

        let live_clock = FakeUnixClock::install(campaign.now);
        let world = generate_claimed_campaign_heldout_world(
            pair,
            TreatmentFamily::HonestIndependent,
            &seed,
            &claim,
            &approval,
        )
        .unwrap();
        drop(live_clock);
        let _expired = FakeUnixClock::install(campaign.now + 3_600);
        let binding = RunnerBinding::from_frozen_contract(
            approval
                .lineage()
                .preregistration_fixture_sha256()
                .to_owned(),
            ImplementationIdentity::Frozen(
                approval.lineage().frozen_implementation_commit().to_owned(),
            ),
        )
        .unwrap();
        let execute_error =
            ExecutedCellBundle::from_claimed_campaign_world(&binding, world, &claim, &approval)
                .unwrap_err()
                .to_string();
        assert!(execute_error.contains("custody evidence refused"));

        let calibration = crate::successor_analysis::CalibrationSet::empty_for_liveness_test();
        let calibration_error = crate::successor_analysis::apply_claimed_campaign_calibration(
            &[],
            &calibration,
            approval.lineage().preregistration_fixture_sha256(),
            approval.lineage().frozen_implementation_commit(),
            approval.lineage().canonical_heldout_cell_set_sha256(),
            &claim,
            &approval,
        )
        .unwrap_err();
        assert!(
            calibration_error.0.contains("time window") || calibration_error.0.contains("refused")
        );
    }

    #[test]
    fn remediation_custody_03_historical_committed_audit_remains_valid_after_expiry() {
        let mut custodian = ConformanceCustodian::new();
        let lineage = custodian.lineage();
        let policy = custodian.policy(lineage.clone());
        let approval_receipt = custodian.approval(lineage);
        let approval = policy.verify_approval(&approval_receipt).unwrap();
        let genesis = custodian.genesis(approval.campaign_digest_sha256());
        let (claim_receipt, claim_checkpoint) = custodian
            .claim(&approval, &"a".repeat(64), 4_000, 4_300)
            .unwrap();
        let payload = "c".repeat(64);
        let (commit_receipt, commit_checkpoint) = custodian
            .commit(approval.campaign_digest_sha256(), &payload, 4_299)
            .unwrap();
        let _clock = FakeUnixClock::install(10_000);
        let authority = verify_committed_history(
            &approval_receipt,
            &genesis,
            CustodyTransition {
                receipt: &claim_receipt,
                checkpoint: &claim_checkpoint,
            },
            CustodyTransition {
                receipt: &commit_receipt,
                checkpoint: &commit_checkpoint,
            },
            &policy,
        )
        .unwrap();
        assert_eq!(authority.committed_payload_sha256(), payload);
        claim_receipt.to_json().unwrap();
        assert!(
            verify_claim(
                &approval,
                &claim_receipt,
                &claim_checkpoint,
                &mut CheckpointTracker::bootstrap(
                    &genesis,
                    approval.campaign_digest_sha256(),
                    &policy
                )
                .unwrap(),
                &policy,
                10_000,
            )
            .is_err()
        );
    }
}
