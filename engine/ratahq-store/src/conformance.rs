//! Shared adapter conformance suites.
//!
//! Every [`crate::Store`] adapter drives these suites from its own tests so the reference and
//! each adapter judge identical fixtures. The module exists only under `cfg(test)` or the
//! non-default `conformance` feature; production builds do not compile it. Suites that seed
//! fixed operators expect a fresh store; corruption cases that need an adapter's own seam stay
//! in that adapter's tests.

macro_rules! ensure {
    ($condition:expr, $($message:tt)+) => {
        if !($condition) {
            return Err(format!($($message)+));
        }
    };
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr, $($message:tt)+) => {{
        let (left, right) = (&$left, &$right);
        if left != right {
            return Err(format!("{}: {:?} != {:?}", format!($($message)+), left, right));
        }
    }};
}

mod authority;
mod auxiliary;
mod engine;
mod evidence;
mod history;
mod operations;
mod service_state;
pub mod support;

pub use authority::*;
pub use auxiliary::*;
pub use engine::*;
pub use evidence::*;
pub use history::*;
pub use operations::*;
pub use service_state::*;

use std::collections::BTreeMap;

use ratahq_engine::{
    AnchorDesignation, ConsumerId, ControlDisposition, ControllerId, DependencyId,
    EXECUTION_ARTIFACT_SCHEMA_VERSION, ExecutionArtifact, FirstPartyControlRoster,
    MechanismManifest, NodeTerminal, Observation, ObservationSnapshot, OperatorPrincipal,
    PrincipalBudgetSink, Rational, SinkTerminal, SnapshotEpoch, SourceHopReceipt, SubjectId,
    TraceAtom,
};

use crate::{
    AtomicServiceOperationOutcome, CONTINUITY_SIGNATURE_HEX_LEN, ContributionProjectionCounts,
    ContributionProjectionFields, ContributionProjectionQuery, ContributionProjectionState,
    ContributionRecordKind, ContributionRecordWrite, EngineArtifactStore, EvidenceV2Store,
    MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES, MAX_CONTRIBUTION_RECORD_BYTES,
    MAX_PROJECTION_SCOPE_KEYS, OperationKey, OperationRecord, SealedContinuityRoster,
    SealedServiceSnapshot, ServiceOperationWrite, SnapshotRevision, Store, StoreError,
    bytes_sha256, check_continuity_roster, content_sha256, split_contribution_projection_page,
};

/// One continuity-signature shape case every adapter must accept or refuse identically.
///
/// Cryptographic verification is deliberately absent: this is representation, not
/// authenticity. The owning service verifies; the store only refuses a signature that
/// cannot be a detached ed25519 hex encoding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContinuitySignatureShapeCase {
    pub name: &'static str,
    pub signature_hex: String,
    pub accepted: bool,
}

/// Shared PERSIST-06 conformance table: empty, short, long, nonhex, uppercase, valid.
pub fn continuity_signature_shape_cases() -> [ContinuitySignatureShapeCase; 6] {
    [
        ContinuitySignatureShapeCase {
            name: "empty",
            signature_hex: String::new(),
            accepted: false,
        },
        ContinuitySignatureShapeCase {
            name: "short",
            signature_hex: "a".repeat(CONTINUITY_SIGNATURE_HEX_LEN - 1),
            accepted: false,
        },
        ContinuitySignatureShapeCase {
            name: "long",
            signature_hex: "a".repeat(CONTINUITY_SIGNATURE_HEX_LEN + 1),
            accepted: false,
        },
        ContinuitySignatureShapeCase {
            name: "nonhex",
            signature_hex: format!("x{}", "a".repeat(CONTINUITY_SIGNATURE_HEX_LEN - 1)),
            accepted: false,
        },
        ContinuitySignatureShapeCase {
            name: "uppercase",
            signature_hex: "A".repeat(CONTINUITY_SIGNATURE_HEX_LEN),
            accepted: false,
        },
        ContinuitySignatureShapeCase {
            name: "valid",
            signature_hex: "a".repeat(CONTINUITY_SIGNATURE_HEX_LEN),
            accepted: true,
        },
    ]
}

/// Drive [`continuity_signature_shape_cases`] through [`check_continuity_roster`].
/// Adapter crates reuse this so a validator-only suite cannot drift from the table.
pub fn check_continuity_signature_shape_cases() -> Result<(), String> {
    const TENANT: &str = "persist-06-validator";
    const BYTES: &[u8] = b"persist-06-roster-v1";
    let cases = continuity_signature_shape_cases();
    let names: [&str; 6] = std::array::from_fn(|index| cases[index].name);
    if names != ["empty", "short", "long", "nonhex", "uppercase", "valid"] {
        return Err(format!("PERSIST-06 table names drifted: {names:?}"));
    }
    for case in cases {
        let roster = SealedContinuityRoster {
            roster_bytes: BYTES.to_vec(),
            signature_hex: case.signature_hex.clone(),
        };
        match check_continuity_roster(TENANT, &roster) {
            Ok(()) if case.accepted => {}
            Err(StoreError::RecordRefused { reason }) if !case.accepted => {
                if !reason.contains("128 lowercase hex") {
                    return Err(format!(
                        "{}: refusal {reason:?} is not the shared continuity-signature shape",
                        case.name
                    ));
                }
            }
            other => {
                return Err(format!(
                    "{}: accepted={} but gate returned {other:?}",
                    case.name, case.accepted
                ));
            }
        }
    }
    // The confirmed memory-adapter trigger: a nonempty malformed signature such as `x`.
    let smoking_gun = check_continuity_roster(
        TENANT,
        &SealedContinuityRoster {
            roster_bytes: BYTES.to_vec(),
            signature_hex: "x".to_owned(),
        },
    );
    match smoking_gun {
        Err(StoreError::RecordRefused { .. }) => Ok(()),
        other => Err(format!(
            "audit trigger `x` must be RecordRefused, got {other:?}"
        )),
    }
}

/// Drive [`continuity_signature_shape_cases`] plus CAS/conflict through any [`Store`].
///
/// Invalid signatures must be [`StoreError::RecordRefused`] (not [`StoreError::Backend`])
/// and must leave the row, revision, and journal unchanged. Shape is judged before the
/// fence: a malformed signature on an occupied tenant is still a record refusal, not a
/// revision conflict.
pub async fn check_continuity_signature_store_conformance<
    S: EngineArtifactStore + EvidenceV2Store,
