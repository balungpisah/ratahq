//! Per-command cost of the identity register as its population grows (R8 phase 2a).
//!
//! ```text
//! cargo run --release -p ratahq-identity --features test-support \
//!     --example register_scale -- 10000
//! /usr/bin/time -l target/release/examples/register_scale 1000000
//! ```
//!
//! Builds N persons through the production command paths: an operator-provisioned
//! create-or-bind, epoch activation, canonicalisation and membership activation per person;
//! every fifth person joins the second application; three in five link a second account.
//! That is 1.2 memberships and 1.5 bindings per membership. Subject capabilities come from
//! the `test-support` mint (no ID token is signed or verified); every command is the
//! production one. After every command the touched keys are drained with `take_changes`, as
//! the owning service will after every commit.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::{Duration, Instant};

use ratahq_engine::{OperatorPrincipal, SubjectId};
use ratahq_identity::{
    AccountNamespace, ActorRef, ApplicationAccountRef, ApplicationId, ApplicationUserId,
    CeremonyBranch, CreateOrBindRequest, CreationRoute, HandleDerivationKey, IdentityActorRole,
    IdentityRegister, MembershipId, MembershipTransition, NamespaceVersion, ParticipationEpochId,
    ProofClass, RoleCapability, SubjectSessionClass, TenantId,
};

const SAMPLES: usize = 201;

struct Roles {
    registry: RoleCapability,
    provisioner: RoleCapability,
    policy: RoleCapability,
    adjudicator: RoleCapability,
}

fn application(name: &str) -> ApplicationId {
    ApplicationId::new(name).unwrap()
}

fn subject(index: usize) -> SubjectId {
    SubjectId::new(format!("s{index:08}")).unwrap()
}

fn account(
    register: &IdentityRegister,
    roles: &Roles,
    app: &str,
    user: &str,
) -> ratahq_identity::AuthenticatedPrincipal {
    register
        .authenticate_account_login(
            &roles.provisioner,
            ApplicationAccountRef::new(
                application(app),
                AccountNamespace::new("local").unwrap(),
                ApplicationUserId::new(user).unwrap(),
                NamespaceVersion::new("v1").unwrap(),
            ),
            &application(app),
            ProofClass::ApplicationCredential,
        )
        .unwrap()
}

/// Drain the touched keys against `base`, returning the number of rows and the time taken.
fn take_changes(register: &mut IdentityRegister, base: &IdentityRegister) -> (usize, Duration) {
    let mut rows = 0;
    let started = Instant::now();
    register.take_changes(base, &mut |_| rows += 1).unwrap();
    (rows, started.elapsed())
}

fn create(register: &mut IdentityRegister, roles: &Roles, index: usize) -> MembershipId {
    let authenticated = account(register, roles, "app-a", &format!("u{index}"));
    register
        .create_or_bind(
            &roles.provisioner,
            CreateOrBindRequest {
                authenticated,
                application: application("app-a"),
                route: CreationRoute::DirectSignup,
                branch: CeremonyBranch::CreateProvisionalPerson {
                    subject: subject(index),
                    participation_epoch: ParticipationEpochId::new(format!("e{index}")).unwrap(),
                },
            },
        )
        .unwrap()
        .membership
        .unwrap()
}

/// Drain against `base`, then make the current state the next base.
fn settle(register: &mut IdentityRegister, base: &mut IdentityRegister) {
    take_changes(register, base);
    *base = register.clone();
}

/// One person, settled, with its share of second memberships and links. Drains after every
/// command.
fn populate(register: &mut IdentityRegister, roles: &Roles, index: usize) {
    let mut base = register.clone();
    let person = subject(index);
    let membership = create(register, roles, index);
    settle(register, &mut base);
    register
        .activate_participation_epoch(&roles.policy, &person)
        .unwrap();
    settle(register, &mut base);
    register
        .canonicalize_person(&roles.adjudicator, &person, "duplicate-review-complete")
        .unwrap();
    settle(register, &mut base);
    register
        .transition_membership(
            &roles.provisioner,
            &membership,
            MembershipTransition::Activate,
            "epoch-activated",
        )
        .unwrap();
    settle(register, &mut base);
    if index.is_multiple_of(5) {
        register
            .join_application(
                &roles.provisioner,
                &person,
                &application("app-b"),
                CreationRoute::DirectSignup,
            )
            .unwrap();
        settle(register, &mut base);
        link(register, roles, index, "app-b", &format!("u{index}b"));
        settle(register, &mut base);
    }
    if matches!(index % 5, 1..=3) {
        link(register, roles, index, "app-a", &format!("u{index}-second"));
        settle(register, &mut base);
    }
}

fn link(register: &mut IdentityRegister, roles: &Roles, index: usize, app: &str, user: &str) {
    let principal = account(register, roles, app, user);
    let cap = register
        .test_subject_capability(
            &subject(index),
            Some(&application(app)),
            SubjectSessionClass::Ordinary,
        )
        .unwrap();
    register
        .link_binding(&cap, &subject(index), &application(app), &principal)
        .unwrap();
}

