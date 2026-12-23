//! The tamper table (R8 phase 3): a populated service's shadow rows, altered the ways an
//! adversary who writes every table but holds no key can alter them, must each be refused at
//! load by the check that names the alteration.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use ratahq_state::RowChange;
use ratahq_store::{EntityKey, EntityRow, InMemoryStore, SnapshotRevision, TokenRow};
use ratahq_tenancy::{
    domain::{
        ApplicationId, ApplicationLifecycleState, AttemptId, RegistryRole, TransitionReason,
        UnixSeconds,
    },
    lifecycle::RecordedApprovals,
    registry::TransitionApplication,
};

use super::oracle::{ShadowSnapshot, load_snapshot};
use crate::{
    ContributionPeriod, ContributionPurpose, ManagementOnboardingCommand,
    NarrowOwnerPresentationGrantCommand, PersistedService, RegisterOwnerPresentationGrantCommand,
    WithdrawOwnerPresentationGrantCommand,
    authority_integrity::{
        AuthorityHead, AuthorityIntegrityKeys, IntegrityError, LoadContext, verify_load,
    },
    client_auth::{CLIENT_ASSERTION_TYPE, ClientAssertionRequest, TokenEntropy},
    test_fixtures::*,
};

const GRANT_TENANT: &str = "tenant-management";
const GRANT: &str = "tamper-grant-zero-00001";
const KEPT_GRANT: &str = "tamper-grant-one-000001";

/// R8 phase 5: the in-process, failure-tolerant shadow mode is gone. The rows are the
/// authority, so every failure of change capture or of the revision sequence refuses the
/// command and leaves the installed state untouched; nothing is ever tolerated.
#[test]
fn every_capture_or_sequence_failure_refuses_without_changing_state() {
    use super::{AuthorityState, CommitInput};
    let custody = crate::custody::ServiceCustody::establish(config().custody).unwrap();
    let operator = ratahq_engine::OperatorPrincipal::new(OPERATOR).unwrap();
    let scalars = crate::client_auth::ClientAuthAuthority::new().head_scalars();
    let state = AuthorityState::empty();
    let before = state.fingerprint();
    let refused = state.stage(
        &custody,
        &operator,
        SnapshotRevision(1),
        CommitInput {
            changes: Err(crate::ServiceError::PersistenceFailed {
                detail: "injected capture failure".to_owned(),
            }),
            scalars: scalars.clone(),
        },
    );
    assert!(matches!(
        refused,
        Err(crate::ServiceError::PersistenceFailed { ref detail }) if detail == "injected capture failure"
    ));
    let out_of_sequence = state.stage(
        &custody,
        &operator,
        SnapshotRevision(2),
        CommitInput {
            changes: Ok(Default::default()),
            scalars: scalars.clone(),
        },
    );
    assert!(matches!(
        out_of_sequence,
        Err(crate::ServiceError::PersistenceFailed { .. })
    ));
    let mut absent = config().custody;
    absent.authority_integrity = None;
    let without_secret = crate::custody::ServiceCustody::establish(absent).unwrap();
    assert!(matches!(
        state.stage(
            &without_secret,
            &operator,
            SnapshotRevision(1),
            CommitInput {
                changes: Ok(Default::default()),
                scalars,
            },
        ),
        Err(crate::ServiceError::AuthorityRowsRefused {
            check: "integrity-secret",
            ..
        })
    ));
    assert!(state.fingerprint() == before);
}

#[tokio::test]
async fn the_strided_oracle_loads_large_states_without_agreed_refusals() {
    let refusals = super::oracle::agreed_refusals();
    let loads = super::oracle::strided_full_loads();
    let mut scenario = populated().await;
    while scenario.service.revision().unwrap().0 < 128 {
        let revision = scenario.service.revision().unwrap().0;
        provision(
            &mut scenario.service,
            &format!("strided-subject-{revision}"),
        )
        .await;
    }
    assert!(
        scenario
            .service
            .authority_shadow()
            .snapshot()
            .entities
            .len()
            > 512
    );
    assert!(super::oracle::strided_full_loads() > loads);
    assert_eq!(super::oracle::agreed_refusals(), refusals);
}

