//! Generated orders of merge, split, repeated split, leave, compromise, code recovery and
//! return, joining, invitations and linking. Whatever the order, after every step what a return
//! closed stays closed, a decided hold stands, a disputed account name stays out, a product's own
//! sign-in opens no linked account, what ended stays ended, the rows load back,
//! whoever can still sign in is not returned and can object, and nobody who signed in before is
//! left without a way back. Nor does anybody come back whose sign-in one adjudicator alone took
//! while the return was open. Some orders start where a longer story already happened. No clock and no random source: a failure names its seed and steps.

#![allow(clippy::unwrap_used)]

use std::sync::{Mutex, PoisonError};

use pretty_assertions::assert_eq;

use super::{super::test_support::*, *};
use crate::{
    account_return::{PersonCheck, RETURN_EXPIRED, ReturnContact},
    capability::EnrolmentOrigin,
    person::PersonDisposition,
};

#[path = "register_linking_orders.rs"]
mod linking;
#[path = "register_passkey_orders.rs"]
mod passkeys;
#[path = "register_restart_orders.rs"]
mod restarts;
#[path = "register_removed_sign_in_orders.rs"]
mod sign_ins;

/// RataHQ itself in these tests; [`APP_A`] is a product.
const CORE: &str = APP_B;
const DAY: u64 = 24 * 60 * 60;

/// An application and a provider account that signs in there.
type SignIn = (&'static str, String);

#[derive(Clone)]
struct Merged {
    continuing: SubjectId,
    duplicate: SubjectId,
    split: SplitAuthorization,
    listed: bool,
    repaired: bool,
    /// The memberships whose sign-in the merge moved.
    moved: BTreeSet<MembershipId>,
}

#[derive(Clone)]
struct World {
    register: IdentityRegister,
    now: u64,
    count: u32,
    merges: Vec<Merged>,
    accounts: BTreeSet<String>,
    /// Who was reached through which sign-in, by this test's own observation.
    signed: BTreeMap<SubjectId, BTreeSet<SignIn>>,
    /// The memberships somebody signed in to, by the same observation.
    used: BTreeSet<MembershipId>,
    /// Which membership came to hold the account of which other one: by a merge, whatever
    /// became of it, by a split, or by joining again.
    carried: Vec<(MembershipId, MembershipId)>,
    /// Memberships an ambiguous split left suspended.
    doubtful: BTreeSet<MembershipId>,
    /// What a completed return closed for whom.
    closed: BTreeMap<SubjectId, BTreeSet<SignIn>>,
    /// Memberships policy holds, and nobody lifted it.
    held: BTreeSet<MembershipId>,
    ended: BTreeSet<MembershipId>,
    /// Account names an adjudicator quarantined on their own.
    disputed: BTreeSet<BindingKey>,
    /// Account names that worked when a compromise was recorded, which nobody disputed.
    due: BTreeMap<SubjectId, BTreeSet<BindingId>>,
    /// Which adjudicators alone took a sign-in away.
    taken: BTreeMap<BindingId, BTreeSet<ActorRef>>,
    /// Whose open return lost, since its approval, a sign-in that way.
    spoiled: BTreeSet<SubjectId>,
    /// Memberships an adjudicator alone superseded.
    cut: BTreeSet<MembershipId>,
    /// Whom a completed return gave which provider account.
    owners: BTreeMap<String, SubjectId>,
    /// Who linked their account at the product.
    linked: BTreeSet<SubjectId>,
    /// Whether the order has the commands about linked accounts, and what those observed:
    linking: bool,
    /// Accounts of the product that were linked, or of which it is unclear whether they were.
    marked: BTreeSet<MembershipId>,
    /// Whom the product declared, of accounts that somebody linked.
    names: BTreeSet<SubjectId>,
    /// Accounts a merge opened that, as its split says, were never of whoever continued.
    mistaken: BTreeSet<MembershipId>,
    /// Whose a linked account was before, and which sign-ins of the product opened it.
    before_link: BTreeMap<MembershipId, (SubjectId, BTreeSet<SignIn>)>,
    /// Sign-ins of the product that an unlink did not open again, with the account they opened
    /// before its link, under every number it had, and what kept them closed.
    shut: BTreeMap<(SignIn, MembershipId), &'static str>,
    /// What merges and splits made of an account of the product.
    passed_on: Vec<linking::Carried>,
    /// Accounts of which an adjudicator could not say whose they are.
    unclear: BTreeSet<MembershipId>,
    /// Sign-ins that a merge took from somebody because the other person had linked.
    lost: BTreeSet<BindingId>,
    /// How many of them came back.
    back: usize,
    /// The passkeys people added, and who asked to remove them.
    keys: Vec<passkeys::Key>,
    /// How many of them only a split brought back.
    keys_back: usize,
    /// Whether the order has the commands that add and remove sign-ins.
    signing: bool,
    /// Sign-ins that their person removed from an account and that did not come back to it.
    taken_off: sign_ins::Removals,
    /// The same, for those after whose removal nothing opened the account.
    emptied: sign_ins::Removals,
    codes: BTreeMap<SubjectId, Vec<String>>,
    asked: BTreeMap<SubjectId, (String, ReturnId, BTreeSet<MembershipId>)>,
    trace: Vec<String>,
    refused_merges: usize,
}

/// Tells the steps of an order where the register itself, not a check here, fails.
struct Steps(Vec<String>);

impl Drop for Steps {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!("{:#?}", self.0);
        }
    }
}

