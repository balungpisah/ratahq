use std::collections::{BTreeMap, BTreeSet};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};

use super::{
    ContributionClaimState, ContributionPeriod, ContributionPurpose, MANAGEMENT_SCOPE,
    SUBMISSION_SCOPE, StampedContributionClaim,
    claims::{decode_contribution_claim, validate_text},
    contribution_key, contribution_scope_key,
    operation::consumer_refusal,
    parse_contribution_key,
};
use crate::{
    client_auth::AuthorizedWorkload, error::ServiceError,
    owner_grants::OwnerPresentationGrantQuery, service::ReadCore,
};
use ratahq_engine::SubjectId;
use ratahq_identity::{
    ApplicationId as IdentityApplicationId, MembershipHandle, MembershipState,
    ParticipationEpochStatus, PersonDisposition, TenantId as IdentityTenantId,
};
use ratahq_tenancy::domain::{ApplicationId, TenantId};

pub const DEFAULT_PASSPORT_LIMIT: u16 = 50;

pub const MAX_PASSPORT_LIMIT: u16 = 200;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentedProjectionRequest {
    /// The caller's membership handle in its own application — never a canonical subject id.
    pub subject: String,
    /// Applications, in the caller's tenant, whose memberships for the same person this read
    /// explicitly selects. Each source is authorized by a standalone owner-presentation grant
    /// registered by that source application; an empty list reads only the caller's scope.
    /// Until sharing is published, any application but the caller's own is refused.
    #[serde(default)]
    pub sources: Vec<String>,
    pub owner_presentation_grant_id: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub after_claim_id: Option<String>,
    pub limit: Option<u16>,
}

/// A served reliability-derivation request. The caller names the evidence key and its trial
/// declarations only; the parameter set, context digests, cutoff, and all key material come
/// from governed configuration and the authorized workload — never from the request.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReliabilityDerivationServingRequest {
    pub key: crate::reliability_derivation::ReliabilityKey,
    pub declarations: Vec<crate::reliability_derivation::TrialEligibilityDeclaration>,
    /// Requested mapping hops; bounded by the governed parameter set's maximum.
    pub mapping_hops: usize,
}

/// A served room-moderation request. The caller supplies the governor-signed grouping and
/// the projection input; the room declaration and policy are catalog-owned.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomModerationServingRequest {
    pub room_id: crate::context_contracts::RoomId,
    pub grouping: crate::room_moderation_projection::RoomInfluenceGrouping,
    pub input: crate::room_moderation_projection::RoomModerationProjectionInput,
}

/// Everything a detached reliability-derivation fetch needs, frozen against the immutable authority.
/// The workload triple identifies the authorized scope; the plan carries governed material.
pub(crate) struct ReliabilityDerivationPlan {
    pub workload: AuthorizedWorkload,
    pub parts: crate::contextual_evidence::DerivationServingParts,
}

