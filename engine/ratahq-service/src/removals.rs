//! The removals list: a file, kept apart from the database backups, with every departure, every
//! erasure, everybody whose access was closed, every account return that is over, every account a
//! person linked or unlinked and every sign-in a person removed. After a restore from an older backup it is applied again before the
//! service opens, so a person who left stays gone, an erased record stays erased, a closed sign-in
//! stays closed, the application's own sign-in to a linked account stays ended, an account that
//! was unlinked stays unlinked, and a sign-in that its person removed opens nothing while they have
//! another one.
//!
//! The database stays the source. The file is a copy of what it holds: each removal is appended
//! right after its commit, and [`crate::persistence::PersistedService::settle_removals`] brings
//! both sides together at every start, in this order: what the file has and the database lacks is
//! applied to the database; then what the database has and the file lacks is appended.
//!
//! # Format
//!
//! One JSON object per line. The first line names the schema and the operator. Every line carries
//! a MAC over its content and the MAC of the line before it, under a key derived from the
//! `authority_integrity` custody secret, so a changed, removed, reordered or foreign line refuses
//! the whole file. Lines missing at the end cannot be told from a list that never had them;
//! that is why the newest copy must be used.
//!
//! The file holds no names and no account references. A departure is the ids of the memberships
//! that were one person's relation to one application, each with keyed checks over the subjects it
//! had. A claim changes the subject of a membership and a merge gives it a successor with another
//! id, so an older database can hold the relation under any of them. A link names its membership
//! in the same way. Only the end of the application's sign-in is applied again; the person links
//! the account anew, and nobody else can: the entry has keyed checks of who linked it. An unlink
//! names its membership in the same way and is applied again whole, with a keyed check of every
//! sign-in that a return had closed meanwhile and that stays closed. Links and unlinks of one
//! membership are numbered, and the last one in the list decides. A removed sign-in has the random
//! id of its removal, names its membership in the same way and has a keyed check of the sign-in.
//! Once that sign-in comes to the account again, a second entry with the id ends the first. An
//! erasure is the signed
//! transition itself, which can carry the justification its author wrote; a record never changes
//! its id or content, so that names it in any older database. A person whose access was closed is
//! a keyed check over their id with the random id of that closure, and whoever recorded a
//! compromise is a keyed check too.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use ratahq_canonical::{encode_hex, signing_message};
use ratahq_engine::{OperatorPrincipal, SubjectId};
use ratahq_identity::domain::ResolutionCaseId;
use ratahq_identity::{
    DepartureStage, IdentityRegister, Linker, MembershipRecord, MergeMembershipOutcome,
    MergeRecord, MergedMembership, RemovedSignInState, SignInChecks, SplitDepartureEvidence,
};
use ratahq_tenancy::domain::TenantId;
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use thiserror::Error;

use crate::{
    authority_integrity::RemovalsKey, error::ServiceError, evidence_persistence::StoredErasure,
};

pub const REMOVALS_LIST_SCHEMA: &str = "ratahq-removals-list/9";
const HEADER_DOMAIN: &str = "ratahq:removals-list:header:v1";
const LINE_DOMAIN: &str = "ratahq:removals-list:line:v1";
const PERSON_DOMAIN: &str = "ratahq:removals-list:person:v1";
const CLOSED_PERSON_DOMAIN: &str = "ratahq:removals-list:closed-person:v1";

