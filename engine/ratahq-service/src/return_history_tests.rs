//! What business history and the receipts say about a return.

use pretty_assertions::assert_eq;
use ratahq_store::{
    BusinessHistoryEvent, BusinessHistoryQuery, HistoryScope, ServiceStateStore as _,
};

use super::*;

/// Where the adjudicators are registered.
const ADJUDICATORS: &str = "tenant-management";

impl World<'_, Memory> {
    /// The history of a return's steps that `tenant` reads, oldest first.
    async fn steps(&self, tenant: &str) -> Vec<BusinessHistoryEvent> {
        let query = BusinessHistoryQuery {
            scope: HistoryScope::Tenant {
                tenant_id: tenant.to_owned(),
            },
            cursor_position: None,
            upper_revision: None,
            limit: 200,
            kind: None,
            state: None,
            from_unix_seconds: None,
            to_unix_seconds: None,
            identifier: None,
            retention_before_unix_seconds: 0,
        };
        let mut events = self
            .database
            .store
            .business_history(&config().operator, &query)
            .await
            .unwrap()
            .events;
        events.sort_by_key(|event| event.event_position);
        events.retain(|event| {
            event.kind.as_str().contains("return")
                || event.kind.as_str().contains("leave")
                || event.kind.as_str() == "subject-left"
        });
        for event in &events {
            let text = serde_json::to_string(event).unwrap();
            assert!(!text.contains("alice") && !text.contains("ob1_"), "{text}");
        }
        events
    }

    /// The person's RataHQ account has the decision, and the product what became of its own.
    pub(super) async fn has_decided(
        &self,
        account: &ratahq_identity::MembershipId,
        product: &ratahq_identity::MembershipId,
        decision: LeaveDecision,
    ) {
        let (state, told_product) = match decision {
            LeaveDecision::Finish => ("finished", Some("subject-left")),
            // Nobody told this product of the leave.
            LeaveDecision::Cancel => ("cancelled", None),
        };
        for (id, kind) in [
            (account, Some("subject-open-leave-decided")),
            (product, told_product),
        ] {
            let membership = self.identity().membership(id).unwrap();
            let steps = self.steps(membership.tenant.as_str()).await;
            let own: Vec<_> = steps
                .iter()
                .filter(|step| step.target.resource_id == membership.handle.as_str())
                .filter(|step| step.kind.as_str() != "subject-return-completed")
                .filter(|step| step.recorded_at_unix_seconds == self.at)
                .collect();
            assert_eq!(
                own.iter()
                    .map(|step| step.kind.as_str())
                    .collect::<Vec<_>>(),
                kind.into_iter().collect::<Vec<_>>()
            );
            if id == account {
                assert_eq!(own[0].result_state, state);
            }
        }
    }

    fn account_of(&self, who: &str) -> &ratahq_identity::MembershipRecord {
        self.identity()
            .pair_reserving_membership(&subject(who), &consumer_application())
            .unwrap()
    }
}

fn told(event: &BusinessHistoryEvent) -> (&str, &str, &str) {
    (
        event.kind.as_str(),
        &event.result_state,
        &event.actor_client_id,
    )
}

/// The adjudicators read each step, who took it, and the return it was about.
#[tokio::test]
async fn the_adjudicators_history_has_every_step_of_a_return() {
    let mut world = World::new(&Memory).await;
    let id = world.waiting().await;
    world.stop(&id).await.unwrap();
    let steps = world.steps(ADJUDICATORS).await;
    assert_eq!(
        steps.iter().map(told).collect::<Vec<_>>(),
        [
            ("identity-return-notice-made", "notice-made", THIRD.0),
            ("identity-return-notice-recorded", "waiting", FIRST.0),
            ("identity-return-stopped", "stopped", THIRD.0),
        ]
    );
    for step in &steps {
        assert_eq!(step.target.resource_id, id);
        assert_eq!(
            step.summary.adjudicator_client_id.as_deref(),
            Some(step.actor_client_id.as_str())
        );
        assert!(step.operation_id.is_some());
    }
    assert_eq!(
        steps[2].summary.reason_class.as_deref(),
        Some("account-return-doubted")
    );
}

/// Nobody knows who objected with the code, so the history names nobody. Those who approved the
/// return read it.
#[tokio::test]
async fn an_objection_by_code_is_in_the_adjudicators_history() {
    let mut world = World::new(&Memory).await;
    let id = world.waiting().await;
    let code = world.objection_code(&id).await;
    world.object(&code).await.unwrap();
    let steps = world.steps(ADJUDICATORS).await;
    let last = steps.last().unwrap();
    assert_eq!(
        told(last),
        (
            "identity-return-objected",
            "stopped",
            crate::SUBJECT_ACTOR_CLIENT_ID
        )
    );
    assert_eq!(last.target.resource_id, id);
    assert_eq!(last.summary.adjudicator_client_id, None);
}

/// A completion is an act of the person at their RataHQ account.
#[tokio::test]
async fn a_completion_is_in_the_history_of_the_ratahq_account() {
    let mut world = World::new(&Memory).await;
    world.ready().await;
    world.complete(NEW).await.unwrap();
    let account = world.account_of("alice");
    let (tenant, handle) = (account.tenant.to_string(), account.handle.to_string());
    let steps = world.steps(&tenant).await;
    let last = steps.last().unwrap();
    assert_eq!(
        told(last),
        (
            "subject-return-completed",
            "active",
            crate::SUBJECT_ACTOR_CLIENT_ID
        )
    );
    assert_eq!(last.target.resource_id, handle);
}

/// The same request again shows the same code, and is no second step. Whoever asks anew is
/// recorded anew.
#[tokio::test]
async fn a_repeated_request_for_the_notice_is_one_step() {
    let mut world = World::new(&Memory).await;
    let id = world.notice_due().await;
    let command = world.step(&id, "notice-made");
    let third = world.third.clone();
    let mut answers = Vec::new();
    for _ in 0..2 {
        answers.push(
            world
                .service
                .make_identity_return_notice(&third, command.clone(), world.at)
                .await
                .unwrap(),
        );
    }
    assert!(answers[0] == answers[1]);
    let receipt = serde_json::to_string(&answers[0].receipt).unwrap();
    assert!(!receipt.contains("ob1_") && !receipt.contains(answers[0].objection_code.expose()));
    assert_eq!(world.steps(ADJUDICATORS).await.len(), 1);
    world.make_notice(&third, &id).await.unwrap();
    assert_eq!(world.steps(ADJUDICATORS).await.len(), 2);
}

/// Both adjudicators see who filed the return and who says that the person was told, and when.
#[tokio::test]
async fn the_view_shows_who_recorded_the_notice() {
    let mut world = World::new(&Memory).await;
    let id = world.waiting().await;
    let open = world.view(&id).open.unwrap();
    assert_eq!(open.proposed_by_client_id.as_deref(), Some(FIRST.0));
    assert_eq!(open.notice_recorded_by_client_id.as_deref(), Some(FIRST.0));
    assert_eq!(open.notice_recorded_at_unix_seconds, Some(world.at));
    assert!(!open.approved_without_contact);
    world.restart().await;
    assert_eq!(world.view(&id).open.unwrap(), open);
}
