//! Shared builders for the trust release and opinion tests.
#![allow(clippy::unwrap_used)]

use ed25519_dalek::{Signer, SigningKey};
use ratahq_engine::{
    Rational,
    trust::{
        parameters::{
            BandThresholds, ClassBudgets, ClassTable, ResourceCeilings, TimeDecay,
            TrustParameterSet,
        },
        signal::SeedGroupId,
    },
};
use ratahq_tenancy::domain::{ApplicationId, TenantId};

use crate::{
    context_contracts::ContextId,
    evidence_contracts::MembershipHandle,
    trust_release::{TRUST_RELEASE_SCHEMA, TrustRelease, TrustReleaseAnchor, TrustReleaseContent},
};

/// The worked vector's parameters (`docs/plans/2026-11-10-trust-math-v2.md` §9), no decay.
pub(crate) fn parameter_set() -> TrustParameterSet {
    let one = Rational::one;
    let disabled = || TimeDecay::Disabled;
    TrustParameterSet {
        restart: Rational::new(1, 2),
        decay: one(),
        depth: 2,
        prior_weight: Rational::from_integer(2),
        base_rate: Rational::new(1, 2),
        judge_prior: Rational::new(1, 2),
        judge_prior_weight: Rational::from_integer(2),
        class_weights: ClassTable {
            outcome_verified: one(),
            activity_attested: one(),
            vouch: one(),
            hearsay: one(),
            interaction: one(),
        },
        endorsement_weight: one(),
        time_decay: ClassTable {
            outcome_verified: disabled(),
            activity_attested: disabled(),
            vouch: disabled(),
            hearsay: disabled(),
            interaction: disabled(),
        },
        endorsement_decay: disabled(),
        area_mapping: Vec::new(),
        pair_cap: Rational::from_integer(1_000_000),
        budgets: ClassBudgets {
            independent: one(),
            common_control: one(),
            provisional: one(),
        },
        clip_cap: one(),
        anchor_quorum: 1,
        publication_floor: Rational::zero(),
        bands: BandThresholds {
            weak: Rational::new(1, 2),
            moderate: Rational::from_integer(2),
            strong: Rational::from_integer(8),
        },
        lower_tail: Rational::new(1, 20),
        decimal_places: 4,
        quantile_series_terms: 4_096,
        ceilings: ResourceCeilings {
            members: 1_000,
            atoms: 1_000,
            edges: 1_000,
            seed_groups: 8,
        },
    }
}

pub(crate) fn release_content(
    tenant: &str,
    application: &str,
    context: &str,
    anchors: &[&str],
    parameters: TrustParameterSet,
    window: (u64, u64),
) -> TrustReleaseContent {
    TrustReleaseContent {
        tenant_id: TenantId::new(tenant).unwrap(),
        application_id: ApplicationId::new(application).unwrap(),
        context_id: ContextId::new(context).unwrap(),
        parameters,
        anchors: anchors
            .iter()
            .enumerate()
            .map(|(index, handle)| TrustReleaseAnchor {
                membership_handle: MembershipHandle::new(*handle).unwrap(),
                anchor_group: SeedGroupId::new(format!("anchor-group-{index}")).unwrap(),
                raw_weight: Rational::one(),
            })
            .collect(),
        verifiers: None,
        effective_at_unix_seconds: window.0,
        expires_at_unix_seconds: window.1,
    }
}

/// Signs `content` exactly as `ratahq-api trust-release sign` does.
pub(crate) fn sign_release(content: TrustReleaseContent, governor: &SigningKey) -> TrustRelease {
    let bytes = content.signed_bytes().unwrap();
    let signature = governor.sign(&bytes).to_bytes();
    TrustRelease {
        schema_version: TRUST_RELEASE_SCHEMA.to_owned(),
        content,
        content_digest: ratahq_canonical::sha256_digest(&bytes),
        signature_sha256: ratahq_canonical::sha256_digest(&signature),
        signature_hex: ratahq_canonical::encode_hex(&signature),
    }
}

