# Refuse or Resolve? Evaluating Merge Tools for Concurrent Coding Agents

*Draft v0.2. Every number traces to `paper/rq1.md`, `paper/rq2.md` and `paper/rq3.md`. Published
references are checked against Crossref (DOIs in `paper/latex/refs.bib`); 2025–26 preprints are
cited by arXiv id.*

## Abstract

Coding agents increasingly work in parallel on one repository and merge their own branches with no
human review, so the costly failure is no longer a merge conflict but a clean merge that silently
breaks the program. We study how the choice of merge tool affects that failure. We compare
line-based merging (git), structured merging (Mergiraf) and a structured merge with post-merge
reference checks (Lattice), on 224 replayed real-world conflicts and in a controlled experiment in
which 2, 4 or 8 LLM agents implement interfering features and the tools land their branches. On
replayed history, the standard score of matching the developer's resolution cannot distinguish
Mergiraf (27.2%) from a policy that always keeps one side (22.3%). Under reference-level
interference between agents, Mergiraf silently breaks 24.6% of landings with eight agents and git
12.5%, while Lattice breaks none of 420. On tasks written from a neutral brief, silent breakage is
rare for every tool (3-4%) and the remainder is behavioural, which no merge tool detects. A
merge-time test gate that reruns the tests already in the tree removes nearly all of it: Lattice
with the gate had no silent breaks in 700 landings. With a gate, the tools differ mainly in how
often their refusals are mis-resolved: on the naturally written tasks, Lattice with the gate
preserves significantly more finished work than Mergiraf with the gate (96.9% vs 71.9%). We also measure, for agents, the
cost of a wrong merge relative to a refusal: 1.8x in agent turns on interfering tasks, before
counting the cost of detecting the break.

## 1. Introduction

Merge tools were designed for a human in the loop. A conflict stops the merge, and a person reads
the markers and decides. A clean merge is trusted because a person usually reviews and tests the
result before it ships. Under that assumption, a tool that resolves more conflicts automatically
is a better tool, and the field has long measured progress that way: by the share of conflicts a
tool resolves, and how often its resolution matches the one the developer committed [Schesch24,
Larsen23, Shen26].

Coding agents remove the human from this loop. Recent systems run several agents on one
repository at once, each on its own branch, and integrate their work automatically [Xia26,
Mediratta26, Muku26, Geng26]. Agent pull requests conflict often: 27.67% textually in one large
study [Ogenrwot26]. When a merge is clean, nothing stops it: the next agent builds on whatever the
merge produced. For an agent team, two failures have very different costs:
- **a refused merge** (*unhandled* in the terminology of Schesch et al. [Schesch24]) costs an
  agent some turns to resolve;
- **a silently wrong clean merge** (*incorrect*) corrupts the shared state that every later agent
  builds on.

Existing work on parallel agents holds the merge tool fixed, usually git, and varies how the
agents coordinate [Xia26, Mediratta26, Muku26, Nikolaev26]. Existing work on merge tools
evaluates them on replayed human history, without agents [Schesch24, Larsen23, Duarte25]. Nobody
has asked: **under concurrent coding agents, how does the choice of merge tool change how often
work is silently broken, and what does refusing cost?**

### Research questions

- **RQ1 (replayed history).** How do git, Mergiraf and Lattice trade automatic resolution against
  silently wrong merges on real conflicts, and how does the standard match-the-human score compare
  with a do-nothing control?
- **RQ2 (concurrent agents).** With agents and tasks held fixed and only the merge tool varied,
  how often does each tool land a clean merge that breaks working code, and how much finished work
  survives? Does a merge-time test gate change the picture?
- **RQ3 (cost of refusing).** For agents, what is the cost ratio *k* of an incorrect merge to an
  unhandled one?

### Contributions

1. **A control for the match-the-human score.** Always keeping one's own side scores 22.3% on
   224 replayed conflicts, not significantly different from Mergiraf (§3). Prior work argued
   this in theory [Mori26] or on single hunks [Shen26]; we measure it on a full corpus.
2. **The first comparison of merge tools under concurrent LLM agents.** Agents, tasks and landing
   order are fixed; only the tool varies. The study covers two task sets, three languages, 2,100
   base landings and 1,400 gated landings (§4, §6).
