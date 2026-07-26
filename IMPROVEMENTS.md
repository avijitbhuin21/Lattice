# Lattice — Improvements Required

Written from an integration audit done for **Rustic** (Tauri/React IDE with a multi-agent Rust backend), July 2026, against Lattice `dc717db`.

The audit asked one question: *can Rustic embed Lattice as its local-first VCS, with git as the cloud mirror?* The answer today is no, and this document is the list of what would change that — ordered so that the earliest items are the ones that are cheap now and expensive later.

**Provenance note.** Items marked ✅ I confirmed directly by reading the code or running the numbers. Items marked ⚠️ come from a delegated audit pass; the finding is sound but **re-check the exact line numbers before you start** — that pass misread one table (see P3.1), so treat its citations as hints, not gospel.

**Verification pass (Lattice side).** Every claim was re-checked against the working tree. All of P0.1, P0.2, P0.4, P0.5, P1.1's mechanism, P1.3, P2.2, P2.3, P2.4, P2.6 and P3.2 #2 **confirmed true**. Four items were corrected in place, marked *Correction (verification pass)*:
- **P3.1** — recommendation withdrawn: `mergiraf` is **GPL-3.0-only** and cannot be a dependency of an MIT/Apache project meant for embedding. Demoted from "most consequential item" to optional tail.
- **P3.2 #1** — wrong file: `parsers.rs` is correct, the bug is in `cst.rs`'s grammar registry, and it is an ingestion bug rather than a merge bug.
- **P1.1** — two missed consumers of per-node addressing (redaction, `export_json` node ids); effort revised to 2–3 weeks.
- **P0.3** — two of the three cited lines already exit non-zero.

Perf numbers in P1.1 were **not** independently re-measured; the mechanism is confirmed, so the order of magnitude is credible, but treat the table as one machine's reading.

---

## Implementation status (Lattice side, closing pass)

| Item | Status |
|---|---|
| P0.1 single-writer lock | **DONE** — `lockfile.rs`, re-entrant guard over the whole land transaction; atomic HEAD write |
| P0.2 format version + migrations | **DONE** — `format.rs`, checked in `Repo::open` |
| P0.3 exit codes | **DONE** — `run()` + `ExitCode`; 0 landed / 1 error / 2 diverged / 3 gate red / 4 needs review |
| P0.4 ignore-aware ingestion | **DONE** — `ignore` crate walk, 50 MiB cap, always-deny layer |
| P0.5 per-divergence files | **DONE** — `.lat/divergences/<id>.json`, index derivable |
| P0.6 workdir drift | **DONE** — persisted, surfaced in `lat status` |
| P1.1 store rewrite | **ON HALT** — per-node addressing is load-bearing for query/diff/redaction; needs the 2–3 week rewrite, not a patch |
| P1.2 / P4.1 | **BLOCKED on P1.1** by construction |
| P1.3 incremental gate tree | **DONE** — persistent `.lat/gate/tree/` + manifest diff; `sync_gate_tree` → `GateSync`; land cost tracks changed files (test: `gate_tree_sync_costs_the_changed_file_count_not_the_tree_size`) |
| P2.1 `--json` | **DONE** — global flag, versioned schema, documented contract |
| P2.2 explicit `Identity` | **DONE** — `identity.rs`, process-global + thread-local override; no env vars |
| P2.3 real push events | **DONE** — `notify` watcher + `EventSignal`, 30 s backstop |
| P2.4 local-surface auth | **DONE** — `.lat/token`, constant-time compare, Host-header check |
| P2.5 / P3.3 `lattice-merge` | **DONE** — standalone crate, `merge_file_checked`, pluggable `SymbolExtractor`, 5 repository-free tests |
| P2.6 tree-sitter 0.26 | **DONE** |
| P3.1 adopt mergiraf | **WITHDRAWN** — GPL-3.0-only, incompatible with MIT/Apache-2.0 embedding. Do not revisit. Clean-room rebuild costed and declined in `MERGE-FEASIBILITY.md` (reachable gap is 43 cases, not 180; parity ≈11–16 wk) |
| P3.2 #1 tsx grammar | **ON HALT** — real bug, wrong layer: `cst.rs::grammars()` ingestion registry |
| P3.2 #2 Python + JS hidden conflicts | **DONE** |
| P3.4 state the `Differ` risk | **DONE** — HOW-TO-USE §2 caveat + per-path gate table; ungated lands carry `gate:no-verifier` advisory evidence; opt-in `require_verifier` policy refuses them (test: `attack_unverified_land_is_recorded_and_refusable`). Deliberately *not* a hard global requirement — it would break `lat init` and git import |
| P4.2 case-folding filesystems | **DONE** — `pathcase.rs` guard at every write boundary; paths stay case-sensitive as authored |
| P4.3 `ws open` cost | **DONE (doc)** — §2 splits `ws new` (O(1)) from `ws open` (real copy on NTFS) |
| P4.4 doc corrections | **DONE** — semantic-merge claim rewritten, real count recorded (112 tests), 10.7% layer-2 solve rate stated |
| P4.5 crates.io | **READY, needs user** — `cargo publish --dry-run -p lattice-merge` packages + verifies clean; upload needs an account and a public repo URL |