pub(crate) mod cut {
    //! Hand-built derivation-cut records: the mapping reads only these fields, so wires carry
    //! placeholder digests and no signature.
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeSet;

    use ratahq_tenancy::domain::{ApplicationId, TenantId};

    use crate::{
        context_contracts::{
            ContextId, PortabilityDefault, RegisteredEventType, RegisteredPurposeId, RoomId,
            VisibilityDefault, VocabularyPackId,
        },
        evidence_contracts::*,
        evidence_persistence::{
            CANONICAL_CONTINUITY_ROSTER_SCHEMA, CanonicalContinuityRosterContent,
            CanonicalContinuityRosterWire, ContinuityDisposition, ContinuityEntry, ControlGroupId,
            DerivationLedgerRecord, EvidenceProvenance, ObservationOpportunityId, PersistedRecord,
            ProvenanceChannel, RecordAuthorityDeclaration,
        },
    };

    pub(crate) const APP: &str = "application-trust";
    pub(crate) const OTHER_APP: &str = "application-other";
    pub(crate) const CONTEXT: &str = "context-trust";
    pub(crate) const OTHER_CONTEXT: &str = "context-other";

    pub(crate) fn handle(n: u8) -> MembershipHandle {
        MembershipHandle::new(format!("{n:032x}")).unwrap()
    }

    /// The platform handle of `APP`.
    pub(crate) fn platform() -> MembershipHandle {
        platform_handle_of(
            &TenantId::new("tenant-trust").unwrap(),
            &ApplicationId::new(APP).unwrap(),
        )
    }

    fn digest() -> String {
        format!("sha256:{}", "0".repeat(64))
    }

    pub(crate) fn envelope(
        application: &str,
        context: &str,
        actor: &MembershipHandle,
        occurred_at: u64,
    ) -> EvidenceEnvelope {
        EvidenceEnvelope {
            tenant_id: TenantId::new("tenant-trust").unwrap(),
            application_id: ApplicationId::new(application).unwrap(),
            actor_handle: actor.clone(),
            idempotency_key: IdempotencyKey::new(format!("delivery-{occurred_at}")).unwrap(),
            key_epoch: 1,
            contexts: BTreeSet::from([EvidenceContextRef {
                context_id: ContextId::new(context).unwrap(),
                vocabulary_pack_id: VocabularyPackId::new("vocabulary-trust").unwrap(),
                vocabulary_pack_version: 1,
            }]),
            visibility: VisibilityDefault::PurposeBoundRecipient,
            portability: PortabilityDefault::PortablePassportEvidence,
            occurred_at,
            expires_at: u64::MAX,
        }
    }

    pub(crate) fn record(
        record: PersistedRecord,
        status: LifecycleStatus,
        ingested_at: u64,
    ) -> DerivationLedgerRecord {
        let application = record.envelope().application_id.clone();
        DerivationLedgerRecord {
            ingested_at_unix_seconds: ingested_at,
            provenance: EvidenceProvenance {
                channel: ProvenanceChannel::DirectObservation,
                source_application_id: application,
                observation_opportunity_id: ObservationOpportunityId::new("opportunity-1").unwrap(),
            },
            authority: RecordAuthorityDeclaration {
                purposes: BTreeSet::from([RegisteredPurposeId::new("moderation").unwrap()]),
                conflicts: BTreeSet::new(),
                independence_dependencies: BTreeSet::new(),
            },
            protected_references: Vec::new(),
            record,
            status,
        }
    }

