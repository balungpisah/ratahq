import contextlib
import importlib.util
import io
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SPEC = importlib.util.spec_from_file_location(
    "check_release_features", Path(__file__).with_name("check_release_features.py"))
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class OffendingTests(unittest.TestCase):
    def test_development_identity_features_refuse(self):
        for node in ('ratahq-api feature "dev-identity"', 'ratahq-identity feature "loopback-routes"',
                     'ratahq-api feature "contract-conformance"',
                     'ratahq-service feature "operator-join"',
                     'ratahq-identity feature "first-passkey-by-sign-in"',
                     'ratahq-service feature "unpublished-sharing"'):
            self.assertEqual(MODULE.offending(f"ratahq-api v0.1.0\n{node}\n"), [node])

    def test_the_test_idp_package_refuses(self):
        tree = 'ratahq-api v0.1.0\nratahq-test-idp v0.1.0 (/x/ratahq-test-idp)\n'
        self.assertEqual(MODULE.offending(tree), ["ratahq-test-idp"])

    def test_the_contract_check_package_refuses(self):
        tree = 'ratahq-api v0.1.0\nratahq-contract-conformance v0.1.0 (/x/ratahq-contract-conformance)\n'
        self.assertEqual(MODULE.offending(tree), ["ratahq-contract-conformance"])

    def test_the_dockerfile_must_build_exactly_the_shipped_binaries(self):
        packages = "-p ratahq-api -p ratahq-shell -p ratahq-consumer-client"
        good = f"RUN cargo build --release {packages} --bin ratahq-api --bin ratahq-shell --bin ratahq-consumer"
        self.assertEqual(MODULE.dockerfile_offending(good), [])
        for bad in (
            good + " --bin ratahq-test-idp",
            "RUN cargo build --release --workspace --bin ratahq-api --bin ratahq-shell --bin ratahq-consumer",
            good + "\nRUN cargo build --bin other",
            good + " --features ratahq-api/dev-identity",
            # Without `-p`, cargo unifies the features of every workspace member.
            good.replace(packages, ""),
            good.replace(packages, packages + " -p ratahq-identity"),
        ):
            self.assertNotEqual(MODULE.dockerfile_offending(bad), [], bad)

    def test_a_clean_release_graph_passes(self):
        tree = 'ratahq-api v0.1.0\nratahq-identity v0.1.0\nratahq-identity feature "default"\n'
        self.assertEqual(MODULE.offending(tree), [])

    def test_the_test_support_feature_refuses(self):
        tree = 'ratahq-api v0.1.0\nratahq-identity feature "test-support"\n'
        self.assertEqual(MODULE.offending(tree), ['ratahq-identity feature "test-support"'])

    def test_a_similarly_named_feature_of_another_crate_does_not_match(self):
        tree = 'other-crate feature "test-support"\n'
        self.assertEqual(MODULE.offending(tree), [])



def write_workspace(root: Path, api_identity_features: str, shell_uses_test_idp: bool = False) -> Path:
    """A throwaway three-crate workspace shaped like the release graph. No real manifest is
    read or written."""
    (root / "Cargo.toml").write_text(
        '[workspace]\nresolver = "2"\n'
        'members = ["ratahq-identity", "ratahq-api", "ratahq-shell", "ratahq-test-idp"]\n')
    test_idp_dependency = (
        '[dependencies]\nratahq-test-idp = { path = "../ratahq-test-idp" }\n'
        if shell_uses_test_idp else ""
    )
    crates = {
        "ratahq-identity": '[features]\ntest-support = []\n',
        "ratahq-api": f'[dependencies]\nratahq-identity = {{ path = "../ratahq-identity"{api_identity_features} }}\n',
        "ratahq-test-idp": "",
        "ratahq-shell": test_idp_dependency,
    }
    for name, extra in crates.items():
        (root / name / "src").mkdir(parents=True)
        (root / name / "src" / "lib.rs").write_text("")
        (root / name / "Cargo.toml").write_text(
            f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n\n{extra}')
    subprocess.run(["cargo", "generate-lockfile", "--offline", "--manifest-path",
                    str(root / "Cargo.toml")], check=True, capture_output=True)
    return root / "Cargo.toml"


class ReleaseGraphControls(unittest.TestCase):
    def run_guard(self, features: str, shell_uses_test_idp: bool = False) -> int:
        with tempfile.TemporaryDirectory() as directory:
            manifest = write_workspace(Path(directory), features, shell_uses_test_idp)
            with contextlib.redirect_stdout(io.StringIO()), \
                    contextlib.redirect_stderr(io.StringIO()):
                return MODULE.main(manifest, None)

    def test_negative_control_a_release_graph_with_test_support_exits_non_zero(self):
        self.assertEqual(self.run_guard(', features = ["test-support"]'), 1)

    def test_negative_control_a_release_crate_depending_on_the_test_idp_exits_non_zero(self):
        self.assertEqual(self.run_guard("", shell_uses_test_idp=True), 1)

    def test_the_graph_is_read_as_one_build_and_may_fetch(self):
        calls = []
        run = subprocess.run
        with mock.patch.object(MODULE.subprocess, "run",
                               side_effect=lambda *a, **k: calls.append(a[0]) or run(*a, **k)):
            self.assertEqual(self.run_guard(""), 0)
        trees = [call for call in calls if call[:2] == ["cargo", "tree"]]
        self.assertEqual(len(trees), 1)
        self.assertEqual([trees[0][i + 1] for i, part in enumerate(trees[0]) if part == "-p"],
                         ["ratahq-api", "ratahq-shell"])
        self.assertNotIn("--offline", trees[0])

    def test_positive_control_the_same_graph_without_it_passes(self):
        self.assertEqual(self.run_guard(""), 0)


if __name__ == "__main__":
    unittest.main()
