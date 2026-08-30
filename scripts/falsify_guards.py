#!/usr/bin/env python3
"""Falsify each claimed guarantee against a state-reading probe, one mutation at a time.

Earlier versions of this tool verified GUARDS: break a line, require a named test to fail.
That shape cannot answer the question the reviews kept asking, because a test can go red for a
reason unrelated to the guarantee — most sharply, a test that asserts which error VARIANT came
back fails when the variant changes while the guarantee survives, held by a different line.
Grepping the failure output for the refusal's name cannot repair that: `assert_eq!` prints the
expected value, so the name appears whether or not the code produced it.

This version verifies GUARANTEES. The unit of proof is a PROBE: a test that performs the
forbidden act and then asserts what the system HOLDS — "the application still belongs to
tenant-one" — never which error came back. The mutation is only the attack; the probe is the
judge. Per guarantee:

  1. BASELINE   the probe runs (exactly one test) and passes on unmutated code.
  2. ORACLE     the break set — by default every listed guard at once, or an explicit patch
                that forces the forbidden state — is applied, and the probe MUST fail.
                A probe that cannot be made to fail proves nothing; that verdict is
                PROBE-BLIND and the run fails. This is the mutation test of the judge itself.
  3. PER GUARD  each guard is disabled alone. Probe red: the guard is LOAD-BEARING for this
                attack. Probe green: the guarantee survives without it — the guard is
                BACKSTOPPED by a deeper line, and no claim may rest on it alone.

BACKSTOPPED is a finding, not a failure: it is the truth the earlier tools misreported as
CAUGHT. The settled example is `tenant-immutability`: disabling the owning-tenant comparison
does NOT lose immutability (the already-exists refusal, and beneath it the credential ledger,
still hold it), so that guard reports BACKSTOPPED here — and its error-message value is proved
separately as an `error-contract` guarantee, whose probe is the ordinary variant-asserting
test, honestly labelled as proving the message and nothing more.

Usage:
    python3 scripts/falsify_guards.py                 # every guarantee
    python3 scripts/falsify_guards.py --list          # names only
    python3 scripts/falsify_guards.py <name>...       # selected guarantees
    python3 scripts/falsify_guards.py --json out.json # also write machine-readable verdicts

Exit status is 0 only when every guarantee is VERIFIED: baseline green, oracle red, every
error-contract guard caught, every mutation compiled and anchored exactly once.
"""

from __future__ import annotations

import argparse
import dataclasses
import json
import pathlib
import subprocess
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent
ENGINE = REPO / "engine"


@dataclasses.dataclass(frozen=True)
class Mutation:
    """One edit that disables a guard (or, in a break set, forces the forbidden state)."""

    name: str
    path: str
    # `old` must appear exactly `occurrences` times: an anchor that matches a different number
    # than expected could silently mutate something other than the line under test. The default
    # is one; a guard implemented identically on two paths declares two, so that a future edit
    # adding or removing a call site fails the anchor check instead of passing quietly.
    old: str
    new: str
    occurrences: int = 1

    @property
    def file(self) -> pathlib.Path:
        return ENGINE / self.path


@dataclasses.dataclass(frozen=True)
class Guarantee:
    """One claimed guarantee, the probe that reads it, and the guards said to carry it."""

    name: str
    # "state": the probe asserts observable state and must ignore error variants.
    # "error-contract": the claim IS the error variant, so the probe is the variant test.
    kind: str
    crate: str
    # Which test target holds the probe: ("--lib",) or ("--test", "<file stem>").
    target: tuple[str, ...]
    probe: str
    guards: tuple[Mutation, ...]
    # The oracle check's mutations. Empty means "all guards at once". Give an explicit patch
    # when disabling every guard still leaves the property held by deeper lines — the patch
    # then forces the forbidden state directly, proving the probe would see it.
    breaks: tuple[Mutation, ...] = ()


# -- shared mutations -----------------------------------------------------------------------