/// The start-up read is bounded by the head's entity count, so the head is verified before the
/// read: a stored head whose count was raised (here to `u64::MAX`, over the real rows of a
/// populated store) refuses at its signature, before any row read could use the count.
#[tokio::test]
async fn an_unverified_head_count_cannot_expand_the_startup_read_budget() {
    use ratahq_store::ServiceStateStore;
    let scenario = populated().await;
    let store = scenario.service.store_for_test().clone();
    let operator = ratahq_engine::OperatorPrincipal::new(OPERATOR).unwrap();
    let stored = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    let mut wire: serde_json::Value =
        serde_json::from_slice(&stored.snapshot.snapshot_bytes).unwrap();
    assert!(wire["entity_count"].as_u64().unwrap() > 0);
    wire["entity_count"] = serde_json::json!(u64::MAX);
    let mut wire = serde_json::to_vec(&wire).unwrap();
    // A forged count re-tagged at the store's next revision, so only the signature can refuse.
    let next = SnapshotRevision(stored.revision.0 + 1);
    wire = String::from_utf8(wire)
        .unwrap()
        .replacen(
            &format!("\"revision\":{}", stored.revision.0),
            &format!("\"revision\":{}", next.0),
            1,
        )
        .into_bytes();
    // The forged head replaces the stored one; no row is written.
    store
        .commit_authority(
            &operator,
            ratahq_store::AuthorityCommit {
                head: &ratahq_store::SealedServiceSnapshot {
                    snapshot_bytes: wire,
                },
                expected: Some(stored.revision),
                entities: &[],
                token_inserts: &[],
                token_deletes: &[],
                operation: None,
            },
        )
        .await
        .unwrap();
    drop(scenario);
    let refused = PersistedService::start(config(), store).await.unwrap_err();
    assert!(
        matches!(
            refused,
            crate::ServiceError::AuthorityRowsRefused {
                check: "head-signature",
                ..
            }
        ),
        "{refused:?}"
    );
}

#[tokio::test]
async fn real_identity_and_tenancy_capture_prove_base_presence_in_both_directions() {
    use crate::authority_integrity::{
        AdvanceContext, AuthorityChanges, CapturedRow, IntegrityState, WitnessIndex,
    };
    let mut scenario = populated().await;
    let identity_rows = scenario
        .service
        .commit(|owner| {
            let base = owner.identity().clone();
            owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: GRANT_TENANT.to_owned(),
                subject: "capture-presence-one".to_owned(),
                participation_epoch: "epoch-capture-presence-one".to_owned(),
                account_user: "account-capture-presence-one".to_owned(),
            })?;
            let mut captured = Vec::<(RowChange, bool)>::new();
            owner
                .identity()
                .clone()
                .take_changes_with_base(&base, &mut |row, held| captured.push((row, held)))?;
            Ok(captured)
        })
        .await
        .unwrap();

    let registry_base = scenario.service.service().registry().clone();
    let mut registry_live = registry_base.clone();
    registry_live
        .transition(TransitionApplication {
            application: ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
            to: ApplicationLifecycleState::Decommissioning,
            reason: TransitionReason::new("capture-presence").unwrap(),
            approvals: RecordedApprovals::none(),
            actor_role: RegistryRole::TenantApplicationAdministrator,
            now: UnixSeconds(NOW + 1),
            reactivation_credential: None,
            reactivation_rotation_window: None,
        })
        .unwrap();
    let mut registry_rows = Vec::<(RowChange, bool)>::new();
    registry_live
        .take_changes_with_base(&registry_base, |row, held| registry_rows.push((row, held)))
        .unwrap();

    let custody = scenario.service.service().core.custody();
    let scalars = scenario
        .service
        .service()
        .core
        .client_authority()
        .head_scalars();
    let context = AdvanceContext {
        keys: custody.authority_integrity().unwrap(),
        signer: custody.state_binding_signer(),
        operator: OPERATOR,
        revision: SnapshotRevision(1),
        scalars: &scalars,
    };
    for rows in [identity_rows, registry_rows] {
        for held in [false, true] {
            let (row, captured_presence) =
                rows.iter().find(|(_, present)| *present == held).unwrap();
            let changes = AuthorityChanges {
                rows: vec![CapturedRow {
                    change: row.clone(),
                    base: super::presence(*captured_presence),
                }],
                tokens: Vec::new(),
            };
            let mut witness = WitnessIndex::default();
            let mut state = IntegrityState::default();
            if !held {
                let first = state.advance(&witness, &context, &changes).unwrap();
                witness.apply(first.witness_updates);
                state = first.integrity_after;
            }
            assert!(matches!(
                state.advance(&witness, &context, &changes),
                Err(IntegrityError::WitnessDisagreesWithBase { base_held, .. }) if base_held == held
            ));
        }
    }
}

