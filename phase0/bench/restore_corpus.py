"""Reconstruct the phase-0 replay corpus from the pinned manifest, verifying integrity.

Cases are addressed by merge commit SHA (not by `rev-list HEAD`), so this is stable as
upstream history advances. For each case the four blobs are re-read from a blobless clone,
the content key is recomputed exactly as `mine.py` computed it, and the case is only written
when that key matches the manifest. A mismatch means the inputs are not the ones originally
measured and the case is reported rather than silently accepted.

Usage:
  python phase0/bench/restore_corpus.py --repo cargo
  python phase0/bench/restore_corpus.py           # all repos in the manifest
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

MANIFEST = Path("phase0/bench/corpus_manifest.json")
EXT_FOR_LANG = {"rust": ".rs", "typescript": ".ts", "tsx": ".tsx"}


def git(repo: Path, *args: str, check: bool = True) -> subprocess.CompletedProcess:
    """Run a git command against a clone, capturing text output."""
    return subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True, encoding="utf-8", errors="replace", check=check,
    )


def show(repo: Path, rev: str, path: str) -> str | None:
    """Return blob content at rev:path, or None when absent."""
    proc = git(repo, "show", f"{rev}:{path}", check=False)
    return proc.stdout if proc.returncode == 0 else None


def content_key(path: str, base: str, left: str, right: str) -> str:
    """Recompute mine.py's case key over the four inputs."""
    joined = "\x00".join((path, base, left, right))
    return hashlib.sha1(joined.encode("utf-8", "replace")).hexdigest()


def ensure_clone(url: str, cache: Path, name: str) -> Path:
    """Ensure a blobless bare clone exists for a repo, returning its path."""
    dest = cache / f"{name}.git"
    if dest.exists():
        return dest
    cache.mkdir(parents=True, exist_ok=True)
    print(f"  cloning {url} (blobless, bare) -> {dest}")
    subprocess.run(
        ["git", "clone", "--filter=blob:none", "--bare", url, str(dest)],
        check=True,
    )
    return dest


def resolve_merge(clone: Path, prefix: str) -> tuple[str, str, str] | None:
    """Resolve a merge SHA prefix to (merge, parent1, parent2), or None if unusable."""
    rp = git(clone, "rev-parse", f"{prefix}^{{commit}}", check=False)
    if rp.returncode != 0:
        return None
    full = rp.stdout.strip()
    rl = git(clone, "rev-list", "--parents", "-n", "1", full, check=False)
    if rl.returncode != 0:
        return None
    parts = rl.stdout.split()
    if len(parts) != 3:
        return None
    return parts[0], parts[1], parts[2]


def restore_case(clone: Path, case: dict, out_root: Path) -> str:
    """Restore one case, returning a status string."""
    ext = EXT_FOR_LANG.get(case["lang"])
    if ext is None:
        return "unknown_lang"
    case_dir = out_root / case["repo"] / f"{case['merge']}_{case['key']}"
    if (case_dir / "meta.json").exists():
        return "already_present"

    resolved = resolve_merge(clone, case["merge"])
    if resolved is None:
        return "merge_unresolvable"
    merge, p1, p2 = resolved

    mb = git(clone, "merge-base", p1, p2, check=False)
    if mb.returncode != 0 or not mb.stdout.strip():
        return "no_merge_base"
    base_rev = mb.stdout.strip().splitlines()[0]

    path = case["path"]
    base = show(clone, base_rev, path)
    left = show(clone, p1, path)
    right = show(clone, p2, path)
    actual = show(clone, merge, path)
    if base is None or left is None or right is None or actual is None:
        return "missing_side"

    key = content_key(path, base, left, right)
    if not key.startswith(case["key"]):
        return "key_mismatch"

    case_dir.mkdir(parents=True, exist_ok=True)
    for name, content in (("base", base), ("left", left),
                          ("right", right), ("actual", actual)):
        (case_dir / f"{name}{ext}").write_text(content, encoding="utf-8", newline="")
    (case_dir / "meta.json").write_text(
        json.dumps({"repo": case["repo"], "merge": merge,
                    "path": path, "lang": case["lang"]}),
        encoding="utf-8",
    )
    return "ok"


def main() -> int:
    """Restore the corpus from the manifest and report per-status counts."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--manifest", default=str(MANIFEST))
    ap.add_argument("--out", default="phase0/corpus")
    ap.add_argument("--cache", default="phase0/.clonecache")
    ap.add_argument("--repo", action="append", help="restore only these repos")
    args = ap.parse_args()

    manifest = json.loads(Path(args.manifest).read_text(encoding="utf-8"))
    out_root = Path(args.out)
    cache = Path(args.cache)

    wanted = set(args.repo) if args.repo else set(manifest["repos"])
    unknown = wanted - set(manifest["repos"])
    if unknown:
        print(f"ERROR: not in manifest: {sorted(unknown)}", file=sys.stderr)
        return 1

    statuses: dict[str, int] = {}
    failures: list[tuple[str, str]] = []
    for repo_name in sorted(wanted):
        info = manifest["repos"][repo_name]
        cases = [c for c in manifest["cases"] if c["repo"] == repo_name]
        print(f"{repo_name}: {len(cases)} cases")
        clone = ensure_clone(info["url"], cache, repo_name)
        for i, case in enumerate(cases, 1):
            status = restore_case(clone, case, out_root)
            statuses[status] = statuses.get(status, 0) + 1
            if status not in ("ok", "already_present"):
                failures.append((f"{case['merge']}_{case['key']}", status))
            if i % 10 == 0 or i == len(cases):
                print(f"  {i}/{len(cases)}")

    print("\nstatus counts:", statuses)
    if failures:
        print(f"failures ({len(failures)}):")
        for case_id, status in failures[:20]:
            print(f"  {case_id} {status}")
        if len(failures) > 20:
            print(f"  ... and {len(failures) - 20} more")
    verified = statuses.get("ok", 0) + statuses.get("already_present", 0)
    print(f"\nverified cases: {verified}")
    return 0 if not failures else 3


if __name__ == "__main__":
    sys.exit(main())
