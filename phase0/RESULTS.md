# Phase 0 — Results & Go/No-Go

> Exit criteria from RESEARCH.md Part VI: *published numbers on conflict reduction; commutation
> rules with property-based tests.* Both delivered below. Environment: Python 3.11 prototype
> (venv), tree-sitter 0.26 (rust + typescript grammars), git 2.48, Mergiraf 0.18.0 (built from
> crates.io with rustc 1.91), Windows 11.

## 1. What was built

| Artifact | Where | Status |
|---|---|---|
| Formal operation set + commutation matrix | `phase0/SPEC.md` | done |
| Operation algebra (state, ops, commute, merge) | `phase0/algebra/` | done |
| Property tests T1–T4 (hypothesis, 400 examples/theorem) | `phase0/tests/test_merge_props.py` | **23/23 tests pass** |
| Structural 3-way CST merge (Rust + TS) | `phase0/structural/` | done |
| Hidden-conflict reference checker | `phase0/structural/refcheck.py` | done |
| Conflict miner + replay benchmark | `phase0/bench/` | done |
| Benchmark raw output | `phase0/bench_results.json` | done |

## 2. The commutation algebra (T1–T4, property-tested)

All four theorems hold under hypothesis property testing (state spaces of decls/scopes/refs/files
generated randomly; 200–400 examples per theorem, plus focused unit tests):

- **T1 soundness** — whenever `commute(a,b)` is true, both application orders succeed and agree.
- **T2 merge commutativity** — `merge(S,A,B) = merge(S,B,A)` in state and divergence set.
- **T3 associativity** — pairwise-commuting changes compose identically under all 6 orders.
- **T4 hidden-conflict detection** — delete/rename ⇄ reference-introduction always diverges.

Flagship consequences verified in units: `Rename(x) ⇄ ModifyBody(x)` **composes** (Git always
conflicts); two additions to one scope compose; rename + new-call-site-of-old-name **diverges**
(Git silently mis-merges).

Property testing earned its keep — it falsified three drafts of the design:
1. Same-id ops were blanket-forbidden; the flagship pair had to be aspect-disjoint-allowed.
2. Set-style dedupe of shared ops broke merge symmetry when a later op superseded a shared one.
3. Cross-pair commutation checked against the base state is **unsound**: a `Move` after a
   `Rename` in the same change claims the *renamed* name. Fixed with per-op prefix contexts —
   the lightweight form of Pijul's patch contexts, now in SPEC §3.1.

## 3. Replayed-conflict benchmark (the headline numbers)

**Corpus:** 224 real conflicted files mined from the merge history of 6 public repos
(cargo 25, tokio 25, helix 35 — Rust; vue-core 49, nest 55, svelte 35 — TS/TSX), every case a
file `git merge-tree` reports as textually conflicted, replayed against the human-committed
merge result as ground truth. Categories are Mergiraf-compatible.

