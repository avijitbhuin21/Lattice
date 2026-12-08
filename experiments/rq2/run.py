"""RQ2 runner: generate agent branches once, then land them with each merge tool.

    run.py gen  --seeds 0 1 2 [--groups g ...] [--issues-per-group 8]
    run.py land --seeds 0 1 2 [--groups g ...] [--ns 2 4 8] [--tools git mergiraf lattice]

Every agent forks from the same base, so branches are tool-independent: they are generated once
and the N=2/4 conditions land a prefix of the same seeded order as N=8. Per landing we record
whether the tool merged cleanly, refused (conflict, or Lattice's check rejection), what the
resolver agent spent, and which previously-passing behaviour the result broke. A failure counts
against the merge only if it passed on BOTH inputs (main before, branch alone): the
"passes alone, fails together" rule.
"""
from __future__ import annotations

import argparse
import json
import random
import shutil
import sys
import threading
import traceback
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

from agent import run_agent
from llm import BudgetExceeded, Client
from merge import TOOLS, merge_tree
from oracle import ROOT, _has_markers as has_markers, copy_tree, evaluate, run_visible
from validate import hidden_file

HERE = Path(__file__).resolve().parent
TASKS = HERE / "tasks"
RESULTS = HERE / "results"
SOLVE_TURNS = 25
RESOLVE_TURNS = 15
_local = threading.local()


def cargo_target() -> Path:
    """Per-thread cargo target dir so parallel Rust builds don't block on one lock."""
    if not hasattr(_local, "target"):
        _local.target = ROOT / ".rustic" / "tmp" / "rq2-cargo" / threading.current_thread().name
        _local.target.mkdir(parents=True, exist_ok=True)
    return _local.target


def groups(names: list[str] | None) -> list[Path]:
    """Task group directories to run."""
    all_groups = sorted(p for p in TASKS.iterdir() if (p / "group.json").exists())
    return [g for g in all_groups if not names or g.name in names]


def meta(group: Path) -> dict:
    """A group's group.json."""
    return json.loads((group / "group.json").read_text())


def issue_text(group: Path, iid: str) -> str:
    """The issue as given to an agent."""
    return (group / "issues" / iid / "issue.md").read_text().strip()


def branch_dir(group: Path, seed: int, iid: str) -> Path:
    """Where one agent's branch and its record live."""
    return RESULTS / "branches" / group.name / f"s{seed}" / iid


def gen_one(client: Client, group: Path, seed: int, iid: str) -> str:
    """Run one solving agent on a fresh copy of the base repo and grade its branch."""
    out = branch_dir(group, seed, iid)
    if (out / "record.json").exists():
        return f"skip {group.name}/s{seed}/{iid}"
    lang = meta(group)["lang"]
    tree = out / "tree"
    if tree.exists():
        shutil.rmtree(tree)
    copy_tree(group / "repo", tree)
    task = f"Issue:\n\n{issue_text(group, iid)}"
    stats = run_agent(client, tree, lang, task, mode="solve",
                      tag={"phase": "gen", "group": group.name, "seed": seed, "issue": iid},
                      seed=seed * 1000, max_turns=SOLVE_TURNS, cargo_target=cargo_target())
    ev = evaluate(tree, lang, {iid: [hidden_file(group, iid)]}, cargo_target())
    rec = {"group": group.name, "seed": seed, "issue": iid, "agent": stats, "eval": ev,
           "unchanged": _same_tree(tree, group / "repo")}
    (out / "record.json").write_text(json.dumps(rec, indent=2))
    return (f"{group.name}/s{seed}/{iid}: solved={ev['issues'][iid]} visible={ev['visible']} "
            f"turns={stats['turns']} ${stats['cost']:.4f}")


def _same_tree(a: Path, b: Path) -> bool:
    """True if two trees have identical files and contents."""
    from merge import _files
    fa, fb = _files(a), _files(b)
    return fa == fb and all((a / f).read_bytes() == (b / f).read_bytes() for f in fa)


