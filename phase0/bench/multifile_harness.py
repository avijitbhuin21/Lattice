"""Score every merge engine on the multi-file corpus, measuring cross-file defects.

The question this answers is not solve rate. It is: **on real multi-file merges, how often
does a textually clean merge leave the tree semantically broken, and does the cross-file
checker catch those cases without drowning them in noise?**

Ground truth is the human's own merge commit. A defect the checker reports on an engine's
merged set is scored *real* when the human's merged set does not have it, and *noise* when
the human's set has it too — the latter means our symbol resolution, not the merge, is at
fault (macros, re-exports, cross-language callers).

Every engine's output is checked by the same Rust implementation (`multifile-merge --check`),
so no engine is judged by a reimplementation of the checker.

Files changed on only one side are not handed to any engine: their merge result is forced
(base==left implies right, and so on), and inventing a merge call for them would let engine
noise into cases where every correct engine must agree. Which files were forced is reported.

Usage:
  python phase0/bench/multifile_harness.py phase0/multifile \
      --lattice-verdicts .rustic/tmp/mf_verdicts.jsonl \
      --checker "cargo run -q -p agent-bench --bin multifile-merge --" \
      --mergiraf mergiraf --json phase0/multifile_results.json
"""
from __future__ import annotations

import argparse
import collections
import json
import shlex
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REVS = ("base", "left", "right", "actual")
ENGINES_TEXT = ("git", "mergiraf")
CONTROLS = ("all_ours", "all_theirs")


def read_text(path: Path) -> str | None:
    """Read a corpus revision, or None when the path is absent in that revision."""
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except FileNotFoundError:
        return None


def load_cases(root: Path) -> list[dict]:
    """Load every restored case: meta plus the four revisions of each file."""
    cases = []
    for meta_path in sorted(root.glob("*/*/meta.json")):
        meta = json.loads(meta_path.read_text(encoding="utf-8"))
        case_dir = meta_path.parent
        files = []
        for entry in meta["files"]:
            slot = case_dir / entry["dir"]
            texts = {rev: read_text(slot / f"{rev}{entry['ext']}") for rev in REVS}
            files.append({**entry, "texts": texts})
        cases.append({
            "case": f"{case_dir.parent.name}/{case_dir.name}",
            "dir": case_dir,
            "repo": meta["repo"],
            "merge": meta["merge"],
            "files": files,
        })
    return cases


def norm_eof(text: str) -> str:
    """Text with exactly one final newline, so a missing EOF newline is not a difference."""
    if text == "" or text.endswith("\n"):
        return text
    return text + "\n"


def same_text(a: str, b: str) -> bool:
    """Equality that tolerates only a missing final newline.

    Mergiraf omits the file's final newline when it writes a merge to stdout. Counting that
    as a wrong merge would attribute a real defect to an engine over one absent byte, so the
    comparison normalizes it and the byte-exact count is reported separately.
    """
    return norm_eof(a) == norm_eof(b)


def forced_result(base: str, left: str, right: str) -> str | None:
    """The merge result when it is forced by the inputs, else None."""
    if left == right:
        return left
    if base == left:
        return right
    if base == right:
        return left
    return None


def git_merge(base: str, left: str, right: str, tmp: Path, ext: str) -> tuple[str, bool]:
    """Three-way line merge via git merge-file; returns (text, conflicted)."""
    tmp.mkdir(parents=True, exist_ok=True)
    paths = {}
    for name, text in (("base", base), ("left", left), ("right", right)):
        p = tmp / f"{name}{ext}"
        p.write_text(text, encoding="utf-8", newline="")
        paths[name] = p
    proc = subprocess.run(
        ["git", "merge-file", "-p", "-L", "ours", "-L", "base", "-L", "theirs",
         str(paths["left"]), str(paths["base"]), str(paths["right"])],
        capture_output=True, encoding="utf-8", errors="replace",
    )
    text = proc.stdout
    conflicted = proc.returncode != 0 or "<<<<<<<" in text
    return text, conflicted


def mergiraf_merge(exe: str, base: str, left: str, right: str,
                   tmp: Path, ext: str) -> tuple[str, bool]:
    """Three-way merge via Mergiraf; returns (text, conflicted)."""
    tmp.mkdir(parents=True, exist_ok=True)
    paths = {}
    for name, text in (("base", base), ("left", left), ("right", right)):
        p = tmp / f"{name}{ext}"
        p.write_text(text, encoding="utf-8", newline="")
        paths[name] = p
    try:
        proc = subprocess.run(
            [exe, "merge", str(paths["base"]), str(paths["left"]), str(paths["right"]),
             "-t", "10000"],
            capture_output=True, encoding="utf-8", errors="replace", timeout=30,
        )
    except (subprocess.TimeoutExpired, OSError):
        return "", True
    text = proc.stdout
    conflicted = proc.returncode != 0 or "<<<<<<<" in text
    return text, conflicted


