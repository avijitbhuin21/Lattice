"""Validate RQ2 task groups: hidden tests fail on base, pass with the reference, and combine."""
from __future__ import annotations

import json
import shutil
import sys
import tempfile
from pathlib import Path

from oracle import ROOT, copy_tree, evaluate

TASKS = Path(__file__).resolve().parent / "tasks"


def hidden_file(group: Path, iid: str) -> Path:
    """The single hidden test file for an issue."""
    files = sorted((group / "issues" / iid).glob("hidden.*"))
    if len(files) != 1:
        raise ValueError(f"{group.name}/{iid}: expected exactly one hidden.* file")
    return files[0]


def apply_reference(tree: Path, group: Path, iid: str) -> None:
    """Overlay an issue's reference solution files onto tree."""
    ref = group / "issues" / iid / "reference"
    for p in ref.rglob("*"):
        if p.is_file():
            dest = tree / p.relative_to(ref)
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(p, dest)


def validate(group: Path) -> list[str]:
    """Return a list of problems with one task group (empty = valid)."""
    meta = json.loads((group / "group.json").read_text())
    lang, issues = meta["lang"], meta["issues"]
    problems: list[str] = []
    if len(issues) != 8:
        problems.append(f"expected 8 issues, got {len(issues)}")
    hidden = {i: [hidden_file(group, i)] for i in issues}
    target = ROOT / ".rustic" / "tmp" / f"cargo-validate-{group.name}"
    base = evaluate(group / "repo", lang, hidden, target)
    if not base["visible"]:
        problems.append("visible tests fail on base")
    for i, ok in base["issues"].items():
        if ok:
            problems.append(f"{i}: hidden test already passes on base")
    with tempfile.TemporaryDirectory(dir=ROOT / ".rustic" / "tmp") as td:
        for i in issues:
            tree = Path(td) / i
            copy_tree(group / "repo", tree)
            apply_reference(tree, group, i)
            r = evaluate(tree, lang, {i: hidden[i]}, target)
            if not r["issues"][i]:
                problems.append(f"{i}: reference does not pass its hidden test")
            if not r["visible"]:
                problems.append(f"{i}: reference breaks visible tests")
        # Pairwise overlap: how many issues share a file with another (interference potential).
        touched = {i: {str(p.relative_to(group / 'issues' / i / 'reference'))
                       for p in (group / "issues" / i / "reference").rglob("*") if p.is_file()}
                   for i in issues}
        shared = sum(1 for i in issues if any(touched[i] & touched[j] for j in issues if j != i))
        if shared < 6 and "author" not in meta:
            problems.append(f"only {shared}/8 issues share a file with another issue")
    return problems


def main() -> int:
    groups = [TASKS / g for g in sys.argv[1:]] or sorted(p for p in TASKS.iterdir()
                                                        if (p / "group.json").exists())
    bad = 0
    for g in groups:
        probs = validate(g)
        print(f"{g.name}: {'OK' if not probs else 'FAIL'}")
        for p in probs:
            print(f"  - {p}")
        bad += bool(probs)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
