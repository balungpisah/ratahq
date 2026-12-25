//! End-to-end scenarios through the persisted service over the in-memory store: evidence enters
//! through the workload evidence path of two platforms of one tenant, and every answer is
//! compared with `ratahq_engine::trust` run on an engine input written out by hand from the
//! scenario — the mapping module is not used to build the expected side.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use ratahq_engine::trust::{
    number::Interval64,
    parameters::TrustParameterSet,
    request::{AreaRequest, Arithmetic, assess},
};
use serde_json::{Value, json};

use super::*;

const SECOND_APPLICATION: &str = "application-second-trust";
const SECOND_CLIENT: &str = "client-second-trust";
const SECOND_KEY: &str = "second-trust-key";
const SECOND_SEED: u8 = 24;

/// Another application of the same tenant with its own workload client.
fn authority_with_second_platform() -> crate::consumer::InitialManagementAuthority {
    let mut authority = initial_management_authority();
    let mut second = authority.approved_packages[0].clone();
    second.application_template.application = ApplicationId::new(SECOND_APPLICATION).unwrap();
    second.application_template.credential_references =
        BTreeSet::from([ratahq_tenancy::domain::CredentialReference::new(
            "credential-second-trust",
        )
        .unwrap()]);
    second.registration.client_id = SECOND_CLIENT.to_owned();
    second.registration.key_id = SECOND_KEY.to_owned();
    second.registration.verifying_key = signing_key(SECOND_SEED).verifying_key().to_bytes();
    second.registration.workload_id = "workload-second-trust".to_owned();
    second.registration.application_id = SECOND_APPLICATION.to_owned();
    second.registration.credential_reference = "credential-second-trust".to_owned();
    second.grant.client_id = SECOND_CLIENT.to_owned();
    second.grant.workload_id = "workload-second-trust".to_owned();
    second.grant.application_id = SECOND_APPLICATION.to_owned();
    authority.approved_packages.push(second);
    authority
}

#[derive(Clone, Copy)]
struct Platform {
    application: &'static str,
    seed: u8,
}

const FIRST: Platform = Platform {
    application: CONSUMER_APPLICATION,
    seed: CONSUMER_SEED,
};
const SECOND: Platform = Platform {
    application: SECOND_APPLICATION,
    seed: SECOND_SEED,
};

struct World {
    service: PersistedService<InMemoryStore>,
    store: InMemoryStore,
    consumer: String,
    second: String,
    /// Handle by role; a role belongs to one platform.
    handles: BTreeMap<&'static str, String>,
    platforms: BTreeMap<&'static str, Platform>,
    deliveries: u64,
}

impl World {
    fn h(&self, role: &str) -> &str {
        self.handles[role].as_str()
    }
}

async fn world(first: &[&'static str], second: &[&'static str]) -> World {
    world_under(explicit_custody(), first, second).await
}

async fn world_under(
    evidence: EvidenceCustodyMaterial,
    first: &[&'static str],
    second: &[&'static str],
) -> World {
    let store = InMemoryStore::new();
    let mut service = PersistedService::start(config_with(evidence, Vec::new()), store.clone())
        .await
        .unwrap();
    service
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            ratahq_tenancy::domain::UnixSeconds(NOW),
        )
        .await
        .unwrap();
    service
        .commit(|owner| {
            owner.install_initial_management_authority(authority_with_second_platform())
        })
        .await
        .unwrap();
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
    )
    .await;
    for application in [CONSUMER_APPLICATION, SECOND_APPLICATION] {
        service
            .onboard_workload(
                &manager,
                ManagementOnboardingCommand {
                    idempotency_key: key(&format!("onboard-{application}")),
                    created_at_unix_seconds: NOW,
                    application_id: application.to_owned(),
                },
                NOW,
            )
            .await
            .unwrap();
    }
    let consumer = token(&mut service, CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED).await;
    let second_token = token(&mut service, SECOND_CLIENT, SECOND_KEY, SECOND_SEED).await;
    let mut handles = BTreeMap::new();
    let mut platforms = BTreeMap::new();
    let roles = first
        .iter()
        .map(|role| (*role, FIRST))
        .chain(second.iter().map(|role| (*role, SECOND)));
    for (role, platform) in roles {
        let provisioned = service
            .commit(|owner| {
                owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                    application: platform.application.to_owned(),
                    tenant: TENANT.to_owned(),
                    subject: format!("scenario-{role}"),
                    participation_epoch: format!("epoch-{role}"),
                    account_user: format!("user-{role}"),
                })
            })
            .await
            .unwrap();
        handles.insert(role, provisioned.handle);
        platforms.insert(role, platform);
    }
    set_clock(&mut service);
    World {
        service,
        store,
        consumer,
        second: second_token,
        handles,
        platforms,
        deliveries: 0,
    }
}

/// Publishes the tenant's continuity roster: `(role, control group)` entries, all established.
async fn roster(world: &World, version: u64, entries: &[(&str, &str)]) {
    let entries: Vec<(&str, &str, ContinuityDisposition)> = entries
        .iter()
        .map(|(role, group)| (*role, *group, ContinuityDisposition::Established))
        .collect();
    roster_declaring(world, version, &entries).await;
}

/// Publishes the tenant's continuity roster: `(role, control group, disposition)` entries.
async fn roster_declaring(
    world: &World,
    version: u64,
    entries: &[(&str, &str, ContinuityDisposition)],
) {
    let content = CanonicalContinuityRosterContent {
        tenant_id: tenant(),
        roster_version: version,
        entries: entries
            .iter()
            .map(|(role, group, disposition)| ContinuityEntry {
                membership_handle: MembershipHandle::new(world.h(role)).unwrap(),
                control_group_id: ControlGroupId::new(*group).unwrap(),
                disposition: *disposition,
            })
            .collect(),
    };
    let bytes = serde_json::to_vec(&content).unwrap();
    let signature = governor().sign(&bytes).to_bytes();
    let wire = CanonicalContinuityRosterWire {
        schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.to_owned(),
        content_digest: digest(&bytes),
        content,
        signature_sha256: digest(&signature),
    };
    publish_continuity_roster(&world.store, &governor_keys(), wire, &hex(&signature))
        .await
        .unwrap();
}

fn platform_id(platform: Platform, id: &str) -> String {
    format!("{}:{id}", platform.application)
}

/// One evidence record of the scenario, signed by its platform.
enum Fact<'a> {
    Assess {
        id: &'a str,
        by: &'a str,
        about: &'a str,
        meaning: AssessmentMeaning,
        direction: AssessmentDirection,
        at: u64,
    },
    Outcome {
        id: &'a str,
        by: &'a str,
        about: &'a str,
        assessed: &'a str,
        at: u64,
    },
    Resolve {
        id: &'a str,
        by: &'a str,
        assessment: &'a str,
        outcome: &'a str,
        bearing: ResolutionBearing,
        at: u64,
    },
}

fn vouch<'a>(id: &'a str, by: &'a str, about: &'a str, at: u64) -> Fact<'a> {
    Fact::Assess {
        id,
        by,
        about,
        meaning: AssessmentMeaning::InferredCapability,
        direction: AssessmentDirection::Favorable,
        at,
    }
}

fn observe<'a>(id: &'a str, by: &'a str, about: &'a str, at: u64) -> Fact<'a> {
    Fact::Assess {
        id,
        by,
        about,
        meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        at,
    }
}

fn platform_envelope(
    platform: Platform,
    actor: &str,
    delivery: &str,
    occurred_at: u64,
) -> EvidenceEnvelope {
    let mut envelope = envelope(actor, delivery, occurred_at);
    envelope.application_id = ApplicationId::new(platform.application).unwrap();
    envelope
}

fn signed_by<C: Serialize>(platform: Platform, content: &C) -> (String, String, String) {
    let bytes = serde_json::to_vec(content).unwrap();
    let signature = signing_key(platform.seed).sign(&bytes).to_bytes();
    (digest(&signature), digest(&bytes), hex(&signature))
}

fn fact_request(world: &World, fact: &Fact<'_>, delivery: &str) -> EvidenceRecordRequest {
    let by = match fact {
        Fact::Assess { by, .. } | Fact::Outcome { by, .. } | Fact::Resolve { by, .. } => *by,
    };
    let platform = world.platforms[by];
    let local = |id: &str| platform_id(platform, id);
    let record = match fact {
        Fact::Assess {
            id,
            by,
            about,
            meaning,
            direction,
            at,
        } => {
            let content = AssessmentContent {
                assessment_id: AssessmentId::new(local(id)).unwrap(),
                envelope: platform_envelope(platform, world.h(by), delivery, *at),
                subject_handle: MembershipHandle::new(world.h(about)).unwrap(),
                meaning: *meaning,
                direction: *direction,
                upstream_fact: UpstreamFactId::new(local(&format!("fact-{id}"))).unwrap(),
            };
            let (signature_sha256, content_digest, signature_hex) = signed_by(platform, &content);
            (
                SubmittedEvidenceRecord::Assessment {
                    wire: AssessmentWire {
                        schema_version: ASSESSMENT_SCHEMA.to_owned(),
                        content,
                        signature_sha256,
                        content_digest,
                    },
                },
                signature_hex,
            )
        }
        Fact::Outcome {
            id,
            by,
            about,
            assessed,
            at,
        } => {
            let content = OutcomeContent {
                outcome_id: OutcomeId::new(local(id)).unwrap(),
                envelope: platform_envelope(platform, world.h(by), delivery, *at),
                subject_handle: MembershipHandle::new(world.h(about)).unwrap(),
                outcome_type: OutcomeTypeId::new("delivered").unwrap(),
                upstream_fact: UpstreamFactId::new(local(&format!("fact-{id}"))).unwrap(),
                assessed_record: Some(AssessmentId::new(local(assessed)).unwrap()),
            };
            let (signature_sha256, content_digest, signature_hex) = signed_by(platform, &content);
            (
                SubmittedEvidenceRecord::Outcome {
                    wire: OutcomeWire {
                        schema_version: OUTCOME_SCHEMA.to_owned(),
                        content,
                        signature_sha256,
                        content_digest,
                    },
                },
                signature_hex,
            )
        }
        Fact::Resolve {
            id,
            by,
            assessment,
            outcome,
            bearing,
            at,
        } => {
            let content = ResolutionContent {
                resolution_id: ResolutionId::new(local(id)).unwrap(),
                envelope: platform_envelope(platform, world.h(by), delivery, *at),
                assessment_id: AssessmentId::new(local(assessment)).unwrap(),
                outcome_id: OutcomeId::new(local(outcome)).unwrap(),
                bearing: *bearing,
                finding_justification: "independent finding".to_owned(),
            };
            let (signature_sha256, content_digest, signature_hex) = signed_by(platform, &content);
            (
                SubmittedEvidenceRecord::Resolution {
                    wire: ResolutionWire {
                        schema_version: RESOLUTION_SCHEMA.to_owned(),
                        content,
                        signature_sha256,
                        content_digest,
                    },
                },
                signature_hex,
            )
        }
    };
    submission(record.0, record.1)
}