    pub(crate) struct Assessed<'a> {
        pub id: &'a str,
        pub actor: MembershipHandle,
        pub subject: MembershipHandle,
        pub meaning: AssessmentMeaning,
        pub direction: AssessmentDirection,
        pub fact: &'a str,
        pub occurred_at: u64,
    }

    pub(crate) fn assessment_in(
        application: &str,
        context: &str,
        a: Assessed<'_>,
    ) -> PersistedRecord {
        PersistedRecord::Assessment {
            wire: AssessmentWire {
                schema_version: ASSESSMENT_SCHEMA.to_owned(),
                content: AssessmentContent {
                    assessment_id: AssessmentId::new(format!("{application}:{}", a.id)).unwrap(),
                    envelope: envelope(application, context, &a.actor, a.occurred_at),
                    subject_handle: a.subject,
                    meaning: a.meaning,
                    direction: a.direction,
                    upstream_fact: UpstreamFactId::new(format!("{application}:{}", a.fact))
                        .unwrap(),
                },
                signature_sha256: digest(),
                content_digest: digest(),
            },
        }
    }

    pub(crate) fn observation(
        id: &str,
        actor: u8,
        subject: u8,
        direction: AssessmentDirection,
        occurred_at: u64,
    ) -> PersistedRecord {
        assessment_in(
            APP,
            CONTEXT,
            Assessed {
                id,
                actor: handle(actor),
                subject: handle(subject),
                meaning: AssessmentMeaning::Observation,
                direction,
                fact: &format!("fact-{id}"),
                occurred_at,
            },
        )
    }

    pub(crate) fn outcome(
        id: &str,
        actor: u8,
        subject: u8,
        assessed: Option<&str>,
        occurred_at: u64,
    ) -> PersistedRecord {
        outcome_in(APP, CONTEXT, id, (actor, subject), assessed, occurred_at)
    }

    /// An outcome whose envelope names `application` and `context`; its ids keep the `APP`
    /// namespace, so a resolution of `APP` can name it.
    pub(crate) fn outcome_in(
        application: &str,
        context: &str,
        id: &str,
        (actor, subject): (u8, u8),
        assessed: Option<&str>,
        occurred_at: u64,
    ) -> PersistedRecord {
        PersistedRecord::Outcome {
            wire: OutcomeWire {
                schema_version: OUTCOME_SCHEMA.to_owned(),
                content: OutcomeContent {
                    outcome_id: OutcomeId::new(format!("{APP}:{id}")).unwrap(),
                    envelope: envelope(application, context, &handle(actor), occurred_at),
                    subject_handle: handle(subject),
                    outcome_type: OutcomeTypeId::new("delivered").unwrap(),
                    upstream_fact: UpstreamFactId::new(format!("{APP}:fact-{id}")).unwrap(),
                    assessed_record: assessed
                        .map(|assessed| AssessmentId::new(format!("{APP}:{assessed}")).unwrap()),
                },
                signature_sha256: digest(),
                content_digest: digest(),
            },
        }
    }

    pub(crate) fn resolution(
        id: &str,
        actor: u8,
        assessment: &str,
        outcome: &str,
        bearing: ResolutionBearing,
        occurred_at: u64,
    ) -> PersistedRecord {
        PersistedRecord::Resolution {
            wire: ResolutionWire {
                schema_version: RESOLUTION_SCHEMA.to_owned(),
                content: ResolutionContent {
                    resolution_id: ResolutionId::new(format!("{APP}:{id}")).unwrap(),
                    envelope: envelope(APP, CONTEXT, &handle(actor), occurred_at),
                    assessment_id: AssessmentId::new(format!("{APP}:{assessment}")).unwrap(),
                    outcome_id: OutcomeId::new(format!("{APP}:{outcome}")).unwrap(),
                    bearing,
                    finding_justification: "independent finding".to_owned(),
                },
                signature_sha256: digest(),
                content_digest: digest(),
            },
        }
    }

    pub(crate) fn portable_claim(
        id: &str,
        actor: u8,
        subject: u8,
        occurred_at: u64,
    ) -> PersistedRecord {
        PersistedRecord::PortableClaim {
            wire: PortableClaimWire {
                schema_version: PORTABLE_CLAIM_SCHEMA.to_owned(),
                content: PortableClaimContent {
                    portable_claim_id: PortableClaimId::new(format!("{APP}:{id}")).unwrap(),
                    envelope: envelope(APP, CONTEXT, &handle(actor), occurred_at),
                    subject_handle: handle(subject),
                    purpose: RegisteredPurposeId::new("moderation").unwrap(),
                    meaning: VouchMeaning::DirectObservation,
                    registered_meaning_id: None,
                },
                signature_sha256: digest(),
                content_digest: digest(),
            },
        }
    }

    pub(crate) fn event(id: &str, actor: u8, subject: u8, occurred_at: u64) -> PersistedRecord {
        PersistedRecord::Event {
            wire: TypedInteractionEventWire {
                schema_version: TYPED_INTERACTION_EVENT_SCHEMA.to_owned(),
                content: TypedInteractionEventContent {
                    event_id: EventId::new(format!("{APP}:{id}")).unwrap(),
                    envelope: envelope(APP, CONTEXT, &handle(actor), occurred_at),
                    subject_handle: handle(subject),
                    room_id: RoomId::new("room-trust").unwrap(),
                    event_type: RegisteredEventType::new("typed-vote").unwrap(),
                    upstream_fact: UpstreamFactId::new(format!("{APP}:fact-{id}")).unwrap(),
                },
                signature_sha256: digest(),
                content_digest: digest(),
            },
        }
    }

    pub(crate) fn safety_report(
        id: &str,
        actor: u8,
        subject: u8,
        occurred_at: u64,
    ) -> PersistedRecord {
        let mut envelope = envelope(APP, CONTEXT, &handle(actor), occurred_at);
        envelope.visibility = VisibilityDefault::RestrictedSafety;
        envelope.portability = PortabilityDefault::RestrictedSafety;
        PersistedRecord::SafetyReport {
            wire: SafetyReportWire {
                schema_version: SAFETY_REPORT_SCHEMA.to_owned(),
                content: SafetyReportContent {
                    safety_report_id: SafetyReportId::new(format!("{APP}:{id}")).unwrap(),
                    envelope,
                    subject_handle: handle(subject),
                    justification: "report".to_owned(),
                    corroborations: Vec::new(),
                },
                signature_sha256: digest(),
                content_digest: digest(),
            },
        }
    }

    pub(crate) fn boundary_action(
        id: &str,
        actor: u8,
        target: u8,
        occurred_at: u64,
    ) -> PersistedRecord {
        let mut envelope = envelope(APP, CONTEXT, &handle(actor), occurred_at);
        envelope.visibility = VisibilityDefault::Personal;
        envelope.portability = PortabilityDefault::Personal;
        PersistedRecord::BoundaryAction {
            wire: BoundaryActionWire {
                schema_version: BOUNDARY_ACTION_SCHEMA.to_owned(),
                content: BoundaryActionContent {
                    boundary_action_id: BoundaryActionId::new(format!("{APP}:{id}")).unwrap(),
                    envelope,
                    target_handle: handle(target),
                    action: BoundaryActionKind::Block,
                },
                signature_sha256: digest(),
                content_digest: digest(),
            },
        }
    }

    /// A roster whose entries are `(handle, control group, disposition)`.
    pub(crate) fn roster(
        entries: &[(MembershipHandle, &str, ContinuityDisposition)],
    ) -> CanonicalContinuityRosterWire {
        CanonicalContinuityRosterWire {
            schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.to_owned(),
            content: CanonicalContinuityRosterContent {
                tenant_id: TenantId::new("tenant-trust").unwrap(),
                roster_version: 1,
                entries: entries
                    .iter()
                    .map(|(handle, group, disposition)| ContinuityEntry {
                        membership_handle: handle.clone(),
                        control_group_id: ControlGroupId::new(*group).unwrap(),
                        disposition: *disposition,
                    })
                    .collect(),
            },
            signature_sha256: digest(),
            content_digest: digest(),
        }
    }

    pub(crate) fn established(handles: &[u8]) -> CanonicalContinuityRosterWire {
        let entries: Vec<_> = handles
            .iter()
            .map(|n| (handle(*n), "", ContinuityDisposition::Established))
            .collect();
        let groups: Vec<String> = handles.iter().map(|n| format!("control-{n}")).collect();
        roster(
            &entries
                .into_iter()
                .zip(&groups)
                .map(|((handle, _, disposition), group)| (handle, group.as_str(), disposition))
                .collect::<Vec<_>>(),
        )
    }
}
