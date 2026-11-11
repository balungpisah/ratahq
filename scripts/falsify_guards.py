#!/usr/bin/env python3
"""Falsify each claimed guarantee against a state-reading probe, one mutation at a time.

Earlier versions of this tool verified GUARDS: break a line, require a named test to fail.
That shape cannot answer the question the reviews kept asking, because a test can go red for a
reason unrelated to the guarantee — most sharply, a test that asserts which error VARIANT came
back fails when the variant changes while the guarantee survives, held by a different line.
Grepping the failure output for the refusal's name cannot repair that: `assert_eq!` prints the
expected value, so the name appears whether or not the code produced it.

This version verifies GUARANTEES. The unit of proof is a PROBE: a test that performs the
forbidden act and then asserts the resulting state — never WHICH error came back. Most probes
read domain state directly ("the application still belongs to tenant-one"). A few are absence
probes where the forbidden state IS "no such object exists": a load constructs a fresh
registry and a commit capture produces rows, so such a probe asserts that absence through the
call's outcome —
the Err IS the absence — without ever reading the error's identity. The mutation is only the
attack; the probe is the judge. Per guarantee:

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
    python3 scripts/falsify_guards.py --self-test-isolation # pre-copy refusal and live-tree isolation

Mutation paths and cargo invocations refuse to run before the disposable copy exists.

Exit status is 0 only when every guarantee is VERIFIED: baseline green, oracle red, every
error-contract guard caught, every mutation compiled and anchored exactly once. Exit status 3
means the harness itself lost integrity — a restore failed, the engine tree may still be
mutated, and every verdict such a run printed is unsound, so the run stops at that point.
"""

from __future__ import annotations

import argparse
import dataclasses
import hashlib
import json
import os
import pathlib
import shutil
import signal
import subprocess
import sys
import tempfile

from _gate_common import repo_root

REPO = repo_root()
LIVE_ENGINE = REPO / "engine"
# Mutations and cargo invocations use WORK_ENGINE, a disposable copy. LIVE_ENGINE is never written.
WORK_ENGINE: pathlib.Path | None = None

# Every file a mutation has touched, mapped to its pristine content. Updated incrementally as
# each file is backed up and written, and cleared as each file is restored. Three recovery
# lines read it: the SIGINT/SIGTERM handler, the main loop's finally on any exception, and
# every mutated run's own restore. Those cover interrupts and raised errors, but NOT a
# SIGKILL or a crash mid-write — no handler runs for those, so they can still leave the tree
# mutated; this map only shrinks that window, it does not close it.
PENDING_BACKUPS: dict[pathlib.Path, str] = {}
_CARGO_TARGET_DIR: pathlib.Path | None = None


def _require_work_engine() -> pathlib.Path:
    if WORK_ENGINE is None:
        raise RuntimeError("mutation attempted before the disposable copy was created")
    return WORK_ENGINE


def _cargo_env() -> dict[str, str]:
    env = os.environ.copy()
    if _CARGO_TARGET_DIR is not None:
        env["CARGO_TARGET_DIR"] = str(_CARGO_TARGET_DIR)
    return env


def _ignore_engine_copy(directory: str, names: list[str]) -> set[str]:
    ignored = set()
    if "target" in names:
        ignored.add("target")
    return ignored


def _iter_source_files(root: pathlib.Path):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [name for name in dirnames if name != "target"]
        for name in filenames:
            yield pathlib.Path(dirpath) / name


def _tree_digest(root: pathlib.Path) -> str:
    hasher = hashlib.sha256()
    for path in sorted(_iter_source_files(root)):
        rel = path.relative_to(root).as_posix().encode()
        hasher.update(rel)
        hasher.update(b"\0")
        hasher.update(path.read_bytes())
    return hasher.hexdigest()


def isolate_engine_copy() -> pathlib.Path:
    """Copy live engine sources into an owned disposable tree. Never mutate LIVE_ENGINE."""
    global WORK_ENGINE, _CARGO_TARGET_DIR
    workspace = pathlib.Path(tempfile.mkdtemp(prefix="ratahq-falsify-"))
    destination = workspace / "engine"
    # symlinks=False materializes link targets as ordinary files: a link that resolves back
    # into the live tree would otherwise route an "isolated" mutation write through to it.
    shutil.copytree(LIVE_ENGINE, destination, symlinks=False, ignore=_ignore_engine_copy)
    for path in destination.rglob("*"):
        if path.is_symlink():
            raise RuntimeError(f"isolated copy still contains a symbolic link: {path}")
    WORK_ENGINE = destination
    _CARGO_TARGET_DIR = workspace / "target"
    _CARGO_TARGET_DIR.mkdir(parents=True, exist_ok=True)
    return workspace


