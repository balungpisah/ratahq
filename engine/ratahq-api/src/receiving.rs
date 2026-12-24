//! Room for request bodies that are still arriving.
//!
//! A body takes no admission slot before it is complete; until then its request holds a place in
//! one room. Requests with a valid access token have a room of their own, shared out per client.
//! Every group of routes that needs no token has another, so senders on those routes can neither
//! fill the clients' room nor each other's. A place counts the memory reserved for the body, not
//! the part of it that has arrived.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use super::{MAX_COMMAND_BODY_BYTES, MAX_STATUS_BODY_BYTES, MAX_TOKEN_BODY_BYTES};

/// Largest body of an end-person route, as at the edge.
pub const MAX_SUBJECT_BODY_BYTES: usize = 64 * 1024;
/// Bodies being received at once on each group of routes without a token: the token exchange,
/// registration status, and the end-person routes. Each may reserve its route's limit, so the
/// three rooms together hold at most 14 MiB.
pub const MAX_PUBLIC_BODIES: usize = 128;
/// Bodies being received at once from all clients with a valid token, and the memory reserved for
/// them. One client gets at most a quarter of either.
pub const MAX_CLIENT_BODIES: usize = 256;
pub const MAX_CLIENT_BYTES: usize = 64 * 1024 * 1024;
/// Reads waiting for a turn at once, and the bytes of their bodies. One client gets at most a
/// quarter of either. The decoded requests can take up to about 20 times these bytes; the runbook
/// adds up what fits into 1 GiB.
pub const MAX_WAITING_READS: usize = 128;
pub const MAX_WAITING_BYTES: usize = 8 * 1024 * 1024;
const CLIENT_SHARE: usize = 4;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Amount {
    pub(super) bodies: usize,
    pub(super) bytes: usize,
}

impl Amount {
    fn with(self, bytes: usize, limit: Self) -> Option<Self> {
        let sum = Self {
            bodies: self.bodies + 1,
            bytes: self.bytes.checked_add(bytes)?,
        };
        (sum.bodies <= limit.bodies && sum.bytes <= limit.bytes).then_some(sum)
    }

    fn without(self, bytes: usize) -> Self {
        Self {
            bodies: self.bodies.saturating_sub(1),
            bytes: self.bytes.saturating_sub(bytes),
        }
    }
}

#[derive(Debug)]
pub(super) struct Room {
    limit: Amount,
    /// What one sender may hold; a room that cannot tell its senders apart gives the whole room.
    share: Amount,
    held: Mutex<(Amount, HashMap<String, Amount>)>,
}

impl Room {
    fn new(limit: Amount, share: Amount) -> Arc<Self> {
        Arc::new(Self {
            limit,
            share,
            held: Mutex::default(),
        })
    }

    fn public(body_limit: usize) -> Arc<Self> {
        let limit = Amount {
            bodies: MAX_PUBLIC_BODIES,
            bytes: MAX_PUBLIC_BODIES * body_limit,
        };
        Self::new(limit, limit)
    }

    pub(super) fn for_clients(limit: Amount) -> Arc<Self> {
        let share = Amount {
            bodies: limit.bodies / CLIENT_SHARE,
            bytes: limit.bytes / CLIENT_SHARE,
        };
        Self::new(limit, share)
    }

    #[cfg(test)]
    pub(super) fn bodies(&self) -> usize {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.0.bodies
    }

    /// A place for one body with `bytes` reserved for it, or `None` when the room or the sender's
    /// share of it is full.
    pub(super) fn enter(self: &Arc<Self>, sender: &str, bytes: usize) -> Option<Place> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let (all, by_sender) = &mut *held;
        let sum = all.with(bytes, self.limit)?;
        let own = by_sender.get(sender).copied().unwrap_or_default();
        let own = own.with(bytes, self.share)?;
        *all = sum;
        by_sender.insert(sender.to_owned(), own);
        Some(Place {
            room: Arc::clone(self),
            sender: sender.to_owned(),
            bytes,
        })
    }
}

/// Given back when the body is complete, refused or abandoned.
#[derive(Debug)]
pub(super) struct Place {
    room: Arc<Room>,
    sender: String,
    bytes: usize,
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut held = self
            .room
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (all, by_sender) = &mut *held;
        *all = all.without(self.bytes);
        if let Some(own) = by_sender.get_mut(&self.sender) {
            *own = own.without(self.bytes);
            if own.bodies == 0 {
                by_sender.remove(&self.sender);
            }
        }
    }
}

