//! Business history: scope visibility, cursors, bounded scan windows, retention and atomicity.
//!
//! History has one write path, an authority commit that carries an operation; the suites append
//! through [`append_history`], which commits the rows with a fresh receipt and advances the head.

use super::support::{
    Ctx, Outcome, append_history, commit_operation_with_history, history_event, operation,
    operator, publish_head, sealed, tenant, workload, write,
};
use crate::{
    BusinessEventKind, BusinessHistoryEvent, BusinessHistoryQuery, BusinessHistoryWrite,
    HistoryScope, MAX_BUSINESS_HISTORY_PAGE, MAX_BUSINESS_HISTORY_SCAN_WINDOW, SnapshotRevision,
    Store, StoreError,
};

fn query(scope: HistoryScope, limit: u16) -> BusinessHistoryQuery {
    BusinessHistoryQuery {
        scope,
        cursor_position: None,
        upper_revision: None,
        limit,
        kind: None,
        state: None,
        from_unix_seconds: None,
        to_unix_seconds: None,
        identifier: None,
        retention_before_unix_seconds: 0,
    }
}

/// Every page of `query`, following continuation cursors, as event ids.
async fn all_pages<S: Store>(
    store: &S,
    principal: &ratahq_engine::OperatorPrincipal,
    mut query: BusinessHistoryQuery,
) -> Result<(Vec<String>, usize), String> {
    let mut ids = Vec::new();
    let mut pages = 0;
    loop {
        let page = store
            .business_history(principal, &query)
            .await
            .ctx("history page")?;
        pages += 1;
        ids.extend(page.events.iter().map(|event| event.event_id.clone()));
        let Some(cursor) = page.next_cursor_position else {
            return Ok((ids, pages));
        };
        ensure!(
            cursor > query.cursor_position.unwrap_or(0),
            "cursor {cursor} does not advance past {:?}",
            query.cursor_position
        );
        query.cursor_position = Some(cursor);
        query.upper_revision = Some(page.upper_revision);
    }
}

/// History rows are written under a workload scope only; `Tenant` is a query scope. A row is
/// visible to a query whose scope contains it: its own workload, or its tenant.
pub async fn check_history_rows_are_workload_scoped<S: Store>(store: &S) -> Outcome {
    let principal = operator("operator-history-scope")?;
    publish_head(store, &principal, &sealed(b"history-scope"), None)
        .await
        .ctx("genesis")?;
    let own = workload("client.one", "application.one", "tenant.one");
    let sibling = workload("client.two", "application.two", "tenant.one");
    let foreign = workload("client.one", "application.one", "tenant.two");
    let tenant_row = history_event(
        "history-tenant-row",
        tenant("tenant.one"),
        100,
        BusinessEventKind::ClaimSubmitted,
    );
    let op = operation("history-scope", "history-scope", 'a', 100);
    let refused = commit_operation_with_history(
        store,
        &principal,
        write(&sealed(b"history-scope-2"), 1, &op, 0, &[], 0),
        &BusinessHistoryWrite {
            events: vec![tenant_row.clone()],
            retention_before_unix_seconds: 0,
            registration_archive: None,
        },
    )
    .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a tenant-scoped row is refused in an atomic commit: {refused:?}"
    );
    ensure!(
        store
            .get_operation(&principal, &op.key)
            .await
            .ctx("refused operation")?
            .is_none(),
        "the refused commit binds no operation"
    );
    ensure!(
        store
            .business_history_detail(&principal, &tenant("tenant.one"), &tenant_row.event_id, 0)
            .await
            .ctx("tenant row detail")?
            .is_none(),
        "the refused row is not stored"
    );
    let row = history_event(
        "history-workload-row",
        own.clone(),
        100,
        BusinessEventKind::ClaimSubmitted,
    );
    append_history(store, &principal, std::slice::from_ref(&row), 0)
        .await
        .ctx("workload row")?;
    for (scope, visible) in [
        (own.clone(), true),
        (tenant("tenant.one"), true),
        (sibling, false),
        (foreign, false),
        (tenant("tenant.two"), false),
    ] {
        let listed = store
            .business_history(&principal, &query(scope.clone(), 10))
            .await
            .ctx("list")?
            .events
            .iter()
            .any(|event| event.event_id == row.event_id);
        let detailed = store
            .business_history_detail(&principal, &scope, &row.event_id, 0)
            .await
            .ctx("detail")?
            .is_some();
        ensure!(
            listed == visible && detailed == visible,
            "{scope:?}: list={listed} detail={detailed}, expected {visible}"
        );
    }
    Ok(())
}