/// A small fixed generator (SplitMix64).
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % limit as u64) as usize
    }

    fn pick<T: Clone>(&mut self, from: &[T]) -> Option<T> {
        (!from.is_empty()).then(|| from[self.below(from.len())].clone())
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

/// Never records a compromise here, so this one may always approve.
fn approver() -> RoleCapability {
    RoleCapability::of_approved_return(ActorRef::new("adjudicator-fourth").unwrap())
}

/// A login of `at` at `now`. Its token is made and verified once, with the test keys; the later
/// ones are that login at another time.
fn login(register: &IdentityRegister, at: &SignIn, now: u64) -> VerifiedProviderLogin {
    static VERIFIED: Mutex<BTreeMap<SignIn, VerifiedProviderLogin>> = Mutex::new(BTreeMap::new());
    let mut verified = VERIFIED.lock().unwrap_or_else(PoisonError::into_inner);
    let first = verified.entry(at.clone()).or_insert_with(|| {
        if at.0 == CORE {
            core_login(register, CORE, &at.1)
        } else if sign_ins::is_other(at) {
            sign_ins::other_login(&at.1)
        } else {
            fresh_login(register, at.0, &at.1)
        }
    });
    let mut sign_in_route = first.sign_in_route.clone();
    if sign_ins::is_other(at) {
        sign_in_route.route = sign_ins::other_route(register).0;
    }
    VerifiedProviderLogin {
        application: first.application.clone(),
        sign_in_route,
        key_set_version: first.key_set_version,
        principal: first.principal.clone(),
        authenticated_at: now - 10,
        auth_time_present: true,
        verified_at: now,
    }
}

impl World {
    fn new() -> Self {
        let mut register = register();
        with_core_and_application_route(&mut register, CORE);
        with_route(&mut register, APP_A);
        let mut codes_of = BTreeMap::new();
        // Alice has a RataHQ account and a product, alias only a product.
        let first = core_login(&register, CORE, "alice");
        sign_up(&mut register, "alice", first);
        let (product, _) = register
            .join_existing("alice", APP_A, "user-alice")
            .unwrap();
        let_in_by_invitation(&mut register, &product, APP_A, "alice");
        login_settled(&mut register, "alias", "alias");
        for (seed, who, app) in [(3, "alice", CORE), (5, "alias", APP_A)] {
            let at = (app, who.to_owned());
            let cap = register
                .login_session_capability(login(&register, &at, tokens::NOW), tokens::NOW)
                .unwrap();
            let cap = register
                .step_up(
                    cap,
                    login(&register, &at, tokens::NOW),
                    StepUpAction::RecoveryCodes,
                    STEP_UP_STARTED,
                    tokens::NOW,
                )
                .unwrap();
            let material = codes(seed);
            register
                .enroll_recovery_codes(&cap, &material, tokens::NOW)
                .unwrap();
            codes_of.insert(subject(who), material.expose_once());
        }
        let mut world = Self {
            register: register.register,
            now: tokens::NOW,
            count: 0,
            merges: Vec::new(),
            accounts: ["alice", "alias"].map(str::to_owned).into(),
            signed: BTreeMap::new(),
            used: BTreeSet::new(),
            carried: Vec::new(),
            doubtful: BTreeSet::new(),
            closed: BTreeMap::new(),
            held: BTreeSet::new(),
            ended: BTreeSet::new(),
            disputed: BTreeSet::new(),
            due: BTreeMap::new(),
            taken: BTreeMap::new(),
            spoiled: BTreeSet::new(),
            cut: BTreeSet::new(),
            owners: BTreeMap::new(),
            linked: BTreeSet::new(),
            linking: false,
            marked: BTreeSet::new(),
            mistaken: BTreeSet::new(),
            names: BTreeSet::new(),
            before_link: BTreeMap::new(),
            shut: BTreeMap::new(),
            passed_on: Vec::new(),
            unclear: BTreeSet::new(),
            lost: BTreeSet::new(),
            back: 0,
            keys: Vec::new(),
            keys_back: 0,
            signing: false,
            taken_off: BTreeMap::new(),
            emptied: BTreeMap::new(),
            codes: codes_of,
            asked: BTreeMap::new(),
            trace: Vec::new(),
            refused_merges: 0,
        };
        world.observe();
        world
    }

    /// Where the orders start: at the beginning, or where a rule about a return comes into play.
    fn starts() -> Vec<Self> {
        let plain = Self::new();
        let alice = subject("alice");
        let mut starts = vec![plain.clone()];
        let mut from = |story: &dyn Fn(&mut Self)| {
            let mut world = plain.clone();
            story(&mut world);
            world.check();
            starts.push(world);
        };
        // Alice came back.
        from(&|world| world.returned(&alice));
        // And then whoever has her old provider account signed up with it and was merged in.
        from(&|world| {
            world.returned(&alice);
            let old = (CORE, "alice".to_owned());
            assert_eq!(world.sign_up_with(&mut Dice(0), &[old]), Ok("sign-up"));
            world.observe();
            let others: Vec<_> = world
                .canonical()
                .into_iter()
                .filter(|who| *who != subject("alias"))
                .collect();
            let whole = &mut Dice(0);
            world
                .merge_with(whole, &others, alice.clone(), false)
                .unwrap();
        });
        // Alice was merged into alias, who came back with an account of hers. Later that merge
        // is repaired.
        for repaired in [false, true] {
            from(&|world| {
                let people = world.canonical();
                let whole = &mut Dice(4);
                world
                    .merge_with(whole, &people, subject("alias"), false)
                    .unwrap();
                world.returned(&subject("alias"));
                if repaired {
                    world.check();
                    world.repair(0).unwrap();
                }
            });
        }
        // The product suspended alice, an adjudicator quarantined her name there, and then she
        // lost her account to somebody.
        from(&|world| {
            let product = world.product_of(&alice);
            world
                .register
                .transition_membership(&policy(), &product, MembershipTransition::Suspend, "x")
                .unwrap();
            world.held.insert(product);
            let name = world.names_of(&alice).remove(0);
            world
                .dispute(&other_adjudicator(), name, BindingTransition::Quarantine)
                .unwrap();
            world.compromise(&adjudicator(), &alice).unwrap();
        });
        // Alice has only the sign-in of the product left, and may be leaving that too. Somebody
        // asked for her account.
        for leaving in [false, true] {
            from(&|world| {
                let at = (CORE, "alice".to_owned());
                world.take_off(&at, &at).unwrap();
                if leaving {
                    world.leave(&(APP_A, "alice".to_owned()), &alice).unwrap();
                }
                world.approve(&alice, true, false).unwrap();
            });
        }
        // Alice came back, and the leave a thief began is still open.
        from(&|world| {
            let at = (APP_A, "alice".to_owned());
            world.leave(&at, &alice).unwrap();
            world.returned(&alice);
        });
        // The account alias had signed in to at the product went to somebody without one by a
        // merge, and it is suspended there since that was repaired without saying whose it is.
        from(&|world| {
            // No merge moves a sign-in that is quarantined.
            let alias = subject("alias");
            world.take_all(&adjudicator(), &alias);
            let at = (CORE, "newcomer".to_owned());
            world.accounts.insert(at.1.clone());
            assert_eq!(world.sign_up_with(&mut Dice(0), &[at]), Ok("sign-up"));
            world.observe();
            let others: Vec<_> = world
                .canonical()
                .into_iter()
                .filter(|who| *who != alice)
                .collect();
            let newcomer = others.iter().find(|who| **who != subject("alias")).unwrap();
            let whole = &mut Dice(0);
            world
                .merge_with(whole, &others, newcomer.clone(), false)
                .unwrap();
            for to in world.merges[0].split.assignments.values_mut() {
                *to = SplitAssignment::Ambiguous;
            }
            world.check();
            world.repair(0).unwrap();
            assert_eq!(world.doubtful.len(), 1);
        });
        // Alice is leaving the product.
        from(&|world| {
            let at = (APP_A, "alice".to_owned());
            world.leave(&at, &alice).unwrap();
        });
        // Eve linked the account the product had declared, which somebody used through it.
        from(&|world| {
            let mut register = RegisterHarness::new();
            register.register = world.register.clone();
            let declared = unclaimed(&mut register);
            let_in_by_invitation(&mut register, &declared, APP_A, "declared");
            let first = core_login(&register, CORE, "eve");
            sign_up(&mut register, "eve", first);
            let first = core_login(&register, CORE, "eve");
            let cap = register.login_session_capability(first, world.now).unwrap();
            let cap = confirmed_to_link(&mut register, cap);
            register
                .claim_unclaimed_membership(&cap, &declared, "ceremony-eve", world.now)
                .unwrap();
            world.register = register.register;
            world
                .accounts
                .extend(["eve", "declared"].map(str::to_owned));
            world.linked.insert(subject("eve"));
            world.before_link.insert(
                declared.clone(),
                (
                    subject("enr-0123456789abcdef0123456789abcdef"),
                    BTreeSet::from([(APP_A, "declared".to_owned())]),
                ),
            );
            world.marked.insert(declared);
        });
        starts
    }

    fn take_all(&mut self, by: &RoleCapability, who: &SubjectId) {
        let sign_ins: Vec<_> = self
            .register
            .memberships_of(who)
            .flat_map(|row| self.register.provider_bindings_of(&row.membership_id))
            .cloned()
            .collect();
        for row in sign_ins {
            self.dispute(by, row, BindingTransition::Quarantine)
                .unwrap();
        }
    }

    fn returned(&mut self, who: &SubjectId) {
        self.compromise(&adjudicator(), who).unwrap();
        self.approve(who, true, true).unwrap();
        self.now += 4 * DAY;
        assert_eq!(self.complete(who), Ok("returned"));
    }

    fn product_of(&self, who: &SubjectId) -> MembershipId {
        self.register
            .memberships_of(who)
            .find(|row| row.application == application(APP_A))
            .unwrap()
            .membership_id
            .clone()
    }

    fn fresh(&mut self, what: &str) -> String {
        self.count += 1;
        format!("{what}-{}", self.count)
    }

    fn sign_ins(&self) -> Vec<SignIn> {
        self.accounts
            .iter()
            .flat_map(|sub| [CORE, APP_A].map(|app| (app, sub.clone())))
            .collect()
    }

    fn session(&self, at: &SignIn) -> Option<SubjectCapability> {
        self.register
            .login_session_capability(login(&self.register, at, self.now), self.now)
            .ok()
    }

    fn stepped(
        &self,
        at: &SignIn,
        action: StepUpAction,
    ) -> Result<SubjectCapability, IdentityError> {
        let session = self
            .register
            .login_session_capability(login(&self.register, at, self.now), self.now)?;
        self.register.step_up(
            session,
            login(&self.register, at, self.now),
            action,
            self.now - 60,
            self.now,
        )
    }

    fn sessions(&self) -> Vec<(SignIn, SubjectId, SubjectSessionClass)> {
        self.sign_ins()
            .into_iter()
            .filter_map(|at| {
                let cap = self.session(&at)?;
                Some((at, cap.subject.clone(), cap.class()))
            })
            .collect()
    }

    fn canonical(&self) -> Vec<SubjectId> {
        self.signed
            .keys()
            .filter(|who| {
                self.register.person(who).unwrap().disposition() == &PersonDisposition::Canonical
            })
            .cloned()
            .collect()
    }

    /// `who` and everybody a standing merge put into them.
    fn people(&self, who: &SubjectId) -> BTreeSet<SubjectId> {
        let mut all = BTreeSet::from([who.clone()]);
        loop {
            let more: Vec<_> = self
                .merges
                .iter()
                .filter(|merge| !merge.repaired && all.contains(&merge.continuing))
                .map(|merge| merge.duplicate.clone())
                .filter(|who| !all.contains(who))
                .collect();
            if more.is_empty() {
                return all;
            }
            all.extend(more);
        }
    }

    fn observe(&mut self) -> Vec<(SignIn, SubjectId, SubjectSessionClass)> {
        let sessions = self.sessions();
        for (at, who, _) in &sessions {
            self.signed
                .entry(who.clone())
                .or_default()
                .insert(at.clone());
            let on = self.session(at).unwrap().membership().unwrap().clone();
            // One that came back to the account by a command of its own is like any other.
            self.shut.remove(&(at.clone(), on.clone()));
            self.used.insert(on);
        }
        self.what_came_back();
        for (id, row) in self.register.memberships.sorted_iter() {
            if !row.state.is_pair_reserving() {
                self.ended.insert(id.clone());
            }
        }
        sessions
    }

    /// One command of a random kind. Refused is fine: the register proves that a refusal
    /// changed nothing.
    fn step(&mut self, dice: &mut Dice) -> Result<&'static str, IdentityError> {
        if self.linking && dice.one_in(3) {
            return self.link_step(dice);
        }
        if self.signing && dice.one_in(2) {
            return self.sign_in_step(dice);
        }
        let people = self.canonical();
        // Whoever waits for something comes up more often.
        let waiting: Vec<_> = people
            .iter()
            .filter(|who| self.register.person(who).unwrap().control != ControlState::Controlled)
            .cloned()
            .collect();
        let of = if waiting.is_empty() || dice.one_in(3) {
            &people
        } else {
            &waiting
        };
        let Some(who) = dice.pick(of) else {
            return Ok("nothing");
        };
        if dice.one_in(2)
            && let done = self.follow_up(dice, &people)?
            && done != "nothing"
        {
            return Ok(done);
        }
        let recorder = if dice.one_in(2) {
            adjudicator()
        } else {
            other_adjudicator()
        };
        let sessions = self.sessions();
        let sign_ins: Vec<_> = sessions.iter().map(|(at, ..)| at.clone()).collect();
        let now = self.now;
        match dice.below(24) {
            0 | 1 => self.merge(dice, &people, who),
            2 | 3 => self.split(dice),
            4 => {
                let Some((at, holder, _)) = dice.pick(&sessions) else {
                    return Ok("nothing");
                };
                self.leave(&at, &holder)
            }
            5 => {
                let Some(at) = dice.pick(&sign_ins) else {
                    return Ok("nothing");
                };
                self.trace.push(format!("finish leave {at:?}"));
                let mut cap = self.stepped(&at, StepUpAction::Leave)?;
                let membership = cap.membership().unwrap().clone();
                self.decides_before_the_end(dice, &mut cap)?;
                self.register.close_departure(&cap, &membership)?;
                self.leaves_nothing_shut(&cap);
                Ok("finished leave")
            }
            6 => self.compromise(&recorder, &who),
            8 => {
                let owner = dice.pick(&self.codes.keys().cloned().collect::<Vec<_>>());
                let Some(code) = owner.and_then(|who| self.codes.get_mut(&who)?.pop()) else {
                    return Ok("nothing");
                };
                self.trace.push("begin recovery with a code".to_owned());
                self.register.begin_recovery_with_code(&code, now)?;
                Ok("code")
            }
            7 | 9 => {
                self.trace.push(format!("complete recovery {who:?}"));
                self.register.complete_recovery(&approver(), &who, now)?;
                self.due.remove(&who);
                self.forget_keys(&who);
                Ok("recovery")
            }
            10 | 16 => {
                let (lift, told) = (dice.one_in(2), !dice.one_in(3));
                self.approve(&who, lift, told)
            }
            11 | 17 => self.complete(&who),
            12 => {
                self.trace.push(format!("stop return {who:?}"));
                let Some((_, id, _)) = self.asked.get(&who).cloned() else {
                    return Ok("nothing");
                };
                self.register
                    .stop_return(&recorder, &who, &id, "objected", now)?;
                Ok("stopped return")
            }
            13 => {
                let Some((at, ..)) = sessions
                    .iter()
                    .filter(|(_, _, class)| *class == SubjectSessionClass::Ordinary)
                    .nth(dice.below(3))
                else {
                    return Ok("nothing");
                };
                self.trace.push(format!("unlink {at:?}"));
                let at = at.clone();
                self.take_off(&at, &at)?;
                Ok("unlinked")
            }
            14 => self.hold(dice, &who),
            15 | 18 => self.take(dice, &recorder, &who),
            19 => self.restore(dice, &recorder, &who),
            20 => self.supersede(dice, &recorder, &who),
            21 => self.join(&who),
            22 => self.invite(dice, &who),
            _ => {
                // A leave the returned person decides about, or somebody who signs up with an
                // account that opens nothing any more.
                let done = self.decide_leave(dice, &who)?;
                if done != "nothing" {
                    return Ok(done);
                }
                self.sign_up(dice, &sign_ins)
            }
        }
    }

    /// What somebody would do next, so that the long orders come up too: a return is asked for
    /// and completed, what it closed is used to sign up, and that person is merged in or a
    /// merge from before is split.
    fn follow_up(
        &mut self,
        dice: &mut Dice,
        people: &[SubjectId],
    ) -> Result<&'static str, IdentityError> {
        let control = |who: &SubjectId| self.register.person(who).unwrap().control;
        let compromised: Vec<_> = people
            .iter()
            .filter(|who| control(who) == ControlState::Compromised)
            .cloned()
            .collect();
        let back: Vec<_> = people
            .iter()
            .filter(|who| self.closed.contains_key(who) && control(who).is_current())
            .cloned()
            .collect();
        let leaving: Vec<_> = people
            .iter()
            .filter(|who| {
                self.register
                    .memberships_of(who)
                    .any(|row| row.state == MembershipState::Leaving)
            })
            .cloned()
            .collect();
        let with_quarantined: Vec<_> = people
            .iter()
            .filter(|who| {
                self.register
                    .memberships_of(who)
                    .flat_map(|row| self.register.provider_bindings_of(&row.membership_id))
                    .any(|row| row.state == BindingState::Quarantined)
            })
            .cloned()
            .collect();
        // Whose account at the product nobody used, or who has none.
        let not_there: Vec<_> = people
            .iter()
            .filter(|who| {
                self.register
                    .pair_reserving_membership(who, &application(APP_A))
                    .is_none_or(|held| !self.was_used(&held.membership_id))
            })
            .cloned()
            .collect();
        let asking: Vec<_> = self.asked.keys().cloned().collect();
        match dice.below(12) {
            11 => {
                let Some(who) = dice.pick(&not_there) else {
                    return Ok("nothing");
                };
                match self.join(&who)? {
                    "nothing" => self.invite(dice, &who),
                    done => Ok(done),
                }
            }
            10 => {
                let Some(who) = dice.pick(&with_quarantined) else {
                    return Ok("nothing");
                };
                self.restore(dice, &adjudicator(), &who)
            }
            9 => self.reactivate_doubtful(dice),
            4 => {
                let Some(who) = dice.pick(&leaving) else {
                    return Ok("nothing");
                };
                if control(&who).is_current() && !self.closed.contains_key(&who) {
                    return self.compromise(&adjudicator(), &who);
                }
                self.decide_leave(dice, &who)
            }
            5 => {
                let Some(who) = dice.pick(&asking) else {
                    return Ok("nothing");
                };
                self.object(&who)
            }
            6 => {
                let Some(who) = dice.pick(&asking) else {
                    return Ok("nothing");
                };
                self.expire(&who)
            }
            7 => {
                let Some(who) = dice.pick(&asking) else {
                    return Ok("nothing");
                };
                self.tell(&who)
            }
            8 => {
                let Some(who) = dice.pick(&asking) else {
                    return Ok("nothing");
                };
                if dice.one_in(2) {
                    self.take(dice, &other_adjudicator(), &who)
                } else {
                    self.supersede(dice, &other_adjudicator(), &who)
                }
            }
            0 => {
                let Some(who) = dice.pick(&compromised) else {
                    return Ok("nothing");
                };
                let lift = dice.one_in(2);
                self.approve(&who, lift, true)
            }
            1 => {
                let Some(who) = dice.pick(&self.asked.keys().cloned().collect::<Vec<_>>()) else {
                    return Ok("nothing");
                };
                self.now += 4 * DAY;
                self.complete(&who)
            }
            2 => {
                let closed: Vec<_> = self.closed.values().flatten().cloned().collect();
                let working: Vec<_> = self.sessions().into_iter().map(|(at, ..)| at).collect();
                let idle = closed.into_iter().filter(|at| !working.contains(at));
                self.sign_up_with(dice, &idle.collect::<Vec<_>>())
            }
            _ => {
                let Some(who) = dice.pick(&back) else {
                    return Ok("nothing");
                };
                if dice.one_in(2) {
                    self.split(dice)
                } else {
                    self.merge(dice, people, who)
                }
            }
        }
    }

    fn leave(&mut self, at: &SignIn, who: &SubjectId) -> Result<&'static str, IdentityError> {
        self.trace.push(format!("leave {at:?} {who:?}"));
        let mut cap = self.stepped(at, StepUpAction::Leave)?;
        let id = self.leave_id();
        if at.0 == CORE && !self.to_decide(who).is_empty() {
            let mut dice = Dice(u64::from(self.count));
            self.decides(&mut dice, &mut cap, id)?;
        } else {
            self.register
                .leave_application_with_id(&cap, who, &application(at.0), id)?;
        }
        if at.0 == CORE {
            self.forget_keys(who);
        }
        Ok("leave")
    }

    fn compromise(
        &mut self,
        recorder: &RoleCapability,
        who: &SubjectId,
    ) -> Result<&'static str, IdentityError> {
        self.trace.push(format!("compromise {who:?}"));
        let names: BTreeSet<_> = self
            .names_of(who)
            .into_iter()
            .filter(|name| name.state == BindingState::Active)
            .map(|name| name.binding_id)
            .collect();
        self.register
            .record_compromise(recorder, who, "account-takeover")?;
        self.due.entry(who.clone()).or_default().extend(names);
        self.decided_about(who, None);
        self.asked.remove(who);
        Ok("compromise")
    }

    fn names_of(&self, who: &SubjectId) -> Vec<BindingRecord> {
        self.register
            .memberships_of(who)
            .flat_map(|row| self.register.live_bindings_of(&row.membership_id))
            .filter_map(|id| self.register.binding(&id).cloned())
            .filter(is_account_name)
            .collect()
    }

    /// One adjudicator alone quarantines an account name, or takes a provider sign-in away.
    fn take(
        &mut self,
        dice: &mut Dice,
        by: &RoleCapability,
        who: &SubjectId,
    ) -> Result<&'static str, IdentityError> {
        let live: Vec<_> = if dice.one_in(2) {
            self.names_of(who)
        } else {
            self.register
                .memberships_of(who)
                .flat_map(|row| self.register.provider_bindings_of(&row.membership_id))
                .cloned()
                .collect()
        };
        let live: Vec<_> = live
            .into_iter()
            .filter(|row| row.state == BindingState::Active)
            .collect();
        let Some(row) = dice.pick(&live) else {
            return Ok("nothing");
        };
        // Not always for good: a quarantined one may be restored.
        let how = [
            BindingTransition::Quarantine,
            BindingTransition::Quarantine,
            BindingTransition::Revoke,
            BindingTransition::Transfer,
        ][dice.below(4)];
        if is_account_name(&row) {
            return self.dispute(by, row, BindingTransition::Quarantine);
        }
        self.dispute(by, row, how)
    }

    /// An adjudicator gives back a sign-in that is quarantined.
    fn restore(
        &mut self,
        dice: &mut Dice,
        by: &RoleCapability,
        who: &SubjectId,
    ) -> Result<&'static str, IdentityError> {
        let quarantined: Vec<_> = self
            .register
            .memberships_of(who)
            .flat_map(|row| self.register.provider_bindings_of(&row.membership_id))
            .filter(|row| row.state == BindingState::Quarantined)
            .cloned()
            .collect();
        let Some(row) = dice.pick(&quarantined) else {
            return Ok("nothing");
        };
        self.trace.push(format!("restore {:?}", row.key));
        self.register.transition_binding(
            by,
            &row.binding_id,
            BindingTransition::Restore,
            "settled",
        )?;
        self.taken.remove(&row.binding_id);
        Ok("restored sign-in")
    }

    fn dispute(
        &mut self,
        by: &RoleCapability,
        row: BindingRecord,
        how: BindingTransition,
    ) -> Result<&'static str, IdentityError> {
        self.trace.push(format!("{} {:?}", how.as_token(), row.key));
        self.register
            .transition_binding(by, &row.binding_id, how, "disputed")?;
        if is_account_name(&row) {
            self.disputed.insert(row.key);
            return Ok("disputed name");
        }
        let who = self.holder(&row.membership_id);
        self.decided_about(&who, Some(&row.binding_id));
        Ok(if self.took(by, &who, [row.binding_id]) {
            "took a sign-in away during a return"
        } else {
            "took a sign-in away"
        })
    }

    /// One adjudicator alone ends a membership, and its sign-ins with it.
    fn supersede(
        &mut self,
        dice: &mut Dice,
        by: &RoleCapability,
        who: &SubjectId,
    ) -> Result<&'static str, IdentityError> {
        let live: Vec<_> = self
            .register
            .memberships_of(who)
            .filter(|row| row.state.is_pair_reserving())
            .map(|row| row.membership_id.clone())
            .collect();
        let Some(id) = dice.pick(&live) else {
            return Ok("nothing");
        };
        self.trace.push(format!("supersede {id:?} of {who:?}"));
        self.register.transition_membership(
            by,
            &id,
            MembershipTransition::Supersede,
            "disputed",
        )?;
        let sign_ins: Vec<_> = self
            .register
            .provider_bindings_of(&id)
            .map(|row| row.binding_id.clone())
            .collect();
        if self.register.membership(&id).unwrap().application == application(CORE) {
            self.forget_keys(who);
        }
        self.cut.insert(id);
        Ok(if self.took(by, who, sign_ins) {
            "superseded during a return"
        } else {
            "superseded"
        })
    }

    fn holder(&self, membership: &MembershipId) -> SubjectId {
        self.register
            .membership(membership)
            .unwrap()
            .subject
            .clone()
    }

    /// Answers whether that spoiled an open return, which nobody completes any more.
    fn took(
        &mut self,
        by: &RoleCapability,
        who: &SubjectId,
        sign_ins: impl IntoIterator<Item = BindingId>,
    ) -> bool {
        let mut any = false;
        for sign_in in sign_ins {
            any = true;
            let takers = self.taken.entry(sign_in).or_default();
            takers.insert(by.actor().actor_ref);
        }
        let Some(open) = self.register.open_return(who).filter(|_| any) else {
            return false;
        };
        let id = open.return_id.clone();
        self.spoiled.insert(who.clone());
        let mut later = self.clone();
        // The notice may be recorded already.
        let _ = later
            .register
            .tell_of_return(&adjudicator(), who, &id, later.now);
        later.now += 4 * DAY;
        later.refuses_completion(who);
        true
    }

    /// The returned person decides about a leave that is still open.
    fn decide_leave(
        &mut self,
        dice: &mut Dice,
        who: &SubjectId,
    ) -> Result<&'static str, IdentityError> {
        let open: Vec<_> = self
            .register
            .memberships_of(who)
            .filter(|row| row.state == MembershipState::Leaving)
            .map(|row| row.membership_id.clone())
            .collect();
        let own = self
            .sessions()
            .into_iter()
            .find(|(at, of, _)| of == who && at.0 == CORE);
        let (Some(membership), Some((at, ..))) = (dice.pick(&open), own) else {
            return Ok("nothing");
        };
        let decision = [LeaveDecision::Finish, LeaveDecision::Cancel][dice.below(2)];
        self.trace
            .push(format!("decide {membership:?} {decision:?}"));
        let cap = self.stepped(&at, StepUpAction::Leave)?;
        self.register
            .decide_open_leave(&cap, &membership, decision)?;
        Ok("decided leave")
    }

    /// Whoever still signs in objects to the return, and otherwise whoever has its code.
    fn object(&mut self, who: &SubjectId) -> Result<&'static str, IdentityError> {
        let Some((at, ..)) = self.sessions().into_iter().find(|(_, of, _)| of == who) else {
            let Some((_, id, _)) = self.asked.get(who).cloned() else {
                return Ok("nothing");
            };
            self.trace.push(format!("a code objects for {who:?}"));
            self.register
                .object_to_return(test_bootstrap(), &id, self.now)?;
            self.refuses_completion(who);
            self.asked.remove(who);
            return Ok("objected by code");
        };
        self.trace.push(format!("{at:?} objects for {who:?}"));
        let cap = self.session(&at).unwrap();
        self.register.contest_recovery(&cap, self.now)?;
        self.refuses_completion(who);
        self.asked.remove(who);
        Ok("objected")
    }

    /// Nobody comes for the approved return in time.
    fn expire(&mut self, who: &SubjectId) -> Result<&'static str, IdentityError> {
        self.now += 40 * DAY;
        let state = self.register.return_status(who, self.now);
        if state.is_none_or(|status| status.state != ReturnState::Expired) {
            return Ok("nothing");
        }
        self.trace.push(format!("the return of {who:?} expires"));
        self.refuses_completion(who);
        let id = self.asked[who].1.clone();
        self.register
            .stop_return(&adjudicator(), who, &id, RETURN_EXPIRED, self.now)?;
        self.refuses_completion(who);
        self.asked.remove(who);
        Ok("expired return")
    }

    /// The notice that was not recorded at the approval. Without it time alone opens nothing.
    fn tell(&mut self, who: &SubjectId) -> Result<&'static str, IdentityError> {
        let id = self.asked[who].1.clone();
        let state = self.register.return_status(who, self.now);
        if state.is_none_or(|status| status.state != ReturnState::NoticeDue) {
            return Ok("nothing");
        }
        self.trace.push(format!("tell {who:?} late"));
        self.refuses_completion(who);
        self.register
            .tell_of_return(&adjudicator(), who, &id, self.now)?;
        self.refuses_completion(who);
        Ok("late notice")
    }

    fn refuses_completion(&self, who: &SubjectId) {
        let login = login(&self.register, &(CORE, self.asked[who].0.clone()), self.now);
        assert!(
            self.register
                .clone()
                .complete_return(login, self.now)
                .is_err(),
            "{who:?} comes back: {:#?}",
            self.trace
        );
    }

    fn sign_up(
        &mut self,
        dice: &mut Dice,
        working: &[SignIn],
    ) -> Result<&'static str, IdentityError> {
        let idle: Vec<_> = self
            .sign_ins()
            .into_iter()
            .filter(|at| !working.contains(at))
            .collect();
        self.sign_up_with(dice, &idle)
    }

    fn sign_up_with(
        &mut self,
        dice: &mut Dice,
        idle: &[SignIn],
    ) -> Result<&'static str, IdentityError> {
        let Some(at) = dice.pick(idle).filter(|_| self.signed.len() < 6) else {
            return Ok("nothing");
        };
        let name = self.fresh("person");
        self.trace.push(format!("{name} signs up with {at:?}"));
        self.owners.remove(&at.1);
        let who = subject(&name);
        let login = login(&self.register, &at, self.now);
        let record = self.register.create_or_bind_from_login(
            login,
            self.now,
            CreationRoute::Oauth,
            CeremonyBranch::CreateProvisionalPerson {
                subject: who.clone(),
                participation_epoch: epoch(&format!("epoch-{name}")),
            },
        )?;
        self.register
            .activate_participation_epoch(&policy(), &who)?;
        self.register
            .canonicalize_person(&adjudicator(), &who, "duplicate-review-complete")?;
        self.register.transition_membership(
            &controller(),
            &record.membership.unwrap(),
            MembershipTransition::Activate,
            "epoch-activated",
        )?;
        Ok("sign-up")
    }

    fn merge(
        &mut self,
        dice: &mut Dice,
        people: &[SubjectId],
        continuing: SubjectId,
    ) -> Result<&'static str, IdentityError> {
        self.no_merge_with_the_merged_away(&continuing);
        self.merge_with(dice, people, continuing, true)
    }

    /// Whoever was merged away takes part in no merge with `who`, on either side. The refusal
    /// names the one whom this test's own record of merges and splits says they belong to.
    fn no_merge_with_the_merged_away(&mut self, who: &SubjectId) {
        for merge in self.merges.iter().filter(|merge| !merge.repaired) {
            // Up to one that a listed split undid, or to the last one.
            let mut last = merge;
            while !last.listed
                && let Some(next) = self
                    .merges
                    .iter()
                    .find(|next| !next.repaired && next.duplicate == last.continuing)
            {
                last = next;
            }
            let gone = &merge.duplicate;
            let stands = if last.listed {
                let undone = &last.split.merge_case;
                format!(
                    "subject {gone} is superseded; the split of merge {undone} must be repeated \
                     first"
                )
            } else {
                let now = &last.continuing;
                format!("subject {gone} is superseded; {now} stands for them now")
            };
            let compromise =
                self.register
                    .clone()
                    .record_compromise(&adjudicator(), gone, "account-takeover");
            assert_eq!(
                compromise.map_err(|refused| refused.to_string()),
                Err(stands.clone()),
                "{:#?}",
                self.trace
            );
            for (continuing, duplicate) in [(gone, who), (who, gone)] {
                let mut register = self.register.clone();
                let case = match register.person(duplicate).unwrap().resolution().case() {
                    Some(open) => open.clone(),
                    None => {
                        let new = case("case-with-the-merged-away");
                        let suspected = DuplicateRiskDecision::SuspectedDuplicate;
                        register
                            .open_resolution_case(
                                &adjudicator(),
                                duplicate,
                                new.clone(),
                                suspected,
                                "review",
                            )
                            .unwrap();
                        new
                    }
                };
                let merge = MergeAuthorization {
                    case,
                    continuing: continuing.clone(),
                    duplicate: duplicate.clone(),
                    rebind: BTreeSet::new(),
                };
                let Err(refused) = register.merge_persons_at(&adjudicator(), merge, self.now)
                else {
                    panic!("{duplicate:?} into {continuing:?}: {:#?}", self.trace);
                };
                let applied =
                    matches!(refused, IdentityError::MergeCaseRefused { .. }) && duplicate == gone;
                assert!(
                    applied || refused.to_string() == stands,
                    "{refused}, not {stands}: {:#?}",
                    self.trace
                );
                self.refused_merges += 1;
            }
        }
    }

    /// With `doubts` it leaves some sign-ins behind and some memberships ambiguous.
    fn merge_with(
        &mut self,
        dice: &mut Dice,
        people: &[SubjectId],
        continuing: SubjectId,
        doubts: bool,
    ) -> Result<&'static str, IdentityError> {
        let others: Vec<_> = people
            .iter()
            .filter(|who| **who != continuing)
            .cloned()
            .collect();
        let Some(duplicate) = dice.pick(&others) else {
            return Err(IdentityError::UnknownSubject {
                subject: "nobody".to_owned(),
            });
        };
        self.trace
            .push(format!("merge {duplicate:?} into {continuing:?}"));
        let rebind = self
            .register
            .memberships_of(&duplicate)
            .flat_map(|held| self.register.provider_bindings_of(&held.membership_id))
            .filter(|row| row.state == BindingState::Active && !(doubts && dice.one_in(4)))
            .map(|row| row.binding_id.clone())
            .collect();
        let name = self.fresh("merge");
        self.register.open_resolution_case(
            &adjudicator(),
            &duplicate,
            case(&name),
            DuplicateRiskDecision::SuspectedDuplicate,
            "review",
        )?;
        let merge = MergeAuthorization {
            case: case(&name),
            continuing: continuing.clone(),
            duplicate: duplicate.clone(),
            rebind,
        };
        let before = self.before();
        let left_out = self.register.sign_ins_left_out(&merge);
        let record = self
            .register
            .merge_persons_at(&adjudicator(), merge, self.now)?;
        for binding in left_out {
            assert!(self.register.binding(&binding).unwrap().state != BindingState::Active);
        }
        self.carried
            .extend(record.memberships.iter().filter_map(|row| {
                let to = indexes::merge_target(&row.outcome)?;
                Some((row.origin_membership.clone(), to.clone()))
            }));
        let register = &self.register;
        let moved = record
            .bindings
            .iter()
            .filter(|row| {
                matches!(row.outcome, MergeBindingOutcome::Rebound { .. })
                    && !is_account_name(register.binding(&row.origin_binding).unwrap())
            })
            .map(|row| row.origin_membership.clone())
            .collect();
        let assignments = record
            .memberships
            .into_iter()
            .map(|row| {
                let subject = row.origin_subject;
                let to = match row.outcome {
                    _ if doubts && dice.one_in(8) => SplitAssignment::Ambiguous,
                    MergeMembershipOutcome::RemainedCurrent => {
                        SplitAssignment::RemainsWith { subject }
                    }
                    _ => SplitAssignment::AssignTo { subject },
                };
                (row.origin_membership, to)
            })
            .collect();
        self.merges.push(Merged {
            continuing,
            duplicate,
            split: SplitAuthorization {
                case: case(&format!("split-{name}")),
                merge_case: record.case,
                assignments,
            },
            listed: false,
            repaired: false,
            moved,
        });
        self.merged(&before);
        Ok("merge")
    }

    fn split(&mut self, dice: &mut Dice) -> Result<&'static str, IdentityError> {
        let standing: Vec<_> = (0..self.merges.len())
            .filter(|at| !self.merges[*at].repaired)
            .collect();
        let Some(at) = dice.pick(&standing) else {
            return Ok("nothing");
        };
        let merge = self.merges[at].clone();
        if !merge.listed && dice.one_in(3) {
            self.trace
                .push(format!("listed split {:?}", merge.split.case));
            let keys = self.keys_before_split();
            self.register.settle_listed_split(
                &policy(),
                &merge.split.merge_case,
                self.now,
                &BTreeMap::new(),
                &ListedLeaves::default(),
            )?;
            self.merges[at].listed = true;
            self.keys_after_split(&keys);
            return Ok("listed split");
        }
        self.repair(at)
    }

    fn repair(&mut self, at: usize) -> Result<&'static str, IdentityError> {
        let merge = self.merges[at].clone();
        self.trace.push(format!("split {:?}", merge.split.case));
        // What a return gave stays theirs, unless the split leaves open whose something is. Only
        // whoever it separates has no sign-in afterwards, or who was leaving that account.
        let separated = self.people(&merge.duplicate);
        let decided = !merge
            .split
            .assignments
            .values()
            .any(|to| *to == SplitAssignment::Ambiguous);
        let given: Vec<_> = self
            .owners
            .iter()
            .map(|(sub, owner)| ((CORE, sub.clone()), owner.clone()))
            .filter(|(at, owner)| {
                let ordinary =
                    |cap: SubjectCapability| cap.class() == SubjectSessionClass::Ordinary;
                decided && !separated.contains(owner) && self.session(at).is_some_and(ordinary)
            })
            .collect();
        let before = self.before();
        let keys = self.keys_before_split();
        let origins: Vec<_> = merge.split.assignments.keys().cloned().collect();
        // An account that was there before is as if nothing had been merged into it, where the
        // split says whose the other one is and no sign-in had come along.
        for (origin, to) in &merge.split.assignments {
            if matches!(to, SplitAssignment::AssignTo { .. })
                && !merge.moved.contains(origin)
                && self
                    .register
                    .membership(origin)
                    .unwrap()
                    .successor
                    .is_none()
            {
                self.carried.retain(|(from, _)| from != origin);
            }
        }
        let known: BTreeSet<_> = self
            .register
            .memberships
            .sorted_iter()
            .map(|(id, _)| id.clone())
            .collect();
        self.register.split_merge_at(
            &adjudicator(),
            merge.split,
            self.now,
            merge.listed.then(SplitDepartureEvidence::default).as_ref(),
            &BTreeMap::new(),
        )?;
        self.merges[at].repaired = true;
        self.separated(at, &before);
        self.keys_after_split(&keys);
        for origin in origins {
            // What the merge opened for it. An account that was there already stays its holder's.
            let successor = &self.register.membership(&origin).unwrap().successor;
            let targets: Vec<_> = successor.iter().cloned().collect();
            for (id, row) in self.register.memberships.sorted_iter() {
                let was = self.register.membership(&origin).unwrap();
                if !known.contains(id)
                    && row.subject == was.subject
                    && row.application == was.application
                {
                    self.carried.push((origin.clone(), id.clone()));
                    self.carried
                        .extend(targets.iter().map(|from| (from.clone(), id.clone())));
                }
                if targets.contains(id) && row.state == MembershipState::Suspended {
                    self.doubtful.insert(id.clone());
                }
            }
        }
        for (at, owner) in given {
            let holder = self.session(&at).map(|cap| cap.subject.clone());
            assert!(
                holder.is_some_and(|who| self.people(&who).contains(&owner)),
                "{owner:?} loses {at:?}, which a return gave: {:#?}",
                self.trace
            );
        }
        Ok(if merge.listed {
            "repeated split"
        } else {
            "split"
        })
    }

    /// Whether anybody ever signed in to the account that `membership` holds now.
    fn was_used(&self, membership: &MembershipId) -> bool {
        let mut seen = BTreeSet::new();
        let mut open = vec![membership];
        while let Some(id) = open.pop() {
            if seen.insert(id) {
                open.extend(
                    self.carried
                        .iter()
                        .filter(|(_, to)| to == id)
                        .map(|(from, _)| from),
                );
            }
        }
        seen.into_iter().any(|id| self.used.contains(id))
    }

    /// Whoever has no account at the product joins it, again or for the first time.
    fn join(&mut self, who: &SubjectId) -> Result<&'static str, IdentityError> {
        if self
            .register
            .pair_reserving_membership(who, &application(APP_A))
            .is_some()
        {
            return Ok("nothing");
        }
        self.trace.push(format!("{who:?} joins the product"));
        let earlier: Vec<_> = self
            .register
            .memberships_of(who)
            .filter(|row| row.application == application(APP_A))
            .map(|row| row.membership_id.clone())
            .collect();
        let joined = self.register.join_application(
            &provisioner(),
            who,
            &application(APP_A),
            CreationRoute::DirectSignup,
        )?;
        self.carried
            .extend(earlier.into_iter().map(|from| (from, joined.clone())));
        Ok("joined")
    }

    /// The product invites somebody to an account, and a stranger takes the invitation up.
    fn invite(&mut self, dice: &mut Dice, who: &SubjectId) -> Result<&'static str, IdentityError> {
        let live: Vec<_> = self
            .register
            .memberships_of(who)
            .filter(|row| row.state.is_pair_reserving() && row.application == application(APP_A))
            .map(|row| row.membership_id.clone())
            .collect();
        let Some(id) = dice.pick(&live) else {
            return Ok("nothing");
        };
        self.trace.push(format!("invite to {id:?} of {who:?}"));
        self.let_in(&id)?;
        Ok("invited")
    }

    fn let_in(&mut self, id: &MembershipId) -> Result<(), IdentityError> {
        let sub = self.fresh("invited");
        let login = login(&self.register, &(APP_A, sub.clone()), self.now);
        self.register
            .issue_invitation(&provisioner(), id, &secret(9), self.now)?;
        self.register
            .redeem_invitation(&secret(9).expose_once(), login, self.now)?;
        self.accounts.insert(sub);
        Ok(())
    }

    /// An adjudicator gives back an account the split left open, without a word about whose it
    /// is.
    fn reactivate_doubtful(&mut self, dice: &mut Dice) -> Result<&'static str, IdentityError> {
        let open: Vec<_> = self
            .doubtful
            .iter()
            .filter(|id| {
                self.register.membership(id).unwrap().state == MembershipState::Suspended
                    && !self.held.contains(id)
            })
            .cloned()
            .collect();
        let Some(id) = dice.pick(&open) else {
            return Ok("nothing");
        };
        self.trace.push(format!("reactivate doubtful {id:?}"));
        self.register.transition_membership(
            &adjudicator(),
            &id,
            MembershipTransition::Reactivate,
            "decided",
        )?;
        self.doubtful.remove(&id);
        Ok("reactivated after an ambiguous split")
    }

    /// Whatever became of it since, nobody is invited to an account somebody signed in to.
    fn invites_to_nothing_used(&self, sessions: &[(SignIn, SubjectId, SubjectSessionClass)]) {
        for (id, row) in self.register.memberships.sorted_iter() {
            if row.application != application(APP_A) {
                continue;
            }
            if !self.was_used(id) {
                // Whoever signs in elsewhere is invited to an account nobody used, unless they, or
                // somebody merged into them, used an earlier one there or linked one.
                let person = self.register.person(&row.subject).unwrap();
                let earlier = self
                    .people(&row.subject)
                    .iter()
                    .flat_map(|who| self.register.memberships_of(who))
                    .any(|held| {
                        held.application == row.application && self.was_used(&held.membership_id)
                    });
                assert!(
                    earlier
                        || self.linked_there(&row.subject)
                        || !person.control.is_current()
                        || !matches!(
                            row.state,
                            MembershipState::Active | MembershipState::Provisional
                        )
                        || !sessions.iter().any(|(_, who, class)| {
                            who == &row.subject && *class == SubjectSessionClass::Ordinary
                        })
                        || self.clone().let_in(id).is_ok(),
                    "nobody used {id:?} of {:?}, and no invitation opens it: {:#?}",
                    row.subject,
                    self.trace
                );
                continue;
            }
            assert!(
                self.clone().let_in(id).is_err(),
                "an invitation opens {id:?} of {:?}: {:#?}",
                row.subject,
                self.trace
            );
        }
    }

    fn hold(&mut self, dice: &mut Dice, who: &SubjectId) -> Result<&'static str, IdentityError> {
        let live: Vec<_> = self
            .register
            .memberships_of(who)
            .filter(|row| row.state.is_pair_reserving())
            .map(|row| (row.membership_id.clone(), row.state))
            .collect();
        let Some((id, state)) = dice.pick(&live) else {
            return Ok("nothing");
        };
        let transition = match state {
            MembershipState::Restricted => MembershipTransition::Unrestrict,
            MembershipState::Suspended => MembershipTransition::Reactivate,
            _ if dice.one_in(2) => MembershipTransition::Suspend,
            _ => MembershipTransition::Restrict,
        };
        self.trace.push(format!("{transition:?} {id:?}"));
        self.register
            .transition_membership(&policy(), &id, transition, "conduct")?;
        Ok(
            if matches!(
                transition,
                MembershipTransition::Suspend | MembershipTransition::Restrict
            ) {
                self.held.insert(id);
                "hold"
            } else {
                self.held.remove(&id);
                "lifted hold"
            },
        )
    }

    /// Ask for a return with a new provider account, for everything `who` has, naming every
    /// hold where `lift`, else only an open leave of the RataHQ account. `told` records the
    /// notice at once.
    fn approve(
        &mut self,
        who: &SubjectId,
        lift: bool,
        told: bool,
    ) -> Result<&'static str, IdentityError> {
        let sub = self.fresh("new");
        self.accounts.insert(sub.clone());
        self.trace
            .push(format!("approve return {who:?} {sub} {lift} {told}"));
        let id = ReturnId::new(sub.as_str()).unwrap();
        let request = self.register.return_commitment(
            &login(&self.register, &(CORE, sub.clone()), self.now),
            self.now,
        )?;
        let rows = self.register.returnable_memberships(who);
        let memberships = rows.iter().map(|row| row.membership.clone()).collect();
        let lifted: BTreeSet<_> = rows
            .iter()
            .flat_map(|row| row.holds.iter().map(|hold| (row.membership.clone(), *hold)))
            .filter(|(id, hold)| {
                let app = &self.register.membership(id).unwrap().application;
                if *hold == ReturnHold::Leaving {
                    app == &application(CORE)
                } else {
                    lift
                }
            })
            .collect();
        let overrules = self
            .register
            .return_status(who, self.now)
            .filter(|status| status.state == ReturnState::Stopped)
            .map(|status| status.return_id);
        let overrules = overrules.filter(|_| {
            self.register
                .person(who)
                .unwrap()
                .stopped_return
                .as_ref()
                .is_some_and(|stopped| !stopped.expired)
        });
        let superseded = self.register.superseded_alone(who);
        let proposer = ActorRef::new("adjudicator-third").unwrap();
        let check = Some(PersonCheck::KnownInPerson);
        // Nobody can be told in some of those without a notice: their wait begins at once.
        let contact = if told || self.trace.len().is_multiple_of(2) {
            ReturnContact::ApplicationRecord
        } else {
            ReturnContact::NoneOnRecord
        };
        let approval = |check| ReturnApproval {
            return_id: &id,
            subject: who,
            request: &request,
            confirmed_request: &request,
            memberships: &memberships,
            superseded: &superseded,
            lifted: &lifted,
            contact,
            proposer: &proposer,
            proposer_reason_class: "lost-access",
            proposer_check: check,
            approver_check: check,
            overrules: overrules.as_ref(),
        };
        let alone = RoleCapability::of_approved_return(proposer.clone());
        assert!(
            self.register
                .approve_return(&alone, approval(check), "alone", self.now)
                .is_err()
        );
        // Whoever took a sign-in of this person away does not give the account to somebody.
        for (binding, by) in self
            .taken
            .iter()
            .flat_map(|(binding, takers)| takers.iter().map(move |by| (binding, by)))
        {
            let row = self.register.binding(binding).unwrap();
            let of = &self.holder(&row.membership_id);
            let by = RoleCapability::of_approved_return(by.clone());
            assert!(
                of != who
                    || self
                        .register
                        .clone()
                        .approve_return(&by, approval(check), "taker", self.now)
                        .is_err(),
                "{by:?} approves for {who:?}: {:#?}",
                self.trace
            );
        }
        if self.register.return_ground(who) == Ok(ReturnGround::NoSignIn) {
            assert!(
                self.register
                    .approve_return(&approver(), approval(None), "not-checked", self.now)
                    .is_err()
            );
        }
        let own: Vec<_> = self
            .sessions()
            .into_iter()
            .filter(|(_, of, _)| of == who)
            .collect();
        self.register
            .approve_return(&approver(), approval(check), "person-checked", self.now)?;
        self.spoiled.remove(who);
        for (at, ..) in own {
            assert!(
                overrules.is_some() || self.session(&at).is_some(),
                "{at:?} cannot object for {who:?}: {:#?}",
                self.trace
            );
        }
        if told {
            self.register
                .tell_of_return(&adjudicator(), who, &id, self.now)?;
        }
        let named = lifted
            .iter()
            .filter(|(_, hold)| *hold != ReturnHold::Leaving)
            .map(|(id, _)| id.clone())
            .collect();
        let early = login(&self.register, &(CORE, sub.clone()), self.now);
        assert!(self.register.complete_return(early, self.now).is_err());
        self.asked.insert(who.clone(), (sub, id, named));
        Ok("approved return")
    }

    fn complete(&mut self, who: &SubjectId) -> Result<&'static str, IdentityError> {
        let Some((sub, _, named)) = self.asked.get(who).cloned() else {
            return Ok("nothing");
        };
        self.trace.push(format!("complete return {who:?} {sub}"));
        let old: BTreeSet<_> = self
            .people(who)
            .iter()
            .flat_map(|who| {
                let signed = self.signed.get(who).into_iter().flatten();
                signed.chain(self.closed.get(who).into_iter().flatten())
            })
            .cloned()
            .collect();
        if let Some((app, other)) = old.iter().next()
            && *app == CORE
        {
            let wrong = login(&self.register, &(CORE, other.clone()), self.now);
            // It completes nothing, or the return of somebody else who asked with it.
            if let Ok(done) = self.register.clone().complete_return(wrong, self.now) {
                let asked = self.asked.iter().find(|(_, asked)| &asked.0 == other);
                assert!(
                    asked.is_some_and(|(of, asked)| of != who && asked.1 == done.return_id),
                    "{other} completes {done:?} for {who:?}: {:#?}",
                    self.trace
                );
            }
        }
        let login = login(&self.register, &(CORE, sub.clone()), self.now);
        self.register.complete_return(login, self.now)?;
        assert!(
            !self.spoiled.contains(who),
            "{who:?} comes back after one alone took a sign-in: {:#?}",
            self.trace
        );
        self.asked.remove(who);
        self.forget_keys(who);
        self.closed.entry(who.clone()).or_default().extend(old);
        for id in named {
            self.held.remove(&id);
        }
        // The person really is back, with the names the compromise took and no other.
        let cap = self.session(&(CORE, sub.clone())).unwrap();
        assert_eq!(&cap.subject, who);
        self.owners.insert(sub, who.clone());
        for name in self.due.remove(who).unwrap_or_default() {
            let name = self.register.binding(&name).unwrap();
            let on = self.register.membership(&name.membership_id).unwrap();
            assert!(
                on.state != MembershipState::Active || name.state != BindingState::Quarantined,
                "{who:?} does not get {:?} back: {:#?}",
                name.key,
                self.trace
            );
        }
        let register = &self.register;
        self.taken.retain(|binding, _| {
            let row = register.binding(binding).unwrap();
            &register.membership(&row.membership_id).unwrap().subject != who
        });
        for id in std::mem::take(&mut self.cut) {
            let ended = register.membership(&id).unwrap();
            assert!(!ended.state.is_pair_reserving());
            if &ended.subject != who {
                self.cut.insert(id);
            }
        }
        Ok("returned")
    }

    fn check(&mut self) {
        let _steps = Steps(self.trace.clone());
        let sessions = self.observe();
        for (at, who, class) in &sessions {
            // One that only finishes a leave is of an account that was being left with it.
            assert!(
                *class == SubjectSessionClass::Departure
                    || !self
                        .people(who)
                        .iter()
                        .any(|who| self.closed.get(who).is_some_and(|old| old.contains(at))),
                "{at:?} signs in as {who:?} again: {:#?}",
                self.trace
            );
        }
        self.check_links(&sessions);
        self.check_keys();
        self.forget_what_came_back();
        for id in &self.ended {
            assert!(
                !self
                    .register
                    .membership(id)
                    .unwrap()
                    .state
                    .is_pair_reserving(),
                "{id:?} is open again: {:#?}",
                self.trace
            );
        }
        for id in &self.held {
            let state = self.register.membership(id).unwrap().state;
            assert!(
                !matches!(
                    state,
                    MembershipState::Active | MembershipState::Provisional
                ),
                "nobody lifted the hold on {id:?}: {:#?}",
                self.trace
            );
        }
        for (_, row) in self.register.bindings.sorted_iter() {
            assert!(
                row.state != BindingState::Active || !self.disputed.contains(&row.key),
                "nobody decided about {:?} again: {:#?}",
                row.key,
                self.trace
            );
        }
        for (at, who, _) in sessions.iter().filter(|(at, ..)| at.0 == CORE) {
            assert!(
                self.owners
                    .get(&at.1)
                    .is_none_or(|owner| self.people(who).contains(owner)),
                "what a return gave opens the account of {who:?}: {:#?}",
                self.trace
            );
        }
        self.invites_to_nothing_used(&sessions);
        assert_whole_state_eq(&rows_roundtrip(&self.register), &self.register);
        for who in self.canonical() {
            let own: Vec<_> = sessions.iter().filter(|(_, of, _)| of == &who).collect();
            if own.is_empty() {
                self.clone().comes_back(&who);
            } else if self.register.open_return(&who).is_some() {
                self.only_objects(&who, &own);
            } else {
                self.is_not_locked_out(&who, &own);
                if let Some((at, ..)) = own.iter().find(|(at, ..)| at.0 == CORE) {
                    self.links_nothing_closed(&who, at);
                }
            }
        }
    }

    /// Whoever can sign in, if only to finish a leave, gets no return for a missing sign-in. Who
    /// can do no more than that comes back once the compromise is recorded.
    fn is_not_locked_out(
        &self,
        who: &SubjectId,
        own: &[&(SignIn, SubjectId, SubjectSessionClass)],
    ) {
        let ground = self.register.return_ground(who).ok();
        assert!(
            ground != Some(ReturnGround::NoSignIn)
                && (ground.is_none() || !own.iter().any(|(at, ..)| at.0 == CORE)),
            "{who:?} signs in, and still {ground:?}: {:#?}",
            self.trace
        );
        if own
            .iter()
            .all(|(.., class)| *class == SubjectSessionClass::Departure)
            && self.register.person(who).unwrap().control.is_current()
        {
            let mut taken_over = self.clone();
            taken_over.compromise(&adjudicator(), who).unwrap();
            taken_over.comes_back(who);
        }
    }

    /// The returned person cannot link again what the return closed.
    fn links_nothing_closed(&self, who: &SubjectId, at: &SignIn) {
        let closed = self.closed.get(who).into_iter().flatten();
        let Some(old) = closed.into_iter().find(|old| old.0 == CORE) else {
            return;
        };
        let Ok(cap) = self.stepped(at, StepUpAction::Link) else {
            return;
        };
        let login = login(&self.register, old, self.now);
        assert!(
            self.register
                .clone()
                .link_binding_from_login(&cap, who, login, self.now)
                .is_err(),
            "{who:?} links {old:?} again: {:#?}",
            self.trace
        );
    }

    /// While a return is open a sign-in stops it, and does nothing else.
    fn only_objects(&self, who: &SubjectId, own: &[&(SignIn, SubjectId, SubjectSessionClass)]) {
        for (at, ..) in own {
            let mut world = self.clone();
            if let Ok(cap) = world.stepped(at, StepUpAction::Leave) {
                let on = cap.membership().unwrap().clone();
                assert!(
                    world.register.close_departure(&cap, &on).is_err(),
                    "{at:?} finishes a leave: {:#?}",
                    self.trace
                );
            }
            let cap = world.session(at).unwrap();
            world.register.contest_recovery(&cap, self.now).unwrap();
            if world.asked.contains_key(who) {
                world.refuses_completion(who);
            }
        }
    }

    /// Nobody can sign in as `who`: two adjudicators can bring them back, unless they left.
    fn comes_back(mut self, who: &SubjectId) {
        let row = self.register.person(who).unwrap().clone();
        if !self
            .register
            .memberships_of(who)
            .any(|row| row.state.is_pair_reserving())
            && row.separated_by_split.is_none()
            && !self
                .register
                .memberships_of(who)
                .any(|row| self.cut.contains(&row.membership_id))
        {
            // Their own finished leaves ended everything, so they may join again.
            assert!(
                self.register.memberships_of(who).any(|row| matches!(
                    row.state,
                    MembershipState::Terminated | MembershipState::Tombstoned
                )),
                "{who:?} has nothing left: {:#?}",
                self.trace
            );
            return;
        }
        if let Some((_, id, _)) = self.asked.get(who).cloned() {
            let _ = self
                .register
                .stop_return(&adjudicator(), who, &id, "again", self.now);
        }
        self.now += 4 * DAY;
        if self.register.person(who).unwrap().control == ControlState::RecoveryHeld {
            self.register
                .complete_recovery(&approver(), who, self.now)
                .unwrap_or_else(|e| panic!("{who:?} stays held, {e}: {:#?}", self.trace));
            self.due.remove(who);
        }
        // Without the return or the recovery they may be able to finish a leave again.
        let sessions = self.sessions();
        let own: Vec<_> = sessions.iter().filter(|(_, of, _)| of == who).collect();
        if !own.is_empty() {
            self.is_not_locked_out(who, &own);
            return;
        }
        if let Err(error) = self.approve(who, true, true) {
            panic!("no way back for {who:?}, {error}: {:#?}", self.trace);
        }
        self.now += 4 * DAY;
        if let Err(error) = self.complete(who) {
            panic!("{who:?} does not come back, {error}: {:#?}", self.trace);
        }
    }
}

