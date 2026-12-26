//! The commands about passkeys in the generated orders of linking. Who asked to remove a passkey,
//! and whose sign-in that was, is this test's own record.

use super::*;
use crate::subject::StepUp;

/// A passkey somebody added.
#[derive(Clone)]
pub(super) struct Key {
    owner: SubjectId,
    number: u64,
    through: SignIn,
    added: u64,
    /// Who asked to remove it (`true`) or cancelled that, in order.
    acts: Vec<(SignIn, bool, u64)>,
    /// A split decided anew how long the removal waits.
    by_split: bool,
}

impl Key {
    fn is_unwanted(&self) -> bool {
        self.acts.last().is_some_and(|(_, asked, _)| *asked)
    }
}

/// Before a split: whom each RataHQ sign-in opened, and which passkeys worked.
pub(super) struct KeysBefore {
    opened: BTreeMap<SignIn, SubjectId>,
    worked: BTreeSet<(SubjectId, u64)>,
}

impl World {
    /// The people a RataHQ sign-in opens for ordinary use.
    fn at_ratahq(&self) -> BTreeMap<SignIn, SubjectId> {
        self.sessions()
            .into_iter()
            .filter(|(at, _, class)| at.0 == CORE && *class == SubjectSessionClass::Ordinary)
            .map(|(at, who, _)| (at, who))
            .collect()
    }

    fn working_keys(&self) -> BTreeSet<(SubjectId, u64)> {
        self.register
            .passkeys
            .sorted_iter()
            .flat_map(|(who, set)| set.live(self.now).map(|(number, _)| (who.clone(), number)))
            .collect()
    }

    fn confirmed_with(
        &self,
        at: &SignIn,
        action: StepUpAction,
        passkey: Option<u64>,
    ) -> SubjectCapability {
        let mut cap = self.session(at).unwrap();
        cap.step_up = StepUpProof::Fresh(StepUp {
            action,
            authenticated_at: self.now,
            passkey,
            account: None,
        });
        cap
    }

