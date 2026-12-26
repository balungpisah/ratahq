#!/usr/bin/env python3
"""Regressions for the check that Verification really falsifies the security guards."""

import unittest

from _gate_common import repo_root
from check_gate_wiring import (
    FALSIFICATION_COMMAND,
    dependent_job_fail_closed_errors,
    falsification_errors,
)

WORKFLOW = (repo_root() / ".github/workflows/verification.yml").read_text(encoding="utf-8")
RUN = f"        run: {FALSIFICATION_COMMAND}\n"
JOB = "  readiness:\n"


class FalsificationWiringTests(unittest.TestCase):
    def test_the_real_workflow_passes(self):
        self.assertEqual(falsification_errors(WORKFLOW), [])
        self.assertEqual(dependent_job_fail_closed_errors(WORKFLOW), [])

    def test_a_missing_partial_or_skippable_run_is_refused(self):
        self.assertEqual((WORKFLOW.count(RUN), WORKFLOW.count(JOB)), (1, 1))
        for name, old, new in (
            ("no step", RUN, "        run: true\n"),
            ("commented step", RUN, "        # run: " + FALSIFICATION_COMMAND + "\n"),
            ("listing only", RUN, RUN.replace("\n", " --list\n")),
            ("some guarantees", RUN, RUN.replace("\n", " head-freshness\n")),
            ("ignored exit status", RUN, RUN.replace("\n", " || true\n")),
            ("step condition", RUN, RUN + "        if: github.event_name == 'push'\n"),
            ("condition first", RUN, "        if: false\n" + RUN),
            ("ignored step failure", RUN, RUN + "        continue-on-error: true\n"),
            ("job condition", JOB, JOB + "    if: github.event_name == 'push'\n"),
            ("ignored job failure", JOB, JOB + "    continue-on-error: true\n"),
            ("job dependency", JOB, JOB + "    needs: coverage\n"),
            ("step in another job", JOB, "  readiness:\n    runs-on: ubuntu-24.04\n  other:\n"),
            ("no job", JOB, "  other:\n"),
        ):
            with self.subTest(name):
                self.assertTrue(falsification_errors(WORKFLOW.replace(old, new)))

    def test_dependent_required_jobs_must_fail_closed(self):
        static_if = "    if: ${{ !cancelled() }}\n"
        cov_if = (
            "    if: ${{ !cancelled() && (github.event_name != 'pull_request' "
            "|| needs.changes.result != 'success' || needs.changes.outputs.coverage != 'false') }}\n"
        )
        rust_step_if = (
            "        if: ${{ github.event_name != 'pull_request' "
            "|| needs.changes.result != 'success' || needs.changes.outputs.rust_static != 'false' }}\n"
        )
        self.assertEqual(WORKFLOW.count(static_if), 1)
        self.assertEqual(WORKFLOW.count(cov_if), 1)
        self.assertGreaterEqual(WORKFLOW.count(rust_step_if), 1)
        for name, old, new in (
            ("static job missing if (implicit success)", static_if, ""),
            ("filtered job missing !cancelled()", cov_if, "    if: ${{ github.event_name != 'pull_request' || needs.changes.result != 'success' || needs.changes.outputs.coverage != 'false' }}\n"),
            ("filtered job missing upstream result guard", cov_if, "    if: ${{ !cancelled() && (github.event_name != 'pull_request' || needs.changes.outputs.coverage != 'false') }}\n"),
            ("filtered job fails open on empty output (== true)", cov_if, "    if: ${{ !cancelled() && (github.event_name != 'pull_request' || needs.changes.result != 'success' || needs.changes.outputs.coverage == 'true') }}\n"),
            ("step missing upstream result guard", rust_step_if, "        if: ${{ github.event_name != 'pull_request' || needs.changes.outputs.rust_static != 'false' }}\n"),
            ("step fails open on empty output (== true)", rust_step_if, "        if: ${{ github.event_name != 'pull_request' || needs.changes.result != 'success' || needs.changes.outputs.rust_static == 'true' }}\n"),
        ):
            with self.subTest(name):
                self.assertTrue(dependent_job_fail_closed_errors(WORKFLOW.replace(old, new, 1)))


if __name__ == "__main__":
    unittest.main()
