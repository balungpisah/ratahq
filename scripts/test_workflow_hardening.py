#!/usr/bin/env python3
"""Regression checks for workflow hardening:

- No `${{ }}` expression interpolation inside any `run:` block across `.github/workflows/*.yml`.
- Exact-ref `cosign verify` certificate identity pattern in `operations/production-consumer-v1.md`
  and exact-ref verification in `.github/workflows/release-image.yml`.
- Digest-pinned `# syntax=` directive in `Dockerfile`.
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

from _gate_common import repo_root

REPO = repo_root()
WORKFLOWS_DIR = REPO / ".github" / "workflows"


def expressions_in_run_blocks(workflow_path: Path) -> list[tuple[int, str]]:
    """Find any `${{` inside single-line or block-scalar `run:` values."""
    offenders: list[tuple[int, str]] = []
    lines = workflow_path.read_text(encoding="utf-8").splitlines()
    in_run_block = False
    run_indent = 0
    for lineno, line in enumerate(lines, 1):
        stripped = line.lstrip(" ")
        indent = len(line) - len(stripped)
        if in_run_block:
            if stripped == "":
                continue
            if indent > run_indent:
                if "${{" in line:
                    offenders.append((lineno, line.strip()))
                continue
            in_run_block = False

        match = re.match(r"^(?:-\s+)?run:\s*(.*)$", stripped)
        if not match:
            continue
        value = match.group(1).strip()
        if re.match(r"^[|>][+-]?\d*(?:\s+#.*)?$", value):
            in_run_block = True
            run_indent = indent
        elif "${{" in value:
            offenders.append((lineno, line.strip()))
    return offenders


def extract_doc_cosign_regexp() -> str:
    text = (REPO / "operations/production-consumer-v1.md").read_text(encoding="utf-8")
    match = re.search(r"--certificate-identity-regexp '([^']+)'", text)
    assert match is not None, "could not find --certificate-identity-regexp in production-consumer-v1.md"
    return match.group(1)


class WorkflowHardeningTests(unittest.TestCase):
    def test_no_github_expressions_inside_run_blocks(self):
        workflows = sorted(WORKFLOWS_DIR.glob("*.yml"))
        self.assertGreaterEqual(len(workflows), 3)
        for workflow in workflows:
            with self.subTest(workflow=workflow.name):
                self.assertEqual(
                    expressions_in_run_blocks(workflow),
                    [],
                    f"found ${{{{ }}}} inside run: in {workflow.name}",
                )

    def test_cosign_identity_regexp_table(self):
        raw_pattern = extract_doc_cosign_regexp()
        self.assertTrue(raw_pattern.startswith("^https://github\\.com/"))
        self.assertTrue(raw_pattern.endswith("$"))
        self.assertIn(r"/\.github/workflows/release-image\.yml@", raw_pattern)

        pattern = re.compile(raw_pattern.replace("<owner>", "balungpisah"))
        base = "https://github.com/balungpisah/ratahq/.github/workflows/release-image.yml@"

        accepted = (
            ("main", base + "refs/heads/main"),
            ("v1.2.3", base + "refs/tags/v1.2.3"),
            ("v0.1.0", base + "refs/tags/v0.1.0"),
            ("v1.2.3-rc.1", base + "refs/tags/v1.2.3-rc.1"),
            ("v1.2.3-alpha.1.beta-2", base + "refs/tags/v1.2.3-alpha.1.beta-2"),
        )
        refused = (
            ("a branch", base + "refs/heads/feature"),
            ("v1", base + "refs/tags/v1"),
            ("v1.2", base + "refs/tags/v1.2"),
            ("leading zero", base + "refs/tags/v01.2.3"),
            ("empty prerelease", base + "refs/tags/v1.2.3-"),
            ("trailing dot prerelease", base + "refs/tags/v1.2.3-rc."),
            ("build metadata", base + "refs/tags/v1.2.3+build.1"),
            ("refs/heads/main-x", base + "refs/heads/main-x"),
            ("refs/pull/1/merge", base + "refs/pull/1/merge"),
            (
                "another repository owner",
                "https://github.com/other/ratahq/.github/workflows/release-image.yml@refs/heads/main",
            ),
            (
                "another repository name",
                "https://github.com/balungpisah/other/.github/workflows/release-image.yml@refs/heads/main",
            ),
            (
                "unescaped dot in host",
                "https://githubXcom/balungpisah/ratahq/.github/workflows/release-image.yml@refs/heads/main",
            ),
            (
                "unescaped dot in workflow filename",
                "https://github.com/balungpisah/ratahq/.github/workflows/release-imageXyml@refs/heads/main",
            ),
            ("unescaped dot in version", base + "refs/tags/v1X2X3"),
            ("trailing path after main", base + "refs/heads/main/extra"),
            ("trailing text after main", base + "refs/heads/main trailing"),
            ("trailing text after tag", base + "refs/tags/v1.2.3-rc.1 trailing"),
            ("newline trailing text", base + "refs/heads/main\nextra"),
        )

        for label, identity in accepted:
            with self.subTest(accepted=label):
                self.assertIsNotNone(pattern.fullmatch(identity), f"should accept {identity!r}")
                self.assertIsNotNone(pattern.search(identity), f"should match {identity!r}")

        for label, identity in refused:
            with self.subTest(refused=label):
                self.assertIsNone(pattern.fullmatch(identity), f"should refuse {identity!r}")
                self.assertIsNone(pattern.search(identity), f"should not match {identity!r}")

    def test_release_workflow_demands_exact_ref_of_this_run(self):
        text = (WORKFLOWS_DIR / "release-image.yml").read_text(encoding="utf-8")
        self.assertIn(
            '--certificate-identity "https://github.com/${RELEASE_REPO}/.github/workflows/release-image.yml@${RELEASE_REF}"',
            text,
        )
        self.assertNotIn("--certificate-identity-regexp", text)

        # The ref regex in release-image.yml must match the documented ref group.
        doc_pattern = extract_doc_cosign_regexp()
        ref_group = doc_pattern.split("@", 1)[1]
        expected_bash_ref = f"^{ref_group}"
        self.assertIn(expected_bash_ref, text)

    def test_dockerfile_syntax_is_digest_pinned(self):
        first_line = (REPO / "Dockerfile").read_text(encoding="utf-8").splitlines()[0]
        self.assertRegex(
            first_line,
            r"^# syntax=docker/dockerfile:1\.7@sha256:[0-9a-f]{64}$",
        )


if __name__ == "__main__":
    unittest.main()
