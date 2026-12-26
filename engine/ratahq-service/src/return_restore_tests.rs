//! What a return's commands do when they race, when the process ends between two steps, and when
//! an older backup comes back. Each scenario runs in memory, and by name from `postgres-gate.sh`
//! in PostgreSQL.

use pretty_assertions::assert_eq;
use ratahq_identity::{ControlState, ReturnStopper};
use ratahq_test_idp::passkey::SoftwarePasskey;

use super::*;

/// Which of two commands commits first. Both processes read the same revision before.
#[derive(Clone, Copy, Debug)]
enum Order {
    First,
    Second,
    Together,
}

const ORDERS: [Order; 3] = [Order::First, Order::Second, Order::Together];

/// Run both commands from one state in two processes, and go on after a restart. Exactly one is
/// committed; the other fails at the fence, not at a rule. Answers whether it was the first.
async fn race<'b, B: Backend>(
    world: &mut World<'b, B>,
    order: Order,
    first: &impl AsyncFn(&mut World<'b, B>) -> Result<(), ServiceError>,
    second: &impl AsyncFn(&mut World<'b, B>) -> Result<(), ServiceError>,
) -> bool {
    let (first_won, lost) = race_for_one(world, order, first, second).await;
    assert!(
        !matches!(lost, ServiceError::ConsumerRefused { .. }),
        "{order:?}: {lost}"
    );
    first_won
}

/// Like [`race`], and answers how the other one failed.
async fn race_for_one<'b, B: Backend>(
    world: &mut World<'b, B>,
    order: Order,
    first: &impl AsyncFn(&mut World<'b, B>) -> Result<(), ServiceError>,
    second: &impl AsyncFn(&mut World<'b, B>) -> Result<(), ServiceError>,
) -> (bool, ServiceError) {
    let mut twin = world.twin().await;
    let (one, two) = match order {
        Order::First => {
            let one = first(world).await;
            (one, second(&mut twin).await)
        }
        Order::Second => {
            let two = second(&mut twin).await;
            (first(world).await, two)
        }
        Order::Together => tokio::join!(first(world), second(&mut twin)),
    };
    assert!(one.is_ok() != two.is_ok(), "{order:?}: {one:?} {two:?}");
    let first_won = one.is_ok();
    let lost = one.err().or(two.err()).unwrap();
    drop(twin);
    world.restart().await;
    (first_won, lost)
}

fn approvals<B: Backend>(world: &World<'_, B>) -> (usize, usize) {
    (
        world.count(|kind| matches!(kind, IdentityEventKind::ReturnApproved { .. })),
        world.count(|kind| matches!(kind, IdentityEventKind::DualControlApproved { .. })),
    )
}

async fn objection_against_completion<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        let id = world.ready().await;
        let code = world.objection_code(&id).await;
        let object = async |world: &mut World<'_, B>| world.object(&code).await;
        let complete = async |world: &mut World<'_, B>| world.complete(NEW).await.map(|_| ());
        let objected = race(&mut world, order, &object, &complete).await;
        // Whichever came second is refused now, and changes nothing.
        is_generic(object(&mut world).await);
        is_generic(complete(&mut world).await);
        assert_eq!(world.state(&id), if objected { "stopped" } else { "ended" });
        assert_eq!(world.signs_in(NEW), !objected);
        assert!(!world.signs_in("sub-alice"));
        let over = |stopped: bool| {
            world.count(|kind| match kind {
                IdentityEventKind::ReturnStopped { .. } => stopped,
                IdentityEventKind::ReturnCompleted { .. } => !stopped,
                _ => false,
            })
        };
        assert_eq!(
            (over(true), over(false)),
            (usize::from(objected), usize::from(!objected))
        );
        drop(world);
        backend.clear().await;
    }
}

async fn two_approvals_at_once<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        let first = world.first.clone();
        world.compromise("alice", &first).await.unwrap();
        let code = world.request_code(NEW);
        let filed = world.proposal("alice", &code);
        let filed = world.file(filed).await.unwrap();
        let approve = async |world: &mut World<'_, B>, token: String| {
            let approval = world.approval(&filed, &code);
            world.approve(&token, approval).await.map(|_| ())
        };
        let (second, third) = (world.second.clone(), world.third.clone());
        let by_second = async |world: &mut World<'_, B>| approve(world, second.clone()).await;
        let by_third = async |world: &mut World<'_, B>| approve(world, third.clone()).await;
        let won = race(&mut world, order, &by_second, &by_third).await;
        for token in [&second, &third] {
            is_refused(
                approve(&mut world, token.clone()).await,
                "identity-proposal-closed",
                "",
            );
        }
        assert_eq!(approvals(&world), (1, 1));
        let view = world.view(&filed.proposal_id);
        assert_eq!(view.state, "notice-due");
        assert_eq!(
            view.open.unwrap().approved_by_client_id,
            if won { SECOND.0 } else { THIRD.0 }
        );
        drop(world);
        backend.clear().await;
    }
}

/// Alice's sign-in was ended, so she is in control and cannot sign in.
async fn approval_against_compromise<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        world.end_sign_in().await;
        let code = world.request_code(NEW);
        let filed = world.proposal("alice", &code);
        let filed = world.file(filed).await.unwrap();
        let second = world.second.clone();
        let approve = async |world: &mut World<'_, B>| {
            let approval = world.approval(&filed, &code);
            world.approve(&second, approval).await.map(|_| ())
        };
        let compromise = async |world: &mut World<'_, B>| world.compromise("alice", &second).await;
        if race(&mut world, order, &approve, &compromise).await {
            assert_eq!(world.state(&filed.proposal_id), "notice-due");
            // A compromise ends the open return.
            compromise(&mut world).await.unwrap();
            assert_eq!(world.state(&filed.proposal_id), "ended");
            assert_eq!(approvals(&world), (1, 1));
        } else {
            // Whoever recorded it approves no more.
            is_refused(
                approve(&mut world).await,
                "identity-recovery-adjudicator-conflict",
                "",
            );
            assert_eq!(approvals(&world), (0, 0));
        }
        assert_eq!(world.control("alice"), ControlState::Compromised);
        world.restart().await;
        assert_eq!(world.control("alice"), ControlState::Compromised);
        drop(world);
        backend.clear().await;
    }
}

/// A code recovery makes the person controlled again only much later, and it needs no
/// adjudicator to begin, so an approval must not run beside it.
async fn approval_against_code_recovery<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        let codes = world.codes("sub-alice").await;
        let first = world.first.clone();
        world.compromise("alice", &first).await.unwrap();
        let code = world.request_code(NEW);
        let filed = world.proposal("alice", &code);
        let filed = world.file(filed).await.unwrap();
        let second = world.second.clone();
        let approve = async |world: &mut World<'_, B>| {
            let approval = world.approval(&filed, &code);
            world.approve(&second, approval).await.map(|_| ())
        };
        let recover = async |world: &mut World<'_, B>| world.begin_recovery(&codes[0]).await;
        let approved = race(&mut world, order, &approve, &recover).await;
        assert_eq!(world.control("alice"), ControlState::RecoveryHeld);
        // Whichever came second is refused by a rule now.
        assert!(matches!(
            approve(&mut world).await,
            Err(ServiceError::ConsumerRefused { .. })
        ));
        assert!(recover(&mut world).await.is_err());
        assert_eq!(
            approvals(&world),
            (usize::from(approved), usize::from(approved))
        );
        drop(world);
        backend.clear().await;
    }
}

async fn a_stop_against_an_objection_and_a_completion<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        let id = world.ready().await;
        let code = world.objection_code(&id).await;
        let object = async |world: &mut World<'_, B>| world.object(&code).await;
        let stop = async |world: &mut World<'_, B>| world.stop(&id).await.map(|_| ());
        let complete = async |world: &mut World<'_, B>| world.complete(NEW).await.map(|_| ());
        let stops = |world: &World<'_, B>| {
            world.count(|kind| matches!(kind, IdentityEventKind::ReturnStopped { .. }))
        };
        let objected = race(&mut world, order, &object, &stop).await;
        // One stop, by whoever came first.
        let by = world.view(&id).stopped.unwrap().by;
        assert_eq!(by == ReturnStopper::SomebodyWithObjectionCode, objected);
        is_generic(object(&mut world).await);
        assert!(stop(&mut world).await.is_err());
        is_generic(complete(&mut world).await);
        assert_eq!((world.state(&id).as_str(), stops(&world)), ("stopped", 1));
        drop(world);

        let mut world = World::new(backend).await;
        let id = world.ready().await;
        let stop = async |world: &mut World<'_, B>| world.stop(&id).await.map(|_| ());
        let stopped = race(&mut world, order, &stop, &complete).await;
        assert!(stop(&mut world).await.is_err());
        is_generic(complete(&mut world).await);
        assert_eq!(world.state(&id), if stopped { "stopped" } else { "ended" });
        assert_eq!(stops(&world), usize::from(stopped));
        assert_eq!(world.signs_in(NEW), !stopped);
        drop(world);
        backend.clear().await;
    }
}

async fn notice_against_objection<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        let id = world.notice_due().await;
        let code = world.objection_code(&id).await;
        let notice = async |world: &mut World<'_, B>| world.notice(&id).await.map(|_| ());
        let object = async |world: &mut World<'_, B>| world.object(&code).await;
        if race(&mut world, order, &notice, &object).await {
            assert_eq!(world.state(&id), "waiting");
            // The objection holds during the wait too.
            object(&mut world).await.unwrap();
        }
        assert_eq!(world.state(&id), "stopped");
        assert!(notice(&mut world).await.is_err());
        world.pass(RETURN_WAIT_SECONDS).await;
        is_generic(world.complete(NEW).await);
        drop(world);
        backend.clear().await;
    }
}

