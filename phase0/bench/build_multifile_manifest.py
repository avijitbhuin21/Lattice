"""Build a pinned manifest of multi-file merge cases for cross-file check validation.

One case is one two-parent merge commit, and it carries *every* supported-language file
changed on either side since the merge base — not only the files git conflicted on. Hidden
conflicts live in files that merge cleanly (one side deletes a definition, the other adds a
reference to it in a different file), so a conflicted-files-only corpus cannot contain the
phenomenon being measured.

Each case pins the full base/parent SHAs and a content key over all four revisions of every
file, so a restore either reproduces the exact inputs or fails loudly.

Usage:
  python phase0/bench/build_multifile_manifest.py --repo cargo --repo tokio --cases 25
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import json
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gitblobs  # noqa: E402

CACHE = Path("phase0/.clonecache")
REPO_URLS = {
    "cargo": "https://github.com/rust-lang/cargo",
    "tokio": "https://github.com/tokio-rs/tokio",
    "helix": "https://github.com/helix-editor/helix",
    "nest": "https://github.com/nestjs/nest",
    "svelte": "https://github.com/sveltejs/svelte",
    "vue-core": "https://github.com/vuejs/core",
    "numpy": "https://github.com/numpy/numpy",
    "webpack": "https://github.com/webpack/webpack",
    "pandas": "https://github.com/pandas-dev/pandas",
    "babel": "https://github.com/babel/babel",
}

EXT_LANG = {
    ".rs": "rust",
    ".ts": "typescript", ".mts": "typescript", ".cts": "typescript",
    ".tsx": "tsx",
    ".py": "python", ".pyi": "python",
    ".js": "javascript", ".mjs": "javascript", ".cjs": "javascript", ".jsx": "javascript",
}

REVS = ("base", "left", "right", "actual")


def git(repo: Path, *args: str) -> subprocess.CompletedProcess:
    """Run a git command against a clone, capturing text output."""
    return subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True, encoding="utf-8", errors="replace", check=False,
    )


def lang_of(path: str) -> str | None:
    """Language id for a path, or None when unsupported."""
    name = path.rsplit("/", 1)[-1]
    if "." not in name:
        return None
    return EXT_LANG.get("." + name.rsplit(".", 1)[-1])


def changed(repo: Path, a: str, b: str) -> list[str]:
    """Paths changed between two revisions."""
    proc = git(repo, "diff", "--name-only", f"{a}..{b}")
    return [] if proc.returncode != 0 else [p for p in proc.stdout.splitlines() if p.strip()]


def case_key(files: list[dict]) -> str:
    """Content key over every revision of every file, in path order."""
    h = hashlib.sha1()
    for f in sorted(files, key=lambda x: x["path"]):
        h.update(f["path"].encode("utf-8", "replace"))
        for rev in REVS:
            text = f["text"][rev]
            h.update(b"\x00" if text is None else text.encode("utf-8", "replace"))
            h.update(b"\x01")
    return h.hexdigest()


def collect_case(repo: Path, sha: str, max_files: int) -> dict | str | None:
    """Build one case from a merge SHA, or a rejection reason string."""
    parents = git(repo, "rev-list", "--parents", "-n", "1", sha).stdout.split()
    if len(parents) != 3:
        return "not_two_parents"
    merge, p1, p2 = parents
    mb = git(repo, "merge-base", p1, p2)
    if mb.returncode != 0 or not mb.stdout.strip():
        return "no_merge_base"
    base = mb.stdout.split()[0]

    left_changed = {p for p in changed(repo, base, p1) if lang_of(p)}
    right_changed = {p for p in changed(repo, base, p2) if lang_of(p)}
    if not left_changed or not right_changed:
        return "one_side_has_no_supported_files"
    union = sorted(left_changed | right_changed)
    by_lang = collections.Counter(lang_of(p) for p in union)
    if not any(n >= 2 for n in by_lang.values()):
        return "no_language_with_two_files"
    if len(union) > max_files:
        return "too_many_files"

    files = []
    texts_by_path, unavailable = gitblobs.case_texts(
        repo, {"base": base, "left": p1, "right": p2, "actual": merge}, union
    )
    if unavailable:
        return "blobs_unavailable"
    for path in union:
        texts = texts_by_path[path]
        if texts["base"] is None and texts["left"] is None and texts["right"] is None:
            continue
        files.append({
            "path": path,
            "lang": lang_of(path),
            "text": texts,
            "changed_left": path in left_changed,
            "changed_right": path in right_changed,
        })
    if not files:
        return "no_readable_files"
    resolved_langs = collections.Counter(f["lang"] for f in files)
    if not any(n >= 2 for n in resolved_langs.values()):
        return "no_language_with_two_files"

    return {
        "merge": merge,
        "base": base,
        "p1": p1,
        "p2": p2,
        "key": case_key(files),
        "files": files,
    }


def entry_for(repo_name: str, case: dict) -> dict:
    """Manifest entry for a case: pins, shapes and per-file presence, but no content."""
    return {
        "repo": repo_name,
        "merge": case["merge"],
        "base": case["base"],
        "p1": case["p1"],
        "p2": case["p2"],
        "key": case["key"][:12],
        "langs": dict(collections.Counter(f["lang"] for f in case["files"])),
        "files": [
            {
                "path": f["path"],
                "lang": f["lang"],
                "present": [r for r in REVS if f["text"][r] is not None],
                "changed_left": f["changed_left"],
                "changed_right": f["changed_right"],
            }
            for f in case["files"]
        ],
    }


def main() -> int:
    """Scan repos for qualifying merges and write the pinned manifest."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", action="append", required=True)
    ap.add_argument("--limit", type=int, default=250, help="merges to scan per repo")
    ap.add_argument("--cases", type=int, default=25, help="cases to keep per repo")
    ap.add_argument("--max-files", type=int, default=60,
                    help="reject (never truncate) merges with more supported files than this")
    ap.add_argument("--out", default="phase0/bench/multifile_manifest.json")
    args = ap.parse_args()

    cases: list[dict] = []
    per_repo: dict[str, int] = {}
    rejected: collections.Counter = collections.Counter()
    scanned = 0
    for name in args.repo:
        clone = CACHE / f"{name}.git"
        if not clone.exists():
            print(f"ERROR: no clone cached for {name}", file=sys.stderr)
            return 1
        merges = [m for m in git(clone, "rev-list", "--merges", "-n",
                                 str(args.limit), "HEAD").stdout.split() if m]
        kept = 0
        print(f"{name}: scanning {len(merges)} merges", flush=True)
        for sha in merges:
            if kept >= args.cases:
                break
            scanned += 1
            case = collect_case(clone, sha, args.max_files)
            if isinstance(case, str) or case is None:
                rejected[case or "unknown"] += 1
                continue
            cases.append(entry_for(name, case))
            kept += 1
            if kept % 5 == 0:
                print(f"  kept {kept}/{args.cases}", flush=True)
        per_repo[name] = kept
        print(f"  {name}: kept {kept}", flush=True)

    langs: collections.Counter = collections.Counter()
    files_total = 0
    for c in cases:
        files_total += len(c["files"])
        for lang, n in c["langs"].items():
            langs[lang] += n

    manifest = {
        "schema": 1,
        "note": (
            "Multi-file corpus for cross-file check validation. Every supported-language file "
            "changed on either side since the merge base is included, not only conflicted "
            "files, because cross-file hidden conflicts occur in files that merge cleanly. "
            "'key' is the first 12 hex of sha1 over (path, base, left, right, actual) for all "
            "files in path order; a restore that does not reproduce it fails. 'present' lists "
            "which revisions the path exists in, so delete-on-one-side is representable. "
            "Files inside a kept case are never truncated; a merge touching more than "
            "max_files_per_case supported files is rejected whole, since those are "
            "months-of-main-into-branch merges rather than the concurrent-edit shape."
        ),
        "repos": {n: {"url": REPO_URLS.get(n), "cases": per_repo[n]} for n in per_repo},
        "selection": {
            "merges_examined": scanned,
            "cases_per_repo_target": args.cases,
            "max_files_per_case": args.max_files,
            "rejected": dict(rejected),
        },
        "totals": {"cases": len(cases), "files": files_total, "files_per_lang": dict(langs)},
        "cases": sorted(cases, key=lambda c: (c["repo"], c["merge"])),
    }
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(manifest, indent=1) + "\n", encoding="utf-8")
    print(f"\nwrote {out}: {len(cases)} cases, {files_total} files")
    print("files per lang:", dict(langs))
    unmapped = [n for n in per_repo if not REPO_URLS.get(n)]
    if unmapped:
        print("WARNING unmapped repos (add to REPO_URLS):", unmapped)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
