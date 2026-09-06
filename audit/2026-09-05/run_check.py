"""Capture fresh, bounded audit commands without changing application sources."""
import argparse
import json
import subprocess
import time
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("name")
parser.add_argument("command", nargs=argparse.REMAINDER)
args = parser.parse_args()
if not args.command:
    parser.error("command is required")
root = Path(__file__).resolve().parents[2]
out = Path(__file__).resolve().parent / "evidence"
out.mkdir(exist_ok=True)
started = time.time()
with (out / f"{args.name}.log").open("w") as log:
    result = subprocess.run(args.command, cwd=root, stdout=log, stderr=subprocess.STDOUT, timeout=7200)
record = {"command": args.command, "exit_code": result.returncode, "elapsed_seconds": round(time.time()-started, 2)}
(out / f"{args.name}.json").write_text(json.dumps(record, indent=2) + "\n")
print(json.dumps(record))
print("\n".join((out / f"{args.name}.log").read_text().splitlines()[-12:]))
raise SystemExit(result.returncode)