struct Scenario {
    service: PersistedService<InMemoryStore>,
    /// The shadow's rows after each installed commit, by revision.
    snapshots: BTreeMap<u64, ShadowSnapshot>,
    registered: u64,
    narrowed: u64,
    withdrawn: u64,
}

impl Scenario {
    fn record(&mut self) -> u64 {
        let revision = self.service.revision().unwrap().0;
        self.snapshots
            .insert(revision, self.service.authority_shadow().snapshot());
        revision
    }

    fn latest(&self) -> (u64, ShadowSnapshot) {
        let (revision, snapshot) = self.snapshots.last_key_value().unwrap();
        (*revision, snapshot.clone())
    }

    fn load(&self, snapshot: &ShadowSnapshot, revision: u64) -> Result<(), IntegrityError> {
        self.load_with(
            self.service
                .service()
                .core
                .custody()
                .authority_integrity()
                .unwrap(),
            OPERATOR,
            snapshot,
            revision,
        )
    }

    fn load_with(
        &self,
        keys: &AuthorityIntegrityKeys,
        operator: &str,
        snapshot: &ShadowSnapshot,
        revision: u64,
    ) -> Result<(), IntegrityError> {
        let custody = self.service.service().core.custody();
        let verifying_key = custody.state_binding_verifying_key().unwrap();
        load_snapshot(
            &LoadContext {
                keys,
                verifying_key: &verifying_key,
                operator,
                stored_revision: SnapshotRevision(revision),
            },
            config().handle_key,
            snapshot,
        )
        .map(|_| ())
    }

    fn keys(&self) -> &AuthorityIntegrityKeys {
        self.service
            .service()
            .core
            .custody()
            .authority_integrity()
            .unwrap()
    }
}

fn entropy(index: u8) -> TokenEntropy {
    let mut bytes = [9_u8; 32];
    bytes[0] = index;
    TokenEntropy::from_csprng(bytes).unwrap()
}

async fn exchange(
    service: &mut PersistedService<InMemoryStore>,
    client: &str,
    kid: &str,
    seed: u8,
    jti: &str,
    index: u8,
) -> String {
    let assertion = assertion(client, kid, seed, jti);
    service
        .commit(|owner| {
            owner.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: client,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                entropy(index),
                NOW,
            )
        })
        .await
        .unwrap()
        .access_token
}

async fn provision(service: &mut PersistedService<InMemoryStore>, subject: &str) -> String {
    service
        .commit(|owner| {
            owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: GRANT_TENANT.to_owned(),
                subject: subject.to_owned(),
                participation_epoch: format!("epoch-{subject}"),
                account_user: format!("account-{subject}"),
            })
        })
        .await
        .unwrap()
        .handle
}

fn period(starts_at: u64, ends_at: u64) -> ContributionPeriod {
    ContributionPeriod {
        starts_at_unix_seconds: starts_at,
        ends_at_unix_seconds: ends_at,
    }
}

fn register(key: &str, grant: &str, subject: &str) -> RegisterOwnerPresentationGrantCommand {
    RegisterOwnerPresentationGrantCommand {
        idempotency_key: format!("tamper-grant-{key:_<16}"),
        created_at_unix_seconds: NOW,
        owner_presentation_grant_id: grant.to_owned(),
        subject: subject.to_owned(),
        purpose: ContributionPurpose::LivingRecord,
        recipient: "tamper-recipient".to_owned(),
        period: period(1, NOW),
        expected_consent_revision: 0,
    }
}

