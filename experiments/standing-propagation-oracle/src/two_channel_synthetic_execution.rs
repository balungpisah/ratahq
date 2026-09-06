//! One-use, fail-closed execution boundary for the concealed synthetic held-out campaign.
//!
//! This is an internal process boundary, not independent custody. The seed is private and is only
//! borrowed by the campaign callback after exact-lineage verification and irreversible consume.
//!
//! Durable consume assumes a POSIX filesystem where `fsync` of a newly created file followed by
//! `fsync` of its parent directory persists the directory entry across crash or power loss. The
//! parent path is canonicalized so intermediate directory aliases do not block the no-follow
//! descriptor walk; the marker basename itself is created with `O_EXCL|O_NOFOLLOW`. That does not
//! claim protection against a hostile OS, remote filesystems that ignore `fsync`, or operators who
//! choose a different marker path. Power-loss claims require disposable-storage evidence; unit
//! tests use synthetic filesystem and campaign callbacks only.

use std::{
    ffi::OsStr,
    io::Write,
    path::{Component, Path},
    sync::atomic::{AtomicU8, Ordering},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{
    rational::Rational,
    successor_v6_publication::{PublicationDirectory, PublicationError},
    two_channel_passport::run_selected_synthetic_heldout,
    two_channel_preregistration::TwoChannelPreregistration,
};

/// Observed durable-consume steps. Directory sync must complete before campaign access.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum DurableConsumptionPhase {
    CreateNew,
    Write,
    FileSync,
    DirectorySync,
    Campaign,
}

pub(crate) trait DurableMarkerPhases {
    fn create_new(&mut self) -> Result<(), SyntheticExecutionError>;
    fn write(&mut self, bytes: &[u8]) -> Result<(), SyntheticExecutionError>;
    fn file_sync(&mut self) -> Result<(), SyntheticExecutionError>;
    fn directory_sync(&mut self) -> Result<(), SyntheticExecutionError>;
}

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

/// Sealed local custody for a synthetic held-out seed. The only public execution path requires
/// a directory-durable consumption marker before the selected campaign can access the seed.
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

    /// Test-only callback seam for exercising synthetic interpretation without claiming durable
    /// protected execution. Production callers cannot use it to bypass the marker boundary.
    #[cfg(test)]
    fn execute_synthetic_once<F>(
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

        // This synthetic seam still consumes before callback access. It is not crash-durable and
        // is therefore compiled only for local regressions, never exposed as held-out authority.
        self.state
            .compare_exchange(AVAILABLE, CONSUMED, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| SyntheticExecutionError::AlreadyConsumed)?;
        let measurements = campaign(&self.seed_secret)?;
        interpret(preregistration, digest, measurements)
    }

    /// Persist consumption with file-sync then parent-directory-sync before seed access or
    /// candidate execution. The marker is never removed, including on campaign or interpretation
    /// failure, so process restart cannot recreate the one-use capability.
    pub fn execute_selected_campaign_once_durable(
        &self,
        preregistration: &TwoChannelPreregistration,
        authority_document: &[u8],
        consumption_marker: &Path,
    ) -> Result<SyntheticHeldoutResult, SyntheticExecutionError> {
        let mut phases = ProductionMarkerPhases::open(consumption_marker)?;
        self.execute_once_directory_durable(
            preregistration,
            authority_document,
            &mut phases,
            |seed| {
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
            },
        )
    }

    pub(crate) fn execute_once_directory_durable<P, F>(
        &self,
        preregistration: &TwoChannelPreregistration,
        authority_document: &[u8],
        phases: &mut P,
        campaign: F,
    ) -> Result<SyntheticHeldoutResult, SyntheticExecutionError>
    where
        P: DurableMarkerPhases,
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
        persist_directory_durable_marker(phases, &marker_bytes)?;
        let measurements = campaign(&self.seed_secret)?;
        let interpretation = interpret(preregistration, digest, measurements.clone())?;
        Ok(SyntheticHeldoutResult {
            measurements,
            interpretation,
        })
    }
}

fn persist_directory_durable_marker(
    phases: &mut dyn DurableMarkerPhases,
    bytes: &[u8],
) -> Result<(), SyntheticExecutionError> {
    phases.create_new()?;
    phases.write(bytes)?;
    phases.file_sync()?;
    phases.directory_sync()?;
    Ok(())
}

