# Merge layer 2: how far to chase Mergiraf, and what to build

Status: assessment, 2026-07. Supersedes the informal "build Mergiraf's commutative-insert
subset" proposal. Every number below was re-measured on this machine; §7 says how to reproduce.

Companion: `MERGE-SUITE.md` measures **capability** on 16 hand-authored scenarios with a
two-sided-control metric. This doc measures **frequency** on replayed history. Read together —
§9's finding that the corpus metric is an artifact is exactly why the suite exists, and the
suite independently confirms the three gaps diagnosed here.

---

## 1. The question

A proposal came in to hand-build "the commutative insert subset" of Mergiraf's structural
merge, to move Lattice's layer-2 solve rate from 10.7% toward Mergiraf's 26.3%. Asked: is it
feasible, what's the timeline, and if we want ~80% of Mergiraf's accuracy, what has to be
written from scratch to stay clear of its licence?

Short answer: **the proposed subset is not a subset** — it sits at the *end* of a five-stage
dependency chain, and the one stage we cannot avoid is the expensive one. But the measurement
turned up a cheap win the proposal missed, and it changes what "worth it" means.

---

## 2. Licensing (settled, do not revisit)

- **Mergiraf is GPL-3.0-only.** Confirmed on crates.io, lib.rs and Codeberg. Lattice is
  MIT/Apache-2.0 and is meant to be *embedded* in a host. Vendoring, linking or
  copy-adapting Mergiraf source is off the table. This is the P3.1 withdrawal, restated.