/// Genesis, management install and tokens, onboarding, memberships, then an owner grant that is
/// registered, narrowed (rows replaced, count unchanged) and withdrawn (a row deleted), and a
/// second grant that stays.
async fn populated() -> Scenario {
    let mut service = PersistedService::start(config(), InMemoryStore::new_with_clock(NOW))
        .await
        .unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(NOW))
        .await
        .unwrap();
    let mut scenario = Scenario {
        service,
        snapshots: BTreeMap::new(),
        registered: 0,
        narrowed: 0,
        withdrawn: 0,
    };
    scenario.record();
    scenario
        .service
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await
        .unwrap();
    scenario.record();
    let manager = exchange(
        &mut scenario.service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "tamper-manager",
        1,
    )
    .await;
    scenario.record();
    scenario
        .service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: "tamper-onboard-consumer".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: CONSUMER_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    scenario.record();
    let consumer = exchange(
        &mut scenario.service,
        CONSUMER_CLIENT,
        CONSUMER_KEY,
        CONSUMER_SEED,
        "tamper-consumer",
        2,
    )
    .await;
    scenario.record();
    let zero = provision(&mut scenario.service, "tamper-subject-0").await;
    scenario.record();
    let one = provision(&mut scenario.service, "tamper-subject-1").await;
    scenario.record();
    scenario
        .service
        .register_owner_presentation_grant(&consumer, register("zero", GRANT, &zero), NOW)
        .await
        .unwrap();
    scenario.registered = scenario.record();
    scenario
        .service
        .narrow_owner_presentation_grant(
            &consumer,
            NarrowOwnerPresentationGrantCommand {
                idempotency_key: "tamper-narrow-zero______".to_owned(),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: GRANT.to_owned(),
                subject: zero.clone(),
                period: period(2, NOW - 1),
                expected_consent_revision: 1,
            },
            NOW,
        )
        .await
        .unwrap();
    scenario.narrowed = scenario.record();
    scenario
        .service
        .withdraw_owner_presentation_grant(
            &consumer,
            WithdrawOwnerPresentationGrantCommand {
                idempotency_key: "tamper-withdraw-zero____".to_owned(),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: GRANT.to_owned(),
                subject: zero,
                expected_consent_revision: 2,
            },
            NOW,
        )
        .await
        .unwrap();
    scenario.withdrawn = scenario.record();
    scenario
        .service
        .register_owner_presentation_grant(&consumer, register("one", KEPT_GRANT, &one), NOW)
        .await
        .unwrap();
    scenario.record();
    scenario
}

fn position(snapshot: &ShadowSnapshot, key: &EntityKey) -> usize {
    snapshot
        .entities
        .binary_search_by(|row| row.key().cmp(key))
        .unwrap_or_else(|insert_at| insert_at)
}

fn insert_sorted(snapshot: &mut ShadowSnapshot, row: EntityRow) {
    let at = position(snapshot, &row.key());
    snapshot.entities.insert(at, row);
}

fn head_with(snapshot: &ShadowSnapshot, edit: impl FnOnce(&mut AuthorityHead)) -> AuthorityHead {
    let mut head = AuthorityHead::parse(&snapshot.head_bytes).unwrap();
    edit(&mut head);
    head
}

fn expect(
    label: &str,
    outcome: Result<(), IntegrityError>,
    matches: impl Fn(&IntegrityError) -> bool,
) {
    match &outcome {
        Err(error) if matches(error) => {}
        _ => panic!("{label}: refused with the wrong check: {outcome:?}"),
    }
}

#[tokio::test]
async fn the_populated_shadow_loads_to_the_live_state() {
    let scenario = populated().await;
    let (revision, snapshot) = scenario.latest();
    assert_eq!(revision, scenario.service.revision().unwrap().0);
    assert!(snapshot.entities.len() > 20 && snapshot.tokens.len() == 2);
    let collections: std::collections::BTreeSet<&str> = snapshot
        .entities
        .iter()
        .map(|row| row.collection.split('/').next().unwrap())
        .collect();
    assert_eq!(
        collections,
        std::collections::BTreeSet::from(["client", "grants", "identity", "tenancy"])
    );
    let custody = scenario.service.service().core.custody();
    let verifying_key = custody.state_binding_verifying_key().unwrap();
    let (_, loaded) = load_snapshot(
        &LoadContext {
            keys: custody.authority_integrity().unwrap(),
            verifying_key: &verifying_key,
            operator: OPERATOR,
            stored_revision: SnapshotRevision(revision),
        },
        config().handle_key,
        &snapshot,
    )
    .unwrap();
    let live = &scenario.service.service().core;
    assert!(loaded.identity == *live.identity());
    assert_eq!(
        format!("{:?}", loaded.registry),
        format!("{:?}", live.registry())
    );
    assert!(loaded.client_auth == *live.client_authority());
    assert!(loaded.owner_grants == *live.owner_grants());
}

