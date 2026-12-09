#!/usr/bin/env python3
"""Markdown report of a compare-bench output directory.

Per run: cost, tokens, time, hidden acceptance tests, and the completeness
score (0-100) = acceptance (50 x passed/total) + score.py's thoroughness (25),
own suite (10) and traceability (15).

Per method (median of its runs):
  weighted tokens  input + 1.25 x cache write + 0.1 x cache read + 5 x output,
                   the ratios of Anthropic's list prices, so tokens of
                   different kinds add up to something proportional to cost
                   for any model priced the same way
  efficiency       completeness points per million weighted tokens
  overall          0.6 x completeness + 0.4 x efficiency relative to the most
                   efficient method of the same model (100 = most efficient)

Usage: report.py --out DIR --methods "a b" --runs N --model M --provider P
"""
import argparse
import json
import os
import re
import statistics


def read(path, default=""):
    try:
        return open(path, encoding="utf-8").read()
    except OSError:
        return default


def tsv(path):
    out = {}
    for line in read(path).splitlines()[1:]:
        k, _, v = line.partition("\t")
        try:
            out[k] = float(v)
        except ValueError:
            pass
    return out


def hidden(path):
    text = read(path)
    m = re.search(r"^Ran (\d+)", text, re.M)
    if not m:
        return 0, 21
    ran = int(m.group(1))
    bad = sum(int(x) for x in re.findall(r"(?:failures|errors)=(\d+)", text))
    return ran - bad, ran


def run_row(out, tag, provider):
    j = {}
    try:
        j = json.loads(read(os.path.join(out, tag + ".json"), "{}") or "{}")
    except json.JSONDecodeError:
        pass
    t = tsv(os.path.join(out, tag + ".tsv"))
    try:
        sc = json.loads(read(os.path.join(out, tag + ".score.json"), "{}") or "{}")
    except json.JSONDecodeError:
        sc = {}
    passed, total = hidden(os.path.join(out, tag + ".hidden"))
    pts = sc.get("points", {})
    acceptance = 50 * passed / total if total else 0
    complete = acceptance + pts.get("thoroughness", 0) + pts.get("own_suite", 0) + pts.get("traceability", 0)
    wtok = (t.get("input_tokens", 0) + 1.25 * t.get("cache_creation_input_tokens", 0)
            + 0.1 * t.get("cache_read_input_tokens", 0) + 5 * t.get("output_tokens", 0))
    secs = float(read(os.path.join(out, tag + ".secs"), "0") or 0)
    tr = sc.get("traceability", {})
    return {
        "cost": j.get("total_cost_usd") if provider == "anthropic" else None,
        "turns": j.get("num_turns"),
        "input": t.get("input_tokens", 0), "cw": t.get("cache_creation_input_tokens", 0),
        "cr": t.get("cache_read_input_tokens", 0), "output": t.get("output_tokens", 0),
        "wtok": wtok, "minutes": secs / 60,
        "hidden": f"{passed}/{total}", "acceptance": acceptance,
        "killed": len(sc.get("mutants_killed", [])), "mutants": sc.get("mutants_total", 10),
        "own": "pass" if sc.get("own_suite_ok") else "fail",
        "trace": "".join(c for c, k in (("S", "spec"), ("P", "plan"), ("T", "tasks")) if tr.get(k)) or "–",
        "complete": complete,
    }


def med(xs):
    xs = [x for x in xs if x is not None]
    return statistics.median(xs) if xs else None


def fmt(x, nd=1):
    if x is None:
        return "n/a"
    return f"{x:,.{nd}f}"


def main():
    ap = argparse.ArgumentParser()
    for a in ("out", "methods", "model", "provider"):
        ap.add_argument("--" + a, required=True)
    ap.add_argument("--runs", type=int, required=True)
    o = ap.parse_args()
    methods = o.methods.split()
    rows = {m: [run_row(o.out, f"{m}-{n}", o.provider) for n in range(1, o.runs + 1)] for m in methods}

    print(f"# Compare bench: {o.model} via {o.provider}, {o.runs} run(s) per method\n")
    print("## Runs\n")
    print("| method | run | cost USD | input | cache write | cache read | output | turns | min | hidden tests | mutants killed | own suite | spec/plan/tasks | completeness |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---:|")
    for m in methods:
        for n, r in enumerate(rows[m], 1):
            print(f"| {m} | {n} | {fmt(r['cost'], 2)} | {r['input']:,.0f} | {r['cw']:,.0f} | {r['cr']:,.0f} | "
                  f"{r['output']:,.0f} | {r['turns'] or '?'} | {r['minutes']:.1f} | {r['hidden']} | "
                  f"{r['killed']}/{r['mutants']} | {r['own']} | {r['trace']} | {r['complete']:.1f} |")

    summary = {}
    for m in methods:
        rs = rows[m]
        c = med([r["complete"] for r in rs])
        w = med([r["wtok"] for r in rs])
        summary[m] = {
            "complete": c, "cost": med([r["cost"] for r in rs]), "wtok": w,
            "minutes": med([r["minutes"] for r in rs]),
            "acceptance": med([r["acceptance"] for r in rs]),
            "eff": (c / (w / 1e6)) if w else None,
        }
    best = max((s["eff"] for s in summary.values() if s["eff"]), default=None)
    for s in summary.values():
        rel = 100 * s["eff"] / best if best and s["eff"] else 0
        s["rel"] = rel
        s["overall"] = 0.6 * (s["complete"] or 0) + 0.4 * rel
    print("\n## Per method (median of runs)\n")
    print("| rank | method | completeness /100 | acceptance /50 | cost USD | weighted tokens | minutes | points per $ | points per 1M weighted tokens | efficiency (best = 100) | overall /100 |")
    print("|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for i, (m, s) in enumerate(sorted(summary.items(), key=lambda kv: -kv[1]["overall"]), 1):
        ppd = (s["complete"] / s["cost"]) if s["cost"] else None
        print(f"| {i} | {m} | {fmt(s['complete'])} | {fmt(s['acceptance'])} | {fmt(s['cost'], 2)} | "
              f"{fmt(s['wtok'], 0)} | {fmt(s['minutes'])} | {fmt(ppd)} | {fmt(s['eff'])} | {fmt(s['rel'], 0)} | "
              f"{fmt(s['overall'])} |")
    print("\nCompleteness = hidden acceptance tests (50) + mutants killed by the agent's own tests (25) + "
          "own suite passes (10) + spec, plan and task list written (15). Weighted tokens = input + 1.25 x "
          "cache write + 0.1 x cache read + 5 x output. Overall = 0.6 x completeness + 0.4 x efficiency.")
    with open(os.path.join(o.out, "summary.json"), "w", encoding="utf-8") as f:
        json.dump({"model": o.model, "provider": o.provider, "runs": rows, "methods": summary}, f, indent=1)


if __name__ == "__main__":
    main()
