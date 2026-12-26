//! The commands about linked accounts in the generated orders. Which account carries a linked one
//! is this test's own record of what merges and splits did, not the register's answer.

use pretty_assertions::assert_eq;

use super::*;
use crate::{LinkedAccountChoice, domain::MembershipClaimState};

/// One account of the product that a merge or a split made of another.
#[derive(Clone)]
pub(super) struct Carried {
    from: MembershipId,
    to: MembershipId,
    /// Only while this merge joins the two people.
    while_merged: Option<usize>,
    /// The merge opened it for the person who stays.
    opened: bool,
}

/// What a merge will be compared with.
pub(super) struct Before {
    working: Vec<(BindingId, SubjectId)>,
    accounts: BTreeSet<MembershipId>,
}

impl World {
    /// The starts of the orders about linking.
    pub(super) fn linking_starts() -> Vec<Self> {
        let mut starts = Vec::new();
        let mut from = |story: &dyn Fn(&mut Self)| {
            let mut world = Self::new();
            world.linking = true;
            story(&mut world);
            world.check();
            starts.push(world);
        };
        let eve = |world: &mut Self| {
            let declared = world.declare(true).unwrap();
            let at = (CORE, "eve".to_owned());
            world.accounts.insert("eve".to_owned());
            world.sign_up_with(&mut Dice(0), &[at]).unwrap();
            world.observe();
            let eve = world.holder_of(&(CORE, "eve".to_owned()));
            (eve, declared)
        };
        from(&|_| ());
        from(&|world| {
            let (eve, declared) = eve(world);
            assert_eq!(world.link(&eve, &declared), Ok("link"));
        });
        // Two people who can each link an account at any time.
        from(&|world| {
            eve(world);
            world.declare(true).unwrap();
            world.accounts.insert("zoe".to_owned());
            let at = (CORE, "zoe".to_owned());
            world.sign_up_with(&mut Dice(0), &[at]).unwrap();
        });
        // The linked account goes to somebody who has none there, or to somebody who does. For
        // some, the split will not say whose anything is, or it ran already.
        for (into, unclear, split) in [
            ("alias", false, false),
            ("alice", false, false),
            ("alice", true, false),
            ("zoe", false, false),
            ("zoe", true, false),
            ("zoe", true, true),
        ] {
            from(&|world| {
                let (eve, declared) = eve(world);
                world.link(&eve, &declared).unwrap();
                let into = if into == "zoe" {
                    world.accounts.insert("zoe".to_owned());
                    let at = (CORE, "zoe".to_owned());
                    world
                        .sign_up_with(&mut Dice(0), std::slice::from_ref(&at))
                        .unwrap();
                    world.observe();
                    world.holder_of(&at)
                } else {
                    subject(into)
                };
                world.merge_with(&mut Dice(0), &[eve], into, false).unwrap();
                if unclear {
                    let assignments = &mut world.merges[0].split.assignments;
                    for to in assignments.values_mut() {
                        *to = SplitAssignment::Ambiguous;
                    }
                }
                if split {
                    world.repair(0).unwrap();
                }
            });
        }
        // The same merge was undone, and she came back to RataHQ: what the split gave her in place
        // of the linked account is another one, and she can unlink it.
        from(&|world| {
            let (eve, declared) = eve(world);
            world.link(&eve, &declared).unwrap();
            world.accounts.insert("zoe".to_owned());
            let at = (CORE, "zoe".to_owned());
            let signs_up = std::slice::from_ref(&at);
            world.sign_up_with(&mut Dice(0), signs_up).unwrap();
            world.observe();
            let into = world.holder_of(&at);
            world
                .merge_with(&mut Dice(0), std::slice::from_ref(&eve), into, false)
                .unwrap();
            world.repair(0).unwrap();
            world.approve(&eve, true, true).unwrap();
            world.now += 4 * DAY;
            world.complete(&eve).unwrap();
            assert_eq!(world.reached(MembershipState::Active).len(), 1);
        });
        // Eve, who linked an account, was merged into alice, who has two passkeys. In the other
        // order alice linked, and it is eve who uses the product.
        for alice_linked in [false, true] {
            from(&|world| {
                let (at, alice) = ((CORE, "alice".to_owned()), subject("alice"));
                let (eve, declared) = eve(world);
                if alice_linked {
                    world.leave(&(APP_A, "alice".to_owned()), &alice).unwrap();
                    let own = world.product_of(&alice);
                    let cap = world
                        .stepped(&(APP_A, "alice".to_owned()), StepUpAction::Leave)
                        .unwrap();
                    world.register.close_departure(&cap, &own).unwrap();
                    world.link(&alice, &declared).unwrap();
                    world.join(&eve).unwrap();
                } else {
                    world.link(&eve, &declared).unwrap();
                }
                world.observe();
                world.add_key(&at, None).unwrap();
                world.add_key(&at, Some(1)).unwrap();
                world.now += 4 * DAY;
                world
                    .merge_with(&mut Dice(0), &[eve], alice, false)
                    .unwrap();
            });
        }
        starts
    }

    fn holder_of(&self, at: &SignIn) -> SubjectId {
        self.session(at).unwrap().subject.clone()
    }

