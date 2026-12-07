"""Whole-tree three-way merge with git, Mergiraf or Lattice. Verdict: clean/conflict/rejected."""
from __future__ import annotations

import json
import shutil
import subprocess
import tempfile
from pathlib import Path

from oracle import ROOT, SKIP_DIRS

TREE_MERGE = ROOT / "target" / "release" / "tree-merge"
MERGIRAF = shutil.which("mergiraf") or str(
    Path("/Volumes/AcasisSSDDrive/tools/rust/cargo/bin/mergiraf"))
TOOLS = ("git", "mergiraf", "lattice")


def _files(root: Path) -> set[str]:
    """Relative paths of all files under root, skipping VCS/build dirs."""
    return {str(p.relative_to(root)) for p in root.rglob("*")
            if p.is_file() and not (set(p.relative_to(root).parts) & SKIP_DIRS)}


def _read(root: Path, rel: str) -> str | None:
    """File text or None if absent."""
    p = root / rel
    return p.read_text(encoding="utf-8", errors="replace") if p.exists() else None


def _merge_file(tool: str, rel: str, b: str, l: str, r: str) -> tuple[str, bool]:
    """Merge one file both sides changed; returns (text, conflicted)."""
    ext = Path(rel).suffix
    with tempfile.TemporaryDirectory(dir=ROOT / ".rustic" / "tmp") as td:
        paths = {}
        for name, text in (("base", b), ("left", l), ("right", r)):
            paths[name] = Path(td) / f"{name}{ext}"
            paths[name].write_text(text, encoding="utf-8", newline="")
        if tool == "git":
            p = subprocess.run(["git", "merge-file", "-p", "-L", "main", "-L", "base", "-L",
                                "incoming", str(paths["left"]), str(paths["base"]),
                                str(paths["right"])], capture_output=True, text=True)
            return p.stdout, p.returncode != 0
        try:
            p = subprocess.run([MERGIRAF, "merge", str(paths["base"]), str(paths["left"]),
                                str(paths["right"]), "-t", "10000"],
                               capture_output=True, text=True, errors="replace", timeout=60)
        except subprocess.TimeoutExpired:
            p = None
        if p is None or p.returncode not in (0, 1):
            g = subprocess.run(["git", "merge-file", "-p", str(paths["left"]),
                                str(paths["base"]), str(paths["right"])],
                               capture_output=True, text=True)
            return g.stdout, g.returncode != 0
        return p.stdout, p.returncode == 1 or "<<<<<<<" in p.stdout


def _per_file_merge(tool: str, base: Path, left: Path, right: Path, out: Path) -> dict:
    """Merge every path with the same add/delete rules for git and Mergiraf."""
    conflicts = []
    for rel in sorted(_files(base) | _files(left) | _files(right)):
        b, l, r = _read(base, rel), _read(left, rel), _read(right, rel)
        if l == r:
            merged = l
        elif l == b:
            merged = r
        elif r == b:
            merged = l
        elif l is not None and r is not None:
            merged, conflicted = _merge_file(tool, rel, b or "", l, r)
            if conflicted:
                conflicts.append(rel)
        else:
            merged = l if l is not None else r
            conflicts.append(rel)
        if merged is not None:
            dest = out / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(merged, encoding="utf-8", newline="")
    return {"verdict": "conflict" if conflicts else "clean", "conflicts": conflicts,
            "defects": []}


def merge_tree(tool: str, base: Path, left: Path, right: Path, out: Path) -> dict:
    """Merge `right` (incoming branch) into `left` (current main) over `base` into `out`."""
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    if tool in ("git", "mergiraf"):
        return _per_file_merge(tool, base, left, right, out)
    report = out.parent / f".{out.name}.lattice.json"
    p = subprocess.run([str(TREE_MERGE), str(base), str(left), str(right), str(out),
                        "--json", str(report)], capture_output=True, text=True)
    if p.returncode not in (0, 1, 2) or not report.exists():
        raise RuntimeError(f"tree-merge failed: {p.stderr[:500]}")
    data = json.loads(report.read_text())
    report.unlink()
    return {"verdict": data["verdict"], "conflicts": data["conflicts"],
            "defects": data["defects"]}
