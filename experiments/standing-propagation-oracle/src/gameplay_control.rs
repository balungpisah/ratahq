//! Synthetic source-owner adapter over the production control/lifecycle authority.
//!
//! Gameplay policies describe a treatment, but they do not directly assign candidate
//! budgets. This module turns the treatment into a signed operator snapshot and asks the
//! production engine's canonical authority to derive the dispositions. The fixed signing
//! key is safe only because these artifacts are explicitly synthetic development evidence.

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{Signer, SigningKey};
use ratahq_engine::{
    ControlDisposition as EngineDisposition, ControllerId, OperatorPrincipal, SubjectId,
    roster::{
        CONTROL_AUTHORITY_SIGNING_DOMAIN, CanonicalControlAuthority, ControlAuthoritySnapshot,
        LifecycleState, SignedControlAuthoritySnapshot, SubjectLifecycle,
    },
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    gameplay_candidate::{CandidateExecutionState, LifecycleTreatment},
};

const SYNTHETIC_OPERATOR: &str = "standing-gameplay-development";
const SYNTHETIC_SIGNING_KEY: [u8; 32] = [0x53; 32];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum DerivedControl {
    Independent,
    Common { budget_key: String },
}

pub(crate) struct DerivedAuthority {
    pub history_sha256: String,
    pub dispositions: BTreeMap<String, DerivedControl>,
    pub refusal: Option<CandidateExecutionState>,
}

pub(crate) fn derive(
    nodes: &BTreeSet<String>,
    known_common_control: &BTreeMap<String, String>,
    unknown_control: &BTreeMap<String, String>,
    lifecycle_treatment: LifecycleTreatment,
    lifecycle_subjects: &BTreeSet<String>,
) -> Result<DerivedAuthority, OracleError> {
    if known_common_control
        .keys()
        .chain(unknown_control.keys())
        .any(|subject| !nodes.contains(subject))
    {
        return Err(invalid("control treatment refers to an unknown subject"));
    }
    if lifecycle_subjects
        .iter()
        .any(|subject| !nodes.contains(subject))
        || (lifecycle_treatment == LifecycleTreatment::Active && !lifecycle_subjects.is_empty())
        || (lifecycle_treatment != LifecycleTreatment::Active && lifecycle_subjects.is_empty())
    {
        return Err(invalid("lifecycle treatment subject census is invalid"));
    }
    let operator = OperatorPrincipal::new(SYNTHETIC_OPERATOR).map_err(engine_error)?;
    let unknown = unknown_control.keys().collect::<BTreeSet<_>>();
    let signing_key = SigningKey::from_bytes(&SYNTHETIC_SIGNING_KEY);
    let mut authority =
        CanonicalControlAuthority::new(operator, signing_key.verifying_key().to_bytes())
            .map_err(engine_error)?;
    let mut history = Vec::new();
    let first = snapshot(nodes, known_common_control, &unknown, &BTreeMap::new(), 1)?;
    install(&mut authority, &signing_key, &first)?;
    history.push(first);
    if lifecycle_treatment != LifecycleTreatment::Active {
        let inactive_state = match lifecycle_treatment {
            LifecycleTreatment::Active | LifecycleTreatment::ExitAndReenter => {
                LifecycleState::Exited
            }
            LifecycleTreatment::Revoke => LifecycleState::Revoked,
            LifecycleTreatment::Delete => LifecycleState::Deleted,
        };
        let inactive = lifecycle_subjects
            .iter()
            .map(|subject| (subject.clone(), inactive_state))
            .collect();
        let second = snapshot(nodes, known_common_control, &unknown, &inactive, 2)?;
        install(&mut authority, &signing_key, &second)?;
        history.push(second);
        if lifecycle_treatment == LifecycleTreatment::ExitAndReenter {
            let third = snapshot(nodes, known_common_control, &unknown, &BTreeMap::new(), 3)?;
            install(&mut authority, &signing_key, &third)?;
            history.push(third);
        }
    }
    let history_sha256 = digest(&history)?;
    let requested = nodes
        .iter()
        .map(|node| SubjectId::new(node.clone()).map_err(engine_error))
        .collect::<Result<Vec<_>, _>>()?;
    let derived = match authority.dispositions(&requested) {
        Ok(derived) => derived,
        Err(_) if !unknown_control.is_empty() => {
            return Ok(DerivedAuthority {
                history_sha256,
                dispositions: BTreeMap::new(),
                refusal: Some(CandidateExecutionState::RefusedUnknownControl),
            });
        }
        Err(_)
            if lifecycle_treatment != LifecycleTreatment::Active
                && lifecycle_treatment != LifecycleTreatment::ExitAndReenter =>
        {
            return Ok(DerivedAuthority {
                history_sha256,
                dispositions: BTreeMap::new(),
                refusal: Some(CandidateExecutionState::RefusedInactiveControl),
            });
        }
        Err(error) => {
            return Err(invalid(format!(
                "authenticated authority unexpectedly refused: {error}"
            )));
        }
    };
    let dispositions = derived
        .subjects
        .into_iter()
        .map(|subject| {
            let disposition = match subject.disposition {
                EngineDisposition::KnownIndependent => DerivedControl::Independent,
                EngineDisposition::KnownCommonControl { .. } => DerivedControl::Common {
                    budget_key: subject.budget_key,
                },
                EngineDisposition::UnknownOrUnavailable { .. } => {
                    return Err(invalid(
                        "production authority emitted a non-computable disposition",
                    ));
                }
            };
            Ok((subject.subject.to_string(), disposition))
        })
        .collect::<Result<BTreeMap<_, _>, OracleError>>()?;
    Ok(DerivedAuthority {
        history_sha256,
        dispositions,
        refusal: None,
    })
}

