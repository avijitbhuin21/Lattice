"""RQ2 report: per-tool landing outcomes, resolver cost (RQ3's k), and bootstrap CIs.

Unit of resampling is the (group, seed) pair: all N and tools for one pair share the same
branches, so they are not independent observations.
"""
from __future__ import annotations

import json
import random
import sys
from collections import defaultdict
from pathlib import Path

RESULTS = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parent / "results"
TOOLS = ("git", "mergiraf", "lattice")
ALL_TOOLS = ("git", "mergiraf", "lattice", "mergiraf+gate", "lattice+gate")
PAIRS = (("lattice", "git"), ("lattice", "mergiraf"), ("mergiraf", "git"),
         ("lattice+gate", "lattice"), ("mergiraf+gate", "mergiraf"),
         ("lattice+gate", "mergiraf+gate"))


def load() -> list[dict]:
    """Every completed landing sequence."""
    return [json.loads(p.read_text()) for p in sorted(RESULTS.glob("landings/*/s*/n*/*/sequence.json"))]


def branch_stats() -> dict:
    """Solve rate and cost of the solving agents."""
    recs = [json.loads(p.read_text()) for p in RESULTS.glob("branches/*/s*/*/record.json")]
    solved = sum(r["eval"]["issues"][r["issue"]] for r in recs)
    return {"branches": len(recs), "solved": solved,
            "solve_rate": round(100 * solved / len(recs), 1) if recs else None,
            "cost": round(sum(r["agent"]["cost"] for r in recs), 4),
            "mean_turns": round(sum(r["agent"]["turns"] for r in recs) / len(recs), 1) if recs else None}


def metrics(seqs: list[dict]) -> dict:
    """Aggregate landing outcomes for one set of sequences."""
    c = defaultdict(int)
    resolver_turns = resolver_cost = 0.0
    final_ok = final_total = 0
    for s in seqs:
        for r in s["landings"]:
            c[r["outcome"]] += 1
            if "resolver" in r:
                resolver_turns += r["resolver"]["turns"]
                resolver_cost += r["resolver"]["cost"]
        final_total += len(s["final"]["issues"])
        final_ok += sum(s["final"]["issues"].values())
    landings = sum(v for k, v in c.items() if k != "noop")
    refused = c["refused_ok"] + c["refused_broken"]
    bad = c["WRONG"] + c["refused_broken"]
    return {"landings": landings, "clean_ok": c["clean_ok"], "WRONG": c["WRONG"],
            "refused": refused, "refused_ok": c["refused_ok"],
            "refused_broken": c["refused_broken"],
            "wrong_rate": 100 * c["WRONG"] / landings if landings else 0.0,
            "refusal_rate": 100 * refused / landings if landings else 0.0,
            "broken_rate": 100 * bad / landings if landings else 0.0,
            "final_issue_survival": 100 * final_ok / final_total if final_total else 0.0,
            "resolver_turns_per_refusal": resolver_turns / refused if refused else 0.0,
            "resolver_cost": resolver_cost}


def bootstrap(seqs: list[dict], key: str, reps: int = 10000, seed: int = 7) -> dict:
    """95% CI of a metric per tool and of tool differences, resampling (group, seed) pairs."""
    units = defaultdict(list)
    for s in seqs:
        units[(s["group"], s["seed"])].append(s)
    ks = list(units)
    rng = random.Random(seed)
    draws = defaultdict(list)
    for _ in range(reps):
        pick = [s for u in rng.choices(ks, k=len(ks)) for s in units[u]]
        vals = {t: metrics([s for s in pick if s["tool"] == t])[key] for t in TOOLS}
        for t in TOOLS:
            draws[t].append(vals[t])
        for a, b in PAIRS:
            if a not in vals or b not in vals:
                continue
            draws[f"{a}-{b}"].append(vals[a] - vals[b])
    out = {}
    for k, xs in draws.items():
        xs.sort()
        lo, hi = xs[int(0.025 * (reps - 1))], xs[int(0.975 * (reps - 1))]
        out[k] = [round(lo, 1), round(hi, 1)]
    return out


def main() -> int:
    seqs = load()
    if not seqs:
        print("no landing results yet")
        return 1
    global TOOLS
    TOOLS = tuple(t for t in ALL_TOOLS if any(s["tool"] == t for s in seqs))
    report = {"branches": branch_stats(), "by_n": {}, "ci": {}}
    ledger = RESULTS / "ledger.jsonl"
    if ledger.exists():
        rows = [json.loads(l) for l in ledger.read_text().splitlines() if l.strip()]
        report["spend_usd"] = round(sum(r.get("cost", 0) for r in rows), 4)
    print(f"branches: {report['branches']}  spend: ${report.get('spend_usd')}")
    for n in sorted({s["n"] for s in seqs}):
        report["by_n"][n] = {}
        print(f"\nN={n}")
        print(f"  {'tool':<13} {'land':>5} {'ok':>4} {'WRONG':>6} {'refuse':>7} {'ref-brk':>8} "
              f"{'wrong%':>7} {'refuse%':>8} {'survive%':>9} {'res.turns':>9}")
        for t in TOOLS:
            m = metrics([s for s in seqs if s["n"] == n and s["tool"] == t])
            report["by_n"][n][t] = m
            print(f"  {t:<13} {m['landings']:>5} {m['clean_ok']:>4} {m['WRONG']:>6} "
                  f"{m['refused']:>7} {m['refused_broken']:>8} {m['wrong_rate']:>6.1f}% "
                  f"{m['refusal_rate']:>7.1f}% {m['final_issue_survival']:>8.1f}% "
                  f"{m['resolver_turns_per_refusal']:>9.1f}")
        sub = [s for s in seqs if s["n"] == n]
        if len({(s['group'], s['seed']) for s in sub}) >= 2:
            report["ci"][n] = {k: bootstrap(sub, k) for k in
                               ("wrong_rate", "broken_rate", "final_issue_survival")}
            for k, v in report["ci"][n].items():
                print(f"  95% CI {k}: " + "  ".join(f"{a}={b}" for a, b in v.items()))
    (RESULTS / "report.json").write_text(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