/// A leave of the RataHQ account that the person themselves begins.
async fn leave_against_compromise<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        let session = world.login("sub-alice").await.unwrap();
        let session = world
            .confirm("sub-alice", session, StepUpAction::Leave)
            .await;
        let first = world.first.clone();
        let linked = world.leaves_all("alice");
        assert_eq!(linked.len(), 1);
        let compromise = async |world: &mut World<'_, B>| world.compromise("alice", &first).await;
        let leave = async |world: &mut World<'_, B>| {
            world
                .service
                .subject_leave(
                    &session.handle,
                    &session.csrf_token,
                    &fresh_key(),
                    &linked,
                    world.at,
                )
                .await
                .map(|_| ())
        };
        let compromised = race(&mut world, order, &compromise, &leave).await;
        // The session of a compromised person begins no leave.
        assert!(leave(&mut world).await.is_err());
        if !compromised {
            compromise(&mut world).await.unwrap();
        }
        // A leave that came first has to be named in the return.
        let bare = world.proposal("alice", &world.request_code(NEW));
        let filed = world.file(bare).await;
        if compromised {
            filed.unwrap();
        } else {
            is_refused(filed, REFUSED, "open leave");
        }
        drop(world);
        backend.clear().await;
    }
}

/// Nobody without a sign-in begins a leave, so this stands for a session of the person's.
async fn leave_against_approval_and_completion<B: Backend>(backend: &B) {
    for order in ORDERS {
        for core in [true, false] {
            for completion in [false, true] {
                let mut world = World::new(backend).await;
                leave_against(&mut world, order, core, completion).await;
                drop(world);
                backend.clear().await;
            }
        }
    }
}

async fn leave_against<'b, B: Backend>(
    world: &mut World<'b, B>,
    order: Order,
    core: bool,
    completion: bool,
) {
    world.end_sign_in().await;
    let account = if core {
        let identity = world.identity();
        let account = identity
            .pair_reserving_membership(&subject("alice"), &consumer_application())
            .unwrap();
        account.membership_id.clone()
    } else {
        world.product.clone()
    };
    let application = world
        .identity()
        .membership(&account)
        .unwrap()
        .application
        .clone();
    let leave = async |world: &mut World<'b, B>| {
        world
            .service
            .commit(|owner| {
                let own = owner.identity().test_subject_capability(
                    &subject("alice"),
                    Some(&application),
                    ratahq_identity::SubjectSessionClass::Ordinary,
                )?;
                owner.subject_leave_application(own)
            })
            .await
            .map(|_| ())
    };
    let code = world.request_code(NEW);
    let filed = world.proposal("alice", &code);
    let filed = world.file(filed).await.unwrap();
    let second = world.second.clone();
    let approve = async |world: &mut World<'b, B>| {
        let approval = world.approval(&filed, &code);
        world.approve(&second, approval).await.map(|_| ())
    };
    let id = &filed.proposal_id;
    let complete = async |world: &mut World<'b, B>| world.complete(NEW).await.map(|_| ());
    if completion {
        approve(world).await.unwrap();
        world.tell(id).await;
        world.pass(RETURN_WAIT_SECONDS).await;
        let completed = race(world, order, &complete, &leave).await;
        let state = |world: &World<'b, B>| world.identity().membership(&account).unwrap().state;
        if completed {
            assert_eq!(state(world), MembershipState::Active);
            is_generic(complete(world).await);
        } else {
            // A leave of the RataHQ account that no approval names is not undone by the way. A
            // product's stays open, for the returned person to decide about.
            assert_eq!(complete(world).await.is_ok(), !core);
            assert_eq!(state(world), MembershipState::Leaving);
        }
        assert_eq!(world.signs_in(NEW), completed || !core);
    } else {
        let approved = race(world, order, &approve, &leave).await;
        assert_eq!(approvals(world).0, usize::from(approved));
        if approved {
            assert!(approve(world).await.is_err());
        } else if core {
            is_refused(approve(world).await, REFUSED, "open leave");
        } else {
            approve(world).await.unwrap();
        }
    }
}

async fn approval_against_merge<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        world.end_sign_in().await;
        let code = world.request_code(NEW);
        let filed = world.proposal("alice", &code);
        let filed = world.file(filed).await.unwrap();
        let (first, second) = (world.first.clone(), world.second.clone());
        let command = ProposeMergeCommand {
            idempotency_key: fresh_key(),
            created_at_unix_seconds: world.at,
            rebind: vec![sign_in_of(world.identity(), "sub-bob", world.at).to_string()],
            ..propose_merge("merge-raced")
        };
        let merge = world
            .service
            .propose_identity_merge(&first, command, world.at)
            .await
            .unwrap()
            .result
            .0
            .proposal
            .proposal_id;
        let approve = async |world: &mut World<'_, B>| {
            let approval = world.approval(&filed, &code);
            world.approve(&second, approval).await.map(|_| ())
        };
        let join = async |world: &mut World<'_, B>| {
            let approval = DecideProposalCommand {
                created_at_unix_seconds: world.at,
                ..decide(
                    &format!("approve-{}", next()),
                    "merge",
                    &merge,
                    ProposalDecision::Approve,
                )
            };
            world.approve(&second, approval).await.map(|_| ())
        };
        if race(&mut world, order, &approve, &join).await {
            is_refused(join(&mut world).await, REFUSED, "");
            assert_eq!(world.state(&filed.proposal_id), "notice-due");
            assert_eq!(world.control("bob"), ControlState::Controlled);
            assert_eq!(world.identity().standing_merges().count(), 0);
        } else {
            // Alice can sign in with what came from bob, so nothing is to be returned.
            is_refused(
                approve(&mut world).await,
                NOT_ELIGIBLE,
                "cannot be returned",
            );
            assert_eq!(world.identity().standing_merges().count(), 1);
            assert_eq!(
                world.count(|kind| matches!(kind, IdentityEventKind::ReturnApproved { .. })),
                0
            );
        }
        drop(world);
        backend.clear().await;
    }
}

/// Carol is about to claim a membership of somebody whose account is to be returned.
async fn approval_against_claim<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        let holder = subject(DECLARED_PERSON);
        world
            .service
            .commit(|owner| {
                let cap = owner.operator_for_test(IdentityActorRole::IdentityProvisioner)?;
                owner.touch_identity().join_application(
                    &cap,
                    &holder,
                    &consumer_application(),
                    ratahq_identity::CreationRoute::DirectSignup,
                )?;
                invite_as(owner, DECLARED_PERSON, INVITED)
            })
            .await
            .unwrap();
        let declared = world
            .identity()
            .pair_reserving_membership(
                &holder,
                &ratahq_identity::domain::ApplicationId::new(DECLARED[1]).unwrap(),
            )
            .unwrap()
            .membership_id
            .clone();
        let code = world.request_code(NEW);
        let filed = world.proposal(DECLARED_PERSON, &code);
        let filed = world.file(filed).await.unwrap();
        let second = world.second.clone();
        let approve = async |world: &mut World<'_, B>| {
            let approval = world.approval(&filed, &code);
            world.approve(&second, approval).await.map(|_| ())
        };
        let take = async |world: &mut World<'_, B>| {
            world
                .service
                .commit(|owner| claim(owner, "sub-carol", DECLARED[1], NOW).map(|_| ()))
                .await
        };
        let approved = race(&mut world, order, &approve, &take).await;
        let owner = &world.identity().membership(&declared).unwrap().subject;
        if approved {
            assert_eq!(owner, &holder);
            assert!(take(&mut world).await.is_err());
            assert_eq!(world.state(&filed.proposal_id), "notice-due");
        } else {
            assert_eq!(owner, &subject("carol"));
            // Their RataHQ account is still theirs to come back to, without what was claimed.
            approve(&mut world).await.unwrap();
            let open = world.view(&filed.proposal_id).open.unwrap();
            assert!(!open.memberships.contains_key(&declared));
        }
        assert_eq!(approvals(&world), (1, 1));
        drop(world);
        backend.clear().await;
    }
}

async fn approval_against_other_commands<B: Backend>(backend: &B) {
    approval_against_compromise(backend).await;
    approval_against_merge(backend).await;
    approval_against_claim(backend).await;
}

async fn compromise_against_completion<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        let id = world.ready().await;
        let third = world.third.clone();
        let compromise = async |world: &mut World<'_, B>| world.compromise("alice", &third).await;
        let complete = async |world: &mut World<'_, B>| world.complete(NEW).await.map(|_| ());
        if race(&mut world, order, &compromise, &complete).await {
            is_generic(complete(&mut world).await);
            assert_eq!(
                world.identity().person_of_return(&return_id(&id)),
                Some(&subject("alice"))
            );
        } else {
            assert!(world.signs_in(NEW));
            compromise(&mut world).await.unwrap();
        }
        // The compromise stands either way, and nobody signs in.
        assert_eq!(world.view(&id).open, None);
        assert_eq!(world.control("alice"), ControlState::Compromised);
        assert!(!world.signs_in(NEW) && !world.signs_in("sub-alice"));
        drop(world);
        backend.clear().await;
    }
}

fn return_id(id: &str) -> ratahq_identity::domain::ReturnId {
    ratahq_identity::domain::ReturnId::new(id).unwrap()
}

