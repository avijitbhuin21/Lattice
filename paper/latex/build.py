"""Build paper/latex/main.tex and paper/latex/main.pdf from paper/draft.md.

    venv/bin/python paper/latex/build.py

The draft cites as [Key] or [Key1, Key2]. This turns those into pandoc citations resolved
against refs.bib, drops the hand-written reference list, points figures at the PDF versions,
then runs pandoc (LaTeX) and tectonic (PDF).
"""
from __future__ import annotations

import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PAPER = HERE.parent
BIB = HERE / "refs.bib"


def keys() -> set[str]:
    """Citation keys defined in refs.bib."""
    return set(re.findall(r"@\w+\{([^,]+),", BIB.read_text()))


def convert_citations(text: str, known: set[str]) -> str:
    """Rewrite [A, B] / [A, cited in B] brackets whose tokens are all known keys."""
    def repl(m: re.Match) -> str:
        parts = [p.strip() for p in m.group(1).split(",")]
        out = []
        for p in parts:
            k = p.removeprefix("cited in ").strip()
            if k not in known:
                return m.group(0)
            out.append(("cited in " if p.startswith("cited in") else "") + "@" + k)
        return "[" + "; ".join(out) + "]"
    return re.sub(r"\[([A-Za-z]+\d{2}(?:,\s*(?:cited in\s+)?[A-Za-z]+\d{2})*)\]", repl, text)


def fix_lists(text: str) -> str:
    """Insert the blank line pandoc needs before a list that follows a paragraph line."""
    out, prev = [], ""
    for line in text.split("\n"):
        is_item = bool(re.match(r"\s*(?:[-*]|\d+\.)\s", line))
        prev_item = bool(re.match(r"\s*(?:[-*]|\d+\.)\s", prev))
        if is_item and prev.strip() and not prev_item and not prev.lstrip().startswith("|"):
            out.append("")
        out.append(line)
        prev = line
    return "\n".join(out)


def captions(text: str) -> str:
    """Turn a bold 'Table N. ...' line followed by a pipe table into a pandoc table caption."""
    return re.sub(r"^\*\*Table \d+\. (.+?)\*\*[ \t]*\n\n((?:\|[^\n]*\n)+)",
                  lambda m: m.group(2) + "\nTable: " + m.group(1) + "\n", text, flags=re.M)


def main() -> int:
    src = (PAPER / "draft.md").read_text()
    src = src[: src.index("## References")]
    src = re.sub(r"^\*Draft v[^\n]*\n(?:[^\n]+\n)*?\n", "", src, count=1, flags=re.M)
    src = src.replace("(figures/fig1_wrong_vs_n.png)", "(figures/fig1_wrong_vs_n.pdf)")
    src = src.replace("(figures/fig2_gate_n8.png)", "(figures/fig2_gate_n8.pdf)")
    title, body = src.split("\n", 1)
    title = title.lstrip("# ").strip()
    abstract, body = body.split("## 1. Introduction", 1)
    abstract = fix_lists(abstract.replace("## Abstract", "").strip())
    body = "## 1. Introduction" + body
    body = re.sub(r"^(#{2,4}) \d+(?:\.\d+)*\.? ", r"\1 ", body, flags=re.M)
    body = fix_lists(captions(body)) + "\n\n## References {-}\n\n::: {#refs}\n:::\n"
    unresolved = set(re.findall(r"\[([A-Z][A-Za-z]+\d{2})\]", body)) - keys()
    md = convert_citations(body, keys())
    abstract_yaml = "\n".join("  " + l for l in convert_citations(abstract, keys()).split("\n"))
    meta = (f"---\ntitle: \"{title}\"\nauthor: \"Anonymous (draft)\"\n"
            f"abstract: |\n{abstract_yaml}\n"
            "bibliography: refs.bib\nlink-citations: true\n"
            "classoption: twocolumn\ngeometry: margin=0.75in\nfontsize: 10pt\n---\n\n")
    work = HERE / "main.md"
    work.write_text(meta + md)
    if not (HERE / "figures").exists():
        shutil.copytree(PAPER / "figures", HERE / "figures",
                        ignore=shutil.ignore_patterns("*.py", "*.png"))
    common = ["pandoc", "main.md", "--citeproc", "--number-sections",
              "--shift-heading-level-by=-1", "--lua-filter=twocol.lua", "-H", "header.tex", "-s"]
    subprocess.run(common + ["-o", "main.tex"], cwd=HERE, check=True)
    r = subprocess.run(common + ["--pdf-engine=tectonic", "-o", "main.pdf"], cwd=HERE,
                       capture_output=True, text=True)
    if r.returncode != 0:
        print(r.stderr[-3000:])
        return 1
    if unresolved:
        print("UNRESOLVED citation keys:", sorted(unresolved))
    print(f"wrote {HERE / 'main.tex'} and {HERE / 'main.pdf'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
