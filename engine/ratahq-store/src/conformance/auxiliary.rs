//! Registration archives, status challenges and subject sessions: the auxiliary rows that
//! share the service commit path, and their one retention rule.

use std::time::{SystemTime, UNIX_EPOCH};

use ratahq_engine::OperatorPrincipal;

use super::support::{Ctx, Outcome, history_event, operation, operator, sealed, workload, write};
use crate::{
    AtomicServiceOperationOutcome, BusinessEventKind, BusinessHistoryWrite,
    MAX_AUXILIARY_PURGE_PER_COMMIT, MAX_SUBJECT_SESSION_CLASS_BYTES,
    MAX_SUBJECT_SESSION_REVOCATION_REASON_BYTES, MAX_SUBJECT_SESSION_VERIFIER_KEY_VERSION,
    RegistrationArchiveDecision, RegistrationArchiveRecord, ServiceStateStore,
    StatusChallengeRecord, Store, StoreError, SubjectSessionRecord,
};

fn wall_clock() -> Result<u64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .ctx("wall clock")
}

fn filing(
    principal: &OperatorPrincipal,
    request_id: &str,
    filed_at: u64,
) -> RegistrationArchiveRecord {
    RegistrationArchiveRecord {
        operator_principal: principal.to_string(),
        scope_tenant_id: Some("tenant.one".to_owned()),
        request_id: request_id.to_owned(),
        application_id: "application.archive".to_owned(),
        key_id: "key.archive".to_owned(),
        verifying_key: [7; 32],
        contact: "applicant@example.test".to_owned(),
        subjects: vec!["subject.archive".to_owned()],
        filed_at_unix_seconds: filed_at,
        pending_expires_at_unix_seconds: filed_at + 120,
        retention_deadline_unix_seconds: filed_at + 86_400,
        provenance: "atomic-operation".to_owned(),
        coverage_revision: 0,
        decision: None,
    }
}

fn decided(
    filing: &RegistrationArchiveRecord,
    status: &str,
    operation_id: &str,
) -> RegistrationArchiveRecord {
    RegistrationArchiveRecord {
        retention_deadline_unix_seconds: filing.retention_deadline_unix_seconds + 1,
        decision: Some(RegistrationArchiveDecision {
            status: status.to_owned(),
            decided_by_client_id: "manager.one".to_owned(),
            decided_at_unix_seconds: filing.filed_at_unix_seconds + 1,
            operation_id: operation_id.to_owned(),
            reason: None,
            approved_client_id: Some("client.one".to_owned()),
            approved_workload_id: Some("workload.one".to_owned()),
            tenant_id: Some("tenant.one".to_owned()),
        }),
        ..filing.clone()
    }
}

fn archive_write(
    archive: RegistrationArchiveRecord,
    events: Vec<crate::BusinessHistoryEvent>,
) -> BusinessHistoryWrite {
    BusinessHistoryWrite {
        events,
        retention_before_unix_seconds: 0,
        registration_archive: Some(archive),
    }
}

