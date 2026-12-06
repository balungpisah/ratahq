"""Negative controls for the advisory exception's dependency boundary."""
import copy
import json
import tomllib
import unittest
from check_crypto_bigint_exposure import ADVISORY, RECORD, ROOT, check, reverse_graph


class ExposureBoundary(unittest.TestCase):
    def setUp(self):
        self.policy = {"advisories": {"ignore": [ADVISORY]}}
        self.engine = tomllib.loads((ROOT / "engine/Cargo.lock").read_text())
        self.oracle = tomllib.loads((ROOT / "experiments/standing-propagation-oracle/Cargo.lock").read_text())
        live_policy = tomllib.loads((ROOT / ".cargo/audit.toml").read_text())
        if ADVISORY in live_policy.get("advisories", {}).get("ignore", []):
            self.reviewed = json.loads(RECORD.read_text())
        else:
            self.reviewed = reverse_graph(self.engine)

    def verify(self):
        check(self.policy, self.engine, self.oracle, self.reviewed)

    def package(self, name):
        return next(p for p in self.engine["package"] if p["name"] == name)

    def test_reviewed_public_verification_graph(self):
        self.verify()

    def test_new_consumer_refuses(self):
        self.engine["package"].append({"name": "private-signing", "version": "1.0.0",
                                       "dependencies": ["crypto-bigint"]})
        with self.assertRaises(ValueError):
            self.verify()

    def test_new_direct_first_party_use_refuses(self):
        self.package("ratahq-shell")["dependencies"].append("p256")
        with self.assertRaises(ValueError):
            self.verify()

    def test_local_patch_refuses(self):
        self.package("crypto-bigint").pop("source")
        self.package("crypto-bigint").pop("checksum")
        with self.assertRaises(ValueError):
            self.verify()

    def test_checksum_change_refuses(self):
        self.package("p256")["checksum"] = "0" * 64
        with self.assertRaises(ValueError):
            self.verify()

    def test_version_change_requires_review(self):
        self.package("crypto-bigint")["version"] = "0.7.6"
        with self.assertRaises(ValueError):
            self.verify()

    def test_second_crypto_bigint_version_refuses(self):
        extra = copy.deepcopy(self.package("crypto-bigint"))
        extra["version"] = "0.7.6"
        self.engine["package"].append(extra)
        with self.assertRaises(ValueError):
            self.verify()

    def test_oracle_is_outside_exception(self):
        self.oracle["package"].append(copy.deepcopy(self.package("crypto-bigint")))
        with self.assertRaises(ValueError):
            self.verify()

    def test_removed_exception_leaves_cargo_audit_authoritative(self):
        self.policy["advisories"]["ignore"] = []
        self.engine = self.oracle = {"package": []}
        self.verify()


if __name__ == "__main__":
    unittest.main()
