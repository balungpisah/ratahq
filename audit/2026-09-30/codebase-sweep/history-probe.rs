#[tokio::test]
async fn sweep_probe_history_literal_search_parity() {
    let harness = required_harness().await;
    let pg = &harness.store;
    let memory = ratahq_store::InMemoryStore::new();
    let operator = OperatorPrincipal::new("sweep-history").unwrap();
    let events = [
        history_event(
            "ticket_1",
            "sweep-tenant",
            100,
            "op-one",
            BusinessEventKind::ClaimSubmitted,
        ),
        history_event(
            "ticketX1",
            "sweep-tenant",
            100,
            "op-two",
            BusinessEventKind::ClaimSubmitted,
        ),
    ];
    let snapshot = service_snapshot(b"sweep-history-snapshot");
    pg.put_service_snapshot(&operator, &snapshot, None)
        .await
        .unwrap();
    memory
        .put_service_snapshot(&operator, &snapshot, None)
        .await
        .unwrap();
    pg.append_business_history(&operator, &events, 0)
        .await
        .unwrap();
    memory
        .append_business_history(&operator, &events, 0)
        .await
        .unwrap();
    for (needle, expected_memory, expected_pg) in [("ticket_1", 1, 2), ("%", 0, 2), ("\\", 0, 0)] {
        let query = BusinessHistoryQuery {
            scope: HistoryScope::Tenant {
                tenant_id: "sweep-tenant".to_owned(),
            },
            cursor_position: None,
            upper_revision: None,
            limit: 50,
            kind: None,
            state: None,
            from_unix_seconds: None,
            to_unix_seconds: None,
            identifier: Some(needle.to_owned()),
            retention_before_unix_seconds: 0,
        };
        let reference = memory.business_history(&operator, &query).await.unwrap();
        let actual = pg.business_history(&operator, &query).await.unwrap();
        assert_eq!(reference.events.len(), expected_memory);
        assert_eq!(actual.events.len(), expected_pg);
        println!(
            "query={needle:?}: literal reference={} rows, PostgreSQL={} rows",
            reference.events.len(),
            actual.events.len()
        );
    }
    harness.teardown().await;
}