/// Submits `facts` through each fact's platform; returns the requests by id for disputes.
async fn feed(world: &mut World, facts: &[Fact<'_>]) -> BTreeMap<String, EvidenceRecordRequest> {
    let mut submitted = BTreeMap::new();
    for fact in facts {
        world.deliveries += 1;
        let delivery = key(&format!("scenario-{}", world.deliveries));
        let request = fact_request(world, fact, &delivery);
        let (by, id) = match fact {
            Fact::Assess { by, id, .. }
            | Fact::Outcome { by, id, .. }
            | Fact::Resolve { by, id, .. } => (*by, *id),
        };
        let token = if world.platforms[by].application == SECOND_APPLICATION {
            &world.second
        } else {
            &world.consumer
        };
        world
            .service
            .read_authority()
            .prepare_evidence_record(token, &delivery, request.clone(), NOW)
            .unwrap()
            .submit(world.service.read_authority_handle())
            .await
            .unwrap();
        submitted.insert(id.to_owned(), request);
    }
    submitted
}

/// Disputes the first-platform assessment `id`, as its subject `by`.
async fn dispute_assessment(
    world: &mut World,
    id: &str,
    by: &str,
    disputed: &EvidenceRecordRequest,
) {
    world.deliveries += 1;
    let delivery = key(&format!("scenario-{}", world.deliveries));
    let content = EvidenceLifecycleTransitionContent {
        transition_id: TransitionId::new(local(&format!("dispute-{id}"))).unwrap(),
        actor_handle: MembershipHandle::new(world.h(by)).unwrap(),
        idempotency_key: IdempotencyKey::new(delivery.clone()).unwrap(),
        key_epoch: 1,
        target: EvidenceRecordRef::Assessment(AssessmentId::new(local(id)).unwrap()),
        kind: TransitionKind::Dispute,
        predecessor_digest: record_digest(disputed),
        justification: Some("the subject contests this record".to_owned()),
        successor: None,
        occurred_at: NOW - 10,
        expires_at: NOW + 1_000,
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
    let transition = EvidenceTransitionRequest {
        transition: EvidenceLifecycleTransitionWire {
            schema_version: EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA.to_owned(),
            content,
            signature_sha256,
            content_digest,
        },
        signature_hex,
        provenance: SubmittedProvenance {
            channel: ProvenanceChannel::ConsumerDeclaration,
            observation_opportunity_id: ObservationOpportunityId::new("opportunity-2").unwrap(),
        },
    };
    world
        .service
        .read_authority()
        .prepare_evidence_transition(&world.consumer, &delivery, transition, NOW)
        .unwrap()
        .submit(world.service.read_authority_handle())
        .await
        .unwrap();
}

/// Registers the grant `grant-scenario-<role>` of each target.
async fn grants(world: &mut World, targets: &[&str]) {
    let consumer = world.consumer.clone();
    for target in targets {
        world
            .service
            .register_owner_presentation_grant(
                &consumer,
                RegisterOwnerPresentationGrantCommand {
                    idempotency_key: key(&format!("grant-{target}")),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: format!("grant-scenario-subject-{target}"),
                    subject: world.h(target).to_owned(),
                    purpose: ContributionPurpose::StandingEvidence,
                    recipient: RECIPIENT.to_owned(),
                    period: ContributionPeriod {
                        starts_at_unix_seconds: GRANT_PERIOD.0,
                        ends_at_unix_seconds: GRANT_PERIOD.1,
                    },
                    expected_consent_revision: 0,
                },
                NOW,
            )
            .await
            .unwrap();
    }
}

struct Governance<'a> {
    anchors: &'a [(&'a str, &'a str)],
    verifiers: Option<&'a [&'a str]>,
    parameters: TrustParameterSet,
}

fn governance<'a>(anchors: &'a [(&'a str, &'a str)]) -> Governance<'a> {
    Governance {
        anchors,
        verifiers: None,
        parameters: parameter_set(),
    }
}

/// Signs the release of `governance` and restarts the service with it.
async fn release_and_restart(world: World, governance: &Governance<'_>) -> World {
    let anchors: Vec<&str> = governance
        .anchors
        .iter()
        .map(|(role, _)| world.h(role))
        .collect();
    let mut content = release_content(
        TENANT,
        CONSUMER_APPLICATION,
        CONTEXT,
        &anchors,
        governance.parameters.clone(),
        WINDOW,
    );
    for (anchor, (_, group)) in content.anchors.iter_mut().zip(governance.anchors) {
        anchor.anchor_group = ratahq_engine::trust::signal::SeedGroupId::new(*group).unwrap();
    }
    content.verifiers = governance.verifiers.map(|verifiers| {
        verifiers
            .iter()
            .map(|role| MembershipHandle::new(world.h(role)).unwrap())
            .collect()
    });
    let release = sign_release(content, &governor());
    let World {
        service,
        store,
        consumer,
        second,
        handles,
        platforms,
        deliveries,
    } = world;
    drop(service);
    let mut service = PersistedService::start(config(vec![release]), store.clone())
        .await
        .unwrap();
    set_clock(&mut service);
    World {
        service,
        store,
        consumer,
        second,
        handles,
        platforms,
        deliveries,
    }
}

async fn ask(world: &World, target: &str, viewer: Option<&str>, now: u64) -> TrustOpinionAnswer {
    ask_result(world, target, viewer, now).await.unwrap()
}

async fn ask_result(
    world: &World,
    target: &str,
    viewer: Option<&str>,
    now: u64,
) -> Result<TrustOpinionAnswer, ServiceError> {
    let request = TrustOpinionRequest {
        subject: world.h(target).to_owned(),
        context_id: ContextId::new(CONTEXT).unwrap(),
        view: if viewer.is_some() {
            TrustOpinionView::Personal
        } else {
            TrustOpinionView::Community
        },
        viewer: viewer.map(|viewer| world.h(viewer).to_owned()),
        sources: Vec::new(),
        owner_presentation_grant_id: format!("grant-scenario-subject-{target}"),
        purpose: ContributionPurpose::StandingEvidence,
        recipient: RECIPIENT.to_owned(),
        period: ContributionPeriod {
            starts_at_unix_seconds: GRANT_PERIOD.0,
            ends_at_unix_seconds: GRANT_PERIOD.1,
        },
        explain: true,
    };
    let authority = world.service.read_authority();
    let fetched = authority
        .prepare_trust_opinion(&world.consumer, request, now)?
        .fetch()
        .await;
    world
        .service
        .read_authority()
        .finalize_trust_opinion(fetched, now)
}

// The expected side, written out by hand in the engine's terms.

fn mapped(prefix: &str, domain: &str, fields: &[&str]) -> String {
    format!(
        "{prefix}-{}",
        ratahq_canonical::sha256_hex(&ratahq_canonical::signing_message(domain, fields))
    )
}

fn area() -> String {
    mapped("a", "ratahq-trust-area/1", &[CONTEXT])
}

fn dependency(id: &str) -> String {
    mapped(
        "d",
        "ratahq-trust-dependency/1",
        &[
            "upstream-fact",
            &format!("{CONSUMER_APPLICATION}:fact-{id}"),
        ],
    )
}

enum Control<'a> {
    Independent(&'a str),
    Common(&'a str),
    Unknown,
    /// No roster entry: its own budget key, the provisional class.
    Provisional,
    /// The application's platform handle: its own budget key, independent by rule.
    Platform,
}

#[derive(Default)]
struct Input {
    members: Vec<Value>,
    atoms: Vec<Value>,
    judgements: Vec<Value>,
}

impl Input {
    fn member(mut self, world: &World, role: &str, control: Control<'_>) -> Self {
        let handle = world.h(role);
        let (budget_key, class) = match control {
            Control::Independent(group) => (
                mapped("b", "ratahq-trust-budget/1", &[group]),
                "independent",
            ),
            Control::Common(group) => (
                mapped("b", "ratahq-trust-budget/1", &[group]),
                "common-control",
            ),
            Control::Unknown => (
                mapped("u", "ratahq-trust-unknown-control/1", &[handle]),
                "unknown",
            ),
            Control::Provisional => (
                mapped("n", "ratahq-trust-provisional/1", &[handle]),
                "provisional",
            ),
            Control::Platform => (
                mapped(
                    "p",
                    "ratahq-trust-platform-budget/1",
                    &[CONSUMER_APPLICATION],
                ),
                "independent",
            ),
        };
        self.members
            .push(json!({"id": handle, "budget_key": budget_key, "budget_class": class}));
        self
    }

    fn atom(self, world: &World, pair: (&str, &str), class: &str, id: &str, at: u64) -> Self {
        self.polar_atom(world, pair, ("favourable", class), id, at)
    }

    fn polar_atom(
        mut self,
        world: &World,
        (source, target): (&str, &str),
        (polarity, class): (&str, &str),
        id: &str,
        at: u64,
    ) -> Self {
        self.atoms.push(json!({
            "source": world.h(source), "target": world.h(target), "area": area(),
            "polarity": polarity, "class": class, "dependency": dependency(id),
            "observed_at": at,
        }));
        self
    }

    fn judgement(mut self, world: &World, assessor: &str, outcome: &str, id: &str) -> Self {
        self.judgements.push(json!({
            "assessor": world.h(assessor), "area": area(), "outcome": outcome,
            "dependency": dependency(id),
        }));
        self
    }

    /// Runs the engine for `target` from `view` at `now`; returns its opinion and explanation.
    fn run(
        &self,
        world: &World,
        parameters: &TrustParameterSet,
        view: Value,
        target: &str,
        now: u64,
    ) -> Value {
        let mut members = self.members.clone();
        members.sort_by(|left, right| left["id"].as_str().cmp(&right["id"].as_str()));
        let request: AreaRequest = serde_json::from_value(json!({
            "area": area(),
            "now": now,
            "parameters": serde_json::to_value(parameters).unwrap(),
            "evidence": {
                "members": members,
                "atoms": self.atoms,
                "judgements": self.judgements,
            },
            "view": view,
            "targets": [world.h(target)],
        }))
        .unwrap();
        let assessment = assess::<Interval64>(
            &request,
            Arithmetic::Interval64,
            Some(MAX_EXPLAINED_REFEREES),
        )
        .unwrap();
        let mut explanation = assessment
            .explanations
            .and_then(|mut explanations| explanations.remove(0))
            .map(|explanation| serde_json::to_value(explanation).unwrap())
            .unwrap_or(Value::Null);
        if let Some(object) = explanation.as_object_mut() {
            object.remove("target");
        }
        json!({
            "opinion": serde_json::to_value(&assessment.opinions[0]).unwrap(),
            "explanation": explanation,
        })
    }
}

fn community_seeds(world: &World, anchors: &[(&str, &str)]) -> Value {
    json!({"kind": "community", "anchors": anchors.iter().map(|(role, group)| json!({
        "member": world.h(role), "group": group, "raw_weight": "1",
    })).collect::<Vec<_>>()})
}

fn personal_seed(world: &World, viewer: &str) -> Value {
    json!({"kind": "personal", "viewer": world.h(viewer)})
}

/// Every published number, abstention, count and explanation entry equals the engine's.
fn assert_matches(served: &TrustOpinionAnswer, engine: &Value, label: &str) {
    let served = serde_json::to_value(served).unwrap();
    // Before anything is set aside for the comparison: the answer is what the contract publishes.
    assert_eq!(
        ratahq_contract_conformance::Contract::published().validate(
            "trust-opinion-response.schema.json",
            &json!({"result": &served}),
        ),
        Ok(()),
        "{label}: published schema"
    );
    let opinion = &engine["opinion"];
    assert_eq!(
        served["abstentions"], opinion["abstentions"],
        "{label}: abstentions"
    );
    for count in ["contributing_referees", "distinct_dependencies"] {
        assert_eq!(served[count], opinion[count], "{label}: {count}");
    }
    let values = &opinion["values"];
    for field in [
        "favourable",
        "unfavourable",
        "evidence",
        "expected",
        "lower_bound",
        "uncertainty",
        "band",
    ] {
        let expected = values.get(field).cloned().unwrap_or(Value::Null);
        assert_eq!(served[field], expected, "{label}: {field}");
    }
    // The engine knows no platform handle; `is_platform` is the service's own annotation.
    let mut served_explanation = served["explanation"].clone();
    if let Some(referees) = served_explanation
        .get_mut("referees")
        .and_then(Value::as_array_mut)
    {
        for referee in referees {
            if let Some(obj) = referee.as_object_mut() {
                obj.remove("is_platform");
                if let Some(path) = obj.get_mut("path").and_then(Value::as_object_mut) {
                    path.remove("is_platform");
                }
            }
        }
    }
    assert_eq!(
        served_explanation, engine["explanation"],
        "{label}: explanation"
    );
}

const AT: u64 = NOW - 500;

fn independent<'a>(roles: &[&'a str]) -> Vec<(&'a str, String)> {
    roles
        .iter()
        .map(|role| (*role, format!("control-{role}")))
        .collect()
}

