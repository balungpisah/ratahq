//! Single owning transaction for one synthetic, descriptive v5 held-out run.
//!
//! The public frozen-preregistration wrapper is the only intended constructor of
//! [`FrozenRunPolicy`]. This module deliberately consumes authority before opening the seed and
//! burns that authority on every later failure.

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    bounded_artifact::{ArtifactClass, REPORT_JSON_MAX_BYTES, load_bounded_json},
    successor_authority::{
        ActiveHeldOutSession, SignedAuthorization, TrustedAuthorityConfig, verify_and_consume,
    },
    successor_runner::{
        ExecutedCellBundle, RunnerBinding, SuccessorReport, analyze_authorized_heldout,
    },
    successor_world::{
        CanonicalMechanismView, CellIdentity, ControlIdentity, EvaluatorControlShell,
        ImplementationIdentity, MatchIdentity, SplitIdentity, TrackedSeedPlan, TreatmentFamily,
        canonical_heldout_cell_set_sha256, canonical_match_id, generate_authorized_heldout_world,
        generate_nonheldout_world,
    },
};

pub const HELDOUT_RUN_ENVELOPE_SCHEMA: &str = "ratahq.standing-successor-held-out-envelope.v5";
const SEED_FILE_MAX_BYTES: usize = 65;

/// Caller-selected transport paths. None of these values can alter the frozen authority policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeldOutRunPaths {
    pub authorization_json: PathBuf,
    pub seed_file: PathBuf,
    pub output_json: PathBuf,
}

/// Exact policy values supplied only by the frozen v5 preregistration module.
///
/// Review target/report identities come from the signed authorization: the fixed verification
/// key, rather than an untrusted caller, is the authority for that post-freeze approval evidence.
pub(crate) struct FrozenRunPolicy {
    verification_key_hex: &'static str,
    preregistration_fixture_sha256: String,
    frozen_implementation_commit: &'static str,
    canonical_heldout_cell_set_sha256: String,
    seed_commitment_sha256: &'static str,
    authority_policy_sha256: &'static str,
    expected_ledger_namespace_sha256: &'static str,
    ledger_directory: PathBuf,
    max_validity_window_seconds: u64,
    max_ledger_entries: usize,
}

impl FrozenRunPolicy {
    #[allow(dead_code)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        verification_key_hex: &'static str,
        preregistration_fixture_sha256: String,
        frozen_implementation_commit: &'static str,
        canonical_heldout_cell_set_sha256: String,
        seed_commitment_sha256: &'static str,
        authority_policy_sha256: &'static str,
        expected_ledger_namespace_sha256: &'static str,
        ledger_directory: PathBuf,
        max_validity_window_seconds: u64,
        max_ledger_entries: usize,
    ) -> Self {
        Self {
            verification_key_hex,
            preregistration_fixture_sha256,
            frozen_implementation_commit,
            canonical_heldout_cell_set_sha256,
            seed_commitment_sha256,
            authority_policy_sha256,
            expected_ledger_namespace_sha256,
            ledger_directory,
            max_validity_window_seconds,
            max_ledger_entries,
        }
    }

    fn binding(&self) -> Result<RunnerBinding, OracleError> {
        RunnerBinding::from_frozen_contract(
            self.preregistration_fixture_sha256.clone(),
            ImplementationIdentity::Frozen(self.frozen_implementation_commit.into()),
        )
    }
}

/// Persisted evidence from exactly one consumed session.
///
/// The world-bearing bundles are audit material. Deserializing them cannot recreate the opaque
/// runtime authorization provenance and therefore cannot be fed back into a held-out runner.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HeldOutRunEnvelope {
    pub schema_version: String,
    pub authorization_digest_sha256: String,
    pub verification_key_sha256: String,
    pub authority_policy_sha256: String,
    pub ledger_namespace_sha256: String,
    pub run_nonce_sha256: String,
    pub issued_at_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
    pub validation_semantics: String,
    pub training_bundles: Vec<ExecutedCellBundle>,
    pub heldout_bundles: Vec<ExecutedCellBundle>,
    pub report: SuccessorReport,
    pub canonical_envelope_sha256: String,
}

impl HeldOutRunEnvelope {
    fn canonical_digest(&self) -> Result<String, OracleError> {
        let mut canonical = self.clone();
        canonical.canonical_envelope_sha256.clear();
        Ok(sha256(&serde_json::to_vec(&canonical)?))
    }