3. **A separation of interference types.** In our experiments, structural checks caught all
   reference-level interference. Behavioural interference is invisible to every merge tool, but a
   merge-time test gate built from tests the agents already write caught nearly all of it (§6).
4. **An empirical estimate of k for agents** (§7), and the observation that how reliably refusals
   are resolved matters as much as how often a tool refuses.
5. **A reproducible artifact.** The pinned corpus, harnesses, task groups, every agent
   transcript's cost ledger, and per-landing records (§10).

This is a measurement paper. Lattice appears as one design point: a conservative structured
merge with reference checks. The author also develops Lattice. To limit the resulting bias, every
tool runs through the same harness on the same branches, the oracle is the tasks' own tests rather
than any tool's output, a second task set was written by an LLM from a neutral brief, and all
records are released. Two Lattice bugs that the experiment exposed were fixed during the study; we
report both and archive the pre-fix data (§8).

## 2. Background

**Line-based merge.** git's three-way merge compares each side with the common base line by line.
Changes to disjoint lines merge cleanly; changes to the same lines conflict. It knows nothing
about syntax. A clean line merge can still break a program, for example when one side renames a
function and the other adds a call to the old name in a different file. Studies of textually clean
merges find that over 9% fail to build or pass their tests, as reported by Schesch et al.
[Schesch24] citing Brun et al. [Brun11].

**Structured merge.** Structured and semistructured tools parse each version into a syntax tree
and merge at the level of declarations and nodes [Apel11, Lessenich14, Larsen23, Duarte25].
Mergiraf, the tool we evaluate, follows Spork's design [Larsen23]: it parses with tree-sitter,
matches the three syntax trees with the GumTree classic algorithm [Falleri14], merges them as sets
of parent-child-successor triples, and falls back to line merge where the trees disagree. It also
turns duplicate signatures inside order-insensitive containers into conflicts.
Structure lets these tools resolve conflicts that line merge cannot, such as two declarations
added at the same place. It also lets them produce merges that are syntactically valid but
semantically wrong. More structure means more automatic resolutions and more missed real
conflicts [Lopes26, Cavalcanti17].

**Checked structured merge.** Lattice is the third design point (§5). It merges structurally but
treats a merge as clean only if post-merge checks find nothing the merge introduced: no dangling
references, no duplicate definitions, no call-site arity mismatches. Otherwise it refuses and
reports what it found. The checks are reference-level by construction. They see names and
signatures, not behaviour.

**Semantic conflicts.** A merge can compile and still be wrong because one change altered
behaviour another change relied on. Detecting this needs tests or program analysis [Sousa18,
DaSilva24]. Xia et al. [Xia26] count only the test failures that a combination introduces relative
to each patch alone. Our merge-time gate (§6.3) uses the same differential idea.

**Evaluation terms.** Following Schesch et al. [Schesch24], an *incorrect* merge is a clean merge
that is wrong, and an *unhandled* merge is a conflict left for someone to resolve. In the agent
experiment we call these WRONG and *refused*. We judge them with tests rather than by comparison
with history. In replayed history the only oracle is the committed resolution, and §3 shows how
weak that oracle is.

## 3. RQ1: Replayed history

**Corpus.** 224 real merge conflicts mined from six open-source projects in Rust and TypeScript:
cargo 25, helix 35, nest 55, svelte 35, tokio 25, vue-core 49. Each case has base, left, right and
the resolution the developer committed. A pinned manifest restores the corpus byte for byte; on
the current machine, 0 of 224 cases differ from the recorded baselines.

**Engines and controls.**
- git (`git merge-file` semantics), Mergiraf 0.18.0 (10 s budget per case), and Lattice.
- Three degenerate controls applied to every conflicting hunk: keep ours (`all_ours`), keep theirs,
  and concatenate both.

**Metrics.**
- A clean output is *solved* if it matches the developer's resolution (ignoring formatting), and
  *silently wrong* otherwise.
- *Wrong (content)* excludes outputs that differ only by reordering lines inside an
  order-insensitive container.
