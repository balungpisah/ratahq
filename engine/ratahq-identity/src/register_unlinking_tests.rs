#![allow(clippy::unwrap_used)]

use pretty_assertions::assert_eq;

use super::{super::test_support::*, tests::*, *};
use crate::{
    LinkedAccountChoice, PasskeyRefusal,
    domain::MembershipClaimState,
    membership::{ListedLink, UnlinkRefusal},
};

/// The person of the account that the product declared.
const DECLARED: &str = "enr-0123456789abcdef0123456789abcdef";

/// Alice's session and the number of her passkey, with which she linked the account.
fn passkey_of(register: &IdentityRegister, who: &str) -> u64 {
    *register
        .passkeys
        .get(&subject(who))
        .unwrap()
        .passkeys
        .keys()
        .next()
        .unwrap()
}

fn confirms_unlink(register: &IdentityRegister, account: &MembershipId) -> SubjectCapability {
    confirmed(
        at_core(register, "sub-alice"),
        StepUpAction::UnlinkAccount,
        Some(passkey_of(register, "alice")),
        Some(account),
        NOW,
    )
}

fn unlink(register: &mut RegisterHarness, account: &MembershipId) -> MembershipRecord {
    let cap = confirms_unlink(register, account);
    let row = register.unlink_account(&cap, account, NOW).unwrap();
    register.register = rows_roundtrip(register);
    row
}

fn refuses_unlink(
    register: &mut IdentityRegister,
    cap: &SubjectCapability,
    account: &MembershipId,
) -> IdentityError {
    let (before, rows) = (register.clone(), stored_rows(register));
    let refused = register.unlink_account(cap, account, NOW).unwrap_err();
    assert_whole_state_eq(register, &before);
    assert_eq!(stored_rows(register), rows);
    refused
}

fn unlink_refused(refusal: UnlinkRefusal) -> IdentityError {
    IdentityError::UnlinkRefused { refusal }
}

fn leave_id(seed: u8) -> DepartureId {
    DepartureId::for_test([seed; 32])
}

fn confirms_leave(register: &IdentityRegister, sub: &str) -> SubjectCapability {
    confirmed(at_core(register, sub), StepUpAction::Leave, None, None, NOW)
}

/// The link or the unlink of `account` that `register` has just made, as the list says it.
fn entry_of(register: &IdentityRegister, account: &MembershipId, line: u64) -> ListedLink {
    let row = register.membership(account).unwrap();
    ListedLink {
        line,
        turn: row.link_turn(),
        linked_by: (!row.unlinked_by_person()).then(|| register.linker_of(row)),
        kept_closed: row.kept_closed().clone(),
    }
}

#[test]
fn an_unlinked_account_stands_by_itself() {
    let (mut register, declared) = linked();
    let before = register.membership(&declared).unwrap().clone();
    let person = register.person(&subject("alice")).unwrap().clone();
    let own = at_core(&register, "sub-alice")
        .membership()
        .unwrap()
        .clone();
    let core = register.membership(&own).unwrap().clone();
    let codes = register.recovery_codes.get(&own).unwrap().clone();
    let keys = register.passkeys.get(&subject("alice")).unwrap().clone();
    assert!(register.sign_in_opens_again(&before));

    let row = unlink(&mut register, &declared);
    assert_eq!(row.subject, subject(DECLARED));
    assert_eq!(row.membership_id, declared);
    assert_eq!(row.state, MembershipState::Active);
    // A permission names the epoch it was given in.
    assert!(row.membership_epoch > before.membership_epoch);
    assert_eq!(
        register.membership_claim_state(&declared),
        Some(MembershipClaimState::Unclaimed)
    );
    // Nothing on it names alice, and the product may invite and permit there as before the link.
    let shown = serde_json::to_string(register.membership(&declared).unwrap()).unwrap();
    assert!(!shown.contains("alice"), "{shown}");
    assert_eq!(register.check_application_permits(&row), Ok(()));

    // The product's sign-in opens that account and nothing of alice's.
    let session = product_session(&register, "sub-declared").unwrap();
    assert_eq!(session.membership(), Some(&declared));
    assert_eq!(session.subject(), &subject(DECLARED));
    let seen: Vec<_> = register
        .subject_accounts(&session)
        .unwrap()
        .into_iter()
        .map(|row| row.membership_id.clone())
        .collect();
    assert_eq!(seen, vec![declared.clone()]);
    assert!(register.capability_for_account(session, &own).is_err());

    // Everything else of alice's is as it was.
    let alice = at_core(&register, "sub-alice");
    assert_eq!(register.person(&subject("alice")), Some(&person));
    assert_eq!(register.membership(&own), Some(&core));
    assert_eq!(register.recovery_codes.get(&own), Some(&codes));
    assert_eq!(register.passkeys.get(&subject("alice")), Some(&keys));
    assert_eq!(register.subject_accounts(&alice).unwrap().len(), 1);
    assert!(register.capability_for_account(alice, &declared).is_err());
    assert!(!register.product_sign_in_ended(&subject("alice"), &application(APP_A)));
}

#[test]
fn a_ratahq_session_sees_every_account_and_a_product_session_its_own() {
    let (mut register, declared) = before_link();
    let (joined, _) = register
        .join_existing("alice", APP_A, "user-alice")
        .unwrap();
    let_in_by_invitation(&mut register, &joined, APP_A, "sub-alice-product");
    let ids = |register: &IdentityRegister, cap: &SubjectCapability| {
        let accounts = register.subject_accounts(cap).unwrap();
        let ids = accounts.into_iter().map(|row| row.membership_id.clone());
        ids.collect::<BTreeSet<_>>()
    };
    let core = at_core(&register, "sub-alice");
    let own = core.membership().unwrap().clone();
    assert_eq!(
        ids(&register, &core),
        BTreeSet::from([own.clone(), joined.clone()])
    );
    let product = product_session(&register, "sub-alice-product").unwrap();
    assert_eq!(ids(&register, &product), BTreeSet::from([joined.clone()]));
    // Nor does it reach another account by naming it, nor learn whether it exists.
    let again = product_session(&register, "sub-alice-product").unwrap();
    let another = register.capability_for_account(again, &own).err();
    let foreign = register.capability_for_account(product, &declared).err();
    assert!(another.is_some());
    assert_eq!(another, foreign);
    // From RataHQ an account of somebody else is no account at all.
    assert_eq!(
        register
            .capability_for_account(at_core(&register, "sub-alice"), &declared)
            .err(),
        register
            .capability_for_account(core, &MembershipId::new("membership-9999").unwrap())
            .err()
    );
}

