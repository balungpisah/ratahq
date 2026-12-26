//! Removing a sign-in and adding it again in the generated orders, and what a restore from every
//! earlier point makes of it. What counts is this test's own record of what people did, and which
//! sign-ins open which account: the marks of the register are only compared with that.

use pretty_assertions::assert_eq;

use super::*;

/// Which account each sign-in opens.
type Opens = BTreeMap<SignIn, MembershipId>;

/// By sign-in and account, the step of the last removal, and which memberships were that account
/// until then.
pub(super) type Removals = BTreeMap<(SignIn, MembershipId), (usize, BTreeSet<MembershipId>)>;

/// The issuer of the product's other provider, whose route comes and goes.
const OTHER_ISSUER: &str = "https://other.example";

/// Whether `at` is an account at the product's other provider.
pub(super) fn is_other(at: &SignIn) -> bool {
    at.0 == APP_A && at.1.starts_with("other-")
}

fn with_other_route(register: &mut IdentityRegister, count: usize) {
    let mut route = tokens::route_config(APP_A, &format!("other-{count:03}"));
    route.issuer = OTHER_ISSUER.to_owned();
    route.authorization_endpoint = format!("{OTHER_ISSUER}/authorize");
    route.token_endpoint = format!("{OTHER_ISSUER}/token");
    register
        .register_provider_route(&registry(), &tenant_one(), route)
        .unwrap();
}

/// A login of `sub` at the other provider, verified once.
pub(super) fn other_login(sub: &str) -> VerifiedProviderLogin {
    let mut register = register();
    with_other_route(&mut register, 1);
    let mut claims = tokens::claims(sub);
    claims["iss"] = serde_json::json!(OTHER_ISSUER);
    register
        .verify_provider_login(
            &application(APP_A),
            &ProviderRouteId::new("other-001").unwrap(),
            &tokens::ed_token(&tokens::ed_header(tokens::ED_KID), &claims, 7),
            &login_expectation(),
        )
        .unwrap()
}

/// The last route of the other provider, how many there were, and whether it is live.
pub(super) fn other_route(register: &IdentityRegister) -> (ProviderRouteId, usize, bool) {
    let routes: Vec<_> = register
        .provider_routes
        .sorted_iter()
        .map(|(_, route)| route)
        .filter(|route| route.route().as_str().starts_with("other-"))
        .collect();
    let last = routes.last().unwrap();
    (last.route().clone(), routes.len(), !last.is_withdrawn())
}

impl World {
    /// An order with the commands about sign-ins, which has the other provider from the start.
    fn signing(mut self) -> Self {
        self.signing = true;
        with_other_route(&mut self.register, 1);
        self
    }