    /// One command about a passkey.
    pub(super) fn passkey_step(&mut self, dice: &mut Dice) -> Result<&'static str, IdentityError> {
        let people: Vec<_> = self.at_ratahq().into_iter().collect();
        // The sign-ins of whoever has passkeys, or whom more than one opens, come up more often.
        let busy: Vec<_> = people
            .iter()
            .filter(|(_, who)| {
                self.keys.iter().any(|key| &key.owner == who)
                    || self.keys.is_empty() && people.iter().filter(|(_, of)| of == who).count() > 1
            })
            .cloned()
            .collect();
        let from = if busy.is_empty() || dice.one_in(6) {
            &people
        } else {
            &busy
        };
        let Some((at, who)) = dice.pick(from) else {
            return Ok("nothing");
        };
        let keys: Vec<_> = self
            .working_keys()
            .into_iter()
            .filter(|(owner, _)| owner == &who)
            .map(|(_, number)| number)
            .collect();
        if keys.is_empty() {
            // Whoever has a passkey is merged into nobody, so few people have one.
            if !self.keys.is_empty() {
                return Ok("nothing");
            }
            self.add_key(&at, None)?;
            let first = self.keys.last().map(|key| key.number);
            return self.add_key(&at, first);
        }
        // Only a passkey that is no longer new may confirm a removal.
        let old: Vec<_> = self
            .keys
            .iter()
            .filter(|key| key.owner == who && self.now >= key.added + 3 * DAY)
            .map(|key| key.number)
            .filter(|number| keys.contains(number))
            .collect();
        let with = dice.pick(&old);
        if keys.len() < 2 {
            return self.add_key(&at, dice.pick(&keys));
        }
        if with.is_none() {
            return Ok("nothing");
        }
        let Some(number) = dice.pick(&keys) else {
            return Ok("nothing");
        };
        let unwanted = self.key(&who, number).is_some_and(|key| key.is_unwanted());
        if unwanted && dice.one_in(2) {
            return self.cancel_removal(&at, &who, number);
        }
        if keys.len() < 4 && dice.one_in(6) {
            return self.add_key(&at, with);
        }
        self.trace.push(format!(
            "{at:?} asks to remove {number} of {who:?} with {with:?}"
        ));
        let cap = self.confirmed_with(&at, StepUpAction::RemovePasskey, with);
        self.register
            .request_passkey_removal(&cap, number, self.now)?;
        self.note_act(&who, number, &at, true);
        // What follows comes while the removal waits, or once it took effect.
        match dice.below(6) {
            0 | 1 => {
                self.now += DAY;
                let theirs: Vec<_> = people.into_iter().filter(|(_, of)| of == &who).collect();
                match dice.pick(&theirs) {
                    Some((other, _)) => self.cancel_removal(&other, &who, number),
                    None => Ok("nothing"),
                }
            }
            2 | 3 => {
                self.now += 4 * DAY;
                match self.split(dice)? {
                    "nothing" => Ok("asked to remove a passkey"),
                    done => Ok(done),
                }
            }
            _ => Ok("asked to remove a passkey"),
        }
    }

    fn cancel_removal(
        &mut self,
        at: &SignIn,
        who: &SubjectId,
        number: u64,
    ) -> Result<&'static str, IdentityError> {
        self.trace
            .push(format!("{at:?} cancels the removal of {number} of {who:?}"));
        let cap = self.confirmed_with(at, StepUpAction::CancelPasskeyRemoval, None);
        self.register
            .cancel_passkey_removal(&cap, number, self.now)?;
        self.note_act(who, number, at, false);
        Ok("cancelled a removal")
    }

    fn key(&mut self, who: &SubjectId, number: u64) -> Option<&mut Key> {
        self.keys
            .iter_mut()
            .find(|key| &key.owner == who && key.number == number)
    }

    fn note_act(&mut self, who: &SubjectId, number: u64, at: &SignIn, asked: bool) {
        let now = self.now;
        if let Some(key) = self.key(who, number) {
            key.acts.push((at.clone(), asked, now));
            key.by_split = false;
        }
    }

    pub(super) fn add_key(
        &mut self,
        at: &SignIn,
        with: Option<u64>,
    ) -> Result<&'static str, IdentityError> {
        let who = self.session(at).unwrap().subject().clone();
        self.trace
            .push(format!("{at:?} adds a passkey of {who:?} with {with:?}"));
        self.count += 1;
        let handle = self.register.passkeys.get(&who).map_or([7; 16], |set| {
            hex::decode(&set.user_handle).unwrap().try_into().unwrap()
        });
        let cap = self.confirmed_with(at, StepUpAction::AddPasskey, with);
        let new = new_passkey(&mut device(self.count as u8), handle);
        let number = self
            .register
            .add_passkey_when(true, &cap, &new, "phone", self.now)?;
        self.keys.push(Key {
            owner: who,
            number,
            through: at.clone(),
            added: self.now,
            acts: Vec::new(),
            by_split: false,
        });
        Ok("added a passkey")
    }

    /// Whoever has a passkey confirms a link or an unlink with one, any they ever had. Returns
    /// which.
    pub(super) fn confirms_with_key(
        &self,
        cap: &mut SubjectCapability,
        action: StepUpAction,
        account: &MembershipId,
    ) -> Option<u64> {
        let who = cap.subject().clone();
        self.working_keys()
            .iter()
            .find(|(owner, _)| owner == &who)?;
        let own: Vec<_> = self
            .keys
            .iter()
            .filter(|key| key.owner == who)
            .map(|key| key.number)
            .collect();
        let key = *own.get(self.count as usize % own.len().max(1))?;
        cap.step_up = StepUpProof::Fresh(StepUp {
            action,
            authenticated_at: self.now,
            passkey: Some(key),
            account: membership_ordinal(account),
        });
        Some(key)
    }

    /// Whether a removal of that passkey waits or took effect. After a split it may be held back.
    pub(super) fn is_leaving(&self, who: &SubjectId, number: u64) -> bool {
        self.keys
            .iter()
            .any(|key| &key.owner == who && key.number == number && key.is_unwanted())
            && !self
                .register
                .passkeys
                .get(who)
                .and_then(|set| set.passkeys.get(&number))
                .is_some_and(|key| key.removal_held_back)
    }

    /// A leave, a recovery or a return ended them.
    pub(super) fn forget_keys(&mut self, who: &SubjectId) {
        self.keys.retain(|key| &key.owner != who);
    }

    /// Somebody adds `at`. If it was in use before, its name does not tell any more who added a
    /// passkey through it, or asked to remove one.
    pub(super) fn new_holder_of(&mut self, at: &SignIn) {
        let before = (at.0, format!("{} before", at.1));
        for key in &mut self.keys {
            for used in std::iter::once(&mut key.through)
                .chain(key.acts.iter_mut().map(|(used, ..)| used))
                .filter(|used| *used == at)
            {
                *used = before.clone();
            }
        }
    }

    pub(super) fn keys_before_split(&self) -> KeysBefore {
        KeysBefore {
            opened: self.at_ratahq(),
            worked: self.working_keys(),
        }
    }

    /// A split takes back what the sign-ins it separates did to a passkey, and nothing else.
    pub(super) fn keys_after_split(&mut self, before: &KeysBefore) {
        let opens = self.at_ratahq();
        let works = self.working_keys();
        let mut kept = Vec::new();
        for mut key in std::mem::take(&mut self.keys) {
            // Where it is unclear whose the RataHQ account is, nobody uses it for now.
            if !opens.values().any(|who| who == &key.owner) {
                continue;
            }
            let was = |at: &SignIn| before.opened.get(at) == Some(&key.owner);
            let is = |at: &SignIn| opens.get(at) == Some(&key.owner);
            // Somebody who could not sign in just before may be of either person.
            let clear = std::iter::once(&key.through)
                .chain(key.acts.iter().map(|(at, ..)| at))
                .all(was);
            if !clear {
                continue;
            }
            let id = (key.owner.clone(), key.number);
            if !is(&key.through) {
                assert!(
                    !works.contains(&id),
                    "a passkey of somebody else opens {id:?}: {:#?}",
                    self.trace
                );
                continue;
            }
            let acts = key.acts.len();
            key.acts.retain(|(at, ..)| is(at));
            key.by_split |= key.acts.len() != acts;
            assert!(
                works.contains(&id) || key.is_unwanted(),
                "{id:?}, which only somebody else removed, does not come back: {:#?}",
                self.trace
            );
            assert!(
                works.contains(&id) || !before.worked.contains(&id),
                "a split ends {id:?}: {:#?}",
                self.trace
            );
            if works.contains(&id) && !before.worked.contains(&id) {
                self.keys_back += 1;
            }
            kept.push(key);
        }
        self.keys = kept;
    }

    /// What was removed, and nobody took that back, does not work.
    pub(super) fn check_keys(&self) {
        let works = self.working_keys();
        for key in self.keys.iter().filter(|key| !key.by_split) {
            let since = key.acts.iter().rev().take_while(|(_, asked, _)| *asked);
            let gone = since
                .last()
                .is_some_and(|(_, _, at)| self.now >= at + 3 * DAY);
            assert!(
                !gone || !works.contains(&(key.owner.clone(), key.number)),
                "passkey {} of {:?} works after its removal: {:#?}",
                key.number,
                key.owner,
                self.trace
            );
        }
    }
}