#[tokio::test]
async fn entity_row_tampering_is_refused_by_the_check_it_breaks() {
    let scenario = populated().await;
    let (revision, current) = scenario.latest();
    assert!(scenario.load(&current, revision).is_ok());

    let mut flipped = current.clone();
    flipped.entities[3].value_bytes[0] ^= 1;
    expect(
        "flip a value byte",
        scenario.load(&flipped, revision),
        |error| matches!(error, IntegrityError::RowMacInvalid { .. }),
    );

    let mut forged = current.clone();
    forged.entities[5].row_mac[31] ^= 1;
    expect("flip a MAC", scenario.load(&forged, revision), |error| {
        matches!(error, IntegrityError::RowMacInvalid { .. })
    });

    let mut dropped = current.clone();
    dropped.entities.remove(7);
    let n = current.entities.len() as u64;
    expect("drop a row", scenario.load(&dropped, revision), |error| {
        *error
            == IntegrityError::SetCountMismatch {
                expected: n,
                found: n - 1,
            }
    });

    // The withdrawn grant's row existed at the narrowing and was deleted since.
    let earlier = &scenario.snapshots[&scenario.narrowed];
    let deleted = earlier
        .entities
        .iter()
        .find(|row| row.collection == "grants/grant" && row.entity_key.contains(GRANT))
        .unwrap()
        .clone();
    assert!(
        !current
            .entities
            .iter()
            .any(|row| row.key() == deleted.key()),
        "the withdrawn grant's row is deleted"
    );
    let mut resurrected = current.clone();
    insert_sorted(&mut resurrected, deleted.clone());
    expect(
        "resurrect a deleted row",
        scenario.load(&resurrected, revision),
        |error| *error == IntegrityError::RowCountExceedsHead { expected: n },
    );
    let mut resurrected_in_place = resurrected.clone();
    let victim = position(&resurrected_in_place, &deleted.key()) + 1;
    resurrected_in_place.entities.remove(victim);
    expect(
        "resurrect a deleted row and drop another to keep the count",
        scenario.load(&resurrected_in_place, revision),
        |error| *error == IntegrityError::SetDigestMismatch,
    );

    let registered = &scenario.snapshots[&scenario.registered];
    let older = registered
        .entities
        .iter()
        .find(|old| {
            current
                .entities
                .iter()
                .any(|row| row.key() == old.key() && row.row_mac != old.row_mac)
        })
        .unwrap()
        .clone();
    let mut rolled_back = current.clone();
    let at = position(&rolled_back, &older.key());
    rolled_back.entities[at] = older;
    expect(
        "roll one row back to an older valid version",
        scenario.load(&rolled_back, revision),
        |error| *error == IntegrityError::SetDigestMismatch,
    );

    let mut swapped = current.clone();
    let first_key = swapped.entities[10].entity_key.clone();
    swapped.entities[10].entity_key = swapped.entities[11].entity_key.clone();
    swapped.entities[11].entity_key = first_key;
    expect(
        "swap two rows' keys",
        scenario.load(&swapped, revision),
        |error| matches!(error, IntegrityError::RowMacInvalid { .. }),
    );

    let mut moved_collection = current.clone();
    let row = moved_collection
        .entities
        .iter_mut()
        .find(|row| row.collection == "client/onboarding-package")
        .unwrap();
    row.collection = "client/consumed-onboarding-package".to_owned();
    expect(
        "move a row to another collection",
        scenario.load(&moved_collection, revision),
        |error| matches!(error, IntegrityError::RowMacInvalid { .. }),
    );

    let mut moved_tenant = current.clone();
    let row = moved_tenant
        .entities
        .iter_mut()
        .find(|row| row.tenant_id.is_some())
        .unwrap();
    row.tenant_id = Some("tenant-other".to_owned());
    expect(
        "move a row to another tenant",
        scenario.load(&moved_tenant, revision),
        |error| matches!(error, IntegrityError::RowMacInvalid { .. }),
    );
    let mut tenant_added = current.clone();
    let row = tenant_added
        .entities
        .iter_mut()
        .find(|row| row.tenant_id.is_none())
        .unwrap();
    row.tenant_id = Some("tenant-management".to_owned());
    expect(
        "give a tenantless row a tenant",
        scenario.load(&tenant_added, revision),
        |error| matches!(error, IntegrityError::RowMacInvalid { .. }),
    );

    // A row authenticated for another operator, under this deployment's own keys.
    let mut moved_operator = current.clone();
    let row = &mut moved_operator.entities[4];
    row.row_mac = scenario.keys().row_mac("operator-elsewhere", row).unwrap();
    expect(
        "move a row from another operator",
        scenario.load(&moved_operator, revision),
        |error| matches!(error, IntegrityError::RowMacInvalid { .. }),
    );
    expect(
        "load under another operator",
        scenario.load_with(scenario.keys(), "operator-elsewhere", &current, revision),
        |error| *error == IntegrityError::HeadOperatorMismatch,
    );

    let mut duplicated = current.clone();
    let copy = duplicated.entities[6].clone();
    duplicated.entities.insert(7, copy);
    expect(
        "duplicate a row",
        scenario.load(&duplicated, revision),
        |error| matches!(error, IntegrityError::DuplicateRow { .. }),
    );

    let foreign = AuthorityIntegrityKeys::from_secret(&[0x3c; 32]);
    expect(
        "the wrong authority_integrity key",
        scenario.load_with(&foreign, OPERATOR, &current, revision),
        |error| matches!(error, IntegrityError::RowMacInvalid { .. }),
    );
}

