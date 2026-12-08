# RQ2: merge tools under concurrent coding agents

Every LLM call (agents, resolvers, task authoring) uses `z-ai/glm-5.3-flash` via OpenRouter
(project rule). Total spend on the evidence below: $9.33. Earlier runs with other models are in
`experiments/rq2/results/excluded_nonglm/` and are **not** evidence.

| result set | tasks | seeds | branches (solved) | spend |
|---|---|---|---|---:|
| `results/` (main) | 6 groups written by us, designed to interfere | 5 | 240 (99.2%) | $5.47 |
| `results_ext/` (external) | 4 groups written by GLM 5.3 Flash from a neutral brief | 5 | 160 (100%) | $3.68 + $0.18 authoring |

Reproduce with `report.py <dir>`, `gate.py <dir>`, `rq3.py <dir>` in `experiments/rq2/`. All
Lattice rows are from commit `152c4ce`, which fixed two bugs this experiment found; the pre-fix
main-set results are in `results/archive_prefix/`.

## Setup

- **Agent:** a tool loop (list/read/write/edit files, run tests, done), capped at 25 turns to
  solve an issue and 15 to resolve a merge.
- **Branches:** every agent forks from base. Per (group, seed) the 8 branches are generated once
  and landed onto `main` in a seeded order with each tool. N = 2/4/8 lands a prefix of that order,
  so all tools see identical branches.
- **Outcomes per landing:**
  - `clean_ok`: clean merge, nothing broke.
  - `WRONG`: clean merge that broke a test which passed on both inputs (Schesch et al.'s
    *incorrect*).
  - `refused`: the tool conflicted, or Lattice's checks rejected the merge. A resolver agent then
    fixes it.
  - `refused_broken`: the resolver's result still broke something.
- **Survival:** the share of landed issues whose hidden test passes on final `main`.
- **CIs:** 95% percentile bootstrap over (group, seed) units.
- **Interference type**, found by building each WRONG tree:
  - *Reference-level*: the merged tree does not compile or import.
  - *Behavioural*: it builds but an assertion fails.

## Main result (our tasks)

| N | tool | landings | WRONG | WRONG rate [95% CI] | refusal rate | final survival [CI] |
|---|---|---:|---:|---|---:|---|
| 2 | git | 60 | 6 | 10.0% [3.3, 18.3] | 23.3% | 98.3% [95.0, 100] |
| 2 | Mergiraf | 60 | 9 | 15.0% [6.7, 23.3] | 6.7% | 88.3% [76.7, 98.3] |
| 2 | Lattice | 60 | **0** | **0.0%** | 26.7% | 98.3% [95.0, 100] |
| 4 | git | 120 | 13 | 10.8% [5.8, 15.8] | 45.8% | 95.0% [87.5, 100] |
| 4 | Mergiraf | 120 | 23 | 19.2% [11.7, 27.5] | 28.3% | 83.3% [70.0, 94.2] |
| 4 | Lattice | 120 | **0** | **0.0%** | 45.8% | 98.3% [95.8, 100] |
| 8 | git | 240 | 30 | 12.5% [9.2, 16.2] | 62.9% | 90.0% [80.0, 97.5] |
| 8 | Mergiraf | 240 | 59 | 24.6% [18.8, 30.0] | 45.0% | 67.9% [51.7, 83.3] |
| 8 | Lattice | 240 | **0** | **0.0%** | 69.6% | **95.8%** [88.8, 100] |

Paired WRONG-rate differences at N=8 all exclude 0:
- Lattice − git: [−16.2, −9.2]
- Lattice − Mergiraf: [−30.0, −19.2]
- Mergiraf − git: [7.5, 16.7]

WRONG types across all N:

| tool | reference-level | behavioural |
|---|---:|---:|
| git | 20 | 29 |
| Mergiraf | 60 | 31 |
| Lattice | 0 | 0 |

## External tasks (written by GLM 5.3 Flash from a neutral brief)

The brief (`experiments/rq2/author.py`) asks for 8 realistic same-week feature requests on a
small project. It does not mention merge tools, renames or interference, and it never sees our
groups. Every draft went through the same acceptance rule (`accept.py`; log in
`results/authoring.md`):
- validate the draft;
- if it fails, re-author once;
- if it fails again, drop the group;
- never edit tasks by hand.

Six groups were attempted; four were accepted:
- `ext_ts_events` and `ext_py_recipes`: accepted on the first draft.
- `ext_py_library` and `ext_ts_parking`: accepted on the second draft.
- Both Rust groups were dropped (`ext_rs_grades`: malformed twice; `ext_rs_payroll`: malformed,
  then a reference that failed its own test).

So the external set has no Rust.

| N | tool | landings | WRONG | WRONG rate [CI] | refusal rate | final survival [CI] |
|---|---|---:|---:|---|---:|---|
| 2 | git / Mergiraf / Lattice | 40 each | 0 / 0 / 0 | 0.0% | 15.0% / 15.0% / 7.5% | 100% each |
| 4 | git | 80 | 2 | 2.5% [0.0, 6.2] | 31.2% | 98.8% |
| 4 | Mergiraf | 80 | 1 | 1.2% [0.0, 3.8] | 23.8% | 98.8% |
| 4 | Lattice | 80 | 1 | 1.2% [0.0, 3.8] | 13.8% | 98.8% |
| 8 | git | 160 | 5 | 3.1% [0.6, 6.2] | 51.9% | 81.9% [65.6, 96.2] |
| 8 | Mergiraf | 160 | 5 | 3.1% [1.2, 5.6] | 36.9% | 87.5% [72.5, 98.1] |
| 8 | Lattice | 160 | 6 | 3.8% [1.2, 6.2] | **25.0%** | **96.2%** [93.8, 98.8] |

