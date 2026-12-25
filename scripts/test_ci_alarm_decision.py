#!/usr/bin/env python3
"""Cases for the CI alarm decision script, failure message formatting, and overdue jq logic.

`gh` and `curl` are replaced or never called; nothing reaches GitHub or Telegram.
"""

from __future__ import annotations

import contextlib
import datetime
import io
import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import ci_alarm_decision
from _gate_common import repo_root


def run(number, status="completed", conclusion="success", **changes):
    return {
        "run_number": number,
        "run_attempt": 1,
        "status": status,
        "conclusion": conclusion,
        "workflow_id": 7,
        "head_branch": "main",
        "event": "push",
        **changes,
    }


CANCELLED = run(10, conclusion="cancelled")
CANCELLED_RELEASE_TAG = run(
    10,
    conclusion="cancelled",
    workflow_id=9,
    head_branch="v1.2.3",
    event="push",
)
CANCELLED_RELEASE_MAIN = run(
    10,
    conclusion="cancelled",
    workflow_id=9,
    head_branch="main",
    event="workflow_dispatch",
)


def extract_ci_alarm_jq_filters() -> tuple[str, str]:
    """Extract the two jq programs verbatim from .github/workflows/ci-alarm.yml."""
    text = (repo_root() / ".github/workflows/ci-alarm.yml").read_text(encoding="utf-8")
    stuck_match = re.search(
        r'stuck=\$\(jq -c --arg repo "\$GITHUB_REPOSITORY" \'\n(.*?)\' <<<"\$runs"\)',
        text,
        re.DOTALL,
    )
    lines_match = re.search(
        r'lines=\$\(jq -r \'\n(.*?)\' <<<"\$stuck"\)',
        text,
        re.DOTALL,
    )
    assert stuck_match is not None, "could not find overdue stuck jq filter in ci-alarm.yml"
    assert lines_match is not None, "could not find overdue lines jq filter in ci-alarm.yml"
    return stuck_match.group(1), lines_match.group(1)


def extract_failure_step_script() -> str:
    """Extract the Send the failure to Telegram run block from .github/workflows/ci-alarm.yml."""
    lines = (repo_root() / ".github/workflows/ci-alarm.yml").read_text(encoding="utf-8").splitlines()
    start = None
    for index, line in enumerate(lines):
        if line.strip() == "- name: Send the failure to Telegram":
            start = index
            break
    assert start is not None, "could not find Send the failure to Telegram step"
    run_line = None
    for index in range(start + 1, len(lines)):
        if lines[index] == "        run: |":
            run_line = index
            break
    assert run_line is not None, "could not find Send the failure to Telegram run block"
    body: list[str] = []
    for line in lines[run_line + 1 :]:
        if line == "":
            body.append("")
        elif line.startswith("          "):
            body.append(line[10:])
        else:
            break
    return "\n".join(body).rstrip("\n") + "\n"


def iso_ago(now: datetime.datetime, *, minutes: int) -> str:
    ts = now - datetime.timedelta(minutes=minutes)
    return ts.strftime("%Y-%m-%dT%H:%M:%SZ")