- 95% CIs come from 10,000 bootstrap resamples over repositories, since cases within a repo are
  correlated. Resampling cases gives the same significance calls.

**Table 1. Replayed history (224 cases).**

| engine | solved | solve rate [95% CI] | clean outputs | silently wrong | wrong (content) [CI] |
|---|---:|---|---:|---:|---|
| Lattice | 19 | 8.5% [5.3, 11.3] | 32 | 13 | 8 (3.6% [1.2, 7.1]) |
| Mergiraf 0.18.0 | 61 | 27.2% [22.6, 33.0] | 117 | 56 | 43 (19.2% [12.1, 26.4]) |
| git | 0 | 0.0% | 2 | 2 | 2 (0.9%) |
| `all_ours` | 50 | 22.3% [13.5, 31.8] | 224 | 174 | 174 (77.7%) |
| `all_theirs` | 19 | 8.5% | 224 | 205 | 205 (91.5%) |
| `all_union` | 18 | 8.0% | 224 | 206 | 198 (88.4%) |

**Finding 1: match-the-human scoring rewards side-taking.**
- `all_ours` resolves nothing; it keeps one side of every conflict. Yet it matches the developer
  on 22.3% of cases.
- Mergiraf's 27.2% exceeds it by 4.9 points, with a paired CI of [−7.6, 17.6] that spans zero.
- The two separate clearly on wrong content (19.2% vs 77.7%) and on precision, so the defect is in
  the score, not in the tools.
- The 155 cases neither structured tool solves point the same way: 57 are reachable by some choice
  over hunk candidates, and 55 of those 57 are a uniform pick of one side (ours 37, theirs 14,
  union-reversed 3, drop 1).

Developers resolve many conflicts by discarding a side. A score that rewards matching them rewards
the same behaviour, an observation Mori & Hashimoto [Mori26] made in theory and Shen [Shen26] on
single hunks.

**Finding 2: Lattice trades resolution for safety.**
- Lattice solves 18.7 points fewer cases than Mergiraf (paired CI [−24.7, −14.5]).
- It produces 15.6 points fewer content-wrong clean merges (8 vs 43, CI [−21.6, −9.9]).
- Precision (solved / clean) does not separate them: 59.4% vs 52.1%, CI spans zero.

On replayed history, then, Lattice is conservative: it refuses where Mergiraf guesses, and
Mergiraf guesses wrong about one time in three (43 of 117 clean outputs). Whether conservatism is
worth its cost depends on who resolves the refusals. That is the question for agents.

## 4. Method: the concurrent-agent experiment

**Agents.** Each agent is GLM 5.3 Flash (OpenRouter model `z-ai/glm-5.3-flash`, served as
snapshot `20260826`) in a tool loop: list files, read, write,
edit, run the test suite, and finish. It gets one issue, a fresh copy of the project, and at most
25 turns. It is told to make the smallest change that implements the issue, keep existing
behaviour, add tests for its change, and run the suite. The same model resolves refused merges
(at most 15 turns) and writes the external tasks. One model for every role keeps the comparison
about the tools.

**Task groups.** A group is a small project (150–300 lines, 3–4 source files, a passing visible
test suite) plus 8 issues. Each issue has:
- the text the agent receives;
- a hidden acceptance test that fails on the base project and passes with a reference solution;
- a reference solution, whose validity we check mechanically before any run.

Two sets:
- **Main (6 groups; Python, TypeScript, Rust; written by us).** Designed so concurrent changes
  interfere. Most interference crosses files: one issue renames a function or changes its
  signature while another adds a new caller of the old name elsewhere. A few issues edit the same
  function body. Hidden tests use only APIs that no issue in the group renames, so two correct
  issues can always both pass after a correct merge.
- **External (4 groups; Python, TypeScript; written by GLM 5.3 Flash).** The brief asks for 8
  realistic feature requests "a product team might file in the same week", noting that several
  will touch the same modules. It never mentions merging, renames, or interference, and the
  authoring call never sees our groups. One rule applies to every draft: validate; if it fails,
  re-author once; if it fails again, drop the group; never edit by hand. Of six attempted groups,
  two passed first time, two on the second draft, and both Rust groups were dropped.