async fn roster_of(world: &World, version: u64, entries: &[(&str, String)]) {
    let entries: Vec<(&str, &str)> = entries
        .iter()
        .map(|(role, group)| (*role, group.as_str()))
        .collect();
    roster(world, version, &entries).await;
}

#[tokio::test]
async fn scenario_a_disputed_record_is_left_out_and_counted_for_its_subject() {
    let mut world = world(&["anchor", "referee", "target"], &[]).await;
    roster_of(&world, 1, &independent(&["anchor", "referee", "target"])).await;
    let submitted = feed(
        &mut world,
        &[
            vouch("a-r", "anchor", "referee", AT),
            vouch("r-t-1", "referee", "target", AT + 1),
            vouch("r-t-2", "referee", "target", AT + 2),
        ],
    )
    .await;
    dispute_assessment(&mut world, "r-t-2", "target", &submitted["r-t-2"]).await;
    grants(&mut world, &["target"]).await;
    let anchors = [("anchor", "group-a")];
    let governance = governance(&anchors);
    let world = release_and_restart(world, &governance).await;
    let served = ask(&world, "target", None, NOW).await;
    let expected = Input::default()
        .member(&world, "anchor", Control::Independent("control-anchor"))
        .member(&world, "referee", Control::Independent("control-referee"))
        .member(&world, "target", Control::Independent("control-target"))
        .atom(&world, ("anchor", "referee"), "vouch", "a-r", AT)
        .atom(&world, ("referee", "target"), "vouch", "r-t-1", AT + 1)
        .run(
            &world,
            &governance.parameters,
            community_seeds(&world, &anchors),
            "target",
            u64::MAX,
        );
    assert_matches(&served, &expected, "disputed");
    assert_eq!(served.disputed_excluded, Some(1));
}

/// The witness records the outcome; the verifier refutes the referee's observation.
#[tokio::test]
async fn scenario_a_verifier_contradiction_drops_the_report_and_debits_its_author() {
    let mut world = world(&["anchor", "referee", "target", "witness", "verifier"], &[]).await;
    roster_of(
        &world,
        1,
        &independent(&["anchor", "referee", "target", "witness", "verifier"]),
    )
    .await;
    feed(
        &mut world,
        &[
            vouch("a-r", "anchor", "referee", AT),
            vouch("r-t", "referee", "target", AT + 1),
            observe("obs", "referee", "target", AT + 2),
            Fact::Outcome {
                id: "o-obs",
                by: "witness",
                about: "target",
                assessed: "obs",
                at: AT + 3,
            },
            Fact::Resolve {
                id: "res-obs",
                by: "verifier",
                assessment: "obs",
                outcome: "o-obs",
                bearing: ResolutionBearing::Contradicts,
                at: AT + 4,
            },
        ],
    )
    .await;
    grants(&mut world, &["target"]).await;
    let anchors = [("anchor", "group-a")];
    let mut governance = governance(&anchors);
    governance.verifiers = Some(&["verifier"]);
    let world = release_and_restart(world, &governance).await;
    let served = ask(&world, "target", None, NOW).await;
    let expected = Input::default()
        .member(&world, "anchor", Control::Independent("control-anchor"))
        .member(&world, "referee", Control::Independent("control-referee"))
        .member(&world, "target", Control::Independent("control-target"))
        .atom(&world, ("anchor", "referee"), "vouch", "a-r", AT)
        .atom(&world, ("referee", "target"), "vouch", "r-t", AT + 1)
        .judgement(&world, "referee", "contradicted", "obs")
        .run(
            &world,
            &governance.parameters,
            community_seeds(&world, &anchors),
            "target",
            u64::MAX,
        );
    assert_matches(&served, &expected, "verifier contradiction");
}

/// The target is named a verifier and still cannot refute a report about itself.
#[tokio::test]
async fn scenario_the_target_contradicting_a_report_about_itself_has_no_effect() {
    let mut world = world(&["anchor", "referee", "target", "witness"], &[]).await;
    roster_of(
        &world,
        1,
        &independent(&["anchor", "referee", "target", "witness"]),
    )
    .await;
    feed(
        &mut world,
        &[
            vouch("a-r", "anchor", "referee", AT),
            vouch("r-t", "referee", "target", AT + 1),
            observe("obs", "referee", "target", AT + 2),
            Fact::Outcome {
                id: "o-obs",
                by: "witness",
                about: "target",
                assessed: "obs",
                at: AT + 3,
            },
            Fact::Resolve {
                id: "res-obs",
                by: "target",
                assessment: "obs",
                outcome: "o-obs",
                bearing: ResolutionBearing::Contradicts,
                at: AT + 4,
            },
        ],
    )
    .await;
    grants(&mut world, &["target"]).await;
    let anchors = [("anchor", "group-a")];
    let mut governance = governance(&anchors);
    governance.verifiers = Some(&["anchor", "target"]);
    let world = release_and_restart(world, &governance).await;
    let served = ask(&world, "target", None, NOW).await;
    let expected = Input::default()
        .member(&world, "anchor", Control::Independent("control-anchor"))
        .member(&world, "referee", Control::Independent("control-referee"))
        .member(&world, "target", Control::Independent("control-target"))
        .atom(&world, ("anchor", "referee"), "vouch", "a-r", AT)
        .atom(&world, ("referee", "target"), "vouch", "r-t", AT + 1)
        .atom(
            &world,
            ("referee", "target"),
            "activity-attested",
            "obs",
            AT + 2,
        )
        .run(
            &world,
            &governance.parameters,
            community_seeds(&world, &anchors),
            "target",
            u64::MAX,
        );
    assert_matches(&served, &expected, "target contradiction");
}

/// The same person reports on the second platform under the anchor's control group: had its
/// records entered, the anchor would share a (smaller) budget with it and the referee's weight
/// would fall.
#[tokio::test]
async fn scenario_another_application_of_the_tenant_changes_no_number() {
    let mut world = world(
        &["anchor", "referee", "target"],
        &["second-anchor", "second-target"],
    )
    .await;
    let mut entries = independent(&["anchor", "referee", "target", "second-target"]);
    entries.push(("second-anchor", "control-anchor".to_owned()));
    roster_of(&world, 1, &entries).await;
    feed(
        &mut world,
        &[
            vouch("a-r", "anchor", "referee", AT),
            vouch("r-t", "referee", "target", AT + 1),
        ],
    )
    .await;
    grants(&mut world, &["target"]).await;
    let anchors = [("anchor", "group-a")];
    let mut governance = governance(&anchors);
    // A shared controller's budget is smaller, so a second-platform record that entered the
    // graph would change the anchor's row and so the referee's weight.
    governance.parameters.budgets.common_control = Rational::new(1, 4);
    let world = release_and_restart(world, &governance).await;
    let before = ask(&world, "target", None, NOW).await;
    let mut world = world;
    feed(
        &mut world,
        &[
            vouch("s-1", "second-anchor", "second-target", AT + 2),
            vouch("s-2", "second-anchor", "second-target", AT + 3),
        ],
    )
    .await;
    let after = ask(&world, "target", None, NOW).await;
    assert!(
        after.lineage.evidence_journal_head > before.lineage.evidence_journal_head,
        "the second platform's records are in the tenant's journal"
    );
    let expected = Input::default()
        .member(&world, "anchor", Control::Independent("control-anchor"))
        .member(&world, "referee", Control::Independent("control-referee"))
        .member(&world, "target", Control::Independent("control-target"))
        .atom(&world, ("anchor", "referee"), "vouch", "a-r", AT)
        .atom(&world, ("referee", "target"), "vouch", "r-t", AT + 1)
        .run(
            &world,
            &governance.parameters,
            community_seeds(&world, &anchors),
            "target",
            u64::MAX,
        );
    assert_matches(&before, &expected, "before");
    assert_matches(&after, &expected, "after the second platform's evidence");
}

/// Two referees under one controller share one budget; a member whose continuity entry
/// declares it contested can be reported on but never reports.
#[tokio::test]
async fn scenario_common_control_and_unknown_control() {
    let roles = ["anchor", "referee-1", "referee-2", "target", "contested"];
    let mut world = world(&roles, &[]).await;
    use ContinuityDisposition::{Contested, Established};
    roster_declaring(
        &world,
        1,
        &[
            ("anchor", "control-anchor", Established),
            ("referee-1", "control-shared", Established),
            ("referee-2", "control-shared", Established),
            ("target", "control-target", Established),
            ("contested", "control-contested", Contested),
        ],
    )
    .await;
    feed(
        &mut world,
        &[
            vouch("a-r1", "anchor", "referee-1", AT),
            vouch("a-r2", "anchor", "referee-2", AT),
            vouch("a-c", "anchor", "contested", AT),
            vouch("r1-t", "referee-1", "target", AT + 1),
            vouch("r2-t", "referee-2", "target", AT + 1),
            vouch("c-t", "contested", "target", AT + 1),
        ],
    )
    .await;
    grants(&mut world, &["target"]).await;
    let anchors = [("anchor", "group-a")];
    let governance = governance(&anchors);
    let world = release_and_restart(world, &governance).await;
    let served = ask(&world, "target", None, NOW).await;
    let expected = Input::default()
        .member(&world, "anchor", Control::Independent("control-anchor"))
        .member(&world, "referee-1", Control::Common("control-shared"))
        .member(&world, "referee-2", Control::Common("control-shared"))
        .member(&world, "target", Control::Independent("control-target"))
        .member(&world, "contested", Control::Unknown)
        .atom(&world, ("anchor", "referee-1"), "vouch", "a-r1", AT)
        .atom(&world, ("anchor", "referee-2"), "vouch", "a-r2", AT)
        .atom(&world, ("anchor", "contested"), "vouch", "a-c", AT)
        .atom(&world, ("referee-1", "target"), "vouch", "r1-t", AT + 1)
        .atom(&world, ("referee-2", "target"), "vouch", "r2-t", AT + 1)
        .atom(&world, ("contested", "target"), "vouch", "c-t", AT + 1)
        .run(
            &world,
            &governance.parameters,
            community_seeds(&world, &anchors),
            "target",
            u64::MAX,
        );
    assert_matches(&served, &expected, "common and unknown control");
    let referees = &served.explanation.as_ref().unwrap().referees;
    assert!(
        referees
            .iter()
            .all(|referee| referee.member != world.h("contested")),
        "an unknown-control member never carries weight"
    );
}

#[tokio::test]
async fn scenario_quorum_two_with_two_anchor_groups() {
    let roles = ["anchor-1", "anchor-2", "referee", "lonely", "target"];
    let mut world = world(&roles, &[]).await;
    roster_of(&world, 1, &independent(&roles)).await;
    feed(
        &mut world,
        &[
            vouch("a1-r", "anchor-1", "referee", AT),
            vouch("a2-r", "anchor-2", "referee", AT),
            vouch("a1-l", "anchor-1", "lonely", AT),
            vouch("r-t", "referee", "target", AT + 1),
            vouch("l-t", "lonely", "target", AT + 1),
        ],
    )
    .await;
    grants(&mut world, &["target"]).await;
    let anchors = [("anchor-1", "group-1"), ("anchor-2", "group-2")];
    let mut governance = governance(&anchors);
    governance.parameters.anchor_quorum = 2;
    let world = release_and_restart(world, &governance).await;
    let served = ask(&world, "target", None, NOW).await;
    let mut input = Input::default();
    for role in roles {
        input = input.member(
            &world,
            role,
            Control::Independent(&format!("control-{role}")),
        );
    }
    let expected = input
        .atom(&world, ("anchor-1", "referee"), "vouch", "a1-r", AT)
        .atom(&world, ("anchor-2", "referee"), "vouch", "a2-r", AT)
        .atom(&world, ("anchor-1", "lonely"), "vouch", "a1-l", AT)
        .atom(&world, ("referee", "target"), "vouch", "r-t", AT + 1)
        .atom(&world, ("lonely", "target"), "vouch", "l-t", AT + 1)
        .run(
            &world,
            &governance.parameters,
            community_seeds(&world, &anchors),
            "target",
            u64::MAX,
        );
    assert_matches(&served, &expected, "quorum 2");
}

