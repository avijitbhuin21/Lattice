# Merge suite: Lattice vs Mergiraf vs git

A hand-authored scenario suite that measures **merge correctness** rather than
agreement with whatever a human happened to commit.

Source: `crates/lattice-merge/tests/suite/*.json` (22 scenarios), runner
`crates/lattice-merge/tests/suite.rs`. Reproduce with:

```
cargo test -p lattice-merge --test suite -- --nocapture
```

Measured 2026-07-25 against mergiraf 0.18.0 and git 2.48.1 on Windows. The
runner regenerates `target/merge-suite-report.md` on every run.

## 1. Why this suite exists

The 223-case replayed-conflict corpus in `MERGE-FEASIBILITY.md` scores a merge
by whether it reproduces the human's commit. That metric turned out to be an
artifact: the trivial policy `all_ours` (discard the other side on every
conflict) scored **22.9%**, against Mergiraf's 26.5% and Lattice's 10.3%. A
metric that a one-line policy nearly wins is not measuring merge quality — it
rewards side-taking, and it charges the same penalty for conflicting honestly as
for silently shipping broken code.

This suite fixes that by construction. Every scenario has an answer that is
correct because of what the change *means*, and it is scored by oracles that do
not care which tool produced the output.

## 2. Method

**Three oracles.** A result reported clean must (a) still parse, via
`parsers::parses_clean`, (b) contain every required token and none of the
superseded ones, with once-only assertions where duplication is the failure mode,
and (c) not be a scenario that is unresolvable in principle.

**Three verdicts**, deliberately keeping apart the two failure modes the corpus
metric collapsed:

| verdict | meaning |
|---------|---------|
| `PASS` | clean and correct, or escalated when escalation was the only correct answer |
| `MISSED` | conflicted where a correct clean merge existed — conservative, costs a human a look |
| `WRONG` | reported clean but the result is broken — silent breakage, the only unacceptable outcome |

**Two-sided controls.** `all_ours` always takes our side and never escalates;
`always_conflict` escalates everything. A sound metric must reject both.

**Anti-bias measures.** Since we authored the scenarios, the suite is
constructed to be able to embarrass us: 7 of 22 are must-conflict cases (a suite
of only should-merge cases would flatter whichever tool merges most
aggressively), and scenarios were included specifically because we expected to
lose them — nested bodies (the Tier R gap, since closed), reorder-vs-edit,
reindent-vs-edit, duplicate-add, and the arity change no other tool handles.
Each scenario carries a `rationale` field stating why its answer is correct, and
`scenarios_are_well_formed` enforces that every revision parses, every
should-merge case makes at least one content assertion, all five supported
grammars are represented, and the suite keeps at least one multi-file and one
criss-cross case.

## 3. Results

| # | scenario | expected | lattice | mergiraf | git | all_ours | always_conflict |
|---|----------|----------|---------|----------|-----|----------|-----------------|
| 1 | `disjoint_functions` | clean | PASS | PASS | PASS | WRONG | MISSED |
| 2 | `concurrent_distinct_imports` | clean | PASS | PASS | MISSED | WRONG | MISSED |
| 3 | `duplicate_same_import` | clean | PASS | PASS | PASS | PASS | MISSED |
| 4 | `disjoint_struct_fields` | clean | PASS | PASS | MISSED | WRONG | MISSED |
| 5 | `disjoint_enum_variants` | clean | PASS | PASS | MISSED | WRONG | MISSED |
| 6 | `nested_method_bodies` | clean | PASS | PASS | MISSED | WRONG | MISSED |
| 7 | `reorder_vs_edit` | clean | MISSED | PASS | MISSED | WRONG | MISSED |
| 8 | `comment_vs_body_edit` | clean | PASS | PASS | PASS | WRONG | MISSED |
| 9 | `reindent_vs_body_edit` | clean | PASS | PASS | MISSED | WRONG | MISSED |
| 10 | `same_line_divergent` | conflict | PASS | PASS | PASS | WRONG | PASS |
| 11 | `delete_vs_modify` | conflict | PASS | PASS | PASS | WRONG | PASS |
| 12 | `duplicate_add_same_name` | conflict | PASS | PASS | PASS | WRONG | PASS |
| 13 | `hidden_dangling_ref` | conflict | PASS | **WRONG** | WRONG | WRONG | PASS |
| 14 | `signature_arity_change` | conflict | PASS | **WRONG** | WRONG | WRONG | PASS |
| 15 | `rename_vs_body_edit` | clean | MISSED | PASS | MISSED | WRONG | MISSED |
| 16 | `ts_disjoint_interface_members` | clean | PASS | PASS | MISSED | WRONG | MISSED |
| 17 | `multifile_disjoint_modules` | clean | PASS | PASS | PASS | WRONG | MISSED |
| 18 | `multifile_cross_file_arity` | conflict | PASS | **WRONG** | WRONG | WRONG | PASS |
| 19 | `crisscross_ambiguous_base` | conflict | PASS | PASS | PASS | WRONG | PASS |
| 20 | `py_disjoint_function_bodies` | clean | PASS | PASS | PASS | WRONG | MISSED |
| 21 | `js_disjoint_function_bodies` | clean | PASS | PASS | PASS | WRONG | MISSED |
| 22 | `tsx_props_and_markup` | clean | PASS | PASS | PASS | WRONG | MISSED |

| tool | solved /15 | escalated /7 | MISSED | WRONG |
|------|------------|--------------|--------|-------|
| lattice | 13 | **7** | 2 | **0** |
| mergiraf | **15** | 4 | 0 | 3 |
| git | 7 | 4 | 8 | 3 |
| all_ours | 1 | 0 | 0 | **21** |
| always_conflict | 0 | 7 | 15 | 0 |