IMMUTABLE_OWNER_BRANCH = Mutation(
    name="immutable-owner-branch",
    path="ratahq-tenancy/src/registry.rs",
    old="            if existing.owning_tenant() != record.owning_tenant() {",
    new="            if false && existing.owning_tenant() != record.owning_tenant() {",
)

ALREADY_EXISTS_REFUSAL = Mutation(
    name="already-exists-refusal",
    path="ratahq-tenancy/src/registry.rs",
    old="            return Err(TenancyError::ApplicationAlreadyExists { application });",
    new="",
)

GUARANTEES: list[Guarantee] = [
    Guarantee(
        name="tenant-immutability",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_a_move_attempt_leaves_the_application_with_its_original_tenant",
        guards=(IMMUTABLE_OWNER_BRANCH, ALREADY_EXISTS_REFUSAL),
        # For an application that still holds a live credential, disabling both ownership
        # guards does not lose immutability: the ledger refuses the re-registration's mint,
        # because the reference is already bound. So this guarantee's oracle forces the
        # overwrite directly.
        #
        # That is true only while a credential is live, and an earlier version of this comment
        # claimed it generally. It is not general: `tenant-immutability-after-suspension`
        # below covers the case where suspension has revoked the credential, and there the two
        # guards are the only thing holding the line.
        breaks=(
            Mutation(
                name="force-owner-overwrite",
                path="ratahq-tenancy/src/registry.rs",
                old=(
                    "        if let Some(existing) = self.applications.get(&application) {\n"
                    "            if existing.owning_tenant() != record.owning_tenant() {\n"
                    "                return Err(TenancyError::ApplicationTenantImmutable {\n"
                    "                    application,\n"
                    "                    owning_tenant: existing.owning_tenant().clone(),\n"
                    "                    attempted_tenant: record.owning_tenant().clone(),\n"
                    "                });\n"
                    "            }\n"
                    "            return Err(TenancyError::ApplicationAlreadyExists"
                    " { application });\n"
                    "        }"
                ),
                new=(
                    "        if self.applications.contains_key(&application) {\n"
                    "            self.applications.insert(application.clone(), record.clone());\n"
                    "            return Ok(application);\n"
                    "        }"
                ),
            ),
        ),
    ),
    # The owning-tenant branch is BACKSTOPPED for immutability; what it alone carries is the
    # precise refusal. That claim is proved here, under its true, smaller name.
    Guarantee(
        name="tenant-immutability-error",
        kind="error-contract",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="a_registered_application_can_never_be_moved_to_a_different_tenant",
        guards=(IMMUTABLE_OWNER_BRANCH,),
    ),
    Guarantee(
        name="tenant-immutability-after-suspension",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_a_move_attempt_after_suspension_leaves_the_original_tenant",
        guards=(
            IMMUTABLE_OWNER_BRANCH,
            ALREADY_EXISTS_REFUSAL,
        ),
        # No forced overwrite here: disabling the two guards is enough to lose the guarantee
        # once the credential has been revoked, which is exactly what makes this entry worth
        # having. Neither guard is individually load-bearing — the other still refuses — so
        # both report BACKSTOPPED while the pair is required. The harness reports that
        # combination explicitly rather than letting two BACKSTOPPED labels read as "neither
        # matters".
        breaks=(IMMUTABLE_OWNER_BRANCH, ALREADY_EXISTS_REFUSAL),
    ),
    Guarantee(
        name="tombstone-reservation",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_a_reregistration_attempt_leaves_a_tombstoned_identifier_unassigned",
        guards=(
            Mutation(
                name="tombstone-reservation",
                path="ratahq-tenancy/src/registry.rs",
                old=(
                    "        if self.tombstones.contains(&application) {\n"
                    "            return Err(TenancyError::IdentifierReserved { application });\n"
                    "        }"
                ),
                new=(
                    "        if false && self.tombstones.contains(&application) {\n"
                    "            return Err(TenancyError::IdentifierReserved { application });\n"
                    "        }"
                ),
            ),
        ),
    ),
    Guarantee(
        name="suspension-revokes-credential",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_a_presuspension_credential_never_serves_again",
        guards=(
            Mutation(
                name="suspension-revokes-credential",
                path="ratahq-tenancy/src/registry.rs",
                old=(
                    "        if to == ApplicationLifecycleState::Suspended\n"
                    "            && let Some(active) = self.credentials.active_epoch(&application)"
                ),
                new=(
                    "        if false\n"
                    "            && let Some(active) = self.credentials.active_epoch(&application)"
                ),
            ),
        ),
    ),
    Guarantee(
        name="successor-same-tenant-after-tombstone",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_a_tombstoned_predecessor_gets_no_same_tenant_successor",
        guards=(
            Mutation(
                name="successor-same-tenant-after-tombstone",
                path="ratahq-tenancy/src/registry.rs",
                old="            .or_else(|| self.tombstoned_tenant.get(&predecessor).cloned());",
                new="            .or(None);",
            ),
        ),
    ),
    Guarantee(
        name="provenance-only-via-succession",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_ordinary_registration_installs_no_record_with_a_provenance_link",
        guards=(
            Mutation(
                name="provenance-only-via-succession",
                path="ratahq-tenancy/src/registry.rs",
                old="        if !allow_predecessor && record.predecessor().is_some() {",
                new="        if false && record.predecessor().is_some() {",
            ),
        ),
    ),
    Guarantee(
        name="lifecycle-gates-before-mint",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_a_refused_reactivation_binds_no_credential_reference",
        guards=(
            Mutation(
                name="lifecycle-gates-before-mint",
                path="ratahq-tenancy/src/registry.rs",
                old="            .check(&candidate)?;",
                new="            .check(&candidate)\n            .map_or((), |()| ());",
            ),
        ),
    ),
    Guarantee(
        name="singleton-owner-cleared-on-tombstone",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        # Already a pure state probe: it asserts that seal-then-restore succeeds.
        probe="tombstoning_a_singleton_tenants_application_leaves_a_restorable_snapshot",
        guards=(
            Mutation(
                name="singleton-owner-cleared-on-tombstone",
                path="ratahq-tenancy/src/registry.rs",
                old=(
                    "            self.singleton_owner\n"
                    "                .retain(|_, owned| owned != &application);"
                ),
                new="",
            ),
        ),
    ),
    Guarantee(
        name="registry-snapshot-signature",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_a_snapshot_signed_by_a_foreign_key_never_becomes_a_registry",
        guards=(
            Mutation(
                name="registry-snapshot-signature",
                path="ratahq-tenancy/src/registry.rs",
                old=(
                    "        verifying_key.verify_snapshot(&sealed.snapshot,"
                    " &sealed.signature_hex)?;"
                ),
                new=(
                    "        verifying_key\n"
                    "            .verify_snapshot(&sealed.snapshot, &sealed.signature_hex)\n"
                    "            .ok();"
                ),
            ),
        ),
    ),
    Guarantee(
        name="restore-key-matches-record",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_a_snapshot_with_a_disagreeing_map_key_never_becomes_a_registry",
        guards=(
            Mutation(
                name="restore-key-matches-record",
                path="ratahq-tenancy/src/registry.rs",
                old="            if record.application() != id {",
                new="            if false && record.application() != id {",
            ),
        ),
    ),
    Guarantee(
        name="restore-former-tenant-value",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_a_snapshot_with_a_forged_former_tenant_never_becomes_a_registry",
        guards=(
            Mutation(
                name="restore-former-tenant-value",
                path="ratahq-tenancy/src/registry.rs",
                old="                Some(tenant) if !tenants.contains_key(tenant) => {",
                new="                Some(tenant) if false && !tenants.contains_key(tenant) => {",
            ),
        ),
    ),
    Guarantee(
        name="restore-active-credential",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_a_snapshot_with_a_serving_app_and_no_active_credential_never_becomes_a_registry",
        guards=(
            Mutation(
                name="restore-active-credential",
                path="ratahq-tenancy/src/registry.rs",
                old=(
                    "            if record.lifecycle_state().serves_ordinary_traffic()\n"
                    "                && credentials.active_epoch(id).is_none()"
                ),
                new=(
                    "            if false\n"
                    "                && credentials.active_epoch(id).is_none()"
                ),
            ),
        ),
    ),
    Guarantee(
        name="action-binding",
        kind="state",
        crate="ratahq-service",
        target=("--test", "owning_service_journey"),
        probe="probe_a_permit_for_another_action_moves_nothing_in_the_identity_register",
        guards=(
            Mutation(
                name="action-binding",
                path="ratahq-service/src/service.rs",
                old="    if permission.action.as_str() == action {",
                new="    if true || permission.action.as_str() == action {",
            ),
        ),
    ),
    Guarantee(
        name="target-binding",
        kind="state",
        crate="ratahq-service",
        target=("--test", "owning_service_journey"),
        probe="probe_a_permit_for_another_application_registers_nothing",
        guards=(
            Mutation(
                name="target-binding",
                path="ratahq-service/src/service.rs",
                old=(
                    "    if permission.tenant.as_str() == tenant"
                    " && permission.application.as_str() == application {"
                ),
                new=(
                    "    if true || (permission.tenant.as_str() == tenant"
                    " && permission.application.as_str() == application) {"
                ),
            ),
        ),
    ),
    Guarantee(
        name="register-tenant-target",
        kind="state",
        crate="ratahq-service",
        target=("--test", "owning_service_journey"),
        probe="probe_a_tenant_permit_for_another_tenant_registers_nothing",
        guards=(
            Mutation(
                name="register-tenant-target",
                path="ratahq-service/src/service.rs",
                old="        if permission.tenant.as_str() != record.tenant().as_str() {",
                new="        if false && permission.tenant.as_str() != record.tenant().as_str() {",
            ),
        ),
    ),
    Guarantee(
        name="transition-target-tenant",
        kind="state",
        crate="ratahq-service",
        target=("--test", "owning_service_journey"),
        probe="probe_a_transition_permit_checks_the_registrys_own_tenant",
        guards=(
            Mutation(
                name="transition-target-tenant",
                path="ratahq-service/src/service.rs",
                old=(
                    "            &owning_tenant,\n"
                    "            request.application.as_str(),\n"
                    "        )?;"
                ),
                new=(
                    "            &owning_tenant,\n"
                    "            request.application.as_str(),\n"
                    "        )\n"
                    "        .ok();"
                ),
            ),
        ),
    ),
    Guarantee(
        name="registry-role-derivation",
        kind="state",
        crate="ratahq-service",
        target=("--test", "owning_service_journey"),
        probe="probe_a_forged_registry_role_registers_nothing",
        # The line that discards the caller's claimed role. Deleting it left every other entry
        # green, which is why this guarantee is here: the manifest is a list, and a guarantee
        # absent from it is unverified however green the run looks.
        guards=(
            Mutation(
                name="derived-role-overwrite",
                path="ratahq-service/src/service.rs",
                old="                request.actor_role = role;",
                new="                let _ = role;",
                occurrences=2,
            ),
        ),
        breaks=(
            Mutation(
                name="derived-role-overwrite",
                path="ratahq-service/src/service.rs",
                old="                request.actor_role = role;",
                new="                let _ = role;",
                occurrences=2,
            ),
        ),
    ),
    Guarantee(
        name="directory-control-scope",
        kind="state",
        crate="ratahq-service",
        target=("--test", "owning_service_journey"),
        probe="probe_an_out_of_scope_enrolment_permit_enrols_nobody",
        guards=(
            Mutation(
                name="directory-control-scope",
                path="ratahq-service/src/service.rs",
                old=(
                    "            self.control_scope.0.as_str(),\n"
                    "            self.control_scope.1.as_str(),\n"
                    "        )?;"
                ),
                new=(
                    "            self.control_scope.0.as_str(),\n"
                    "            self.control_scope.1.as_str(),\n"
                    "        )\n"
                    "        .ok();"
                ),
            ),
        ),
    ),
    Guarantee(
        name="sealed-state-binding",
        kind="state",
        crate="ratahq-service",
        target=("--test", "owning_service_journey"),
        probe="probe_a_spliced_composite_never_becomes_a_service",
        guards=(
            Mutation(
                name="sealed-state-binding",
                path="ratahq-service/src/service.rs",
                old="            &sealed.binding_signature_hex,\n        )?;",
                new="            &sealed.binding_signature_hex,\n        )\n        .ok();",
            ),
        ),
    ),
    Guarantee(
        name="bootstrap-one-shot",
        kind="state",
        crate="ratahq-service",
        target=("--test", "registry_persistence"),
        probe="probe_a_restart_leaves_no_bootstrap_bypass_to_spend",
        guards=(
            Mutation(
                name="bootstrap-one-shot",
                path="ratahq-service/src/persistence.rs",
                # The one-shot property is enforced by `take()` itself, so there is no line to
                # disable for the per-object half — removing it does not compile. What CAN be
                # disabled is the durable-state check, which is exactly the half a restart
                # exercises.
                old=(
                    "        if self.service.registry().tenant_count() > 0\n"
                    "            || self.service.registry().application_count() > 0\n"
                    "        {"
                ),
                new=(
                    "        if false\n"
                    "            || self.service.registry().application_count() > 99_999\n"
                    "        {"
                ),
            ),
        ),
    ),
    Guarantee(
        name="refused-command-rollback",
        kind="state",
        crate="ratahq-service",
        target=("--test", "registry_persistence"),
        probe="probe_a_refused_commands_effects_never_become_durable",
        guards=(
            Mutation(
                name="refused-command-rollback",
                path="ratahq-service/src/persistence.rs",
                old="                self.service.rollback_registry(checkpoint);",
                new="                let _ = checkpoint;",
            ),
        ),
    ),
    Guarantee(
        name="maintenance-token-authority",
        kind="state",
        crate="ratahq-service",
        target=("--test", "registry_persistence"),
        probe="probe_a_foreign_maintenance_token_changes_nothing",
        guards=(
            Mutation(
                name="maintenance-token-authority",
                path="ratahq-service/src/custody.rs",
                old="        if token.authority() == self.authority_id() {",
                new="        if true || token.authority() == self.authority_id() {",
            ),
        ),
    ),
    Guarantee(
        name="store-registry-fence",
        kind="state",
        crate="ratahq-store",
        target=("--lib",),
        probe="probe_a_stale_writer_changes_neither_bytes_nor_revision",
        guards=(
            Mutation(
                name="store-registry-fence",
                path="ratahq-store/src/memory.rs",
                old="            if current != expected {",
                new="            if false && current != expected {",
            ),
        ),
    ),
]