    fn validate_in_session(
        &self,
        binding: &RunnerBinding,
        shell: &EvaluatorControlShell,
        repeat: &ExecutedCellBundle,
        session: &ActiveHeldOutSession,
    ) -> Result<(), OracleError> {
        if self.schema_version != HELDOUT_RUN_ENVELOPE_SCHEMA
            || self.authorization_digest_sha256 != session.authorization_digest_sha256()
            || self.verification_key_sha256 != session.verification_key_sha256()
            || self.authority_policy_sha256 != session.authority_policy_sha256()
            || self.ledger_namespace_sha256 != session.ledger_namespace_sha256()
            || self.run_nonce_sha256 != session.run_nonce_sha256()
            || (self.issued_at_unix_seconds, self.expires_at_unix_seconds)
                != session.validity_interval()
            || self.validation_semantics
                != "authoritative-only-after-exact-recomputation-inside-owning-live-session"
            || self.training_bundles.len() != 20
            || self.heldout_bundles.len() != 20
        {
            return Err(invalid(
                "held-out envelope identity or exact census changed",
            ));
        }
        self.report.validate_authorized_heldout_against(
            &self.training_bundles,
            &self.heldout_bundles,
            shell,
            repeat,
            binding,
            session,
        )?;
        if self.canonical_envelope_sha256 != self.canonical_digest()? {
            return Err(invalid("held-out envelope canonical digest mismatch"));
        }
        Ok(())
    }
}

/// Execute one complete session. No seed file is opened until the signed nonce is durably
/// consumed in the policy-owned ledger.
pub(crate) fn run_once(
    policy: FrozenRunPolicy,
    paths: &HeldOutRunPaths,
) -> Result<String, OracleError> {
    let authorization: SignedAuthorization =
        load_bounded_json(&paths.authorization_json, ArtifactClass::Authorization)
            .map_err(|error| refused(error.to_string()))?;
    let trusted = TrustedAuthorityConfig::new(
        policy.verification_key_hex,
        &policy.preregistration_fixture_sha256,
        policy.frozen_implementation_commit,
        &authorization.claims.review_target_commit,
        &authorization.claims.tracked_review_report_sha256,
        &policy.canonical_heldout_cell_set_sha256,
        policy.seed_commitment_sha256,
        policy.authority_policy_sha256,
        &policy.ledger_directory,
        policy.max_validity_window_seconds,
        policy.max_ledger_entries,
    )
    .map_err(|error| refused(error.to_string()))?;
    if trusted.ledger_namespace_sha256() != policy.expected_ledger_namespace_sha256 {
        return Err(refused(
            "opened ledger does not match the frozen namespace identity",
        ));
    }
    let permit =
        verify_and_consume(&authorization, &trusted).map_err(|error| refused(error.to_string()))?;
    let binding = policy.binding()?;
    permit.enter(|session| {
        if !session.authorizes_run(
            &policy.preregistration_fixture_sha256,
            policy.frozen_implementation_commit,
            &authorization.claims.review_target_commit,
            &authorization.claims.tracked_review_report_sha256,
            &policy.canonical_heldout_cell_set_sha256,
            policy.seed_commitment_sha256,
        ) {
            return Err(refused(
                "consumed session does not authorize the frozen run",
            ));
        }
        if !session.authorizes_seed_commitment(policy.seed_commitment_sha256) {
            return Err(refused(
                "consumed session does not authorize the frozen seed commitment",
            ));
        }

        // This is intentionally the first seed-file operation in the function.
        let supplied_seed = read_bounded_secret(&paths.seed_file)?;
        let seed_plan = TrackedSeedPlan {
            master_seed_commitment_sha256: policy.seed_commitment_sha256.into(),
        };
        let seed = seed_plan
            .verify_runtime_secret(&supplied_seed)
            .map_err(refused)?;
        drop(supplied_seed);

        let mut training = Vec::with_capacity(20);
        let mut heldout = Vec::with_capacity(20);
        for family in treatment_families() {
            for replicate_index in 0..4 {
                let training_pair =
                    match_identity(&policy, SplitIdentity::Training, replicate_index)?;
                let training_world =
                    generate_nonheldout_world(training_pair, family.clone(), &seed)
                        .map_err(invalid)?;
                training.push(ExecutedCellBundle::from_nonheldout_world(
                    &binding,
                    training_world,
                )?);

                let heldout_pair =
                    match_identity(&policy, SplitIdentity::HeldOut, replicate_index)?;
                let heldout_world =
                    generate_authorized_heldout_world(heldout_pair, family.clone(), &seed, session)
                        .map_err(refused)?;
                heldout.push(ExecutedCellBundle::from_authorized_heldout_world(
                    &binding,
                    heldout_world,
                    session,
                )?);
            }
        }

        // Marginalized replicate zero contains both evaluator cohorts, so the frozen permutation
        // is non-no-op. The same exact bundle is also the deterministic repeat coordinate.
        let repeat_index = 8;
        let repeat = heldout
            .get(repeat_index)
            .ok_or_else(|| invalid("frozen repeat cell missing"))?;
        let view =
            CanonicalMechanismView::from_validated_world(&repeat.world.spec.cell, &repeat.world)
                .map_err(invalid)?;
        let mut control_cell: CellIdentity = view.cell().clone();
        control_cell.control = ControlIdentity::EvaluatorCohortPermutationV1;
        let shell =
            EvaluatorControlShell::exact_cohort_permutation(control_cell, &repeat.world, view)
                .map_err(invalid)?;
        let report =
            analyze_authorized_heldout(&training, &heldout, &shell, repeat, &binding, session)?;
        report.validate_authorized_heldout_against(
            &training, &heldout, &shell, repeat, &binding, session,
        )?;

        let mut envelope = HeldOutRunEnvelope {
            schema_version: HELDOUT_RUN_ENVELOPE_SCHEMA.into(),
            authorization_digest_sha256: session.authorization_digest_sha256().into(),
            verification_key_sha256: session.verification_key_sha256().into(),
            authority_policy_sha256: session.authority_policy_sha256().into(),
            ledger_namespace_sha256: session.ledger_namespace_sha256().into(),
            run_nonce_sha256: session.run_nonce_sha256().into(),
            issued_at_unix_seconds: session.validity_interval().0,
            expires_at_unix_seconds: session.validity_interval().1,
            validation_semantics:
                "authoritative-only-after-exact-recomputation-inside-owning-live-session".into(),
            training_bundles: training,
            heldout_bundles: heldout,
            report,
            canonical_envelope_sha256: String::new(),
        };
        envelope.canonical_envelope_sha256 = envelope.canonical_digest()?;
        let repeat = envelope
            .heldout_bundles
            .get(repeat_index)
            .ok_or_else(|| invalid("frozen repeat cell missing"))?;
        envelope.validate_in_session(&binding, &shell, repeat, session)?;
        let bytes = serde_json::to_vec(&envelope)?;
        if bytes.len() > REPORT_JSON_MAX_BYTES {
            return Err(OracleError::Resource(
                "held-out envelope exceeds frozen report byte cap".into(),
            ));
        }
        persist_no_clobber(&paths.output_json, &bytes, session.run_nonce_sha256())?;
        Ok(envelope.canonical_envelope_sha256)
    })
}