async fn a_completion_sent_twice<B: Backend>(backend: &B) {
    for order in ORDERS {
        let mut world = World::new(backend).await;
        let id = world.ready().await;
        let before = world.count(|kind| matches!(kind, IdentityEventKind::BindingCreated { .. }));
        let complete = async |world: &mut World<'_, B>| world.complete(NEW).await.map(|_| ());
        // A second later: what two processes write in the same second is one and the same commit.
        let later = async |world: &mut World<'_, B>| {
            world.at += 1;
            world.complete(NEW).await.map(|_| ())
        };
        // One after the other, the second finds the receipt of the first, which another process
        // wrote. The person is told what everybody is told who is refused.
        let (_, lost) = race_for_one(&mut world, order, &complete, &later).await;
        if !matches!(order, Order::Together) {
            is_generic(Err::<(), _>(lost));
        }
        world.at += 1;
        is_generic(complete(&mut world).await);
        assert_eq!(world.state(&id), "ended");
        assert_eq!(
            world.count(|kind| matches!(kind, IdentityEventKind::BindingCreated { .. })),
            before + 1
        );
        assert_eq!(
            world.count(|kind| matches!(kind, IdentityEventKind::ReturnCompleted { .. })),
            1
        );
        assert!(world.signs_in(NEW));
        drop(world);
        backend.clear().await;
    }
}

/// The process ends after the commit, so the person never sees the answer nor the session.
async fn a_completion_whose_answer_was_lost<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    world.ready().await;
    world.start_without_list().await;
    let _lost = world.complete(NEW).await.unwrap();
    world.restart().await;
    is_generic(world.complete(NEW).await);
    let session = world.login(NEW).await.unwrap();
    let session = world
        .confirm(NEW, session, StepUpAction::RecoveryCodes)
        .await;
    let (codes, _) = world.enrol_codes(&session).await.unwrap();
    assert_eq!(codes.len(), 10);
    drop(world);
    backend.clear().await;
}

async fn a_restart_in_every_state<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    let unchanged = async |world: &mut World<'_, B>, id: &str, state: &str| {
        let before = world.view(id);
        assert_eq!(before.state, state);
        let fingerprint = world.service.state_fingerprint_for_test().unwrap();
        world.restart().await;
        assert_eq!(world.view(id), before);
        assert!(world.service.state_fingerprint_for_test().unwrap() == fingerprint);
    };
    let id = world.notice_due().await;
    unchanged(&mut world, &id, "notice-due").await;
    world.tell(&id).await;
    let told = world.at;
    unchanged(&mut world, &id, "waiting").await;
    let open = world.view(&id).open.unwrap();
    assert_eq!(
        (open.wait_until_unix_seconds, open.use_until_unix_seconds),
        (
            Some(told + RETURN_WAIT_SECONDS),
            Some(told + RETURN_WAIT_SECONDS + RETURN_USE_SECONDS)
        )
    );
    world.pass(RETURN_WAIT_SECONDS).await;
    unchanged(&mut world, &id, "ready").await;
    let ready = world.backup().await;
    world.pass(RETURN_USE_SECONDS).await;
    unchanged(&mut world, &id, "expired").await;
    is_generic(world.complete(NEW).await);
    world.stop(&id).await.unwrap();
    unchanged(&mut world, &id, "stopped").await;

    // The same return, completed instead. Its own list knows of no stop.
    let mut other = World::new(backend).await;
    other.database = backend.copy(&ready).await;
    other.at = told + RETURN_WAIT_SECONDS;
    other.restart().await;
    other.tokens().await;
    other.complete(NEW).await.unwrap();
    unchanged(&mut other, &id, "ended").await;
    assert!(other.signs_in(NEW));
    drop((world, other));
    backend.clear().await;

    // Nobody can be told, so the wait starts with the approval, before anybody makes a notice.
    for contact in [ReturnContact::NoneOnRecord, ReturnContact::ContactDisputed] {
        for notice in [false, true] {
            let mut world = World::new(backend).await;
            let first = world.first.clone();
            world.compromise("alice", &first).await.unwrap();
            let bare = world.proposal("alice", &world.request_code(NEW));
            let id = world
                .approved(ProposeReturnCommand { contact, ..bare })
                .await;
            unchanged(&mut world, &id, "waiting").await;
            if notice {
                world.objection_code(&id).await;
                unchanged(&mut world, &id, "waiting").await;
            }
            world.pass(RETURN_WAIT_SECONDS).await;
            unchanged(&mut world, &id, "ready").await;
            world.complete(NEW).await.unwrap();
            unchanged(&mut world, &id, "ended").await;
            drop(world);
            backend.clear().await;
        }
    }
}

/// The process ends between the commit and the line in the list. The next start appends it, and
/// a backup from before then learns of it.
async fn a_crash_before_the_list_is_written<B: Backend>(backend: &B) {
    for completed in [false, true] {
        let mut world = World::new(backend).await;
        let id = world.ready().await;
        let waiting = world.backup().await;
        world.start_without_list().await;
        if completed {
            world.complete(NEW).await.unwrap();
        } else {
            world.stop(&id).await.unwrap();
        }
        // Without its line the older copy would have the return open.
        let settled = world.restart().await;
        // A completed return closes access, and a stopped one only is over.
        assert_eq!(settled.appended, 1 + u64::from(completed));
        assert_eq!(world.restart().await.appended, 0);
        assert_eq!(world.signs_in(NEW), completed);

        let settled = world.restore(&waiting).await;
        assert_eq!(
            (settled.access_closed, settled.returns_stopped),
            (u64::from(completed), 1)
        );
        assert_eq!(world.view(&id).open, None);
        is_generic(world.complete(NEW).await);
        assert_eq!(world.control("alice"), ControlState::Compromised);
        drop(world);
        backend.clear().await;
    }
}

/// The four cases, each started twice by [`World::restore`].
async fn a_restore_from_before_what_became_of_a_return<B: Backend>(backend: &B) {
    // Before the approval, and stopped later: the proposal is approved no more.
    let mut world = World::new(backend).await;
    let first = world.first.clone();
    world.compromise("alice", &first).await.unwrap();
    let code = world.request_code(NEW);
    let filed = world.proposal("alice", &code);
    let filed = world.file(filed).await.unwrap();
    let pending = world.backup().await;
    let approval = world.approval(&filed, &code);
    let second = world.second.clone();
    world.approve(&second, approval).await.unwrap();
    world.stop(&filed.proposal_id).await.unwrap();
    let settled = world.restore(&pending).await;
    // The copy has the compromise already.
    assert_eq!((settled.returns_stopped, settled.access_closed), (0, 0));
    let approval = world.approval(&filed, &code);
    let second = world.second.clone();
    is_refused(
        world.approve(&second, approval).await,
        REFUSED,
        "this return id was used before",
    );
    assert_eq!(approvals(&world), (0, 0));
    drop(world);
    backend.clear().await;

    // During the wait, and stopped, objected to by code or completed later.
    for end in ["stop", "objection", "completion"] {
        let completed = end == "completion";
        let mut world = World::new(backend).await;
        let id = world.waiting().await;
        let waiting = world.backup().await;
        if completed {
            world.pass(RETURN_WAIT_SECONDS).await;
            world.complete(NEW).await.unwrap();
        } else if end == "objection" {
            let code = world.objection_code(&id).await;
            world.object(&code).await.unwrap();
        } else {
            world.stop(&id).await.unwrap();
        }
        let settled = world.restore(&waiting).await;
        assert_eq!(
            (settled.access_closed, settled.returns_stopped),
            (u64::from(completed), 1)
        );
        assert_eq!(
            world.state(&id),
            if completed { "ended" } else { "stopped" }
        );
        assert_eq!(world.view(&id).open, None);
        assert_eq!(world.control("alice"), ControlState::Compromised);
        assert!(!world.signs_in(NEW) && !world.signs_in("sub-alice"));
        is_generic(world.complete(NEW).await);
        // A new return gives the account back. It goes on after the stopped one by name.
        let last = world
            .service
            .read_authority()
            .identity_return_candidate(&world.first, "alice", world.at)
            .unwrap()
            .account
            .last_stopped;
        let again = ProposeReturnCommand {
            overrules: last.map(|stopped| stopped.return_id.to_string()),
            ..world.proposal("alice", &world.request_code("sub-alice-third"))
        };
        let next = world.approved(again).await;
        world.tell(&next).await;
        world.pass(RETURN_WAIT_SECONDS).await;
        world.complete("sub-alice-third").await.unwrap();
        assert!(world.signs_in("sub-alice-third"));
        drop(world);
        backend.clear().await;
    }

    // Completed, and the process ended after the first of its two lines. That one is enough where
    // the compromise closed the access already.
    let mut world = World::new(backend).await;
    let id = world.waiting().await;
    let waiting = world.backup().await;
    world.pass(RETURN_WAIT_SECONDS).await;
    world.complete(NEW).await.unwrap();
    let list = std::fs::read_to_string(&world.path).unwrap();
    let (kept, last) = list.trim_end().rsplit_once('\n').unwrap();
    assert!(kept.contains("return-over") && last.contains("access-closed"));
    std::fs::write(&world.path, format!("{kept}\n")).unwrap();
    let settled = world.restore(&waiting).await;
    assert_eq!((settled.access_closed, settled.returns_stopped), (0, 1));
    assert_eq!(world.state(&id), "stopped");
    is_generic(world.complete(NEW).await);
    drop(world);
    backend.clear().await;

    // During the wait, and nothing after it.
    let mut world = World::new(backend).await;
    let id = world.waiting().await;
    let before = world.view(&id).open.unwrap();
    let waiting = world.backup().await;
    let settled = world.restore(&waiting).await;
    assert_eq!((settled.access_closed, settled.returns_stopped), (0, 0));
    assert_eq!(world.view(&id).open, Some(before));
    world.complete(NEW).await.unwrap();
    drop(world);
    backend.clear().await;
}

const ORIGIN: &str = "https://me.example";

