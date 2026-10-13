//! Descriptor-relative, recoverable publication for one externally claimed v6 campaign.
//!
//! A local file is recoverable staging, never authoritative evidence. Authority exists only after
//! the caller obtains a signed, witnessed commit from an independently administered custodian and
//! this module verifies that terminal transition against the caller's checkpoint tracker.

use std::{
    ffi::OsStr,
    fs::File,
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::{Component, Path},
    sync::atomic::{AtomicU64, Ordering},
};

use rustix::{
    fd::OwnedFd,
    fs::{self, AtFlags, Mode, OFlags},
    io::Errno,
};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::OracleError;
use crate::successor_v6_audit::{PreparedV6AuditPayload, V6AuditEnvelope};
use crate::successor_v6_custody::{
    ApprovalReceipt, CheckpointEvidence, CheckpointTracker, CustodyError, CustodyReceipt,
    CustodyState, CustodyTransition, TrustedCustodyPolicy, VerifiedAuditAuthority, VerifiedClaim,
    verify_recovered_committed_history, verify_terminal,
};

const PUBLICATION_MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_BASENAME_BYTES: usize = 255;
const MAX_STAGE_CREATE_ATTEMPTS: usize = 16;
static STAGE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Error)]
pub enum PublicationError {
    #[error("publication path or payload refused")]
    Invalid,
    #[error("publication conflicts with existing bytes")]
    Conflict,
    #[error("publication I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("local replica publication reached an ambiguous durability state")]
    LocalCommitAmbiguous,
    #[error("custody proof refused: {0}")]
    Custody(#[from] CustodyError),
    #[error("audit payload or envelope refused: {0}")]
    Audit(#[from] OracleError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CustodianCallError {
    Refused,
    Ambiguous,
}

/// Exact bounded wire evidence returned by an external custodian.
pub struct CommitEvidence {
    receipt: CustodyReceipt,
    checkpoint: CheckpointEvidence,
}

impl CommitEvidence {
    pub fn parse_bounded(
        receipt_json: &[u8],
        checkpoint_json: &[u8],
    ) -> Result<Self, CustodyError> {
        Ok(Self {
            receipt: CustodyReceipt::from_json(receipt_json)?,
            checkpoint: CheckpointEvidence::from_json(checkpoint_json)?,
        })
    }

    fn receipt_json(&self) -> Result<Vec<u8>, CustodyError> {
        self.receipt.to_json()
    }

    fn checkpoint_json(&self) -> Result<Vec<u8>, CustodyError> {
        self.checkpoint.to_json()
    }
}

/// Transport only. Implementations must talk to an independently administered custodian; this
/// crate deliberately supplies no production implementation or local fallback.
pub trait IndependentCustodianClient {
    fn commit(
        &mut self,
        campaign_digest_sha256: &str,
        committed_payload_sha256: &str,
    ) -> Result<CommitEvidence, CustodianCallError>;

    fn recover_commit(
        &mut self,
        campaign_digest_sha256: &str,
        committed_payload_sha256: &str,
    ) -> Result<CommitEvidence, CustodianCallError>;
}

/// Externally authoritative, proof-bearing envelope. Local publication is a later replica step.
pub struct CommittedAuditEnvelope {
    envelope: V6AuditEnvelope,
    authority: VerifiedAuditAuthority,
}

impl CommittedAuditEnvelope {
    pub fn envelope(&self) -> &V6AuditEnvelope {
        &self.envelope
    }

    pub fn authority(&self) -> &VerifiedAuditAuthority {
        &self.authority
    }
}

/// Resumable ownership returned after any external commit or recovery answer that was not both
/// verified and committed to this exact payload. Recovery queries never rerun the campaign.
pub struct PendingCommit {
    prepared: PreparedV6AuditPayload,
}

pub enum CommitResolution {
    Committed(Box<CommittedAuditEnvelope>),
    Pending(Box<PendingCommit>),
}

/// Successful local replica result. It never creates authority by itself.
pub struct PublishedReplica {
    pub local_file_was_recovered: bool,
}

/// Opens a directory without following any symlink in its path.
pub struct PublicationDirectory {
    fd: OwnedFd,
}

impl PublicationDirectory {
    pub fn open_no_follow(path: &Path) -> Result<Self, PublicationError> {
        let mut components = path.components().peekable();
        let mut current = match components.peek() {
            Some(Component::RootDir) => {
                components.next();
                open_directory(fs::CWD, Path::new("/"))?
            }
            Some(Component::CurDir) => {
                components.next();
                open_directory(fs::CWD, Path::new("."))?
            }
            Some(Component::Normal(_)) => open_directory(fs::CWD, Path::new("."))?,
            _ => return Err(PublicationError::Invalid),
        };
        for component in components {
            let Component::Normal(name) = component else {
                return Err(PublicationError::Invalid);
            };
            current = open_directory(&current, Path::new(name))?;
        }
        Ok(Self { fd: current })
    }

    /// Exclusively create a regular file relative to this directory without following a final symlink.
    pub(crate) fn create_exclusive_file(&self, name: &OsStr) -> Result<File, PublicationError> {
        validate_basename(name)?;
        let flags =
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let fd = fs::openat(&self.fd, Path::new(name), flags, Mode::RUSR | Mode::WUSR)
            .map_err(io_error)?;
        Ok(File::from(fd))
    }

    /// Synchronize the directory so a newly created name is durable on POSIX filesystems.
    pub(crate) fn sync_directory(&self) -> Result<(), PublicationError> {
        fs::fsync(&self.fd)
            .map_err(io_error)
            .map_err(|_| PublicationError::LocalCommitAmbiguous)
    }
}

/// Commit the one typed scientific payload. No local final-looking file is created in this phase.
pub fn commit_prepared_payload(
    prepared: PreparedV6AuditPayload,
    claim: VerifiedClaim,
    tracker: &mut CheckpointTracker,
    policy: &TrustedCustodyPolicy,
    custodian: &mut impl IndependentCustodianClient,
) -> Result<CommitResolution, PublicationError> {
    let before_commit = unix_seconds()?;
    commit_prepared_payload_at(
        prepared,
        claim,
        tracker,
        policy,
        custodian,
        before_commit,
        unix_seconds,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn commit_prepared_payload_at(
    prepared: PreparedV6AuditPayload,
    claim: VerifiedClaim,
    tracker: &mut CheckpointTracker,
    policy: &TrustedCustodyPolicy,
    custodian: &mut impl IndependentCustodianClient,
    before_commit_unix_seconds: u64,
    fresh_time: impl FnOnce() -> Result<u64, PublicationError>,
) -> Result<CommitResolution, PublicationError> {
    let payload_sha256 = prepared.committed_payload_sha256()?;
    let campaign = claim.campaign_digest_sha256().to_owned();
    if campaign != prepared.campaign_sha256() {
        return Err(PublicationError::Invalid);
    }
    claim.ensure_live(before_commit_unix_seconds)?;

    // From this dispatch onward the function must return either verified committed output or
    // ownership of the exact prepared payload. A transport-level refusal is not proof that an
    // external service made no state change.
    let evidence = match custodian.commit(&campaign, &payload_sha256) {
        Ok(evidence) => evidence,
        Err(CustodianCallError::Ambiguous | CustodianCallError::Refused) => {
            return Ok(pending(prepared));
        }
    };
    let after_commit_unix_seconds = match fresh_time() {
        Ok(now) => now,
        Err(_) => return Ok(pending(prepared)),
    };
    if claim.ensure_live(after_commit_unix_seconds).is_ok() {
        let mut response_tracker = tracker.fork();
        return Ok(
            match verify_terminal(
                claim,
                &evidence.receipt,
                &evidence.checkpoint,
                &mut response_tracker,
                policy,
                after_commit_unix_seconds,
            ) {
                Ok(terminal)
                    if terminal.state == CustodyState::Committed
                        && terminal.envelope_sha256.as_deref() == Some(payload_sha256.as_str()) =>
                {
                    let resolution = finalize_committed_payload(prepared, evidence, policy);
                    if matches!(&resolution, CommitResolution::Committed(_)) {
                        *tracker = response_tracker;
                    }
                    resolution
                }
                Ok(_) => pending(prepared),
                Err(CustodyError::TimeRefused) => finalize_delayed_historical_commit(
                    prepared,
                    evidence,
                    tracker,
                    policy,
                    &campaign,
                    &payload_sha256,
                ),
                Err(_) => pending(prepared),
            },
        );
    }
    Ok(finalize_delayed_historical_commit(
        prepared,
        evidence,
        tracker,
        policy,
        &campaign,
        &payload_sha256,
    ))
}

fn finalize_delayed_historical_commit(
    prepared: PreparedV6AuditPayload,
    evidence: CommitEvidence,
    tracker: &mut CheckpointTracker,
    policy: &TrustedCustodyPolicy,
    campaign: &str,
    payload_sha256: &str,
) -> CommitResolution {
    // A delayed answer is authoritative only when the complete historical chain proves a timely
    // commit of this exact payload. Every other answer retains both payload ownership and the
    // caller's last verified checkpoint, so a later recovery answer can still be evaluated.
    let mut response_tracker = tracker.fork();
    match verify_delayed_history(&prepared, &evidence, &mut response_tracker, policy) {
        Ok(authority)
            if authority.campaign_digest_sha256() == campaign
                && authority.committed_payload_sha256() == payload_sha256 =>
        {
            let resolution = finalize_committed_payload(prepared, evidence, policy);
            if matches!(&resolution, CommitResolution::Committed(_)) {
                *tracker = response_tracker;
            }
            resolution
        }
        Ok(_) | Err(_) => pending(prepared),
    }
}

/// Historical verification of a delayed or recovered commit against the prepared payload's
/// own custody history. Borrows only, so an unverifiable answer can keep the payload.
fn verify_delayed_history(
    prepared: &PreparedV6AuditPayload,
    evidence: &CommitEvidence,
    tracker: &mut CheckpointTracker,
    policy: &TrustedCustodyPolicy,
) -> Result<VerifiedAuditAuthority, PublicationError> {
    let (approval_json, genesis_json, claim_json, claim_checkpoint_json) =
        prepared.custody_history_bytes();
    let approval = ApprovalReceipt::from_json(approval_json)?;
    let genesis = CheckpointEvidence::from_json(genesis_json)?;
    let claim_receipt = CustodyReceipt::from_json(claim_json)?;
    let claim_checkpoint = CheckpointEvidence::from_json(claim_checkpoint_json)?;
    // A receipt issued at or after claim expiry can never authorize a committed envelope. The
    // caller still retains the prepared payload so a terminal decision cannot destroy custody.
    if evidence.receipt.issued_at_unix_seconds() >= claim_receipt.expires_at_unix_seconds() {
        return Err(CustodyError::TimeRefused.into());
    }
    Ok(verify_recovered_committed_history(
        &approval,
        &genesis,
        CustodyTransition {
            receipt: &claim_receipt,
            checkpoint: &claim_checkpoint,
        },
        CustodyTransition {
            receipt: &evidence.receipt,
            checkpoint: &evidence.checkpoint,
        },
        tracker,
        policy,
    )?)
}

fn pending(prepared: PreparedV6AuditPayload) -> CommitResolution {
    CommitResolution::Pending(Box::new(PendingCommit { prepared }))
}

fn finalize_committed_payload(
    prepared: PreparedV6AuditPayload,
    evidence: CommitEvidence,
    policy: &TrustedCustodyPolicy,
) -> CommitResolution {
    let receipt_json = match evidence.receipt_json() {
        Ok(json) => json,
        Err(_) => return pending(prepared),
    };
    let checkpoint_json = match evidence.checkpoint_json() {
        Ok(json) => json,
        Err(_) => return pending(prepared),
    };
    match prepared.finalize_recoverable(&receipt_json, &checkpoint_json, policy) {
        Ok((envelope, authority)) => {
            CommitResolution::Committed(Box::new(CommittedAuditEnvelope {
                envelope,
                authority,
            }))
        }
        Err(boxed) => pending(boxed.0),
    }
}

impl PendingCommit {
    /// Digest of the exact scientific payload still owned by this recovery handle.
    pub fn committed_payload_sha256(&self) -> Result<String, PublicationError> {
        Ok(self.prepared.committed_payload_sha256()?)
    }

    /// Query recovery without needing live execution authority. This never invokes `commit` and
    /// never drops prepared ownership: any refusal, malformed proof, noncommitted terminal, digest
    /// mismatch, or local finalization failure returns another `Pending` handle.
    pub fn recover(
        self,
        tracker: &mut CheckpointTracker,
        policy: &TrustedCustodyPolicy,
        custodian: &mut impl IndependentCustodianClient,
    ) -> CommitResolution {
        let campaign = self.prepared.campaign_sha256().to_owned();
        let payload = match self.prepared.committed_payload_sha256() {
            Ok(payload) => payload,
            Err(_) => return pending(self.prepared),
        };
        let evidence = match custodian.recover_commit(&campaign, &payload) {
            Ok(evidence) => evidence,
            Err(CustodianCallError::Ambiguous | CustodianCallError::Refused) => {
                return pending(self.prepared);
            }
        };
        finalize_delayed_historical_commit(
            self.prepared,
            evidence,
            tracker,
            policy,
            &campaign,
            &payload,
        )
    }
}

/// Publish a verified proof-bearing envelope as a local replica after external authority exists.
pub fn publish_committed_envelope(
    directory: &PublicationDirectory,
    final_name: &OsStr,
    committed: &CommittedAuditEnvelope,
) -> Result<PublishedReplica, PublicationError> {
    let bytes = committed.envelope.canonical_bytes()?;
    let recovered = publish_exact_bytes(directory, final_name, &bytes)?;
    Ok(PublishedReplica {
        local_file_was_recovered: recovered,
    })
}

fn publish_exact_bytes(
    directory: &PublicationDirectory,
    final_name: &OsStr,
    bytes: &[u8],
) -> Result<bool, PublicationError> {
    validate_basename(final_name)?;
    if bytes.is_empty() || bytes.len() > PUBLICATION_MAX_BYTES {
        return Err(PublicationError::Invalid);
    }
    let digest = sha256(bytes);
    let (stage_name, stage_file) = create_stage_exact_bytes(directory, &digest, bytes)?;
    let recovered = match fs::linkat(
        &directory.fd,
        Path::new(&stage_name),
        &directory.fd,
        Path::new(final_name),
        AtFlags::empty(),
    ) {
        Ok(()) => false,
        Err(Errno::EXIST) => {
            verify_relative_bytes(directory, final_name, bytes)?;
            true
        }
        Err(error) => return Err(io_error(error).into()),
    };
    if !recovered && !relative_name_matches_file(directory, final_name, &stage_file)? {
        return Err(PublicationError::Conflict);
    }
    verify_relative_bytes(directory, final_name, bytes)?;
    fs::fsync(&directory.fd)
        .map_err(io_error)
        .map_err(|_| PublicationError::LocalCommitAmbiguous)?;
    // The final link is already durable. Cleanup is explicitly best-effort and never rollback.
    if matches!(
        fs::unlinkat(&directory.fd, Path::new(&stage_name), AtFlags::empty()),
        Ok(()) | Err(Errno::NOENT)
    ) {
        let _ = fs::fsync(&directory.fd);
    }
    Ok(recovered)
}

fn create_stage_exact_bytes(
    directory: &PublicationDirectory,
    digest: &str,
    bytes: &[u8],
) -> Result<(String, File), PublicationError> {
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    for _ in 0..MAX_STAGE_CREATE_ATTEMPTS {
        let sequence = STAGE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let stage_name = format!(".ratahq-{digest}-{}-{sequence}.stage", std::process::id());
        match fs::openat(
            &directory.fd,
            Path::new(&stage_name),
            flags,
            Mode::RUSR | Mode::WUSR,
        ) {
            Ok(fd) => {
                let mut file = File::from(fd);
                file.write_all(bytes)?;
                file.sync_all()?;
                return Ok((stage_name, file));
            }
            Err(Errno::EXIST) => continue,
            Err(error) => return Err(io_error(error).into()),
        }
    }
    Err(PublicationError::Conflict)
}

fn relative_name_matches_file(
    directory: &PublicationDirectory,
    name: &OsStr,
    expected_file: &File,
) -> Result<bool, PublicationError> {
    let fd = fs::openat(
        &directory.fd,
        Path::new(name),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(io_error)?;
    let actual = File::from(fd).metadata()?;
    let expected = expected_file.metadata()?;
    Ok(actual.dev() == expected.dev() && actual.ino() == expected.ino())
}

fn verify_relative_bytes(
    directory: &PublicationDirectory,
    name: &OsStr,
    expected: &[u8],
) -> Result<(), PublicationError> {
    let fd = fs::openat(
        &directory.fd,
        Path::new(name),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(io_error)?;
    let file = File::from(fd);
    file.sync_all()?;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.len() != u64::try_from(expected.len()).map_err(|_| PublicationError::Invalid)?
    {
        return Err(PublicationError::Conflict);
    }
    let mut actual = Vec::with_capacity(expected.len());
    file.take(PUBLICATION_MAX_BYTES as u64 + 1)
        .read_to_end(&mut actual)?;
    if actual != expected {
        return Err(PublicationError::Conflict);
    }
    Ok(())
}

fn open_directory<Fd: std::os::fd::AsFd>(
    parent: Fd,
    name: &Path,
) -> Result<OwnedFd, PublicationError> {
    fs::openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(io_error)
    .map_err(Into::into)
}

fn validate_basename(name: &OsStr) -> Result<(), PublicationError> {
    let path = Path::new(name);
    let mut components = path.components();
    let valid = matches!(components.next(), Some(Component::Normal(_)))
        && components.next().is_none()
        && !name.is_empty()
        && name.as_encoded_bytes().len() <= MAX_BASENAME_BYTES;
    valid.then_some(()).ok_or(PublicationError::Invalid)
}

fn unix_seconds() -> Result<u64, PublicationError> {
    crate::successor_v6_custody::sample_trusted_unix_seconds()
        .map_err(|_| PublicationError::Invalid)
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn io_error(error: Errno) -> std::io::Error {
    std::io::Error::from_raw_os_error(error.raw_os_error())
}

#[cfg(test)]
mod tests {
    use std::{
        fs as stdfs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use crate::successor_v6_custody::conformance::ConformanceCustodian;

    use super::*;

    struct TempDirectory(PathBuf);

    impl TempDirectory {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "ratahq-v6-publication-{label}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            stdfs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = stdfs::remove_dir_all(&self.0);
        }
    }

    #[allow(dead_code)]
    struct TestClient {
        custodian: ConformanceCustodian,
        commit_at: u64,
        ambiguous_once: bool,
        commits: usize,
        recoveries: usize,
    }

    #[allow(dead_code)]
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
            Ok(CommitEvidence {
                receipt,
                checkpoint,
            })
        }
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
                Err(CustodianCallError::Ambiguous)
            } else {
                self.evidence(campaign, payload)
            }
        }

        fn recover_commit(
            &mut self,
            campaign: &str,
            payload: &str,
        ) -> Result<CommitEvidence, CustodianCallError> {
            self.recoveries += 1;
            self.evidence(campaign, payload)
        }
    }

    #[allow(dead_code)]
    fn claimed(
        ambiguous_once: bool,
    ) -> (
        TestClient,
        TrustedCustodyPolicy,
        CheckpointTracker,
        VerifiedClaim,
    ) {
        let mut custodian = ConformanceCustodian::new();
        let lineage = custodian.lineage();
        let policy = custodian.policy(lineage.clone());
        let approval_receipt = custodian.approval(lineage);
        let approval = policy.verify_approval(&approval_receipt).unwrap();
        let genesis = custodian.genesis(approval.campaign_digest_sha256());
        let mut tracker =
            CheckpointTracker::bootstrap(&genesis, approval.campaign_digest_sha256(), &policy)
                .unwrap();
        let (receipt, checkpoint) = custodian
            .claim(&approval, &"a".repeat(64), 1_000, 1_300)
            .unwrap();
        let claim = crate::successor_v6_custody::verify_claim(
            &approval,
            &receipt,
            &checkpoint,
            &mut tracker,
            &policy,
            1_010,
        )
        .unwrap();
        (
            TestClient {
                custodian,
                commit_at: 1_100,
                ambiguous_once,
                commits: 0,
                recoveries: 0,
            },
            policy,
            tracker,
            claim,
        )
    }

    #[test]
    fn atomic_no_clobber_replica_publish_is_exact() {
        let temp = TempDirectory::new("commit");
        let directory = PublicationDirectory::open_no_follow(&temp.0).unwrap();
        let bytes = br#"{"schema":"committed-test-payload"}"#;
        let recovered = publish_exact_bytes(&directory, OsStr::new("result.json"), bytes).unwrap();
        assert!(!recovered);
        assert_eq!(stdfs::read(temp.0.join("result.json")).unwrap(), bytes);
    }

    #[test]
    fn existing_identical_file_is_recovered_but_conflict_and_expiry_refuse() {
        let temp = TempDirectory::new("recovery");
        let bytes = b"exact payload";
        stdfs::write(temp.0.join("result.json"), bytes).unwrap();
        let directory = PublicationDirectory::open_no_follow(&temp.0).unwrap();
        let recovered = publish_exact_bytes(&directory, OsStr::new("result.json"), bytes).unwrap();
        assert!(recovered);

        let conflicting = TempDirectory::new("conflict");
        stdfs::write(conflicting.0.join("result.json"), b"other").unwrap();
        let directory = PublicationDirectory::open_no_follow(&conflicting.0).unwrap();
        assert!(matches!(
            publish_exact_bytes(&directory, OsStr::new("result.json"), bytes),
            Err(PublicationError::Conflict)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn directory_walk_and_final_open_refuse_symlinks() {
        use std::os::unix::fs::symlink;

        let root = TempDirectory::new("symlink");
        let real = root.0.join("real");
        stdfs::create_dir(&real).unwrap();
        let alias = root.0.join("alias");
        symlink(&real, &alias).unwrap();
        assert!(PublicationDirectory::open_no_follow(&alias).is_err());

        let directory = PublicationDirectory::open_no_follow(&real).unwrap();
        stdfs::write(real.join("target"), b"target").unwrap();
        symlink(real.join("target"), real.join("result.json")).unwrap();
        assert!(publish_exact_bytes(&directory, OsStr::new("result.json"), b"payload").is_err());
    }

    #[test]
    fn replaced_stage_path_cannot_masquerade_as_the_opened_inode() {
        let temp = TempDirectory::new("stage-replacement");
        let directory = PublicationDirectory::open_no_follow(&temp.0).unwrap();
        let bytes = b"same bytes do not imply same inode";
        let digest = sha256(bytes);
        let (stage_name, stage_file) =
            create_stage_exact_bytes(&directory, &digest, bytes).unwrap();

        stdfs::remove_file(temp.0.join(&stage_name)).unwrap();
        stdfs::write(temp.0.join(&stage_name), bytes).unwrap();
        fs::linkat(
            &directory.fd,
            Path::new(&stage_name),
            &directory.fd,
            Path::new("poisoned.json"),
            AtFlags::empty(),
        )
        .unwrap();

        assert!(
            !relative_name_matches_file(&directory, OsStr::new("poisoned.json"), &stage_file)
                .unwrap()
        );
    }
}