#[tokio::test]
async fn a_head_from_another_revision_is_refused() {
    let scenario = populated().await;
    // The narrowing replaced rows without changing the count.
    let (narrowed, registered) = (scenario.narrowed, scenario.registered);
    assert_eq!(narrowed, registered + 1);
    let at_narrowed = &scenario.snapshots[&narrowed];
    let at_registered = &scenario.snapshots[&registered];
    assert_eq!(at_narrowed.entities.len(), at_registered.entities.len());

    let older_head = ShadowSnapshot {
        head_bytes: at_registered.head_bytes.clone(),
        ..at_narrowed.clone()
    };
    expect(
        "rows of r with the head of r-1",
        scenario.load(&older_head, registered),
        |error| {
            matches!(error, IntegrityError::RowWrittenAfterHead { written, revision, .. }
            if *written == narrowed && *revision == registered)
        },
    );
    let newer_head = ShadowSnapshot {
        head_bytes: at_narrowed.head_bytes.clone(),
        ..at_registered.clone()
    };
    expect(
        "rows of r with the head of r+1",
        scenario.load(&newer_head, narrowed),
        |error| *error == IntegrityError::SetDigestMismatch,
    );
    expect(
        "a head older than the store's revision",
        scenario.load(at_registered, narrowed),
        |error| {
            *error
                == IntegrityError::StaleHead {
                    head: registered,
                    store: narrowed,
                }
        },
    );
}

#[tokio::test]
async fn head_tampering_is_refused_and_the_tag_covers_every_scalar() {
    let scenario = populated().await;
    let (revision, current) = scenario.latest();
    let signer = scenario
        .service
        .service()
        .core
        .custody()
        .state_binding_signer();

    let mut unknown: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&current.head_bytes).unwrap();
    unknown.insert("nonce".to_owned(), serde_json::Value::from(0));
    let unknown_key = ShadowSnapshot {
        head_bytes: serde_json::to_vec(&unknown).unwrap(),
        ..current.clone()
    };
    expect(
        "a head with an unknown key",
        scenario.load(&unknown_key, revision),
        |error| matches!(error, IntegrityError::HeadMalformed { .. }),
    );

    let mut text = String::from_utf8(current.head_bytes.clone()).unwrap();
    let marker = "\"signature_hex\":\"";
    let at = text.find(marker).unwrap() + marker.len();
    let replacement = if &text[at..=at] == "0" { "1" } else { "0" };
    text.replace_range(at..=at, replacement);
    let bad_signature = ShadowSnapshot {
        head_bytes: text.into_bytes(),
        ..current.clone()
    };
    expect(
        "a head with a bad signature",
        scenario.load(&bad_signature, revision),
        |error| *error == IntegrityError::HeadSignatureInvalid,
    );

    type Edit = fn(&mut AuthorityHead);
    let edits: [(&str, Edit); 3] = [
        ("clock high water", |head| {
            head.scalars.clock_high_water_unix_seconds += 1
        }),
        ("chain length", |head| {
            head.scalars.contribution_chain_length += 1
        }),
        ("chain head", |head| {
            head.scalars.contribution_chain_head_sha256 =
                ratahq_canonical::sha256_digest(b"another chain")
        }),
    ];
    for (label, edit) in edits {
        let changed = head_with(&current, edit);
        let unsigned = ShadowSnapshot {
            head_bytes: changed.to_bytes().unwrap(),
            ..current.clone()
        };
        expect(label, scenario.load(&unsigned, revision), |error| {
            *error == IntegrityError::HeadSignatureInvalid
        });
        // F1: even a head re-signed by the attribution key fails, because the tag covers the
        // scalar and only the integrity key can recompute it.
        let mut resigned = changed;
        resigned.resign_for_test(signer);
        let resigned = ShadowSnapshot {
            head_bytes: resigned.to_bytes().unwrap(),
            ..current.clone()
        };
        expect(label, scenario.load(&resigned, revision), |error| {
            *error == IntegrityError::SetDigestMismatch
        });
    }
}

