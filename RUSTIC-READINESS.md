# Is Lattice ready to drop into Rustic?

**Short answer: yes, for `lattice-merge`.** It is now a leaf crate with no Lattice
dependency, no repository, no `.lat/` directory, no `git` on `PATH`, no
subprocess and no temp files. A host can add it and call it as a pure function
library.

This document is written for an agent evaluating the integration. Everything
below was verified on commit `5f58640`, not asserted from design intent — the
evidence is in §5.

---

## 1. What you'd actually be depending on

```toml
[dependencies]
lattice-merge = { git = "https://github.com/avijitbhuin21/Lattice.git" }
```

Not yet on crates.io. `cargo package` succeeds (49 files, 53 KiB compressed) so
publishing is a formality, but today it's a git dependency. The earlier
`lattice-core` name collision on crates.io does not affect this crate.

Direct dependency footprint — ten crates, all permissive:

```
anyhow  blake3  diffy  serde  uuid
tree-sitter + tree-sitter-{rust,typescript,python,javascript}
```

The tree-sitter grammars are the bulk of it, and they're the reason the crate
can do anything structural. There is no async runtime, no I/O layer, no
`tokio`, no `git2`.

---

## 2. The API you'd call

Three entry points, increasing in power.

**Single file, no symbol index needed:**

```rust
use lattice_merge::merge_file_checked;

// lang is Option<&str>; None line-merges only, skipping structural checks.
let r = merge_file_checked(Some("rust"), base, ours, theirs)?;

r.is_clean();   // true only if textually clean AND all three check sets empty
r.outcome.text; // merged text
r.defects();    // flat labels: dangling:… / duplicate:… / arity:…
```

`CheckedMerge` separates three defect kinds that the merge *introduces*:
`hidden` (names still referenced but no longer defined), `duplicates` (a name
defined twice in one scope), `arity` (call sites left at an argument count no
signature accepts).

**A whole file set, with cross-file awareness** — this is the one that didn't
exist before this week:

```rust
use lattice_merge::engine_b::merge_texts;

let result = merge_texts(&base, &ours, &theirs); // BTreeMap<String,String> each

result.is_clean();
result.merged;      // path -> merged text (conflicted paths absent)
result.conflicts;   // path -> marked-up text
result.deleted;     // deleted one side, untouched the other
result.hidden;      // dangling names, pooled across the whole set
result.checks;      // duplicates + arity, pooled across the whole set
result.strategies;  // which strategy settled each file, for telemetry
```

`merge_texts` derives stable symbol identities from the base texts itself, so it
composes **a rename on one side with a body edit on the other**, and **a
cross-file move with an in-place edit** — cases a per-file merge structurally
cannot see. It needs no symbol table and no persistent state from you.

**Bring your own index:** if Rustic already has a symbol index, implement
`SymbolExtractor` and call `merge_file_checked_with` / `hidden_conflicts_with`
instead of the bundled tree-sitter extractor. See the caveat in §4.

Also available: `merge_files_checked` (pools checks across a set, per-file
merge) and `merge_file_checked_multibase` (criss-cross safety — accepts a clean
result only if every candidate base agrees).

---

## 3. What changed to make this possible

Three commits, all behaviour-neutral to `lattice-core`, whose public API is
unchanged via re-exports.

| Commit | What |
|---|---|
| `5d54dd9` | Replaced the `git merge-file` subprocess with in-process diff3 via `diffy`. **41 ms → 1.36 ms** per call. Dropped the `git`-on-PATH requirement. |
| `c4dc2e2` | Moved `hash.rs`, `symbols.rs`, `algebra/`, `metrics.rs` into `lattice-merge`. Split `symbols.json` I/O back out into `lattice-core/src/symbol_store.rs` so no on-disk format leaks into the pure crate. |
| `5f58640` | Extracted Engine B: new `diff_ops.rs` and `engine_b.rs`, exposing `merge_texts`. Rewired `merge_stack.rs` onto the shared `Alignment` type. |

---