def landing_order(group: Path, seed: int) -> list[str]:
    """Seeded order of all 8 issues; N agents land its first N."""
    issues = list(meta(group)["issues"])
    random.Random(f"{group.name}:{seed}").shuffle(issues)
    return issues


def resolve_task(group: Path, landed: list[str], iid: str, m: dict) -> str:
    """Prompt for the agent that resolves a refused merge."""
    parts = ["The merge tool refused to merge the incoming branch into main automatically."]
    if m["conflicts"]:
        parts.append("Files with conflicts (they contain <<<<<<< / ======= / >>>>>>> markers; "
                     "'main' is the current main branch, 'incoming' is the branch):\n"
                     + "\n".join(f"- {c}" for c in m["conflicts"]))
    if m["defects"]:
        parts.append("The textual merge succeeded, but the merge tool's checks flagged these "
                     "problems in the combined code (dangling = a reference to a name the merge "
                     "removed; duplicate = defined twice; arity = call with an argument count no "
                     "definition accepts):\n" + "\n".join(f"- {d}" for d in m["defects"]))
    if m.get("gate_output"):
        parts.append("The merge was textually clean, but the repository's test suite fails on "
                     "the combined code even though it passed on main and on the incoming branch "
                     "separately. Test output (tail):\n" + m["gate_output"])
    if landed:
        parts.append("Main already contains finished work for these issues:\n"
                     + "\n".join(f"- {issue_text(group, j).splitlines()[0]}" for j in landed))
    parts.append(f"The incoming branch implements this issue:\n\n{issue_text(group, iid)}")
    return "\n\n".join(parts)


def land_sequence(client: Client, group: Path, seed: int, n: int, tool: str) -> str:
    """Land the first n branches of the seeded order onto main with one tool."""
    seq_dir = RESULTS / "landings" / group.name / f"s{seed}" / f"n{n}" / tool
    if (seq_dir / "sequence.json").exists():
        return f"skip {seq_dir.relative_to(RESULTS)}"
    lang = meta(group)["lang"]
    base = group / "repo"
    if seq_dir.exists():
        shutil.rmtree(seq_dir)
    seq_dir.mkdir(parents=True)
    main = seq_dir / "main_0"
    copy_tree(base, main)
    main_eval = {"visible": True, "issues": {}, "markers": False}
    landed: list[str] = []
    rows = []
    for k, iid in enumerate(landing_order(group, seed)[:n]):
        rec = json.loads((branch_dir(group, seed, iid) / "record.json").read_text())
        br = branch_dir(group, seed, iid) / "tree"
        br_ok, br_vis = rec["eval"]["issues"][iid], rec["eval"]["visible"]
        row = {"k": k, "issue": iid, "branch_solved": br_ok, "branch_visible": br_vis}
        if rec["unchanged"]:
            rows.append({**row, "outcome": "noop"})
            continue
        out = seq_dir / f"main_{k + 1}"
        base_tool, gated = tool.removesuffix("+gate"), tool.endswith("+gate")
        m = merge_tree(base_tool, base, main, br, out)
        if gated and m["verdict"] == "clean":
            # The gate sees only tests already in the tree; hidden tests live elsewhere.
            ok, test_out = run_visible(out, lang, cargo_target())
            if has_markers(out) or (main_eval["visible"] and br_vis and not ok):
                m = {"verdict": "gated", "conflicts": [], "defects": [],
                     "gate_output": test_out[-3000:]}
                row["gate_refused"] = True
        row["verdict"], row["conflicts"], row["defects"] = m["verdict"], m["conflicts"], m["defects"]
        if m["verdict"] != "clean":
            pre = seq_dir / f"premerge_{k + 1}"
            copy_tree(out, pre)
            row["resolver"] = run_agent(
                client, out, lang, resolve_task(group, landed, iid, m), mode="resolve",
                tag={"phase": "land", "group": group.name, "seed": seed, "n": n, "tool": tool,
                     "issue": iid}, seed=seed * 1000 + 500 + k, max_turns=RESOLVE_TURNS,
                cargo_target=cargo_target())
        hidden = {j: [hidden_file(group, j)] for j in landed + [iid]}
        ev = evaluate(out, lang, hidden, cargo_target())
        broken = [j for j in landed if main_eval["issues"].get(j) and not ev["issues"][j]]
        if br_ok and not ev["issues"][iid]:
            broken.append(iid)
        vis_broken = bool(main_eval["visible"] and br_vis and not ev["visible"])
        bad = bool(broken or vis_broken or ev["markers"])
        refused = m["verdict"] != "clean"
        row.update({"eval": ev, "broken_issues": broken, "visible_broken": vis_broken,
                    "outcome": ("refused_broken" if bad else "refused_ok") if refused
                    else ("WRONG" if bad else "clean_ok")})
        rows.append(row)
        main, main_eval = out, ev
        landed.append(iid)
    final_ok = {j: main_eval["issues"].get(j, False) for j in landed}
    summary = {"group": group.name, "lang": lang, "seed": seed, "n": n, "tool": tool,
               "order": landing_order(group, seed)[:n], "landings": rows,
               "final": {"visible": main_eval["visible"], "issues": final_ok,
                         "markers": main_eval["markers"]}}
    (seq_dir / "sequence.json").write_text(json.dumps(summary, indent=2))
    outcomes = [r["outcome"] for r in rows]
    return f"{seq_dir.relative_to(RESULTS)}: {outcomes}"


