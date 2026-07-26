"""Probe candidate repos for multi-file merge yield, per language.

A *usable* case for the cross-file corpus is a two-parent merge where both sides changed
supported-language files since the merge base, and at least one language has >= 2 changed
files — the minimum shape in which a cross-file hidden conflict can exist at all. Nothing
is filtered on whether the merge textually conflicted: hidden conflicts live in files that
merge cleanly, so pre-filtering on conflict would exclude the population being measured.

Usage:
  python phase0/bench/probe_multifile.py --repo cargo --limit 300
  python phase0/bench/probe_multifile.py --clone numpy=https://github.com/numpy/numpy
"""
from __future__ import annotations

import argparse
import collections
import json
import subprocess
import sys
from pathlib import Path

CACHE = Path("phase0/.clonecache")

EXT_LANG = {
    ".rs": "rust",
    ".ts": "typescript", ".mts": "typescript", ".cts": "typescript",
    ".tsx": "tsx",
    ".py": "python", ".pyi": "python",
    ".js": "javascript", ".mjs": "javascript", ".cjs": "javascript", ".jsx": "javascript",
}


def git(repo: Path, *args: str, check: bool = False) -> subprocess.CompletedProcess:
    """Run a git command against a clone, capturing text output."""
    return subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True, encoding="utf-8", errors="replace", check=check,
    )


def lang_of(path: str) -> str | None:
    """Language id for a path, or None when the merge stack does not support it."""
    name = path.rsplit("/", 1)[-1]
    if "." not in name:
        return None
    return EXT_LANG.get("." + name.rsplit(".", 1)[-1])


def ensure_clone(name: str, url: str) -> Path:
    """Ensure a blobless bare clone exists, returning its path."""
    dest = CACHE / f"{name}.git"
    if dest.exists():
        return dest
    CACHE.mkdir(parents=True, exist_ok=True)
    print(f"cloning {url} (blobless, bare) -> {dest}", flush=True)
    subprocess.run(
        ["git", "clone", "--filter=blob:none", "--bare", url, str(dest)], check=True
    )
    return dest


def changed(repo: Path, a: str, b: str) -> list[str]:
    """Paths changed between two revisions."""
    proc = git(repo, "diff", "--name-only", f"{a}..{b}")
    if proc.returncode != 0:
        return []
    return [p for p in proc.stdout.splitlines() if p.strip()]


def probe(repo: Path, limit: int) -> dict:
    """Scan the most recent merges and report how many are usable, and in what shape."""
    rl = git(repo, "rev-list", "--merges", "-n", str(limit), "HEAD")
    merges = [m for m in rl.stdout.split() if m]
    stats = collections.Counter()
    per_lang = collections.Counter()
    file_counts = []
    usable_examples = []

    for sha in merges:
        stats["scanned"] += 1
        parents = git(repo, "rev-list", "--parents", "-n", "1", sha).stdout.split()
        if len(parents) != 3:
            stats["not_two_parents"] += 1
            continue
        _, p1, p2 = parents
        mb = git(repo, "merge-base", p1, p2)
        if mb.returncode != 0 or not mb.stdout.strip():
            stats["no_merge_base"] += 1
            continue
        base = mb.stdout.split()[0]

        left = changed(repo, base, p1)
        right = changed(repo, base, p2)
        lsup = {p: lang_of(p) for p in left if lang_of(p)}
        rsup = {p: lang_of(p) for p in right if lang_of(p)}
        if not lsup or not rsup:
            stats["one_side_has_no_supported_files"] += 1
            continue

        union = {**lsup, **rsup}
        by_lang = collections.Counter(union.values())
        best = [lang for lang, n in by_lang.items() if n >= 2]
        if not best:
            stats["no_language_with_two_files"] += 1
            continue

        stats["usable"] += 1
        file_counts.append(len(union))
        for lang in best:
            per_lang[lang] += 1
        if len(usable_examples) < 3:
            usable_examples.append({
                "merge": sha[:10],
                "files": len(union),
                "by_lang": dict(by_lang),
                "both_sides": len(set(lsup) & set(rsup)),
            })

    file_counts.sort()
    return {
        "stats": dict(stats),
        "per_lang_usable": dict(per_lang),
        "files_per_case": {
            "min": file_counts[0] if file_counts else 0,
            "median": file_counts[len(file_counts) // 2] if file_counts else 0,
            "max": file_counts[-1] if file_counts else 0,
            "total": sum(file_counts),
        },
        "examples": usable_examples,
    }


def main() -> int:
    """Probe every requested repo and print a yield table."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", action="append", default=[], help="already-cached clone name")
    ap.add_argument("--clone", action="append", default=[], help="name=url to clone first")
    ap.add_argument("--limit", type=int, default=300)
    ap.add_argument("--out", default=".rustic/tmp/probe.json")
    args = ap.parse_args()

    targets: list[tuple[str, Path]] = []
    for spec in args.clone:
        name, _, url = spec.partition("=")
        targets.append((name, ensure_clone(name, url)))
    for name in args.repo:
        path = CACHE / f"{name}.git"
        if not path.exists():
            print(f"ERROR: no clone cached for {name}", file=sys.stderr)
            return 1
        targets.append((name, path))

    results = {}
    for name, path in targets:
        print(f"probing {name} ...", flush=True)
        results[name] = probe(path, args.limit)
        r = results[name]
        print(f"  usable {r['stats'].get('usable', 0)}/{r['stats'].get('scanned', 0)}"
              f"  langs {r['per_lang_usable']}"
              f"  files/case med {r['files_per_case']['median']}"
              f" max {r['files_per_case']['max']}", flush=True)

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(results, indent=1) + "\n", encoding="utf-8")
    print(f"\nwrote {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