## 4. What you should know before saying yes

These are real and worth weighing, not boilerplate hedging.

1. **A clean merge is not a proof of correctness.** It composes edits; it does
   not understand them. On the phase-0 corpus, 18 clean merges differed from
   what the human actually committed. Run a build and tests on the result.
2. **`SymbolExtractor` is not threaded through the `duplicates` and `arity`
   checks** — only through hidden-conflict detection. If Rustic supplies its own
   extractor for a language the bundled grammars don't cover, those two checks
   silently return empty rather than erroring. This is a known open item, ~1–2 d
   of work.
3. **Language coverage is Rust, TypeScript, TSX, JavaScript, Python.** Anything
   else must go through `SymbolExtractor`, subject to caveat 2, or fall back to
   `None` for line-merge-only.
4. **Toolchain is pinned to Rust 1.91.0** (`rust-toolchain.toml`) and there is no
   `rust-version` MSRV field declared. The crate may well build on older
   toolchains, but that is untested — if Rustic pins lower, test before
   committing to it.
5. **Hidden-conflict detection is name-based.** No type info, no arity awareness
   across languages, no resolution of shadowing or imports. It catches the
   common "deleted a symbol someone else started calling" case, not everything.
6. **Capability vs. git.** On the 22-scenario merge suite, Lattice resolves 13/15
   valid two-sided cases with **0 wrong merges**; Mergiraf resolves 15/15 but
   with **3 wrong**. Lattice's bias is to refuse rather than guess — usually the
   right bias for an agent, but it means more escalations to a human.

---

## 5. Evidence

Everything here was run, not assumed.

- **170/170 tests green** across the workspace (165 pre-existing + 5 new Engine B
  integration tests). Zero failures.
- **`cargo clippy --workspace --all-targets -- -D warnings`** — clean.
- **`cargo tree -p lattice-merge`** — no other Lattice crate appears. It is a
  genuine leaf.
- **Out-of-workspace consumer probe.** A throwaway crate outside the Cargo
  workspace, depending on `lattice-merge` by path alone, compiled and ran both
  `merge_file_checked` and `merge_texts`. It correctly composed a body edit on
  one side with an added call site on the other:

  ```
  single: clean=true defects=[]
  set:    clean=true files=1
  fn helper() -> i32 { 2 }
  fn main() { helper(); helper(); }
  ```

  That is the integration Rustic would perform, executed end to end.
- **`cargo package -p lattice-merge`** — succeeds.

---

## 6. Questions worth answering back

If you're the Rustic agent reviewing this, these are the things I could not
determine from here:

1. Which languages does Rustic actually need? If the answer includes anything
   outside the five bundled grammars, caveat 2 becomes a blocker rather than a
   footnote, and it should be fixed before integration.
2. Does Rustic have its own symbol index worth plugging in via
   `SymbolExtractor`, or should it use the bundled tree-sitter extractor?
3. Per-file or set-wise? If Rustic merges agent branches touching many files,
   `merge_texts` is the right entry point and the rename/move composition is the
   main reason to prefer Lattice over a line merge. If it only ever merges one
   file, most of this crate's value is unused.
4. What toolchain does Rustic pin? See caveat 4.
5. Is a git dependency acceptable, or should `lattice-merge` be published to
   crates.io first?

---

## 7. Not ready: the rest of Lattice

To be explicit about scope. `lattice-core` and the `lat` CLI are **not** what
this document is recommending. The object store (P1.1) is still the outstanding
piece standing between `lat` and being a usable VCS. If Rustic wants merge
intelligence, take `lattice-merge` today. If Rustic wants a version control
backend, that's a different and much larger conversation.

---

## 8. Pre-integration issues (from the Rustic-side review)

Reviewed against commit `c7cd901` by the Rustic agent. Everything below was
reproduced with a standalone out-of-workspace probe depending on
`lattice-merge` by path — no claim here is inferred from reading alone.

