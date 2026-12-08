"""RQ3: what a refused merge vs a silently wrong merge costs a team of agents.

Cost of a refusal (C_u): resolver turns and dollars actually spent.
Cost of a wrong merge (C_w): the work it destroyed. Each WRONG landing breaks issues whose
hidden tests passed before. Redoing one issue costs what the agent originally spent to solve it,
measured per issue from the branch records. An undetected break has no resolver turns at all;
its cost lands on whoever finds it later. So k = C_w / C_u is the redo cost of the lost issues
divided by the resolution cost of one refusal. This is a lower bound, because the break must
also be noticed and diagnosed before anyone redoes the work.
"""
from __future__ import annotations

import json
import random
import statistics
import sys
from collections import defaultdict
from pathlib import Path

RESULTS = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parent / "results"


def main() -> int:
    solve = {}
    for p in RESULTS.glob("branches/*/s*/*/record.json"):
        r = json.loads(p.read_text())
        solve[(r["group"], r["seed"], r["issue"])] = r["agent"]
    refusals, wrongs = [], []
    for p in RESULTS.glob("landings/*/s*/n*/*/sequence.json"):
        s = json.loads(p.read_text())
        if s["tool"] not in ("git", "mergiraf", "lattice"):
            continue
        for row in s["landings"]:
            if "resolver" in row:
                refusals.append({"tool": s["tool"], "turns": row["resolver"]["turns"],
                                 "cost": row["resolver"]["cost"],
                                 "tokens": row["resolver"]["prompt_tokens"] + row["resolver"]["completion_tokens"],
                                 "ok": row["outcome"] == "refused_ok", "unit": (s["group"], s["seed"])})
            if row["outcome"] == "WRONG":
                lost = row["broken_issues"]
                redo = [solve[(s["group"], s["seed"], j)] for j in lost if (s["group"], s["seed"], j) in solve]
                wrongs.append({"tool": s["tool"], "lost": len(lost),
                               "turns": sum(a["turns"] for a in redo),
                               "cost": sum(a["cost"] for a in redo),
                               "tokens": sum(a["prompt_tokens"] + a["completion_tokens"] for a in redo),
                               "unit": (s["group"], s["seed"])})

    def k_of(refs, wrs, key):
        cu = statistics.mean(r[key] for r in refs)
        cw = statistics.mean(w[key] for w in wrs)
        return cw / cu if cu else float("nan"), cu, cw

    out = {"n_refusals": len(refusals), "n_wrong": len(wrongs),
           "refusal_resolved_ok": round(100 * sum(r["ok"] for r in refusals) / len(refusals), 1),
           "mean_issues_lost_per_wrong": round(statistics.mean(w["lost"] for w in wrongs), 2)}
    units = sorted({r["unit"] for r in refusals} | {w["unit"] for w in wrongs})
    rng = random.Random(11)
    for key in ("turns", "tokens", "cost"):
        k, cu, cw = k_of(refusals, wrongs, key)
        draws = []
        for _ in range(5000):
            pick = rng.choices(units, k=len(units))
            cnt = defaultdict(int)
            for u in pick:
                cnt[u] += 1
            rr = [r for r in refusals for _ in range(cnt[r["unit"]])]
            ww = [w for w in wrongs for _ in range(cnt[w["unit"]])]
            if rr and ww:
                draws.append(k_of(rr, ww, key)[0])
        draws.sort()
        out[f"k_{key}"] = {"k": round(k, 2), "C_refusal": round(cu, 4), "C_wrong": round(cw, 4),
                           "ci95": [round(draws[int(0.025 * len(draws))], 2),
                                    round(draws[int(0.975 * len(draws))], 2)]}
    # Break-even: tool A beats tool B on total cost when (refusal_A - refusal_B) * C_u <
    # (wrong_B - wrong_A) * C_w, i.e. when extra refusals per avoided WRONG < k.
    print(json.dumps(out, indent=2))
    (RESULTS / "rq3.json").write_text(json.dumps(out, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