/// A filing is stored with the commit that files it; a decision replaces the pending row whole
/// (deadline included); a commit that fails late leaves the pending row; reads are
/// operator-partitioned and refuse a key that could never be stored.
pub async fn check_registration_archive_filing_transitions_to_decision<S: Store>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-archive-pending-decision")?;
    let now = wall_clock()?;
    let filed = filing(&principal, "request.archive", now);
    let scope = workload("client.one", "application.one", "tenant.one");
    let filing_event = history_event(
        "archive-history-filing",
        scope.clone(),
        now,
        BusinessEventKind::RegistrationFiled,
    );
    store
        .put_service_snapshot(&principal, &sealed(b"genesis"), None)
        .await
        .ctx("genesis")?;
    let filing_operation = operation("idem-filing", "operation.filing", 'a', now);
    let outcome = store
        .put_service_snapshot_and_operation_with_history(
            &principal,
            write(&sealed(b"filed"), 1, &filing_operation, 0, &[], 0),
            &archive_write(filed.clone(), vec![filing_event.clone()]),
        )
        .await
        .ctx("filing commit")?;
    ensure!(
        matches!(outcome, AtomicServiceOperationOutcome::Committed { revision } if revision.0 == 2),
        "filing commit: {outcome:?}"
    );
    let approved = decided(&filed, "approved", "operation.approval");
    let rollback = operation(
        "idem-approval-rollback",
        "operation.approval-rollback",
        'd',
        now + 1,
    );
    let refused = store
        .put_service_snapshot_and_operation_with_history(
            &principal,
            write(&sealed(b"approval-rollback"), 2, &rollback, 0, &[], 0),
            &archive_write(approved.clone(), vec![filing_event.clone()]),
        )
        .await;
    ensure!(
        matches!(refused, Err(StoreError::IdempotencyConflict { .. })),
        "a decision whose history conflicts refuses: {refused:?}"
    );
    ensure!(
        store
            .get_operation(&principal, &rollback.key)
            .await
            .ctx("rollback operation")?
            .is_none(),
        "the refused decision binds no operation"
    );
    ensure_eq!(
        store
            .registration_archives(
                &principal,
                &filed.application_id,
                &filed.key_id,
                &filed.verifying_key
            )
            .await
            .ctx("archives")?,
        vec![filed.clone()],
        "the refused decision leaves the pending filing"
    );
    let approval = operation("idem-approval", "operation.approval", 'c', now + 1);
    let outcome = store
        .put_service_snapshot_and_operation_with_history(
            &principal,
            write(&sealed(b"approved"), 2, &approval, 0, &[], 0),
            &archive_write(
                approved.clone(),
                vec![history_event(
                    "archive-history-approved",
                    scope,
                    now + 1,
                    BusinessEventKind::RegistrationApproved,
                )],
            ),
        )
        .await
        .ctx("approval commit")?;
    ensure!(
        matches!(outcome, AtomicServiceOperationOutcome::Committed { revision } if revision.0 == 3),
        "approval commit: {outcome:?}"
    );
    ensure_eq!(
        store
            .registration_archives(
                &principal,
                &filed.application_id,
                &filed.key_id,
                &filed.verifying_key
            )
            .await
            .ctx("archives")?,
        vec![approved.clone()],
        "the decision replaces the pending row whole"
    );
    ensure_eq!(
        store
            .get_registration_archive(&principal, &filed.request_id)
            .await
            .ctx("archive")?,
        Some(approved),
        "point read"
    );
    ensure!(
        store
            .get_registration_archive(&principal, "request.missing")
            .await
            .ctx("missing")?
            .is_none(),
        "missing request"
    );
    ensure!(
        store
            .get_registration_archive(&operator("operator-archive-other")?, &filed.request_id)
            .await
            .ctx("other operator")?
            .is_none(),
        "archives are operator-partitioned"
    );
    let refused = store.get_registration_archive(&principal, "").await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "an empty request id refuses: {refused:?}"
    );
    Ok(())
}

/// One outcome per re-decision: the same status again is convergent (a new operation commits
/// and the first ruling stands), a different status is `RecordRefused` and writes nothing, and
/// a decision without its filing is `RecordRefused`.
pub async fn check_registration_redecision_outcomes<S: Store>(store: &S) -> Outcome {
    let principal = operator("operator-archive-redecision")?;
    let now = wall_clock()?;
    let filed = filing(&principal, "request.redecision", now);
    store
        .put_service_snapshot(&principal, &sealed(b"genesis"), None)
        .await
        .ctx("genesis")?;
    store
        .put_service_snapshot_and_operation_with_history(
            &principal,
            write(
                &sealed(b"filed"),
                1,
                &operation("file", "file", 'a', now),
                0,
                &[],
                0,
            ),
            &archive_write(filed.clone(), Vec::new()),
        )
        .await
        .ctx("filing")?;
    let approved = decided(&filed, "approved", "approve");
    store
        .put_service_snapshot_and_operation_with_history(
            &principal,
            write(
                &sealed(b"approved"),
                2,
                &operation("approve", "approve", 'b', now),
                0,
                &[],
                0,
            ),
            &archive_write(approved.clone(), Vec::new()),
        )
        .await
        .ctx("approval")?;
    let mut confirm = decided(&filed, "approved", "confirm");
    confirm.retention_deadline_unix_seconds += 50;
    let outcome = store
        .put_service_snapshot_and_operation_with_history(
            &principal,
            write(
                &sealed(b"confirmed"),
                3,
                &operation("confirm", "confirm", 'c', now),
                0,
                &[],
                0,
            ),
            &archive_write(confirm, Vec::new()),
        )
        .await
        .ctx("convergent re-decision")?;
    ensure!(
        matches!(outcome, AtomicServiceOperationOutcome::Committed { revision } if revision.0 == 4),
        "a convergent re-decision commits: {outcome:?}"
    );
    ensure_eq!(
        store
            .get_registration_archive(&principal, &filed.request_id)
            .await
            .ctx("archive")?,
        Some(approved.clone()),
        "the first ruling stands"
    );
    let refusal = operation("refuse", "refuse", 'd', now);
    let refused = store
        .put_service_snapshot_and_operation_with_history(
            &principal,
            write(&sealed(b"refused"), 4, &refusal, 0, &[], 0),
            &archive_write(decided(&filed, "refused", "refuse"), Vec::new()),
        )
        .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a different re-decision is RecordRefused: {refused:?}"
    );
    ensure!(
        store
            .get_operation(&principal, &refusal.key)
            .await
            .ctx("refused operation")?
            .is_none(),
        "the refused re-decision binds no operation"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("snapshot")?
            .ctx("stored snapshot")?
            .revision
            .0,
        4,
        "the refused re-decision publishes nothing"
    );
    ensure_eq!(
        store
            .get_registration_archive(&principal, &filed.request_id)
            .await
            .ctx("archive")?,
        Some(approved),
        "the ruling is unchanged"
    );
    let orphan = operation("orphan", "orphan", 'e', now);
    let refused = store
        .put_service_snapshot_and_operation_with_history(
            &principal,
            write(&sealed(b"orphan"), 4, &orphan, 0, &[], 0),
            &archive_write(
                decided(
                    &filing(&principal, "request.unfiled", now),
                    "approved",
                    "orphan",
                ),
                Vec::new(),
            ),
        )
        .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a decision without its filing is RecordRefused: {refused:?}"
    );
    Ok(())
}

