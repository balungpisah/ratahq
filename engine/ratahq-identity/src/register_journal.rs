//! The bounded recent journal on a copy-on-write map.
//!
//! Events are filed under their journal position. Positions are contiguous, the newest is
//! `next_sequence - 1` and the oldest `next_sequence - len`, so in every state the commands
//! produce a position is the event's own sequence. They differ only for events restored from
//! a sealed snapshot whose `next_sequence` runs ahead of its newest retained event: those take
//! the positions just below `next_sequence`, not their own sequences.

use ratahq_state::{CowMap, Depth};
use serde::{Serialize, Serializer};

use crate::event::IdentityEvent;

/// The newest retained identity events, oldest first. See
/// [`super::IdentityRegister::events`].
#[derive(Clone, Eq, PartialEq)]
pub struct RetainedEvents {
    pub(super) slots: CowMap<u64, IdentityEvent>,
    pub(super) first: u64,
}

impl RetainedEvents {
    pub(super) fn empty(next_sequence: u64) -> Self {
        Self {
            slots: CowMap::with_depth(Depth::Three),
            first: next_sequence,
        }
    }

    /// Positions `next_sequence - len ..` in order. The caller has checked that the events
    /// strictly increase and lie below `next_sequence`, so there are at most `next_sequence`
    /// of them.
    pub(super) fn from_ordered(events: Vec<IdentityEvent>, next_sequence: u64) -> Self {
        let first = next_sequence.saturating_sub(events.len() as u64);
        let mut slots = CowMap::with_depth(Depth::Three);
        for (position, event) in (first..).zip(events) {
            slots.insert(position, event);
        }
        slots.take_dirty();
        Self { slots, first }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Every retained event, oldest first.
    pub fn iter(&self) -> Events<'_> {
        Events {
            slots: &self.slots,
            front: self.first,
            back: self.end(),
        }
    }

    pub fn first(&self) -> Option<&IdentityEvent> {
        self.slots.get(&self.first)
    }

    pub fn last(&self) -> Option<&IdentityEvent> {
        self.end()
            .checked_sub(1)
            .and_then(|position| self.slots.get(&position))
    }

    /// The retained events whose sequence is `sequence` or later, oldest first.
    pub fn since(&self, sequence: u64) -> Events<'_> {
        // Sequences strictly increase with position: binary search for the first one at or
        // beyond `sequence`.
        let (mut low, mut high) = (self.first, self.end());
        while low < high {
            let middle = low + (high - low) / 2;
            match self.slots.get(&middle) {
                Some(event) if event.sequence < sequence => low = middle + 1,
                _ => high = middle,
            }
        }
        Events {
            slots: &self.slots,
            front: low,
            back: self.end(),
        }
    }

    fn end(&self) -> u64 {
        self.first + self.slots.len() as u64
    }

    /// Append at the next position and drop the oldest event beyond `retain`.
    pub(super) fn push(&mut self, event: IdentityEvent, retain: usize) {
        let position = self.end();
        self.slots.insert(position, event);
        if self.slots.len() > retain {
            self.slots.remove(&self.first);
            self.first += 1;
        }
    }
}

/// The retained events in position order; see [`RetainedEvents::iter`].
pub struct Events<'a> {
    slots: &'a CowMap<u64, IdentityEvent>,
    front: u64,
    back: u64,
}

impl<'a> Iterator for Events<'a> {
    type Item = &'a IdentityEvent;

    fn next(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        let event = self.slots.get(&self.front);
        self.front += 1;
        event
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = usize::try_from(self.back.saturating_sub(self.front)).unwrap_or(0);
        (remaining, Some(remaining))
    }
}

impl DoubleEndedIterator for Events<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        self.back -= 1;
        self.slots.get(&self.back)
    }
}

impl ExactSizeIterator for Events<'_> {}

/// A sequence in order, as the `VecDeque` it replaces: legacy snapshot bytes are unchanged.
impl Serialize for RetainedEvents {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

impl std::fmt::Debug for RetainedEvents {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_list().entries(self.iter()).finish()
    }
}
