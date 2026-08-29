//! Single owning transaction for one claimed v6 campaign run.
//!
//! This module is the frozen owning v6 path: it alone turns a verified custody chain plus a
//! commitment-matching runtime seed into one `PreparedV6AuditPayload`. Every binding identity
//! comes from the independently signed approval lineage rather than the caller, custody is
//! verified before the seed is touched, and the produced report is byte-identical to the
//! committed-audit recomputation an offline verifier later performs.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::{
    OracleError,
    replacement_preregistration_v6::{
        FROZEN_V6_IMPLEMENTATION_BASELINE, ReplacementPreregistrationV6,
    },
    successor_runner::{ExecutedCellBundle, RunnerBinding, analyze_claimed_campaign},
    successor_v6_audit::PreparedV6AuditPayload,
    successor_v6_custody::{
        ApprovalReceipt, CheckpointEvidence, CheckpointTracker, CustodyReceipt,
        TrustedCustodyPolicy, VerifiedClaim, verify_claim,
    },
    successor_world::{
        CanonicalMechanismView, CellIdentity, ControlIdentity, EvaluatorControlShell,
        ImplementationIdentity, MatchIdentity, SplitIdentity, TrackedSeedPlan, TreatmentFamily,
        canonical_heldout_cell_set_sha256, canonical_match_id,
        claimed_campaign_match_seed_manifest, generate_claimed_campaign_heldout_world,
        generate_nonheldout_world,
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

/// Execute one complete claimed campaign. The custody chain is verified first, the frozen lineage
/// supplies every scientific binding, and no seed byte is interpreted before the claim is live.
#[allow(dead_code)]
pub(crate) fn run_claimed_campaign(
    signed_approval_receipt_json: &[u8],
    genesis_checkpoint_json: &[u8],
    signed_claim_receipt_json: &[u8],
    claim_checkpoint_json: &[u8],
    policy: &TrustedCustodyPolicy,
    seed_secret: &str,
    now_unix_seconds: u64,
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
    let claim = verify_claim(
        &approval,
        &claim_receipt,
        &claim_checkpoint,
        &mut tracker,
        policy,
        now_unix_seconds,
    )
    .map_err(custody_refused)?;
    claim
        .ensure_live(now_unix_seconds)
        .map_err(custody_refused)?;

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
    let manifest = claimed_campaign_match_seed_manifest(
        &seed,
        lineage.preregistration_fixture_sha256(),
        &implementation,
    )
    .map_err(invalid)?;
    if manifest.canonical_sha256().map_err(invalid)?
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
                generate_nonheldout_world(training_pair, family.clone(), &seed).map_err(invalid)?;
            training.push(ExecutedCellBundle::from_nonheldout_world(
                &binding,
                training_world,
            )?);

            let heldout_pair = match_identity(lineage, SplitIdentity::HeldOut, replicate_index)?;
            let heldout_world = generate_claimed_campaign_heldout_world(
                heldout_pair,
                family.clone(),
                &seed,
                &claim,
                &approval,
            )
            .map_err(refused)?;
            heldout.push(ExecutedCellBundle::from_claimed_campaign_world(
                &binding,
                heldout_world,
                &claim,
                &approval,
            )?);
        }
    }

    // Long world generation and execution must not outlive the claim: recheck fresh wall time
    // and the monotonic deadline before analysis and again before assembly.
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
        &training, &heldout, &shell, repeat, &binding, &claim, &approval,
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
        manifest,
        training,
        heldout,
        report,
    )?;
    Ok(ClaimedCampaignRun {
        prepared,
        claim,
        tracker,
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
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| refused("system wall clock is before the Unix epoch"))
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
        time::{SystemTime, UNIX_EPOCH},
    };

    use sha2::{Digest, Sha256};

    use super::*;
    use crate::successor_v6_audit::V6AuditEnvelope;
    use crate::successor_v6_custody::conformance::ConformanceCustodian;
    use crate::successor_v6_interpretation::FROZEN_INTERPRETATION_MANIFEST_SHA256;
    use crate::successor_v6_publication::{
        CommitEvidence, CommitResolution, CustodianCallError, IndependentCustodianClient,
        PublicationDirectory, commit_prepared_payload, publish_committed_envelope,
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
                now + 580,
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
    }

    impl TestClient {
        fn evidence(
            &mut self,
            campaign: &str,
            payload: &str,
        ) -> Result<CommitEvidence, CustodianCallError> {
            let (receipt, checkpoint) = self
                .custodian
                .commit(campaign, payload, self.commit_at)
                .map_err(|_| CustodianCallError::Refused)?;
            CommitEvidence::parse_bounded(
                &receipt.to_json().map_err(|_| CustodianCallError::Refused)?,
                &checkpoint
                    .to_json()
                    .map_err(|_| CustodianCallError::Refused)?,
            )
            .map_err(|_| CustodianCallError::Refused)
        }
    }

    impl IndependentCustodianClient for TestClient {
        fn commit(
            &mut self,
            campaign: &str,
            payload: &str,
        ) -> Result<CommitEvidence, CustodianCallError> {
            if self.ambiguous_once {
                self.ambiguous_once = false;
                let _ = self.evidence(campaign, payload)?;
                return Err(CustodianCallError::Ambiguous);
            }
            self.evidence(campaign, payload)
        }

        fn recover_commit(
            &mut self,
            campaign: &str,
            payload: &str,
        ) -> Result<CommitEvidence, CustodianCallError> {
            self.evidence(campaign, payload)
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
            campaign.now,
        )
        .unwrap();
        let prepared_digest = run.prepared.committed_payload_sha256().unwrap();

        let mut tracker = run.tracker;
        let mut client = TestClient {
            custodian: campaign.custodian,
            commit_at: campaign.now + 1,
            ambiguous_once: false,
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
            campaign.now,
        )
        .unwrap();
        let prepared_digest = run.prepared.committed_payload_sha256().unwrap();

        let mut tracker = run.tracker;
        let mut client = TestClient {
            custodian: campaign.custodian,
            commit_at: campaign.now + 1,
            ambiguous_once: true,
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
        let committed = match pending
            .recover(&mut tracker, &campaign.policy, &mut client)
            .unwrap()
        {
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
            campaign.now,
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
                    now + 580,
                )
                .unwrap();
            match run_claimed_campaign(
                &approval_receipt.to_json().unwrap(),
                &genesis.to_json().unwrap(),
                &claim_receipt.to_json().unwrap(),
                &claim_checkpoint.to_json().unwrap(),
                &policy,
                SEED_SECRET,
                now,
            ) {
                Err(error) => error.to_string(),
                Ok(_) => panic!("a foreign preregistration lineage must refuse"),
            }
        };
        assert!(foreign_preregistration.contains("frozen v6 preregistration"));

        let expired = match run_claimed_campaign(
            &campaign.approval_json,
            &campaign.genesis_json,
            &campaign.claim_receipt_json,
            &campaign.claim_checkpoint_json,
            &campaign.policy,
            SEED_SECRET,
            campaign.now + 3_600,
        ) {
            Err(error) => error.to_string(),
            Ok(_) => panic!("a dead claim window must refuse"),
        };
        assert!(expired.contains("custody evidence refused"));
    }
}
