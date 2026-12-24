//! One trust-opinion read (`docs/plans/2026-11-10-platform-trust-api.md` §5): prepared against
//! the published read authority, fetched without it (cut, cached graph, engine run on the
//! trust compute pool), released only after reauthorization by the same instance.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use ratahq_store::Store;
use ratahq_tenancy::domain::ApplicationId;

use super::{ReadAuthority, compute_trust, trust_admission};
use crate::{
    ServiceError,
    consumer::{ReleaseCheck, TrustOpinionPlan, TrustServing},
    evidence_contracts::{MembershipHandle, platform_handle_of},
    service::ReadCore,
    trust_evidence::{
        AreaSelection, CrossAppSource, all_established, area_sources, declares_unknown_control,
        effective_cross_app_parameters, map_area_with_cross_app,
    },
    trust_opinion::{
        AreaKey, AreaScope, CachedArea, ParameterSource, TRUST_OPINION_METHOD_ID, TrustAbstention,
        TrustComputeError, TrustLineage, TrustOpinionAnswer, TrustOpinionRequest, ViewRequest,
        build_area, evaluation_time, opinion,
    },
    trust_release::TRUST_DEFAULTS_ID,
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
    /// configured release that stopped serving since preparation — its window, an anchor's or
    /// verifier's admission, or the decay bucket moved — answers `release-unavailable`.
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
    /// Open the tenant's authenticated cut, check a release's anchors' and verifiers'
    /// continuity, take or build the area graph, and run the view. Failures stay opaque until
    /// finalize.
    pub async fn fetch(self) -> FetchedTrustOpinion<S> {
        let outcome = answer(&*self.store, &self.plan, &self.core).await;
        FetchedTrustOpinion {
            prepared: self,
            outcome,
        }
    }
}

