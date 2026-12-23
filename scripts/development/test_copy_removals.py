#!/usr/bin/env python3
"""Behaviour of copy-removals.sh against a fake age, rsync and ssh; no network."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("copy-removals.sh")
FAKE_AGE = """#!/bin/bash
[[ -z $FAKE_AGE_FAILS ]] || exit 1
cat >"${@: -1}"
"""
# The last argument is `target:path/`; the store is a local directory of that path's name.
FAKE_RSYNC = """#!/bin/bash
[[ "$*" == *--dry-run* ]] && exit 0
for file in "${@: -2:1}"removals-*.jsonl.age; do cp -n "$file" "$FAKE_STORE/"; done
"""


@unittest.skipUnless(sys.platform == "linux", "copy-removals.sh is a Linux host script")
class CopyTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        for directory in ("bin", "copies", "store"):
            (self.root / directory).mkdir()
        for name, body in (("age", FAKE_AGE), ("rsync", FAKE_RSYNC), ("ssh", "#!/bin/bash\n")):
            tool = self.root / "bin" / name
            tool.write_text(body)
            tool.chmod(0o755)
        self.list = self.root / "removals.jsonl"
        self.list.write_text("header\none\n")
        (self.root / "copies/age-recipient.txt").write_text("age1test\n")
        (self.root / "key").touch()
        config = self.root / "copies/offsite.env"
        config.write_text(
            f"OFFSITE_TARGET=user@store.test\nOFFSITE_PATH=removals\nOFFSITE_IDENTITY={self.root / 'key'}\n"
        )
        config.chmod(0o600)

    def copy(self, *arguments, **fake):
        environment = {
            **os.environ, "PATH": f"{self.root / 'bin'}:{os.environ['PATH']}",
            "FAKE_STORE": str(self.root / "store"), "FAKE_AGE_FAILS": "", **fake,
        }
        return subprocess.run(
            ["bash", str(SCRIPT), "--list", str(self.list), "--copy-dir", str(self.root / "copies"), *arguments],
            env=environment, capture_output=True, text=True, timeout=60,
        )

    def copies(self, directory="copies"):
        return [path.read_text() for path in sorted((self.root / directory).glob("removals-*"))]

    def test_each_state_of_the_list_is_copied_once_and_the_last_name_is_the_newest(self):
        for _ in range(2):
            result = self.copy()
            self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.copies(), ["header\none\n"])
        self.list.write_text("header\none\ntwo\n")
        self.assertEqual(self.copy().returncode, 0)
        self.assertEqual(self.copies()[-1], "header\none\ntwo\n")
        self.assertEqual(self.copies("store"), self.copies())

    def test_a_line_still_being_written_waits_for_the_next_run(self):
        self.list.write_text("header\none\ntw")
        self.assertEqual(self.copy().returncode, 0)
        self.assertEqual(self.copies(), ["header\none\n"])

    def test_a_failed_encryption_publishes_nothing(self):
        result = self.copy(FAKE_AGE_FAILS="1")
        self.assertIn("REMOVALS_COPY_REFUSED", result.stderr)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.copies(), [])

    def test_a_missing_store_is_refused_unless_only_a_local_copy_is_asked_for(self):
        (self.root / "copies/offsite.env").unlink()
        self.assertNotEqual(self.copy().returncode, 0)
        self.assertEqual(self.copy("--local-only").returncode, 0)

    def test_a_missing_list_is_refused(self):
        self.list.unlink()
        self.assertIn("no readable removals list", self.copy().stderr)


if __name__ == "__main__":
    unittest.main()
