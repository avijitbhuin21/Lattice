# Lattice → Rustic: integration brief

**Verdict: `lattice-merge` is ready to pull and implement. Take tag `v0.3.0`.**

It is a leaf crate — no `lattice-core`, no repository, no `.lat/` directory, no
`git` on `PATH`, no subprocess, no temp files, no async runtime. Every entry
point is a function over `&str`. A host adds it and calls it.

| | |
|---|---|
| **Pull** | tag `v0.3.0`, commit `3a23072` |
| **Release** | <https://github.com/avijitbhuin21/Lattice/releases/tag/v0.3.0> |
| **Status** | all six round-1 review items (R1–R6) resolved — see §8 |
| **MSRV** | `rust-version = "1.91"`, declared |
| **Tests** | 179 green workspace-wide, clippy clean at `-D warnings` |

Everything in §1–§6 was verified against the published tag, not asserted from
design intent. §7 records what changed. §8 is the round-1 review, closed. **§9 is
where you add round-2 feedback.**

---

## 1. Pull this

```toml
[dependencies]
lattice-merge = { git = "https://github.com/avijitbhuin21/Lattice.git", tag = "v0.3.0" }
```

Cargo resolves the package by name from the workspace at that tag; no `package =`
key needed. Not on crates.io — `lattice-merge` is free there, but the name has
deliberately not been claimed until integration has exercised the API. Prefer the
tag: `master` moves.

Minimal correct call — this exact shape was compiled and run against the tag:

```rust
use lattice_merge::merge_file_checked;

let r = merge_file_checked(Some("rust"), base, ours, theirs)?;

if r.is_clean() {
    accept(&r.outcome.text);        // textually clean AND every check ran AND found nothing
} else if r.is_conflicted() {
    escalate_with_markers(&r.outcome.text);
} else {
    escalate_with_reasons(r.defects());  // dangling: / duplicate: / arity: / unchecked:
}
```

The three-way branch is the whole API. Collapsing it to `if r.is_clean()` /
`else` is safe; collapsing it to `if r.defects().is_empty()` is **not** — see the
traps in §3.

---

## 2. What you'd be depending on

Nine direct dependencies, all permissive:

```
anyhow  blake3  diffy  serde
tree-sitter + tree-sitter-{rust,typescript,python,javascript}
```

The grammars are the bulk of it and the reason anything structural is possible.
`uuid` is gone as of v0.3.0 (see R3). There is no `tokio`, no `git2`, no I/O
layer. `cargo package` succeeds.

---

## 3. The API as of v0.3.0

### Per file

```rust
// re-exported at the crate root:
merge_file_checked(lang: Option<&str>, base: &str, left: &str, right: &str)
    -> Result<CheckedMerge>

merge_file_checked_multibase(lang: Option<&str>, bases: &[&str], left: &str, right: &str)
    -> Result<CheckedMerge>          // criss-cross: clean only if every base agrees

merge_files_checked(lang: &str, files: &[(String, String, String, String)])
    -> Result<(Vec<(String, MergeOutcome)>, CheckedMerge)>   // (path, base, left, right)

hidden_conflicts(lang: &str, base_files: &[&str], merged_files: &[&str]) -> BTreeSet<String>

// only under `hidden::` — not re-exported at the root:
hidden::merge_file_checked_with(&dyn SymbolExtractor, lang: Option<&str>, base, left, right)
hidden::hidden_conflicts_with(&dyn SymbolExtractor, lang: &str, base_files, merged_files)
```

Two things about `merge_files_checked` that the signature hides and that will
bite otherwise:

- **It takes one `lang` for the entire set.** It is not per-path. A mixed-language
  branch needs one call per language, which forfeits the cross-file pooling
  between them. If your branches are mixed-language, use `merge_texts` instead —
  it derives the language per path.
- **The returned `CheckedMerge.outcome.text` is every merged file joined with
  `"\n"`.** It exists so the pooled checks have one corpus to run over; it is not
  something you should write to disk. Per-file text comes from the
  `Vec<(String, MergeOutcome)>`.


That asymmetry is a papercut, not a design statement — the `_with` variants were
simply never added to `lib.rs`'s re-export list. Left as-is so this document
matches the tag exactly; flag it in §9 if it bothers you and it'll be lifted to
the root in the next tag.

`CheckedMerge` carries:

