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

use ed25519_dalek::{Signature, VerifyingKey};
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

/// Domain separation for operator-authenticated control snapshots.
pub const CONTROL_AUTHORITY_SIGNING_DOMAIN: &str = "ratahq:operator-control-authority:v1";
/// Honest boundary: signatures authenticate declarations; they cannot reveal undeclared
/// common control or collusion.
pub const HIDDEN_COMMON_CONTROL_LIMITATION: &str =
    "hidden-common-control-is-not-observable-from-authenticated-roster-evidence";

/// A subject's operator-declared lifecycle at one monotonically increasing epoch.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectLifecycle {
    pub epoch: u64,
    pub state: LifecycleState,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LifecycleState {
    Active,
    Revoked,
    Exited,
    Deleted,
}

/// Operator-authored source of truth. Lifecycle coverage must equal roster coverage for
/// active subjects; inactive subjects remain as tombstones and have no controller entry.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ControlAuthoritySnapshot {
    pub operator_principal: OperatorPrincipal,
    pub authority_epoch: u64,
    pub controllers: BTreeMap<SubjectId, ControllerId>,
    pub lifecycle: BTreeMap<SubjectId, SubjectLifecycle>,
}

/// Wire representation accepted from storage/transport. It is not authoritative until
/// verified against an operator-held key and installed into [`CanonicalControlAuthority`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedControlAuthoritySnapshot {
    pub snapshot: ControlAuthoritySnapshot,
    pub signature_hex: String,
}

/// Canonical authenticated authority. There is deliberately no consumer/controller setter:
/// authority is installed only by verifying an operator signature.
#[derive(Clone, Debug)]
pub struct CanonicalControlAuthority {
    operator_principal: OperatorPrincipal,
    verification_key: VerifyingKey,
    installed: Option<ControlAuthoritySnapshot>,
}

impl CanonicalControlAuthority {
    pub fn new(
        operator_principal: OperatorPrincipal,
        verification_key: [u8; 32],
    ) -> Result<Self, EngineError> {
        let verification_key = VerifyingKey::from_bytes(&verification_key).map_err(|error| {
            control_refusal(&format!("invalid operator control-authority key: {error}"))
        })?;
        Ok(Self {
            operator_principal,
            verification_key,
            installed: None,
        })
    }

    /// Verify and atomically install a newer snapshot. Equal/older authority epochs,
    /// lifecycle rollback, missing tombstones, and reactivation without a fresh subject
    /// epoch all refuse; the previously installed authority remains unchanged.
    pub fn install(&mut self, signed: &SignedControlAuthoritySnapshot) -> Result<(), EngineError> {
        let candidate = &signed.snapshot;
        if candidate.operator_principal != self.operator_principal {
            return Err(control_refusal(
                "snapshot names a different operator principal",
            ));
        }
        verify_control_signature(&self.verification_key, signed)?;
        validate_snapshot(candidate)?;
        if let Some(current) = &self.installed {
            if candidate.authority_epoch <= current.authority_epoch {
                return Err(control_refusal("authority epoch is not strictly newer"));
            }
            for (subject, previous) in &current.lifecycle {
                let next = candidate.lifecycle.get(subject).ok_or_else(|| {
                    control_refusal("a prior lifecycle record was removed instead of tombstoned")
                })?;
                if next.epoch < previous.epoch {
                    return Err(control_refusal("subject lifecycle epoch moved backwards"));
                }
                if previous.state != LifecycleState::Active
                    && next.state == LifecycleState::Active
                    && next.epoch <= previous.epoch
                {
                    return Err(control_refusal("re-entry lacks a fresh lifecycle epoch"));
                }
                if previous.state != next.state && next.epoch <= previous.epoch {
                    return Err(control_refusal("lifecycle transition lacks a fresh epoch"));
                }
            }
        }
        self.installed = Some(candidate.clone());
        Ok(())
    }

    /// Derive control only from the currently installed authenticated authority.
    pub fn dispositions(
        &self,
        requested: &[SubjectId],
    ) -> Result<ControlDispositionSet, EngineError> {
        let snapshot = self
            .installed
            .as_ref()
            .ok_or_else(|| control_refusal("no authenticated control authority is installed"))?;
        for subject in requested {
            let lifecycle = snapshot.lifecycle.get(subject).ok_or_else(|| {
                control_refusal("requested subject has unknown lifecycle authority")
            })?;
            if lifecycle.state != LifecycleState::Active {
                return Err(control_refusal(
                    "requested subject is inactive and cannot retain contextual influence",
                ));
            }
        }
        derive_dispositions(
            &snapshot.operator_principal,
            &snapshot.controllers,
            requested,
        )
    }
}

fn control_refusal(reason: &str) -> EngineError {
    EngineError::ControlAuthorityRefused {
        reason: reason.to_owned(),
    }
}

