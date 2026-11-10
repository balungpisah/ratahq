//! Every row of the mapping table, the member/control rule and the identifier rule, over
//! hand-built cut records.
#![allow(clippy::unwrap_used)]

use ratahq_engine::trust::signal::{
    EvidenceAtom, EvidenceClass, JudgementOutcome, MemberControl, Polarity,
};
use ratahq_tenancy::domain::ApplicationId;

use super::*;
use crate::{
    context_contracts::ContextId,
    evidence_contracts::{
        AssessmentDirection, AssessmentMeaning, LifecycleStatus, ResolutionBearing,
    },
    evidence_persistence::{ContinuityDisposition, DerivationLedgerRecord, PersistedRecord},
    trust_opinion::tests_support::cut::*,
};

const T: u64 = 1_000;
const CUTOFF: u64 = 10_000;

fn active(stored: PersistedRecord) -> DerivationLedgerRecord {
    record(stored, LifecycleStatus::Active, T)
}

fn with_status(stored: PersistedRecord, status: LifecycleStatus) -> DerivationLedgerRecord {
    record(stored, status, T)
}

fn map(records: &[DerivationLedgerRecord]) -> MappedArea {
    map_with(records, Some(&established(&[1, 2, 3, 4, 5, 6])), &[])
}

fn map_with(
    records: &[DerivationLedgerRecord],
    roster: Option<&CanonicalContinuityRosterWire>,
    anchors: &[MembershipHandle],
) -> MappedArea {
    map_area(
        records,
        roster,
        &ApplicationId::new(APP).unwrap(),
        &ContextId::new(CONTEXT).unwrap(),
        anchors.iter(),
        CUTOFF,
    )
    .unwrap()
}

fn id(n: u8) -> ratahq_engine::SubjectId {
    engine_member_id(&handle(n)).unwrap()
}

fn only_atom(area: &MappedArea) -> &EvidenceAtom {
    assert_eq!(area.evidence.atoms.len(), 1, "{:?}", area.evidence.atoms);
    &area.evidence.atoms[0]
}

#[test]
fn an_unresolved_observation_is_activity_attested_from_actor_to_subject() {
    let area = map(&[active(observation(
        "a1",
        1,
        2,
        AssessmentDirection::Favorable,
        900,
    ))]);
    let atom = only_atom(&area);
    assert_eq!(atom.source, id(1));
    assert_eq!(atom.target, id(2));
    assert_eq!(atom.class, EvidenceClass::ActivityAttested);
    assert_eq!(atom.polarity, Polarity::Favourable);
    assert_eq!(atom.observed_at, 900);
    assert_eq!(atom.area, area.area);
    assert!(area.evidence.judgements.is_empty());
}

#[test]
fn an_adverse_assessment_is_unfavourable() {
    let area = map(&[active(observation(
        "a1",
        1,
        2,
        AssessmentDirection::Adverse,
        900,
    ))]);
    assert_eq!(only_atom(&area).polarity, Polarity::Unfavourable);
}

#[test]
fn a_corroborating_terminal_resolution_verifies_the_outcome_and_records_judgement() {
    let area = map(&[
        active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
        active(outcome("o1", 3, 2, Some("a1"), 950)),
        active(resolution(
            "r1",
            4,
            "a1",
            "o1",
            ResolutionBearing::Corroborates,
            960,
        )),
    ]);
    let atom = only_atom(&area);
    assert_eq!(atom.class, EvidenceClass::OutcomeVerified);
    assert_eq!(area.evidence.judgements.len(), 1);
    let judgement = &area.evidence.judgements[0];
    assert_eq!(judgement.assessor, id(1));
    assert_eq!(judgement.outcome, JudgementOutcome::Corroborated);
    assert_eq!(judgement.dependency, atom.dependency);
    assert_eq!(judgement.area, area.area);
}

#[test]
fn a_contradicting_terminal_resolution_drops_the_atom_and_records_judgement() {
    let area = map(&[
        active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
        active(outcome("o1", 3, 2, Some("a1"), 950)),
        active(resolution(
            "r1",
            4,
            "a1",
            "o1",
            ResolutionBearing::Contradicts,
            960,
        )),
    ]);
    assert!(area.evidence.atoms.is_empty());
    assert_eq!(area.exclusions.contradicted, 1);
    assert_eq!(area.evidence.judgements.len(), 1);
    assert_eq!(area.evidence.judgements[0].assessor, id(1));
    assert_eq!(
        area.evidence.judgements[0].outcome,
        JudgementOutcome::Contradicted
    );
    assert!(
        area.member(&handle(1)).is_some(),
        "the assessor is a member"
    );
}

