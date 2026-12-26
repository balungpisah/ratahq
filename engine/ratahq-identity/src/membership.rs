//! Application membership and binding: the two explicit state machines.
//!
//! A membership binds exactly one [`ratahq_engine::SubjectId`] and its exact current
//! participation epoch to exactly one [`ApplicationId`], and therefore to that application's
//! one immutable owning [`TenantId`]. A binding is subordinate to exactly one pair-reserving
//! membership and its parent never changes.
//!
//! Both transition tables are transcribed from the card and are total functions from
//! `(state, transition)` to `Option<state>`: an edge that is not in the table does not exist,
//! so an invalid transition is refused by the table rather than by a scattered guard. There
//! is deliberately no "nearest legal transition" fallback and no edge that leaves a terminal
//! state.
//!
//! ```text
//! create              -> provisional | active
//! provisional         -> active | restricted | suspended | leaving
//! active              -> restricted | suspended | leaving
//! restricted          -> active | suspended | leaving
//! suspended           -> active | restricted | leaving
//! leaving             -> terminated
//! provisional | active | restricted | suspended -> superseded
//! terminated | superseded -> tombstoned
//! ```
//!
//! `activate` is only `provisional -> active`, `unrestrict` is only `restricted -> active`,
//! and `reactivate` is only `suspended -> active|restricted`. Create is disjoint from all
//! three: [`crate::register::IdentityRegister`] refuses a create while a pair-reserving
//! membership exists rather than folding it into a reactivation.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::SubjectId;
use serde::{Deserialize, Serialize};

use crate::{
    account_return::ReturnHold,
    domain::{
        ActorRef, ApplicationId, BindingId, BindingKey, MembershipHandle, MembershipId,
        ParticipationEpochId, PresentationAlias, ProofClass, ResolutionCaseId, TenantId,
    },
    person::ParticipationEpochStatus,
    provider_route::SignInRoute,
};

/// The complete membership state set.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MembershipState {
    Provisional,
    Active,
    Restricted,
    Suspended,
    Leaving,
    Terminated,
    Superseded,
    Tombstoned,
}

impl MembershipState {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::Provisional => "provisional",
            Self::Active => "active",
            Self::Restricted => "restricted",
            Self::Suspended => "suspended",
            Self::Leaving => "leaving",
            Self::Terminated => "terminated",
            Self::Superseded => "superseded",
            Self::Tombstoned => "tombstoned",
        }
    }

    /// The pair-reserving states. This is stronger and less ambiguous than counting `active`:
    /// it also prevents a second creation while the first relation is provisional,
    /// restricted, suspended, or leaving.
    pub fn is_pair_reserving(&self) -> bool {
        matches!(
            self,
            Self::Provisional | Self::Active | Self::Restricted | Self::Suspended | Self::Leaving
        )
    }

    /// Whether a membership may acquire a new binding or restore one to a login-capable
    /// state. Departure has committed at `leaving`: the pair is still reserved so a second
    /// create cannot sneak in, but attach and restore must refuse so closure cannot leave a
    /// live key behind.
    pub fn admits_attach_or_restore_binding(&self) -> bool {
        self.is_pair_reserving() && *self != Self::Leaving
    }

    /// Terminal states can never become current again and their IDs and handles are never
    /// reused.
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Terminated | Self::Superseded | Self::Tombstoned)
    }

    /// Whether the state may authorize a new membership effect at all. `provisional` is
    /// excluded: only explicitly bounded local effects are available before activation, and
    /// this crate models none of them.
    pub fn authorizes_effects(&self) -> bool {
        matches!(self, Self::Active)
    }
}

/// The named lifecycle transitions. The vocabulary is the card's, verbatim.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MembershipTransition {
    /// `provisional -> active` only.
    Activate,
    /// `provisional | active -> restricted`.
    Restrict,
    /// `restricted -> active` only.
    Unrestrict,
    /// `provisional | active | restricted -> suspended`.
    Suspend,
    /// `suspended -> active` only, after fresh control, registry, application, person,
    /// policy, incident, and remedy checks.
    Reactivate,
    /// `suspended -> restricted` only, the narrowed half of reactivation.
    ReactivateRestricted,
    /// `provisional | active | restricted | suspended -> leaving`. Terminal departure has
    /// committed; this state cannot return to a live state.
    Leave,
    /// `leaving -> terminated`. Ordinary terminal end of the relation.
    CloseTermination,
    /// `provisional | active | restricted | suspended -> superseded`. Terminal replacement
    /// caused by an authorized identity repair or successor application/membership.
    /// A listed split can also retire its mistaken successor during a departure.
    Supersede,
    /// `terminated | superseded -> tombstoned`, after authorized erasure or retention expiry.
    Tombstone,
}

