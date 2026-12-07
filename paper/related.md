# Related work and framing (Step 1 of PAPER-PLAN.md)

Status legend: **[read]** = section-level read of the primary source; **[abs]** = abstract read from
arXiv; **[report]** = only from the TinyFish deep-research report
(https://agent.tinyfish.ai/research/01a24f9d-7bc5-79b4-8d2a-e6985c8a9b49). Check [report] items
against the primary source before citing them.

## Verdict: framing B (modified)

The metric critique **is already published**. Schesch et al. (ASE'24) separate incorrect clean merges
from unhandled ones, use tests as the oracle, weight the two with a cost factor `k`, and in §9.3.1 argue
that comparing against the commit history rewards Git's wrong clean merges. Leading with "the metric is
broken" (framing A) would be read as a rediscovery.

The concurrent-agent space (framing B as written) is also crowded: at least eight 2025-26 papers.
**But every one of them holds the merge tool fixed (git merge or concatenation) and varies the
coordination.** None compares merge *tools* under concurrent agents. That gap is ours.

Proposed headline: *Under concurrent coding agents, how does the choice of merge tool change silent
breakage?* Hold the agents fixed and vary git / Mergiraf / Lattice. Report WRONG / MISSED in
Schesch's terms (citing them for the metric).

Our two contributions that survive the literature check:
1. **An empirical trivial-policy control on a full replayed-merge corpus.** `all_ours` scores 22.3%
   developer-match vs Mergiraf 0.18.0 25.9% on 224 cases (`MERGE-FEASIBILITY.md` §13). No paper found runs this.
   - Mori & Hashimoto make the same argument only in theory.
   - Shen uses pick-left/right/longer/union baselines, but only on 49 conflict hunks under an LLM
     judge. They are not shown to be competitive with real tools.
   - Schesch has no trivial policy at all.

   Cite all three as the closest work and claim the measurement, not the idea.
2. **The merge-tool axis in the agent experiment** (Step 2), plus the silent-wrong-rate gap on replayed
   history: 17/224 (7.6%) for shipped Lattice vs 52/224 (23.2%) for Mergiraf 0.18.0 (§13). The older
   8.1%/23.8% pair is from §10's 223-case prototype table, so don't mix the two.

Drop or demote these as novelty claims:
- "WRONG vs MISSED" as a new taxonomy. It is Schesch's Incorrect vs Unhandled; use their terms or
  explicitly map ours onto them.
- "Count only failures the merge introduces". `stale` (Xia et al.) does exactly this for agent patches.

Risk to the Step 2 hypothesis: `stale` found interference in only **1 of 834** runs on real mined
Django PR pairs, against 97% on constructed tasks. Real independent issues may rarely interfere, so
the tasks must be constructed to touch shared code. Report the natural conflict rate as a finding
(the plan's §6 already anticipates this). AgenticFlict measures a 27.67% textual-conflict rate on
agent PRs, which is the counterpoint.

## Closest work (section-level reads)

**Schesch, Featherman, Yang, Roberts, Ernst — *Evaluation of Version Control Merge Tools*, ASE 2024,
DOI 10.1145/3691620.3695075, arXiv:2410.09934. [read]**
- Labels each merge Correct / Unhandled / Incorrect using the project's test suite. Fails on
  compile, test, exception or timeout.
- Reclassifies "unhandled" merges that also contain a wrong hunk, using a fixup tool (IVn).
- Cost model: `Cost(T) = (unhandled + k·incorrect)`, `EffortReduction = 1 − Cost/Manual`. Spork is
  best at k=1 and second-worst by k≈2.
- Includes deleted-branch merges and uses 42k Java projects. Java only. No trivial-policy baseline.
- §9.3.1 explicitly rejects history-match: it "will reward Git Merge while penalizing a correct
  tool".
- Threats: tests under-detect incorrect merges, so their counts are lower bounds.

How we differ:
- Their oracle is tests, which needs projects that build. Ours combines history-match, a suite
  oracle and hidden-conflict checks.
- They have no degenerate-policy control and no agent setting, and they don't evaluate Mergiraf.
- They are Java-only, while we cover Rust, TS and Python.

**Mori & Hashimoto — *On the Correctness of Software Merge*, arXiv:2607.07987 (2026). [read]**
- Defines merge correctness as parsable + "universal": all and only both branches' edits, shared
  edits once, formalised as a categorical pushout.
- 43,774 Java file merges. Their tool d3j produces no incorrect results while existing tools do.
- Argues counting conflict-free merges ignores "trivial merges that simply overwrite the entire
  content".
- Observes that developers often "took one branch and discarded the other", so developer
  resolutions violate universality.
- Their guarantee is syntactic and structural only; semantic correctness is future work.

How we differ: they give a theoretical trivial-merge argument, while we give an empirical one on
replayed history. Their criterion is syntactic, while our hidden-conflict check targets semantic
interference. They also corroborate our finding that human ground truth is side-taking-heavy.

**Shen — *Can LLMs Resolve Real Java Merge Conflicts? An Evaluation with a Calibrated
LLM-as-Judge*, arXiv:2607.27674 (2026). [read]**
- Uses ConflictBench and a developer-match G-Eval judge calibrated to 100% precision / 64.6% recall
  on 292 labelled cases.
- LLMs match the developer about 55% of the time on 49 true conflicts, vs AutoMerge 36.7%, once
  abstentions count as misses.
- Includes pick-left/right/longer/union baselines because developers often keep one side, but these
  are per-hunk and not reported as competitive with the real tools.
- The LLM judge accepted 4 of 5 structurally invalid resolutions.

How we differ: whole-corpus trivial control vs per-hunk baselines, and no LLM judge in the loop.

**Xia, Wu, Park — *Passes Alone, Fails Together* (`stale`), arXiv:2609.25396 (2026). [read]**
- Benchmark for semantic interference between parallel-agent patches.
- Runs the same tests on each patch alone and on the combination, counting only failures
  introduced by combining.
- Merge is plain git; it only considers pairs that merge textually cleanly.
- Interference: 1 of 834 runs on mined Django pairs vs 97% on constructed tasks. A message
  describing the concurrent change recovers 82%.

How we differ: they hold git fixed and ask whether agents interfere; we vary the merge tool and ask
which tools surface or prevent the interference. Their differential-test idea is the same one behind
our differential checks, so cite it.

**Mediratta, Xiao, Stone, Biswas — *Decentralized Multi-Agent Coordination and Communication in
Shared Codebases* (ParallACT), arXiv:2611.00314 (2026). [read]**
- Orchestrator-free paired tasks, complementary or contradictory.
- Reconciler is concatenation, git merge, or an off-the-shelf resolver.
- Contradictory pairs drop from 62% to 16% for Claude Code. Communication recovers little.

How we differ: they never vary the merge algorithm; git merge is a fixed reconciler arm.

## Concurrent / multi-agent coding (all hold the merge tool fixed)

- **Muku — *NP-Bench* / Nerveplane, arXiv:2610.07261. [abs]** Up-front scheduling of disjoint scopes;
  clean integration goes from 1/9 to 9/9 and conflicts from 13 to 0, judged off a real git merge.
  Prevention by scheduling, not by a better merge.
- **Nikolaev — *Claim Plane*, arXiv:2607.21909. [abs]** Pre-write admission of declared
  ChangeIntents. Feasibility evidence only (6 pairs). Close to Lattice's claims/intent layer; cite it
  if the paper mentions intents.
- **Ogenrwot & Businge — *AgenticFlict*, arXiv:2604.03551. [abs]** 142k agent PRs; textual-conflict
  rate 27.67% under deterministic merge simulation. Use it to motivate how often agent PRs conflict.
- **Cho & Lee — *AgentRoom*, arXiv:2608.23740. [abs]** and **Pugachev — *CodeCRDT*,
  arXiv:2510.18893. [abs]** CRDT-shared workspaces avoid textual merges entirely. CodeCRDT still
  reports 5-10% semantic conflicts, which supports "clean ≠ correct".
- **Geng & Neubig — *CAID*, arXiv:2603.21489. [abs]** Isolated workspaces plus test-verified
  integration.
- **Lyu et al. — *CoAgent*, arXiv:2606.15376. [abs]** Concurrency control (advisory, saga undo) for
  agents on a shared git tree.

## Structured / semistructured merge

- **Mergiraf** (tree-sitter, GPL). Our main baseline; run it only as a subprocess.
- **Larsén et al. — *Spork*, TSE 49(1) 2023, arXiv:2202.05329. [report]**
- **Leßenich, Apel, Lengauer — *JDime* (auto-tuning), ASE journal 2014. [cited in Schesch]**
- **Shen et al. — *IntelliMerge*, OOPSLA 2019. [cited in Schesch]** Schesch found it rarely
  applicable and more often incorrect than git.
- **Cavalcanti, Borba, Accioly — *Evaluating and improving semistructured merge*, OOPSLA 2017. [cited
  in Schesch]** Added-false-positive / added-false-negative framing. It is the earliest two-sided
  error split, so cite it alongside Schesch.
- **Duarte, Borba, Cavalcanti — *LastMerge*, arXiv:2507.19687. [abs]** Generic structured merge.
  Mergiraf misses 42% fewer false negatives than Spork.
- **Lopes et al. — *MergirafSemi*, arXiv:2608.11345. [abs]** More structure means more automatic
  resolutions but more missed real conflicts. This is the precision/recall trade-off we should use
  to frame Lattice's lower solve rate.
- **Seibt et al. — *Leveraging structure in software merge*, TSE 2022. [cited in Schesch]** Earlier
  use of tests as the oracle.
- **Zhu & He — *AutoMerge* (version space algebra), OOPSLA 2018. [cited in Schesch]**
- **GumTree** (Falleri et al.). Differencing substrate; cite it in Background.

## Patch theory / conflicts-as-state

- Darcs, **Pijul** (Mimram & Di Giusto, categorical patches), **Jujutsu** (first-class conflicts).
  [not yet read] Use them in Background for our operation algebra (T1-T4). Mori & Hashimoto's pushout
  framing is the same lineage.

## Semantic / hidden-conflict detection

- **Sousa, Dillig, Lahiri — *SafeMerge*, OOPSLA 2018. [report]** Verified semantic
  conflict-freedom; too expensive at scale (Schesch's view).
- **Brun, Holmes, Ernst, Notkin — *Crystal*, FSE 2011 / TSE 2013. [cited in Schesch]** Over 9% of
  textually clean git merges fail to build or test, per Schesch. The report's "33%" figure is
  unverified; use 9%.
- **Da Silva et al.** (Borba group). Semantic-conflict detection via generated tests. [report] There
  is also a 2025 Portuguese-language follow-up using LLM-generated tests, arXiv:2507.06762 [title
  only].

## Learned / LLM merge resolution (all use developer-match)

- **Svyatkovskiy et al. — *MergeBERT*, ESEC/FSE 2022. [report]** The report says roughly 74% of
  token-level resolutions take one side. Verify that before quoting it; if it holds, it is direct
  support for the `all_ours` result.
- **Dinella et al. — *DeepMerge*, TSE 49(4) 2023. [cited in Schesch]**
- **Zhang et al. — *ConGra*, arXiv:2409.14121. [abs]** 44,948 conflicts, graded by complexity;
  match-based scoring.
- **Schesch & Ernst — *Merge-Bench* / LLMergeJ, arXiv:2605.25890. [abs]** 7,938 hunks, ground truth
  is the developer's resolution. So Schesch themselves fall back to developer-match for LLMs, which is
  exactly where the trivial-policy control matters.

## Still to verify before citing

- MergeBERT's one-side statistic and the number it comes from.
- Whether Schesch et al.'s appendix (UW-CSE-24-09-01) has any trivial-policy result.
- Venue of Mori & Hashimoto. The report says ASE 2025; arXiv says 2026-07.
- Pijul/Darcs/jj primary references for Background.