---

## Executive summary

| Tier | Theme | Why now |
|---|---|---|
| **P0** | Data loss & format stability | Cheap while there is no user data. Irreversible once there is. |
| **P1** | The object store | Single blocker making Lattice unusable on any real repo. Everything else is downstream. |
| **P2** | Programmatic surface | Required before any host can drive Lattice reliably. |
| **P3** | Merge quality | Phase 0's decision #2 turns out to be **unexecutable as written** (GPL). See P3.1. Substance moves to P3.2/P3.3. |
| **P4** | Polish & honesty | Low effort, prevents integrator surprise. |

Rough total: **7–10 weeks** to "safe for an IDE to embed", of which P1 is 3–5 weeks and dominates.

---

## P0 — Data loss and format stability

### P0.1 No single-writer lock on `land` ⚠️
**Problem.** No file lock, `Mutex`, or `RwLock` guards repo state anywhere. The HEAD write and the `.lat/log` append (`repo.rs:88-108`) are a non-atomic multi-file update. Two concurrent `land`s can interleave and corrupt or lose history.

**Why it's P0.** Lattice's entire pitch is *multiple agents working concurrently*. The one workload it is designed for is the one that can corrupt it. This is the single most serious defect in the project.

**Do.** Acquire an advisory lock (`fd-lock` or `fs2`) on `.lat/lock` for the whole land transaction — merge, gate, HEAD write, log append, mirror export. Write HEAD via write-temp-then-rename. Make the log append either `O_APPEND`-atomic or covered by the same lock.

**Acceptance.** A test spawning N concurrent `lat land` processes on the same repo asserts: the log has exactly N entries, HEAD equals one of them, and no object is orphaned. Run it under `--release` on Windows too.

**Effort.** ~1 week including the test harness.

---

### P0.2 No on-disk format version ⚠️
**Problem.** Grepping for `FORMAT_VERSION` / `schema_version` returns nothing. There is no version field and no migration path. Any change to `CstNode`, `Object`, or the manifest silently corrupts or orphans existing history.

**Why it's P0.** Today the cost is one afternoon. The day Lattice has users, the cost is their repos becoming unreadable on your next release — and you *will* want to change these types, because P1 changes them.

**Do.** Write `.lat/format` containing an integer version at `init`. Check it in `Repo::open`: equal → proceed, older → run migrations, newer → refuse with a clear "this repo was created by a newer Lattice" error. Add a migration registry even if it starts empty.

**Acceptance.** Opening a repo with a hand-bumped version errors cleanly instead of misparsing. A round-trip test proves a v1→v2 migration runs once and is idempotent.

**Effort.** ~3–4 days. **Do this before P1**, since P1 changes the object format.

---

### P0.3 `land` and `tx commit` exit 0 on failure ⚠️
**Problem.** `land` and `propose` print the failure and return `Ok`, so the process exits **0** even when the outcome is `Diverged` or `GateFailed` — see the outcome printers around `main.rs:1204-1205` (`ProposalOutcome::Diverged` / `GateRed`) and `main.rs:1314-1320` (`LandOutcome::Diverged` / `GateFailed`). A host checking exit status concludes that a conflicted, unlanded change succeeded.

*Correction (verification pass): the originally cited `main.rs:706, 729` are **not** offenders — both call `anyhow::bail!`, which already exits non-zero. Only the `land`/`propose` paths above are affected. `main.rs:1019` (`AtomicOutcome::Aborted` → `exit(1)`) is correct as described.*

**Do.** Distinct codes: `0` landed clean, `2` diverged, `3` gate red, `1` operational error. Document them in `HOW-TO-USE.md`.

**Acceptance.** CLI tests asserting each code. Pairs with P2.1.

**Effort.** ~half a day.

---

### P0.4 `.gitignore` is ignored — secrets get ingested ⚠️
**Problem.** The skip list is 9 hardcoded directories (`snapshot.rs:14-17`): `.lat`, `.git`, `target`, `node_modules`, `.rustic`, `venv`, `.venv`, `.hypothesis`, `.pytest_cache`, `__pycache__`. Everything else is ingested — `dist/`, `build/`, large binary assets, and **`.env` and other secrets the user has deliberately gitignored**.

