"""Prove that semantic workspace failures cannot be waived by test name."""
from __future__ import annotations

import io
import sys
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts"))
import check_contextual_passport_v2_phase4 as phase4

assert not hasattr(phase4, "ALLOWED_WORKSPACE_FAILURES"), "failure-name allowlist must not exist"


def semantic_failures() -> str:
    lines = []
    for name in phase4.REQUIRED_WORKSPACE_TESTS:
        lines.append(f"test {name} ... FAILED")
        lines.append("thread panicked: REAL SEMANTIC REGRESSION, database is connected")
    failed = len(phase4.REQUIRED_WORKSPACE_TESTS)
    lines.append(
        f"test result: FAILED. 0 passed; {failed} failed; 0 ignored; 0 measured; 0 filtered out"
    )
    return "\n".join(lines)


def fake_run(command, cwd, timeout=3600):
    if any(str(part).endswith("workspace-gate.sh") for part in command):
        return 101, semantic_failures()
    return 0, ""


phase4.COMMAND_TRACE.clear()
phase4._SERVICE_RESULT = None
phase4.run = fake_run
captured = io.StringIO()
with redirect_stdout(captured), redirect_stderr(captured):
    status = phase4.check_workspace()
    evaluated = phase4.evaluate_workspace_result(101, semantic_failures())

assert status != 0, "check_workspace accepted semantic failures"
assert evaluated != 0, "evaluate_workspace_result accepted semantic failures"
assert "CPV2_PHASE4_WORKSPACE_OK" not in captured.getvalue()
print("WORKSPACE_WAIVER_REFUSED")
print(
    f"COUNTEREXAMPLE REFUSED: {len(phase4.REQUIRED_WORKSPACE_TESTS)} named semantic failures do not pass"
)
