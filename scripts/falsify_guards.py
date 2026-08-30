#!/usr/bin/env python3
"""Falsify each named guard on its own, and report which ones no test catches.

A guard is a line of code that refuses something. Claiming a guard works because the suite is
green proves nothing: the suite is green when the guard is absent too, unless some test depends
on it. This breaks one guard at a time and records which tests fail.

Two results matter, and the second is the one that keeps being missed:

  UNFALSIFIED  no test failed, so nothing in the suite depends on this guard. Any claim resting
               on it is unproven, however obviously correct the code looks.
  IMPRECISE    tests failed, but not the one the guard is supposed to be proved by. The suite
               notices, but not for the stated reason.

Breaking several guards at once and seeing a red suite is NOT evidence about any of them
individually. That mistake is exactly why this file exists.

Usage:
    python3 scripts/falsify_guards.py            # every guard
    python3 scripts/falsify_guards.py --list     # names only
    python3 scripts/falsify_guards.py <name>...  # selected guards

Exit status is 0 only when every guard is CAUGHT by its own named test.
"""

from __future__ import annotations

import argparse
import dataclasses
import pathlib
import shutil
import subprocess
import sys
import tempfile

REPO = pathlib.Path(__file__).resolve().parent.parent
ENGINE = REPO / "engine"


@dataclasses.dataclass(frozen=True)
class Guard:
    """One refusal, the single edit that removes it, and the test that must notice."""

    name: str
    crate: str
    path: str
    # `old` must appear exactly once in the file: an ambiguous anchor could silently mutate
    # something other than the guard under test.
    old: str
    new: str
    # The test that is supposed to prove this guard. It must fail when the guard is removed.
    expects: str

    @property
    def file(self) -> pathlib.Path:
        return ENGINE / self.path


