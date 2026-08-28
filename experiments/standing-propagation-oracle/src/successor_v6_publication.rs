//! Descriptor-relative, recoverable publication for one externally claimed v6 campaign.
//!
//! A local file is recoverable staging, never authoritative evidence. Authority exists only after
//! the caller obtains a signed, witnessed commit from an independently administered custodian and
//! this module verifies that terminal transition against the caller's checkpoint tracker.

use std::{
    ffi::OsStr,
    fs::File,
    io::{Read, Write},
    path::{Component, Path},
    time::{SystemTime, UNIX_EPOCH},
};

use rustix::{
    fd::OwnedFd,
    fs::{self, AtFlags, Mode, OFlags},
    io::Errno,
};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::successor_v6_custody::{
    CheckpointEvidence, CheckpointTracker, CustodyError, CustodyReceipt, CustodyState,
    TrustedCustodyPolicy, VerifiedClaim, VerifiedTerminal, verify_terminal,
};

const PUBLICATION_MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_BASENAME_BYTES: usize = 255;

#[derive(Debug, Error)]
pub enum PublicationError {
    #[error("publication path or payload refused")]
    Invalid,
    #[error("publication conflicts with existing bytes")]
    Conflict,
    #[error("publication I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("custodian call was refused")]
    CustodianRefused,
    #[error("custodian commit remained ambiguous after recovery")]
    CustodianAmbiguous,
    #[error("custody proof refused: {0}")]
    Custody(#[from] CustodyError),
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

/// Successful result: both the recoverable local file and external committed transition exist.
pub struct PublishedCommit {
    pub local_file_was_recovered: bool,
    pub terminal: VerifiedTerminal,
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
}

/// Publish exact bytes and commit their digest externally. Wall and monotonic validity are checked
/// immediately before the atomic no-clobber link and again while verifying the terminal receipt.
pub fn publish_and_commit(
    directory: &PublicationDirectory,
    final_name: &OsStr,
    bytes: &[u8],
    claim: VerifiedClaim,
    tracker: &mut CheckpointTracker,
    policy: &TrustedCustodyPolicy,
    custodian: &mut impl IndependentCustodianClient,
) -> Result<PublishedCommit, PublicationError> {
    let now = unix_seconds()?;
    publish_and_commit_at(
        directory, final_name, bytes, claim, tracker, policy, custodian, now,
    )
}

#[allow(clippy::too_many_arguments)]
fn publish_and_commit_at(
    directory: &PublicationDirectory,
    final_name: &OsStr,
    bytes: &[u8],
    claim: VerifiedClaim,
    tracker: &mut CheckpointTracker,
    policy: &TrustedCustodyPolicy,
    custodian: &mut impl IndependentCustodianClient,
    now_unix_seconds: u64,
) -> Result<PublishedCommit, PublicationError> {
    validate_basename(final_name)?;
    if bytes.is_empty() || bytes.len() > PUBLICATION_MAX_BYTES {
        return Err(PublicationError::Invalid);
    }
    let payload_sha256 = sha256(bytes);
    let stage_name = format!(".ratahq-{payload_sha256}.stage");
    stage_exact_bytes(directory, OsStr::new(&stage_name), bytes)?;

    // This is deliberately adjacent to the only local commit point.
    claim.ensure_live(now_unix_seconds)?;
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
    // Re-open through the directory descriptor after the link so a swapped staging pathname can
    // never cause the custodian to commit bytes other than the requested payload.
    verify_relative_bytes(directory, final_name, bytes)?;
    fs::fsync(&directory.fd).map_err(io_error)?;
    match fs::unlinkat(&directory.fd, Path::new(&stage_name), AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => {}
        Err(error) => return Err(io_error(error).into()),
    }
    fs::fsync(&directory.fd).map_err(io_error)?;

    let campaign = claim.campaign_digest_sha256().to_owned();
    let evidence = match custodian.commit(&campaign, &payload_sha256) {
        Ok(evidence) => evidence,
        Err(CustodianCallError::Ambiguous) => custodian
            .recover_commit(&campaign, &payload_sha256)
            .map_err(|error| match error {
                CustodianCallError::Refused => PublicationError::CustodianRefused,
                CustodianCallError::Ambiguous => PublicationError::CustodianAmbiguous,
            })?,
        Err(CustodianCallError::Refused) => return Err(PublicationError::CustodianRefused),
    };
    let terminal = verify_terminal(
        claim,
        &evidence.receipt,
        &evidence.checkpoint,
        tracker,
        policy,
        now_unix_seconds,
    )?;
    if terminal.state != CustodyState::Committed
        || terminal.envelope_sha256.as_deref() != Some(payload_sha256.as_str())
    {
        return Err(PublicationError::CustodianRefused);
    }
    Ok(PublishedCommit {
        local_file_was_recovered: recovered,
        terminal,
    })
}

fn stage_exact_bytes(
    directory: &PublicationDirectory,
    stage_name: &OsStr,
    bytes: &[u8],
) -> Result<(), PublicationError> {
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    match fs::openat(
        &directory.fd,
        Path::new(stage_name),
        flags,
        Mode::RUSR | Mode::WUSR,
    ) {
        Ok(fd) => {
            let mut file = File::from(fd);
            file.write_all(bytes)?;
            file.sync_all()?;
            Ok(())
        }
        Err(Errno::EXIST) => verify_relative_bytes(directory, stage_name, bytes),
        Err(error) => Err(io_error(error).into()),
    }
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
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| PublicationError::Invalid)
        .map(|duration| duration.as_secs())
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn io_error(error: Errno) -> std::io::Error {
    std::io::Error::from_raw_os_error(error.raw_os_error())
}

#[cfg(test)]
mod tests {
    use std::{fs as stdfs, path::PathBuf};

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

    struct TestClient {
        custodian: ConformanceCustodian,
        commit_at: u64,
        ambiguous_once: bool,
        commits: usize,
        recoveries: usize,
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
    fn atomic_no_clobber_publish_recovers_ambiguous_external_commit() {
        let temp = TempDirectory::new("commit");
        let directory = PublicationDirectory::open_no_follow(&temp.0).unwrap();
        let (mut client, policy, mut tracker, claim) = claimed(true);
        let bytes = br#"{"schema":"committed-test-payload"}"#;
        let published = publish_and_commit_at(
            &directory,
            OsStr::new("result.json"),
            bytes,
            claim,
            &mut tracker,
            &policy,
            &mut client,
            1_100,
        )
        .unwrap();
        assert!(!published.local_file_was_recovered);
        assert_eq!(published.terminal.state, CustodyState::Committed);
        assert_eq!(client.commits, 1);
        assert_eq!(client.recoveries, 1);
        assert_eq!(stdfs::read(temp.0.join("result.json")).unwrap(), bytes);
    }

    #[test]
    fn existing_identical_file_is_recovered_but_conflict_and_expiry_refuse() {
        let temp = TempDirectory::new("recovery");
        let bytes = b"exact payload";
        stdfs::write(temp.0.join("result.json"), bytes).unwrap();
        let directory = PublicationDirectory::open_no_follow(&temp.0).unwrap();
        let (mut client, policy, mut tracker, claim) = claimed(false);
        let recovered = publish_and_commit_at(
            &directory,
            OsStr::new("result.json"),
            bytes,
            claim,
            &mut tracker,
            &policy,
            &mut client,
            1_100,
        )
        .unwrap();
        assert!(recovered.local_file_was_recovered);

        let conflicting = TempDirectory::new("conflict");
        stdfs::write(conflicting.0.join("result.json"), b"other").unwrap();
        let directory = PublicationDirectory::open_no_follow(&conflicting.0).unwrap();
        let (mut client, policy, mut tracker, claim) = claimed(false);
        assert!(matches!(
            publish_and_commit_at(
                &directory,
                OsStr::new("result.json"),
                bytes,
                claim,
                &mut tracker,
                &policy,
                &mut client,
                1_100,
            ),
            Err(PublicationError::Conflict)
        ));
        assert_eq!(client.commits, 0);

        let expired = TempDirectory::new("expired");
        let directory = PublicationDirectory::open_no_follow(&expired.0).unwrap();
        let (mut client, policy, mut tracker, claim) = claimed(false);
        assert!(matches!(
            publish_and_commit_at(
                &directory,
                OsStr::new("result.json"),
                bytes,
                claim,
                &mut tracker,
                &policy,
                &mut client,
                1_300,
            ),
            Err(PublicationError::Custody(CustodyError::TimeRefused))
        ));
        assert_eq!(client.commits, 0);
        assert!(!expired.0.join("result.json").exists());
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
        let (mut client, policy, mut tracker, claim) = claimed(false);
        assert!(
            publish_and_commit_at(
                &directory,
                OsStr::new("result.json"),
                b"payload",
                claim,
                &mut tracker,
                &policy,
                &mut client,
                1_100,
            )
            .is_err()
        );
        assert_eq!(client.commits, 0);
    }
}