**Why it's P0.** It's a security bug, not just a bloat bug. Content-addressed stores are append-only by nature, so an ingested secret is durable — and it then travels into `.lat/mirror` and on to GitHub.

**Do.** Respect `.gitignore` (and a `.lat/ignore`) using the `ignore` crate — it handles nested ignore files, negations, and global excludes. Keep the hardcoded list as an always-deny layer on top. Add a size cap (Rustic uses 50 MiB) and skip binary files above it.

**Acceptance.** A repo with `.env` in `.gitignore` yields no `.env` blob in the store. A test asserts nested-ignore and negation (`!keep.me`) handling.

**Effort.** ~2 days.

---

### P0.5 Divergences live in one JSON file ⚠️
**Problem.** All unresolved conflicts sit in a single `divergences.json`. Corrupt or lose it and every pending conflict is gone with no recovery path.

**Do.** One file per divergence under `.lat/divergences/<id>.json`, written atomically. The index becomes derivable by listing the directory, so it can be rebuilt.

**Acceptance.** Deleting the index and re-deriving it recovers all divergences. Truncating one divergence file doesn't affect the others.

**Effort.** ~2 days.

---

### P0.6 `sync_workdir` drift is reported once, then forgotten ⚠️
**Problem.** `repo.rs:353-402` checks file identity before overwriting the primary working dir, which is correct — but a skipped file leaves workdir ≠ HEAD, and the only signal is a `workdir: skipped <path>` line on stdout at land time. Nothing resurfaces it afterwards.

**Do.** Persist skipped paths to `.lat/workdir-drift`, surface them in `lat status` ("2 files differ from HEAD and were not synced"), and clear entries as they're reconciled.

**Acceptance.** `status` reports drift after a land that skipped a locally-edited file.

**Effort.** ~1–2 days.

---

## P1 — The object store (the actual blocker)

### P1.1 One loose JSON file per CST node ⚠️ *(measurements ✅)*

**Problem.** `cst.rs:90-131 store_ts_node()` recursively calls `store.put()` **once per tree-sitter node** — every leaf token and every synthetic `_trailing` gap node included. Each `put` writes a separate loose JSON file at `.lat/objects/{2-char}/{rest-of-blake3}`. Reading back (`render_node`, `cst.rs:134-149`) is one `store.get()` per node, recursive and unbatched. There is no packfile, no batching, no cross-call in-memory cache, and no delta compression.

**Measured** — release build, 37 Rust files, ~295 KB of source, two independent runs:

| Operation | Run 1 | Run 2 |
|---|---|---|
| `lat init` | **97.2 s** | **85.1 s** |
| `lat status` (cold) | 13.35 s | 16.58 s |
| `lat status` (warm) | — | **16.28 s** |
| `lat land` (one-line change) | — | **26.4 s** |
| `lat ws new` | **0.05 s** ✔ | — |
| `lat ws open` (37 files) | 7.9 s | — |
| Objects on disk | 20,654 / 7.08 MB | 20,661 / 6.76 MB |

That is **~558 objects per source file** and **~23× size amplification** (6.8 MB of store for 295 KB of source).

**Extrapolation.** Cost scales with node count, so roughly with source bytes. A 1,500–2,000-file project is ~40–50× this corpus: `init` in the tens of minutes, `status` in minutes, ~300 MB and on the order of a million loose files. On Windows with Defender's on-access scanning, worse. This is not a tuning problem.

**Do — in order of preference:**

**(a) Stop storing per-node objects at all.** ← recommended

Store one object per *file version* (the source text) and treat the CST as a **derived, cached artifact** keyed by content hash. A CST is a pure function of (text, grammar); it does not need to live in a content-addressed store.

Structural merge already re-parses from text anyway — `merge_file` takes `&str` and calls `parse()` internally, and `parses_clean` re-parses to validate output (✅ confirmed in `structural_merge.rs:472-525`). So the per-node store is paying enormous cost for something the merge path doesn't actually consume from it.

This is *largely* deletion, which makes it the cheapest option as well as the fastest. Keep per-node addressing only if the typed-op algebra genuinely needs stable per-node identity across versions — and if it does, say so explicitly in `RESEARCH.md`, because that's the load-bearing justification for the entire design.

