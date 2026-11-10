use ratahq_state::RowChange;

use super::*;
use crate::credential::{CredentialEpochRecordWire, MAX_EPOCHS_PER_APPLICATION};

fn rotation(application: &str, reference: &str, at: u64) -> MintRequest {
    MintRequest {
        application: app(application),
        environment: Environment::Production,
        reference: cred(reference),
        created_at: UnixSeconds(at),
        expires_at: None,
        rotation_window: Some(
            RotationWindow::declare(UnixSeconds(at), UnixSeconds(at + 5_000)).unwrap(),
        ),
    }
}

fn walk(
    registry: &mut ApplicationRegistry,
    application: &str,
    path: &[ApplicationLifecycleState],
    from: u64,
) {
    for (index, to) in path.iter().enumerate() {
        let approvals = if *to == ApplicationLifecycleState::Active {
            two_approvals()
        } else {
            RecordedApprovals::none()
        };
        transition_to(registry, application, *to, approvals, from + index as u64).unwrap();
    }
}

/// A fixed registry exercising every stored collection: several tenants (two singletons, one of
/// them spent by a tombstone), applications in every lifecycle state, rotated, compromised and
/// revoked credential epochs, a reactivation epoch, tombstones, a successor, a staging
/// application and a completed genesis.
fn generated_registry() -> ApplicationRegistry {
    use ApplicationLifecycleState as State;
    let mut registry = registry_after_genesis();
    for (name, kind) in [
        ("tenant-alpha", TenantKind::Ordinary),
        ("tenant-beta", TenantKind::Ordinary),
        ("tenant-gamma", TenantKind::Ordinary),
        ("tenant-solo-a", TenantKind::SystemCreatedSingleton),
        ("tenant-solo-b", TenantKind::SystemCreatedSingleton),
    ] {
        registry.register_tenant(tenant(name, kind), ADMIN).unwrap();
    }
    for (application, owner) in [
        ("app-proposed", "tenant-alpha"),
        ("app-review", "tenant-alpha"),
        ("app-active", "tenant-alpha"),
        ("app-restricted", "tenant-alpha"),
        ("app-suspended", "tenant-alpha"),
        ("app-reactivated", "tenant-beta"),
        ("app-decommissioning", "tenant-beta"),
        ("app-tombstoned", "tenant-alpha"),
        ("app-solo-a", "tenant-solo-a"),
        ("app-solo-b", "tenant-solo-b"),
    ] {
        registry
            .register_application(registration(
                application,
                owner,
                &format!("cred-{application}"),
                &format!("attempt-{application}"),
            ))
            .unwrap();
    }
    registry
        .register_application(RegisterApplication {
            record: record_with("app-staging", "tenant-gamma", Environment::Staging, None),
            attempt: attempt("attempt-app-staging"),
            credential: cred("cred-app-staging"),
            credential_expires_at: Some(UnixSeconds(90_000)),
            now: UnixSeconds(2_000),
            actor_role: ADMIN,
        })
        .unwrap();
    // An idempotent replay records nothing new.
    registry
        .register_application(registration(
            "app-proposed",
            "tenant-alpha",
            "cred-app-proposed",
            "attempt-app-proposed",
        ))
        .unwrap();

    walk(
        &mut registry,
        "management-application",
        &[State::InReview, State::Active],
        3_000,
    );
    walk(&mut registry, "app-review", &[State::InReview], 3_000);
    walk(
        &mut registry,
        "app-active",
        &[State::InReview, State::Active],
        3_000,
    );
    walk(
        &mut registry,
        "app-restricted",
        &[State::InReview, State::Active, State::Restricted],
        3_000,
    );
    walk(
        &mut registry,
        "app-suspended",
        &[State::InReview, State::Active, State::Suspended],
        3_000,
    );
    walk(
        &mut registry,
        "app-reactivated",
        &[State::InReview, State::Active, State::Suspended],
        3_000,
    );
    registry
        .transition(TransitionApplication {
            application: app("app-reactivated"),
            to: State::Restricted,
            reason: TransitionReason::new("reviewed").unwrap(),
            approvals: two_approvals(),
            actor_role: ADMIN,
            now: UnixSeconds(3_100),
            reactivation_credential: Some(cred("cred-app-reactivated-2")),
            reactivation_rotation_window: None,
        })
        .unwrap();
    walk(
        &mut registry,
        "app-decommissioning",
        &[State::InReview, State::Decommissioning],
        3_000,
    );
    walk(
        &mut registry,
        "app-tombstoned",
        &[State::Decommissioning, State::Tombstoned],
        3_000,
    );
    walk(
        &mut registry,
        "app-solo-a",
        &[State::InReview, State::Active],
        3_000,
    );
    walk(
        &mut registry,
        "app-solo-b",
        &[State::Decommissioning, State::Tombstoned],
        3_000,
    );
    walk(&mut registry, "app-staging", &[State::InReview], 3_000);

    // Rotations: epoch 1 rotates out twice over, then the middle epoch is compromised.
    registry
        .credentials
        .mint(rotation("app-active", "cred-app-active-2", 4_000))
        .unwrap();
    registry
        .credentials
        .mint(rotation("app-active", "cred-app-active-3", 4_100))
        .unwrap();
    registry
        .credentials
        .record_compromise(&app("app-active"), CredentialEpoch(2))
        .unwrap();
    registry
        .credentials
        .mint(rotation("app-restricted", "cred-app-restricted-2", 4_000))
        .unwrap();
    registry
        .credentials
        .revoke(&app("app-restricted"), CredentialEpoch(1))
        .unwrap();

    registry
        .register_successor(
            app("app-tombstoned"),
            RegisterApplication {
                record: record_with(
                    "app-successor",
                    "tenant-beta",
                    Environment::Production,
                    Some(app("app-tombstoned")),
                ),
                attempt: attempt("attempt-app-successor"),
                credential: cred("cred-app-successor"),
                credential_expires_at: None,
                now: UnixSeconds(5_000),
                actor_role: ADMIN,
            },
        )
        .unwrap();
    registry
}