/// The retention rule for archives: a committed operation purges only its own operator's
/// expired archives, never another operator's.
pub async fn check_commit_purges_only_its_own_operators_expired_archives<S: Store>(
    store: &S,
) -> Outcome {
    let owner = operator("operator-retention-owner")?;
    let neighbour = operator("operator-retention-neighbour")?;
    for principal in [&owner, &neighbour] {
        store
            .put_service_snapshot(principal, &sealed(b"genesis"), None)
            .await
            .ctx("genesis")?;
    }
    let mut expired = filing(&owner, "request.expired", 100);
    expired.retention_deadline_unix_seconds = 200;
    store
        .put_service_snapshot_and_operation_with_history(
            &owner,
            write(
                &sealed(b"filed"),
                1,
                &operation("file", "file", 'a', 100),
                0,
                &[],
                0,
            ),
            &archive_write(expired.clone(), Vec::new()),
        )
        .await
        .ctx("expired filing")?;
    ensure_eq!(
        store
            .get_registration_archive(&owner, &expired.request_id)
            .await
            .ctx("archive")?,
        Some(expired.clone()),
        "a commit never purges the archive it writes"
    );
    store
        .put_service_snapshot_and_operation(
            &neighbour,
            write(
                &sealed(b"neighbour"),
                1,
                &operation("other", "other", 'b', 100),
                0,
                &[],
                0,
            ),
        )
        .await
        .ctx("neighbour commit")?;
    ensure_eq!(
        store
            .get_registration_archive(&owner, &expired.request_id)
            .await
            .ctx("archive")?,
        Some(expired.clone()),
        "another operator's commit leaves this operator's archives"
    );
    store
        .put_service_snapshot_and_operation(
            &owner,
            write(
                &sealed(b"owner"),
                2,
                &operation("next", "next", 'c', 100),
                0,
                &[],
                0,
            ),
        )
        .await
        .ctx("owner commit")?;
    ensure!(
        store
            .get_registration_archive(&owner, &expired.request_id)
            .await
            .ctx("archive")?
            .is_none(),
        "the owner's next commit purges its expired archive"
    );
    Ok(())
}

fn challenge(
    principal: &OperatorPrincipal,
    challenge_id: &str,
    issued_at: u64,
) -> StatusChallengeRecord {
    StatusChallengeRecord {
        operator_principal: principal.to_string(),
        challenge_id: challenge_id.to_owned(),
        application_id: "application.status".to_owned(),
        key_id: "key.status".to_owned(),
        verifying_key: [9; 32],
        nonce_digest: super::support::digest('e'),
        issued_at_unix_seconds: issued_at,
        expires_at_unix_seconds: issued_at + 100,
    }
}