**Landing protocol.**
- For each group and seed (5 seeds), every agent forks from the base, and the 8 branches are
  generated once.
- The branches are then landed one at a time onto `main` in a seeded random order, separately for
  each tool.
- N = 2, 4, 8 lands the first N branches of the same order. So all tools, and all N, see
  identical branches, and differences are due to the tool alone.

**Outcomes.** After every landing we run the visible tests and the hidden tests of every issue
landed so far. A landing is:
- `clean_ok`: the tool merged cleanly and nothing that worked before broke;
- `WRONG`: the tool merged cleanly, but some test that passed on *both* inputs (main before the
  landing, and the branch alone) fails on the result. This is the "passes alone, fails together"
  rule [Xia26], applied to merges;
- `refused`: the tool conflicted or, for Lattice, its checks rejected the merge. A resolver agent
  receives the merged tree, the conflicting files or check findings, the issues already on main,
  and the incoming issue, and fixes the tree. If its result still breaks something, the landing is
  `refused_broken`.

*Final survival* is the share of landed issues whose hidden test still passes on the last `main`.
It measures what the team keeps.

**Statistics.** The unit of independence is a (group, seed) pair: all tools and N within it share
branches. That gives 30 units per N on the main set and 20 on the external set. We report 95%
percentile bootstrap CIs (10,000 resamples) over these units, and paired differences between tools
on the same resamples.

## 5. Tools

**git.** File-level three-way merge with `git merge-file`; any conflict refuses.

**Mergiraf 0.18.0.** Run per file as a subprocess with a 10 s budget. On timeout or error, the
adapter falls back to `git merge-file` for that file.

**Lattice.** Our checked structured merge, applied to the whole tree:
1. Files changed on one side are taken from that side. Files changed on both sides are merged
   structurally: declarations are matched across versions, and insertions into order-insensitive
   containers (top-level declarations, class and impl members) are combined. Everything else falls
   back to a diff3 line merge.
2. Every source file of each language, changed or not, goes through three post-merge checks. Each
   reports only problems the merge *introduced*, relative to both inputs:
   - *dangling references*: a name used in the result whose definition the merge removed;
   - *duplicate definitions*: the same name defined twice in one scope;
   - *arity mismatches*: a call whose argument count no definition accepts.
3. The verdict is clean only if no file conflicts and no check fires. Otherwise Lattice refuses and
   reports the conflicting files or the findings (for example `dangling:remove_stock`), and that
   report is what the resolver sees.

The checks are cross-file. A signature change in one file and a new call in another is exactly
the interference that neither file's own merge can see.

**Test gate (+gate).** A wrapper usable with any tool. When the tool merges cleanly, the gate runs
the visible test suite on the result: the base tests plus every test the agents added. It refuses
if the suite passed on both inputs but fails on the result, or if conflict markers remain. Hidden
tests are never visible to it. A gate refusal goes to the resolver with the failing test output.
We run `lattice+gate` and `mergiraf+gate` as separate tools through the full landing protocol, so
a gate refusal changes every later landing exactly as a real refusal would.

## 6. RQ2: Concurrent agents

The agents solved 238 of 240 issues on the main set (99.2%) and 160 of 160 on the external set,
so branch quality is not a confounder.

### 6.1 Interfering tasks (main set)

**Table 2. Main set, by number of concurrent agents N.**

| N | tool | landings | WRONG rate [95% CI] | refusal rate | final survival [CI] |
|---|---|---:|---|---:|---|
| 2 | git | 60 | 10.0% [3.3, 18.3] | 23.3% | 98.3% [95.0, 100] |
| 2 | Mergiraf | 60 | 15.0% [6.7, 23.3] | 6.7% | 88.3% [76.7, 98.3] |
| 2 | Lattice | 60 | **0.0%** | 26.7% | 98.3% [95.0, 100] |
| 4 | git | 120 | 10.8% [5.8, 15.8] | 45.8% | 95.0% [87.5, 100] |
| 4 | Mergiraf | 120 | 19.2% [11.7, 27.5] | 28.3% | 83.3% [70.0, 94.2] |
| 4 | Lattice | 120 | **0.0%** | 45.8% | 98.3% [95.8, 100] |
| 8 | git | 240 | 12.5% [9.2, 16.2] | 62.9% | 90.0% [80.0, 97.5] |
| 8 | Mergiraf | 240 | 24.6% [18.8, 30.0] | 45.0% | 67.9% [51.7, 83.3] |
| 8 | Lattice | 240 | **0.0%** | 69.6% | 95.8% [88.8, 100] |

