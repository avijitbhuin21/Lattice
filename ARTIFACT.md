# Artifact: Refuse or Resolve? Evaluating Merge Tools for Concurrent Coding Agents

Everything needed to reproduce the paper's tables and figures, from
<https://github.com/avijitbhuin21/Lattice> at tag `v0.4.0-paper`. The paper source is in `paper/`
(`draft.md`; the IEEE version is built to `paper/latex/ieee/main.pdf` by
`paper/latex/build_ieee.py`).

## Contents

| path | what |
|---|---|
| `phase0/` | replayed-history corpus manifest, restore script, Tier A harness (RQ1) |
| `crates/lattice-merge/` | Lattice's merge engine and post-merge checks (Rust) |
| `crates/agent-bench/src/bin/tree-merge.rs` | whole-tree Lattice merge used by the agent experiment |
| `experiments/rq2/` | agent harness: OpenRouter tool-loop agent, test oracle, merge adapters, runner, reports |
| `experiments/rq2/tasks/` | 6 self-authored and 4 externally authored task groups (issues, hidden tests, references) |
| `experiments/rq2/results*/` | per-landing `sequence.json`, per-branch `record.json`, cost ledgers, reports |
| `paper/` | draft, figures (`paper/figures/make_figures.py`), LaTeX build, notes per RQ |

Regenerable merge trees (`main_*`, `premerge_*`, branch `tree/`) are not included; the runner
recreates them.

## Requirements

- Rust (pinned by `rust-toolchain.toml`), Python 3.12+, Node 22+ (runs `.ts` natively), git.
- Mergiraf 0.18.0 on `PATH` (`cargo install mergiraf --version 0.18.0 --locked`).
- Python packages in a venv: `tree_sitter==0.26.*`, `tree_sitter_rust`, `tree_sitter_typescript`,
  `tree_sitter_python`, `pytest`, `hypothesis`, `matplotlib`.
- For the agent experiment only: an OpenRouter key in `.env` (`OPENROUTER_API_KEY`,
  `OPENROUTER_BASE_URL`, `OPENROUTER_LLM_MODEL=z-ai/glm-5.3-flash`).
- For the PDF only: `pandoc` and `tectonic`.

## Reproduce without any model calls

All tables and figures can be recomputed from the committed records:

```
# RQ1 (about 4 minutes)
venv/bin/python phase0/bench/restore_corpus.py
cargo run -q --release -p agent-bench --bin corpus-merge -- phase0/corpus --out rust_verdicts.jsonl
venv/bin/python phase0/bench/harness.py phase0/corpus --rust-verdicts rust_verdicts.jsonl \
  --mergiraf "$(which mergiraf)" --json phase0/harness_results.json

# RQ2 and RQ3 tables (seconds)
cd experiments/rq2
../../venv/bin/python report.py results        # main set
../../venv/bin/python report.py results_ext    # external set
../../venv/bin/python rq3.py results
../../venv/bin/python rq3.py results_ext
cd ../..

# figures and PDF
venv/bin/python paper/figures/make_figures.py
venv/bin/python paper/latex/build_ieee.py   # IEEE version + arXiv source bundle (paper/latex/ieee/)
venv/bin/python paper/latex/build.py        # generic two-column draft (paper/latex/main.pdf)
```

## Re-run the agent experiment

```
cargo build --release -p agent-bench --bin tree-merge
cd experiments/rq2
../../venv/bin/python validate.py                                  # check every task group
../../venv/bin/python run.py gen  --seeds 0 1 2 3 4 --ns 8         # agent branches
../../venv/bin/python run.py land --seeds 0 1 2 3 4 --ns 2 4 8 \
  --tools git mergiraf lattice mergiraf+gate lattice+gate          # landings
```

- Use `--results results_ext --groups ext_...` for the external set.
- `--budget` is a hard USD cap; the original runs cost $12.58 in total.
- OpenRouter calls send `HTTP-Referer: https://1staid4sme.com/` and the title
  `1staid4sme-Agent`; change them in `experiments/rq2/llm.py` for your own account.
- Model outputs are not deterministic, so a re-run reproduces the distributions, not the exact
  per-landing outcomes. The committed records are the ones the paper reports.

## External task authoring

`experiments/rq2/author.py` holds the neutral brief. `experiments/rq2/accept.py` applies the
acceptance rule (validate, re-author once, otherwise drop) and logs each decision to
`experiments/rq2/results/authoring.md`. Rejected drafts are kept under
`experiments/rq2/results/rejected_*`.

## Not evidence

`experiments/rq2/results/excluded_nonglm/` holds earlier runs that used other models (a Qwen
replication, and tasks authored by Claude, GPT and Gemini). The paper uses GLM 5.3 Flash for every
role, and these runs are not cited. They are kept in the repository for transparency and left out
of the artifact archive.