/// Captured by sealing [`generated_registry`] with the code as it stood before the registry
/// moved to copy-on-write collections (commit `c9c5711`).
const GOLDEN_SNAPSHOT: &[u8] = include_bytes!("golden_registry_snapshot.json");
const GOLDEN_SIGNATURE: &str = "a650671ea8ed172d54abca0ee60be1a4de23dd08f741a026b4ac349e162fb9faf79ee826264bb3c55bffc4e25874aaf61037f777547a3698952f5a1936d96c02";

#[test]
fn the_generated_registry_seals_to_the_bytes_captured_before_copy_on_write() {
    let registry = generated_registry();
    let sealed = registry.seal(&signer()).unwrap();
    assert_eq!(
        String::from_utf8(sealed.snapshot.clone()).unwrap(),
        String::from_utf8(GOLDEN_SNAPSHOT.to_vec()).unwrap()
    );
    assert_eq!(sealed.signature_hex, GOLDEN_SIGNATURE);
    let mut written = Vec::new();
    registry.write_snapshot(&mut written).unwrap();
    assert_eq!(written, GOLDEN_SNAPSHOT);

    let golden = SealedRegistrySnapshot {
        snapshot: GOLDEN_SNAPSHOT.to_vec(),
        signature_hex: GOLDEN_SIGNATURE.to_owned(),
    };
    let restored = ApplicationRegistry::restore_sealed(&golden, &verifying(&signer())).unwrap();
    assert!(restored == registry);
    assert_eq!(restored.seal(&signer()).unwrap(), golden);
}

fn rows_of(registry: &ApplicationRegistry) -> Vec<RowChange> {
    let mut rows = Vec::new();
    registry.rows(|row| rows.push(row)).unwrap();
    rows
}

fn load(rows: &[RowChange]) -> Result<ApplicationRegistry, TenancyError> {
    let mut loader = RegistryLoader::new();
    for row in rows {
        loader.accept(row)?;
    }
    loader.finish()
}