## 4. Reading the numbers

**The suite is sound.** Both controls collapse, in opposite directions:
`all_ours` is wrong on 21 of 22 scenarios, and `always_conflict` solves nothing.
Neither can be mistaken for a good merger here, which is exactly what the corpus
metric failed to guarantee. `always_conflict` scoring 0 WRONG is also the reason
WRONG must never be read on its own — a zero there is trivially purchasable by
refusing to merge, so `comparison_report` asserts both controls keep collapsing
and that Lattice beats `all_ours` on solved *and* WRONG simultaneously.

**Mergiraf still leads capability, 15/15 against 13/15, but it is now the only
tool in the comparison that ships broken merges.** Our two remaining misses are
move detection (`reorder_vs_edit`) and rename-edit composition from snapshots
(`rename_vs_body_edit`), both traced in `MERGE-FEASIBILITY.md` to GumTree-class
tree matching, which is deferred deliberately. `nested_method_bodies` moved from
MISSED to PASS with Tier R.

**Safety is no longer a tie: Lattice 0 WRONG, Mergiraf 3, git 3.** The three
result checks that produce that column are all post-merge checks over the
merged file set, not merge cleverness:

| check | scenario | what it catches |
|-------|----------|-----------------|
| dangling reference | #13 | a name deleted on one side and still called |
| duplicate definition | #12 | the same name defined twice in one scope |
| stale arity | #14, #18 | a call site whose argument count no signature accepts |

Each reports only what *the merge introduces*: a duplicate or mismatch already
present in the base is the repository's problem, not the merge's, and flagging it
would make every merge in a sloppy file unlandable.

**#18 is the cross-file case single-file suites cannot express.** A signature
change in `sender.rs` and a new call site in `caller.rs` merge cleanly file by
file; only pooling definitions and call sites over the whole merged set shows the
result does not compile. Mergiraf and git merge each file independently and both
ship it.

**#19 is the criss-cross case.** With two equally valid bases, merging against
the first conflicts and merging against the second is clean. `merge_file_checked_multibase`
merges against every candidate base and accepts a clean result only when all of
them agree, so a base-dependent answer escalates instead of being silently
returned.

**The #13 result was verified against real output, not inferred from the
scorer.** Mergiraf exits 0 with no conflict markers and emits:

```rust
fn main() {
    inline_work();
}

fn extra() -> u32 {
    helper()
}
```

`helper` is gone and still called — this does not compile, and nothing in the
output signals that. Lattice reports `Clean+dangling:helper` and withholds it.
This is the concurrent-agent breakage class the result checks exist for.

**Correction to the earlier narrative.** `MERGE-FEASIBILITY.md` recorded that
the hidden-conflict advantage over Mergiraf was unsupported, because on real
commits our detector flagged 14.3% of Mergiraf's clean merges against a 16.1%
false-positive floor — zero net signal. That finding stands for *aggregate rates
on replayed history*. This suite shows the mechanism is nonetheless real on a
constructed instance. Both are true: the class exists and we detect it, but its
frequency in replayed human history is too low to separate from noise. Do not
quote #13 as evidence of a broad quality gap.

## 5. Performance and content guards

Merge quality claims are worthless if the engine is slow or lossy, so three
guards run beside the scenarios:

- **Parse memoization** (`tests/perf.rs`) asserts against `parsers::parse_count`,
  a process-global grammar-invocation counter, not wall-clock time. A 40-decl
  merge parses 0 times when the line merge resolves everything and 4 times when
  every strategy tier runs — a small constant, not per-hunk.
- **Latency budget.** `safety_property` fails if any scenario merge exceeds
  1.5 s (override with `LATTICE_MERGE_BUDGET_MS`), and a generated 1.2 MiB file
  merges in ~113 ms.
- **Property tests** (`tests/props.rs`) over generated edit sets: a merge never
  emits a token absent from all three inputs, a clean merge never drops a change
  only one side made, and a side that changed nothing is an identity — the merge
  is the other side's revision byte for byte. This promotes "never loses or
  corrupts content" from a corpus assertion to a property.

## 6. What is left

1. **Move/rename matching (GumTree-class)** — the only remaining source of our
   two misses (#7, #15). Deferred at 11–16 weeks; typed ops captured at write
   time already cover most of this on the deployed path.
2. **Type-aware checking beyond arity** — param and return types. Name plus
   arity is cheap and shipped; real signature awareness is not, and needs
   scoping before it is committed to.
3. **Adversarially authored scenarios** from someone who did not write the
   engine. The controls limit author bias; they cannot remove it.

## 7. Limits of this suite

- **22 hand-authored scenarios are a capability probe, not a statistical
  sample.** Nothing here estimates how often these classes occur in practice.
  Use the corpus for frequency and this suite for capability; neither answers the
  other's question.
- **We authored the scenarios.** The controls, the must-conflict cases, the
  recorded losses and the per-scenario rationales are there to make bias
  visible, but they cannot fully remove it.
- **Cross-file and criss-cross are one scenario each** (#18, #19). The
  mechanisms are exercised, their real-world frequency is not measured.
- **The hidden-conflict result is still synthetic.** Re-validating it on a real
  multi-file corpus remains open.
- **No `lattice_known_wrong` marker is in use.** The two-way ratchet still runs:
  `safety_property` fails on any new WRONG and also fails if a marked scenario
  starts passing, so re-introducing a marker cannot quietly become permanent.
- **Mergiraf must be on PATH** or its column reads `n/a`; the report says so
  explicitly rather than degrading silently.