class DecisionTests(unittest.TestCase):
    def decide(
        self,
        output="",
        error=None,
        *,
        workflow_id="7",
        run_number="10",
        run_attempt="1",
        head_branch="main",
        omit_head_branch=False,
    ):
        commands: list[list[str]] = []

        def gh(command, **_):
            commands.append(list(command))
            if error:
                raise error
            return subprocess.CompletedProcess(command, 0, output, "")

        environment = {
            "GITHUB_REPOSITORY": "o/r",
            "WORKFLOW_ID": workflow_id,
            "RUN_NUMBER": run_number,
            "RUN_ATTEMPT": run_attempt,
        }
        if not omit_head_branch:
            environment["HEAD_BRANCH"] = head_branch
        printed = io.StringIO()
        with (
            mock.patch.dict(os.environ, environment, clear=False),
            mock.patch.object(ci_alarm_decision.subprocess, "run", gh),
            contextlib.redirect_stdout(printed),
            contextlib.redirect_stderr(io.StringIO()),
        ):
            if omit_head_branch:
                os.environ.pop("HEAD_BRANCH", None)
            self.assertEqual(ci_alarm_decision.main(), 0)
        return printed.getvalue(), commands

    def test_only_a_newer_run_of_this_workflow_for_main_silences_the_alarm(self):
        for name, others, expected in (
            ("passed", [run(11)], "false"),
            ("waiting", [run(11, "queued", None)], "false"),
            ("running", [run(11, "in_progress", None)], "false"),
            ("cancelled, which decides for itself", [run(11, conclusion="cancelled")], "false"),
            ("started by hand", [run(11, event="workflow_dispatch")], "false"),
            ("re-run of the same run number", [run(10, run_attempt=2)], "false"),
            ("no newer run", [], "true"),
            ("older run only", [run(9)], "true"),
            ("same attempt only", [run(10, run_attempt=1)], "true"),
            ("another workflow", [run(11, workflow_id=8)], "true"),
            ("another branch", [run(11, head_branch="feature")], "true"),
            ("a fork's main", [run(11, event="pull_request")], "true"),
        ):
            with self.subTest(name):
                output = json.dumps({"workflow_runs": [*others, CANCELLED]})
                result, commands = self.decide(output)
                self.assertEqual(result, f"raise={expected}\n")
                self.assertEqual(
                    commands,
                    [["gh", "api", "/repos/o/r/actions/workflows/7/runs?branch=main&per_page=100"]],
                )

    def test_cancelled_release_run_on_tag_checks_matching_tag_without_branch_main_filter(self):
        for name, others, expected in (
            (
                "newer run for same tag",
                [run(11, workflow_id=9, head_branch="v1.2.3", event="push")],
                "false",
            ),
            (
                "re-run attempt for same tag",
                [run(10, run_attempt=2, workflow_id=9, head_branch="v1.2.3", event="push")],
                "false",
            ),
            (
                "newer run for different tag",
                [run(11, workflow_id=9, head_branch="v1.2.4", event="push")],
                "true",
            ),
            (
                "newer manual release on main does not replace cancelled tag",
                [run(11, workflow_id=9, head_branch="main", event="workflow_dispatch")],
                "true",
            ),
            (
                "newer Verification run on same tag does not replace Release image",
                [run(11, workflow_id=7, head_branch="v1.2.3", event="push")],
                "true",
            ),
            ("no newer run", [], "true"),
            (
                "older run for same tag",
                [run(9, workflow_id=9, head_branch="v1.2.3", event="push")],
                "true",
            ),
        ):
            with self.subTest(name):
                output = json.dumps({"workflow_runs": [*others, CANCELLED_RELEASE_TAG]})
                result, commands = self.decide(
                    output, workflow_id="9", run_number="10", head_branch="v1.2.3"
                )
                self.assertEqual(result, f"raise={expected}\n")
                self.assertEqual(
                    commands,
                    [["gh", "api", "/repos/o/r/actions/workflows/9/runs?per_page=100"]],
                )

    def test_cancelled_release_run_on_main(self):
        for name, others, expected in (
            (
                "newer release run on main",
                [run(11, workflow_id=9, head_branch="main", event="workflow_dispatch")],
                "false",
            ),
            (
                "newer release run on a tag does not replace main",
                [run(11, workflow_id=9, head_branch="v1.2.3", event="push")],
                "true",
            ),
            (
                "re-run attempt on main",
                [run(10, run_attempt=2, workflow_id=9, head_branch="main", event="workflow_dispatch")],
                "false",
            ),
        ):
            with self.subTest(name):
                output = json.dumps({"workflow_runs": [*others, CANCELLED_RELEASE_MAIN]})
                result, commands = self.decide(
                    output, workflow_id="9", run_number="10", head_branch="main"
                )
                self.assertEqual(result, f"raise={expected}\n")
                self.assertEqual(
                    commands,
                    [["gh", "api", "/repos/o/r/actions/workflows/9/runs?branch=main&per_page=100"]],
                )

    def test_empty_or_missing_head_branch_raises_the_alarm(self):
        output = json.dumps({"workflow_runs": [run(11, head_branch="")]})
        result, commands = self.decide(output, head_branch="")
        self.assertEqual(result, "raise=true\n")
        self.assertEqual(commands, [])

        result_missing, _ = self.decide(output, omit_head_branch=True)
        self.assertEqual(result_missing, "raise=true\n")

    def test_a_failed_lookup_raises_the_alarm(self):
        for error in (
            subprocess.CalledProcessError(1, "gh"),
            subprocess.TimeoutExpired("gh", 60),
            FileNotFoundError("gh"),
        ):
            result, _ = self.decide(error=error)
            self.assertEqual(result, "raise=true\n")
        for output in ("", "[]", "{}", '{"workflow_runs": [{}]}'):
            result, _ = self.decide(output)
            self.assertEqual(result, "raise=true\n")


