"""Restore the multi-file merge corpus from the pinned manifest, verifying integrity.

Layout per case, chosen to keep Windows path lengths bounded and to preserve each file's
extension so the merge driver can detect its language exactly as a host would:

  phase0/multifile/<repo>/<merge10>_<key>/
    meta.json          repo, merge/base/parent SHAs, and the file table (index -> real path)
    files/<NN>/base.rs left.rs right.rs actual.rs     (absent revisions simply have no file)

A case is written only when the recomputed content key matches the manifest; otherwise the
inputs are not the ones the manifest pins and the case is reported instead of accepted.

Usage:
  python phase0/bench/restore_multifile.py
  python phase0/bench/restore_multifile.py --repo cargo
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

MANIFEST = Path("phase0/bench/multifile_manifest.json")
CACHE = Path("phase0/.clonecache")
REVS = ("base", "left", "right", "actual")


def git(repo: Path, *args: str) -> subprocess.CompletedProcess:
    """Run a git command against a clone, capturing text output."""
    return subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True, encoding="utf-8", errors="replace", check=False,
    )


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


def ensure_clone(name: str, url: str | None) -> Path | None:
    """Ensure a blobless bare clone exists for a repo."""
    dest = CACHE / f"{name}.git"
    if dest.exists():
        return dest
    if not url:
        return None
    CACHE.mkdir(parents=True, exist_ok=True)
    print(f"  cloning {url} (blobless, bare) -> {dest}", flush=True)
    subprocess.run(["git", "clone", "--filter=blob:none", "--bare", url, str(dest)], check=True)
    return dest


def restore_case(clone: Path, case: dict, out_root: Path) -> str:
    """Restore one case, returning a status string."""
    case_dir = out_root / case["repo"] / f"{case['merge'][:10]}_{case['key']}"
    if (case_dir / "meta.json").exists():
        return "already_present"

    revs = {"base": case["base"], "left": case["p1"], "right": case["p2"], "actual": case["merge"]}
    paths = [e["path"] for e in case["files"]]
    texts_by_path, unavailable = gitblobs.case_texts(clone, revs, paths)
    if unavailable:
        return "blobs_unavailable"
    files = []
    for entry in case["files"]:
        texts = texts_by_path[entry["path"]]
        for rev in REVS:
            expected = rev in entry["present"]
            if expected != (texts[rev] is not None):
                return "presence_mismatch"
        files.append({**entry, "text": texts})

    if not case_key(files).startswith(case["key"]):
        return "key_mismatch"

    table = []
    for i, f in enumerate(files):
        ext = "." + f["path"].rsplit(".", 1)[-1]
        slot = case_dir / "files" / f"{i:03d}"
        slot.mkdir(parents=True, exist_ok=True)
        for rev in REVS:
            if f["text"][rev] is not None:
                (slot / f"{rev}{ext}").write_text(f["text"][rev], encoding="utf-8", newline="")
        table.append({
            "index": i, "dir": f"files/{i:03d}", "ext": ext,
            "path": f["path"], "lang": f["lang"], "present": f["present"],
            "changed_left": f["changed_left"], "changed_right": f["changed_right"],
        })
    (case_dir / "meta.json").write_text(
        json.dumps({
            "repo": case["repo"], "merge": case["merge"], "base": case["base"],
            "p1": case["p1"], "p2": case["p2"], "key": case["key"],
            "langs": case["langs"], "files": table,
        }, indent=1),
        encoding="utf-8",
    )
    return "ok"


def main() -> int:
    """Restore the multi-file corpus and report per-status counts."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--manifest", default=str(MANIFEST))
    ap.add_argument("--out", default="phase0/multifile")
    ap.add_argument("--repo", action="append")
    args = ap.parse_args()

    manifest = json.loads(Path(args.manifest).read_text(encoding="utf-8"))
    out_root = Path(args.out)
    wanted = set(args.repo) if args.repo else set(manifest["repos"])
    unknown = wanted - set(manifest["repos"])
    if unknown:
        print(f"ERROR: not in manifest: {sorted(unknown)}", file=sys.stderr)
        return 1

    statuses: collections.Counter = collections.Counter()
    failures: list[tuple[str, str]] = []
    for repo_name in sorted(wanted):
        cases = [c for c in manifest["cases"] if c["repo"] == repo_name]
        print(f"{repo_name}: {len(cases)} cases", flush=True)
        clone = ensure_clone(repo_name, manifest["repos"][repo_name].get("url"))
        if clone is None:
            statuses["no_clone"] += len(cases)
            failures.append((repo_name, "no_clone"))
            continue
        for i, case in enumerate(cases, 1):
            status = restore_case(clone, case, out_root)
            statuses[status] += 1
            if status not in ("ok", "already_present"):
                failures.append((f"{case['merge'][:10]}_{case['key']}", status))
            if i % 5 == 0 or i == len(cases):
                print(f"  {i}/{len(cases)}", flush=True)

    print("\nstatus counts:", dict(statuses))
    if failures:
        print(f"failures ({len(failures)}):")
        for case_id, status in failures[:20]:
            print(f"  {case_id} {status}")
    verified = statuses["ok"] + statuses["already_present"]
    print(f"\nverified cases: {verified}")
    return 0 if not failures else 3


if __name__ == "__main__":
    sys.exit(main())
