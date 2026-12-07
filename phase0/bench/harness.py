"""Tier A measurement harness: replay a pinned corpus through every engine and control.

Reconstructs the measurement that produced `MERGE-FEASIBILITY.md` §8-§11 and
`phase0/RESULTS.md` §3, which previously lived in a deleted scratch file. Three
properties are load-bearing and must not be "simplified" away:

1. Every engine is categorised by the SAME `categorize()` call, so no engine can
   look better because it was scored by different code. The Rust engine is scored
   from the merged text emitted by `corpus-merge`, not by its own classifier.
2. Trivial policies (`all_ours`, `all_theirs`, `all_union`) are computed on every
   run and printed beside the solve rates. A solve rate published without them is
   an artifact: `all_ours` destroys half of every change and still scores ~23%.
3. `refcheck` is reported with the human's own commit as the false-positive
   control. Humans flag at ~16%, so this metric is a control, not a claim.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from structural import refcheck
from structural.linemerge import Hunk, line_merge, parse_markers, render
from structural.parsers import structurally_equal
from structural.structural_merge import merge_file as py_merge_file

EXT_FOR_LANG = {"rust": "rs", "typescript": "ts", "tsx": "tsx",
                "javascript": "js", "python": "py"}
SOLVED = {"Exact", "Format"}
CONTROL_POLICIES = ("all_ours", "all_theirs", "all_union")


def load_cases(corpus_root: Path) -> list[dict]:
    """Read every case directory in the corpus into memory."""
    cases = []
    for repo_dir in sorted(p for p in corpus_root.iterdir() if p.is_dir()):
        for case_dir in sorted(p for p in repo_dir.iterdir() if (p / "meta.json").exists()):
            meta = json.loads((case_dir / "meta.json").read_text(encoding="utf-8"))
            lang = meta["lang"]
            ext = EXT_FOR_LANG.get(lang)
            if ext is None:
                continue
            try:
                sides = {}
                for name in ("base", "left", "right", "actual"):
                    with (case_dir / f"{name}.{ext}").open(encoding="utf-8", newline="") as fh:
                        sides[name] = fh.read()
            except FileNotFoundError:
                continue
            cases.append({"case": f"{repo_dir.name}/{case_dir.name}", "repo": repo_dir.name,
                          "lang": lang, "path": meta.get("path", ""), **sides})
    return cases


def categorize(lang: str, clean: bool, text: str | None, actual: str,
               parse_fallback: bool = False) -> str:
    """Assign the Mergiraf-compatible category for one replay."""
    if parse_fallback:
        return "Parse"
    if not clean or text is None:
        return "Conflict"
    if text == actual:
        return "Exact"
    try:
        if structurally_equal(lang, text, actual):
            return "Format"
    except Exception:
        pass
    return "Differ"


def differ_kind(text: str, actual: str) -> str:
    """Split a clean-but-different merge into a pure reordering versus a content difference.

    A merge that emits exactly the human's lines in a different order is a different kind of
    result from one that emits different code, but `Differ` conflates them. Both passes that
    can reorder (`commutative_insert`, Tier R) only fire inside containers declared
    order-insensitive by `commutative_parents`, so a reordering there preserves meaning while
    a content difference may not.
    """
    ours = Counter(ln.rstrip() for ln in text.splitlines() if ln.strip())
    theirs = Counter(ln.rstrip() for ln in actual.splitlines() if ln.strip())
    return "reorder" if ours == theirs else "content"


def run_lattice_py(case: dict) -> tuple[str, str | None]:
    """Merge one case with the phase-0 Python prototype."""
    try:
        out = py_merge_file(case["lang"], case["base"], case["left"], case["right"])
    except Exception:
        return "Panic", None
    cat = categorize(case["lang"], out.status == "clean", out.text, case["actual"],
                     out.status == "parse_fallback")
    return cat, (out.text if out.status == "clean" else None)


def run_git(case: dict) -> tuple[str, str | None]:
    """Merge one case with git's line merge."""
    try:
        code, text = line_merge(case["base"], case["left"], case["right"])
    except Exception:
        return "Panic", None
    if code != 0 or "<<<<<<<" in text:
        return "Conflict", None
    return categorize(case["lang"], True, text, case["actual"]), text


