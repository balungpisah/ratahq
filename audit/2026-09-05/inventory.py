"""Measure the audit's tracked working-tree snapshot and check code/config syntax."""
import ast
import collections
import hashlib
import json
import subprocess
from pathlib import Path

root = Path(__file__).resolve().parents[2]
out = Path(__file__).resolve().parent
paths = subprocess.check_output(["git", "ls-files", "-z"], cwd=root).decode().split("\0")
paths = sorted(set(p for p in paths if p) | {"scripts/development/check-shell-edge-policy.sh"})
rows = []
failures = []
checks = collections.Counter()
for name in paths:
    path = root / name
    if not path.is_file():
        failures.append(f"missing: {name}")
        continue
    data = path.read_bytes()
    lines = len(data.splitlines())
    suffix = path.suffix
    if suffix == ".py":
        checks["python_ast"] += 1
        try:
            ast.parse(data, filename=name)
        except SyntaxError as exc:
            failures.append(f"{name}: {exc}")
    elif suffix == ".sh":
        checks["shell_syntax"] += 1
        result = subprocess.run(["bash", "-n", str(path)], capture_output=True, text=True)
        if result.returncode:
            failures.append(f"{name}: {result.stderr.strip()}")
    elif suffix == ".json":
        checks["json_parse"] += 1
        try:
            json.loads(data)
        except (ValueError, UnicodeError) as exc:
            failures.append(f"{name}: {exc}")
    rows.append({"path": name, "bytes": len(data), "lines": lines, "sha256": hashlib.sha256(data).hexdigest()})
(out / "inventory.json").write_text(json.dumps(rows, indent=2) + "\n")
summary = {
    "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip(),
    "files": len(rows),
    "rust_files": sum(row["path"].endswith(".rs") for row in rows),
    "rust_lines": sum(row["lines"] for row in rows if row["path"].endswith(".rs")),
    "syntax_checks": dict(checks),
    "failures": failures,
}
(out / "inventory-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
print(json.dumps(summary, indent=2))
raise SystemExit(bool(failures))
