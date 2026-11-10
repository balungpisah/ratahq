//! Points of view over one area graph (`docs/plans/2026-11-10-trust-math-v2.md` §3, §5).
//!
//! The community view seeds the chain at the governed anchors; the personal view seeds it at
//! the viewer alone (one group, weight 1), so the viewer's own evidence has `g = 1` and only
//! members within `D` referral hops of the viewer can receive weight. A view keeps the chain's
//! referee weights `g_u` for the last step (§6) and its clip factors for explanations.

use crate::{
    error::TrustError,
    rational::Rational,
    trust::{
        chain::{ChainRun, Seed, SparseVector, sparse_get},
        graph::AreaGraph,
        number::Scalar,
        signal::{SeedGroupId, ViewSeeds},
    },
};

/// The seed group of a personal view.
pub const PERSONAL_SEED_GROUP: &str = "viewer";

/// Which seeds a view started from, by member index.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewKind {
    Community,
    Personal { viewer: usize },
}

/// `g_u` by member: dense when most members carry weight, sparse otherwise, so a personal view
/// costs its neighbourhood and a community view still looks weights up in constant time.
#[derive(Clone, Debug)]
enum RefereeWeights<S> {
    Dense(Vec<Option<S>>),
    Sparse(SparseVector<S>),
}

impl<S> RefereeWeights<S> {
    fn get(&self, member: usize) -> Option<&S> {
        match self {
            Self::Dense(weights) => weights.get(member).and_then(Option::as_ref),
            Self::Sparse(weights) => sparse_get(weights, member),
        }
    }
}

/// One view's referee weights over an [`AreaGraph`].
#[derive(Debug)]
pub struct TrustView<'g, S> {
    graph: &'g AreaGraph<S>,
    kind: ViewKind,
    run: ChainRun<SeedGroupId, S>,
    weights: RefereeWeights<S>,
}

fn refuse(reason: impl Into<String>) -> TrustError {
    TrustError::TrustInput {
        reason: reason.into(),
    }
}

impl<S: Scalar> AreaGraph<S> {
    /// Runs the chain from `seeds`. Refuses an anchor or viewer that is not a member, and every
    /// seed refusal of the chain (including `C < ρ·a_k` for some seed share `a_k`).
    pub fn view(&self, seeds: &ViewSeeds) -> Result<TrustView<'_, S>, TrustError> {
        let (kind, chain_seeds) = match seeds {
            ViewSeeds::Community { anchors } => {
                let seeds = anchors
                    .iter()
                    .map(|anchor| {
                        let member = self.member_index(&anchor.member).ok_or_else(|| {
                            refuse(format!("anchor {} is not a member", anchor.member))
                        })?;
                        Ok(Seed {
                            member,
                            group: anchor.group.clone(),
                            raw_weight: anchor.raw_weight.clone(),
                        })
                    })
                    .collect::<Result<Vec<_>, TrustError>>()?;
                (ViewKind::Community, seeds)
            }
            ViewSeeds::Personal { viewer } => {
                let member = self
                    .member_index(viewer)
                    .ok_or_else(|| refuse(format!("viewer {viewer} is not a member")))?;
                let group = SeedGroupId::new(PERSONAL_SEED_GROUP)
                    .map_err(|error| refuse(error.to_string()))?;
                (
                    ViewKind::Personal { viewer: member },
                    vec![Seed {
                        member,
                        group,
                        raw_weight: Rational::one(),
                    }],
                )
            }
        };
        let run = self.chain().run(&chain_seeds)?;
        let members = self.members().len();
        let weights = if run.referee_weight.len().saturating_mul(16) >= members {
            let mut dense = vec![None; members];
            for (member, weight) in &run.referee_weight {
                dense[*member] = Some(weight.clone());
            }
            RefereeWeights::Dense(dense)
        } else {
            RefereeWeights::Sparse(run.referee_weight.clone())
        };
        Ok(TrustView {
            graph: self,
            kind,
            run,
            weights,
        })
    }
}

impl<'g, S: Scalar> TrustView<'g, S> {
    pub fn graph(&self) -> &'g AreaGraph<S> {
        self.graph
    }

    pub fn kind(&self) -> ViewKind {
        self.kind
    }

    /// The chain's full sparse result for this view.
    pub fn chain(&self) -> &ChainRun<SeedGroupId, S> {
        &self.run
    }

    /// `g_u`, `None` when exactly 0 (the member is unreachable or below quorum).
    pub fn referee_weight(&self, member: usize) -> Option<&S> {
        self.weights.get(member)
    }
}
