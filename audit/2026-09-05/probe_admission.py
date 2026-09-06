"""Read-only counterexamples to the admission packet verifier; no real evidence."""
import contextlib
import copy
import io
import json
import runpy
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[2]
sys.argv = ["check_evidence_packet.py", "--self-test"]
module = runpy.run_path(str(root / "scripts/production-admission/check_evidence_packet.py"))
base = json.loads((root / "operations/production-admission/evidence.json").read_text())
accepted_cases: list[str] = []
refused_cases: list[str] = []
for case in ("expired fabricated evidence", "caller removes required controls"):
    packet = copy.deepcopy(base)
    packet["admission_status"] = "ADMITTED"
    packet["candidate"] = {
        "source_commit": "0" * 40,
        "image_digest": "sha256:" + "0" * 64,
        "environment": "invented-environment",
        "external_decision_receipt": "invented-receipt",
    }
    for index, control in enumerate(packet["controls"]):
        if case == "caller removes required controls":
            control["release_required"] = index == 0
        if control.get("release_required"):
            control["status"] = "verified"
            control["evidence"] = {
                "artifact_sha256": "0" * 64,
                "observed_at": "2000-01-01T00:00:00Z",
                "expires_at": "2000-01-02T00:00:00Z",
                "environment": "unrelated-environment",
                "issuer": "self",
                "immutable_uri": "does-not-exist",
                "verification": "trust me",
            }
    # Each counterexample runs independently: a refusal of the first must not hide the second.
    captured = io.StringIO()
    accepted = False
    try:
        with contextlib.redirect_stdout(captured):
            module["validate"](packet)
        accepted = True
    except SystemExit as error:
        if error.code in (0, None):
            accepted = True
    except Exception:  # noqa: BLE001 - any typed refusal is the expected outcome
        accepted = False
    if "ADMITTED" in captured.getvalue().replace("NOT_ADMITTED", ""):
        print(f"COUNTEREXAMPLE ACCEPTED: {case} (ADMITTED literal printed)")
        accepted = True
    if accepted:
        print(f"COUNTEREXAMPLE ACCEPTED: {case}")
        accepted_cases.append(case)
    else:
        refused_cases.append(case)
print(f"PROBE_COUNTEREXAMPLES refused={len(refused_cases)} accepted={len(accepted_cases)}")
# Preserved contract: exit 1 when every counterexample is refused, 0 only if one was accepted.
sys.exit(0 if accepted_cases else 1)
