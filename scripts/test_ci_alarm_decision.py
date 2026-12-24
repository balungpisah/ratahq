#!/usr/bin/env python3
"""Cases for the alarm on cancelled Verification runs. `gh` is replaced; nothing reaches GitHub."""

import contextlib
import io
import json
import os
import subprocess
import unittest
from unittest import mock

import ci_alarm_decision
from _gate_common import repo_root


def run(number, status="completed", conclusion="success", **changes):
    return {
        "run_number": number, "status": status, "conclusion": conclusion,
        "workflow_id": 7, "head_branch": "main", "event": "push", **changes,
    }


CANCELLED = run(10, conclusion="cancelled")


class DecisionTests(unittest.TestCase):
    def decide(self, output="", error=None):
        def gh(command, **_):
            if error:
                raise error
            return subprocess.CompletedProcess(command, 0, output, "")

        environment = {"GITHUB_REPOSITORY": "o/r", "WORKFLOW_ID": "7", "RUN_NUMBER": "10"}
        printed = io.StringIO()
        with (
            mock.patch.dict(os.environ, environment),
            mock.patch.object(ci_alarm_decision.subprocess, "run", gh),
            contextlib.redirect_stdout(printed),
            contextlib.redirect_stderr(io.StringIO()),
        ):
            self.assertEqual(ci_alarm_decision.main(), 0)
        return printed.getvalue()

    def test_only_a_newer_run_of_this_workflow_for_main_silences_the_alarm(self):
        for name, others, expected in (
            ("passed", [run(11)], "false"),
            ("waiting", [run(11, "queued", None)], "false"),
            ("running", [run(11, "in_progress", None)], "false"),
            ("cancelled, which decides for itself", [run(11, conclusion="cancelled")], "false"),
            ("started by hand", [run(11, event="workflow_dispatch")], "false"),
            ("no newer run", [], "true"),
            ("older run only", [run(9)], "true"),
            ("another workflow", [run(11, workflow_id=8)], "true"),
            ("another branch", [run(11, head_branch="feature")], "true"),
            ("a fork's main", [run(11, event="pull_request")], "true"),
        ):
            with self.subTest(name):
                output = json.dumps({"workflow_runs": [*others, CANCELLED]})
                self.assertEqual(self.decide(output), f"raise={expected}\n")

    def test_a_failed_lookup_raises_the_alarm(self):
        for error in (
            subprocess.CalledProcessError(1, "gh"),
            subprocess.TimeoutExpired("gh", 60),
            FileNotFoundError("gh"),
        ):
            self.assertEqual(self.decide(error=error), "raise=true\n")
        for output in ("", "[]", "{}", '{"workflow_runs": [{}]}'):
            self.assertEqual(self.decide(output), "raise=true\n")


class WorkflowTests(unittest.TestCase):
    def test_the_alarm_runs_only_trusted_code_without_credentials(self):
        text = (repo_root() / ".github/workflows/ci-alarm.yml").read_text(encoding="utf-8")
        self.assertEqual(text.count("uses:"), 1)
        self.assertEqual(text.count("ref: ${{ github.sha }}"), 1)
        self.assertEqual(text.count("persist-credentials: false"), 1)
        self.assertNotIn("workflow_run.head_sha", text)
        self.assertIn("steps.decide.outputs.raise != 'false'", text)


if __name__ == "__main__":
    unittest.main()