/// `backup` is restored, and the list brings back what happened since.
fn restore(listed: &restarts::Listed, mut backup: World, last: &World) -> World {
    let _steps = Steps(last.trace.clone());
    let closings = &listed.closings;
    let (before, _) = listed.start_open(&backup.register, last.now).unwrap();
    (backup.register, _) = listed.start(&backup.register, last.now).unwrap();
    let after = &backup.register;
    for id in &closings.over {
        assert!(after.open_return_by_id(id).is_none());
    }
    let sessions = backup.sessions();
    for closed in closings.open_in(&before) {
        let who = &closed.subject;
        let person = after.person(who).unwrap();
        assert_eq!(person.control(), ControlState::Compromised);
        assert!(closed.closures.iter().all(|(id, closure)| {
            person.closures().get(id) == Some(closure)
                && closure.recorders.is_subset(&person.listed_recorders)
        }));
        assert!(!sessions.iter().any(|(_, of, _)| of == who), "{who:?}");
        // Whoever had finished every leave by then has nothing to come back to.
        if before
            .require_returnable(before.person(who).unwrap())
            .is_ok()
        {
            assert_eq!(
                after.return_ground(who),
                Ok(ReturnGround::Compromised),
                "{who:?}"
            );
        }
        if closed.closures.values().any(|closure| closure.for_good) {
            assert!(!after.has_passkeys(who, last.now));
            for held in after.memberships_of(who) {
                assert!(!after.recovery_codes.contains_key(&held.membership_id));
                assert!(
                    after
                        .provider_bindings_of(&held.membership_id)
                        .all(|binding| binding.state.is_terminal()
                            || binding.state == BindingState::Transferred)
                );
            }
        }
    }
    for (at, who, _) in &sessions {
        assert!(
            !last
                .closed
                .get(who)
                .is_some_and(|closed| closed.contains(at)),
            "{at:?} signs in as {who:?} again"
        );
    }
    // The next start finds nothing more to do.
    let mut again = rows_roundtrip(after);
    assert!(!closings.settle(&mut again, last.now).unwrap());
    assert_whole_state_eq(&again, after);
    backup
}