>(
    store: &S,
) -> Result<(), String> {
    const BYTES_V1: &[u8] = b"persist-06-roster-v1";
    const BYTES_V2: &[u8] = b"persist-06-roster-v2";
    const TENANT_SEEDED: &str = "persist-06-seeded";
    const TENANT_CAS: &str = "persist-06-cas";

    fn roster(bytes: &[u8], signature_hex: &str) -> SealedContinuityRoster {
        SealedContinuityRoster {
            roster_bytes: bytes.to_vec(),
            signature_hex: signature_hex.to_owned(),
        }
    }

    async fn journal_len<S: EngineArtifactStore>(store: &S) -> Result<usize, String> {
        let mut total = 0;
        let mut after = 0;
        loop {
            let page = store
                .journal(after, 10_000)
                .await
                .map_err(|error| error.to_string())?;
            let short = page.len() < 10_000;
            if let Some(last) = page.last() {
                after = last.sequence;
            }
            total += page.len();
            if short {
                break;
            }
        }
        Ok(total)
    }

    for case in continuity_signature_shape_cases() {
        let tenant = format!("persist-06-shape-{}", case.name);
        let candidate = roster(BYTES_V1, &case.signature_hex);
        let before = journal_len(store).await?;
        match store.put_continuity_roster(&tenant, &candidate, None).await {
            Ok(revision) if case.accepted => {
                if revision != SnapshotRevision(1) {
                    return Err(format!(
                        "{}: expected revision 1, got {revision:?}",
                        case.name
                    ));
                }
                let stored = store
                    .get_continuity_roster(&tenant)
                    .await
                    .map_err(|error| error.to_string())?
                    .ok_or_else(|| format!("{}: accepted put stored no row", case.name))?;
                if stored.revision != SnapshotRevision(1) || stored.roster != candidate {
                    return Err(format!(
                        "{}: stored row does not match the accepted put",
                        case.name
                    ));
                }
                if journal_len(store).await? != before + 1 {
                    return Err(format!("{}: accepted put did not journal once", case.name));
                }
            }
            Err(StoreError::RecordRefused { .. }) if !case.accepted => {
                if store
                    .get_continuity_roster(&tenant)
                    .await
                    .map_err(|error| error.to_string())?
                    .is_some()
                {
                    return Err(format!("{}: refused put stored a row", case.name));
                }
                if journal_len(store).await? != before {
                    return Err(format!("{}: refused put journalled", case.name));
                }
            }
            other => {
                return Err(format!(
                    "{}: accepted={} but put returned {other:?}",
                    case.name, case.accepted
                ));
            }
        }
    }

    let valid = continuity_signature_shape_cases()
        .into_iter()
        .find(|case| case.accepted)
        .ok_or_else(|| "conformance table has no valid case".to_owned())?
        .signature_hex;
    let seed = roster(BYTES_V1, &valid);
    let seed_revision = store
        .put_continuity_roster(TENANT_SEEDED, &seed, None)
        .await
        .map_err(|error| error.to_string())?;
    if seed_revision != SnapshotRevision(1) {
        return Err(format!(
            "seed write expected revision 1, got {seed_revision:?}"
        ));
    }
    let after_seed = journal_len(store).await?;

    for case in continuity_signature_shape_cases() {
        if case.accepted {
            continue;
        }
        let candidate = roster(BYTES_V2, &case.signature_hex);
        // Correct fence: if shape were not judged first, this write would be attempted.
        match store
            .put_continuity_roster(TENANT_SEEDED, &candidate, Some(SnapshotRevision(1)))
            .await
        {
            Err(StoreError::RecordRefused { .. }) => {}
            other => {
                return Err(format!(
                    "seeded {}: expected RecordRefused, got {other:?}",
                    case.name
                ));
            }
        }
        // Occupied tenant + None: still RecordRefused, proving shape precedes the fence.
        match store
            .put_continuity_roster(TENANT_SEEDED, &candidate, None)
            .await
        {
            Err(StoreError::RecordRefused { .. }) => {}
            other => {
                return Err(format!(
                    "seeded {} with expected None: shape must precede the fence, got {other:?}",
                    case.name
                ));
            }
        }
        let stored = store
            .get_continuity_roster(TENANT_SEEDED)
            .await
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("seeded {}: stored row disappeared", case.name))?;
        if stored.revision != SnapshotRevision(1) || stored.roster != seed {
            return Err(format!(
                "seeded {}: row, revision, or signature changed after a refused put",
                case.name
            ));
        }
        if journal_len(store).await? != after_seed {
            return Err(format!("seeded {}: journal changed", case.name));
        }
    }

    let first = roster(BYTES_V1, &valid);
    let second = roster(BYTES_V2, &"b".repeat(CONTINUITY_SIGNATURE_HEX_LEN));
    let first_revision = store
        .put_continuity_roster(TENANT_CAS, &first, None)
        .await
        .map_err(|error| error.to_string())?;
    if first_revision != SnapshotRevision(1) {
        return Err(format!(
            "CAS first write expected revision 1, got {first_revision:?}"
        ));
    }
    let after_first = journal_len(store).await?;

    match store.put_continuity_roster(TENANT_CAS, &second, None).await {
        Err(StoreError::RevisionConflict {
            expected: None,
            found: Some(1),
        }) => {}
        other => {
            return Err(format!(
                "CAS fresh writer must conflict against revision 1, got {other:?}"
            ));
        }
    }
    match store
        .put_continuity_roster(TENANT_CAS, &second, Some(SnapshotRevision(99)))
        .await
    {
        Err(StoreError::RevisionConflict {
            expected: Some(99),
            found: Some(1),
        }) => {}
        other => {
            return Err(format!(
                "CAS stale expected revision must conflict, got {other:?}"
            ));
        }
    }
    let held = store
        .get_continuity_roster(TENANT_CAS)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "CAS tenant lost its row after conflicts".to_owned())?;
    if held.revision != SnapshotRevision(1) || held.roster != first {
        return Err("CAS conflicts must leave the first row and revision unchanged".to_owned());
    }
    if journal_len(store).await? != after_first {
        return Err("CAS conflicts must not journal".to_owned());
    }

    let second_revision = store
        .put_continuity_roster(TENANT_CAS, &second, Some(SnapshotRevision(1)))
        .await
        .map_err(|error| error.to_string())?;
    if second_revision != SnapshotRevision(2) {
        return Err(format!(
            "CAS matching fence expected revision 2, got {second_revision:?}"
        ));
    }
    match store
        .put_continuity_roster(TENANT_CAS, &first, Some(SnapshotRevision(1)))
        .await
    {
        Err(StoreError::RevisionConflict {
            expected: Some(1),
            found: Some(2),
        }) => {}
        other => {
            return Err(format!(
                "CAS stale writer after advance must conflict, got {other:?}"
            ));
        }
    }
    let held = store
        .get_continuity_roster(TENANT_CAS)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "CAS tenant lost its row after the successful second write".to_owned())?;
    if held.revision != SnapshotRevision(2) || held.roster != second {
        return Err("CAS success must store the second roster at revision 2".to_owned());
    }
    if journal_len(store).await? != after_first + 1 {
        return Err("CAS success must journal exactly once".to_owned());
    }
    Ok(())
}

