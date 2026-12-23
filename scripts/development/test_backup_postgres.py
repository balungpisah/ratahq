#!/usr/bin/env python3
"""Behaviour of backup-postgres.sh against a fake docker and age; no database or daemon."""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("backup-postgres.sh")
RUNNING = "sha256:" + "a" * 64
LOCAL_TAG = "sha256:" + "b" * 64

FAKE_DOCKER = r"""#!/bin/bash
case "$*" in
    'inspect --format '*) for id in "${@:4}"; do [[ $id == app ]] && echo "$FAKE_RUNNING" || echo; done ;;
    'image inspect '*) [[ -n $FAKE_LOCAL_TAG ]] && echo "$FAKE_LOCAL_TAG" ;;
    *'ps --all --quiet ratahq') printf '%b\n' "$FAKE_APP" ;;
    *'ps --status running'*) echo postgres ;;
    *'config --format json') echo '{"services":{"ratahq":{"image":"ratahq:development"}}}' ;;
    *amtool*) [[ -n $FAKE_DUMP_SIGNAL ]] && kill -s "$FAKE_DUMP_SIGNAL" 0; printf '%s\n' "$*" >>"$FAKE_ALERTS" ;;
    *'cat /tmp/ratahq-pg-snapshot') echo 00000003-0000001B-1 ;;
    *pg_export_snapshot*) exec sleep 5 ;;
    *'SELECT relname'*) echo claims ;;
    *'SELECT count'*) echo 3 ;;
    *'show server_version') echo 18.6 ;;
    *'pg_dump --version') echo 'pg_dump (PostgreSQL) 18.6' ;;
    *' pg_dump '*) [[ -n $FAKE_DUMP_SIGNAL ]] && kill -s "$FAKE_DUMP_SIGNAL" "$(cat "$FAKE_PID")"; [[ -z $FAKE_DUMP_FAILS ]] && echo dump-bytes ;;
esac
"""
FAKE_AGE = """#!/bin/bash
cat >"${@: -1}"
"""


@unittest.skipUnless(sys.platform == "linux", "backup-postgres.sh is a Linux host script")
class BackupTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        for directory in ("bin", "compose/runtime", "backups"):
            (self.root / directory).mkdir(parents=True)
        for name, body in (("docker", FAKE_DOCKER), ("age", FAKE_AGE)):
            tool = self.root / "bin" / name
            tool.write_text(body)
            tool.chmod(0o755)
        (self.root / "compose/compose.yaml").touch()
        (self.root / "compose/runtime/runtime.json").write_text("{}")
        (self.root / "compose/runtime/genesis-plan.json").write_text("{}")
        (self.root / "backups/age-recipient.txt").write_text("age1test\n")
        self.alerts = self.root / "alerts"

    def backup(self, **fake):
        pid = self.root / "pid"
        environment = {
            **os.environ, "PATH": f"{self.root / 'bin'}:{os.environ['PATH']}",
            "FAKE_ALERTS": str(self.alerts), "FAKE_APP": "app", "FAKE_RUNNING": RUNNING,
            "FAKE_LOCAL_TAG": LOCAL_TAG, "FAKE_DUMP_FAILS": "",
            "FAKE_DUMP_SIGNAL": "", "FAKE_PID": str(pid), **fake,
        }
        return subprocess.run(
            ["bash", "-c", 'echo $$ >"$FAKE_PID"; exec bash "$@"', "bash", str(SCRIPT), "--compose-dir", str(self.root / "compose"), "--backup-dir", str(self.root / "backups")],
            env=environment, capture_output=True, text=True, timeout=60, start_new_session=True,
        )

    def published(self):
        return sorted(path.name.split(".", 1)[1] for path in (self.root / "backups").glob("ratahq-*"))

    def recorded_image(self):
        (manifest,) = (self.root / "backups").glob("*.manifest.json")
        return json.loads(manifest.read_text())["compatible_with"]["image_id"]

    def test_manifest_names_the_image_the_service_runs(self):
        result = self.backup()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.recorded_image(), RUNNING)

    def test_backup_keeps_its_manifest_when_the_local_tag_is_absent(self):
        result = self.backup(FAKE_LOCAL_TAG="")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.published(), ["dump.age", "manifest.json"])

    def test_without_a_service_container_the_compose_image_is_recorded(self):
        result = self.backup(FAKE_APP="")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.recorded_image(), LOCAL_TAG)

    def test_containers_left_by_compose_run_are_ignored(self):
        result = self.backup(FAKE_APP=r"oneoff\napp")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.recorded_image(), RUNNING)

    def test_unreadable_manifest_input_publishes_nothing(self):
        (self.root / "compose/runtime/genesis-plan.json").unlink()
        self.assertNotEqual(self.backup().returncode, 0)
        self.assertEqual(self.published(), [])

    def test_failed_run_raises_the_page_and_success_resolves_it(self):
        self.assertNotEqual(self.backup(FAKE_DUMP_FAILS="1").returncode, 0)
        self.assertEqual(self.published(), [])
        self.assertEqual(self.backup().returncode, 0)
        raised, resolved = self.alerts.read_text().splitlines()
        for sent in (raised, resolved):
            self.assertIn("alertname=RataHQBackupFailed severity=page", sent)
        end = [sent.split("--end=")[1].split()[0] for sent in (raised, resolved)]
        self.assertGreater(end[0], end[1])

    def test_interrupted_run_raises_the_page(self):
        # The fake sends the signal during the dump, and again to the whole group during the alert.
        for name, status in (("HUP", 129), ("INT", 130), ("TERM", 143)):
            with self.subTest(signal=name):
                self.alerts.unlink(missing_ok=True)
                self.assertEqual(self.backup(FAKE_DUMP_SIGNAL=name).returncode, status)
                self.assertEqual(self.published(), [])
                (sent,) = self.alerts.read_text().splitlines()
                start, end = (sent.split(f"--{edge}=")[1].split()[0] for edge in ("start", "end"))
                self.assertGreater(end, start)

    def test_refusal_before_the_dump_raises_the_page(self):
        (self.root / "backups/age-recipient.txt").unlink()
        self.assertNotEqual(self.backup().returncode, 0)
        self.assertIn("RataHQBackupFailed", self.alerts.read_text())


if __name__ == "__main__":
    unittest.main()
