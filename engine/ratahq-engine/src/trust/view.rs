//! Points of view over one area graph (`docs/plans/2026-11-10-trust-math-v2.md` §3, §5).
//!
//! The community view seeds the chain at the governed anchors; the personal view seeds it at
//! the viewer alone (one group, weight 1), so the viewer's own evidence has `g = 1` and only
//! members within `D` referral hops of the viewer can receive weight. A view keeps the chain's
//! referee weights `g_u` for the last step (§6) and its clip factors for explanations.
//!
//! The chain run is the expensive part of a view and depends only on the graph and the seeds,
//! so it is an owned [`ViewState`] that can be kept beside its graph and reused for every
//! target: [`AreaGraph::view_with`] (or [`AreaGraph::opinion_with`] /
//! [`AreaGraph::explain_with`]) answers exactly what [`AreaGraph::view`] answers. A state is
//! bound to the graph that ran it and is refused by any other.

use crate::{
    SubjectId,
    error::TrustError,
    rational::Rational,
    trust::{
        chain::{ChainRun, Seed, SparseVector, sparse_get},
        explain::Explanation,
        graph::AreaGraph,
        number::Scalar,
        opinion::TrustOpinion,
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

/// One chain run of one graph from one set of seeds, owned so it can be kept and reused.
#[derive(Clone, Debug)]
pub struct ViewState<S> {
    graph: u64,
    kind: ViewKind,
    run: ChainRun<SeedGroupId, S>,
    weights: RefereeWeights<S>,
}

impl<S> ViewState<S> {
    pub fn kind(&self) -> ViewKind {
        self.kind
    }

    /// The chain's full sparse result for this view.
    pub fn chain(&self) -> &ChainRun<SeedGroupId, S> {
        &self.run
    }
}

#[derive(Debug)]
enum HeldState<'g, S> {
    Owned(Box<ViewState<S>>),
    Borrowed(&'g ViewState<S>),
}

/// One view's referee weights over an [`AreaGraph`].
#[derive(Debug)]
pub struct TrustView<'g, S> {
    graph: &'g AreaGraph<S>,
    state: HeldState<'g, S>,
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
        Ok(TrustView {
            graph: self,
            state: HeldState::Owned(Box::new(self.view_state(seeds)?)),
        })
    }

    /// The view over a state this graph ran. Refuses a state another graph ran.
    pub fn view_with<'g>(
        &'g self,
        state: &'g ViewState<S>,
    ) -> Result<TrustView<'g, S>, TrustError> {
        if state.graph != self.id() {
            return Err(refuse("the view state was run on another area graph"));
        }
        Ok(TrustView {
            graph: self,
            state: HeldState::Borrowed(state),
        })
    }

    /// [`TrustView::opinion`] over a kept state.
    pub fn opinion_with(
        &self,
        state: &ViewState<S>,
        target: &SubjectId,
    ) -> Result<TrustOpinion, TrustError> {
        self.view_with(state)?.opinion(target)
    }

    /// [`TrustView::explain`] over a kept state.
    pub fn explain_with(
        &self,
        state: &ViewState<S>,
        target: &SubjectId,
        max_referees: usize,
    ) -> Result<Option<Explanation>, TrustError> {
        self.view_with(state)?.explain(target, max_referees)
    }

    /// Runs the chain from `seeds` exactly as [`Self::view`] does and keeps the result.
    pub fn view_state(&self, seeds: &ViewSeeds) -> Result<ViewState<S>, TrustError> {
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
        Ok(ViewState {
            graph: self.id(),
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

    fn state(&self) -> &ViewState<S> {
        match &self.state {
            HeldState::Owned(state) => state,
            HeldState::Borrowed(state) => state,
        }
    }

    pub fn kind(&self) -> ViewKind {
        self.state().kind
    }

    /// The chain's full sparse result for this view.
    pub fn chain(&self) -> &ChainRun<SeedGroupId, S> {
        &self.state().run
    }

    /// `g_u`, `None` when exactly 0 (the member is unreachable or below quorum).
    pub fn referee_weight(&self, member: usize) -> Option<&S> {
        self.state().weights.get(member)
    }
}
