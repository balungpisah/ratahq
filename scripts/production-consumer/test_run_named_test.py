#!/usr/bin/env python3
"""Black-box regressions for exact named Rust-test admission."""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


SCRIPT = Path(__file__).with_name("run-named-test.sh")
NAME = "journey::selected"
SUMMARY = "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.01s\n"


class NamedTestGateTests(unittest.TestCase):
    def run_gate(self, output: str, status: int = 0) -> subprocess.CompletedProcess[str]:
        with tempfile.TemporaryDirectory(prefix="ratahq-named-gate-test-") as directory:
            root = Path(directory)
            fixture = root / "output.txt"
            fixture.write_text(output, encoding="utf-8")
            args = root / "args.json"
            cargo = root / "cargo"
            cargo.write_text(
                "#!/usr/bin/env python3\n"
                "import json, os, pathlib, sys\n"
                "pathlib.Path(os.environ['RATAHQ_FAKE_CARGO_ARGS']).write_text(json.dumps(sys.argv[1:]))\n"
                "sys.stdout.write(pathlib.Path(os.environ['RATAHQ_FAKE_CARGO_OUTPUT']).read_text())\n"
                "raise SystemExit(int(os.environ['RATAHQ_FAKE_CARGO_STATUS']))\n",
                encoding="utf-8",
            )
            cargo.chmod(0o755)
            environment = os.environ.copy()
            environment.update(
                PATH=f"{root}{os.pathsep}{environment['PATH']}",
                RATAHQ_FAKE_CARGO_OUTPUT=str(fixture),
                RATAHQ_FAKE_CARGO_ARGS=str(args),
                RATAHQ_FAKE_CARGO_STATUS=str(status),
            )
            completed = subprocess.run(
                ["bash", str(SCRIPT), "ratahq-api", "test", "process", NAME],
                env=environment,
                text=True,
                capture_output=True,
                check=False,
                timeout=15,
            )
            invoked = json.loads(args.read_text(encoding="utf-8"))
            self.assertEqual(invoked[:6], ["test", "--locked", "-p", "ratahq-api", "--test", "process"])
            self.assertEqual(invoked[6:9], [NAME, "--", "--exact"])
            self.assertIn("--nocapture", invoked)
            self.assertIn("--test-threads=1", invoked)
            return completed

    def test_accepts_complete_success_line(self) -> None:
        result = self.run_gate(f"running 1 test\ntest {NAME} ... ok\n\n{SUMMARY}")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_accepts_serial_success_with_uncaptured_process_logs(self) -> None:
        result = self.run_gate(
            f'running 1 test\ntest {NAME} ... {{"event":"startup-begin"}}\n'
            '{"event":"http-request","status":200}\n'
            f'{{"event":"shutdown-complete"}}\nok\n\n{SUMMARY}'
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn(f"PRODUCTION_CONSUMER_NAMED_TEST_OK: {NAME}", result.stdout)

    def test_refuses_zero_tests(self) -> None:
        result = self.run_gate("test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out;\n")
        self.assertNotEqual(result.returncode, 0)

    def test_refuses_wrong_or_prefixed_test_name(self) -> None:
        for name in ("other", NAME + "_extra"):
            with self.subTest(name=name):
                result = self.run_gate(f"test {name} ... ok\n\n{SUMMARY}")
                self.assertNotEqual(result.returncode, 0)

    def test_refuses_absent_test_name_despite_passing_summary(self) -> None:
        self.assertNotEqual(self.run_gate(SUMMARY).returncode, 0)

    def test_refuses_ignored_failed_or_multiple_tests(self) -> None:
        for summary in (
            "test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 4 filtered out;\n",
            "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 4 filtered out;\n",
            "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out;\n",
        ):
            with self.subTest(summary=summary):
                result = self.run_gate(f"test {NAME} ... ok\n\n{summary}")
                self.assertNotEqual(result.returncode, 0)

    def test_preserves_cargo_failure_despite_passing_output(self) -> None:
        result = self.run_gate(f"test {NAME} ... ok\n\n{SUMMARY}", status=7)
        self.assertEqual(result.returncode, 7)


if __name__ == "__main__":
    unittest.main()