# -- mutation plumbing ----------------------------------------------------------------------


def check_anchors(mutations: tuple[Mutation, ...]) -> str | None:
    """Every anchor must match its pristine file exactly once. Returns a complaint or None."""
    for mutation in mutations:
        count = mutation.file.read_text().count(mutation.old)
        if count != mutation.occurrences:
            return (
                f"anchor for {mutation.name!r} matched {count} times; "
                f"it must match {mutation.occurrences}"
            )
    return None


def apply_mutations(mutations: tuple[Mutation, ...]) -> dict[pathlib.Path, str]:
    """Apply mutations (several may share a file), returning originals for restore."""
    backups: dict[pathlib.Path, str] = {}
    for mutation in mutations:
        source = mutation.file.read_text()
        if source.count(mutation.old) != mutation.occurrences:
            restore(backups)
            raise RuntimeError(
                f"anchor for {mutation.name!r} did not match {mutation.occurrences} times"
            )
        backups.setdefault(mutation.file, source)
        mutation.file.write_text(source.replace(mutation.old, mutation.new))
    return backups


def restore(backups: dict[pathlib.Path, str]) -> None:
    for file, original in backups.items():
        file.write_text(original)
        if file.read_text() != original:
            raise RuntimeError(f"restore of {file} did not round-trip")