    /// One command about a linked account, or one that could reach it.
    pub(super) fn link_step(&mut self, dice: &mut Dice) -> Result<&'static str, IdentityError> {
        let accounts: Vec<_> = self
            .register
            .memberships
            .sorted_iter()
            .map(|(_, row)| row)
            .filter(|row| row.application == application(APP_A) && row.state.is_pair_reserving())
            .map(|row| (row.membership_id.clone(), row.state))
            .collect();
        // The ones that a command could succeed on come up more often.
        let open: Vec<_> = accounts
            .iter()
            .filter(|(id, _)| {
                self.register.membership_claim_state(id) == Some(MembershipClaimState::Unclaimed)
            })
            .cloned()
            .collect();
        match dice.below(22) {
            20 | 21 => self.use_elsewhere(dice),
            8..=10 => self.passkey_step(dice),
            11..=13 => self.unlink_step(dice),
            14 | 15 => self.leave_linked_step(dice),
            0 | 16 => {
                let invited = dice.one_in(2);
                self.declare(invited).map(|_| "declared")
            }
            1..=3 | 17..=19 => {
                let mut people: Vec<_> = self
                    .sessions()
                    .into_iter()
                    .filter(|(at, _, class)| {
                        at.0 == CORE && *class == SubjectSessionClass::Ordinary
                    })
                    .map(|(_, who, _)| who)
                    .collect();
                if !dice.one_in(4) {
                    people.retain(|who| {
                        self.register
                            .pair_reserving_membership(who, &application(APP_A))
                            .is_none()
                    });
                    if people.is_empty() {
                        let sub = self.fresh("linker");
                        self.accounts.insert(sub.clone());
                        return self.sign_up_with(dice, &[(CORE, sub)]);
                    }
                }
                let from = if dice.one_in(3) { &accounts } else { &open };
                let (Some(who), Some((account, _))) = (dice.pick(&people), dice.pick(from)) else {
                    return Ok("nothing");
                };
                self.link(&who, &account)
            }
            4 | 5 => {
                let empty: Vec<_> = accounts
                    .iter()
                    .filter(|(id, _)| {
                        let mut sign_ins = self.register.provider_bindings_of(id);
                        !sign_ins.any(|row| row.state == BindingState::Active)
                    })
                    .cloned()
                    .collect();
                let from = if dice.one_in(3) { &accounts } else { &empty };
                let Some((account, _)) = dice.pick(from) else {
                    return Ok("nothing");
                };
                let sub = self.fresh("invited");
                self.accounts.insert(sub.clone());
                self.invite_to(&account, &(APP_A, sub))
            }
            6 => {
                let suspended: Vec<_> = accounts
                    .into_iter()
                    .filter(|(_, state)| *state == MembershipState::Suspended)
                    .map(|(id, _)| id)
                    .collect();
                let Some(account) = dice.pick(&suspended) else {
                    return Ok("nothing");
                };
                self.trace.push(format!("reactivate {account:?}"));
                let unclear = self.unclear.contains(&account);
                let role = if unclear { adjudicator() } else { policy() };
                self.register.transition_membership(
                    &role,
                    &account,
                    MembershipTransition::Reactivate,
                    "settled",
                )?;
                self.held.remove(&account);
                Ok(if unclear {
                    "settled an unclear account"
                } else {
                    "reactivated"
                })
            }
            _ => self.split(dice),
        }
    }

    /// Somebody signs up at the product with a sign-in that a link ended.
    fn use_elsewhere(&mut self, dice: &mut Dice) -> Result<&'static str, IdentityError> {
        let working = self.product_sessions();
        let ended: Vec<_> = self
            .before_link
            .values()
            .flat_map(|(_, opened)| opened)
            .filter(|at| !working.contains_key(*at))
            .cloned()
            .collect();
        Ok(match self.sign_up_with(dice, &ended)? {
            "sign-up" => "used an ended sign-in for a new account",
            nothing => nothing,
        })
    }

    /// The product declares an account. If `invited`, somebody comes in to it through the product.
    fn declare(&mut self, invited: bool) -> Result<MembershipId, IdentityError> {
        let sub = self.fresh("declared");
        self.trace.push(format!("{sub} is declared"));
        let who = subject(&format!("enr-{:032x}", self.count));
        let workload = test_bootstrap().grant_enrolment(
            tenant_one(),
            application(APP_A),
            ActorRef::new(TEST_ACTOR_REF).unwrap(),
            EnrolmentOrigin::Workload,
        );
        let account = self
            .register
            .enrol_application_account(
                &workload,
                ApplicationUserId::new(&sub).unwrap(),
                who,
                epoch(&format!("epoch-{sub}")),
            )?
            .membership
            .unwrap();
        self.accounts.insert(sub.clone());
        if invited {
            self.invite_to(&account, &(APP_A, sub))?;
        }
        Ok(account)
    }

    fn invite_to(
        &mut self,
        account: &MembershipId,
        at: &SignIn,
    ) -> Result<&'static str, IdentityError> {
        self.trace.push(format!("invite {at:?} to {account:?}"));
        self.count += 1;
        let secret = secret(self.count as u8);
        self.register
            .issue_invitation(&provisioner(), account, &secret, self.now)?;
        let login = login(&self.register, at, self.now);
        self.register
            .redeem_invitation(&secret.expose_once(), login, self.now)?;
        assert!(
            !self.carries(account),
            "an invitation opens {account:?}, which carries a linked account: {:#?}",
            self.trace
        );
        Ok("invited")
    }

    fn link(
        &mut self,
        who: &SubjectId,
        account: &MembershipId,
    ) -> Result<&'static str, IdentityError> {
        self.trace.push(format!("{who:?} links {account:?}"));
        let at = self
            .sessions()
            .into_iter()
            .find(|(at, of, _)| of == who && at.0 == CORE)
            .map(|(at, ..)| at)
            .unwrap();
        let from = self.holder(account);
        let opened: BTreeSet<_> = self.opening(account).into_iter().collect();
        let carried = self.carries(account);
        let cap = self.session(&at).unwrap();
        let mut cap = self.register.test_confirmed_to_link(cap, self.now)?;
        let key = self.confirms_with_key(&mut cap, StepUpAction::LinkAccount, account);
        self.count += 1;
        let ceremony = format!("ceremony-{}", self.count);
        self.register
            .claim_unclaimed_membership(&cap, account, &ceremony, self.now)?;
        assert!(
            !carried,
            "{who:?} links {account:?}, which carries a linked account: {:#?}",
            self.trace
        );
        if let Some(key) = key {
            assert!(
                !self.is_leaving(who, key),
                "{who:?} links {account:?} with passkey {key}, which is being removed: {:#?}",
                self.trace
            );
        }
        self.marked.insert(account.clone());
        self.linked.insert(who.clone());
        // Nothing that anybody lost before is theirs to have back.
        let mine = self.joined(who);
        let register = &self.register;
        self.lost.retain(|sign_in| {
            let row = register.binding(sign_in).unwrap();
            !mine.contains(&register.membership(&row.membership_id).unwrap().subject)
        });
        self.before_link
            .insert(account.clone(), (from.clone(), opened));
        self.names.insert(from);
        self.forget_names();
        Ok("link")
    }

    /// The sign-ins of the product that open `account`.
    fn opening(&self, account: &MembershipId) -> Vec<SignIn> {
        self.sign_ins()
            .into_iter()
            .filter(|at| at.0 == APP_A)
            .filter(|at| {
                self.session(at)
                    .is_some_and(|cap| cap.membership() == Some(account))
            })
            .collect()
    }

    /// The linked account that `account` is or carries on, for the person who has it now.
    fn first_linked(&self, account: &MembershipId) -> Option<MembershipId> {
        let (mut open, mut seen) = (vec![account], BTreeSet::new());
        while let Some(at) = open.pop().filter(|at| seen.insert(*at)) {
            if self.before_link.contains_key(at) {
                return Some(at.clone());
            }
            let from = self.passed_on.iter().filter(|step| &step.to == at);
            open.extend(from.map(|step| &step.from));
        }
        None
    }

    /// The linked accounts that a RataHQ session reaches, with one such session.
    fn reached(&self, state: MembershipState) -> Vec<(SignIn, SubjectId, MembershipId)> {
        self.sessions()
            .into_iter()
            .filter(|(at, _, class)| at.0 == CORE && *class == SubjectSessionClass::Ordinary)
            .flat_map(|(at, who, _)| {
                self.register
                    .memberships_of(&who)
                    .filter(|row| row.application == application(APP_A) && row.state == state)
                    .filter(|row| self.carries(&row.membership_id))
                    .map(|row| (at.clone(), who.clone(), row.membership_id.clone()))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn unlink_step(&mut self, dice: &mut Dice) -> Result<&'static str, IdentityError> {
        let Some((at, who, account)) = dice.pick(&self.reached(MembershipState::Active)) else {
            return Ok("nothing");
        };
        self.trace.push(format!("{who:?} unlinks {account:?}"));
        let mut cap = self.session(&at).unwrap();
        cap.step_up = StepUpProof::TestSupport;
        let key = self.confirms_with_key(&mut cap, StepUpAction::UnlinkAccount, &account);
        let worked = self.product_sessions();
        self.register.unlink_account(&cap, &account, self.now)?;
        assert!(
            key.is_none_or(|key| !self.is_leaving(&who, key)),
            "{who:?} unlinks with a passkey that is being removed: {:#?}",
            self.trace
        );
        self.unlinked(&who, &account, &worked);
        Ok("unlinked an account")
    }

    fn product_sessions(&self) -> BTreeMap<SignIn, MembershipId> {
        self.sign_ins()
            .into_iter()
            .filter(|at| at.0 == APP_A)
            .filter_map(|at| {
                let on = self.session(&at)?.membership()?.clone();
                Some((at, on))
            })
            .collect()
    }

    /// `who` unlinked `account`; `worked` are the product's sign-ins from before. It is again what
    /// it was before the link, and no other sign-in changed.
    fn unlinked(
        &mut self,
        who: &SubjectId,
        account: &MembershipId,
        worked: &BTreeMap<SignIn, MembershipId>,
    ) {
        let first = self.first_linked(account);
        let (person, opened) = first
            .as_ref()
            .and_then(|first| self.before_link.get(first).cloned())
            .unwrap_or_else(|| panic!("nobody linked {account:?}: {:#?}", self.trace));
        assert_eq!(self.holder(account), person, "{:#?}", self.trace);
        let now = self.product_sessions();
        for (at, on) in &now {
            let back = on == account && opened.contains(at) && !worked.contains_key(at);
            assert!(
                back || worked.get(at) == Some(on),
                "{at:?} opens {on:?} since {account:?} was unlinked: {:#?}",
                self.trace
            );
        }
        for at in worked.keys() {
            assert!(now.contains_key(at), "{at:?} ended: {:#?}", self.trace);
        }
        for at in opened.iter().filter(|at| now.get(*at) != Some(account)) {
            let key = login(&self.register, at, self.now).principal;
            let key = BindingKey::ExternalPrincipal(key);
            let held = key.canonical();
            let since = self.register.indexes.bindings_with_key(&held);
            let since = since.max().unwrap();
            // A return closes what was there before it, also what the link had ended.
            let returned = [who, &person].into_iter().any(|who| {
                self.closed.contains_key(who) && self.register.closed_by_return(who, &key)
            });
            let taken = &self.register.binding(since).unwrap().membership_id != account;
            assert!(
                returned || taken,
                "{at:?} does not open {account:?} again: {:#?}",
                self.trace
            );
            let why = if returned {
                SHUT_BY_RETURN
            } else {
                SHUT_BY_USE
            };
            let ids = std::iter::once(account).chain(&first);
            self.shut
                .extend(ids.map(|id| ((at.clone(), id.clone()), why)));
        }
        self.marked.remove(account);
        self.passed_on.retain(|step| &step.to != account);
        self.before_link.remove(account);
        self.linked.remove(who);
        self.names.remove(&person);
    }

    /// Leave a linked account from the RataHQ session, or finish that.
    fn leave_linked_step(&mut self, dice: &mut Dice) -> Result<&'static str, IdentityError> {
        let mut from = self.reached(MembershipState::Leaving);
        if from.is_empty() || dice.one_in(3) {
            from = self.reached(MembershipState::Active);
        }
        let Some((at, who, account)) = dice.pick(&from) else {
            return Ok("nothing");
        };
        self.trace
            .push(format!("{who:?} leaves the linked {account:?}"));
        let mut cap = self.session(&at).unwrap();
        cap.step_up = StepUpProof::TestSupport;
        let cap = self.register.capability_for_account(cap, &account)?;
        if cap.class() == SubjectSessionClass::Departure {
            self.register.close_departure(&cap, &account)?;
            return Ok("finished the leave of a linked account");
        }
        let id = self.leave_id();
        self.register
            .leave_application_with_id(&cap, &who, &application(APP_A), id)?;
        Ok("left a linked account")
    }

    pub(super) fn leave_id(&mut self) -> DepartureId {
        self.count += 1;
        DepartureId::for_test([self.count as u8; 32])
    }

    pub(super) fn to_decide(&self, who: &SubjectId) -> Vec<MembershipId> {
        let open = self.register.accounts_to_decide(who);
        open.into_iter()
            .map(|row| row.membership_id.clone())
            .collect()
    }

    /// Leave RataHQ with a decision for each linked account; without one it is refused.
    pub(super) fn decides(
        &mut self,
        dice: &mut Dice,
        cap: &mut SubjectCapability,
        id: DepartureId,
    ) -> Result<(), IdentityError> {
        let who = cap.subject().clone();
        let undecided = self.register.clone().leave_ratahq(
            cap,
            BTreeMap::new(),
            DepartureId::for_test([0xfe; 32]),
            self.now,
        );
        assert_eq!(
            undecided.err(),
            Some(IdentityError::LinkedAccountsUndecided),
            "{:#?}",
            self.trace
        );
        let has_left = cap.class() == SubjectSessionClass::Departure;
        let mut choices = BTreeMap::new();
        for account in self.to_decide(&who) {
            let choice = if has_left || dice.one_in(2) {
                LinkedAccountChoice::Leave
            } else {
                LinkedAccountChoice::Unlink
            };
            self.trace.push(format!("{who:?}: {choice:?} {account:?}"));
            choices.insert(account, (choice, self.leave_id()));
        }
        let unlinked: Vec<_> = choices
            .iter()
            .filter(|(_, (choice, _))| *choice == LinkedAccountChoice::Unlink)
            .map(|(account, _)| account.clone())
            .collect();
        if !unlinked.is_empty() {
            cap.step_up = StepUpProof::TestSupport;
        }
        let worked = self.product_sessions();
        self.register.leave_ratahq(cap, choices, id, self.now)?;
        for account in unlinked {
            self.unlinked(&who, &account, &worked);
        }
        Ok(())
    }

    /// Whoever finishes to leave RataHQ decides first about what a merge brought them since.
    pub(super) fn decides_before_the_end(
        &mut self,
        dice: &mut Dice,
        cap: &mut SubjectCapability,
    ) -> Result<(), IdentityError> {
        let own = cap.membership().unwrap();
        if cap.class() != SubjectSessionClass::Departure
            || self.register.membership(own).unwrap().application != application(CORE)
            || self.to_decide(cap.subject()).is_empty()
        {
            return Ok(());
        }
        assert_eq!(
            self.register.clone().close_departure(cap, own).err(),
            Some(IdentityError::LinkedAccountsUndecided),
            "{:#?}",
            self.trace
        );
        let id = self.leave_id();
        self.decides(dice, cap, id)
    }

    /// After somebody left RataHQ no account of theirs is open that nobody opens.
    pub(super) fn leaves_nothing_shut(&self, cap: &SubjectCapability) {
        let own = self.register.membership(cap.membership().unwrap()).unwrap();
        if own.application != application(CORE) {
            return;
        }
        for row in self.register.memberships_of(&own.subject) {
            assert!(
                !row.state.is_pair_reserving() || !self.linked_there(&own.subject),
                "nobody opens {:?} any more: {:#?}",
                row.membership_id,
                self.trace
            );
        }
    }

    /// Whom the product declared was only a name for the one who linked the account. Once they
    /// hold nothing else, which a merge could have brought them, they are nobody.
    fn forget_names(&mut self) {
        for name in &self.names {
            let mut accounts = self.register.memberships_of(name);
            if !accounts.any(|row| row.state.is_pair_reserving()) {
                self.signed.remove(name);
            }
        }
    }

    /// Whether a linked account is in `account`, by what merges and splits made of it.
    pub(super) fn carries(&self, account: &MembershipId) -> bool {
        self.marked.contains(account)
            || self.passed_on.iter().any(|step| {
                &step.to == account
                    && step.while_merged.is_none_or(|merge| {
                        !self.merges[merge].repaired
                            && !self.merges[merge].listed
                            && !self.mistaken.contains(&step.from)
                    })
                    && self.carries(&step.from)
            })
    }

    /// `account` and what merges opened for it. What a split gave back is somebody's own again.
    fn made_of(&self, account: &MembershipId) -> BTreeSet<MembershipId> {
        let mut made = BTreeSet::from([account.clone()]);
        for step in &self.passed_on {
            if step.opened && made.contains(&step.from) {
                made.insert(step.to.clone());
            }
        }
        made
    }

    /// `who` and everybody whom a merge joins to them that nobody knows as undone.
    fn joined(&self, who: &SubjectId) -> BTreeSet<SubjectId> {
        let mut all = BTreeSet::from([who.clone()]);
        loop {
            let before = all.len();
            for merge in &self.merges {
                if !merge.repaired && !merge.listed && all.contains(&merge.continuing) {
                    all.insert(merge.duplicate.clone());
                }
            }
            if all.len() == before {
                return all;
            }
        }
    }

    /// Whether `who`, or somebody whom a merge joins to them, linked an account there, or held
    /// one that carries a linked one, or may do so. Not what a merge opened by mistake, once its
    /// split gave that to somebody else.
    pub(super) fn linked_there(&self, who: &SubjectId) -> bool {
        let joined = self.joined(who);
        !joined.is_disjoint(&self.linked)
            || joined
                .iter()
                .flat_map(|who| self.register.memberships_of(who))
                .map(|row| &row.membership_id)
                .any(|id| self.carries(id) && !self.mistaken.contains(id))
    }

    /// Before a merge or a split.
    pub(super) fn before(&self) -> Before {
        let rows = self.register.memberships.sorted_iter().map(|(_, row)| row);
        Before {
            working: self
                .register
                .bindings
                .sorted_iter()
                .map(|(_, row)| row)
                .filter(|row| row.state == BindingState::Active && !is_account_name(row))
                .filter(|row| {
                    self.register
                        .membership(&row.membership_id)
                        .unwrap()
                        .application
                        == application(APP_A)
                })
                .map(|row| (row.binding_id.clone(), self.holder(&row.membership_id)))
                .collect(),
            accounts: rows.map(|row| row.membership_id.clone()).collect(),
        }
    }

    /// The last merge was carried out.
    pub(super) fn merged(&mut self, before: &Before) {
        let at = self.merges.len() - 1;
        let merge = &self.merges[at];
        let record = self
            .register
            .merge_record(&merge.split.merge_case)
            .unwrap()
            .clone();
        for row in record.memberships {
            if row.application != application(APP_A) {
                continue;
            }
            let (to, while_merged) = match row.outcome {
                MergeMembershipOutcome::RemainedCurrent => continue,
                MergeMembershipOutcome::SupersededWithSuccessor {
                    successor_membership,
                } => (successor_membership, None),
                MergeMembershipOutcome::SupersededIntoExisting {
                    continuing_membership,
                } => (continuing_membership, Some(at)),
            };
            self.passed_on.push(Carried {
                from: row.origin_membership,
                to,
                while_merged,
                opened: while_merged.is_none(),
            });
        }
        // The merge itself takes nothing from the person who stays, except for the other's link.
        let continuing = self.merges[at].continuing.clone();
        if self.linked_there(&self.merges[at].duplicate) {
            for (sign_in, who) in &before.working {
                if *who == continuing
                    && self.register.binding(sign_in).unwrap().state != BindingState::Active
                    && !self.closes(sign_in, &self.joined(&continuing))
                {
                    self.lost.insert(sign_in.clone());
                }
            }
        }
    }

    /// Whether a completed return closed that sign-in for one of `people`.
    fn closes(&self, sign_in: &BindingId, people: &BTreeSet<SubjectId>) -> bool {
        let row = self.register.binding(sign_in).unwrap();
        people
            .iter()
            .any(|who| self.register.closed_by_return(who, &row.key))
    }

    /// The merge `at` was split.
    pub(super) fn separated(&mut self, at: usize, before: &Before) {
        let merge = self.merges[at].clone();
        let record = self
            .register
            .merge_record(&merge.split.merge_case)
            .unwrap()
            .clone();
        // While it stood, both people had what either of them had.
        self.merges[at].repaired = false;
        self.merges[at].listed = false;
        let either = record
            .memberships
            .iter()
            .filter(|row| row.application == application(APP_A))
            .any(|row| self.carries(&row.origin_membership))
            || self.linked_there(&merge.continuing);
        self.merges[at].repaired = true;
        self.merges[at].listed = merge.listed;
        // What the merge had moved was never the continuing person's own.
        for moved in &record.bindings {
            if let MergeBindingOutcome::Rebound { new_binding } = &moved.outcome {
                self.lost.remove(new_binding);
            }
        }
        for row in &record.memberships {
            if row.application != application(APP_A) {
                continue;
            }
            let unclear =
                merge.split.assignments[&row.origin_membership] == SplitAssignment::Ambiguous;
            if !unclear
                && let MergeMembershipOutcome::SupersededWithSuccessor {
                    successor_membership,
                } = &row.outcome
            {
                // With what a later merge made of it, for whomever.
                self.mistaken.extend(self.made_of(successor_membership));
                // Nor is that theirs which the split of a later merge gave somebody of it.
                while let Some(to) = self.passed_on.iter().find_map(|step| {
                    let more = !step.opened
                        && step.while_merged.is_none()
                        && self.mistaken.contains(&step.from)
                        && !self.mistaken.contains(&step.to)
                        && self.holder(&step.to) != row.origin_subject;
                    more.then(|| step.to.clone())
                }) {
                    self.mistaken.extend(self.made_of(&to));
                }
            }
            if unclear {
                self.unclear.insert(row.origin_membership.clone());
                // What goes on is marked. One that ended in an account there already does not.
                let goes_on = match &row.outcome {
                    MergeMembershipOutcome::RemainedCurrent => Some(&row.origin_membership),
                    MergeMembershipOutcome::SupersededWithSuccessor {
                        successor_membership,
                    } => Some(successor_membership),
                    MergeMembershipOutcome::SupersededIntoExisting { .. } => None,
                };
                if let Some(goes_on) = goes_on {
                    self.unclear.insert(goes_on.clone());
                    if either {
                        self.marked.insert(goes_on.clone());
                    }
                }
            }
            // What the split opened for whoever it separates goes on with their account.
            let opened = self
                .register
                .memberships_of(&row.origin_subject)
                .filter(|new| new.application == row.application)
                .find(|new| !before.accounts.contains(&new.membership_id));
            if let Some(new) = opened {
                self.passed_on.push(Carried {
                    from: row.origin_membership.clone(),
                    to: new.membership_id.clone(),
                    while_merged: None,
                    opened: false,
                });
            }
        }
        self.given_back();
        self.forget_names();
    }

    /// Whoever linked nothing has their own sign-in again once no linked person is joined to
    /// them, unless something else ended it since.
    fn given_back(&mut self) {
        for sign_in in self.lost.clone() {
            let row = self.register.binding(&sign_in).unwrap().clone();
            let account = self.register.membership(&row.membership_id).unwrap();
            if self.linked_there(&account.subject) || self.carries(&account.membership_id) {
                continue;
            }
            self.lost.remove(&sign_in);
            // Nobody could say whose account it is, or the account or the sign-in was ended.
            if account.state != MembershipState::Active
                || self.unclear.contains(&account.membership_id)
                || self.closes(&sign_in, &self.people(&account.subject))
            {
                continue;
            }
            // A leave that was cancelled gives it back under a new number.
            let key = row.key.canonical();
            let works = |id| {
                let now = self.register.binding(id).unwrap();
                now.membership_id == row.membership_id && now.state == BindingState::Active
            };
            assert!(
                self.register.indexes.bindings_with_key(&key).any(works),
                "{:?} linked nothing and does not get {:?} back: {:#?}",
                account.subject,
                row.key,
                self.trace
            );
            self.back += 1;
        }
    }

    /// Once a sign-in works again, a later split owes it to nobody: if it ends after that, its
    /// person or an adjudicator ended it.
    pub(super) fn forget_what_came_back(&mut self) {
        let register = &self.register;
        self.lost
            .retain(|id| register.binding(id).unwrap().state != BindingState::Active);
    }

    /// A decision about `who` or about `sign_in` itself ends what a split would give back.
    pub(super) fn decided_about(&mut self, who: &SubjectId, sign_in: Option<&BindingId>) {
        let register = &self.register;
        self.lost.retain(|lost| {
            let row = register.binding(lost).unwrap();
            let holder = &register.membership(&row.membership_id).unwrap().subject;
            holder != who || sign_in.is_some_and(|only| only != lost)
        });
    }

    /// No sign-in of the product opens a linked account or one that carries it, and the product
    /// permits itself nothing there. On any other account it still may.
    pub(super) fn check_links(&self, sessions: &[(SignIn, SubjectId, SubjectSessionClass)]) {
        for (at, who, class) in sessions.iter().filter(|(at, ..)| at.0 == APP_A) {
            let cap = self.session(at).unwrap();
            let account = cap.membership().unwrap();
            // Whoever began to leave another account of theirs there can still finish that.
            let leaves = *class == SubjectSessionClass::Departure;
            assert!(
                (leaves || !self.linked_there(who)) && !self.carries(account),
                "{at:?} of the product opens {account:?} of {who:?}, a linked one: {:#?}",
                self.trace
            );
        }
        for (id, row) in self.register.memberships.sorted_iter() {
            if row.application != application(APP_A) || row.state != MembershipState::Active {
                continue;
            }
            let ended = self.carries(id) || self.linked_there(&row.subject);
            // One that a merge opened was nobody's own, so it may stay closed for longer.
            let opened = self
                .passed_on
                .iter()
                .any(|step| step.opened && self.made_of(&step.to).contains(id));
            if opened && !ended {
                continue;
            }
            assert_eq!(
                self.register.check_application_permits(row).is_err(),
                ended,
                "the product and its permission on {id:?}: {:#?}",
                self.trace
            );
        }
    }
}

