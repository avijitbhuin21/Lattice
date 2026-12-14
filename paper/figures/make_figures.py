"""Generate the paper's figures from the committed RQ2 results (no LLM calls).

    venv/bin/python paper/figures/make_figures.py

Writes PDF and PNG files next to this script. Uses experiments/rq2/report.py's metrics so the
figures match the tables exactly.
"""
from __future__ import annotations

import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
matplotlib.rcParams["pdf.fonttype"] = 42
matplotlib.rcParams["ps.fonttype"] = 42
import matplotlib.pyplot as plt  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "experiments" / "rq2"))
import report  # noqa: E402

OUT = Path(__file__).resolve().parent
COLORS = {"git": "#7f7f7f", "mergiraf": "#d62728", "lattice": "#1f77b4",
          "mergiraf+gate": "#ff9896", "lattice+gate": "#aec7e8"}
LABELS = {"git": "git", "mergiraf": "Mergiraf", "lattice": "Lattice",
          "mergiraf+gate": "Mergiraf + gate", "lattice+gate": "Lattice + gate"}


def load(results: str) -> list[dict]:
    """All landing sequences in one results directory."""
    report.RESULTS = ROOT / "experiments" / "rq2" / results
    return report.load()


def series(seqs: list[dict], tool: str, key: str) -> list[float]:
    """Metric value for N = 2, 4, 8."""
    return [report.metrics([s for s in seqs if s["tool"] == tool and s["n"] == n])[key]
            for n in (2, 4, 8)]


def save(fig, name: str) -> None:
    """Write PDF (for LaTeX) and PNG (for review)."""
    fig.tight_layout()
    fig.savefig(OUT / f"{name}.pdf")
    fig.savefig(OUT / f"{name}.png", dpi=160)
    plt.close(fig)


def fig_wrong_vs_n(main: list[dict], ext: list[dict]) -> None:
    """Figure 1: silent-break (WRONG) rate against number of concurrent agents."""
    fig, axes = plt.subplots(1, 2, figsize=(7.0, 2.6), sharey=True)
    for ax, seqs, title in ((axes[0], main, "Interfering tasks (main)"),
                            (axes[1], ext, "Naturally written tasks (external)")):
        for tool in ("git", "mergiraf", "lattice"):
            ax.plot([2, 4, 8], series(seqs, tool, "wrong_rate"), marker="o",
                    color=COLORS[tool], label=LABELS[tool])
        ax.set_title(title, fontsize=9)
        ax.set_xticks([2, 4, 8])
        ax.set_xlabel("concurrent agents (N)")
        ax.grid(alpha=0.3)
    axes[0].set_ylabel("silently wrong landings (%)")
    axes[0].legend(fontsize=8, frameon=False)
    save(fig, "fig1_wrong_vs_n")


def fig_gate(main: list[dict], ext: list[dict]) -> None:
    """Figure 2: WRONG rate, refusal rate and final survival at N=8, with and without the gate."""
    tools = ("git", "mergiraf", "mergiraf+gate", "lattice", "lattice+gate")
    metrics = (("wrong_rate", "silently wrong (%)"), ("refusal_rate", "refused (%)"),
               ("final_issue_survival", "work surviving (%)"))
    fig, axes = plt.subplots(2, 3, figsize=(7.0, 4.6))
    for row, (seqs, name) in enumerate(((main, "main"), (ext, "external"))):
        for col, (key, label) in enumerate(metrics):
            ax = axes[row][col]
            vals = [report.metrics([s for s in seqs if s["tool"] == t and s["n"] == 8])[key]
                    for t in tools]
            ax.bar(range(len(tools)), vals, color=[COLORS[t] for t in tools])
            ax.set_xticks(range(len(tools)))
            ax.set_xticklabels([LABELS[t] for t in tools], fontsize=6.5, rotation=35, ha="right")
            ax.set_ylim(0, max(vals) * 1.18 if max(vals) > 0 else 1)
            if row == 0:
                ax.set_title(label, fontsize=9)
            if col == 0:
                ax.set_ylabel(f"{name} set, N=8", fontsize=8)
            ax.grid(axis="y", alpha=0.3)
            for i, v in enumerate(vals):
                ax.text(i, v, f"{v:.1f}", ha="center", va="bottom", fontsize=6)
    save(fig, "fig2_gate_n8")


def main() -> int:
    main_seqs, ext_seqs = load("results"), load("results_ext")
    fig_wrong_vs_n(main_seqs, ext_seqs)
    fig_gate(main_seqs, ext_seqs)
    for t in ("git", "mergiraf", "lattice"):
        print(t, "main", series(main_seqs, t, "wrong_rate"), "ext", series(ext_seqs, t, "wrong_rate"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