**Finding 3: under reference-level interference, Lattice's checks remove silent breakage.**
- Lattice landed 0 WRONG merges in 420 landings.
- At N=8, Mergiraf silently broke a quarter of its landings and git an eighth. All paired
  differences exclude zero: Lattice − Mergiraf [−30.0, −19.2]; Lattice − git [−16.2, −9.2];
  Mergiraf − git [7.5, 16.7].
- We classified every WRONG landing as *reference-level* (the merged tree does not build or
  import) or *behavioural* (it builds, but an assertion fails):

  | tool | reference-level | behavioural |
  |---|---:|---:|
  | git | 20 | 29 |
  | Mergiraf | 60 | 31 |

  Lattice landed none of either class. Its checks are designed for the first class. We did not
  analyse case by case why it also avoided the behavioural breaks on this set; the external set
  (§6.2) shows that it does not avoid them in general.

**Finding 4: aggressive auto-resolution gets worse with concurrency.**
- Mergiraf's WRONG rate rises with N: 15.0% → 19.2% → 24.6%. git stays flat at about 10–12.5%.
- Mergiraf refuses least, but its final survival falls to 67.9% at N=8, the lowest of the three.
- Each extra agent adds more chances for an auto-resolved merge to combine changes that are
  individually right and jointly wrong, and each wrong merge becomes the base for the next.

### 6.2 Naturally written tasks (external set)

![Silently wrong landings against the number of concurrent agents. Left: interfering tasks. Right: naturally written tasks.](figures/fig1_wrong_vs_n.png)

**Table 3. External set, N=8 (160 landings per tool).**

| tool | WRONG rate [CI] | refusal rate | final survival [CI] |
|---|---|---:|---|
| git | 3.1% [0.6, 6.2] | 51.9% | 81.9% [65.6, 96.2] |
| Mergiraf | 3.1% [1.2, 5.6] | 36.9% | 87.5% [72.5, 98.1] |
| Lattice | 3.8% [1.2, 6.2] | **25.0%** | **96.2%** [93.8, 98.8] |

**Finding 5: naturally written concurrent features rarely produce silent breakage, and what
remains is behavioural.**
- At N=2 no tool produced a WRONG landing. At N=8 all three are at 3–4%, with no significant
  difference between them.
- Every Mergiraf and Lattice WRONG landing here builds and fails an assertion. In one group, an
  issue adding a lost-ticket fee and another computing overpayment change interact through payment
  semantics. No merge tool sees that.
- Lattice still refuses least (25.0% vs 36.9% and 51.9%) and keeps the most work (96.2%), so it
  gives agents the least resolution work.

### 6.3 A merge-time test gate

**Table 4. Gated tools, real replay, N=8.**

| set | tool | WRONG rate [CI] | refusal rate | refusals mis-resolved | final survival [CI] |
|---|---|---|---:|---:|---|
| main | Mergiraf + gate | 0.4% [0.0, 1.2] | 70.4% | 10 | 85.0% [72.1, 95.4] |
| main | Lattice + gate | **0.0%** | 69.6% | 4 | **96.2%** [89.2, 100] |
| external | Mergiraf + gate | 0.6% [0.0, 1.9] | 41.9% | 26 | 71.9% [52.5, 88.1] |
| external | Lattice + gate | **0.0%** | **26.9%** | 7 | **96.9%** [94.4, 98.8] |

**Finding 6: a test gate removes nearly all remaining silent breakage, for both structured tools.**
- Lattice + gate landed 0 WRONG merges in all 700 of its landings across both sets and every N.
- Mergiraf + gate landed 1 per set at N=8. The two are not significantly different on WRONG
  (paired CIs [−1.2, 0.0] main, [−1.9, 0.0] external).