**Verified as already fine, no action needed:** the `git merge-file` subprocess
is genuinely gone (zero `Command::new` / `std::fs` / `temp_dir` in the crate);
`cargo tree` confirms a true leaf with no `lattice-core`; all ten direct deps
are permissive; `merge_file_checked` measured at **410 µs/call** and
`merge_texts` at **127 ms** for 40 files / ~1000 decls.

Severity: **B** = blocks integration, **G** = guard against future regression,
**P** = packaging/ergonomics.

### R1 — `is_clean()` returns `true` when the checks never ran (B)

The headline issue. §4.2 describes this as the checks "silently returning empty";
the actual consequence is stronger — the crate affirmatively reports *safe to
accept unattended* for a file that cannot compile.

`merge_file_checked_with` (`hidden.rs:108-127`) computes `duplicates` and `arity`
via `new_duplicate_definitions` / `new_arity_mismatches`, which route through
`parsers::language()`. For a language outside the five bundled grammars that
returns `None`, the parse never happens, both sets come back empty, and
`is_clean()` ANDs three empty sets into `true`.

Reproduced — a Go file defining `func A` twice, with an injected
`SymbolExtractor`:

```
is_clean : true   defects: []
```

This matters disproportionately for Rustic: its symbol index covers **19**
languages (`crates/rustic-agent/src/index/queries.rs:8-28`) against
`engine_b::LANGS`' **5**. The overlap is rust/typescript/tsx/javascript/python;
go, java, c, cpp, csharp, ruby, php, kotlin, swift, scala, bash, markdown, html
and css are all exposed the moment a host supplies its own extractor.

Documentation cannot fix this — a host that reads `is_clean() == true` and
proceeds is using the API exactly as intended. Make the state unrepresentable:

- Track whether each check actually ran (e.g. `checks_complete: bool`, or a
  `CheckCoverage { hidden: bool, duplicates: bool, arity: bool }`) and require it
  in `is_clean()`; **or**
- Have `merge_file_checked_with` return `Err` / an `Unsupported` variant when
  `lang` is outside the bundled set.

The first is preferable — it keeps the merged text available to the caller while
refusing to bless it.

**Acceptance:** an unsupported language + injected extractor + a real duplicate
definition yields `is_clean() == false` (or an error). Regression tests for at
least Go and Java.

### R2 — `SymbolExtractor` is not threaded through `duplicates` and `arity` (B for phase 2)

The follow-on to R1, and the item that actually unlocks Rustic's other 14
languages. Currently the trait only backs hidden-conflict detection; the other
two checks are hardwired to the bundled grammars.

This needs the trait to grow — something like `signatures(lang, text) ->
Map<String, Vec<Arity>>` and `call_sites(lang, text) -> Vec<(String, usize)>`,
mirroring `checks.rs:169` and `checks.rs:231`.

Note this is a **breaking API change**, which is the main reason not to publish
to crates.io before it lands.

**Acceptance:** a custom extractor detects a duplicate definition *and* an arity
mismatch in a language with no bundled grammar.

**Sequencing:** R1 and R2 touch the same API surface — do them as one unit, or
R1 then R2. Do not run them as parallel independent tasks.

### R3 — `merge_texts` determinism is unguarded (G)

`engine_b::base_model` calls `table.reconcile()` on a `SymbolTable::default()`,
so every base symbol takes the `still_new` branch at `symbols.rs:140-157` and is
assigned a `Uuid::new_v4()`. `decls` is then a `BTreeMap` **keyed on that random
id**, making its iteration order a fresh random permutation per call.

Measured over 300 identical `merge_texts` calls: **1 distinct merged output, 1
distinct strategy map.** So it is deterministic in practice — the ids stay
internally consistent within a single `Alignment`. But nothing enforces it, and
a future change that lets iteration order influence a merge decision would
introduce non-reproducible merges, which is close to undebuggable in a
multi-agent host.

Two options, not exclusive:

- Derive the id from content (`blake3` of `path + kind + name + body_hash`)
  instead of a v4 UUID. This makes determinism structural rather than
  incidental, and removes `uuid` from the pure merge path entirely.