impl MembershipTransition {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::Activate => "activate",
            Self::Restrict => "restrict",
            Self::Unrestrict => "unrestrict",
            Self::Suspend => "suspend",
            Self::Reactivate => "reactivate",
            Self::ReactivateRestricted => "reactivate-restricted",
            Self::Leave => "leave",
            Self::CloseTermination => "close-termination",
            Self::Supersede => "supersede",
            Self::Tombstone => "tombstone",
        }
    }
}

/// Ordinary membership transitions. The register checks a repeat split against
/// its merge manifest separately when retiring a successor in the leaving state.
pub fn next_membership_state(
    from: MembershipState,
    transition: MembershipTransition,
) -> Option<MembershipState> {
    use MembershipState as S;
    use MembershipTransition as T;
    match (from, transition) {
        (S::Provisional, T::Activate) => Some(S::Active),
        (S::Provisional | S::Active, T::Restrict) => Some(S::Restricted),
        (S::Restricted, T::Unrestrict) => Some(S::Active),
        (S::Provisional | S::Active | S::Restricted, T::Suspend) => Some(S::Suspended),
        (S::Suspended, T::Reactivate) => Some(S::Active),
        (S::Suspended, T::ReactivateRestricted) => Some(S::Restricted),
        (S::Provisional | S::Active | S::Restricted | S::Suspended, T::Leave) => Some(S::Leaving),
        (S::Leaving, T::CloseTermination) => Some(S::Terminated),
        (S::Provisional | S::Active | S::Restricted | S::Suspended, T::Supersede) => {
            Some(S::Superseded)
        }
        (S::Terminated | S::Superseded, T::Tombstone) => Some(S::Tombstoned),
        _ => None,
    }
}

/// The recorded route a membership was created through.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CreationRoute {
    Oauth,
    DirectSignup,
    Invitation,
    GovernedMigration,
}

impl CreationRoute {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::Oauth => "oauth",
            Self::DirectSignup => "direct-signup",
            Self::Invitation => "invitation",
            Self::GovernedMigration => "governed-migration",
        }
    }
}

/// Departure facts survive journal retention. Later holds can only narrow restoration.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Departure {
    pub id: String,
    pub before: MembershipState,
    /// An independent suspension during the leave survives recovery.
    pub suspended_during_leave: bool,
    pub bindings: std::collections::BTreeMap<BindingId, BindingState>,
    /// Of these, the sign-ins that waited for the end of a merge, whose other person had linked
    /// an account in the application. They wait on once the leave is cancelled.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub waited: std::collections::BTreeSet<BindingId>,
    pub starter: Option<BindingId>,
    pub notified: bool,
    /// The return of the account ended every sign-in that could finish this leave, so its
    /// person finishes or cancels it from their RataHQ account.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub person_decides: bool,
    /// When this departure began, when known. Used when a cancelled departure restores passkeys
    /// so a removal that had already taken effect before the leave stays ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
    /// Passkey sets that this departure itself ended, kept only while the leave is open so
    /// cancelling it can bring back only the keys that remain valid.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ended_passkeys: std::collections::BTreeMap<SubjectId, crate::passkey::PasskeySet>,
}