class RestoreIntegrityError(RuntimeError):
    """A restore came back with a non-empty failure list.

    The engine tree may still be mutated, and every verdict produced over a known-mutated
    tree is unsound — including ones already printed. The run therefore stops at the point
    of failure and refuses a success exit; continuing would register the mutated content as
    a later phase's "pristine" backup and corrupt every verdict after it."""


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
        return _require_work_engine() / self.path


@dataclasses.dataclass(frozen=True)
class Guarantee:
    """One claimed guarantee, the probe that reads it, and the guards said to carry it."""

    name: str
    # "state": the probe asserts what the system holds after the forbidden act — domain state
    # directly, or, for absence probes, the non-existence of the forbidden object read from
    # the call's outcome (a refused load or commit capture constructs nothing). Never which
    # error came back.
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

# The durable genesis one-shot is held by several lines and NO single one of them: the local
# approval comparison, the tenancy seam that never reopens once a disposition exists, the
# empty-aggregate check, the early return that suppresses re-publication of a completed
# disposition, and, since the authority rows (R8 phase 5), the authority stager's revision
# check (genesis stages revision 1 only over no head). Beneath the stager, the integrity
# witness also refuses the genesis rows as inserts over keys the installed state holds. The
# guarantee below lists the first five as guards; its break set forces the forbidden state
# instead (see the guarantee), because disabling guards alone always leaves a deeper line.
BOOTSTRAP_APPROVAL = Mutation(
    name="bootstrap-one-shot",
    path="ratahq-service/src/persistence.rs",
    old="        if approval.attempt() != attempt || approval.plan_digest() != plan_digest {",
    new="        if false {",
)

# The tenancy seam: once a disposition exists, `stage_genesis_registry` refuses every
# attempt that does not replay it exactly.
GENESIS_COMPLETED_SEAM = Mutation(
    name="genesis-completed-seam",
    path="ratahq-tenancy/src/registry.rs",
    old="        match &self.genesis {",
    new="        match &GenesisRegistryState::NeverAttempted {",
)

# Genesis is also refused into any non-empty aggregate, disposition or not.
GENESIS_INTO_EMPTY_ONLY = Mutation(
    name="genesis-into-empty-only",
    path="ratahq-tenancy/src/registry.rs",
    old="        if !self.is_completely_empty() {",
    new="        if false && !self.is_completely_empty() {",
)

# Even a staged candidate is not re-published: the completed disposition returns its
# original receipt without touching the store.
GENESIS_REPUBLICATION_SUPPRESSED = Mutation(
    name="genesis-republication-suppressed",
    path="ratahq-service/src/persistence.rs",
    old="        if already_completed {",
    new="        if false && already_completed {",
)