    /// The product withdraws the route of its other provider, or has one for it again.
    fn change_other_route(&mut self) -> Result<&'static str, IdentityError> {
        let (route, count, live) = other_route(&self.register);
        if !live {
            self.trace.push("the other provider is back".to_owned());
            with_other_route(&mut self.register, count + 1);
            return Ok("restored a route");
        }
        self.trace.push("the other provider is gone".to_owned());
        let app = application(APP_A);
        self.register
            .withdraw_provider_route(&registry(), &tenant_one(), &app, &route)?;
        Ok("withdrew a route")
    }

    /// Whether the page still counts a sign-in on `account`: one that a login can come through.
    fn counts_a_sign_in_on(&self, account: &MembershipId) -> bool {
        let held = self.register.membership(account).unwrap();
        self.register.provider_bindings_of(account).any(|row| {
            row.state == BindingState::Active
                && matches!(&row.key, BindingKey::ExternalPrincipal(principal)
                    if self.register.route_yields(row, principal, held))
        })
    }

    /// The person who signs in with `by` removes `what` from the same account.
    pub(super) fn take_off(&mut self, by: &SignIn, what: &SignIn) -> Result<(), IdentityError> {
        self.trace.push(format!("unlink {what:?} from {by:?}"));
        let cap = self.stepped(by, StepUpAction::Unlink)?;
        let removed = self.session(what).unwrap();
        self.register
            .unlink_binding(&cap, removed.binding().unwrap())?;
        // It may still finish the leave of another account.
        assert!(
            self.session(what)
                .is_none_or(|cap| cap.class() == SubjectSessionClass::Departure)
        );
        let account = removed.membership().unwrap().clone();
        // Whoever holds it now may take it to any account.
        if what.0 == CORE {
            self.owners.remove(&what.1);
        }
        let known = self.register.with_earlier(&account);
        let gone = (self.trace.len(), known);
        self.taken_off
            .insert((what.clone(), account.clone()), gone.clone());
        // They were told so.
        if !self.counts_a_sign_in_on(&account) {
            self.emptied.insert((what.clone(), account), gone);
        }
        Ok(())
    }

    fn opens(&self) -> Opens {
        let at = self.sign_ins().into_iter();
        at.filter_map(|at| {
            let on = self.session(&at)?.membership()?.clone();
            Some((at, on))
        })
        .collect()
    }

    /// A sign-in that belongs to an account again, even one that is suspended: whatever its person
    /// removed before, that is over.
    pub(super) fn what_came_back(&mut self) {
        let register = &self.register;
        let mut back = BTreeSet::new();
        for (at, from) in self.taken_off.keys() {
            let key = BindingKey::ExternalPrincipal(login(register, at, self.now).principal);
            let holds = |row: &BindingRecord| {
                row.key == key
                    && row.state == BindingState::Active
                    && register.with_earlier(&row.membership_id).contains(from)
            };
            if register.bindings.sorted_iter().any(|(_, row)| holds(row)) {
                back.insert((at.clone(), from.clone()));
            }
        }
        self.taken_off.retain(|gone, _| !back.contains(gone));
        self.emptied.retain(|gone, _| !back.contains(gone));
    }

    /// Somebody adds a sign-in to their account, often one that was removed before, or removes
    /// one of theirs.
    pub(super) fn sign_in_step(&mut self, dice: &mut Dice) -> Result<&'static str, IdentityError> {
        if dice.one_in(6) {
            return self.change_other_route();
        }
        let ordinary: Vec<_> = self
            .sessions()
            .into_iter()
            .filter(|(_, _, class)| *class == SubjectSessionClass::Ordinary)
            .collect();
        let Some((by, who, _)) = dice.pick(&ordinary) else {
            return Ok("nothing");
        };
        let account = self.session(&by).unwrap().membership().unwrap().clone();
        let opens = self.opens();
        let own: Vec<_> = opens
            .iter()
            .filter(|(_, on)| **on == account)
            .map(|(at, _)| at.clone())
            .collect();
        if dice.below(5) >= own.len().min(3) {
            let gone: Vec<_> = self
                .taken_off
                .iter()
                .map(|((at, _), _)| at.clone())
                .filter(|at| at.0 == by.0 && !opens.contains_key(at))
                .collect();
            let again = dice.pick(&gone).filter(|_| !dice.one_in(3));
            let named = if dice.one_in(2) { "other" } else { "added" };
            let what = again.clone().unwrap_or_else(|| (by.0, self.fresh(named)));
            self.trace.push(format!("{by:?} adds {what:?}"));
            let cap = self.stepped(&by, StepUpAction::Link)?;
            let new = login(&self.register, &what, self.now);
            self.register
                .link_binding_from_login(&cap, &who, new, self.now)?;
            self.accounts.insert(what.1.clone());
            self.new_holder_of(&what);
            return Ok(if again.is_some() {
                "added a removed sign-in again"
            } else {
                "added a sign-in"
            });
        }
        let what = dice.pick(&own).unwrap();
        self.take_off(&by, &what)?;
        Ok("removed a sign-in")
    }

    /// `copy` is `backup`, started with the whole list. A removed sign-in opens its account there
    /// only where nothing does that was not removed, and is marked. Nobody has lost their only
    /// way in, except to an account that they emptied themselves.
    pub(super) fn keeps_removed(
        &self,
        backup: &IdentityRegister,
        copy: &IdentityRegister,
        listed: &restarts::Listed,
        done: &mut BTreeMap<&'static str, usize>,
    ) {
        if self.taken_off.is_empty() && copy.removed_sign_ins_open().is_empty() {
            return;
        }
        let opens = |register: &IdentityRegister| {
            let mut world = self.clone();
            world.register = register.clone();
            world.opens()
        };
        let (before, _) = listed.without_sign_ins().start(backup, self.now).unwrap();
        let (before, after) = (opens(&before), opens(copy));
        for (at, on) in &after {
            // Once its removal is repeated, it may still finish the leave of another account.
            let cap = copy.login_session_capability(login(copy, at, self.now), self.now);
            assert!(
                before.get(at) == Some(on)
                    || cap.unwrap().class() == SubjectSessionClass::Departure,
                "{at:?} opens something else"
            );
        }
        // Whether `on` is the account of that removal, or was it before, or became it.
        let same = |on: &MembershipId, from: &MembershipId, known: &BTreeSet<MembershipId>| {
            on == from
                || copy.with_earlier(on).contains(from)
                || known.contains(on) && listed.own_before(&self.register, from).contains(on)
        };
        for on in before.values() {
            assert!(
                after.values().any(|open| open == on)
                    || self
                        .emptied
                        .iter()
                        .any(|((_, from), (_, known))| same(on, from, known)),
                "nothing opens {on:?} any more: {before:?}, then {after:?}"
            );
        }
        let marked = copy.removed_sign_ins_open();
        // Every sign-in that opens an account, and the step at which its person removed it.
        let mut open = Vec::new();
        for (at, on) in &after {
            let removed = self
                .taken_off
                .iter()
                .filter(|((gone, from), (_, known))| gone == at && same(on, from, known))
                .map(|(_, (step, _))| *step)
                .max();
            let key = BindingKey::ExternalPrincipal(login(copy, at, self.now).principal);
            let sign_in = copy
                .provider_bindings_of(on)
                .filter(|row| row.key == key)
                .max_by_key(|row| merge::binding_ordinal(&row.binding_id))
                .unwrap();
            // Not one that a leave ended, with which its person can still finish that leave.
            if sign_in.state == BindingState::Active {
                open.push((at, on, sign_in, removed));
            }
        }
        for (at, on, sign_in, removed) in &open {
            assert_eq!(
                marked.contains(&sign_in.binding_id),
                copy.removed_and_open(sign_in),
            );
            assert_eq!(
                marked.contains(&sign_in.binding_id),
                removed.is_some(),
                "whether {at:?} should be closed on {on:?}"
            );
            if let Some(removed) = removed {
                let kept: Vec<_> = open
                    .iter()
                    .filter(|(_, other, _, removed)| other == on && removed.is_none())
                    .map(|(other, ..)| other)
                    .collect();
                assert!(
                    kept.is_empty(),
                    "{at:?} was removed from {on:?}, which {kept:?} opens too"
                );
                if open.iter().filter(|(_, other, ..)| other == on).count() > 1 {
                    *done
                        .entry("a restore left several removed sign-ins open")
                        .or_default() += 1;
                }
                assert!(
                    !self.emptied.iter().any(|((_, from), (step, known))| {
                        step >= removed && same(on, from, known)
                    }),
                    "{at:?} opens {on:?}, which its person emptied"
                );
                *done
                    .entry("a restore left the only sign-in open")
                    .or_default() += 1;
            }
        }
    }
}

