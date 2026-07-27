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