fn match_identity(
    policy: &FrozenRunPolicy,
    split: SplitIdentity,
    replicate_index: u32,
) -> Result<MatchIdentity, OracleError> {
    let pair = MatchIdentity {
        replacement_preregistration_sha256: policy.preregistration_fixture_sha256.clone(),
        implementation: ImplementationIdentity::Frozen(policy.frozen_implementation_commit.into()),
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

fn read_bounded_secret(path: &Path) -> Result<String, OracleError> {
    let path_metadata = fs::symlink_metadata(path)?;
    if path_metadata.file_type().is_symlink() || !path_metadata.is_file() {
        return Err(refused("seed path must be a non-symlink regular file"));
    }
    if path_metadata.len() > SEED_FILE_MAX_BYTES as u64 {
        return Err(OracleError::Resource(
            "seed file exceeds 65-byte cap".into(),
        ));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "linux")]
    options.custom_flags(0x20_000);
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    options.custom_flags(0x100);
    let file = options.open(path)?;
    let opened_metadata = file.metadata()?;
    if !opened_metadata.is_file() {
        return Err(refused("seed path must be a regular file"));
    }
    #[cfg(unix)]
    if path_metadata.dev() != opened_metadata.dev() || path_metadata.ino() != opened_metadata.ino()
    {
        return Err(refused("seed pathname changed while opening"));
    }
    let mut bytes = Vec::new();
    file.take((SEED_FILE_MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > SEED_FILE_MAX_BYTES {
        return Err(OracleError::Resource(
            "seed file exceeds 65-byte cap".into(),
        ));
    }
    let text = String::from_utf8(bytes).map_err(|_| refused("seed file is not UTF-8"))?;
    Ok(text.strip_suffix('\n').unwrap_or(&text).to_owned())
}

fn persist_no_clobber(path: &Path, bytes: &[u8], nonce: &str) -> Result<(), OracleError> {
    let parent = path
        .parent()
        .filter(|value| !value.as_os_str().is_empty())
        .ok_or_else(|| invalid("output path must have an explicit parent"))?;
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| invalid("output path requires a UTF-8 file name"))?;
    let parent_metadata = fs::symlink_metadata(parent)?;
    if parent_metadata.file_type().is_symlink() || !parent_metadata.is_dir() {
        return Err(refused("output parent must be a non-symlink directory"));
    }
    let canonical_parent = fs::canonicalize(parent)?;
    let parent_handle = File::open(&canonical_parent)?;
    let opened_metadata = parent_handle.metadata()?;
    #[cfg(unix)]
    if parent_metadata.dev() != opened_metadata.dev()
        || parent_metadata.ino() != opened_metadata.ino()
    {
        return Err(refused("output directory changed while opening"));
    }
    let final_path = canonical_parent.join(name);
    let temporary_path = canonical_parent.join(format!(".{name}.{nonce}.tmp"));
    let mut temporary = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary_path)?;
    let write_result = temporary
        .write_all(bytes)
        .and_then(|()| temporary.sync_all())
        .and_then(|()| fs::hard_link(&temporary_path, &final_path))
        .and_then(|()| parent_handle.sync_all());
    let cleanup_result = fs::remove_file(&temporary_path);
    write_result?;
    cleanup_result?;
    #[cfg(unix)]
    {
        let final_metadata = fs::symlink_metadata(&canonical_parent)?;
        if final_metadata.dev() != opened_metadata.dev()
            || final_metadata.ino() != opened_metadata.ino()
        {
            return Err(refused("output directory changed during persistence"));
        }
    }
    Ok(())
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(message.into())
}

fn refused(message: impl Into<String>) -> OracleError {
    OracleError::Refused(message.into())
}

#[allow(dead_code)]
fn v5_contract_is_capability_typed_without_opening_seed_or_instantiating_heldout() {
    let _entry: fn(FrozenRunPolicy, &HeldOutRunPaths) -> Result<String, OracleError> = run_once;
    let _cell_set: fn(&str, &ImplementationIdentity) -> Result<String, String> =
        canonical_heldout_cell_set_sha256;
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use ed25519_dalek::SigningKey;

    use super::*;
    use crate::successor_authority::{
        SIGNATURE_DOMAIN, SIGNED_AUTHORIZATION_SCHEMA, SignedAuthorizationClaims,
    };

    const PREREGISTRATION: &str =
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const IMPLEMENTATION: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const SEED_COMMITMENT: &str =
        "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    const POLICY: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let unique = format!(
                "ratahq-v5-run-contract-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            );
            let path = std::env::temp_dir().join(unique);
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn invalid_authority_refuses_before_seed_open_or_heldout_construction() {
        let scratch = Scratch::new();
        let ledger = scratch.0.join("ledger");
        fs::create_dir(&ledger).unwrap();
        let ledger_namespace = sha256(
            fs::canonicalize(&ledger)
                .unwrap()
                .to_str()
                .unwrap()
                .as_bytes(),
        );
        let signing = SigningKey::from_bytes(&[7_u8; 32]);
        let verification_key_hex = Box::leak(
            signing
                .verifying_key()
                .to_bytes()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
                .into_boxed_str(),
        );
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let cell_set = canonical_heldout_cell_set_sha256(
            PREREGISTRATION,
            &ImplementationIdentity::Frozen(IMPLEMENTATION.into()),
        )
        .unwrap();
        let authorization = SignedAuthorization {
            claims: SignedAuthorizationClaims {
                schema_version: SIGNED_AUTHORIZATION_SCHEMA.into(),
                signature_domain: SIGNATURE_DOMAIN.into(),
                preregistration_fixture_sha256: PREREGISTRATION.into(),
                frozen_implementation_commit: IMPLEMENTATION.into(),
                review_target_commit: "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".into(),
                tracked_review_report_sha256:
                    "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff".into(),
                canonical_heldout_cell_set_sha256: cell_set.clone(),
                seed_commitment_sha256: SEED_COMMITMENT.into(),
                ledger_namespace_sha256: ledger_namespace,
                authority_policy_sha256: POLICY.into(),
                run_nonce_sha256:
                    "1111111111111111111111111111111111111111111111111111111111111111".into(),
                issued_at_unix_seconds: now.saturating_sub(1),
                expires_at_unix_seconds: now.saturating_add(60),
                max_runs: 1,
                descriptive_only: true,
                production_authorized: false,
            },
            signature_hex: "00".repeat(64),
        };
        let authorization_path = scratch.0.join("authorization.json");
        fs::write(
            &authorization_path,
            serde_json::to_vec(&authorization).unwrap(),
        )
        .unwrap();
        let missing_seed = scratch.0.join("must-not-be-opened.seed");
        let paths = HeldOutRunPaths {
            authorization_json: authorization_path,
            seed_file: missing_seed.clone(),
            output_json: scratch.0.join("result.json"),
        };
        let policy = FrozenRunPolicy::new(
            verification_key_hex,
            PREREGISTRATION.into(),
            IMPLEMENTATION,
            cell_set,
            SEED_COMMITMENT,
            POLICY,
            Box::leak(
                authorization
                    .claims
                    .ledger_namespace_sha256
                    .clone()
                    .into_boxed_str(),
            ),
            ledger.clone(),
            3_600,
            64,
        );

        let error = run_once(policy, &paths).unwrap_err().to_string();

        assert!(error.contains("signature refused"));
        assert!(!missing_seed.exists());
        assert_eq!(fs::read_dir(ledger).unwrap().count(), 0);
        assert!(!paths.output_json.exists());
    }
}