/// Rows, loaded, equal the live registry, its derived bindings and its sealed round trip; a
/// registry that cannot be sealed or restored cannot be loaded either.
fn assert_rows_load_like_restore(registry: &ApplicationRegistry) {
    let signer = signer();
    let restored = registry.seal(&signer).ok().and_then(|sealed| {
        ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer))
            .ok()
            .map(|restored| (sealed, restored))
    });
    let loaded = load(&rows_of(registry));
    let Some((sealed, restored)) = restored else {
        assert!(
            loaded.is_err(),
            "rows of an unrestorable registry must not load"
        );
        return;
    };
    let loaded = loaded.unwrap();
    assert!(loaded == *registry);
    assert!(loaded == restored);
    assert!(loaded.credentials.bindings() == registry.credentials.bindings());
    assert!(loaded.credentials.bindings() == restored.credentials.bindings());
    assert_eq!(loaded.seal(&signer).unwrap(), sealed);
    assert_eq!(loaded.row_map(), registry.row_map());
    // A loaded registry is a base: nothing is touched.
    let mut probe = loaded.clone();
    let mut changes = Vec::new();
    probe
        .take_changes(&loaded, |change| changes.push(change))
        .unwrap();
    assert!(changes.is_empty(), "{changes:?}");
}

#[test]
fn rows_then_loader_equals_restore() {
    let generated = generated_registry();
    let collections: BTreeSet<&str> = rows_of(&generated)
        .iter()
        .map(|row| row.collection)
        .collect();
    assert_eq!(
        collections,
        BTreeSet::from([
            META_ROWS,
            TENANT_ROWS,
            APPLICATION_ROWS,
            LIFECYCLE_ROWS,
            LIFECYCLE_TRANSITION_ROWS,
            CREDENTIAL_EPOCH_ROWS,
            TOMBSTONE_ROWS,
            ATTEMPT_ROWS,
            SINGLETON_ROWS,
        ])
    );
    assert_rows_load_like_restore(&generated);
    assert_rows_load_like_restore(&ApplicationRegistry::new());
    assert_rows_load_like_restore(&registry_after_genesis());
    for seed in 1..=4 {
        let mut model = RowModel::new(seed);
        for step in 0..300 {
            model.step();
            if step % 30 == 29 {
                assert_rows_load_like_restore(&model.registry);
            }
        }
    }
}

#[test]
fn the_row_tenant_is_the_owning_tenant_where_there_is_exactly_one() {
    let rows = rows_of(&generated_registry());
    let tenant_of = |collection: &str, key: &str| {
        rows.iter()
            .find(|row| row.collection == collection && row.key == key)
            .unwrap()
            .tenant
            .clone()
    };
    let alpha = Some("tenant-alpha".to_owned());
    assert_eq!(tenant_of(APPLICATION_ROWS, "app-active"), alpha);
    assert_eq!(tenant_of(LIFECYCLE_ROWS, "app-tombstoned"), alpha);
    assert_eq!(
        tenant_of(LIFECYCLE_TRANSITION_ROWS, "app-tombstoned|0000000001"),
        alpha
    );
    assert_eq!(
        tenant_of(CREDENTIAL_EPOCH_ROWS, "app-active|0000000003"),
        alpha
    );
    assert_eq!(tenant_of(TOMBSTONE_ROWS, "app-tombstoned"), alpha);
    assert_eq!(
        tenant_of(SINGLETON_ROWS, "tenant-solo-b"),
        Some("tenant-solo-b".to_owned())
    );
    assert_eq!(
        tenant_of(TENANT_ROWS, "tenant-beta"),
        Some("tenant-beta".to_owned())
    );
    assert_eq!(tenant_of(META_ROWS, "-"), None);
    assert_eq!(tenant_of(ATTEMPT_ROWS, "attempt-app-active"), None);
}

// -- row-set model ---------------------------------------------------------------

/// A deterministic generator: no external randomness, so a failure replays from its seed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

const STATES: [ApplicationLifecycleState; 7] = [
    ApplicationLifecycleState::Proposed,
    ApplicationLifecycleState::InReview,
    ApplicationLifecycleState::Active,
    ApplicationLifecycleState::Restricted,
    ApplicationLifecycleState::Suspended,
    ApplicationLifecycleState::Decommissioning,
    ApplicationLifecycleState::Tombstoned,
];