#[test]
fn a_confirmation_works_for_its_own_action_and_account_only() {
    let (mut register, declared) = linked();
    let passkey = passkey_of(&register, "alice");
    let copy = register.clone();
    let core = || at_core(&copy, "sub-alice");
    let own = core().membership().unwrap().clone();
    for (action, account) in [
        (StepUpAction::UnlinkAccount, None),
        (StepUpAction::UnlinkAccount, Some(&own)),
        (StepUpAction::LinkAccount, Some(&declared)),
        (StepUpAction::Leave, Some(&declared)),
        (StepUpAction::Unlink, Some(&declared)),
    ] {
        let cap = confirmed(core(), action, Some(passkey), account, NOW);
        assert_eq!(
            refuses_unlink(&mut register, &cap, &declared),
            step_up_required("unlink-account")
        );
    }
    let without = confirmed(
        core(),
        StepUpAction::UnlinkAccount,
        None,
        Some(&declared),
        NOW,
    );
    assert_eq!(
        refuses_unlink(&mut register, &without, &declared),
        IdentityError::PasskeyRefused {
            refusal: PasskeyRefusal::ConfirmWithPasskey
        }
    );
    assert_eq!(
        refuses_unlink(&mut register, &core(), &declared),
        step_up_required("unlink-account")
    );

    // The same for what is done on one account from the RataHQ session.
    let leaves = |action, account| {
        let cap = confirmed(core(), action, Some(passkey), account, NOW);
        let anchor = register.session_anchor(&cap).unwrap();
        register
            .stepped_up_capability_for_account(&anchor, &declared, StepUpAction::Leave, NOW)
            .is_ok()
    };
    assert!(leaves(StepUpAction::Leave, Some(&declared)));
    assert!(!leaves(StepUpAction::Leave, None));
    assert!(!leaves(StepUpAction::Leave, Some(&own)));
    assert!(!leaves(StepUpAction::CreateGrant, Some(&declared)));
    // One that names the linked account confirms nothing on the RataHQ account.
    let named = confirmed(
        core(),
        StepUpAction::Leave,
        Some(passkey),
        Some(&declared),
        NOW,
    );
    assert!(
        register
            .leave_application_with_id(&named, &subject("alice"), &application(CORE), leave_id(1))
            .is_err()
    );
}

#[test]
fn only_a_linked_account_of_a_settled_person_is_unlinked() {
    let (mut register, declared) = linked();
    let own = at_core(&register, "sub-alice")
        .membership()
        .unwrap()
        .clone();
    let cap = confirms_unlink(&register, &own);
    assert_eq!(
        refuses_unlink(&mut register, &cap, &own),
        unlink_refused(UnlinkRefusal::NotLinked)
    );
    // The product's session of the account from before the link is gone, and any other person's
    // session names an account that they do not have.
    at_ratahq(&mut register, "carol");
    let carol = confirmed(
        at_core(&register, "sub-carol-core"),
        StepUpAction::UnlinkAccount,
        None,
        Some(&declared),
        NOW,
    );
    assert!(matches!(
        refuses_unlink(&mut register, &carol, &declared),
        IdentityError::SubjectCapabilityRefused { .. }
    ));

    // A check for a merge.
    let mut checked = register.clone();
    checked
        .open_resolution_case(
            &adjudicator(),
            &subject("alice"),
            case("case-check"),
            DuplicateRiskDecision::SuspectedDuplicate,
            "identity-resolution-case-opened",
        )
        .unwrap();
    let cap = confirms_unlink(&register, &declared);
    refuses_unlink(&mut checked, &cap, &declared);
    // Not only the session from before the check: a new one is no ordinary one any more.
    let new = confirms_unlink(&checked, &declared);
    assert_eq!(new.class(), SubjectSessionClass::RightsRecovery);
    assert!(matches!(
        refuses_unlink(&mut checked, &new, &declared),
        IdentityError::SubjectMismatch { .. }
    ));
    // A compromise of the person from before the link, whom nobody else can speak for.
    let mut taken = register.clone();
    taken
        .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
        .unwrap();
    refuses_unlink(&mut taken, &cap, &declared);
    // The same for the person record that the account would go back to.
    let mut checked = register.clone();
    checked
        .open_resolution_case(
            &adjudicator(),
            &subject(DECLARED),
            case("case-check"),
            DuplicateRiskDecision::SuspectedDuplicate,
            "identity-resolution-case-opened",
        )
        .unwrap();
    let mut taken = register.clone();
    taken
        .record_compromise(&adjudicator(), &subject(DECLARED), "account-takeover")
        .unwrap();
    for mut held in [checked, taken] {
        let cap = confirms_unlink(&held, &declared);
        assert_eq!(
            refuses_unlink(&mut held, &cap, &declared),
            unlink_refused(UnlinkRefusal::Held)
        );
    }
    // A leave of the account that was begun.
    let mut leaving = register.clone();
    let leaves = confirmed(
        at_core(&leaving, "sub-alice"),
        StepUpAction::Leave,
        None,
        Some(&declared),
        NOW,
    );
    let leaves = leaving.capability_for_account(leaves, &declared).unwrap();
    leaving
        .leave_application_with_id(&leaves, &subject("alice"), &application(APP_A), leave_id(1))
        .unwrap();
    let cap = confirms_unlink(&leaving, &declared);
    assert_eq!(
        refuses_unlink(&mut leaving, &cap, &declared),
        unlink_refused(UnlinkRefusal::Held)
    );
}

#[test]
fn an_unlinked_account_is_linked_again_and_unlinked_again() {
    let (mut register, declared) = linked();
    for turn in [2, 4] {
        unlink(&mut register, &declared);
        assert_eq!(register.membership(&declared).unwrap().link_turn(), turn);
        assert!(product_session(&register, "sub-declared").is_ok());
        let cap = ready_to_link(&mut register, alice, &declared);
        accept(&mut register, &cap, &declared).unwrap();
        register.register = rows_roundtrip(&register);
        assert!(product_session(&register, "sub-declared").is_err());
        assert_eq!(
            register.membership(&declared).unwrap().link_turn(),
            turn + 1
        );
    }
    // Somebody else links it once alice let it go.
    unlink(&mut register, &declared);
    at_ratahq(&mut register, "carol");
    let carol = |register: &IdentityRegister| core_login(register, CORE, "sub-carol-core");
    let cap = ready_to_link(&mut register, carol, &declared);
    accept(&mut register, &cap, &declared).unwrap();
    assert_eq!(
        register.membership(&declared).unwrap().subject,
        subject("carol")
    );
}

#[test]
fn a_sign_in_that_somebody_uses_by_now_does_not_come_back() {
    let (mut register, declared) = linked();
    // The provider account signs in to another account of the product since.
    let other = declared_too(&mut register);
    let_in_by_invitation(&mut register, &other, APP_A, "sub-declared");
    let row = register.membership(&declared).unwrap().clone();
    assert!(!register.sign_in_opens_again(&row));
    unlink(&mut register, &declared);
    let session = product_session(&register, "sub-declared").unwrap();
    assert_eq!(session.membership(), Some(&other));
    // An invitation never gives back an account that somebody signed in to. A new link does.
    assert!(
        register
            .issue_invitation(&provisioner(), &declared, &secret(9), NOW)
            .is_err()
    );
    let cap = ready_to_link(&mut register, alice, &declared);
    accept(&mut register, &cap, &declared).unwrap();
}

#[test]
fn a_sign_in_that_somebody_used_since_does_not_come_back_after_its_end() {
    let (mut register, declared) = linked();
    let other = declared_too(&mut register);
    let theirs = let_in_by_invitation(&mut register, &other, APP_A, "sub-declared");
    register
        .transition_binding(
            &adjudicator(),
            &theirs,
            BindingTransition::Revoke,
            "sign-in-ended",
        )
        .unwrap();
    let row = register.membership(&declared).unwrap().clone();
    assert!(!register.sign_in_opens_again(&row));
    unlink(&mut register, &declared);
    assert!(product_session(&register, "sub-declared").is_err());
}

