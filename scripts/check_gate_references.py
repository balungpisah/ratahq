#!/usr/bin/env python3
"""Every test and file that a gate or a workflow names must exist.

The slow gates require named tests to run. A renamed or deleted test makes such a gate fail only
after it has compiled and run everything, or not at all when nobody runs the gate. This check
reads the same names, compares them with the source, and runs on every change without a compiler.
"""

from __future__ import annotations

import re
import sys

import check_contextual_passport
import falsify_guards
from _gate_common import repo_root, run_git
from _rust_tests import RustTest, index

REPO = repo_root()
NAMED_TEST_GATES = (
    "scripts/production-consumer/process-journey.sh",
    "scripts/production-consumer/postgres-gate.sh",
    "scripts/readiness/identity_lifecycle.sh",
    "scripts/readiness/readiness_journey.sh",
    "scripts/production-consumer/check-observability.sh",
    "scripts/production-consumer/check-documented-examples.sh",
)
NAME = re.compile(r"\b[a-z]\w*(?:::\w+)*\b")
RUN_NAMED_TEST = re.compile(
    r'run-named-test\.sh"?\s+([\w-]+)\s+(?:(lib)|(bin|test)\s+([\w-]+))\s+([\w:]+)'
)
# A list of names: `for required_test in a b; do`, `tests=(a b)` or `required_tests="$x a b"`.
NAME_LISTS = (
    re.compile(r"\bfor required_test in ([\w:\s]+?); do"),
    re.compile(r"^\s*(?:required_)?tests\+?=\(([\w:\s]+)\)$", re.MULTILINE),
    re.compile(r'^\s*(?:required_)?tests="(?:\$\w+\s)?([\w:\s]+)"$', re.MULTILINE),
    re.compile(r'\bgrep -Eq "test ([\w:]+)\('),
)
PACKAGE = r"(?:-p|--package)(?:=|[ \t]+)[\"']?([\w-]+)[\"']?"
FILTERED_TEST = re.compile(
    rf"\bcargo test\b[^\n;|&)]+?--lib[ \t]+(?:{PACKAGE}[ \t]+)?(?P<part>[\w:]+)[^\n;|&)]*"
)
REPOSITORY_PATH = re.compile(
    r"(?<![\w/.-])(?:scripts|engine|deploy|operations|docs|knowledge|api|web|sdk|gates|audit"
    r"|readiness-evidence|skills|\.github|\.cargo)/[\w./-]*\w\.\w+"
)


def names_in_shell(text: str, tests: list[RustTest]) -> list[tuple[str, bool]]:
    """Every (test name, exists) that a shell gate requires."""
    text = re.sub(r"\\\n", " ", text)

    def unique(matches: list[RustTest]) -> bool:
        return len(matches) == 1 and not matches[0].ignored

    # An unqualified list entry may name a test in any crate or target. Keep
    # duplicates, even if they have identical paths in two test binaries.
    found = [
        (name, unique([test for test in tests if f"::{test.name}".endswith(f"::{name}")]))
        for pattern in NAME_LISTS
        for body in pattern.findall(text)
        for name in NAME.findall(body)
    ]
    for package, lib, kind, target, name in RUN_NAMED_TEST.findall(text):
        exists = unique([
            test for test in tests
            if test.package == package
            and test.kind == (lib or kind)
            and (lib or test.target == target)
            and test.name == name
        ])
        found.append((f"{package} {lib or f'{kind} {target}'} {name}", exists))
    for match in FILTERED_TEST.finditer(text):
        part = match["part"]
        options = match[0].split(" -- ", 1)[0]
        packages = re.findall(r"(?<!\S)" + PACKAGE, options)
        found.append((part, unique([
            test for test in tests
            if test.kind == "lib" and part in test.name
            and (not packages or test.package in packages)
        ])))
    return found


def main() -> int:
    tests = index(REPO / "engine")
    errors: list[str] = []
    checked = 0

    for kind, required in (
        ("lib", check_contextual_passport.REQUIRED_LIBRARY_TESTS),
        ("test", check_contextual_passport.REQUIRED_DATABASE_TESTS),
    ):
        known = {test.name for test in tests if test.kind == kind and not test.ignored}
        checked += len(required)
        errors += [
            f"scripts/check_contextual_passport.py: no {kind} test {name}"
            for name in required
            if name not in known
        ]

    for guarantee in falsify_guards.GUARANTEES:
        checked += 1
        matches = {
            test.name
            for test in tests
            if test.package == guarantee.crate
            and (guarantee.target == ("--lib",) and test.kind == "lib" or test.target in guarantee.target)
            and f"::{test.name}".endswith(f"::{guarantee.probe}")
        }
        if len(matches) != 1:
            errors.append(f"scripts/falsify_guards.py: {len(matches)} tests match {guarantee.probe}")
        for mutation in (*guarantee.guards, *guarantee.breaks):
            path = REPO / "engine" / mutation.path
            count = path.read_text(encoding="utf-8").count(mutation.old) if path.is_file() else 0
            if count != mutation.occurrences:
                errors.append(
                    f"scripts/falsify_guards.py: {mutation.name} matches {mutation.path} "
                    f"{count} times, not {mutation.occurrences}"
                )

    tracked = run_git(
        REPO, "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "scripts", ".github"
    ).stdout.decode()
    for name in sorted(set(tracked.split("\0")) - {""}):
        path = REPO / name
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        if name.endswith((".sh", ".yml")):
            named = names_in_shell(text, tests)
            checked += len(named)
            errors += [f"{name}: missing, ambiguous or ignored test {test}" for test, exists in named if not exists]
            if name in NAMED_TEST_GATES and not named:
                errors.append(f"{name}: names no test; this check can no longer read its list")
        if path.name.startswith("test_"):
            continue  # Checker tests name files in the trees they build.
        for reference in sorted(set(REPOSITORY_PATH.findall(text))):
            checked += 1
            # The knowledge checkers name cards relative to the bundle.
            if not (REPO / reference).exists() and not (REPO / "knowledge" / reference).exists():
                errors.append(f"{name}: no file {reference}")

    if errors:
        for error in errors:
            print(f"GATE_REFERENCES_REFUSED: {error}", file=sys.stderr)
        return 1
    print(f"GATE_REFERENCES_OK: {checked} names exist ({len(tests)} engine tests indexed)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
