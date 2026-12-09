"""Build the IEEE (IEEEtran conference) paper and an arXiv source bundle from paper/draft.md.

    venv/bin/python paper/latex/build_ieee.py

Writes paper/latex/ieee/main.tex, main.pdf, and arxiv-source.tar.gz (main.tex, main.bbl,
figures). The body is forced to ASCII-plus-LaTeX so the same source compiles under tectonic
(XeTeX) here and pdflatex on arXiv.
"""
from __future__ import annotations

import re
import shutil
import subprocess
import sys
import tarfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
PAPER = HERE.parent
OUT = HERE / "ieee"
sys.path.insert(0, str(HERE))
from build import captions, convert_citations, fix_lists, keys  # noqa: E402

AUTHOR = r"\IEEEauthorblockN{Avijit Bhuin}\IEEEauthorblockA{Independent Researcher}"
KEYWORDS = ("merge conflicts, structured merge, version control, LLM coding agents, "
            "multi-agent software engineering, empirical evaluation")
UNICODE = {
    "\u2192": r"\ensuremath{\rightarrow}", "\u2212": r"\ensuremath{-}", "\u00d7": r"\ensuremath{\times}",
    "\u2265": r"\ensuremath{\geq}", "\u2264": r"\ensuremath{\leq}", "\u2248": r"\ensuremath{\approx}",
    "\u2026": r"\ldots{}", "\u2013": "--", "\u2014": "---", "\u2019": "'", "\u2018": "`",
    "\u201c": "``", "\u201d": "''", "\u00e9": r"\'{e}", "\u00e8": r"\`{e}", "\u00e4": r'\"{a}',
    "\u00f6": r'\"{o}', "\u00fc": r'\"{u}', "\u00df": r"\ss{}", "\u00a0": "~",
}
TEMPLATE = r"""\documentclass[conference]{IEEEtran}
\usepackage[T1]{fontenc}
\usepackage{amsmath,amssymb}
\usepackage{graphicx,booktabs,adjustbox}
\usepackage{cite}
\usepackage{xurl}
\usepackage[hidelinks]{hyperref}
\providecommand{\tightlist}{\setlength{\itemsep}{0pt}\setlength{\parskip}{0pt}}
\setlength{\emergencystretch}{2em}
\begin{document}
\title{%TITLE%}
\author{%AUTHOR%}
\maketitle
\begin{abstract}
%ABSTRACT%
\end{abstract}
\begin{IEEEkeywords}
%KEYWORDS%
\end{IEEEkeywords}
%BODY%
\bibliographystyle{IEEEtran}
\bibliography{refs}
\end{document}
"""


def pandoc_body(md: str) -> str:
    """Convert a markdown fragment to LaTeX with the two-column filter and natbib citations."""
    r = subprocess.run(["pandoc", "-f", "markdown", "-t", "latex", "--natbib",
                        "--shift-heading-level-by=-1", f"--lua-filter={HERE / 'twocol.lua'}"],
                       input=md, capture_output=True, text=True, check=True)
    tex = re.sub(r"\\cite(?:p|t|alp|alt)\*?(?:\[[^\]]*\])*\{", r"\\cite{", r.stdout)
    return tex


def ascii_only(tex: str) -> str:
    """Replace known non-ASCII characters with LaTeX; fail on anything left over."""
    for ch, rep in UNICODE.items():
        tex = tex.replace(ch, rep)
    bad = sorted({c for c in tex if ord(c) > 127})
    if bad:
        raise SystemExit(f"non-ASCII characters left in body: {bad!r}")
    return tex


def pandoc_id(heading: str) -> str:
    """Pandoc's auto identifier for a heading text."""
    s = re.sub(r"[^\w\s.-]", "", heading.lower())
    s = re.sub(r"\s+", "-", s.strip())
    return re.sub(r"^[^a-z]+", "", s)


def section_refs(body: str) -> str:
    """Replace '§3' / '§6.2' with Section/Subsection \\ref to the heading that carried that number."""
    ids = {}
    for hashes, num, text in re.findall(r"^(#{2,4}) (\d+(?:\.\d+)*)\.? (.+)$", body, re.M):
        ids[num] = pandoc_id(text)
    def repl(m: re.Match) -> str:
        num = m.group(1)
        if num not in ids:
            raise SystemExit(f"cross-reference to unknown section {num}")
        word = "Section" if "." not in num else "Section"
        return f"{word} \\ref{{{ids[num]}}}"
    return re.sub(r"§(\d+(?:\.\d+)*)", repl, body)


def main() -> int:
    src = (PAPER / "draft.md").read_text()
    src = src[: src.index("## References")]
    src = re.sub(r"^\*Draft v[^\n]*\n(?:[^\n]+\n)*?\n", "", src, count=1, flags=re.M)
    src = src.replace("(figures/fig1_wrong_vs_n.png)", "(figures/fig1_wrong_vs_n.pdf)")
    src = src.replace("(figures/fig2_gate_n8.png)", "(figures/fig2_gate_n8.pdf)")
    title, body = src.split("\n", 1)
    title = title.lstrip("# ").strip()
    abstract, body = body.split("## 1. Introduction", 1)
    abstract = abstract.replace("## Abstract", "").strip()
    body = "## 1. Introduction" + body
    body = section_refs(body)
    body = re.sub(r"^(#{2,4}) \d+(?:\.\d+)*\.? ", r"\1 ", body, flags=re.M)
    known = keys()
    missing = set(re.findall(r"\[([A-Z][A-Za-z]+\d{2})\]", body)) - known
    if missing:
        raise SystemExit(f"unknown citation keys: {sorted(missing)}")
    body_tex = ascii_only(pandoc_body(convert_citations(fix_lists(captions(body)), known)))
    abs_tex = ascii_only(pandoc_body(abstract))
    tex = (TEMPLATE.replace("%TITLE%", ascii_only(title)).replace("%AUTHOR%", AUTHOR)
           .replace("%ABSTRACT%", abs_tex).replace("%KEYWORDS%", KEYWORDS)
           .replace("%BODY%", body_tex))
    if OUT.exists():
        shutil.rmtree(OUT)
    (OUT / "figures").mkdir(parents=True)
    for f in ("fig1_wrong_vs_n.pdf", "fig2_gate_n8.pdf"):
        shutil.copy(PAPER / "figures" / f, OUT / "figures" / f)
    shutil.copy(HERE / "refs.bib", OUT / "refs.bib")
    (OUT / "main.tex").write_text(tex)
    r = subprocess.run(["tectonic", "-k", "main.tex"], cwd=OUT, capture_output=True, text=True)
    if r.returncode != 0:
        print(r.stdout[-3000:], r.stderr[-3000:])
        return 1
    warn = [l for l in (r.stdout + r.stderr).splitlines()
            if re.search(r"undefined|Citation .* undefined|multiply defined", l, re.I)]
    for l in warn:
        print("WARN", l)
    with tarfile.open(OUT / "arxiv-source.tar.gz", "w:gz") as t:
        for name in ("main.tex", "main.bbl", "figures/fig1_wrong_vs_n.pdf", "figures/fig2_gate_n8.pdf"):
            t.add(OUT / name, arcname=name)
    for junk in ("main.aux", "main.log", "main.out", "main.blg"):
        (OUT / junk).unlink(missing_ok=True)
    print(f"wrote {OUT / 'main.pdf'} and {OUT / 'arxiv-source.tar.gz'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