/// A registry driven by random commands, with a row set maintained only from change sets.
struct RowModel {
    rng: Rng,
    registry: ApplicationRegistry,
    base: ApplicationRegistry,
    rows: BTreeMap<(&'static str, String), RowChange>,
    now: u64,
    edges: BTreeSet<(ApplicationLifecycleState, ApplicationLifecycleState)>,
    succeeded: BTreeMap<&'static str, usize>,
}

impl RowModel {
    fn new(seed: u64) -> Self {
        let registry = registry_after_genesis();
        let mut model = Self {
            rng: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
            base: ApplicationRegistry::new(),
            registry,
            rows: BTreeMap::new(),
            now: 10_000,
            edges: BTreeSet::new(),
            succeeded: BTreeMap::new(),
        };
        model.absorb(true);
        model
    }

    /// Apply the change set since the base to the row set and require it to be the registry's
    /// row set; a refused command must have produced no change.
    fn absorb(&mut self, succeeded: bool) {
        let mut changes = Vec::new();
        self.registry
            .take_changes(&self.base, |change| changes.push(change))
            .unwrap();
        if !succeeded {
            assert!(changes.is_empty(), "a refusal changed rows: {changes:?}");
        }
        for change in changes {
            let key = (change.collection, change.key.clone());
            if change.value.is_some() {
                self.rows.insert(key, change);
            } else {
                assert!(
                    self.rows.remove(&key).is_some(),
                    "deleted a row the set does not hold: {key:?}"
                );
            }
        }
        assert_eq!(self.rows, self.registry.row_map());
        self.base = self.registry.clone();
    }

    fn pick_application(&mut self) -> String {
        format!("app-{}", self.rng.below(24))
    }

    fn live_applications(&self) -> Vec<ApplicationId> {
        self.registry
            .applications
            .sorted_iter()
            .map(|(id, _)| id.clone())
            .collect()
    }