# -- probe execution ------------------------------------------------------------------------


def resolve_probe(guarantee: Guarantee) -> str | None:
    """Full path of the probe from its bare name.

    Unit tests are reported as `module::tests::name` and `--exact` matches the whole path, so
    a bare name silently matches nothing and the run trivially "passes".
    """
    listed = subprocess.run(
        ["cargo", "test", "-p", guarantee.crate, *guarantee.target, "--", "--list"],
        cwd=ENGINE,
        capture_output=True,
        text=True,
    )
    names = [
        # `rsplit`, not `split`: a path like `registry::tests::name` is full of colons.
        line.rsplit(": ", 1)[0].strip()
        for line in (listed.stdout + listed.stderr).splitlines()
        if line.endswith(": test")
    ]
    matches = [n for n in names if n == guarantee.probe or n.endswith(f"::{guarantee.probe}")]
    if len(matches) == 1:
        return matches[0]
    return None


def run_probe(guarantee: Guarantee, resolved: str) -> tuple[bool, bool]:
    """Run the probe by exact name. Returns (compiled, passed)."""
    result = subprocess.run(
        ["cargo", "test", "-p", guarantee.crate, *guarantee.target, "--", "--exact", resolved],
        cwd=ENGINE,
        capture_output=True,
        text=True,
    )
    combined = result.stdout + result.stderr
    if "error[E" in combined or "error: could not compile" in combined:
        return False, False
    # `--exact` against a name that matches nothing runs zero tests and "passes". Not a pass.
    if "running 1 test" not in combined:
        return True, False
    return True, result.returncode == 0