> **Correction (verification pass).** The claim that the per-node store has no consumer is right *for merge* — `structural_merge` is pure over `&str` and re-parses, confirmed — but **two other consumers were missed, so this is not pure deletion:**
> 1. **Node-granular redaction (§3.2.1).** `store.rs::redact` overwrites an object with a `Tombstone` that *keeps the original hash as its address*, so parent hashes stay valid. That is a security feature and it currently operates at node granularity. If the CST becomes a derived cache, this must be redesigned, not dropped.
> 2. **`cst.rs::export_json`** emits per-node `id` fields (the object hashes) that the WASM diff view consumes for structural rendering — its docstring advertises "no re-parsing anywhere".
>
> **Recommended resolution:** move the *existing* tombstone-in-place mechanism up one level — from node to file version — and add a byte-range variant inside `Object::TextBlob` so a single leaked line can be excised without destroying a file's history. Once the CST is derived, node hashes are cache keys rather than history, so "parent hashes must stay valid" no longer applies to them, and the cache is re-derived from redacted text and cannot leak. `export_json` re-derives the CST on demand and keeps synthetic ids.
>
> **Revised effort for (a): ~2–3 weeks**, not 1–2 — the redaction redesign and the WASM-id ripple are the delta, plus re-benchmarking. Decide redaction granularity *before* writing code; it is a prerequisite, not a detail.

**(b) If per-node addressing is genuinely required:** batch into a single SQLite table `objects(hash BLOB PRIMARY KEY, data BLOB)` in WAL mode, one transaction per land, with prepared statements. Simpler and more robust than hand-rolled packfiles, and it gives you P0.1's locking almost free.

**(c) Regardless:** add an in-process object cache so `render_node` doesn't re-read the same nodes within one command.

**Acceptance.**
- `lat init` on a 1,500-file repo: **< 10 s**
- `lat status` warm: **< 1 s**
- `lat land` of a one-line change: **< 2 s**
- Store size: **< 2×** source size
- Object count: **O(files)**, not O(nodes)

**Effort.** (a) ~1–2 weeks and net-negative LOC. (b) ~3–5 weeks.

---

### P1.2 The stat cache doesn't do what the benchmark suggests ⚠️
**Problem.** `statcache.json` is written and `repo.rs:171` does use `snapshot_dir_cached`, but **warm `status` measured 16.28 s vs 16.58 s cold — no meaningful improvement.** The stat cache only avoids re-hashing the *working tree*; `status` still reconstitutes the HEAD tree from ~20k loose objects, which dominates.

Related: the `phase6` test's headline "31.5 s cold → 52 ms warm over 1500 files" measures `snapshot_dir_cached` **in isolation**. It does not reflect what `lat status` costs. As written it's misleading — it reads as a proof that `status` is fast.

**Do.** After P1.1, cache the HEAD `FileMap` too. Change the phase6 benchmark to measure the real `lat status` command end-to-end, and keep the isolated micro-benchmark separately labelled as such.

**Acceptance.** Warm `status` is >10× faster than cold, and the benchmark that claims so exercises the actual command.

**Effort.** ~2–3 days after P1.1.

---

### P1.3 The gate re-materializes the whole tree on every land ⚠️
**Problem.** `gate.rs:182-189` writes the entire tree to `%TEMP%\lat-gate-{uuid}` per land before running verifiers. A full-tree write on top of everything else in P1.

**Do.** Reuse a persistent per-repo gate directory and write only changed paths; or run verifiers directly against the landing workspace tree. Keep the scrubbed verifier env (`gate.rs:132`) — that part is good and should not be relaxed.

**Acceptance.** Land time is independent of total tree size, scaling with changed-file count instead.

**Effort.** ~3–4 days.

---

## P2 — Programmatic surface (what a host needs)

### P2.1 No `--json` output ⚠️
**Problem.** Every command emits human prose (`"clean: working tree matches HEAD"`, `"materialized 37 file(s) into ..."`). `HOW-TO-USE.md` §4 tells integrators to parse stdout and match on substrings like `landed <id>` and `DIVERGED: stored as divergence <id>`. That's a contract with no stability guarantee — any wording change silently breaks every host.

**Why it matters most.** This is the highest-leverage single change for any integrator. It also makes your own tests better.

**Do.** A global `--json` flag emitting a versioned, documented schema per command:

```json
{"schema":1,"command":"land","outcome":"landed|diverged|gate_failed",
 "change_id":"...","divergence_id":null,
 "gate":[{"name":"tests","status":"green"}],
 "workdir_skipped":["src/foo.rs"]}
```

Document it as *the* integration contract and treat prose output as unstable.

**Acceptance.** Every command has a `--json` form with a schema test. `HOW-TO-USE.md` §4's table is rewritten in terms of JSON fields, not stdout substrings.

**Effort.** ~3–4 days.

---