/// One application membership. Every field the card requires a membership to record and that
/// this wave models is present; the fields it does not model are listed in the crate docs.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MembershipRecord {
    pub membership_id: MembershipId,
    pub subject: SubjectId,
    pub participation_epoch: ParticipationEpochId,
    pub application: ApplicationId,
    /// Resolved from the registry fact at creation and revalidated at every authoritative
    /// transition. Never a caller-supplied second owner.
    pub tenant: TenantId,
    pub handle: MembershipHandle,
    pub state: MembershipState,
    /// The terminal state a tombstone replaced. A merge can end without a successor id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tombstoned_from: Option<MembershipState>,
    /// A replay started this departure. A listed split must preserve it even after
    /// the event that recorded the replay has left the journal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) departure_replayed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) departure: Option<Departure>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leave_cancelled: bool,
    /// What the membership was before a compromise suspended it, until somebody decides about
    /// it again. A suspension for another reason meanwhile takes its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) before_compromise: Option<MembershipState>,
    /// The one person whose decision superseded this membership, until its person completes a
    /// return. Absent where a merge or a split did: there the person continues elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) superseded_alone_by: Option<ActorRef>,
    pub membership_epoch: u64,
    pub binding_epoch: u64,
    pub creation_route: CreationRoute,
    pub controller_confirmed: bool,
    /// Set once, when a person claims a relation its application had declared.
    pub claimed: Option<ClaimRecord>,
    pub presentation_aliases: BTreeSet<PresentationAlias>,
    pub predecessor: Option<MembershipId>,
    pub successor: Option<MembershipId>,
    /// Ordinal of this relation in the (subject, application) history. Every post-terminal
    /// rejoin or successor increments it, so no handle is ever derived twice.
    pub rejoin_ordinal: u64,
    /// The sign-in whose session claimed this membership for its person. Absent when it was
    /// never claimed and on rows from before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) claimed_through: Option<BindingId>,
    /// The merges into the declared person before the claim: whoever they let in could use
    /// the membership while it was still that person's. Absent like `claimed_through`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) claimed_after: Option<BTreeSet<ResolutionCaseId>>,
    /// The person linked this membership, which ended the application's own sign-in for them
    /// here. It stays set whatever happens to the membership later. A copy from before the link
    /// has it without `claimed`, once the list of removals is replayed on it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) sign_in_ended_by_link: bool,
    /// What an unlink of this membership, or a list of removals, has to know about its links.
    #[serde(default, skip_serializing_if = "LinkHistory::is_empty")]
    pub(crate) link: LinkHistory,
    /// The sign-ins that its person removed from it, each by the random id of that removal.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) removed_sign_ins: std::collections::BTreeMap<String, RemovedSignIn>,
}

/// One sign-in that a person removed from an account.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RemovedSignIn {
    /// The account it was removed from. It is part of `check`.
    pub account: MembershipId,
    /// A keyed value that recognises the sign-in, without saying which one it is.
    pub check: String,
    /// Whether no other sign-in worked then: its person knowingly left none.
    pub last: bool,
    /// Grows with each removal that was made here. Zero for one from the list of removals.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub order: u64,
    pub state: RemovedSignInState,
}

/// What became of a sign-in that a person removed.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RemovedSignInState {
    /// It does not open the account.
    Closed,
    /// A copy from before the removal had no other sign-in that works, so it stays open there.
    Open,
    /// It came to the account again since, which ended the removal.
    Back,
}

/// The links of one membership so far.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LinkHistory {
    /// Counts each link and each unlink. An entry of the list of removals names its number.
    pub turn: u64,
    /// The last line of the list of removals that was applied here.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub applied_line: u64,
    /// The application's sign-ins that worked until the link ended them. An unlink opens them
    /// again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub ended_sign_ins: BTreeSet<BindingId>,
    /// How it was unlinked last. Absent while it is linked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlinked: Option<Unlinked>,
    /// The list of removals says that it was unlinked, which this copy has still to do. Its
    /// person has no use of it meanwhile.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unlink_listed: bool,
    /// Who linked it, on a copy from before that link. Only they link it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linker: Option<Linker>,
    /// A split gave this membership back in place of a linked one: that one, and the person an
    /// unlink gives it back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_place_of: Option<(MembershipId, SubjectId)>,
    /// The application's sign-ins that an unlink left closed. No later one opens them, unless they
    /// came back to the account since.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kept_closed: SignInChecks,
}

/// Keyed values that recognise sign-ins to an account that its unlink left closed: a return had
/// closed them, they were in use for another account, or they had ended before. They are kept by
/// the number the account had when it was unlinked. That number is part of them, so two entries do
/// not show that one person had both accounts.
pub type SignInChecks = BTreeMap<MembershipId, BTreeSet<String>>;

/// Where an unlink came from.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Unlinked {
    /// Its person did it.
    ByPerson { at: u64 },
    /// The list of removals repeated it on a copy.
    Listed,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl LinkHistory {
    fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// Keyed values that recognise who linked an account, without saying who that is. The account is
/// part of them, so two entries do not show that one person linked both.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Linker {
    pub(crate) account: MembershipId,
    pub(crate) person: String,
    /// Their RataHQ sign-in at the time: a copy may be older than their RataHQ account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sign_in: Option<String>,
}