/// The same for one room-moderation projection.
pub(crate) struct RoomModerationPlan {
    pub workload: AuthorizedWorkload,
    pub parts: crate::contextual_evidence::RoomServingParts,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignalTypeCounts {
    pub active: u32,
    pub disputed: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PassportSignal {
    pub claim: StampedContributionClaim,
    pub state: ContributionClaimState,
    pub finalized: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContributionCoverageState {
    ObservedActivity,
    DeclaredInactivity,
    NotObserved,
    NotIntegrated,
    NotDisclosed,
    Unknown,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PassportProjection {
    pub subject: String,
    pub owner_presentation_grant_id: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub signals: Vec<PassportSignal>,
    pub counts_by_type: BTreeMap<String, SignalTypeCounts>,
    pub next_cursor: Option<String>,
    pub coverage_states: Vec<ContributionCoverageState>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DisputeState {
    pub claim_id: String,
    pub participation_epoch: u64,
    pub state: ContributionClaimState,
    /// This claim, or one that it replaces, was disputed, whatever happened to it since.
    pub disputed: bool,
    pub lifecycle_event_ids: Vec<String>,
}

impl ReadCore {
    /// Parse a presented membership handle and admit its membership for this workload's
    /// effects. Handles are the only application-visible subject coordinates: admission
    /// resolves the handle inside the workload's application, requires the membership to be
    /// the pair-reserving, Active membership of a canonical, currently controlled person in
    /// the workload's tenant, and requires that person's participation epoch to be Active.
    ///
    /// Every refusal is opaque: malformed handle, unknown handle, foreign tenant, any
    /// non-active membership state, a provisional or terminal person, suspected-duplicate or
    /// contested uncertainty, withdrawn control, and a non-active epoch all return the same
    /// refusal so the endpoint is never an oracle over identity states.
    ///
    /// The workload application's platform handle is never a membership: it is recognised by
    /// recomputation (`ratahq_contract::platform_handle`) before any identity lookup and refused
    /// like an unknown handle, so no identity record can ever be confused with it. The one place
    /// it is admitted is as an evidence actor ([`Self::admit_evidence_actor`]).
    pub(crate) fn admit_membership_subject(
        &self,
        workload: &AuthorizedWorkload,
        subject: &str,
    ) -> Result<AdmittedMembership, ServiceError> {
        if is_workload_platform_handle(workload, subject) {
            return Err(membership_not_admitted());
        }
        self.admitted_membership(&workload.tenant_id, &workload.application_id, subject)
            .ok_or_else(membership_not_admitted)
    }

    /// As [`Self::admit_membership_subject`], for a permission the application gives itself, or
    /// widens, as its person allowed it there. Refused once the person linked the account.
    pub(crate) fn admit_application_permission(
        &self,
        workload: &AuthorizedWorkload,
        subject: &str,
    ) -> Result<AdmittedMembership, ServiceError> {
        let admitted = self.admit_membership_subject(workload, subject)?;
        let identity = self.identity();
        IdentityApplicationId::new(workload.application_id.clone())
            .ok()
            .and_then(|application| identity.membership_by_handle(&application, &admitted.handle))
            .ok_or_else(membership_not_admitted)
            .and_then(|account| {
                identity
                    .check_application_permits(account)
                    .map_err(|_| super::permission_needs_person())
            })?;
        Ok(admitted)
    }

    /// The currently admitted membership `subject` holds in `application` of `tenant`: Active,
    /// of a canonical person whose control and participation are current.
    pub(crate) fn admitted_membership(
        &self,
        tenant: &str,
        application: &str,
        subject: &str,
    ) -> Option<super::AdmittedMembership> {
        let handle = MembershipHandle::deserialize(serde::de::value::StrDeserializer::<
            serde::de::value::Error,
        >::new(subject))
        .ok()?;
        let application = IdentityApplicationId::new(application.to_owned()).ok()?;
        let tenant = IdentityTenantId::new(tenant.to_owned()).ok()?;
        let membership = self
            .identity()
            .membership_by_handle(&application, &handle)
            .filter(|membership| {
                membership.tenant == tenant && membership.state == MembershipState::Active
            })?;
        self.identity()
            .person(&membership.subject)
            .filter(|person| {
                person.uncertainty().is_none()
                    && person.control().is_current()
                    && *person.disposition() == PersonDisposition::Canonical
                    && person.participation().status() == ParticipationEpochStatus::Active
            })?;
        Some(super::AdmittedMembership {
            handle,
            subject: membership.subject.clone(),
            membership_epoch: membership.membership_epoch,
            binding_epoch: membership.binding_epoch,
            linked_at: membership.claimed.as_ref().map(|claim| claim.claimed_at),
        })
    }

    /// Authorize one owner-presented read and freeze its selection: the caller's membership
    /// handle resolves to its admitted scope first, then each named source application
    /// contributes the same person's own membership scope. The returned vector pairs each
    /// `scope_keys[1..]` with the source application and handle it was authorized under, so
    /// release re-authorization can re-check the standalone grant per source scope. The
    /// witness freezes the caller's identity epochs, its standalone-grant match, and the
    /// membership's consent revision so a consent change mid-fetch is refused at finalize.
    pub(crate) fn prepare_passport_read(
        &self,
        presented_token: &str,
        request: &OwnerPresentedProjectionRequest,
        now: u64,
    ) -> Result<
        (
            ratahq_store::ContributionProjectionQuery,
            Vec<AuthorizedSourceScope>,
            ConsentWitness,
        ),
        ServiceError,
    > {
        validate_projection_request(request)?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let admitted = self.admit_membership_subject(&workload, &request.subject)?;
        let caller_subject = admitted.handle.as_str();
        let linked_at = admitted.linked_at;
        let mut scope_keys = vec![contribution_key(&workload, caller_subject)];
        let mut sources = Vec::with_capacity(request.sources.len());
        let tenant_id = workload.tenant_id.clone();
        for source_application_id in &request.sources {
            // Naming the caller's own application adds nothing: it is already scope zero.
            if source_application_id == &workload.application_id {
                continue;
            }
            let application =
                IdentityApplicationId::new(source_application_id.clone()).map_err(|_| {
                    ServiceError::ConsumerRefused {
                        code: "owner-presentation-refused",
                        detail: "a source application id is malformed".to_owned(),
                    }
                })?;
            // Sharing between applications is not published yet. The answer is the one a source
            // without a grant gets, and is given before the person's memberships are looked at.
            if !self.sharing_published() {
                return consumer_refusal(
                    "owner-presentation-refused",
                    "a source scope has no matching owner-presented grant",
                );
            }
            // The source scope is derived from the same canonical person's Active,
            // same-tenant membership. Its existence is not disclosure consent: absence
            // must be indistinguishable from a missing source-owned grant.
            let membership = self
                .identity()
                .pair_reserving_membership(&admitted.subject, &application)
                .filter(|membership| {
                    membership.subject == admitted.subject
                        && membership.tenant.as_str() == tenant_id
                        && membership.state == MembershipState::Active
                })
                .ok_or_else(|| ServiceError::ConsumerRefused {
                    code: "owner-presentation-refused",
                    detail: "a source scope has no matching owner-presented grant".to_owned(),
                })?;
            // A workload-enrolled member remains confined to its own application even if
            // its application-route login was later redeemed and unlinked.  The identity
            // query is historical by proof class, so unlinking the live binding cannot
            // launder the declaration into a cross-application source.
            if self
                .identity()
                .membership_claim(&membership.membership_id)
                .is_some()
            {
                return consumer_refusal(
                    "owner-presentation-refused",
                    "a source scope has no matching owner-presented grant",
                );
            }
            // Claim rows cannot consent to cross-application selection: the source scope is
            // authorized only by a standalone owner-presentation grant the source
            // application registered for its own handle, under the epochs live right now.
            if !self
                .owner_grants()
                .matches_owner_presentation_grant(OwnerPresentationGrantQuery {
                    tenant_id: &tenant_id,
                    application_id: source_application_id,
                    subject: membership.handle.as_str(),
                    grant_id: &request.owner_presentation_grant_id,
                    purpose: request.purpose,
                    recipient: &request.recipient,
                    period: (
                        request.period.starts_at_unix_seconds,
                        request.period.ends_at_unix_seconds,
                    ),
                    membership_epoch: membership.membership_epoch,
                    binding_epoch: membership.binding_epoch,
                    made_after: linked_at,
                })
            {
                return consumer_refusal(
                    "owner-presentation-refused",
                    "a source scope has no matching owner-presented grant",
                );
            }
            scope_keys.push(contribution_scope_key(
                &tenant_id,
                source_application_id,
                membership.handle.as_str(),
            ));
            sources.push(AuthorizedSourceScope {
                application_id: source_application_id.clone(),
                subject: membership.handle.as_str().to_owned(),
                membership_epoch: membership.membership_epoch,
                binding_epoch: membership.binding_epoch,
                consent_revision: self.owner_grants().owner_grant_consent_revision(
                    &tenant_id,
                    source_application_id,
                    membership.handle.as_str(),
                ),
            });
        }
        let after_record_key = request
            .after_claim_id
            .as_deref()
            .map(|cursor| decode_projection_cursor(cursor, &workload.tenant_id, &scope_keys))
            .transpose()?;
        let caller_consent = ConsentWitness {
            membership_epoch: admitted.membership_epoch,
            binding_epoch: admitted.binding_epoch,
            consent_revision: self.owner_grants().owner_grant_consent_revision(
                &tenant_id,
                &workload.application_id,
                caller_subject,
            ),
            standalone_matched: self.owner_grants().matches_owner_presentation_grant(
                OwnerPresentationGrantQuery {
                    tenant_id: &tenant_id,
                    application_id: &workload.application_id,
                    subject: caller_subject,
                    grant_id: &request.owner_presentation_grant_id,
                    purpose: request.purpose,
                    recipient: &request.recipient,
                    period: (
                        request.period.starts_at_unix_seconds,
                        request.period.ends_at_unix_seconds,
                    ),
                    membership_epoch: admitted.membership_epoch,
                    binding_epoch: admitted.binding_epoch,
                    made_after: None,
                },
            ),
        };
        Ok((
            ratahq_store::ContributionProjectionQuery {
                scope_keys,
                grant_id: request.owner_presentation_grant_id.clone(),
                purpose: request.purpose.as_str().to_owned(),
                recipient: request.recipient.clone(),
                period_start: request.period.starts_at_unix_seconds,
                period_end: request.period.ends_at_unix_seconds,
                after_record_key,
                limit: request.limit.unwrap_or(DEFAULT_PASSPORT_LIMIT),
            },
            sources,
            caller_consent,
        ))
    }

    pub(crate) fn project_contribution_page(
        request: &OwnerPresentedProjectionRequest,
        query: &ratahq_store::ContributionProjectionQuery,
        page: &ratahq_store::ContributionProjectionPage,
        standalone_authorized: bool,
    ) -> Result<PassportProjection, ServiceError> {
        let request_limit = request.limit.unwrap_or(DEFAULT_PASSPORT_LIMIT);
        if !page.matched_grant && !standalone_authorized {
            return consumer_refusal(
                "owner-presentation-refused",
                "no admitted claim binds this subject, purpose, recipient, period, and owner-presented grant",
            );
        }
        let invalid_page = || ServiceError::DurableStateUnreadable {
            detail: "stored contribution page violates its authorized selection".to_owned(),
        };
        // Pages are bounded by count and by stored bytes; either kind of truncation ends in
        // one lookahead row that is decoded and validated (a corrupt successor must not
        // manufacture a cursor), then dropped without being emitted.
        let record_lengths = page
            .records
            .iter()
            .map(|row| row.record_bytes.len())
            .collect::<Vec<_>>();
        let (emitted, truncated) =
            ratahq_store::split_contribution_projection_page(&record_lengths, request_limit)
                .map_err(|_| invalid_page())?;
        let counts_by_type = page
            .counts_by_type
            .iter()
            .map(|(signal_type, counts)| {
                Ok((
                    signal_type.clone(),
                    SignalTypeCounts {
                        active: projection_count(counts.active)?,
                        disputed: projection_count(counts.disputed)?,
                    },
                ))
            })
            .collect::<Result<BTreeMap<_, _>, ServiceError>>()?;
        let mut signals = Vec::with_capacity(emitted);
        let mut next_cursor = None;
        let mut previous_key = query.after_record_key.as_deref();
        for (position, row) in page.records.iter().enumerate() {
            let fields = row.projection.as_ref().ok_or_else(invalid_page)?;
            if !query.scope_keys.iter().any(|scope| scope == &row.scope_key)
                || previous_key.is_some_and(|key| row.record_key.as_str() <= key)
                || fields.grant_id != query.grant_id
                || fields.purpose != query.purpose
                || fields.recipient != query.recipient
                || fields.consent_start > query.period_end
                || fields.consent_end < query.period_start
                || fields.activity_at < query.period_start
                || fields.activity_at > query.period_end
                || fields.state == ratahq_store::ContributionProjectionState::Ineligible
                || (fields.confidential && query.purpose != "safety")
            {
                return Err(invalid_page());
            }
            previous_key = Some(&row.record_key);
            let stored = decode_contribution_claim(row)?;
            if position >= emitted {
                continue;
            }
            if truncated && position + 1 == emitted {
                next_cursor = Some(encode_projection_cursor(&row.record_key));
            }
            signals.push(PassportSignal {
                claim: stored.claim,
                state: stored.state,
                finalized: stored.finalized,
            });
        }
        let coverage_states = if counts_by_type.is_empty() {
            vec![ContributionCoverageState::NotObserved]
        } else {
            vec![ContributionCoverageState::ObservedActivity]
        };
        Ok(PassportProjection {
            subject: request.subject.clone(),
            owner_presentation_grant_id: request.owner_presentation_grant_id.clone(),
            purpose: request.purpose,
            recipient: request.recipient.clone(),
            period: request.period.clone(),
            signals,
            counts_by_type,
            next_cursor,
            coverage_states,
        })
    }

    pub(crate) fn prepare_dispute_read(
        &self,
        presented_token: &str,
        claim_id: &str,
        now: u64,
    ) -> Result<String, ServiceError> {
        validate_text("claim_id", claim_id, 128)?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        Ok(contribution_key(&workload, claim_id))
    }

    pub(crate) fn prepare_management_dispute_read(
        &self,
        presented_token: &str,
        application_id: &str,
        claim_id: &str,
        now: u64,
    ) -> Result<String, ServiceError> {
        validate_text("claim_id", claim_id, 128)?;
        if crate::client_auth::validate_consumer_identifier(application_id).is_err() {
            return consumer_refusal(
                "application-context-invalid",
                "application identifier is not canonical",
            );
        }
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        if !self
            .client_authority()
            .registered_clients()
            .any(|registration| {
                registration.tenant_id == manager.tenant_id
                    && registration.application_id == application_id
            })
        {
            return consumer_refusal(
                "claim-not-found",
                "claim is not admitted for this application",
            );
        }
        Ok(format!(
            "{}\u{1f}{application_id}\u{1f}{claim_id}",
            manager.tenant_id
        ))
    }

    /// Authorize one served reliability derivation and freeze every governed input under the
    /// immutable authority. The request contributes only the key, declarations, and requested hops;
    /// workload tenant/application bind the parameter set, the ledger partition, and the
    /// governor that seals the manifest.
    pub(crate) fn prepare_reliability_derivation(
        &self,
        presented_token: &str,
        request: ReliabilityDerivationServingRequest,
        now: u64,
    ) -> Result<ReliabilityDerivationPlan, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        // The reliability subject must be an Active, pair-reserving membership inside this
        // workload's own application — the roster alone cannot establish current membership.
        self.admit_membership_subject(&workload, request.key.source_continuity.as_str())?;
        let catalog = self
            .contextual_evidence()
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "contextual-evidence-unconfigured",
                detail: "no governed contextual evidence is configured for this service".to_owned(),
            })?;
        let tenant = TenantId::new(workload.tenant_id.clone()).map_err(|_| {
            ServiceError::ConsumerRefused {
                code: "application-context-invalid",
                detail: "workload tenant is not canonical".to_owned(),
            }
        })?;
        let application = ApplicationId::new(workload.application_id.clone()).map_err(|_| {
            ServiceError::ConsumerRefused {
                code: "application-context-invalid",
                detail: "workload application is not canonical".to_owned(),
            }
        })?;
        let parts =
            catalog.derivation_parts(&tenant, &application, request, self.custody(), now)?;
        Ok(ReliabilityDerivationPlan { workload, parts })
    }

    /// Authorize one served room-moderation projection against the immutable authority. The grouping's
    /// declared tenant, application, and room must equal the authorized workload's own —
    /// checked here as an explicit refusal before any opaque engine check.
    pub(crate) fn prepare_room_moderation(
        &self,
        presented_token: &str,
        request: RoomModerationServingRequest,
        now: u64,
    ) -> Result<RoomModerationPlan, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let catalog = self
            .contextual_evidence()
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "contextual-evidence-unconfigured",
                detail: "no governed contextual evidence is configured for this service".to_owned(),
            })?;
        let tenant = TenantId::new(workload.tenant_id.clone()).map_err(|_| {
            ServiceError::ConsumerRefused {
                code: "application-context-invalid",
                detail: "workload tenant is not canonical".to_owned(),
            }
        })?;
        let application = ApplicationId::new(workload.application_id.clone()).map_err(|_| {
            ServiceError::ConsumerRefused {
                code: "application-context-invalid",
                detail: "workload application is not canonical".to_owned(),
            }
        })?;
        let parts = catalog.room_parts(&tenant, &application, request, self.custody(), now)?;
        Ok(RoomModerationPlan { workload, parts })
    }

    /// Reauthorize after a detached fetch and prove the workload selection did not change
    /// during the detached fetch. The governed plan is config-deterministic, so a
    /// matching workload triple plus a matching unconfigured state reproduces it exactly.
    pub(crate) fn finalize_reliability_derivation_authorization(
        &self,
        presented_token: &str,
        plan: &ReliabilityDerivationPlan,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.check_frozen_workload(presented_token, &plan.workload, now)?;
        // Re-admit at release: a membership suspended during the detached fetch must still
        // refuse, so a snapshot is never released on a stale Active claim.
        self.admit_membership_subject(
            &plan.workload,
            plan.parts.input.key.source_continuity.as_str(),
        )?;
        Ok(())
    }

    /// The room counterpart: reauthorize and compare the frozen workload.
    pub(crate) fn finalize_room_moderation_authorization(
        &self,
        presented_token: &str,
        plan: &RoomModerationPlan,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.check_frozen_workload(presented_token, &plan.workload, now)
    }

    pub(crate) fn dispute_state_from_row(
        row: Option<ratahq_store::StoredContributionRecord>,
    ) -> Result<DisputeState, ServiceError> {
        let row = row.ok_or_else(|| ServiceError::ConsumerRefused {
            code: "claim-not-found",
            detail: "claim is not admitted for this workload".to_owned(),
        })?;
        let stored = decode_contribution_claim(&row)?;
        Ok(DisputeState {
            claim_id: stored.claim.claim_id,
            participation_epoch: stored.participation_epoch,
            state: stored.state,
            disputed: stored.disputed,
            lifecycle_event_ids: stored.lifecycle_event_ids,
        })
    }
}