/// One order of up to `steps` commands. Counts in `done` how often each was carried out.
fn run(seed: u64, steps: u64, starts: &[World], done: &mut BTreeMap<&'static str, usize>) {
    let mut world = starts[seed as usize % starts.len()].clone();
    world.trace.push(format!("seed {seed}"));
    let mut dice = Dice(seed);
    // A backup of every point so far, and the removals list, which goes on.
    let mut backups = vec![(0, world.register.clone())];
    let mut listed = restarts::Listed::default();
    listed.follow(&world.register);
    // One of them is looked at more closely. Drawn on its own, so that it changes nothing about
    // the order.
    let restored = Dice(!seed).below(steps as usize) as u64;
    let mut backup = world.clone();
    for step in 1..=steps {
        if step == restored + 1 {
            backup = world.clone();
        }
        // A command of several parts counts only as a whole.
        let mut next = world.clone();
        next.now += [60, DAY, 4 * DAY][dice.below(3)];
        // Draw again where there is nothing of the kind to do.
        let what = loop {
            match next.step(&mut dice) {
                Ok("nothing") => {}
                done => break done,
            }
        };
        match what {
            Ok(what) => {
                *done.entry(what).or_default() += 1;
                if next.keys_back > world.keys_back {
                    *done.entry("a passkey came back").or_default() +=
                        next.keys_back - world.keys_back;
                }
                if next.back > world.back {
                    *done.entry("a sign-in came back").or_default() += next.back - world.back;
                }
                world = next;
                world.check();
                listed.follow(&world.register);
                backups.push((step, world.register.clone()));
            }
            Err(error) => {
                world.now = next.now;
                world.count = next.count;
                world.codes = next.codes;
                if std::env::var("RETURN_ORDERS_REFUSED").is_ok() {
                    println!("{:?}: {error}", next.trace.last());
                }
            }
        }
    }
    // Only a copy has one that waits.
    assert!(world.register.removed_sign_ins_open().is_empty());
    restart(&world, &backups, &listed, done);

    let mut other = restore(&listed, backup, &world);

    // The restored copy goes on for a while. Then the one given up comes back instead.
    other.now = other.now.max(world.now);
    // Names of its own from here on.
    other.count += 10_000;
    let mut dice = Dice(!seed);
    let people = other.canonical();
    let who = people[dice.below(people.len())].clone();
    let compromised = other.compromise(&adjudicator(), &who).is_ok();
    if dice.one_in(2) && other.approve(&who, true, true).is_ok() {
        other.now += 4 * DAY;
        if other.complete(&who).is_ok() {
            *done.entry("completed in the other line").or_default() += 1;
        }
    }
    listed.follow(&other.register);
    if compromised && !listed.closings.open_in(&world.register).is_empty() {
        *done.entry("closed across two lines").or_default() += 1;
    }
    restore(&listed, world, &other);
}