/// A return closed every sign-in of its person for good, also the one the link had ended before:
/// whoever took the RataHQ account may have had that one too.
#[test]
fn a_sign_in_that_a_return_closed_does_not_come_back() {
    let (mut register, declared) = linked();
    let row = register.membership(&declared).unwrap().clone();
    assert!(register.sign_in_opens_again(&row));
    let own = at_core(&register, "sub-alice").binding().unwrap().clone();
    let ended = row.link.ended_sign_ins.iter().next().unwrap();
    let BindingKey::ExternalPrincipal(principal) = register.binding(ended).unwrap().key.clone()
    else {
        unreachable!("the product's sign-in is one of a provider");
    };
    let closed = crate::account_return::ReturnCommitment::of(&register.handle_key, &principal);
    let person = register.person_mut(&subject("alice")).unwrap();
    person.closed_access = Some(crate::account_return::ClosedAccess {
        at_epoch: 0,
        through: BTreeSet::from([own]),
        sign_ins: BTreeSet::from([closed]),
        cancelled_leaves: Default::default(),
    });
    assert!(!register.sign_in_opens_again(&row));
    let cap = confirms_unlink(&register, &declared);
    let row = register.unlink_account(&cap, &declared, NOW).unwrap();
    assert_eq!(row.subject, subject(DECLARED));
    assert!(product_session(&register, "sub-declared").is_err());
}

/// The account another person had at the product was joined to the linked one. Until the split
/// nobody can tell which of the two would go back.
#[test]
fn an_account_that_a_merge_joined_another_one_to_waits_for_the_split() {
    let (mut register, declared) = linked();
    let other = declared_too(&mut register);
    let_in_by_invitation(&mut register, &other, APP_A, "sub-other");
    merge_people(&mut register, "alice", OTHER, &[]);
    assert_eq!(account_of(&mut register, "alice"), declared);
    let cap = confirms_unlink(&register, &declared);
    assert_eq!(
        refuses_unlink(&mut register, &cap, &declared),
        unlink_refused(UnlinkRefusal::Merged)
    );

    // The list repeats a later unlink on this copy, but not before the split is repeated too.
    let copy = register.clone();
    split_again(&mut register);
    unlink(&mut register, &declared);
    let entry = entry_of(&register, &declared, 2);
    register.register = copy;
    let mut copy = register;
    copy.apply_listed_links(&policy(), &BTreeMap::from([(declared.clone(), entry)]))
        .unwrap();
    copy.register = rows_roundtrip(&copy);
    let session = at_core(&copy, "sub-alice");
    assert_eq!(
        copy.membership(&declared).unwrap().subject,
        subject("alice")
    );
    assert_eq!(copy.subject_accounts(&session).unwrap().len(), 1);
    assert!(copy.capability_for_account(session, &declared).is_err());
    assert!(product_session(&copy, "sub-declared").is_err());
    split_again(&mut copy);
    assert_eq!(
        copy.membership(&declared).unwrap().subject,
        subject(DECLARED)
    );
    let session = product_session(&copy, "sub-declared").unwrap();
    assert_eq!(session.membership(), Some(&declared));
}

/// What was permitted on the account before a link ended with it, also where the copy never had
/// that link.
#[test]
fn a_repeated_unlink_ends_what_was_permitted_before_the_link() {
    let (mut register, declared) = before_link();
    let mut copy = register.clone();
    let cap = ready_to_link(&mut register, alice, &declared);
    accept(&mut register, &cap, &declared).unwrap();
    unlink(&mut register, &declared);
    let entry = entry_of(&register, &declared, 2);
    let before = copy.membership(&declared).unwrap().clone();
    copy.apply_listed_links(&policy(), &BTreeMap::from([(declared.clone(), entry)]))
        .unwrap();
    let after = copy.membership(&declared).unwrap();
    assert!(after.membership_epoch > before.membership_epoch);
    assert!(product_session(&copy, "sub-declared").is_ok());
}

#[test]
fn an_account_is_not_unlinked_while_a_merge_that_made_it_stands() {
    let (mut register, _) = linked_without_passkey();
    at_ratahq(&mut register, "carol");
    merge_people(&mut register, "carol", "alice", &[]);
    let carries = account_of(&mut register, "carol");
    let first = adds_passkey(&mut register, "sub-carol-core", None, 92);
    let cap = confirmed(
        at_core(&register, "sub-carol-core"),
        StepUpAction::UnlinkAccount,
        Some(first),
        Some(&carries),
        NOW,
    );
    assert_eq!(
        refuses_unlink(&mut register, &cap, &carries),
        unlink_refused(UnlinkRefusal::Merged)
    );
}

#[test]
fn an_account_that_a_split_gave_back_is_unlinked_like_the_first_one() {
    let (mut register, first) = linked_without_passkey();
    at_ratahq(&mut register, "carol");
    merge_people(&mut register, "carol", "alice", &[]);
    split_again(&mut register);
    signs_in_again(&mut register, "alice", "sub-alice");
    let back = account_of(&mut register, "alice");
    assert_ne!(back, first);
    adds_passkey(&mut register, "sub-alice", None, 93);
    let copy = register.clone();

    let row = unlink(&mut register, &back);
    assert_eq!(row.subject, subject(DECLARED));
    assert_eq!(
        register.membership_claim_state(&back),
        Some(MembershipClaimState::Unclaimed)
    );
    let session = product_session(&register, "sub-declared").unwrap();
    assert_eq!(session.membership(), Some(&back));
    // A copy that has only the first one knows by its name that it is over too.
    let earlier: Vec<_> = register
        .departure_origins(&back)
        .into_iter()
        .map(|(row, through)| (row.membership_id.clone(), through.len()))
        .collect();
    assert!(earlier.contains(&(first, 0)), "{earlier:?}");
    // The list ties its entry to the row of a copy by a person that both name.
    let (then, now) = (
        copy.membership(&back).unwrap(),
        register.membership(&back).unwrap(),
    );
    assert!(
        then.subjects()
            .any(|who| now.subjects().any(|now| now == who))
    );
    // On a copy from before the unlink the list repeats it.
    let mut copy = copy;
    let entry = entry_of(&register, &back, 2);
    copy.apply_listed_links(&policy(), &BTreeMap::from([(back.clone(), entry)]))
        .unwrap();
    copy = rows_roundtrip(&copy);
    assert_eq!(copy.membership(&back).unwrap().subject, subject(DECLARED));
    assert!(product_session(&copy, "sub-declared").is_ok());
}

/// Somebody whom a split restored proves the sign-in of their RataHQ account again.
fn signs_in_again(register: &mut RegisterHarness, who: &str, sub: &str) {
    let login = core_login(register, CORE, sub);
    let own = register
        .test_signs_in_again(&provisioner(), &subject(who), login)
        .unwrap();
    if register.membership(&own).unwrap().state == MembershipState::Provisional {
        register
            .transition_membership(
                &provisioner(),
                &own,
                MembershipTransition::Activate,
                "provisioning-activated",
            )
            .unwrap();
    }
}