#[test]
fn no_restore_brings_back_a_removed_sign_in_or_locks_anybody_out() {
    let mut starts = World::starts();
    starts.extend(World::linking_starts());
    let starts: Vec<_> = starts.into_iter().map(World::signing).collect();
    let done = run_all("SIGN_IN_ORDERS", &starts, 200, 14);
    for what in [
        "added a sign-in",
        "removed a sign-in",
        "added a removed sign-in again",
        "merge",
        "split",
        "listed split",
        "repeated split",
        "leave",
        "decided leave",
        "returned",
        "link",
        "unlinked an account",
        "restored and started",
        "a restore closed a removed sign-in again",
        "a restore left the only sign-in open",
        "a restore left several removed sign-ins open",
        "withdrew a route",
        "restored a route",
    ] {
        assert!(done.contains_key(what), "no {what} in {done:?}");
    }
}

/// Alice was merged into alias by mistake, who came back, and the split set them apart. Alias
/// removes their only sign-in for good. Somebody else signs up, adds the same provider account,
/// and is alice, as a merge says. Both accounts were one once, but what alias removed closes
/// nothing on the other one.
#[test]
fn a_removal_closes_nothing_for_whoever_a_split_set_apart() {
    let mut world = World::starts().remove(4);
    let alias = subject("alias");
    let at = |sub: &str| (CORE, sub.to_owned());
    let sessions = world.sessions();
    let shared = sessions
        .iter()
        .find(|(at, of, _)| at.0 == CORE && of == &alias);
    let shared = shared.unwrap().0.clone();
    world.now += 60;
    world.take_off(&shared, &shared).unwrap();
    world
        .sign_up_with(&mut Dice(0), std::slice::from_ref(&at("alice")))
        .unwrap();
    world.observe();
    let other = world.session(&at("alice")).unwrap().subject.clone();
    world.adds_to(&at("alice"), &shared);
    world.now += 60;
    let people = [subject("alice"), other.clone()];
    world
        .merge_with(&mut Dice(1), &people, other.clone(), false)
        .unwrap();
    world.observe();
    let backup = world.clone();
    let mut listed = restarts::Listed::default();
    listed.follow(&world.register);
    let new = at("new");
    world.adds_to(&shared, &new);
    world.now += 60;
    world.take_off(&new, &shared).unwrap();
    listed.follow(&world.register);

    let copy = backup.started(&listed);
    let cap = copy.session(&shared).unwrap();
    assert_eq!(cap.subject, other);
    let sign_in = copy.register.binding(cap.binding().unwrap()).unwrap();
    assert!(copy.register.removed_and_open(sign_in));
}

