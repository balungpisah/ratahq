#!/usr/bin/env python3
"""Opt-in collector tests; requires the same psycopg dependency as the profiler."""
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location("profile_concurrency", Path(__file__).with_name("profile-concurrency.py"))
P = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(P)


class CollectorTests(unittest.TestCase):
    def test_cpu_quota_can_be_absent_without_implying_unlimited_cpu(self):
        with tempfile.TemporaryDirectory() as directory:
            quota = Path(directory) / "cpu.max"
            self.assertIsNone(P.optional_cgroup_value(quota))
            for value in ("max 100000", "200000 100000"):
                quota.write_text(value + "\n")
                self.assertEqual(P.optional_cgroup_value(quota), value)

    def test_passport_compute_keeps_only_fixed_phases(self):
        collector = P.ProfileEvents()
        value = {"event": "write-profile", "kind": "passport-compute", "unix_seconds": 1,
                 "duration_ms": 3, "phases": [["decode", 1], ["serialize", 2]],
                 "payload": "never-retain-this-page"}
        collector.record(json.dumps(value).encode(), "stderr", "initial")
        result = collector.snapshot()
        self.assertEqual(result["write_profiles"][0]["kind"], "passport-compute")
        self.assertNotIn("never-retain-this-page", json.dumps(result))
        collector.record(json.dumps({**value, "phases": [["page-secret", 1]]}).encode(), "stderr", "initial")
        self.assertEqual(collector.snapshot()["write_profile_seen"], 1)

    def test_postgres_boundary_timings_keep_static_phases_only(self):
        collector = P.ProfileEvents()
        value = {"event": "write-profile", "kind": "pg-transaction", "unix_seconds": 1,
                 "duration_ms": 3, "phases": [["acquire", 1], ["begin", 2]],
                 "sql": "secret-statement"}
        collector.record(json.dumps(value).encode(), "stderr", "initial")
        result = collector.snapshot()
        self.assertEqual(result["write_profiles"][0]["kind"], "pg-transaction")
        self.assertNotIn("secret-statement", json.dumps(result))

    def test_backend_observation_never_retains_sql_or_extra_columns(self):
        result = P.backend_stats([{"pid": 9, "state": "active", "wait_event_type": None,
                                   "wait_event": None,
                                   "query": "SELECT secret FROM operations WHERE key='secret-key'",
                                   "client_addr": "secret-address"}])
        self.assertEqual(result[0]["class"], "select:operations")
        self.assertNotIn("secret", json.dumps(result))
        self.assertEqual(P.statement_class("secret-marker"), "other")

    def test_api_wake_timings_are_whitelisted_and_trace_is_numeric(self):
        event = {"event": "api-profile", "kind": "mutation-execute", "trace": 3,
                 "unix_seconds": 1, "duration_ms": 4, "poll_ms": 1, "pending_ms": 2,
                 "ready_delay_ms": 1, "first_poll_delay_ms": 0,
                 "polls": 5, "unnotified_polls": 0, "completed": True,
                 "credential": "secret-do-not-save"}
        collector = P.ProfileEvents()
        collector.record(json.dumps(event).encode(), "stderr", "initial")
        result = collector.snapshot()
        self.assertEqual(result["api_profile_seen"], 1)
        self.assertEqual(result["api_profiles"][0]["ready_delay_ms"], 1)
        self.assertNotIn("secret-do-not-save", json.dumps(result))
        for replacement in ({"kind": []}, {"trace": "secret"}, {"trace": True},
                            {"ready_delay_ms": float("nan")}, {"completed": 1},
                            {"polls": -1}, {"pending_ms": True}):
            other = P.ProfileEvents()
            other.record(json.dumps({**event, **replacement}).encode(), "stderr", "initial")
            self.assertEqual(other.snapshot()["api_profile_seen"], 0)

    def test_api_handler_phases_reject_dynamic_data(self):
        event = {"event": "api-profile", "kind": "passport-handler", "trace": 1,
                 "unix_seconds": 1, "duration_ms": 2, "phases": [["fetch", 1]]}
        collector = P.ProfileEvents()
        collector.record(json.dumps(event).encode(), "stderr", "initial")
        self.assertEqual(collector.snapshot()["api_profile_seen"], 1)
        collector.record(json.dumps({**event, "phases": [["secret", 1]]}).encode(), "stderr", "initial")
        self.assertEqual(collector.snapshot()["api_profile_seen"], 1)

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