| Category | Lattice proto | Mergiraf 0.18 | git line merge |
|---|---|---|---|
| Exact (byte-equal to human merge) | 19 | 49 | 0 |
| Format (CST-equal, layout differs) | 5 | 10 | 0 |
| Differ (clean merge, ≠ human's) | 18 | 53 | 0 |
| Conflict (still conflicts) | 180 | 112 | 224 |
| Parse (grammar fallback) | 2 | 0 | — |
| Panic | 0 | 0 | — |
| **Solved (Exact+Format)** | **24 (10.7%)** | **59 (26.3%)** | **0 (0%)** |

Per language: Rust 7.1% / TS 13.0% (Lattice). Runtime: Lattice 63.6s total (~0.3s/case,
unoptimized Python); Mergiraf wall time not comparable (run with a 10s per-case budget).

**Reading the numbers honestly:**
- Git's line merge solves **zero** of these by construction; structural merge eliminates a
  measurable, real fraction — the thesis's core claim stands, with Mergiraf (26.3%) as the
  proven ceiling for CST-only merging on this corpus.
- Our prototype reaches ~40% of Mergiraf's solve rate with days of Python vs years of tuned
  Rust. The gap is algorithmic (GumTree tree matching, per-language commutative profiles,
  30-language tuning), not conceptual.
- `Differ` is the risk category (clean output that differs from the human's). An early
  content-keyed declaration matcher produced 115 Differs including **silent duplications** —
  found by inspection, fixed by identity-based keying + a conservative guard, collapsing Differ
  to 18 (all parse-validated). Ground truth is also imperfect: humans often fold semantic fixups
  into conflict resolutions, so Exact undercounts legitimate merges (affects all tools equally).

## 4. Hidden-conflict detection (what nobody else scores)

Constructed suite of 12 cases (10 real hidden conflicts + 2 clean controls), all of which **Git
merges silently and cleanly**:

| Metric | Lattice | git / Mergiraf |
|---|---|---|
| Detected | **9/10 (90%)** | 0/10 |
| False positives on controls | **0/2** | — |
| Known miss | arity change + new call site (needs type info, not just names) | — |

This is the F2 false-negative class from RESEARCH.md Part II — rename/delete a symbol in one
change while a concurrent change adds a reference to it. At the algebra layer the same class is
caught *exactly* (T4); the file-level checker generalizes it to unparsed text with 90% recall.

## 5. Decisions made (and why)

1. **GO.** The two capabilities Git architecturally cannot offer — compose-don't-conflict for
   typed ops (rename ⇄ body-edit) and hidden-conflict detection — both work and are property-
   tested. Structural merge demonstrably kills a real fraction of textual conflicts.
2. **Adopt the Mergiraf architecture for merge layer 2 in Phase 1** (GumTree-style tree matching
   + commutative-parent profiles + line-merge fast path) instead of extending our per-hunk
   prototype. Mergiraf's 26.3% on our own corpus is the proof; RESEARCH.md Part VII already
   names this as "what we take". Lattice's differentiation is layers 1 and 3 plus symbol identity —
   not re-deriving CST merging.
3. **Per-op contexts are mandatory, not optional.** T2's falsification showed base-state-only
   commutation reasoning is unsound. Phase 1's Rust core must carry Pijul-style contexts from
   day one.
4. **Content-anchored text ops** (not line numbers) for the `EditText` fallback: order-
   independent by construction; junction effects force semantic simulation in the prototype;
   Phase 1 uses position anchors.
5. **The verification gate is load-bearing.** 18 of our clean merges (and 53 of Mergiraf's!)
   differ from what humans committed. No CST merger can prove semantic correctness — exactly why
   Lattice lands changes through verifiers (§3.4 layer 3) rather than trusting structural merge.

## 6. Known limitations (deliberate Phase 0 scope)

- Symbol-granular algebra (not full CST nodes); composite refactorings not yet typed ops.
- Changes-as-op-sequences with prefix contexts, not full Pijul patch theory.
- Hidden-conflict checker is name-based: no type info, no arity/signature awareness, no
  cross-language references.
- Benchmark corpus skews toward merge-commit workflows (squash-merge repos contribute little);
  224 cases is adequate for a gate decision, not for per-category confidence intervals.
- Mergiraf timing not comparable (per-case budget imposed by the harness).

## 7. Reproduce

```powershell
.\venv\Scripts\python.exe -m pytest phase0/tests -q          # algebra + structural + hidden suite
$env:PYTHONPATH="phase0"; .\venv\Scripts\python.exe phase0/tests/test_hidden.py   # detection metrics
.\venv\Scripts\python.exe phase0/bench/mine.py <repo> <corpus_dir>                # re-mine corpus
.\venv\Scripts\python.exe phase0/bench/run_bench.py <corpus_dir> --json out.json  # replay benchmark
```

Benchmark repos (clone with `--no-checkout`): rust-lang/cargo, tokio-rs/tokio,
helix-editor/helix, vuejs/core, nestjs/nest, sveltejs/svelte.
