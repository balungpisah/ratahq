"""Regression cases for the static edge contract."""
from pathlib import Path
import runpy
import unittest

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


if __name__ == "__main__":
    unittest.main()