def run_mergiraf(case: dict, exe: str, tmp: Path) -> tuple[str, str | None]:
    """Merge one case with Mergiraf as an external process."""
    ext = EXT_FOR_LANG[case["lang"]]
    tmp.mkdir(parents=True, exist_ok=True)
    paths = {}
    for name in ("base", "left", "right"):
        p = tmp / f"{name}.{ext}"
        p.write_text(case[name], encoding="utf-8", newline="")
        paths[name] = p
    try:
        proc = subprocess.run(
            [exe, "merge", str(paths["base"]), str(paths["left"]), str(paths["right"]),
             "-t", "10000"],
            capture_output=True, encoding="utf-8", errors="replace", timeout=30)
    except subprocess.TimeoutExpired:
        return "Conflict", None
    except Exception:
        return "Panic", None
    if proc.returncode not in (0, 1):
        return "Panic", None
    if proc.returncode == 1 or "<<<<<<<" in proc.stdout:
        return "Conflict", None
    return categorize(case["lang"], True, proc.stdout, case["actual"]), proc.stdout


def hunk_candidates(hunk: Hunk) -> dict[str, list[str]]:
    """The per-hunk resolutions a merge policy could pick from."""
    return {"ours": hunk.ours, "theirs": hunk.theirs,
            "union": hunk.ours + hunk.theirs, "union_rev": hunk.theirs + hunk.ours,
            "base": hunk.base, "drop": []}


def apply_policy(case: dict, which: str) -> str | None:
    """Resolve every conflict hunk with one uniform choice."""
    key = {"all_ours": "ours", "all_theirs": "theirs", "all_union": "union"}[which]
    try:
        _, marked = line_merge(case["base"], case["left"], case["right"])
        doc = parse_markers(marked)
    except Exception:
        return None
    resolved = [hunk_candidates(seg)[key] if isinstance(seg, Hunk) else seg for seg in doc]
    trailing = case["left"].endswith("\n") or case["right"].endswith("\n")
    try:
        return render(resolved, trailing)
    except Exception:
        return None


def classify_reachability(case: dict) -> dict:
    """Ask whether the human's commit is expressible as per-hunk candidate choices.

    Exact search with prefix pruning: a partial assignment whose rendered lines
    already diverge from the human's cannot be completed into a match, so whole
    subtrees are discarded instead of enumerating 6^hunks combinations.
    """
    try:
        _, marked = line_merge(case["base"], case["left"], case["right"])
        doc = parse_markers(marked)
    except Exception:
        return {"reachable": False, "uniform": None, "hunks": 0, "error": True}

    hunks = [seg for seg in doc if isinstance(seg, Hunk)]
    target = case["actual"].splitlines()

    uniform = None
    for name in ("ours", "theirs", "union", "union_rev", "base", "drop"):
        lines: list[str] = []
        for seg in doc:
            lines.extend(hunk_candidates(seg)[name] if isinstance(seg, Hunk) else seg)
        if lines == target:
            uniform = name
            break

    found = uniform is not None
    exhausted = False
    if not found and hunks:
        budget = [200_000]

        def search(idx: int, acc: list[str]) -> bool:
            if budget[0] <= 0:
                return False
            budget[0] -= 1
            if acc != target[:len(acc)]:
                return False
            if idx == len(doc):
                return acc == target
            seg = doc[idx]
            if not isinstance(seg, Hunk):
                return search(idx + 1, acc + seg)
            for cand in hunk_candidates(seg).values():
                if search(idx + 1, acc + cand):
                    return True
            return False

        found = search(0, [])
        exhausted = budget[0] <= 0 and not found

    imports_only = all(
        all(ln.strip().startswith(("use ", "import ", "from ", "pub use ", "export ")) or not ln.strip()
            for ln in (h.ours + h.theirs + h.base))
        for h in hunks) if hunks else False

    lang = case["lang"]
    novel_unsupported = lang not in refcheck.DEF_NAME_TYPES
    if novel_unsupported:
        novel = False
    else:
        inputs = set()
        for name in ("base", "left", "right"):
            inputs |= identifiers(lang, case[name])
        novel = bool(identifiers(lang, case["actual"]) - inputs) and not found

    return {"reachable": found, "uniform": uniform, "hunks": len(hunks),
            "imports_only": imports_only, "novel_identifiers": novel,
            "novel_unsupported": novel_unsupported,
            "neither": not found and not novel and not novel_unsupported,
            "search_exhausted": exhausted}


