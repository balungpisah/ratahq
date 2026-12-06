//! Authorization of one trust-opinion read against the published read authority
//! (`docs/plans/2026-11-10-platform-trust-api.md` §5).
//!
//! The target is authorized exactly as the passport projection authorizes its subject:
//! [`ReadCore::prepare_passport_read`] runs on the same grant coordinates with no source
//! scopes, and the caller's own standalone owner-presentation grant must match — a trust
//! opinion has no claim page whose rows could carry the grant instead. The grant's period must
//! also cover the serving time, because the opinion is about now. A personal view's viewer is
//! admitted by [`ReadCore::admit_membership_subject`], the admission every workload effect uses;
//! it refuses the application's platform handle, so the platform is never a target or a viewer.
//!
//! With no release configured for the (application, context) the read is served under the
//! built-in defaults (`docs/plans/2026-11-10-platform-trust-api.md` §4); nothing else has to be
//! configured: the tenant's evidence custody is derived from the evidence master when it has no
//! explicit entry, and no continuity roster is required. Finalize re-runs the whole authorization
//! with fresh time: a drift of the grant or the selection is refused; a configured release that
//! stopped serving (window, anchor or verifier admission, or a new decay bucket) is reported so
//! the read answers `release-unavailable`. Under the defaults nothing can stop serving: an
//! answer evaluated in the bucket of preparation is released, and says so in its lineage.

use std::sync::Arc;

use ed25519_dalek::SigningKey;
use ratahq_tenancy::domain::{ApplicationId, TenantId};

use super::{
    ConsentWitness, OwnerPresentedProjectionRequest, SUBMISSION_SCOPE, operation::consumer_refusal,
};
use crate::{
    client_auth::AuthorizedWorkload,
    contextual_evidence::TrustServingParts,
    error::ServiceError,
    evidence_contracts::MembershipHandle,
    service::ReadCore,
    trust_opinion::{AnswerFrame, TrustOpinionRequest, TrustOpinionView, evaluation_time},
    trust_release::TrustGovernance,
};

/// What the governance lets this read do, frozen at preparation.
pub(crate) enum TrustServing {
    /// A configured release cannot serve (window, or an anchor or verifier is not an admitted
    /// member): answer `release-unavailable` without computing.
    Unavailable {
        release_digest: String,
    },
    Available(Box<TrustAvailable>),
}

pub(crate) struct TrustAvailable {
    pub parts: TrustServingParts,
    pub governor: Arc<SigningKey>,
}

impl TrustServing {
    fn governance(&self) -> Option<&TrustGovernance> {
        match self {
            Self::Unavailable { .. } => None,
            Self::Available(available) => Some(&available.parts.governance),
        }
    }
}

/// Whether the governance a fetched answer was computed under still serves at finalize.
pub(crate) enum ReleaseCheck {
    Holds,
    /// Release `release_unavailable` instead of the computed answer.
    Lapsed {
        release_digest: String,
    },
}

fn unconfigured(detail: &str) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "contextual-evidence-unconfigured",
        detail: detail.to_owned(),
    }
}

pub(crate) struct TrustOpinionPlan {
    pub workload: AuthorizedWorkload,
    pub request: TrustOpinionRequest,
    pub frame: AnswerFrame,
    query: ratahq_store::ContributionProjectionQuery,
    consent: ConsentWitness,
    /// Authorized cross-application source scopes `(source_application, source_subject_handle)`,
    /// sorted and deduplicated. Empty when `request.sources` is empty.
    pub cross_app_sources: Vec<(ApplicationId, MembershipHandle)>,
    pub serving: TrustServing,
    /// The trusted serving time at preparation; the decay bucket is chosen from it.
    pub prepared_at: u64,
}

fn malformed(detail: &str) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "malformed-request",
        detail: detail.to_owned(),
    }
}

