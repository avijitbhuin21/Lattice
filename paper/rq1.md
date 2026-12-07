# RQ1: replayed history (canonical numbers)

Source of truth: `phase0/harness_results.json`, produced on macOS arm64 by:

```
cargo run -q --release -p agent-bench --bin corpus-merge -- phase0/corpus --out .rustic/tmp/rust_verdicts.jsonl
venv/bin/python phase0/bench/harness.py phase0/corpus --rust-verdicts .rustic/tmp/rust_verdicts.jsonl \
  --mergiraf "$(which mergiraf)" --json phase0/harness_results.json
```

- Corpus: 224 cases from 6 repos (cargo 25, helix 35, nest 55, svelte 35, tokio 25, vue-core 49).
- `baseline_drift`: 0 of 224.
- Mergiraf is 0.18.0 with a 10 s budget per case, so its row moves ±1–3 between runs.
- 95% CIs are percentile bootstrap with 10,000 resamples and seed 20241027. The CIs below resample
  **repos** (the conservative choice, since cases within a repo are correlated); resampling cases
  gives the same significance calls.

**Use only this table in the paper.** It supersedes `MERGE-FEASIBILITY.md` §10 (8.1% / 23.8%, a
223-case prototype run) and §13 (17 wrong for `lattice_rs`, a Windows run).

The Lattice row reflects commit `152c4ce`, which fixed two bugs found by the RQ2 agent experiment.
The second bug (`enclosing_commutative` treated any insertion as order-free once its ancestor
chain reached the commutative file root) changed 13 corpus cases:
- 6 silently wrong merges became conflicts.
- 6 correct merges also became conflicts. Those were *correct by luck*: concatenating two
  insertions inside a string literal or a function body happened to match the human's order.
- 1 correct merge became silently wrong (a reorder).

The pre-fix row is kept below for transparency.

| engine | solved | solve rate [95% CI] | clean outputs | silently wrong | wrong (content) | wrong-content rate [CI] | precision [CI] |
|---|---:|---|---:|---:|---:|---|---|
| **Lattice (`lattice_rs`, post-fix)** | 19 | 8.5% [5.3, 11.3] | 32 | 13 | 8 | 3.6% [1.2, 7.1] | 59.4% [33.3, 82.9] |
| Lattice (pre-fix, for reference) | 26 | 11.6% [8.7, 14.5] | 44 | 18 | 10 | 4.5% [1.7, 7.9] | 59.1% [46.2, 75.7] |
| Mergiraf 0.18.0 | 61 | 27.2% [22.6, 33.0] | 117 | 56 | 43 | 19.2% [12.1, 26.4] | 52.1% [45.8, 61.0] |
| git merge-file | 0 | 0.0% | 2 | 2 | 2 | 0.9% | 0.0% |
| `all_ours` (control) | 50 | 22.3% [13.5, 31.8] | 224 | 174 | 174 | 77.7% | 22.3% |
| `all_theirs` (control) | 19 | 8.5% | 224 | 205 | 205 | 91.5% | 8.5% |
| `all_union` (control) | 18 | 8.0% | 224 | 206 | 198 | 88.4% | 8.0% |

"Silently wrong" counts clean outputs that differ from the human merge. "Content" excludes pure
reorderings, which are 8 for Lattice and 13 for Mergiraf.

## Paired differences (repo bootstrap; * = CI excludes 0)

| comparison | solve rate | silently wrong | wrong content | precision |
|---|---|---|---|---|
| Lattice − Mergiraf | [−24.7, −14.5]* | [−26.6, −12.1]* | [−21.6, −9.9]* | [−18.3, 30.2] |
| **Mergiraf − `all_ours`** | **[−7.6, 17.6]** (not significant) | [−64.5, −41.1]* | [−71.0, −45.8]* | [17.4, 43.6]* |
| Lattice − `all_ours` | [−23.4, −5.5]* | [−81.3, −60.0]* | [−83.6, −62.5]* | [11.3, 62.2]* |

## Claims this supports

1. **The solve rate (match-the-human) cannot tell the best structured merge tool apart from "always
   keep ours".** Mergiraf's edge over `all_ours` is +4.9 points with a CI that spans zero, under
   both case and repo resampling. Precision and wrong-content rate *do* separate them. This is the
   empirical result no prior paper reports (see `paper/related.md`).
2. **Lattice trades solving for safety, and the trade is significant on both sides.** It solves
   about 18.7 points fewer cases and produces about 15.6 points fewer content-wrong clean merges
   (8 vs 43, ~5×).
3. **Precision is not a differentiator.** Lattice 59.4% vs Mergiraf 52.1% has a CI spanning zero.
   Don't claim it.

## Context

- **Hard core:** 155 cases neither engine solves.
  - 57 are reachable by some choice over hunk candidates.
  - 55 of those 57 are a uniform pick of one side: ours 37, theirs 14, union-reversed 3, drop 1.
  - So most "solvable" headroom is side-taking, not real merging. This supports claim 1.
- **refcheck control:** the human's own commit is flagged at 16.1%, and every engine falls in the
  14–25% range. It is not an evidence of correctness and should be reported only as a control.