#[derive(Debug, Error)]
pub enum RemovalsError {
    #[error("the removals list does not exist")]
    Missing,
    #[error("a removals list already exists at this path")]
    AlreadyExists,
    #[error("the removals list belongs to another operator")]
    OtherOperator,
    #[error("the removals list uses {found}, but this release requires {REMOVALS_LIST_SCHEMA}")]
    OlderVersion { found: String },
    #[error("the removals list is not valid at line {line}")]
    Invalid { line: u64 },
    #[error("the removals list cannot be read or written: {0}")]
    Io(#[from] io::Error),
    #[error("no authority_integrity custody secret is configured")]
    KeyAbsent,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Header {
    schema: String,
    operator: String,
    mac: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Line {
    sequence: u64,
    removal: Removal,
    mac: String,
}

/// One removal. The set is closed: a list with another kind is refused.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Removal {
    Departure {
        leave: String,
        starter: Option<ratahq_identity::domain::BindingId>,
        notified: bool,
        /// The membership that was left.
        membership: ListedMembership,
        /// The memberships that were the same relation before it.
        earlier: Vec<EarlierMembership>,
        stage: DepartureStage,
        /// True only when this closure completed a leave replayed from the list.
        /// The earlier entries supply all evidence of who left.
        replayed_close: bool,
        /// The splits decided, or listed and still to be repeated, when this open leave was
        /// listed. None of them ends the sign-in it was begun with, so no repetition of them
        /// may cancel it. Empty for a closure, which nothing cancels, and where that sign-in
        /// is not known.
        after_splits: BTreeSet<String>,
    },
    Split {
        merge: String,
        cancelled: BTreeSet<String>,
        /// The open leaves this split found and let stand.
        kept: BTreeSet<String>,
    },
    Erasure {
        tenant_id: TenantId,
        transition: Box<StoredErasure>,
    },
    /// An account return that is over: stopped, ended by a compromise, or completed. An older
    /// copy stops it where it is open and never approves it again.
    ReturnOver {
        return_id: ratahq_identity::domain::ReturnId,
    },
    /// One person's access was closed. An older copy, of this line of the database or of one
    /// given up, does not have the `closure` and applies it.
    AccessClosed {
        person_check: String,
        closure: String,
        /// By a completed return, which ends every earlier sign-in, code and passkey. A
        /// compromise only holds them.
        for_good: bool,
        /// Everybody who recorded a compromise since control was last current. None of them
        /// approves the return that answers it, in no copy.
        recorders: BTreeSet<ratahq_identity::RecorderCheck>,
    },
    /// A leave that a return, or the returned person, cancelled.
    LeaveCancelled { leave: String },
    /// A person linked this membership, which ended the application's own sign-in to it.
    Link {
        membership: ListedMembership,
        /// The memberships that were the same relation before it.
        earlier: Vec<EarlierMembership>,
        /// Which one of the links and unlinks of this membership it is.
        turn: u64,
        linked_by: Linker,
    },
    /// A person unlinked this membership again. An older copy must not hold on to the link.
    Unlink {
        membership: ListedMembership,
        /// The memberships that were the same relation before it.
        earlier: Vec<EarlierMembership>,
        turn: u64,
        /// The application's sign-ins that opened the account before and that the unlink left
        /// closed. No older copy keeps them open.
        kept_closed: SignInChecks,
    },
    /// A person removed one sign-in from this membership.
    SignInRemoved {
        /// A random id. A copy keeps those it was told of.
        removal: String,
        membership: ListedMembership,
        /// The memberships that were the same relation before it.
        earlier: Vec<EarlierMembership>,
        /// A keyed check of the sign-in, which covers the id of the membership.
        sign_in: String,
        /// Whether no other one worked then: the person knowingly left none.
        last: bool,
    },
    /// That sign-in came to the membership again, so no older copy closes it for that removal.
    SignInBack { removal: String },
}

/// Every merge on this path must still stand for the entry to apply.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EarlierMembership {
    pub(crate) membership: ListedMembership,
    pub(crate) through: Vec<String>,
}

/// One membership of a departure, a link, an unlink or a removed sign-in.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ListedMembership {
    pub(crate) membership_id: String,
    /// One keyed value for each subject the membership had. Ids are numbered, so a database that
    /// went on without this list can have given the id to another person; this tells them apart
    /// without revealing who it is.
    person_checks: Vec<String>,
}

/// What makes two entries the same removal.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum RemovalId {
    Departure(String, String, DepartureStage),
    Split(String, BTreeSet<String>, BTreeSet<String>),
    Erasure(TenantId, String),
    ReturnOver(ratahq_identity::domain::ReturnId),
    AccessClosed(String, String),
    LeaveCancelled(String),
    Link(String, u64),
    Unlink(String, u64),
    SignInRemoved(String),
    SignInBack(String),
}

impl Removal {
    fn id(&self) -> RemovalId {
        match self {
            Self::Departure {
                leave,
                membership,
                stage,
                ..
            } => RemovalId::Departure(leave.clone(), membership.membership_id.clone(), *stage),
            Self::Split {
                merge,
                cancelled,
                kept,
            } => RemovalId::Split(merge.clone(), cancelled.clone(), kept.clone()),
            Self::Erasure {
                tenant_id,
                transition,
            } => RemovalId::Erasure(tenant_id.clone(), transition.transition_id().to_owned()),
            Self::ReturnOver { return_id } => RemovalId::ReturnOver(return_id.clone()),
            Self::AccessClosed {
                person_check,
                closure,
                ..
            } => RemovalId::AccessClosed(person_check.clone(), closure.clone()),
            Self::LeaveCancelled { leave } => RemovalId::LeaveCancelled(leave.clone()),
            Self::Link {
                membership, turn, ..
            } => RemovalId::Link(membership.membership_id.clone(), *turn),
            Self::Unlink {
                membership, turn, ..
            } => RemovalId::Unlink(membership.membership_id.clone(), *turn),
            Self::SignInRemoved { removal, .. } => RemovalId::SignInRemoved(removal.clone()),
            Self::SignInBack { removal } => RemovalId::SignInBack(removal.clone()),
        }
    }
}

/// Rebuilt at settlement from authenticated entries for outstanding repairs.
/// Keyed by merge id.
pub(crate) type SplitDepartures = BTreeMap<String, SplitDepartureEvidence>;

/// The open list. Appends are serialized here and, between processes, by a lock on the file.
#[derive(Debug)]
pub struct RemovalsList {
    pub(crate) split_departures: SplitDepartures,
    key: RemovalsKey,
    state: Mutex<State>,
    failed: AtomicBool,
}

#[derive(Debug)]
struct State {
    file: File,
    /// Everything before this offset is read and verified.
    offset: u64,
    next_sequence: u64,
    last_mac: [u8; 32],
    known: BTreeSet<RemovalId>,
}