fn projection_count(count: u64) -> Result<u32, ServiceError> {
    u32::try_from(count).map_err(|_| ServiceError::ConsumerRefused {
        code: "projection-count-exhausted",
        detail: "a bounded signal-type count cannot be represented".to_owned(),
    })
}

/// Wire bound for the encoded projection cursor. The cursor encodes a complete record
/// key — three segments of at most 128 bytes plus two separators — in unpadded base64,
/// so any longer encoding is malformed by construction.
pub(crate) const MAX_PROJECTION_CURSOR_BYTES: usize = (3 * 128_usize + 2).div_ceil(3) * 4;

/// The cursor's wire form: URL-safe base64 of the complete record key
/// (`{tenant}\u{1f}{application}\u{1f}{claim_id}`) of the last emitted row. Opaque to
/// callers; only this encoding proves which authorized scope produced the boundary row.
fn encode_projection_cursor(record_key: &str) -> String {
    URL_SAFE_NO_PAD.encode(record_key)
}

/// Decode a presented cursor back to a complete record key and prove its tenant and
/// application belong to the frozen authorized scopes. A malformed encoding, a foreign
/// tenant, or an application outside `scope_keys` is refused rather than widened into a
/// row the read was not authorized to reach.
fn decode_projection_cursor(
    cursor: &str,
    tenant_id: &str,
    scope_keys: &[String],
) -> Result<String, ServiceError> {
    let invalid = || ServiceError::ConsumerRefused {
        code: "owner-presentation-refused",
        detail: "the projection cursor is not a row this read is authorized to continue from"
            .to_owned(),
    };
    let decoded = URL_SAFE_NO_PAD.decode(cursor).map_err(|_| invalid())?;
    let record_key = String::from_utf8(decoded).map_err(|_| invalid())?;
    let (cursor_tenant, cursor_application, identifier) =
        parse_contribution_key(&record_key).ok_or_else(invalid)?;
    let _ = identifier;
    // The cursor's scope must be one of the frozen authorized scopes: same tenant and
    // application — the record's identifier segment is unconstrained.
    let scope_authorized = scope_keys.iter().any(|scope| {
        parse_contribution_key(scope).is_some_and(|(scope_tenant, scope_application, _)| {
            scope_tenant == cursor_tenant && scope_application == cursor_application
        })
    });
    if cursor_tenant != tenant_id || !scope_authorized {
        return Err(invalid());
    }
    Ok(record_key)
}

