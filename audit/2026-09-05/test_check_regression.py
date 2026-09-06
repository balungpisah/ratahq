"""Check the audit helper's fail-closed output handling without running app code."""
import contextlib
import io
from pathlib import Path
import runpy
import subprocess
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).with_name("check_regression.py")


class RegressionRunnerTests(unittest.TestCase):
    def invoke(self, output, status=0):
        result = subprocess.CompletedProcess([], status, stdout=output)
        captured = io.StringIO()
        with patch("sys.argv", [str(SCRIPT), "engine", "ratahq-engine", "MATH-01"]), \
                patch("subprocess.run", return_value=result), contextlib.redirect_stdout(captured):
            runpy.run_path(str(SCRIPT), run_name="__main__")
        return captured.getvalue()

    def test_valid_execution(self):
        output = "test tests::remediation_math_01 ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored;"
        self.assertIn("REGRESSION_PASSED: MATH-01: 1 executed", self.invoke(output))

    def test_nocapture_output_between_test_name_and_result(self):
        output = "test tests::remediation_math_01 ... diagnostic\nok\ntest result: ok. 1 passed; 0 failed; 0 ignored;"
        self.assertIn("REGRESSION_PASSED", self.invoke(output))

    def test_zero_executed_is_refused(self):
        with self.assertRaises(SystemExit):
            self.invoke("test result: ok. 0 passed; 0 failed; 0 ignored;")

    def test_ignored_is_refused_even_with_a_pass(self):
        output = "test remediation_math_01 ... ok\ntest result: ok. 1 passed; 0 failed; 1 ignored;"
        with self.assertRaises(SystemExit):
            self.invoke(output)

    def test_failed_process_is_refused_even_with_successful_summary(self):
        output = "test remediation_math_01 ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored;"
        with self.assertRaises(SystemExit):
            self.invoke(output, 101)

    def test_failed_test_summary_is_refused(self):
        output = "test remediation_math_01 ... ok\ntest result: FAILED. 1 passed; 1 failed; 0 ignored;"
        with self.assertRaises(SystemExit):
            self.invoke(output)

    def test_unrelated_test_is_refused(self):
        output = "test unrelated ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored;"
        with self.assertRaises(SystemExit):
            self.invoke(output)


if __name__ == "__main__":
    unittest.main()
