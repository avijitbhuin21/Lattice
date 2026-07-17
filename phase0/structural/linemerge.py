"""Line-level 3-way merge via `git merge-file --diff3` plus conflict-marker parsing."""
from __future__ import annotations

import subprocess
import tempfile
from dataclasses import dataclass
from pathlib import Path


@dataclass
class Hunk:
    """One conflict hunk with all three sides' lines."""

    ours: list[str]
    base: list[str]
    theirs: list[str]


Segment = list  # plain context lines
MergedDoc = list  # of Segment | Hunk


def line_merge(base: str, left: str, right: str) -> tuple[int, str]:
    """Run git's 3-way line merge; return (conflict_count, diff3-marked output)."""
    with tempfile.TemporaryDirectory() as td:
        pb, pl, pr = Path(td, "base"), Path(td, "left"), Path(td, "right")
        pb.write_text(base, encoding="utf-8", newline="")
        pl.write_text(left, encoding="utf-8", newline="")
        pr.write_text(right, encoding="utf-8", newline="")
        proc = subprocess.run(
            ["git", "merge-file", "--diff3", "-p",
             "-L", "ours", "-L", "base", "-L", "theirs",
             str(pl), str(pb), str(pr)],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
    if proc.returncode < 0:
        raise RuntimeError(f"git merge-file failed: {proc.stderr}")
    return proc.returncode, proc.stdout


def parse_markers(marked: str) -> MergedDoc:
    """Split diff3-marked merge output into context segments and Hunk objects."""
    doc: MergedDoc = []
    context: list[str] = []
    lines = marked.splitlines()
    i = 0
    while i < len(lines):
        line = lines[i]
        if line.startswith("<<<<<<<"):
            if context:
                doc.append(context)
                context = []
            ours: list[str] = []
            base: list[str] = []
            theirs: list[str] = []
            bucket = ours
            i += 1
            while i < len(lines) and not lines[i].startswith(">>>>>>>"):
                if lines[i].startswith("|||||||"):
                    bucket = base
                elif lines[i].startswith("======="):
                    bucket = theirs
                else:
                    bucket.append(lines[i])
                i += 1
            doc.append(Hunk(ours, base, theirs))
        else:
            context.append(line)
        i += 1
    if context:
        doc.append(context)
    return doc


def render(doc: MergedDoc, trailing_newline: bool) -> str:
    """Render a document whose hunks have been replaced by plain segments back to text."""
    out: list[str] = []
    for seg in doc:
        if isinstance(seg, Hunk):
            raise ValueError("unresolved hunk")
        out.extend(seg)
    text = "\n".join(out)
    return text + ("\n" if trailing_newline and text else "")
