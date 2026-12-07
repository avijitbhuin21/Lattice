"""Test oracle: run a tree's visible tests plus per-issue hidden tests, one verdict each."""
from __future__ import annotations

import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PYTHON = str(ROOT / "venv" / "bin" / "python")
SKIP_DIRS = {".git", "target", "node_modules", "__pycache__", ".pytest_cache", ".lat"}
TIMEOUT = 180


def copy_tree(src: Path, dst: Path) -> None:
    """Copy a working tree, skipping VCS/build directories.

    Files get fresh mtimes (shutil.copy, not copy2): cargo decides freshness by mtime against a
    shared CARGO_TARGET_DIR, so an old base-file mtime would make it reuse a library compiled
    from a different tree's version of that file.
    """
    shutil.copytree(src, dst, ignore=shutil.ignore_patterns(*SKIP_DIRS), dirs_exist_ok=True,
                    copy_function=shutil.copy)


def hidden_name(lang: str, iid: str) -> str:
    """Relative path of an issue's hidden test file."""
    return {"python": f"tests/test_hidden_{iid}.py",
            "typescript": f"tests/hidden_{iid}.test.ts",
            "rust": f"tests/hidden_{iid}.rs"}[lang]


def _run(cmd: list[str], cwd: Path, env: dict | None = None) -> tuple[int, str]:
    """Run a command, returning (exit code, combined output); timeouts count as failure."""
    try:
        p = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, errors="replace",
                           timeout=TIMEOUT, env={**os.environ, **(env or {})})
        return p.returncode, p.stdout + p.stderr
    except subprocess.TimeoutExpired:
        return 124, "TIMEOUT"


def _has_markers(tree: Path) -> bool:
    """True if any text file still contains merge conflict markers."""
    for p in tree.rglob("*"):
        if p.is_file() and not (set(p.parts) & SKIP_DIRS):
            try:
                if re.search(r"^(<{7}|>{7})( |$)", p.read_text(errors="ignore"), re.M):
                    return True
            except OSError:
                pass
    return False


def run_visible(tree: Path, lang: str, cargo_target: Path | None = None) -> tuple[bool, str]:
    """Run only the tests already in the tree (what an agent sees). Returns (ok, output)."""
    if lang == "python":
        code, out = _run([PYTHON, "-m", "pytest", "-q", "-p", "no:cacheprovider", "-x"], tree)
    elif lang == "typescript":
        files = sorted(str(p.relative_to(tree)) for p in (tree / "tests").glob("*.test.ts"))
        code, out = _run(["node", "--test", *files], tree)
    else:
        env = {"CARGO_TARGET_DIR": str(cargo_target)} if cargo_target else None
        code, out = _run(["cargo", "test", "--quiet", "--offline"], tree, env)
    return code == 0, out


def evaluate(tree: Path, lang: str, hidden: dict[str, list[Path]],
             cargo_target: Path | None = None) -> dict:
    """Overlay hidden tests for `hidden` issues onto a copy of `tree` and run everything.

    Returns {"markers": bool, "visible": bool, "issues": {iid: bool}}. Visible means every
    non-hidden test in the tree passes; each issue is judged by its own hidden file only.
    """
    with tempfile.TemporaryDirectory(prefix="rq2eval-", dir=ROOT / ".rustic" / "tmp") as td:
        work = Path(td) / "w"
        copy_tree(tree, work)
        markers = _has_markers(work)
        for iid, files in hidden.items():
            for f in files:
                dest = work / hidden_name(lang, iid)
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(f, dest)
        hidden_paths = {iid: hidden_name(lang, iid) for iid in hidden}
        if lang == "python":
            return {"markers": markers, **_eval_python(work, hidden_paths)}
        if lang == "typescript":
            return {"markers": markers, **_eval_ts(work, hidden_paths)}
        return {"markers": markers, **_eval_rust(work, hidden_paths, cargo_target)}


def _eval_python(work: Path, hidden: dict[str, str]) -> dict:
    """One pytest run for the visible tests (hidden files ignored), one per hidden file.

    Separate processes matter: a hidden test that fails to import (the normal case on base)
    is a collection error that would otherwise abort or pollute the visible run.
    """
    base_cmd = [PYTHON, "-m", "pytest", "-q", "-p", "no:cacheprovider"]
    ignores = [f"--ignore={p}" for p in hidden.values()]
    code, _ = _run(base_cmd + ignores, work)
    visible = code == 0
    issues = {iid: _run(base_cmd + [path], work)[0] == 0 for iid, path in hidden.items()}
    return {"visible": visible, "issues": issues}


def _eval_ts(work: Path, hidden: dict[str, str]) -> dict:
    """Node's test runner, one process per hidden file plus one for the visible files."""
    hidden_set = set(hidden.values())
    vis_files = sorted(str(p.relative_to(work)) for p in (work / "tests").glob("*.test.ts")
                       if str(p.relative_to(work)) not in hidden_set)
    visible = _run(["node", "--test", *vis_files], work)[0] == 0 if vis_files else True
    issues = {iid: _run(["node", "--test", path], work)[0] == 0 for iid, path in hidden.items()}
    return {"visible": visible, "issues": issues}


def _eval_rust(work: Path, hidden: dict[str, str], cargo_target: Path | None) -> dict:
    """Visible suite without the hidden files, then each hidden target with `--test`.

    One test target that fails to compile aborts the whole `cargo test` run, and on base every
    hidden test fails to compile by design, so they must never share a run.
    """
    env = {"CARGO_TARGET_DIR": str(cargo_target)} if cargo_target else None
    stash = work.parent / "_hidden_stash"
    stash.mkdir(exist_ok=True)
    for path in hidden.values():
        shutil.move(str(work / path), str(stash / Path(path).name))
    code, _ = _run(["cargo", "test", "--offline", "--no-fail-fast"], work, env)
    visible = code == 0
    for path in hidden.values():
        shutil.move(str(stash / Path(path).name), str(work / path))
    issues = {iid: _run(["cargo", "test", "--offline", "--test", Path(path).stem], work,
                        env)[0] == 0
              for iid, path in hidden.items()}
    return {"visible": visible, "issues": issues}