    fn step(&mut self) {
        self.now += 1;
        let now = self.now;
        let (kind, outcome): (&'static str, Result<(), TenancyError>) = match self.rng.below(10) {
            0 => {
                let kind = if self.rng.below(3) == 0 {
                    TenantKind::SystemCreatedSingleton
                } else {
                    TenantKind::Ordinary
                };
                let name = format!("tenant-{}", self.rng.below(12));
                (
                    "register-tenant",
                    self.registry.register_tenant(tenant(&name, kind), ADMIN),
                )
            }
            1 | 2 => {
                let application = self.pick_application();
                let owner = format!("tenant-{}", self.rng.below(12));
                let credential = format!("cred-{}", self.rng.below(60));
                let attempt_name = format!("attempt-{}", self.rng.below(40));
                (
                    "register-application",
                    self.registry
                        .register_application(registration(
                            &application,
                            &owner,
                            &credential,
                            &attempt_name,
                        ))
                        .map(|_| ()),
                )
            }
            3 => {
                let predecessor = self.pick_application();
                let successor = self.pick_application();
                let owner = format!("tenant-{}", self.rng.below(12));
                let request = RegisterApplication {
                    record: record_with(
                        &successor,
                        &owner,
                        Environment::Production,
                        Some(app(&predecessor)),
                    ),
                    attempt: attempt(&format!("attempt-{}", self.rng.below(40))),
                    credential: cred(&format!("cred-{}", self.rng.below(60))),
                    credential_expires_at: None,
                    now: UnixSeconds(now),
                    actor_role: ADMIN,
                };
                (
                    "register-successor",
                    self.registry
                        .register_successor(app(&predecessor), request)
                        .map(|_| ()),
                )
            }
            4..=7 => {
                let application = self.pick_application();
                let from = self.registry.lifecycle_state(&app(&application));
                // Mostly a permitted edge from where the application is, so every edge is
                // walked; sometimes any state, so refusals are walked too.
                let permitted: Vec<ApplicationLifecycleState> = STATES
                    .into_iter()
                    .filter(|to| {
                        from.is_some_and(|from| {
                            crate::lifecycle::transition_name(from, *to).is_some()
                        })
                    })
                    .collect();
                let to = if permitted.is_empty() || self.rng.below(4) == 0 {
                    STATES[self.rng.below(STATES.len())]
                } else {
                    permitted[self.rng.below(permitted.len())]
                };
                let approvals = if self.rng.below(5) == 0 {
                    RecordedApprovals::none()
                } else {
                    two_approvals()
                };
                let reactivation_credential = match self.rng.below(4) {
                    0 => None,
                    1 => Some(cred(&format!("cred-{}", self.rng.below(60)))),
                    _ => Some(cred(&format!("cred-fresh-{now}"))),
                };
                let outcome = self.registry.transition(TransitionApplication {
                    application: app(&application),
                    to,
                    reason: TransitionReason::new("random").unwrap(),
                    approvals,
                    actor_role: ADMIN,
                    now: UnixSeconds(now),
                    reactivation_credential,
                    reactivation_rotation_window: None,
                });
                if let (Ok(()), Some(from)) = (&outcome, from) {
                    self.edges.insert((from, to));
                }
                ("transition", outcome)
            }
            8 => {
                let live = self.live_applications();
                let application = live[self.rng.below(live.len())].clone();
                if self
                    .registry
                    .credentials
                    .active_epoch(&application)
                    .is_some()
                {
                    let reference = format!("cred-{}", self.rng.below(60));
                    (
                        "rotate",
                        self.registry
                            .credentials
                            .mint(MintRequest {
                                application,
                                environment: Environment::Production,
                                reference: cred(&reference),
                                created_at: UnixSeconds(now),
                                expires_at: None,
                                rotation_window: Some(
                                    RotationWindow::declare(
                                        UnixSeconds(now),
                                        UnixSeconds(now + 1_000),
                                    )
                                    .unwrap(),
                                ),
                            })
                            .map(|_| ()),
                    )
                } else {
                    ("rotate", Err(TenancyError::RotationWindowNotDeclared))
                }
            }
            _ => {
                let live = self.live_applications();
                let application = live[self.rng.below(live.len())].clone();
                let epoch = CredentialEpoch(1 + self.rng.below(4) as u32);
                let suspended = self.registry.lifecycle_state(&application)
                    == Some(ApplicationLifecycleState::Suspended);
                let serving_last = self
                    .registry
                    .credentials
                    .active_epoch(&application)
                    .is_some_and(|active| active.epoch() == epoch)
                    && self
                        .registry
                        .lifecycle_state(&application)
                        .is_some_and(ApplicationLifecycleState::serves_ordinary_traffic);
                // Revoking a serving application's only active epoch is a ledger operation the
                // registry never performs; keep the state restorable.
                if serving_last && !suspended {
                    ("revoke", Err(TenancyError::RotationWindowNotDeclared))
                } else if self.rng.below(2) == 0 {
                    (
                        "revoke",
                        self.registry.credentials.revoke(&application, epoch),
                    )
                } else {
                    (
                        "compromise",
                        self.registry
                            .credentials
                            .record_compromise(&application, epoch)
                            .map(|_| ()),
                    )
                }
            }
        };
        if outcome.is_ok() {
            *self.succeeded.entry(kind).or_default() += 1;
        }
        self.absorb(outcome.is_ok());
    }
}

#[test]
fn base_rows_plus_the_change_set_equal_the_new_rows_over_a_long_random_command_sequence() {
    let mut edges = BTreeSet::new();
    let mut succeeded: BTreeMap<&'static str, usize> = BTreeMap::new();
    for seed in 1..=6 {
        let mut model = RowModel::new(seed);
        for _ in 0..600 {
            model.step();
        }
        edges.extend(model.edges);
        for (kind, count) in model.succeeded {
            *succeeded.entry(kind).or_default() += count;
        }
    }
    for kind in [
        "register-tenant",
        "register-application",
        "register-successor",
        "transition",
        "rotate",
        "revoke",
        "compromise",
    ] {
        assert!(
            succeeded.get(kind).copied().unwrap_or_default() > 0,
            "{kind} never succeeded: {succeeded:?}"
        );
    }
    let mut every_edge = BTreeSet::new();
    for from in STATES {
        for to in STATES {
            if crate::lifecycle::transition_name(from, to).is_some() {
                every_edge.insert((from, to));
            }
        }
    }
    assert_eq!(edges, every_edge, "not every lifecycle edge was exercised");
}

#[test]
fn a_refused_command_yields_an_empty_change_set() {
    let mut registry = registry_with_one_application();
    let base = registry.clone();
    let mut refusals = vec![
        registry
            .register_tenant(tenant("tenant-one", TenantKind::Ordinary), ADMIN)
            .unwrap_err(),
        registry
            .register_application(registration(
                "app-two",
                "tenant-one",
                "cred-one",
                "attempt-2",
            ))
            .unwrap_err(),
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Active,
            two_approvals(),
            3_000,
        )
        .unwrap_err(),
    ];
    activate(&mut registry, "app-one", 3_000);
    transition_to(
        &mut registry,
        "app-one",
        ApplicationLifecycleState::Suspended,
        RecordedApprovals::none(),
        3_010,
    )
    .unwrap();
    let suspended = registry.clone();
    refusals.push(
        registry
            .transition(TransitionApplication {
                application: app("app-one"),
                to: ApplicationLifecycleState::Active,
                reason: TransitionReason::new("reviewed").unwrap(),
                approvals: RecordedApprovals::none(),
                actor_role: ADMIN,
                now: UnixSeconds(3_020),
                reactivation_credential: Some(cred("cred-planted")),
                reactivation_rotation_window: None,
            })
            .unwrap_err(),
    );
    assert_eq!(refusals.len(), 4);
    let mut changes = Vec::new();
    registry
        .clone()
        .take_changes(&suspended, |change| changes.push(change))
        .unwrap();
    assert!(changes.is_empty(), "{changes:?}");
    assert!(registry == suspended);
    // The successful commands in between are still in the live touched set.
    let mut since_base = Vec::new();
    registry
        .take_changes(&base, |change| since_base.push(change))
        .unwrap();
    assert!(!since_base.is_empty());
    assert!(
        since_base
            .iter()
            .all(|change| !change.key.contains("cred-planted"))
    );
}