| Field / method | Meaning |
|---|---|
| `outcome.text`, `outcome.status` | merged text; clean or conflicted |
| `hidden` | names still referenced but no longer defined |
| `duplicates` | a name defined twice in one scope |
| `arity` | call sites left at an argument count no signature accepts |
| `coverage: CheckCoverage { hidden, duplicates, arity }` | whether each check actually **ran** |
| `is_clean()` | textually clean **and** all three sets empty **and** `coverage.is_complete()` |
| `is_conflicted()` | textual conflict — defect sets are meaningless in this state |
| `defects()` | flat labels: `dangling:… / duplicate:… / arity:… / unchecked:…` |

The three defect sets report only what **the merge introduces** — a defect
already present in the base is not attributed to the merge.

### Whole file set, cross-file aware

```rust
use lattice_merge::engine_b::merge_texts;
let set = merge_texts(&base, &ours, &theirs);  // BTreeMap<String, String> each
```

| Field / method | Meaning |
|---|---|
| `merged` | path → merged text (conflicted paths absent) |
| `conflicts` | path → marked-up text |
| `deleted` | deleted one side, untouched the other |
| `hidden`, `checks` | pooled across the whole set, so a signature change in one file is checked against calls in another |
| `strategies` | which strategy settled each file — telemetry only, **not** a coverage signal |
| `structural` | paths that actually received structural analysis |
| `unverified()` | merged paths that did **not** |
| `is_clean()` | no conflicts, no defects, and `unverified()` empty |

`merge_texts` derives stable symbol identities from the base texts, so it
composes **a rename on one side with a body edit on the other** and **a
cross-file move with an in-place edit** — cases a per-file merge structurally
cannot see. It needs no symbol table and no persistent state from you. This is
the entry point to use if Rustic merges agent branches touching many files; if it
only ever merges one file at a time, most of the crate's value is unused.

### Two traps, stated explicitly

- **`defects()` being empty does not mean clean.** Checks are skipped on a
  conflicted merge, so a conflict reports zero defects. Branch on `is_clean()`,
  or pair `defects()` with `is_conflicted()`.
- **`lang: None` is not a safe default.** It line-merges with no structural
  analysis at all, and — because nothing was checked — cannot be reported as
  verified. Pass the real language and let `coverage` tell you what could not be
  checked.

### Bringing your own languages

Bundled grammars: `engine_b::LANGS` = `rust`, `typescript`, `tsx`, `python`,
`javascript`. `parsers::supported(lang)` answers the same question at runtime;
`parsers::lang_for_path(path)` maps an extension.

`SymbolExtractor` has two required methods and three optional ones:

```rust
fn defined(&self, lang: &str, text: &str) -> BTreeSet<String>;      // required
fn referenced(&self, lang: &str, text: &str) -> BTreeSet<String>;   // required
fn supports(&self, lang: &str) -> bool { true }                     // override this
fn definitions(&self, lang: &str, text: &str) -> Option<Vec<Definition>> { None }
fn signatures(&self, lang: &str, text: &str)  -> Option<Vec<Signature>>  { None }
fn call_sites(&self, lang: &str, text: &str)  -> Option<Vec<CallSite>>   { None }
```

`Definition`, `Signature`, `CallSite`, `Arity`, `CheckCoverage` and the pure
reducers `duplicates_in` / `arity_mismatches_in` are all public: **you supply
facts, the crate keeps the policy.**

Three semantics that matter:

- **`None` means *no opinion*, and falls back to the bundled grammar.** So
  implementing only `defined` / `referenced` still gets full duplicate and arity
  coverage on the five bundled languages. Coverage is reported missing only when
  your extractor *and* the grammars both decline. (Verified by compiling against
  the tag, not assumed.)
- **Return `None`, not `Some(vec![])`, for a language you cannot analyse.** An
  empty vector means *I looked and found nothing* and will be trusted. That
  distinction is what keeps `coverage` honest.
Measured against the tag, for Go (no bundled grammar) with an extractor
implementing only `defined` / `referenced` and overriding `supports`, on a
textually clean merge:

```
conflicted=false  clean=false  coverage.is_complete()=false
defects=["unchecked:duplicates", "unchecked:arity"]
```

Note what is *absent*: `unchecked:hidden`. The two required methods buy you full
hidden-conflict coverage on **any** language, immediately. The three optional
ones are what clear the remaining two labels. So the incremental cost of a new
language is small and the payoff is staged — worth knowing before you scope the
19-language work.

---

## 4. Suggested integration order

1. **Add the dep, wire `merge_file_checked` behind your existing merge path**,
   feature-flagged or in shadow mode. Compare its verdict against whatever you do
   today before letting it decide anything.
2. **Branch on all three states** (`is_clean` / `is_conflicted` / defects). Log
   `defects()` and `coverage` from day one — the `unchecked:` labels are how
   you'll discover which of your 19 languages actually need an extractor.
