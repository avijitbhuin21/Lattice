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

The Tier R prototype and the bail-reason instrumentation lived in `.rustic/tmp/tiers.py`
(scratch, deleted). It re-implemented the shipped pipeline, asserted `baseline_drift=0`
against `phase0/bench_results.json`, then measured each tier as a diff against that baseline —
the pattern to reuse for any future merge-quality claim.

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
2. **Ship Tier R** (§4, §7.1) — +5 solved, 0 regressions. Still the best available change.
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

`.rustic/tmp/hardcore.py` (scratch, deleted) ran all three measurements in ~125s over the
corpus from §7: per-case candidate enumeration with a token-count prefilter and early-bail
comparison, `refcheck` over each tool's clean output, and the trivial-policy control. Baseline
sanity per run: `lattice_solved=23`, `mergiraf_solved=59`, `hard_core=157`.