/// The retention rule for challenges: every insert purges its own operator's challenges that
/// expired before the new challenge's issue time, at most [`MAX_AUXILIARY_PURGE_PER_COMMIT`],
/// oldest expiry first; other operators' challenges are untouched. A duplicate id conflicts.
pub async fn check_status_challenge_insert_purges_expired_challenges<S: ServiceStateStore>(
    store: &S,
) -> Outcome {
    let owner = operator("operator-challenge-owner")?;
    let neighbour = operator("operator-challenge-neighbour")?;
    // Every seeded challenge shares one issue time, so no seeding insert purges another; the
    // last one expires latest, so oldest-first purging leaves exactly it.
    for index in 0..=MAX_AUXILIARY_PURGE_PER_COMMIT {
        let mut seeded = challenge(&owner, &format!("old-{index:04}"), 100);
        if index == MAX_AUXILIARY_PURGE_PER_COMMIT {
            seeded.expires_at_unix_seconds += 10;
        }
        store
            .put_status_challenge(&owner, &seeded)
            .await
            .ctx("expired challenge")?;
    }
    let foreign = challenge(&neighbour, "foreign", 100);
    store
        .put_status_challenge(&neighbour, &foreign)
        .await
        .ctx("neighbour challenge")?;
    let duplicate = store
        .put_status_challenge(&owner, &challenge(&owner, "old-0000", 100))
        .await;
    ensure!(
        matches!(duplicate, Err(StoreError::IdempotencyConflict { .. })),
        "a duplicate challenge id conflicts: {duplicate:?}"
    );
    let live = challenge(&owner, "live", 10_000);
    store
        .put_status_challenge(&owner, &live)
        .await
        .ctx("live challenge")?;
    for index in 0..MAX_AUXILIARY_PURGE_PER_COMMIT {
        ensure!(
            store
                .get_status_challenge(&owner, &format!("old-{index:04}"))
                .await
                .ctx("purged read")?
                .is_none(),
            "expired challenge {index} below the cap must be purged by the insert"
        );
    }
    ensure!(
        store
            .get_status_challenge(&owner, &format!("old-{MAX_AUXILIARY_PURGE_PER_COMMIT:04}"))
            .await
            .ctx("newest expired read")?
            .is_some(),
        "the newest expired challenge above the cap waits for a later insert"
    );
    ensure_eq!(
        store
            .get_status_challenge(&owner, "live")
            .await
            .ctx("live read")?,
        Some(live),
        "the new challenge is stored"
    );
    ensure_eq!(
        store
            .get_status_challenge(&neighbour, "foreign")
            .await
            .ctx("foreign read")?,
        Some(foreign),
        "another operator's challenges are untouched"
    );
    store
        .put_status_challenge(&owner, &challenge(&owner, "later", 10_001))
        .await
        .ctx("later challenge")?;
    ensure!(
        store
            .get_status_challenge(&owner, &format!("old-{MAX_AUXILIARY_PURGE_PER_COMMIT:04}"))
            .await
            .ctx("drained read")?
            .is_none(),
        "a later insert drains the remainder"
    );
    Ok(())
}

fn session(
    principal: &OperatorPrincipal,
    verifier: char,
    family: &str,
    expires: u64,
) -> SubjectSessionRecord {
    SubjectSessionRecord {
        operator_principal: principal.as_str().to_owned(),
        verifier: verifier.to_string().repeat(64),
        verifier_key_version: 1,
        family: family.to_owned(),
        application_id: "app.one".to_owned(),
        class: "ordinary".to_owned(),
        anchor: b"{\"opaque\":true}".to_vec(),
        issued_at_unix_seconds: 1_000,
        last_used_at_unix_seconds: 1_000,
        idle_timeout_seconds: 900,
        absolute_expires_at_unix_seconds: expires,
        revoked_at_unix_seconds: None,
        revocation_reason: None,
    }
}