#[tokio::test]
async fn scenario_decay_across_a_bucket_boundary() {
    let roles = ["anchor", "referee", "target"];
    let mut world = world(&roles, &[]).await;
    roster_of(&world, 1, &independent(&roles)).await;
    feed(
        &mut world,
        &[
            vouch("a-r", "anchor", "referee", NOW - 500),
            vouch("r-t", "referee", "target", NOW - 300),
        ],
    )
    .await;
    grants(&mut world, &["target"]).await;
    let anchors = [("anchor", "group-a")];
    let mut governance = governance(&anchors);
    governance.parameters.time_decay.vouch = TimeDecay::Retention {
        retention: Rational::new(1, 2),
        bucket_seconds: 400,
    };
    let world = release_and_restart(world, &governance).await;
    let input = Input::default()
        .member(&world, "anchor", Control::Independent("control-anchor"))
        .member(&world, "referee", Control::Independent("control-referee"))
        .member(&world, "target", Control::Independent("control-target"))
        .atom(&world, ("anchor", "referee"), "vouch", "a-r", NOW - 500)
        .atom(&world, ("referee", "target"), "vouch", "r-t", NOW - 300);
    let start = NOW - NOW % 400;
    let mut answers = Vec::new();
    for serving in [NOW, start + 400] {
        let bucket_end = serving - serving % 400 + 399;
        let served = ask(&world, "target", None, serving).await;
        assert_eq!(served.lineage.evaluated_at_unix_seconds, Some(bucket_end));
        let expected = input.run(
            &world,
            &governance.parameters,
            community_seeds(&world, &anchors),
            "target",
            bucket_end,
        );
        assert_matches(&served, &expected, &format!("served at {serving}"));
        answers.push(served.favourable);
    }
    assert_ne!(answers[0], answers[1], "the vouches aged one bucket");
}

/// A viewer with no evidence and a target with no evidence: the full graph with that member
/// added is the expected side.
#[tokio::test]
async fn scenario_a_viewer_and_a_target_without_evidence() {
    let roles = [
        "anchor",
        "referee",
        "target",
        "quiet-viewer",
        "quiet-target",
    ];
    let mut world = world(&roles, &[]).await;
    roster_of(&world, 1, &independent(&roles)).await;
    feed(
        &mut world,
        &[
            vouch("a-r", "anchor", "referee", AT),
            vouch("r-t", "referee", "target", AT + 1),
        ],
    )
    .await;
    grants(&mut world, &["target", "quiet-target"]).await;
    let anchors = [("anchor", "group-a")];
    let governance = governance(&anchors);
    let world = release_and_restart(world, &governance).await;
    let base = || {
        Input::default()
            .member(&world, "anchor", Control::Independent("control-anchor"))
            .member(&world, "referee", Control::Independent("control-referee"))
            .member(&world, "target", Control::Independent("control-target"))
            .atom(&world, ("anchor", "referee"), "vouch", "a-r", AT)
            .atom(&world, ("referee", "target"), "vouch", "r-t", AT + 1)
    };

    let served = ask(&world, "target", Some("quiet-viewer"), NOW).await;
    let expected = base()
        .member(
            &world,
            "quiet-viewer",
            Control::Independent("control-quiet-viewer"),
        )
        .run(
            &world,
            &governance.parameters,
            personal_seed(&world, "quiet-viewer"),
            "target",
            u64::MAX,
        );
    assert_matches(&served, &expected, "viewer without evidence");
    assert_eq!(
        served.abstentions,
        vec![TrustAbstention::NoReachableReferee]
    );

    let served = ask(&world, "quiet-target", None, NOW).await;
    let expected = base()
        .member(
            &world,
            "quiet-target",
            Control::Independent("control-quiet-target"),
        )
        .run(
            &world,
            &governance.parameters,
            community_seeds(&world, &anchors),
            "quiet-target",
            u64::MAX,
        );
    assert_matches(&served, &expected, "target without evidence");
    assert_eq!(served.abstentions, vec![TrustAbstention::NoEvidence]);
}

/// Without named verifiers the anchors verify: the anchor's resolution counts, another
/// member's does not.
#[tokio::test]
async fn scenario_without_named_verifiers_the_anchors_verify() {
    let roles = ["anchor", "referee", "target", "witness", "bystander"];
    let mut world = world(&roles, &[]).await;
    roster_of(&world, 1, &independent(&roles)).await;
    let outcome = |id: &'static str, assessed: &'static str| Fact::Outcome {
        id,
        by: "witness",
        about: "target",
        assessed,
        at: AT + 3,
    };
    let resolve =
        |id: &'static str, by: &'static str, assessment: &'static str, outcome| Fact::Resolve {
            id,
            by,
            assessment,
            outcome,
            bearing: ResolutionBearing::Corroborates,
            at: AT + 4,
        };
    feed(
        &mut world,
        &[
            vouch("a-r", "anchor", "referee", AT),
            observe("obs-1", "referee", "target", AT + 1),
            observe("obs-2", "referee", "target", AT + 2),
            outcome("o-1", "obs-1"),
            outcome("o-2", "obs-2"),
            resolve("res-1", "anchor", "obs-1", "o-1"),
            resolve("res-2", "bystander", "obs-2", "o-2"),
        ],
    )
    .await;
    grants(&mut world, &["target"]).await;
    let anchors = [("anchor", "group-a")];
    let governance = governance(&anchors);
    let world = release_and_restart(world, &governance).await;
    let served = ask(&world, "target", None, NOW).await;
    let expected = Input::default()
        .member(&world, "anchor", Control::Independent("control-anchor"))
        .member(&world, "referee", Control::Independent("control-referee"))
        .member(&world, "target", Control::Independent("control-target"))
        .atom(&world, ("anchor", "referee"), "vouch", "a-r", AT)
        .atom(
            &world,
            ("referee", "target"),
            "outcome-verified",
            "obs-1",
            AT + 1,
        )
        .atom(
            &world,
            ("referee", "target"),
            "activity-attested",
            "obs-2",
            AT + 2,
        )
        .judgement(&world, "referee", "corroborated", "obs-1")
        .run(
            &world,
            &governance.parameters,
            community_seeds(&world, &anchors),
            "target",
            u64::MAX,
        );
    assert_matches(&served, &expected, "anchors verify");
}

/// The response schema's handle pattern holds because identity mints every handle a workload
/// can name, on every platform.
#[tokio::test]
async fn scenario_every_provisioned_handle_is_32_lowercase_hex() {
    let world = world(&["anchor"], &["second-anchor"]).await;
    for handle in world.handles.values() {
        assert!(
            handle.len() == 32
                && handle
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
            "{handle}"
        );
    }
}

/// Zero configuration (design §4): no release, no restart. The members' own signals give a
/// personal view at once; the community view abstains `no-platform-attestation` until the
/// platform speaks as itself, then equals the engine run seeded at the platform handle alone
/// under `ratahq-trust-defaults/1`, where only the platform's resolutions verify.
#[tokio::test]
async fn scenario_zero_configuration_from_platform_and_member_signals() {
    let mut world = world(&["referee", "target", "viewer", "witness", "other"], &[]).await;
    let platform = platform_handle_of(
        &tenant(),
        &ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
    );
    world
        .handles
        .insert("platform", platform.as_str().to_owned());
    world.platforms.insert("platform", FIRST);
    roster_of(
        &world,
        1,
        &independent(&["referee", "target", "viewer", "witness", "other"]),
    )
    .await;
    feed(
        &mut world,
        &[
            vouch("r-t-1", "referee", "target", AT),
            observe("r-t-2", "referee", "target", AT + 1),
            Fact::Assess {
                id: "r-t-3",
                by: "referee",
                about: "target",
                meaning: AssessmentMeaning::InferredCapability,
                direction: AssessmentDirection::Adverse,
                at: AT + 2,
            },
            vouch("v-r", "viewer", "referee", AT + 3),
            observe("v-t", "viewer", "target", AT + 4),
            Fact::Outcome {
                id: "o-r-t-2",
                by: "witness",
                about: "target",
                assessed: "r-t-2",
                at: AT + 5,
            },
            // A member's resolution: not a default verifier, no effect.
            Fact::Resolve {
                id: "res-other",
                by: "other",
                assessment: "r-t-2",
                outcome: "o-r-t-2",
                bearing: ResolutionBearing::Contradicts,
                at: AT + 6,
            },
        ],
    )
    .await;
    grants(&mut world, &["target"]).await;
    let defaults = crate::trust_release::trust_defaults()
        .unwrap()
        .parameters
        .set()
        .clone();
    let community = ask(&world, "target", None, NOW).await;
    assert_eq!(
        community.abstentions,
        vec![TrustAbstention::NoPlatformAttestation]
    );
    assert_eq!(community.expected, None);
    let personal = ask(&world, "target", Some("viewer"), NOW).await;
    let now = personal.lineage.evaluated_at_unix_seconds.unwrap();
    assert_eq!(now, evaluation_time(Some(2_592_000), NOW).1);
    let members_only = |world: &World| {
        Input::default()
            .member(world, "referee", Control::Independent("control-referee"))
            .member(world, "target", Control::Independent("control-target"))
            .member(world, "viewer", Control::Independent("control-viewer"))
            .atom(world, ("referee", "target"), "vouch", "r-t-1", AT)
            .polar_atom(
                world,
                ("referee", "target"),
                ("unfavourable", "vouch"),
                "r-t-3",
                AT + 2,
            )
            .atom(world, ("viewer", "referee"), "vouch", "v-r", AT + 3)
            .atom(
                world,
                ("viewer", "target"),
                "activity-attested",
                "v-t",
                AT + 4,
            )
    };
    let expected = members_only(&world)
        .atom(
            &world,
            ("referee", "target"),
            "activity-attested",
            "r-t-2",
            AT + 1,
        )
        .run(
            &world,
            &defaults,
            personal_seed(&world, "viewer"),
            "target",
            now,
        );
    assert_matches(&personal, &expected, "personal before the platform speaks");
    assert!(personal.abstentions.is_empty(), "{personal:?}");

    feed(
        &mut world,
        &[
            observe("p-r", "platform", "referee", AT + 7),
            observe("p-w", "platform", "witness", AT + 8),
            observe("p-t", "platform", "target", AT + 10),
            Fact::Resolve {
                id: "res-r-t-2",
                by: "platform",
                assessment: "r-t-2",
                outcome: "o-r-t-2",
                bearing: ResolutionBearing::Corroborates,
                at: AT + 9,
            },
        ],
    )
    .await;
    let verified = |world: &World| {
        members_only(world)
            .member(world, "platform", Control::Platform)
            .member(world, "witness", Control::Independent("control-witness"))
            .atom(
                world,
                ("referee", "target"),
                "outcome-verified",
                "r-t-2",
                AT + 1,
            )
            .atom(
                world,
                ("platform", "referee"),
                "outcome-verified",
                "p-r",
                AT + 7,
            )
            .atom(
                world,
                ("platform", "witness"),
                "outcome-verified",
                "p-w",
                AT + 8,
            )
            .atom(
                world,
                ("platform", "target"),
                "outcome-verified",
                "p-t",
                AT + 10,
            )
            .judgement(world, "referee", "corroborated", "r-t-2")
    };
    let community = ask(&world, "target", None, NOW).await;
    let expected = verified(&world).run(
        &world,
        &defaults,
        community_seeds(&world, &[("platform", "platform")]),
        "target",
        now,
    );
    assert_matches(&community, &expected, "community under the defaults");
    assert!(community.abstentions.is_empty(), "{community:?}");
    let referees = &community.explanation.as_ref().unwrap().referees;
    assert!(
        referees
            .iter()
            .any(|referee| referee.member == platform.as_str())
    );
    assert!(
        referees
            .iter()
            .any(|referee| referee.member == world.h("referee"))
    );
    assert_eq!(
        community.lineage.parameter_source,
        crate::trust_opinion::ParameterSource::Default
    );
    let personal = ask(&world, "target", Some("viewer"), NOW).await;
    let expected = verified(&world).run(
        &world,
        &defaults,
        personal_seed(&world, "viewer"),
        "target",
        now,
    );
    assert_matches(&personal, &expected, "personal after the platform speaks");
    assert!(personal.abstentions.is_empty(), "{personal:?}");
}