impl RemovalsList {
    /// Create an empty list. The file appears complete or not at all, and never replaces another.
    pub fn create(
        path: &Path,
        operator: &OperatorPrincipal,
        custody: &crate::custody::ServiceCustody,
    ) -> Result<(), RemovalsError> {
        let key = removals_key(custody)?;
        let header = Header {
            schema: REMOVALS_LIST_SCHEMA.to_owned(),
            operator: operator.as_str().to_owned(),
            mac: encode_hex(&header_mac(&key, REMOVALS_LIST_SCHEMA, operator.as_str())),
        };
        let mut name = path.as_os_str().to_owned();
        name.push(".new");
        let draft = std::path::PathBuf::from(name);
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&draft)?;
        file.write_all(&encode_line(&header)?)?;
        file.sync_all()?;
        let linked = std::fs::hard_link(&draft, path);
        std::fs::remove_file(&draft)?;
        match linked {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Err(RemovalsError::AlreadyExists);
            }
            linked => linked?,
        }
        if let Some(directory) = path.parent().filter(|path| !path.as_os_str().is_empty()) {
            File::open(directory)?.sync_all()?;
        }
        Ok(())
    }

    /// Open and verify the whole list. An unfinished last line is what a crash during an append
    /// leaves: that removal was never confirmed here, and the database still has it, so the line
    /// is cut off.
    pub(crate) fn open(
        path: &Path,
        operator: &OperatorPrincipal,
        custody: &crate::custody::ServiceCustody,
    ) -> Result<(Self, Vec<Removal>), RemovalsError> {
        let key = removals_key(custody)?;
        let file = OpenOptions::new()
            .read(true)
            .append(true)
            .open(path)
            .map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => RemovalsError::Missing,
                _ => RemovalsError::Io(error),
            })?;
        let mut state = State {
            file,
            offset: 0,
            next_sequence: 1,
            last_mac: header_mac(&key, REMOVALS_LIST_SCHEMA, operator.as_str()),
            known: BTreeSet::new(),
        };
        state.file.lock()?;
        let read = state.read_new_lines(&key, operator.as_str());
        state.file.unlock()?;
        let removals = read?;
        Ok((
            Self {
                key,
                split_departures: BTreeMap::new(),
                state: Mutex::new(state),
                failed: AtomicBool::new(false),
            },
            removals,
        ))
    }

    /// Append one removal and wait until it is on disk. One that is already listed is left alone.
    pub(crate) async fn append(self: &Arc<Self>, removal: Removal) -> Result<(), RemovalsError> {
        let list = Arc::clone(self);
        // A blocking task runs to its end even if the caller stops waiting.
        let appended = tokio::task::spawn_blocking(move || {
            let result = list.append_blocking(&removal);
            if result.is_err() {
                list.failed.store(true, Ordering::SeqCst);
            }
            result
        })
        .await;
        appended.unwrap_or_else(|error| {
            self.failed.store(true, Ordering::SeqCst);
            Err(RemovalsError::Io(io::Error::other(error)))
        })
    }

    /// The database holds, or may hold, a removal that was not appended.
    pub(crate) fn mark_failed(&self) {
        self.failed.store(true, Ordering::SeqCst);
    }

    /// Whether a removal could not be listed. The database then holds a removal this list lacks,
    /// so the process must stop; its next start appends it or refuses to open.
    pub(crate) fn failed(&self) -> bool {
        self.failed.load(Ordering::SeqCst)
    }

    pub(crate) fn len(&self) -> u64 {
        self.state().next_sequence - 1
    }

    pub(crate) fn lists_erasure(&self, tenant: &TenantId, transition_id: &str) -> bool {
        self.state().known.contains(&RemovalId::Erasure(
            tenant.clone(),
            transition_id.to_owned(),
        ))
    }

    /// The entry of one departure.
    pub(crate) fn departure(
        &self,
        register: &IdentityRegister,
        membership: &MembershipRecord,
        stage: DepartureStage,
        listed_leave: bool,
        merged_at: &BTreeMap<ResolutionCaseId, u64>,
    ) -> Result<Removal, ServiceError> {
        let id = membership
            .departure_id()
            .ok_or_else(|| ServiceError::RemovalsRefused {
                detail: "missing departure identity".to_owned(),
            })?;
        Ok(Removal::Departure {
            leave: id.to_owned(),
            starter: membership.departure_starter().cloned(),
            notified: membership.departure_notified(),
            membership: self.listed(membership),
            earlier: self.earlier(register, membership),
            stage,
            replayed_close: stage == DepartureStage::Closed
                && listed_leave
                && membership.departure_was_replayed(),
            after_splits: register
                .splits_clear_of(membership, merged_at)
                .into_iter()
                .map(|merge| self.merge_tag(merge))
                .collect(),
        })
    }

    /// The entry of the last link or unlink of `membership`.
    pub(crate) fn link(
        &self,
        register: &IdentityRegister,
        membership: &MembershipRecord,
    ) -> Removal {
        let turn = membership.link_turn();
        let listed = self.listed(membership);
        let earlier = self.earlier(register, membership);
        if membership.unlinked_by_person() {
            Removal::Unlink {
                membership: listed,
                earlier,
                turn,
                kept_closed: membership.kept_closed().clone(),
            }
        } else {
            Removal::Link {
                membership: listed,
                earlier,
                turn,
                linked_by: register.linker_of(membership),
            }
        }
    }

    /// What the list lacks about the sign-ins that were removed from `memberships`, in the order
    /// in which that happened.
    pub(crate) fn removed_sign_ins<'a>(
        &self,
        register: &IdentityRegister,
        memberships: impl IntoIterator<Item = &'a MembershipRecord>,
    ) -> Vec<Removal> {
        let mut removed = Vec::new();
        let mut back = Vec::new();
        for membership in memberships {
            for (removal, sign_in) in membership.removed_sign_ins() {
                let lacks = |id| !self.state().known.contains(&id);
                // A row under another number has it from this list.
                if sign_in.account == membership.membership_id
                    && lacks(RemovalId::SignInRemoved(removal.clone()))
                {
                    let entry = Removal::SignInRemoved {
                        removal: removal.clone(),
                        membership: self.listed(membership),
                        earlier: self.earlier(register, membership),
                        sign_in: sign_in.check.clone(),
                        last: sign_in.last,
                    };
                    removed.push((sign_in.order, entry));
                }
                if sign_in.state == RemovedSignInState::Back
                    && lacks(RemovalId::SignInBack(removal.clone()))
                {
                    back.push(Removal::SignInBack {
                        removal: removal.clone(),
                    });
                }
            }
        }
        removed.sort_by_key(|(order, _)| *order);
        let removed = removed.into_iter().map(|(_, entry)| entry);
        removed.chain(back).collect()
    }

    /// The memberships that were the relation of `membership` before it.
    fn earlier(
        &self,
        register: &IdentityRegister,
        membership: &MembershipRecord,
    ) -> Vec<EarlierMembership> {
        register
            .departure_origins(&membership.membership_id)
            .into_iter()
            .map(|(earlier, through)| EarlierMembership {
                membership: self.listed(earlier),
                through: through
                    .into_iter()
                    .map(|merge| self.merge_tag(merge))
                    .collect(),
            })
            .collect()
    }

    /// The entry of the split of `merge`.
    pub(crate) fn split(&self, merge: &MergeRecord) -> Removal {
        Removal::Split {
            merge: self.merge_tag(merge),
            cancelled: merge.cancelled_leaves.keys().cloned().collect(),
            kept: merge.kept_leaves.clone(),
        }
    }

    /// Everything the register says about this person's closed access: the returns that are over,
    /// the leaves they cancelled, and every closing of access.
    pub(crate) fn closed_access(
        &self,
        register: &IdentityRegister,
        subject: &SubjectId,
    ) -> Vec<Removal> {
        let over = register
            .returns_over(subject)
            .into_iter()
            .map(|return_id| Removal::ReturnOver { return_id });
        let leaves = register
            .person(subject)
            .and_then(|person| person.closed_access())
            .into_iter()
            .flat_map(|closed| closed.cancelled_leaves().keys())
            .map(|leave| Removal::LeaveCancelled {
                leave: leave.clone(),
            });
        let closed = register
            .closed_with(subject)
            .into_iter()
            .flat_map(|closed| {
                let person_check = self.closed_person_check(&closed.subject);
                closed
                    .closures
                    .into_iter()
                    .map(move |(closure, access)| Removal::AccessClosed {
                        person_check: person_check.clone(),
                        closure,
                        for_good: access.for_good,
                        recorders: access.recorders,
                    })
            });
        over.chain(leaves).chain(closed).collect()
    }

    /// The keyed value that names a person whose access was closed, in any older copy.
    pub(crate) fn closed_person_check(&self, subject: &SubjectId) -> String {
        encode_hex(&self.key.tag(&signing_message(
            CLOSED_PERSON_DOMAIN,
            [subject.as_str().as_bytes()],
        )))
    }

    pub(crate) fn merge_tag(&self, merge: &ratahq_identity::MergeRecord) -> String {
        encode_hex(&self.key.tag(&signing_message(
            "ratahq:removals-list:merge:v2",
            [merge.merge_id.as_bytes()],
        )))
    }

    fn listed(&self, membership: &MembershipRecord) -> ListedMembership {
        ListedMembership {
            membership_id: membership.membership_id.as_str().to_owned(),
            person_checks: self.person_checks(membership).collect(),
        }
    }

    /// Whether `membership`, which has the id of `listed`, is that membership: they have a
    /// subject in common.
    pub(crate) fn is_listed(
        &self,
        listed: &ListedMembership,
        membership: &MembershipRecord,
    ) -> bool {
        self.person_checks(membership)
            .any(|check| listed.person_checks.contains(&check))
    }

    /// The keyed values that tie a membership id to each subject it had.
    fn person_checks(&self, membership: &MembershipRecord) -> impl Iterator<Item = String> {
        membership.subjects().map(|subject| {
            self.person_check(
                membership.membership_id.as_str(),
                membership.application.as_str(),
                subject,
            )
        })
    }

    fn person_check(&self, id: &str, application: &str, subject: &SubjectId) -> String {
        encode_hex(&self.key.tag(&signing_message(
            PERSON_DOMAIN,
            [
                id.as_bytes(),
                application.as_bytes(),
                subject.as_str().as_bytes(),
            ],
        )))
    }

    /// Record what one listed leave says about the relation of `entry`: whom it names, or that
    /// it names nobody.
    pub(crate) fn record_split_departure(
        &mut self,
        merge: &MergeRecord,
        entry: &MergedMembership,
        leave: &str,
        earlier: &[EarlierMembership],
        applicable: &[&ListedMembership],
    ) {
        // While the merge stood, both people used the same memberships.
        let tag = self.merge_tag(merge);
        let stood = earlier.iter().any(|origin| origin.through.contains(&tag));
        let own = self
            .split_departures
            .get(&merge.merge_id)
            .is_some_and(|evidence| evidence.own.contains(leave));
        // The disputed rows identify the relation, never who
        // left after the repair. Look for independent evidence
        // anywhere along the applicable chain, including rows
        // newer than the backup.
        let witnesses = applicable.iter().copied().filter(|candidate| {
            let id = candidate.membership_id.as_str();
            id != entry.origin_membership.as_str()
                && match &entry.outcome {
                    MergeMembershipOutcome::SupersededWithSuccessor {
                        successor_membership,
                    } => id != successor_membership.as_str(),
                    MergeMembershipOutcome::SupersededIntoExisting {
                        continuing_membership,
                    } => id != continuing_membership.as_str(),
                    MergeMembershipOutcome::RemainedCurrent => false,
                }
        });
        let mut owners = if stood && !own {
            BTreeSet::new()
        } else {
            self.split_departure_owners(
                witnesses,
                entry.application.as_str(),
                &merge.continuing,
                &entry.origin_subject,
            )
        };
        if owners.is_empty() && own {
            // The separated person's own leaves always name them.
            owners.insert(merge.continuing.clone());
        }
        let evidence = self
            .split_departures
            .entry(merge.merge_id.clone())
            .or_default();
        if !owners.is_empty() {
            evidence.own.insert(leave.to_owned());
        }
        evidence
            .relations
            .entry(entry.origin_membership.clone())
            .or_default()
            .entry(leave.to_owned())
            .or_default()
            .extend(owners);
    }

    /// Claims retain the declaring subject alongside the claimant. A later
    /// merge can likewise leave evidence of both people in one departure.
    fn split_departure_owners<'a>(
        &self,
        witnesses: impl Iterator<Item = &'a ListedMembership>,
        application: &str,
        continuing: &SubjectId,
        original: &SubjectId,
    ) -> BTreeSet<SubjectId> {
        let mut owners = BTreeSet::new();
        for membership in witnesses {
            for subject in [continuing, original] {
                if membership.person_checks.contains(&self.person_check(
                    &membership.membership_id,
                    application,
                    subject,
                )) {
                    owners.insert(subject.clone());
                }
            }
        }
        owners
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn append_blocking(&self, removal: &Removal) -> Result<(), RemovalsError> {
        let mut state = self.state();
        if state.known.contains(&removal.id()) {
            return Ok(());
        }
        state.file.lock()?;
        let result = state.append_locked(&self.key, removal);
        state.file.unlock()?;
        result
    }
}