impl<B: Backend> World<'_, B> {
    /// Add a passkey after a sign-in alone.
    async fn add_passkey(&mut self, sub: &str, seed: u8) -> Result<(), ServiceError> {
        let session = self.login(sub).await?;
        let started = self
            .service
            .begin_subject_step_up(
                &session.handle,
                &session.csrf_token,
                StepUpAction::AddPasskey,
                self.at,
            )
            .await?;
        let session = self
            .service
            .complete_subject_step_up(
                &started.session_verifier,
                LOGIN_ROUTE,
                &id_token_at(sub, self.at),
                LOGIN_NONCE,
                StepUpAction::AddPasskey,
                self.at - 20,
                self.at,
            )
            .await?;
        let site = ratahq_passkey::PasskeySite::new(ORIGIN).unwrap();
        let start = self
            .service
            .begin_passkey_addition(&site, &session.handle, &session.csrf_token, self.at)
            .await?;
        let answer = SoftwarePasskey::new(ORIGIN, seed).create(&start.options);
        self.service
            .complete_passkey_addition(
                &site,
                &session.handle,
                &session.csrf_token,
                &fresh_key(),
                Some((start.pending, start.session_verifier)),
                &answer,
                "Phone",
                self.at,
            )
            .await
            .map(|_| ())
    }

    /// How many passkeys there are, and whether a sign-in alone may add the next one.
    async fn passkeys(&mut self, sub: &str) -> (usize, bool) {
        let session = self.login(sub).await.unwrap();
        let view = self
            .service
            .read_authority()
            .subject_passkeys(&session.handle, self.at)
            .await
            .unwrap();
        (view.passkeys.len(), view.replacement_after_recovery)
    }

    async fn codes(&mut self, sub: &str) -> Vec<String> {
        let session = self.login(sub).await.unwrap();
        let session = self
            .confirm(sub, session, StepUpAction::RecoveryCodes)
            .await;
        self.enrol_codes(&session).await.unwrap().0
    }

    async fn begin_recovery(&mut self, code: &str) -> Result<(), ServiceError> {
        self.service
            .begin_subject_recovery(CONSUMER_APPLICATION, code, None, self.at)
            .await
            .map(|_| ())
    }

    async fn recover(&mut self, code: &str) {
        self.begin_recovery(code).await.unwrap();
    }

    async fn finish_recovery(&mut self, who: &str) -> Result<(), ServiceError> {
        let second = self.second.clone();
        self.finish_recovery_by(&second, who).await
    }

    async fn finish_recovery_by(&mut self, token: &str, who: &str) -> Result<(), ServiceError> {
        let command = CompleteRecoveryCommand {
            idempotency_key: fresh_key(),
            created_at_unix_seconds: self.at,
            subject: who.to_owned(),
            reason_class: "recovery-review".to_owned(),
            operator_principal: String::new(),
        };
        self.service
            .complete_identity_recovery(token, command, self.at)
            .await
            .map(|_| ())
    }

    /// Everything the register holds, by collection and key.
    pub(super) fn rows(&self) -> Vec<(String, String, String)> {
        crate::authority_rows::full_changes(&crate::authority_rows::ComponentBases::of(
            &self.service.service().core,
        ))
        .unwrap()
        .rows
        .into_iter()
        .map(|captured| {
            let row = captured.change;
            (
                row.collection.to_string(),
                row.key,
                String::from_utf8_lossy(&row.value.unwrap_or_default()).into_owned(),
            )
        })
        .collect()
    }
}

/// A return ends every passkey. That no one is left is kept, so the person may add one again
/// after a sign-in, exactly once.
async fn a_returned_person_adds_one_passkey_again<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    world.add_passkey("sub-alice", 1).await.unwrap();
    assert_eq!(world.passkeys("sub-alice").await, (1, false));
    world.ready().await;
    world.restart().await;
    world.complete(NEW).await.unwrap();
    for _ in 0..2 {
        assert_eq!(world.passkeys(NEW).await, (0, true));
        world.restart().await;
    }
    world.add_passkey(NEW, 2).await.unwrap();
    world.restart().await;
    assert_eq!(world.passkeys(NEW).await, (1, false));
    assert!(world.add_passkey(NEW, 3).await.is_err());
    drop(world);
    backend.clear().await;
}

/// The recovery ends with the compromise, across a restart and in a copy from during it.
async fn a_compromise_during_a_code_recovery<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    let codes = world.codes("sub-alice").await;
    world.recover(&codes[0]).await;
    assert_eq!(world.control("alice"), ControlState::RecoveryHeld);
    let during = world.backup().await;
    let first = world.first.clone();
    world.compromise("alice", &first).await.unwrap();
    world.restart().await;
    assert_eq!(world.control("alice"), ControlState::Compromised);
    world
        .pass(ratahq_identity::recovery::RECOVERY_QUARANTINE_SECONDS)
        .await;
    assert!(world.finish_recovery("alice").await.is_err());

    let settled = world.restore(&during).await;
    assert_eq!(settled.access_closed, 1);
    assert_eq!(world.control("alice"), ControlState::Compromised);
    assert!(world.finish_recovery("alice").await.is_err());
    assert!(!world.signs_in("sub-alice"));
    drop(world);
    backend.clear().await;
}

/// A recorded compromise holds in a backup from before it, and a return is still possible there.
async fn a_restore_from_before_a_compromise<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    let before = world.backup().await;
    let first = world.first.clone();
    world.compromise("alice", &first).await.unwrap();
    let settled = world.restore(&before).await;
    assert_eq!((settled.access_closed, settled.returns_stopped), (1, 0));
    assert!(!world.signs_in("sub-alice") && world.signs_in("sub-carol"));
    assert_eq!(world.control("alice"), ControlState::Compromised);
    // The approver did not record it. Whoever did may still file: approving is what they may not.
    let command = world.proposal("alice", &world.request_code(NEW));
    let id = world.approved(command).await;
    assert_eq!(world.state(&id), "notice-due");
    drop(world);
    backend.clear().await;
}

/// A backup is restored, access is closed there, and then a newer backup of the line given up
/// before turns out to be the better one. What was closed is closed in it too, however far its
/// person had come there.
async fn a_restore_of_a_newer_copy_of_another_line<B: Backend>(backend: &B) {
    for completed in [false, true] {
        let mut world = World::new(backend).await;
        let base = world.backup().await;
        for _ in 0..3 {
            let codes = world.codes("sub-alice").await;
            world.recover(&codes[0]).await;
            world
                .pass(ratahq_identity::recovery::RECOVERY_QUARANTINE_SECONDS)
                .await;
            world.finish_recovery("alice").await.unwrap();
        }
        assert!(world.signs_in("sub-alice"));
        let newer = world.backup().await;
        world.restore(&base).await;
        if completed {
            world.ready().await;
            world.complete(NEW).await.unwrap();
        } else {
            let first = world.first.clone();
            world.compromise("alice", &first).await.unwrap();
        }
        assert!(!world.signs_in("sub-alice"));
        // The copy that recorded it does not close it once more.
        assert_eq!(world.restart().await.access_closed, 0);
        assert_eq!(world.signs_in(NEW), completed);

        let settled = world.restore(&newer).await;
        assert_eq!(settled.access_closed, 1, "completed: {completed}");
        assert_eq!(world.control("alice"), ControlState::Compromised);
        assert!(!world.signs_in("sub-alice") && !world.signs_in(NEW));
        assert!(world.signs_in("sub-carol"));
        drop(world);
        backend.clear().await;
    }
}

/// Carol was merged into alice in the line given up, and is compromised in the other. The copy
/// that has them as one person closes that one. Where the list has the split of the merge, it
/// waits for the split and closes carol alone.
async fn a_restore_across_a_merge_closes_whoever_holds_the_access<B: Backend>(backend: &B) {
    for split in [false, true] {
        let mut world = World::new(backend).await;
        let base = world.backup().await;
        let record = world.merge_carol().await;
        let merged = world.backup().await;
        assert!(world.signs_in("sub-carol"));
        if split {
            world.split_off(&record).await;
        } else {
            world.restore(&base).await;
        }
        let first = world.first.clone();
        world.compromise("carol", &first).await.unwrap();
        let settled = world.restore(&merged).await;
        assert!(!world.signs_in("sub-carol"));
        assert_eq!(world.signs_in("sub-alice"), split);
        assert_eq!(
            (settled.access_closed, settled.splits_pending),
            if split { (0, 1) } else { (1, 0) }
        );
        if split {
            world.split_off(&record).await;
            assert_eq!(world.control("carol"), ControlState::Compromised);
            assert_eq!(world.restart().await.access_closed, 0);
            assert!(world.signs_in("sub-alice"));
        }
        drop(world);
        backend.clear().await;
    }
}

/// Carol was compromised after the split of an erroneous merge. In a copy from before the split
/// her closing waits for it, and it holds from the moment the split is repeated: whoever recorded
/// the compromise does not approve her return, and the return outlasts the next start.
async fn a_repeated_split_closes_what_waited_for_it<B: Backend>(backend: &B) {
    for crashed in [false, true] {
        let mut world = World::new(backend).await;
        let record = world.merge_carol().await;
        let merged = world.backup().await;
        world.split_off(&record).await;
        let first = world.first.clone();
        world.compromise("carol", &first).await.unwrap();
        let settled = world.restore(&merged).await;
        assert_eq!((settled.access_closed, settled.splits_pending), (0, 1));
        let listed = std::fs::read(&world.path).unwrap();
        world.split_off(&record).await;
        if crashed {
            // The process ended between the commit and any line of it in the list.
            std::fs::write(&world.path, listed).unwrap();
            let settled = world.restart().await;
            assert_eq!((settled.access_closed, settled.splits_pending), (0, 0));
        }
        assert_eq!(world.control("carol"), ControlState::Compromised);
        let code = world.request_code(NEW);
        let command = world.proposal("carol", &code);
        let filed = world
            .service
            .propose_identity_return(&world.third, command, world.at)
            .await
            .unwrap()
            .result
            .0
            .proposal;
        let (first, second) = (world.first.clone(), world.second.clone());
        let approval = world.approval(&filed, &code);
        is_refused(
            world.approve(&first, approval).await,
            "identity-recovery-adjudicator-conflict",
            "",
        );
        let approval = world.approval(&filed, &code);
        world.approve(&second, approval).await.unwrap();
        world.tell(&filed.proposal_id).await;
        world.pass(RETURN_WAIT_SECONDS).await;
        world.complete(NEW).await.unwrap();
        for _ in 0..2 {
            assert_eq!(world.restart().await.access_closed, 0);
            assert!(world.signs_in(NEW) && world.signs_in("sub-alice"));
        }
        drop(world);
        backend.clear().await;
    }
}