#[test]
fn leaving_ratahq_names_every_linked_account() {
    let (mut register, declared) = linked();
    let core = at_core(&register, "sub-alice")
        .membership()
        .unwrap()
        .clone();
    let plain = confirms_leave(&register, "sub-alice");
    let before = register.clone();
    let undecided = Some(IdentityError::LinkedAccountsUndecided);
    assert_eq!(
        register
            .leave_application_with_id(&plain, &subject("alice"), &application(CORE), leave_id(1))
            .err(),
        undecided
    );
    let other = MembershipId::new("membership-9999").unwrap();
    for named in [vec![], vec![other.clone()], vec![declared.clone(), other]] {
        let choices = named
            .into_iter()
            .map(|id| (id, (LinkedAccountChoice::Leave, leave_id(2))))
            .collect();
        assert_eq!(
            register
                .leave_ratahq(&plain, choices, leave_id(1), NOW)
                .err(),
            undecided
        );
        assert_whole_state_eq(&register, &before);
    }
    // To unlink takes a passkey here too.
    let choose = |choice| BTreeMap::from([(declared.clone(), (choice, leave_id(2)))]);
    assert_eq!(
        register
            .leave_ratahq(
                &plain,
                choose(LinkedAccountChoice::Unlink),
                leave_id(1),
                NOW
            )
            .err(),
        Some(IdentityError::PasskeyRefused {
            refusal: PasskeyRefusal::ConfirmWithPasskey
        })
    );
    assert_whole_state_eq(&register, &before);

    for choice in [LinkedAccountChoice::Unlink, LinkedAccountChoice::Leave] {
        let mut register = register.clone();
        let cap = confirmed(
            at_core(&register, "sub-alice"),
            StepUpAction::Leave,
            Some(passkey_of(&register, "alice")),
            None,
            NOW,
        );
        assert_eq!(
            register.leave_ratahq(&cap, choose(choice), leave_id(1), NOW),
            Ok(core.clone())
        );
        register = rows_roundtrip(&register);
        let state = |register: &IdentityRegister, id| register.membership(id).unwrap().state;
        assert_eq!(state(&register, &core), MembershipState::Leaving);
        let opens = choice == LinkedAccountChoice::Unlink;
        assert_eq!(product_session(&register, "sub-declared").is_ok(), opens);
        if !opens {
            assert_eq!(state(&register, &declared), MembershipState::Leaving);
        }
        let cap = confirms_leave(&register, "sub-alice");
        assert_eq!(cap.class(), SubjectSessionClass::Departure);
        register.close_departure(&cap, &core).unwrap();
        register = rows_roundtrip(&register);
        // Nothing is left that is active and that nobody can open.
        for (id, row) in register.memberships.sorted_iter() {
            assert!(
                !row.state.is_pair_reserving() || opens && id == &declared,
                "{id:?} is {:?}",
                row.state
            );
        }
        assert_eq!(product_session(&register, "sub-declared").is_ok(), opens);
    }
}

#[test]
fn a_linked_account_is_left_from_the_ratahq_session_and_closed_there() {
    let (mut register, declared) = linked();
    let passkey = passkey_of(&register, "alice");
    let session = |register: &IdentityRegister| {
        let core = at_core(register, "sub-alice");
        let cap = confirmed(
            core,
            StepUpAction::Leave,
            Some(passkey),
            Some(&declared),
            NOW,
        );
        register.capability_for_account(cap, &declared).unwrap()
    };
    let cap = session(&register);
    register
        .leave_application_with_id(&cap, &subject("alice"), &application(APP_A), leave_id(1))
        .unwrap();
    register.register = rows_roundtrip(&register);
    let cap = session(&register);
    assert_eq!(cap.class(), SubjectSessionClass::Departure);
    register.close_departure(&cap, &declared).unwrap();
    register.register = rows_roundtrip(&register);
    assert_eq!(
        register.membership(&declared).unwrap().state,
        MembershipState::Terminated
    );
    assert!(product_session(&register, "sub-declared").is_err());
    // The RataHQ account is untouched and no longer has anything to decide about.
    assert!(register.accounts_to_decide(&subject("alice")).is_empty());
    let leaves = confirms_leave(&register, "sub-alice");
    register
        .leave_application_with_id(&leaves, &subject("alice"), &application(CORE), leave_id(2))
        .unwrap();
}

/// Every order of a link, its unlink and a new link, on a copy from each point.
#[test]
fn a_copy_ends_where_the_last_listed_link_or_unlink_left_it() {
    let (mut register, declared) = before_link();
    let mut copies = vec![register.clone()];
    let mut entries = Vec::new();
    for turn in 1..=4_u64 {
        if turn % 2 == 1 {
            let cap = ready_to_link(&mut register, alice, &declared);
            // The passkey and the codes that this added are on that copy as well.
            *copies.last_mut().unwrap() = register.clone();
            accept(&mut register, &cap, &declared).unwrap();
        } else {
            unlink(&mut register, &declared);
        }
        entries.push(entry_of(&register, &declared, turn));
        copies.push(register.clone());
        for (at, copy) in copies.iter().enumerate() {
            let mut copy = copy.clone();
            if at as u64 == turn {
                continue;
            }
            let last = BTreeMap::from([(declared.clone(), entries.last().unwrap().clone())]);
            copy.apply_listed_links(&policy(), &last).unwrap();
            copy = rows_roundtrip(&copy);
            let is_linked = turn % 2 == 1;
            assert_eq!(
                product_session(&copy, "sub-declared").is_err(),
                is_linked,
                "a copy from after {at} with the list up to {turn}"
            );
            let row = copy.membership(&declared).unwrap();
            assert_eq!(row.subject, subject(DECLARED));
            assert_eq!((row.link_turn(), row.applied_line()), (turn, turn));
            // Repeated again it changes nothing.
            let once = copy.clone();
            copy.apply_listed_links(&policy(), &last).unwrap();
            assert_whole_state_eq(&copy, &once);
            // What it repeated is nothing that its person did here.
            assert_eq!(copy.linked_memberships().count(), 0);
        }
    }
}

/// The copy is from a time when somebody had alice's account and it was being returned. The unlink
/// came after that, so the copy repeats it at once, and the return goes on without that account.
#[test]
fn a_repeated_unlink_waits_for_no_compromise_or_return_of_the_copy() {
    let (mut register, declared) = linked();
    let mut copy = register.clone();
    unlink(&mut register, &declared);
    let last = BTreeMap::from([(declared.clone(), entry_of(&register, &declared, 2))]);

    copy.record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
        .unwrap();
    let request = copy
        .return_commitment(&core_login(&copy, CORE, "sub-alice-new"), NOW)
        .unwrap();
    let own = copy
        .pair_reserving_membership(&subject("alice"), &application(CORE))
        .unwrap()
        .membership_id
        .clone();
    let returned = copy.clone();
    copy.approve_return(
        &other_adjudicator(),
        crate::account_return::ReturnApproval {
            return_id: &crate::ReturnId::new("return-alice").unwrap(),
            subject: &subject("alice"),
            request: &request,
            confirmed_request: &request,
            memberships: &BTreeSet::from([own, declared.clone()]),
            superseded: &BTreeSet::new(),
            lifted: &BTreeSet::new(),
            contact: crate::account_return::ReturnContact::ApplicationRecord,
            proposer: &crate::domain::ActorRef::new("adjudicator-third").unwrap(),
            proposer_reason_class: "lost-access",
            proposer_check: Some(crate::account_return::PersonCheck::KnownInPerson),
            approver_check: Some(crate::account_return::PersonCheck::KnownInPerson),
            overrules: None,
        },
        "person-checked",
        NOW,
    )
    .unwrap();
    for mut copy in [returned, copy] {
        copy.apply_listed_links(&policy(), &last).unwrap();
        copy = rows_roundtrip(&copy);
        let row = copy.membership(&declared).unwrap();
        assert_eq!(row.subject, subject(DECLARED));
        assert_eq!(row.state, MembershipState::Active);
        // The product's own name for the account is held no longer either.
        let names: Vec<_> = copy
            .live_bindings_of(&declared)
            .into_iter()
            .filter_map(|id| copy.binding(&id))
            .filter(|name| crate::account_return::is_account_name(name))
            .map(|name| name.state)
            .collect();
        assert_eq!(names, [BindingState::Active]);
        let session = product_session(&copy, "sub-declared").unwrap();
        assert_eq!(session.membership(), Some(&declared));
        assert!(
            !copy
                .person(&subject("alice"))
                .unwrap()
                .control()
                .is_current()
        );
    }
}

