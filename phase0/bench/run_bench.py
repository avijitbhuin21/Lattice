"""Replay the mined corpus through Lattice structural merge and Mergiraf; categorize results.

Usage: python run_bench.py <corpus_dir> [--mergiraf PATH] [--json OUT]
Categories (Mergiraf-compatible): Exact, Format, Differ, Conflict, Parse, Panic.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from structural.parsers import structurally_equal
from structural.structural_merge import merge_file


def categorize(lang: str, merged_ok: bool, merged_text: str | None, actual: str,
               parse_fallback: bool) -> str:
    """Assign the Mergiraf-compatible category for one replay."""
    if parse_fallback:
        return "Parse"
    if not merged_ok:
        return "Conflict"
    if merged_text == actual:
        return "Exact"
    try:
        if structurally_equal(lang, merged_text, actual):
            return "Format"
    except Exception:
        pass
    return "Differ"


def run_lattice(lang: str, base: str, left: str, right: str, actual: str) -> tuple[str, float, Counter]:
    """Run our structural merge on one case; return (category, seconds, strategies)."""
    t0 = time.perf_counter()
    try:
        out = merge_file(lang, base, left, right)
    except Exception:
        return "Panic", time.perf_counter() - t0, Counter()
    dt = time.perf_counter() - t0
    return categorize(lang, out.status == "clean", out.text,
                      actual, out.status == "parse_fallback"), dt, out.strategies


def run_mergiraf(exe: str, lang: str, files: dict[str, Path], actual: str) -> tuple[str, float]:
    """Run Mergiraf on one case; return (category, seconds)."""
    t0 = time.perf_counter()
    try:
        proc = subprocess.run(
            [exe, "merge", str(files["base"]), str(files["left"]), str(files["right"]),
             "-t", "10000"],
            capture_output=True, encoding="utf-8", errors="replace", timeout=30,
        )
    except subprocess.TimeoutExpired:
        return "Conflict", time.perf_counter() - t0
    except Exception:
        return "Panic", time.perf_counter() - t0
    dt = time.perf_counter() - t0
    if proc.returncode not in (0, 1):
        return "Panic", dt
    if proc.returncode == 1:
        return "Conflict", dt
    text = proc.stdout
    if "<<<<<<<" in text:
        return "Conflict", dt
    if text == actual:
        return "Exact", dt
    try:
        if structurally_equal(lang, text, actual):
            return "Format", dt
    except Exception:
        pass
    return "Differ", dt


def main() -> int:
    """Replay every corpus case through both mergers and print the comparison table."""
    ap = argparse.ArgumentParser()
    ap.add_argument("corpus")
    ap.add_argument("--mergiraf", default="mergiraf")
    ap.add_argument("--json", default=None)
    args = ap.parse_args()
    cases = sorted(Path(args.corpus).glob("*/*/meta.json"))
    lattice_cat: Counter = Counter()
    mergiraf_cat: Counter = Counter()
    per_lang: dict[str, Counter] = defaultdict(Counter)
    strategies: Counter = Counter()
    times = {"lattice": 0.0, "mergiraf": 0.0}
    rows = []
    def process(meta_path):
        """Run both mergers on one corpus case and return the aggregation row."""
        meta = json.loads(meta_path.read_text(encoding="utf-8"))
        lang = meta["lang"]
        ext = ".rs" if lang == "rust" else (".tsx" if lang == "tsx" else ".ts")
        d = meta_path.parent
        files = {n: d / f"{n}{ext}" for n in ("base", "left", "right", "actual")}
        base, left, right, actual = (files[n].read_text(encoding="utf-8")
                                     for n in ("base", "left", "right", "actual"))
        lat_cat, lat_dt, strats = run_lattice(lang, base, left, right, actual)
        mgf_cat, mgf_dt = run_mergiraf(args.mergiraf, lang, files, actual)
        return {"case": str(d), "lang": lang, "path": meta["path"],
                "lattice": lat_cat, "mergiraf": mgf_cat,
                "lat_dt": lat_dt, "mgf_dt": mgf_dt, "strats": strats}

    with ThreadPoolExecutor(max_workers=8) as pool:
        futures = [pool.submit(process, m) for m in cases]
        done = 0
        results = []
        for fut in as_completed(futures):
            results.append(fut.result())
            done += 1
            if done % 25 == 0:
                print(f"... {done}/{len(cases)}", flush=True)
    for r in sorted(results, key=lambda r: r["case"]):
        lat_cat, mgf_cat, lang = r["lattice"], r["mergiraf"], r["lang"]
        strategies.update(r.pop("strats"))
        lattice_cat[lat_cat] += 1
        mergiraf_cat[mgf_cat] += 1
        per_lang[lang][lat_cat] += 1
        times["lattice"] += r.pop("lat_dt")
        times["mergiraf"] += r.pop("mgf_dt")
        rows.append(r)
    n = len(rows)
    if n == 0:
        print("no cases found")
        return 1

    def solved(c: Counter) -> int:
        return c["Exact"] + c["Format"]

    print(f"cases: {n} (all textual conflicts under git line merge => git solves 0, 0.0%)")
    print(f"{'category':<10} {'lattice':>8} {'mergiraf':>9}")
    for cat in ("Exact", "Format", "Differ", "Conflict", "Parse", "Panic"):
        print(f"{cat:<10} {lattice_cat[cat]:>8} {mergiraf_cat[cat]:>9}")
    print(f"{'solved':<10} {solved(lattice_cat):>8} {solved(mergiraf_cat):>9}")
    print(f"{'solved %':<10} {100 * solved(lattice_cat) / n:>7.1f}% {100 * solved(mergiraf_cat) / n:>8.1f}%")
    print(f"time: lattice {times['lattice']:.1f}s, mergiraf {times['mergiraf']:.1f}s")
    print(f"lattice strategies: {dict(strategies)}")
    for lang, c in sorted(per_lang.items()):
        ln = sum(c.values())
        print(f"  {lang}: n={ln} solved={solved(c)} ({100 * solved(c) / ln:.1f}%) {dict(c)}")
    if args.json:
        Path(args.json).write_text(json.dumps(
            {"n": n, "lattice": dict(lattice_cat), "mergiraf": dict(mergiraf_cat),
             "per_lang": {k: dict(v) for k, v in per_lang.items()},
             "strategies": dict(strategies), "times": times, "rows": rows},
            indent=2), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