/// A split gave carol nothing back. Her closing from another line closes alice, who may hold what
/// was carol's, once: later starts write nothing, also after alice came back.
async fn a_closing_of_somebody_no_split_restored<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    let base = world.backup().await;
    let record = world.merge_carol().await;
    world.split_carol_as_ambiguous(&record).await;
    let split = world.backup().await;
    world.restore(&base).await;
    let first = world.first.clone();
    world.compromise("carol", &first).await.unwrap();
    let settled = world.restore(&split).await;
    assert_eq!((settled.access_closed, settled.splits_pending), (1, 0));
    assert_eq!(world.control("alice"), ControlState::Compromised);
    for returned in [false, true] {
        if returned {
            let bare = world.proposal("alice", &world.request_code(NEW));
            let id = world.approved(bare).await;
            world.tell(&id).await;
            world.pass(RETURN_WAIT_SECONDS).await;
            world.complete(NEW).await.unwrap();
        }
        let written = world.service.revision();
        assert_eq!(world.restart().await.access_closed, 0);
        assert_eq!(world.service.revision(), written, "returned: {returned}");
        assert_eq!(world.signs_in(NEW), returned);
    }
    // Later alice is found to be bob. Nothing of bob's was closed, and what she brings is new.
    world.merge("alice", NEW, "bob", "case-9a1").await;
    assert_eq!(world.restart().await.access_closed, 0);
    assert_eq!(world.control("bob"), ControlState::Controlled);
    drop(world);
    backend.clear().await;
}

/// Carol was closed by the split that her closing waited for, came back, and was merged into
/// alice for good. A split of somebody else in the same process leaves alice alone.
async fn a_later_split_after_a_closing_that_waited<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    let record = world.merge_carol().await;
    let merged = world.backup().await;
    world.split_off(&record).await;
    let first = world.first.clone();
    world.compromise("carol", &first).await.unwrap();
    world.restore(&merged).await;
    world.split_off(&record).await;
    assert_eq!(world.control("carol"), ControlState::Compromised);
    let bare = world.proposal("carol", &world.request_code(NEW));
    let id = world.approved(bare).await;
    world.tell(&id).await;
    world.pass(RETURN_WAIT_SECONDS).await;
    world.complete(NEW).await.unwrap();

    let of_bob = world.merge("bob", "sub-bob", "alice", "case-7m1").await;
    world.merge("carol", NEW, "alice", "case-9c2").await;
    world.split_off(&of_bob).await;
    assert_eq!(world.control("alice"), ControlState::Controlled);
    assert!(world.signs_in("sub-alice") && world.signs_in(NEW));
    drop(world);
    backend.clear().await;
}

/// A split that is repeated closes alice, because it gave carol nothing back. The list has her
/// closing at once, and not only after the next start.
async fn a_repeated_split_that_restored_nobody<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    let base = world.backup().await;
    let record = world.merge_carol().await;
    let merged = world.backup().await;
    world.split_carol_as_ambiguous(&record).await;
    world.restore(&base).await;
    let first = world.first.clone();
    world.compromise("carol", &first).await.unwrap();
    let settled = world.restore(&merged).await;
    assert_eq!((settled.access_closed, settled.splits_pending), (0, 1));
    assert_eq!(world.control("alice"), ControlState::Controlled);
    world.split_carol_as_ambiguous(&record).await;
    assert_eq!(world.control("alice"), ControlState::Compromised);
    let settled = world.restart().await;
    assert_eq!((settled.access_closed, settled.appended), (0, 0));
    drop(world);
    backend.clear().await;
}

/// Both were compromised after the split. In a copy from before it alice, who goes on, is closed
/// at once. The split is known, so it can be repeated before or after her return, and ends
/// nobody's compromise.
async fn a_split_is_repeated_while_the_closed_person_waits<B: Backend>(backend: &B) {
    for split_first in [true, false] {
        let mut world = World::new(backend).await;
        let record = world.merge_carol().await;
        let merged = world.backup().await;
        world.split_off(&record).await;
        let first = world.first.clone();
        world.compromise("alice", &first).await.unwrap();
        world.compromise("carol", &first).await.unwrap();
        let settled = world.restore(&merged).await;
        assert_eq!((settled.access_closed, settled.splits_pending), (1, 1));
        assert_eq!(world.control("alice"), ControlState::Compromised);
        if split_first {
            world.split_off(&record).await;
            assert_eq!(world.control("alice"), ControlState::Compromised);
            assert_eq!(world.control("carol"), ControlState::Compromised);
            assert!(!world.signs_in("sub-alice") && !world.signs_in("sub-carol"));
        }
        for (who, sub) in [("alice", NEW), ("carol", "sub-carol-new")] {
            let bare = world.proposal(who, &world.request_code(sub));
            let id = world.approved(bare).await;
            world.tell(&id).await;
            world.pass(RETURN_WAIT_SECONDS).await;
            world.complete(sub).await.unwrap();
            if who == "alice" && !split_first {
                world.split_off(&record).await;
                assert_eq!(world.control("carol"), ControlState::Compromised);
                assert!(world.signs_in(NEW));
            }
        }
        for _ in 0..2 {
            assert_eq!(world.restart().await.access_closed, 0);
            assert!(world.signs_in(NEW) && world.signs_in("sub-carol-new"));
        }
        drop(world);
        backend.clear().await;
    }
}

/// Carol was merged into somebody who had no RataHQ account, and who was compromised after the
/// split. Either they came back by a return and left for good after that, so that on the copy
/// nobody can bring them back, or somebody left while the merge stood. The split is repeated all
/// the same. The list knows who left after the split, and carol gets the account back. For the
/// other leave it takes the split that the runbook names, and a return gives carol an account.
async fn a_split_is_repeated_although_the_closed_person_left<B: Backend>(backend: &B) {
    let other = format!("enr-{:032x}", 1);
    for while_merged in [false, true] {
        let mut world = World::new(backend).await;
        let record = world.merge("carol", "sub-carol", &other, "case-9c1").await;
        let merged = world.backup().await;
        let first = world.first.clone();
        if while_merged {
            world
                .leaves_for_good(&other, Some(&consumer_application()))
                .await;
        }
        world.split_off(&record).await;
        world.compromise(&other, &first).await.unwrap();
        if !while_merged {
            let bare = world.proposal(&other, &world.request_code(NEW));
            let id = world.approved(bare).await;
            world.tell(&id).await;
            world.pass(RETURN_WAIT_SECONDS).await;
            world.complete(NEW).await.unwrap();
            world.leaves_for_good(&other, None).await;
        }

        let settled = world.restore(&merged).await;
        assert_eq!((settled.access_closed, settled.splits_pending), (1, 1));
        assert_eq!(world.control(&other), ControlState::Compromised);
        if while_merged {
            let named = world.file_split_carol(&record).await.unwrap().proposal_id;
            let approval = DecideProposalCommand {
                created_at_unix_seconds: world.at,
                ..decide("approve-named", "split", &named, ProposalDecision::Approve)
            };
            let second = world.second.clone();
            is_refused(
                world.approve(&second, approval.clone()).await,
                REFUSED,
                "ambiguous",
            );
            let refusal = DecideProposalCommand {
                idempotency_key: fresh_key(),
                decision: ProposalDecision::Refuse,
                ..approval
            };
            world
                .service
                .refuse_identity_proposal(&second, refusal, world.at)
                .await
                .unwrap();
            let again = world
                .file_split_as(&record, "case-9c1-again", |_| SplitAssignment::Ambiguous)
                .await
                .unwrap();
            world.approve_other("split", &again.proposal_id).await;
        } else {
            let bare = world.proposal(&other, &world.request_code(NEW));
            is_refused(world.file(bare).await, NOT_ELIGIBLE, "");
            world.split_off(&record).await;
        }
        assert_eq!(world.restart().await.splits_pending, 0);
        assert_eq!(world.control(&other), ControlState::Compromised);
        let carols = world
            .identity()
            .pair_reserving_membership(&subject("carol"), &consumer_application());
        assert_eq!(carols.is_none(), while_merged);

        let bare = world.proposal("carol", &world.request_code("sub-carol-new"));
        let id = world.approved(bare).await;
        world.tell(&id).await;
        world.pass(RETURN_WAIT_SECONDS).await;
        world.complete("sub-carol-new").await.unwrap();
        assert!(world.signs_in("sub-carol-new") && !world.signs_in(NEW));
        drop(world);
        backend.clear().await;
    }
}