def identifiers(lang: str, text: str) -> set[str]:
    """Every identifier-ish leaf in a file, for the novelty comparison."""
    try:
        return refcheck.defined_names(lang, text) | refcheck.referenced_names(lang, text)
    except Exception:
        return set()


def refcheck_flagged(lang: str, base: str, merged: str) -> bool:
    """True when names vanish from the merge yet stay referenced (name-based, noisy)."""
    if lang not in refcheck.DEF_NAME_TYPES:
        return False
    try:
        return bool(refcheck.hidden_conflicts(lang, {"f": base}, {"f": merged}))
    except Exception:
        return False


def load_rust_verdicts(path: Path, cases: dict[str, dict]) -> dict[str, tuple[str, str | None]]:
    """Categorise the Rust engine's emitted merge text with the shared categoriser."""
    out = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        row = json.loads(line)
        case = cases.get(row["case"])
        if case is None:
            continue
        status = row.get("status")
        if status == "clean":
            cat = categorize(case["lang"], True, row.get("text"), case["actual"])
            out[row["case"]] = (cat, row.get("text"))
        elif status == "parse_fallback":
            out[row["case"]] = ("Parse", None)
        elif status == "panic":
            out[row["case"]] = ("Panic", None)
        else:
            out[row["case"]] = ("Conflict", None)
    return out


def normalize_recorded_case(raw: str) -> str:
    """Map a recorded case path onto a `<repo>/<case>` id."""
    parts = raw.replace("\\", "/").rstrip("/").split("/")
    return "/".join(parts[-2:])


def summarize(name: str, verdicts: dict[str, tuple[str, str | None]], total: int,
              by_id: dict[str, dict]) -> dict:
    """Solve rate, silent-wrong count and precision for one engine."""
    cats = Counter(v[0] for v in verdicts.values())
    clean = sum(cats[c] for c in ("Exact", "Format", "Differ"))
    solved = sum(cats[c] for c in SOLVED)
    kinds = Counter(
        differ_kind(text, by_id[cid]["actual"])
        for cid, (cat, text) in verdicts.items() if cat == "Differ" and text is not None)
    return {"engine": name, "n": total, "categories": dict(cats), "clean_outputs": clean,
            "solved": solved,
            "solve_rate": round(100.0 * solved / total, 1) if total else 0.0,
            "silently_wrong": cats["Differ"],
            "silently_wrong_rate": round(100.0 * cats["Differ"] / total, 1) if total else 0.0,
            "wrong_reorder": kinds["reorder"],
            "wrong_content": kinds["content"],
            "precision": round(100.0 * solved / clean, 1) if clean else None,
            "precision_mod_order": (round(100.0 * (solved + kinds["reorder"]) / clean, 1)
                                    if clean else None)}


def case_indicators(verdicts: dict[str, tuple[str, str | None]], order: list[str],
                    by_id: dict[str, dict]) -> dict[str, list[int]]:
    """Per-case 0/1 indicators (solved, clean, wrong, wrong_content) in a fixed case order."""
    ind: dict[str, list[int]] = {"solved": [], "clean": [], "wrong": [], "wrong_content": []}
    for cid in order:
        cat, text = verdicts[cid]
        ind["solved"].append(int(cat in SOLVED))
        ind["clean"].append(int(cat in ("Exact", "Format", "Differ")))
        ind["wrong"].append(int(cat == "Differ"))
        ind["wrong_content"].append(int(
            cat == "Differ" and text is not None
            and differ_kind(text, by_id[cid]["actual"]) == "content"))
    return ind


