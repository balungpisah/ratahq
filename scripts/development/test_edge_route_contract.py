"""Regression cases for the static edge contract."""
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch

import _served_routes as routes

EDGE = runpy.run_path(str(Path(__file__).with_name("check-edge-route-contract.py")))


class ProxyTests(unittest.TestCase):
    def test_every_proxy_must_retire_before_the_server_deadline(self):
        def handle(options):
            return "handle /path {\n reverse_proxy ratahq:8791" + options + "\n}\n"

        valid = handle(" {\n transport http {\n keepalive 8s\n }\n }")
        self.assertEqual(len(EDGE["proxy_rules"](valid, "ratahq:8791")), 1)
        for bad in (handle(""), valid.replace("8s", "10s"), valid.replace("8s", "11s")):
            with self.subTest(proxy=bad), self.assertRaises(EDGE["Refused"]):
                EDGE["proxy_rules"](valid + bad, "ratahq:8791")

    def test_the_edge_waits_longer_for_a_body_than_the_api(self):
        EDGE["check_body_deadline"]("timeouts {\n read_body 30s\n}")
        for bad in ("", "read_body 15s", "read_body 5s", "read_header 30s"):
            with self.subTest(options=bad), self.assertRaises(EDGE["Refused"]):
                EDGE["check_body_deadline"](bad)

    def test_keepalive_among_other_http_options(self):
        def rules(value):
            site = (
                "handle /path {\n reverse_proxy ratahq:8791 {\n transport http {\n"
                f" dial_timeout 3s\n keepalive {value}\n versions 1.1\n }}\n }}\n}}"
            )
            return EDGE["proxy_rules"](site, "ratahq:8791")

        for value in ("off", "8s", "9.5s", "9999ms", "9s999ms", "1us"):
            with self.subTest(value=value):
                self.assertEqual(len(rules(value)), 1)
        for value in ("", "0s", "-1s", "on", "10s", "10000ms", "9s1000ms", "8s\n keepalive 11s"):
            with self.subTest(value=value), self.assertRaises(EDGE["Refused"]):
                rules(value)


class RouterTests(unittest.TestCase):
    def test_unknown_compositions_are_refused(self):
        for method in ("route_service", "nest", "merge", "fallback", "nest_service", "fallback_service"):
            with self.subTest(method=method), self.assertRaises(SystemExit):
                routes.check_composition(Path("router.rs"), f"router.{method}(extra)")

    def test_associated_router_calls_are_not_silently_skipped(self):
        for receiver in ("Router", "axum::Router", "Router::<State>"):
            with self.subTest(receiver=receiver), self.assertRaises(SystemExit):
                routes.check_composition(Path("router.rs"), f'{receiver}::route(router, "/extra", get(extra))')

    def test_test_substrings_do_not_hide_outside_routes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "engine/ratahq-api/src"
            src.mkdir(parents=True)
            with patch.object(routes, "ROOT", root), patch.object(routes, "ENGINE", root / "engine"):
                (src / "tests.rs").write_text('router.route("/fixture", get(example))')
                routes.check_no_other_router()
                for name in ("contest.rs", "latest.rs", "testimony.rs"):
                    path = src / name
                    path.write_text('#[cfg(test)]\nmod tests {\n}\nrouter.merge(other)')
                    with self.subTest(name=name), self.assertRaises(SystemExit):
                        routes.check_no_other_router()
                    path.unlink()


if __name__ == "__main__":
    unittest.main()