/// Sessions persist, touch monotonically, revoke one or a family, and purge expired rows
/// inside their operator.
pub async fn check_subject_sessions_persist_revoke_and_purge<S: ServiceStateStore>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-subject-sessions")?;
    let a = session(&principal, 'a', "membership.one", 1_000 + 8 * 3_600);
    let b = session(&principal, 'b', "membership.one", 1_000 + 8 * 3_600);
    let c = session(&principal, 'c', "membership.two", 1_100);
    for row in [&a, &b, &c] {
        store
            .put_subject_session(&principal, row)
            .await
            .ctx("put session")?;
    }
    let duplicate = store.put_subject_session(&principal, &a).await;
    ensure!(
        matches!(duplicate, Err(StoreError::IdempotencyConflict { .. })),
        "a duplicate verifier conflicts: {duplicate:?}"
    );
    let mut malformed = a.clone();
    malformed.verifier = "not-hex".to_owned();
    let refused = store.put_subject_session(&principal, &malformed).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a malformed verifier refuses: {refused:?}"
    );
    ensure!(
        store
            .touch_subject_session(&principal, &a.verifier, 1_200)
            .await
            .ctx("touch")?,
        "touch a live session"
    );
    ensure!(
        store
            .touch_subject_session(&principal, &a.verifier, 1_100)
            .await
            .ctx("touch back")?,
        "an earlier touch still reports a live session"
    );
    ensure_eq!(
        store
            .get_subject_session(&principal, &a.verifier)
            .await
            .ctx("read")?
            .map(|row| row.last_used_at_unix_seconds),
        Some(1_200),
        "touch never moves last use backwards"
    );
    ensure!(
        store
            .revoke_subject_session(&principal, &c.verifier, "logout", 1_150)
            .await
            .ctx("revoke")?,
        "revoke a live session"
    );
    ensure!(
        !store
            .revoke_subject_session(&principal, &c.verifier, "logout", 1_151)
            .await
            .ctx("revoke again")?,
        "a second revoke reports false"
    );
    ensure!(
        !store
            .touch_subject_session(&principal, &c.verifier, 1_160)
            .await
            .ctx("touch revoked")?,
        "a revoked session cannot be touched"
    );
    ensure_eq!(
        store
            .revoke_subject_session_family(&principal, "membership.one", "epoch-changed", 1_300)
            .await
            .ctx("family revoke")?,
        2,
        "family revoke counts live sessions"
    );
    let revoked = store
        .get_subject_session(&principal, &b.verifier)
        .await
        .ctx("read")?
        .ctx("family member")?;
    ensure_eq!(
        (revoked.revoked_at_unix_seconds, revoked.revocation_reason),
        (Some(1_300), Some("epoch-changed".to_owned())),
        "family revocation recorded"
    );
    ensure_eq!(
        store
            .purge_subject_sessions(&principal, 2_000)
            .await
            .ctx("purge")?,
        1,
        "purge deletes expired sessions"
    );
    ensure!(
        store
            .get_subject_session(&principal, &c.verifier)
            .await
            .ctx("purged read")?
            .is_none(),
        "the expired session is gone"
    );
    ensure!(
        store
            .get_subject_session(&principal, &a.verifier)
            .await
            .ctx("kept read")?
            .is_some(),
        "a live session is kept"
    );
    ensure!(
        store
            .get_subject_session(&operator("operator-other")?, &a.verifier)
            .await
            .ctx("other operator")?
            .is_none(),
        "sessions are operator-partitioned"
    );
    Ok(())
}