impl ReadCore {
    pub(crate) fn prepare_trust_opinion(
        &self,
        presented_token: &str,
        request: TrustOpinionRequest,
        now: u64,
    ) -> Result<TrustOpinionPlan, ServiceError> {
        match (request.view, &request.viewer) {
            (TrustOpinionView::Community, Some(_)) => {
                return Err(malformed("a community view takes no viewer"));
            }
            (TrustOpinionView::Personal, None) => {
                return Err(malformed("a personal view requires a viewer"));
            }
            _ => {}
        }
        let projection = OwnerPresentedProjectionRequest {
            subject: request.subject.clone(),
            sources: request.sources.clone(),
            owner_presentation_grant_id: request.owner_presentation_grant_id.clone(),
            purpose: request.purpose,
            recipient: request.recipient.clone(),
            period: request.period.clone(),
            after_claim_id: None,
            limit: None,
        };
        let (query, authorized_sources, consent) =
            self.prepare_passport_read(presented_token, &projection, now)?;
        if !consent.standalone_matched {
            return consumer_refusal(
                "owner-presentation-refused",
                "no admitted claim binds this subject, purpose, recipient, period, and owner-presented grant",
            );
        }
        if now < request.period.starts_at_unix_seconds || now > request.period.ends_at_unix_seconds
        {
            return consumer_refusal(
                "owner-presentation-refused",
                "the presented grant period does not cover the serving time",
            );
        }
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let admitted = |handle: &str| {
            self.admit_membership_subject(&workload, handle)
                .and_then(|admitted| {
                    MembershipHandle::new(admitted.handle.as_str()).map_err(|_| {
                        ServiceError::ConsumerRefused {
                            code: "membership-not-admitted",
                            detail: "the presented membership does not admit this effect"
                                .to_owned(),
                        }
                    })
                })
        };
        let subject = admitted(&request.subject)?;
        let viewer = request.viewer.as_deref().map(admitted).transpose()?;
        let mut cross_app_sources = Vec::with_capacity(authorized_sources.len());
        for source in authorized_sources {
            let app = ApplicationId::new(source.application_id).map_err(|_| {
                ServiceError::ConsumerRefused {
                    code: "owner-presentation-refused",
                    detail: "a source application id is not canonical".to_owned(),
                }
            })?;
            let handle = MembershipHandle::new(source.subject).map_err(|_| {
                ServiceError::ConsumerRefused {
                    code: "owner-presentation-refused",
                    detail: "a source membership handle is not canonical".to_owned(),
                }
            })?;
            cross_app_sources.push((app, handle));
        }
        cross_app_sources.sort();
        cross_app_sources.dedup();
        let serving = self.trust_serving(&workload, &request, now)?;
        Ok(TrustOpinionPlan {
            frame: AnswerFrame {
                subject,
                area: request.context_id.clone(),
                view: request.view,
                viewer,
                explain: request.explain,
            },
            workload,
            request,
            query,
            consent,
            cross_app_sources,
            serving,
            prepared_at: now,
        })
    }

    /// The governance of this read, and whether it serves at `now`. The service must hold the
    /// tenant's evidence custody (the ledger and a governor seed to seal its cut), explicit or
    /// derived from the evidence master; otherwise the read is refused as unconfigured. A configured release serves inside its window with
    /// every anchor and verifier an admitted member of the application (their established
    /// continuity is checked against the cut's roster at fetch); the defaults always serve.
    fn trust_serving(
        &self,
        workload: &AuthorizedWorkload,
        request: &TrustOpinionRequest,
        now: u64,
    ) -> Result<TrustServing, ServiceError> {
        let Some(catalog) = self.contextual_evidence() else {
            return Err(unconfigured(
                "no evidence custody is configured for this service",
            ));
        };
        let invalid = || ServiceError::ConsumerRefused {
            code: "application-context-invalid",
            detail: "workload tenant or application is not canonical".to_owned(),
        };
        let tenant = TenantId::new(workload.tenant_id.clone()).map_err(|_| invalid())?;
        let application =
            ApplicationId::new(workload.application_id.clone()).map_err(|_| invalid())?;
        let parts =
            catalog.trust_parts(&tenant, &application, &request.context_id, self.custody())?;
        let Some(governor) = parts.governor.clone() else {
            return Err(unconfigured(
                "no evidence continuity governor is configured for this tenant",
            ));
        };
        if let Some(release) = parts.governance.release() {
            let content = &release.release.content;
            let governed_admitted = content
                .anchor_handles()
                .into_iter()
                .chain(content.verifier_handles())
                .all(|handle| {
                    self.admit_membership_subject(workload, handle.as_str())
                        .is_ok()
                });
            if !(release.in_effect(now) && governed_admitted) {
                return Ok(TrustServing::Unavailable {
                    release_digest: release.release.content_digest.clone(),
                });
            }
        }
        Ok(TrustServing::Available(Box::new(TrustAvailable {
            governor,
            parts,
        })))
    }

    /// Re-run the authorization with fresh time and refuse any drift of the grant or selection
    /// since preparation; report whether the release still serves the computed answer.
    pub(crate) fn finalize_trust_opinion_authorization(
        &self,
        presented_token: &str,
        plan: &TrustOpinionPlan,
        now: u64,
    ) -> Result<ReleaseCheck, ServiceError> {
        self.check_frozen_workload(presented_token, &plan.workload, now)?;
        let fresh = self.prepare_trust_opinion(presented_token, plan.request.clone(), now)?;
        if fresh.query != plan.query {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "trust opinion authorization changed its selection during fetch".to_owned(),
            });
        }
        if fresh.consent != plan.consent || fresh.cross_app_sources != plan.cross_app_sources {
            return consumer_refusal(
                "owner-presentation-refused",
                "consent or membership state changed during the read",
            );
        }
        let Some(governance) = plan.serving.governance() else {
            // The answer is already `release-unavailable`.
            return Ok(ReleaseCheck::Holds);
        };
        let Some(release) = governance.release() else {
            // The catalog is fixed for the life of the service: defaults stay defaults.
            return Ok(ReleaseCheck::Holds);
        };
        let serves = fresh
            .serving
            .governance()
            .and_then(TrustGovernance::release)
            .is_some_and(|fresh| {
                fresh.release.content_digest == release.release.content_digest
                    && evaluation_time(fresh.decay_bucket_seconds, now).0
                        == evaluation_time(release.decay_bucket_seconds, plan.prepared_at).0
            });
        Ok(if serves {
            ReleaseCheck::Holds
        } else {
            ReleaseCheck::Lapsed {
                release_digest: release.release.content_digest.clone(),
            }
        })
    }
}
