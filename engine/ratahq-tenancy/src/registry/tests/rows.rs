use ratahq_state::RowChange;

use super::*;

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

/// A fixed registry exercising every stored collection: several tenants (two of them singletons),
/// applications in every lifecycle state, one of them reactivated, a staging application whose
/// credential expires, and a completed genesis.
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
        ("app-suspended", "tenant-alpha"),
        ("app-reactivated", "tenant-beta"),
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
            record: record_with("app-staging", "tenant-gamma", Environment::Staging),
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
        "app-suspended",
        &[State::InReview, State::Active, State::Suspended],
        3_000,
    );
    walk(
        &mut registry,
        "app-reactivated",
        &[
            State::InReview,
            State::Active,
            State::Suspended,
            State::Active,
        ],
        3_000,
    );
    walk(
        &mut registry,
        "app-solo-a",
        &[State::InReview, State::Active],
        3_000,
    );
    walk(&mut registry, "app-staging", &[State::InReview], 3_000);
    registry
}

/// The serialized form of [`generated_registry`]. A change of these bytes is a change of the
/// stored form.
const GOLDEN_SNAPSHOT: &[u8] = include_bytes!("golden_registry_snapshot.json");

#[test]
fn the_generated_registry_serializes_to_the_recorded_bytes() {
    let registry = generated_registry();
    let mut written = Vec::new();
    registry.write_snapshot(&mut written).unwrap();
    assert_eq!(
        String::from_utf8(written).unwrap(),
        String::from_utf8(GOLDEN_SNAPSHOT.to_vec()).unwrap()
    );
    let golden: serde_json::Value = serde_json::from_slice(GOLDEN_SNAPSHOT).unwrap();
    let restored = restore_document(&golden).unwrap();
    assert!(restored == registry);
    assert!(load(&rows_of(&registry)).unwrap() == registry);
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

/// Rows, loaded, equal the live registry, its derived bindings and its whole-document restore
/// through the same cross-record checks; a registry the commit refuses, or that those checks
/// refuse, yields no rows that load.
fn assert_rows_load_like_restore(registry: &ApplicationRegistry) {
    let restored = registry
        .check_committable()
        .ok()
        .and_then(|()| restore_document(&serde_json::to_value(registry).unwrap()).ok());
    let mut rows = Vec::new();
    let loaded = registry
        .rows(|row| rows.push(row))
        .and_then(|()| load(&rows));
    let Some(restored) = restored else {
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
    assert_eq!(
        serde_json::to_vec(&loaded).unwrap(),
        serde_json::to_vec(registry).unwrap()
    );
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
            CREDENTIAL_ROWS,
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
    assert_eq!(tenant_of(LIFECYCLE_ROWS, "app-suspended"), alpha);
    assert_eq!(
        tenant_of(LIFECYCLE_TRANSITION_ROWS, "app-suspended|0000000001"),
        alpha
    );
    assert_eq!(tenant_of(CREDENTIAL_ROWS, "app-active"), alpha);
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

const STATES: [ApplicationLifecycleState; 4] = [
    ApplicationLifecycleState::Proposed,
    ApplicationLifecycleState::InReview,
    ApplicationLifecycleState::Active,
    ApplicationLifecycleState::Suspended,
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
        // The capture without the commit checks: the random sequence passes through in-memory
        // transients (a singleton tenant awaiting its application) that a commit refuses.
        let mut changes = Vec::new();
        self.registry
            .capture_changes(&self.base, |change, _| changes.push(change))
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
                        .register_application(RegisterApplication {
                            credential_expires_at: Some(UnixSeconds(now + 5_000)),
                            ..registration(&application, &owner, &credential, &attempt_name)
                        })
                        .map(|_| ()),
                )
            }
            3..=7 => {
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
                let outcome = self.registry.transition(TransitionApplication {
                    application: app(&application),
                    to,
                    reason: TransitionReason::new("random").unwrap(),
                    approvals,
                    actor_role: ADMIN,
                    now: UnixSeconds(now),
                });
                if let (Ok(()), Some(from)) = (&outcome, from) {
                    self.edges.insert((from, to));
                }
                ("transition", outcome)
            }
            _ => {
                let application = app(&self.pick_application());
                let until = UnixSeconds(now + 1 + self.rng.below(5_000) as u64);
                (
                    "renew",
                    self.registry
                        .renew_credential(&application, UnixSeconds(now), until),
                )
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
    for seed in 1..=12 {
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
        "transition",
        "renew",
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
                to: ApplicationLifecycleState::Proposed,
                reason: TransitionReason::new("reviewed").unwrap(),
                approvals: RecordedApprovals::none(),
                actor_role: ADMIN,
                now: UnixSeconds(3_020),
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
    let lifecycle = row_mut(&mut rows, LIFECYCLE_ROWS, "app-suspended");
    edit_value(lifecycle, |value| value["transition_count"] = 2.into());
    let detail = load_error(&rows);
    assert!(detail.contains("lies beyond"), "{detail}");
}

#[test]
fn the_loader_refuses_a_credential_row_for_an_unknown_application() {
    let mut rows = generated_rows();
    let mut ghost = row_mut(&mut rows, CREDENTIAL_ROWS, "app-proposed").clone();
    ghost.key = "app-ghost".to_owned();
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
fn the_loader_refuses_a_credential_reference_owned_twice() {
    let mut rows = generated_rows();
    let credential = row_mut(&mut rows, CREDENTIAL_ROWS, "app-proposed");
    edit_value(credential, |value| {
        value["reference"] = "cred-app-review".into()
    });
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
    for collection in [LIFECYCLE_ROWS, CREDENTIAL_ROWS] {
        row_mut(&mut wrong_owner, collection, "app-active").tenant = Some("tenant-beta".to_owned());
    }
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

/// Rows of the removed states, fields and collections are refused, never read as something else.
#[test]
fn the_loader_refuses_removed_states_fields_and_collections() {
    let rows = generated_rows();
    let refused = |collection: &str, key: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut rows = rows.clone();
        edit_value(row_mut(&mut rows, collection, key), edit);
        load_error(&rows)
    };

    for state in ["restricted", "decommissioning", "tombstoned"] {
        for detail in [
            refused(APPLICATION_ROWS, "app-active", &|value| {
                value["lifecycle_state"] = state.into();
            }),
            refused(LIFECYCLE_ROWS, "app-active", &|value| {
                value["current"] = state.into();
            }),
            refused(
                LIFECYCLE_TRANSITION_ROWS,
                "app-active|0000000001",
                &|value| {
                    value["to"] = state.into();
                },
            ),
        ] {
            assert!(
                detail.contains("does not decode") && detail.contains(state),
                "{detail}"
            );
        }
    }
    for (collection, key, field, value) in [
        (APPLICATION_ROWS, "app-active", "predecessor", "app-review"),
        (CREDENTIAL_ROWS, "app-active", "state", "revoked"),
        (CREDENTIAL_ROWS, "app-active", "rotation_window", "any"),
        (SINGLETON_ROWS, "tenant-solo-a", "ever_owned", "app-solo-a"),
    ] {
        let detail = refused(collection, key, &|row| row[field] = value.into());
        assert!(
            detail.contains("unknown field") && detail.contains(field),
            "{detail}"
        );
    }
    for collection in ["tenancy/tombstone", "tenancy/credential-epoch"] {
        let mut rows = rows.clone();
        rows.push(RowChange {
            collection,
            key: "app-active".to_owned(),
            tenant: Some("tenant-alpha".to_owned()),
            value: Some(b"{}".to_vec()),
        });
        let detail = load_error(&rows);
        assert!(detail.contains("does not belong"), "{detail}");
    }
}

// -- no hidden bound -------------------------------------------------------------

/// The removed ceilings (10,000 tenants; 4,096 application identifiers, attempts and ledger
/// applications; 1,024 transitions per history) sized the legacy
/// sealed blob. A registry past every one of them, built by writing its collections directly,
/// exports and loads through rows.
#[test]
fn the_row_loader_has_no_hidden_bound() {
    use ApplicationLifecycleState as State;
    let mut registry = registry_after_genesis();
    for index in 0..10_000 {
        let record = tenant(&format!("bulk-tenant-{index}"), TenantKind::Ordinary);
        registry.tenants.insert(record.tenant().clone(), record);
    }
    registry
        .attempts
        .insert(attempt("bulk-attempt-extra"), "digest".to_owned());
    for index in 0..4_096 {
        let name = format!("bulk-app-{index}");
        registry
            .applications
            .insert(app(&name), record(&name, "bulk-tenant-0"));
        registry
            .histories
            .insert(app(&name), LifecycleHistory::new(app(&name)));
        registry
            .credentials
            .bind(
                ApplicationCredentialWire {
                    application: app(&name),
                    environment: Environment::Production,
                    reference: cred(&format!("cred-{name}")),
                    created_at: UnixSeconds(2_000),
                    expires_at: None,
                }
                .try_into()
                .unwrap(),
            )
            .unwrap();
        registry.attempts.insert(
            attempt(&format!("bulk-attempt-{index}")),
            "digest".to_owned(),
        );
    }

    // One application whose history runs past the transition bound.
    let busy = "bulk-app-1";
    let mut history = LifecycleHistory::new(app(busy));
    let mut at = 3_000;
    let mut from = State::Proposed;
    while history.transitions().len() <= 1_024 {
        let to = match from {
            State::Proposed => State::InReview,
            State::Active => State::Suspended,
            _ => State::Active,
        };
        history
            .record(LifecycleTransition {
                application: app(busy),
                from,
                to,
                reason: TransitionReason::new("routine").unwrap(),
                actor_role: ADMIN,
                approvals: two_approvals(),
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

    assert!(registry.tenant_count() > 10_000);
    assert!(registry.application_count() > 4_096);
    assert!(registry.attempts.len() > 4_096);
    assert!(registry.credentials.sorted_iter().count() > 4_096);
    assert!(
        registry
            .histories
            .get(&app(busy))
            .unwrap()
            .transitions()
            .len()
            > 1_024
    );

    let loaded = load(&rows_of(&registry)).unwrap();
    assert!(loaded == registry);
}
