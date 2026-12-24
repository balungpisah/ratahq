//! Every row of the mapping table, the verification rule, the member/control rule and the
//! identifier rule, over hand-built cut records.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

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

/// Members 4 and 5 are the verifiers unless a test names others.
const VERIFIERS: [u8; 2] = [4, 5];

fn map(records: &[DerivationLedgerRecord]) -> MappedArea {
    map_with(records, Some(&established(&[1, 2, 3, 4, 5, 6])), &[])
}

fn map_with(
    records: &[DerivationLedgerRecord],
    roster: Option<&CanonicalContinuityRosterWire>,
    anchors: &[MembershipHandle],
) -> MappedArea {
    map_full(records, roster, anchors, &VERIFIERS, &[])
}

fn map_verified_by(records: &[DerivationLedgerRecord], verifiers: &[u8]) -> MappedArea {
    map_full(
        records,
        Some(&established(&[1, 2, 3, 4, 5, 6])),
        &[],
        verifiers,
        &[],
    )
}

fn map_full(
    records: &[DerivationLedgerRecord],
    roster: Option<&CanonicalContinuityRosterWire>,
    anchors: &[MembershipHandle],
    verifiers: &[u8],
    excluded: &[u8],
) -> MappedArea {
    let verifiers: Vec<MembershipHandle> = verifiers.iter().map(|n| handle(*n)).collect();
    let excluded: BTreeSet<MembershipHandle> = excluded.iter().map(|n| handle(*n)).collect();
    map_area(
        records,
        roster,
        &AreaSelection {
            application: &ApplicationId::new(APP).unwrap(),
            context: &ContextId::new(CONTEXT).unwrap(),
            platform: &platform(),
            anchors: anchors.iter().collect(),
            verifiers: verifiers.iter().collect(),
            excluded_sources: &excluded,
            cutoff: CUTOFF,
            serving_time: CUTOFF,
        },
        &[],
    )
    .unwrap()
}

/// An observation of 2 by 1, the outcome 3 recorded for it, and `resolutions` of it as
/// `(id, resolver, bearing)`.
fn resolved(resolutions: &[(&str, u8, ResolutionBearing)]) -> Vec<DerivationLedgerRecord> {
    let mut records = vec![
        active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
        active(outcome("o1", 3, 2, Some("a1"), 950)),
    ];
    for (index, (id, resolver, bearing)) in resolutions.iter().enumerate() {
        records.push(active(resolution(
            id,
            *resolver,
            "a1",
            "o1",
            *bearing,
            960 + index as u64,
        )));
    }
    records
}

