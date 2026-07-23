# agent-bench — live-agent task-success benchmark

Measures how concurrent agents integrate work into one repository. Many
scripted agents edit their own workspaces **simultaneously** (in-process
threads released through a barrier); their `land` operations are then
serialized through the shared repo — the single-writer commit point a daemon
would enforce. The identical task matrix is replayed against **git** so the two
systems compare on the same scenarios.

## Run

```
cargo run -p agent-bench --bin lat-bench -- run crates/agent-bench/scenarios
# single scenario, machine-readable output, skip git:
cargo run -p agent-bench --bin lat-bench -- run crates/agent-bench/scenarios/02_adjacent_decls.json --no-git --json out.json
```

## Metrics

- **auto-integration** — work merged with zero manual steps and the agent's
  contribution present in HEAD. Directly comparable to git.
- **safe** — the outcome neither lost work nor corrupted the tree: integrated
  cleanly, or the conflict was safely detected (Lattice divergence / git merge
  conflict). A clean merge that produces broken code is **not** safe.
- **lost updates** — committed work that vanished with no trace. Must be 0.
- **BROKEN MERGE** — a scenario `broken_if` invariant fired: a symbol survived
  in the merged tree while its definition did not (silently broken program).

## Scenario schema

A scenario declares a seed tree (`base`), a `seed` for the land-order shuffle,
and `agents`. Each agent has `edits` (path → full content), optional `deletes`,
`expect_present` / `expect_absent` marker substrings (checked in the final
tree), and `expect` = `merge` | `diverge`. An optional top-level `broken_if`
`{present, absent}` is the cross-file semantic invariant.

Agents are driven through the `AgentDriver` trait; the default `ScriptedDriver`
replays a fixed task. A real LLM-backed driver can implement the same trait
without touching the runners.

## Corpus (7 scenarios, 2 agents each)

| scenario | Lattice | git |
| --- | --- | --- |
| disjoint files | auto 100% | auto 100% |
| adjacent decls (same file) | auto 100% | auto 50% (spurious conflict) |
| disjoint decls (same file) | auto 100% | auto 100% |
| same-line semantic conflict | safe 100% (diverges) | safe 100% (conflict) |
| cross-file semantic break | safe 100% (diverges) | **BROKEN MERGE** (safe 0%) |
| rename vs edit (cross-file move) | safe 100% (diverges) | auto 100% (rename detection) |
| rename vs body edit (same file) | **auto 100%** (Engine B composes) | auto 50% (conflict) |

**Corpus totals:** Lattice auto 78.6% / safe 100%; git auto 78.6% / safe 85.7%.

The `rename vs body edit` row is Engine B (typed-op commutation) wired into the
live merge: a rename detected as a typed `Rename` op composes with the other
side's body edit via `algebra::commute`, where git sees a same-line conflict.
Across the corpus **Lattice never lost or corrupted anything (safe 100%)**;
git's one silent broken merge drops it to 85.7% safe.

Still open (documented next increment): cross-file **move**-vs-edit compose
needs multi-path coordination in `merge_trees`, so the `rename vs edit
(cross-file move)` row still diverges rather than composing.