/// After a restore from a copy from before the link only whoever made it makes it again.
#[test]
fn a_repeated_link_is_made_again_by_the_same_person_only() {
    let (mut copy, declared) = before_link();
    at_ratahq(&mut copy, "carol");
    // Alice signs up on the copy again with the same provider account, as another person.
    let mut signs_up_again = copy.clone();
    let listed = only_link(&copy, &declared);
    copy.apply_listed_links(&policy(), &listed).unwrap();
    copy.register = rows_roundtrip(&copy);
    let carol = |register: &IdentityRegister| core_login(register, CORE, "sub-carol-core");
    let cap = ready_to_link(&mut copy, carol, &declared);
    let before = copy.clone();
    assert_eq!(
        accept(&mut copy, &cap, &declared).err(),
        Some(IdentityError::SubjectCapabilityRefused {
            reason: "somebody else linked this account"
        })
    );
    assert_whole_state_eq(&copy, &before);
    let cap = ready_to_link(&mut copy, alice, &declared);
    accept(&mut copy, &cap, &declared).unwrap();
    assert!(copy.membership(&declared).unwrap().link.linker.is_none());

    // The keyed values say who it was to nobody who has the list alone.
    let linker = listed[&declared].linked_by.clone().unwrap();
    let shown = serde_json::to_string(&linker).unwrap();
    assert!(!shown.contains("alice"));
    let mut by_sign_in = linker;
    by_sign_in.sign_in = Some(
        signs_up_again.linker_check(
            &declared,
            "sign-in",
            &BindingKey::ExternalPrincipal(
                core_login(&signs_up_again, CORE, "sub-carol-core").principal,
            )
            .canonical(),
        ),
    );
    let entry = ListedLink {
        line: 1,
        turn: 1,
        linked_by: Some(by_sign_in),
        kept_closed: BTreeMap::new(),
    };
    signs_up_again
        .apply_listed_links(&policy(), &BTreeMap::from([(declared.clone(), entry)]))
        .unwrap();
    let cap = ready_to_link(&mut signs_up_again, carol, &declared);
    accept(&mut signs_up_again, &cap, &declared).unwrap();
}

/// A merge brings somebody who already left RataHQ a linked account. They decide about it before
/// the leave ends, so that nobody is left with an account that nobody opens.
#[test]
fn a_linked_account_that_a_merge_brings_during_the_leave_is_decided_before_its_end() {
    let (mut register, _) = linked_without_passkey();
    at_ratahq(&mut register, "carol");
    let leaves = confirms_leave(&register, "sub-carol-core");
    let core = leaves.membership().unwrap().clone();
    register
        .leave_application_with_id(&leaves, &subject("carol"), &application(CORE), leave_id(1))
        .unwrap();
    // Alice's RataHQ account ended on a copy that did not know of the link.
    let ended = at_core(&register, "sub-alice")
        .membership()
        .unwrap()
        .clone();
    register
        .reapply_departure(
            test_bootstrap(),
            crate::domain::ActorRef::new("removals-list").unwrap(),
            &ended,
            DepartureStage::Closed,
        )
        .unwrap();
    merge_people(&mut register, "carol", "alice", &[]);
    let brought = account_of(&mut register, "carol");
    let cap = confirms_leave(&register, "sub-carol-core");
    assert_eq!(cap.class(), SubjectSessionClass::Departure);
    let before = register.clone();
    assert_eq!(
        register.close_departure(&cap, &core).err(),
        Some(IdentityError::LinkedAccountsUndecided)
    );
    assert_whole_state_eq(&register, &before);
    // The session shows which one it is, and does nothing else with it.
    let shown = |register: &IdentityRegister, cap: &SubjectCapability| -> BTreeSet<_> {
        let listed = register.listed_accounts(cap).unwrap().into_iter();
        listed.map(|held| held.membership_id.clone()).collect()
    };
    assert_eq!(
        shown(&register, &cap),
        BTreeSet::from([core.clone(), brought.clone()])
    );
    assert_eq!(register.subject_accounts(&cap).unwrap().len(), 1);
    let again = confirms_leave(&register, "sub-carol-core");
    assert!(register.capability_for_account(again, &brought).is_err());
    let choices = BTreeMap::from([(brought.clone(), (LinkedAccountChoice::Leave, leave_id(2)))]);
    register
        .leave_ratahq(&cap, choices, leave_id(3), NOW)
        .unwrap();
    register.register = rows_roundtrip(&register);
    let cap = confirms_leave(&register, "sub-carol-core");
    assert_eq!(shown(&register, &cap), BTreeSet::from([core.clone()]));
    register.close_departure(&cap, &core).unwrap();
    register.register = rows_roundtrip(&register);
    for id in [&core, &brought] {
        assert_eq!(
            register.membership(id).unwrap().state,
            MembershipState::Terminated
        );
    }
}

/// The copy after a start with the unlink that `register` made of `account`.
fn repeats(
    register: &IdentityRegister,
    copy: &IdentityRegister,
    account: &MembershipId,
) -> IdentityRegister {
    let last = BTreeMap::from([(account.clone(), entry_of(register, account, 2))]);
    let mut copy = copy.clone();
    copy.apply_listed_links(&policy(), &last).unwrap();
    rows_roundtrip(&copy)
}

/// Nobody uses an account whose listed unlink still waits.
fn waits(copy: &IdentityRegister, account: &MembershipId) {
    let alice = at_core(copy, "sub-alice");
    assert_eq!(copy.waiting_unlinks().count(), 1);
    assert_eq!(copy.subject_accounts(&alice).unwrap().len(), 1);
    assert!(copy.capability_for_account(alice, account).is_err());
    assert!(product_session(copy, "sub-declared").is_err());
}

fn went_back(copy: &IdentityRegister, account: &MembershipId) {
    assert_eq!(copy.waiting_unlinks().count(), 0);
    assert_eq!(copy.membership(account).unwrap().subject, subject(DECLARED));
    let session = product_session(copy, "sub-declared").unwrap();
    assert_eq!(session.membership(), Some(account));
    rows_roundtrip(copy);
}