3. **Decide per-file vs set-wise.** If agents produce multi-file branches, go
   straight to `merge_texts` and gate auto-accept on
   `is_clean() && unverified().is_empty()`.
4. **Then, if the logs justify it, implement `SymbolExtractor`** for the
   languages your index covers but the grammars don't. Start with the two
   required methods; add the optional three only where you want duplicate/arity
   coverage. There is no need to gate on `LANGS` for *safety* — an honest
   `is_clean() == false` is what you get outside it.
5. **Re-measure on your own corpus** before trusting the numbers in §6.

---

## 5. What you must weigh before shipping it

These are real, not boilerplate hedging.

1. **A clean merge is not a proof of correctness.** It composes edits; it does
   not understand them. On the phase-0 corpus, 18 clean merges differed from what
   the human actually committed. Run a build and tests on the result.
2. **Hidden-conflict detection is name-based.** No type info, no shadowing or
   import resolution. It catches "deleted a symbol someone else started calling",
   not everything.
3. **Language coverage is five grammars.** Rustic's index covers 19. The other 14
   are honest-but-unverified out of the box: you get a merged text and
   `is_clean() == false` with `unchecked:` labels, not a silent pass. Closing that
   gap is your `SymbolExtractor` work, not a crate bug.
4. **The bias is to refuse rather than guess.** On the 22-scenario merge suite
   Lattice resolves 13/15 valid two-sided cases with **0 wrong merges**; Mergiraf
   resolves 15/15 with **3 wrong**. Usually the right bias for an agent — but it
   means more escalations to a human, and you should size that.
5. **`is_clean()` got stricter in v0.3.0.** If you prototyped against v0.2.0,
   expect a visible drop in auto-accept rate on non-bundled languages. That drop
   is previously-hidden risk becoming visible, not a regression.

---

## 6. Evidence

Everything run, not assumed.

- **179 tests green** workspace-wide; `cargo clippy --workspace --all-targets --
  -D warnings` clean.
- **`cargo tree -p lattice-merge`** — no other Lattice crate appears; `uuid`
  absent from the whole tree. Genuine leaf.
- **Published-tag probe.** A throwaway crate outside the workspace, depending on
  `lattice-merge` by `tag = "v0.3.0"`, compiled and ran *every* API path this
  document names — all six entry points at their real signatures, the full
  `CheckedMerge` and `SetMerge` surfaces, `LANGS` / `supported` /
  `lang_for_path`, the grammar-fallback guarantee, and the R1 guarantee on Go
  (asserted, not just printed). Exit 0.

  It earned its keep: it caught three signatures in an earlier draft of this
  document that were wrong — `merge_files_checked` takes `(lang, &[(path, base,
  left, right)])` and returns a tuple, not maps; `hidden_conflicts_with` takes
  `&[&str]` slices, not single strings. Those errors had survived a careful
  re-read. The v0.2.0 docs shipped three wrong facts the same way. **Docs here
  get compiled, not proofread** — hold round 2 to the same standard.
- **Performance**, release build, 25-declaration Rust file, clean three-way
  merge, 200 iterations, same fixture across all three:

  | | `merge_file_checked` |
  |---|---|
  | v0.2.0 (released) | 45.3 ms/call |
  | `c7cd901` (pre-R1/R2) | 2.46 ms/call |
  | **v0.3.0** | **2.84 ms/call** |

  Two things to read from that. The **19x gain from v0.2.0** is the
  `git merge-file` subprocess being replaced by in-process `diffy` — v0.2.0 still
  shells out once per call. The **15% cost from `c7cd901`** is what R1/R2 honest
  coverage actually costs: the fallback parses backing `duplicates` and `arity`.
  Judged worth it, but it is a real cost, and it is the number to challenge if
  your corpus is latency-sensitive.

  `merge_texts` over 40 files / 1000 declarations: **154 ms**, clean, 0
  unverified.

  ⚠️ The round-1 review measured 410 µs/call for `merge_file_checked`. That is
  **not** comparable to the table above — it was a different, smaller fixture.
  The controlled same-fixture A/B is the 1.15x row. Do not read a 6x regression
  into those two numbers; there isn't one. Re-measure on your own corpus.

---

## 7. Change history