fn snapshot(
    nodes: &BTreeSet<String>,
    known_common_control: &BTreeMap<String, String>,
    unknown: &BTreeSet<&String>,
    inactive: &BTreeMap<String, LifecycleState>,
    epoch: u64,
) -> Result<ControlAuthoritySnapshot, OracleError> {
    let mut controllers = BTreeMap::new();
    let mut lifecycle = BTreeMap::new();
    for node in nodes {
        if unknown.contains(node) {
            continue;
        }
        let subject = SubjectId::new(node.clone()).map_err(engine_error)?;
        let state = inactive
            .get(node)
            .copied()
            .unwrap_or(LifecycleState::Active);
        if state == LifecycleState::Active {
            let controller = known_common_control
                .get(node)
                .map_or_else(|| format!("independent-{node}"), Clone::clone);
            controllers.insert(
                subject.clone(),
                ControllerId::new(controller).map_err(engine_error)?,
            );
        }
        lifecycle.insert(subject, SubjectLifecycle { epoch, state });
    }
    Ok(ControlAuthoritySnapshot {
        operator_principal: OperatorPrincipal::new(SYNTHETIC_OPERATOR).map_err(engine_error)?,
        authority_epoch: epoch,
        controllers,
        lifecycle,
    })
}

fn install(
    authority: &mut CanonicalControlAuthority,
    key: &SigningKey,
    snapshot: &ControlAuthoritySnapshot,
) -> Result<(), OracleError> {
    let encoded = serde_json::to_vec(snapshot)?;
    let mut message =
        Vec::with_capacity(CONTROL_AUTHORITY_SIGNING_DOMAIN.len() + 8 + encoded.len());
    message.extend_from_slice(CONTROL_AUTHORITY_SIGNING_DOMAIN.as_bytes());
    message.extend_from_slice(&(encoded.len() as u64).to_be_bytes());
    message.extend_from_slice(&encoded);
    authority
        .install(&SignedControlAuthoritySnapshot {
            snapshot: snapshot.clone(),
            signature_hex: hex(&key.sign(&message).to_bytes()),
        })
        .map_err(engine_error)
}

fn digest<T: Serialize>(value: &T) -> Result<String, OracleError> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn engine_error(error: impl std::fmt::Display) -> OracleError {
    invalid(error.to_string())
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(format!(
        "standing gameplay control authority: {}",
        message.into()
    ))
}
