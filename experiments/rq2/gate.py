"""Merge-time test gate: would running the tests already in the tree catch silent breaks?

For every landing a tool merged cleanly, the gate refuses if a visible test (base tests plus
the tests each agent wrote for its own issue) passed on both inputs but fails on the merged tree
(`visible_broken`), or the tree still has conflict markers. Truth is the WRONG outcome: a clean
merge that broke a hidden acceptance test or a visible test that passed on both inputs. The gate
sees only visible tests. WRONG landings that broke only hidden tests are what it misses.

The analysis is per landing and first-order. A gated refusal would change later merge inputs, so
the counts after the first catch in a sequence are an approximation, not a replay.

    gate.py <results dir> [<results dir> ...]
"""
from __future__ import annotations

import json
import random
import sys
from collections import Counter, defaultdict
from pathlib import Path

TOOLS = ("git", "mergiraf", "lattice")


def rows(res: Path):
    """Yield (sequence, landing) for every non-noop landing."""
    for p in sorted(res.glob("landings/*/s*/n*/*/sequence.json")):
        s = json.loads(p.read_text())
        for r in s["landings"]:
            if r["outcome"] != "noop":
                yield s, r


def analyse(res_dirs: list[Path], n: int | None) -> dict:
    """Confusion matrix of the gate against hidden-test truth, per tool."""
    out = {}
    units = defaultdict(list)
    for res in res_dirs:
        for s, r in rows(res):
            if n is not None and s["n"] != n:
                continue
            units[(res.name, s["group"], s["seed"])].append((s["tool"], r))
    for tool in TOOLS:
        c = Counter()
        for items in units.values():
            for t, r in items:
                if t != tool:
                    continue
                c["landings"] += 1
                if r.get("verdict") != "clean":
                    c["tool_refused"] += 1
                    continue
                bad = r["outcome"] == "WRONG"
                gate = bool(r["visible_broken"] or r["eval"].get("markers"))
                if not bad:
                    c["tn"] += 1
                elif gate:
                    c["tp"] += 1
                    c["tp_visible_only" if not r["broken_issues"] else "tp_hidden_too"] += 1
                else:
                    c["fn"] += 1
        L = c["landings"] or 1
        bad_total = c["tp"] + c["fn"]
        out[tool] = {
            "landings": c["landings"],
            "wrong": bad_total,
            "caught": c["tp"], "caught_also_hidden": c["tp_hidden_too"],
            "caught_visible_only": c["tp_visible_only"], "missed": c["fn"],
            "recall": round(100 * c["tp"] / bad_total, 1) if bad_total else None,
            "silent_bad_rate_without_gate": round(100 * bad_total / L, 1),
            "silent_bad_rate_with_gate": round(100 * c["fn"] / L, 1),
            "refusal_rate_without_gate": round(100 * c["tool_refused"] / L, 1),
            "refusal_rate_with_gate": round(100 * (c["tool_refused"] + c["tp"]) / L, 1),
        }
    out["_ci"] = bootstrap(units)
    return out


def bootstrap(units: dict, reps: int = 5000, seed: int = 3) -> dict:
    """95% CI of the with-gate silent-bad rate per tool, resampling (set, group, seed) units."""
    keys = list(units)
    rng = random.Random(seed)
    draws = defaultdict(list)
    for _ in range(reps):
        pick = rng.choices(keys, k=len(keys))
        for tool in TOOLS:
            L = fn = 0
            for k in pick:
                for t, r in units[k]:
                    if t == tool:
                        L += 1
                        fn += (r["outcome"] == "WRONG" and not r["visible_broken"]
                               and not r["eval"].get("markers"))
            draws[tool].append(100 * fn / L if L else 0.0)
    ci = {}
    for tool, xs in draws.items():
        xs.sort()
        ci[tool] = [round(xs[int(0.025 * reps)], 1), round(xs[int(0.975 * reps)], 1)]
    return ci


def main() -> int:
    res_dirs = [Path(a).resolve() for a in sys.argv[1:]]
    report = {}
    for n in (None, 8):
        a = analyse(res_dirs, n)
        key = "all_N" if n is None else f"N={n}"
        report[key] = a
        print(f"\n== {' + '.join(d.name for d in res_dirs)}  [{key}]")
        print(f"  {'tool':<9} {'land':>5} {'WRONG':>5} {'caught':>6} {'(vis-only)':>10} {'missed':>6} "
              f"{'recall':>7} {'silent% no gate':>15} {'with gate [CI]':>20} {'refuse% no->with':>18}")
        for t in TOOLS:
            m = a[t]
            ci = a["_ci"][t]
            print(f"  {t:<9} {m['landings']:>5} {m['wrong']:>5} {m['caught']:>6} {m['caught_visible_only']:>10} "
                  f"{m['missed']:>6} {str(m['recall']):>7} {m['silent_bad_rate_without_gate']:>14}% "
                  f"{m['silent_bad_rate_with_gate']:>8}% {str(ci):>11} "
                  f"{m['refusal_rate_without_gate']:>8}%->{m['refusal_rate_with_gate']}%")
    out = res_dirs[0] / ("gate.json" if len(res_dirs) == 1 else "gate_pooled.json")
    out.write_text(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