// -- loader refusals ---------------------------------------------------------------

fn generated_rows() -> Vec<RowChange> {
    rows_of(&generated_registry())
}

fn row_mut<'a>(rows: &'a mut [RowChange], collection: &str, key: &str) -> &'a mut RowChange {
    rows.iter_mut()
        .find(|row| row.collection == collection && row.key == key)
        .unwrap()
}

fn edit_value(row: &mut RowChange, edit: impl FnOnce(&mut serde_json::Value)) {
    let mut value: serde_json::Value = serde_json::from_slice(row.value.as_ref().unwrap()).unwrap();
    edit(&mut value);
    row.value = Some(serde_json::to_vec(&value).unwrap());
}

fn load_error(rows: &[RowChange]) -> String {
    match load(rows) {
        Err(TenancyError::RestoreRevalidationFailed { detail }) => detail,
        other => panic!("expected a load refusal, got {other:?}"),
    }
}

#[test]
fn the_loader_refuses_a_missing_transition_ordinal() {
    let mut rows = generated_rows();
    rows.retain(|row| {
        !(row.collection == LIFECYCLE_TRANSITION_ROWS && row.key == "app-active|0000000000")
    });
    let detail = load_error(&rows);
    assert!(detail.contains("ordinal 0 has no row"), "{detail}");
}

#[test]
fn the_loader_refuses_a_transition_beyond_the_lifecycle_count() {
    let mut rows = generated_rows();
    let lifecycle = row_mut(&mut rows, LIFECYCLE_ROWS, "app-restricted");
    edit_value(lifecycle, |value| value["transition_count"] = 2.into());
    let detail = load_error(&rows);
    assert!(detail.contains("lies beyond"), "{detail}");
}

#[test]
fn the_loader_refuses_an_epoch_row_for_an_unknown_application() {
    let mut rows = generated_rows();
    let mut ghost = row_mut(&mut rows, CREDENTIAL_EPOCH_ROWS, "app-proposed|0000000001").clone();
    ghost.key = "app-ghost|0000000001".to_owned();
    ghost.tenant = None;
    edit_value(&mut ghost, |value| {
        value["application"] = "app-ghost".into();
        value["reference"] = "cred-ghost".into();
    });
    rows.push(ghost);
    let detail = load_error(&rows);
    assert!(detail.contains("unknown application app-ghost"), "{detail}");
}