/// A new service instance over the same store under `evidence` custody, no release.
async fn restart_under(world: World, evidence: EvidenceCustodyMaterial) -> World {
    let World {
        service,
        store,
        consumer,
        second,
        handles,
        platforms,
        deliveries,
    } = world;
    drop(service);
    let mut service = PersistedService::start(config_with(evidence, Vec::new()), store.clone())
        .await
        .unwrap();
    set_clock(&mut service);
    World {
        service,
        store,
        consumer,
        second,
        handles,
        platforms,
        deliveries,
    }
}

/// Custody with no explicit entry for any tenant: only the evidence master.
fn master_only(master: [u8; 32]) -> EvidenceCustodyMaterial {
    EvidenceCustodyMaterial {
        attestation_secret: None,
        governor_signing_seeds: Vec::new(),
        master_secret: Some(master),
    }
}

fn master(salt: u8) -> [u8; 32] {
    core::array::from_fn(|index| (index as u8).wrapping_mul(13).wrapping_add(salt))
}

/// Wave 6e (design §4, "Two prerequisites … removed"): the service configuration has NO
/// evidence custody entry for the tenant and NO roster is published. Evidence is admitted under
/// keys derived from the evidence master; every member is a provisional source with its own
/// budget key, and every answer equals the engine run on the input written out by hand with
/// those members. A second instance over the same store derives the same keys and gives the
/// same answers; an instance with another master refuses the ledger instead of misreading it.
#[tokio::test]
async fn scenario_derived_custody_and_members_without_a_roster_entry() {
    let mut world = world_under(
        master_only(master(41)),
        &["referee", "target", "viewer", "witness", "other"],
        &[],
    )
    .await;
    let platform = platform_handle_of(
        &tenant(),
        &ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
    );
    world
        .handles
        .insert("platform", platform.as_str().to_owned());
    world.platforms.insert("platform", FIRST);
    feed(
        &mut world,
        &[
            vouch("r-t-1", "referee", "target", AT),
            observe("r-t-2", "referee", "target", AT + 1),
            Fact::Assess {
                id: "r-t-3",
                by: "referee",
                about: "target",
                meaning: AssessmentMeaning::InferredCapability,
                direction: AssessmentDirection::Adverse,
                at: AT + 2,
            },
            vouch("v-r", "viewer", "referee", AT + 3),
            observe("v-t", "viewer", "target", AT + 4),
            vouch("v-w", "viewer", "witness", AT + 4),
            Fact::Outcome {
                id: "o-r-t-2",
                by: "witness",
                about: "target",
                assessed: "r-t-2",
                at: AT + 5,
            },
            observe("p-r", "platform", "referee", AT + 7),
            observe("p-w", "platform", "witness", AT + 8),
            observe("p-v", "platform", "viewer", AT + 8),
            observe("p-t", "platform", "target", AT + 10),
            Fact::Resolve {
                id: "res-r-t-2",
                by: "platform",
                assessment: "r-t-2",
                outcome: "o-r-t-2",
                bearing: ResolutionBearing::Corroborates,
                at: AT + 9,
            },
        ],
    )
    .await;
    grants(&mut world, &["target"]).await;
    let defaults = crate::trust_release::trust_defaults()
        .unwrap()
        .parameters
        .set()
        .clone();
    let input = |control: &dyn Fn(&str) -> Control<'static>| {
        let mut input = Input::default().member(&world, "platform", Control::Platform);
        for role in ["referee", "target", "viewer", "witness"] {
            input = input.member(&world, role, control(role));
        }
        input
            .atom(&world, ("referee", "target"), "vouch", "r-t-1", AT)
            .atom(
                &world,
                ("referee", "target"),
                "outcome-verified",
                "r-t-2",
                AT + 1,
            )
            .polar_atom(
                &world,
                ("referee", "target"),
                ("unfavourable", "vouch"),
                "r-t-3",
                AT + 2,
            )
            .atom(&world, ("viewer", "referee"), "vouch", "v-r", AT + 3)
            .atom(
                &world,
                ("viewer", "target"),
                "activity-attested",
                "v-t",
                AT + 4,
            )
            .atom(&world, ("viewer", "witness"), "vouch", "v-w", AT + 4)
            .atom(
                &world,
                ("platform", "referee"),
                "outcome-verified",
                "p-r",
                AT + 7,
            )
            .atom(
                &world,
                ("platform", "witness"),
                "outcome-verified",
                "p-w",
                AT + 8,
            )
            .atom(
                &world,
                ("platform", "viewer"),
                "outcome-verified",
                "p-v",
                AT + 8,
            )
            .atom(
                &world,
                ("platform", "target"),
                "outcome-verified",
                "p-t",
                AT + 10,
            )
            .judgement(&world, "referee", "corroborated", "r-t-2")
    };
    let provisional = input(&|_| Control::Provisional);
    let community = ask(&world, "target", None, NOW).await;
    let now = community.lineage.evaluated_at_unix_seconds.unwrap();
    let expected = provisional.run(
        &world,
        &defaults,
        community_seeds(&world, &[("platform", "platform")]),
        "target",
        now,
    );
    assert_matches(&community, &expected, "community, provisional members");
    assert!(community.abstentions.is_empty(), "{community:?}");
    let personal = ask(&world, "target", Some("viewer"), NOW).await;
    let expected_personal = provisional.run(
        &world,
        &defaults,
        personal_seed(&world, "viewer"),
        "target",
        now,
    );
    assert_matches(
        &personal,
        &expected_personal,
        "personal, provisional viewer",
    );
    assert!(personal.abstentions.is_empty(), "{personal:?}");
    let as_independent = input(&|role| match role {
        "referee" => Control::Independent("control-referee"),
        "target" => Control::Independent("control-target"),
        "viewer" => Control::Independent("control-viewer"),
        _ => Control::Independent("control-witness"),
    })
    .run(
        &world,
        &defaults,
        personal_seed(&world, "viewer"),
        "target",
        now,
    );
    assert_ne!(
        expected_personal["opinion"]["values"], as_independent["opinion"]["values"],
        "the provisional budget is what the members' rows spend"
    );

    let world = restart_under(world, master_only(master(41))).await;
    assert_eq!(ask(&world, "target", None, NOW).await, community);
    assert_eq!(ask(&world, "target", Some("viewer"), NOW).await, personal);
    let mut world = world;
    feed(&mut world, &[vouch("v-t-2", "viewer", "target", AT + 11)]).await;

    let world = restart_under(world, master_only(master(42))).await;
    assert!(
        matches!(
            ask_result(&world, "target", None, NOW).await,
            Err(ServiceError::DurableStateUnreadable { .. })
        ),
        "a ledger admitted under derived keys does not open under another master"
    );
    let mut world = world;
    world.deliveries += 1;
    let delivery = key(&format!("scenario-{}", world.deliveries));
    let request = fact_request(
        &world,
        &vouch("v-t-3", "viewer", "target", AT + 12),
        &delivery,
    );
    let refused = world
        .service
        .read_authority()
        .prepare_evidence_record(&world.consumer, &delivery, request, NOW)
        .unwrap()
        .submit(world.service.read_authority_handle())
        .await;
    assert!(
        matches!(
            refused,
            Err(ServiceError::ConsumerRefused {
                code: "evidence-unavailable",
                ..
            })
        ),
        "{refused:?}"
    );
}