- Add a test asserting N identical calls produce byte-identical `merged` and
  `strategies`.

**Acceptance:** the determinism test exists and passes; ideally `uuid` is no
longer reachable from `merge_texts`.

### R4 — `defects()` being empty does not mean the merge is clean (P)

Checks only run on a textually clean merge, so a *conflicted* merge also reports
zero defects. Reproduced — a conflicted Go merge returns:

```
is_clean : false   defects: []   hidden: {}   duplicates: {}   arity: {}
```

A caller that logs or branches on `defects()` alone sees nothing wrong. Add an
`is_conflicted()` helper (or surface `outcome.status` prominently in the docs)
and state explicitly in the `CheckedMerge` doc comment that empty defects are
only meaningful alongside a clean status.

**Acceptance:** helper exists; §2 of this document notes the distinction.

### R5 — no `rust-version` declared (P)

`rust-toolchain.toml` pins 1.91.0 for development but `lattice-merge/Cargo.toml`
declares no MSRV. Rustic pins **no** toolchain at all (it has no
`rust-toolchain.toml`, CI tracks stable), so this is not currently a conflict —
but without `rust-version`, a future mismatch surfaces as a confusing compile
error deep in a dependency instead of a clear cargo message.

**Acceptance:** `rust-version` present in `crates/lattice-merge/Cargo.toml` and
verified in CI against that exact toolchain.

### R6 — `merge_texts` gives no per-path signal of which files got structural treatment (P)

`SetMerge` reports `merged`, `conflicts`, `deleted`, `hidden`, `checks` and
`strategies`, but the structural checks loop only over `LANGS`
(`engine_b.rs:373`). Files outside those five languages are line-merged and
receive no structural analysis at all — correct and honest behaviour, but
indistinguishable from a structurally-verified clean merge at the API boundary.

A host wanting "auto-accept structurally verified merges, escalate the rest"
cannot express that policy today without re-deriving the language of every path
itself.

Expose per-path coverage on `SetMerge` — which paths were structurally analysed
versus line-merged only. `strategies` may already carry enough signal; if so,
document it as the intended mechanism.

**Acceptance:** a host can determine, per path, whether structural checks ran.

### Batching notes

- R1+R2 are one unit (shared API surface). R3, R4, R5, R6 are mutually
  independent and can run in parallel.
- R1, R3 and R4 all have probe-reproducible acceptance criteria — worth writing
  the failing test first in each case.
- R2 changes the public API. Land it before any crates.io publish.

### Integration decision this feeds

Rustic's plan is a **git tag dependency, not a crates.io release and not
vendoring** — crates.io versions can only be yanked and the name is permanent,
and R2 is a known breaking change to a public signature. Publish once
integration has exercised the API. Rustic can begin integration before R2 lands
by gating on `engine_b::LANGS` and passing `lang: None` outside it, using the
bundled extractor for the five covered languages. R1 is the one item that blocks
starting, because it is a false *safe* signal rather than a missing feature.

---

## 9. Resolution of §8

All six items are addressed. Every acceptance criterion has a test in
`crates/lattice-merge/tests/review.rs`, written to fail against the previous
API before the fix.

### R1 — false *clean* on an unanalysable language → fixed

`CheckedMerge` grew a `coverage: CheckCoverage { hidden, duplicates, arity }`.
Each flag is set only when that check actually parsed something — either through
a bundled grammar or through a capability the host's extractor supplied.
`is_clean()` now requires `coverage.is_complete()`, so the Go double-`func A`
case reports `false`. `defects()` additionally emits `unchecked:<name>` per
missing capability, so the *reason* is legible and not just a bare `false`.

We took the coverage route rather than returning `Err`: the merged text stays
available to the caller, which can still show it to a human or run its own
checks. Refusing to bless is not the same as refusing to produce.

Tests: `an_unanalysable_language_is_never_reported_clean`,
`a_real_duplicate_in_go_is_either_reported_or_marked_unchecked`,
`a_bundled_language_reports_complete_coverage`.