### P2.2 Identity comes from process-wide env vars ⚠️
**Problem.** `LAT_AUTHOR`, `LAT_SESSION`, `LAT_CRATE` are read at land time from the environment (`repo.rs:38-43`, `gate.rs:204-206`). For an in-process host running several agents concurrently this is a **race** — two agents landing at once can attribute provenance to each other. It forces hosts to either shell out per agent or serialize every land, defeating the point.

**Do.** Thread an explicit `Identity { author, session, crate_ }` parameter through the library API (`land_files`, `run_gate`, workspace ops). Env vars become only the CLI's default source for populating it.

**Acceptance.** A test lands from two threads with different identities concurrently and asserts each change records the right author. Provenance is correct with the env unset.

**Effort.** ~2–3 days.

---

### P2.3 `subscribe` polls instead of pushing ⚠️
**Problem.** `daemon.rs:170-199` implements `subscribe` as a **200 ms polling loop**. An IDE wanting live updates gets poll latency plus constant CPU burn, and it scales with the number of connected clients.

*Confirmed, with an aggravating detail: the docstring at `daemon.rs:26-27` states "subscribers hold their connection open and receive pushed events (**no client polling**)". Technically true — the client doesn't poll, the server does, on the client's behalf. The comment reads as a design guarantee that isn't there and should be corrected along with the code.*

**Do.** Emit real events from the land path over a broadcast channel, and have `subscribe` await them. If that's too invasive for now, at least switch to long-polling with a version cursor so idle clients cost nothing.

**Acceptance.** An idle daemon with a subscriber shows ~0% CPU. A land is observed by the subscriber in <50 ms.

**Effort.** ~3–4 days.

---

### P2.4 No auth on the HTTP or daemon surfaces ⚠️
**Problem.** `serve.rs:417` binds `127.0.0.1` and `daemon.rs` advertises a random port in `.lat/daemon.json`, but neither has authentication. Any local process — including a browser page via a mis-set CORS header, or any other user on a shared machine — can read the repo, its knowledge store, and its search index.

**Do.** Generate a token at `init`, store it in `.lat/daemon.json` with `0600` (and the Windows ACL equivalent), require it as a header / handshake field. Reject requests with an unexpected `Host` header, to blunt DNS rebinding.

**Acceptance.** Unauthenticated requests get 401. The token file is not world-readable.

**Effort.** ~1–2 days.

---

### P2.5 Split out a `lattice-merge` crate ✅
**Problem.** The merge functions are the most reusable thing in the project, but consuming them means depending on all of `lattice-core` — `store`, `repo`, `gate`, `search`, `sync`, `federation` — which drags in compile time and, worse, couples the host to a versionless on-disk format it never uses.

**Do.** Extract `structural_merge` + `linemerge` + `parsers` (plus the minimal part of `cst` they need) into a `lattice-merge` crate with no store dependency. `lattice-diff-wasm` already proves the split is feasible. Publish it separately.

Confirmed favourable facts: `merge_file` and `merge_file_idaware` are already `pub fn` and pure over `&str` (`structural_merge.rs:472`, `:443`); `fastembed` is already `optional` and default-off; core has no tokio. So this is a mechanical move, not a redesign.

**Acceptance.** A host can depend on `lattice-merge` alone and call `merge_file` without `.lat/` existing.

**Effort.** ~1 day.

---

### P2.6 Bump tree-sitter 0.25 → 0.26 ✅
**Problem.** The workspace `Cargo.toml` pins `tree-sitter = "0.25"` (grammars at 0.25/0.24/0.23). Rustic pins `0.26`. On `0.x` versions, minor bumps are semver-incompatible, so a shared host compiles **two tree-sitter runtimes plus two sets of grammar crates** — and grammar crates are ABI-tied to their runtime version. It builds, but it doubles the parser payload and invites subtle breakage.

Note `phase0/RESULTS.md` already ran against tree-sitter 0.26, so the grammars are known-good there.

**Do.** Bump `tree-sitter` and all four grammar crates to the 0.26-compatible line. Expect minor API adjustments.

**Acceptance.** `cargo tree -d | grep tree-sitter` shows one version. Tests still pass.

**Effort.** ~0.5–1 day.

---

## P3 — Merge quality

### P3.1 Mergiraf for layer 2 — blocked on licensing, demoted ⛔