def build_engine_sets(case: dict, mergiraf: str | None, tmp_root: Path) -> dict:
    """Produce each engine's merged text per file, plus per-case textual bookkeeping."""
    out: dict[str, dict] = {}
    names = list(ENGINES_TEXT if mergiraf else ("git",)) + list(CONTROLS) + ["human"]
    for name in names:
        out[name] = {"texts": {}, "conflicted": False, "invoked": 0, "forced": 0}

    for f in case["files"]:
        idx = f["index"]
        base = f["texts"]["base"] or ""
        left = f["texts"]["left"] or ""
        right = f["texts"]["right"] or ""
        actual = f["texts"]["actual"] or ""
        out["all_ours"]["texts"][idx] = left
        out["all_theirs"]["texts"][idx] = right
        out["human"]["texts"][idx] = actual

        forced = forced_result(base, left, right)
        for name in ENGINES_TEXT if mergiraf else ("git",):
            if forced is not None:
                out[name]["texts"][idx] = forced
                out[name]["forced"] += 1
                continue
            slot = tmp_root / name / case["case"].replace("/", "_") / f"{idx:03d}"
            if name == "git":
                text, conflicted = git_merge(base, left, right, slot, f["ext"])
            else:
                text, conflicted = mergiraf_merge(mergiraf, base, left, right, slot, f["ext"])
            out[name]["texts"][idx] = text
            out[name]["conflicted"] |= conflicted
            out[name]["invoked"] += 1
    return out


def materialize(sets: dict, case: dict, root: Path) -> dict[str, dict[int, Path]]:
    """Write each engine's merged texts to disk so the Rust checker can read them."""
    written: dict[str, dict[int, Path]] = {}
    for engine, data in sets.items():
        written[engine] = {}
        for idx, text in data["texts"].items():
            f = next(x for x in case["files"] if x["index"] == idx)
            dest = root / engine / case["case"].replace("/", "_") / f"{idx:03d}{f['ext']}"
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(text, encoding="utf-8", newline="")
            written[engine][idx] = dest
    return written


def check_requests(cases: list[dict], written: dict[str, dict[str, dict[int, Path]]],
                   lattice_paths: dict[str, dict[int, Path]],
                   clean: dict[str, dict[str, bool]]) -> list[dict]:
    """One check request per (engine, case, language) group, for clean outputs only.

    A conflicted merge already escalates to a human, so checking it would credit engines for
    defects nobody would have accepted. This mirrors `merge_file_checked`, which computes the
    checks only when the text merge came out clean.
    """
    reqs = []
    for case in cases:
        by_lang: dict[str, list[dict]] = collections.defaultdict(list)
        for f in case["files"]:
            by_lang[f["lang"]].append(f)
        for lang, files in by_lang.items():
            base_paths = [
                str(case["dir"] / f["dir"] / f"base{f['ext']}") for f in files
            ]
            for engine, per_case in written.items():
                merged = per_case.get(case["case"])
                if merged is None or not clean.get(engine, {}).get(case["case"], True):
                    continue
                reqs.append({
                    "id": f"{engine}|{case['case']}|{lang}",
                    "lang": lang,
                    "base": base_paths,
                    "merged": [str(merged[f["index"]]) for f in files if f["index"] in merged],
                })
            lat = lattice_paths.get(case["case"])
            if lat and clean.get("lattice_rs", {}).get(case["case"], True):
                have = [f for f in files if f["index"] in lat]
                if have:
                    reqs.append({
                        "id": f"lattice_rs|{case['case']}|{lang}",
                        "lang": lang,
                        "base": base_paths,
                        "merged": [str(lat[f["index"]]) for f in have],
                    })
    return reqs