/// On the copy the person record from before the link is still held. The unlink is done together
/// with the end of that, whatever it was.
#[test]
fn a_repeated_unlink_that_waits_is_done_when_nothing_holds_it_any_more() {
    let (mut register, declared) = linked();
    // Somebody recovers through an account, so the person needs another one than this.
    let name = "user-declared-too";
    let (own, _) = register.join_existing(DECLARED, CORE, name).unwrap();
    let held = register.clone();
    unlink(&mut register, &declared);

    let mut checked = held.clone();
    checked
        .open_resolution_case(
            &adjudicator(),
            &subject(DECLARED),
            case("case-check"),
            DuplicateRiskDecision::SuspectedDuplicate,
            "identity-resolution-case-opened",
        )
        .unwrap();
    let mut copy = repeats(&register, &checked, &declared);
    waits(&copy, &declared);
    // Another start changes nothing while the check is open.
    let once = copy.clone();
    copy.apply_listed_links(&policy(), &BTreeMap::new())
        .unwrap();
    assert_whole_state_eq(&copy, &once);
    copy.close_resolution_case(
        &adjudicator(),
        &subject(DECLARED),
        &case("case-check"),
        "no-duplicate",
    )
    .unwrap();
    went_back(&copy, &declared);
    // Where the check ended before this could be done, the next start does it.
    let mut settled = once;
    settled.person_mut(&subject(DECLARED)).unwrap().resolution = ResolutionState::Settled;
    settled
        .apply_listed_links(&policy(), &BTreeMap::new())
        .unwrap();
    went_back(&settled, &declared);

    let begins = |copy: &mut IdentityRegister| {
        let class = SubjectSessionClass::RightsRecovery;
        let rights = copy
            .test_subject_capability(&subject(DECLARED), Some(&application(CORE)), class)
            .unwrap();
        assert_eq!(rights.membership(), Some(&own));
        copy.begin_recovery(&rights, &subject(DECLARED), NOW)
            .unwrap();
    };
    for compromised in [false, true] {
        let mut recovering = held.clone();
        if compromised {
            recovering
                .record_compromise(&adjudicator(), &subject(DECLARED), "account-takeover")
                .unwrap();
        }
        begins(&mut recovering);
        let mut copy = repeats(&register, &recovering, &declared);
        waits(&copy, &declared);
        let later = NOW + crate::recovery::RECOVERY_QUARANTINE_SECONDS;
        copy.complete_recovery(&other_adjudicator(), &subject(DECLARED), later)
            .unwrap();
        went_back(&copy, &declared);
    }
}

/// As above, where a return or a contested recovery ends.
#[test]
fn a_repeated_unlink_that_waits_is_done_when_a_return_or_a_recovery_ends() {
    let earlier = subject(DECLARED);
    let (mut register, declared) = linked();
    let own = register
        .join_existing(DECLARED, CORE, "user-declared-too")
        .unwrap()
        .0;
    let held = register.clone();
    unlink(&mut register, &declared);
    let request = held
        .return_commitment(&core_login(&held, CORE, "sub-declared-new"), NOW)
        .unwrap();
    let id = crate::ReturnId::new("return-declared").unwrap();
    let check = Some(crate::account_return::PersonCheck::KnownInPerson);
    for (compromised, completes) in [(false, false), (false, true), (true, true)] {
        let mut returning = held.clone();
        if compromised {
            returning
                .record_compromise(&adjudicator(), &earlier, "account-takeover")
                .unwrap();
        }
        returning
            .approve_return(
                &other_adjudicator(),
                crate::account_return::ReturnApproval {
                    return_id: &id,
                    subject: &earlier,
                    request: &request,
                    confirmed_request: &request,
                    memberships: &BTreeSet::from([own.clone()]),
                    superseded: &BTreeSet::new(),
                    lifted: &BTreeSet::new(),
                    contact: crate::account_return::ReturnContact::ApplicationRecord,
                    proposer: &crate::domain::ActorRef::new("adjudicator-third").unwrap(),
                    proposer_reason_class: "lost-access",
                    proposer_check: check,
                    approver_check: check,
                    overrules: None,
                },
                "person-checked",
                NOW,
            )
            .unwrap();
        returning
            .tell_of_return(&adjudicator(), &earlier, &id, NOW)
            .unwrap();
        let mut copy = repeats(&register, &returning, &declared);
        waits(&copy, &declared);
        if completes {
            let now = NOW + crate::account_return::RETURN_WAIT_SECONDS;
            let login = core_login_at(&copy, CORE, "sub-declared-new", now);
            copy.complete_return(login, now).unwrap();
            // It closed what signed them in at the product before.
            assert_eq!(copy.waiting_unlinks().count(), 0);
            assert_eq!(copy.membership(&declared).unwrap().subject, earlier);
            assert!(product_session(&copy, "sub-declared").is_err());
            rows_roundtrip(&copy);
        } else {
            copy.stop_return(&adjudicator(), &earlier, &id, "false-claim", NOW)
                .unwrap();
            went_back(&copy, &declared);
        }
    }

    let (mut register, declared) = linked();
    let name = "user-declared-too";
    let (own, _) = register.join_existing(DECLARED, CORE, name).unwrap();
    let login = core_login(&register, CORE, "sub-declared-core");
    let (key, route) = (login.principal, login.sign_in_route);
    register
        .attach_binding(
            &provisioner(),
            &own,
            BindingKey::ExternalPrincipal(key),
            Some(route),
            ProofClass::ProviderAssertion,
            BindingCause::Link,
            BindingState::Active,
        )
        .unwrap();
    let held = register.clone();
    unlink(&mut register, &declared);
    let mut recovering = held;
    let class = SubjectSessionClass::RightsRecovery;
    let rights = recovering
        .test_subject_capability(&earlier, Some(&application(CORE)), class)
        .unwrap();
    recovering.begin_recovery(&rights, &earlier, NOW).unwrap();
    let mut copy = repeats(&register, &recovering, &declared);
    waits(&copy, &declared);
    let objects = at_core(&copy, "sub-declared-core");
    copy.contest_recovery(&objects, NOW).unwrap();
    went_back(&copy, &declared);
}

/// While a listed unlink waits, a link would give the account to somebody who then never sees it.
#[test]
fn an_account_whose_repeated_unlink_waits_is_not_linked() {
    let (mut copy, declared) = before_link();
    let _ = ready_to_link(&mut copy, alice, &declared);
    // Only the end of the product's sign-in was repeated here, not the link.
    let link = only_link(&copy, &declared);
    copy.apply_listed_links(&policy(), &link).unwrap();
    copy.open_resolution_case(
        &adjudicator(),
        &subject(DECLARED),
        case("case-check"),
        DuplicateRiskDecision::SuspectedDuplicate,
        "identity-resolution-case-opened",
    )
    .unwrap();
    let unlinked = ListedLink {
        line: 3,
        turn: 3,
        linked_by: None,
        kept_closed: BTreeMap::new(),
    };
    copy.apply_listed_links(&policy(), &BTreeMap::from([(declared.clone(), unlinked)]))
        .unwrap();
    waits(&copy, &declared);
    let cap = ready_to_link(&mut copy, alice, &declared);
    let before = copy.clone();
    assert_eq!(
        accept(&mut copy, &cap, &declared).err(),
        Some(IdentityError::SubjectCapabilityRefused {
            reason: "an unlink of this account is not finished"
        })
    );
    assert_whole_state_eq(&copy, &before);
    copy.close_resolution_case(
        &adjudicator(),
        &subject(DECLARED),
        &case("case-check"),
        "no-duplicate",
    )
    .unwrap();
    went_back(&copy, &declared);
    let cap = ready_to_link(&mut copy, alice, &declared);
    accept(&mut copy, &cap, &declared).unwrap();
}