/// Wave 3 (Phase 6 — Cross-Application Trust Portability):
/// - Empty `sources` preserves local-only behavior (no foreign evidence enters).
/// - An authorized `OperatorDeclared` cross-app source contributes discounted portable evidence
///   under an isolated provisional budget without leaking foreign roster partitions (`M1`), and
///   its `TrustAreaCache` entry does not collide with the local-only graph.
/// - An `Unclaimed` workload-enrolled cross-app source is refused with `owner-presentation-refused`.
#[tokio::test]
async fn scenario_cross_application_portable_evidence_and_unclaimed_refusal() {
    let mut world = world_under(master_only(master(51)), &["local-ref"], &["foreign-peer"]).await;

    // Provision one canonical person in BOTH applications (OperatorDeclared).
    let local_target = world
        .service
        .commit(|owner| {
            owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: TENANT.to_owned(),
                subject: "scenario-portable-person".to_owned(),
                participation_epoch: "epoch-local-portable".to_owned(),
                account_user: "user-local-portable".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle;
    let foreign_target = world
        .service
        .commit(|owner| {
            owner.provision_joined_membership(crate::IdentityMembershipProvisioning {
                application: SECOND_APPLICATION.to_owned(),
                tenant: TENANT.to_owned(),
                subject: "scenario-portable-person".to_owned(),
                participation_epoch: "epoch-foreign-portable".to_owned(),
                account_user: "user-foreign-portable".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle;
    world.handles.insert("local-target", local_target.clone());
    world.platforms.insert("local-target", FIRST);
    world
        .handles
        .insert("foreign-target", foreign_target.clone());
    world.platforms.insert("foreign-target", SECOND);

    // Register the same owner-presentation grant in BOTH applications.
    let grant_id = "grant-cross-app-portable-1";
    for (tok, handle, suffix) in [
        (&world.consumer, &local_target, "local"),
        (&world.second, &foreign_target, "foreign"),
    ] {
        world
            .service
            .register_owner_presentation_grant(
                tok,
                RegisterOwnerPresentationGrantCommand {
                    idempotency_key: key(&format!("grant-xapp-{suffix}")),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: grant_id.to_owned(),
                    subject: handle.clone(),
                    purpose: ContributionPurpose::StandingEvidence,
                    recipient: RECIPIENT.to_owned(),
                    period: ContributionPeriod {
                        starts_at_unix_seconds: GRANT_PERIOD.0,
                        ends_at_unix_seconds: GRANT_PERIOD.1,
                    },
                    expected_consent_revision: 0,
                },
                NOW,
            )
            .await
            .unwrap();
    }

    // Submit favourable portable evidence in SECOND_APPLICATION about `foreign-target` (enough
    // independent facts to cross the default publication floor after the 1/2 cross-app discount).
    let foreign_facts: Vec<Fact<'static>> = [
        "xapp-obs-01",
        "xapp-obs-02",
        "xapp-obs-03",
        "xapp-obs-04",
        "xapp-obs-05",
        "xapp-obs-06",
        "xapp-obs-07",
        "xapp-obs-08",
        "xapp-obs-09",
        "xapp-obs-10",
        "xapp-obs-11",
        "xapp-obs-12",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, id)| observe(id, "foreign-peer", "foreign-target", AT + i as u64))
    .collect();
    feed(&mut world, &foreign_facts).await;

    let make_req = |subject: &str, grant: &str, sources: Vec<String>| TrustOpinionRequest {
        subject: subject.to_owned(),
        context_id: ContextId::new(CONTEXT).unwrap(),
        view: TrustOpinionView::Community,
        viewer: None,
        sources,
        owner_presentation_grant_id: grant.to_owned(),
        purpose: ContributionPurpose::StandingEvidence,
        recipient: RECIPIENT.to_owned(),
        period: ContributionPeriod {
            starts_at_unix_seconds: GRANT_PERIOD.0,
            ends_at_unix_seconds: GRANT_PERIOD.1,
        },
        explain: true,
    };

    // 1. Empty `sources`: 100% local-only behavior (platform has not attested locally).
    let local_only = {
        let fetched = world
            .service
            .read_authority()
            .prepare_trust_opinion(
                &world.consumer,
                make_req(&local_target, grant_id, Vec::new()),
                NOW,
            )
            .unwrap()
            .fetch()
            .await;
        world
            .service
            .read_authority()
            .finalize_trust_opinion(fetched, NOW)
            .unwrap()
    };
    assert_eq!(
        local_only.abstentions,
        vec![TrustAbstention::NoPlatformAttestation],
        "empty sources must preserve local-only behavior: {local_only:?}"
    );
    assert!(local_only.favourable.is_none());

    // 2. Until sharing is published, the same authorized source is refused.
    let unpublished = world
        .service
        .read_authority()
        .prepare_trust_opinion(
            &world.consumer,
            make_req(&local_target, grant_id, vec![SECOND_APPLICATION.to_owned()]),
            NOW,
        )
        .map(|_| ())
        .unwrap_err();
    assert!(
        matches!(
            unpublished,
            ServiceError::ConsumerRefused {
                code: "owner-presentation-refused",
                ..
            }
        ),
        "{unpublished:?}"
    );
    world.service.publish_sharing_for_test();

    // 3. Authorized cross-app source: discounted portable evidence enters community opinion.
    let cross_app = {
        let fetched = world
            .service
            .read_authority()
            .prepare_trust_opinion(
                &world.consumer,
                make_req(&local_target, grant_id, vec![SECOND_APPLICATION.to_owned()]),
                NOW,
            )
            .unwrap()
            .fetch()
            .await;
        world
            .service
            .read_authority()
            .finalize_trust_opinion(fetched, NOW)
            .unwrap()
    };
    assert!(
        cross_app.abstentions.is_empty(),
        "authorized cross-app source must publish discounted portable evidence: {cross_app:?}"
    );
    assert!(cross_app.favourable.is_some() && cross_app.expected.is_some());
    assert_eq!(cross_app.contributing_referees, Some(1));
    assert_eq!(cross_app.distinct_dependencies, Some(12));
    assert!(
        cross_app.explanation.as_ref().is_some_and(|exp| {
            exp.referees
                .iter()
                .any(|r| r.member == format!("cross-app:{SECOND_APPLICATION}"))
        }),
        "explanation must attribute cross-app evidence to isolated bridge member: {cross_app:?}"
    );

    // 4. Unclaimed workload-enrolled cross-app source is refused with `owner-presentation-refused`.
    let unclaimed_handle = world
        .service
        .enrol_member(
            &world.second,
            crate::consumer::EnrolMemberCommand {
                idempotency_key: key("enrol-unclaimed-second"),
                account_ref: "acct-unclaimed-second".to_owned(),
                created_at_unix_seconds: NOW,
            },
            NOW,
        )
        .await
        .unwrap()
        .result
        .membership_handle;
    let unclaimed_grant = "grant-unclaimed-cross-app-1";
    world
        .service
        .register_owner_presentation_grant(
            &world.second,
            RegisterOwnerPresentationGrantCommand {
                idempotency_key: key("grant-unclaimed-second"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: unclaimed_grant.to_owned(),
                subject: unclaimed_handle.clone(),
                purpose: ContributionPurpose::StandingEvidence,
                recipient: RECIPIENT.to_owned(),
                period: ContributionPeriod {
                    starts_at_unix_seconds: GRANT_PERIOD.0,
                    ends_at_unix_seconds: GRANT_PERIOD.1,
                },
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
    // Same person also has a local membership in CONSUMER_APPLICATION.
    let unclaimed_subject_id = world
        .service
        .read_authority()
        .core_identity_subject_for_handle_test(SECOND_APPLICATION, &unclaimed_handle);
    let local_for_unclaimed = world
        .service
        .commit(|owner| {
            owner.provision_joined_membership(crate::IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: TENANT.to_owned(),
                subject: unclaimed_subject_id,
                participation_epoch: "epoch-local-unclaimed".to_owned(),
                account_user: "user-local-unclaimed".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle;
    world
        .service
        .register_owner_presentation_grant(
            &world.consumer,
            RegisterOwnerPresentationGrantCommand {
                idempotency_key: key("grant-unclaimed-local"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: unclaimed_grant.to_owned(),
                subject: local_for_unclaimed.clone(),
                purpose: ContributionPurpose::StandingEvidence,
                recipient: RECIPIENT.to_owned(),
                period: ContributionPeriod {
                    starts_at_unix_seconds: GRANT_PERIOD.0,
                    ends_at_unix_seconds: GRANT_PERIOD.1,
                },
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
    let refused_unclaimed = world.service.read_authority().prepare_trust_opinion(
        &world.consumer,
        make_req(
            &local_for_unclaimed,
            unclaimed_grant,
            vec![SECOND_APPLICATION.to_owned()],
        ),
        NOW,
    );
    assert!(
        matches!(
            refused_unclaimed,
            Err(ServiceError::ConsumerRefused {
                code: "owner-presentation-refused",
                ..
            })
        ),
        "Unclaimed cross-app source must be refused with owner-presentation-refused"
    );
}

/// Wave 4 (Founding Law 8 — Direct-Experience Transition):
/// - With zero local evidence in the target area, borrowed cross-app evidence enters at `1/2`
///   and lifts a newcomer out of `no-evidence`.
/// - As local direct evidence accumulates (`local_mass = 2`, then `local_mass = 8`), the
///   borrowed cross-app bridge weight strictly decreases and yields to local direct experience.
#[tokio::test]
async fn scenario_cross_application_borrowed_trust_yields_to_local_direct_experience() {
    let mut world = world_under(master_only(master(52)), &["local-peer"], &["foreign-peer"]).await;
    let platform = platform_handle_of(
        &tenant(),
        &ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
    );
    world
        .handles
        .insert("platform", platform.as_str().to_owned());
    world.platforms.insert("platform", FIRST);

    let local_target = world
        .service
        .commit(|owner| {
            owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: TENANT.to_owned(),
                subject: "scenario-transition-person".to_owned(),
                participation_epoch: "epoch-local-transition".to_owned(),
                account_user: "user-local-transition".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle;
    let foreign_target = world
        .service
        .commit(|owner| {
            owner.provision_joined_membership(crate::IdentityMembershipProvisioning {
                application: SECOND_APPLICATION.to_owned(),
                tenant: TENANT.to_owned(),
                subject: "scenario-transition-person".to_owned(),
                participation_epoch: "epoch-foreign-transition".to_owned(),
                account_user: "user-foreign-transition".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle;
    world.handles.insert("local-target", local_target.clone());
    world.platforms.insert("local-target", FIRST);
    world
        .handles
        .insert("foreign-target", foreign_target.clone());
    world.platforms.insert("foreign-target", SECOND);

    world.service.publish_sharing_for_test();
    let grant_id = "grant-direct-exp-transition-1";
    for (tok, handle, suffix) in [
        (&world.consumer, &local_target, "local"),
        (&world.second, &foreign_target, "foreign"),
    ] {
        world
            .service
            .register_owner_presentation_grant(
                tok,
                RegisterOwnerPresentationGrantCommand {
                    idempotency_key: key(&format!("grant-trans-{suffix}")),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: grant_id.to_owned(),
                    subject: handle.clone(),
                    purpose: ContributionPurpose::StandingEvidence,
                    recipient: RECIPIENT.to_owned(),
                    period: ContributionPeriod {
                        starts_at_unix_seconds: GRANT_PERIOD.0,
                        ends_at_unix_seconds: GRANT_PERIOD.1,
                    },
                    expected_consent_revision: 0,
                },
                NOW,
            )
            .await
            .unwrap();
    }

    // Seed the local platform on an unrelated peer so `local-target` with zero local evidence
    // abstains specifically with `NoEvidence` (not `NoPlatformAttestation`).
    feed(
        &mut world,
        &[observe("seed-peer-1", "platform", "local-peer", AT)],
    )
    .await;

    // Submit 12 favourable observations in SECOND_APPLICATION about `foreign-target`.
    let foreign_facts: Vec<Fact<'static>> = [
        "trans-xapp-01",
        "trans-xapp-02",
        "trans-xapp-03",
        "trans-xapp-04",
        "trans-xapp-05",
        "trans-xapp-06",
        "trans-xapp-07",
        "trans-xapp-08",
        "trans-xapp-09",
        "trans-xapp-10",
        "trans-xapp-11",
        "trans-xapp-12",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, id)| observe(id, "foreign-peer", "foreign-target", AT + i as u64))
    .collect();
    feed(&mut world, &foreign_facts).await;

    let query = |world: &World, sources: Vec<String>| {
        let req = TrustOpinionRequest {
            subject: local_target.clone(),
            context_id: ContextId::new(CONTEXT).unwrap(),
            view: TrustOpinionView::Community,
            viewer: None,
            sources,
            owner_presentation_grant_id: grant_id.to_owned(),
            purpose: ContributionPurpose::StandingEvidence,
            recipient: RECIPIENT.to_owned(),
            period: ContributionPeriod {
                starts_at_unix_seconds: GRANT_PERIOD.0,
                ends_at_unix_seconds: GRANT_PERIOD.1,
            },
            explain: true,
        };
        let consumer = world.consumer.clone();
        let auth = world.service.read_authority();
        async move {
            let fetched = auth
                .prepare_trust_opinion(&consumer, req, NOW)
                .unwrap()
                .fetch()
                .await;
            auth.finalize_trust_opinion(fetched, NOW).unwrap()
        }
    };

    let parse_decimal = |text: &str| -> u64 {
        let (int_part, frac_part) = text.split_once('.').unwrap();
        let whole: u64 = int_part.parse().unwrap();
        let frac: u64 = frac_part.parse().unwrap();
        whole * 10_u64.pow(frac_part.len() as u32) + frac
    };

    let bridge_member = format!("cross-app:{SECOND_APPLICATION}");
    let referee_weight = |answer: &TrustOpinionAnswer, member: &str| -> u64 {
        let exp = answer.explanation.as_ref().unwrap();
        let entry = exp.referees.iter().find(|r| r.member == member).unwrap();
        parse_decimal(&entry.weight)
    };

    // Stage 0: zero local evidence.
    let local_only_0 = query(&world, Vec::new()).await;
    assert_eq!(
        local_only_0.abstentions,
        vec![
            TrustAbstention::NoEvidence,
            TrustAbstention::InsufficientEvidence
        ],
        "newcomer with zero local evidence must abstain with no-evidence: {local_only_0:?}"
    );

    let stage_0 = query(&world, vec![SECOND_APPLICATION.to_owned()]).await;
    assert!(
        stage_0.abstentions.is_empty(),
        "borrowed cross-app evidence at factor 1/2 must lift newcomer out of no-evidence: {stage_0:?}"
    );
    let bridge_0 = referee_weight(&stage_0, &bridge_member);
    assert!(bridge_0 > 0);

    // Stage 1: accumulate 2 OutcomeVerified local observations (local_mass = 2 -> factor 1/4).
    feed(
        &mut world,
        &[
            observe("local-direct-01", "platform", "local-target", AT + 20),
            observe("local-direct-02", "platform", "local-target", AT + 21),
        ],
    )
    .await;
    let stage_2 = query(&world, vec![SECOND_APPLICATION.to_owned()]).await;
    assert!(stage_2.abstentions.is_empty());
    let bridge_2 = referee_weight(&stage_2, &bridge_member);
    assert!(
        bridge_2 < bridge_0,
        "borrowed cross-app weight must strictly decrease as local mass reaches 2: {bridge_2} vs {bridge_0}"
    );

    // Stage 2: accumulate 6 more OutcomeVerified local observations (local_mass = 8 -> factor 1/10).
    feed(
        &mut world,
        &[
            observe("local-direct-03", "platform", "local-target", AT + 22),
            observe("local-direct-04", "platform", "local-target", AT + 23),
            observe("local-direct-05", "platform", "local-target", AT + 24),
            observe("local-direct-06", "platform", "local-target", AT + 25),
            observe("local-direct-07", "platform", "local-target", AT + 26),
            observe("local-direct-08", "platform", "local-target", AT + 27),
        ],
    )
    .await;
    let stage_8 = query(&world, vec![SECOND_APPLICATION.to_owned()]).await;
    assert!(stage_8.abstentions.is_empty());
    let bridge_8 = referee_weight(&stage_8, &bridge_member);
    let platform_8 = referee_weight(&stage_8, platform.as_str());
    assert!(
        bridge_8 < bridge_2,
        "borrowed cross-app weight must strictly decrease again as local mass reaches 8: {bridge_8} vs {bridge_2}"
    );
    assert!(
        platform_8 > bridge_8,
        "local direct experience must dominate borrowed cross-app trust: platform={platform_8} vs bridge={bridge_8}"
    );
}

/// A source application's evidence follows the rule of the requesting application's own: the
/// records of a member that application suspended do not count, those of its platform handle do,
/// and a reactivated member counts again.
#[tokio::test]
async fn a_source_applications_suspended_member_does_not_count() {
    let mut world = world_under(master_only(master(53)), &["local-ref"], &[]).await;
    world.service.publish_sharing_for_test();
    let mut provisioned = Vec::new();
    for (application, subject) in [
        (CONSUMER_APPLICATION, "shared-person"),
        (SECOND_APPLICATION, "shared-person"),
        (SECOND_APPLICATION, "foreign-author"),
    ] {
        let command = crate::IdentityMembershipProvisioning {
            application: application.to_owned(),
            tenant: TENANT.to_owned(),
            subject: subject.to_owned(),
            participation_epoch: format!("epoch-{application}-{subject}"),
            account_user: format!("user-{application}-{subject}"),
        };
        provisioned.push(
            world
                .service
                .commit(|owner| {
                    if (application, subject) == (SECOND_APPLICATION, "shared-person") {
                        owner.provision_joined_membership(command)
                    } else {
                        owner.provision_identity_membership(command)
                    }
                })
                .await
                .unwrap(),
        );
    }
    let author = provisioned.pop().unwrap();
    let foreign_platform =
        platform_handle_of(&tenant(), &ApplicationId::new(SECOND_APPLICATION).unwrap());
    for (role, handle, platform) in [
        ("local-target", provisioned[0].handle.clone(), FIRST),
        ("foreign-target", provisioned[1].handle.clone(), SECOND),
        ("foreign-author", author.handle.clone(), SECOND),
        (
            "foreign-platform",
            foreign_platform.as_str().to_owned(),
            SECOND,
        ),
    ] {
        world.handles.insert(role, handle);
        world.platforms.insert(role, platform);
    }
    let grant_id = "grant-source-membership-1";
    for (token, handle) in [
        (&world.consumer, &provisioned[0].handle),
        (&world.second, &provisioned[1].handle),
    ] {
        world
            .service
            .register_owner_presentation_grant(
                token,
                RegisterOwnerPresentationGrantCommand {
                    idempotency_key: key(&format!("grant-{handle}")),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: grant_id.to_owned(),
                    subject: handle.clone(),
                    purpose: ContributionPurpose::StandingEvidence,
                    recipient: RECIPIENT.to_owned(),
                    period: ContributionPeriod {
                        starts_at_unix_seconds: GRANT_PERIOD.0,
                        ends_at_unix_seconds: GRANT_PERIOD.1,
                    },
                    expected_consent_revision: 0,
                },
                NOW,
            )
            .await
            .unwrap();
    }
    let ids: Vec<String> = (0..15).map(|index| format!("source-{index:02}")).collect();
    let facts: Vec<Fact<'_>> = ids
        .iter()
        .enumerate()
        .map(|(index, id)| {
            let by = if index < 3 {
                "foreign-author"
            } else {
                "foreign-platform"
            };
            observe(id, by, "foreign-target", AT + index as u64)
        })
        .collect();
    feed(&mut world, &facts).await;

    let transition = async |world: &mut World, transition| {
        world
            .service
            .commit(|owner| {
                owner.transition_identity_membership(
                    MANAGEMENT_CLIENT,
                    &author.membership,
                    transition,
                    "source-membership-test",
                )
            })
            .await
            .unwrap();
    };
    let answer = async |world: &World| {
        let authority = world.service.read_authority();
        let request = TrustOpinionRequest {
            subject: provisioned[0].handle.clone(),
            context_id: ContextId::new(CONTEXT).unwrap(),
            view: TrustOpinionView::Community,
            viewer: None,
            sources: vec![SECOND_APPLICATION.to_owned()],
            owner_presentation_grant_id: grant_id.to_owned(),
            purpose: ContributionPurpose::StandingEvidence,
            recipient: RECIPIENT.to_owned(),
            period: ContributionPeriod {
                starts_at_unix_seconds: GRANT_PERIOD.0,
                ends_at_unix_seconds: GRANT_PERIOD.1,
            },
            explain: true,
        };
        let fetched = authority
            .prepare_trust_opinion(&world.consumer, request, NOW)
            .unwrap()
            .fetch()
            .await;
        authority.finalize_trust_opinion(fetched, NOW).unwrap()
    };

    let before = answer(&world).await;
    assert_eq!(before.distinct_dependencies, Some(15), "{before:?}");
    transition(&mut world, ratahq_identity::MembershipTransition::Suspend).await;
    let suspended = answer(&world).await;
    assert_eq!(
        suspended.distinct_dependencies,
        Some(12),
        "only the platform's own records count while the author is suspended: {suspended:?}"
    );
    transition(
        &mut world,
        ratahq_identity::MembershipTransition::Reactivate,
    )
    .await;
    assert_eq!(answer(&world).await, before, "the author counts again");
}

/// One tenant of [`tenants_with_evidence`], with its own application and workload client.
struct OwnTenant {
    index: usize,
    platform: Platform,
    token: String,
    author: String,
    author_membership: String,
    target: String,
}

impl OwnTenant {
    fn tenant(&self) -> TenantId {
        TenantId::new(format!("tenant-{}", self.index)).unwrap()
    }

    fn handle(&self) -> String {
        let application = ApplicationId::new(self.platform.application).unwrap();
        platform_handle_of(&self.tenant(), &application)
            .as_str()
            .to_owned()
    }

    fn id(&self, context: &str, fact: usize) -> String {
        platform_id(self.platform, &format!("{context}-{fact:02}"))
    }

    fn envelope(&self, context: &str, id: &str, actor: &str) -> EvidenceEnvelope {
        let mut envelope = platform_envelope(self.platform, actor, &key(id), AT);
        envelope.tenant_id = self.tenant();
        envelope.contexts = BTreeSet::from([EvidenceContextRef {
            context_id: ContextId::new(context).unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
        }]);
        envelope
    }

    /// The observation `fact` in `context`; every fifth is adverse.
    fn report(
        &self,
        context: &str,
        fact: usize,
        actor: &str,
        about: &str,
    ) -> EvidenceRecordRequest {
        let id = self.id(context, fact);
        let content = AssessmentContent {
            assessment_id: AssessmentId::new(id.clone()).unwrap(),
            envelope: self.envelope(context, &id, actor),
            subject_handle: MembershipHandle::new(about).unwrap(),
            meaning: AssessmentMeaning::Observation,
            direction: if fact % 5 == 4 {
                AssessmentDirection::Adverse
            } else {
                AssessmentDirection::Favorable
            },
            upstream_fact: UpstreamFactId::new(format!("{id}-fact")).unwrap(),
        };
        let (signature_sha256, content_digest, signature) = signed_by(self.platform, &content);
        let wire = AssessmentWire {
            schema_version: ASSESSMENT_SCHEMA.to_owned(),
            content,
            signature_sha256,
            content_digest,
        };
        submission(SubmittedEvidenceRecord::Assessment { wire }, signature)
    }

    /// The platform's block of the target, a record no opinion reads.
    fn block(&self, context: &str) -> EvidenceRecordRequest {
        let id = self.id(context, 0);
        let mut envelope = self.envelope(context, &id, &self.handle());
        envelope.visibility = VisibilityDefault::Personal;
        envelope.portability = PortabilityDefault::Personal;
        let content = BoundaryActionContent {
            boundary_action_id: BoundaryActionId::new(id).unwrap(),
            envelope,
            target_handle: MembershipHandle::new(self.target.clone()).unwrap(),
            action: BoundaryActionKind::Block,
        };
        let (signature_sha256, content_digest, signature) = signed_by(self.platform, &content);
        let wire = BoundaryActionWire {
            schema_version: BOUNDARY_ACTION_SCHEMA.to_owned(),
            content,
            signature_sha256,
            content_digest,
        };
        submission(SubmittedEvidenceRecord::BoundaryAction { wire }, signature)
    }

    async fn submit(
        &self,
        service: &PersistedService<InMemoryStore>,
        request: EvidenceRecordRequest,
    ) {
        let delivery = crate::evidence_persistence::PersistedRecord::from(request.record.clone())
            .envelope()
            .idempotency_key
            .as_str()
            .to_owned();
        service
            .read_authority()
            .prepare_evidence_record(&self.token, &delivery, request, NOW)
            .unwrap()
            .submit(service.read_authority_handle())
            .await
            .unwrap();
    }

    /// Erases an observation, on its subject's demand.
    async fn erase(
        &self,
        service: &PersistedService<InMemoryStore>,
        context: &str,
        fact: usize,
        erased: &EvidenceRecordRequest,
    ) {
        let delivery = key(&format!("erase-{}", self.id(context, fact)));
        let content = EvidenceLifecycleTransitionContent {
            transition_id: TransitionId::new(platform_id(self.platform, "erase")).unwrap(),
            actor_handle: MembershipHandle::new(self.target.clone()).unwrap(),
            idempotency_key: IdempotencyKey::new(delivery.clone()).unwrap(),
            key_epoch: 1,
            target: EvidenceRecordRef::Assessment(
                AssessmentId::new(self.id(context, fact)).unwrap(),
            ),
            kind: TransitionKind::Erasure,
            predecessor_digest: record_digest(erased),
            justification: None,
            successor: None,
            occurred_at: NOW - 10,
            expires_at: NOW + 1_000,
        };
        let (signature_sha256, content_digest, signature_hex) = signed_by(self.platform, &content);
        let request = EvidenceTransitionRequest {
            transition: EvidenceLifecycleTransitionWire {
                schema_version: EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA.to_owned(),
                content,
                signature_sha256,
                content_digest,
            },
            signature_hex,
            provenance: SubmittedProvenance {
                channel: ProvenanceChannel::ConsumerDeclaration,
                observation_opportunity_id: ObservationOpportunityId::new("opportunity-2").unwrap(),
            },
        };
        service
            .read_authority()
            .prepare_evidence_transition(&self.token, &delivery, request, NOW)
            .unwrap()
            .submit(service.read_authority_handle())
            .await
            .unwrap();
    }
}

const TENANT_CONTEXTS: [&str; 2] = ["context-review", "context-support"];
const RESTRICTED_CONTEXT: &str = "context-restricted";

/// Three tenants of one service, each with different evidence in both [`TENANT_CONTEXTS`]. The
/// second tenant's author is suspended.
async fn tenants_with_evidence(
    config: crate::ServiceConfig,
) -> (
    PersistedService<InMemoryStore>,
    InMemoryStore,
    Vec<OwnTenant>,
) {
    let platforms: [Platform; 3] = [
        ("application-of-tenant-0", 40),
        ("application-of-tenant-1", 41),
        ("application-of-tenant-2", 42),
    ]
    .map(|(application, seed)| Platform { application, seed });
    let mut authority = initial_management_authority();
    let template = authority.approved_packages[0].clone();
    authority.approved_packages.clear();
    for (index, platform) in platforms.iter().enumerate() {
        let mut package = template.clone();
        let tenant = TenantId::new(format!("tenant-{index}")).unwrap();
        package.tenant_template.tenant = tenant.clone();
        package.application_template.owning_tenant = tenant.clone();
        package.application_template.application =
            ApplicationId::new(platform.application).unwrap();
        let credential = format!("credential-{index}");
        package.application_template.credential_references = BTreeSet::from([
            ratahq_tenancy::domain::CredentialReference::new(credential.clone()).unwrap(),
        ]);
        package.registration.client_id = format!("client-{index}");
        package.registration.key_id = format!("key-{index}");
        package.registration.verifying_key = signing_key(platform.seed).verifying_key().to_bytes();
        package.registration.workload_id = format!("workload-{index}");
        package.registration.application_id = platform.application.to_owned();
        package.registration.tenant_id = tenant.as_str().to_owned();
        package.registration.credential_reference = credential;
        package.grant.client_id = package.registration.client_id.clone();
        package.grant.workload_id = package.registration.workload_id.clone();
        package.grant.application_id = platform.application.to_owned();
        package.grant.tenant_id = tenant.as_str().to_owned();
        authority.approved_packages.push(package);
    }
    let store = InMemoryStore::new();
    let mut service = PersistedService::start(config, store.clone())
        .await
        .unwrap();
    service
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            ratahq_tenancy::domain::UnixSeconds(NOW),
        )
        .await
        .unwrap();
    service
        .commit(|owner| owner.install_initial_management_authority(authority))
        .await
        .unwrap();
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
    )
    .await;
    set_clock(&mut service);
    let mut tenants = Vec::new();
    for (index, platform) in platforms.into_iter().enumerate() {
        let tenant = TenantId::new(format!("tenant-{index}")).unwrap();
        service
            .onboard_workload(
                &manager,
                ManagementOnboardingCommand {
                    idempotency_key: key(&format!("onboard-{index}")),
                    created_at_unix_seconds: NOW,
                    application_id: platform.application.to_owned(),
                },
                NOW,
            )
            .await
            .unwrap();
        let token = token(
            &mut service,
            &format!("client-{index}"),
            &format!("key-{index}"),
            platform.seed,
        )
        .await;
        let mut members = Vec::new();
        for role in ["author", "target"] {
            members.push(
                service
                    .commit(|owner| {
                        owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                            application: platform.application.to_owned(),
                            tenant: tenant.as_str().to_owned(),
                            subject: format!("{role}-{index}"),
                            participation_epoch: format!("epoch-{role}-{index}"),
                            account_user: format!("user-{role}-{index}"),
                        })
                    })
                    .await
                    .unwrap(),
            );
        }
        let [author, target] = [&members[0], &members[1]];
        service
            .register_owner_presentation_grant(
                &token,
                RegisterOwnerPresentationGrantCommand {
                    idempotency_key: key(&format!("grant-{index}")),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: format!("{GRANT}-{index}"),
                    subject: target.handle.clone(),
                    purpose: ContributionPurpose::StandingEvidence,
                    recipient: RECIPIENT.to_owned(),
                    period: ContributionPeriod {
                        starts_at_unix_seconds: GRANT_PERIOD.0,
                        ends_at_unix_seconds: GRANT_PERIOD.1,
                    },
                    expected_consent_revision: 0,
                },
                NOW,
            )
            .await
            .unwrap();
        let own = OwnTenant {
            index,
            platform,
            token,
            author: author.handle.clone(),
            author_membership: author.membership.clone(),
            target: target.handle.clone(),
        };
        let handle = own.handle();
        for (context_index, context) in TENANT_CONTEXTS.into_iter().enumerate() {
            // The platform vouches for the author; both report on the target.
            let platform_reports = 8 + index;
            for fact in 0..(platform_reports + 6 + context_index) {
                let (actor, about) = if fact == 0 {
                    (&handle, &own.author)
                } else if fact <= platform_reports {
                    (&handle, &own.target)
                } else {
                    (&own.author, &own.target)
                };
                own.submit(&service, own.report(context, fact, actor, about))
                    .await;
            }
        }
        if index == 1 {
            service
                .commit(|owner| {
                    owner.transition_identity_membership(
                        MANAGEMENT_CLIENT,
                        &author.membership,
                        ratahq_identity::MembershipTransition::Suspend,
                        "several-tenants-test",
                    )
                })
                .await
                .unwrap();
        }
        tenants.push(own);
    }
    (service, store, tenants)
}

/// Every view of every tenant's target, in both contexts, in one no evidence is about and in one
/// that at most holds records no opinion reads.
async fn opinions_of(
    service: &PersistedService<InMemoryStore>,
    tenants: &[OwnTenant],
) -> Vec<Result<TrustOpinionAnswer, String>> {
    let mut answers = Vec::new();
    for context in [
        TENANT_CONTEXTS[0],
        "context-unknown",
        RESTRICTED_CONTEXT,
        TENANT_CONTEXTS[1],
    ] {
        for (index, tenant) in tenants.iter().enumerate() {
            for viewer in [None, Some(tenant.author.clone())] {
                let request = TrustOpinionRequest {
                    subject: tenant.target.clone(),
                    context_id: ContextId::new(context).unwrap(),
                    view: if viewer.is_some() {
                        TrustOpinionView::Personal
                    } else {
                        TrustOpinionView::Community
                    },
                    viewer,
                    sources: Vec::new(),
                    owner_presentation_grant_id: format!("{GRANT}-{index}"),
                    purpose: ContributionPurpose::StandingEvidence,
                    recipient: RECIPIENT.to_owned(),
                    period: ContributionPeriod {
                        starts_at_unix_seconds: GRANT_PERIOD.0,
                        ends_at_unix_seconds: GRANT_PERIOD.1,
                    },
                    explain: true,
                };
                let authority = service.read_authority();
                answers.push(
                    match authority.prepare_trust_opinion(&tenant.token, request, NOW) {
                        Ok(prepared) => authority
                            .finalize_trust_opinion(prepared.fetch().await, NOW)
                            .map_err(|error| error.to_string()),
                        Err(error) => Err(error.to_string()),
                    },
                );
            }
        }
    }
    answers
}

fn tenants_config(entries: usize) -> crate::ServiceConfig {
    let mut config = config_with(master_only(master(53)), Vec::new());
    config.contextual_evidence.trust_area_cache_entries = Some(entries);
    config
}

/// What the cache holds never changes an opinion: three tenants get the same answers from an
/// empty cache, from a full one, and from one too small for their areas.
#[tokio::test]
async fn several_tenants_get_equal_opinions_cold_cached_and_after_eviction() {
    let config = tenants_config;
    let (service, store, tenants) = tenants_with_evidence(config(2)).await;
    let cold = opinions_of(&service, &tenants).await;
    let numbers = cold
        .iter()
        .filter(|answer| {
            answer
                .as_ref()
                .is_ok_and(|answer| answer.distinct_dependencies.is_some_and(|count| count > 0))
        })
        .count();
    assert!(numbers >= 6, "{cold:#?}");
    assert_ne!(cold[0], cold[2], "each tenant has its own evidence");
    assert_eq!(opinions_of(&service, &tenants).await, cold, "evicted");
    drop(service);

    let mut service = PersistedService::start(config(8), store).await.unwrap();
    set_clock(&mut service);
    assert_eq!(opinions_of(&service, &tenants).await, cold, "restarted");
    let kept = || service.read_authority().trust_area_keys();
    let areas = kept();
    assert_eq!(
        areas.len(),
        6,
        "one area per tenant and context with evidence"
    );
    assert_eq!(opinions_of(&service, &tenants).await, cold, "cached");
    assert_eq!(kept(), areas);
}

/// The answers without the journal position they were read at.
fn numbers_of(answers: &[Result<TrustOpinionAnswer, String>]) -> Vec<Result<Value, String>> {
    let numbers = |answer: &TrustOpinionAnswer| {
        let mut answer = serde_json::to_value(answer).unwrap();
        answer.as_object_mut().unwrap().remove("lineage");
        answer
    };
    answers
        .iter()
        .map(|answer| answer.as_ref().map(numbers).map_err(String::clone))
        .collect()
}

/// One tenant's write, departure or erasure changes that tenant's opinions at once and nobody
/// else's, whatever was cached before: a service that just started gives the same answers.
#[tokio::test]
async fn cached_opinions_follow_a_write_a_departure_and_an_erasure() {
    let (mut service, store, tenants) = tenants_with_evidence(tenants_config(8)).await;
    let [review, support] = TENANT_CONTEXTS;
    let per_context = tenants.len() * 2;
    let of_tenant = |answers: &[Result<TrustOpinionAnswer, String>], index: usize| {
        answers
            .chunks(per_context)
            .flat_map(|context| context[index * 2..index * 2 + 2].to_vec())
            .collect::<Vec<_>>()
    };
    let mut before = opinions_of(&service, &tenants).await;
    for (step, changed) in [
        ("write", Some(0)),
        ("departure", Some(2)),
        ("erasure", Some(0)),
        ("restricted", None),
    ] {
        let [first, _, last] = &tenants[..] else {
            unreachable!()
        };
        match step {
            "write" => {
                let report = first.report(review, 90, &first.handle(), &first.target);
                first.submit(&service, report).await;
            }
            "departure" => {
                let left =
                    ratahq_identity::MembershipId::new(last.author_membership.clone()).unwrap();
                let stage = ratahq_identity::DepartureStage::Closed;
                let applied = service.commit(|owner| owner.reapply_departure(&left, stage));
                assert!(applied.await.unwrap());
            }
            "erasure" => {
                let erased = first.report(support, 3, &first.handle(), &first.target);
                first.erase(&service, support, 3, &erased).await;
            }
            _ => {
                for tenant in &tenants {
                    let block = tenant.block(RESTRICTED_CONTEXT);
                    tenant.submit(&service, block).await;
                }
            }
        }
        let after = opinions_of(&service, &tenants).await;
        for index in 0..tenants.len() {
            let same =
                numbers_of(&of_tenant(&after, index)) == numbers_of(&of_tenant(&before, index));
            assert_eq!(same, changed != Some(index), "{step}: tenant {index}");
        }
        assert_eq!(
            opinions_of(&service, &tenants).await,
            after,
            "{step}: cached"
        );
        let mut fresh = PersistedService::start(tenants_config(1), store.clone())
            .await
            .unwrap();
        set_clock(&mut fresh);
        assert_eq!(opinions_of(&fresh, &tenants).await, after, "{step}: fresh");
        before = after;
    }
    // Records that no opinion reads change no answer, and their area is not kept.
    let kept = service.read_authority().trust_area_keys();
    assert!(!kept.is_empty());
    assert!(!format!("{kept:?}").contains(RESTRICTED_CONTEXT));
}