/// What a restore must keep: an unlink left a sign-in closed for one of these reasons.
const SHUT_BY_RETURN: &str = "a restore kept a sign-in closed that a return had closed";
const SHUT_BY_USE: &str = "a restore kept a sign-in closed that was in use elsewhere";

/// Start each of `backups`, with the number of steps before it, with the list of what happened
/// since.
fn restart(
    world: &World,
    backups: &[(u64, IdentityRegister)],
    listed: &restarts::Listed,
    done: &mut BTreeMap<&'static str, usize>,
) {
    let _steps = Steps(world.trace.clone());
    if world.refused_merges > 0 {
        *done
            .entry("refused a merge with somebody merged away")
            .or_default() += world.refused_merges;
    }
    for (after, backup) in backups {
        let (copy, again) = listed.start(backup, world.now).unwrap_or_else(|error| {
            panic!("the copy from after step {after} does not start: {error}")
        });
        world.keeps_removed(backup, &copy, listed, done);
        if !world.shut.is_empty() {
            let mut started = world.clone();
            started.register = copy;
            for ((at, account), why) in &world.shut {
                let cap = started.session(at);
                assert!(
                    cap.is_none_or(|cap| cap.membership() != Some(account)),
                    "{at:?} opens {account:?} again in the copy from after step {after}"
                );
                *done.entry(why).or_default() += 1;
            }
        }
        *done.entry("restored and started").or_default() += 1;
        if again.sign_ins > 0 {
            *done
                .entry("a restore closed a removed sign-in again")
                .or_default() += 1;
        }
        if again.closed {
            *done.entry("a restore closed access again").or_default() += 1;
        }
        if again.closed && again.links > 0 {
            *done
                .entry("a restore closed access and ended a link again")
                .or_default() += 1;
        }
        if again.closed && again.unlinks > 0 {
            *done
                .entry("a restore closed access and repeated an unlink")
                .or_default() += 1;
        }
        if again.links > 0 {
            *done.entry("a restore ended a link again").or_default() += 1;
        }
        if again.unlinks > 0 {
            *done.entry("a restore repeated an unlink").or_default() += 1;
        }
        if again.links > 1 {
            *done
                .entry("a restore ended several links again")
                .or_default() += 1;
        }
    }
}