- On the main set the gate never fired for Lattice at any N, consistent with its zero WRONG rate
  there. On the external set it fired 7 times (6 of them at N=8), and Lattice + gate landed no
  WRONG merge. A refusal changes every later landing, so the gated and ungated histories diverge;
  this is not a one-to-one removal of the ungated misses.

**Finding 7: with a gate, the tools differ in how much work survives.**
- On the external set Lattice + gate keeps significantly more finished work than Mergiraf + gate:
  96.9% vs 71.9%, paired CI [10.0, 45.0].
- The gap comes from refusals the resolver failed to repair: 26 for Mergiraf + gate, 7 for
  Lattice + gate. Most of Mergiraf + gate's (20 of 26) were ordinary textual conflicts.
- Gate refusals, which carry only a failing test, were the hardest to resolve: 10 of the 14 on
  this set were mis-resolved.
- Resolver outcomes vary between runs. Mergiraf's textual conflicts were mis-resolved 9 times in
  the ungated run and 20 times in the gated run, on the same number of conflicts (59).
- Lattice's refusals were mis-resolved least often in the ungated run as well: 1 of 40, versus
  9 of 59 for Mergiraf and 16 of 83 for git. Only 3 of those 40 came from its checks; the rest were
  textual conflicts. So the content of its check reports does not explain the difference, and we
  leave the cause open.
- Lattice + gate also refuses less (26.9% vs 41.9%).

![Merge outcomes at N=8, with and without the test gate. Rows: task set. Columns: silently wrong landings, refusals, and finished work surviving on main.](figures/fig2_gate_n8.png)

**A methodological note.** Before replaying, we estimated the gate's effect per landing from the
ungated runs. The estimate predicted Mergiraf + gate at 6.7% WRONG on the main set; the replay
gives 0.4%. The estimate scored each landing against a history that already contained earlier
wrong merges. In the replay those were refused and resolved, so the breaks that would have
cascaded from them never occurred. Interventions on a merge pipeline should be evaluated by
replay, not by re-scoring a fixed history.

## 7. RQ3: The cost of refusing

Schesch et al. [Schesch24] weight incorrect merges against unhandled ones with a cost factor *k*.
They could not measure *k* for humans and reported rankings that flip as *k* passes about 2. With
agents both costs are measurable:
- **$C_u$ (cost of a refusal)** is what the resolver agent actually spent.
- **$C_w$ (cost of a WRONG merge)** is the cost of redoing the issues it broke, i.e. what the solving
  agents originally spent on them.

$C_w$ is a **lower bound**. It omits detecting and diagnosing a silent break, which in practice
needs a failing CI run or a bug report followed by bisection.

**Table 5. $k = C_w / C_u$ (base tools; 95% bootstrap CI).**

| set | refusals | resolved correctly | WRONG | issues lost per WRONG | k (turns) | k (tokens) | k ($) |
|---|---:|---:|---:|---:|---|---|---|
| main | 604 | 96.5% | 140 | 1.72 | **1.83** [1.37, 2.42] | 0.86 [0.64, 1.17] | 0.69 [0.53, 0.94] |
| external | 252 | 85.7% | 20 | 0.95 | 1.07 [0.75, 1.44] | 0.67 [0.33, 1.15] | 0.57 [0.29, 0.94] |

**Finding 8: refusing costs about what it saves.**
- In agent turns, a wrong merge costs 1.8× a refusal on interfering tasks (95% CI 1.37–2.42).
  This is itself a lower bound, since it omits the cost of detecting the break.
- In tokens and dollars, redo cost alone is at most comparable to resolution cost, because
  resolvers read both sides on every turn.
- So, before detection costs are added, conservatism roughly pays for itself; once they are added,
  it wins.
- The break-even rule is that a conservative tool is cheaper when its extra refusals per avoided
  WRONG fall below *k*. Lattice versus Mergiraf at N=8 on the main set trades 24.6 extra refusals
  per 100 landings for 24.6 fewer WRONG: one refusal per avoided break, below *k* in turns.
- Refusals are only cheap when they can be resolved. Our resolvers handled 96.5% of main-set
  refusals correctly. Gate refusals, which carry only a failing test, were resolved far less
  reliably: 10 of 14 were mis-resolved on the external set (§6.3).