/// Alice was merged into alias by mistake, and alias came back by a return. After the split alias
/// replaces the new sign-in, and alice removes her last one on purpose. On a copy from before the
/// split both accounts are still one: only what alice removed may stay closed.
#[test]
fn whoever_empties_an_account_empties_nobody_elses() {
    let alias = subject("alias");
    for before_split in [false, true] {
        let mut world = World::new().signing();
        let people = world.canonical();
        world
            .merge_with(&mut Dice(4), &people, alias.clone(), false)
            .unwrap();
        world.observe();
        world.now += DAY;
        world.compromise(&adjudicator(), &alias).unwrap();
        world.now += DAY;
        world.approve(&alias, true, true).unwrap();
        world.now += 4 * DAY;
        assert_eq!(world.complete(&alias), Ok("returned"));
        world.observe();
        let old = world.core_sign_in_of(&alias).unwrap();
        let mut listed = restarts::Listed::default();
        listed.follow(&world.register);
        let backup = world.clone();

        // Alias replaces that sign-in before or after the split.
        let new = (CORE, "replaced".to_owned());
        for splits in [!before_split, before_split] {
            world.now += 60;
            if splits {
                world.repair(0).unwrap();
                world.observe();
            } else {
                world.adds_to(&old, &new);
                world.now += 60;
                world.take_off(&new, &old).unwrap();
            }
            listed.follow(&world.register);
        }
        let alice = subject("alice");
        world.now += DAY;
        world.approve(&alice, true, true).unwrap();
        world.now += 4 * DAY;
        assert_eq!(world.complete(&alice), Ok("returned"));
        world.observe();
        world.removes_the_only_sign_in_of(&alice);
        listed.follow(&world.register);
        assert_eq!(world.session(&new).unwrap().subject, alias);

        let copy = backup.started(&listed);
        let cap = copy.session(&old).unwrap();
        assert_eq!(cap.subject, alias);
        let sign_in = copy.register.binding(cap.binding().unwrap()).unwrap();
        assert!(copy.register.removed_and_open(sign_in));
    }
}

