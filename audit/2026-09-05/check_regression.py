"""Run future remediation regressions; refuse missing, failed, or ignored tests.

This is execution evidence, not a review of whether a test proves its contract.
The remediation ledger's independent-review release gate remains mandatory.
"""
import argparse
import re
import subprocess
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("workspace", choices=["engine", "research"])
parser.add_argument("package")
parser.add_argument("ticket")
args = parser.parse_args()
if not re.fullmatch(r"[A-Z]+(?:-[A-Z]+)?-?\d+", args.ticket):
    parser.error("invalid ticket identifier")
root = Path(__file__).resolve().parents[2]
directory = root / ("engine" if args.workspace == "engine" else "experiments/standing-propagation-oracle")
prefix = "remediation_" + args.ticket.lower().replace("-", "_")
command = ["cargo", "test", "--locked", "-p", args.package, "--all-features", prefix,
           "--", "--nocapture", "--test-threads=1"]
print("Running:", " ".join(command), flush=True)
result = subprocess.run(command, cwd=directory, text=True, stdout=subprocess.PIPE,
                        stderr=subprocess.STDOUT, timeout=2400)
print(result.stdout)
summaries = re.findall(r"test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored;", result.stdout)
passed = sum(int(row[1]) for row in summaries)
bad = any(row[0] != "ok" or int(row[2]) or int(row[3]) for row in summaries)
executed = re.findall(r"^test ([^\n ]+) \.\.\.", result.stdout, re.MULTILINE)
if result.returncode or bad or not passed or not any(prefix in name for name in executed):
    raise SystemExit(f"REGRESSION_REFUSED: {args.ticket}: exit={result.returncode}, passed={passed}; missing/ignored tests never count")
print(f"REGRESSION_PASSED: {args.ticket}: {passed} executed")