GUARDS: list[Guard] = [
    Guard(
        name="action-binding",
        crate="ratahq-service",
        path="ratahq-service/src/service.rs",
        old="    if permission.action.as_str() == action {",
        new="    if true || permission.action.as_str() == action {",
        expects="a_permit_for_one_action_cannot_be_spent_on_another",
    ),
    Guard(
        name="target-binding",
        crate="ratahq-service",
        path="ratahq-service/src/service.rs",
        old="    if permission.tenant.as_str() == tenant && permission.application.as_str() == application {",
        new="    if true || (permission.tenant.as_str() == tenant && permission.application.as_str() == application) {",
        expects="a_permit_for_one_application_cannot_register_another",
    ),
    Guard(
        name="register-tenant-target",
        crate="ratahq-service",
        path="ratahq-service/src/service.rs",
        old="        if permission.tenant.as_str() != record.tenant().as_str() {",
        new="        if false && permission.tenant.as_str() != record.tenant().as_str() {",
        expects="a_permit_for_one_target_cannot_be_spent_on_another",
    ),
    Guard(
        name="maintenance-token-authority",
        crate="ratahq-service",
        path="ratahq-service/src/custody.rs",
        old="        if token.authority() == self.authority_id() {",
        new="        if true || token.authority() == self.authority_id() {",
        expects="a_maintenance_token_from_one_service_does_not_open_another",
    ),
    Guard(
        name="bootstrap-one-shot",
        crate="ratahq-service",
        path="ratahq-service/src/persistence.rs",
        # The one-shot property is enforced by `take()` itself, not by a separate check, so
        # there is no line to disable — removing it does not compile. That is a real limitation
        # of mutation as a technique here, and it is recorded rather than papered over: the
        # property is ALSO only per-object, since a restart mints a fresh token. See
        # `bootstrap-survives-restart` below.
        old="        if self.service.registry().tenant_count() > 0\n            || self.service.registry().application_count() > 0\n        {",
        new="        if false\n            || self.service.registry().application_count() > 99_999\n        {",
        expects="a_restart_does_not_reopen_bootstrap_over_bootstrapped_state",
    ),
    Guard(
        name="refused-command-rollback",
        crate="ratahq-service",
        path="ratahq-service/src/persistence.rs",
        old="                self.service.rollback_registry(checkpoint);",
        new="                let _ = checkpoint;",
        expects="a_multi_effect_command_that_refuses_leaves_nothing_for_a_later_commit_to_persist",
    ),
    Guard(
        name="sealed-state-binding",
        crate="ratahq-service",
        path="ratahq-service/src/service.rs",
        old="            &sealed.binding_signature_hex,\n        )?;",
        new="            &sealed.binding_signature_hex,\n        )\n        .ok();",
        expects="components_from_two_different_seals_cannot_be_spliced_into_one_restore",
    ),
    Guard(
        name="lifecycle-gates-before-mint",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="            .check(&candidate)?;",
        new="            .check(&candidate)\n            .map_or((), |()| ());",
        expects="a_reactivation_refused_for_missing_approvals_plants_no_credential",
    ),
    Guard(
        name="tenant-immutability",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="            if existing.owning_tenant() != record.owning_tenant() {",
        new="            if false && existing.owning_tenant() != record.owning_tenant() {",
        expects="a_registered_application_can_never_be_moved_to_a_different_tenant",
    ),
    Guard(
        name="tombstone-reservation",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="        if self.tombstones.contains(&application) {\n            return Err(TenancyError::IdentifierReserved { application });\n        }",
        new="        if false && self.tombstones.contains(&application) {\n            return Err(TenancyError::IdentifierReserved { application });\n        }",
        expects="a_tombstoned_identifier_is_never_reassigned",
    ),
    Guard(
        name="suspension-revokes-credential",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="        if to == ApplicationLifecycleState::Suspended\n            && let Some(active) = self.credentials.active_epoch(&application)",
        new="        if false\n            && let Some(active) = self.credentials.active_epoch(&application)",
        expects="suspension_revokes_the_live_credential_so_it_stops_authenticating",
    ),
    Guard(
        name="successor-same-tenant-after-tombstone",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="            .or_else(|| self.tombstoned_tenant.get(&predecessor).cloned());",
        new="            .or(None);",
        expects="a_same_tenant_succession_is_refused_even_after_the_predecessor_is_tombstoned",
    ),
    Guard(
        name="provenance-only-via-succession",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="        if !allow_predecessor && record.predecessor().is_some() {",
        new="        if false && record.predecessor().is_some() {",
        expects="ordinary_registration_refuses_a_record_carrying_a_provenance_link",
    ),
    Guard(
        name="singleton-owner-cleared-on-tombstone",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="            self.singleton_owner\n                .retain(|_, owned| owned != &application);",
        new="",
        expects="tombstoning_a_singleton_tenants_application_leaves_a_restorable_snapshot",
    ),
    Guard(
        name="registry-snapshot-signature",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="        verifying_key.verify_snapshot(&sealed.snapshot, &sealed.signature_hex)?;",
        new="        verifying_key\n            .verify_snapshot(&sealed.snapshot, &sealed.signature_hex)\n            .ok();",
        expects="a_tampered_sealed_registry_refuses",
    ),
    Guard(
        name="restore-key-matches-record",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="            if record.application() != id {",
        new="            if false && record.application() != id {",
        expects="a_correctly_signed_snapshot_whose_map_key_disagrees_with_its_record_refuses",
    ),
    Guard(
        name="transition-target-tenant",
        crate="ratahq-service",
        path="ratahq-service/src/service.rs",
        old="            &owning_tenant,\n            request.application.as_str(),\n        )?;",
        new="            &owning_tenant,\n            request.application.as_str(),\n        )\n        .ok();",
        expects="a_transition_permit_for_the_wrong_tenant_is_refused",
    ),
    Guard(
        name="directory-control-scope",
        crate="ratahq-service",
        path="ratahq-service/src/service.rs",
        old="            self.control_scope.0.as_str(),\n            self.control_scope.1.as_str(),\n        )?;",
        new="            self.control_scope.0.as_str(),\n            self.control_scope.1.as_str(),\n        )\n        .ok();",
        expects="an_enrolment_permit_outside_the_control_scope_is_refused",
    ),
    Guard(
        name="restore-former-tenant-value",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="                Some(tenant) if !tenants.contains_key(tenant) => {",
        new="                Some(tenant) if false && !tenants.contains_key(tenant) => {",
        expects="a_correctly_signed_snapshot_with_a_forged_former_tenant_refuses",
    ),
    Guard(
        name="restore-active-credential",
        crate="ratahq-tenancy",
        path="ratahq-tenancy/src/registry.rs",
        old="            if record.lifecycle_state().serves_ordinary_traffic()\n                && credentials.active_epoch(id).is_none()",
        new="            if false\n                && credentials.active_epoch(id).is_none()",
        expects="a_correctly_signed_snapshot_with_a_serving_application_and_no_active_credential_refuses",
    ),
    Guard(
        name="store-registry-fence",
        crate="ratahq-store",
        path="ratahq-store/src/memory.rs",
        old="            if current != expected {",
        new="            if false && current != expected {",
        expects="a_stale_expected_revision_refuses_and_changes_nothing",
    ),
]