#[doc(hidden)]
pub async fn check_contribution_projection_store_conformance<S: Store>(
    store: &S,
) -> Result<(), String> {
    use ContributionProjectionState::{Active, Disputed, Ineligible};

    const SCOPE: &str = "projection-tenant\u{1f}application\u{1f}subject";
    const PREFIX: &str = "projection-tenant\u{1f}application\u{1f}";

    fn claim(
        key: &str,
        change: impl FnOnce(&mut ContributionProjectionFields),
    ) -> ContributionRecordWrite {
        let mut fields = ContributionProjectionFields {
            grant_id: "grant".to_owned(),
            purpose: "living_record".to_owned(),
            recipient: "recipient".to_owned(),
            consent_start: 0,
            consent_end: 40,
            activity_at: 20,
            confidential: false,
            signal_type: "work:review".to_owned(),
            state: Active,
        };
        change(&mut fields);
        ContributionRecordWrite {
            kind: ContributionRecordKind::Claim,
            record_key: format!("{PREFIX}{key}"),
            scope_key: SCOPE.to_owned(),
            record_bytes: format!("{key}:{:?}", fields.state).into_bytes(),
            projection: Some(fields),
        }
    }

    async fn append<S: Store>(
        store: &S,
        operator: &OperatorPrincipal,
        records: &[ContributionRecordWrite],
    ) -> Result<(), String> {
        let snapshot = SealedServiceSnapshot {
            snapshot_bytes: b"projection-conformance".to_vec(),
        };
        let revision = match store
            .get_service_snapshot(operator)
            .await
            .map_err(|error| error.to_string())?
        {
            Some(stored) => stored.revision,
            None => store
                .put_service_snapshot(operator, &snapshot, None)
                .await
                .map_err(|error| error.to_string())?,
        };
        let count = store
            .contribution_chain_head(operator)
            .await
            .map_err(|error| error.to_string())?
            .map_or(0, |head| head.sequence);
        let operation = OperationRecord {
            key: OperationKey {
                client_id: "projection-client".to_owned(),
                application_id: "application".to_owned(),
                tenant_id: "projection-tenant".to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "projection-conformance".to_owned(),
                idempotency_key: format!("projection-{}", revision.0),
            },
            operation_id: format!("projection-{}", revision.0),
            semantic_fingerprint_sha256: bytes_sha256(&revision.0.to_be_bytes()),
            created_at_unix_seconds: 100,
            result_bytes: b"projection-result".to_vec(),
        };
        match store
            .put_service_snapshot_and_operation(
                operator,
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: revision,
                    operation: &operation,
                    prune_before_unix_seconds: 0,
                    records,
                    expected_record_count: count,
                },
            )
            .await
            .map_err(|error| error.to_string())?
        {
            AtomicServiceOperationOutcome::Committed { .. } => Ok(()),
            other => Err(format!("conformance append was not committed: {other:?}")),
        }
    }

    async fn expect<S: Store>(
        store: &S,
        operator: &OperatorPrincipal,
        query: &ContributionProjectionQuery,
        matched: bool,
        counts: &[(&str, u64, u64)],
        records: &[(&str, ContributionProjectionState)],
    ) -> Result<(), String> {
        let page = store
            .contribution_projection(operator, query)
            .await
            .map_err(|error| error.to_string())?;
        let expected_counts = counts
            .iter()
            .map(|(kind, active, disputed)| {
                (
                    (*kind).to_owned(),
                    ContributionProjectionCounts {
                        active: *active,
                        disputed: *disputed,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        if page.matched_grant != matched || page.counts_by_type != expected_counts {
            return Err(format!(
                "projection match/count mismatch for {query:?}: {page:?}"
            ));
        }
        let actual = page
            .records
            .iter()
            .map(|row| (row.record_key.clone(), row.record_bytes.clone()))
            .collect::<Vec<_>>();
        let expected = records
            .iter()
            .map(|(key, state)| {
                (
                    format!("{PREFIX}{key}"),
                    format!("{key}:{state:?}").into_bytes(),
                )
            })
            .collect::<Vec<_>>();
        if actual != expected || page.records.len() > usize::from(query.limit) + 1 {
            return Err(format!(
                "projection page mismatch for {query:?}: {actual:?} != {expected:?}"
            ));
        }
        Ok(())
    }

    let operator =
        OperatorPrincipal::new("projection-conformance").map_err(|error| error.to_string())?;
    let other_operator =
        OperatorPrincipal::new("projection-other").map_err(|error| error.to_string())?;
    let mut query = ContributionProjectionQuery {
        scope_keys: vec![SCOPE.to_owned()],
        grant_id: "grant".to_owned(),
        purpose: "living_record".to_owned(),
        recipient: "recipient".to_owned(),
        period_start: 10,
        period_end: 30,
        after_record_key: None,
        limit: 2,
    };
    expect(store, &operator, &query, false, &[], &[]).await?;
    let mut records = vec![
        claim("A", |fields| {
            fields.consent_end = 10;
            fields.activity_at = 10;
        }),
        claim("Z", |fields| fields.state = Disputed),
        claim("a", |fields| {
            fields.consent_start = 30;
            fields.consent_end = u64::MAX;
            fields.activity_at = 30;
        }),
        claim("é", |_| {}),
        claim("中", |fields| fields.state = Disputed),
        claim("😀", |fields| {
            fields.signal_type = "work:assist".to_owned()
        }),
        claim("withdrawn", |_| {}),
        claim("moved-grant", |_| {}),
        claim("private", |fields| fields.confidential = true),
        claim("early", |fields| fields.activity_at = 9),
        claim("late", |fields| fields.activity_at = 31),
        claim("before", |fields| {
            fields.consent_end = 9;
            fields.activity_at = 9;
        }),
        claim("after", |fields| {
            fields.consent_start = 31;
            fields.activity_at = 31;
        }),
        claim("other-recipient", |fields| {
            fields.recipient = "other".to_owned()
        }),
        claim("standing", |fields| {
            fields.purpose = "standing_evidence".to_owned()
        }),
        claim("safety", |fields| {
            fields.purpose = "safety".to_owned();
            fields.confidential = true;
            fields.state = Disputed;
        }),
        claim("empty", |fields| {
            fields.grant_id = "empty-grant".to_owned();
            fields.state = Ineligible;
        }),
        claim("maximum-time", |fields| {
            fields.grant_id = "full-range".to_owned();
            fields.consent_start = u64::MAX - 1;
            fields.consent_end = u64::MAX;
            fields.activity_at = u64::MAX;
        }),
        claim("zero-time", |fields| {
            fields.grant_id = "zero-range".to_owned();
            fields.consent_end = 0;
            fields.activity_at = 0;
        }),
    ];
    // A record key is bound to one scope, so each foreign scope holds its own key.
    for (index, scope) in [
        "other-tenant\u{1f}application\u{1f}subject",
        "projection-tenant\u{1f}other-application\u{1f}subject",
        "projection-tenant\u{1f}application\u{1f}other-subject",
    ]
    .into_iter()
    .enumerate()
    {
        let mut record = claim(&format!("é-{index}"), |_| {});
        record.scope_key = scope.to_owned();
        records.push(record);
    }
    records.push(ContributionRecordWrite {
        kind: ContributionRecordKind::Event,
        record_key: format!("{PREFIX}A"),
        scope_key: SCOPE.to_owned(),
        record_bytes: b"event-is-not-a-claim".to_vec(),
        projection: None,
    });
    append(store, &operator, &records).await?;
    append(store, &other_operator, &[claim("é", |_| {})]).await?;
    append(
        store,
        &operator,
        &[
            claim("withdrawn", |fields| fields.state = Ineligible),
            claim("moved-grant", |fields| {
                fields.grant_id = "other-grant".to_owned()
            }),
            claim("é", |fields| fields.state = Disputed),
        ],
    )
    .await?;
    let counts = [("work:assist", 1, 0), ("work:review", 2, 3)];
    expect(
        store,
        &operator,
        &query,
        true,
        &counts,
        &[("A", Active), ("Z", Disputed), ("a", Active)],
    )
    .await?;
    query.after_record_key = Some(format!("{PREFIX}a"));
    expect(
        store,
        &operator,
        &query,
        true,
        &counts,
        &[("é", Disputed), ("中", Disputed), ("😀", Active)],
    )
    .await?;
    query.after_record_key = Some(format!("{PREFIX}b"));
    expect(
        store,
        &operator,
        &query,
        true,
        &counts,
        &[("é", Disputed), ("中", Disputed), ("😀", Active)],
    )
    .await?;
    query.after_record_key = Some(format!("{PREFIX}😀"));
    expect(store, &operator, &query, true, &counts, &[]).await?;
    query.after_record_key = None;
    query.limit = 1;
    expect(
        store,
        &operator,
        &query,
        true,
        &counts,
        &[("A", Active), ("Z", Disputed)],
    )
    .await?;
    query.limit = 200;
    expect(
        store,
        &operator,
        &query,
        true,
        &counts,
        &[
            ("A", Active),
            ("Z", Disputed),
            ("a", Active),
            ("é", Disputed),
            ("中", Disputed),
            ("😀", Active),
        ],
    )
    .await?;
    expect(
        store,
        &other_operator,
        &query,
        true,
        &[("work:review", 1, 0)],
        &[("é", Active)],
    )
    .await?;

    for (index, scope) in [
        "other-tenant\u{1f}application\u{1f}subject",
        "projection-tenant\u{1f}other-application\u{1f}subject",
        "projection-tenant\u{1f}application\u{1f}other-subject",
    ]
    .into_iter()
    .enumerate()
    {
        query.scope_keys = vec![scope.to_owned()];
        expect(
            store,
            &operator,
            &query,
            true,
            &[("work:review", 1, 0)],
            &[(&format!("é-{index}"), Active)],
        )
        .await?;
    }
    query.scope_keys = vec!["missing-scope".to_owned()];
    expect(store, &operator, &query, false, &[], &[]).await?;
    query.scope_keys = vec![SCOPE.to_owned()];

    query.purpose = "safety".to_owned();
    expect(
        store,
        &operator,
        &query,
        true,
        &[("work:review", 0, 1)],
        &[("safety", Disputed)],
    )
    .await?;
    query.purpose = "standing_evidence".to_owned();
    expect(
        store,
        &operator,
        &query,
        true,
        &[("work:review", 1, 0)],
        &[("standing", Active)],
    )
    .await?;
    query.purpose = "living_record".to_owned();
    query.recipient = "other".to_owned();
    expect(
        store,
        &operator,
        &query,
        true,
        &[("work:review", 1, 0)],
        &[("other-recipient", Active)],
    )
    .await?;
    query.recipient = "recipient".to_owned();
    query.grant_id = "other-grant".to_owned();
    expect(
        store,
        &operator,
        &query,
        true,
        &[("work:review", 1, 0)],
        &[("moved-grant", Active)],
    )
    .await?;
    query.grant_id = "empty-grant".to_owned();
    expect(store, &operator, &query, true, &[], &[]).await?;
    query.period_start = 40;
    query.period_end = 50;
    expect(store, &operator, &query, true, &[], &[]).await?;
    query.period_start = 41;
    expect(store, &operator, &query, false, &[], &[]).await?;
    query.grant_id = "missing-grant".to_owned();
    expect(store, &operator, &query, false, &[], &[]).await?;
    query.grant_id = "grant".to_owned();
    query.period_start = 40;
    query.period_end = 50;
    expect(store, &operator, &query, true, &[], &[]).await?;
    query.grant_id = "full-range".to_owned();
    query.period_start = u64::MAX;
    query.period_end = u64::MAX;
    expect(
        store,
        &operator,
        &query,
        true,
        &[("work:review", 1, 0)],
        &[("maximum-time", Active)],
    )
    .await?;
    query.grant_id = "zero-range".to_owned();
    query.period_start = 0;
    query.period_end = 0;
    expect(
        store,
        &operator,
        &query,
        true,
        &[("work:review", 1, 0)],
        &[("zero-time", Active)],
    )
    .await?;

    let dense = (0..205)
        .map(|index| {
            claim(&format!("dense-{index:03}"), |fields| {
                fields.grant_id = "dense".to_owned();
            })
        })
        .collect::<Vec<_>>();
    append(store, &operator, &dense).await?;
    query.grant_id = "dense".to_owned();
    query.period_start = 10;
    query.period_end = 30;
    let keys = (0..201)
        .map(|index| format!("dense-{index:03}"))
        .collect::<Vec<_>>();
    let expected = keys
        .iter()
        .map(|key| (key.as_str(), Active))
        .collect::<Vec<_>>();
    expect(
        store,
        &operator,
        &query,
        true,
        &[("work:review", 205, 0)],
        &expected,
    )
    .await?;
    // A caller plus the maximum eight foreign sources is nine independently keyed
    // scopes. Both adapters must preserve complete counts and cross-scope cursors.
    let union = (0..MAX_PROJECTION_SCOPE_KEYS)
        .map(|index| {
            let mut record = claim("union-claim", |fields| {
                fields.grant_id = "union-grant".to_owned();
            });
            record.scope_key = format!("union-tenant\u{1f}application-{index}\u{1f}subject");
            record.record_key = format!("union-tenant\u{1f}application-{index}\u{1f}claim");
            record
        })
        .collect::<Vec<_>>();
    append(store, &operator, &union).await?;
    query.scope_keys = union
        .iter()
        .map(|record| record.scope_key.clone())
        .collect();
    query.grant_id = "union-grant".to_owned();
    query.after_record_key = None;
    query.limit = 3;
    let mut emitted = Vec::new();
    loop {
        let page = store
            .contribution_projection(&operator, &query)
            .await
            .map_err(|error| error.to_string())?;
        if !page.matched_grant
            || page.counts_by_type.get("work:review")
                != Some(&ContributionProjectionCounts {
                    active: MAX_PROJECTION_SCOPE_KEYS as u64,
                    disputed: 0,
                })
        {
            return Err("nine-scope projection lost authorization or complete counts".to_owned());
        }
        let more = page.records.len() > usize::from(query.limit);
        emitted.extend(
            page.records
                .into_iter()
                .take(usize::from(query.limit))
                .map(|row| row.record_key),
        );
        if !more {
            break;
        }
        query.after_record_key = emitted.last().cloned();
    }
    if emitted
        != union
            .iter()
            .map(|record| record.record_key.clone())
            .collect::<Vec<_>>()
    {
        return Err("nine-scope pagination omitted or repeated a source record".to_owned());
    }
    query
        .scope_keys
        .push("union-tenant\u{1f}application-extra\u{1f}subject".to_owned());
    if !matches!(
        store.contribution_projection(&operator, &query).await,
        Err(StoreError::RecordRefused { .. })
    ) {
        return Err("projection admitted more than the caller plus eight sources".to_owned());
    }
    Ok(())
}

/// The self-view read: the latest version of every claim of exactly one scope, whatever its
/// grant, purpose, eligibility or confidentiality; never another scope's, never an event row;
/// newest first (activity time, then latest sequence) and bounded to `limit + 1`; a limit
/// outside `1..=MAX_CONTRIBUTION_SCOPE_CLAIMS_PAGE` is `RecordRefused`.
#[doc(hidden)]
pub async fn check_contribution_scope_claims_conformance<S: Store>(
    store: &S,
) -> Result<(), String> {
    use ContributionProjectionState::{Active, Disputed, Ineligible};

    const PREFIX: &str = "scope-tenant\u{1f}application\u{1f}";
    let own = format!("{PREFIX}subject-own");
    let other = format!("{PREFIX}subject-other");

    fn write(
        kind: ContributionRecordKind,
        key: &str,
        scope: &str,
        version: &str,
        projection: Option<ContributionProjectionFields>,
    ) -> ContributionRecordWrite {
        ContributionRecordWrite {
            kind,
            record_key: format!("{PREFIX}{key}"),
            scope_key: scope.to_owned(),
            record_bytes: format!("{key}:{version}").into_bytes(),
            projection,
        }
    }
    fn fields(
        grant: &str,
        purpose: &str,
        state: ContributionProjectionState,
        confidential: bool,
        activity_at: u64,
    ) -> ContributionProjectionFields {
        ContributionProjectionFields {
            grant_id: grant.to_owned(),
            purpose: purpose.to_owned(),
            recipient: "recipient".to_owned(),
            consent_start: 0,
            consent_end: 40,
            activity_at,
            confidential,
            signal_type: "work:review".to_owned(),
            state,
        }
    }
    async fn append<S: Store>(
        store: &S,
        operator: &OperatorPrincipal,
        records: &[ContributionRecordWrite],
    ) -> Result<(), String> {
        let snapshot = SealedServiceSnapshot {
            snapshot_bytes: b"scope-claims-conformance".to_vec(),
        };
        let revision = match store
            .get_service_snapshot(operator)
            .await
            .map_err(|error| error.to_string())?
        {
            Some(stored) => stored.revision,
            None => store
                .put_service_snapshot(operator, &snapshot, None)
                .await
                .map_err(|error| error.to_string())?,
        };
        let count = store
            .contribution_chain_head(operator)
            .await
            .map_err(|error| error.to_string())?
            .map_or(0, |head| head.sequence);
        let operation = OperationRecord {
            key: OperationKey {
                client_id: "scope-claims-client".to_owned(),
                application_id: "application".to_owned(),
                tenant_id: "scope-tenant".to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "scope-claims-conformance".to_owned(),
                idempotency_key: format!("scope-claims-{}", revision.0),
            },
            operation_id: format!("scope-claims-{}", revision.0),
            semantic_fingerprint_sha256: bytes_sha256(&revision.0.to_be_bytes()),
            created_at_unix_seconds: 100,
            result_bytes: b"scope-claims-result".to_vec(),
        };
        match store
            .put_service_snapshot_and_operation(
                operator,
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: revision,
                    operation: &operation,
                    prune_before_unix_seconds: 0,
                    records,
                    expected_record_count: count,
                },
            )
            .await
            .map_err(|error| error.to_string())?
        {
            AtomicServiceOperationOutcome::Committed { .. } => Ok(()),
            other => Err(format!("conformance append was not committed: {other:?}")),
        }
    }
    async fn listed<S: Store>(
        store: &S,
        operator: &OperatorPrincipal,
        scope: &str,
        limit: u16,
    ) -> Result<Vec<String>, String> {
        let rows = store
            .contribution_scope_claims(operator, scope, limit)
            .await
            .map_err(|error| error.to_string())?;
        if rows.len() > usize::from(limit) + 1
            || rows.iter().any(|row| {
                row.kind != ContributionRecordKind::Claim
                    || row.scope_key != scope
                    || row.record_sha256 != bytes_sha256(&row.record_bytes)
            })
        {
            return Err(format!(
                "scope read returned a row outside its contract: {rows:?}"
            ));
        }
        rows.into_iter()
            .map(|row| String::from_utf8(row.record_bytes).map_err(|error| error.to_string()))
            .collect()
    }

    let operator =
        OperatorPrincipal::new("scope-claims-conformance").map_err(|error| error.to_string())?;
    let other_operator =
        OperatorPrincipal::new("scope-claims-other").map_err(|error| error.to_string())?;
    if !listed(store, &operator, &own, 10).await?.is_empty() {
        return Err("an empty ledger must list no claims".to_owned());
    }
    append(
        store,
        &operator,
        &[
            write(
                ContributionRecordKind::Claim,
                "claim-b",
                &own,
                "v1",
                Some(fields("grant-1", "living_record", Active, false, 25)),
            ),
            write(
                ContributionRecordKind::Claim,
                "claim-a",
                &own,
                "v1",
                Some(fields("grant-2", "safety", Ineligible, true, 10)),
            ),
            // Same activity time as claim-c below, but an earlier sequence.
            write(
                ContributionRecordKind::Claim,
                "claim-d",
                &own,
                "v1",
                Some(fields("grant-1", "living_record", Active, false, 30)),
            ),
            write(
                ContributionRecordKind::Claim,
                "claim-other",
                &other,
                "v1",
                Some(fields("grant-1", "living_record", Active, false, 40)),
            ),
        ],
    )
    .await?;
    append(
        store,
        &operator,
        &[
            write(
                ContributionRecordKind::Claim,
                "claim-b",
                &own,
                "v2",
                Some(fields("grant-1", "living_record", Disputed, false, 25)),
            ),
            write(
                ContributionRecordKind::Claim,
                "claim-c",
                &own,
                "v1",
                Some(fields("grant-3", "standing_evidence", Active, false, 30)),
            ),
            write(ContributionRecordKind::Event, "event-a", &own, "v1", None),
        ],
    )
    .await?;
    // Newest first: activity 30 (claim-c, the later sequence, before claim-d), then 25, 10.
    let expected = ["claim-c:v1", "claim-d:v1", "claim-b:v2", "claim-a:v1"];
    if listed(store, &operator, &own, 10).await? != expected {
        return Err(format!(
            "scope read must list every latest claim of its scope only, newest first: {:?}",
            listed(store, &operator, &own, 10).await?
        ));
    }
    // A truncated read keeps the newest and leaves out the oldest.
    if listed(store, &operator, &own, 1).await? != expected[..2] {
        return Err("scope read must stop at limit + 1 rows, newest first".to_owned());
    }
    if listed(store, &operator, &other, 10).await? != ["claim-other:v1"] {
        return Err("scope read must list only the named scope".to_owned());
    }
    if !listed(store, &other_operator, &own, 10).await?.is_empty() {
        return Err("scope read must stay inside its operator".to_owned());
    }
    for limit in [0, crate::MAX_CONTRIBUTION_SCOPE_CLAIMS_PAGE + 1] {
        let refused = store
            .contribution_scope_claims(&operator, &own, limit)
            .await;
        if !matches!(refused, Err(StoreError::RecordRefused { .. })) {
            return Err(format!(
                "a scope read limit of {limit} must be RecordRefused, got {refused:?}"
            ));
        }
    }
    if listed(
        store,
        &operator,
        &own,
        crate::MAX_CONTRIBUTION_SCOPE_CLAIMS_PAGE,
    )
    .await?
        != expected
    {
        return Err("a scope read at the maximum limit lists every claim".to_owned());
    }
    Ok(())
}

/// Drive the projection byte budget through any [`Store`]: a page of large claims is split by
/// stored payload bytes, not only by `limit`, always emits at least one item, and pages with the
/// same exclusive cursor rule until every eligible claim is emitted exactly once.
#[doc(hidden)]
pub async fn check_contribution_projection_byte_budget_conformance<S: Store>(
    store: &S,
) -> Result<(), String> {
    const SCOPE: &str = "budget-tenant\u{1f}application\u{1f}subject";
    const PREFIX: &str = "budget-tenant\u{1f}application\u{1f}";
    const KIB: usize = 1024;
    // Sizes chosen so the three pages exercise: one maximum record emitted alone ahead of its
    // lookahead; a budget-truncated multi-row page; and a final page under budget.
    let sizes = [
        MAX_CONTRIBUTION_RECORD_BYTES,
        300 * KIB,
        300 * KIB,
        300 * KIB,
        300 * KIB,
        600 * KIB,
        10,
    ];
    let keys = (0..sizes.len())
        .map(|index| format!("{PREFIX}large-{index}"))
        .collect::<Vec<_>>();
    let payload = |index: usize| {
        let mut bytes = format!("large-{index}:").into_bytes();
        bytes.resize(sizes[index], b'x');
        bytes
    };
    let records = (0..sizes.len())
        .map(|index| ContributionRecordWrite {
            kind: ContributionRecordKind::Claim,
            record_key: keys[index].clone(),
            scope_key: SCOPE.to_owned(),
            record_bytes: payload(index),
            projection: Some(ContributionProjectionFields {
                grant_id: "grant".to_owned(),
                purpose: "living_record".to_owned(),
                recipient: "recipient".to_owned(),
                consent_start: 0,
                consent_end: 40,
                activity_at: 20,
                confidential: false,
                signal_type: "work:review".to_owned(),
                state: ContributionProjectionState::Active,
            }),
        })
        .collect::<Vec<_>>();

    let operator =
        OperatorPrincipal::new("projection-budget").map_err(|error| error.to_string())?;
    let snapshot = SealedServiceSnapshot {
        snapshot_bytes: b"projection-budget".to_vec(),
    };
    let revision = store
        .put_service_snapshot(&operator, &snapshot, None)
        .await
        .map_err(|error| error.to_string())?;
    let operation = OperationRecord {
        key: OperationKey {
            client_id: "budget-client".to_owned(),
            application_id: "application".to_owned(),
            tenant_id: "budget-tenant".to_owned(),
            api_major: "v1".to_owned(),
            operation_kind: "projection-budget".to_owned(),
            idempotency_key: "projection-budget-1".to_owned(),
        },
        operation_id: "projection-budget-1".to_owned(),
        semantic_fingerprint_sha256: bytes_sha256(b"projection-budget"),
        created_at_unix_seconds: 100,
        result_bytes: b"projection-result".to_vec(),
    };
    match store
        .put_service_snapshot_and_operation(
            &operator,
            ServiceOperationWrite {
                snapshot: &snapshot,
                expected: revision,
                operation: &operation,
                prune_before_unix_seconds: 0,
                records: &records,
                expected_record_count: 0,
            },
        )
        .await
        .map_err(|error| error.to_string())?
    {
        AtomicServiceOperationOutcome::Committed { .. } => {}
        other => return Err(format!("budget append was not committed: {other:?}")),
    }

    let mut query = ContributionProjectionQuery {
        scope_keys: vec![SCOPE.to_owned()],
        grant_id: "grant".to_owned(),
        purpose: "living_record".to_owned(),
        recipient: "recipient".to_owned(),
        period_start: 10,
        period_end: 30,
        after_record_key: None,
        limit: 200,
    };
    // (fetched rows, emitted rows, truncated) per page, by index into `keys`.
    let expected_pages: [(&[usize], usize, bool); 3] = [
        (&[0, 1], 1, true),
        (&[1, 2, 3, 4], 3, true),
        (&[4, 5, 6], 3, false),
    ];
    let mut emitted_keys = Vec::new();
    for (fetched, emitted, truncated) in expected_pages {
        let page = store
            .contribution_projection(&operator, &query)
            .await
            .map_err(|error| error.to_string())?;
        let counts = page.counts_by_type.get("work:review");
        if !page.matched_grant
            || counts
                != Some(&ContributionProjectionCounts {
                    active: 7,
                    disputed: 0,
                })
        {
            return Err(format!(
                "budget page lost its full-selection counts for {query:?}: {:?}",
                page.counts_by_type
            ));
        }
        let actual = page
            .records
            .iter()
            .map(|row| row.record_key.as_str())
            .collect::<Vec<_>>();
        let wanted = fetched
            .iter()
            .map(|index| keys[*index].as_str())
            .collect::<Vec<_>>();
        if actual != wanted {
            return Err(format!(
                "budget page mismatch after {:?}: {actual:?} != {wanted:?}",
                query.after_record_key
            ));
        }
        for (row, index) in page.records.iter().zip(fetched) {
            if row.record_bytes != payload(*index) {
                return Err(format!(
                    "budget page payload mismatch for {}",
                    row.record_key
                ));
            }
        }
        let fetched_bytes = page
            .records
            .iter()
            .map(|row| row.record_bytes.len())
            .sum::<usize>();
        if fetched_bytes > MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES + MAX_CONTRIBUTION_RECORD_BYTES {
            return Err(format!("budget page fetched {fetched_bytes} payload bytes"));
        }
        let lengths = page
            .records
            .iter()
            .map(|row| row.record_bytes.len())
            .collect::<Vec<_>>();
        let split = split_contribution_projection_page(&lengths, query.limit)
            .map_err(|error| error.to_string())?;
        if split != (emitted, truncated) {
            return Err(format!(
                "budget page split {split:?} != {:?}",
                (emitted, truncated)
            ));
        }
        emitted_keys.extend(
            page.records[..emitted]
                .iter()
                .map(|row| row.record_key.clone()),
        );
        query.after_record_key = truncated.then(|| page.records[emitted - 1].record_key.clone());
    }
    if query.after_record_key.is_some() || emitted_keys != keys {
        return Err(format!(
            "budget paging lost or duplicated claims: {emitted_keys:?} != {keys:?}"
        ));
    }
    // The count bound still applies inside the byte bound.
    query.limit = 1;
    query.after_record_key = Some(keys[0].clone());
    let page = store
        .contribution_projection(&operator, &query)
        .await
        .map_err(|error| error.to_string())?;
    let actual = page
        .records
        .iter()
        .map(|row| row.record_key.clone())
        .collect::<Vec<_>>();
    if actual != keys[1..3] {
        return Err(format!("limited budget page mismatch: {actual:?}"));
    }
    Ok(())
}

/// Drive the complete MATH-01 artifact/manifest binding matrix through any [`Store`].
///
/// The fixture is deliberately partial and includes node, sink, multi-hop, origin, clipping,
/// and shared-control receipts. Every malformed variant must be refused by `put_artifact`
/// without a row or journal append; this catches adapters that run only the artifact's
/// standalone structural validation and omit its authenticated manifest binding.
#[doc(hidden)]
pub async fn check_artifact_binding_store_conformance<S: EngineArtifactStore>(
    store: &S,
) -> Result<(), String> {
    fn person(index: usize) -> Result<SubjectId, String> {
        SubjectId::new(format!("person-{index:02}")).map_err(|error| error.to_string())
    }

    fn group(index: usize) -> Result<String, String> {
        Ok(format!("anchor-group:{}", person(index)?))
    }

    fn observation(
        source: usize,
        target: usize,
        affirmative: u32,
        adverse: u32,
    ) -> Result<Observation, String> {
        Ok(Observation {
            source: person(source)?,
            target: person(target)?,
            dependency: DependencyId::new(format!("review.{source:02}.{target:02}"))
                .map_err(|error| error.to_string())?,
            affirmative,
            adverse,
        })
    }

    fn binding_roster() -> Result<FirstPartyControlRoster, String> {
        let mut entries = BTreeMap::new();
        for index in 0..5 {
            entries.insert(
                person(index)?,
                ControllerId::new(format!("employee.{index:02}"))
                    .map_err(|error| error.to_string())?,
            );
        }
        for index in [3, 4] {
            entries.insert(
                person(index)?,
                ControllerId::new("employee.manager").map_err(|error| error.to_string())?,
            );
        }
        Ok(FirstPartyControlRoster {
            operator_principal: OperatorPrincipal::new("operator-principal")
                .map_err(|error| error.to_string())?,
            entries,
        })
    }

    fn binding_manifest() -> Result<MechanismManifest, String> {
        ObservationSnapshot {
            consumer_id: ConsumerId::new("consumer.binding").map_err(|error| error.to_string())?,
            snapshot_epoch: SnapshotEpoch::new("epoch.1").map_err(|error| error.to_string())?,
            subjects: (0..5).map(person).collect::<Result<_, _>>()?,
            anchors: vec![
                AnchorDesignation {
                    subject: person(0)?,
                    raw_weight: Rational::one(),
                },
                AnchorDesignation {
                    subject: person(1)?,
                    raw_weight: Rational::one(),
                },
            ],
            observations: vec![
                observation(0, 2, 3, 1)?,
                observation(1, 2, 4, 0)?,
                observation(2, 3, 2, 0)?,
                observation(3, 2, 3, 0)?,
            ],
            display: Default::default(),
        }
        .to_mechanism_manifest(&binding_roster()?)
        .map_err(|error| error.to_string())
    }

    fn hop_on(
        manifest: &MechanismManifest,
        source: usize,
        target: usize,
    ) -> Result<SourceHopReceipt, String> {
        let source_id = person(source)?;
        let target_id = person(target)?;
        let dependency = format!("review.{source:02}.{target:02}");
        let edge = manifest
            .mechanism
            .edges
            .iter()
            .find(|edge| {
                edge.source == source_id
                    && edge.target == target_id
                    && edge.dependency.as_str() == dependency
            })
            .ok_or_else(|| format!("missing fixture edge {source}->{target}"))?;
        let control = manifest
            .mechanism
            .subjects
            .iter()
            .find(|control| control.subject == source_id)
            .ok_or_else(|| format!("missing fixture control {source}"))?;
        Ok(SourceHopReceipt {
            source: edge.source.clone(),
            target: edge.target.clone(),
            influence_principal: edge.influence_principal.clone(),
            control_disposition: control.disposition.clone(),
            budget_key: edge.budget_key.clone(),
            source_participation_epoch: format!("participation.{source_id}"),
            source_person_provenance_epoch: format!("provenance.{source_id}"),
            dependency: edge.dependency.clone(),
        })
    }

    fn atom(
        anchor: usize,
        mass: Rational,
        hops: Vec<SourceHopReceipt>,
    ) -> Result<TraceAtom, String> {
        Ok(TraceAtom {
            mass,
            anchor_group: group(anchor)?,
            hops,
        })
    }

    fn node(subject: usize, atoms: Vec<TraceAtom>) -> Result<NodeTerminal, String> {
        Ok(NodeTerminal {
            subject: person(subject)?,
            value: Rational::sum(atoms.iter().map(|atom| &atom.mass)),
            atoms,
        })
    }

    fn valid_fixture(manifest: &MechanismManifest) -> Result<ExecutionArtifact, String> {
        let origin_atom = atom(0, Rational::new(1, 4), Vec::new())?;
        let origin_node = node(0, vec![origin_atom])?;
        let path_hops = vec![hop_on(manifest, 0, 2)?, hop_on(manifest, 2, 3)?];
        let path_atom = atom(0, Rational::new(1, 8), path_hops)?;
        let path_node = node(3, vec![path_atom])?;
        let sink_hops = vec![hop_on(manifest, 1, 2)?];
        let sink_atom = atom(1, Rational::new(1, 16), sink_hops)?;
        Ok(ExecutionArtifact {
            schema_version: EXECUTION_ARTIFACT_SCHEMA_VERSION.to_owned(),
            manifest_sha256: manifest.mechanism_sha256.clone(),
            publication_state: "quarantined-internal-experiment".to_owned(),
            production_authorized: false,
            anchor_vector: [
                (group(0)?, Rational::new(1, 2)),
                (group(1)?, Rational::new(1, 2)),
            ]
            .into_iter()
            .collect(),
            nodes: vec![origin_node, path_node],
            sinks: vec![SinkTerminal {
                sink: "sink:clip".to_owned(),
                value: Rational::new(3, 32),
                atoms: vec![sink_atom, atom(1, Rational::new(1, 32), Vec::new())?],
            }],
            principal_budget_sinks: vec![PrincipalBudgetSink {
                budget_key: "principal:person-00".to_owned(),
                budget_class: "human".to_owned(),
                input_mass: Rational::new(3, 1),
                allocated_mass: Rational::new(1, 2),
                clipped_mass: Rational::new(5, 2),
                unused_budget: Rational::zero(),
            }],
        })
    }

    async fn journal_len<S: EngineArtifactStore>(store: &S) -> Result<usize, String> {
        let mut total = 0;
        let mut after = 0;
        loop {
            let page = store
                .journal(after, 10_000)
                .await
                .map_err(|error| error.to_string())?;
            let short = page.len() < 10_000;
            if let Some(last) = page.last() {
                after = last.sequence;
            }
            total += page.len();
            if short {
                break;
            }
        }
        Ok(total)
    }

    let manifest = binding_manifest()?;
    store
        .put_manifest(&manifest)
        .await
        .map_err(|error| error.to_string())?;
    let valid = valid_fixture(&manifest)?;
    valid.validate().map_err(|error| error.to_string())?;
    valid
        .verify_binding(&manifest)
        .map_err(|error| error.to_string())?;
    let before_valid = journal_len(store).await?;
    let valid_digest = store
        .put_artifact(&valid)
        .await
        .map_err(|error| format!("valid partial artifact refused: {error}"))?;
    if store
        .get_artifact(&valid_digest)
        .await
        .map_err(|error| error.to_string())?
        .as_ref()
        != Some(&valid)
    {
        return Err("valid partial artifact did not round-trip exactly".to_owned());
    }
    if journal_len(store).await? != before_valid + 1 {
        return Err("valid partial artifact did not journal exactly once".to_owned());
    }
    if store
        .put_artifact(&valid)
        .await
        .map_err(|error| format!("valid artifact duplicate refused: {error}"))?
        != valid_digest
        || journal_len(store).await? != before_valid + 1
    {
        return Err("valid artifact duplicate was not an idempotent no-op".to_owned());
    }

    let mut malformed: Vec<(&str, bool, ExecutionArtifact)> = Vec::new();
    let mut candidate = valid.clone();
    candidate
        .anchor_vector
        .insert(group(0)?, Rational::new(9, 10));
    candidate
        .anchor_vector
        .insert(group(1)?, Rational::new(1, 10));
    malformed.push(("normalized-anchor-weights", true, candidate));

    let mut candidate = valid.clone();
    candidate.sinks[0].atoms[0].hops[0].dependency =
        DependencyId::new("review.ghost.edge").map_err(|error| error.to_string())?;
    malformed.push(("nonexistent-sink-edge", true, candidate));

    let mut candidate = valid.clone();
    candidate.sinks[0].atoms[0].hops[0].influence_principal = "principal:forged".to_owned();
    malformed.push(("forged-sink-principal", true, candidate));

    let mut candidate = valid.clone();
    candidate.nodes[1].atoms[0].hops = vec![hop_on(&manifest, 0, 2)?, hop_on(&manifest, 3, 2)?];
    malformed.push(("disconnected-hop-chain", true, candidate));

    let mut candidate = valid.clone();
    candidate.nodes[1].atoms[0].hops = vec![hop_on(&manifest, 1, 2)?, hop_on(&manifest, 2, 3)?];
    malformed.push(("wrong-hop-origin", true, candidate));

    let mut candidate = valid.clone();
    candidate.nodes[1].subject = person(2)?;
    malformed.push(("wrong-node-terminal", true, candidate));

    let mut candidate = valid.clone();
    candidate.nodes[0].atoms[0].anchor_group = group(1)?;
    malformed.push(("wrong-empty-hop-origin", true, candidate));

    let mut candidate = valid.clone();
    let mut forged_control_hop = hop_on(&manifest, 3, 2)?;
    forged_control_hop.control_disposition = ControlDisposition::KnownIndependent;
    let forged_hops = vec![
        hop_on(&manifest, 0, 2)?,
        hop_on(&manifest, 2, 3)?,
        forged_control_hop,
    ];
    let forged_atom = atom(0, Rational::new(1, 8), forged_hops)?;
    candidate.nodes[1] = node(2, vec![forged_atom])?;
    malformed.push(("false-control-disposition", true, candidate));

    let mut candidate = valid.clone();
    candidate.principal_budget_sinks[0].input_mass = Rational::new(-1, 2);
    candidate.principal_budget_sinks[0].allocated_mass = Rational::zero();
    candidate.principal_budget_sinks[0].clipped_mass = Rational::zero();
    malformed.push(("negative-input", false, candidate));

    let mut candidate = valid.clone();
    candidate.principal_budget_sinks[0].allocated_mass = Rational::new(-1, 2);
    candidate.principal_budget_sinks[0].clipped_mass = Rational::new(7, 2);
    malformed.push(("negative-allocated", false, candidate));

    let mut candidate = valid.clone();
    candidate.principal_budget_sinks[0].allocated_mass = Rational::new(7, 2);
    candidate.principal_budget_sinks[0].clipped_mass = Rational::new(-1, 2);
    malformed.push(("negative-clipped", false, candidate));

    let mut candidate = valid.clone();
    candidate.principal_budget_sinks[0].unused_budget = Rational::new(-1, 4);
    malformed.push(("negative-unused", false, candidate));

    let mut candidate = valid.clone();
    candidate.principal_budget_sinks[0].input_mass = Rational::one();
    candidate.principal_budget_sinks[0].allocated_mass = Rational::new(1, 2);
    candidate.principal_budget_sinks[0].clipped_mass = Rational::new(1, 4);
    malformed.push(("budget-conservation", false, candidate));

    let mut candidate = valid.clone();
    candidate.principal_budget_sinks[0].input_mass = Rational::one();
    candidate.principal_budget_sinks[0].allocated_mass = Rational::new(1, 2);
    candidate.principal_budget_sinks[0].clipped_mass = Rational::new(1, 2);
    candidate.principal_budget_sinks[0].unused_budget = Rational::new(1, 2);
    malformed.push(("clip-unused-exclusivity", false, candidate));

    for (name, must_pass_structural_validation, candidate) in malformed {
        if must_pass_structural_validation {
            candidate.validate().map_err(|error| {
                format!("{name}: fixture failed structural validation: {error}")
            })?;
        }
        let digest = content_sha256(&candidate).map_err(|error| error.to_string())?;
        let before = journal_len(store).await?;
        match store.put_artifact(&candidate).await {
            Err(StoreError::RecordRefused { .. }) => {}
            other => return Err(format!("{name}: expected RecordRefused, got {other:?}")),
        }
        if store
            .get_artifact(&digest)
            .await
            .map_err(|error| error.to_string())?
            .is_some()
        {
            return Err(format!("{name}: refused artifact was stored"));
        }
        if journal_len(store).await? != before {
            return Err(format!("{name}: refused artifact was journalled"));
        }
    }

    Ok(())
}
