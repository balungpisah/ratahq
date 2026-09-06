"""T06 fail-closed and no-redundant-suite probes for Phase 4/5 workspace gates."""
from __future__ import annotations

import io
import sys
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts"))
import check_contextual_passport_v2_phase4 as phase4
import check_contextual_passport_v2_phase5 as phase5


def capture(fn):
    buf = io.StringIO()
    with redirect_stdout(buf), redirect_stderr(buf):
        status = fn()
    return status, buf.getvalue()


def workspace_ok_output(missing=None, ignored=False, skip=False, no_summary=False, no_sentinel=False):
    lines = []
    if skip:
        lines.append("skipped: RATAHQ_TEST_DATABASE_URL unset")
    for name in phase4.REQUIRED_WORKSPACE_TESTS:
        if name == missing:
            continue
        if ignored and name == phase4.REQUIRED_WORKSPACE_TESTS[0]:
            lines.append(f"test {name} ... ignored")
            continue
        lines.append(f"test {name} ... ok")
    executed = len(phase4.REQUIRED_WORKSPACE_TESTS) - (1 if missing else 0)
    ignored_count = 1 if ignored else 0
    passed = executed - ignored_count
    if not no_summary:
        lines.append(
            f"test result: ok. {passed} passed; 0 failed; {ignored_count} ignored; 0 measured; 0 filtered out"
        )
    if not no_sentinel:
        lines.append("PRODUCTION_CONSUMER_WORKSPACE_OK")
    return "\n".join(lines)


def require_refuse(label, fn):
    status, output = capture(fn)
    if status == 0 or "CPV2_PHASE4_WORKSPACE_OK" in output:
        raise SystemExit(f"T06_PROBE_FAILED: {label} was accepted")
    print(f"ok  refused {label}")


require_refuse(
    "missing required test",
    lambda: phase4.evaluate_workspace_result(0, workspace_ok_output(missing=phase4.REQUIRED_WORKSPACE_TESTS[0])),
)
require_refuse(
    "ignored test with successful process status",
    lambda: phase4.evaluate_workspace_result(0, workspace_ok_output(ignored=True)),
)
require_refuse(
    "missing database skip path",
    lambda: phase4.evaluate_workspace_result(0, workspace_ok_output(skip=True)),
)
require_refuse(
    "missing docker",
    lambda: phase4.evaluate_workspace_result(1, "PRODUCTION_CONSUMER_PROCESS_JOURNEY_REFUSED: docker is not installed"),
)
require_refuse(
    "unparseable counts",
    lambda: phase4.evaluate_workspace_result(0, workspace_ok_output(no_summary=True)),
)
require_refuse(
    "missing harness sentinel",
    lambda: phase4.evaluate_workspace_result(0, workspace_ok_output(no_sentinel=True)),
)

status, output = capture(lambda: phase4.evaluate_workspace_result(0, workspace_ok_output()))
if status != 0 or "CPV2_PHASE4_WORKSPACE_OK" not in output:
    raise SystemExit("T06_PROBE_FAILED: honest parsed workspace result was refused")
print("ok  parsed counts from a complete real-PostgreSQL shaped result")


def fake_phase4_run(command, cwd, timeout=3600):
    argv = tuple(str(part) for part in command)
    phase4.COMMAND_TRACE.append(argv)
    joined = " ".join(argv)
    if "ratahq-service" in joined and "--lib" in joined:
        names = phase4.SERVICE_TESTS
        body = "\n".join(f"test {name} ... ok" for name in names)
        body += f"\ntest result: ok. {len(names)} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n"
        return 0, body
    if joined.endswith("workspace-gate.sh") or "workspace-gate.sh" in joined:
        return 0, workspace_ok_output()
    if "test_all_gates.sh" in joined:
        return 0, "ALL_CURRENT_GATES_OK\n"
    if "check_contextual_passport_v2_phase3.py" in joined:
        return 0, "CPV2_PHASE3_BOUNDARY_OK\nCPV2_PHASE3_ALL_OK\n"
    if joined.startswith("git diff"):
        return 0, ""
    return 0, ""


