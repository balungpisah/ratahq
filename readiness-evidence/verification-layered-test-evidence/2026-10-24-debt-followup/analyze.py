#!/usr/bin/env python3
"""Summarize every trial and pair; never pool request percentiles or filter outliers.

Usage: python3 analyze.py INPUT.json OUTPUT.json OUTPUT.md
"""
import hashlib
import json
import math
from pathlib import Path
import statistics
import sys


def sign_test(values, threshold):
    above = sum(v > threshold for v in values)
    below = sum(v < threshold for v in values)
    n = above + below
    p = min(1.0, 2 * sum(math.comb(n, k) for k in range(min(above, below) + 1)) / 2**n)
    return {"threshold_ratio": threshold, "above": above, "below": below,
            "ties": len(values) - n, "two_sided_p": p}


def analyze(source):
    report = json.loads(source.read_text())
    trials = report["trials"]
    assert report["ok"] and trials
    expected_trials = 2 * len(report["settings"]["cases"]) * report["settings"]["repetitions"]
    assert len(trials) == expected_trials
    for t in trials:
        assert t["complete"] and t["healthy_ok"] and t["successful"] == t["offered"]
        assert len(t["raw"]) == t["offered"]
        assert all(row["status"] == 200 for row in t["raw"])
        if t["scenario"] == "slow-body":
            assert t["opened_sockets"] == 520 and t["pending_sockets_before_reads"] == 32
            assert t["socket_refusals"] == {"503": 488} and t["readiness"] == 200
        for key in ("checks", "restart_checks"):
            c = t[key]
            assert c["admissions"] == c["expected"] and c["identical_replay"] and c["divergent_replay_409"]
        assert all(v == 0 for k, v in t["snapshot_preflight"].items() if k.endswith("refusals"))
    groups = []
    for scenario, workers in report["settings"]["cases"]:
        variants = {v: sorted((t for t in trials if (t["scenario"], t["workers"], t["variant"]) ==
                              (scenario, workers, v)), key=lambda t: t["repetition"])
                    for v in ("before", "after")}
        assert all(len(ts) == report["settings"]["repetitions"] for ts in variants.values())
        metrics = {"goodput": lambda t: t["goodput_successful_per_second"]}
        for kind in ("read", "write"):
            if kind in variants["before"][0]["per_kind"]:
                metrics[kind + "_p99_ms"] = lambda t, k=kind: t["per_kind"][k]["p99_ms"]
        group = {"scenario": scenario, "workers": workers, "metrics": {}}
        for name, get in metrics.items():
            before, after = ([get(t) for t in variants[v]] for v in ("before", "after"))
            pairs = [{"repetition": b["repetition"], "before": bv, "after": av, "ratio": av / bv}
                     for b, a, bv, av in zip(variants["before"], variants["after"], before, after)]
            assert all(b["repetition"] == a["repetition"] for b, a in zip(variants["before"], variants["after"]))
            mb, ma = statistics.median(before), statistics.median(after)
            group["metrics"][name] = {"before_median": mb, "after_median": ma,
                                      "median_change_percent": 100 * (ma / mb - 1),
                                      "before_min": min(before), "before_max": max(before),
                                      "after_min": min(after), "after_max": max(after), "pairs": pairs}
        if scenario == "write":
            group["primary_threshold_test"] = sign_test([p["ratio"] for p in group["metrics"]["goodput"]["pairs"]], 0.97)
        if (scenario, workers) == ("mix", 8):
            group["primary_threshold_test"] = sign_test([p["ratio"] for p in group["metrics"]["write_p99_ms"]["pairs"]], 1.05)
        groups.append(group)
    return {"source_sha256": hashlib.sha256(source.read_bytes()).hexdigest(), "platform": report["platform"],
            "binaries": report["binaries"], "settings": report["settings"],
            "trials": len(trials), "timed_successful": sum(t["successful"] for t in trials), "groups": groups}


def markdown(result):
    lines = ["# Complete comparative results", "", "Medians of per-trial metrics; no pooled p99 or exclusions.", "",
             "| Scenario/workers | Read p99 ms before → after | Write p99 ms before → after | Goodput before → after | Change |",
             "| --- | ---: | ---: | ---: | ---: |"]
    for g in result["groups"]:
        m = g["metrics"]
        def cell(name):
            v = m.get(name)
            return f'{v["before_median"]:.3f} → {v["after_median"]:.3f}' if v else "—"
        lines.append(f'| {g["scenario"]}/{g["workers"]} | {cell("read_p99_ms")} | {cell("write_p99_ms")} | {cell("goodput")} | {m["goodput"]["median_change_percent"]:+.2f}% |')
    lines += ["", "## Every paired repetition", "", "Ratios are candidate/baseline. All maxima are retained in the JSON summary and raw campaign."]
    for g in result["groups"]:
        lines += ["", f'### {g["scenario"]}/{g["workers"]}', "",
                  "| Metric | Paired ratios in repetition order | Baseline range | Candidate range |",
                  "| --- | --- | ---: | ---: |"]
        for name, m in g["metrics"].items():
            ratios = ", ".join(f'{p["ratio"]:.4f}' for p in m["pairs"])
            lines.append(f'| {name} | {ratios} | {m["before_min"]:.3f}–{m["before_max"]:.3f} | {m["after_min"]:.3f}–{m["after_max"]:.3f} |')
        if "primary_threshold_test" in g:
            lines += ["", "Predeclared primary threshold sign test: `" + json.dumps(g["primary_threshold_test"], sort_keys=True) + "`."]
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    source, output, table = map(Path, sys.argv[1:])
    result = analyze(source)
    output.write_text(json.dumps(result, indent=2) + "\n")
    table.write_text(markdown(result))
    print(f'{result["trials"]} trials; {result["timed_successful"]} timed requests succeeded; all correctness checks passed')