#[test]
fn inconclusive_ambiguous_late_or_unbound_resolutions_leave_the_observation_attested() {
    let base = || {
        vec![
            active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
            active(outcome("o1", 3, 2, Some("a1"), 950)),
        ]
    };
    let cases: Vec<(&str, Vec<DerivationLedgerRecord>)> = vec![
        ("inconclusive", {
            let mut records = base();
            records.push(active(resolution(
                "r1",
                4,
                "a1",
                "o1",
                ResolutionBearing::Inconclusive,
                960,
            )));
            records
        }),
        ("two resolutions", {
            let mut records = base();
            records.push(active(resolution(
                "r1",
                4,
                "a1",
                "o1",
                ResolutionBearing::Corroborates,
                960,
            )));
            records.push(active(resolution(
                "r2",
                5,
                "a1",
                "o1",
                ResolutionBearing::Corroborates,
                970,
            )));
            records
        }),
        ("occurred at the cutoff", {
            let mut records = base();
            records.push(active(resolution(
                "r1",
                4,
                "a1",
                "o1",
                ResolutionBearing::Corroborates,
                CUTOFF,
            )));
            records
        }),
        ("ingested after the cutoff", {
            let mut records = base();
            records.push(record(
                resolution("r1", 4, "a1", "o1", ResolutionBearing::Corroborates, 960),
                LifecycleStatus::Active,
                CUTOFF + 1,
            ));
            records
        }),
        ("withdrawn resolution", {
            let mut records = base();
            records.push(with_status(
                resolution("r1", 4, "a1", "o1", ResolutionBearing::Corroborates, 960),
                LifecycleStatus::Withdrawn,
            ));
            records
        }),
        ("withdrawn outcome", {
            vec![
                active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
                with_status(
                    outcome("o1", 3, 2, Some("a1"), 950),
                    LifecycleStatus::Withdrawn,
                ),
                active(resolution(
                    "r1",
                    4,
                    "a1",
                    "o1",
                    ResolutionBearing::Corroborates,
                    960,
                )),
            ]
        }),
        ("outcome of another assessment", {
            vec![
                active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
                active(outcome("o1", 3, 2, Some("a9"), 950)),
                active(resolution(
                    "r1",
                    4,
                    "a1",
                    "o1",
                    ResolutionBearing::Corroborates,
                    960,
                )),
            ]
        }),
        ("missing outcome", {
            vec![
                active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
                active(resolution(
                    "r1",
                    4,
                    "a1",
                    "o1",
                    ResolutionBearing::Corroborates,
                    960,
                )),
            ]
        }),
    ];
    for (case, records) in cases {
        let area = map(&records);
        assert_eq!(
            only_atom(&area).class,
            EvidenceClass::ActivityAttested,
            "{case}"
        );
        assert!(area.evidence.judgements.is_empty(), "{case}");
    }
}

#[test]
fn an_outcome_that_names_no_assessment_still_verifies() {
    let area = map(&[
        active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
        active(outcome("o1", 3, 2, None, 950)),
        active(resolution(
            "r1",
            4,
            "a1",
            "o1",
            ResolutionBearing::Corroborates,
            960,
        )),
    ]);
    assert_eq!(only_atom(&area).class, EvidenceClass::OutcomeVerified);
}

#[test]
fn capability_and_willingness_assessments_are_vouches() {
    for meaning in [
        AssessmentMeaning::InferredCapability,
        AssessmentMeaning::CollaborationWillingness,
    ] {
        let area = map(&[active(assessment_in(
            APP,
            CONTEXT,
            Assessed {
                id: "a1",
                actor: handle(1),
                subject: handle(2),
                meaning,
                direction: AssessmentDirection::Adverse,
                fact: "fact-a1",
                occurred_at: 900,
            },
        ))]);
        let atom = only_atom(&area);
        assert_eq!(atom.class, EvidenceClass::Vouch, "{meaning:?}");
        assert_eq!(atom.polarity, Polarity::Unfavourable, "{meaning:?}");
    }
}