def _run_jobs(jobs, workers: int) -> int:
    """Run (callable, args) jobs in a pool; stop scheduling on budget exhaustion."""
    failures = 0
    with ThreadPoolExecutor(max_workers=workers) as ex:
        futs = {ex.submit(fn, *args): args for fn, *args in jobs}
        for f in as_completed(futs):
            try:
                print(f.result(), flush=True)
            except BudgetExceeded as e:
                print(f"BUDGET STOP: {e}", flush=True)
                for other in futs:
                    other.cancel()
                return 1
            except Exception:
                failures += 1
                print(f"ERROR {futs[f][1:]}:\n{traceback.format_exc()[-1500:]}", flush=True)
    return 1 if failures else 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("phase", choices=["gen", "land"])
    ap.add_argument("--seeds", type=int, nargs="+", default=[0])
    ap.add_argument("--groups", nargs="*")
    ap.add_argument("--issues", nargs="*", help="gen only: restrict to these issue ids")
    ap.add_argument("--ns", type=int, nargs="+", default=[2, 4, 8])
    ap.add_argument("--tools", nargs="+", default=list(TOOLS))
    ap.add_argument("--workers", type=int, default=8)
    ap.add_argument("--budget", type=float, default=30.0, help="hard USD cap across all runs")
    ap.add_argument("--model", default=None, help="override OPENROUTER_LLM_MODEL")
    ap.add_argument("--results", default=None, help="results directory (default: results/)")
    args = ap.parse_args()
    global RESULTS
    if args.results:
        RESULTS = Path(args.results).resolve()
    RESULTS.mkdir(exist_ok=True)
    client = Client(RESULTS / "ledger.jsonl", args.budget, model=args.model)
    print(f"model={client.model} spent_so_far=${client.spent:.4f} budget=${args.budget}")
    jobs = []
    for g in groups(args.groups):
        for s in args.seeds:
            if args.phase == "gen":
                need = landing_order(g, s)[:max(args.ns)]
                for iid in need:
                    if not args.issues or iid in args.issues:
                        jobs.append((gen_one, client, g, s, iid))
            else:
                for n in args.ns:
                    for t in args.tools:
                        jobs.append((land_sequence, client, g, s, n, t))
    rc = _run_jobs(jobs, args.workers)
    print(f"spent total ${client.spent:.4f}")
    return rc


if __name__ == "__main__":
    sys.exit(main())