- **The algorithms are not the problem — only the code is.** Mergiraf's own
  [architecture page](https://mergiraf.org/architecture.html) documents the full pipeline in
  prose, and it is an implementation of two published papers: GumTree
  (Falleri et al., hal-01054552) and Spork (arXiv:2202.05329), whose 3DM/PCS merge comes from
  Lindholm's 3DM. Implementing from those is a legitimate clean-room build.
- **Clean-room rule in force for this work:** read the architecture prose and the papers.
  Never read Mergiraf's Rust source. Permissively-licensed crates may be read normally.
- **A third option exists:** invoke `mergiraf` as a *subprocess* and keep the GPL at a process
  boundary (the approach gfix takes). That buys 26.3% today for near-zero work, but adds an
  external binary to every host that embeds Lattice, and whether the boundary is sufficient is
  a legal question, not an engineering one. Listed for completeness; recommend against for an
  embedded library.

---

## 3. What the gap actually is (measured, not estimated)

The 224-case replayed-conflict corpus was re-mined from the six source repos and the Phase 0
benchmark re-run. 223 of 224 cases reproduced (one cargo case aged out as `HEAD` moved).
Critically, the harness reproduces the recorded per-case Lattice verdicts with
**`baseline_drift=0`** — so the numbers below are comparable to `phase0/RESULTS.md`.

Cross-tabulating our verdict against Mergiraf's, per case:

| | count | meaning |
|---|---:|---|
| Both solve | 16 | already ours |
| **Mergiraf solves, we don't** | **43** | the *reachable* gap |
| We solve, Mergiraf doesn't | 7 | our existing edge |
| **Neither solves ("hard core")** | **157** | of which Mergiraf emits a conflict on 104 and a silently-wrong clean merge on 53 |

(An earlier pass quoted "110 both conflict / 47 Differ"; the exact re-measured split is 104 / 53.
Totals: 16 + 43 + 7 + 157 = 223.)

Two things fall out of this that the original proposal did not account for:

1. **The gap is 43 cases, not 180.** The headline "10.7% vs 26.3%" invites the reading that
   ~180 conflicts are on the table. They are not: 110 of them defeat Mergiraf too.
2. **47 of the cases where we conflict, Mergiraf "solves" by producing output that differs
   from what the humans committed.** Closing that part of the gap means *manufacturing
   plausible-looking wrong merges*. Phase 0 already learned this the hard way (an early
   content-keyed matcher produced 115 Differs including silent duplications). Chasing the
   solve-rate metric into this territory actively harms the product.

So the honest target is: **capture as much of 43 as possible, without inflating Differ.**

---

## 4. What one day of work buys (the cheap win)

Phase 0 recorded "no recursion into nested bodies" as a known gap. That gap was never
costed — so I built it and measured it.

Today's layer 2 is: `git`-style line merge → per-hunk strategies → whole-file declaration
merge. The declaration merge chunks **root children only**, keys them by name, and requires
every key to be a clean 3-way; **one dirty key aborts the entire file**. Both the Python
prototype and the Rust port (`crates/lattice-merge/src/structural_merge.rs`, plus its
identity-aware `decl_merge_idaware` pass) share these two limits.

Tier R replaces the abort with recursion: on a declaration that both sides changed, split the
header from the body container, 3-way the header, and recurse into the body's children with the
same name-keyed rules (depth 3).

Measured over all 223 cases:

| | baseline | Tier R |
|---|---:|---:|
| Exact | 18 | **23** |
| Format | 5 | 5 |
| Differ | 18 | 21 |
| Conflict | 180 | 172 |
| **Solved** | **23 (10.3%)** | **28 (12.6%)** |
| Reachable gap remaining | 43 | **39** |

**+5 solved, 0 regressions**, for ~200 lines. One of the five (`compileScript.ts`) is a case
**Mergiraf itself fails on** — so this is not merely catch-up. Cost: 3 new Differs (18→21),
which is the honest price and should be gated behind the verifier before shipping.

Worth noting *why* 2 of the 5 came: the first version of Tier R never looked inside a
TypeScript `export_statement`, so 8 gap cases bailed on "no body container". Unwrapping the
export was a three-line fix. That is the flavour of win available at this tier — small,
mechanical, measurable.

---

## 5. Why the remaining 39 need the expensive machinery

Instrumenting the bail reason on each of the 39 residual gap cases:

| cause | cases | what it means |
|---|---:|---|
| `anon_key_mismatch` | **29** | node has no `name` field, so it is keyed by its own token content — any edit changes its key and it reads as delete+add |
| `no_body_container:function_item` | 6 | Rust fn bodies are `block`; statements have no names either — the same problem one level down |
| line-merge stage / parse fallback | 4 | — |

**~75% of the residual gap is one problem: identity for unnamed nodes.** Name-keying is a
cheap stand-in for tree matching, and it has run out of room. Recursing into `block` would just
relocate the same failure, and — on Phase 0's evidence — inflate Differ while doing it.

Establishing identity for unnamed nodes *is* GumTree matching. And that is the stage the
proposal wanted to skip, because "commutative insert" is stage 6 of Mergiraf's pipeline:

```
1 parse (+ split multi-line leaves)
2 GumTree matching, all three revision pairs   <-- 29 of our 39 residual cases block here
3 class mapping (equivalence classes + leaders)
4 encode each tree as PCS triples
5 merge changesets, eliminate inconsistent base triples
6 reconstruct the tree  <-- "commutative parent" child-list union lives HERE
7 delete/modify covering check
8 duplicate-signature check
9 render (whitespace imitation, conflict placement)
```

Stage 6's commutative branch is a *conflict-resolution policy applied to reconstruction*. It
consumes PCS triples over class-mapped node identities. Without 2–5 there is nothing for it to
be a policy over. There is no shortcut into stage 6.

And we already have the cheap approximation of it: `resolve_hunk`'s `commutative_insert`
strategy — both sides insert at a spot whose enclosing base node is a commutative parent, so
concatenate. It fires on 44 of 224 cases today. The structural version is better mainly
because stages 2–5 give it real identities.

---

## 6. Cost to reach ~80% of Mergiraf

80% of the 43-case gap is 34 cases → 57/223 ≈ 25.6%, i.e. parity. Reaching it means building
essentially the whole pipeline. One engineer, Rust, reusing our tree-sitter layer and the
223-case harness (which already exists and is the reason any of this is measurable):

| stage | estimate |
|---|---|
| Tier R recursive decl merge (§4) | 2–3 d |
| GumTree classic: top-down isomorphic hashing, bottom-up similarity, tree-edit-distance refinement | 1.5–2 wk |
| Class mapping + leader selection | 2–3 d |
| PCS encode / merge / inconsistency elimination | 1–1.5 wk |
| Tree reconstruction: conflict node kinds, per-parent line-merge fallback, commutative child union | 2–2.5 wk |
| Delete/modify covering check | 3–5 d |
| Duplicate-signature check | 2–3 d |
| **Rendering**: whitespace imitation, indentation adaptation, conflict-marker placement | **2–3 wk** |
| Fast mode (fictional revisions from a failed line merge + pre-matching) | 1 wk |
| Language profiles (commutative parents, signatures) for rust/ts/tsx | 3–5 d |
| Corpus tuning to actually land the last cases without inflating Differ | 2–4 wk |

**≈ 11–16 weeks to approximate parity**, and the last row is the one that decides whether it
is 11 or 16 — that is where Mergiraf's multi-year tuning lives, across 30+ languages. Rendering
is the sleeper: it is unglamorous, has no published algorithm, and is where structural mergers
usually produce ugly-but-clean output.

For calibration, Mergiraf is ~15–17K SLoC. A rust/ts/tsx-only core is smaller, but not by the
factor one would hope.

---

## 7. Recommendation

1. **Ship Tier R.** Port it into `crates/lattice-merge/src/structural_merge.rs` where
   `decl_merge` currently returns `None` on a dirty key, and generalize `decl_chunks` to take a
   container node. +5 solved, 0 regressions, ~200 lines, days not months. Gate the 3 new
   Differs behind the verifier and add them to the corpus as regression fixtures.
2. **Do not build stages 2–9 now.** 3–4 months of the highest-risk engineering in the project,
   to win ~34 cases on a benchmark that is explicitly Lattice's *worst-case* path. Replayed Git
   history is the fallback: it discards exactly the typed-op information (layer 1) that Lattice
   captures at write time and resolves rename⇄body-edit and cross-file classes *before* a text
   merge is ever needed. The Phase 0 GO verdict already rested on layers 1 and 3, not on
   out-merging Mergiraf.
3. **Revisit only on evidence.** If real embedded usage shows agents hitting layer-2 text
   conflicts often enough to matter, re-run the measurement in §7 against *that* traffic rather
   than replayed history. The corpus harness makes this a day's work, and a decision made on
   deployed data will be a better decision than one made on this corpus.
4. **Keep the differentiator sharp instead.** Hidden-conflict detection is 9/10 with 0 false
   positives, and Git and Mergiraf both score 0/10. That asset is already extracted as a
   standalone crate (`lattice-merge`, `hidden.rs`). Marginal effort spent there is worth more
   than marginal effort spent on solve rate.

### Reproducing §3–§5

```powershell
# clone the six corpus repos (no checkout needed)
foreach ($r in @("rust-lang/cargo","tokio-rs/tokio","helix-editor/helix",
                 "vuejs/core","nestjs/nest","sveltejs/svelte")) {
  # note: vuejs/core must land in a dir named vue-core to match the recorded case paths
  git clone --no-checkout "https://github.com/$r.git" ".rustic/tmp/repos/$(Split-Path $r -Leaf)"
}
$env:PYTHONPATH="phase0"
foreach ($k in @("cargo","tokio","helix","vue-core","nest","svelte")) {
  .\venv\Scripts\python.exe phase0\bench\mine.py ".rustic\tmp\repos\$k" .rustic\tmp\corpus
}
.\venv\Scripts\python.exe phase0\bench\run_bench.py .rustic\tmp\corpus --json out.json
```

The Tier R prototype and the bail-reason instrumentation originally lived in `.rustic/tmp/tiers.py`
(scratch, deleted). That pattern — re-implement the pipeline, assert `baseline_drift=0` against
`phase0/bench_results.json`, then measure each change as a diff against that baseline — is now a
committed tool: `phase0/bench/harness.py` (see §13).

---

# Part 2: can we *beat* Mergiraf rather than catch up?

Follow-up question: stop competing on parity, find where we can be strictly better. Two
measurements were run to size it. One produced a result that invalidates the benchmark itself;
the other produced a null result that corrects one of our own claims.

## 8. Sizing the 157-case hard core

If the 43-case gap is expensive, the 157-case hard core is the bigger and completely
uncontested pool. Every hard-core case was classified by asking: *what would it take to
resolve this?* Candidate resolutions were enumerated per conflict hunk
({ours, theirs, ours+theirs, theirs+ours, base, drop}) and checked against the human's actual
commit.

| finding | count | share of hard core |
|---|---:|---:|
| Human's resolution **is** in the candidate set ("reachable") | 61 | 39% |
| — of those, resolvable by **one uniform choice across all hunks** | **59 / 61** | — |
| — — "take ours wholesale" | **39** | — |
| — — "take theirs wholesale" | 15 | — |
| — — genuine ordering/union wins (`union`, `union_rev`) | **4** | — |
| Conflicts confined to import/use declarations | 18 | 11% |
| Human wrote identifiers absent from all three inputs | 14 | 9% |
| Neither reachable nor novel (human recombined material) | 82 | 52% |

The middle rows are the story. **54 of the 61 "reachable" cases are the human discarding one
side's work wholesale.** That is not a computation a merge algorithm can perform — it is an
editorial judgement ("this branch's version superseded the other's"). Only **4** cases are the
kind of ordering/union win a merger can legitimately claim.

So the hard core is not an algorithm gap. It is 39% editorial side-selection, 9% new human
code, and 52% recombination not expressible as per-hunk choices. **My own hypothesis going in —
that search plus a verification oracle could harvest a large slice of these — is not supported.**
An oracle can rank candidates that compile; it cannot know that one team's rewrite was meant to
win.

## 9. The benchmark is measuring the wrong thing

The classification above predicts something testable: if humans resolve conflicts by picking a
side, then a policy that blindly picks a side should score well. It does.

| policy over all 223 cases | solved | solve rate | silently wrong |
|---|---:|---:|---:|
| **`all_ours`** — discard the other side on every conflict | **51** | **22.9%** | 172 |
| `all_theirs` | 19 | 8.5% | 204 |
| `all_union` | 18 | 8.1% | 205 |
| Lattice (shipped) | 23 | 10.3% | 18 |
| **Mergiraf 0.18.0** | **59** | **26.5%** | 53 |

`all_ours` is a one-line policy that destroys half of every conflicting change, and it lands
within **8 cases** of Mergiraf on a 223-case corpus. It beats our shipped merger outright.

That settles the strategy question: **solve rate against replayed Git history cannot be the
target.** It rewards side-taking, which is what humans do and what a destructive policy does by
construction. Any roadmap built on closing the 10.7%→26.3% gap is optimizing an artifact — and
that includes the 11–16 week GumTree plan in §6.

## 10. Where we are already better: precision

Re-cut the same data by *what a tool does when it commits to an answer*:

| | clean outputs | of those, matched human | **precision** | silently wrong (of 223) |
|---|---:|---:|---:|---:|
| Lattice | 41 | 23 | **56.1%** | **8.1%** |
| Mergiraf | 112 | 59 | 52.7% | 23.8% |
| `all_ours` | 223 | 51 | 22.9% | 77.1% |

**Lattice is already marginally more precise than Mergiraf (56.1% vs 52.7%) and emits a
silently-wrong merge roughly three times less often (8.1% vs 23.8%).** Mergiraf solves 2.6×
more cases and is silently wrong 2.9× more often; it is tuned for a human who will review the
diff, and its 53 wrong-but-clean merges are cheap in that setting.

For Lattice's actual consumer — an autonomous agent landing changes without review — a silent
wrong merge is a shipped bug, while a conflict is a task. On that trade we are already at the
better operating point, and it is a genuine, measured advantage rather than a positioning claim.
It is also the axis GumTree would spend: aggressive structural merging is precisely how
Mergiraf ends up with 53 silent wrongs.

## 11. Measurement B: null result, and a correction to our own claim

Hypothesis: Mergiraf's 53 clean-but-different merges are semantically broken, so its real solve
rate is lower than advertised. Tested by running `phase0/structural/refcheck.py`
(names defined in base, gone from the merge, still referenced) over every tool's clean output,
with the human's own commit as a false-positive control.

| | flagged | denominator | rate |
|---|---:|---:|---:|
| Mergiraf output | 16 | 112 | 14.3% |
| Lattice output | 6 | 41 | 14.6% |
| **Human's own commit** | **36** | **223** | **16.1%** |

Mergiraf's flag rate is *below* the rate on code humans actually shipped, and there is **not one
case where Mergiraf is flagged and the human is not**. The hypothesis is unsupported — this
measurement provides zero evidence against Mergiraf's clean merges. The flags are noise
(`vanished=['name']`, `['re']`): identifier-scoping false positives.

Two honest consequences:

1. **Do not repeat the "Mergiraf emits broken merges" claim.** It was my hypothesis and it
   failed its test. The precision numbers in §10 are the defensible version of the same idea:
   Mergiraf's clean merges are more often *not what the human wrote*, which is not the same as
   *not compiling*.
2. **Our 9/10 hidden-conflict result is synthetic-only.** It comes from a hand-built
   cross-file suite. Run against 223 real merges, `refcheck` has a ~16% false-positive floor and
   no discriminating power. The detector is a cross-file tool used here on single files, so this
   is not proof it fails in its intended setting — but it has *never been validated on
   real-world merges*, and the headline "9/10, 0 false positives" should not be quoted as
   real-world performance until it is. A valid test needs a multi-file corpus and a real
   compiler in repo context.

## 12. Revised recommendation

1. **Change the scoreboard.** Track precision and silent-wrong rate alongside solve rate.
   Publish `all_ours` = 22.9% as the control on every future comparison — it is the number that
   shows what solve rate is worth. Without a control, 26.3% looks like competence.
2. ~~**Ship Tier R** (§4, §7.1) — +5 solved, 0 regressions. Still the best available change.~~
   **WITHDRAWN as a solve-rate claim — see §13.** Tier R is shipped, and on the full 224-case
   corpus it solves 0. The +5 does not reproduce. It is kept because its one non-exact output is
   an order-only permutation inside a commutative container, not wrong content.
3. **Build the import/use union pass.** 18 hard-core cases are conflicts entirely inside
   import blocks, and only 4 are simple side-takes, so most need real set-union with dedup and
   ordered insertion. This is mechanically justifiable (no editorial guessing), was already on
   Phase 0's deferred list, and is the largest legitimate win left. Estimate 3–5 days. Verify it
   does not move the silent-wrong count.
4. **Do not build GumTree/PCS.** §9 removes the reason to: it buys a metric that a destructive
   one-liner nearly matches, and it buys it by trading away the precision advantage in §10.
5. **Do not chase the remaining hard core.** 39% is editorial side-selection, 9% is new human
   code. The correct output for those is a conflict — and the product answer is to make the
   *decision* cheap for an agent (typed, structured "side A rewrote this, side B modified it"
   plus a verification gate to check the pick), not to guess.
6. **Re-validate hidden-conflict detection on real merges** before it carries any weight in
   positioning. Needs a multi-file corpus; the current claim is synthetic.

### Reproducing Part 2

All three measurements are now in the committed harness rather than a scratch file — see §13.
The scratch original (`.rustic/tmp/hardcore.py`, deleted) ran them in ~125s with these baseline
sanity values: `lattice_solved=23`, `mergiraf_solved=59`, `hard_core=157`. Two of the three
reproduce exactly; `lattice_solved` is **24**, not 23, in both `phase0/bench_results.json` and
`phase0/RESULTS.md` §3, so the scratch figure was the outlier and 22.9%/10.3% percentages
derived from a 223-case denominator in §9–§10 should be read as 22.3%/10.7% over 224.

## 13. Re-measurement on the restored corpus, two corrections, and one real bug

The corpus was never committed (multi-GB working trees). It is now reconstructible: a pinned
224-case manifest plus a restore script that refetches each case from upstream by merge SHA and
verifies content hashes. Restoring all six repos reports **224/224 verified, 0 mismatches**, and
the harness then asserts **`baseline_drift = 0 of 224`** against the recorded per-case verdicts —
so the numbers below sit on the same corpus as everything above, not a lookalike.

This is also the first time the **shipped Rust engine** has been scored against the real corpus;
previously only the Python prototype had been. Both engines are categorised by the same
`categorize()` call, and the Rust engine is scored from the merge text it emits, not its own
classifier.

The `silently wrong` column is split by *why* the output differs from the human's. A merge whose
line multiset equals the human's — same content, different order inside a container the language
says is order-insensitive — is counted `order-only`; anything else is `content`. `precision mod
order` credits order-only outputs as correct. Both splits are computed by the same harness code
for every engine, including the controls.

| engine | solved | rate | clean | silently wrong | order-only | content | precision | prec. mod order |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `lattice_py` (prototype) | 24 | 10.7% | 42 | 18 | 7 | 11 | 57.1% | 73.8% |
| **`lattice_rs` (shipped)** | **26** | **11.6%** | **43** | **17** | **8** | **9** | **60.5%** | **79.1%** |
| `mergiraf` 0.18.0 | 58 | 25.9% | 110 | 52 | 12 | 40 | 52.7% | 63.6% |
| `git merge-file` | 0 | 0.0% | 2 | 2 | 0 | 2 | 0.0% | 0.0% |
| `all_ours` (control) | 50 | 22.3% | 224 | 174 | 0 | 174 | 22.3% | 22.3% |
| `all_theirs` (control) | 19 | 8.5% | 224 | 205 | 0 | 205 | 8.5% | 8.5% |
| `all_union` (control) | 18 | 8.0% | 224 | 206 | 8 | 198 | 8.0% | 11.6% |

Mergiraf's row moves by ±1–2 between runs (58–59 solved, 110–112 clean) because it is invoked as
a subprocess under a 10s per-case budget; quote it as a range, not a point.

Read down the `content` column rather than the `solved` column: Mergiraf wins solve rate 2.2× and
loses wrong-content 40 to 9. Under autonomous landing — where a wrong merge is a shipped bug and
a conflict is a task — that is the trade that matters, and it is the only place in this document
where the structural engine beats the alternative by a wide margin on its own terms.

**Correction 1 — the Rust port is faithful, and now diverges deliberately.** Before the dedup
guard below, the two engines agreed on 223 of 224 cases; the single divergence
(`cargo/dc23d97d5b_35d1bda8`, `src/cargo/util/config/mod.rs`) is one the Python engine conflicts
on and the Rust engine merges cleanly, in a different order but with the same content. So the
port is faithful. The Rust engine is now 3 cases ahead: that one, plus the two the dedup guard
turned from wrong into exact.

**Correction 2 — §12.2's Tier R solve-rate claim is withdrawn, but Tier R stays.** §12
recommended shipping Tier R on the strength of "+5 solved, 0 regressions". On all 224 cases
`tier_r_recursion` fires **3 times, produces 1 clean output, and solves 0** — the +5 does not
reproduce, so the claim is withdrawn. It was previously called a silently-wrong merge; that was
wrong. The output is an order-only permutation of the human's, inside a commutative container.
An A/B on the same corpus (Tier R off: 24 solved, 42 clean, 18 wrong; on: 26/43/17 with the
dedup guard) shows it costs nothing and the scenario suite passes identically in both arms, so it
is kept as a capability with no measured solve-rate value on this corpus.

**A real bug found by the split, and fixed.** Splitting `commutative_insert`'s 14 non-exact
outputs showed 7 order-only, 5 content, and 2 that were strict *supersets* of the human's file —
both sides had added the same declaration and the pass concatenated them, duplicating it. A
containment check before concatenation (`insert_dedup`) fixes both:

| | solved | clean | wrong | precision |
|---|---:|---:|---:|---:|
| before | 24 | 43 | 19 | 55.8% |
| after | **26** | 43 | **17** | **60.5%** |

| strategy | fires | Exact | Format | Differ/order | Differ/content |
|---|---:|---:|---:|---:|---:|
| `commutative_insert` | 37 | 14 | 2 | 7 | 5 |
| `format_only` | 8 | 4 | 3 | 0 | 1 |
| `decl_merge` | 7 | 3 | 0 | 1 | 1 |
| `import_union` | 6 | 1 | 0 | 0 | 0 |
| `tier_r_recursion` | 3 | 0 | 0 | 1 | 0 |
| `insert_dedup` | 3 | 2 | 0 | 0 | 0 |
| `line_clean` | 2 | 0 | 0 | 0 | 2 |

`fires` counts every case the pass ran on, including cases that ended in a conflict because
another hunk did not resolve, so rows do not sum to their clean outputs. `line_clean`'s 2
non-exact outputs are ground-truth artifacts, not defects: the human folded follow-up edits into
the merge commit, and Lattice's output is byte-identical to `git merge-file`'s on both.

The hard-core classification reproduces the §8 shape with the identifier-level novelty check
restored (`novel_identifiers = 14` matches §8 exactly). Residual deltas of ≤5 cases —
reachable 57 (was 61), imports-only 15 (was 18), neither 87 (was 82) — come from the 224 vs 223
denominator and hunk-parsing details; the search is exact, not budget-truncated
(`search_exhausted = 0`). The conclusions in §8–§10 are unchanged. §12.3's "18 import-only
cases" should be read as **15**.

`refcheck` still has no discriminating power: `lattice_rs` 14.0%, `lattice_py` 14.3%,
`mergiraf` 14.5%, against **16.1% on the humans' own commits**. §11 stands.

```powershell
# 1. restore the pinned corpus (refetches from upstream, verifies hashes)
.\venv\Scripts\python.exe phase0\bench\restore_corpus.py
# 2. score the shipped Rust engine
cargo run -q -p agent-bench --bin corpus-merge -- phase0\corpus --out .rustic\tmp\rust_verdicts.jsonl
# 3. all engines + controls + hard core + refcheck, asserting baseline_drift=0
.\venv\Scripts\python.exe phase0\bench\harness.py phase0\corpus `
  --rust-verdicts .rustic\tmp\rust_verdicts.jsonl --mergiraf mergiraf `
  --json phase0\harness_results.json
```

The harness refuses to score a `--rust-verdicts` file that does not cover every case (exit 2)
rather than silently dividing by the wrong denominator — the failure mode that inflated an
intermediate Rust number during this work.

---

# Part 3: do cross-file hidden conflicts actually happen?

## 14. Multi-file corpus: a null result, and the control that makes it meaningful

Everything above scores one file at a time. The cross-file checks (`merge_files_checked`,
§"Merge result checks") were built for a different failure: a tree where every file merges
cleanly and the *combination* is broken — right renames a function, left adds a call to the old
name, both files merge without a conflict marker. That story is the main argument for structural
merge over line merge under autonomous landing. This section tests whether it happens.

**The corpus.** 125 real merge commits from 7 repositories, 1708 files:

| repo | cases | languages |
|---|---:|---|
| `cargo` | 22 | rust |
| `tokio` | 22 | rust |
| `numpy` | 22 | python |
| `svelte` | 22 | javascript + typescript |
| `webpack` | 22 | javascript + typescript |
| `nest` | 12 | typescript |
| `vue-core` | 3 | typescript |

Totals by language: rust 687, javascript 517, typescript 317, python 187. Selection differs from
the §3 corpus in one decisive way: **every supported-language file changed on either side since
the merge base is included, not only conflicted files** — a cross-file hidden conflict lives in
files that merge cleanly, so filtering to conflicted files would define the phenomenon out of
existence. Merges touching more than 40 supported files are rejected whole rather than truncated;
those are months-of-main-into-branch merges, not the concurrent-edit shape. `helix` was dropped
(GitHub refuses blob-OID fetches for it, and git's lazy path needed ~244s per case).

Pinned as `phase0/bench/multifile_manifest.json`; restore reports **125/125 verified, 0 key
mismatches**. Ground truth is the human's own merge commit, and every engine's output is checked
by the same Rust implementation, so no engine is judged by a reimplementation of the checker.

| engine | clean | conflicted | exact | byte-exact | clean-but-wrong | flagged | real defects | noise |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `git merge-file` | 122 | 3 | 122 | 122 | **0** | 22 | **0** | 22 |
| **`lattice_rs`** | 122 | 3 | 122 | 122 | **0** | 22 | **0** | 22 |
| `mergiraf` 0.18.0 | 124 | 1 | 124 | 123 | **0** | 24 | **0** | 24 |
| `all_ours` (control) | 125 | 0 | 2 | 2 | **123** | 18 | **0** | 18 |
| `all_theirs` (control) | 125 | 0 | 1 | 1 | **124** | 8 | **0** | 8 |
| human (ground truth) | 125 | 0 | 125 | 125 | 0 | 24 | — | 24 |

Four findings, in descending order of how much they should change the roadmap.

**14.1 — Concurrent same-file editing is rare, so there is almost nothing for a structural
engine to do.** Only **24 of 125 cases (19%)** contain even one file edited on *both* sides;
1684 of 1708 files were touched by exactly one parent, making their merge result forced by the
inputs. No engine is invoked on a forced file — inventing a merge call there would let engine
noise into cases where every correct engine must agree. Across the whole corpus the text engines
were invoked on a few dozen files, not 1708. This is the same shape as §9's complaint about the
benchmark, now measured on merges rather than files: **real merges are overwhelmingly disjoint at
file granularity.**

**14.2 — No engine produced a silently wrong clean merge. Not one, out of three engines ×
125 cases.** Whenever `git merge-file` came out clean it was byte-identical to the human's merge,
122 for 122. `lattice_rs` matches it exactly — same 122 clean, same 122 exact, same 3 conflicts.
Mergiraf resolves 2 of those 3 (`tokio/e56ff72fe7`, `vue-core/468e0d95cf`) and gets both exactly
right, conflicting on only 1. On this corpus Mergiraf is strictly better than both of us and
costs nothing: the §13 trade — Mergiraf wins solve rate, loses wrong-content 40 to 9 — **does not
reproduce on real multi-file merges.** There is no wrong-content column to win.

The `exact` / `byte-exact` split exists because of a measurement artifact worth recording:
Mergiraf omits the file's final newline when it writes a merge to stdout. Scored byte-exactly
that reads as 1 silently-wrong merge (`svelte/5b0b2d9fd2`, `src/runtime/internal/dev.ts`); the
output is otherwise character-identical to the human's. Attributing a defect to an engine over
one absent byte would have been a false accusation, so `same_text` tolerates a missing EOF
newline and `byte_exact_cases` keeps the artifact visible instead of hiding it.

**14.3 — The cross-file checks found zero real defects, and the controls prove that is a
sensitivity ceiling rather than a clean corpus.** Zero real defects for every engine invites the
reading "these merges had no cross-file defects to find". The controls refute it. `all_ours`
discards the other parent entirely: it is wrong on **123 of 125 cases**, maximally wrong by
construction — and the cross-file checker reports **zero real defects on it**. So does
`all_theirs`, wrong on 124.

The reason is structural, and it invalidates these two as controls for this metric: taking one
parent's version of every file yields a subset of a tree that was a real commit, and a real
commit is internally consistent. Dangling references, duplicate declarations and arity mismatches
are exactly what such a tree does not contain. A control that can detect cross-file breakage has
to *manufacture* it — take right's rename and left's call site — which means synthesizing merges
rather than replaying real ones. **This corpus cannot measure cross-file detection sensitivity at
all**, and no corpus of replayed real merges can, because both inputs and the expected output are
always internally consistent trees. That is a limitation of the experimental design, discovered
by running it.

**14.4 — The checker's absolute false-positive rate on known-correct code is 19%; only the
differential gate makes it usable.** Run against the humans' own merge trees — correct by
definition — the checks fire on **24 of 125 cases**: 59 dangling references, 16 arity mismatches,
2 duplicate declarations. These are macro-generated names, re-exports, and cross-language callers
that the symbol resolution does not follow. Scoring a defect as real only when the human's tree
does not also have it suppresses **100%** of them, which is why the shipped design computes the
checks against the base and reports only what the merge introduces. That decision is now
measured, not assumed: without it the feature would fire spuriously on a fifth of all merges.

### What this changes

- **Do not invest further in cross-file hidden-conflict detection as a headline capability.** The
  conditions for it are rare (14.1), no engine trips over them on real merges (14.2), and the
  benchmark cannot demonstrate sensitivity even in principle (14.3). The checks are cheap and
  already shipped behind a differential gate; leave them there as a safety net and stop treating
  them as a differentiator.
- **The "wrong merges are worse than conflicts" argument needs a corpus where wrong merges
  happen.** §13 found it on single files in the hard core; §14 shows it is invisible at merge
  granularity. Any future claim should quote both denominators.
- **`git merge-file` is a very strong baseline on real merges** — 122/122 exact when clean. The
  remaining value of a structural engine is concentrated in the 19% of merges with concurrent
  same-file edits, and Mergiraf currently handles those better than we do (14.2).

```powershell
# 1. build the pinned manifest (per-repo; hours, network-bound)
.\venv\Scripts\python.exe phase0\bench\build_multifile_manifest.py --repo cargo `
  --limit 250 --cases 22 --max-files 40 --out .rustic\tmp\mf_cargo.json
# 2. restore and verify content keys
.\venv\Scripts\python.exe phase0\bench\restore_multifile.py
# 3. score the shipped Rust engine and keep its merged texts
cargo run -q --release -p agent-bench --bin multifile-merge -- phase0\multifile `
  --out .rustic\tmp\mf_verdicts.jsonl --out-dir .rustic\tmp\mf_lat_out
# 4. all engines + controls + human ground truth through the same Rust checker
.\venv\Scripts\python.exe phase0\bench\multifile_harness.py phase0\multifile `
  --lattice-verdicts .rustic\tmp\mf_verdicts.jsonl --lattice-out-dir .rustic\tmp\mf_lat_out `
  --checker target/release/multifile-merge.exe --mergiraf mergiraf `
  --json phase0\multifile_results.json
```

Step 4 is ~40 minutes, almost all of it symbol resolution over 935 check requests; pass
`--reuse-checks` to re-derive the report from cached results when only the scoring changed.