/// A tenant read lists every workload of the tenant in position order, and its cursor is the
/// last returned position.
pub async fn check_business_history_tenant_reads_use_the_last_returned_cursor<S: Store>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-history")?;
    append_history(
        store,
        &principal,
        &[
            history_event(
                "event-history-1",
                workload("client-history", "application-history", "tenant-history"),
                100,
                BusinessEventKind::ClaimSubmitted,
            ),
            history_event(
                "event-history-2",
                workload("client-other", "application-other", "tenant-history"),
                101,
                BusinessEventKind::ClaimSubmitted,
            ),
        ],
        0,
    )
    .await
    .ctx("append")?;
    let first = store
        .business_history(&principal, &query(tenant("tenant-history"), 1))
        .await
        .ctx("first page")?;
    ensure_eq!(
        first
            .events
            .iter()
            .map(|event| event.event_id.as_str())
            .collect::<Vec<_>>(),
        vec!["event-history-1"],
        "first page"
    );
    ensure_eq!(
        first.next_cursor_position,
        Some(first.events[0].event_position),
        "the cursor is the last returned position"
    );
    let second = store
        .business_history(
            &principal,
            &BusinessHistoryQuery {
                cursor_position: first.next_cursor_position,
                upper_revision: Some(first.upper_revision),
                ..query(tenant("tenant-history"), 1)
            },
        )
        .await
        .ctx("second page")?;
    ensure_eq!(
        second
            .events
            .iter()
            .map(|event| event.event_id.as_str())
            .collect::<Vec<_>>(),
        vec!["event-history-2"],
        "second page"
    );
    ensure_eq!(second.next_cursor_position, None, "last page");
    Ok(())
}

