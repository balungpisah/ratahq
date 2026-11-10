//! Authorization of one trust-opinion read against the published read authority
//! (`docs/plans/2026-11-10-platform-trust-api.md` §5).
//!
//! The target is authorized exactly as the passport projection authorizes its subject:
//! [`ReadCore::prepare_passport_read`] runs on the same grant coordinates with no source
//! scopes, and the caller's own standalone owner-presentation grant must match — a trust
//! opinion has no claim page whose rows could carry the grant instead. The grant's period must
//! also cover the serving time, because the opinion is about now. A personal view's viewer is
//! admitted by [`ReadCore::admit_membership_subject`], the admission every workload effect uses.
//! Finalize re-runs the whole authorization with fresh time and refuses any drift.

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
    trust_opinion::{AnswerFrame, TrustOpinionRequest, TrustOpinionView},
    trust_release::AdmittedTrustRelease,
};

/// What the release lets this read do, frozen at preparation.
pub(crate) enum TrustServing {
    /// Answer `release-unavailable` without computing; the digest is known when a release is
    /// configured but outside its window, or an anchor is not an admitted member.
    Unavailable {
        release_digest: Option<String>,
    },
    Available(TrustAvailable),
}

pub(crate) struct TrustAvailable {
    pub parts: TrustServingParts,
    pub governor: Arc<SigningKey>,
}

impl TrustServing {
    /// The comparable part: which release, and whether it serves.
    fn witness(&self) -> (Option<&str>, bool) {
        match self {
            Self::Unavailable { release_digest } => (release_digest.as_deref(), false),
            Self::Available(available) => (
                Some(available.parts.release.release.content_digest.as_str()),
                true,
            ),
        }
    }
}

pub(crate) struct TrustOpinionPlan {
    pub workload: AuthorizedWorkload,
    pub request: TrustOpinionRequest,
    pub frame: AnswerFrame,
    query: ratahq_store::ContributionProjectionQuery,
    consent: ConsentWitness,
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
            sources: Vec::new(),
            owner_presentation_grant_id: request.owner_presentation_grant_id.clone(),
            purpose: request.purpose,
            recipient: request.recipient.clone(),
            period: request.period.clone(),
            after_claim_id: None,
            limit: None,
        };
        let (query, _, consent) = self.prepare_passport_read(presented_token, &projection, now)?;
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
            serving,
            prepared_at: now,
        })
    }

    /// The release that governs this read, and whether it serves at `now`: configured for the
    /// workload's tenant, application and context, inside its window, every anchor an
    /// admitted member of the application, and a governor seed in custody. Established
    /// continuity of the anchors is checked against the cut's roster at fetch.
    fn trust_serving(
        &self,
        workload: &AuthorizedWorkload,
        request: &TrustOpinionRequest,
        now: u64,
    ) -> Result<TrustServing, ServiceError> {
        let unavailable = |release: Option<&AdmittedTrustRelease>| TrustServing::Unavailable {
            release_digest: release.map(|release| release.release.content_digest.clone()),
        };
        let Some(catalog) = self.contextual_evidence() else {
            return Ok(unavailable(None));
        };
        let invalid = || ServiceError::ConsumerRefused {
            code: "application-context-invalid",
            detail: "workload tenant or application is not canonical".to_owned(),
        };
        let tenant = TenantId::new(workload.tenant_id.clone()).map_err(|_| invalid())?;
        let application =
            ApplicationId::new(workload.application_id.clone()).map_err(|_| invalid())?;
        let Some(parts) =
            catalog.trust_parts(&tenant, &application, &request.context_id, self.custody())
        else {
            return Ok(unavailable(None));
        };
        let release = Arc::clone(&parts.release);
        let anchors_admitted = release.release.content.anchors.iter().all(|anchor| {
            self.admit_membership_subject(workload, anchor.membership_handle.as_str())
                .is_ok()
        });
        match (&parts.governor, release.in_effect(now) && anchors_admitted) {
            (Some(governor), true) => Ok(TrustServing::Available(TrustAvailable {
                governor: Arc::clone(governor),
                parts,
            })),
            _ => Ok(unavailable(Some(&release))),
        }
    }

    /// Re-run the authorization with fresh time and refuse any drift since preparation.
    pub(crate) fn finalize_trust_opinion_authorization(
        &self,
        presented_token: &str,
        plan: &TrustOpinionPlan,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.check_frozen_workload(presented_token, &plan.workload, now)?;
        let fresh = self.prepare_trust_opinion(presented_token, plan.request.clone(), now)?;
        if fresh.query != plan.query {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "trust opinion authorization changed its selection during fetch".to_owned(),
            });
        }
        if fresh.consent != plan.consent {
            return consumer_refusal(
                "owner-presentation-refused",
                "consent or membership state changed during the read",
            );
        }
        if fresh.serving.witness() != plan.serving.witness() {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "the trust release changed its availability during fetch".to_owned(),
            });
        }
        Ok(())
    }
}