/// The generated orders find no command that leaves what the next start refuses. Should there be
/// one, it is refused, and `preflighted` proves here that it changed nothing. Each command here runs once as usual, and once for
/// somebody whose account has a claim that no link recorded.
#[test]
fn a_command_whose_result_the_next_start_would_refuse_changes_nothing() {
    type Command = fn(&mut World, &SubjectId) -> Result<(), IdentityError>;
    let second = |world: &mut World| {
        let at = (CORE, "eve".to_owned());
        world.accounts.insert("eve".to_owned());
        let signs_up = world.sign_up_with(&mut Dice(0), std::slice::from_ref(&at));
        assert_eq!(signs_up, Ok("sign-up"));
        world.observe();
        world.holder_of(&at)
    };
    let merge: Command = |world, who| {
        let others: Vec<_> = world.canonical().into_iter().collect();
        world
            .merge_with(&mut Dice(0), &others, who.clone(), false)
            .map(drop)
    };
    let split: Command = |world, _| world.repair(0).map(drop);
    let claim: Command = |world, who| {
        let declared = world.declare(true)?;
        world.link(who, &declared).map(drop)
    };
    let link: Command = |world, who| {
        let cap = world.stepped(&(CORE, "alice".to_owned()), StepUpAction::Link)?;
        let new = login(&world.register, &(CORE, "new".to_owned()), world.now);
        world
            .register
            .link_binding_from_login(&cap, who, new, world.now)
            .map(drop)
    };
    let comes_back: Command = |world, who| world.complete(who).map(drop);

    let alice = subject("alice");
    let plain = World::new();
    let mut merged = plain.clone();
    merge(&mut merged, &alice).unwrap();
    let mut with_eve = plain.clone();
    let eve = second(&mut with_eve);
    let mut returning = plain.clone();
    returning.compromise(&adjudicator(), &alice).unwrap();
    returning.approve(&alice, true, true).unwrap();
    returning.now += 4 * DAY;
    for (name, world, who, command) in [
        ("merge", &plain, &alice, merge),
        ("split", &merged, &alice, split),
        ("claim", &with_eve, &eve, claim),
        ("link", &plain, &alice, link),
        ("return", &returning, &alice, comes_back),
    ] {
        assert_eq!(command(&mut world.clone(), who), Ok(()), "{name}");
        let mut forged = world.clone();
        let account = forged
            .register
            .memberships_of(who)
            .find(|row| row.application == application(CORE))
            .unwrap()
            .membership_id
            .clone();
        let row = forged.register.memberships.get_mut(&account).unwrap();
        row.claimed = Some(crate::membership::ClaimRecord {
            claimed_at: tokens::NOW,
            ceremony_id: "ceremony-x".to_owned(),
            declared_subject: subject("declared-x"),
        });
        forged.register.indexes.record_membership(row);
        let refused = command(&mut forged, who).unwrap_err();
        assert!(
            matches!(&refused, IdentityError::RestoreInvariantViolated { detail }
                if detail.contains("not recorded as linked")),
            "{name}: {refused}"
        );
    }
}

