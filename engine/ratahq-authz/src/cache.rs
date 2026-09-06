//! The decision cache, and the freshness axes that make it safe.
//!
//! Caching an authorization decision is only correct if a served entry would have been
//! recomputed identically. This cache does not try to guess that; it records the four
//! positions the decision was taken at and refuses to serve an entry unless all four still
//! hold:
//!
//! 1. **policy version** — advanced by activation and cleared by retirement;
//! 2. **revocation epoch** — advanced by every delegation revocation;
//! 3. **delegation-authority generation** — advanced by every grant and every revocation;
//! 4. **context epoch** — advanced by identity-certainty changes and by the policy
//!    information point when session, root, or lifecycle facts move.
//!
//! A stale entry is evicted, not served. There is no "serve stale on error" path and no
//! last-known-good fallback: when the axes have moved, the answer is recomputed, and if
//! recomputation cannot complete the result is a deny.
//!
//! Only decisions that name a policy version are cacheable. A deny that never reached a
//! policy version — unknown actor, absent policy, stale epoch — is recomputed every time, so
//! restoring an actor or activating a policy takes effect on the very next request rather
//! than after a negative entry drains.
//!
//! ## The cache is bounded
//!
//! Every dimension of a request is part of the key, and a caller chooses those dimensions, so an
//! unbounded cache is unbounded memory growth driven by request volume alone: a stream of
//! requests that differ only in resource instance would retain one entry each, forever.
//! [`MAX_CACHED_DECISIONS`] is a declared capacity, and an insertion at capacity evicts an
//! existing entry rather than refusing. Eviction is the safe direction here and refusal is not:
//! an evicted decision is recomputed from live state, which is exactly what this cache promises
//! whenever it cannot prove an entry fresh, whereas refusing to cache would only make the cache
//! useless. Eviction is deterministic (lowest key first) so two identically driven decision
//! points hold identical caches.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    decision::{Decision, DecisionRequest},
    domain::{ContextEpoch, DelegationAuthorityGeneration, PolicyVersion, RevocationEpoch},
};

/// The declared maximum number of entries the decision cache retains. An insertion at capacity
/// evicts the lowest-keyed entry; see this module's "the cache is bounded".
pub const MAX_CACHED_DECISIONS: usize = 4096;

/// A cached decision together with the exact positions it was taken at.
///
/// Not `Deserialize`, and neither is [`DecisionCache`]. A stored cache entry holding a
/// `Decision::Permit` is authority-shaped: anything that could install one would be handing the
/// decision point a permit it never rendered, keyed to freshness positions it never observed.
/// There is deliberately no restore path for a cache —
/// [`crate::pdp::PolicyDecisionPoint::restore`] always starts cold — so the derive would create
/// a construction path with no legitimate use. `Serialize` is kept for observability.
///
/// The fields are `pub(crate)` for the same reason the type has no `Deserialize`: an entry pairs
/// a decision with the freshness positions it was *observed* at, and letting a caller write
/// either half would let it declare a permit fresh under positions the decision point never saw.
/// Reading them from outside the crate is served by the serialized form.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CacheEntry {
    pub(crate) decision: Decision,
    pub(crate) policy_version: PolicyVersion,
    pub(crate) revocation_epoch: RevocationEpoch,
    pub(crate) authority_generation: DelegationAuthorityGeneration,
    pub(crate) context_epoch: ContextEpoch,
}

/// Why a lookup did not return a decision. Recorded so tests — and operators — can tell a
/// cold cache apart from an invalidated one.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CacheMiss {
    /// No entry for this request.
    Absent,
    /// An entry existed but was taken under a different policy version.
    StalePolicyVersion,
    /// An entry existed but was taken before a revocation.
    StaleRevocationEpoch,
    /// An entry existed but was taken before a later grant or restore of delegation authority.
    StaleDelegationAuthorityGeneration,
    /// An entry existed but was taken under a different context epoch.
    StaleContextEpoch,
    /// An entry existed, but one of the freshness axes has reached its last representable
    /// position and can no longer record a later change. A saturated axis cannot be proven
    /// fresh, so the entry is evicted and the decision recomputed rather than served.
    AxisSaturated,
}

/// Cache counters. Not load-bearing for correctness; they exist so staleness can be observed
/// rather than inferred.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CacheStatistics {
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DecisionCache {
    entries: BTreeMap<String, CacheEntry>,
    statistics: CacheStatistics,
    capacity: usize,
}

impl Default for DecisionCache {
    fn default() -> Self {
        Self::new()
    }
}

impl DecisionCache {
    /// `pub(crate)`: a cache is a component of a decision point, not a standalone service. The
    /// only cache that answers anything is the one [`crate::pdp::PolicyDecisionPoint`] owns, and
    /// it starts cold.
    pub(crate) fn new() -> Self {
        Self::with_capacity(MAX_CACHED_DECISIONS)
    }