def _run_phase4_aggregate() -> int:
    for names, sentinel in (
        (phase4.SERVICE_TESTS, "CPV2_PHASE4_SERVICE_OK"),
        (phase4.ARITHMETIC_TESTS, "CPV2_PHASE4_ARITHMETIC_OK"),
        (
            phase4.INVARIANT_TESTS + phase4.ATTACK_TESTS + phase4.OTHER_REQUIRED_TESTS,
            "CPV2_PHASE4_REFUSALS_OK",
        ),
    ):
        status = phase4.check_service(names, sentinel)
        if status != 0:
            return status
    status = phase4.check_workspace()
    if status != 0:
        return status
    return phase4.check_aggregate_regression()


phase4.COMMAND_TRACE.clear()
phase4._SERVICE_RESULT = None
phase4.run = fake_phase4_run
sequence_status, _sequence_out = capture(_run_phase4_aggregate)
duplicates = phase4.duplicate_commands()
if sequence_status != 0:
    raise SystemExit(f"T06_PROBE_FAILED: faked phase4 aggregate refused: {sequence_status}")
if duplicates:
    raise SystemExit(f"T06_PROBE_FAILED: identical suites reran: {duplicates}")
lib_runs = [
    command
    for command in phase4.COMMAND_TRACE
    if command[:5] == ("cargo", "test", "--locked", "-p", "ratahq-service")
]
workspace_runs = [command for command in phase4.COMMAND_TRACE if any("workspace-gate.sh" in part for part in command)]
if len(lib_runs) != 1 or len(workspace_runs) != 1:
    raise SystemExit(
        f"T06_PROBE_FAILED: expected one lib suite and one workspace harness, got {phase4.COMMAND_TRACE}"
    )
print("ok  phase4 aggregate executed each suite once")


def fake_phase5_run(command, cwd, timeout=3600):
    argv = tuple(str(part) for part in command)
    phase5.COMMAND_TRACE.append(argv)
    joined = " ".join(argv)
    if "ratahq-service" in joined and "--lib" in joined:
        names = phase5.SERVICE_TESTS
        body = "\n".join(f"test {name} ... ok" for name in names)
        body += f"\ntest result: ok. {len(names)} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n"
        return 0, body
    raise SystemExit(f"T06_PROBE_FAILED: phase5 subprocessed {joined}")


def _run_phase5_aggregate() -> int:
    for names, sentinel in (
        (phase5.SERVICE_TESTS, "CPV2_PHASE5_SERVICE_OK"),
        (phase5.FREEZE_TESTS, "CPV2_PHASE5_FREEZE_OK"),
        (phase5.BUDGET_TESTS, "CPV2_PHASE5_BUDGETS_OK"),
    ):
        status = phase5.check_service(names, sentinel)
        if status != 0:
            return status
    status = phase5.check_workspace()
    if status != 0:
        return status
    return phase5.check_production_invariants()


phase4.COMMAND_TRACE.clear()
phase4._SERVICE_RESULT = None
phase5.COMMAND_TRACE.clear()
phase5._SERVICE_RESULT = None
phase4.run = fake_phase4_run
phase5.run = fake_phase5_run
status, _phase5_out = capture(_run_phase5_aggregate)
recursive = [
    command
    for command in phase5.combined_trace()
    if any("check_contextual_passport_v2_phase4.py" in part for part in command)
    and any(part in {"--all", "--workspace", "--regression"} for part in command)
]
duplicates = phase4.duplicate_commands(phase5.combined_trace())
if status != 0:
    raise SystemExit("T06_PROBE_FAILED: faked phase5 aggregate refused")
if recursive:
    raise SystemExit(f"T06_PROBE_FAILED: phase5 recursively re-ran phase4: {recursive}")
if duplicates:
    raise SystemExit(f"T06_PROBE_FAILED: phase5 identical suites reran: {duplicates}")
print("ok  phase5 aggregate did not recursively rerun phase4 or identical suites")
print("T06_WORKSPACE_GATES_OK")