/// Runs the usual `seeds` orders of up to `steps` commands, or what the environment sets for a
/// longer search by hand: `name`, `name_FROM` and `name_STEPS`.
fn run_all(name: &str, starts: &[World], seeds: u64, steps: u64) -> BTreeMap<&'static str, usize> {
    let mut done = BTreeMap::<&str, usize>::new();
    let set = |name: &str, usual| std::env::var(name).map_or(usual, |n| n.parse::<u64>().unwrap());
    let first = set(&format!("{name}_FROM"), 0);
    let (seeds, steps) = (set(name, seeds), set(&format!("{name}_STEPS"), steps));
    let seeds: Vec<u64> = (first..first + seeds).collect();
    // Each order stands alone, so they run side by side.
    std::thread::scope(|scope| {
        let parts: Vec<_> = (0..4)
            .map(|part| {
                let own = seeds.iter().skip(part).step_by(4);
                scope.spawn(move || {
                    let mut done = BTreeMap::new();
                    for seed in own {
                        run(*seed, steps, starts, &mut done);
                    }
                    done
                })
            })
            .collect();
        for part in parts {
            for (what, times) in part.join().unwrap() {
                *done.entry(what).or_default() += times;
            }
        }
    });
    println!("{done:#?}");
    done
}

#[test]
fn no_order_of_commands_strands_a_person_or_revives_a_sign_in() {
    let done = run_all("RETURN_ORDERS", &World::starts(), 140, 14);
    // The orders reach what they are for.
    for what in [
        "merge",
        "split",
        "listed split",
        "repeated split",
        "leave",
        "finished leave",
        "compromise",
        "code",
        "recovery",
        "returned",
        "stopped return",
        "unlinked",
        "hold",
        "sign-up",
        "decided leave",
        "disputed name",
        "took a sign-in away",
        "took a sign-in away during a return",
        "superseded",
        "superseded during a return",
        "restored sign-in",
        "objected",
        "objected by code",
        "expired return",
        "late notice",
        "joined",
        "invited",
        "reactivated after an ambiguous split",
        "a restore closed access again",
    ] {
        assert!(done.contains_key(what), "no {what} in {done:?}");
    }
}