/// Carol was merged into somebody by mistake, who came back by a return. Before or after the split
/// they replaced that sign-in, and carol removed her last one on purpose. In a copy from before the
/// split both accounts are still one: they keep their way in, marked, and carol has none.
async fn whoever_empties_an_account_empties_nobody_elses<B: Backend>(backend: &B) {
    const LATER: &str = "sub-alice-later";
    let without_account = format!("enr-{:032x}", 1);
    for (other, before_split) in [
        ("alice", false),
        ("alice", true),
        (&without_account, false),
        (&without_account, true),
    ] {
        let mut world = World::new(backend).await;
        let record = world.merge("carol", "sub-carol", other, "case-9c1").await;
        let first = world.first.clone();
        world.compromise(other, &first).await.unwrap();
        let bare = world.proposal(other, &world.request_code(NEW));
        let id = world.approved(bare).await;
        world.tell(&id).await;
        world.pass(RETURN_WAIT_SECONDS).await;
        world.complete(NEW).await.unwrap();
        let merged = world.backup().await;

        if before_split {
            world.changes_sign_in(NEW, Some(LATER)).await;
        }
        world.split_off(&record).await;
        if !before_split {
            world.changes_sign_in(NEW, Some(LATER)).await;
        }
        let bare = world.proposal("carol", &world.request_code("sub-carol-new"));
        let id = world.approved(bare).await;
        world.tell(&id).await;
        world.pass(RETURN_WAIT_SECONDS).await;
        world.complete("sub-carol-new").await.unwrap();
        world.changes_sign_in("sub-carol-new", None).await;
        assert!(world.signs_in(LATER) && !world.signs_in(NEW));
        world.restart().await;

        // Each start counts it again, so this is not the usual restore that settles once.
        world.database = world.backend.copy(&merged).await;
        let settled = world.restart().await;
        assert_eq!(settled.sign_ins_left_open, 1, "{other} {before_split}");
        assert_eq!(world.restart().await.sign_ins_left_open, 1);
        assert!(world.signs_in(NEW));
        let open = world.identity().removed_sign_ins_open_of(&subject(other));
        assert_eq!(open, 1);
        drop(world);
        backend.clear().await;
    }
}

/// Carol's account went through two merges, the second one into alice's. A sign-in was replaced
/// after the first one, and all that were left were removed after the second. A copy from before
/// both lacks the account in between, and nothing is open there all the same.
async fn an_emptied_account_stays_empty_in_an_early_copy<B: Backend>(backend: &B) {
    const LATER: &str = "sub-carol-later";
    let first = format!("enr-{:032x}", 1);
    let mut world = World::new(backend).await;
    let early = world.backup().await;
    world.merge("carol", "sub-carol", &first, "case-9c1").await;
    world.changes_sign_in("sub-carol", Some(LATER)).await;
    world.merge(&first, LATER, "alice", "case-9c2").await;
    world.changes_sign_in("sub-alice", None).await;
    world.changes_sign_in(LATER, None).await;
    world.restart().await;

    let settled = world.restore(&early).await;
    let (closed, open) = (settled.sign_ins_closed, settled.sign_ins_left_open);
    assert_eq!((closed, open), (2, 0));
    assert!(!world.signs_in("sub-carol") && !world.signs_in("sub-alice"));
    drop(world);
    backend.clear().await;
}

/// Carol linked a product's account, was merged into bob by mistake, and bob into alice. The
/// second merge is split first, and bob comes back to what he seemed to have. Once the first one
/// is split too, the product can give itself no permission on that. The same after a restore.
async fn a_product_permits_itself_nothing_on_a_mistaken_account<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    let there = ratahq_identity::domain::ApplicationId::new(DECLARED[1]).unwrap();
    let account = world
        .service
        .commit(|owner| claim(owner, "sub-carol", DECLARED[1], NOW))
        .await
        .unwrap();
    world.service.list_link(&account).await.unwrap();
    let of_carol = world.merge("carol", "sub-carol", "bob", "case-9c1").await;
    let of_bob = world.merge("bob", "sub-bob", "alice", "case-7m1").await;
    let merged = world.backup().await;
    for restored in [false, true] {
        if restored {
            let settled = world.restore(&merged).await;
            assert_eq!(settled.splits_pending, 2);
            world.at = world.at.max(wall() + 1);
            world.tokens().await;
        }
        world.split_off(&of_bob).await;
        let held = |world: &World<'_, B>, who: &str| {
            let row = world
                .identity()
                .pair_reserving_membership(&subject(who), &there)?;
            Some((row.handle.as_str().to_owned(), row.state))
        };
        let candidate = world
            .service
            .read_authority()
            .identity_return_candidate(&world.first, "bob", world.at)
            .unwrap();
        let sub = format!("sub-bob-{restored}");
        let command = ProposeReturnCommand {
            memberships: candidate
                .account
                .returnable
                .iter()
                .map(|one| one.membership.to_string())
                .collect(),
            ..world.proposal("bob", &world.request_code(&sub))
        };
        let id = world.approved(command).await;
        world.tell(&id).await;
        world.pass(RETURN_WAIT_SECONDS).await;
        world.complete(&sub).await.unwrap();
        let (handle, state) = held(&world, "bob").unwrap();
        assert_eq!(state, ratahq_identity::MembershipState::Active);

        world.split_off(&of_carol).await;
        assert_eq!(held(&world, "bob"), None);
        assert!(held(&world, "carol").is_some() && world.signs_in(&sub));
        let workload = crate::client_auth::AuthorizedWorkload {
            client_id: "client-there".to_owned(),
            workload_id: "workload-there".to_owned(),
            application_id: DECLARED[1].to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "development".to_owned(),
            audience: String::new(),
            purpose: String::new(),
            scope: String::new(),
        };
        let core = &world.service.service().core;
        assert!(
            core.admit_application_permission(&workload, &handle)
                .is_err()
        );
        let settled = world.restart().await;
        assert_eq!((settled.splits_pending, settled.appended), (0, 0));
    }
    drop(world);
    backend.clear().await;
}

/// A recovery with a code answers a compromise. The next start leaves it alone.
async fn a_code_recovery_after_a_compromise_stays<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    let codes = world.codes("sub-alice").await;
    let first = world.first.clone();
    world.compromise("alice", &first).await.unwrap();
    world.recover(&codes[0]).await;
    world
        .pass(ratahq_identity::recovery::RECOVERY_QUARANTINE_SECONDS)
        .await;
    world.finish_recovery("alice").await.unwrap();
    for _ in 0..2 {
        assert_eq!(world.restart().await.access_closed, 0);
        assert_eq!(world.control("alice"), ControlState::Controlled);
    }
    drop(world);
    backend.clear().await;
}

/// Whoever recorded a compromise approves no return that answers it, also in a backup from before
/// it: everybody who did since control was last current, and nobody else.
async fn a_restore_keeps_who_recorded_the_compromise<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    let codes = world.codes("sub-alice").await;
    let before = world.backup().await;
    let (first, second) = (world.first.clone(), world.second.clone());
    world.compromise("alice", &first).await.unwrap();
    world.recover(&codes[0]).await;
    world.compromise("alice", &second).await.unwrap();
    first_and_second_approve_nothing(&mut world).await;

    // The older copy knows them only from the list. A recovery there forgets them again.
    world.restore(&before).await;
    first_and_second_approve_nothing(&mut world).await;
    recovered_by_the_third(&mut world, &codes[1]).await;
    world.restart().await;
    let recovered = world.backup().await;

    // What the third records in such a copy names all of them, so that a copy in which the first
    // two are forgotten excludes them again.
    world.restore(&before).await;
    let third = world.third.clone();
    world.recover(&codes[0]).await;
    world.compromise("alice", &third).await.unwrap();
    world.restore(&recovered).await;
    assert_eq!(world.control("alice"), ControlState::Compromised);
    // The proposal that this copy still has open runs out first.
    world
        .pass(crate::client_auth::IDENTITY_PROPOSAL_TTL_SECONDS + 1)
        .await;
    first_and_second_approve_nothing(&mut world).await;
    drop(world);
    backend.clear().await;
}

async fn first_and_second_approve_nothing<B: Backend>(world: &mut World<'_, B>) {
    let code = world.request_code(NEW);
    let command = world.proposal("alice", &code);
    // The third files, so that each of the others would be a second person.
    let filed = world
        .service
        .propose_identity_return(&world.third, command, world.at)
        .await
        .unwrap()
        .result
        .0
        .proposal;
    for token in [world.first.clone(), world.second.clone()] {
        let approval = world.approval(&filed, &code);
        is_refused(
            world.approve(&token, approval).await,
            "identity-recovery-adjudicator-conflict",
            "",
        );
    }
}

/// Neither of the two who recorded the compromise completes the recovery.
async fn recovered_by_the_third<B: Backend>(world: &mut World<'_, B>, code: &str) {
    world.recover(code).await;
    world
        .pass(ratahq_identity::recovery::RECOVERY_QUARANTINE_SECONDS)
        .await;
    for token in [world.first.clone(), world.second.clone()] {
        is_refused(
            world.finish_recovery_by(&token, "alice").await,
            "identity-recovery-adjudicator-conflict",
            "",
        );
    }
    let third = world.third.clone();
    world.finish_recovery_by(&third, "alice").await.unwrap();
    assert_eq!(world.control("alice"), ControlState::Controlled);
}