/// A selective filter examines at most [`MAX_BUSINESS_HISTORY_SCAN_WINDOW`] tenant rows per
/// page: a page may come back short or empty with a continuation cursor, and following the
/// cursors yields exactly the matches.
pub async fn check_business_history_selective_filters_scan_bounded_windows<S: Store>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-history-scan-window")?;
    publish_head(store, &principal, &sealed(b"history-scan-window"), None)
        .await
        .ctx("genesis")?;
    let window = MAX_BUSINESS_HISTORY_SCAN_WINDOW;
    let scope = workload("client.window", "application.window", "tenant.window");
    let foreign = workload("client.window", "application.window", "tenant.window.other");
    let mut events = Vec::new();
    for index in 0..(2 * window + 50) {
        let mut event = history_event(
            &format!("window-{index}"),
            if index % 7 == 3 {
                foreign.clone()
            } else {
                scope.clone()
            },
            200,
            if index % 500 == 499 {
                BusinessEventKind::LifecycleChanged
            } else {
                BusinessEventKind::ClaimSubmitted
            },
        );
        event.summary.idempotency_key = None;
        if index == 1_234 || index == 2 * window + 10 {
            event.summary.idempotency_key = Some(format!("needle-{index}"));
        }
        events.push(event);
    }
    for chunk in events.chunks(400) {
        append_history(store, &principal, chunk, 0)
            .await
            .ctx("append")?;
    }
    let tenant_rows = events
        .iter()
        .filter(|event| event.scope.tenant_id() == "tenant.window")
        .count();
    let base = query(tenant("tenant.window"), 20);
    let lifecycle = events
        .iter()
        .filter(|event| {
            event.scope.tenant_id() == "tenant.window"
                && event.kind == BusinessEventKind::LifecycleChanged
        })
        .map(|event| event.event_id.clone())
        .collect::<Vec<_>>();
    for (filtered, expected) in [
        (
            BusinessHistoryQuery {
                identifier: Some("needle".to_owned()),
                ..base.clone()
            },
            vec![
                "window-1234".to_owned(),
                format!("window-{}", 2 * window + 10),
            ],
        ),
        (
            BusinessHistoryQuery {
                identifier: Some("no-such-identifier".to_owned()),
                ..base.clone()
            },
            Vec::new(),
        ),
        (
            BusinessHistoryQuery {
                kind: Some(BusinessEventKind::LifecycleChanged),
                ..base.clone()
            },
            lifecycle,
        ),
    ] {
        let label = format!("{:?}/{:?}", filtered.identifier, filtered.kind);
        let (ids, pages) = all_pages(store, &principal, filtered).await?;
        ensure_eq!(ids, expected, "{label}");
        ensure!(
            pages <= tenant_rows.div_ceil(window) + 1,
            "{label}: {pages} pages"
        );
    }
    let empty = store
        .business_history(
            &principal,
            &BusinessHistoryQuery {
                identifier: Some("no-such-identifier".to_owned()),
                ..base.clone()
            },
        )
        .await
        .ctx("first window")?;
    ensure!(
        empty.events.is_empty(),
        "no match in the first window: {:?}",
        empty.events
    );
    let first_window_last = events
        .iter()
        .enumerate()
        .filter(|(_, event)| event.scope.tenant_id() == "tenant.window")
        .nth(window - 1)
        .map(|(index, _)| index as u64 + 1)
        .ctx("first window boundary")?;
    ensure_eq!(
        empty.next_cursor_position,
        Some(first_window_last),
        "an exhausted window continues after its last examined position"
    );
    let unfiltered = store
        .business_history(
            &principal,
            &BusinessHistoryQuery {
                scope: scope.clone(),
                ..query(scope.clone(), MAX_BUSINESS_HISTORY_PAGE)
            },
        )
        .await
        .ctx("unfiltered")?;
    ensure_eq!(
        unfiltered.events.len(),
        usize::from(MAX_BUSINESS_HISTORY_PAGE),
        "a full page"
    );
    ensure_eq!(
        unfiltered.next_cursor_position,
        unfiltered.events.last().map(|event| event.event_position),
        "a full page continues after its last row"
    );
    Ok(())
}

/// Reads apply the server-derived retention cutoff to list and detail alike, the page reports
/// it, a later commit physically purges rows past its own cutoff, and positions never repeat.
pub async fn check_business_history_reads_apply_retention_cutoff<S: Store>(store: &S) -> Outcome {
    let principal = operator("operator-history-retention")?;
    let scope = workload("client.one", "application.one", "tenant-history-retention");
    let old = history_event(
        "event-history-old",
        scope.clone(),
        100,
        BusinessEventKind::ClaimSubmitted,
    );
    let current = history_event(
        "event-history-current",
        scope.clone(),
        200,
        BusinessEventKind::LifecycleChanged,
    );
    publish_head(store, &principal, &sealed(b"retention-state-1"), None)
        .await
        .ctx("genesis")?;
    publish_head(
        store,
        &principal,
        &sealed(b"retention-state-2"),
        Some(SnapshotRevision(1)),
    )
    .await
    .ctx("second snapshot")?;
    ensure_eq!(
        append_history(store, &principal, &[old.clone(), current.clone()], 0)
            .await
            .ctx("append")?,
        SnapshotRevision(3),
        "the history commit"
    );
    publish_head(
        store,
        &principal,
        &sealed(b"retention-state-4"),
        Some(SnapshotRevision(3)),
    )
    .await
    .ctx("fourth snapshot")?;
    let retained = BusinessHistoryQuery {
        retention_before_unix_seconds: 150,
        ..query(tenant("tenant-history-retention"), 50)
    };
    let page = store
        .business_history(&principal, &retained)
        .await
        .ctx("page")?;
    ensure_eq!(page.retention_before_unix_seconds, 150, "reported cutoff");
    ensure_eq!(page.upper_revision, 4, "upper revision defaults to current");
    ensure_eq!(page.events.len(), 1, "one retained event");
    ensure_eq!(page.events[0].event_id, current.event_id, "retained event");
    ensure_eq!(page.events[0].event_position, 2, "retained position");
    ensure_eq!(
        page.events[0].recorded_at_unix_seconds,
        current.recorded_at_unix_seconds,
        "recorded time"
    );
    ensure_eq!(
        page.events[0].coverage_revision,
        3,
        "coverage defaults to the revision of the commit that appended it"
    );
    ensure!(
        store
            .business_history_detail(&principal, &retained.scope, &old.event_id, 150)
            .await
            .ctx("old detail")?
            .is_none(),
        "detail applies the cutoff"
    );
    let detail = store
        .business_history_detail(&principal, &retained.scope, &current.event_id, 150)
        .await
        .ctx("current detail")?
        .ctx("retained detail")?;
    ensure_eq!(detail.event_position, 2, "detail position");
    let purging = history_event(
        "event-history-purging",
        scope.clone(),
        300,
        BusinessEventKind::LifecycleChanged,
    );
    append_history(store, &principal, std::slice::from_ref(&purging), 250)
        .await
        .ctx("purging append")?;
    ensure!(
        store
            .business_history_detail(&principal, &retained.scope, &old.event_id, 0)
            .await
            .ctx("purged detail")?
            .is_none(),
        "a commit with a cutoff purges older rows physically"
    );
    let after_purge = history_event(
        "event-history-after-purge",
        scope,
        400,
        BusinessEventKind::LifecycleChanged,
    );
    append_history(store, &principal, std::slice::from_ref(&after_purge), 0)
        .await
        .ctx("after-purge append")?;
    let resumed = store
        .business_history(
            &principal,
            &BusinessHistoryQuery {
                cursor_position: Some(3),
                retention_before_unix_seconds: 0,
                ..retained
            },
        )
        .await
        .ctx("resumed page")?;
    ensure_eq!(
        resumed
            .events
            .iter()
            .map(|event| (event.event_id.as_str(), event.event_position))
            .collect::<Vec<_>>(),
        vec![(after_purge.event_id.as_str(), 4)],
        "positions keep advancing across a purge"
    );
    Ok(())
}

