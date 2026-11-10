//! One self-contained assessment request: an area's evidence, a parameter set, a view and the
//! targets to assess (`docs/plans/2026-11-10-trust-math-v2.md` §3, §6).
//!
//! The parameter set is read as written and validated here, so an inadmissible set is a
//! refusal ([`TrustError::ParameterSet`]) rather than a parse failure. Input beyond a resource
//! ceiling computes nothing and answers every target with `resource-budget-exceeded`.

use serde::{Deserialize, Serialize};

use crate::{
    domain::SubjectId,
    error::TrustError,
    trust::{
        explain::Explanation,
        graph::{AreaGraph, Exclusions},
        number::Scalar,
        opinion::{Abstention, TrustOpinion},
        parameters::TrustParameterSet,
        signal::{AreaEvidence, AreaId, ViewSeeds},
    },
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AreaRequest {
    pub area: AreaId,
    /// Evaluation time, seconds on the evidence's clock.
    pub now: u64,
    pub parameters: TrustParameterSet,
    pub evidence: AreaEvidence,
    pub view: ViewSeeds,
    pub targets: Vec<SubjectId>,
}

/// Which number system computed an assessment (§7).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Arithmetic {
    /// [`crate::trust::number::Interval64`], the production system.
    Interval64,
    /// [`crate::rational::Rational`], the exact reference.
    Exact,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AreaAssessment {
    pub area: AreaId,
    pub now: u64,
    pub arithmetic: Arithmetic,
    /// `None` when a resource ceiling stopped the computation.
    pub exclusions: Option<Exclusions>,
    /// One per requested target, in request order.
    pub opinions: Vec<TrustOpinion>,
    /// One per requested target when asked for; `None` for an unknown target.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanations: Option<Vec<Option<Explanation>>>,
}

/// Assesses every target of `request` in the number system `S`, explaining each with at most
/// `explain` referees when given.
pub fn assess<S: Scalar>(
    request: &AreaRequest,
    arithmetic: Arithmetic,
    explain: Option<usize>,
) -> Result<AreaAssessment, TrustError> {
    let parameters = request.parameters.clone().validate()?;
    let exceeded = |request: &AreaRequest| AreaAssessment {
        area: request.area.clone(),
        now: request.now,
        arithmetic,
        exclusions: None,
        opinions: request
            .targets
            .iter()
            .map(|target| {
                TrustOpinion::abstaining(target.clone(), Abstention::ResourceBudgetExceeded)
            })
            .collect(),
        explanations: explain.map(|_| vec![None; request.targets.len()]),
    };
    let graph =
        match AreaGraph::<S>::build(&request.evidence, &request.area, request.now, &parameters) {
            Ok(graph) => graph,
            Err(TrustError::ResourceCeiling { .. }) => return Ok(exceeded(request)),
            Err(error) => return Err(error),
        };
    let view = match graph.view(&request.view) {
        Ok(view) => view,
        Err(TrustError::ResourceCeiling { .. }) => return Ok(exceeded(request)),
        Err(error) => return Err(error),
    };
    let opinions = request
        .targets
        .iter()
        .map(|target| view.opinion(target))
        .collect::<Result<Vec<_>, _>>()?;
    let explanations = match explain {
        Some(count) => Some(
            request
                .targets
                .iter()
                .map(|target| view.explain(target, count))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        None => None,
    };
    Ok(AreaAssessment {
        area: request.area.clone(),
        now: request.now,
        arithmetic,
        exclusions: Some(graph.exclusions().clone()),
        opinions,
        explanations,
    })
}