#[test]
fn a_portable_claim_is_a_favourable_vouch_and_an_event_a_favourable_interaction() {
    let area = map(&[
        active(portable_claim("c1", 1, 2, 900)),
        active(event("e1", 3, 2, 910)),
    ]);
    assert_eq!(area.evidence.atoms.len(), 2);
    let claim = area
        .evidence
        .atoms
        .iter()
        .find(|atom| atom.source == id(1))
        .unwrap();
    assert_eq!(
        (claim.class, claim.polarity),
        (EvidenceClass::Vouch, Polarity::Favourable)
    );
    let interaction = area
        .evidence
        .atoms
        .iter()
        .find(|atom| atom.source == id(3))
        .unwrap();
    assert_eq!(
        (
            interaction.class,
            interaction.polarity,
            interaction.observed_at
        ),
        (EvidenceClass::Interaction, Polarity::Favourable, 910)
    );
}

#[test]
fn safety_reports_and_boundary_actions_are_counted_and_never_inputs() {
    let area = map(&[
        active(safety_report("s1", 1, 2, 900)),
        active(boundary_action("b1", 1, 2, 900)),
    ]);
    assert!(area.evidence.atoms.is_empty());
    assert!(area.evidence.members.is_empty());
    assert_eq!(area.exclusions.restricted, 2);
}

#[test]
fn disputed_records_are_counted_and_other_inactive_records_are_dropped() {
    let records = vec![
        with_status(
            observation("a1", 1, 2, AssessmentDirection::Favorable, 900),
            LifecycleStatus::Disputed,
        ),
        with_status(portable_claim("c1", 1, 2, 900), LifecycleStatus::Disputed),
        with_status(
            observation("a2", 1, 2, AssessmentDirection::Favorable, 900),
            LifecycleStatus::Corrected,
        ),
        with_status(
            observation("a3", 1, 2, AssessmentDirection::Favorable, 900),
            LifecycleStatus::Withdrawn,
        ),
        with_status(event("e1", 1, 2, 900), LifecycleStatus::Revoked),
        with_status(outcome("o1", 1, 2, None, 900), LifecycleStatus::Disputed),
    ];
    let area = map(&records);
    assert!(area.evidence.atoms.is_empty());
    assert_eq!(area.exclusions.disputed, 2, "outcomes are not inputs");
}

#[test]
fn only_the_requesting_application_and_the_area_context_are_read() {
    let area = map(&[
        active(assessment_in(
            OTHER_APP,
            CONTEXT,
            Assessed {
                id: "a1",
                actor: handle(1),
                subject: handle(2),
                meaning: AssessmentMeaning::Observation,
                direction: AssessmentDirection::Favorable,
                fact: "fact-a1",
                occurred_at: 900,
            },
        )),
        active(assessment_in(
            APP,
            OTHER_CONTEXT,
            Assessed {
                id: "a2",
                actor: handle(1),
                subject: handle(2),
                meaning: AssessmentMeaning::Observation,
                direction: AssessmentDirection::Favorable,
                fact: "fact-a2",
                occurred_at: 900,
            },
        )),
    ]);
    assert!(area.evidence.atoms.is_empty());
    assert!(area.evidence.members.is_empty());
}

#[test]
fn established_members_get_their_control_and_everyone_else_is_unknown() {
    let roster = roster(&[
        (
            handle(1),
            "group-shared",
            ContinuityDisposition::Established,
        ),
        (
            handle(2),
            "group-shared",
            ContinuityDisposition::Established,
        ),
        (handle(3), "group-three", ContinuityDisposition::Established),
        (handle(4), "group-four", ContinuityDisposition::Contested),
    ]);
    let records = vec![
        active(observation("a1", 1, 3, AssessmentDirection::Favorable, 900)),
        active(observation("a2", 2, 4, AssessmentDirection::Favorable, 900)),
        active(observation("a3", 3, 5, AssessmentDirection::Favorable, 900)),
    ];
    let area = map_with(&records, Some(&roster), &[handle(6)]);
    let control = |n: u8| area.member(&handle(n)).unwrap().clone();
    assert_eq!(control(1).budget_class, MemberControl::CommonControl);
    assert_eq!(control(2).budget_class, MemberControl::CommonControl);
    assert_eq!(control(1).budget_key, control(2).budget_key);
    assert_eq!(control(3).budget_class, MemberControl::Independent);
    assert_ne!(control(3).budget_key, control(1).budget_key);
    for unknown in [4, 5, 6] {
        assert_eq!(
            control(unknown).budget_class,
            MemberControl::Unknown,
            "{unknown}"
        );
    }
    assert_ne!(control(5).budget_key, control(6).budget_key);
    assert_eq!(area.evidence.members.len(), 6, "the anchor is a member");
    let without_roster = map_with(&records, None, &[]);
    assert!(
        without_roster
            .evidence
            .members
            .iter()
            .all(|member| member.budget_class == MemberControl::Unknown)
    );
}