/// What a list of removals says about one membership: the last link or unlink that a copy lacks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListedLink {
    pub line: u64,
    /// The highest number that any entry about it has. A later link counts on from there.
    pub turn: u64,
    /// Who linked it; absent for an unlink.
    pub linked_by: Option<Linker>,
    /// What any unlink that the copy lacks left closed.
    pub kept_closed: SignInChecks,
}

/// Why an account cannot be unlinked now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnlinkRefusal {
    /// Nobody linked it.
    NotLinked,
    /// A merge that still stands made it out of others, or put another one into it.
    Merged,
    /// A leave, a recovery, a return, a compromise or a check for a merge is open.
    Held,
}

impl UnlinkRefusal {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::NotLinked => "not-linked",
            Self::Merged => "merged",
            Self::Held => "held",
        }
    }
}

impl std::fmt::Display for UnlinkRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_token())
    }
}

/// How and when a person claimed one membership.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClaimRecord {
    pub claimed_at: u64,
    pub ceremony_id: String,
    /// The subject its application had declared, which the claim replaced. The same membership
    /// is recognised by it in a copy from before the claim.
    pub declared_subject: SubjectId,
}

impl MembershipRecord {
    /// Stable across restores, even if a membership leaves again after a repair.
    pub fn departure_id(&self) -> Option<&str> {
        self.departure.as_ref().map(|d| d.id.as_str())
    }
    pub fn departure_starter(&self) -> Option<&BindingId> {
        self.departure.as_ref()?.starter.as_ref()
    }
    pub fn departure_notified(&self) -> bool {
        self.departure.as_ref().is_some_and(|d| d.notified)
    }

    /// The state that was decided about this membership, apart from a compromise and an open
    /// leave.
    pub(crate) fn settled_state(&self) -> MembershipState {
        match (&self.departure, self.before_compromise) {
            (_, Some(before)) => before,
            (Some(leave), None) if self.state == MembershipState::Leaving => {
                if leave.suspended_during_leave {
                    MembershipState::Suspended
                } else {
                    leave.before
                }
            }
            _ => self.state,
        }
    }

    /// Every hold on this membership. A compromise by itself is none.
    pub fn holds(&self) -> BTreeSet<ReturnHold> {
        let leaving = (self.state == MembershipState::Leaving).then_some(ReturnHold::Leaving);
        let decided = match self.settled_state() {
            MembershipState::Restricted => Some(ReturnHold::Restricted),
            MembershipState::Suspended => Some(ReturnHold::Suspended),
            _ => None,
        };
        leaving.into_iter().chain(decided).collect()
    }

    /// Whether a list replay began this departure, even after it was closed.
    pub fn departure_was_replayed(&self) -> bool {
        self.departure_replayed
    }

    /// Whether its person linked it, or a list replay ended the application's own sign-in here
    /// as that link did.
    pub fn sign_in_ended_by_link(&self) -> bool {
        self.sign_in_ended_by_link
    }

    /// How many links and unlinks there were so far.
    pub fn link_turn(&self) -> u64 {
        self.link.turn
    }

    /// Whether its person unlinked it, and nobody linked it since. Not where the list of removals
    /// only repeated that.
    pub fn unlinked_by_person(&self) -> bool {
        matches!(self.link.unlinked, Some(Unlinked::ByPerson { .. }))
    }

    /// The last line of the list of removals about its links that was applied here.
    pub fn applied_line(&self) -> u64 {
        self.link.applied_line
    }

    /// The membership in whose place a split gave this one back, while it was linked.
    pub fn in_place_of(&self) -> Option<&MembershipId> {
        self.link.in_place_of.as_ref().map(|(id, _)| id)
    }

    /// The sign-ins that were removed from it, each by the random id of its removal.
    pub fn removed_sign_ins(&self) -> &std::collections::BTreeMap<String, RemovedSignIn> {
        &self.removed_sign_ins
    }

    /// The application's sign-ins that a return closed and that no unlink opens again.
    pub fn kept_closed(&self) -> &SignInChecks {
        &self.link.kept_closed
    }