impl ControlAuthoritySnapshot {
    /// The exact bytes the operator signs: the raw domain bytes (not length-prefixed), the
    /// JSON encoding's length as a big-endian `u64`, then the JSON encoding. This layout is
    /// older than `ratahq_canonical::signing_message` and differs from it; it is kept because
    /// signed snapshots exist under it.
    pub fn signing_message(&self) -> Result<Vec<u8>, EngineError> {
        let encoded =
            serde_json::to_vec(self).map_err(|error| control_refusal(&error.to_string()))?;
        let mut message =
            Vec::with_capacity(CONTROL_AUTHORITY_SIGNING_DOMAIN.len() + 8 + encoded.len());
        message.extend_from_slice(CONTROL_AUTHORITY_SIGNING_DOMAIN.as_bytes());
        message.extend_from_slice(&(encoded.len() as u64).to_be_bytes());
        message.extend_from_slice(&encoded);
        Ok(message)
    }
}

fn verify_control_signature(
    key: &VerifyingKey,
    signed: &SignedControlAuthoritySnapshot,
) -> Result<(), EngineError> {
    let bytes = ratahq_canonical::decode_hex_fixed::<64>(&signed.signature_hex)
        .map_err(|_| control_refusal("malformed signature"))?;
    let signature = Signature::from_bytes(&bytes);
    key.verify_strict(&signed.snapshot.signing_message()?, &signature)
        .map_err(|_| control_refusal("operator signature verification failed"))
}

fn validate_snapshot(snapshot: &ControlAuthoritySnapshot) -> Result<(), EngineError> {
    if snapshot.authority_epoch == 0 {
        return Err(control_refusal("authority epoch must be positive"));
    }
    for (subject, lifecycle) in &snapshot.lifecycle {
        if lifecycle.epoch == 0 {
            return Err(control_refusal("subject lifecycle epoch must be positive"));
        }
        let has_controller = snapshot.controllers.contains_key(subject);
        if (lifecycle.state == LifecycleState::Active) != has_controller {
            return Err(control_refusal(
                "active subjects require controllers and inactive subjects require tombstones",
            ));
        }
    }
    if snapshot
        .controllers
        .keys()
        .any(|subject| !snapshot.lifecycle.contains_key(subject))
    {
        return Err(control_refusal("controller lacks lifecycle authority"));
    }
    Ok(())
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
        derive_dispositions(&self.operator_principal, &self.entries, requested)
    }
}