def run_checker(checker: str, reqs: list[dict], workdir: Path,
                reuse: bool = False) -> dict[str, dict]:
    """Run the Rust cross-file checker over every request, returning results by id."""
    workdir.mkdir(parents=True, exist_ok=True)
    req_path = workdir / "check_requests.jsonl"
    out_path = workdir / "check_results.jsonl"
    with req_path.open("w", encoding="utf-8") as fh:
        for r in reqs:
            fh.write(json.dumps(r) + "\n")

    if reuse and out_path.exists():
        cached = {}
        for line in out_path.read_text(encoding="utf-8").splitlines():
            if line.strip():
                row = json.loads(line)
                cached[row["id"]] = row
        if all(r["id"] in cached for r in reqs):
            print(f"reusing {len(cached)} cached check results", flush=True)
            return cached
        print("cached check results do not cover every request; re-running", flush=True)

    cmd = shlex.split(checker) + ["--check", str(req_path), "--out", str(out_path)]
    proc = subprocess.run(cmd, capture_output=True, encoding="utf-8", errors="replace")
    if proc.returncode != 0:
        print("checker failed:", proc.stderr[-2000:], file=sys.stderr)
        raise SystemExit(4)
    results = {}
    for line in out_path.read_text(encoding="utf-8").splitlines():
        if line.strip():
            row = json.loads(line)
            results[row["id"]] = row
    return results