# -- verdicts -------------------------------------------------------------------------------


@dataclasses.dataclass
class Verdict:
    guarantee: str
    kind: str
    status: str  # VERIFIED | ANCHOR | BASELINE | UNCOMPILABLE | PROBE-BLIND | UNFALSIFIED
    detail: str
    guard_labels: dict[str, str] = dataclasses.field(default_factory=dict)

    @property
    def ok(self) -> bool:
        return self.status == "VERIFIED"


def mutated_probe_run(guarantee: Guarantee, resolved: str, mutations: tuple[Mutation, ...]):
    backups = apply_mutations(mutations)
    try:
        return run_probe(guarantee, resolved)
    finally:
        restore(backups)


def falsify(guarantee: Guarantee) -> Verdict:
    every_mutation = tuple(guarantee.guards) + tuple(guarantee.breaks)
    complaint = check_anchors(every_mutation)
    if complaint:
        return Verdict(guarantee.name, guarantee.kind, "ANCHOR", complaint)

    resolved = resolve_probe(guarantee)
    if resolved is None:
        return Verdict(
            guarantee.name,
            guarantee.kind,
            "BASELINE",
            f"probe {guarantee.probe!r} did not resolve to exactly one test",
        )
    compiled, passed = run_probe(guarantee, resolved)
    if not compiled:
        return Verdict(guarantee.name, guarantee.kind, "BASELINE", "does not compile unmutated")
    if not passed:
        return Verdict(
            guarantee.name,
            guarantee.kind,
            "BASELINE",
            f"{guarantee.probe} does not pass before any mutation",
        )

    # The oracle check: under the break set the probe MUST fail, or it proves nothing.
    breaks = guarantee.breaks or guarantee.guards
    compiled, passed = mutated_probe_run(guarantee, resolved, breaks)
    if not compiled:
        return Verdict(
            guarantee.name,
            guarantee.kind,
            "UNCOMPILABLE",
            "the break set does not compile; rewrite it",
        )
    if passed:
        return Verdict(
            guarantee.name,
            guarantee.kind,
            "PROBE-BLIND",
            "the probe stays green with the break set applied: it cannot see the loss "
            "of this guarantee, or the break set does not lose it",
        )
    oracle_was_single_guard = breaks == guarantee.guards and len(guarantee.guards) == 1

    labels: dict[str, str] = {}
    for guard in guarantee.guards:
        if oracle_was_single_guard:
            solo_compiled, solo_passed = True, False  # the oracle run WAS this solo run
        else:
            solo_compiled, solo_passed = mutated_probe_run(guarantee, resolved, (guard,))
        if not solo_compiled:
            return Verdict(
                guarantee.name,
                guarantee.kind,
                "UNCOMPILABLE",
                f"disabling {guard.name!r} alone does not compile; rewrite the mutation",
            )
        if guarantee.kind == "error-contract":
            if solo_passed:
                return Verdict(
                    guarantee.name,
                    guarantee.kind,
                    "UNFALSIFIED",
                    f"{guarantee.probe} still passes without {guard.name!r}: the error "
                    "contract does not depend on it",
                    labels,
                )
            labels[guard.name] = "CAUGHT"
        else:
            labels[guard.name] = "LOAD-BEARING" if not solo_passed else "BACKSTOPPED"

    return Verdict(guarantee.name, guarantee.kind, "VERIFIED", "", labels)


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("names", nargs="*", help="guarantees to falsify (default: all)")
    parser.add_argument("--list", action="store_true", help="list guarantee names and exit")
    parser.add_argument("--json", metavar="PATH", help="also write verdicts as JSON")
    args = parser.parse_args()

    if args.list:
        for guarantee in GUARANTEES:
            print(f"{guarantee.name}  [{guarantee.kind}]")
        return 0

    selected = [g for g in GUARANTEES if not args.names or g.name in args.names]
    unknown = set(args.names) - {g.name for g in GUARANTEES}
    if unknown:
        print(f"unknown guarantee(s): {', '.join(sorted(unknown))}", file=sys.stderr)
        return 2

    print(f"falsifying {len(selected)} guarantee(s): baseline, oracle, then each guard alone\n")
    verdicts: list[Verdict] = []
    for guarantee in selected:
        verdict = falsify(guarantee)
        verdicts.append(verdict)
        guards = ", ".join(f"{name}={label}" for name, label in verdict.guard_labels.items())
        line = f"  {verdict.status:<12} {verdict.guarantee:<40} {guards or verdict.detail}"
        print(line)
        if verdict.guard_labels and verdict.detail:
            print(f"{'':<15}{verdict.detail}")

    if args.json:
        pathlib.Path(args.json).write_text(
            json.dumps([dataclasses.asdict(v) for v in verdicts], indent=2) + "\n"
        )

    backstopped = [
        (v.guarantee, name)
        for v in verdicts
        for name, label in v.guard_labels.items()
        if label == "BACKSTOPPED"
    ]
    bad = [v for v in verdicts if not v.ok]

    # A guarantee whose break set IS its guard set, whose oracle went red, and whose guards all
    # report BACKSTOPPED individually, is held JOINTLY: no single guard matters, the set does.
    # Reporting those as "a deeper line holds it" would be false — there is no deeper line, and
    # two BACKSTOPPED labels would read as "neither guard matters" when removing both loses the
    # guarantee outright.
    by_name = {g.name: g for g in GUARANTEES}
    jointly = set()
    for v in verdicts:
        spec = by_name.get(v.guarantee)
        if not (v.ok and spec and spec.guards):
            continue
        if {g.name for g in spec.breaks} != {g.name for g in spec.guards}:
            continue
        if all(v.guard_labels.get(g.name) == "BACKSTOPPED" for g in spec.guards):
            jointly.add(v.guarantee)
    deeper = [(g, n) for (g, n) in backstopped if g not in jointly]

    print()
    if jointly:
        print("guarantees held JOINTLY (no single guard carries it; the set does):")
        for name in sorted(jointly):
            print(f"  {name}")
        print()
    if deeper:
        print("guards that do NOT carry their guarantee alone (a deeper line holds it):")
        for guarantee, guard in deeper:
            print(f"  {guarantee}: {guard}")
        print()
    if not bad:
        print(
            f"GUARANTEES_IN_MANIFEST_FALSIFIED ({len(verdicts)} of them: each probe proved "
            "able to detect loss, and each claim labelled by what carries it).\n"
            "This is evidence about the guarantees listed here and nothing else. A guarantee "
            "with no entry is unverified, however green this run is."
        )
        return 0
    print(f"{len(bad)} guarantee(s) are not proved:")
    for verdict in bad:
        print(f"  {verdict.status}: {verdict.guarantee} — {verdict.detail}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