impl State {
    fn append_locked(&mut self, key: &RemovalsKey, removal: &Removal) -> Result<(), RemovalsError> {
        // An operator command may have appended since; its lines come first in the chain.
        self.read_new_lines(key, "")?;
        let id = removal.id();
        if self.known.contains(&id) {
            return Ok(());
        }
        let mac = line_mac(key, &self.last_mac, self.next_sequence, removal)?;
        let bytes = encode_line(&Line {
            sequence: self.next_sequence,
            removal: removal.clone(),
            mac: encode_hex(&mac),
        })?;
        self.file.write_all(&bytes)?;
        self.file.sync_data()?;
        self.advance(bytes.len() as u64, mac, id);
        Ok(())
    }

    fn advance(&mut self, bytes: u64, mac: [u8; 32], id: RemovalId) {
        self.offset += bytes;
        self.last_mac = mac;
        self.next_sequence += 1;
        self.known.insert(id);
    }

    /// Verify and take in every line after `offset`, the header first. The file must be locked.
    fn read_new_lines(
        &mut self,
        key: &RemovalsKey,
        operator: &str,
    ) -> Result<Vec<Removal>, RemovalsError> {
        if self.file.metadata()?.len() < self.offset {
            return Err(RemovalsError::Invalid {
                line: self.next_sequence,
            });
        }
        self.file.seek(SeekFrom::Start(self.offset))?;
        let mut bytes = Vec::new();
        self.file.read_to_end(&mut bytes)?;
        let complete = bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |end| end + 1);
        let mut lines = bytes[..complete].split_inclusive(|byte| *byte == b'\n');
        if self.offset == 0 {
            let line = lines.next().ok_or(RemovalsError::Invalid { line: 1 })?;
            let header: Header = decode_line(line, 1)?;
            if header.schema != REMOVALS_LIST_SCHEMA {
                if matches!(
                    header.schema.as_str(),
                    "ratahq-removals-list/1"
                        | "ratahq-removals-list/2"
                        | "ratahq-removals-list/3"
                        | "ratahq-removals-list/4"
                        | "ratahq-removals-list/5"
                        | "ratahq-removals-list/6"
                        | "ratahq-removals-list/7"
                        | "ratahq-removals-list/8"
                ) && header.operator == operator
                    && mac_matches(&header_mac(key, &header.schema, operator), &header.mac)
                {
                    return Err(RemovalsError::OlderVersion {
                        found: header.schema,
                    });
                }
                return Err(RemovalsError::Invalid { line: 1 });
            }
            if header.operator != operator {
                return Err(RemovalsError::OtherOperator);
            }
            if !mac_matches(&self.last_mac, &header.mac) {
                return Err(RemovalsError::Invalid { line: 1 });
            }
            self.offset = line.len() as u64;
        }
        let mut removals = Vec::new();
        for line in lines {
            let number = self.next_sequence + 1;
            let entry: Line = decode_line(line, number)?;
            let valid_id =
                |id: &String| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit());
            match &entry.removal {
                Removal::Departure {
                    leave,
                    after_splits,
                    ..
                } if !valid_id(leave) || !after_splits.iter().all(valid_id) => {
                    return Err(RemovalsError::Invalid { line: number });
                }
                Removal::Split {
                    cancelled, kept, ..
                } if !cancelled.iter().chain(kept).all(valid_id) => {
                    return Err(RemovalsError::Invalid { line: number });
                }
                Removal::Unlink { kept_closed, .. }
                    if !kept_closed.values().flatten().all(valid_id) =>
                {
                    return Err(RemovalsError::Invalid { line: number });
                }
                Removal::SignInRemoved {
                    removal, sign_in, ..
                } if ![removal, sign_in].into_iter().all(valid_id) => {
                    return Err(RemovalsError::Invalid { line: number });
                }
                Removal::LeaveCancelled { leave: id } | Removal::SignInBack { removal: id }
                    if !valid_id(id) =>
                {
                    return Err(RemovalsError::Invalid { line: number });
                }
                Removal::AccessClosed {
                    person_check,
                    closure,
                    recorders,
                    ..
                } if ![person_check, closure].into_iter().all(valid_id)
                    || !recorders
                        .iter()
                        .all(ratahq_identity::RecorderCheck::is_sound) =>
                {
                    return Err(RemovalsError::Invalid { line: number });
                }
                _ => {}
            }
            if matches!(
                entry.removal,
                Removal::Departure {
                    stage: DepartureStage::Left,
                    replayed_close: true,
                    ..
                }
            ) {
                return Err(RemovalsError::Invalid { line: number });
            }
            let mac = line_mac(key, &self.last_mac, self.next_sequence, &entry.removal)?;
            if entry.sequence != self.next_sequence || !mac_matches(&mac, &entry.mac) {
                return Err(RemovalsError::Invalid { line: number });
            }
            self.advance(line.len() as u64, mac, entry.removal.id());
            removals.push(entry.removal);
        }
        if complete < bytes.len() {
            self.file.set_len(self.offset)?;
            self.file.sync_data()?;
        }
        Ok(removals)
    }
}