## 8. Threats to validity

**Task provenance.**
- The main set was written by the author to interfere. It shows how tools behave *when* agents'
  work interferes, not how often that happens.
- The external set addresses authorship bias but is small: 4 groups, no Rust, and the same model
  as the agents. Both Rust drafts failed our acceptance rule.
- Real independent changes interfere far less often: Xia et al. found 1 interference in 834 runs
  on mined pull-request pairs [Xia26]. All claims are conditional on interference occurring.

**One model.** All roles use GLM 5.3 Flash. Stronger agents may write fewer interfering changes, or
resolve refusals better, which would shift *k* and the survival gaps. We make no cross-model claim.

**Gate coverage.** The gate is only as strong as the tests the agents write. Our agents were told to
add tests; agents that do not would get a weaker gate.

**Changes to Lattice during the study.** The experiment exposed two Lattice bugs, both fixed before
the reported runs:
- a class-body chunking error that dropped later methods of a Python class edited on both sides;
- a commutativity check that walked to the file root, so two insertions inside one function body
  were combined as if order did not matter.

The second fix also changed 13 replayed cases, lowering Lattice's solve rate from 11.6% to 8.5%
(6 of the lost cases had been correct only by luck). Every Lattice number here is post-fix; the
pre-fix data is archived. One task issue (`rs_bank/fee`) contradicted two others; it was rewritten
and the group re-run with every tool.

**Construct validity.** WRONG uses hidden tests written with the task, which can miss breaks. The
counts are lower bounds, as in Schesch et al. [Schesch24]. Replayed-history "solved" uses the
developer's resolution, which §3 shows is itself side-taking-heavy.

## 9. Related work

**Evaluating merge tools.**
- Schesch et al. [Schesch24] evaluate merge tools with build-and-test oracles on 42k Java
  projects, separate incorrect from unhandled merges, and argue that comparing with history
  rewards git. We adopt their terms and oracle idea. We add a degenerate-policy control,
  non-Java languages, Mergiraf, and agents.
- Mori & Hashimoto [Mori26] define merge correctness formally and argue that conflict-free counts
  reward trivial merges. We measure that empirically.
- Shen [Shen26] uses side-picking baselines on individual hunks under an LLM judge.
- Learned resolvers [Svyatkovskiy22, Dinella23, Zhang24] and LLM benchmarks [Schesch26] score
  against the developer's resolution, which is exactly where our `all_ours` control applies.

**Structured merge.** Apel et al., jDime, Spork, IntelliMerge, AutoMerge, LastMerge and Mergiraf
[Apel11, Lessenich14, Larsen23, Shen19, Zhu18, Duarte25] trade automatic resolution against missed
conflicts [Cavalcanti17, Lopes26]. Lattice sits at the conservative end, with cross-file
reference checks.

**Semantic conflicts.** SafeMerge [Sousa18] verifies semantic conflict-freedom, and test generation
detects behavioural interference [DaSilva24]. Our gate is a lightweight variant that reuses the
tests agents already write.

**Concurrent agents.** Recent work runs parallel agents on one repository and studies
coordination:
- scheduling disjoint scopes [Muku26];
- intent admission [Nikolaev26];
- isolated workspaces with test-verified integration [Geng26];
- concurrency control [Lyu26];
- CRDT workspaces that avoid textual merges [Cho26, Pugachev25];
- communication between agents [Mediratta26];
- interference benchmarks [Xia26].

All hold the merge step fixed, as git, concatenation or an LLM resolver. We vary it. The two
directions are complementary: better coordination reduces interference, and a better merge step
limits the damage of the interference that remains.

## 10. Artifact

The release contains:
- the pinned corpus manifest and restore script;
- the replayed-history harness with bootstrap CIs (`phase0/bench/harness.py`);
- the agent harness (`experiments/rq2/`: agent loop, oracle, merge adapters, runner, report, gate
  and *k* analysis);
- all ten task groups with validated references;
- the external authoring brief and its decision log;
- per-landing sequence records;
- the cost ledger of every model call.