/// A membership admitted to stand in for its person in one workload's effects. The handle is
/// the only application-visible coordinate it carries; `subject` and the two identity epochs
/// stay service-internal.
pub(crate) struct AdmittedMembership {
    /// The application-visible address of the admitted membership.
    pub handle: MembershipHandle,
    /// The canonical person behind it — used for same-person comparisons only, never emitted.
    pub subject: SubjectId,
    /// The membership epoch at admission: the identity fence grants bind and reads freeze.
    pub membership_epoch: u64,
    /// The binding epoch at admission: changes whenever a relation is rebound.
    pub binding_epoch: u64,
    /// When its person linked it to RataHQ, if they did.
    pub linked_at: Option<u64>,
}

/// One explicitly authorized cross-application source scope: the source application and the
/// same person's derived membership handle in it. Frozen at read preparation, re-authorized
/// at release; never part of any emitted result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AuthorizedSourceScope {
    pub application_id: String,
    /// Membership handle text as presented inside `application_id`.
    pub subject: String,
    /// The source membership's epoch frozen at preparation — any transition drifts the read.
    pub membership_epoch: u64,
    /// The source membership's binding epoch frozen at preparation.
    pub binding_epoch: u64,
    /// The source membership's consent revision frozen at preparation: a grant mutation
    /// mid-fetch is a release refusal, never a straddled generation.
    pub consent_revision: u64,
}