def _rates(ind: dict[str, list[int]], idx: list[int]) -> dict[str, float | None]:
    """Rates in percent for one resample of case indices."""
    n = len(idx)
    s = sum(ind["solved"][i] for i in idx)
    c = sum(ind["clean"][i] for i in idx)
    return {"solve_rate": 100.0 * s / n,
            "silently_wrong_rate": 100.0 * sum(ind["wrong"][i] for i in idx) / n,
            "wrong_content_rate": 100.0 * sum(ind["wrong_content"][i] for i in idx) / n,
            "precision": 100.0 * s / c if c else None}


def _pct(xs: list[float], q: float) -> float:
    """Percentile of a sorted list (nearest-rank)."""
    return xs[min(len(xs) - 1, max(0, int(round(q * (len(xs) - 1)))))]


def bootstrap(engines_ind: dict[str, dict[str, list[int]]], groups: list[str],
              pairs: list[tuple[str, str]], reps: int, seed: int, cluster: bool) -> dict:
    """Percentile 95% CIs per engine and paired differences, resampling cases or repos."""
    import random
    rng = random.Random(seed)
    n = len(groups)
    by_group: dict[str, list[int]] = {}
    for i, g in enumerate(groups):
        by_group.setdefault(g, []).append(i)
    keys = list(by_group)
    metrics = ("solve_rate", "silently_wrong_rate", "wrong_content_rate", "precision")
    draws = {e: {m: [] for m in metrics} for e in engines_ind}
    diffs = {f"{a} - {b}": {m: [] for m in metrics} for a, b in pairs}
    for _ in range(reps):
        if cluster:
            idx = [i for g in rng.choices(keys, k=len(keys)) for i in by_group[g]]
        else:
            idx = rng.choices(range(n), k=n)
        r = {e: _rates(ind, idx) for e, ind in engines_ind.items()}
        for e in engines_ind:
            for m in metrics:
                if r[e][m] is not None:
                    draws[e][m].append(r[e][m])
        for a, b in pairs:
            for m in metrics:
                if r[a][m] is not None and r[b][m] is not None:
                    diffs[f"{a} - {b}"][m].append(r[a][m] - r[b][m])

    def ci(xs: list[float]) -> dict | None:
        if not xs:
            return None
        xs.sort()
        return {"lo": round(_pct(xs, 0.025), 1), "hi": round(_pct(xs, 0.975), 1)}

    out: dict = {"reps": reps, "seed": seed, "unit": "repo" if cluster else "case",
                 "engines": {e: {m: ci(v) for m, v in d.items()} for e, d in draws.items()},
                 "paired": {}}
    for k, d in diffs.items():
        out["paired"][k] = {}
        for m, v in d.items():
            c = ci(v)
            if c is not None:
                c["excludes_zero"] = c["lo"] > 0 or c["hi"] < 0
            out["paired"][k][m] = c
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("corpus")
    ap.add_argument("--rust-verdicts", default=None,
                    help="JSONL from `corpus-merge`; scores the shipped Rust engine")
    ap.add_argument("--mergiraf", default=None, help="path to the mergiraf binary")
    ap.add_argument("--baseline", default="phase0/bench_results.json",
                    help="recorded verdicts to assert drift against")
    ap.add_argument("--json", default=None)
    ap.add_argument("--allow-partial", action="store_true",
                    help="score an incomplete --rust-verdicts file anyway (numbers not comparable)")
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--bootstrap", type=int, default=10000,
                    help="bootstrap resamples for 95%% CIs (0 disables)")
    ap.add_argument("--seed", type=int, default=20241027)
    args = ap.parse_args()

    t0 = time.perf_counter()
    cases = load_cases(Path(args.corpus))
    if not cases:
        print("no cases found", file=sys.stderr)
        return 1
    by_id = {c["case"]: c for c in cases}
    total = len(cases)
    print(f"cases: {total}  ({dict(Counter(c['repo'] for c in cases))})")

    engines: dict[str, dict[str, tuple[str, str | None]]] = {}

    rust_verdicts = None
    if args.rust_verdicts:
        rust_verdicts = load_rust_verdicts(Path(args.rust_verdicts), by_id)
        missing = total - len(rust_verdicts)
        if missing:
            print(f"\nERROR: --rust-verdicts covers {len(rust_verdicts)}/{total} cases "
                  f"({missing} missing). Scoring it would divide by the wrong denominator "
                  f"and understate the Rust engine. Re-run:\n"
                  f"  cargo run -q -p agent-bench --bin corpus-merge -- {args.corpus} "
                  f"--out {args.rust_verdicts}", file=sys.stderr)
            if not args.allow_partial:
                return 2
            print("continuing anyway (--allow-partial): lattice_rs rates are NOT comparable",
                  file=sys.stderr)

    with ThreadPoolExecutor(max_workers=args.jobs) as ex:
        engines["lattice_py"] = dict(zip(
            (c["case"] for c in cases), ex.map(run_lattice_py, cases)))
        engines["git"] = dict(zip((c["case"] for c in cases), ex.map(run_git, cases)))
        for pol in CONTROL_POLICIES:
            texts = list(ex.map(lambda c, p=pol: apply_policy(c, p), cases))
            engines[pol] = {
                c["case"]: (categorize(c["lang"], t is not None, t, c["actual"]), t)
                for c, t in zip(cases, texts)}
        if args.mergiraf:
            tmp = Path(".rustic/tmp/harness-mergiraf")
            engines["mergiraf"] = dict(zip(
                (c["case"] for c in cases),
                ex.map(lambda ct: run_mergiraf(ct[1], args.mergiraf, tmp / str(ct[0])),
                       enumerate(cases))))

    if rust_verdicts is not None:
        engines["lattice_rs"] = rust_verdicts

    report: dict = {"n": total,
                    "per_repo": dict(Counter(c["repo"] for c in cases)),
                    "engines": {}}
    for name, verdicts in engines.items():
        report["engines"][name] = summarize(name, verdicts, total, by_id)

    drift = {"checked": 0, "mismatches": []}
    baseline_path = Path(args.baseline)
    if baseline_path.exists():
        recorded = json.loads(baseline_path.read_text(encoding="utf-8"))
        for row in recorded.get("rows", []):
            cid = normalize_recorded_case(row["case"])
            got = engines["lattice_py"].get(cid)
            if got is None:
                continue
            drift["checked"] += 1
            if got[0] != row["lattice"]:
                drift["mismatches"].append(
                    {"case": cid, "recorded": row["lattice"], "got": got[0]})
    report["baseline_drift"] = {"checked": drift["checked"],
                               "mismatches": len(drift["mismatches"]),
                               "detail": drift["mismatches"][:20]}

    solved_by = {n: {c for c, v in vs.items() if v[0] in SOLVED}
                 for n, vs in engines.items()}
    hard_core = [c for c in cases
                 if c["case"] not in solved_by.get("lattice_py", set())
                 and c["case"] not in solved_by.get("mergiraf", set())]
    with ThreadPoolExecutor(max_workers=args.jobs) as ex:
        reach = list(ex.map(classify_reachability, hard_core))
    uniform_counts = Counter(r["uniform"] for r in reach if r["uniform"])
    report["hard_core"] = {
        "n": len(hard_core),
        "reachable": sum(1 for r in reach if r["reachable"]),
        "uniform_choice": sum(1 for r in reach if r["uniform"]),
        "uniform_breakdown": dict(uniform_counts),
        "imports_only": sum(1 for r in reach if r.get("imports_only")),
        "novel_identifiers": sum(1 for r in reach if r.get("novel_identifiers")),
        "novel_unsupported": sum(1 for r in reach if r.get("novel_unsupported")),
        "neither": sum(1 for r in reach if r.get("neither")),
        "search_exhausted": sum(1 for r in reach if r.get("search_exhausted")),
    }

    refchecks = {}
    for name, verdicts in engines.items():
        cleans = [(by_id[c], t) for c, (cat, t) in verdicts.items()
                  if t is not None and cat in ("Exact", "Format", "Differ")]
        flagged = sum(1 for case, text in cleans
                      if refcheck_flagged(case["lang"], case["base"], text))
        refchecks[name] = {"flagged": flagged, "denominator": len(cleans),
                           "rate": round(100.0 * flagged / len(cleans), 1) if cleans else None}
    human_flagged = sum(1 for c in cases if refcheck_flagged(c["lang"], c["base"], c["actual"]))
    refchecks["human_commit"] = {"flagged": human_flagged, "denominator": total,
                                 "rate": round(100.0 * human_flagged / total, 1)}
    report["refcheck"] = refchecks

    if args.bootstrap:
        order = [c["case"] for c in cases]
        groups = [c["repo"] for c in cases]
        ind = {name: case_indicators(vs, order, by_id) for name, vs in engines.items()}
        pairs = [(a, b) for a, b in (("lattice_rs", "mergiraf"), ("lattice_py", "mergiraf"),
                                     ("mergiraf", "all_ours"), ("lattice_rs", "all_ours"))
                 if a in ind and b in ind]
        report["bootstrap_case"] = bootstrap(ind, groups, pairs, args.bootstrap, args.seed,
                                             cluster=False)
        report["bootstrap_repo"] = bootstrap(ind, groups, pairs, args.bootstrap, args.seed,
                                             cluster=True)
    report["elapsed_s"] = round(time.perf_counter() - t0, 1)

    print(f"\n{'engine':<12} {'solved':>7} {'rate':>7} {'clean':>7} {'wrong':>7} "
          f"{'reord':>6} {'cont':>6} {'prec':>7} {'p/ord':>7}")
    for name, s in report["engines"].items():
        prec = "n/a" if s["precision"] is None else f"{s['precision']}%"
        pord = "n/a" if s["precision_mod_order"] is None else f"{s['precision_mod_order']}%"
        print(f"{name:<12} {s['solved']:>7} {s['solve_rate']:>6}% {s['clean_outputs']:>7} "
              f"{s['silently_wrong']:>7} {s['wrong_reorder']:>6} {s['wrong_content']:>6} "
              f"{prec:>7} {pord:>7}")
    print(f"\nbaseline_drift: {report['baseline_drift']['mismatches']} mismatches "
          f"of {report['baseline_drift']['checked']} checked")
    print(f"hard core: {report['hard_core']}")
    print("refcheck (control — humans flag too):")
    for name, r in report["refcheck"].items():
        print(f"  {name:<14} {r['flagged']:>4}/{r['denominator']:<4} {r['rate']}%")

    for key in ("bootstrap_case", "bootstrap_repo"):
        b = report.get(key)
        if not b:
            continue
        print(f"\n95% CI, {b['reps']} resamples by {b['unit']} "
              f"(solve / silently-wrong / wrong-content / precision):")
        fmt = lambda c: "n/a" if c is None else f"[{c['lo']}, {c['hi']}]"
        for name, m in b["engines"].items():
            print(f"  {name:<12} {fmt(m['solve_rate']):>14} {fmt(m['silently_wrong_rate']):>14} "
                  f"{fmt(m['wrong_content_rate']):>14} {fmt(m['precision']):>14}")
        print("  paired differences (* = CI excludes 0):")
        for name, m in b["paired"].items():
            cells = [fmt(m[k]) + ("*" if m[k] and m[k]["excludes_zero"] else " ")
                     for k in ("solve_rate", "silently_wrong_rate", "wrong_content_rate",
                               "precision")]
            print(f"  {name:<24} " + " ".join(f"{c:>15}" for c in cells))

    if args.json:
        Path(args.json).write_text(json.dumps(report, indent=2), encoding="utf-8")
        print(f"\nwrote {args.json}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