/// A row that carries its own coverage revision keeps it; only a zero coverage takes the
/// revision of the commit that appends it.
pub async fn check_business_history_append_preserves_explicit_coverage_revision<S: Store>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-history-coverage")?;
    let scope = workload("client.one", "application.one", "tenant-history-coverage");
    let mut event = history_event(
        "event-history-coverage",
        scope.clone(),
        200,
        BusinessEventKind::ClaimSubmitted,
    );
    event.coverage_revision = 77;
    let defaulted = history_event(
        "event-history-coverage-default",
        scope.clone(),
        200,
        BusinessEventKind::ClaimSubmitted,
    );
    let revision = append_history(store, &principal, &[event.clone(), defaulted.clone()], 0)
        .await
        .ctx("append")?;
    let stored = store
        .business_history_detail(&principal, &scope, &event.event_id, 0)
        .await
        .ctx("detail")?
        .ctx("stored row")?;
    ensure_eq!(stored.coverage_revision, 77, "explicit coverage kept");
    ensure_eq!(
        stored.service_revision,
        revision.0,
        "the row carries its commit's revision"
    );
    let stored = store
        .business_history_detail(&principal, &scope, &defaulted.event_id, 0)
        .await
        .ctx("detail")?
        .ctx("stored row")?;
    ensure_eq!(
        stored.coverage_revision,
        revision.0,
        "zero coverage takes the commit's revision"
    );
    Ok(())
}