fn removals_key(custody: &crate::custody::ServiceCustody) -> Result<RemovalsKey, RemovalsError> {
    custody
        .authority_integrity()
        .map(crate::authority_integrity::AuthorityIntegrityKeys::removals_key)
        .ok_or(RemovalsError::KeyAbsent)
}

fn header_mac(key: &RemovalsKey, schema: &str, operator: &str) -> [u8; 32] {
    key.tag(&signing_message(
        HEADER_DOMAIN,
        [schema.as_bytes(), operator.as_bytes()],
    ))
}

fn line_mac(
    key: &RemovalsKey,
    previous: &[u8; 32],
    sequence: u64,
    removal: &Removal,
) -> Result<[u8; 32], RemovalsError> {
    let removal = serde_json::to_vec(removal).map_err(io::Error::from)?;
    Ok(key.tag(&signing_message(
        LINE_DOMAIN,
        [
            previous.as_slice(),
            &sequence.to_be_bytes(),
            removal.as_slice(),
        ],
    )))
}

fn mac_matches(expected: &[u8; 32], presented: &str) -> bool {
    encode_hex(expected)
        .as_bytes()
        .ct_eq(presented.as_bytes())
        .into()
}

fn encode_line<T: Serialize>(value: &T) -> Result<Vec<u8>, RemovalsError> {
    let mut bytes = serde_json::to_vec(value).map_err(io::Error::from)?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Decode one line, accepting only the exact bytes this release writes for it.
fn decode_line<T: Serialize + for<'de> Deserialize<'de>>(
    bytes: &[u8],
    line: u64,
) -> Result<T, RemovalsError> {
    serde_json::from_slice::<T>(bytes)
        .ok()
        .filter(|value| encode_line(value).is_ok_and(|encoded| encoded == bytes))
        .ok_or(RemovalsError::Invalid { line })
}

/// What one start did with the list.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RemovalsSettled {
    /// Every removal in the list now.
    pub listed: u64,
    /// Departures and erasures the database lacked and now has.
    pub departures_applied: u64,
    /// Links whose end of the application's own sign-in the database lacked and now has.
    pub links_applied: u64,
    /// Unlinks the database lacked and now has.
    pub unlinks_applied: u64,
    /// Accounts whose listed unlink cannot be done yet. Nobody uses them until then.
    pub unlinks_waiting: u64,
    /// Sign-ins that their person had removed and that this start closed.
    pub sign_ins_closed: u64,
    /// Sign-ins that their person had removed and that still open an account, because nothing
    /// else does on this database.
    pub sign_ins_left_open: u64,
    /// Splits the adjudicators still need to repeat after restore.
    pub splits_pending: u64,
    pub erasures_applied: u64,
    /// People whose access was closed again.
    pub access_closed: u64,
    /// Open returns that were stopped because they are over.
    pub returns_stopped: u64,
    /// Removals of a membership, person or record this database does not hold.
    pub not_present: u64,
    /// Erasures of a record whose id this database holds with other content. That is another
    /// record: platforms choose record ids, and the erased content is not here.
    pub other_content: u64,
    /// Removals the database had and the list lacked.
    pub appended: u64,
}