/// Alice was merged into carol by mistake and linked the account after the split. On a copy from
/// before the split the list has ended that merge, so carol is not the person who linked it.
#[test]
fn a_merge_that_the_list_ended_makes_nobody_the_person_who_linked() {
    let (mut register, declared) = before_link();
    at_ratahq(&mut register, "carol");
    merge_people(&mut register, "carol", "alice", &[]);
    let copy = register.clone();
    split_again(&mut register);
    signs_in_again(&mut register, "alice", "sub-alice");
    let cap = at_core(&register, "sub-alice");
    let cap = register.test_confirmed_to_link(cap, NOW).unwrap();
    accept(&mut register, &cap, &declared).unwrap();
    let entry = entry_of(&register, &declared, 1);

    register.register = copy;
    let mut copy = register;
    copy.settle_listed_split(
        &policy(),
        &case("case-merge"),
        NOW,
        &BTreeMap::new(),
        &crate::ListedLeaves::default(),
    )
    .unwrap();
    copy.apply_listed_links(&policy(), &BTreeMap::from([(declared.clone(), entry)]))
        .unwrap();
    copy.register = rows_roundtrip(&copy);
    let cap = at_core(&copy, "sub-carol-core");
    let cap = copy.test_confirmed_to_link(cap, NOW).unwrap();
    let before = copy.clone();
    assert_eq!(
        accept(&mut copy, &cap, &declared).err(),
        Some(IdentityError::SubjectCapabilityRefused {
            reason: "somebody else linked this account"
        })
    );
    assert_whole_state_eq(&copy, &before);
    // Alice does it once the split is repeated.
    split_again(&mut copy);
    signs_in_again(&mut copy, "alice", "sub-alice");
    let cap = at_core(&copy, "sub-alice");
    let cap = copy.test_confirmed_to_link(cap, NOW).unwrap();
    accept(&mut copy, &cap, &declared).unwrap();
}

#[test]
fn a_passkey_that_somebody_asked_to_remove_unlinks_nothing() {
    let (mut register, declared) = linked();
    let first = passkey_of(&register, "alice");
    let second = adds_passkey(&mut register, "sub-alice", Some(first), 91);
    let removes = confirmed(
        at_core(&register, "sub-alice"),
        StepUpAction::RemovePasskey,
        Some(second),
        None,
        OLD,
    );
    register
        .request_passkey_removal(&removes, first, OLD)
        .unwrap();
    let with = |register: &IdentityRegister, passkey| {
        confirmed(
            at_core(register, "sub-alice"),
            StepUpAction::UnlinkAccount,
            Some(passkey),
            Some(&declared),
            OLD,
        )
    };
    let before = register.clone();
    let cap = with(&register, first);
    assert_eq!(
        register.unlink_account(&cap, &declared, OLD).err(),
        Some(IdentityError::PasskeyRefused {
            refusal: PasskeyRefusal::RemovalPending
        })
    );
    assert_whole_state_eq(&register, &before);
    let cap = with(&register, second);
    register.unlink_account(&cap, &declared, OLD).unwrap();
}

/// Carol linked an account of the same product and left it. Since a merge made her one with the
/// person whom alice's account would go back to, the product would stay closed for that one too.
#[test]
fn an_account_does_not_go_back_to_a_person_for_whom_the_product_stays_closed() {
    let (mut register, declared) = linked();
    let copy = register.clone();
    unlink(&mut register, &declared);
    let entry = BTreeMap::from([(declared.clone(), entry_of(&register, &declared, 2))]);

    register.register = copy;
    let mut copy = register;
    let theirs = declared_too(&mut copy);
    at_ratahq(&mut copy, "carol");
    let cap = at_core(&copy, "sub-carol-core");
    let cap = copy.test_confirmed_to_link(cap, NOW).unwrap();
    accept(&mut copy, &cap, &theirs).unwrap();
    let session = |copy: &IdentityRegister| {
        let mut cap = at_core(copy, "sub-carol-core");
        cap.step_up = StepUpProof::TestSupport;
        copy.capability_for_account(cap, &theirs).unwrap()
    };
    let cap = session(&copy);
    copy.leave_application_with_id(&cap, &subject("carol"), &application(APP_A), leave_id(1))
        .unwrap();
    let cap = session(&copy);
    copy.close_departure(&cap, &theirs).unwrap();
    merge_people(&mut copy, DECLARED, "carol", &[]);

    let cap = confirms_unlink(&copy, &declared);
    assert_eq!(
        refuses_unlink(&mut copy, &cap, &declared),
        unlink_refused(UnlinkRefusal::Merged)
    );
    // A start does not fail over it. The unlink waits for the split.
    copy.apply_listed_links(&policy(), &entry).unwrap();
    waits(&copy, &declared);
    split_again(&mut copy);
    went_back(&copy, &declared);
}

/// `who` comes back by a completed return with a new RataHQ sign-in and with `accounts`.
fn comes_back(
    register: &mut IdentityRegister,
    who: &str,
    accounts: &BTreeSet<MembershipId>,
) -> Result<(), IdentityError> {
    let (person, new) = (subject(who), format!("sub-{who}-new"));
    let request = register.return_commitment(&core_login(register, CORE, &new), NOW)?;
    let id = crate::ReturnId::new(format!("return-{who}")).unwrap();
    let check = Some(crate::account_return::PersonCheck::KnownInPerson);
    register.approve_return(
        &other_adjudicator(),
        crate::account_return::ReturnApproval {
            return_id: &id,
            subject: &person,
            request: &request,
            confirmed_request: &request,
            memberships: accounts,
            superseded: &BTreeSet::new(),
            lifted: &BTreeSet::new(),
            contact: crate::account_return::ReturnContact::ApplicationRecord,
            proposer: &crate::domain::ActorRef::new("adjudicator-third").unwrap(),
            proposer_reason_class: "lost-access",
            proposer_check: check,
            approver_check: check,
            overrules: None,
        },
        "person-checked",
        NOW,
    )?;
    register.tell_of_return(&adjudicator(), &person, &id, NOW)?;
    let now = NOW + crate::account_return::RETURN_WAIT_SECONDS;
    let login = core_login_at(register, CORE, &new, now);
    register.complete_return(login, now).map(|_| ())
}

/// Alice linked an account, came back by a return, which closed every sign-in she had, and then
/// unlinked it. The product's sign-in stays closed there, also on a copy from before the return,
/// or from before the link, where it still works.
#[test]
fn a_sign_in_that_a_return_closed_stays_closed_on_every_copy() {
    let (mut register, declared) = before_link();
    let mut copies = vec![register.clone()];
    let cap = ready_to_link(&mut register, alice, &declared);
    accept(&mut register, &cap, &declared).unwrap();
    copies.push(register.clone());
    register
        .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
        .unwrap();
    copies.push(register.clone());
    let accounts = BTreeSet::from([declared.clone()]);
    let later = NOW + crate::account_return::RETURN_WAIT_SECONDS;
    let confirms = |register: &IdentityRegister| {
        let login = core_login_at(register, CORE, "sub-alice-new", later);
        let mut cap = register.login_session_capability(login, later).unwrap();
        cap.step_up = StepUpProof::TestSupport;
        cap
    };
    let unlinks = |register: &mut IdentityRegister| {
        let cap = confirms(register);
        register.unlink_account(&cap, &declared, later).unwrap();
    };
    comes_back(&mut register, "alice", &accounts).unwrap();
    copies.push(register.clone());
    unlinks(&mut register);
    assert!(product_session(&register, "sub-declared").is_err());

    // Also where the account was linked and unlinked once more since.
    let first = entry_of(&register, &declared, 2);
    let cap = confirms(&register);
    register
        .enroll_recovery_codes(&cap, &codes(9), later)
        .unwrap();
    accept(&mut register, &cap, &declared).unwrap();
    unlinks(&mut register);
    let second = entry_of(&register, &declared, 4);
    for (at, copy) in copies.iter().enumerate() {
        for entry in [&first, &second] {
            let mut copy = copy.clone();
            let listed = BTreeMap::from([(declared.clone(), entry.clone())]);
            copy.apply_listed_links(&policy(), &listed).unwrap();
            copy = rows_roundtrip(&copy);
            assert!(
                product_session(&copy, "sub-declared").is_err(),
                "a copy from point {at}, turn {}",
                entry.turn
            );
            let row = copy.membership(&declared).unwrap();
            assert_eq!(row.subject, subject(DECLARED));
            assert_eq!(copy.waiting_unlinks().count(), 0);
            let once = copy.clone();
            copy.apply_listed_links(&policy(), &listed).unwrap();
            assert_whole_state_eq(&copy, &once);
        }
    }
}