/// A batch whose event id repeats (inside the batch or against a stored row) refuses its whole
/// commit: no row of it is stored and it consumes no positions.
pub async fn check_history_batch_conflict_appends_nothing<S: Store>(store: &S) -> Outcome {
    let principal = operator("history-reservation-rollback")?;
    let scope = workload(
        "client.one",
        "application.one",
        "tenant-history-reservation",
    );
    let event = history_event(
        "history-reserved-event",
        scope.clone(),
        100,
        BusinessEventKind::ClaimSubmitted,
    );
    let refused = append_history(store, &principal, &[event.clone(), event.clone()], 0).await;
    ensure!(
        matches!(&refused, Err(StoreError::IdempotencyConflict { key }) if *key == event.event_id),
        "a repeated id inside one batch: {refused:?}"
    );
    ensure!(
        store
            .business_history_detail(&principal, &scope, &event.event_id, 0)
            .await
            .ctx("detail")?
            .is_none(),
        "nothing of the refused batch is stored"
    );
    append_history(store, &principal, std::slice::from_ref(&event), 0)
        .await
        .ctx("append")?;
    let stored = store
        .business_history_detail(&principal, &scope, &event.event_id, 0)
        .await
        .ctx("detail")?
        .ctx("stored row")?;
    ensure_eq!(
        stored.event_position,
        1,
        "a refused batch consumes no positions"
    );
    let rename = |id: &str| BusinessHistoryEvent {
        event_id: id.to_owned(),
        ..event.clone()
    };
    let (fresh, later) = (
        rename("fresh-around-conflict"),
        rename("later-around-conflict"),
    );
    let refused = append_history(
        store,
        &principal,
        &[fresh.clone(), event.clone(), later.clone()],
        0,
    )
    .await;
    ensure!(
        matches!(&refused, Err(StoreError::IdempotencyConflict { key }) if *key == event.event_id),
        "a batch repeating a stored id: {refused:?}"
    );
    for item in [&fresh, &later] {
        ensure!(
            store
                .business_history_detail(&principal, &scope, &item.event_id, 0)
                .await
                .ctx("detail")?
                .is_none(),
            "{} must not be stored",
            item.event_id
        );
    }
    append_history(store, &principal, &[fresh.clone(), later.clone()], 0)
        .await
        .ctx("append")?;
    for (item, position) in [(&fresh, 2), (&later, 3)] {
        ensure_eq!(
            store
                .business_history_detail(&principal, &scope, &item.event_id, 0)
                .await
                .ctx("detail")?
                .ctx("stored row")?
                .event_position,
            position,
            "{} position",
            item.event_id
        );
    }
    Ok(())
}

/// A history conflict inside an atomic commit refuses the whole commit: snapshot revision,
/// operation binding and every history row stay as they were.
pub async fn check_atomic_history_conflict_keeps_snapshot_operation_and_rows<S: Store>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-history-publish")?;
    publish_head(store, &principal, &sealed(b"history-state-1"), None)
        .await
        .ctx("genesis")?;
    let scope = workload("client.one", "application.one", "tenant-history");
    let first = operation("history-op-1", "operation-history-1", 'a', 100);
    let event = history_event(
        "event-history-publish-1",
        scope.clone(),
        100,
        BusinessEventKind::ClaimSubmitted,
    );
    commit_operation_with_history(
        store,
        &principal,
        write(&sealed(b"history-state-2"), 1, &first, 0, &[], 0),
        &BusinessHistoryWrite {
            events: vec![event.clone()],
            retention_before_unix_seconds: 0,
            registration_archive: None,
        },
    )
    .await
    .ctx("first commit")?;
    let second = operation("history-op-2", "operation-history-2", 'b', 101);
    let second_event = history_event(
        "event-history-publish-2",
        scope,
        101,
        BusinessEventKind::ClaimSubmitted,
    );
    let refused = commit_operation_with_history(
        store,
        &principal,
        write(&sealed(b"history-state-3"), 2, &second, 0, &[], 0),
        &BusinessHistoryWrite {
            events: vec![second_event, event],
            retention_before_unix_seconds: 0,
            registration_archive: None,
        },
    )
    .await;
    ensure!(
        matches!(refused, Err(StoreError::IdempotencyConflict { .. })),
        "a repeated history id refuses the commit: {refused:?}"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("snapshot")?
            .ctx("stored snapshot")?
            .revision,
        SnapshotRevision(2),
        "revision unchanged"
    );
    ensure!(
        store
            .get_operation(&principal, &second.key)
            .await
            .ctx("operation")?
            .is_none(),
        "operation not bound"
    );
    let page = store
        .business_history(&principal, &query(tenant("tenant-history"), 200))
        .await
        .ctx("history")?;
    ensure_eq!(
        page.events
            .iter()
            .map(|event| event.event_id.as_str())
            .collect::<Vec<_>>(),
        vec!["event-history-publish-1"],
        "no row of the refused commit is stored"
    );
    Ok(())
}