#[derive(Default)]
struct Samples {
    command: Vec<Duration>,
    changes: Vec<Duration>,
    rows: Vec<usize>,
}

impl Samples {
    fn record(&mut self, command: Duration, rows: usize, changes: Duration) {
        self.command.push(command);
        self.changes.push(changes);
        self.rows.push(rows);
    }

    fn report(&mut self, name: &str) {
        self.command.sort();
        self.changes.sort();
        self.rows.sort_unstable();
        let middle = self.command.len() / 2;
        println!(
            "{name:<34} command median {:>9.2} us  p90 {:>9.2} us | take_changes median {:>7.2} us, {} rows",
            micros(self.command[middle]),
            micros(self.command[self.command.len() * 9 / 10]),
            micros(self.changes[middle]),
            self.rows[middle],
        );
    }
}

fn micros(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1e6
}

fn main() {
    let population: usize = std::env::args()
        .nth(1)
        .map(|value| value.parse().expect("N"))
        .unwrap_or(10_000);
    let (mut register, bootstrap) = IdentityRegister::new(
        OperatorPrincipal::new("operator-scale").unwrap(),
        HandleDerivationKey::new("scale-handle-derivation-key").unwrap(),
    );
    let grant = |role, actor: &str| {
        bootstrap
            .grant(role, ActorRef::new(actor).unwrap())
            .unwrap()
    };
    let roles = Roles {
        registry: grant(IdentityActorRole::TenantAdministrator, "registry"),
        provisioner: grant(IdentityActorRole::IdentityProvisioner, "provisioner"),
        policy: grant(IdentityActorRole::ConstitutionalPolicyAuthority, "policy"),
        adjudicator: grant(IdentityActorRole::IdentityAdjudicator, "adjudicator"),
    };
    for app in ["app-a", "app-b"] {
        register
            .register_application(
                &roles.registry,
                application(app),
                TenantId::new("tenant-one").unwrap(),
            )
            .unwrap();
    }
    let base = register.clone();
    take_changes(&mut register, &base);

    let built = Instant::now();
    for index in 0..population {
        populate(&mut register, &roles, index);
        if index > 0 && index % 100_000 == 0 {
            eprintln!("built {index} persons in {:.1?}", built.elapsed());
        }
    }
    let built = built.elapsed();
    let mut row_count = 0_usize;
    register.rows(&mut |_| row_count += 1).unwrap();
    println!(
        "population {population}: built in {:.2?} ({:.2} us per person), {row_count} rows",
        built,
        micros(built) / population as f64
    );

    // The working copy `transact` takes for merge and split.
    let mut clones = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let started = Instant::now();
        let copy = register.clone();
        clones.push(started.elapsed());
        drop(copy);
    }
    clones.sort();
    println!(
        "{:<34} median {:>9.2} us",
        "clone (transact working copy)",
        micros(clones[SAMPLES / 2])
    );

    // One create-or-bind of a new person.
    let mut samples = Samples::default();
    for offset in 0..SAMPLES {
        let base = register.clone();
        let started = Instant::now();
        create(&mut register, &roles, population + offset);
        let command = started.elapsed();
        let (rows, changes) = take_changes(&mut register, &base);
        samples.record(command, rows, changes);
    }
    samples.report("create-or-bind");

    // The same command with no base copy held: nothing is shared, so no directory node or
    // leaf is copied. The difference to the line above is the copy-on-write cost.
    let mut samples = Samples::default();
    for offset in SAMPLES..2 * SAMPLES {
        let started = Instant::now();
        create(&mut register, &roles, population + offset);
        let command = started.elapsed();
        samples.record(command, 0, Duration::ZERO);
        let base = register.clone();
        take_changes(&mut register, &base);
    }
    samples.report("create-or-bind, nothing shared");

    // One leave of a settled, active membership; persons spread over the population.
    let stride = (population / SAMPLES).max(1);
    let mut samples = Samples::default();
    for sample in 0..SAMPLES {
        let index = (sample * stride + 4) % population;
        let person = subject(index);
        let cap = register
            .test_subject_capability(
                &person,
                Some(&application("app-a")),
                SubjectSessionClass::Ordinary,
            )
            .unwrap();
        let base = register.clone();
        let started = Instant::now();
        register
            .leave_application(&cap, &person, &application("app-a"))
            .unwrap();
        let command = started.elapsed();
        let (rows, changes) = take_changes(&mut register, &base);
        samples.record(command, rows, changes);
    }
    samples.report("leave");

    // One compromise and the recovery it admits, as one measured pair.
    let mut samples = Samples::default();
    for sample in 0..SAMPLES {
        let index = (sample * stride + 7) % population;
        let person = subject(index);
        let base = register.clone();
        let started = Instant::now();
        register
            .record_compromise(&roles.adjudicator, &person, "account-takeover")
            .unwrap();
        let cap = register
            .test_subject_capability(&person, None, SubjectSessionClass::RightsRecovery)
            .unwrap();
        register.begin_recovery(&cap, &person, 1_000).unwrap();
        let command = started.elapsed();
        let (rows, changes) = take_changes(&mut register, &base);
        samples.record(command, rows, changes);
    }
    samples.report("compromise + begin recovery");
}