    /// The person an unlink gives it back to.
    pub(crate) fn earlier_holder(&self) -> Option<&SubjectId> {
        match &self.claimed {
            Some(claim) => Some(&claim.declared_subject),
            None => self.link.in_place_of.as_ref().map(|(_, person)| person),
        }
    }

    /// Every subject this membership ever had, the present one first. One that a split gave back
    /// in place of a linked one had the person from before that link too: an unlink goes there.
    pub fn subjects(&self) -> impl Iterator<Item = &SubjectId> {
        let earlier = self.link.in_place_of.iter().map(|(_, person)| person);
        std::iter::once(&self.subject)
            .chain(self.claimed.iter().map(|claim| &claim.declared_subject))
            .chain(earlier)
    }

    /// The only application-visible projection of this relation.
    pub fn view(&self, participation: ParticipationEpochStatus) -> ApplicationMembershipView {
        ApplicationMembershipView {
            handle: self.handle.clone(),
            state: self.state,
            membership_epoch: self.membership_epoch,
            binding_epoch: self.binding_epoch,
            participation: BoundedParticipationStatus::from_epoch_status(participation),
            presentation_aliases: self.presentation_aliases.clone(),
        }
    }
}

/// The bounded participation status an application may see. It is deliberately coarser than
/// [`ParticipationEpochStatus`]: the exact epoch identifier is never disclosed, and exiting
/// and exited collapse so an application cannot time a person's exit against another
/// application's view.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BoundedParticipationStatus {
    NotYetActive,
    Active,
    Closing,
}

impl BoundedParticipationStatus {
    pub fn from_epoch_status(status: ParticipationEpochStatus) -> Self {
        match status {
            ParticipationEpochStatus::Proposed => Self::NotYetActive,
            ParticipationEpochStatus::Active => Self::Active,
            ParticipationEpochStatus::Exiting | ParticipationEpochStatus::Exited => Self::Closing,
        }
    }
}

/// Everything one application may learn about one membership.
///
/// It carries no `SubjectId`, no `ParticipationEpochId`, no `MembershipId`, no tenant, and no
/// alias belonging to another membership. Two applications holding views of the same human
/// share no field value, so neither can correlate the person from what it was given. The
/// residual channels this crate does not close are recorded in the crate docs.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationMembershipView {
    pub handle: MembershipHandle,
    pub state: MembershipState,
    pub membership_epoch: u64,
    pub binding_epoch: u64,
    pub participation: BoundedParticipationStatus,
    pub presentation_aliases: BTreeSet<PresentationAlias>,
}

/// The binding state set.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BindingState {
    /// Resolves only under current membership, person, and application state.
    Active,
    /// Resolves no ordinary login but retains the exact uniqueness reservation while a
    /// conflict, compromise, provider loss, namespace change, or recycling risk is reviewed.
    Quarantined,
    Revoked,
    Transferred,
    Tombstoned,
}

impl BindingState {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Quarantined => "quarantined",
            Self::Revoked => "revoked",
            Self::Transferred => "transferred",
            Self::Tombstoned => "tombstoned",
        }
    }

    /// A quarantined binding still holds its reservation: that is the point of the state.
    pub fn holds_reservation(&self) -> bool {
        matches!(self, Self::Active | Self::Quarantined)
    }

    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Revoked | Self::Transferred | Self::Tombstoned)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BindingTransition {
    Quarantine,
    /// `quarantined -> active` after the reviewed condition clears.
    Restore,
    Revoke,
    Transfer,
    Tombstone,
}

impl BindingTransition {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::Quarantine => "quarantine",
            Self::Restore => "restore",
            Self::Revoke => "revoke",
            Self::Transfer => "transfer",
            Self::Tombstone => "tombstone",
        }
    }
}

/// The whole binding transition table. `None` means the edge does not exist.
pub fn next_binding_state(
    from: BindingState,
    transition: BindingTransition,
) -> Option<BindingState> {
    use BindingState as S;
    use BindingTransition as T;
    match (from, transition) {
        (S::Active, T::Quarantine) => Some(S::Quarantined),
        (S::Quarantined, T::Restore) => Some(S::Active),
        (S::Active | S::Quarantined, T::Revoke) => Some(S::Revoked),
        (S::Active | S::Quarantined, T::Transfer) => Some(S::Transferred),
        (S::Revoked | S::Transferred, T::Tombstone) => Some(S::Tombstoned),
        _ => None,
    }
}

