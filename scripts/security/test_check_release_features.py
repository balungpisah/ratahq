import contextlib
import importlib.util
import io
import subprocess
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location(
    "check_release_features", Path(__file__).with_name("check_release_features.py"))
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class OffendingTests(unittest.TestCase):
    def test_a_clean_release_graph_passes(self):
        tree = 'ratahq-api v0.1.0\nratahq-identity v0.1.0\nratahq-identity feature "default"\n'
        self.assertEqual(MODULE.offending(tree), [])

    def test_the_test_support_feature_refuses(self):
        tree = 'ratahq-api v0.1.0\nratahq-identity feature "test-support"\n'
        self.assertEqual(MODULE.offending(tree), ['ratahq-identity feature "test-support"'])

    def test_a_similarly_named_feature_of_another_crate_does_not_match(self):
        tree = 'other-crate feature "test-support"\n'
        self.assertEqual(MODULE.offending(tree), [])



def write_workspace(root: Path, api_identity_features: str) -> Path:
    """A throwaway three-crate workspace shaped like the release graph. No real manifest is
    read or written."""
    (root / "Cargo.toml").write_text(
        '[workspace]\nresolver = "2"\nmembers = ["ratahq-identity", "ratahq-api", "ratahq-shell"]\n')
    crates = {
        "ratahq-identity": '[features]\ntest-support = []\n',
        "ratahq-api": f'[dependencies]\nratahq-identity = {{ path = "../ratahq-identity"{api_identity_features} }}\n',
        "ratahq-shell": "",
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
    def run_guard(self, features: str) -> int:
        with tempfile.TemporaryDirectory() as directory:
            manifest = write_workspace(Path(directory), features)
            with contextlib.redirect_stdout(io.StringIO()), \
                    contextlib.redirect_stderr(io.StringIO()):
                return MODULE.main(manifest)

    def test_negative_control_a_release_graph_with_test_support_exits_non_zero(self):
        self.assertEqual(self.run_guard(', features = ["test-support"]'), 1)

    def test_positive_control_the_same_graph_without_it_passes(self):
        self.assertEqual(self.run_guard(""), 0)


if __name__ == "__main__":
    unittest.main()
