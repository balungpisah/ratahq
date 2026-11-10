//! One trust-opinion read (`docs/plans/2026-11-10-platform-trust-api.md` §5): prepared against
//! the published read authority, fetched without it (cut, cached graph, engine run on the
//! trust compute pool), released only after reauthorization by the same instance.

use std::{collections::BTreeSet, sync::Arc};

use ratahq_store::Store;

use super::{ReadAuthority, compute_trust, trust_admission};
use crate::{
    ServiceError,
    consumer::{ReleaseCheck, TrustOpinionPlan, TrustServing},
    evidence_contracts::MembershipHandle,
    service::ReadCore,
    trust_evidence::{
        AreaSelection, all_established, area_sources, has_established_entry, map_area,
    },
    trust_opinion::{
        AreaKey, AreaScope, CachedArea, TRUST_OPINION_METHOD_ID, TrustAbstention, TrustLineage,
        TrustOpinionAnswer, TrustOpinionRequest, ViewRequest, build_area, evaluation_time, opinion,
    },
};

/// An authorized trust-opinion read bound to this instance.
pub struct PreparedTrustOpinion<S: Store> {
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    presented_token: String,
    plan: TrustOpinionPlan,
    /// The authority the read was prepared against: the evidence sources' membership admission
    /// is read from it while the graph is selected.
    core: ReadCore,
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
            core: self.core.clone(),
        })
    }

    /// Reauthorize with a freshly sampled trusted time, then release the computed answer. A
    /// release that stopped serving since preparation — its window, an anchor's or verifier's
    /// admission, or the decay bucket moved — answers `release-unavailable`.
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
        let check = self.core.finalize_trust_opinion_authorization(
            &prepared.presented_token,
            &prepared.plan,
            now,
        )?;
        match check {
            ReleaseCheck::Holds => fetched.outcome,
            ReleaseCheck::Lapsed { release_digest } => {
                let head = fetched
                    .outcome
                    .ok()
                    .and_then(|answer| answer.lineage.evidence_journal_head);
                Ok(prepared
                    .plan
                    .frame
                    .release_unavailable(release_digest, head))
            }
        }
    }
}

fn compute_refused(error: ratahq_store::StoreError) -> ServiceError {
    ServiceError::DurableStateUnreadable {
        detail: error.to_string(),
    }
}

impl<S: Store + Clone> PreparedTrustOpinion<S> {
    /// Open the tenant's authenticated cut, check the anchors' and verifiers' continuity, take
    /// or build the area graph, and run the view. Failures stay opaque until finalize.
    pub async fn fetch(self) -> FetchedTrustOpinion<S> {
        let outcome = answer(&*self.store, &self.plan, &self.core).await;
        FetchedTrustOpinion {
            prepared: self,
            outcome,
        }
    }
}

async fn answer<S: Store>(
    store: &S,
    plan: &TrustOpinionPlan,
    core: &ReadCore,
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
    let cut = parts
        .areas
        .open_cut_serially(&parts.tenant, || async {
            let _admitted = trust_admission().await.map_err(compute_refused)?;
            crate::evidence_persistence::open_authenticated_derivation_cut_cached(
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
            })
        })
        .await?;
    let content = &release.release.content;
    let head = cut.tenant_evidence_revision;
    let roster = cut.roster.as_ref();
    if !all_established(roster, &content.anchor_handles())
        || !all_established(roster, &content.verifier_handles())
    {
        return Ok(
            frame.release_unavailable(Some(release.release.content_digest.clone()), Some(head))
        );
    }
    let (bucket, now) = evaluation_time(release.decay_bucket_seconds, plan.prepared_at);
    let lineage = TrustLineage {
        method_id: TRUST_OPINION_METHOD_ID,
        release_digest: Some(release.release.content_digest.clone()),
        parameter_digest: Some(release.parameter_digest.clone()),
        evidence_journal_head: Some(head),
        evaluated_at_unix_seconds: bucket.map(|_| now),
    };
    if let Some(viewer) = &frame.viewer
        && !has_established_entry(roster, viewer)
    {
        return Ok(frame.abstaining(TrustAbstention::ViewerControlUnknown, lineage));
    }

    let sources_scope = (
        parts.tenant.clone(),
        parts.application.clone(),
        content.context_id.clone(),
    );
    let sources = match parts.areas.sources(&sources_scope, head) {
        Some(sources) => sources,
        None => {
            let cut = Arc::clone(&cut);
            let application = parts.application.clone();
            let context = content.context_id.clone();
            let sources = Arc::new(
                compute_trust(move || area_sources(&cut.records, &application, &context))
                    .await
                    .map_err(compute_refused)?,
            );
            parts
                .areas
                .keep_sources(sources_scope, head, Arc::clone(&sources));
            sources
        }
    };
    let excluded_sources: Vec<MembershipHandle> = {
        let core = core.clone();
        let workload = plan.workload.clone();
        compute_trust(move || {
            sources
                .iter()
                .filter(|source| {
                    core.admit_membership_subject(&workload, source.as_str())
                        .is_err()
                })
                .cloned()
                .collect()
        })
        .await
        .map_err(compute_refused)?
    };

    let key = AreaKey {
        scope: AreaScope {
            tenant: parts.tenant.clone(),
            application: parts.application.clone(),
            context: content.context_id.clone(),
            release_digest: release.release.content_digest.clone(),
        },
        bucket,
        journal_head: head,
        excluded_sources: excluded_sources.clone(),
    };
    let area = parts
        .areas
        .get_or_build(key, || {
            let cut = Arc::clone(&cut);
            let release = Arc::clone(&release);
            let application = parts.application.clone();
            async move {
                let built = compute_trust(move || {
                    let content = &release.release.content;
                    let excluded: BTreeSet<MembershipHandle> =
                        excluded_sources.into_iter().collect();
                    let mapped = map_area(
                        &cut.records,
                        cut.roster.as_ref(),
                        &AreaSelection {
                            application: &application,
                            context: &content.context_id,
                            anchors: content.anchor_handles(),
                            verifiers: content.verifier_handles().into_iter().collect(),
                            excluded_sources: &excluded,
                            cutoff: now,
                        },
                    )?;
                    build_area(mapped, &release.parameters, now)
                })
                .await
                .map_err(compute_refused)??;
                Ok::<_, ServiceError>(Arc::new(built))
            }
        })
        .await?;
    let disputed = area.mapped.exclusions.disputed_about(&frame.subject);
    let computed = {
        let area: Arc<CachedArea> = Arc::clone(&area);
        let release = Arc::clone(&release);
        let target = frame.subject.clone();
        let viewer = frame.viewer.clone();
        let explain = frame.explain;
        compute_trust(move || {
            let view = match &viewer {
                Some(viewer) => ViewRequest::Personal(viewer),
                None => ViewRequest::Community(&release.release.content.anchors),
            };
            opinion(&area, &release.parameters, now, &target, view, explain)
        })
        .await
        .map_err(compute_refused)??
    };
    Ok(frame.published(&computed, disputed, lineage))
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