/// The person removed a sign-in while the page still counted another one, whose provider was gone
/// already. On the copy nothing else works, so it stays open and is marked.
#[test]
fn a_sign_in_whose_provider_is_gone_is_no_other_way_in() {
    let at = |sub: &str| (APP_A, sub.to_owned());
    let (first, other, new) = (at("alias"), at("other-1"), at("new"));
    let mut world = World::new().signing();
    world.adds_to(&first, &other);
    let live = world.clone();
    // What the page says before each removal.
    let leaves_another = |world: &World, sub: &str| {
        let key =
            BindingKey::ExternalPrincipal(login(&live.register, &at(sub), live.now).principal);
        let id = world.register.key_reservations.get(&key.canonical());
        let sign_in = world.register.binding(id.unwrap()).unwrap();
        world.register.leaves_a_sign_in(sign_in)
    };
    assert!(leaves_another(&world, "alias") && leaves_another(&world, "other-1"));
    world.change_other_route().unwrap();
    assert!(!leaves_another(&world, "alias") && leaves_another(&world, "other-1"));
    let backup = world.clone();
    world.adds_to(&first, &new);
    world.now += 60;
    world.take_off(&new, &first).unwrap();
    let mut listed = restarts::Listed::default();
    listed.follow(&world.register);

    let mut copy = backup.started(&listed);
    let cap = copy.session(&first).unwrap();
    let sign_in = copy.register.binding(cap.binding().unwrap()).unwrap();
    assert!(copy.register.removed_and_open(sign_in));
    assert_eq!(copy.register.removed_sign_ins_open().len(), 1);
    // The provider is back: the next start closes it.
    copy.change_other_route().unwrap();
    let copy = copy.started(&listed);
    assert!(copy.session(&first).is_none());
    assert!(copy.session(&other).is_some());
    assert!(copy.register.removed_sign_ins_open().is_empty());
    assert!(live.started(&listed).session(&first).is_none());
}

/// The same with a RataHQ account, where a sign-in works only through the route it was made with.
#[test]
fn a_sign_in_to_ratahq_whose_route_is_gone_is_no_other_way_in() {
    let mut register = register();
    with_core_and_application_route(&mut register, CORE);
    let mut second = tokens::route_config(CORE, "core-two");
    second.client_id = "core-two-client".to_owned();
    second.keys = vec![tokens::ed_pinned("core-two-key", 23)];
    register
        .register_ratahq_core_provider_route(&route_operator(), &tenant_one(), second)
        .unwrap();
    let first = |register: &IdentityRegister| core_login(register, CORE, "one");
    let through_second = |register: &IdentityRegister, sub: &str| {
        let mut claims = tokens::claims(sub);
        claims["aud"] = serde_json::json!("core-two-client");
        register
            .verify_provider_login(
                &application(CORE),
                &ProviderRouteId::new("core-two").unwrap(),
                &tokens::ed_token(&tokens::ed_header("core-two-key"), &claims, 23),
                &login_expectation(),
            )
            .unwrap()
    };
    let stepped = |register: &IdentityRegister, by: [VerifiedProviderLogin; 2], action| {
        let [session, again] = by;
        let session = register
            .login_session_capability(session, tokens::NOW)
            .unwrap();
        register
            .step_up(session, again, action, STEP_UP_STARTED, tokens::NOW)
            .unwrap()
    };
    let login = first(&register);
    sign_up(&mut register, "bob", login);
    let cap = stepped(
        &register,
        [first(&register), first(&register)],
        StepUpAction::Link,
    );
    let two = through_second(&register, "two");
    register
        .link_binding_from_login(&cap, &subject("bob"), two, tokens::NOW)
        .unwrap();
    register
        .withdraw_provider_route(
            &route_operator(),
            &tenant_one(),
            &application(CORE),
            &ProviderRouteId::new("core").unwrap(),
        )
        .unwrap();
    let backup = register.register.clone();
    let by = |register: &IdentityRegister, sub: &str| {
        [through_second(register, sub), through_second(register, sub)]
    };
    let cap = stepped(&register, by(&register, "two"), StepUpAction::Link);
    let three = through_second(&register, "three");
    register
        .link_binding_from_login(&cap, &subject("bob"), three, tokens::NOW)
        .unwrap();
    let cap = stepped(&register, by(&register, "three"), StepUpAction::Unlink);
    let two = register
        .login_session_capability(through_second(&register, "two"), tokens::NOW)
        .unwrap();
    register
        .unlink_binding(&cap, two.binding().unwrap())
        .unwrap();
    let mut listed = restarts::Listed::default();
    listed.follow(&register.register);

    let (copy, _) = listed.start(&backup, tokens::NOW).unwrap();
    let two = copy
        .login_session_capability(through_second(&copy, "two"), tokens::NOW)
        .unwrap();
    let open = copy.removed_sign_ins_open();
    assert_eq!(open, BTreeSet::from([two.binding().unwrap().clone()]));
}