struct ProductionMarkerPhases {
    directory: PublicationDirectory,
    name: std::ffi::OsString,
    file: Option<std::fs::File>,
}

impl ProductionMarkerPhases {
    fn open(consumption_marker: &Path) -> Result<Self, SyntheticExecutionError> {
        let parent = consumption_marker
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let parent = if parent.is_absolute() {
            parent
                .canonicalize()
                .map_err(|_| SyntheticExecutionError::AuthorityRefused)?
        } else {
            std::env::current_dir()
                .map_err(|_| SyntheticExecutionError::AuthorityRefused)?
                .join(parent)
                .canonicalize()
                .map_err(|_| SyntheticExecutionError::AuthorityRefused)?
        };
        let name = consumption_marker
            .file_name()
            .filter(|name| {
                let path = Path::new(name);
                matches!(path.components().next(), Some(Component::Normal(_)))
                    && path.components().nth(1).is_none()
                    && !name.is_empty()
            })
            .ok_or(SyntheticExecutionError::AuthorityRefused)?
            .to_os_string();
        let directory = PublicationDirectory::open_no_follow(&parent)
            .map_err(|_| SyntheticExecutionError::AuthorityRefused)?;
        Ok(Self {
            directory,
            name,
            file: None,
        })
    }
}

impl DurableMarkerPhases for ProductionMarkerPhases {
    fn create_new(&mut self) -> Result<(), SyntheticExecutionError> {
        match self.directory.create_exclusive_file(OsStr::new(&self.name)) {
            Ok(file) => {
                self.file = Some(file);
                Ok(())
            }
            Err(PublicationError::Io(error))
                if error.kind() == std::io::ErrorKind::AlreadyExists =>
            {
                Err(SyntheticExecutionError::AlreadyConsumed)
            }
            Err(_) => Err(SyntheticExecutionError::AuthorityRefused),
        }
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), SyntheticExecutionError> {
        self.file
            .as_mut()
            .ok_or(SyntheticExecutionError::AuthorityRefused)?
            .write_all(bytes)
            .map_err(|_| SyntheticExecutionError::AuthorityRefused)
    }

    fn file_sync(&mut self) -> Result<(), SyntheticExecutionError> {
        self.file
            .as_mut()
            .ok_or(SyntheticExecutionError::AuthorityRefused)?
            .sync_all()
            .map_err(|_| SyntheticExecutionError::AuthorityRefused)
    }