/// Eve linked an account and was merged into alice, and alice into alias, who had an account of
/// their own. The split does not say whose alice's was, and alice is merged into alias again. Her
/// account ended in the one of alias, and neither of them linked anything: once eve is separated
/// too, the product deals with alias as before.
#[test]
fn an_unclear_account_that_ended_in_another_one_marks_nobody() {
    let mut world = World::new();
    world.linking = true;
    let (alice, alias) = (subject("alice"), subject("alias"));
    let declared = world.declare(true).unwrap();
    let at = (CORE, "eve".to_owned());
    world.accounts.insert("eve".to_owned());
    let signs_up = std::slice::from_ref(&at);
    world.sign_up_with(&mut Dice(0), signs_up).unwrap();
    world.observe();
    let eve = world.holder_of(&at);
    world.link(&eve, &declared).unwrap();
    let hers = world.product_of(&alice);
    let merge = |world: &mut World, who: &SubjectId, into: &SubjectId| {
        let who = std::slice::from_ref(who);
        world
            .merge_with(&mut Dice(0), who, into.clone(), false)
            .unwrap();
        world.check();
    };
    merge(&mut world, &eve, &alice);
    merge(&mut world, &alice, &alias);
    world.merges[1]
        .split
        .assignments
        .insert(hers.clone(), SplitAssignment::Ambiguous);
    world.repair(1).unwrap();
    world.check();
    merge(&mut world, &alice, &alias);
    world.repair(0).unwrap();
    world.check();

    let app = application(APP_A);
    assert!(world.register.product_sign_in_ended(&eve, &app));
    assert!(!world.register.product_sign_in_ended(&alias, &app));
    let ended = world.register.membership(&hers).unwrap();
    assert_eq!(ended.state, MembershipState::Superseded);
}