> **Correction (verification pass, against the working tree).** This item was originally written as *"the most consequential item in the document"* with the recommendation `cargo add mergiraf`. **That recommendation is not viable.** `cargo info mergiraf` reports **`license: GPL-3.0-only`** for 0.18.0. Lattice is `MIT OR Apache-2.0`. Linking a GPL-3.0 library makes the resulting binary a derivative work that must itself be distributed under GPL-3.0 — which would relicense Lattice and force GPL onto *every embedding host, including Rustic, the host this audit was written for*. The `jj` precedent cited below is real but was misread: jj invokes the mergiraf **binary** as an external merge tool, at arm's length, specifically to avoid linking. The original item did not check the licence.
>
> **Revised position.** The measured solve-rate gap is real and the analysis of *why* is correct, so the finding stands — but the remedy does not. Options, in order of preference:
> - **(a′) Optional subprocess integration.** Shell out to a user-installed `mergiraf` binary, off by default, as one configurable layer-2 provider. Keeps Lattice permissive, gives users who want the solve rate a way to get it, documents the licence boundary. ~2–3 days, no strategic commitment.
> - **(b) Implement GumTree matching in-house.** Unchanged: months. Now the only path to a permissively-licensed 26%+ solve rate.
> - **(c) Accept the gap and compete elsewhere.** Redirect the effort into **P3.3** — hidden-conflict detection is the one capability that beats *both* git and Mergiraf, and it is currently store-coupled and missing two languages. Highest value per week of the three.
>
> **Consequence for the roadmap:** P3.1 is no longer a P3-blocking strategic call. It drops to the optional tail, and P3.2 + P3.3 become the substance of this tier. The honest statement for integrators is that layer-2 solve rate is **10.7% today with no funded plan to reach 26.3%** — that belongs in the docs (P4.4), not hidden behind a decision that can't be executed.

**Original finding, retained for its analysis (recommendation superseded above):**

`phase0/RESULTS.md` §3, on 224 real conflicted files mined from cargo, tokio, helix, vue-core, nest and svelte, replayed against the human-committed merge as ground truth:

| Category | Lattice proto | Mergiraf 0.18 | git line merge |
|---|---|---|---|
| Exact (byte-equal to human) | 19 | 49 | 0 |
| Format (CST-equal, layout differs) | 5 | 10 | 0 |
| Differ (clean merge, ≠ human's) | 18 | 53 | 0 |
| **Still conflicts** | **180** | **112** | **224** |
| **Solved (Exact+Format)** | **24 (10.7%)** | **59 (26.3%)** | **0 (0%)** |

Your own document reads these honestly: *"Our prototype reaches ~40% of Mergiraf's solve rate"*, and Mergiraf is *"the proven ceiling for CST-only merging on this corpus."*

Phase 0 decision #2 was therefore: **"Adopt the Mergiraf architecture for merge layer 2 in Phase 1 (GumTree-style tree matching + commutative-parent profiles + line-merge fast path) instead of extending our per-hunk prototype"** — and `RESEARCH.md` Part VII already lists this under "what we take", with the explicit note that *"Lattice's differentiation is layers 1 and 3 plus symbol identity — not re-deriving CST merging."*

**That decision was not carried out.** `structural_merge.rs` contains no tree-matching algorithm. What's there is: line merge fast path → per-hunk strategies → declaration-level chunk swapping via `extract_named_chunk` / `replace_named_chunk`, matched **by name**. It's the Phase 0 prototype, ported to Rust. So the 10.7% figure is what an integrator gets today.

**Do — option (a), strongly recommended:** depend on the `mergiraf` crate for layer 2. It's on crates.io (`cargo add mergiraf`), exposes a base/left/right → merged API, covers roughly 30 languages and file formats, is actively maintained, and is already the structured-merge choice in `jj`. Keep Lattice's layers 1 and 3 — typed-op commutation and the verification gate — plus symbol identity, as the actual differentiation. That is exactly what your own Phase 0 and `RESEARCH.md` concluded.

**Option (b):** implement GumTree matching yourself. Months of work to re-derive something that exists, tuned for 4 languages instead of 30. Only worth it if a licensing or dependency constraint forbids (a).

**Acceptance.** Re-run `phase0/bench` with Mergiraf as layer 2 and Lattice's layers 1+3 on top. The combined solve rate should be ≥ Mergiraf's 26.3%, with hidden-conflict detection (P3.3) additionally catching the class Mergiraf misses entirely.

**Effort.** (a) ~1–2 weeks including re-benchmarking. (b) months.

---

### P3.2 Language coverage bugs ⚠️
Independent of P3.1, and cheap:

1. **`.tsx` routes to the wrong grammar — in `cst.rs`, not `parsers.rs`.** ⚠️ *Corrected: the original citation was wrong.* `parsers.rs` is **fine** — `language()` already maps `"tsx"` → `LANGUAGE_TSX`, and `lang_for_path` already returns `"tsx"` for the extension, so the merge stack routes JSX correctly. **Do not change `parsers.rs`; you would break working code.**

   The actual defect is in `cst.rs::grammars()`: the `typescript` grammar entry claims `extensions: &["ts", "tsx", "mts", "cts"]` while using `LANGUAGE_TYPESCRIPT`. So `grammar_for("x.tsx")` hands JSX source to the non-JSX grammar, `try_ingest_cst` sees `has_error()`, and the file silently falls back to a **text blob** — losing CST storage and typed ops for every `.tsx` file in the repo. It also mislabels them `typescript@0.23` in node identity. Fix: give `tsx` its own registry entry backed by `LANGUAGE_TSX`. Still small, but note it is an **ingestion** bug, not a merge bug, and existing `.tsx` history stays text-shaped until re-ingested.
2. **Python and JavaScript are excluded from hidden-conflict detection.** `merge_stack.rs:447` iterates `["rust", "typescript", "tsx"]` only. So the flagship *"catches git's silent semantic breaks"* guarantee **does not apply to Python or JS at all** — even though both grammars are wired in for merging. For any host whose users write JS or Python, the headline safety feature is silently off. Either add them, or document the limitation prominently in `HOW-TO-USE.md` §9.

**Acceptance.** A `.tsx` file with JSX parses cleanly and merges structurally. A Python hidden-conflict case (delete a function while a concurrent change calls it) is detected.

**Effort.** ~2–3 days for both.

---

### P3.3 Decouple hidden-conflict detection — it's your best asset ⚠️
**Context.** This is the one capability where Lattice beats **both** git and Mergiraf. `phase0/RESULTS.md` §4, on 12 constructed cases that git merges silently and cleanly:

| Metric | Lattice | git / Mergiraf |
|---|---|---|
| Detected | **9/10 (90%)** | 0/10 |
| False positives on controls | **0/2** | — |

For agent workflows this is the highest-value feature in the project: it's exactly the failure mode where one agent deletes or renames a symbol while another adds a reference to it, and git merges it clean and green.

**Problem.** It currently lives inside `merge_stack` (store-coupled) and covers 3 of 4 languages. That makes it unusable standalone — a shame, because it's the piece other tools would most want.

**Do.** Extract it as a pure function over `(base, left, right, lang)` plus a pluggable symbol/reference extractor, into `lattice-merge` (P2.5). Since it's name-based — per `RESULTS.md` §6, *"no type info, no arity/signature awareness, no cross-language references"* — the extractor interface can be simple, and hosts with their own symbol index can supply it.

**Acceptance.** Callable without `.lat/` existing. Property test T4's guarantee (delete/rename ⇄ reference-introduction always diverges) holds at the file level for all supported languages.

**Effort.** ~1 week.

---

### P3.4 State the `Differ` risk in the docs ⚠️
`RESULTS.md` decision #5 is one of the sharpest observations in the project: **18 of Lattice's clean merges — and 53 of Mergiraf's — differ from what the human actually committed.** No CST merger can prove semantic correctness.

For unattended agent merges this is *the* critical caveat, and it's the strongest possible argument for the gate being **mandatory rather than optional**. `HOW-TO-USE.md` currently presents verifiers as something you register once in `config.json`; it should say plainly that a clean structural merge is *not* evidence of correctness, and that a green gate is the only acceptance signal. Consider refusing to land without at least one registered verifier, or warning loudly.

**Effort.** ~half a day (docs), plus a design decision on whether to hard-require a verifier.

---

## P4 — Polish and honesty

| # | Item | Detail | Effort |
|---|---|---|---|
| P4.1 | Windows `MAX_PATH` ⚠️ | `.lat/objects` fanout plus long blake3 filenames inside already-deep project paths approaches the ~260-char limit. Use `\\?\` prefixes or shorter names. Largely moot after P1.1. | 1 d |
| P4.2 | Case-insensitive FS ⚠️ | Case-insensitive filesystem vs case-sensitive `FileMap` path keys is untested. `Foo.rs` and `foo.rs` are one file on Windows/macOS. Add a test; decide on a canonical form. (Rustic case-folds its project-hash keys for exactly this reason.) | 2 d |
| P4.3 | `ws open` is not O(1) ✅ | `ws new` really is 0.05 s, but `reflink` falls back to a full copy on NTFS and `ws open` measured **7.9 s for 37 files**. `HOW-TO-USE.md` §2's "O(1) copy-on-write, creation copies nothing" is true of `ws new` and misleading about `ws open`. Either materialize lazily on first read, or document the split honestly. | 1 d or doc-only |
| P4.4 | Doc corrections ✅ | `HOW-TO-USE.md` §10's "94 tests" is stale — but **the "113" originally claimed here is also wrong**; a count of `#[test]`/`proptest!` across `crates/` lands at ~93. Re-count with `cargo test --workspace` and write down the real number rather than either estimate. §2's "merges their work *semantically* (typed operations over the syntax tree, not text lines)" overstates what `structural_merge.rs` does — it's line merge + per-hunk strategies + name-matched declaration swapping. Add the real perf numbers from P1.1, and — per the P3.1 correction — state the 10.7% layer-2 solve rate plainly, so integrators aren't ambushed. | 1 d |
| P4.5 | Publish to crates.io ⚠️ | Currently git-dependency only. Publish at least `lattice-merge` (P2.5). | 0.5 d |
| P4.6 | `SECURITY-REDTEAM.md` is good ✅ | A1–A9 with defenses, 9 passing tests, policy edits gated by the *old* policy, scrubbed verifier env, runtime-injected runner identity. Keep this discipline. The gaps it doesn't cover are P0.4 (secret ingestion) and P2.4 (unauthenticated local surfaces). | — |

---

## Do *not* spend time on these

- **`lat sync` network transport.** The git mirror already covers publishing. A second distribution mechanism is a large project with no near-term consumer.
- **The bundled web UI.** An embedding IDE renders its own views from the JSON API (P2.1). Effort here doesn't transfer.
- **Adding grammars by hand.** Four grammars are already wired; a 5th is low leverage next to making the existing four *correct* (P3.2). Note the original rationale here — "P3.1 brings ~30 languages" — no longer applies now that P3.1 is licence-blocked, so if broad language coverage becomes a requirement it needs its own plan.
- **`editor-bridge/vscode-lattice`.** 3 files, 107 lines, a thin shell-out wrapper — no SCM provider, no diff UI, no tests. Its *idea* is valuable (capture typed ops from editor gestures instead of inferring them from text diffs — that's what feeds `merge_file_idaware`'s rename maps). The VS Code code itself transfers to nothing. Keep the idea, don't invest in the extension.

---

## Suggested order

Dependency-ordered, so nothing gets done twice. *Revised by the verification pass: P3.1 demoted (GPL), P3.2/P3.3 promoted into its place.*

1. **P0.2** format version — before anything touches the object format
2. **P0.3** exit codes + **P2.1** `--json` — makes everything below testable
3. **P0.4** `.gitignore` — security, and it shrinks P1's input
4. **P3.2** language coverage — the `cst.rs` tsx entry and Python/JS hidden-conflict coverage are both cheap and both currently silent failures; do them before the long haul
5. **P1.1** the store — the long one; **decide redaction granularity first**, then (a) vs (b), and write down why
6. **P0.1** single-writer lock — natural to land with P1.1, especially if you pick SQLite
7. **P1.2**, **P1.3** — the remaining perf work, now measurable
8. **P2.6** tree-sitter bump + **P2.5** `lattice-merge` split — mechanical, unblocks hosts
9. **P3.3** extract hidden-conflict detection — with P3.1 blocked, this is the differentiation; it lands naturally on top of P2.5
10. **P0.5**, **P0.6**, **P2.2**, **P2.3**, **P2.4**, **P3.4**, **P4.x** — in any order
11. **P3.1(a′)** optional mergiraf subprocess — last, if at all; strictly opt-in, never a linked dependency

---

## What I'll check at review

- **Numbers, re-measured by me,** on a repo of ≥1,000 files, release build, Windows: `init`, `status` cold and warm, `land` of a one-line change, `ws open`, plus object count and store size against the P1.1 acceptance criteria.
- **The concurrency test from P0.1** actually run under `--release`, with N ≥ 8.
- **`--json` schemas** stable and documented, exit codes matching P0.3.
- **`phase0/bench` re-run** if and only if a layer-2 change ships. With P3.1 blocked on licensing, the bar is no longer "≥26.3% combined" — it's that the solve-rate table in `RESULTS.md` matches what the code actually does, and that `HOW-TO-USE.md` states it. If a layer-2 change *does* ship, I'll look specifically at whether the `Differ` count went *up*. More clean merges that disagree with the human is a regression in disguise, not a win.
- **A licence check** in CI (`cargo deny` or equivalent) so a copyleft dependency can't reach the tree by accident. This audit's own top recommendation would have violated it.
- **A secret test:** `.env` in `.gitignore`, confirm no blob in the store and nothing in `.lat/mirror`.
- **`cargo tree -d`** showing a single tree-sitter version.
- **Docs** matching reality: test count, the `ws new` vs `ws open` distinction, real perf numbers, and the `Differ`/gate caveat from P3.4.

Ping me when **P1.1** and **P0.1** are done — those two decide whether Rustic can embed Lattice at all, and I'd rather review them early than review everything late.
