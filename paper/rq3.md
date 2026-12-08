# RQ3: what refusing costs an agent team, compared with merging wrong

Source: `experiments/rq2/rq3.py <results dir>`. It uses no extra LLM calls, and every call it
analyses was made with GLM 5.3 Flash.

## Method

- **C_u, the cost of a refusal:** what the resolver agent actually spent (turns, tokens,
  dollars).
- **C_w, the cost of a WRONG merge:** the redo cost of the issues it broke, i.e. what the solving
  agent originally spent on them.
  - This is a **lower bound**. It ignores detecting and diagnosing a silent break, which in
    practice needs a failing CI run or bug report and then bisection.
- **k = C_w / C_u.** This is Schesch et al.'s cost ratio of incorrect to unhandled merges, which
  they could not measure for humans.
- **CI:** 95% bootstrap over (group, seed).

## Results

| result set | refusals | resolved OK | WRONG | issues lost / WRONG | k (turns) [CI] | k (tokens) [CI] | k ($) [CI] |
|---|---:|---:|---:|---:|---|---|---|
| main | 604 | 96.5% | 140 | 1.72 | **1.83** [1.37, 2.42] | 0.86 [0.64, 1.17] | 0.69 [0.53, 0.94] |
| external | 252 | 85.7% | 20 | 0.95 | 1.07 [0.75, 1.44] | 0.67 [0.33, 1.15] | 0.57 [0.29, 0.94] |

## Reading

1. **In agent effort, a wrong merge costs more than a refusal.** On the main set it costs about
   1.8× in turns (CI excludes 1). On the external set the two are about equal, because each WRONG
   loses less than one issue on average.
2. **In tokens and dollars, the redo cost alone is about equal to or below a refusal's cost.**
   Resolvers read both sides plus conflict markers on every turn.
   - Honest claim: *on redo cost alone, a refusal costs about what the damage costs to repair;
     once detection is counted, refusing is cheaper.* Do not claim k ≫ 1.
3. **What makes refusal worthwhile is that it is reliable and targeted.** Agents resolved 96.5%
   (main) and 85.7% (external) of refusals correctly.
   - Lattice refuses least on the external set and still catches every reference-level break, so
     it minimises refusal cost and WRONG cost at the same time.
   - In the real replay, the merge-time test gate adds 1.9 points of refusals to Lattice on the
     external set (25.0% → 26.9%) and removes every remaining WRONG (`paper/rq2.md`).
   - Gate refusals are the hardest to resolve: they carry only a failing test, and resolvers
     broke 10 of 14 on the external set. That is why Lattice's own refusals, which name the
     conflict, are worth more than gate refusals.
4. **Break-even.** A conservative tool beats an aggressive one when the extra refusals per WRONG
   avoided are below k. On the main set at N=8, Lattice vs Mergiraf costs 24.6 extra refusals per
   100 landings for 24.6 fewer WRONG, i.e. 1.0 refusal per WRONG avoided. That is below k in turns
   (1.83) and about break-even in dollars before detection cost.

## Caveats

- The redo cost uses the original solve cost. A real redo after a silent break must also untangle
  the broken state.
- Report k per result set, not pooled. The sets differ in how resolvable their conflicts are.