/// A backup from before a split still has the merge, which the removals list says is undone.
/// What is recorded there about the one person says nothing about the other.
#[test]
fn a_compromise_beside_an_undone_merge_closes_nobody_else() {
    let mut world = World::new();
    let (alice, alias) = (subject("alice"), subject("alias"));
    let product = (APP_A, "alias".to_owned());
    let mut listed = restarts::Listed::default();
    listed.follow(&world.register);
    let mut apart = world.clone();
    world
        .merge_with(
            &mut Dice(0),
            std::slice::from_ref(&alias),
            alice.clone(),
            false,
        )
        .unwrap();
    let mut merged = world.clone();
    world.repair(0).unwrap();
    listed.follow(&world.register);

    merged.register = listed.start(&merged.register, world.now).unwrap().0;
    merged.merges[0].listed = true;
    assert_eq!(merged.register.standing_merges().count(), 1);
    merged.compromise(&adjudicator(), &alice).unwrap();
    listed.follow(&merged.register);
    let closed = |world: &World, who| !world.register.person(who).unwrap().closures.is_empty();
    assert!(closed(&merged, &alice));
    assert!(!closed(&merged, &alias));

    // From before the merge.
    assert!(apart.session(&product).is_some());
    apart.register = listed.start(&apart.register, world.now).unwrap().0;
    assert!(closed(&apart, &alice));
    assert!(!closed(&apart, &alias));
    assert!(apart.session(&product).is_some());
}

impl World {
    /// The person who signs in with `at` leaves the account there, and finishes that.
    fn leaves_for_good(&mut self, at: &SignIn, who: &SubjectId) {
        self.now += 60;
        self.leave(at, who).unwrap();
        self.now += 60;
        let cap = self.stepped(at, StepUpAction::Leave).unwrap();
        let account = cap.membership().unwrap().clone();
        self.register.close_departure(&cap, &account).unwrap();
        self.observe();
    }

    /// The RataHQ sign-in of `who`.
    fn core_sign_in_of(&self, who: &SubjectId) -> Option<SignIn> {
        let mut sessions = self.sessions().into_iter();
        let found = sessions.find(|(at, of, _)| at.0 == CORE && of == who);
        found.map(|(at, ..)| at)
    }

    fn removes_the_only_sign_in_of(&mut self, who: &SubjectId) {
        self.now += 60;
        let at = self.core_sign_in_of(who).unwrap();
        self.take_off(&at, &at).unwrap();
        assert_eq!(self.core_sign_in_of(who), None);
    }

    /// Alice was merged into alias by mistake, who came back by a return. An adjudicator ended
    /// alias' own account, and they came back once more, to the one that was alice's. They
    /// removed its only sign-in on purpose, or are `leaving` it. The merge is about to be undone.
    fn alias_before_the_split(leaving: bool) -> Self {
        let alias = subject("alias");
        let mut world = Self::starts().remove(3);
        let own = world.register.memberships_of(&alias);
        let own = own.map(|row| row.membership_id.clone()).min().unwrap();
        world.removes_the_only_sign_in_of(&alias);
        world
            .register
            .transition_membership(
                &adjudicator(),
                &own,
                MembershipTransition::Supersede,
                "disputed",
            )
            .unwrap();
        world.cut.insert(own);
        world.observe();
        world.now += DAY;
        world.approve(&alias, true, true).unwrap();
        world.now += 4 * DAY;
        assert_eq!(world.complete(&alias), Ok("returned"));
        if leaving {
            world.now += 60;
            let at = world.core_sign_in_of(&alias).unwrap();
            world.leave(&at, &alias).unwrap();
        } else {
            world.removes_the_only_sign_in_of(&alias);
        }
        world.now += 60;
        world
    }
}