def defect_labels(row: dict) -> set[str]:
    """Flat defect labels for a check result."""
    out = {f"dangling:{n}" for n in row.get("hidden", [])}
    out |= {f"duplicate:{n}" for n in row.get("duplicates", [])}
    out |= {f"arity:{n}" for n in row.get("arity", [])}
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("corpus")
    ap.add_argument("--lattice-verdicts", required=True,
                    help="JSONL from `multifile-merge`, whose --out-dir holds its merged texts")
    ap.add_argument("--lattice-out-dir", required=True,
                    help="the --out-dir that produced --lattice-verdicts")
    ap.add_argument("--checker", default="cargo run -q -p agent-bench --bin multifile-merge --")
    ap.add_argument("--mergiraf", default=None)
    ap.add_argument("--work", default=".rustic/tmp/mfrun")
    ap.add_argument("--json", default=None)
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--reuse-checks", action="store_true",
                    help="reuse check_results.jsonl in --work when it covers every request")
    args = ap.parse_args()

    started = time.time()
    corpus = Path(args.corpus)
    cases = load_cases(corpus)
    if not cases:
        print(f"ERROR: no cases under {corpus}", file=sys.stderr)
        return 1
    print(f"cases: {len(cases)}  files: {sum(len(c['files']) for c in cases)}", flush=True)

    verdicts = {}
    for line in Path(args.lattice_verdicts).read_text(encoding="utf-8").splitlines():
        if line.strip():
            row = json.loads(line)
            verdicts[row["case"]] = row
    missing = [c["case"] for c in cases if c["case"] not in verdicts]
    if missing:
        print(f"ERROR: lattice verdicts cover {len(verdicts)} of {len(cases)} cases; "
              f"first missing: {missing[:3]}", file=sys.stderr)
        return 2

    lat_root = Path(args.lattice_out_dir)
    lattice_paths: dict[str, dict[int, Path]] = {}
    lattice_conflicted: dict[str, bool] = {}
    for case in cases:
        row = verdicts[case["case"]]
        paths: dict[int, Path] = {}
        conflicted = False
        for lang_data in row["langs"].values():
            conflicted |= lang_data.get("status") != "clean"
            for fr in lang_data.get("files", []):
                if fr.get("merged"):
                    idx = int(fr["slot"].rsplit("/", 1)[-1])
                    paths[idx] = lat_root / fr["merged"]
        lattice_paths[case["case"]] = paths
        lattice_conflicted[case["case"]] = conflicted

    work = Path(args.work)
    tmp_root = work / "scratch"
    mat_root = work / "sets"
    engine_sets: dict[str, dict] = {}
    with ThreadPoolExecutor(max_workers=args.jobs) as ex:
        built = list(ex.map(lambda c: build_engine_sets(c, args.mergiraf, tmp_root), cases))
    written: dict[str, dict[str, dict[int, Path]]] = collections.defaultdict(dict)
    for case, sets in zip(cases, built):
        engine_sets[case["case"]] = sets
        for engine, paths in materialize(sets, case, mat_root).items():
            written[engine][case["case"]] = paths
    print(f"engine sets built ({', '.join(sorted(written))})", flush=True)

    clean_map: dict[str, dict[str, bool]] = collections.defaultdict(dict)
    for case in cases:
        for engine, data in engine_sets[case["case"]].items():
            clean_map[engine][case["case"]] = not data["conflicted"]
        clean_map["lattice_rs"][case["case"]] = not lattice_conflicted[case["case"]]
    clean_map["human"] = {c["case"]: True for c in cases}

    reqs = check_requests(cases, written, lattice_paths, clean_map)
    results = run_checker(args.checker, reqs, work, reuse=args.reuse_checks)
    print(f"checks: {len(results)}", flush=True)

    engines = sorted(set(written) | {"lattice_rs"})
    report: dict = {
        "n_cases": len(cases),
        "n_files": sum(len(c["files"]) for c in cases),
        "per_repo": dict(collections.Counter(c["repo"] for c in cases)),
        "files_per_lang": dict(collections.Counter(f["lang"] for c in cases for f in c["files"])),
        "engines": {},
    }

    two_sided: dict[str, int] = {}
    for case in cases:
        two_sided[case["case"]] = sum(
            1 for f in case["files"]
            if forced_result(f["texts"]["base"] or "", f["texts"]["left"] or "",
                             f["texts"]["right"] or "") is None
        )
    report["cases_with_a_two_sided_file"] = sum(1 for v in two_sided.values() if v)

    for engine in engines:
        conflicted_cases = 0
        exact_cases = 0
        byte_exact_cases = 0
        wrong_cases = []
        flagged_cases = 0
        real_cases = 0
        noise_only_cases = 0
        real_without_two_sided = 0
        real_labels: collections.Counter = collections.Counter()
        noise_labels: collections.Counter = collections.Counter()
        detail = []
        for case in cases:
            if engine == "lattice_rs":
                conflicted = lattice_conflicted[case["case"]]
                texts = {idx: p.read_text(encoding="utf-8", errors="replace")
                         for idx, p in lattice_paths[case["case"]].items()}
            else:
                data = engine_sets[case["case"]][engine]
                conflicted = data["conflicted"]
                texts = data["texts"]
            if conflicted:
                conflicted_cases += 1
            else:
                if all(same_text(texts.get(f["index"], ""), f["texts"]["actual"] or "")
                       for f in case["files"]):
                    exact_cases += 1
                else:
                    wrong_cases.append(case["case"])
                if all(texts.get(f["index"], "") == (f["texts"]["actual"] or "")
                       for f in case["files"]):
                    byte_exact_cases += 1

            case_real: set[str] = set()
            case_noise: set[str] = set()
            for f_lang in {f["lang"] for f in case["files"]}:
                row = results.get(f"{engine}|{case['case']}|{f_lang}")
                human = results.get(f"human|{case['case']}|{f_lang}")
                if row is None or human is None:
                    continue
                mine = defect_labels(row)
                theirs = defect_labels(human)
                case_real |= {d for d in mine if d not in theirs}
                case_noise |= {d for d in mine if d in theirs}
            if case_real or case_noise:
                flagged_cases += 1
            if case_real:
                real_cases += 1
                if not two_sided[case["case"]]:
                    real_without_two_sided += 1
                detail.append({"case": case["case"], "two_sided": two_sided[case["case"]],
                               "defects": sorted(case_real)[:8]})
            elif case_noise:
                noise_only_cases += 1
            for d in case_real:
                real_labels[d.split(":", 1)[0]] += 1
            for d in case_noise:
                noise_labels[d.split(":", 1)[0]] += 1

        clean_cases = len(cases) - conflicted_cases
        report["engines"][engine] = {
            "clean_cases": clean_cases,
            "conflicted_cases": conflicted_cases,
            "exact_cases": exact_cases,
            "byte_exact_cases": byte_exact_cases,
            "clean_but_wrong_cases": wrong_cases,
            "flagged_cases": flagged_cases,
            "cases_with_real_defect": real_cases,
            "cases_with_noise_only": noise_only_cases,
            "real_defect_without_any_two_sided_file": real_without_two_sided,
            "real_by_kind": dict(real_labels),
            "noise_by_kind": dict(noise_labels),
            "precision_of_flags": round(100 * real_cases / flagged_cases, 1) if flagged_cases else None,
            "detail": detail[:25],
        }

    report["elapsed_s"] = round(time.time() - started, 1)

    print(f"\n{'engine':<12} {'clean':>6} {'confl':>6} {'exact':>6} {'bytex':>6} {'wrong':>6} "
          f"{'flag':>5} {'real':>5} {'noise':>6} {'prec':>6}")
    for engine in engines:
        e = report["engines"][engine]
        prec = "-" if e["precision_of_flags"] is None else f"{e['precision_of_flags']:.1f}"
        print(f"{engine:<12} {e['clean_cases']:>6} {e['conflicted_cases']:>6} "
              f"{e['exact_cases']:>6} {e['byte_exact_cases']:>6} "
              f"{len(e['clean_but_wrong_cases']):>6} "
              f"{e['flagged_cases']:>5} {e['cases_with_real_defect']:>5} "
              f"{e['cases_with_noise_only']:>6} {prec:>6}")

    if args.json:
        Path(args.json).write_text(json.dumps(report, indent=1) + "\n", encoding="utf-8")
        print(f"\nwrote {args.json}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