/// The unlink waits for the repeated split, and the list has closed the access of the person it
/// goes back to. They hold nothing until then, and a return still brings them back.
#[test]
fn a_person_whose_only_account_waits_for_its_unlink_can_come_back() {
    let (mut register, declared) = linked();
    let other = declared_too(&mut register);
    let_in_by_invitation(&mut register, &other, APP_A, "sub-other");
    merge_people(&mut register, "alice", OTHER, &[]);
    let copy = register.clone();
    split_again(&mut register);
    unlink(&mut register, &declared);
    register
        .record_compromise(&adjudicator(), &subject(DECLARED), "account-takeover")
        .unwrap();
    let closed = register.closed_with(&subject(DECLARED)).remove(0);
    let entry = entry_of(&register, &declared, 2);

    register.register = copy;
    let mut copy = register;
    copy.apply_listed_links(&policy(), &BTreeMap::from([(declared.clone(), entry)]))
        .unwrap();
    // No adjudicator approves for alice what is not hers any more.
    assert!(
        !copy
            .returnable_memberships(&subject("alice"))
            .iter()
            .any(|row| row.membership == declared)
    );
    let mut hers = copy.clone();
    hers.record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
        .unwrap();
    let named = BTreeSet::from([declared.clone()]);
    assert!(matches!(
        comes_back(&mut hers, "alice", &named),
        Err(IdentityError::ReturnRefused {
            refusal: crate::account_return::ReturnRefusal::MembershipNotEligible
        })
    ));
    comes_back(&mut hers, "alice", &BTreeSet::new()).unwrap();
    copy.close_listed_access(&policy(), &closed, &BTreeSet::new(), NOW)
        .unwrap();
    split_again(&mut copy);
    assert_eq!(copy.waiting_unlinks().count(), 1);
    comes_back(&mut copy, DECLARED, &BTreeSet::new()).unwrap();
    assert_eq!(copy.waiting_unlinks().count(), 0);
    let row = copy.membership(&declared).unwrap();
    assert_eq!(row.subject, subject(DECLARED));
    assert!(product_session(&copy, "sub-declared").is_err());
    rows_roundtrip(&copy);
}

/// The product's sign-in `by` opens an account and adds `sub` to it.
fn adds_sign_in(register: &mut IdentityRegister, by: &str, sub: &str) -> BindingId {
    let mut cap = product_session(register, by).unwrap();
    cap.step_up = StepUpProof::TestSupport;
    let login = fresh_login(register, APP_A, sub);
    let who = cap.subject().clone();
    register
        .link_binding_from_login(&cap, &who, login, NOW)
        .unwrap()
}

/// Start each copy with `entry` and see that `sub` does not open the account there.
fn stays_closed_on(copies: &[IdentityRegister], entry: &ListedLink, id: &MembershipId, sub: &str) {
    for (at, copy) in copies.iter().enumerate() {
        let mut copy = copy.clone();
        let listed = BTreeMap::from([(id.clone(), entry.clone())]);
        copy.apply_listed_links(&policy(), &listed).unwrap();
        copy = rows_roundtrip(&copy);
        let opens = product_session(&copy, sub).ok();
        assert_ne!(
            opens.as_ref().and_then(|cap| cap.membership()),
            Some(id),
            "{sub} on a copy from point {at}"
        );
        assert_eq!(copy.membership(id).unwrap().subject, subject(DECLARED));
        assert_eq!(copy.waiting_unlinks().count(), 0);
    }
}

/// The unlink did not open the sign-in, because somebody used it for another account by then. No
/// older copy opens it either, whether or not that other use has ended since.
#[test]
fn a_sign_in_that_somebody_used_since_stays_closed_on_every_copy() {
    for ends in [false, true] {
        let (mut register, declared) = before_link();
        let other = declared_too(&mut register);
        let mut copies = vec![register.clone()];
        let cap = ready_to_link(&mut register, alice, &declared);
        accept(&mut register, &cap, &declared).unwrap();
        copies.push(register.clone());
        let theirs = let_in_by_invitation(&mut register, &other, APP_A, "sub-declared");
        if ends {
            let ending = BindingTransition::Revoke;
            register
                .transition_binding(&adjudicator(), &theirs, ending, "sign-in-ended")
                .unwrap();
        }
        copies.push(register.clone());
        unlink(&mut register, &declared);
        let entry = entry_of(&register, &declared, 2);
        stays_closed_on(&copies, &entry, &declared, "sub-declared");
    }
}

/// A copy from before the link repeated its end. Its person linked the account there anew and
/// unlinked it, which did not open the product's sign-in. An older copy does not open it either.
#[test]
fn a_sign_in_that_an_unlink_on_a_copy_left_closed_stays_closed() {
    let (mut copy, declared) = before_link();
    let before = copy.clone();
    copy.apply_listed_links(&policy(), &only_link(&before, &declared))
        .unwrap();
    let cap = ready_to_link(&mut copy, alice, &declared);
    accept(&mut copy, &cap, &declared).unwrap();
    unlink(&mut copy, &declared);
    assert!(product_session(&copy, "sub-declared").is_err());
    let entry = entry_of(&copy, &declared, 3);
    stays_closed_on(&[before], &entry, &declared, "sub-declared");
}

/// A sign-in that an unlink left closed came back to the account later. A new link ends it and
/// the next unlink opens it, like any other.
#[test]
fn a_sign_in_that_came_back_to_the_account_opens_it_after_the_next_unlink() {
    let (mut register, declared) = before_link();
    adds_sign_in(&mut register, "sub-declared", "sub-second");
    let other = declared_too(&mut register);
    let cap = ready_to_link(&mut register, alice, &declared);
    accept(&mut register, &cap, &declared).unwrap();
    let theirs = let_in_by_invitation(&mut register, &other, APP_A, "sub-second");
    unlink(&mut register, &declared);
    let ending = BindingTransition::Revoke;
    register
        .transition_binding(&adjudicator(), &theirs, ending, "sign-in-ended")
        .unwrap();
    assert!(product_session(&register, "sub-second").is_err());
    adds_sign_in(&mut register, "sub-declared", "sub-second");

    let cap = ready_to_link(&mut register, alice, &declared);
    accept(&mut register, &cap, &declared).unwrap();
    assert!(product_session(&register, "sub-second").is_err());
    unlink(&mut register, &declared);
    for sub in ["sub-declared", "sub-second"] {
        let session = product_session(&register, sub).unwrap();
        assert_eq!(session.membership(), Some(&declared), "{sub}");
    }
}
