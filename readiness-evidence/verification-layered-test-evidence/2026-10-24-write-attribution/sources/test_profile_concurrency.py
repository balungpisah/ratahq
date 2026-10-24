#!/usr/bin/env python3
"""Opt-in collector tests; requires the same psycopg dependency as the profiler."""
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import unittest

SPEC = importlib.util.spec_from_file_location("profile_concurrency", Path(__file__).with_name("profile-concurrency.py"))
P = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(P)


class CollectorTests(unittest.TestCase):
    def test_explain_conditions_and_outputs_are_never_retained(self):
        source = {"Node Type": "Index Scan", "Relation Name": "operations", "Plan Rows": 1,
                  "Index Cond": "secret-bindings", "Filter": "secret-filter", "Output": ["secret-output"],
                  "Plans": [{"Node Type": "Result", "Plan Width": 8, "One-Time Filter": "secret-once"}]}
        sanitized = P.sanitize_plan(source)
        self.assertEqual(sanitized["Plan Rows"], 1)
        self.assertEqual(sanitized["Plans"], [{"Node Type": "Result", "Plan Width": 8}])
        self.assertNotIn("secret", json.dumps(sanitized))

    def test_cli_self_test_requires_no_disposable_database(self):
        result = subprocess.run([sys.executable, str(Path(__file__).with_name("profile-concurrency.py")),
                                 "--self-test"], capture_output=True, text=True, timeout=15)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_only_static_names_and_numeric_timings_survive(self):
        collector = P.ProfileEvents()
        value = {"event": "write-profile", "kind": "typed-claim", "unix_seconds": 1,
                 "duration_ms": 2, "phases": [["prepare", .1]], "credential": "never-retain-me"}
        collector.record(json.dumps(value).encode(), "stderr", "initial")
        result = collector.snapshot()
        self.assertEqual(result["write_profile_seen"], 1)
        self.assertEqual(result["write_profiles"][0]["phases"], [["prepare", .1]])
        self.assertNotIn("never-retain-me", json.dumps(result))

    def test_unrecognized_or_malformed_profile_fields_are_refused(self):
        for replacement in ({"kind": "secret"}, {"duration_ms": float("nan")},
                            {"phases": [["secret", 1]]}, {"phases": [[["unhashable"], 1]]},
                            {"unix_seconds": True}, {"phases": [["stage", "secret"]]}):
            collector = P.ProfileEvents()
            value = {"event": "write-profile", "kind": "typed-claim", "unix_seconds": 1,
                     "duration_ms": 2, "phases": [["prepare", .1]], **replacement}
            collector.record(json.dumps(value).encode(), "stderr", "initial")
            self.assertEqual(collector.snapshot()["write_profile_seen"], 0)


if __name__ == "__main__":
    unittest.main()
