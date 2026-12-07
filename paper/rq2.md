# RQ2: merge tools under concurrent coding agents

Sources: `experiments/rq2/report.py <results dir>`. The harness and task format are described in
`experiments/rq2/README.md`. Total LLM spend across everything was $11.32.

| result set | tasks | model | seeds | spend |
|---|---|---|---|---:|
| `results/` (main) | 6 groups written by us, designed to interfere | GLM 5.3 Flash | 5 | $5.47 |
| `results_qwen/` (replication) | same 6 groups | Qwen3-Coder-Next | 1 | $0.86 |
| `results_ext/` (external) | 3 groups written by Claude Sonnet 5 from a neutral brief | GLM 5.3 Flash | 5 | $3.27 + $1.73 authoring |

All Lattice numbers are from commit `152c4ce`, which fixed two bugs this experiment found. The
pre-fix main-set Lattice results are archived in `results/archive_prefix/` and
`results/report_prefix.json`.

## Setup

- **Agent:** a tool loop (list/read/write/edit files, run tests, done), capped at 25 turns to
  solve an issue and 15 to resolve a merge. Calls go via OpenRouter, tagged with the app title
  `1staid4sme-Agent`.
- **Task groups:** 8 issues each, with a hidden acceptance test and a validated reference
  solution.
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
- **Interference type** (found by building each WRONG tree):
  - *Reference-level*: the merged tree does not compile or import.
  - *Behavioural*: it builds but an assertion fails.

## Main result (our tasks, GLM 5.3 Flash, 5 seeds, 240 branches, 99.2% solved)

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

Paired differences in WRONG rate at N=8:
- Lattice − git: [−16.2, −9.2]
- Lattice − Mergiraf: [−30.0, −19.2]
- Mergiraf − git: [7.5, 16.7]

All three exclude 0. Of the WRONG landings, git's were 38 reference-level and 11 behavioural, and
Mergiraf's 79 reference-level and 12 behavioural. Lattice's checks catch the reference-level class.

## Replication with a stronger model (Qwen3-Coder-Next, 1 seed, 48 branches, 95.8% solved)

| N=8 | WRONG rate [CI] | refusal rate | final survival |
|---|---|---:|---:|
| git | 8.3% [2.1, 16.7] | 62.5% | 64.6% |
| Mergiraf | 25.0% [14.6, 33.3] | 37.5% | 60.4% |
| Lattice | 2.1% [0.0, 6.2] | 60.4% | 81.2% |

The ordering is the same. Lattice − Mergiraf is [−33.3, −12.5]; Lattice − git spans 0 on a
single seed.

## External tasks (written by another model, not designed to interfere)

Three groups were authored by Claude Sonnet 5 from a brief asking for realistic same-week
feature requests. The brief does not mention merge tools or interference patterns
(`experiments/rq2/author.py`). The first `ext_ts_events` draft failed validation (unsupported
TypeScript syntax). It was re-authored once, and the rejected draft is kept in
`results/rejected_ext_ts_events_v1/`.

| N=8 | WRONG / landings | refusal rate | final survival [CI] |
|---|---|---:|---|
| git | 13/120 (10.8%) | 61.7% | 45.8% [24.2, 68.3] |
| Mergiraf | 24/120 (20.0%) | 28.3% | 75.0% [55.0, 90.0] |
| Lattice | 23/120 (19.2%) | 18.3% | 68.3% [48.3, 88.3] |

WRONG at N=8, per group:

| group | git | Mergiraf | Lattice |
|---|---|---|---|
| ext_py_library | 3/40 | 1/40 | **0/40** |
| ext_ts_events | 5/40 | **0/40** | **0/40** |
| ext_rs_grades | 5/40 | 23/40 | 23/40 |

- **Every** Lattice and Mergiraf WRONG landing on the external set is behavioural. The tree
  builds; an assertion fails.
- In `ext_rs_grades`, one issue redefines `average_for_student` (missing scores count as zero),
  and three others (`csv_export`, `top_student`, `assignment_stats`) are specified against the
  old semantics. Every merge is textually and referentially clean. No structural merge tool can
  see the conflict, so Lattice and Mergiraf fail identically.

## Findings

1. **Reference-level interference** (renames, signature changes, removed names): Lattice
   eliminates silent breakage. It had 0 of 420 WRONG landings with GLM and 1 of 84 with Qwen, and
   was 0/80 on the two external groups without behavioural coupling. Mergiraf silently breaks
   about 1 landing in 4 at N=8, and git 1 in 8.
2. **Concurrency makes Mergiraf worse:** WRONG goes 15.0% → 19.2% → 24.6% for N = 2, 4, 8, and
   final survival falls to 67.9%.
3. **Behavioural interference defeats every merge tool, Lattice included.** On independently
   written tasks, Lattice and Mergiraf are indistinguishable on WRONG (CI [−2.5, 0.0]). Lattice's
   checks are reference-level; behavioural conflicts need tests or semantic analysis (SafeMerge;
   `stale`'s differential testing). **The paper must say this plainly.**
4. **git's low WRONG rate on the external set is not safety.** It refuses 61.7% of landings, its
   resolvers then break 37 of 74 refusals, and final survival is the worst of the three at 45.8%.
   Refusing only helps when resolution is reliable (see RQ3).
5. **Lattice does the least resolution work on the external set** (18.3% refusals vs 28.3% and
   61.7%) without adding any WRONG over Mergiraf. Its precision is better: it refuses less while
   catching every reference-level case.

## Threats and caveats

- **Task provenance.**
  - The main set is self-authored and interference-designed.
  - The external set (3 groups, one author model) shows the main-set effect does not transfer to
    behavioural coupling.
  - Real-world interference frequency is far lower (Xia et al.: 1 in 834). All results are
    *conditional on interference*.
- **Bugs fixed mid-study.** Two Lattice bugs were found here and fixed in `152c4ce`. Every
  reported Lattice row is post-fix; the pre-fix data is archived.
- **rs_bank `fee`** was rewritten after the first run (its spec contradicted two other issues),
  and rs_bank was re-run with all tools.
- **Mergiraf fallback.** When Mergiraf times out or errors, the adapter falls back to
  `git merge-file` for that file.