/// Probe of the falsifier guarantee `head-revision-in-tag`: the head tag covers the revision.
/// A holder of the attribution key alone moves the current head to the store's next revision
/// and re-signs it. The rows, the count and the set sum are unchanged, the signature verifies
/// and the head is fresh against a store at that revision, so only the integrity-keyed tag can
/// refuse it. Absence probe: the refused load constructs nothing; it never reads which check
/// refused.
#[tokio::test]
async fn probe_a_head_re_signed_at_another_revision_never_loads() {
    let scenario = populated().await;
    let (revision, current) = scenario.latest();
    let signer = scenario
        .service
        .service()
        .core
        .custody()
        .state_binding_signer();
    assert_eq!(scenario.load(&current, revision), Ok(()));
    let mut moved = head_with(&current, |head| {
        head.revision = SnapshotRevision(revision + 1);
    });
    moved.resign_for_test(signer);
    let moved = ShadowSnapshot {
        head_bytes: moved.to_bytes().unwrap(),
        ..current.clone()
    };
    assert!(
        scenario.load(&moved, revision + 1).is_err(),
        "a head re-signed at another revision loaded"
    );
}

fn token_value(client_id: &str, expires_at: u64) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "client_id": client_id,
        "expires_at": expires_at,
    }))
    .unwrap()
}

#[tokio::test]
async fn token_rows_are_authenticated_but_outside_the_entity_set() {
    let scenario = populated().await;
    let (revision, current) = scenario.latest();
    let keys = scenario.keys();
    let token = current.tokens[0].clone();

    let mut forged = current.clone();
    forged.tokens[0].row_mac = [0x5a; 32];
    expect(
        "a forged token row",
        scenario.load(&forged, revision),
        |error| matches!(error, IntegrityError::TokenMacInvalid { .. }),
    );

    let mut wrong_column = current.clone();
    wrong_column.tokens[0].expires_at_unix_seconds += 1;
    expect(
        "a token with a wrong column",
        scenario.load(&wrong_column, revision),
        |error| matches!(error, IntegrityError::TokenMacInvalid { .. }),
    );

    // A token row from a commit the store never acknowledged carries a valid MAC.
    let mut future = current.clone();
    future.tokens[0].issued_revision = SnapshotRevision(revision + 1);
    future.tokens[0].row_mac = keys.token_mac(OPERATOR, &future.tokens[0]);
    expect(
        "a token issued in the future",
        scenario.load(&future, revision),
        |error| matches!(error, IntegrityError::TokenIssuedAfterHead { issued, .. } if *issued == revision + 1),
    );

    let mut removed = current.clone();
    removed.tokens.remove(0);
    assert_eq!(
        scenario.load(&removed, revision),
        Ok(()),
        "a removed token row only denies service"
    );

    // A deleted (expired and pruned) token row coming back: the writer's own row, MAC'ed when it
    // was issued. It names a registered client and verifies; resurrection only revives a record
    // every authorization re-checks against the digest-covered epochs.
    let resurrected_row = |value: Vec<u8>| {
        let mut row = TokenRow {
            verifier: "0".repeat(64),
            client_id: token.client_id.clone(),
            expires_at_unix_seconds: 1,
            issued_revision: SnapshotRevision(revision - 1),
            value_bytes: value,
            row_mac: [0; 32],
        };
        row.row_mac = keys.token_mac(OPERATOR, &row);
        row
    };
    let template: serde_json::Value = serde_json::from_slice(&token.value_bytes).unwrap();
    let mut value = template.clone();
    value["expires_at"] = serde_json::Value::from(1);
    let mut resurrected = current.clone();
    resurrected
        .tokens
        .insert(0, resurrected_row(serde_json::to_vec(&value).unwrap()));
    assert_eq!(
        scenario.load(&resurrected, revision),
        Ok(()),
        "a resurrected expired token is not a refusal of the entity set"
    );

    let mut disagreeing = current.clone();
    disagreeing
        .tokens
        .insert(0, resurrected_row(token_value("client-elsewhere", 1)));
    expect(
        "a resurrected token whose value disagrees with its columns",
        scenario.load(&disagreeing, revision),
        |error| matches!(error, IntegrityError::TokenValueDisagrees { .. }),
    );
}