/// Why a binding exists.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BindingCause {
    OauthSignup,
    DirectSignup,
    Link,
    Recovery,
    Transfer,
    Rejoin,
    /// Rebound by an authorized merge under explicit per-binding authorization.
    MergeRebind,
    LeaveCancelled,
    /// Moved by the split of an erroneous merge to an account of the person whose sign-in it
    /// is, because the one it was on goes back to somebody else.
    SplitMove,
    /// The application's own sign-in opened again, because the person unlinked the account.
    Unlinked,
}

impl BindingCause {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::OauthSignup => "oauth-signup",
            Self::DirectSignup => "direct-signup",
            Self::Link => "link",
            Self::Recovery => "recovery",
            Self::Transfer => "transfer",
            Self::Rejoin => "rejoin",
            Self::MergeRebind => "merge-rebind",
            Self::LeaveCancelled => "leave-cancelled",
            Self::SplitMove => "split-move",
            Self::Unlinked => "unlinked",
        }
    }
}

/// Why a binding was fenced, where a later decision depends on the cause: a sign-in through a
/// binding a leave revoked earns a departure session, unless a split ended that sign-in, and
/// no other revocation does.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BindingFence {
    /// Revoked by the leave or close of its own membership.
    Departure,
    /// Revoked by the leave of its membership, then ended by a split of an erroneous merge.
    Split,
    /// Revoked by the leave of its membership, then ended by the return of the account.
    Return,
    /// Revoked by the leave of its membership, then ended because the person linked it.
    Link,
}

impl BindingFence {
    /// The journal reason class of the revocation that set this cause.
    pub fn reason_class(self) -> &'static str {
        match self {
            Self::Departure => "departure-fence",
            Self::Split => "split-ended-departure-sign-in",
            Self::Return => "return-ended-departure-sign-in",
            Self::Link => "link-ended-departure-sign-in",
        }
    }
}

/// One external-principal or application-account binding.
///
/// It does not derive `Deserialize`: its `key` carries the unforgeable [`BindingKey`], so a
/// caller-facing parse path would reopen the external-key forgery. It keeps `Serialize` for
/// journalling; store rehydration goes through the crate-private `StoredBindingRecord`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BindingRecord {
    pub binding_id: BindingId,
    /// The parent membership. It never changes for the lifetime of this binding.
    pub membership_id: MembershipId,
    pub key: BindingKey,
    pub state: BindingState,
    pub cause: BindingCause,
    pub proof_class: ProofClass,
    pub binding_revision: u64,
    /// The parent membership's binding epoch at the last accepted transition of this binding.
    pub binding_epoch: u64,
    pub predecessor: Option<BindingId>,
    pub successor: Option<BindingId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fenced_by: Option<BindingFence>,
    /// The sign-in whose session linked this one, or the one a merge moved here. Absent on a
    /// first sign-in, on an invitation's and on rows from before it was recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) added_through: Option<BindingId>,
    /// The provider route that verified the login this binding was made from. Absent for an
    /// application account, and for a binding stored before routes were recorded; it is never
    /// filled in afterwards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sign_in_route: Option<SignInRoute>,
    /// Who alone decided to quarantine or end this provider sign-in, until it is restored or its
    /// person's account is returned. None of them approves that return. What two adjudicators
    /// decided, as in a merge, a split or an overruling return, names nobody.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) taken_by: BTreeSet<ActorRef>,
    /// Quarantined only because somebody else linked an account in this application and a merge
    /// joined the two people. The split that ends this gives the sign-in back; any decision
    /// about it since, or a compromise, takes that away.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) left_out_by_link: bool,
}

/// Crate-private deserialization mirror of [`BindingRecord`] for store rehydration only. The
/// register's `restore` maps each of these into a live [`BindingRecord`] and revalidates the
/// key reservations that reference it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StoredBindingRecord {
    binding_id: BindingId,
    membership_id: MembershipId,
    key: crate::domain::StoredBindingKey,
    state: BindingState,
    cause: BindingCause,
    proof_class: ProofClass,
    binding_revision: u64,
    binding_epoch: u64,
    predecessor: Option<BindingId>,
    successor: Option<BindingId>,
    #[serde(default)]
    fenced_by: Option<BindingFence>,
    #[serde(default)]
    added_through: Option<BindingId>,
    #[serde(default)]
    sign_in_route: Option<SignInRoute>,
    #[serde(default)]
    taken_by: BTreeSet<ActorRef>,
    #[serde(default)]
    left_out_by_link: bool,
}