/// The backup has two sign-ins, and alice removed both after she had added the one she uses now.
/// Which one she removed first decides nothing: neither lets anybody in alone.
#[test]
fn the_order_of_two_removals_does_not_decide_which_one_stays_open() {
    const ALL: [&str; 3] = ["alice", "second", "new"];
    for order in [["alice", "second"], ["second", "alice"]] {
        let mut world = alice_with(&["second"]);
        let backup = world.clone();
        world.adds("alice", "new");
        for sub in order {
            world.removes("new", sub);
        }
        let mut listed = restarts::Listed::default();
        listed.follow(&world.register);
        let mut copy = backup.started(&listed);
        assert_eq!(
            copy.open_of(&ALL),
            [open("alice", true), open("second", true)],
            "{order:?}"
        );
        // Both close once she has the other one there.
        copy.adds("alice", "new");
        listed.follow(&copy.register);
        assert_eq!(
            copy.started(&listed).open_of(&ALL),
            [open("new", false)],
            "{order:?}"
        );
        // And both close where she removed the last one too.
        world.removes("new", "new");
        listed.follow(&world.register);
        assert_eq!(backup.started(&listed).open_of(&ALL), [], "{order:?}");
    }
}

/// `alice` with these sign-ins to her RataHQ account, each added in this order.
fn alice_with(more: &[&str]) -> World {
    let mut world = World::new();
    for sub in more {
        world.adds("alice", sub);
    }
    world
}

impl World {
    fn adds(&mut self, by: &str, sub: &str) {
        self.adds_to(&(CORE, by.to_owned()), &(CORE, sub.to_owned()));
    }

    fn adds_to(&mut self, by: &SignIn, new: &SignIn) {
        self.now += 60;
        let cap = self.stepped(by, StepUpAction::Link).unwrap();
        let who = cap.subject.clone();
        self.register
            .link_binding_from_login(&cap, &who, login(&self.register, new, self.now), self.now)
            .unwrap();
        self.accounts.insert(new.1.clone());
        self.observe();
    }

    fn removes(&mut self, by: &str, sub: &str) {
        self.now += 60;
        self.take_off(&(CORE, by.to_owned()), &(CORE, sub.to_owned()))
            .unwrap();
    }

    fn started(&self, listed: &restarts::Listed) -> Self {
        let mut copy = self.clone();
        copy.register = listed.start(&self.register, self.now).unwrap().0;
        copy
    }

    /// Which of `subs` open the account, and which of them are marked.
    fn open_of(&self, subs: &[&str]) -> Vec<(String, bool)> {
        subs.iter()
            .filter_map(|sub| {
                let cap = self.session(&(CORE, (*sub).to_owned()))?;
                let sign_in = self.register.binding(cap.binding().unwrap()).unwrap();
                let marked = self.register.removed_and_open(sign_in);
                Some(((*sub).to_owned(), marked))
            })
            .collect()
    }
}

fn open(sub: &str, marked: bool) -> (String, bool) {
    (sub.to_owned(), marked)
}

