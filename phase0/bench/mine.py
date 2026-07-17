"""Mine real merge conflicts (.rs/.ts/.tsx) from a Git repo into a replay corpus.

Usage: python mine.py <repo_path> <corpus_out_dir> [--max-merges N]
For every 2-parent merge commit whose `git merge-tree` replay conflicts on a Rust or
TypeScript file, saves base/left/right/actual versions plus metadata for the bench runner.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

EXTS = {".rs": "rust", ".ts": "typescript", ".tsx": "tsx"}


def git(repo: str, *args: str, check: bool = True) -> subprocess.CompletedProcess:
    """Run a git command in the repo, capturing text output."""
    return subprocess.run(["git", "-C", repo, *args], capture_output=True,
                          encoding="utf-8", errors="replace", check=check)


def show(repo: str, rev: str, path: str) -> str | None:
    """Return blob content at rev:path, or None if absent."""
    proc = git(repo, "show", f"{rev}:{path}", check=False)
    return proc.stdout if proc.returncode == 0 else None


def conflicted_files(repo: str, p1: str, p2: str) -> list[str]:
    """Replay a merge in-memory and list conflicted paths (empty when clean)."""
    proc = git(repo, "merge-tree", "--write-tree", "--name-only", p1, p2, check=False)
    if proc.returncode != 1:
        return []
    lines = proc.stdout.splitlines()
    names = []
    for line in lines[1:]:
        if not line.strip():
            break
        names.append(line.strip())
    return names


def main() -> int:
    """Mine one repository into the corpus directory."""
    ap = argparse.ArgumentParser()
    ap.add_argument("repo")
    ap.add_argument("out")
    ap.add_argument("--max-merges", type=int, default=4000)
    args = ap.parse_args()
    repo_name = Path(args.repo).name
    out_root = Path(args.out) / repo_name
    out_root.mkdir(parents=True, exist_ok=True)
    proc = git(args.repo, "rev-list", "--merges", "--parents",
               f"--max-count={args.max_merges}", "HEAD")
    seen: set[str] = set()
    stats = {"merges_scanned": 0, "merges_conflicted": 0, "cases": 0,
             "skipped_missing_side": 0, "skipped_dupe": 0}
    for line in proc.stdout.splitlines():
        parts = line.split()
        if len(parts) != 3:
            continue
        merge, p1, p2 = parts
        stats["merges_scanned"] += 1
        names = [n for n in conflicted_files(args.repo, p1, p2) if Path(n).suffix in EXTS]
        if not names:
            continue
        mb = git(args.repo, "merge-base", p1, p2, check=False)
        if mb.returncode != 0 or not mb.stdout.strip():
            continue
        base_rev = mb.stdout.strip().splitlines()[0]
        stats["merges_conflicted"] += 1
        for path in names:
            base = show(args.repo, base_rev, path)
            left = show(args.repo, p1, path)
            right = show(args.repo, p2, path)
            actual = show(args.repo, merge, path)
            if base is None or left is None or right is None or actual is None:
                stats["skipped_missing_side"] += 1
                continue
            key = hashlib.sha1(
                "\x00".join((path, base, left, right)).encode("utf-8", "replace")
            ).hexdigest()
            if key in seen:
                stats["skipped_dupe"] += 1
                continue
            seen.add(key)
            ext = Path(path).suffix
            case_dir = out_root / f"{merge[:10]}_{key[:8]}"
            case_dir.mkdir(exist_ok=True)
            for name, content in (("base", base), ("left", left),
                                  ("right", right), ("actual", actual)):
                (case_dir / f"{name}{ext}").write_text(content, encoding="utf-8", newline="")
            (case_dir / "meta.json").write_text(json.dumps(
                {"repo": repo_name, "merge": merge, "path": path, "lang": EXTS[ext]}),
                encoding="utf-8")
            stats["cases"] += 1
    (out_root / "mine_stats.json").write_text(json.dumps(stats, indent=2), encoding="utf-8")
    print(f"{repo_name}: {stats}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