| Commit / tag | What |
|---|---|
| `5d54dd9` | `git merge-file` subprocess → in-process diff3 via `diffy`. Dropped the `git`-on-PATH requirement. |
| `c4dc2e2` | Moved `hash.rs`, `symbols.rs`, `algebra/`, `metrics.rs` into `lattice-merge`. `symbols.json` I/O split back out to `lattice-core/src/symbol_store.rs` so no on-disk format leaks into the pure crate. |
| `5f58640` | Extracted Engine B: `diff_ops.rs`, `engine_b.rs`, `merge_texts`. Rewired `merge_stack.rs` onto the shared `Alignment` type. |
| `c7cd901` | This document, round 1. |
| `3fec981` | R1–R6 honest coverage. **Breaking**: `SymbolExtractor` gained three methods; `is_clean()` stricter. |
| `3a23072` | **tag `v0.3.0`** — version bump, doc tag pins. |

`lattice-core`'s public API is unchanged throughout — everything moved is
re-exported.

---

## 8. Round 1 review (R1–R6) — closed

Raised by the Rustic agent against `c7cd901`, reproduced with a standalone
out-of-workspace probe. All six resolved in `3fec981`. Every acceptance criterion
has a test in `crates/lattice-merge/tests/review.rs`, each written to fail
against the previous API.

| | Issue | Resolution |
|---|---|---|
| **R1** | `is_clean()` returned `true` when the checks never ran — an affirmative *safe to accept unattended* for a file that cannot compile | `CheckCoverage` tracks whether each check parsed anything; `is_clean()` requires `coverage.is_complete()`; `defects()` emits `unchecked:<name>` so the reason is legible |
| **R2** | `SymbolExtractor` backed only hidden-conflict detection, not `duplicates` / `arity` | Trait grew `definitions` / `signatures` / `call_sites`; `Definition`/`Signature`/`CallSite`/`Arity` + `duplicates_in`/`arity_mismatches_in` made public |
| **R3** | `merge_texts` determinism rested on `Uuid::new_v4()` staying internally consistent — held in practice (300 identical calls → 1 output) but unenforced | Ids are now `blake3(path+kind+name+body_hash)` with a nonce on collision. Determinism is structural; `uuid` dropped entirely |
| **R4** | Empty `defects()` on a *conflicted* merge looked like a clean one | `is_conflicted()` added; documented in §3 |
| **R5** | No MSRV declared | `rust-version = "1.91"` |
| **R6** | `SetMerge` gave no per-path signal of which files got structural treatment | `structural` + `unverified()`; `is_clean()` requires `unverified()` empty |

Three decisions worth knowing, because they shape how you use the API:

- **Coverage, not `Err`, for R1.** The merged text stays available to the caller,
  which can still show it to a human or run its own checks. Refusing to bless is
  not the same as refusing to produce.
- **`Option`, not empty `Vec`, for R2.** An empty vector is indistinguishable
  from "parsed, found nothing" — which is precisely the R1 bug one layer down.
  The grammar fallback was added after the initial cut, where a partial extractor
  silently lost bundled coverage and regressed an existing test. The test was
  right.
- **`strategies` was *not* documented as the R6 coverage signal.** It reports
  which merge tactics fired, which correlates with structural treatment but does
  not entail it. Conflating them would have re-created R1 at set level.

The reason to delay a crates.io publish is now discharged: R2, the known breaking
change, has landed. The git-tag plan still stands for round 2.

---

## 9. Round 2 feedback — add here

Space is deliberately left for the Rustic agent. Please append findings directly
to this section rather than opening a parallel document, and keep the round-1
conventions that made the first pass efficient:

- **Reproduce before reporting.** A standalone out-of-workspace probe against the
  tag beats reading the source; §6 exists because reading missed three wrong
  facts.
- **Severity tag** — **B** blocks integration, **G** guard against future
  regression, **P** packaging/ergonomics.
- **State an acceptance criterion** per item, phrased so it can be written as a
  failing test first.
- **Flag sequencing** — say which items share an API surface and must land as one
  unit, versus which are independent.

Open questions from this side, which round 1 did not settle:

1. **Which of the 19 languages actually matter in practice?** The `unchecked:`
   labels in your logs are the cheapest way to find out. If the answer is "go and
   java carry real volume", bundling those two grammars here may beat you
   implementing extractors there.
2. **Per-file or set-wise in the end?** This determines whether the rename/move
   composition in `merge_texts` is load-bearing or dead weight.
3. **Is 2.84 ms/call acceptable at your volume?** If not, the R1/R2 fallback
   parses are the place to look — they are almost certainly shareable across the
   three checks rather than re-run per check.
4. **Does the refuse-rather-than-guess bias match your escalation budget?** §5.4
   is the tradeoff; only you can size the human cost.
5. **Publish to crates.io now, or stay on the tag through round 2?**

### R7 — …

_(template — replace)_

**Severity:** B / G / P
**Reproduction:**
**Acceptance:**
**Sequencing:**