/// The contract's session bounds are exactly the schema's: class, revocation reason and
/// verifier key version outside them are `RecordRefused`, for stored records and for the
/// reason a revocation writes; nothing is stored or revoked by a refused call.
pub async fn check_subject_session_bounds_are_refused<S: ServiceStateStore>(store: &S) -> Outcome {
    let principal = operator("operator-subject-session-bounds")?;
    let base = session(&principal, 'd', "membership.bounds", 1_000 + 3_600);
    let mut accepted = Vec::new();
    let mut at_bounds = base.clone();
    at_bounds.verifier = "e".repeat(64);
    at_bounds.class = "c".repeat(MAX_SUBJECT_SESSION_CLASS_BYTES);
    at_bounds.verifier_key_version = MAX_SUBJECT_SESSION_VERIFIER_KEY_VERSION;
    at_bounds.revoked_at_unix_seconds = Some(1_001);
    at_bounds.revocation_reason = Some("r".repeat(MAX_SUBJECT_SESSION_REVOCATION_REASON_BYTES));
    accepted.push(at_bounds);
    for row in &accepted {
        store
            .put_subject_session(&principal, row)
            .await
            .ctx("session at the bounds")?;
    }
    let mut refused_rows = Vec::new();
    let mut long_class = base.clone();
    long_class.class = "c".repeat(MAX_SUBJECT_SESSION_CLASS_BYTES + 1);
    refused_rows.push(("class", long_class));
    let mut long_reason = base.clone();
    long_reason.revoked_at_unix_seconds = Some(1_001);
    long_reason.revocation_reason =
        Some("r".repeat(MAX_SUBJECT_SESSION_REVOCATION_REASON_BYTES + 1));
    refused_rows.push(("revocation reason", long_reason));
    for version in [0, MAX_SUBJECT_SESSION_VERIFIER_KEY_VERSION + 1, u16::MAX] {
        let mut row = base.clone();
        row.verifier_key_version = version;
        refused_rows.push(("verifier key version", row));
    }
    for (label, row) in refused_rows {
        let refused = store.put_subject_session(&principal, &row).await;
        ensure!(
            matches!(refused, Err(StoreError::RecordRefused { .. })),
            "{label} out of bounds must be RecordRefused: {refused:?}"
        );
        ensure!(
            store
                .get_subject_session(&principal, &row.verifier)
                .await
                .ctx("refused read")?
                .is_none(),
            "{label}: nothing stored"
        );
    }
    store
        .put_subject_session(&principal, &base)
        .await
        .ctx("live session")?;
    let long = "r".repeat(MAX_SUBJECT_SESSION_REVOCATION_REASON_BYTES + 1);
    for (label, refused) in [
        (
            "revoke with a long reason",
            store
                .revoke_subject_session(&principal, &base.verifier, &long, 1_100)
                .await
                .map(u64::from),
        ),
        (
            "revoke with an empty reason",
            store
                .revoke_subject_session(&principal, &base.verifier, "", 1_100)
                .await
                .map(u64::from),
        ),
        (
            "family revoke with a long reason",
            store
                .revoke_subject_session_family(&principal, &base.family, &long, 1_100)
                .await,
        ),
    ] {
        ensure!(
            matches!(refused, Err(StoreError::RecordRefused { .. })),
            "{label} must be RecordRefused: {refused:?}"
        );
    }
    ensure_eq!(
        store
            .get_subject_session(&principal, &base.verifier)
            .await
            .ctx("read")?
            .ctx("live session")?
            .revoked_at_unix_seconds,
        None,
        "a refused revocation revokes nothing"
    );
    ensure!(
        store
            .revoke_subject_session(
                &principal,
                &base.verifier,
                &"r".repeat(MAX_SUBJECT_SESSION_REVOCATION_REASON_BYTES),
                1_100
            )
            .await
            .ctx("revoke at the bound")?,
        "a reason at the bound revokes"
    );
    Ok(())
}

/// The retention rule for sessions: one purge deletes at most
/// [`MAX_AUXILIARY_PURGE_PER_COMMIT`] expired sessions, oldest absolute expiry first, whatever
/// their verifier order.
pub async fn check_subject_session_purge_is_capped_oldest_first<S: ServiceStateStore>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-subject-session-purge")?;
    let expired = MAX_AUXILIARY_PURGE_PER_COMMIT + 1;
    // Verifier order runs opposite to expiry order, so a key-order purge would keep the oldest.
    let verifier = |index: usize| format!("{:064x}", expired - index);
    for index in 0..expired {
        let mut row = session(&principal, 'a', "membership.purge", 1_100 + index as u64);
        row.verifier = verifier(index);
        store
            .put_subject_session(&principal, &row)
            .await
            .ctx("expired session")?;
    }
    ensure_eq!(
        store
            .purge_subject_sessions(&principal, 10_000)
            .await
            .ctx("purge")?,
        MAX_AUXILIARY_PURGE_PER_COMMIT as u64,
        "one purge is capped"
    );
    for index in 0..MAX_AUXILIARY_PURGE_PER_COMMIT {
        ensure!(
            store
                .get_subject_session(&principal, &verifier(index))
                .await
                .ctx("purged read")?
                .is_none(),
            "session {index} expired earlier and must be purged first"
        );
    }
    ensure!(
        store
            .get_subject_session(&principal, &verifier(MAX_AUXILIARY_PURGE_PER_COMMIT))
            .await
            .ctx("newest read")?
            .is_some(),
        "the latest-expiring session waits for the next purge"
    );
    ensure_eq!(
        store
            .purge_subject_sessions(&principal, 10_000)
            .await
            .ctx("second purge")?,
        1,
        "the next purge drains the remainder"
    );
    Ok(())
}