fn assert_unverified(area: &MappedArea, case: &str) {
    assert_eq!(
        only_atom(area).class,
        EvidenceClass::ActivityAttested,
        "{case}"
    );
    assert!(area.evidence.judgements.is_empty(), "{case}");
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
fn a_corroborating_verifier_resolution_verifies_the_outcome_and_records_judgement() {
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
fn a_contradicting_verifier_resolution_drops_the_atom_and_records_judgement() {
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
fn inconclusive_late_or_unbound_resolutions_leave_the_observation_attested() {
    let base = || {
        vec![
            active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
            active(outcome("o1", 3, 2, Some("a1"), 950)),
        ]
    };
    let with = |extra: Vec<DerivationLedgerRecord>| {
        let mut records = base();
        records.extend(extra);
        records
    };
    let corroboration = || resolution("r1", 4, "a1", "o1", ResolutionBearing::Corroborates, 960);
    let observed = || active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900));
    let cases: Vec<(&str, Vec<DerivationLedgerRecord>)> = vec![
        (
            "inconclusive",
            with(vec![active(resolution(
                "r1",
                4,
                "a1",
                "o1",
                ResolutionBearing::Inconclusive,
                960,
            ))]),
        ),
        (
            "occurred at the cutoff",
            with(vec![active(resolution(
                "r1",
                4,
                "a1",
                "o1",
                ResolutionBearing::Corroborates,
                CUTOFF,
            ))]),
        ),
        (
            "ingested after the cutoff",
            with(vec![record(
                corroboration(),
                LifecycleStatus::Active,
                CUTOFF + 1,
            )]),
        ),
        (
            "withdrawn resolution",
            with(vec![with_status(
                corroboration(),
                LifecycleStatus::Withdrawn,
            )]),
        ),
        (
            "withdrawn outcome",
            vec![
                observed(),
                with_status(
                    outcome("o1", 3, 2, Some("a1"), 950),
                    LifecycleStatus::Withdrawn,
                ),
                active(corroboration()),
            ],
        ),
        (
            "outcome of another assessment",
            vec![
                observed(),
                active(outcome("o1", 3, 2, Some("a9"), 950)),
                active(corroboration()),
            ],
        ),
        (
            "outcome about another subject",
            vec![
                observed(),
                active(outcome("o1", 3, 6, Some("a1"), 950)),
                active(corroboration()),
            ],
        ),
        (
            "outcome in another context",
            vec![
                observed(),
                active(outcome_in(
                    APP,
                    OTHER_CONTEXT,
                    "o1",
                    (3, 2),
                    Some("a1"),
                    950,
                )),
                active(corroboration()),
            ],
        ),
        (
            "outcome of another application",
            vec![
                observed(),
                active(outcome_in(
                    OTHER_APP,
                    CONTEXT,
                    "o1",
                    (3, 2),
                    Some("a1"),
                    950,
                )),
                active(corroboration()),
            ],
        ),
        ("missing outcome", vec![observed(), active(corroboration())]),
    ];
    for (case, records) in cases {
        assert_unverified(&map(&records), case);
    }
}

#[test]
fn verifiers_who_agree_verify_once() {
    let area = map(&resolved(&[
        ("r1", 4, ResolutionBearing::Corroborates),
        ("r2", 5, ResolutionBearing::Corroborates),
    ]));
    assert_eq!(only_atom(&area).class, EvidenceClass::OutcomeVerified);
    assert_eq!(area.evidence.judgements.len(), 1);
}

#[test]
fn verifiers_who_disagree_leave_the_observation_contested() {
    let area = map(&resolved(&[
        ("r1", 4, ResolutionBearing::Corroborates),
        ("r2", 5, ResolutionBearing::Contradicts),
    ]));
    assert_unverified(&area, "mixed bearings");
    assert_eq!(area.exclusions.verification_contested, 1);
    assert_eq!(area.exclusions.contradicted, 0);
    let inconclusive_beside = map(&resolved(&[
        ("r1", 4, ResolutionBearing::Corroborates),
        ("r2", 5, ResolutionBearing::Inconclusive),
    ]));
    assert_eq!(
        only_atom(&inconclusive_beside).class,
        EvidenceClass::OutcomeVerified,
        "an inconclusive resolution is ignored"
    );
}

/// The assessed member cannot refute an honest report about itself: neither as an ordinary
/// account nor when the release names it a verifier.
#[test]
fn the_assessed_member_contradicting_has_no_effect() {
    for verifiers in [&VERIFIERS[..], &[2, 4, 5][..]] {
        let area = map_verified_by(
            &resolved(&[("r1", 2, ResolutionBearing::Contradicts)]),
            verifiers,
        );
        assert_unverified(&area, &format!("verifiers {verifiers:?}"));
        assert_eq!(area.exclusions.contradicted, 0);
    }
    let author = map_verified_by(
        &resolved(&[("r1", 1, ResolutionBearing::Corroborates)]),
        &[1, 4],
    );
    assert_unverified(&author, "the author verifying its own report");
    // Without a roster entry the subject shares no control group, so only the identity rule
    // keeps it from refuting the report.
    let unrostered = map_full(
        &resolved(&[("r1", 2, ResolutionBearing::Contradicts)]),
        Some(&established(&[1, 3, 4, 5])),
        &[],
        &[2, 4, 5],
        &[],
    );
    assert_unverified(&unrostered, "an unrostered subject named a verifier");
    let unrostered_author = map_full(
        &resolved(&[("r1", 1, ResolutionBearing::Corroborates)]),
        Some(&established(&[2, 3, 4, 5])),
        &[],
        &[1, 4],
        &[],
    );
    assert_unverified(&unrostered_author, "an unrostered author named a verifier");
}

/// Extra accounts cannot mint verified judgements for an ally.
#[test]
fn a_non_verifier_corroborating_gives_no_judgement_credit() {
    let area = map_verified_by(
        &resolved(&[("r1", 5, ResolutionBearing::Corroborates)]),
        &[4],
    );
    assert_unverified(&area, "resolution by a non-verifier");
    assert_eq!(area.exclusions.resolution_not_by_verifier, 1);
}

#[test]
fn an_opposite_resolution_by_a_non_verifier_does_not_undo_a_verifier() {
    let area = map_verified_by(
        &resolved(&[
            ("r1", 4, ResolutionBearing::Corroborates),
            ("r2", 5, ResolutionBearing::Contradicts),
        ]),
        &[4],
    );
    assert_eq!(only_atom(&area).class, EvidenceClass::OutcomeVerified);
    assert_eq!(area.evidence.judgements.len(), 1);
    assert_eq!(
        area.evidence.judgements[0].outcome,
        JudgementOutcome::Corroborated
    );
    assert_eq!(area.exclusions.resolution_not_by_verifier, 1);
    assert_eq!(area.exclusions.verification_contested, 0);
}

#[test]
fn a_verifier_sharing_control_with_the_author_or_subject_does_not_count() {
    let shared = |partner: u8| {
        let mut entries: Vec<(MembershipHandle, String, ContinuityDisposition)> = [1, 2, 3, 4, 5]
            .iter()
            .map(|n| {
                (
                    handle(*n),
                    format!("control-{n}"),
                    ContinuityDisposition::Established,
                )
            })
            .collect();
        entries[3].1 = format!("control-{partner}");
        entries
    };
    for partner in [1, 2] {
        let entries = shared(partner);
        let roster = roster(
            &entries
                .iter()
                .map(|(handle, group, disposition)| (handle.clone(), group.as_str(), *disposition))
                .collect::<Vec<_>>(),
        );
        let area = map_full(
            &resolved(&[("r1", 4, ResolutionBearing::Contradicts)]),
            Some(&roster),
            &[],
            &[4],
            &[],
        );
        assert_unverified(&area, &format!("verifier shares control with {partner}"));
    }
}

#[test]
fn records_of_a_source_that_is_not_admitted_are_left_out_and_counted() {
    let records = vec![
        active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
        active(portable_claim("c1", 3, 2, 900)),
        active(event("e1", 3, 2, 910)),
    ];
    let area = map_full(
        &records,
        Some(&established(&[1, 2, 3])),
        &[],
        &VERIFIERS,
        &[3],
    );
    assert_eq!(only_atom(&area).source, id(1));
    assert_eq!(area.exclusions.source_not_admitted, 2);
    assert!(
        area.member(&handle(3)).is_none(),
        "a departed source is not a member"
    );
    assert_eq!(indexed_sources(&records), Some(vec![handle(1), handle(3)]));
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

/// The authors the index lists for the test's area; `None` when the area has no evidence.
fn indexed_sources(records: &[DerivationLedgerRecord]) -> Option<Vec<MembershipHandle>> {
    AreaIndex::of(records)
        .sources(
            &ApplicationId::new(APP).unwrap(),
            &ContextId::new(CONTEXT).unwrap(),
        )
        .map(|sources| sources.to_vec())
}

#[test]
fn safety_reports_and_boundary_actions_are_counted_and_never_inputs() {
    let records = [
        active(safety_report("s1", 1, 2, 900)),
        active(boundary_action("b1", 1, 2, 900)),
    ];
    let area = map(&records);
    assert!(area.evidence.atoms.is_empty());
    assert!(area.evidence.members.is_empty());
    assert_eq!(area.exclusions.restricted, 2);
    assert!(indexed_sources(&records).is_none(), "no area with evidence");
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
    assert_eq!(
        area.exclusions.disputed_about(&handle(2)),
        2,
        "outcomes are not inputs"
    );
    assert_eq!(
        indexed_sources(&records),
        Some(Vec::new()),
        "an answer counts the disputed records, so the area is computed over them"
    );
}

#[test]
fn disputed_records_are_counted_against_their_own_subject() {
    let records = vec![
        with_status(
            observation("a1", 1, 2, AssessmentDirection::Favorable, 900),
            LifecycleStatus::Disputed,
        ),
        with_status(portable_claim("c1", 1, 3, 900), LifecycleStatus::Disputed),
        with_status(event("e1", 4, 3, 900), LifecycleStatus::Disputed),
    ];
    let area = map(&records);
    assert_eq!(area.exclusions.disputed_about(&handle(2)), 1);
    assert_eq!(area.exclusions.disputed_about(&handle(3)), 2);
    assert_eq!(area.exclusions.disputed_about(&handle(1)), 0);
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
fn roster_entries_decide_control_and_members_without_one_are_provisional() {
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
    assert_eq!(
        control(4).budget_class,
        MemberControl::Unknown,
        "an entry that declares a disposition other than established"
    );
    assert_eq!(
        control(4).budget_key.as_str(),
        mapped_key("u", "ratahq-trust-unknown-control/1", &handle(4))
    );
    for unrostered in [5, 6] {
        assert_eq!(
            control(unrostered).budget_class,
            MemberControl::Provisional,
            "{unrostered} has no roster entry"
        );
        assert_eq!(
            control(unrostered).budget_key.as_str(),
            mapped_key("n", "ratahq-trust-provisional/1", &handle(unrostered))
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
            .all(|member| member.budget_class == MemberControl::Provisional)
    );
}

fn mapped_key(prefix: &str, domain: &str, handle: &MembershipHandle) -> String {
    format!(
        "{prefix}-{}",
        ratahq_canonical::sha256_hex(&ratahq_canonical::signing_message(
            domain,
            [handle.as_str()]
        ))
    )
}

/// The whole engine input for members without a roster entry, written out by hand: every
/// field of every member, atom and judgement.
#[test]
fn a_member_without_a_roster_entry_is_a_provisional_source_with_its_own_budget() {
    use ratahq_engine::trust::signal::{AreaEvidence, BudgetKey, Dependency, Member};
    // 1 is established; 2 and 3 have no entry; 4 is declared contested.
    let roster = roster(&[
        (handle(1), "group-one", ContinuityDisposition::Established),
        (handle(4), "group-four", ContinuityDisposition::Contested),
    ]);
    let records = vec![
        active(observation("a1", 2, 3, AssessmentDirection::Favorable, 900)),
        active(portable_claim("c1", 3, 1, 901)),
        active(observation("a2", 4, 1, AssessmentDirection::Favorable, 902)),
        active(observation("a3", 1, 2, AssessmentDirection::Adverse, 903)),
    ];
    let area = map_with(&records, Some(&roster), &[]);
    let member = |n: u8, key: String, class: MemberControl| Member {
        id: id(n),
        budget_key: BudgetKey::new(key).unwrap(),
        budget_class: class,
    };
    let mut members = vec![
        member(
            1,
            format!(
                "b-{}",
                ratahq_canonical::sha256_hex(&ratahq_canonical::signing_message(
                    "ratahq-trust-budget/1",
                    ["group-one"]
                ))
            ),
            MemberControl::Independent,
        ),
        member(
            2,
            mapped_key("n", "ratahq-trust-provisional/1", &handle(2)),
            MemberControl::Provisional,
        ),
        member(
            3,
            mapped_key("n", "ratahq-trust-provisional/1", &handle(3)),
            MemberControl::Provisional,
        ),
        member(
            4,
            mapped_key("u", "ratahq-trust-unknown-control/1", &handle(4)),
            MemberControl::Unknown,
        ),
    ];
    members.sort_by(|left, right| left.id.cmp(&right.id));
    let dependency = |kind: &str, id: &str| {
        Dependency::new(format!(
            "d-{}",
            ratahq_canonical::sha256_hex(&ratahq_canonical::signing_message(
                "ratahq-trust-dependency/1",
                [kind, &format!("{APP}:{id}")]
            ))
        ))
        .unwrap()
    };
    let atom = |(source, target): (u8, u8),
                polarity: Polarity,
                class: EvidenceClass,
                dependency: Dependency,
                observed_at: u64| EvidenceAtom {
        source: id(source),
        target: id(target),
        area: engine_area_id(&ContextId::new(CONTEXT).unwrap()).unwrap(),
        polarity,
        class,
        dependency,
        observed_at,
    };
    let mut atoms = vec![
        atom(
            (2, 3),
            Polarity::Favourable,
            EvidenceClass::ActivityAttested,
            dependency("upstream-fact", "fact-a1"),
            900,
        ),
        atom(
            (3, 1),
            Polarity::Favourable,
            EvidenceClass::Vouch,
            dependency("portable-claim", "c1"),
            901,
        ),
        atom(
            (4, 1),
            Polarity::Favourable,
            EvidenceClass::ActivityAttested,
            dependency("upstream-fact", "fact-a2"),
            902,
        ),
        atom(
            (1, 2),
            Polarity::Unfavourable,
            EvidenceClass::ActivityAttested,
            dependency("upstream-fact", "fact-a3"),
            903,
        ),
    ];
    atoms.sort_by(|left, right| {
        (&left.source, &left.target, &left.dependency).cmp(&(
            &right.source,
            &right.target,
            &right.dependency,
        ))
    });
    assert_eq!(
        area.evidence,
        AreaEvidence {
            members,
            atoms,
            endorsements: Vec::new(),
            judgements: Vec::new(),
        }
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
fn anchors_and_verifiers_must_all_be_established() {
    let roster = roster(&[
        (handle(1), "group-1", ContinuityDisposition::Established),
        (handle(2), "group-2", ContinuityDisposition::Insufficient),
    ]);
    assert!(all_established(Some(&roster), &[&handle(1)]));
    assert!(!all_established(Some(&roster), &[&handle(1), &handle(2)]));
    assert!(!all_established(Some(&roster), &[&handle(3)]));
    assert!(!all_established(None, &[&handle(1)]));
    assert!(!all_established(Some(&roster), &[&handle(1), &handle(1)]));
    assert!(declares_unknown_control(Some(&roster), &handle(2)));
    assert!(!declares_unknown_control(Some(&roster), &handle(1)));
    assert!(
        !declares_unknown_control(Some(&roster), &handle(3)),
        "a handle without an entry is provisional, not of declared unknown control"
    );
    assert!(!declares_unknown_control(None, &handle(1)));
}

// The platform handle (module docs; design §4).

fn envelope_mut(record: &mut PersistedRecord) -> &mut crate::evidence_contracts::EvidenceEnvelope {
    match record {
        PersistedRecord::Assessment { wire } => &mut wire.content.envelope,
        PersistedRecord::Outcome { wire } => &mut wire.content.envelope,
        PersistedRecord::Resolution { wire } => &mut wire.content.envelope,
        PersistedRecord::Event { wire } => &mut wire.content.envelope,
        PersistedRecord::PortableClaim { wire } => &mut wire.content.envelope,
        PersistedRecord::SafetyReport { wire } => &mut wire.content.envelope,
        PersistedRecord::BoundaryAction { wire } => &mut wire.content.envelope,
    }
}

fn by_platform(mut record: PersistedRecord) -> PersistedRecord {
    envelope_mut(&mut record).actor_handle = platform();
    record
}

fn platform_observation(id: &str, subject: u8, direction: AssessmentDirection) -> PersistedRecord {
    assessment_in(
        APP,
        CONTEXT,
        Assessed {
            id,
            actor: platform(),
            subject: handle(subject),
            meaning: AssessmentMeaning::Observation,
            direction,
            fact: &format!("fact-{id}"),
            occurred_at: 900,
        },
    )
}

#[test]
fn a_platform_observation_is_outcome_verified_without_a_resolution_or_judgement() {
    let area = map(&[active(platform_observation(
        "p1",
        2,
        AssessmentDirection::Favorable,
    ))]);
    let atom = only_atom(&area);
    assert_eq!(atom.source, engine_member_id(&platform()).unwrap());
    assert_eq!(atom.target, id(2));
    assert_eq!(atom.class, EvidenceClass::OutcomeVerified);
    assert!(area.evidence.judgements.is_empty());
    assert_eq!(area.exclusions.source_not_admitted, 0);
}

#[test]
fn the_platform_is_an_independent_member_with_its_own_budget_key_outside_the_roster() {
    // No roster at all: every member is provisional except the platform.
    let area = map_with(
        &[active(platform_observation(
            "p1",
            2,
            AssessmentDirection::Favorable,
        ))],
        None,
        &[],
    );
    let platform_member = area.member(&platform()).unwrap();
    assert_eq!(platform_member.budget_class, MemberControl::Independent);
    let expected_key = format!(
        "p-{}",
        ratahq_canonical::sha256_hex(&ratahq_canonical::signing_message(
            "ratahq-trust-platform-budget/1",
            [APP]
        ))
    );
    assert_eq!(platform_member.budget_key.as_str(), expected_key);
    assert_eq!(
        area.member(&handle(2)).unwrap().budget_class,
        MemberControl::Provisional
    );
    // Its budget key is never a roster group's, so it never shares control with a member.
    let area = map(&[
        active(platform_observation(
            "p1",
            2,
            AssessmentDirection::Favorable,
        )),
        active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
    ]);
    let keys: BTreeSet<&str> = area
        .evidence
        .members
        .iter()
        .map(|member| member.budget_key.as_str())
        .collect();
    assert_eq!(keys.len(), area.evidence.members.len());
}

#[test]
fn a_record_about_the_platform_is_never_an_input() {
    let area = map(&[active(assessment_in(
        APP,
        CONTEXT,
        Assessed {
            id: "about-platform",
            actor: handle(1),
            subject: platform(),
            meaning: AssessmentMeaning::InferredCapability,
            direction: AssessmentDirection::Favorable,
            fact: "fact-about-platform",
            occurred_at: 900,
        },
    ))]);
    assert!(area.evidence.atoms.is_empty());
    assert_eq!(area.exclusions.platform_as_subject, 1);
    assert!(area.member(&platform()).is_none());
}

#[test]
fn the_platform_as_verifier_counts_its_resolution_of_a_members_observation() {
    let resolved = |resolver: PersistedRecord| {
        let records = [
            active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
            active(by_platform(outcome("o1", 3, 2, Some("a1"), 950))),
            active(resolver),
        ];
        let platform = platform();
        map_area(
            &records,
            Some(&established(&[1, 2, 3])),
            &AreaSelection {
                application: &ApplicationId::new(APP).unwrap(),
                context: &ContextId::new(CONTEXT).unwrap(),
                platform: &platform,
                anchors: vec![&platform],
                verifiers: BTreeSet::from([&platform]),
                excluded_sources: &BTreeSet::new(),
                cutoff: CUTOFF,
                serving_time: CUTOFF,
            },
            &[],
        )
        .unwrap()
    };
    let area = resolved(by_platform(resolution(
        "r1",
        4,
        "a1",
        "o1",
        ResolutionBearing::Corroborates,
        960,
    )));
    assert_eq!(only_atom(&area).class, EvidenceClass::OutcomeVerified);
    assert_eq!(area.evidence.judgements.len(), 1);
    assert_eq!(area.evidence.judgements[0].assessor, id(1));

    // A member's resolution is not the platform's: under the defaults it does not count.
    let area = resolved(resolution(
        "r1",
        4,
        "a1",
        "o1",
        ResolutionBearing::Corroborates,
        960,
    ));
    assert_unverified(&area, "a member is not a default verifier");
    assert_eq!(area.exclusions.resolution_not_by_verifier, 1);
    assert!(
        area.member(&platform()).is_some(),
        "the anchor is a member even without evidence"
    );
}

// Expiry (module docs): a record counts while serving time < `expires_at`.

const EXPIRES: u64 = 5_000;

/// Whether a record expiring at `EXPIRES` counts, just before, exactly at and just after it.
const MOMENTS: [(u64, bool); 3] = [(EXPIRES - 1, true), (EXPIRES, false), (EXPIRES + 1, false)];

fn expiring(mut record: PersistedRecord) -> PersistedRecord {
    envelope_mut(&mut record).expires_at = EXPIRES;
    record
}

/// `records` mapped for `serving_time` inside a bucket that ends at `CUTOFF`, with the member 7
/// of the other application as the borrowed source of member 2.
fn map_at(records: &[DerivationLedgerRecord], serving_time: u64) -> MappedArea {
    let (anchor, verifier) = (platform(), handle(4));
    map_area(
        records,
        Some(&established(&[1, 2, 3, 4, 5, 6])),
        &AreaSelection {
            application: &ApplicationId::new(APP).unwrap(),
            context: &ContextId::new(CONTEXT).unwrap(),
            platform: &anchor,
            anchors: vec![&anchor],
            verifiers: BTreeSet::from([&verifier]),
            excluded_sources: &BTreeSet::new(),
            cutoff: CUTOFF,
            serving_time,
        },
        &[CrossAppSource {
            application: ApplicationId::new(OTHER_APP).unwrap(),
            source_subject: handle(7),
            local_subject: handle(2),
            excluded_sources: BTreeSet::new(),
        }],
    )
    .unwrap()
}

#[test]
fn a_record_of_every_counting_kind_counts_until_exactly_its_expiry() {
    let assessed = |application: &str, id: &str, subject: u8, meaning: AssessmentMeaning| {
        assessment_in(
            application,
            CONTEXT,
            Assessed {
                id,
                actor: handle(1),
                subject: handle(subject),
                meaning,
                direction: AssessmentDirection::Favorable,
                fact: &format!("fact-{id}"),
                occurred_at: 900,
            },
        )
    };
    let endorsement = assessed(APP, "endorse", 2, AssessmentMeaning::JudgementEndorsement);
    let borrowed = assessed(OTHER_APP, "borrowed", 7, AssessmentMeaning::Observation);
    // (kind, record, atoms and endorsements it gives while it counts)
    let cases = [
        (
            "observation",
            observation("a1", 1, 2, AssessmentDirection::Favorable, 900),
            (1, 0),
        ),
        (
            "adverse observation",
            observation("a2", 1, 2, AssessmentDirection::Adverse, 900),
            (1, 0),
        ),
        ("portable claim", portable_claim("c1", 1, 2, 900), (1, 0)),
        ("event", event("e1", 1, 2, 900), (1, 0)),
        (
            "platform attestation",
            platform_observation("p1", 2, AssessmentDirection::Favorable),
            (1, 0),
        ),
        ("referral endorsement", endorsement, (0, 1)),
        ("borrowed evidence and its bridge", borrowed, (2, 0)),
    ];
    for (kind, stored, expected) in cases {
        for (now, counts) in MOMENTS {
            let area = map_at(&[active(expiring(stored.clone()))], now);
            let given = (area.evidence.atoms.len(), area.evidence.endorsements.len());
            let expected = if counts { expected } else { (0, 0) };
            assert_eq!(given, expected, "{kind} at {now}");
        }
    }
}

#[test]
fn an_expired_dispute_target_is_neither_evidence_nor_counted_as_disputed() {
    let disputed = with_status(
        expiring(observation("a1", 1, 2, AssessmentDirection::Adverse, 900)),
        LifecycleStatus::Disputed,
    );
    for (now, counts) in MOMENTS {
        let area = map_at(std::slice::from_ref(&disputed), now);
        assert!(area.evidence.atoms.is_empty());
        assert_eq!(
            area.exclusions.disputed_about(&handle(2)),
            usize::from(counts),
            "at {now}"
        );
    }
}

/// Verification lasts as long as the resolution and the outcome it rests on.
#[test]
fn an_expired_resolution_or_outcome_stops_verifying() {
    for expired in ["resolution", "outcome"] {
        for bearing in [
            ResolutionBearing::Corroborates,
            ResolutionBearing::Contradicts,
        ] {
            let of = |kind: &str, record: PersistedRecord| {
                active(if kind == expired {
                    expiring(record)
                } else {
                    record
                })
            };
            let records = [
                active(observation("a1", 1, 2, AssessmentDirection::Favorable, 900)),
                of("outcome", outcome("o1", 3, 2, Some("a1"), 950)),
                of("resolution", resolution("r1", 4, "a1", "o1", bearing, 960)),
            ];
            for (now, counts) in MOMENTS {
                let area = map_at(&records, now);
                let case = format!("{expired} {bearing:?} at {now}");
                if !counts {
                    assert_unverified(&area, &case);
                    continue;
                }
                assert_eq!(area.evidence.judgements.len(), 1, "{case}");
                let verified: Vec<EvidenceClass> =
                    area.evidence.atoms.iter().map(|atom| atom.class).collect();
                let expected = match bearing {
                    ResolutionBearing::Corroborates => vec![EvidenceClass::OutcomeVerified],
                    _ => Vec::new(),
                };
                assert_eq!(verified, expected, "{case}");
            }
        }
    }
}