/// Carol recovers with a code, which leaves an empty set of passkeys, and is merged into alice by
/// mistake. After the split one of the two leaves. In a copy from before the split, the list is
/// applied before anybody splits again: the empty set ends with carol's leave, not with alice's.
async fn a_repeated_split_after_a_restore_knows_who_left<B: Backend>(backend: &B) {
    for who in ["carol", "alice"] {
        let sub = format!("sub-{who}");
        let mut world = World::new(backend).await;
        let codes = world.codes("sub-carol").await;
        world.add_passkey("sub-carol", 4).await.unwrap();
        world.recover(&codes[0]).await;
        world
            .pass(ratahq_identity::recovery::RECOVERY_QUARANTINE_SECONDS)
            .await;
        world.finish_recovery("carol").await.unwrap();
        let waits = |world: &World<'_, B>| {
            world
                .rows()
                .iter()
                .any(|(collection, key, _)| collection.contains("passkey") && key.contains("carol"))
        };
        assert!(waits(&world));
        let record = world.merge_carol().await;
        let merged = world.backup().await;
        world.split_off(&record).await;
        assert!(waits(&world));
        if who == "alice" {
            let session = world.login(&sub).await.unwrap();
            let session = world.confirm(&sub, session, StepUpAction::Leave).await;
            let linked = world.leaves_all(who);
            world
                .service
                .subject_leave(
                    &session.handle,
                    &session.csrf_token,
                    &fresh_key(),
                    &linked,
                    world.at,
                )
                .await
                .unwrap();
        } else {
            // Whoever was separated has no sign-in, so this stands for a session of theirs. An
            // end that only the list tells of would not say who left.
            let own = world
                .identity()
                .test_subject_capability(
                    &subject(who),
                    Some(&consumer_application()),
                    ratahq_identity::SubjectSessionClass::Ordinary,
                )
                .unwrap();
            let left = own.membership().unwrap().clone();
            let leaving = world
                .service
                .commit(|owner| owner.subject_leave_application(own))
                .await
                .unwrap();
            world
                .service
                .commit(|owner| owner.subject_close_departure(&leaving))
                .await
                .unwrap();
            world.service.list_departure(&left).await.unwrap();
        }
        assert_eq!(waits(&world), who == "alice");

        world.database = backend.copy(&merged).await;
        for _ in 0..2 {
            let settled = world.restart().await;
            assert_eq!(settled.splits_pending, 1);
            // Nothing is decided until the adjudicators split again.
            assert!(waits(&world));
        }
        world.at = world.at.max(wall() + 1);
        world.tokens().await;
        world.split_off(&record).await;
        assert_eq!(waits(&world), who == "alice", "{who} left");
        world.restart().await;
        assert_eq!(waits(&world), who == "alice", "{who} left");
        assert!(!world.signs_in(&sub));
        drop(world);
        backend.clear().await;
    }
}

/// Carol linked an account that the product's own sign-in had opened, came back by a return, which
/// closed every sign-in she had, and then unlinked it. Restored from every earlier point, the
/// account is not hers and its closed sign-in opens nothing.
async fn a_restore_of_an_account_unlinked_after_a_return<B: Backend>(backend: &B) {
    const THERE: &str = "sub-declared";
    let mut world = World::new(backend).await;
    let there = ratahq_identity::domain::ApplicationId::new(DECLARED[0]).unwrap();
    let opens = |world: &World<'_, B>| {
        let expected = ratahq_identity::LoginExpectation {
            nonce: LOGIN_NONCE,
            now_unix_seconds: world.at,
            max_age_seconds: None,
        };
        let route = ratahq_identity::domain::ProviderRouteId::new(INVITED_ROUTE).unwrap();
        let token = id_token_at(THERE, world.at);
        let identity = world.identity();
        let login = identity.verify_provider_login(&there, &route, &token, &expected);
        let session = identity.login_session_capability(login.unwrap(), world.at);
        session.is_ok()
    };
    let account = world
        .service
        .commit(|owner| Ok(declare_there(owner, &somebody_else(), THERE)?.0))
        .await
        .unwrap();
    let mut backups = vec![world.backup().await];
    assert!(opens(&world));
    world
        .service
        .commit(|owner| {
            let cap = signed_in(owner.identity(), "sub-carol")?;
            let cap = owner.touch_identity().test_confirmed_to_link(cap, NOW)?;
            Ok(owner.subject_claim_membership(&cap, &account, "ceremony-carol", NOW)?)
        })
        .await
        .unwrap();
    world.service.list_link(&account).await.unwrap();
    assert!(!opens(&world));
    backups.push(world.backup().await);

    let first = world.first.clone();
    world.compromise("carol", &first).await.unwrap();
    backups.push(world.backup().await);
    // Both adjudicators see that only a return opens the account that she linked.
    let candidate = world
        .service
        .read_authority()
        .identity_return_candidate(&first, "carol", world.at)
        .unwrap();
    let linked: Vec<_> = candidate
        .account
        .returnable
        .iter()
        .filter(|one| one.linked)
        .map(|one| &one.membership)
        .collect();
    assert_eq!(linked, [&account]);
    let mut command = world.proposal("carol", &world.request_code(NEW));
    command.memberships = vec![account.to_string()];
    let id = world.approved(command).await;
    world.tell(&id).await;
    backups.push(world.backup().await);
    world.pass(RETURN_WAIT_SECONDS).await;
    world.complete(NEW).await.unwrap();
    backups.push(world.backup().await);

    let at = world.at;
    world
        .service
        .commit(|owner| {
            let identity = owner.identity();
            let cap = identity.login_session_capability(login_at(identity, NEW, at), at)?;
            let cap = owner.touch_identity().test_confirmed_to_link(cap, at)?;
            owner.touch_identity().unlink_account(&cap, &account, at)?;
            owner.end_unlinked_permissions(&account, cap.subject())
        })
        .await
        .unwrap();
    world.service.list_link(&account).await.unwrap();
    assert!(!opens(&world));
    backups.push(world.backup().await);

    for (point, backup) in backups.iter().enumerate() {
        let settled = world.restore(backup).await;
        let row = world.identity().membership(&account).unwrap();
        assert_eq!(row.subject, somebody_else(), "from point {point}");
        assert!(!opens(&world), "from point {point}");
        assert_eq!(settled.unlinks_waiting, 0, "from point {point}");
        assert_eq!(
            settled.unlinks_applied,
            u64::from(point < 5),
            "from point {point}"
        );
        // Whoever had come back by then keeps the new sign-in; before that it takes a new return.
        assert_eq!(
            settled.access_closed,
            u64::from(point < 4),
            "from point {point}"
        );
        assert_eq!(world.signs_in(NEW), point >= 4, "from point {point}");
        assert!(!world.signs_in("sub-carol"), "from point {point}");
    }
}

/// No code is in anything the database keeps: no event, receipt, history entry or session.
async fn no_code_is_stored<B: Backend>(backend: &B) {
    let mut world = World::new(backend).await;
    let id = world.waiting().await;
    let objection = world.objection_code(&id).await;
    let request = world.request_code(NEW);
    world.stop(&id).await.unwrap();
    let dump = backend.dump(&world.database).await;
    for (_, _, value) in world.rows() {
        assert!(!value.contains(&objection) && !value.contains(&request));
    }
    for secret in [&objection, &request] {
        assert!(!dump.contains(secret.as_str()) && !dump.contains(&hex::encode(secret)));
    }
    assert!(!dump.contains(&hex::encode("ob1_")) && !dump.contains(&hex::encode("rr1_")));
    drop(world);
    backend.clear().await;
}

/// Each scenario twice, by one name.
mod memory {
    #[tokio::test]
    async fn an_objection_and_a_completion_race() {
        super::objection_against_completion(&super::Memory).await;
    }

    #[tokio::test]
    async fn two_approvals_make_one_return() {
        super::two_approvals_at_once(&super::Memory).await;
    }

    #[tokio::test]
    async fn an_approval_races_a_compromise_a_merge_and_a_claim() {
        super::approval_against_other_commands(&super::Memory).await;
    }