/// The authors of an application whose evidence would be read were not checked: refused, never
/// read as "exclude nobody".
fn unchecked_application() -> ServiceError {
    ServiceError::DurableStateUnreadable {
        detail: "the authors of a trust source application were not checked".to_owned(),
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
    let governance = Arc::clone(&parts.governance);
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
    let head = cut.tenant_evidence_revision;
    let roster = cut.roster.as_ref();
    if let Some(release) = governance.release() {
        let content = &release.release.content;
        if !all_established(roster, &content.anchor_handles())
            || !all_established(roster, &content.verifier_handles())
        {
            return Ok(
                frame.release_unavailable(release.release.content_digest.clone(), Some(head))
            );
        }
    }
    let (bucket, now) = evaluation_time(governance.decay_bucket_seconds(), plan.prepared_at);
    let (parameter_source, parameter_set_id) = match governance.release() {
        Some(_) => (ParameterSource::Release, None),
        None => (ParameterSource::Default, Some(TRUST_DEFAULTS_ID)),
    };
    let lineage = TrustLineage {
        method_id: TRUST_OPINION_METHOD_ID,
        parameter_source,
        parameter_set_id,
        release_digest: governance
            .release()
            .map(|release| release.release.content_digest.clone()),
        parameter_digest: Some(governance.parameter_digest().to_owned()),
        evidence_journal_head: Some(head),
        evaluated_at_unix_seconds: bucket.map(|_| now),
    };
    if let Some(viewer) = &frame.viewer
        && declares_unknown_control(roster, viewer)
    {
        return Ok(frame.abstaining(TrustAbstention::ViewerControlUnknown, lineage));
    }

    let sources_scope = (
        parts.tenant.clone(),
        parts.application.clone(),
        parts.context.clone(),
    );
    let sources = match parts.areas.sources(&sources_scope, head) {
        Some(sources) => sources,
        None => {
            let cut = Arc::clone(&cut);
            let application = parts.application.clone();
            let context = parts.context.clone();
            let governance = Arc::clone(&governance);
            let sources = compute_trust(move || {
                area_sources(
                    &cut.records,
                    &application,
                    &context,
                    &governance.parameters().set().area_mapping,
                )
            })
            .await
            .map_err(compute_refused)?
            .map_err(TrustComputeError::from)?;
            let sources = Arc::new(sources);
            parts
                .areas
                .keep_sources(sources_scope, head, Arc::clone(&sources));
            sources
        }
    };
    // Every author is checked against its own application: the requesting one and each source
    // application. A platform handle is admitted for its own application by recomputation, never
    // by an identity lookup (`docs/plans/2026-11-10-platform-trust-api.md` §4).
    let mut excluded: BTreeMap<ApplicationId, BTreeSet<MembershipHandle>> = {
        let core = core.clone();
        let cut = Arc::clone(&cut);
        let tenant = parts.tenant.clone();
        let application = parts.application.clone();
        let context = parts.context.clone();
        let foreign: BTreeSet<ApplicationId> = plan
            .cross_app_sources
            .iter()
            .map(|(application, _)| application.clone())
            .collect();
        compute_trust(move || {
            let mut checked = vec![(application, sources)];
            for application in foreign {
                let sources = area_sources(&cut.records, &application, &context, &[])?;
                checked.push((application, Arc::new(sources)));
            }
            Ok::<_, TrustComputeError>(
                checked
                    .into_iter()
                    .map(|(application, sources)| {
                        let platform = platform_handle_of(&tenant, &application);
                        let excluded = sources
                            .iter()
                            .filter(|source| {
                                **source != platform
                                    && core
                                        .admitted_membership(
                                            tenant.as_str(),
                                            application.as_str(),
                                            source.as_str(),
                                        )
                                        .is_none()
                            })
                            .cloned()
                            .collect();
                        (application, excluded)
                    })
                    .collect(),
            )
        })
        .await
        .map_err(compute_refused)??
    };
    let excluded_sources = excluded
        .remove(&parts.application)
        .ok_or_else(unchecked_application)?;

    let cross_app_sources = plan.cross_app_sources.clone();
    let key = AreaKey {
        scope: AreaScope {
            tenant: parts.tenant.clone(),
            application: parts.application.clone(),
            context: parts.context.clone(),
            governance: governance.key().to_owned(),
        },
        bucket,
        journal_head: head,
        excluded_sources: excluded_sources.iter().cloned().collect(),
        excluded_cross_app_sources: excluded
            .iter()
            .flat_map(|(application, sources)| {
                sources
                    .iter()
                    .map(|source| (application.clone(), source.clone()))
            })
            .collect(),
        cross_app_sources: cross_app_sources.clone(),
    };
    let local_subject = frame.subject.clone();
    let cross_app_sources_for_build = cross_app_sources.clone();
    let cross_sources = cross_app_sources
        .iter()
        .map(|(application, subject)| {
            Ok(CrossAppSource {
                application: application.clone(),
                source_subject: subject.clone(),
                local_subject: local_subject.clone(),
                excluded_sources: excluded
                    .get(application)
                    .cloned()
                    .ok_or_else(unchecked_application)?,
            })
        })
        .collect::<Result<Vec<_>, ServiceError>>()?;
    let area = parts
        .areas
        .get_or_build(key, || {
            let cut = Arc::clone(&cut);
            let governance = Arc::clone(&governance);
            let application = parts.application.clone();
            let context = parts.context.clone();
            let platform = parts.platform.clone();
            async move {
                let built = compute_trust(move || {
                    let mapped = map_area_with_cross_app(
                        &cut.records,
                        cut.roster.as_ref(),
                        &AreaSelection {
                            application: &application,
                            context: &context,
                            platform: &platform,
                            anchors: governance.anchor_handles(),
                            verifiers: governance.verifier_handles().into_iter().collect(),
                            excluded_sources: &excluded_sources,
                            cutoff: now,
                        },
                        &governance.parameters().set().area_mapping,
                        &cross_sources,
                    )?;
                    let effective_parameters = effective_cross_app_parameters(
                        &mapped,
                        &context,
                        &local_subject,
                        &cross_app_sources_for_build,
                        governance.parameters(),
                    )?;
                    build_area(mapped, &effective_parameters, now)
                })
                .await
                .map_err(compute_refused)??;
                Ok::<_, ServiceError>(Arc::new(built))
            }
        })
        .await?;
    if governance.release().is_none()
        && frame.viewer.is_none()
        && area.anchor_row_empty(&parts.platform)
    {
        return Ok(frame.abstaining(TrustAbstention::NoPlatformAttestation, lineage));
    }
    let disputed = area.mapped.exclusions.disputed_about(&frame.subject);
    let computed = {
        let area: Arc<CachedArea> = Arc::clone(&area);
        let governance = Arc::clone(&governance);
        let context = parts.context.clone();
        let target = frame.subject.clone();
        let viewer = frame.viewer.clone();
        let explain = frame.explain;
        compute_trust(move || {
            let effective_parameters = effective_cross_app_parameters(
                &area.mapped,
                &context,
                &target,
                &cross_app_sources,
                governance.parameters(),
            )?;
            let view = match &viewer {
                Some(viewer) => ViewRequest::Personal(viewer),
                None => ViewRequest::Community(governance.anchors()),
            };
            opinion(&area, &effective_parameters, now, &target, view, explain)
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

    /// Resolve a membership handle's canonical subject id for cross-application tests.
    #[allow(clippy::unwrap_used)]
    pub(crate) fn core_identity_subject_for_handle_test(
        &self,
        application: &str,
        handle: &str,
    ) -> String {
        let app = ratahq_identity::ApplicationId::new(application.to_owned()).unwrap();
        let handle: ratahq_identity::MembershipHandle =
            serde_json::from_value(serde_json::json!(handle)).unwrap();
        self.core
            .identity()
            .membership_by_handle(&app, &handle)
            .unwrap()
            .subject
            .as_str()
            .to_owned()
    }
}