# The authority stager stages only the revision after the installed head (revision 1 only
# when there is no head), so a second genesis over a head at revision 1 refuses to stage.
AUTHORITY_STAGE_REVISION = Mutation(
    name="authority-stage-revision",
    path="ratahq-service/src/authority_rows.rs",
    old="        if expected != Some(revision.0) {",
    new="        if false && expected != Some(revision.0) {",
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
        # Already a pure state probe: it asserts that commit-rows-then-load succeeds.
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
    # "Exactly one application" enforced on three boundaries, each with its own guard, attacked
    # in ONE probe. Upper bound, over the tenant's lifetime: after the singleton's application
    # is tombstoned, a second registration under the same tenant must install nothing, and the
    # registry must still resolve exactly the original application (as tombstoned). Restart
    # bound, the same upper bound across the persistence boundary: the lifetime record must
    # survive commit rows and load, and a second registration against the LOADED registry must
    # still install nothing. Lower bound, at the persistence boundary: while a singleton tenant
    # still awaits its application, no rows may be committed. The probe's upper- and
    # restart-bound halves read domain state directly; its lower-bound half is an absence probe
    # — a refused commit capture emits nothing, so the call's Err IS the rows' absence, and
    # which error refused is never read. NOT closed here: the in-memory transient between
    # tenant creation and application registration is legal; only the persistence boundary is
    # enforced.
    Guarantee(
        name="singleton-exactly-one-application",
        kind="state",
        crate="ratahq-tenancy",
        target=("--lib",),
        probe="probe_singleton_tenants_get_exactly_one_application_over_their_lifetime",
        guards=(
            # The lifetime record: registration refuses a second application for a singleton
            # tenant that ever held one, which is what closes the tombstone-reregister hole.
            Mutation(
                name="singleton-lifetime-upper-bound",
                path="ratahq-tenancy/src/registry.rs",
                old=(
                    "            && let Some(held) ="
                    " self.singleton_ever_owned.get(tenant.tenant())"
                ),
                new=(
                    "            && false\n"
                    "            && let Some(held) ="
                    " self.singleton_ever_owned.get(tenant.tenant())"
                ),
            ),
            # The persistence guard: the commit rows must WRITE the lifetime record of a
            # singleton whose application is gone, or a restart loses it — the loaded registry
            # would then accept a second application, and rows holding such a singleton tenant
            # would not load at all. `singleton_row` builds the row for both the full export
            # (`rows`) and the change capture; dropping the owner-less row there loses the
            # record, and the probe's restart half refuses it.
            Mutation(
                name="singleton-lifetime-record-in-rows",
                path="ratahq-tenancy/src/registry_rows.rs",
                old="            (None, None) => Ok(None),",
                new="            (None, _) => Ok(None),",
            ),
            # The commit gate (`check_committable`, run by `rows` and `take_changes_with_base`):
            # no rows while a singleton tenant still awaits its application.
            Mutation(
                name="singleton-lower-bound-at-commit",
                path="ratahq-tenancy/src/registry.rs",
                old=(
                    "        if let Some(awaiting) ="
                    " self.singleton_tenants_without_an_application().first() {"
                ),
                new=(
                    "        if false && let Some(awaiting) ="
                    " self.singleton_tenants_without_an_application().first() {"
                ),
            ),
        ),
    ),
    # The authority head's signature, the successor of the sealed registry snapshot's
    # signature (R8 phase 6 deleted that snapshot; integrity is now the signed head plus the
    # row MACs). The probe's tamper flips one hex digit of the stored head's signature and
    # changes nothing else, so no later check can refuse in its place: with the verification
    # discarded, start-up accepts the forged head and the probe's `unwrap_err` fails. Labelled
    # an ERROR CONTRACT honestly, because the probe also asserts the refusal names
    # `head-signature`.
    Guarantee(
        name="authority-head-signature",
        kind="error-contract",
        crate="ratahq-service",
        target=("--test", "authority_dual_write"),
        probe="a_tampered_head_is_refused_before_authority_rows_can_be_installed",
        guards=(
            Mutation(
                name="authority-head-signature",
                path="ratahq-service/src/authority_integrity.rs",
                old="            .map_err(|_| IntegrityError::HeadSignatureInvalid)?;",
                new=(
                    "            .map_err(|_| IntegrityError::HeadSignatureInvalid)\n"
                    "            .ok();"
                ),
            ),
        ),
    ),
    # The revision is inside the signed head twice: in the attribution signature and in the
    # integrity-keyed head tag. A holder of the attribution key alone can re-sign a head at
    # another revision, so against that attacker the tag is the line that binds the revision:
    # the probe re-signs the current head at the store's next revision and must never load it.
    Guarantee(
        name="head-revision-in-tag",
        kind="state",
        crate="ratahq-service",
        target=("--lib",),
        probe="probe_a_head_re_signed_at_another_revision_never_loads",
        guards=(
            Mutation(
                name="head-revision-in-tag",
                path="ratahq-service/src/authority_integrity.rs",
                old=(
                    "                &revision.0.to_be_bytes(),\n"
                    "                &entity_count.to_be_bytes(),\n"
                    "                &sum.to_le_bytes(),\n"
                ),
                new=(
                    "                &(revision.0 & 0).to_be_bytes(),\n"
                    "                &entity_count.to_be_bytes(),\n"
                    "                &sum.to_le_bytes(),\n"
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
                old="                Some(tenant) if !self.tenants.contains_key(tenant) => {",
                new="                Some(tenant) if false && !self.tenants.contains_key(tenant) => {",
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
                    "                && self.credentials.active_epoch(id).is_none()"
                ),
                new=(
                    "            if false\n"
                    "                && self.credentials.active_epoch(id).is_none()"
                ),
            ),
        ),
    ),
    # Start-up refuses an authority head whose signed revision is not the store's revision
    # (`head-revision`, design section 5 step 2). This is an ERROR CONTRACT, honestly labelled:
    # the probe asserts which start-up check refuses. Under the row architecture the head
    # carries no domain state — the rows do — so an older head presented over the newer rows
    # can never make a start resolve the older registry, and a state probe for "an older head
    # never resolves" cannot be made to fail (the set count, set digest and row-revision
    # checks refuse it too). What this proves is narrower: the comparison is the line that
    # names the stale head. The earlier second guard (the revision inside the composite
    # binding) targeted `state_binding_message`, now test-only, and was removed.
    Guarantee(
        name="head-freshness",
        kind="error-contract",
        crate="ratahq-service",
        target=("--test", "authority_dual_write"),
        probe="load_refuses_a_head_whose_revision_is_not_the_stores",
        guards=(
            Mutation(
                name="head-revision-comparison",
                path="ratahq-service/src/authority_integrity.rs",
                old="        if self.revision != stored_revision {",
                new="        if false && self.revision != stored_revision {",
            ),
        ),
    ),
    # Design section 12, F4: a business-history row above the verified head means the head and
    # its rows were rolled back while history stayed current. The probe presents an older,
    # itself valid head and rows over history written at a later revision and requires the
    # `history-revision` refusal.
    Guarantee(
        name="history-revision",
        kind="error-contract",
        crate="ratahq-service",
        target=("--test", "authority_dual_write"),
        probe="load_refuses_business_history_above_the_head_revision",
        guards=(
            Mutation(
                name="history-above-head",
                path="ratahq-service/src/persistence.rs",
                old="    match probe.business_history_max_revision {",
                new="    match None::<SnapshotRevision> {",
            ),
        ),
    ),
    # Design section 12, F4 (review counterexample): the head, entity rows and token rows are
    # rolled back to revision R while the receipt of an onboarding committed at R+1 is kept and
    # its history row deleted. Only the receipt's store-stamped revision shows the rollback; the
    # probe requires the `operation-revision` refusal.
    Guarantee(
        name="operation-revision",
        kind="error-contract",
        crate="ratahq-service",
        target=("--test", "authority_dual_write"),
        probe="load_refuses_an_operation_receipt_above_the_head_revision",
        guards=(
            Mutation(
                name="operation-receipt-above-head",
                path="ratahq-service/src/persistence.rs",
                old="    match probe.operation_max_revision {",
                new="    match None::<SnapshotRevision> {",
            ),
        ),
    ),
    # F4, the check-then-read race (R8 phase 6b): the first probe runs before an onboarding
    # commits revision R+1; a partial rollback then restores the head and rows of R, deletes the
    # newer history and keeps the receipt, all before start-up reads the head. Only the deciding
    # probe, read after the last page, sees the receipt; the probe test scripts the first
    # probe's answer and requires `operation-revision`.
    Guarantee(
        name="final-probe-receipt-revision",
        kind="error-contract",
        crate="ratahq-service",
        target=("--test", "authority_dual_write"),
        probe="a_receipt_that_appears_after_the_first_probe_refuses_the_start",
        guards=(
            Mutation(
                name="final-probe-receipt-above-head",
                path="ratahq-service/src/persistence.rs",
                old="        .and_then(|()| refuse_operations_above_head(last, head))",
                new="        .and_then(|()| Ok::<(), ServiceError>(()))",
            ),
        ),
    ),
    # The same race, history leg: the rollback keeps the R+1 history row; the deciding probe
    # must refuse `history-revision`.
    Guarantee(
        name="final-probe-history-revision",
        kind="error-contract",
        crate="ratahq-service",
        target=("--test", "authority_dual_write"),
        probe="history_that_appears_after_the_first_probe_refuses_the_start",
        guards=(
            Mutation(
                name="final-probe-history-above-head",
                path="ratahq-service/src/persistence.rs",
                old="    let refusal = refuse_history_above_head(last, head)",
                new="    let refusal = Ok::<(), ServiceError>(())",
            ),
        ),
    ),
    # The same race on the absent-head path: the first probe saw an empty store and a receipt
    # appears before the head read returns nothing; the deciding probe, read after the emptiness
    # reads, must refuse `receipts-without-snapshot`.
    Guarantee(
        name="final-probe-headless-receipts",
        kind="error-contract",
        crate="ratahq-service",
        target=("--test", "authority_dual_write"),
        probe="a_receipt_that_appears_after_the_first_probe_refuses_a_headless_start",
        guards=(
            Mutation(
                name="final-probe-headless-receipt",
                path="ratahq-service/src/persistence.rs",
                old="    if early.has_operations || last.has_operations {",
                new="    if early.has_operations {",
            ),
        ),
    ),
    # Each guard disabled alone still sees the attack refused, so every guard reports
    # BACKSTOPPED. Disabling the four pre-row guards together is no longer enough to lose the
    # guarantee: the stager's revision check refuses, and with it disabled too the integrity
    # witness refuses (both observed under mutation). So, as for `tenant-immutability`, the
    # oracle forces the forbidden state: with the four pre-row guards off it installs the
    # second genesis candidate into the live service before staging, and the probe must see
    # the second tenant. The probe cannot judge by tenant count alone — a same-plan overwrite
    # would leave the count at one — so it attacks with a DISTINCT plan (a bypass installs a
    # second tenant) and reads the durable revision and the disposition's attempt/digest
    # directly.
    Guarantee(
        name="bootstrap-one-shot",
        kind="state",
        crate="ratahq-service",
        target=("--test", "registry_persistence"),
        probe="probe_a_restart_leaves_no_genesis_bypass_to_spend",
        guards=(
            BOOTSTRAP_APPROVAL,
            GENESIS_COMPLETED_SEAM,
            GENESIS_INTO_EMPTY_ONLY,
            GENESIS_REPUBLICATION_SUPPRESSED,
            AUTHORITY_STAGE_REVISION,
        ),
        breaks=(
            BOOTSTRAP_APPROVAL,
            GENESIS_COMPLETED_SEAM,
            GENESIS_INTO_EMPTY_ONLY,
            GENESIS_REPUBLICATION_SUPPRESSED,
            Mutation(
                name="force-second-genesis-install",
                path="ratahq-service/src/persistence.rs",
                old=(
                    "        // Genesis is the first staged commit, with no expected revision:"
                    " every row of the\n"
                ),
                new=(
                    "        self.service.install_genesis_registry(candidate.clone());\n"
                    "        // Genesis is the first staged commit, with no expected revision:"
                    " every row of the\n"
                ),
            ),
        ),
    ),
    Guarantee(
        name="refused-command-rollback",
        kind="state",
        crate="ratahq-service",
        target=("--lib",),
        probe="registry_persistence_tests::probe_a_refused_commands_effects_never_become_durable",
        guards=(
            Mutation(
                name="refused-command-rollback",
                path="ratahq-service/src/service.rs",
                old="self.rollback_staging_backup();",
                new="self.pending_operation = None;",
                # One call per staging refusal branch: command error, genesis disposition
                # change, and records without an operation (the seal-failure branch left with
                # the composite codec). Each restores every captured component — identity,
                # registry, client authority and owner grants — inside the single rollback, so
                # adding a component adds no call site.
                occurrences=3,
            ),
        ),
    ),
    Guarantee(
        name="store-service-fence",
        kind="state",
        crate="ratahq-store",
        target=("--lib",),
        probe="probe_a_stale_writer_changes_neither_bytes_nor_revision",
        guards=(
            Mutation(
                name="store-service-fence",
                # The head fence inside `fence`, which every `commit_authority` passes through.
                path="ratahq-store/src/memory/service.rs",
                old="    if current != expected {",
                new="    if false && current != expected {",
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
    """Apply mutations (several may share a file), returning originals for restore.

    Each file is registered in PENDING_BACKUPS with its pristine content BEFORE the mutated
    write, so an interrupt between any two steps leaves every touched file fully recoverable.
    """
    backups: dict[pathlib.Path, str] = {}
    for mutation in mutations:
        source = mutation.file.read_text()
        if source.count(mutation.old) != mutation.occurrences:
            failures = restore(backups)
            if failures:
                names = ", ".join(str(file) for file in failures)
                raise RestoreIntegrityError(
                    f"anchor for {mutation.name!r} did not match and the restore that "
                    f"followed could not undo the partial apply: {names}"
                )
            raise RuntimeError(
                f"anchor for {mutation.name!r} did not match {mutation.occurrences} times"
            )
        backups.setdefault(mutation.file, source)
        PENDING_BACKUPS.setdefault(mutation.file, source)
        _require_inside_work_engine(mutation.file)
        mutation.file.write_text(source.replace(mutation.old, mutation.new))
    return backups


def _require_inside_work_engine(path: pathlib.Path) -> None:
    """Refuse any mutation write whose resolved target leaves the disposable copy."""
    root = _require_work_engine().resolve()
    resolved = path.resolve()
    if resolved != root and root not in resolved.parents:
        raise RuntimeError(
            f"refusing mutation outside the disposable copy: {path} resolves to {resolved}"
        )


def restore(backups: dict[pathlib.Path, str]) -> list[pathlib.Path]:
    """Write every pristine content back. A single file's failure must not strand the rest:
    restore them all, then report. Returns the files that could not be restored.

    The content written is the PRISTINE value — the entry in PENDING_BACKUPS, the first
    content ever captured for that file — falling back to the captured content only when no
    pending entry exists. A file counts as restored only when the bytes read back equal that
    pristine value: a round trip of a later, already-mutated capture would otherwise pop the
    true pristine from PENDING_BACKUPS while the tree stayed mutated.
    """
    failures: list[pathlib.Path] = []
    for file, original in list(backups.items()):
        pristine = PENDING_BACKUPS.get(file, original)
        try:
            file.write_text(pristine)
            if file.read_text() != pristine:
                raise RuntimeError("did not round-trip")
        except OSError as exc:
            failures.append(file)
            print(f"restore of {file} failed: {exc}", file=sys.stderr)
        except RuntimeError as exc:
            failures.append(file)
            print(f"restore of {file} failed: {exc}", file=sys.stderr)
        else:
            backups.pop(file, None)
            PENDING_BACKUPS.pop(file, None)
    return failures


def install_signal_handlers() -> None:
    """On SIGINT/SIGTERM, undo any in-flight mutation before exiting.

    Install before the first probe runs. Once a signal arrives, further signals are ignored
    so a second Ctrl-C cannot abort the restore mid-way. Exits 130 (SIGINT) / 143 (SIGTERM),
    the conventional 128 + signal number.
    """

    def handler(signum: int, _frame: object) -> None:
        signal.signal(signal.SIGINT, signal.SIG_IGN)
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        try:
            failures = restore(PENDING_BACKUPS)
        except Exception as exc:  # never die before trying
            print(f"signal restore failed: {exc}", file=sys.stderr)
            failures = list(PENDING_BACKUPS)
        if failures:
            names = ", ".join(str(file) for file in failures)
            print(f"interrupted by signal {signum}; COULD NOT restore: {names}", file=sys.stderr)
        else:
            print(f"interrupted by signal {signum}; engine tree restored", file=sys.stderr)
        sys.exit(128 + signum)

    signal.signal(signal.SIGINT, handler)
    signal.signal(signal.SIGTERM, handler)


# -- probe execution ------------------------------------------------------------------------


def resolve_probe(guarantee: Guarantee) -> str | None:
    """Full path of the probe from its bare name.

    Unit tests are reported as `module::tests::name` and `--exact` matches the whole path, so
    a bare name silently matches nothing and the run trivially "passes".
    """
    listed = subprocess.run(
        ["cargo", "test", "-p", guarantee.crate, *guarantee.target, "--", "--list"],
        cwd=_require_work_engine(),
        capture_output=True,
        text=True,
        env=_cargo_env(),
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
        cwd=_require_work_engine(),
        capture_output=True,
        text=True,
        env=_cargo_env(),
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
        # restore() clears PENDING_BACKUPS entry by entry; anything still pending afterwards
        # was a genuine restore failure. A non-empty failure list is run-fatal: the tree may
        # still be mutated, so every later verdict — and the one just produced — is unsound.
        failures = restore(backups)
        if failures:
            names = ", ".join(str(file) for file in failures)
            raise RestoreIntegrityError(
                f"restore failed for: {names}; the engine tree may still be mutated, so no "
                "verdict from this run can be trusted"
            )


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
    parser.add_argument(
        "--self-test-isolation",
        action="store_true",
        help="prove the live engine tree is untouched while the copy is mutated",
    )
    args = parser.parse_args()

    if args.list:
        for guarantee in GUARANTEES:
            print(f"{guarantee.name}  [{guarantee.kind}]")
        return 0

    if args.self_test_isolation:
        try:
            _require_inside_work_engine(LIVE_ENGINE)
        except RuntimeError:
            pass
        else:
            print("FALSIFY_ISOLATION_REFUSED: mutation allowed before isolation", file=sys.stderr)
            return 1
        before = _tree_digest(LIVE_ENGINE)
        workspace = isolate_engine_copy()
        try:
            marker = _require_work_engine() / "ratahq-identity" / "src" / "lib.rs"
            marker.write_text(marker.read_text() + "\n// isolation-marker\n")
            if _tree_digest(LIVE_ENGINE) != before:
                print("FALSIFY_ISOLATION_REFUSED: live engine digest changed", file=sys.stderr)
                return 1
            if b"isolation-marker" not in marker.read_bytes():
                print("FALSIFY_ISOLATION_REFUSED: copy was not mutated", file=sys.stderr)
                return 1
        finally:
            shutil.rmtree(workspace, ignore_errors=True)
        if _tree_digest(LIVE_ENGINE) != before:
            print("FALSIFY_ISOLATION_REFUSED: live engine digest changed after cleanup", file=sys.stderr)
            return 1
        print("FALSIFY_ISOLATION_OK")
        return 0

    selected = [g for g in GUARANTEES if not args.names or g.name in args.names]
    unknown = set(args.names) - {g.name for g in GUARANTEES}
    if unknown:
        print(f"unknown guarantee(s): {', '.join(sorted(unknown))}", file=sys.stderr)
        return 2

    workspace: pathlib.Path | None = None
    # Digest the live tree BEFORE copying so the copy step itself is inside the guarantee.
    live_digest = _tree_digest(LIVE_ENGINE)
    workspace = isolate_engine_copy()
    head = subprocess.run(
        ["git", "rev-parse", "HEAD"], capture_output=True, text=True, check=False
    ).stdout.strip()
    print(
        f"falsifying {len(selected)} guarantee(s) in disposable copy {WORK_ENGINE}\n"
        f"live engine digest {live_digest} at HEAD {head or 'unknown'}\n"
    )
    # Before any probe runs: install the interrupt guard. Restore only touches WORK_ENGINE.
    install_signal_handlers()
    verdicts: list[Verdict] = []
    halted: str | None = None
    try:
        for guarantee in selected:
            verdict = falsify(guarantee)
            verdicts.append(verdict)
            guards = ", ".join(
                f"{name}={label}" for name, label in verdict.guard_labels.items()
            )
            line = f"  {verdict.status:<12} {verdict.guarantee:<40} {guards or verdict.detail}"
            print(line)
            if verdict.guard_labels and verdict.detail:
                print(f"{'':<15}{verdict.detail}")
    except RestoreIntegrityError as exc:
        halted = str(exc)
    finally:
        if PENDING_BACKUPS:
            leftovers = restore(PENDING_BACKUPS)
            if leftovers:
                names = ", ".join(str(file) for file in leftovers)
                print(
                    f"FATAL: the disposable copy may still be mutated; could not restore: {names}",
                    file=sys.stderr,
                )
        after = _tree_digest(LIVE_ENGINE)
        if after != live_digest:
            print(
                "FATAL: live engine tree changed during falsification; isolation failed",
                file=sys.stderr,
            )
            halted = halted or "live engine digest changed"
        if workspace is not None:
            shutil.rmtree(workspace, ignore_errors=True)

    if halted:
        print(f"\nRUN HALTED — HARNESS INTEGRITY LOST: {halted}", file=sys.stderr)
        print(
            "Falsification stopped: a verdict produced over a known-mutated tree is "
            "unsound, so this run reports neither one. Inspect the engine tree before "
            "running again.",
            file=sys.stderr,
        )
        return 3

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