/// The split gives alice her account back, and alias has none any more. Removing a sign-in is not
/// leaving, so two adjudicators can bring alias back. Leaving afterwards ends that.
#[test]
fn whoever_loses_their_last_account_to_a_split_can_come_back() {
    let alias = subject("alias");
    let mut world = World::alias_before_the_split(false);
    world.repair(0).unwrap();
    world.observe();
    let live = |row: &MembershipRecord| row.state.is_pair_reserving();
    assert!(!world.register.memberships_of(&alias).any(live));
    assert_eq!(
        world.register.return_ground(&alias),
        Ok(ReturnGround::NoSignIn)
    );
    // Whoever records a compromise of them now still cannot let anybody in.
    let mut compromised = world.clone();
    compromised.compromise(&adjudicator(), &alias).unwrap();
    assert_eq!(
        compromised.register.return_ground(&alias),
        Ok(ReturnGround::Compromised)
    );
    let recorders = &compromised
        .register
        .person(&alias)
        .unwrap()
        .compromise_recorders;
    assert_eq!(recorders.len(), 1);
    world.check();
    world.now += DAY;
    world.approve(&alias, true, true).unwrap();
    world.now += 4 * DAY;
    assert_eq!(world.complete(&alias), Ok("returned"));
    let at = world.core_sign_in_of(&alias).unwrap();
    world.check();

    world.leaves_for_good(&at, &alias);
    assert_eq!(
        world.register.return_ground(&alias),
        Err(refused(ReturnRefusal::NotEligible))
    );
    rows_roundtrip(&world.register);
}

/// Alias was leaving the account that the split takes. They can still finish that, and get no way
/// back, neither then nor on a copy from before the split.
#[test]
fn a_split_gives_no_way_back_to_whoever_is_leaving() {
    let alias = subject("alias");
    let gains_nothing = |register: &IdentityRegister| {
        assert_eq!(register.person(&alias).unwrap().separated_by_split, None);
        assert_eq!(
            register.return_ground(&alias),
            Err(refused(ReturnRefusal::NotEligible))
        );
    };
    let mut world = World::alias_before_the_split(true);
    let backup = world.register.clone();
    let mut listed = restarts::Listed::default();
    listed.follow(&world.register);
    world.repair(0).unwrap();
    world.observe();
    listed.follow(&world.register);
    gains_nothing(&world.register);
    gains_nothing(&listed.start(&backup, world.now).unwrap().0);

    world.now += 60;
    let at = world.core_sign_in_of(&alias).unwrap();
    let cap = world.stepped(&at, StepUpAction::Leave).unwrap();
    let account = cap.membership().unwrap().clone();
    world.register.close_departure(&cap, &account).unwrap();
    world.observe();
    listed.follow(&world.register);
    gains_nothing(&world.register);
    gains_nothing(&listed.start(&backup, world.now).unwrap().0);
}

/// Alias had left their own account on purpose, and held only alice's, by the mistaken merge. The
/// split takes that, which gives alias nothing.
#[test]
fn a_split_gives_no_way_back_to_whoever_had_left() {
    let alias = subject("alias");
    let mut world = World::new();
    let people = world.canonical();
    world
        .merge_with(&mut Dice(4), &people, alias.clone(), false)
        .unwrap();
    world.observe();
    world.leaves_for_good(&(APP_A, "alias".to_owned()), &alias);
    assert!(world.core_sign_in_of(&alias).is_some());
    world.repair(0).unwrap();
    world.observe();
    let person = world.register.person(&alias).unwrap();
    assert_eq!(person.separated_by_split, None);
    assert_eq!(
        world.register.return_ground(&alias),
        Err(refused(ReturnRefusal::NotEligible))
    );
}

/// Alice was merged into alias, and alias into max, by mistake. The split of the second merge gave
/// alias an account, which a later merge took on to bob, whose own one an adjudicator had ended. Bob
/// came back to it and removed his only sign-in. When alice gets the account back, bob has lost his
/// last one and may still ask for a return.
#[test]
fn whoever_loses_a_later_copy_of_an_account_may_return() {
    let (alice, alias) = (subject("alice"), subject("alias"));
    let mut world = World::new();
    let [max, bob] = ["max", "bob"].map(|who| {
        world.accounts.insert(who.to_owned());
        let sign_in = (CORE, who.to_owned());
        world
            .sign_up_with(&mut Dice(0), std::slice::from_ref(&sign_in))
            .unwrap();
        world.observe();
        world.session(&sign_in).unwrap().subject
    });
    for who in [&max, &bob, &alias] {
        let own = world.register.memberships_of(who).next().unwrap();
        let id = own.membership_id.clone();
        world
            .register
            .transition_membership(&adjudicator(), &id, MembershipTransition::Supersede, "x")
            .unwrap();
        world.cut.insert(id);
    }
    for (who, into, splits) in [
        (&alice, &alias, false),
        (&alias, &max, true),
        (&alias, &bob, false),
    ] {
        world.now += DAY;
        world
            .merge_with(&mut Dice(0), std::slice::from_ref(who), into.clone(), false)
            .unwrap();
        world.observe();
        if splits {
            world.now += DAY;
            world.repair(1).unwrap();
            world.observe();
        }
    }
    world.now += DAY;
    world.approve(&bob, true, true).unwrap();
    world.now += 4 * DAY;
    assert_eq!(world.complete(&bob), Ok("returned"));
    world.observe();
    world.removes_the_only_sign_in_of(&bob);
    world.now += DAY;
    world.repair(0).unwrap();
    let left = world.register.memberships_of(&bob);
    assert_eq!(left.filter(|held| !held.state.is_terminal()).count(), 0);
    assert_eq!(
        world.register.return_ground(&bob),
        Ok(ReturnGround::NoSignIn)
    );
    rows_roundtrip(&world.register);
}

/// Alice was merged into alias by mistake, and alias into zed. The RataHQ account that was alice's
/// goes back to her alone, in both orders of the splits. Alias, who may have come back in between,
/// keeps the sign-in that the return gave.
#[test]
fn a_ratahq_account_goes_back_to_one_person_alone_after_two_mistaken_merges() {
    let (alice, alias) = (subject("alice"), subject("alias"));
    for (first, second, returns) in [(1, 0, false), (1, 0, true), (0, 1, false), (0, 1, true)] {
        let mut world = World::new();
        let own: Vec<_> = world
            .register
            .memberships_of(&alias)
            .map(|row| row.membership_id.clone())
            .collect();
        for id in own {
            world
                .register
                .transition_membership(&adjudicator(), &id, MembershipTransition::Supersede, "x")
                .unwrap();
            world.cut.insert(id);
        }
        let zed = (CORE, "zed".to_owned());
        world.accounts.insert(zed.1.clone());
        world
            .sign_up_with(&mut Dice(0), std::slice::from_ref(&zed))
            .unwrap();
        world.observe();
        let who = world.session(&zed).unwrap();
        let (zed, account) = (who.subject.clone(), who.membership().unwrap().clone());
        world
            .register
            .transition_membership(
                &adjudicator(),
                &account,
                MembershipTransition::Supersede,
                "x",
            )
            .unwrap();
        world.cut.insert(account);
        for (who, into) in [(&alice, &alias), (&alias, &zed)] {
            world
                .merge_with(&mut Dice(4), std::slice::from_ref(who), into.clone(), false)
                .unwrap();
            world.observe();
        }
        let comes_back = |world: &mut World| {
            world.now += DAY;
            world.approve(&alias, true, true).unwrap();
            world.now += 4 * DAY;
            assert_eq!(world.complete(&alias), Ok("returned"));
            world.observe();
        };
        world.now += DAY;
        world.repair(first).unwrap();
        world.observe();
        if returns && first == 1 {
            comes_back(&mut world);
        }
        world.now += DAY;
        world.repair(second).unwrap();
        world.observe();
        if returns && first == 0 {
            comes_back(&mut world);
        }
        world.check();
        let live: Vec<_> = world
            .register
            .memberships
            .sorted_iter()
            .map(|(_, row)| row)
            .filter(|row| row.application == application(CORE) && !row.state.is_terminal())
            .map(|row| row.subject.clone())
            .collect();
        let expected = if returns {
            vec![alice.clone(), alias.clone()]
        } else {
            vec![alice.clone()]
        };
        let sorted: BTreeSet<_> = live.iter().cloned().collect();
        assert_eq!(
            (live.len(), sorted),
            (expected.len(), expected.into_iter().collect()),
            "{first} {returns}"
        );
        assert_eq!(world.core_sign_in_of(&alias).is_some(), returns);
        // Whoever has none left can still ask for a return.
        if !returns {
            assert_eq!(
                world.register.return_ground(&alias),
                Ok(ReturnGround::Split)
            );
        }
        rows_roundtrip(&world.register);
    }
}

/// Alice was merged into alias by mistake, and the backup is from then. After the split alias had
/// a compromise, came back, and may have left for good. The copy knows of the split, so it can be
/// repeated although alias is compromised there. Alias stays compromised.
#[test]
fn a_listed_split_is_repeated_while_the_person_who_goes_on_is_compromised() {
    let (alice, alias) = (subject("alice"), subject("alias"));
    for leaves in [false, true] {
        let mut world = World::new();
        let people = world.canonical();
        world
            .merge_with(&mut Dice(4), &people, alias.clone(), false)
            .unwrap();
        world.observe();
        let mut listed = restarts::Listed::default();
        listed.follow(&world.register);
        let backup = world.clone();
        world.now += 60;
        world.repair(0).unwrap();
        world.observe();
        listed.follow(&world.register);
        world.now += DAY;
        world.compromise(&adjudicator(), &alias).unwrap();
        listed.follow(&world.register);
        world.now += DAY;
        world.approve(&alias, true, true).unwrap();
        world.now += 4 * DAY;
        assert_eq!(world.complete(&alias), Ok("returned"));
        world.observe();
        listed.follow(&world.register);
        while leaves
            && let Some((at, ..)) = world
                .sessions()
                .into_iter()
                .find(|(_, who, class)| who == &alias && *class == SubjectSessionClass::Ordinary)
        {
            world.leaves_for_good(&at, &alias);
            listed.follow(&world.register);
        }

        let mut unknown = backup.clone();
        unknown.compromise(&adjudicator(), &alias).unwrap();
        assert!(matches!(
            unknown.repair(0),
            Err(IdentityError::ControlNotCurrent { .. })
        ));

        let mut copy = backup.clone();
        copy.register = listed.start(&backup.register, world.now).unwrap().0;
        copy.now = world.now;
        copy.merges[0].listed = true;
        let control = |copy: &World| copy.register.person(&alias).unwrap().control();
        assert_eq!(control(&copy), ControlState::Compromised);
        if leaves {
            // Nothing says which of the two left, so the relations are separated and closed.
            assert_eq!(copy.repair(0), Err(IdentityError::SplitDepartureUndecided));
            for to in copy.merges[0].split.assignments.values_mut() {
                if matches!(to, SplitAssignment::AssignTo { .. }) {
                    *to = SplitAssignment::Ambiguous;
                }
            }
        }
        // The split ends the compromise of neither of them.
        let mut both = copy.clone();
        both.register.persons.get_mut(&alice).unwrap().control = ControlState::Compromised;
        assert_eq!(both.repair(0), Ok("repeated split"));
        assert_eq!(
            both.register.person(&alice).unwrap().control(),
            ControlState::Compromised
        );
        assert_eq!(copy.repair(0), Ok("repeated split"));
        assert_eq!(control(&copy), ControlState::Compromised);
        assert!(copy.sessions().iter().all(|(_, who, _)| who != &alias));
        assert_eq!(
            copy.register.person(&alice).unwrap().control(),
            ControlState::Uncontrolled
        );
        let person = copy.register.person(&alice).unwrap();
        assert_eq!(person.disposition(), &PersonDisposition::Canonical);
        assert_eq!(copy.register.return_ground(&alice), Ok(ReturnGround::Split));
        rows_roundtrip(&copy.register);
    }
}
