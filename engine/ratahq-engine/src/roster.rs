//! First-party control roster → control dispositions.
//!
//! This is the first decided algorithm of the register: the operator supplies a complete
//! roster mapping each subject to the operator principal of its controller. The rule is
//! the smallest one that uses everything a roster knows and claims nothing it does not:
//!
//! - a subject with no roster entry is `UnknownOrUnavailable` and the whole run refuses;
//! - a controller holding exactly one roster subject is `KnownIndependent`;
//! - a controller holding two or more roster subjects is `KnownCommonControl`, and all of
//!   them share exactly one governed `common-control` budget while every subject keeps its
//!   own influence principal. Holding is counted over the whole roster, never over one
//!   request's subset.
//!
//! The roster answers who controls a subject, never whether that controller is
//! adversarial. A correctly declared single insider remains `KnownIndependent`; bounding
//! is not zeroing. Those limits are recorded in the algorithm register and are not
//! softened here.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        BudgetClass, ControlDisposition, ControllerId, OperatorPrincipal, SubjectControl,
        SubjectId, common_control_budget_key, influence_principal,
    },
    error::{EngineError, REASON_ROSTER_ENTRY_ABSENT},
};

/// The operator's complete control roster. An administrative fact from the operator's own
/// identity system — no issuer, authority group, receipt or signature appears here.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FirstPartyControlRoster {
    pub operator_principal: OperatorPrincipal,
    pub entries: BTreeMap<SubjectId, ControllerId>,
}

/// Deterministic disposition set for one exact requested population.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ControlDispositionSet {
    pub operator_principal: OperatorPrincipal,
    pub subjects: Vec<SubjectControl>,
}