def run_tests(crate: str) -> tuple[bool, set[str]]:
    """Run one crate's tests. Returns (compiled, failing test names)."""
    result = subprocess.run(
        ["cargo", "test", "-p", crate, "--quiet"],
        cwd=ENGINE,
        capture_output=True,
        text=True,
    )
    combined = result.stdout + result.stderr
    if "error[E" in combined or "error: could not compile" in combined:
        return False, set()
    failing = {
        line.removeprefix("---- ").split(" stdout")[0].strip()
        for line in combined.splitlines()
        if line.startswith("---- ") and " stdout" in line
    }
    return True, failing


def falsify(guard: Guard) -> tuple[str, str]:
    """Break one guard, run its crate, restore. Returns (verdict, detail)."""
    source = guard.file.read_text()
    occurrences = source.count(guard.old)
    if occurrences != 1:
        return "ANCHOR", f"anchor matched {occurrences} times; it must match exactly once"

    backup = pathlib.Path(tempfile.mkdtemp()) / guard.file.name
    shutil.copy2(guard.file, backup)
    try:
        guard.file.write_text(source.replace(guard.old, guard.new))
        compiled, failing = run_tests(guard.crate)
    finally:
        shutil.copy2(backup, guard.file)
        shutil.rmtree(backup.parent, ignore_errors=True)

    if not compiled:
        return "UNCOMPILABLE", "removing the guard does not compile; rewrite the mutation"
    if not failing:
        return "UNFALSIFIED", "no test failed: nothing in the suite depends on this guard"
    if not guard.expects:
        return "UNCLAIMED", f"no test is named for this guard; {len(failing)} failed incidentally"
    # Rust reports unit tests as `module::tests::name`; the manifest names the test itself.
    matched = {name for name in failing if name == guard.expects or name.endswith(f"::{guard.expects}")}
    if matched:
        others = len(failing) - len(matched)
        suffix = f" (+{others} other)" if others else ""
        return "CAUGHT", f"{guard.expects}{suffix}"
    return "IMPRECISE", f"expected {guard.expects}; got {', '.join(sorted(failing))}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("names", nargs="*", help="guards to falsify (default: all)")
    parser.add_argument("--list", action="store_true", help="list guard names and exit")
    args = parser.parse_args()

    if args.list:
        for guard in GUARDS:
            print(guard.name)
        return 0

    selected = [g for g in GUARDS if not args.names or g.name in args.names]
    unknown = set(args.names) - {g.name for g in GUARDS}
    if unknown:
        print(f"unknown guard(s): {', '.join(sorted(unknown))}", file=sys.stderr)
        return 2

    print(f"falsifying {len(selected)} guard(s), one at a time\n")
    verdicts: list[tuple[str, Guard, str]] = []
    for guard in selected:
        verdict, detail = falsify(guard)
        verdicts.append((verdict, guard, detail))
        print(f"  {verdict:<13} {guard.name:<42} {detail}")

    bad = [v for v in verdicts if v[0] != "CAUGHT"]
    print()
    if not bad:
        print(f"ALL_GUARDS_FALSIFIED ({len(verdicts)} guards, each caught by its own test)")
        return 0

    print(f"{len(bad)} guard(s) are not proved by a test of their own:")
    for verdict, guard, detail in bad:
        print(f"  {verdict}: {guard.name} — {detail}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