#[tokio::test]
async fn the_loader_stops_reading_once_the_rows_exceed_the_head_count() {
    let scenario = populated().await;
    let (revision, current) = scenario.latest();
    let custody = scenario.service.service().core.custody();
    let verifying_key = custody.state_binding_verifying_key().unwrap();
    let head = AuthorityHead::parse(&current.head_bytes).unwrap();
    let mut read = 0_u64;
    // Panic on over-read so eager collection cannot masquerade as bounded verification.
    let last = current.entities.last().unwrap().clone();
    let rows = current
        .entities
        .iter()
        .chain(std::iter::repeat(&last))
        .cloned()
        .inspect(|_| {
            read += 1;
            assert!(read <= head.entity_count + 1, "loader read past n + 1");
        });
    let outcome = verify_load(
        &LoadContext {
            keys: custody.authority_integrity().unwrap(),
            verifying_key: &verifying_key,
            operator: OPERATOR,
            stored_revision: SnapshotRevision(revision),
        },
        &current.head_bytes,
        rows,
        std::iter::empty(),
        |_| Ok(()),
        |_| Ok(()),
    );
    assert_eq!(
        outcome.map(|_| ()),
        Err(IntegrityError::RowCountExceedsHead {
            expected: head.entity_count
        })
    );
    assert_eq!(read, head.entity_count + 1);
}

#[tokio::test]
async fn a_refused_command_leaves_the_shadow_byte_identical() {
    let mut scenario = populated().await;
    let before = scenario.service.authority_shadow().fingerprint();
    let refused = scenario
        .service
        .commit(|owner| {
            owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: GRANT_TENANT.to_owned(),
                subject: "tamper-refused".to_owned(),
                participation_epoch: "epoch-refused".to_owned(),
                account_user: "account-refused".to_owned(),
            })?;
            Err::<(), _>(crate::ServiceError::ConsumerRefused {
                code: "tamper-refusal",
                detail: "refused after mutating identity".to_owned(),
            })
        })
        .await;
    assert!(refused.is_err());
    assert!(scenario.service.authority_shadow().fingerprint() == before);
    // An installed commit does move it.
    provision(&mut scenario.service, "tamper-accepted").await;
    assert!(scenario.service.authority_shadow().fingerprint() != before);
}

#[tokio::test]
async fn a_restart_bootstraps_a_shadow_that_matches_the_restored_state() {
    let store = InMemoryStore::new_with_clock(NOW);
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(NOW))
        .await
        .unwrap();
    service
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await
        .unwrap();
    provision(&mut service, "restart-subject").await;
    let revision = service.revision().unwrap();
    let before = service.authority_shadow().snapshot();
    drop(service);
    // Restart verifies the durable rows and preserves each row's write revision.
    let mut restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), Some(revision));
    let snapshot = restarted.authority_shadow().snapshot();
    assert_eq!(snapshot.entities, before.entities);
    assert_eq!(snapshot.tokens, before.tokens);
    assert_eq!(snapshot.head_bytes, before.head_bytes);
    provision(&mut restarted, "restart-subject-2").await;
    let after = restarted.authority_shadow().snapshot();
    assert!(
        after
            .entities
            .iter()
            .any(|row| row.written_revision.0 == revision.0 + 1)
    );
}
