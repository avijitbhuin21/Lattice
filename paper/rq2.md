# RQ2: merge tools under concurrent coding agents

Every LLM call (agents, resolvers, task authoring) uses `z-ai/glm-5.3-flash` via OpenRouter
(project rule). Total spend on the evidence below: $12.58. Earlier runs with other models are in
`experiments/rq2/results/excluded_nonglm/` and are **not** evidence.

| result set | tasks | seeds | branches (solved) | spend |
|---|---|---|---|---:|
| `results/` (main) | 6 groups written by us, designed to interfere | 5 | 240 (99.2%) | $7.34 |
| `results_ext/` (external) | 4 groups written by GLM 5.3 Flash from a neutral brief | 5 | 160 (100%) | $5.05 + $0.18 authoring |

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

## Merge-time test gate (real replay)

`lattice+gate` and `mergiraf+gate` are run as their own tools (`run.py`, `--tools ...+gate`).
When the underlying tool merges cleanly, the gate runs the tests already in the tree: the base
tests plus the tests each agent wrote for its own issue. It refuses if they passed on both
inputs but fail on the merged tree, or if conflict markers remain. Hidden acceptance tests are
never used. A gate refusal goes to the resolver agent like any other refusal, with the failing
test output in its prompt. Every later landing then builds on the resolved tree. Same branches,
same order, GLM 5.3 Flash; gate runs cost $3.25.

| set, N=8 | tool | WRONG rate [95% CI] | refusal rate | refusals the resolver broke | final survival [CI] |
|---|---|---|---:|---:|---|
| main | Mergiraf | 24.6% [18.8, 30.0] | 45.0% | 4 | 67.9% [51.7, 83.3] |
| main | Mergiraf + gate | **0.4%** [0.0, 1.2] | 70.4% | 10 | 85.0% [72.1, 95.4] |
| main | Lattice | 0.0% | 69.6% | 6 | 95.8% [88.8, 100] |
| main | Lattice + gate | **0.0%** | 69.6% | 4 | **96.2%** [89.2, 100] |
| external | Mergiraf | 3.1% [1.2, 5.6] | 36.9% | 9 | 87.5% [72.5, 98.1] |
| external | Mergiraf + gate | **0.6%** [0.0, 1.9] | 41.9% | 26 | 71.9% [52.5, 88.1] |
| external | Lattice | 3.8% [1.2, 6.2] | 25.0% | 1 | 96.2% [93.8, 98.8] |
| external | Lattice + gate | **0.0%** | **26.9%** | 7 | **96.9%** [94.4, 98.8] |

Paired at N=8:

| comparison | set | WRONG rate | final survival |
|---|---|---|---|
| Lattice+gate − Lattice | external | [−6.2, −1.2] | [−1.2, 2.5] |
| Mergiraf+gate − Mergiraf | main | [−30.0, −18.3] | not significant |
| Mergiraf+gate − Mergiraf | external | not significant | [−31.2, −0.6] |
| Lattice+gate − Mergiraf+gate | main | [−1.2, 0.0] | not significant |
| Lattice+gate − Mergiraf+gate | external | [−1.9, 0.0] | [**10.0, 45.0**] |

1. **With a test gate, both structural tools stop almost all silent breakage.** Lattice+gate has
   0 WRONG on both sets (0 of 420 and 0 of 280 landings across all N); Mergiraf+gate has 1 at N=8
   on each set. The two are not distinguishable on WRONG.
2. **Lattice + gate keeps the most finished work.**
   - Survival differs on the external set: 96.9% vs 71.9%; the CI excludes 0.
   - The gap comes from mis-resolved refusals: 26 for Mergiraf+gate, 7 for Lattice+gate. 20 of
     Mergiraf+gate's 26 were ordinary textual conflicts; 6 were gate refusals.
   - Gate refusals tell the resolver only that a test failed; resolvers broke 10 of 14 on the
     external set.
   - Resolver outcomes are noisy: Mergiraf's textual conflicts (59 in both runs) were broken 9
     times ungated and 20 times gated.
   - The cause of Lattice's lower mis-resolution rate is NOT established. 37 of its 40 ungated
     N=8 refusals were textual conflicts; only 3 came from its checks naming a symbol. Do not
     claim "Lattice's refusals name the symbol, so they are easier to resolve".
3. **On the main set the gate added nothing to Lattice:** it fired 0 times at any N. On the
   external set it fired 7 times (6 at N=8) and Lattice+gate landed no WRONG. Histories diverge
   after a refusal, so this is not a one-to-one removal of the ungated misses.
4. **Lattice + gate refuses least among the safe options** on the external set (26.9% vs 41.9%),
   so agents do the least resolution work.

**The first-order estimate was wrong for Mergiraf.** The earlier per-landing estimate (`gate.py`)
predicted Mergiraf+gate at 6.7% WRONG on the main set; the replay gives 0.4%. The estimate scored
each landing on the original, possibly broken history. In the replay, a gated refusal is resolved
before the next landing, so breaks that cascade from an earlier break never occur. For Lattice the
estimate matched the replay (0.0% both sets; external refusals predicted 28.8%, actual 26.9%).
Report the replay; the estimate is a cautionary note.

## Findings

1. **Under reference-level interference** (renames, signatures, removed names), Lattice alone
   eliminates silent breakage: 0 WRONG in 420 landings, versus Mergiraf at 24.6% and git at 12.5%
   (N=8). Mergiraf gets worse with concurrency (15.0% → 19.2% → 24.6%).
2. **Under natural interference** (external tasks), silent breakage is rare for every tool
   (about 3–4% at N=8). What remains is behavioural, and no merge tool sees it.
3. **A merge-time test gate removes nearly all remaining silent breakage for both structural
   tools.** So the claim is *not* "Lattice is the only safe option": with a gate, Mergiraf is
   almost as safe.
4. **On top of a gate, Lattice keeps more work.** Its refusals are fewer on natural tasks (26.9%
   vs 41.9%) and were mis-resolved less often (7 vs 26), giving significantly more surviving work
   on the external set (96.9% vs 71.9%). Why its refusals are mis-resolved less often is open.
5. **Refusing well matters more than refusing often.** git refuses most and its resolvers break
   many refusals; gate refusals are the hardest to resolve because they carry only a failing test.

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
- **Gate coverage depends on agents writing tests.** Agents were told to add tests for their change; a gate is only as good as those tests.
- **Mergiraf fallback.** When Mergiraf times out or errors, the adapter falls back to
  `git merge-file` for that file.