/// Derive dispositions from borrowed authenticated roster data without rebuilding an authority
/// object.  The caller remains responsible for any authentication and lifecycle checks around
/// the data; this helper is only the pure grouping/selection algorithm.
fn derive_dispositions(
    operator_principal: &OperatorPrincipal,
    entries: &BTreeMap<SubjectId, ControllerId>,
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
    for controller in entries.values() {
        *held_by_controller.entry(controller).or_default() += 1;
    }
    for subject in &population {
        if !entries.contains_key(subject) {
            return Err(EngineError::RosterIncomplete {
                subject: subject.to_string(),
                reason_class: REASON_ROSTER_ENTRY_ABSENT,
            });
        }
    }
    let subjects = population
        .iter()
        .map(|subject| {
            let controller = entries
                .get(subject)
                .ok_or_else(|| EngineError::RosterIncomplete {
                    subject: subject.to_string(),
                    reason_class: REASON_ROSTER_ENTRY_ABSENT,
                })?;
            let shared = held_by_controller.get(controller).copied().unwrap_or(0) >= 2;
            let (disposition, budget_key, budget_class) = if shared {
                (
                    ControlDisposition::KnownCommonControl {
                        control_group: common_control_budget_key(operator_principal, controller),
                    },
                    common_control_budget_key(operator_principal, controller),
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
        operator_principal: operator_principal.clone(),
        subjects,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ed25519_dalek::{Signer, SigningKey};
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

    fn authority_snapshot(
        authority_epoch: u64,
        records: &[(&str, &str, u64, LifecycleState)],
    ) -> ControlAuthoritySnapshot {
        ControlAuthoritySnapshot {
            operator_principal: OperatorPrincipal::new("operator-principal").unwrap(),
            authority_epoch,
            controllers: records
                .iter()
                .filter(|(_, _, _, state)| *state == LifecycleState::Active)
                .map(|(name, controller, _, _)| {
                    (subject(name), ControllerId::new(*controller).unwrap())
                })
                .collect(),
            lifecycle: records
                .iter()
                .map(|(name, _, epoch, state)| {
                    (
                        subject(name),
                        SubjectLifecycle {
                            epoch: *epoch,
                            state: *state,
                        },
                    )
                })
                .collect(),
        }
    }

    fn signed(
        key: &SigningKey,
        snapshot: ControlAuthoritySnapshot,
    ) -> SignedControlAuthoritySnapshot {
        let signature = key.sign(&snapshot.signing_message().unwrap());
        SignedControlAuthoritySnapshot {
            snapshot,
            signature_hex: ratahq_canonical::encode_hex(&signature.to_bytes()),
        }
    }

    fn canonical_authority(key: &SigningKey) -> CanonicalControlAuthority {
        CanonicalControlAuthority::new(
            OperatorPrincipal::new("operator-principal").unwrap(),
            key.verifying_key().to_bytes(),
        )
        .unwrap()
    }

    #[test]
    fn canonical_authenticated_replay_is_deterministic_and_collapses_common_control() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let snapshot = authority_snapshot(
            1,
            &[
                ("alice", "shared", 1, LifecycleState::Active),
                ("bob", "shared", 1, LifecycleState::Active),
                ("carol", "solo", 1, LifecycleState::Active),
            ],
        );
        let document = signed(&key, snapshot);
        let encoded = serde_json::to_vec(&document).unwrap();
        let replay: SignedControlAuthoritySnapshot = serde_json::from_slice(&encoded).unwrap();
        let mut first = canonical_authority(&key);
        let mut second = canonical_authority(&key);
        first.install(&document).unwrap();
        second.install(&replay).unwrap();
        let requested = [subject("bob"), subject("alice"), subject("carol")];
        let one = first.dispositions(&requested).unwrap();
        let two = second.dispositions(&requested).unwrap();
        assert_eq!(one, two);
        assert_eq!(one.subjects[0].budget_key, one.subjects[1].budget_key);
        assert_eq!(one.subjects[0].budget_class, BudgetClass::CommonControl);

        // HIDDEN_COMMON_CONTROL_LIMITATION, executed: the same controller declaring bob under
        // a second controller id is authenticated just as well, and bob gets his own budget.
        let hidden = signed(
            &key,
            authority_snapshot(
                1,
                &[
                    ("alice", "shared", 1, LifecycleState::Active),
                    ("bob", "shared-alias", 1, LifecycleState::Active),
                    ("carol", "solo", 1, LifecycleState::Active),
                ],
            ),
        );
        let mut hidden_authority = canonical_authority(&key);
        hidden_authority.install(&hidden).unwrap();
        let undetected = hidden_authority.dispositions(&requested).unwrap();
        assert_ne!(undetected, one);
        for control in &undetected.subjects {
            assert_eq!(control.disposition, ControlDisposition::KnownIndependent);
            assert_eq!(control.budget_key, control.influence_principal);
        }
    }

    #[test]
    fn control_authority_signing_message_has_the_frozen_layout() {
        let snapshot = authority_snapshot(1, &[("alice", "owner", 1, LifecycleState::Active)]);
        let json = br#"{"operator_principal":"operator-principal","authority_epoch":1,"controllers":{"alice":"owner"},"lifecycle":{"alice":{"epoch":1,"state":"active"}}}"#;
        let mut expected = b"ratahq:operator-control-authority:v1".to_vec();
        expected.extend_from_slice(&(json.len() as u64).to_be_bytes());
        expected.extend_from_slice(json);
        assert_eq!(snapshot.signing_message().unwrap(), expected);
    }

    #[test]
    fn consumer_mutation_unknown_control_and_unsigned_authority_refuse() {
        let key = SigningKey::from_bytes(&[8; 32]);
        let mut document = signed(
            &key,
            authority_snapshot(1, &[("alice", "owner", 1, LifecycleState::Active)]),
        );
        document.snapshot.controllers.insert(
            subject("alice"),
            ControllerId::new("consumer-asserted-owner").unwrap(),
        );
        let mut authority = canonical_authority(&key);
        assert_eq!(
            authority.install(&document).unwrap_err(),
            EngineError::ControlAuthorityRefused {
                reason: "operator signature verification failed".to_owned()
            }
        );
        assert!(authority.dispositions(&[subject("alice")]).is_err());

        let valid = signed(
            &key,
            authority_snapshot(1, &[("alice", "owner", 1, LifecycleState::Active)]),
        );
        authority.install(&valid).unwrap();
        assert!(authority.dispositions(&[subject("unknown")]).is_err());
    }

    #[test]
    fn revocation_exit_deletion_and_reentry_require_fresh_signed_epochs() {
        let key = SigningKey::from_bytes(&[9; 32]);
        let mut authority = canonical_authority(&key);
        authority
            .install(&signed(
                &key,
                authority_snapshot(1, &[("alice", "owner", 1, LifecycleState::Active)]),
            ))
            .unwrap();

        for (authority_epoch, lifecycle_epoch, state) in [
            (2, 2, LifecycleState::Revoked),
            (3, 3, LifecycleState::Exited),
            (4, 4, LifecycleState::Deleted),
        ] {
            authority
                .install(&signed(
                    &key,
                    authority_snapshot(
                        authority_epoch,
                        &[("alice", "owner", lifecycle_epoch, state)],
                    ),
                ))
                .unwrap();
            assert!(authority.dispositions(&[subject("alice")]).is_err());
        }

        let stale_reentry = signed(
            &key,
            authority_snapshot(5, &[("alice", "owner", 4, LifecycleState::Active)]),
        );
        assert!(authority.install(&stale_reentry).is_err());
        assert!(authority.dispositions(&[subject("alice")]).is_err());

        authority
            .install(&signed(
                &key,
                authority_snapshot(5, &[("alice", "owner", 5, LifecycleState::Active)]),
            ))
            .unwrap();
        assert!(authority.dispositions(&[subject("alice")]).is_ok());

        let rollback = signed(
            &key,
            authority_snapshot(4, &[("alice", "owner", 6, LifecycleState::Active)]),
        );
        assert!(authority.install(&rollback).is_err());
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