#[derive(Debug)]
pub(super) struct Rooms {
    token: Arc<Room>,
    status: Arc<Room>,
    subject: Arc<Room>,
    pub(super) clients: Arc<Room>,
    /// Admitted reads that wait for a turn, with the bodies they keep meanwhile.
    pub(super) waiting: Arc<Room>,
    /// Refused bodies being read to their end so that the sender sees the refusal. They keep
    /// nothing in memory.
    pub(super) refused: Arc<Room>,
}

impl Default for Rooms {
    fn default() -> Self {
        Self {
            token: Room::public(MAX_TOKEN_BODY_BYTES),
            status: Room::public(MAX_STATUS_BODY_BYTES),
            subject: Room::public(MAX_SUBJECT_BODY_BYTES),
            clients: Room::for_clients(Amount {
                bodies: MAX_CLIENT_BODIES,
                bytes: MAX_CLIENT_BYTES,
            }),
            waiting: Room::for_clients(Amount {
                bodies: MAX_WAITING_READS,
                bytes: MAX_WAITING_BYTES,
            }),
            refused: Room::public(0),
        }
    }
}

impl Rooms {
    /// The room and body limit of a route that needs no access token. Every other route needs one:
    /// a new route without a token must be named here.
    pub(super) fn public(&self, path: &str) -> Option<(&Arc<Room>, usize)> {
        match path {
            "/api/v1/token" => Some((&self.token, MAX_TOKEN_BODY_BYTES)),
            "/api/v1/registration-status" | "/api/v1/registration-status/challenge" => {
                Some((&self.status, MAX_STATUS_BODY_BYTES))
            }
            _ if is_subject_route(path) => Some((&self.subject, MAX_SUBJECT_BODY_BYTES)),
            _ => None,
        }
    }
}

#[cfg(test)]
impl Rooms {
    pub(super) fn fill(&self) -> Vec<Place> {
        [&self.token, &self.status, &self.subject, &self.clients]
            .into_iter()
            .flat_map(|room| {
                (0..room.limit.bodies).filter_map(|index| room.enter(&index.to_string(), 0))
            })
            .collect()
    }
}

/// End-person routes carry a session cookie. Checking it takes a database read, so their bodies
/// are received as those of a route without a token.
pub(super) fn is_subject_route(path: &str) -> bool {
    path.starts_with("/api/v1/subject/")
}

const _: () = assert!(MAX_CLIENT_BYTES / CLIENT_SHARE >= MAX_COMMAND_BODY_BYTES);
const _: () = assert!(MAX_WAITING_BYTES / CLIENT_SHARE >= MAX_COMMAND_BODY_BYTES);

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn waiting_bodies_of_all_clients_stay_within_their_bytes() {
        let waiting = Rooms::default().waiting;
        let largest = MAX_WAITING_BYTES / CLIENT_SHARE / MAX_COMMAND_BODY_BYTES;
        let mut held = Vec::new();
        for client in ["a", "b", "c", "d"] {
            held.extend(
                (0..largest).map(|_| waiting.enter(client, MAX_COMMAND_BODY_BYTES).unwrap()),
            );
            assert!(waiting.enter(client, 1).is_none(), "more than its share");
        }
        assert!(waiting.enter("e", 1).is_none(), "more than all together");
        drop(held);
        waiting.enter("e", MAX_COMMAND_BODY_BYTES).unwrap();
    }

    #[test]
    fn a_client_gets_at_most_its_share_and_gives_it_back() {
        let room = Room::for_clients(Amount {
            bodies: 8,
            bytes: 800,
        });
        let first = room.enter("a", 100).unwrap();
        let second = room.enter("a", 100).unwrap();
        assert!(room.enter("a", 0).is_none(), "more bodies than the share");
        drop(second);
        assert!(room.enter("a", 101).is_none(), "more bytes than the share");
        let _others: Vec<_> = ["b", "c", "d"]
            .iter()
            .flat_map(|client| [room.enter(client, 100), room.enter(client, 100)])
            .map(Option::unwrap)
            .collect();
        let last = room.enter("a", 100).unwrap();
        assert!(room.enter("e", 0).is_none(), "more bodies than the room");
        drop((first, last));
        assert!(!room.held.lock().unwrap().1.contains_key("a"));
        room.enter("e", 200).unwrap();
    }
}