    #[tokio::test]
    async fn an_approval_and_a_code_recovery_race() {
        super::approval_against_code_recovery(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_stop_races_an_objection_and_a_completion() {
        super::a_stop_against_an_objection_and_a_completion(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_notice_and_an_objection_race() {
        super::notice_against_objection(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_leave_and_a_compromise_race() {
        super::leave_against_compromise(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_leave_races_an_approval_and_a_completion() {
        super::leave_against_approval_and_completion(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_compromise_and_a_completion_race() {
        super::compromise_against_completion(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_completion_sent_twice_makes_one_sign_in() {
        super::a_completion_sent_twice(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_lost_completion_answer_leaves_a_working_sign_in() {
        super::a_completion_whose_answer_was_lost(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_return_survives_a_restart_in_every_state() {
        super::a_restart_in_every_state(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_crash_before_the_list_is_repaired_at_start_up() {
        super::a_crash_before_the_list_is_written(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_restored_backup_brings_no_return_back() {
        super::a_restore_from_before_what_became_of_a_return(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_returned_person_replaces_passkeys_once() {
        super::a_returned_person_adds_one_passkey_again(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_compromise_ends_a_code_recovery_for_good() {
        super::a_compromise_during_a_code_recovery(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_restored_backup_keeps_a_compromise() {
        super::a_restore_from_before_a_compromise(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_repeated_split_knows_who_left() {
        super::a_repeated_split_after_a_restore_knows_who_left(&super::Memory).await;
    }

    #[tokio::test]
    async fn no_code_reaches_the_database() {
        super::no_code_is_stored(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_newer_backup_of_another_line_keeps_what_was_closed() {
        super::a_restore_of_a_newer_copy_of_another_line(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_restored_merge_closes_whoever_holds_the_access() {
        super::a_restore_across_a_merge_closes_whoever_holds_the_access(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_repeated_split_closes_what_waited() {
        super::a_repeated_split_closes_what_waited_for_it(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_split_does_not_wait_for_the_closed_person() {
        super::a_split_is_repeated_while_the_closed_person_waits(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_split_does_not_wait_for_whoever_left() {
        super::a_split_is_repeated_although_the_closed_person_left(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_restore_mixes_up_nobodys_last_sign_in() {
        super::whoever_empties_an_account_empties_nobody_elses(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_restore_fills_no_emptied_account() {
        super::an_emptied_account_stays_empty_in_an_early_copy(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_product_gives_itself_nothing_after_two_mistakes() {
        super::a_product_permits_itself_nothing_on_a_mistaken_account(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_restored_closing_is_applied_once() {
        super::a_closing_of_somebody_no_split_restored(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_later_split_closes_nobody_again() {
        super::a_later_split_after_a_closing_that_waited(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_repeated_split_lists_whom_it_closed() {
        super::a_repeated_split_that_restored_nobody(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_code_recovery_answers_a_compromise_for_good() {
        super::a_code_recovery_after_a_compromise_stays(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_restored_backup_keeps_who_recorded_a_compromise() {
        super::a_restore_keeps_who_recorded_the_compromise(&super::Memory).await;
    }

    #[tokio::test]
    async fn a_restored_backup_keeps_an_unlinked_account_closed() {
        super::a_restore_of_an_account_unlinked_after_a_return(&super::Memory).await;
    }
}

/// `postgres-gate.sh` names each of these, runs them with a database and refuses a skip.
mod postgres {
    async fn with_database(scenario: impl AsyncFnOnce(&super::Postgres)) {
        if let Some(backend) = super::Postgres::from_environment().await {
            scenario(&backend).await;
        }
    }

    #[tokio::test]
    async fn an_objection_and_a_completion_race() {
        with_database(super::objection_against_completion).await;
    }

    #[tokio::test]
    async fn two_approvals_make_one_return() {
        with_database(super::two_approvals_at_once).await;
    }

    #[tokio::test]
    async fn an_approval_races_a_compromise_a_merge_and_a_claim() {
        with_database(super::approval_against_other_commands).await;
    }

    #[tokio::test]
    async fn an_approval_and_a_code_recovery_race() {
        with_database(super::approval_against_code_recovery).await;
    }

    #[tokio::test]
    async fn a_stop_races_an_objection_and_a_completion() {
        with_database(super::a_stop_against_an_objection_and_a_completion).await;
    }

    #[tokio::test]
    async fn a_notice_and_an_objection_race() {
        with_database(super::notice_against_objection).await;
    }

    #[tokio::test]
    async fn a_leave_and_a_compromise_race() {
        with_database(super::leave_against_compromise).await;
    }

    #[tokio::test]
    async fn a_leave_races_an_approval_and_a_completion() {
        with_database(super::leave_against_approval_and_completion).await;
    }

    #[tokio::test]
    async fn a_compromise_and_a_completion_race() {
        with_database(super::compromise_against_completion).await;
    }

    #[tokio::test]
    async fn a_completion_sent_twice_makes_one_sign_in() {
        with_database(super::a_completion_sent_twice).await;
    }

    #[tokio::test]
    async fn a_lost_completion_answer_leaves_a_working_sign_in() {
        with_database(super::a_completion_whose_answer_was_lost).await;
    }

    #[tokio::test]
    async fn a_return_survives_a_restart_in_every_state() {
        with_database(super::a_restart_in_every_state).await;
    }

    #[tokio::test]
    async fn a_crash_before_the_list_is_repaired_at_start_up() {
        with_database(super::a_crash_before_the_list_is_written).await;
    }

    #[tokio::test]
    async fn a_restored_backup_brings_no_return_back() {
        with_database(super::a_restore_from_before_what_became_of_a_return).await;
    }

    #[tokio::test]
    async fn a_returned_person_replaces_passkeys_once() {
        with_database(super::a_returned_person_adds_one_passkey_again).await;
    }

    #[tokio::test]
    async fn a_compromise_ends_a_code_recovery_for_good() {
        with_database(super::a_compromise_during_a_code_recovery).await;
    }

    #[tokio::test]
    async fn a_restored_backup_keeps_a_compromise() {
        with_database(super::a_restore_from_before_a_compromise).await;
    }

    #[tokio::test]
    async fn a_repeated_split_knows_who_left() {
        with_database(super::a_repeated_split_after_a_restore_knows_who_left).await;
    }

    #[tokio::test]
    async fn no_code_reaches_the_database() {
        with_database(super::no_code_is_stored).await;
    }

    #[tokio::test]
    async fn a_newer_backup_of_another_line_keeps_what_was_closed() {
        with_database(super::a_restore_of_a_newer_copy_of_another_line).await;
    }

    #[tokio::test]
    async fn a_restored_merge_closes_whoever_holds_the_access() {
        with_database(super::a_restore_across_a_merge_closes_whoever_holds_the_access).await;
    }

    #[tokio::test]
    async fn a_repeated_split_closes_what_waited() {
        with_database(super::a_repeated_split_closes_what_waited_for_it).await;
    }

    #[tokio::test]
    async fn a_split_does_not_wait_for_the_closed_person() {
        with_database(super::a_split_is_repeated_while_the_closed_person_waits).await;
    }

    #[tokio::test]
    async fn a_split_does_not_wait_for_whoever_left() {
        with_database(super::a_split_is_repeated_although_the_closed_person_left).await;
    }

    #[tokio::test]
    async fn a_restore_mixes_up_nobodys_last_sign_in() {
        with_database(super::whoever_empties_an_account_empties_nobody_elses).await;
    }

    #[tokio::test]
    async fn a_restore_fills_no_emptied_account() {
        with_database(super::an_emptied_account_stays_empty_in_an_early_copy).await;
    }

    #[tokio::test]
    async fn a_product_gives_itself_nothing_after_two_mistakes() {
        with_database(super::a_product_permits_itself_nothing_on_a_mistaken_account).await;
    }

    #[tokio::test]
    async fn a_restored_closing_is_applied_once() {
        with_database(super::a_closing_of_somebody_no_split_restored).await;
    }

    #[tokio::test]
    async fn a_later_split_closes_nobody_again() {
        with_database(super::a_later_split_after_a_closing_that_waited).await;
    }

    #[tokio::test]
    async fn a_repeated_split_lists_whom_it_closed() {
        with_database(super::a_repeated_split_that_restored_nobody).await;
    }

    #[tokio::test]
    async fn a_code_recovery_answers_a_compromise_for_good() {
        with_database(super::a_code_recovery_after_a_compromise_stays).await;
    }

    #[tokio::test]
    async fn a_restored_backup_keeps_who_recorded_a_compromise() {
        with_database(super::a_restore_keeps_who_recorded_the_compromise).await;
    }

    #[tokio::test]
    async fn a_restored_backup_keeps_an_unlinked_account_closed() {
        with_database(super::a_restore_of_an_account_unlinked_after_a_return).await;
    }
}

/// One schema for each database and each copy of it.
struct Postgres {
    url: String,
    admin: sqlx::PgPool,
    made: std::cell::RefCell<Vec<Database<ratahq_store_postgres::PostgresStore>>>,
}

impl Postgres {
    async fn from_environment() -> Option<Self> {
        let Ok(url) = std::env::var("RATAHQ_TEST_DATABASE_URL") else {
            assert!(
                std::env::var_os("RATAHQ_REQUIRE_POSTGRES").is_none(),
                "RATAHQ_REQUIRE_POSTGRES is set without RATAHQ_TEST_DATABASE_URL"
            );
            eprintln!("skipped: RATAHQ_TEST_DATABASE_URL unset");
            return None;
        };
        let admin = sqlx::PgPool::connect(&url).await.unwrap();
        Some(Self {
            url,
            admin,
            made: Default::default(),
        })
    }

    async fn run(&self, statement: String) {
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&self.admin)
            .await
            .unwrap();
    }

    async fn tables(&self, schema: &str) -> Vec<String> {
        sqlx::query_scalar("SELECT tablename::text FROM pg_tables WHERE schemaname = $1")
            .bind(schema)
            .fetch_all(&self.admin)
            .await
            .unwrap()
    }
}

impl Backend for Postgres {
    type Store = ratahq_store_postgres::PostgresStore;

    async fn fresh(&self) -> Database<Self::Store> {
        let schema = format!("returns_{}_{}", std::process::id(), next());
        self.run(format!("CREATE SCHEMA {schema}")).await;
        let options = self
            .url
            .parse::<sqlx::postgres::PgConnectOptions>()
            .unwrap()
            .options([("search_path", schema.as_str())]);
        let database = Database {
            store: ratahq_store_postgres::PostgresStore::connect_with_options(options)
                .await
                .unwrap(),
            schema,
        };
        self.made.borrow_mut().push(database.clone());
        database
    }

    async fn copy(&self, from: &Database<Self::Store>) -> Database<Self::Store> {
        let copy = self.fresh().await;
        // What the restored service reads. Sessions of the backup are not needed.
        for table in [
            "service_snapshots",
            "authority_entities",
            "authority_tokens",
            "operations",
            "business_history",
            "business_history_high_water",
        ] {
            self.run(format!(
                "INSERT INTO {}.{table} SELECT * FROM {}.{table}",
                copy.schema, from.schema
            ))
            .await;
        }
        copy
    }

    async fn dump(&self, database: &Database<Self::Store>) -> String {
        let mut dump = String::new();
        for table in self.tables(&database.schema).await {
            let rows: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                "SELECT row::text FROM {}.{table} AS row",
                database.schema
            )))
            .fetch_all(&self.admin)
            .await
            .unwrap();
            dump.extend(rows);
        }
        assert!(dump.contains("alice") || dump.contains(&hex::encode("alice")));
        dump
    }

    async fn clear(&self) {
        let made = std::mem::take(&mut *self.made.borrow_mut());
        for database in made {
            database.store.close().await;
            self.run(format!("DROP SCHEMA {} CASCADE", database.schema))
                .await;
        }
    }
}