    /// A cache with an explicitly declared capacity, chosen once at construction.
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            statistics: CacheStatistics::default(),
            capacity,
        }
    }

    /// The declared maximum number of entries this cache retains.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// The cache key. It contains every dimension of the request, in a fixed order, with a
    /// separator that cannot occur inside a canonical identifier — so no two different
    /// requests can collide by concatenation.
    pub(crate) fn key(request: &DecisionRequest) -> String {
        let certainty = match serde_json::to_string(&request.actor_certainty) {
            Ok(value) => value,
            // Serializing a fieldless enum cannot fail; if it somehow did, a key that can
            // never match any stored key is the fail-closed choice, because it forces a full
            // re-evaluation rather than risking a collision.
            Err(_) => "\"unserializable-certainty\"".to_owned(),
        };
        let pin = match request.expected_policy_version {
            Some(version) => version.to_string(),
            None => "unpinned".to_owned(),
        };
        [
            request.actor.as_str(),
            certainty.trim_matches('"'),
            request.tenant.as_str(),
            request.application.as_str(),
            request.resource_class.as_str(),
            request.resource_instance.as_str(),
            request.action.as_str(),
            request.purpose.as_str(),
            &request.context_epoch.to_string(),
            &pin,
        ]
        .join("\u{1f}")
    }

    /// Look up a decision, serving it only if all four freshness axes still hold. A stale
    /// entry is evicted here, so a later lookup cannot find it either.
    pub(crate) fn get(
        &mut self,
        request: &DecisionRequest,
        policy_version: Option<PolicyVersion>,
        revocation_epoch: RevocationEpoch,
        context_epoch: ContextEpoch,
        authority_generation: DelegationAuthorityGeneration,
    ) -> Result<Decision, CacheMiss> {
        let key = Self::key(request);
        let Some(entry) = self.entries.get(&key) else {
            self.statistics.misses += 1;
            return Err(CacheMiss::Absent);
        };
        // Fail-closed on a saturated freshness axis. A counter at its last position can no
        // longer advance, so a mutation that should invalidate this entry (a revocation, a
        // grant, a certainty change, an activation) cannot move the axis it is keyed on, and
        // equality would keep serving a decision that is no longer safe. A saturated axis can
        // therefore never be proven fresh: the entry is evicted and the decision recomputed
        // every time.
        let saturated = policy_version.is_some_and(PolicyVersion::is_saturated)
            || revocation_epoch.is_saturated()
            || context_epoch.is_saturated()
            || authority_generation.is_saturated();
        let stale = if saturated {
            Some(CacheMiss::AxisSaturated)
        } else if Some(entry.policy_version) != policy_version {
            Some(CacheMiss::StalePolicyVersion)
        } else if entry.revocation_epoch != revocation_epoch {
            Some(CacheMiss::StaleRevocationEpoch)
        } else if entry.authority_generation != authority_generation {
            Some(CacheMiss::StaleDelegationAuthorityGeneration)
        } else if entry.context_epoch != context_epoch {
            Some(CacheMiss::StaleContextEpoch)
        } else {
            None
        };
        if let Some(reason) = stale {
            self.entries.remove(&key);
            self.statistics.misses += 1;
            self.statistics.evictions += 1;
            return Err(reason);
        }
        self.statistics.hits += 1;
        Ok(entry.decision.clone())
    }

    /// Store a decision. Decisions that do not name a policy version are not cacheable and
    /// are silently not stored; the caller does not need to know, because the only effect is
    /// that the next identical request is recomputed.
    ///
    /// At [`MAX_CACHED_DECISIONS`] entries a new key evicts the lowest-keyed existing entry.
    /// Evicting is safe in a way that retaining is not: the evicted decision is recomputed from
    /// live state on its next request, which is the same thing this cache does whenever it cannot
    /// prove an entry fresh.
    pub(crate) fn insert(
        &mut self,
        request: &DecisionRequest,
        decision: &Decision,
        revocation_epoch: RevocationEpoch,
        context_epoch: ContextEpoch,
        authority_generation: DelegationAuthorityGeneration,
    ) {
        let Some(policy_version) = decision.policy_version() else {
            return;
        };
        // A cache declared with no room caches nothing; every request is recomputed.
        if self.capacity == 0 {
            return;
        }
        let key = Self::key(request);
        if !self.entries.contains_key(&key) {
            while self.entries.len() >= self.capacity {
                let Some(oldest) = self.entries.keys().next().cloned() else {
                    break;
                };
                self.entries.remove(&oldest);
                self.statistics.evictions += 1;
            }
        }
        self.entries.insert(
            key,
            CacheEntry {
                decision: decision.clone(),
                policy_version,
                revocation_epoch,
                authority_generation,
                context_epoch,
            },
        );
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn statistics(&self) -> CacheStatistics {
        self.statistics
    }
}