/// The sign-in that alice removed is her only one on the copy. It opens the account until she has
/// another one, and the next start closes it.
#[test]
fn a_removed_sign_in_stays_open_until_there_is_another_one() {
    const ALL: [&str; 2] = ["alice", "second"];
    let mut world = alice_with(&[]);
    let backup = world.clone();
    let mut listed = restarts::Listed::default();
    world.adds("alice", "second");
    world.removes("second", "alice");
    listed.follow(&world.register);
    assert_eq!(world.open_of(&ALL), [open("second", false)]);

    let mut copy = backup.started(&listed);
    assert_eq!(copy.open_of(&ALL), [open("alice", true)]);
    assert_eq!(copy.started(&listed).open_of(&ALL), [open("alice", true)]);
    copy.adds("alice", "second");
    listed.follow(&copy.register);
    assert_eq!(
        copy.open_of(&ALL),
        [open("alice", true), open("second", false)]
    );
    let mut again = copy.started(&listed);
    assert_eq!(again.open_of(&ALL), [open("second", false)]);

    // She may remove it herself before that, or add it once more later. Then it is hers.
    copy.removes("second", "alice");
    let mut removed = listed.clone();
    removed.follow(&copy.register);
    assert_eq!(
        copy.started(&removed).open_of(&ALL),
        [open("second", false)]
    );
    again.adds("second", "alice");
    listed.follow(&again.register);
    assert_eq!(
        again.started(&listed).open_of(&ALL),
        [open("alice", false), open("second", false)]
    );
}

/// What comes last counts, from every point in between.
#[test]
fn a_sign_in_that_was_added_again_is_left_alone() {
    const ALL: [&str; 2] = ["alice", "second"];
    let mut world = alice_with(&["second"]);
    let mut listed = restarts::Listed::default();
    let mut backups = vec![world.clone()];
    for round in 0..2 {
        world.removes("alice", "second");
        listed.follow(&world.register);
        backups.push(world.clone());
        let last = world.started(&listed);
        for backup in &backups {
            assert_eq!(
                backup.started(&listed).open_of(&ALL),
                last.open_of(&ALL),
                "{round}"
            );
        }
        world.adds("alice", "second");
        listed.follow(&world.register);
        for backup in &backups {
            let had_it = backup.open_of(&ALL).len();
            assert_eq!(
                backup.started(&listed).open_of(&ALL).len(),
                had_it,
                "{round}"
            );
        }
        backups.push(world.clone());
    }
}

/// Alice removed one sign-in after the other until none was left, and came back later. A copy
/// opens none of them for her, and one from before a removal that she took back does.
#[test]
fn whoever_removed_every_sign_in_has_none_on_a_copy() {
    const ALL: [&str; 3] = ["alice", "second", "third"];
    let mut world = alice_with(&["second", "third"]);
    let backup = world.clone();
    let mut listed = restarts::Listed::default();
    world.removes("alice", "second");
    world.removes("alice", "third");
    listed.follow(&world.register);
    assert_eq!(
        backup.started(&listed).open_of(&ALL),
        [open("alice", false)]
    );
    world.removes("alice", "alice");
    listed.follow(&world.register);
    assert_eq!(backup.started(&listed).open_of(&ALL), []);
}

/// Bob removed the only sign-in of his account and signed up with it again. Once both accounts are
/// one, that sign-in opens what he had before too, and no copy takes it from him.
#[test]
fn a_merge_with_the_account_that_a_removed_sign_in_opens_ends_the_removal() {
    let at = ("app-one", "bob".to_owned());
    let mut dice = Dice(1);
    let mut world = World::new();
    let mut signs_up = |world: &mut World| {
        world.now += 60;
        world
            .sign_up_with(&mut dice, std::slice::from_ref(&at))
            .unwrap();
        world.session(&at).unwrap().subject.clone()
    };
    let first = signs_up(&mut world);
    let backup = world.clone();
    world.now += 60;
    world.take_off(&at, &at).unwrap();
    let mut listed = restarts::Listed::default();
    listed.follow(&world.register);
    assert!(backup.started(&listed).session(&at).is_none());
    let second = signs_up(&mut world);
    world.now += 60;
    world
        .merge_with(&mut Dice(1), &[first, second.clone()], second, false)
        .unwrap();
    listed.follow(&world.register);
    assert!(backup.started(&listed).session(&at).is_some());
}
