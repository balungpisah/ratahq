#!/usr/bin/env python3
"""Regressions for the check that Verification really falsifies the security guards."""

import unittest

from _gate_common import repo_root
from check_gate_wiring import FALSIFICATION_COMMAND, falsification_errors

WORKFLOW = (repo_root() / ".github/workflows/verification.yml").read_text(encoding="utf-8")
RUN = f"        run: {FALSIFICATION_COMMAND}\n"
JOB = "  readiness:\n"


class FalsificationWiringTests(unittest.TestCase):
    def test_the_real_workflow_passes(self):
        self.assertEqual(falsification_errors(WORKFLOW), [])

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


if __name__ == "__main__":
    unittest.main()