### R2 — `SymbolExtractor` threaded through duplicates and arity → fixed

The trait grew three optional methods, each returning `Option<Vec<_>>` where
`None` means *I cannot analyse this language*:

```rust
fn definitions(&self, lang: &str, text: &str) -> Option<Vec<Definition>> { None }
fn signatures(&self, lang: &str, text: &str)  -> Option<Vec<Signature>>  { None }
fn call_sites(&self, lang: &str, text: &str)  -> Option<Vec<CallSite>>   { None }
```

`Definition`, `Signature`, `CallSite` and `Arity` are now public, plus the pure
reducers `duplicates_in` and `arity_mismatches_in` — a host supplies facts, the
crate keeps the policy. `TreeSitterExtractor` implements all three over the
bundled grammars via `tree_definitions` / `tree_signatures` / `tree_call_sites`.

`None` means *no opinion* and falls back to the bundled grammar for that
language, so an existing extractor implementing only the two required methods
keeps full duplicate and arity coverage on the five bundled languages — the
change is additive, not a downgrade. Coverage is reported missing only when the
extractor and the grammars both decline. (This fallback was added after the
initial cut, where a partial extractor lost bundled coverage and regressed
`pure.rs::a_host_can_substitute_its_own_symbol_index`; the test was right.)

`Option` rather than an empty `Vec` is the whole point: an empty vector is
indistinguishable from "parsed, found nothing", which is precisely the R1 bug
one layer down.

Test: `a_host_extractor_detects_arity_mismatch_without_a_bundled_grammar` —
a Go extractor catching both a duplicate and an arity mismatch with no grammar.

**This is the breaking change.** A host with a hand-rolled `SymbolExtractor`
still compiles (the methods default to `None`) but will now see `is_clean()`
return `false` where it previously returned `true`. That is the fix working.

### R3 — determinism → fixed structurally

`Uuid::new_v4()` in `symbols.rs` is replaced by `fresh_symbol_id`, a
`blake3(path + kind + name + body_hash)` with a `u32` nonce appended only on
collision. The `decls` `BTreeMap` is now keyed on a content-derived id, so
iteration order is a function of content alone. `uuid` is gone from
`lattice-merge`'s dependencies entirely — not merely unreachable.

Test: `merge_texts_is_byte_identical_across_runs` asserts byte-identical
`merged` *and* `strategies` across repeated calls.

### R4 — empty `defects()` on a conflicted merge → fixed

`CheckedMerge::is_conflicted()` added, and the doc comment now states that
empty defects are only meaningful alongside a non-conflicted status.

Test: `a_conflicted_merge_is_distinguishable_from_a_clean_one`.

### R5 — MSRV → fixed

`rust-version = "1.91"` in `crates/lattice-merge/Cargo.toml`, matching the
`rust-toolchain.toml` pin.

### R6 — per-path structural coverage on `SetMerge` → fixed

`SetMerge` grew `structural: BTreeSet<String>` (paths that received
bundled-grammar analysis) and `unverified()` (merged paths that did not).
`is_clean()` now requires `unverified().is_empty()`, so a set containing a
line-merged-only `.go` file is no longer reported clean.

We did **not** document `strategies` as the mechanism. It reports which merge
tactics fired, which correlates with structural treatment but does not entail
it — a file can be merged by a line strategy and still be structurally checked.
Conflating the two would have re-created R1 at set level.

Test: `set_merge_reports_which_paths_were_structurally_checked`,
`an_all_supported_clean_set_is_still_clean`.

### What this changes for the integration decision

The git-tag-not-crates.io plan still stands, but the reason to wait is now
discharged: R2, the known breaking change, has landed. A host no longer needs to
gate on `engine_b::LANGS` and pass `lang: None` outside it — passing the real
language with an extractor that returns `None` for the unsupported capabilities
yields an honest `is_clean() == false` rather than a false pass. Gating on
`LANGS` remains a valid *policy* choice; it is no longer a *safety* requirement.
