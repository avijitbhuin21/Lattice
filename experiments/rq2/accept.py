"""Apply the external-authoring acceptance rule to every ext_* group, identically.

For each group: if tasks/<g> exists and validates, accept. Otherwise move the draft to
results/rejected_<g>_v1 and re-author once with the same brief. If v2 also fails or is
malformed, drop the group. Appends one line per decision to results/authoring.md.

    accept.py <group>|<lang>|<domain> [...]
"""
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PY = str(HERE.parents[1] / "venv" / "bin" / "python")
LOG = HERE / "results" / "authoring.md"


def valid(g: str) -> tuple[bool, str]:
    """Run validate.py on one group; return (ok, first problems)."""
    if not (HERE / "tasks" / g / "group.json").exists():
        return False, "no draft (malformed or failed authoring)"
    p = subprocess.run([PY, "validate.py", g], cwd=HERE, capture_output=True, text=True)
    return p.returncode == 0, " ".join(p.stdout.split("\n")[1:4]).strip()


def log(line: str) -> None:
    """Append one decision line."""
    if not LOG.exists():
        LOG.write_text("# External-authoring decisions (GLM 5.3 Flash)\n\n")
    with LOG.open("a") as f:
        f.write(f"- {line}\n")
    print(line)


def main() -> int:
    for spec in sys.argv[1:]:
        g, lang, domain = spec.split("|")
        ok, why = valid(g)
        if ok:
            log(f"{g}: v1 accepted")
            continue
        draft = HERE / "tasks" / g
        if draft.exists():
            draft.rename(HERE / "results" / f"rejected_{g}_v1")
        subprocess.run([PY, "author.py", g, lang, domain], cwd=HERE,
                       stdout=open(HERE / "results" / f"author_{g}_v2.log", "w"),
                       stderr=subprocess.STDOUT)
        ok2, why2 = valid(g)
        if ok2:
            log(f"{g}: v1 rejected ({why[:160]}); v2 accepted")
        else:
            if (HERE / "tasks" / g).exists():
                (HERE / "tasks" / g).rename(HERE / "results" / f"rejected_{g}_v2")
            log(f"{g}: v1 rejected ({why[:160]}); v2 rejected ({why2[:160]}); DROPPED")
    return 0


if __name__ == "__main__":
    sys.exit(main())