/// The declared account took in another one of the product by a merge before somebody linked it.
/// A copy from between the two ends the product's sign-in, and the same person links it anew.
#[test]
fn an_account_that_took_in_another_one_is_linked_again_after_a_restore() {
    let mut world = World::new();
    world.linking = true;
    let alias = subject("alias");
    let declared = world.declare(true).unwrap();
    let at = (CORE, "eve".to_owned());
    world.accounts.insert("eve".to_owned());
    world
        .sign_up_with(&mut Dice(0), std::slice::from_ref(&at))
        .unwrap();
    world.observe();
    let eve = world.holder_of(&at);
    let into = world.holder(&declared);
    world
        .merge_with(&mut Dice(0), std::slice::from_ref(&alias), into, false)
        .unwrap();
    let mut listed = restarts::Listed::default();
    listed.follow(&world.register);
    let mut copy = world.clone();
    world.link(&eve, &declared).unwrap();
    listed.follow(&world.register);

    copy.register = listed.start(&copy.register, world.now).unwrap().0;
    copy.count += 1000;
    assert!(copy.product_sessions().values().all(|on| on != &declared));
    copy.link(&eve, &declared).unwrap();
    copy.check();
    assert_eq!(copy.holder(&declared), eve);
}

/// Eve linked an account, was merged into zoe by mistake, and zoe into alias. Whatever the order
/// of the two splits, only eve has the account afterwards, and the product permits itself nothing
/// on it. Zoe may have come back in between.
#[test]
fn an_account_goes_back_to_one_person_alone_after_two_mistaken_merges() {
    let orders: [(&[usize], bool); 4] = [
        (&[1, 0], false),
        (&[1, 0], true),
        (&[0, 1], false),
        (&[0, 1], true),
    ];
    for (splits, returns) in orders {
        for listed_first in [false, true] {
            let mut world = World::new();
            world.linking = true;
            let declared = world.declare(true).unwrap();
            let at = |who: &str| (CORE, who.to_owned());
            for who in ["eve", "zoe"] {
                world.accounts.insert(who.to_owned());
                world.sign_up_with(&mut Dice(0), &[at(who)]).unwrap();
                world.observe();
            }
            let (eve, zoe) = (world.holder_of(&at("eve")), world.holder_of(&at("zoe")));
            world.link(&eve, &declared).unwrap();
            for (who, into) in [(&eve, zoe.clone()), (&zoe, subject("alias"))] {
                world
                    .merge_with(&mut Dice(0), std::slice::from_ref(who), into, false)
                    .unwrap();
                world.observe();
            }
            if listed_first {
                let of = world.merges[0].split.merge_case.clone();
                world
                    .register
                    .settle_listed_split(
                        &policy(),
                        &of,
                        world.now,
                        &BTreeMap::new(),
                        &ListedLeaves::default(),
                    )
                    .unwrap();
                world.merges[0].listed = true;
            }
            for (step, at) in splits.iter().enumerate() {
                world.now += DAY;
                world.repair(*at).unwrap();
                world.observe();
                world.check();
                if returns && step == 0 && splits[0] == 1 {
                    world.approve(&zoe, true, true).unwrap();
                    world.now += 4 * DAY;
                    assert_eq!(world.complete(&zoe), Ok("returned"));
                    world.observe();
                }
            }
            if returns && splits[0] == 0 {
                world.approve(&zoe, true, true).unwrap();
                world.now += 4 * DAY;
                assert_eq!(world.complete(&zoe), Ok("returned"));
                world.observe();
            }
            world.check();
            let live: Vec<_> = world
                .register
                .memberships
                .sorted_iter()
                .map(|(_, row)| row)
                .filter(|row| row.application == application(APP_A))
                .filter(|row| !row.state.is_terminal() && [&eve, &zoe].contains(&&row.subject))
                .collect();
            let holders: Vec<_> = live.iter().map(|row| &row.subject).collect();
            assert_eq!(holders, [&eve], "{splits:?} {returns} {listed_first}");
            assert!(world.register.check_application_permits(live[0]).is_err());
            // The new sign-in of whoever came back still opens their own RataHQ account.
            assert_eq!(world.core_sign_in_of(&zoe).is_some(), returns);
            rows_roundtrip(&world.register);
        }
    }
}

#[test]
fn no_order_of_commands_opens_a_linked_account_to_its_product() {
    let done = run_all("LINKING_ORDERS", &World::linking_starts(), 160, 18);
    for what in [
        "declared",
        "link",
        "invited",
        "merge",
        "split",
        "listed split",
        "repeated split",
        "settled an unclear account",
        "a sign-in came back",
        "leave",
        "compromise",
        "returned",
        "took a sign-in away",
        "added a passkey",
        "asked to remove a passkey",
        "cancelled a removal",
        "a passkey came back",
        "restored and started",
        "a restore ended several links again",
        "a restore closed access and ended a link again",
        "a restore closed access and repeated an unlink",
        "used an ended sign-in for a new account",
        SHUT_BY_RETURN,
        SHUT_BY_USE,
        "unlinked an account",
        "a restore repeated an unlink",
        "left a linked account",
        "finished the leave of a linked account",
        "refused a merge with somebody merged away",
    ] {
        assert!(done.contains_key(what), "no {what} in {done:?}");
    }
}