#[test]
fn the_loader_refuses_two_active_epochs() {
    let mut rows = generated_rows();
    let epoch = row_mut(&mut rows, CREDENTIAL_EPOCH_ROWS, "app-active|0000000001");
    edit_value(epoch, |value| {
        value["state"] = "active".into();
        value["rotation_window"] = serde_json::Value::Null;
    });
    let detail = load_error(&rows);
    assert!(detail.contains("2 active credential epochs"), "{detail}");
}

#[test]
fn the_loader_refuses_a_credential_reference_owned_twice() {
    let mut rows = generated_rows();
    let epoch = row_mut(&mut rows, CREDENTIAL_EPOCH_ROWS, "app-proposed|0000000001");
    edit_value(epoch, |value| value["reference"] = "cred-app-review".into());
    let detail = load_error(&rows);
    assert!(detail.contains("exactly one owner"), "{detail}");
}

#[test]
fn the_loader_refuses_an_application_row_whose_key_differs_from_its_content() {
    let mut rows = generated_rows();
    row_mut(&mut rows, APPLICATION_ROWS, "app-active").key = "app-other".to_owned();
    let detail = load_error(&rows);
    assert!(
        detail.contains("holds content naming app-active"),
        "{detail}"
    );
}

#[test]
fn the_loader_refuses_malformed_row_sets() {
    let rows = generated_rows();

    let mut duplicated = rows.clone();
    duplicated.push(rows[1].clone());
    assert!(load_error(&duplicated).contains("presented twice"));

    let mut deletion = rows.clone();
    deletion[1].value = None;
    assert!(load_error(&deletion).contains("is a deletion"));

    let mut foreign = rows.clone();
    foreign[1].collection = "identity/person";
    assert!(load_error(&foreign).contains("does not belong"));

    let mut wrong_tenant = rows.clone();
    row_mut(&mut wrong_tenant, APPLICATION_ROWS, "app-active").tenant =
        Some("tenant-beta".to_owned());
    assert!(load_error(&wrong_tenant).contains("carries tenant"));

    let mut wrong_owner = rows.clone();
    for row in wrong_owner
        .iter_mut()
        .filter(|row| row.key.starts_with("app-active|"))
    {
        row.tenant = Some("tenant-beta".to_owned());
    }
    row_mut(&mut wrong_owner, LIFECYCLE_ROWS, "app-active").tenant = Some("tenant-beta".to_owned());
    assert!(load_error(&wrong_owner).contains("belongs to"));

    let mut non_canonical = rows.clone();
    row_mut(
        &mut non_canonical,
        LIFECYCLE_TRANSITION_ROWS,
        "app-active|0000000001",
    )
    .key = "app-active|1".to_owned();
    assert!(load_error(&non_canonical).contains("malformed"));

    let mut orphan = rows.clone();
    orphan.retain(|row| !(row.collection == LIFECYCLE_ROWS && row.key == "app-review"));
    let detail = load_error(&orphan);
    assert!(detail.contains("no lifecycle row"), "{detail}");

    let mut unrecorded_genesis = rows.clone();
    unrecorded_genesis.retain(|row| row.collection != META_ROWS);
    assert!(load_error(&unrecorded_genesis).contains("genesis"));

    let mut replayed_out_of_order = rows;
    let first = row_mut(
        &mut replayed_out_of_order,
        LIFECYCLE_TRANSITION_ROWS,
        "app-active|0000000000",
    )
    .value
    .clone();
    let second = row_mut(
        &mut replayed_out_of_order,
        LIFECYCLE_TRANSITION_ROWS,
        "app-active|0000000001",
    )
    .value
    .clone();
    row_mut(
        &mut replayed_out_of_order,
        LIFECYCLE_TRANSITION_ROWS,
        "app-active|0000000000",
    )
    .value = second;
    row_mut(
        &mut replayed_out_of_order,
        LIFECYCLE_TRANSITION_ROWS,
        "app-active|0000000001",
    )
    .value = first;
    assert!(load_error(&replayed_out_of_order).contains("cannot replay"));
}

// -- no hidden bound -------------------------------------------------------------

