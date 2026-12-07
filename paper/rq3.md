# RQ3: what refusing costs an agent team, compared with merging wrong

Source: `experiments/rq2/rq3.py <results dir>`. It writes `rq3.json` from the RQ2 logs and makes
no extra LLM calls.

## Method

- **C_u, the cost of a refusal:** what the resolver agent actually spent (turns, tokens,
  dollars).
- **C_w, the cost of a WRONG merge:** the redo cost of the issues it broke, i.e. what the solving
  agent originally spent on them.
  - This is a **lower bound**. It ignores the cost of *noticing* and *diagnosing* a silent break,
    which in practice needs a failing CI run or bug report and then bisection.
- **k = C_w / C_u.** This is Schesch et al.'s cost ratio of incorrect to unhandled merges, which
  they could not measure for humans.
- **CI:** 95% bootstrap over (group, seed).

## Results

| result set | refusals | resolved OK | WRONG | issues lost / WRONG | k (turns) [CI] | k (tokens) [CI] | k ($) [CI] |
|---|---:|---:|---:|---:|---|---|---|
| main (GLM) | 604 | 96.5% | 140 | 1.72 | **1.83** [1.37, 2.42] | 0.86 [0.64, 1.17] | 0.69 [0.53, 0.94] |
| replication (Qwen) | 111 | 81.1% | 21 | 1.86 | **2.14** [1.26, 3.24] | 1.50 [0.78, 2.49] | 1.49 [0.80, 2.59] |
| external (GLM) | 210 | 66.2% | 85 | 1.05 | 0.95 [0.75, 1.12] | 0.51 [0.34, 0.70] | 0.36 [0.25, 0.48] |

## Reading

1. **In agent effort (turns), a wrong merge costs about 1.8–2.1× a refusal on reference-level
   interference**, and the CI excludes 1 on both models. That holds before counting detection
   cost.
2. **In tokens and dollars, k is about 1 or below.** Resolvers read more context per turn (both
   sides plus markers), so each refusal is token-heavy.
   - Honest claim: *on redo cost alone, a refusal costs about as much as the damage it prevents.
     Including detection cost, refusing is cheaper.* Do not claim k ≫ 1 in dollars.
3. **k depends on how resolvable the refusals are.**
   - On the external set, only 66.2% of refusals were resolved correctly. Behavioural conflicts
     are hard for the resolver too, and each WRONG there loses only about 1 issue, so k < 1.
   - So "refuse when unsure" pays off when refusals carry enough information to be resolved. That
     is the case for reference-level conflicts, where Lattice's report names the dangling symbol
     or arity mismatch.
4. **Break-even.** A conservative tool beats an aggressive one when
   `extra refusals per WRONG avoided < k`. On the main set at N=8, Lattice vs Mergiraf trades
   (69.6 − 45.0) = 24.6 extra refusals per 100 landings for 24.6 fewer WRONG, i.e. 1.0 refusal
   per WRONG avoided. That is below k in turns (1.83) and roughly break-even in dollars before
   detection cost.

## Caveats

- The redo cost uses the original solve cost. A real redo after a silent break must also untangle
  the broken state, so it is likely more expensive.
- The external-set k mixes tools with very different refusal reliability: git's resolvers broke
  37 of its 74 N=8 refusals. Report k per result set, not pooled.