impl From<RemovalsError> for ServiceError {
    fn from(error: RemovalsError) -> Self {
        Self::RemovalsRefused {
            detail: error.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::{custody::ServiceCustody, test_fixtures::config};

    /// A directory of one test, removed when the test ends.
    struct Directory(std::path::PathBuf);

    impl Directory {
        fn new() -> Self {
            let mut random = [0_u8; 8];
            getrandom::fill(&mut random).unwrap();
            let path =
                std::env::temp_dir().join(format!("ratahq-removals-{}", encode_hex(&random)));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn list(&self) -> std::path::PathBuf {
            self.0.join("removals.jsonl")
        }
    }

    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn custody() -> ServiceCustody {
        ServiceCustody::establish(config().custody).unwrap()
    }

    fn operator() -> OperatorPrincipal {
        config().operator
    }

    fn departure(number: u32) -> Removal {
        Removal::Departure {
            leave: format!("{number:064x}"),
            starter: None,
            notified: false,
            membership: ListedMembership {
                membership_id: format!("mem-{number:012}"),
                person_checks: vec!["00".repeat(32)],
            },
            earlier: Vec::new(),
            stage: DepartureStage::Left,
            replayed_close: false,
            after_splits: BTreeSet::new(),
        }
    }

    fn open(path: &Path) -> Result<(Arc<RemovalsList>, usize), RemovalsError> {
        RemovalsList::open(path, &operator(), &custody())
            .map(|(list, removals)| (Arc::new(list), removals.len()))
    }

    #[test]
    fn only_a_verified_older_header_reports_the_required_version() {
        let directory = Directory::new();
        let path = directory.list();
        let key = removals_key(&custody()).unwrap();
        let operator = operator().as_str().to_owned();
        for version in [1, 2, 3, 4, 5, 6, 7, 8, 10] {
            let schema = format!("ratahq-removals-list/{version}");
            let header = Header {
                mac: encode_hex(&key.tag(&signing_message(
                    HEADER_DOMAIN,
                    [schema.as_bytes(), operator.as_bytes()],
                ))),
                schema: schema.clone(),
                operator: operator.clone(),
            };
            std::fs::write(&path, encode_line(&header).unwrap()).unwrap();
            let error = open(&path).unwrap_err();
            if version == 10 {
                assert!(matches!(error, RemovalsError::Invalid { line: 1 }));
            } else {
                let detail = error.to_string();
                assert!(detail.contains(&schema), "{detail}");
                assert!(detail.contains(REMOVALS_LIST_SCHEMA), "{detail}");
            }
        }
    }

    #[tokio::test]
    async fn an_open_leave_cannot_be_a_replayed_closure() {
        let directory = Directory::new();
        let path = directory.list();
        RemovalsList::create(&path, &operator(), &custody()).unwrap();
        let (list, _) = open(&path).unwrap();
        let mut leave = departure(1);
        let Removal::Departure { replayed_close, .. } = &mut leave else {
            unreachable!()
        };
        *replayed_close = true;
        // Sign the inconsistent entry so only its meaning can cause refusal.
        list.append(leave).await.unwrap();
        assert!(matches!(
            open(&path),
            Err(RemovalsError::Invalid { line: 2 })
        ));
    }

    #[tokio::test]
    async fn a_closed_departure_requires_an_authenticated_replay_flag() {
        let directory = Directory::new();
        let path = directory.list();
        RemovalsList::create(&path, &operator(), &custody()).unwrap();
        let (list, _) = open(&path).unwrap();
        let mut closed = departure(1);
        let Removal::Departure {
            stage,
            replayed_close,
            ..
        } = &mut closed
        else {
            unreachable!()
        };
        *stage = DepartureStage::Closed;
        *replayed_close = true;
        list.append(closed).await.unwrap();
        assert_eq!(open(&path).unwrap().1, 1);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("ratahq-removals-list/9"));
        let flag = r#","replayed_close":true"#;
        assert!(text.contains(flag));
        for (invalid, line) in [
            (
                text.replace("ratahq-removals-list/9", "ratahq-removals-list/4"),
                1,
            ),
            (text.replace(flag, ""), 2),
            (text.replace(flag, r#","replayed_close":false"#), 2),
        ] {
            std::fs::write(&path, invalid).unwrap();
            assert!(
                matches!(open(&path), Err(RemovalsError::Invalid { line: actual }) if actual == line)
            );
        }
    }

    #[test]
    fn split_departure_collects_every_matching_person() {
        let directory = Directory::new();
        RemovalsList::create(&directory.list(), &operator(), &custody()).unwrap();
        let (list, _) = open(&directory.list()).unwrap();
        let first = SubjectId::new("first").unwrap();
        let second = SubjectId::new("second").unwrap();
        let mut direct = ListedMembership {
            membership_id: "mem-000000000001".to_owned(),
            person_checks: vec![list.person_check("mem-000000000001", "other", &first)],
        };
        let owner = |entry: &ListedMembership| {
            list.split_departure_owners(std::iter::once(entry), "app", &first, &second)
        };
        assert!(owner(&direct).is_empty());
        direct
            .person_checks
            .push(list.person_check(&direct.membership_id, "app", &first));
        assert_eq!(owner(&direct), BTreeSet::from([first.clone()]));
        direct
            .person_checks
            .push(list.person_check(&direct.membership_id, "app", &second));
        assert_eq!(owner(&direct), BTreeSet::from([first, second]));
    }

    /// A list with three departures, and its lines.
    async fn three() -> (Directory, Vec<String>) {
        let directory = Directory::new();
        RemovalsList::create(&directory.list(), &operator(), &custody()).unwrap();
        let (list, _) = open(&directory.list()).unwrap();
        for number in 1..=3 {
            list.append(departure(number)).await.unwrap();
        }
        let text = std::fs::read_to_string(directory.list()).unwrap();
        let lines = text.split_inclusive('\n').map(str::to_owned).collect();
        (directory, lines)
    }

    #[tokio::test]
    async fn a_list_is_created_once_and_keeps_each_removal_once() {
        let (directory, lines) = three().await;
        assert_eq!(lines.len(), 4);
        assert!(matches!(
            RemovalsList::create(&directory.list(), &operator(), &custody()),
            Err(RemovalsError::AlreadyExists)
        ));
        let (list, removals) = open(&directory.list()).unwrap();
        assert_eq!((removals, list.len()), (3, 3));
        list.append(departure(2)).await.unwrap();
        assert_eq!(list.len(), 3);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(directory.list()).unwrap().permissions();
            assert_eq!(mode.mode() & 0o777, 0o600);
        }
    }

    #[tokio::test]
    async fn two_open_handles_continue_one_chain() {
        let (directory, _) = three().await;
        let (one, _) = open(&directory.list()).unwrap();
        let (two, _) = open(&directory.list()).unwrap();
        one.append(departure(4)).await.unwrap();
        two.append(departure(5)).await.unwrap();
        two.append(departure(4)).await.unwrap();
        one.append(departure(6)).await.unwrap();
        assert_eq!(open(&directory.list()).unwrap().1, 6);
    }

    #[tokio::test]
    async fn a_changed_missing_reordered_or_foreign_line_refuses_the_list() {
        let (directory, lines) = three().await;
        let [header, one, two, three] = lines.as_slice() else {
            panic!("a header and three lines");
        };
        let changed = one.replace("mem-000000000001", "mem-000000000009");
        for (text, line) in [
            (
                [header, &changed, two, three].map(String::as_str).concat(),
                2,
            ),
            ([header, two, three].map(String::as_str).concat(), 2),
            ([header, one, three].map(String::as_str).concat(), 3),
            ([header, one, three, two].map(String::as_str).concat(), 3),
            ([header, one, one].map(String::as_str).concat(), 3),
            ([one, two].map(String::as_str).concat(), 1),
            (String::new(), 1),
        ] {
            std::fs::write(directory.list(), &text).unwrap();
            match open(&directory.list()) {
                Err(RemovalsError::Invalid { line: refused }) => assert_eq!(refused, line),
                other => panic!("{other:?} for {text}"),
            }
        }
        std::fs::write(directory.list(), lines.concat()).unwrap();
        let other = OperatorPrincipal::new("operator-other").unwrap();
        assert!(matches!(
            RemovalsList::open(&directory.list(), &other, &custody()),
            Err(RemovalsError::OtherOperator)
        ));
        std::fs::remove_file(directory.list()).unwrap();
        assert!(matches!(
            open(&directory.list()),
            Err(RemovalsError::Missing)
        ));
    }

    #[tokio::test]
    async fn an_unfinished_last_line_is_cut_off_and_the_chain_goes_on() {
        let (directory, lines) = three().await;
        let half = &lines[3][..lines[3].len() / 2];
        std::fs::write(directory.list(), [&lines[..3].concat(), half].concat()).unwrap();
        let (list, removals) = open(&directory.list()).unwrap();
        assert_eq!(removals, 2);
        list.append(departure(3)).await.unwrap();
        assert_eq!(
            std::fs::read_to_string(directory.list()).unwrap(),
            lines.concat()
        );
    }

    #[tokio::test]
    async fn a_failed_append_is_remembered() {
        let (directory, lines) = three().await;
        let (list, _) = open(&directory.list()).unwrap();
        assert!(!list.failed());
        // The file lost lines behind the open list.
        std::fs::write(directory.list(), &lines[0]).unwrap();
        assert!(list.append(departure(4)).await.is_err());
        assert!(list.failed());
    }
}