fn epoch_record(
    application: &str,
    epoch: u32,
    state: CredentialEpochState,
    created_at: u64,
) -> crate::credential::CredentialEpochRecord {
    crate::credential::CredentialEpochRecord::try_from(CredentialEpochRecordWire {
        application: app(application),
        environment: Environment::Production,
        epoch: CredentialEpoch(epoch),
        reference: cred(&format!("cred-{application}-{epoch}")),
        state,
        created_at: UnixSeconds(created_at),
        expires_at: None,
        rotation_window: None,
    })
    .unwrap()
}

/// The declared ceilings size the legacy sealed blob. A registry past every one of them, built
/// by writing its collections directly, still exports and loads through rows; only the legacy
/// restore refuses it.
#[test]
fn the_row_loader_has_no_hidden_bound() {
    use ApplicationLifecycleState as State;
    let mut registry = registry_after_genesis();
    for index in 0..MAX_TENANTS {
        let record = tenant(&format!("bulk-tenant-{index}"), TenantKind::Ordinary);
        registry.tenants.insert(record.tenant().clone(), record);
    }
    registry
        .attempts
        .insert(attempt("bulk-attempt-extra"), "digest".to_owned());
    for index in 0..MAX_APPLICATION_IDENTIFIERS {
        let name = format!("bulk-app-{index}");
        registry
            .applications
            .insert(app(&name), record(&name, "bulk-tenant-0"));
        registry
            .histories
            .insert(app(&name), LifecycleHistory::new(app(&name)));
        registry.credentials.insert_beyond_the_bounds(epoch_record(
            &name,
            1,
            CredentialEpochState::Active,
            2_000,
        ));
        registry.attempts.insert(
            attempt(&format!("bulk-attempt-{index}")),
            "digest".to_owned(),
        );
    }

    // One application rotated past the per-application epoch bound.
    let rotated = "bulk-app-0";
    for epoch in 1..=MAX_EPOCHS_PER_APPLICATION as u32 {
        registry.credentials.insert_beyond_the_bounds(epoch_record(
            rotated,
            epoch,
            CredentialEpochState::Revoked,
            2_000,
        ));
    }
    registry.credentials.insert_beyond_the_bounds(epoch_record(
        rotated,
        MAX_EPOCHS_PER_APPLICATION as u32 + 1,
        CredentialEpochState::Active,
        2_000,
    ));

    // One application whose history runs past the transition bound.
    let busy = "bulk-app-1";
    let mut history = LifecycleHistory::new(app(busy));
    let mut at = 3_000;
    let mut from = State::Proposed;
    while history.transitions().len() <= LifecycleHistory::MAX_TRANSITIONS {
        let to = match from {
            State::Proposed => State::InReview,
            State::Active => State::Restricted,
            _ => State::Active,
        };
        history
            .record_beyond_the_bound(LifecycleTransition {
                application: app(busy),
                from,
                to,
                reason: TransitionReason::new("routine").unwrap(),
                actor_role: ADMIN,
                approvals: two_approvals(),
                credential_epoch: crate::lifecycle::CredentialEpochSignal::NoNewEpoch,
                effective_at: UnixSeconds(at),
            })
            .unwrap();
        from = to;
        at += 1;
    }
    registry
        .applications
        .get_mut(&app(busy))
        .unwrap()
        .set_lifecycle_state(history.current_state());
    registry.histories.insert(app(busy), history);

    assert!(registry.tenant_count() > MAX_TENANTS);
    assert!(registry.application_count() > MAX_APPLICATION_IDENTIFIERS);
    assert!(registry.attempts.len() > MAX_APPLICATION_IDENTIFIERS);
    assert!(registry.credentials.application_count() > crate::credential::MAX_LEDGER_APPLICATIONS);
    assert!(registry.credentials.epochs(&app(rotated)).count() > MAX_EPOCHS_PER_APPLICATION);
    assert!(
        registry
            .histories
            .get(&app(busy))
            .unwrap()
            .transitions()
            .len()
            > LifecycleHistory::MAX_TRANSITIONS
    );

    let loaded = load(&rows_of(&registry)).unwrap();
    assert!(loaded == registry);

    let sealed = registry.seal(&signer()).unwrap();
    let detail = restore_error_detail(
        ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer())).unwrap_err(),
    );
    assert!(detail.contains("bound"), "{detail}");
}
