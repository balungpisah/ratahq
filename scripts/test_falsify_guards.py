#!/usr/bin/env python3
"""A probe that never ran must not count as a caught guard. Cargo is replaced, so nothing compiles."""

import pathlib
import subprocess
import tempfile
import unittest
from unittest import mock

import falsify_guards
from falsify_guards import Guarantee, Mutation, falsify

GUARANTEE = Guarantee(
    name="demo",
    kind="state",
    crate="demo",
    target=("--lib",),
    probe="probe",
    guards=(Mutation(name="guard", path="lib.rs", old="guard();", new=""),),
)


class ProbeRunTests(unittest.TestCase):
    def status(self, mutated_output: str, mutated_exit: int) -> str:
        with tempfile.TemporaryDirectory() as directory:
            source = pathlib.Path(directory) / "lib.rs"
            source.write_text("guard();")

            def cargo(command, **_):
                if "--list" in command:
                    return subprocess.CompletedProcess(command, 0, "tests::probe: test\n", "")
                if source.read_text() == "guard();":
                    return subprocess.CompletedProcess(command, 0, "running 1 test\n", "")
                return subprocess.CompletedProcess(command, mutated_exit, mutated_output, "")

            with (
                mock.patch.object(falsify_guards, "WORK_ENGINE", pathlib.Path(directory)),
                mock.patch.object(falsify_guards.subprocess, "run", cargo),
            ):
                verdict = falsify(GUARANTEE)
            self.assertEqual(source.read_text(), "guard();")
            return verdict.status

    def test_only_a_probe_that_ran_and_failed_verifies(self):
        for output, code, expected in (
            ("running 1 test\ntest result: FAILED\n", 101, "VERIFIED"),
            ("running 1 test\ntest result: ok\n", 0, "PROBE-BLIND"),
            ("running 0 tests\n", 0, "UNCOMPILABLE"),
            ("error: failed to download a dependency\n", 101, "UNCOMPILABLE"),
            ("error: could not compile `demo`\n", 101, "UNCOMPILABLE"),
        ):
            with self.subTest(output):
                self.assertEqual(self.status(output, code), expected)


if __name__ == "__main__":
    unittest.main()