impl FirstPartyControlRoster {
    /// Derive dispositions for exactly the requested subjects, fail-closed.
    ///
    /// Grouping counts controllers over the WHOLE roster, exactly as the ledger's rule
    /// reads: a controller holding two or more roster subjects is common control, even
    /// when only one of them appears in this request. Counting only the requested subset
    /// would let a controller recover separate independent budgets by splitting its
    /// subjects across runs, and would misreport the disposition receipts downstream
    /// consumers read. Any absent entry refuses the whole request with the subject named.
    pub fn dispositions(
        &self,
        requested: &[SubjectId],
    ) -> Result<ControlDispositionSet, EngineError> {
        if requested.is_empty() {
            return Err(EngineError::EmptySubjectSet);
        }
        let mut population = BTreeSet::new();
        for subject in requested {
            if !population.insert(subject.clone()) {
                return Err(EngineError::DuplicateSubject {
                    subject: subject.to_string(),
                });
            }
        }
        let mut held_by_controller: BTreeMap<&ControllerId, u64> = BTreeMap::new();
        for controller in self.entries.values() {
            *held_by_controller.entry(controller).or_default() += 1;
        }
        for subject in &population {
            if !self.entries.contains_key(subject) {
                return Err(EngineError::RosterIncomplete {
                    subject: subject.to_string(),
                    reason_class: REASON_ROSTER_ENTRY_ABSENT,
                });
            }
        }
        let subjects = population
            .iter()
            .map(|subject| {
                let controller =
                    self.entries
                        .get(subject)
                        .ok_or_else(|| EngineError::RosterIncomplete {
                            subject: subject.to_string(),
                            reason_class: REASON_ROSTER_ENTRY_ABSENT,
                        })?;
                let shared = held_by_controller.get(controller).copied().unwrap_or(0) >= 2;
                let (disposition, budget_key, budget_class) = if shared {
                    (
                        ControlDisposition::KnownCommonControl {
                            control_group: common_control_budget_key(
                                &self.operator_principal,
                                controller,
                            ),
                        },
                        common_control_budget_key(&self.operator_principal, controller),
                        BudgetClass::CommonControl,
                    )
                } else {
                    (
                        ControlDisposition::KnownIndependent,
                        influence_principal(subject),
                        BudgetClass::Human,
                    )
                };
                Ok(SubjectControl {
                    subject: subject.clone(),
                    disposition,
                    influence_principal: influence_principal(subject),
                    budget_key,
                    budget_class,
                })
            })
            .collect::<Result<Vec<_>, EngineError>>()?;
        Ok(ControlDispositionSet {
            operator_principal: self.operator_principal.clone(),
            subjects,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;

    fn subject(value: &str) -> SubjectId {
        SubjectId::new(value).unwrap()
    }

    fn roster(entries: &[(&str, &str)]) -> FirstPartyControlRoster {
        FirstPartyControlRoster {
            operator_principal: OperatorPrincipal::new("operator-principal").unwrap(),
            entries: entries
                .iter()
                .map(|(node, controller)| {
                    (
                        subject(node),
                        ControllerId::new((*controller).to_owned()).unwrap(),
                    )
                })
                .collect(),
        }
    }

    #[test]
    fn single_holder_is_known_independent_with_own_budget() {
        let roster = roster(&[("alice", "carol"), ("bob", "dave")]);
        let set = roster
            .dispositions(&[subject("alice"), subject("bob")])
            .unwrap();
        for control in &set.subjects {
            assert_eq!(control.disposition, ControlDisposition::KnownIndependent);
            assert_eq!(control.budget_key, control.influence_principal);
            assert_eq!(control.budget_class, BudgetClass::Human);
        }
        assert_eq!(set.subjects[0].influence_principal, "principal:alice");
    }

    #[test]
    fn multi_holder_group_shares_exactly_one_governed_budget() {
        let roster = roster(&[
            ("captured-0", "adversary"),
            ("captured-1", "adversary"),
            ("honest", "carol"),
        ]);
        let set = roster
            .dispositions(&[
                subject("captured-0"),
                subject("captured-1"),
                subject("honest"),
            ])
            .unwrap();
        let shared_key = "control-group:operator-principal:adversary";
        let grouped: Vec<_> = set
            .subjects
            .iter()
            .filter(|control| control.budget_key == shared_key)
            .collect();
        assert_eq!(grouped.len(), 2);
        for control in &grouped {
            assert_eq!(
                control.disposition,
                ControlDisposition::KnownCommonControl {
                    control_group: shared_key.into()
                }
            );
            assert_eq!(control.budget_class, BudgetClass::CommonControl);
        }
        // Influence principals stay per-subject even under one shared budget.
        assert_ne!(
            grouped[0].influence_principal,
            grouped[1].influence_principal
        );
        let honest = set
            .subjects
            .iter()
            .find(|control| control.subject.as_str() == "honest")
            .unwrap();
        assert_eq!(honest.disposition, ControlDisposition::KnownIndependent);
    }

    #[test]
    fn grouping_counts_the_whole_roster_not_the_requested_subset() {
        // The controller holds two roster subjects. Requesting only one of them must NOT
        // hand it an independent budget: splitting subjects across runs is not a way out
        // of common control.
        let roster = roster(&[("captured-0", "adversary"), ("captured-1", "adversary")]);
        let set = roster.dispositions(&[subject("captured-0")]).unwrap();
        assert_eq!(
            set.subjects[0].disposition,
            ControlDisposition::KnownCommonControl {
                control_group: "control-group:operator-principal:adversary".into()
            }
        );
        assert_eq!(
            set.subjects[0].budget_key,
            "control-group:operator-principal:adversary"
        );
    }

    #[test]
    fn absent_entry_refuses_the_whole_request_with_the_reason_class() {
        let roster = roster(&[("alice", "carol")]);
        let error = roster
            .dispositions(&[subject("alice"), subject("ghost")])
            .unwrap_err();
        assert_eq!(
            error,
            EngineError::RosterIncomplete {
                subject: "ghost".into(),
                reason_class: "first-party-roster-entry-absent",
            }
        );
    }

    #[test]
    fn empty_and_duplicate_requests_refuse() {
        let roster = roster(&[("alice", "carol")]);
        assert_eq!(
            roster.dispositions(&[]).unwrap_err(),
            EngineError::EmptySubjectSet
        );
        assert_eq!(
            roster
                .dispositions(&[subject("alice"), subject("alice")])
                .unwrap_err(),
            EngineError::DuplicateSubject {
                subject: "alice".into()
            }
        );
    }

    #[test]
    fn dispositions_are_deterministic_and_order_insensitive() {
        let roster = roster(&[("b", "x"), ("a", "x"), ("c", "y")]);
        let forward = roster
            .dispositions(&[subject("a"), subject("b"), subject("c")])
            .unwrap();
        let reversed = roster
            .dispositions(&[subject("c"), subject("b"), subject("a")])
            .unwrap();
        assert_eq!(forward, reversed);
        assert_eq!(
            serde_json::to_vec(&forward).unwrap(),
            serde_json::to_vec(&reversed).unwrap()
        );
    }
}