    fn directory_sync(&mut self) -> Result<(), SyntheticExecutionError> {
        self.directory
            .sync_directory()
            .map_err(|_| SyntheticExecutionError::AuthorityRefused)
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
    fn synthetic_callback_consumes_before_outcome_and_refuses_replay() {
        let p = prereg("concealed");
        let custody =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        let result = custody
            .execute_synthetic_once(&p, b"internal approval", |_| Ok(passing("2".repeat(64))))
            .unwrap();
        assert_eq!(result.disposition, "technical-advancement-package");
        assert_eq!(
            custody.execute_synthetic_once(&p, b"internal approval", |_| unreachable!()),
            Err(SyntheticExecutionError::AlreadyConsumed)
        );
        assert!(!result.production_authorized && !result.external_pilot_authorized);
    }

    #[test]
    fn synthetic_callback_failure_burns_and_tampering_does_not_consume() {
        let p = prereg("concealed");
        let custody =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        assert_eq!(
            custody.execute_synthetic_once(&p, b"tampered", |_| unreachable!()),
            Err(SyntheticExecutionError::AuthorityRefused)
        );
        assert_eq!(
            custody.execute_synthetic_once(&p, b"internal approval", |_| Err(
                SyntheticExecutionError::CampaignFailed("diagnostic failure".into())
            )),
            Err(SyntheticExecutionError::CampaignFailed(
                "diagnostic failure".into()
            ))
        );
        assert_eq!(
            custody.execute_synthetic_once(&p, b"internal approval", |_| unreachable!()),
            Err(SyntheticExecutionError::AlreadyConsumed)
        );
    }

    #[test]
    fn immutable_rules_fail_positive_credit_and_direct_preservation() {
        let p = prereg("concealed");
        let custody =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        let result = custody
            .execute_synthetic_once(&p, b"internal approval", |_| {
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
    fn selected_runner_completes_for_a_synthetic_non_evaluation_smoke_seed() {
        run_selected_synthetic_heldout("public-runner-smoke-seed-v1", &HeldoutRunCapability(()))
            .unwrap();
    }

    use std::{cell::RefCell, rc::Rc};

    struct MemoryMarker {
        created: bool,
        written: Option<Vec<u8>>,
        file_synced: bool,
        dir_synced: bool,
    }

    impl MemoryMarker {
        fn new() -> Self {
            Self {
                created: false,
                written: None,
                file_synced: false,
                dir_synced: false,
            }
        }

        fn existing() -> Self {
            Self {
                created: true,
                written: Some(b"retained".to_vec()),
                file_synced: true,
                dir_synced: true,
            }
        }
    }

    struct FaultingMarker {
        inner: MemoryMarker,
        fail_at: Option<DurableConsumptionPhase>,
        observed: Rc<RefCell<Vec<DurableConsumptionPhase>>>,
    }

    impl FaultingMarker {
        fn new(
            inner: MemoryMarker,
            fail_at: Option<DurableConsumptionPhase>,
            observed: Rc<RefCell<Vec<DurableConsumptionPhase>>>,
        ) -> Self {
            Self {
                inner,
                fail_at,
                observed,
            }
        }

        fn step(
            &mut self,
            phase: DurableConsumptionPhase,
            op: impl FnOnce(&mut MemoryMarker) -> Result<(), SyntheticExecutionError>,
        ) -> Result<(), SyntheticExecutionError> {
            self.observed.borrow_mut().push(phase);
            if self.fail_at == Some(phase) {
                return Err(SyntheticExecutionError::AuthorityRefused);
            }
            op(&mut self.inner)
        }
    }

    impl DurableMarkerPhases for FaultingMarker {
        fn create_new(&mut self) -> Result<(), SyntheticExecutionError> {
            self.step(DurableConsumptionPhase::CreateNew, |marker| {
                if marker.created {
                    return Err(SyntheticExecutionError::AlreadyConsumed);
                }
                marker.created = true;
                Ok(())
            })
        }

        fn write(&mut self, bytes: &[u8]) -> Result<(), SyntheticExecutionError> {
            self.step(DurableConsumptionPhase::Write, |marker| {
                marker.written = Some(bytes.to_vec());
                Ok(())
            })
        }

        fn file_sync(&mut self) -> Result<(), SyntheticExecutionError> {
            self.step(DurableConsumptionPhase::FileSync, |marker| {
                marker.file_synced = true;
                Ok(())
            })
        }

        fn directory_sync(&mut self) -> Result<(), SyntheticExecutionError> {
            self.step(DurableConsumptionPhase::DirectorySync, |marker| {
                marker.dir_synced = true;
                Ok(())
            })
        }
    }

    fn run_durable(
        fail_at: Option<DurableConsumptionPhase>,
        existing_marker: bool,
    ) -> (
        Result<SyntheticHeldoutResult, SyntheticExecutionError>,
        Vec<DurableConsumptionPhase>,
        u32,
        bool,
        bool,
    ) {
        let p = prereg("concealed");
        let custody =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        let observed = Rc::new(RefCell::new(Vec::new()));
        let campaigns = Rc::new(std::cell::Cell::new(0));
        let marker = if existing_marker {
            MemoryMarker::existing()
        } else {
            MemoryMarker::new()
        };
        let mut phases = FaultingMarker::new(marker, fail_at, observed.clone());
        let campaign_count = campaigns.clone();
        let observed_for_campaign = observed.clone();
        let result =
            custody.execute_once_directory_durable(&p, b"internal approval", &mut phases, |_| {
                observed_for_campaign
                    .borrow_mut()
                    .push(DurableConsumptionPhase::Campaign);
                campaign_count.set(campaign_count.get() + 1);
                Ok(passing("2".repeat(64)))
            });
        let retained = phases.inner.created;
        let dir_durable = phases.inner.created
            && phases.inner.written.is_some()
            && phases.inner.file_synced
            && phases.inner.dir_synced;
        (
            result,
            observed.borrow().clone(),
            campaigns.get(),
            retained,
            dir_durable,
        )
    }

    #[test]
    fn remediation_custody_01_durable_order_is_create_write_file_sync_directory_sync_campaign() {
        let (result, observed, campaigns, retained, dir_durable) = run_durable(None, false);
        assert!(result.is_ok());
        assert_eq!(
            observed,
            [
                DurableConsumptionPhase::CreateNew,
                DurableConsumptionPhase::Write,
                DurableConsumptionPhase::FileSync,
                DurableConsumptionPhase::DirectorySync,
                DurableConsumptionPhase::Campaign,
            ]
        );
        assert_eq!(campaigns, 1);
        assert!(retained && dir_durable);
    }

    #[test]
    fn remediation_custody_01_every_phase_fault_zero_campaigns_and_directory_sync_retains() {
        for phase in [
            DurableConsumptionPhase::CreateNew,
            DurableConsumptionPhase::Write,
            DurableConsumptionPhase::FileSync,
            DurableConsumptionPhase::DirectorySync,
        ] {
            let (result, observed, campaigns, retained, dir_durable) =
                run_durable(Some(phase), false);
            assert_eq!(result, Err(SyntheticExecutionError::AuthorityRefused));
            assert_eq!(*observed.last().unwrap(), phase);
            assert!(!observed.contains(&DurableConsumptionPhase::Campaign));
            assert_eq!(campaigns, 0);
            assert!(!dir_durable);
            if phase == DurableConsumptionPhase::CreateNew {
                assert!(!retained);
            } else {
                assert!(retained);
            }
        }
    }

    #[test]
    fn remediation_custody_01_campaign_failure_retains_directory_durable_consumption() {
        let p = prereg("concealed");
        let first =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        let observed = Rc::new(RefCell::new(Vec::new()));
        let mut phases = FaultingMarker::new(MemoryMarker::new(), None, observed.clone());
        let result =
            first.execute_once_directory_durable(&p, b"internal approval", &mut phases, |_| {
                Err(SyntheticExecutionError::CampaignFailed(
                    "synthetic fault".into(),
                ))
            });
        assert_eq!(
            result,
            Err(SyntheticExecutionError::CampaignFailed(
                "synthetic fault".into()
            ))
        );
        assert!(phases.inner.created);
        assert!(phases.inner.written.is_some());
        assert!(phases.inner.file_synced);
        assert!(phases.inner.dir_synced);

        let fresh =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        let retry =
            fresh.execute_once_directory_durable(&p, b"internal approval", &mut phases, |_| {
                panic!("a post-consumption campaign failure must not permit retry")
            });
        assert_eq!(retry, Err(SyntheticExecutionError::AlreadyConsumed));
    }

    #[test]
    fn remediation_custody_01_fresh_object_refuses_existing_durable_marker() {
        let (result, observed, campaigns, retained, _) = run_durable(None, true);
        assert_eq!(result, Err(SyntheticExecutionError::AlreadyConsumed));
        assert_eq!(observed, [DurableConsumptionPhase::CreateNew]);
        assert_eq!(campaigns, 0);
        assert!(retained);

        let p = prereg("concealed");
        let first =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        let temp = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "ratahq-custody-01-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&temp).unwrap();
        let marker = temp.join("consumed.json");
        first
            .execute_once_directory_durable(
                &p,
                b"internal approval",
                &mut ProductionMarkerPhases::open(&marker).unwrap(),
                |_| Ok(passing("2".repeat(64))),
            )
            .unwrap();
        assert!(marker.is_file());
        let fresh =
            SyntheticHeldoutCustody::seal(&p, b"internal approval", "concealed".into()).unwrap();
        let refused = fresh.execute_once_directory_durable(
            &p,
            b"internal approval",
            &mut ProductionMarkerPhases::open(&marker).unwrap(),
            |_| panic!("existing durable marker must not invoke a campaign"),
        );
        assert_eq!(refused, Err(SyntheticExecutionError::AlreadyConsumed));
        let _ = std::fs::remove_dir_all(&temp);
    }
}