class WorkflowTests(unittest.TestCase):
    def test_the_alarm_runs_only_trusted_code_without_credentials(self):
        text = (repo_root() / ".github/workflows/ci-alarm.yml").read_text(encoding="utf-8")
        self.assertEqual(text.count("uses:"), 1)
        self.assertEqual(text.count("ref: ${{ github.sha }}"), 1)
        self.assertEqual(text.count("persist-credentials: false"), 1)
        self.assertNotIn("workflow_run.head_sha", text)
        self.assertIn("steps.decide.outputs.raise != 'false'", text)
        self.assertIn('workflows: ["Verification", "Release image"]', text)

    def test_failure_message_names_workflow_and_omits_fork_title_and_branch(self):
        script = extract_failure_step_script()
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            capture = tmp_path / "curl-args.txt"
            fake_curl = tmp_path / "curl"
            fake_curl.write_text(
                f"#!/usr/bin/env bash\nprintf '%s\\0' \"$@\" > {capture}\n",
                encoding="utf-8",
            )
            fake_curl.chmod(0o755)

            def run_step(env_extra: dict[str, str]) -> str:
                capture.unlink(missing_ok=True)
                env = {
                    "PATH": f"{tmp_path}:{os.environ['PATH']}",
                    "BOT": "test-bot-token",
                    "CHAT": "12345",
                    **env_extra,
                }
                completed = subprocess.run(
                    ["bash", "-euo", "pipefail", "-c", script],
                    env=env,
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertIn("CI_ALARM_SENT:", completed.stdout)
                args = capture.read_text(encoding="utf-8").split("\0")
                text_args = [a for a in args if a.startswith("text=")]
                self.assertEqual(len(text_args), 1)
                return text_args[0].removeprefix("text=")

            same_repo_verification = run_step(
                {
                    "WORKFLOW": "Verification",
                    "CONCLUSION": "failure",
                    "TITLE": "Harden release workflows",
                    "URL": "https://github.com/o/r/actions/runs/101",
                    "BRANCH": "main",
                    "HEAD_REPO": "o/r",
                    "BASE_REPO": "o/r",
                }
            )
            self.assertIn("Verification failure on main", same_repo_verification)
            self.assertIn("Harden release workflows", same_repo_verification)
            self.assertIn("https://github.com/o/r/actions/runs/101", same_repo_verification)

            same_repo_release = run_step(
                {
                    "WORKFLOW": "Release image",
                    "CONCLUSION": "timed_out",
                    "TITLE": "v1.2.3",
                    "URL": "https://github.com/o/r/actions/runs/102",
                    "BRANCH": "v1.2.3",
                    "HEAD_REPO": "o/r",
                    "BASE_REPO": "o/r",
                }
            )
            self.assertIn("Release image timed_out on v1.2.3", same_repo_release)
            self.assertIn("https://github.com/o/r/actions/runs/102", same_repo_release)

            fork_run = run_step(
                {
                    "WORKFLOW": "Verification",
                    "CONCLUSION": "failure",
                    "TITLE": "ATTACKER_TITLE_PAYLOAD",
                    "URL": "https://github.com/o/r/actions/runs/103",
                    "BRANCH": "attacker-branch-name",
                    "HEAD_REPO": "attacker/r",
                    "BASE_REPO": "o/r",
                }
            )
            self.assertIn("Verification failure (fork)", fork_run)
            self.assertIn("https://github.com/o/r/actions/runs/103", fork_run)
            self.assertNotIn("ATTACKER_TITLE_PAYLOAD", fork_run)
            self.assertNotIn("attacker-branch-name", fork_run)

            deleted_fork_run = run_step(
                {
                    "WORKFLOW": "Verification",
                    "CONCLUSION": "failure",
                    "TITLE": "DELETED_FORK_TITLE",
                    "URL": "https://github.com/o/r/actions/runs/104",
                    "BRANCH": "deleted-fork-branch",
                    "HEAD_REPO": "",
                    "BASE_REPO": "o/r",
                }
            )
            self.assertIn("Verification failure (fork)", deleted_fork_run)
            self.assertNotIn("DELETED_FORK_TITLE", deleted_fork_run)
            self.assertNotIn("deleted-fork-branch", deleted_fork_run)

    def test_overdue_jq_filters_handle_release_waiting_limits_and_forks(self):
        stuck_filter, lines_filter = extract_ci_alarm_jq_filters()
        now = datetime.datetime.now(datetime.timezone.utc)

        def sample_run(
            *,
            name: str,
            status: str,
            minutes_ago: int,
            url: str,
            title: str,
            branch: str,
            head_repo: str | None = "o/r",
            base_repo: str = "o/r",
            started_is_null: bool = False,
        ) -> dict:
            ts = iso_ago(now, minutes=minutes_ago)
            return {
                "name": name,
                "status": status,
                "created_at": ts,
                "run_started_at": None if started_is_null else ts,
                "display_title": title,
                "head_branch": branch,
                "html_url": url,
                "head_repository": None if head_repo is None else {"full_name": head_repo},
                "repository": {"full_name": base_repo},
            }

        payload = {
            "workflow_runs": [
                # Overdue Verification queued (using created_at fallback when run_started_at is null)
                sample_run(
                    name="Verification",
                    status="queued",
                    minutes_ago=25,
                    url="https://github.com/o/r/actions/runs/1",
                    title="Queued verification",
                    branch="main",
                    started_is_null=True,
                ),
                # Fresh Verification queued (must NOT alert)
                sample_run(
                    name="Verification",
                    status="queued",
                    minutes_ago=10,
                    url="https://github.com/o/r/actions/runs/2",
                    title="Fresh queued verification",
                    branch="main",
                ),
                # Overdue Release image in_progress (> 105m; timeout-minutes is 90)
                sample_run(
                    name="Release image",
                    status="in_progress",
                    minutes_ago=110,
                    url="https://github.com/o/r/actions/runs/3",
                    title="Release v1.2.3",
                    branch="v1.2.3",
                ),
                # Release image in_progress within limit (95m <= 105m; must NOT alert)
                sample_run(
                    name="Release image",
                    status="in_progress",
                    minutes_ago=95,
                    url="https://github.com/o/r/actions/runs/4",
                    title="Release v1.2.4",
                    branch="v1.2.4",
                ),
                # Release image waiting for release environment approval (must NEVER alert)
                sample_run(
                    name="Release image",
                    status="waiting",
                    minutes_ago=300,
                    url="https://github.com/o/r/actions/runs/5",
                    title="Awaiting release approval",
                    branch="v1.2.5",
                ),
                # Release image queued overdue (> 20m)
                sample_run(
                    name="Release image",
                    status="queued",
                    minutes_ago=25,
                    url="https://github.com/o/r/actions/runs/6",
                    title="Queued release",
                    branch="main",
                ),
                # Overdue Verification from a fork (must omit BOTH title and branch)
                sample_run(
                    name="Verification",
                    status="queued",
                    minutes_ago=30,
                    url="https://github.com/o/r/actions/runs/7",
                    title="SPOOFED_FORK_TITLE",
                    branch="spoofed-fork-branch",
                    head_repo="attacker/r",
                ),
                # Overdue Verification from a deleted fork (head_repository is null)
                sample_run(
                    name="Verification",
                    status="in_progress",
                    minutes_ago=120,
                    url="https://github.com/o/r/actions/runs/8",
                    title="DELETED_FORK_TITLE",
                    branch="deleted-fork-branch",
                    head_repo=None,
                ),
                # Unwatched workflow (must NOT alert)
                sample_run(
                    name="CI alarm",
                    status="in_progress",
                    minutes_ago=200,
                    url="https://github.com/o/r/actions/runs/9",
                    title="Self run",
                    branch="main",
                ),
                # Completed run (must NOT alert)
                sample_run(
                    name="Release image",
                    status="completed",
                    minutes_ago=200,
                    url="https://github.com/o/r/actions/runs/10",
                    title="Done release",
                    branch="v1.2.0",
                ),
            ]
        }

        stuck_proc = subprocess.run(
            ["jq", "-c", "--arg", "repo", "o/r", stuck_filter],
            input=json.dumps(payload),
            capture_output=True,
            text=True,
            check=True,
        )
        stuck = json.loads(stuck_proc.stdout)
        urls = [item["url"] for item in stuck]
        self.assertEqual(
            urls,
            [
                "https://github.com/o/r/actions/runs/1",
                "https://github.com/o/r/actions/runs/3",
                "https://github.com/o/r/actions/runs/6",
                "https://github.com/o/r/actions/runs/7",
                "https://github.com/o/r/actions/runs/8",
            ],
        )

        by_url = {item["url"]: item for item in stuck}
        self.assertEqual(by_url["https://github.com/o/r/actions/runs/1"]["workflow"], "Verification")
        self.assertEqual(by_url["https://github.com/o/r/actions/runs/3"]["workflow"], "Release image")
        self.assertEqual(by_url["https://github.com/o/r/actions/runs/3"]["branch"], "v1.2.3")
        self.assertFalse(by_url["https://github.com/o/r/actions/runs/3"]["fork"])

        for fork_url in (
            "https://github.com/o/r/actions/runs/7",
            "https://github.com/o/r/actions/runs/8",
        ):
            self.assertTrue(by_url[fork_url]["fork"])
            self.assertIsNone(by_url[fork_url]["branch"])
            self.assertIsNone(by_url[fork_url]["title"])

        lines_proc = subprocess.run(
            ["jq", "-r", lines_filter],
            input=stuck_proc.stdout,
            capture_output=True,
            text=True,
            check=True,
        )
        lines = lines_proc.stdout
        self.assertIn("- Verification queued ", lines)
        self.assertIn(" on main: Queued verification", lines)
        self.assertIn("- Release image in_progress ", lines)
        self.assertIn(" on v1.2.3: Release v1.2.3", lines)
        self.assertIn("- Release image queued ", lines)
        self.assertIn(" (fork)\n  https://github.com/o/r/actions/runs/7", lines)
        self.assertIn(" (fork)\n  https://github.com/o/r/actions/runs/8", lines)
        self.assertNotIn("SPOOFED_FORK_TITLE", lines)
        self.assertNotIn("spoofed-fork-branch", lines)
        self.assertNotIn("DELETED_FORK_TITLE", lines)
        self.assertNotIn("deleted-fork-branch", lines)
        self.assertNotIn("Awaiting release approval", lines)


if __name__ == "__main__":
    unittest.main()