#[test]
fn a_shared_group_counts_only_members_of_this_area() {
    let roster = roster(&[
        (
            handle(1),
            "group-shared",
            ContinuityDisposition::Established,
        ),
        (
            handle(9),
            "group-shared",
            ContinuityDisposition::Established,
        ),
        (handle(2), "group-two", ContinuityDisposition::Established),
    ]);
    let area = map_with(
        &[active(observation(
            "a1",
            1,
            2,
            AssessmentDirection::Favorable,
            900,
        ))],
        Some(&roster),
        &[],
    );
    assert_eq!(
        area.member(&handle(1)).unwrap().budget_class,
        MemberControl::Independent
    );
}

#[test]
fn identifiers_map_deterministically_injectively_and_back() {
    let hex = handle(7);
    assert_eq!(engine_member_id(&hex).unwrap().as_str(), hex.as_str());
    let foreign = MembershipHandle::new("operator:actor-1").unwrap();
    let mapped = engine_member_id(&foreign).unwrap();
    assert!(mapped.as_str().starts_with("m-") && mapped.as_str().len() == 66);
    let message = ratahq_canonical::signing_message("ratahq-trust-member/1", ["operator:actor-1"]);
    assert_eq!(
        mapped.as_str(),
        format!("m-{}", ratahq_canonical::sha256_hex(&message))
    );
    assert_ne!(
        mapped,
        engine_member_id(&MembershipHandle::new("operator:actor-2").unwrap()).unwrap()
    );
    assert_eq!(mapped, engine_member_id(&foreign).unwrap());

    let area_id = engine_area_id(&ContextId::new("context:a").unwrap()).unwrap();
    assert!(area_id.as_str().starts_with("a-"));
    assert_ne!(
        area_id,
        engine_area_id(&ContextId::new("context:b").unwrap()).unwrap()
    );

    let same_text_other_kind = map(&[
        active(observation("x", 1, 2, AssessmentDirection::Favorable, 900)),
        active(portable_claim("fact-x", 3, 2, 900)),
    ]);
    let dependencies: Vec<_> = same_text_other_kind
        .evidence
        .atoms
        .iter()
        .map(|atom| atom.dependency.clone())
        .collect();
    assert_eq!(dependencies.len(), 2);
    assert_ne!(
        dependencies[0], dependencies[1],
        "an upstream fact and a portable claim with one id are different facts"
    );

    let area = map(&[active(observation(
        "a1",
        1,
        2,
        AssessmentDirection::Favorable,
        900,
    ))]);
    assert_eq!(area.members.public_handle(&id(1)), Some(&handle(1)));
    assert_eq!(area.members.engine_id(&handle(2)), Some(&id(2)));
}

#[test]
fn copies_of_one_fact_share_one_dependency() {
    let copy = |id: &str, actor: u8| {
        active(assessment_in(
            APP,
            CONTEXT,
            Assessed {
                id,
                actor: handle(actor),
                subject: handle(3),
                meaning: AssessmentMeaning::Observation,
                direction: AssessmentDirection::Favorable,
                fact: "shared-fact",
                occurred_at: 900,
            },
        ))
    };
    let area = map(&[copy("a1", 1), copy("a2", 2)]);
    assert_eq!(area.evidence.atoms.len(), 2);
    assert_eq!(
        area.evidence.atoms[0].dependency,
        area.evidence.atoms[1].dependency
    );
}

#[test]
fn the_mapping_is_canonical_whatever_the_cut_order() {
    let records = vec![
        active(observation("a1", 3, 2, AssessmentDirection::Favorable, 900)),
        active(observation("a2", 1, 2, AssessmentDirection::Adverse, 905)),
        active(event("e1", 2, 1, 910)),
    ];
    let mut reversed = records.clone();
    reversed.reverse();
    let forward = map(&records);
    let backward = map(&reversed);
    assert_eq!(forward.evidence, backward.evidence);
}

#[test]
fn anchors_must_all_be_established() {
    let roster = roster(&[
        (handle(1), "group-1", ContinuityDisposition::Established),
        (handle(2), "group-2", ContinuityDisposition::Insufficient),
    ]);
    assert!(anchors_established(Some(&roster), &[&handle(1)]));
    assert!(!anchors_established(
        Some(&roster),
        &[&handle(1), &handle(2)]
    ));
    assert!(!anchors_established(Some(&roster), &[&handle(3)]));
    assert!(!anchors_established(None, &[&handle(1)]));
}