impl StoredBindingRecord {
    pub(crate) fn into_record(self) -> BindingRecord {
        BindingRecord {
            binding_id: self.binding_id,
            membership_id: self.membership_id,
            key: self.key.into_key(),
            state: self.state,
            cause: self.cause,
            proof_class: self.proof_class,
            binding_revision: self.binding_revision,
            binding_epoch: self.binding_epoch,
            predecessor: self.predecessor,
            successor: self.successor,
            fenced_by: self.fenced_by,
            added_through: self.added_through,
            sign_in_route: self.sign_in_route,
            taken_by: self.taken_by,
            left_out_by_link: self.left_out_by_link,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;

    const ALL_MEMBERSHIP_STATES: [MembershipState; 8] = [
        MembershipState::Provisional,
        MembershipState::Active,
        MembershipState::Restricted,
        MembershipState::Suspended,
        MembershipState::Leaving,
        MembershipState::Terminated,
        MembershipState::Superseded,
        MembershipState::Tombstoned,
    ];

    const ALL_MEMBERSHIP_TRANSITIONS: [MembershipTransition; 10] = [
        MembershipTransition::Activate,
        MembershipTransition::Restrict,
        MembershipTransition::Unrestrict,
        MembershipTransition::Suspend,
        MembershipTransition::Reactivate,
        MembershipTransition::ReactivateRestricted,
        MembershipTransition::Leave,
        MembershipTransition::CloseTermination,
        MembershipTransition::Supersede,
        MembershipTransition::Tombstone,
    ];

    #[test]
    fn the_membership_table_contains_exactly_the_cards_legal_edges() {
        let legal: Vec<(MembershipState, MembershipTransition, MembershipState)> =
            ALL_MEMBERSHIP_STATES
                .iter()
                .flat_map(|from| {
                    ALL_MEMBERSHIP_TRANSITIONS.iter().filter_map(move |t| {
                        next_membership_state(*from, *t).map(|to| (*from, *t, to))
                    })
                })
                .collect();
        use MembershipState as S;
        use MembershipTransition as T;
        assert_eq!(
            legal,
            vec![
                (S::Provisional, T::Activate, S::Active),
                (S::Provisional, T::Restrict, S::Restricted),
                (S::Provisional, T::Suspend, S::Suspended),
                (S::Provisional, T::Leave, S::Leaving),
                (S::Provisional, T::Supersede, S::Superseded),
                (S::Active, T::Restrict, S::Restricted),
                (S::Active, T::Suspend, S::Suspended),
                (S::Active, T::Leave, S::Leaving),
                (S::Active, T::Supersede, S::Superseded),
                (S::Restricted, T::Unrestrict, S::Active),
                (S::Restricted, T::Suspend, S::Suspended),
                (S::Restricted, T::Leave, S::Leaving),
                (S::Restricted, T::Supersede, S::Superseded),
                (S::Suspended, T::Reactivate, S::Active),
                (S::Suspended, T::ReactivateRestricted, S::Restricted),
                (S::Suspended, T::Leave, S::Leaving),
                (S::Suspended, T::Supersede, S::Superseded),
                (S::Leaving, T::CloseTermination, S::Terminated),
                (S::Terminated, T::Tombstone, S::Tombstoned),
                (S::Superseded, T::Tombstone, S::Tombstoned),
            ]
        );
    }

    #[test]
    fn no_transition_leaves_a_terminal_membership_state_alive() {
        for from in [
            MembershipState::Terminated,
            MembershipState::Superseded,
            MembershipState::Tombstoned,
        ] {
            for transition in ALL_MEMBERSHIP_TRANSITIONS {
                let next = next_membership_state(from, transition);
                assert!(
                    next.is_none_or(|state| state == MembershipState::Tombstoned),
                    "{from:?} + {transition:?} produced {next:?}"
                );
            }
        }
        // A leaving membership cannot return to a live state either.
        for transition in ALL_MEMBERSHIP_TRANSITIONS {
            let next = next_membership_state(MembershipState::Leaving, transition);
            assert!(
                next.is_none_or(|state| state == MembershipState::Terminated),
                "{transition:?} produced {next:?}"
            );
        }
    }

    #[test]
    fn activate_unrestrict_and_reactivate_are_each_one_edge_only() {
        for from in ALL_MEMBERSHIP_STATES {
            assert_eq!(
                next_membership_state(from, MembershipTransition::Activate).is_some(),
                from == MembershipState::Provisional
            );
            assert_eq!(
                next_membership_state(from, MembershipTransition::Unrestrict).is_some(),
                from == MembershipState::Restricted
            );
            assert_eq!(
                next_membership_state(from, MembershipTransition::Reactivate).is_some(),
                from == MembershipState::Suspended
            );
        }
    }

    #[test]
    fn pair_reservation_covers_five_states_and_no_terminal_one() {
        let reserving: Vec<_> = ALL_MEMBERSHIP_STATES
            .iter()
            .filter(|state| state.is_pair_reserving())
            .copied()
            .collect();
        assert_eq!(
            reserving,
            vec![
                MembershipState::Provisional,
                MembershipState::Active,
                MembershipState::Restricted,
                MembershipState::Suspended,
                MembershipState::Leaving,
            ]
        );
        for state in ALL_MEMBERSHIP_STATES {
            assert!(!(state.is_pair_reserving() && state.is_terminal()));
        }
        // Only `active` authorizes effects: reserving the pair is not permission to act.
        let authorizing: Vec<_> = ALL_MEMBERSHIP_STATES
            .iter()
            .filter(|state| state.authorizes_effects())
            .copied()
            .collect();
        assert_eq!(authorizing, vec![MembershipState::Active]);
        // Attach/restore share one predicate: pair-reserving and not yet departed.
        let attachable: Vec<_> = ALL_MEMBERSHIP_STATES
            .iter()
            .filter(|state| state.admits_attach_or_restore_binding())
            .copied()
            .collect();
        assert_eq!(
            attachable,
            vec![
                MembershipState::Provisional,
                MembershipState::Active,
                MembershipState::Restricted,
                MembershipState::Suspended,
            ]
        );
        assert!(!MembershipState::Leaving.admits_attach_or_restore_binding());
        assert!(MembershipState::Leaving.is_pair_reserving());
    }

    #[test]
    fn the_binding_table_contains_exactly_the_cards_legal_edges() {
        let all_states = [
            BindingState::Active,
            BindingState::Quarantined,
            BindingState::Revoked,
            BindingState::Transferred,
            BindingState::Tombstoned,
        ];
        let all_transitions = [
            BindingTransition::Quarantine,
            BindingTransition::Restore,
            BindingTransition::Revoke,
            BindingTransition::Transfer,
            BindingTransition::Tombstone,
        ];
        let legal: Vec<_> = all_states
            .iter()
            .flat_map(|from| {
                all_transitions
                    .iter()
                    .filter_map(move |t| next_binding_state(*from, *t).map(|to| (*from, *t, to)))
            })
            .collect();
        use BindingState as S;
        use BindingTransition as T;
        assert_eq!(
            legal,
            vec![
                (S::Active, T::Quarantine, S::Quarantined),
                (S::Active, T::Revoke, S::Revoked),
                (S::Active, T::Transfer, S::Transferred),
                (S::Quarantined, T::Restore, S::Active),
                (S::Quarantined, T::Revoke, S::Revoked),
                (S::Quarantined, T::Transfer, S::Transferred),
                (S::Revoked, T::Tombstone, S::Tombstoned),
                (S::Transferred, T::Tombstone, S::Tombstoned),
            ]
        );
        // A quarantined binding keeps its uniqueness reservation; a terminal one does not.
        assert!(S::Quarantined.holds_reservation());
        for state in [S::Revoked, S::Transferred, S::Tombstoned] {
            assert!(!state.holds_reservation());
            assert!(state.is_terminal());
        }
    }

    #[test]
    fn a_bounded_participation_status_hides_the_exact_epoch_phase() {
        assert_eq!(
            BoundedParticipationStatus::from_epoch_status(ParticipationEpochStatus::Exiting),
            BoundedParticipationStatus::from_epoch_status(ParticipationEpochStatus::Exited)
        );
        assert_eq!(
            BoundedParticipationStatus::from_epoch_status(ParticipationEpochStatus::Proposed),
            BoundedParticipationStatus::NotYetActive
        );
    }
}
