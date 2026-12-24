//! Turns for reads that wait for a scarce resource: Passport page slots and trust computation.
//!
//! A read that has to wait for its turn gives its request place back and takes one again when its
//! turn comes, so waiting reads never keep other requests out.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use ratahq_service::{ReadAuthority, ServiceError};
use ratahq_store::Store;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::{Admission, ConsumerAppState, map_protected_error};
use crate::{auth::BearerToken, error::ApiError};

/// The turns of one kind of read. One client gets at most three quarters of them, so the others
/// always find some that it cannot take.
#[derive(Debug)]
pub(super) struct Turns {
    pub(super) all: Arc<Semaphore>,
    share: usize,
    /// Clients that hold a turn or wait for one.
    clients: Mutex<HashMap<String, Arc<Semaphore>>>,
}

/// Given back when dropped.
#[derive(Debug)]
pub(super) struct Turn {
    _own: OwnedSemaphorePermit,
    _all: OwnedSemaphorePermit,
}

impl Turns {
    pub(super) fn new(turns: usize) -> Arc<Self> {
        Arc::new(Self {
            all: Arc::new(Semaphore::new(turns)),
            share: turns - turns / 4,
            clients: Mutex::default(),
        })
    }

    fn of(&self, client: &str) -> Arc<Semaphore> {
        let mut clients = self.clients.lock().unwrap_or_else(PoisonError::into_inner);
        // Every turn, and every request waiting for one, holds a reference.
        clients.retain(|_, own| Arc::strong_count(own) > 1);
        Arc::clone(
            clients
                .entry(client.to_owned())
                .or_insert_with(|| Arc::new(Semaphore::new(self.share))),
        )
    }

    fn try_take(&self, client: &str) -> Option<Turn> {
        let own = self.of(client).try_acquire_owned().ok()?;
        let all = Arc::clone(&self.all).try_acquire_owned().ok()?;
        Some(Turn {
            _own: own,
            _all: all,
        })
    }

    /// Wait within the client's own share first, so that one client's queue is not ahead of the
    /// other clients.
    async fn take(&self, client: &str) -> Result<Turn, tokio::sync::AcquireError> {
        let own = self.of(client).acquire_owned().await?;
        let all = Arc::clone(&self.all).acquire_owned().await?;
        Ok(Turn {
            _own: own,
            _all: all,
        })
    }
}

impl<S: Store> ConsumerAppState<S> {
    /// Prepare an authorized read and take its turn. A read that has to wait is prepared once
    /// before, so that it is refused early, and again when its turn comes: what changed meanwhile
    /// counts, and a token that ended is refused before any work. A read that is still waiting
    /// after `limit` is refused as retryable; without a limit the request timeout ends the wait.
    pub(super) async fn in_turn<R: Clone, P>(
        &self,
        turns: &Turns,
        limit: Option<Duration>,
        admission: &Admission,
        token: &BearerToken,
        request: R,
        prepare: impl Fn(&ReadAuthority<S>, &str, R, u64) -> Result<P, ServiceError>,
    ) -> Result<(P, Arc<Turn>), ApiError> {
        let token = token.expose_to_service();
        let prepare = |request| {
            let (read, now) = self.read_for_authorized_now()?;
            prepare(&read, token, request, now).map_err(map_protected_error)
        };
        let client = {
            let (read, now) = self.read_for_authorized_now()?;
            read.token_client(token, now).map_err(map_protected_error)?
        };
        if let Some(turn) = turns.try_take(&client) {
            return Ok((prepare(request)?, Arc::new(turn)));
        }
        drop(prepare(request.clone())?);
        let _waiting = self
            .receiving
            .waiting
            .enter(&client, admission.body_bytes)
            .ok_or(ApiError::DependencyUnavailable)?;
        admission.give_back();
        let turn = turns.take(&client);
        let turn = match limit {
            Some(limit) => tokio::time::timeout(limit, turn)
                .await
                .map_err(|_| ApiError::DependencyRetryable)?,
            None => turn.await,
        };
        let turn = turn.map_err(|_| ApiError::DependencyUnavailable)?;
        // Requests that hold a place never wait for a turn, so one becomes free.
        admission
            .take_again(&self.in_flight, &self.read_capacity)
            .await?;
        Ok((prepare(request)?, Arc::new(turn)))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn a_client_leaves_turns_to_the_others_and_keeps_no_entry() {
        let turns = Turns::new(8);
        let held: Vec<_> = (0..6).map(|_| turns.try_take("a").unwrap()).collect();
        assert!(turns.try_take("a").is_none());
        let waiting = tokio::spawn({
            let turns = Arc::clone(&turns);
            async move { turns.take("a").await.unwrap() }
        });
        tokio::task::yield_now().await;
        let others = [turns.try_take("b").unwrap(), turns.try_take("c").unwrap()];
        assert!(turns.try_take("d").is_none());
        // An abandoned wait takes nothing with it.
        waiting.abort();
        assert!(waiting.await.unwrap_err().is_cancelled());
        drop((held, others));
        assert_eq!(turns.all.available_permits(), 8);
        let _last = turns.try_take("d").unwrap();
        assert_eq!(turns.clients.lock().unwrap().len(), 1);
    }
}
