//! One trust-opinion read (`docs/plans/2026-11-10-platform-trust-api.md` §5): prepared against
//! the published read authority, fetched without it (cut, cached graph, engine run on the
//! bounded compute pool), released only after reauthorization by the same instance.

use std::sync::Arc;

use ratahq_store::Store;

use super::{ReadAuthority, compute_passport};
use crate::{
    ServiceError,
    consumer::{TrustOpinionPlan, TrustServing},
    trust_evidence::{anchors_established, map_area},
    trust_opinion::{
        AreaKey, AreaScope, CachedArea, TRUST_OPINION_METHOD_ID, TrustLineage, TrustOpinionAnswer,
        TrustOpinionRequest, ViewRequest, build_area, evaluation_time, opinion,
    },
};

/// An authorized trust-opinion read bound to this instance.
pub struct PreparedTrustOpinion<S: Store> {
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    presented_token: String,
    plan: TrustOpinionPlan,
}

/// A computed answer that is released only after reauthorization by the same instance.
pub struct FetchedTrustOpinion<S: Store> {
    prepared: PreparedTrustOpinion<S>,
    outcome: Result<TrustOpinionAnswer, ServiceError>,
}

impl<S: Store> ReadAuthority<S> {
    /// Authorize one trust opinion against this publication.
    pub fn prepare_trust_opinion(
        &self,
        presented_token: &str,
        request: TrustOpinionRequest,
        now: u64,
    ) -> Result<PreparedTrustOpinion<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let plan = self
            .core
            .prepare_trust_opinion(presented_token, request, now)?;
        Ok(PreparedTrustOpinion {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            plan,
        })
    }

    /// Reauthorize with a freshly sampled trusted time, then release the computed answer.
    pub fn finalize_trust_opinion(
        &self,
        fetched: FetchedTrustOpinion<S>,
        now: u64,
    ) -> Result<TrustOpinionAnswer, ServiceError> {
        self.ensure_not_poisoned()?;
        let prepared = fetched.prepared;
        if !Arc::ptr_eq(&self.store, &prepared.store) || self.operator != prepared.operator {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "trust opinion belongs to a different service instance".to_owned(),
            });
        }
        self.core.finalize_trust_opinion_authorization(
            &prepared.presented_token,
            &prepared.plan,
            now,
        )?;
        fetched.outcome
    }
}

fn compute_refused(error: ratahq_store::StoreError) -> ServiceError {
    ServiceError::DurableStateUnreadable {
        detail: error.to_string(),
    }
}

impl<S: Store + Clone> PreparedTrustOpinion<S> {
    /// Open the tenant's authenticated cut, check the anchors' continuity, take or build the
    /// area graph, and run the view. Failures stay opaque until finalize.
    pub async fn fetch(self) -> FetchedTrustOpinion<S> {
        let outcome = answer(&*self.store, &self.plan).await;
        FetchedTrustOpinion {
            prepared: self,
            outcome,
        }
    }
}

async fn answer<S: Store>(
    store: &S,
    plan: &TrustOpinionPlan,
) -> Result<TrustOpinionAnswer, ServiceError> {
    let frame = &plan.frame;
    let available = match &plan.serving {
        TrustServing::Unavailable { release_digest } => {
            return Ok(frame.release_unavailable(release_digest.clone(), None));
        }
        TrustServing::Available(available) => available,
    };
    let parts = &available.parts;
    let release = Arc::clone(&parts.release);
    let governor = Arc::clone(&available.governor);
    let cut = crate::evidence_persistence::open_authenticated_derivation_cut_cached(
        store,
        &parts.cut_cache,
        &parts.keys,
        &parts.tenant,
        move |bytes| {
            use ed25519_dalek::Signer;
            hex::encode(governor.sign(bytes).to_bytes())
        },
    )
    .await
    .map_err(|error| ServiceError::DurableStateUnreadable {
        detail: error.to_string(),
    })?;
    let content = &release.release.content;
    let anchors: Vec<_> = content
        .anchors
        .iter()
        .map(|anchor| &anchor.membership_handle)
        .collect();
    let head = cut.tenant_evidence_revision;
    if !anchors_established(cut.roster.as_ref(), &anchors) {
        return Ok(
            frame.release_unavailable(Some(release.release.content_digest.clone()), Some(head))
        );
    }
    let (bucket, now) = evaluation_time(release.decay_bucket_seconds, plan.prepared_at);
    let key = AreaKey {
        scope: AreaScope {
            tenant: parts.tenant.clone(),
            application: parts.application.clone(),
            context: content.context_id.clone(),
            release_digest: release.release.content_digest.clone(),
            bucket,
        },
        journal_head: head,
    };
    let area = parts
        .areas
        .get_or_build(key, || {
            let cut = Arc::clone(&cut);
            let release = Arc::clone(&release);
            let application = parts.application.clone();
            async move {
                let built = compute_passport(None, move || {
                    let content = &release.release.content;
                    let mapped = map_area(
                        &cut.records,
                        cut.roster.as_ref(),
                        &application,
                        &content.context_id,
                        content
                            .anchors
                            .iter()
                            .map(|anchor| &anchor.membership_handle),
                        now,
                    )?;
                    build_area(mapped, &release.parameters, now)
                })
                .await
                .map_err(compute_refused)??;
                Ok::<_, ServiceError>(Arc::new(built))
            }
        })
        .await?;
    let disputed = area.mapped.exclusions.disputed;
    let computed = {
        let area: Arc<CachedArea> = Arc::clone(&area);
        let release = Arc::clone(&release);
        let target = frame.subject.clone();
        let viewer = frame.viewer.clone();
        let explain = frame.explain;
        compute_passport(None, move || {
            let view = match &viewer {
                Some(viewer) => ViewRequest::Personal(viewer),
                None => ViewRequest::Community(&release.release.content.anchors),
            };
            opinion(&area, &release.parameters, now, &target, view, explain)
        })
        .await
        .map_err(compute_refused)??
    };
    Ok(frame.published(
        &computed,
        disputed,
        TrustLineage {
            method_id: TRUST_OPINION_METHOD_ID,
            release_digest: Some(release.release.content_digest.clone()),
            parameter_digest: Some(release.parameter_digest.clone()),
            evidence_journal_head: Some(head),
            evaluated_at_unix_seconds: bucket.map(|_| now),
        },
    ))
}

#[cfg(test)]
impl<S: Store> ReadAuthority<S> {
    /// Area-graph builds the trust cache of this instance has started.
    pub(crate) fn trust_area_builds(&self) -> u64 {
        self.core.contextual_evidence().map_or(
            0,
            crate::contextual_evidence::ContextualEvidence::trust_area_builds,
        )
    }

    /// Community chain runs of the areas this instance has cached.
    pub(crate) fn trust_community_runs(&self) -> u64 {
        self.core.contextual_evidence().map_or(
            0,
            crate::contextual_evidence::ContextualEvidence::trust_community_runs,
        )
    }
}