The full agent study cost $12.58 in model calls (GLM 5.3 Flash). Large intermediate trees are
regenerable and excluded. Everything is available at
<https://github.com/avijitbhuin21/Lattice> (tag `v0.4.1-paper`); `ARTIFACT.md` lists the commands
that regenerate every table and figure without any model calls.

## 11. Conclusion

For agents that merge their own work, the right question about a merge tool is not how many
conflicts it resolves but how often it is silently wrong, and what its refusals cost.
- Aggressive structured merging silently breaks a quarter of landings once eight agents interfere,
  and it gets worse with concurrency.
- Reference checks remove that class of breakage, and a merge-time test gate removes most of the
  behavioural remainder.
- With both in place, the remaining difference is how often refusals are mis-resolved. That rate
  was lowest for Lattice; why is an open question.

Merge tools for agents should be judged by their silent-wrong rate and by how much finished work
survives the resolution of their refusals, and replayed-history match scores should be reported
only alongside a side-taking control.

## References (to complete)

- [Apel11] Apel, Liebig, Brandl, Lengauer, Kästner. Semistructured merge: rethinking merge in revision control systems, ESEC/FSE 2011, DOI 10.1145/2025113.2025141.
- [Brun11] Brun, Holmes, Ernst, Notkin. Proactive detection of collaboration conflicts (Crystal), ESEC/FSE 2011.
- [Cavalcanti17] Cavalcanti, Borba, Accioly. Evaluating and improving semistructured merge, OOPSLA 2017.
- [Cho26] Cho & Lee. AgentRoom, arXiv:2608.23740.
- [DaSilva24] Da Silva, Borba, Maciel, Mahmood et al. Detecting semantic conflicts with unit tests, JSS 2024, DOI 10.1016/j.jss.2024.112070.
- [Dinella23] Dinella et al. DeepMerge, TSE 49(4), 2023.
- [Duarte25] Duarte, Borba, Cavalcanti. LastMerge, arXiv:2507.19687.
- [Falleri14] Falleri et al. Fine-grained and accurate source code differencing (GumTree), ASE 2014.
- [Geng26] Geng & Neubig. CAID, arXiv:2603.21489.
- [Lessenich14] Leßenich, Apel, Lengauer. Balancing precision and performance in structured merge, ASE journal 2014.
- [Larsen23] Larsén et al. Spork, TSE 49(1), 2023, arXiv:2202.05329.
- [Lopes26] Lopes et al. MergirafSemi, arXiv:2608.11345.
- [Lyu26] Lyu et al. CoAgent, arXiv:2606.15376.
- [Mediratta26] Mediratta, Xiao, Stone, Biswas. ParallACT, arXiv:2611.00314.
- [Mori26] Mori & Hashimoto. On the Correctness of Software Merge, arXiv:2607.07987, 2026 (preprint).
- [Muku26] Muku. NP-Bench / Nerveplane, arXiv:2610.07261.
- [Nikolaev26] Nikolaev. Claim Plane, arXiv:2607.21909.
- [Ogenrwot26] Ogenrwot & Businge. AgenticFlict, arXiv:2604.03551.
- [Pugachev25] Pugachev. CodeCRDT, arXiv:2510.18893.
- [Schesch24] Schesch, Featherman, Yang, Roberts, Ernst. Evaluation of Version Control Merge Tools, ASE 2024, DOI 10.1145/3691620.3695075.
- [Schesch26] Schesch & Ernst. Merge-Bench / LLMergeJ, arXiv:2605.25890.
- [Shen19] Shen et al. IntelliMerge, OOPSLA 2019.
- [Shen26] Shen. Can LLMs Resolve Real Java Merge Conflicts?, arXiv:2607.27674.
- [Sousa18] Sousa, Dillig, Lahiri. Verified three-way program merge (SafeMerge), OOPSLA 2018.
- [Svyatkovskiy22] Svyatkovskiy et al. MergeBERT, ESEC/FSE 2022.
- [Xia26] Xia, Wu, Park. Passes Alone, Fails Together (stale), arXiv:2609.25396.
- [Zhang24] Zhang et al. ConGra, arXiv:2409.14121.
- [Zhu18] Zhu & He. Conflict resolution for structured merge via version space algebra (AutoMerge), OOPSLA 2018.