/// The caller membership's frozen consent state for one prepared read: its identity epochs,
/// its standalone-grant match, and the consent revision live at preparation. Finalize
/// compares a freshly frozen witness — any drift refuses release.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ConsentWitness {
    pub membership_epoch: u64,
    pub binding_epoch: u64,
    pub consent_revision: u64,
    /// Whether the caller's own standalone grant matched at preparation.
    pub standalone_matched: bool,
}

/// Whether `handle` is the platform handle of the workload's own application.
pub(crate) fn is_workload_platform_handle(workload: &AuthorizedWorkload, handle: &str) -> bool {
    ratahq_contract::is_platform_handle(handle, &workload.tenant_id, &workload.application_id)
}

/// The one refusal identity admission emits: no caller can distinguish a malformed handle,
/// an unknown membership, a foreign tenant, or a person in any non-admitting state.
pub(crate) fn membership_not_admitted() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "membership-not-admitted",
        detail: "the presented membership does not admit this effect".to_owned(),
    }
}

pub(super) fn validate_projection_request(
    request: &OwnerPresentedProjectionRequest,
) -> Result<(), ServiceError> {
    // `subject` is a membership handle: shape, resolution, and every boundary refusal
    // belong to `admit_membership_subject`, not to free-text validation here.
    validate_text(
        "owner_presentation_grant_id",
        &request.owner_presentation_grant_id,
        512,
    )?;
    validate_text("recipient", &request.recipient, 512)?;
    if request.sources.len() > ratahq_store::MAX_PROJECTION_SOURCES {
        return consumer_refusal(
            "owner-presentation-refused",
            "projection source bound exceeded",
        );
    }
    {
        let mut seen = BTreeSet::new();
        for source in &request.sources {
            // Empty or oversized segments (a stray comma in the wire parameter) are refused,
            // never widened or narrowed into another scope.
            if source.is_empty() || source.len() > 128 || source.chars().any(char::is_control) {
                return consumer_refusal(
                    "owner-presentation-refused",
                    "a projection source application id is malformed",
                );
            }
            if !seen.insert(source) {
                return consumer_refusal(
                    "owner-presentation-refused",
                    "projection sources must be distinct",
                );
            }
        }
    }
    if let Some(after_claim_id) = &request.after_claim_id {
        // The opaque cursor encodes a complete record key, not a bare claim id; an oversized
        // or control-bearing cursor is a scope refusal, not a claim-validation defect.
        if after_claim_id.len() > super::MAX_PROJECTION_CURSOR_BYTES
            || after_claim_id.chars().any(char::is_control)
        {
            return consumer_refusal(
                "owner-presentation-refused",
                "the projection cursor is malformed",
            );
        }
    }
    if request.period.starts_at_unix_seconds > request.period.ends_at_unix_seconds {
        return consumer_refusal(
            "owner-presentation-refused",
            "projection period is reversed",
        );
    }
    if request
        .limit
        .is_some_and(|limit| limit == 0 || limit > MAX_PASSPORT_LIMIT)
    {
        return consumer_refusal(
            "owner-presentation-refused",
            "projection limit must be between 1 and 200",
        );
    }
    Ok(())
}