WRONG at N=8, per group:

| group | git | Mergiraf | Lattice |
|---|---|---|---|
| ext_py_library | 3/40 | 1/40 | 0/40 |
| ext_py_recipes | 0/40 | 0/40 | 2/40 |
| ext_ts_events | 0/40 | 0/40 | 0/40 |
| ext_ts_parking | 2/40 | 4/40 | 4/40 |

WRONG types across all N:

| tool | reference-level | behavioural |
|---|---:|---:|
| git | 4 | 3 |
| Mergiraf | 0 | 6 |
| Lattice | 0 | 7 |

- **Naturally written concurrent features rarely produce silent breakage with any tool** (about
  3–4% at N=8). The three tools' WRONG rates are statistically indistinguishable.
- **Lattice still has zero reference-level WRONG.** Its remaining WRONG landings are behavioural:
  in `ext_ts_parking`, `lost_ticket_fee` and `overpayment_change` interact through payment
  semantics.
- **Lattice wins on resolution work and outcome.** It refuses least (25.0% vs 36.9% vs 51.9%)
  and has the highest final survival (96.2%).

## Merge-time test gate (no extra LLM calls)

A gate refuses any merge that a tool produced cleanly if a test already in the tree (base tests
plus the tests each agent wrote for its own issue) passed on both inputs but fails on the merged
tree, or if the tree still contains conflict markers. Hidden acceptance tests are never used by
the gate. Analysis: `gate.py`. It is first-order: refusals the gate would add are counted, but
later landings are not replayed.

| set, N=8 | tool | WRONG | gate catches | WRONG rate: no gate → gate [CI] | refusal rate: no gate → gate |
|---|---|---:|---:|---|---|
| main | git | 30 | 26 (87%) | 12.5% → **1.7%** [0.0, 3.8] | 62.9% → 73.8% |
| main | Mergiraf | 59 | 43 (73%) | 24.6% → **6.7%** [3.8, 10.0] | 45.0% → 62.9% |
| main | Lattice | 0 | n/a | 0.0% → **0.0%** | 69.6% → 69.6% |
| external | git | 5 | 3 (60%) | 3.1% → **1.2%** [0.0, 3.1] | 51.9% → 53.8% |
| external | Mergiraf | 5 | 5 (100%) | 3.1% → **0.0%** | 36.9% → 40.0% |
| external | Lattice | 6 | 6 (100%) | 3.8% → **0.0%** | 25.0% → **28.8%** |

1. **The two defences are complementary.** Lattice's structural checks remove every
   reference-level break. The test gate catches the behavioural breaks Lattice misses: all 6 on
   the external set, at the cost of 3.8 points more refusals. **Lattice + gate is the only
   configuration with 0 WRONG on both sets.** It also has the lowest refusal rate on the external
   set (28.8%) of any zero-WRONG option.
2. **The gate alone is not enough for aggressive tools.** On the main set, Mergiraf + gate still
   lets 6.7% through, because many of its breaks are not covered by the agents' own tests. It also
   pays an extra 17.9 points of refusals.
3. **The gate is cheap to add:** it runs tests that are already there, and refuses only when a
   test regressed relative to both parents. No gate refusal hit a correct merge, so its precision
   here is 100%.

## Findings

1. **Under reference-level interference** (renames, signatures, removed names), Lattice
   eliminates silent breakage: 0 WRONG in 420 landings. Mergiraf breaks about 1 in 4 landings at
   N=8 and git 1 in 8, and Mergiraf gets worse as concurrency rises (15.0% → 19.2% → 24.6%).
2. **Under natural interference** (external tasks), silent breakage is rare for every tool. What
   remains is behavioural and no merge tool sees it, Lattice included.
3. **A merge-time test gate closes the behavioural gap.** Lattice + gate reaches 0 WRONG on both
   task sets. On the external set it refuses least among the zero-WRONG options.
4. **Refusing well matters more than refusing often.** git refuses most, its resolvers break many
   refusals, and it ends with the lowest survival (81.9% external, N=8).

## Threats and caveats

- **Task provenance.**
  - The main set is self-authored and interference-designed.
  - The external set has 4 groups, one author model (the same model as the agents), no Rust, and
    low interference.
  - Real-world interference frequency is far lower still (Xia et al.: 1 in 834). Results are
    conditional on interference occurring.
- **One model** for all roles. A stronger-model replication was run but excluded under the
  GLM-only rule.
- **Bugs fixed mid-study.** Two Lattice bugs were found and fixed (`152c4ce`); pre-fix data is
  archived.
- **rs_bank `fee`** was rewritten after the first run (its spec contradicted two issues) and
  re-run with all tools.
- **The gate analysis is first-order:** gate refusals would change later merge inputs.
- **Mergiraf fallback.** When Mergiraf times out or errors, the adapter falls back to
  `git merge-file` for that file.
