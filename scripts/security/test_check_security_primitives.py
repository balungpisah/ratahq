"""The primitive scan must read a whole file, not stop at its first test-only item."""
import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_security_primitives as gate  # noqa: E402

XOR_FOLD = "fn same(a: &[u8], b: &[u8]) -> bool { a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0 }\n"


class PrimitiveScan(unittest.TestCase):
    def scan(self, source: str) -> int:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "engine").mkdir()
            (root / "engine/lib.rs").write_text(source)
            with mock.patch.multiple(gate, ROOT=root, ENGINE=root / "engine"), \
                    contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                return gate.main()

    def test_code_after_a_test_only_item_is_scanned(self):
        self.assertEqual(self.scan("#[cfg(test)]\nuse super::helper;\n" + XOR_FOLD), 1)

    def test_clean_source_passes(self):
        self.assertEqual(self.scan("#[cfg(test)]\nuse super::helper;\nfn same() {}\n"), 0)


if __name__ == "__main__":
    unittest.main()
