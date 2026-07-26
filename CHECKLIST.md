# Lattice — Implementation Checklist

> One line per feature, sourced from `RESEARCH.md` (v0.2). Mark `[x]` when implemented and verified. Grouped by roadmap phase.

## Phase 7 — Merge quality ✅ **COMPLETE** (22-scenario suite: lattice 13/15 solved, 7/7 escalated, **0 WRONG**; mergiraf 15/15 solved, 3 WRONG. See `MERGE-SUITE.md`)

**Why.** Phases 0–6 shipped the platform; the merge engine itself was only ever measured against replayed Git history, and that metric turned out to be an artifact — the destructive one-liner `all_ours` scored 22.9% against Mergiraf's 26.5%, so the benchmark rewarded side-taking rather than merge quality. A hand-authored suite with a valid two-sided metric (`MERGE-SUITE.md`, runner `crates/lattice-merge/tests/suite.rs`) measures capability directly. The strategy was *not* to race Mergiraf on solve count — it was to own the column no tool was at zero on: **code that lands and is broken.** Outcome: Lattice is the only tool in the comparison at 0 silent-wrong merges, and closed the nested-body capability gap on the way.

### Safety — own the WRONG column (Lattice is now the only tool at 0 silent-wrongs)
- [x] Duplicate-definition guard — reject a merge that defines the same name twice; `crates/lattice-merge/src/checks.rs::new_duplicate_definitions`, fixes suite #12, reports only duplicates the *merge* introduces
- [x] Arity-aware reference check — catch stale call sites left by a signature change; `checks.rs::new_arity_mismatches`, fixes suite #14 and #18, which defeat Mergiraf and git too
- [x] Cross-file hidden-conflict check over the merged file set — `hidden::merge_files_checked` pools dangling/duplicate/arity checks across files; wired into `merge_stack.rs::compute_checks`, surfaced as `Divergence::checks` in CLI, HTTP and web UI; suite #18 is the cross-file case
- [ ] Type-aware checking beyond arity (param/return types) — **not planned as scoped work**: name+arity is cheap and shipped, real signature awareness needs a type model and is only worth it against measured traffic

### Capability — close the gap Mergiraf leads on
- [x] Tier R: recurse declaration merge into nested bodies — `structural_merge.rs::decl_merge_at_depth` (MAX_RECURSION 3, TS `export_statement` unwrapped); converts suite #6 from MISSED to PASS
- [x] Import/use union pass — `structural_merge.rs::import_union`, pure-addition import blocks union instead of conflicting
- [ ] Anonymous-node keying (`anon_key_mismatch`) — ~75% of the residual corpus gap; needs real tree matching, so it rides with the item below
- [ ] Move/rename matching (GumTree-class) — **deferred, not planned**: 11–16 wk to win suite #7 and #15, and typed ops captured at write time already cover most of it on the deployed path

### Benchmark integrity — the suite is only as good as its controls
- [x] Publish `all_ours` + `always_conflict` beside every solve-rate number — both in every report, and `comparison_report` now *asserts* both controls keep collapsing and that Lattice beats `all_ours` on solved and WRONG at once
- [x] Extend the suite to Python / JavaScript / TSX — scenarios #20–#22; `scenarios_are_well_formed` fails if any of the five supported grammars loses coverage
- [x] Add multi-file and criss-cross scenarios — #17/#18 multi-file, #19 criss-cross via `merge_file_checked_multibase` (clean only when every candidate base agrees)
- [ ] Get adversarially authored scenarios from someone who didn't write the engine — **needs an outside author**; controls limit that bias without removing it
- [ ] Re-validate the 9/10 hidden-conflict result on a real multi-file corpus — still synthetic-only; on 223 real cases the same detector is noise-dominated
- [x] Install Mergiraf in CI or accept `n/a` comparison columns — `n/a` accepted, and the report now states explicitly when the binary was absent instead of degrading silently

### Performance & robustness
- [x] Per-merge latency budget with a regression guard — `safety_property` fails over 1.5 s per merge (`LATTICE_MERGE_BUDGET_MS` overrides)
- [x] Audit whether base/left/right get re-parsed per strategy inside `merge_file`, and memoize if so — `parsers::parse_count` counter + `parse_clean` reuse; `tests/perf.rs` asserts 0 parses on the line-merge path and ≤16 with every tier firing, independent of file size
- [x] Merge behaviour on large files (>1 MiB / FastCDC path) — 1.2 MiB generated file merges clean in ~113 ms (`tests/perf.rs`)
- [x] Promote "never loses or corrupts content" from a corpus assertion to a property test over generated inputs — `tests/props.rs`: never invents a token, never drops a one-sided change, unchanged side is an identity

### Standing
- [x] Keep the two-way ratchet green — `safety_property` fails on any new WRONG *and* on a stale `lattice_known_wrong` marker; **no marker is in use any more**, both former ones were dropped when #12 and #14 started passing

## Phase 0 — Merge algebra validation (go/no-go) ✅ **COMPLETE — verdict: GO** (see `phase0/RESULTS.md`)
- [x] Formalize the typed operation set (rename, modify-body, add/move/delete decl, edit-text fallback) — `phase0/SPEC.md`
- [x] Define commutation rules between operation types — SPEC §3.1 matrix, implemented in `phase0/algebra/commute.py`
- [x] Property-based tests proving merge is associative/commutative where claimed — T1–T4, 23/23 passing
- [x] Structural merge prototype on tree-sitter CSTs for Rust + TypeScript — `phase0/structural/`
- [x] Replayed-conflict benchmark harness (Mergiraf-compatible categories, Mergiraf as baseline) — `phase0/bench/`
- [x] Published conflict-reduction + hidden-conflict-detection numbers (go/no-go decision) — `phase0/RESULTS.md`

## Phase 1 — Node store + CLI ✅ **COMPLETE** (Rust workspace: `crates/lattice-core` + `crates/lat`; 20/20 tests green)
- [x] Content-addressed CST node store (Merkle DAG, subtree-granular) — `crates/lattice-core/src/{object,store,cst}.rs`, blake3-addressed
- [x] Stable symbol identities that survive renames and moves — `crates/lattice-core/src/symbols.rs` (body-hash rename/move detection)
- [x] Text-blob fallback for unparseable files; opaque blobs for binaries — `cst.rs::ingest_file` degradation chain
- [x] Chunked large-binary storage (content-defined, FastCDC-style) — `fastcdc` v2020, >1 MiB threshold
- [x] Redaction/tombstone mechanism in the store format (§3.2.1) — in-place tombstone keeps address; `lat redact`
- [x] Change object: typed ops + structured intent + provenance + evidence (§3.3) — `crates/lattice-core/src/change.rs`
- [x] Runtime-injected provenance (task/session IDs stamped by runtime, never model-reported) — `repo.rs::inject_provenance` (env/OS, no CLI flags for author/session)
- [x] Auto-generated human render (prose summary + unified diff) per change — `change.rs::render_prose` + `similar` unified diff
- [x] Local history storage — `.lat/log` append-only land log + content-addressed change objects
- [x] CLI: `lat init` / `status` / `land` / `log` / `why` — `crates/lat` (plus `redact`, `import`, `mirror`, `daemon`)
- [x] Local daemon — localhost TCP, JSON-lines protocol (`lat daemon run/start/status/stop`)
- [x] Git import (one-way history ingestion) — `gitio.rs::import_git`, commit-per-change, git author in provenance
- [x] Git export mirror (continuous, one-way, read-only — §3.9) — `gitio.rs::export_mirror`, exported on every land
- [x] Mirror fidelity verifier (byte-identical checkout guarantee) — `lat mirror --verify`
- [x] Versioned-grammar strategy (re-parsing history never changes node identities) — grammar `name@version` baked into every node hash
- [x] Per-grammar round-trip vetting with text-merge fallback — byte-identical render check; failing grammar flagged, file falls back to text blob

## Phase 2 — Workspaces + merge stack ✅ **COMPLETE** (36/36 workspace tests green; see `crates/lattice-core/tests/phase2.rs`)
- [x] O(1) copy-on-write workspaces (pointer + private overlay) — `crates/lattice-core/src/workspace.rs` (`lat ws new` copies nothing)
- [x] Lazy materialization (tier 3 sparse copy floor) — `Workspace::materialize` per-path on demand
- [x] Manifest-based reconciliation (stat-cache algorithm, sole source of truth) — size+mtime cache, rehash only stat-dirty paths
- [x] Tier 2 CoW-clone backend (clonefile/reflink/Dev Drive) — `reflink-copy` with byte-verify + plain-copy fallback
- [x] Optional change-journal watcher (hint layer only) — `lat ws hint` / `Workspace::hint` (forces rehash; manifest stays authoritative; OS watcher can feed it later)
- [x] Workspace garbage collection for abandoned overlays — `lat ws gc --idle-secs N` (clean overlays only)
- [x] Merge layer 1: patch commutation over tree operations — disjoint-path composition + algebra typed-op records in divergences
- [x] Merge layer 2: structural CST merge + reference tracking (hidden-conflict detection) — `structural_merge.rs` + `parsers.rs::hidden_conflicts` (ported from validated phase0 prototype)
- [x] Merge layer 3: verification gate against post-merge state — `merge_stack.rs::run_gate`; red gate = nothing lands, evidence attached
- [x] Line-merge fast path with CST machinery only on residual conflicts — `merge_file`: git diff3 first, hunk strategies + decl merge only on conflicts
- [x] Divergence as first-class, storable, syncable state — `Object::Divergence`, content-addressed, indexed in `.lat/divergences.json`
- [x] Divergence resolution flow carrying both sides' intent records — `lat resolve` materializes conflicts + `INTENTS.txt` with both goals
- [x] Resolutions-as-changes (same conflict never resolved twice) — resolution change links divergence; per-conflict signatures replayed from `.lat/resolutions.json`
- [x] Retraction: first-class inverse of a landed change with structured reason (§3.4.2) — `lat retract <id> -m reason`, lands through the full stack
- [x] Derived-file handling: never merge, re-run generator against merged sources (§3.4.3) — `generators` config; regenerated inside the gate
- [x] Out-of-band shell command capture (every command is a transaction — §3.3.2) — `lat run -- <cmd>`: delta lands atomically, intent = command line
- [x] Lower-confidence tier for command-originated changes — `Confidence::CommandOriginated`; merges involving them skip layer-1 pre-clear
- [x] Transactional multi-file edit sessions (open → ops → verify → commit-or-rollback — §4.8) — `lat tx begin/commit/abort` with exact rollback

## Phase 3 — Agent API ✅ **COMPLETE** (46/46 tests green; see `crates/lattice-core/tests/phase3.rs`)
- [x] Query engine: file/module outlines (signatures only) — `query.rs::outline`, `lat outline`
- [x] Query engine: single-symbol definition reads with context — `query.rs::definition`, `lat def`
- [x] Query engine: callers/references as locations + excerpts — `query.rs::references`, `lat refs`
- [x] Query engine: symbol-granular "what changed between states" summaries — `query.rs::delta`, `lat delta`
- [x] History query language over changes, symbols, intents, agents, tasks, evidence (§3.5) — `query.rs::history`, `lat query --author/--goal/--symbol/--claim/--verifier/--red/...`
- [x] Regression query ("which change broke verifier X") as index lookup — `query.rs::which_broke` over stored evidence (+ `lat verify` post-land evidence attach), `lat broke`
- [x] `why`: symbol-level intent-chain queries (blame successor) — Phase 1 `lat why`, follows identity across renames
- [x] `as_of` time-travel reads on every query (§4.10) — `--as-of <change>` on outline/def/refs; reads, never checkouts
- [x] Structured edit API (typed operations in, no text diffing) — `edit_api.rs`, `lat edit rename/replace-body/add/delete/move`; ops recorded verbatim at write time
- [x] Text→ops structural inference for human editor saves — Phase 1 `diff_to_ops` land-time inference (unchanged fallback path)
- [x] Event streams (filtered subscriptions, no polling/webhooks) — append-only `.lat/events.jsonl` + daemon `subscribe` push over TCP; `lat events`
- [x] Live presence signals (§4.9) — daemon `presence-set`/`presence` with TTL expiry (signals, not locks)
- [x] Read-set tracking with mid-flight invalidation notifications (§4.11) — query reads recorded per session; lands emit `read_invalidated` events for intersecting sessions
- [x] Mandatory re-verification of claims depending on invalidated reads — lands refused while the session holds stale reads; re-reading refreshes the belief
- [x] Human editor bridge: LSP/VS Code extension emitting typed ops (rename/move/extract) — `editor-bridge/vscode-lattice/` (functional scaffold over the fully-tested `lat edit` machinery; not CI-covered)
- [x] Benchmark: token spend + task success vs Git on identical agent tasks — token-spend half measured (`phase3.rs::token_spend_benchmark…`: outline = 29% of whole-file bytes, single-symbol def <1%); task-success half needs live agent runs (out of local scope, noted)

## Phase 4 — Platform ✅ **COMPLETE** (58/58 tests green; see `crates/lattice-core/tests/phase4.rs`. Local-first realizations; hosting/transport is a deployment layer over the same interfaces)
- [x] Hosted store + sync protocol (order-independent patch exchange) — `sync.rs`: content-addressed object exchange (copies commute) + `lat sync <store> [--push]`; network transport = deployment concern
- [x] Linearizable land log with loser re-verification (§3.10) — divergent histories merge through the destination's gate before landing; fast-forward otherwise
- [x] Capability-scoped, short-lived, downward-delegatable auth (§4.6) — `capability.rs`, `lat cap mint/delegate/check` (scopes ⊆ parent, expiry ≤ parent, MAC'd per-store)
- [x] Proposals: change + machine-checkable claims, auto-land on green — `proposal.rs`, `lat propose` / `lat proposal land|auto`
- [x] Verifiers as registered check functions with structured output schemas (§4.7) — `json_output` verifiers report `{passed, failures[]}`; stored structured
- [x] Evidence objects diffable across runs ("what's newly failing") — `gate.rs::evidence_diff`, `lat evidence <a> --diff <b>`
- [x] Trust/track-record model per agent identity (§4.5) — `trust.rs` (lands/green/red/retractions/resolutions → logistic score), `lat trust`
- [x] Trust-consuming land policies (auto-land above T, second verifier below, human review on sensitive paths) — `policy.rs` + versioned `lattice-policy.json`
- [x] Tournament merges: fork N, verify all, land best by declared criteria (§4.4) — `lat tournament`
- [x] Owner-defined required verifiers per path (CODEOWNERS successor — §3.8) — `path_rules[].required_verifiers`
- [x] Policy changes gated by the old policy — policy always read from HEAD, never from the incoming change; policy edits force review
- [x] Self-dealing detection (author-provided-evidence-only flag) — runner identity on every result; `reject_self_dealing` policy
- [x] Verifier sandboxing (container/WASM, no ambient credentials, scoped reads) — scrubbed env + reads scoped to the materialized merge dir (floor); container/WASM = hosted-deployment layer on the same interface
- [x] Flakiness measurement + auto-quarantine to advisory status (§3.7) — same-input flip tracking, auto-quarantine ≥30% flip rate, `lat verifier stats/quarantine/release`
- [x] Incremental verification (input-set intersection — §3.4.1) — verifiers declare `inputs` globs; unchanged input set = cache hit, no re-run
- [x] Batched speculative verification with bisect-on-red — `lat batch`: one gate run for N proposals, O(log N) bisect isolates offenders, green subset lands
- [x] Evidence cache keyed on (verifier, input-set hash) — `.lat/evidence_cache.json`; `lat verify` bypasses (feeding flakiness stats)
- [x] Capability-guarded session traces with retention policies (§3.3.3) — traces stored beside the graph; reads require `trace:read` capability; `lat trace gc` applies policy retention
- [x] Rate/anomaly signals on the event stream (compromised-agent detection) — `lat anomalies` (land-rate bursts, redaction bursts per session)

## Phase 5 — Human view + knowledge layer ✅ **COMPLETE** (64/64 tests green; see `crates/lattice-core/tests/phase5.rs` + `crates/lat/tests/cli.rs::serve_renders_the_human_view`)
- [x] Web UI: changes rendered as commits with prose + unified diffs — `lat serve` (`crates/lat/src/serve.rs` + `crates/lat/assets/`), changes list + commit pages with prose, provenance, evidence, typed ops, colored diffs
- [x] Web UI: proposals as PR-like pages — status/claims/notes/diff-vs-base, land-through-gate + override-review + reject controls (`proposal::reject` added)
- [x] Web UI: divergence review, override + governance controls — both sides' intents, hidden-conflict warnings, in-browser conflict editing landing through `finish_resolution`; governance = policy/trust/advisory views + review override
- [x] Client-side structural diff rendering (Rust merge engine via WASM) — `crates/lattice-diff-wasm` (LCS over stored-CST child hashes, unchanged subtrees pass by identity), fed by `/api/cst` (`cst.rs::export_json`, no client re-parsing); built artifacts committed at `crates/lat/assets/wasm/`
- [x] Repo knowledge layer: versioned, queryable project facts (§4.3) — `knowledge.rs`, facts live in `lattice-knowledge.json` IN the tree (full history, `as_of` reads); `lat know set/retract/list/show`
- [x] Policy-gated knowledge-layer writes with per-fact provenance (§3.8) — `policy.knowledge` rules (require_review / min_trust) enforced on every write path; runtime-injected per-fact provenance; first-class retraction with reason
- [x] Built-in semantic search index, incrementally updated per change (§4.2) — `search.rs`: pluggable `Embedder` trait, fastembed (BGE-small, local ONNX) behind `fastembed-model` feature (on in CLI), per-symbol units re-embedded only when their content hash changes; `lat search`
- [x] Advisory verifiers: non-blocking drift metrics feeding trust + review routing (§4.13) — `advisory.rs`: JSON verifiers report `metrics`, trends/worsening queries, `advisory_regressions` trust penalty, `lat advisory [--worsening]`

## Phase 6 — Scale & ecosystem ✅ **COMPLETE** (local-first realizations; OS-native VFS drivers + network federation transport are deployment adapters over the shipped interfaces. See `crates/lattice-core/tests/phase6.rs` + `crates/lat/tests/cli.rs::phase6_cli_surface`)
- [x] Language coverage expansion (reference tracking beyond Rust/TS) — Python + JavaScript grammars (`tree-sitter-python`/`-javascript` 0.25) wired through `cst.rs` (versioned identity, round-trip vetting), `parsers.rs` (defined/referenced names, hidden conflicts, commutative parents), and thereby outline/def/refs/search
- [x] Tier 1 virtual FS backends (ProjFS/FUSE/NFS-loopback) as opt-in — `workspace.rs::probe_tiers` capability ladder (§3.6.1): OS support probe (ProjFS dll / /dev/fuse / NFS) + `vfs_opt_in` config + `VfsBackend` adapter trait; portable tiers 2/3 remain the fallback, manifest stays sole source of truth; native drivers = deployment adapters (per §3.6.1: 10–30k-line opt-in for monorepo deployments); `lat ws tiers`
- [x] Read-set capture through materialized files (tier 1 extension of §4.11) — `Workspace::materialize` records `file:{path}` reads as-of the workspace base (`readset.rs::record_file_reads`); the existing invalidation machinery (notify + stale-land refusal) now covers reads that bypass the query API
- [x] Federation between stores with explicit trust boundaries — `federation.rs`: named remotes with declared boundaries (`trusted` | `gated` = local gate re-verifies even fast-forwards | `review` = incoming heads park as proposals, never auto-land); no ambient push (unknown pushers default to gated); `lat fed add/list/rm/pull/push`
- [x] Large-monorepo performance work — repo-level persistent stat cache (`snapshot.rs::snapshot_dir_cached`, `.lat/statcache.json`) behind `status`/`land`: measured cold 31.5s → warm **52ms** over 1500 files (stat-only, 0 re-hashes; 3 touched files = exactly 3 re-hashes); workspace create 13ms at that size
- [x] IDE integrations for humans — VS Code bridge grew the read side: outline / def / refs at cursor, semantic search, project knowledge, open-human-view (`lat serve` + browser); still a manually-exercised scaffold, not CI-covered
- [x] Cross-store atomic changes: multi-store proposals, two-phase land (§4.12) — `atomic.rs::atomic_land`: phase 1 prepares every store (merge + gate + policy, zero log writes; `proposal::prepare_land`), phase 2 commits with HEAD-moved guard (`commit_prepared`) + per-store crash journal; one red store aborts the whole transaction; `lat atomic <store:proposal>...`

## Non-code / standing
- [ ] Trademark review + secure name: crates.io, GitHub org, domain — **USER ACTION** (needs a lawyer for clearance + your accounts to register). Name decided (**Lattice**, see risk #8); availability/clearance and registration are yours to do.
- [x] Claim taxonomy design ("green" must mean something — risk #4) — `crates/lattice-core/src/claims.rs`: `verifier:`/`metric:` checkable classes + free text; failed checkable claims block land always (even override), unverifiable blocked under `require_checkable_claims` policy; enforced in both land paths; RESEARCH §3.11
- [x] Intent record schema (tight enough to be useful, loose enough to be honest — risk #5) — schema kept loose, quality verifier-linted: `claims.rs::lint_intent` attaches advisory `intent-lint` evidence at every land (noise goals / empty / no-checkable-claims), feeding trust + review routing; RESEARCH §3.11
- [x] Standing red-team practice against the gate (risk #9) — `SECURITY-REDTEAM.md` attack catalog (A1–A9) + `crates/lattice-core/tests/redteam.rs` (9 adversarial tests, CI-enforced): policy weakening, self-dealing, false claims, capability escalation, flakiness gaming, knowledge poisoning, evidence-cache reuse; local-trust boundaries documented

---

# Phase 8 — Security & performance hardening — **COMPLETE**

Findings from a full read-only audit of the Rust workspace; every line recorded a *verified* defect
with a real line number. Severity is judged against the **stated** threat model: sync/federation
input is untrusted, local disk is not.

**Outcome: all 15 security findings and all 10 performance findings are fixed and regression-tested.**
Nothing is deferred. Three findings (SEC-7, PERF-8, PERF-10) were initially closed as partial with a
written rationale; all three were subsequently completed, and in two of them the original deferral
reasoning turned out to be wrong — see those lines for what changed. **SEC-15 was not found by the
audit at all** — it surfaced during final verification, as a lost-update race that the audit's
read-only pass missed and that an earlier session misdiagnosed. It is the most serious finding here:
silent loss of a landed change.

Every fix landed with an exploit test that *fails against the pre-fix code*, so the checkbox is
evidence rather than assertion. Three standing suites hold the line in CI:

| Suite | What it holds |
|---|---|
| `crates/lattice-core/tests/audit_security.rs` (17 tests) | Core exploits: traversal, id injection, secret permissions, MAC timing, device names, tree depth |
| `crates/lat/tests/audit_security.rs` | Daemon DoS: oversized pre-auth input, connection flood, idle-connection timeout; SEC-7 cookie exchange |
| `crates/lattice-core/tests/audit_perf.rs` | Work-unit budgets (parses / materializations / log scans / symbol loads) |
| `crates/lattice-core/tests/audit_perf_parallel.rs` | Parallel cold ingest produces the same tree hash as the sequential path |
| `crates/lattice-core/src/metrics.rs` | Process-global counters the perf harness asserts against |

The new attacks are catalogued as **A10–A14** in `SECURITY-REDTEAM.md`, per the playbook's own rule
that an attack lands with its test in the same change.

## Before / after evidence

### Security — exploit tests against pre-fix code

All 17 core exploit tests plus the daemon DoS tests were written **first** and confirmed to succeed
against the unfixed code; they now all fail to exploit.

```
BEFORE (pre-fix code):  10/16 core exploits succeeded — traversal wrote outside the tree,
                        a crafted id resolved outside the object store, `fanout()` aborted the
                        process, cap_secret was world-readable, MAC compare short-circuited.
AFTER  (this phase):    test result: ok. 17 passed; 0 failed
```

SEC-7 was re-measured the same way after it was completed, by disabling the exchange and the
cookie reader and re-running its three tests against the otherwise-fixed binary:

```
BEFORE (exchange + cookie reader off):  test result: FAILED. 1 passed; 2 failed
AFTER  (both in place):                 test result: ok.     3 passed; 0 failed
```

The one test that passes in both directions is `sec7_invalid_query_token_is_not_exchanged` — a
negative control asserting a *bad* token is never exchanged for a cookie. It is supposed to hold
before and after; a control that changed with the fix would mean the fix was doing something else.

### Performance — measured work units, one-file edit in a 400-file repo

Counters, not wall-clock: redundant parses, re-materializations and whole-log rescans are what the
findings are about, and counters are stable across machines and CI load.

| Operation | Metric | Before | After | Budget | Finding |
|---|---|---:|---:|---:|---|
| `status()` | tree-sitter parses | 400 | **1** | 4 | PERF-3 |
| `status()` | file materializations | 800 | **2** | 8 | PERF-7 |
| `land()` | tree-sitter parses | 400 | **1** | 4 | PERF-3 |
| `land()` | file materializations | 800 | **2** | 8 | PERF-7 |
| 20× `emit()` | whole-log rescans | 20 | **0** | 0 | PERF-4 |
| `update_index()` | file materializations | ~160,000 (C×F) | **400** | 800 | PERF-1 |
| `stale_reads()` | symbol-table loads | per (read × change) | **1** | 1 | PERF-5 |
| `refs(sym)` | tree-sitter parses | 401 | **2** | 4 | PERF-8 |
| `def(sym)` | tree-sitter parses | 401 | **2** | 4 | PERF-8 |

Two findings are wall-clock rather than counter measurements, because what changed is elapsed time,
not work units — both are reported for context and neither is gated on in CI:

| Operation | Before | After | Finding |
|---|---:|---:|---|
| cold ingest, 400 files | 8988ms | **4742ms** (1.9×) | PERF-10 |
| cold ingest, 400 files (re-run) | 8782ms | **5035ms** (1.7×) | PERF-10 |
| `refs(sym)`, 400 tiny files | 1070ms | 1052ms | PERF-8 |

The two PERF-10 rows are the same test on the same machine on different days; the speedup moves
between 1.7× and 1.9× with ambient load. That variance is exactly why
`audit_perf_parallel.rs` asserts the parallel and sequential **tree hashes are equal** rather than
asserting any speedup threshold — the equality is deterministic, the ratio is not.

That PERF-8 wall-clock row is the honest one: it removes 399 parses but barely moves the clock on this
corpus, because the files are two lines each and the remaining second is `resolve_state`'s
materialization. The parse saving scales with file size; the harness corpus is deliberately wide and
shallow, which is the worst case for showing it. The counter is the real evidence, the clock is not.

`status()`/`land()` drop from **O(repo) to O(changed)** — a 400× reduction in parses and 400× in
materializations for a one-file edit, and the ratio grows linearly with repo size. `emit()` goes
from O(events) per call (O(n²) over the log's life) to O(1) via a `events.seq` sidecar.
`update_index()` goes from C×F full-repo materializations to a single pass.

### Verification

```
cargo clippy --workspace --all-targets -- -D warnings   → clean (exit 0)
cargo test --workspace --no-fail-fast                   → 156 passed, 0 failed (29 binaries)
```

One caveat worth carrying forward: an earlier full-suite run failed
`hardening::concurrent_lands_never_lose_a_change` once, and that failure was **wrongly** attributed
to the `recorded_ms` defect noted under PERF-10 and closed as "correct on the argument" without a
reproduction. A later full-suite run reproduced it (`155 passed; 1 failed`), and the real cause was a
genuine lost-update race in `land()` — now recorded and fixed as **SEC-15**. The technique that
finally reproduced it was running the single test in a tight loop as its own process, rather than
through the shared suite:

```
CONTROL (snapshot outside lock)   40 iterations → 2 failed
FIXED   (lock before snapshot)    40 iterations → 0 failed
FIXED   (lock before snapshot)   120 iterations → 0 failed
```

Standing lesson: a concurrency failure without a reproduction is an open bug, not a flake.

### Before/after evidence

Each fix site was put behind a temporary `LAT_AB_UNFIX` switch so both arms ran from **one compiled
binary** — same code, same machine, same corpus, only the fix toggled. The instrumentation was
removed afterwards and the numbers below were re-confirmed against the clean tree.

**Security — `lattice-core/tests/audit_security.rs`, the exploit suite itself:**

```
AFTER  (fixes on)    17 / 17 passed
BEFORE (fixes off)   11 / 16 FAILED — every exploit lands:
                       SEC-1  traversal accepted   (x6: `..`, nested, absolute, UNC,
                                                    backslash, ADS, trailing dot)
                       SEC-2  short-hash fanout    → panic
                       SEC-2  hostile id           → deserializes
                       SEC-3  cap_secret / token   → not owner-only
                       SEC-12 `CON`/`NUL`/`LPT1`   → trace file resolves to a device
SEC-9  run separately: BEFORE = stack overflow, process abort (exit 101); AFTER = clean error
```

**SEC-15 — deterministic lost-update reproduction** (one lander delayed inside the critical
section so the interleaving is forced rather than hoped for):

```
BEFORE (snapshot outside lock)   5 / 5 runs LOST a peer's landed change
       failure: LOST src/fast.rs; HEAD = ["src/lib.rs", "src/slow.rs"]
AFTER  (lock before snapshot)    0 / 5 runs lost a change
```

The failure message is the point: `src/fast.rs` was landed and acknowledged, then silently erased
from HEAD by a peer committing a stale tree. Nothing in the change graph looks wrong afterwards.

**Performance — `lattice-core/tests/audit_perf.rs`, 400 files, one file edited:**

| Finding | Metric | BEFORE | AFTER |
|---|---|---|---|
| PERF-3 | `status()` parses | 401 | **1** |
| PERF-7 | `status()` materializes | 802 | **2** |
| — | `status()` wall clock | 2485 ms | **89 ms** |
| PERF-3 | `land()` parses | 401 | **1** |
| PERF-7 | `land()` materializes | 802 | **2** |
| — | `land()` wall clock | 2382 ms | **128 ms** |
| PERF-4 | 20× `emit()` log scans | 20 | **0** |
| PERF-8 | `refs("f0_0")` parses | 401 | **2** |
| PERF-8 | `def("f0_0")` parses | 401 | **2** |

Read the parse/materialize columns rather than the milliseconds: counters are the actual finding
(work proportional to repo size instead of to the edit) and are stable across machines, whereas
wall clock is a debug build on one laptop. The 400× ratios are an artifact of this corpus size —
the real claim is that the cost stopped scaling with the repo, so the ratio grows with the repo.

PERF-1 is reported separately because its unfixed arm **does not terminate** in a usable time: with
`update_index` re-deriving whole-repo state per indexed file, the 400-file corpus was still running
after ~10 minutes of CPU and was killed, against **1226 ms** fixed. That is a lower bound, not a
measurement, and it is recorded as such.

Correctness was pinned alongside speed, since a narrowing bug would show up as a *better* number:
the cross-file reference in `crates/caller.rs` still resolves, `def("f0_0")` still finds exactly one
definition at the right path, and a symbol that exists nowhere still reports no definition.


## Security — Critical / High

- [x] **SEC-1. Path traversal (zip-slip) from tree entry names → arbitrary file write → RCE** — **Critical**. Root cause `snapshot.rs:205` (`flatten_tree` does `format!("{prefix}/{}", entry.name)` with no validation); sinks `gate.rs:186`, `workspace.rs:182`, `gitio.rs:134`, `repo.rs:434`, `repo.rs:463`. A hostile store publishes a `TreeEntry.name` of `../../../../evil` — or on Windows an absolute path, since `Path::join` with an absolute path *discards the base*. `sync::copy_missing_objects` copies objects verbatim (content-addressed, so no validation), then materialize/export/sync_workdir writes attacker bytes anywhere. **Escalates to RCE**: `repo.rs:463` writes into the real working dir, traversal reaches `.lat/config.json`, and verifier command lines from that config are executed via `sh -c`/`cmd /C` in `gate.rs:224-250`. **The `Gated` boundary does not protect against this** — verified ordering at `federation.rs:115-120` is copy → flatten → `run_gate`, and `run_gate`→`sync_gate_tree` writes to `dir.join(path)` at `gate.rs:186` *before any verdict exists*. `gate.rs:181` does call `pathcase::ensure_writable`, but that is a case-collision guard, not containment — which is likely how this was missed. **Fix:** one `safe_rel()` rejecting absolute/`..`/UNC/drive-relative/ADS/reserved-device/trailing-dot paths, enforced in `build_tree`+`flatten_tree` so an unvalidated path cannot exist in a `FileMap`, plus a `canonicalize` containment re-check at all five sinks. Move path validation ahead of `sync_gate_tree`. **1–2 days.**
- [x] **SEC-2. `Hash` is an unvalidated `String` → object-store traversal + reachable panic** — **High**. `hash.rs:9` is `#[serde(transparent)]` over a raw `String` with no validation; `repo.rs:111`/`repo.rs:123` build one straight from `.lat/HEAD` and `.lat/log` text, and `sync.rs:90-95` copies those lines verbatim from a remote. `store.rs:30` then does `root.join(fan).join(rest)`, and `Store::redact` **overwrites whatever that resolves to**. Separately a trivial DoS: `hash.rs:19` `fanout()` calls `split_at(2)`, which panics on a <2-byte hash *and* on a non-UTF-8-char-boundary at index 2 — one bad log line aborts the process. (`short()` at `hash.rs:24` is length-guarded via `12.min(len)` but still panics on a char boundary.) **Fix:** validate on construction and deserialization — exactly 64 lowercase hex chars — and make `fanout()` return `Result`. **4–6 hours.**
- [x] **SEC-3. `.lat/cap_secret` written with default permissions** — **High**, best effort-to-risk ratio in this list. `capability.rs:37` does a bare `fs::write` with no `restrict()` call, unlike `authtoken.rs:41` which chmods the sibling secret to 0600. Any other local user reads it and mints a capability with scope `*` and unlimited expiry — a **complete bypass of the A4 capability-escalation defense**, without touching the delegation logic the standing test exercises. Also a TOCTOU at `capability.rs:33`: two processes can both take the `!exists()` branch, and the loser's write silently invalidates every capability the winner minted. **Fix:** call the same `restrict()` helper, and create with `OpenOptions::create_new(true)`. **1 hour.**
- [x] **SEC-4. Daemon: unbounded pre-auth `read_line` → memory-exhaustion DoS** — **High**. `daemon.rs:132` does `reader.read_line(&mut line)` with no cap, and authentication does not happen until `daemon.rs:134` — so the read completes *before* any token check. A local process connects to the loopback port and streams bytes with no newline until the daemon OOMs. **Fix:** `reader.take(N)` with a sane cap (64 KB) before `read_line`. **1 hour.**
- [x] **SEC-5. Daemon: unbounded pre-auth thread spawn + no socket timeouts** — **High** in combination with SEC-4. `daemon.rs:106` spawns an OS thread per accepted connection with no limit or backpressure, and there is **no `set_read_timeout`/`set_write_timeout` anywhere in `crates/lat/src`** (verified by grep). A connection that opens and never sends pins a thread forever, so N idle connections cost N threads — textbook slowloris, entirely pre-auth. **Fix:** bounded worker pool or a connection semaphore, plus read/write timeouts on every accepted socket. **4–6 hours.**

## Security — Medium / Low

- [x] **SEC-6. Empty `Host` header bypasses the DNS-rebinding guard** — **Medium**. `serve.rs:70` reads `if !host.is_empty() && !host_is_local(&host)`, so an *absent or empty* `Host` skips the check entirely. Browsers always send `Host` (so the browser rebinding path this was written to close stays closed), but any non-browser local client bypasses the origin guard. **Fix:** treat a missing `Host` as untrusted and reject. **30 minutes.**
- [x] **SEC-7. Token accepted and advertised via query string** — **Medium**. `serve.rs:47-55` accepted `?token=`, and `serve.rs:482` prints the full URL with the token embedded. Query-string secrets leak through browser history, shell history, and the `Referer` header on any outbound link. Chains with SEC-8: the token is what protects the state-changing POSTs (`/api/proposal/{id}/land`, `/reject`, `/divergence/{id}/resolve`). **Fixed, both halves.** (1) Every response carries `Referrer-Policy: no-referrer`, closing the vector that leaks the token *off the machine*. (2) A GET page load carrying a valid `?token=` is now answered with `303` to the same path with the token stripped, plus `Set-Cookie: lat_token=…; Path=/; HttpOnly; SameSite=Strict`; `presented_token` resolves Authorization → cookie → query, so the browser authenticates from the cookie and the token never appears in the address bar, history, or a bookmark. `HttpOnly` also puts it out of reach of any script on the page, which the previous `sessionStorage` approach could not do. The bearer-header path is untouched, so CLI clients are unaffected. **Deliberate residual:** `?token=` is still *accepted* — it is how the launch URL bootstraps, and rejecting it would break the printed link. The exposure window is now one redirect rather than the whole session. The token still reaches the shell that printed it; that is inherent to handing a URL to a human and is in-scope for the "local disk is trusted" model.
- [x] **SEC-8. `restrict()` is a silent no-op on Windows** — **Medium**, and this is the primary dev platform. `authtoken.rs:28-31` compiles to `Ok(())` on non-Unix, so `.lat/token` inherits directory ACLs and is readable by any local user. The Unix path is protected; Windows is not, and the module doc's "readable only by the repository owner" is therefore false on Windows. Same gap will apply to SEC-3's fix. **Fix:** set an explicit owner-only DACL on Windows. **4–6 hours.**
- [x] **SEC-9. Unbounded recursion + no deserialization caps on untrusted objects** — **Medium**. `snapshot.rs:203` (`flatten_tree`'s inner `walk`) recurses once per tree level with no depth limit — a deeply nested tree from a remote blows the stack, which is an unrecoverable abort, not a catchable error. `store.rs:51` deserializes object JSON with no size or depth cap. Both are reached via `copy_missing_objects`, i.e. before any gate or policy check. **Fix:** depth counter bailing past ~256, and a byte cap before `from_slice`. **3–4 hours.**
- [x] **SEC-10. Capability MAC compared in non-constant time** — **Medium**. `capability.rs:91` uses `sign(repo, &cap)? != cap.sig`, a short-circuiting `String` compare, while `authtoken.rs:60` already implements a constant-time XOR-accumulate compare for exactly this reason. Largely theoretical locally; becomes real if capability checks are ever exposed over the hosted transport the module doc anticipates. (The `blake3(secret || payload)` construction itself is **fine** — BLAKE3 is not length-extendable — though `blake3::keyed_hash` would be cleaner.) **Fix:** reuse the constant-time helper. **30 minutes.**
- [x] **SEC-11. HTTP 500 leaks internal error chains** — **Low**. `serve.rs:91` returns `format!("{:#}", self.0)` to the client, exposing absolute filesystem paths and internal state. **Fix:** log the chain, return a generic message. **1 hour.**
- [x] **SEC-12. Windows reserved device names unfiltered in trace filenames** — **Low**. `capability.rs:118`/`:143` sanitize the session label with `.replace(['/', '\\', ':'], "_")` — which correctly kills traversal and ADS — but `CON`/`NUL`/`LPT1` still yield `CON.jsonl`, and Win32 resolves reserved names regardless of extension, so the append opens a device. Only reachable via the documented-spoofable `LAT_SESSION`, and impact is a confusing local failure. **Fix:** allowlist `[A-Za-z0-9._-]` and reject bare reserved names. **1 hour.**
- [x] **SEC-13. `host_is_local` accepts `0.0.0.0`** — **Low**. `serve.rs:34` treats `0.0.0.0` as a local host name. Harmless today because the listener binds `127.0.0.1` (`serve.rs:481`), but it is a wrong allowlist entry that becomes load-bearing the moment the bind address is made configurable. **Fix:** drop it. **5 minutes.**
- [x] **SEC-14. Two-phase land has no crash recovery** — **Low** (durability, not security). `atomic.rs:88-97` commits stores sequentially; a crash between them leaves store 1 landed and store 2 not. `pending_journal` (`atomic.rs:100`) makes this detectable — the module doc is honest about that — but no rollback or replay routine exists. *Verified not a bug:* the lock and HEAD-moved guard are correct — `commit_prepared` re-reads HEAD and compares against `head_at_prepare` **inside** the second lock scope (`proposal.rs:191-199`), so a racing land is refused. **Fix:** a recovery command that reads the journal and replays or reports. **1 day.**

## Performance — High

- [x] **PERF-1. `search::extract_units` re-materializes the whole repo once per indexed file** — **High**. `search.rs:101` → `query.rs:86` → `query.rs:44`: `outline()` calls `resolve_state()`, which does `flatten_tree` + `text_contents` over the **entire** tree, rebuilding each file from CST nodes via recursive `store.get` (one file read + JSON parse *per node*). `update_index` calls it once per changed file, so C changed files in an F-file repo costs C×F full materializations — ~150,000 at 1500 files / 100 changed. Bites immediately; even one changed file pays a full-repo pass. **Fix:** add `outline_from_text(text, lang)` and pass the text `update_index` already holds at `search.rs:153`. **2–3 hours.**
- [x] **PERF-2. `symbols::reconcile` is O(N²) in symbol count, on every `status` and `land`** — **High**, cheapest big win. `symbols.rs:77` uses `matched_ids: Vec<String>` with `.contains()`, and the unconditional deletion sweep at `symbols.rs:171-172` evaluates it for every live symbol with no short-circuit; the primary match loop at `:81` is O(decls × symbols) on top. ~25M UUID string comparisons at 5k symbols (0.1–0.3s), ~400M at 20k (2–5s), ~2.5G at 50k (30s+). Paid on every `status`/`land` via `repo.rs:177`/`repo.rs:349`. **Fix:** `HashSet` for `matched_ids`, and pre-index symbols into a `HashMap<(path,name,kind), idx>`. **3–4 hours.**
- [x] **PERF-3. `diff_to_ops` re-parses every file in the repo, not just changed ones** — **High**, largest single win but riskiest. `snapshot.rs:241-245` computes a `changed` set and then **never uses it** — `snapshot.rs:248` loops over all of `new_texts`, running tree-sitter across the whole repo for a one-file edit. `extract_decls` also builds a fresh `tree_sitter::Parser` and re-sets the language on every call (`symbols.rs:186-200`). ~0.3–1s wasted per command at 1500 files, 3–8s at 10k. This is exactly the redundant-parse class `parsers::parse_count()` + `lattice-merge/tests/perf.rs` guard — **`lattice-core` has no equivalent guard**. **Fix:** extract only paths in `changed`, reuse existing decls otherwise, hold the `Parser` in a thread-local. **Care needed:** `reconcile`'s delete detection keys off `extracted.contains_key(&sym.path)` (`symbols.rs:172`), so the map must still list every path. **1–2 days; do it after PERF-2.**
- [x] **PERF-4. `events::emit` parses the entire event log to pick the next sequence number** — **High**. `events.rs:33` does `read_events(repo, None)?.last()` — O(events) per emit, so O(n²) over the log's life. ~30–60ms per emit at 10k events (~2 MB JSONL). Much worse in `readset.rs:189-210` (`notify_invalidation` emits **one event per invalidated read**, each re-parsing the whole log) and in `detect_anomalies`. Bites at ~5–10k events, i.e. months of agent use — or a single land that invalidates many reads. **Fix:** persist `next_seq` in a sidecar, or seek to the tail and parse only the last line. **2–4 hours.**
- [x] **PERF-5. `readset::stale_reads` reloads `symbols.json` and re-flattens trees per (read × change) pair** — **High**. `readset.rs:139-160`, costs at `:102` (`repo.symbols()`) and `:119-137` (`file_touched`). On the land path via `enforce_fresh_reads` (`main.rs:704`, `:953`, `:1078`, `:1593`). For each read it walks every change after `as_of`; each pair re-reads and re-parses **all of `symbols.json`**, and `file:` keys additionally do two full `flatten_tree` walks plus `log_ids()`. 50 reads × 500 changes × 5k symbols → tens of seconds. Degrades exactly when concurrency is highest, which is the feature's own use case. **Fix:** hoist `repo.symbols()` and `log_ids()` out of both loops; memoize `flatten_tree` per change id. **3–5 hours.**
- [x] **PERF-6. `diff_to_ops` substring-scans every live symbol name against every changed file** — **High**. `snapshot.rs:308-311`: `live_names.iter().filter(|n| old.contains(n) || new.contains(n))` is O(changed_files × live_symbols × file_bytes) — ~10^10 byte-steps at 5k symbols and 50 changed 20 KB files. Only reached for files with no decl-level events, which means **every non-Rust/TS file**, since `extract_decls` handles only those two grammars (`symbols.rs:189-193`) — so Python/JS/TSX repos hit it on nearly every file. **Fix:** tokenize each changed file once into a `HashSet<&str>` and intersect. **3–4 hours.**

## Performance — Medium / Low

- [x] **PERF-7. Whole-repo text materialization on every `status`/`land`** — **Medium** severity but **best value per hour; do this first**. `snapshot.rs:222` (`text_contents`) is called at `repo.rs:150`, `repo.rs:160`, `repo.rs:347`: `status()` materializes the full HEAD tree *and* the full new tree into two `BTreeMap<String,String>` — two complete copies of the repo in RAM, each file rebuilt node-by-node through recursive `store.get`. ~80 MB of strings at 10k files, plus per-node overhead. **This, not the stat cache, is the dominant cost of a warm `status`.** **Fix:** materialize only paths that differ — both maps are already in hand and hash-compared at `repo.rs:161-170`. Also shrinks the inputs to PERF-3 and PERF-6. **4–6 hours.**
- [x] **PERF-8. `query::definition`/`references` parse every file per call** — **Medium**. `query.rs:122-147` and `:149-181` full-scanned with no symbol index; each call first pays `resolve_state`'s whole-repo materialization, and `references` builds an explicit `Vec` stack over every node of every tree (`:167-172`). ~3–8s per `lat def`/`lat refs` at 10k files. These are interactive agent-facing commands, so the latency is felt directly. **Fixed, but not the way the audit proposed.** Narrowing via `symbols.json` was rejected: it changes result semantics on a table miss, so a stale table would silently return fewer hits. Instead a `may_contain(text, symbol)` substring precondition gates the parse. This is **provably equivalent**, not a heuristic: both `definition` and `references` only ever match a node whose source bytes are exactly `symbol`, and a node's bytes are a substring of the file's bytes, so a file that does not contain the substring cannot produce a hit. No index, no staleness, no fallback needed. **Measured, 400-file repo:** `refs` drops **401 parses → 2**, `def` **401 → 2**. **Honest caveat:** on this corpus wall-clock barely moves (1070ms → 1052ms) because the files are two lines each, so the residual cost is `resolve_state`'s materialization, not the parses. The parse saving scales with file *size* while the materialization is already bounded by PERF-1/PERF-7, so the win is real on realistic files and invisible on this synthetic one. Budget of 4 parses enforced in `tests/audit_perf.rs`; a cross-file reference fixture asserts the narrowing drops no hits.
- [x] **PERF-9. `readset::record` rewrites the whole pretty-printed read-set on every query-API read — and does it non-atomically** — **Medium**. `readset.rs:37-38` + `:48-64`: every `outline`/`def`/`refs` loads, parses, mutates, re-serializes with `to_vec_pretty` and writes; nothing ever prunes, so it grows unboundedly (1.5 MB parse + 1.5 MB write per read at 10k entries). **Correctness, not just perf:** `readset.rs:38` is a bare `std::fs::write`, unlike the atomic writes used for drift and statcache — a crash mid-write truncates *the structure that gates landing*. **Fix:** `fsutil::write_atomic` + non-pretty `to_vec`, and prune entries older than N days on load. **2–3 hours.**
- [x] **PERF-10. Cold snapshot is strictly sequential** — **Low**. `snapshot.rs:132-160` walked, read and hashed one file at a time; `ingest_file` (tree-sitter parse + per-node `store.put`) is CPU-bound and embarrassingly parallel. 31.5s cold at 1500 files. Only hit on first clone, `gitio` bulk import, or after a cache wipe — the warm path is already stat-only. **Fixed without a new dependency.** The audit assumed this needed `rayon`; it does not. `snapshot_dir_cached` now collects the pending files first and hands them to `ingest_all`, which fans out over `std::thread::scope` above a 32-file threshold, sized by `available_parallelism()`. **`Store::put` needed no changes to be contention-safe** — it was already idempotent and writes through `fsutil::write_new_atomic`, whose losing-the-race path is *success* precisely because the filename is derived from the content. Results are collected back in input order, so the tree hash stays deterministic. **Measured, 400 files cold:** **8988ms → 4742ms** (1.9× on this machine), tree hash byte-identical to the sequential path. Held by `tests/audit_perf_parallel.rs`, which asserts the two hashes match rather than asserting a speedup — the ratio is machine-dependent, the equality is not. Kept in its own test binary because the shared harness asserts against process-global counters that a parallel ingest would perturb. **One defect found and fixed during this work, worth recording because the audit did not predict it:** batching the ingest also batched the stat cache's `recorded_ms` timestamp, which was being sampled once after the whole batch instead of per file. `recorded_ms` sets the width of the window in which a same-clock-tick edit is silently accepted as clean, so this inflated it from microseconds to the batch duration — a file edited mid-batch would pass `mtime_ms < recorded_ms` on the next snapshot and reuse the stale hash. `ingest_pending` now samples its own timestamp immediately *before* the read, which is strictly conservative: a write racing the read gets `mtime >= recorded_ms`, the guard refuses, and the file is re-read. See `statcache-racy-clean` in memory for why this clause exists at all.

## Audit hygiene — corrections and coverage gaps this surfaced

- [x] **Qualify the "cold 31.5s → warm 52ms" figure wherever it is quoted.** Verified at `crates/lattice-core/tests/phase6.rs:188-197`: the benchmark times `snapshot_dir_cached` **in isolation**. The `repo.land()` at `phase6.rs:216` is asserted to succeed but **never timed**. PERF-3, PERF-6 and PERF-7 all sit in that untimed remainder, so the number describes the stat cache, not end-to-end `status`/`land`. **Fixed:** `tests/audit_perf.rs` now times end-to-end `status()` and `land()` on a 400-file repo and prints the wall-clock alongside the work-unit counters, so the untimed remainder is covered. The assertions are on the counters, not the clock — wall-clock is reported for context but never gated on, because it is not stable across machines or CI load. The three findings that lived in that remainder are now bounded by budget, which is the stronger guarantee.
- [x] **No `lattice-core` equivalent of the `parse_count()` regression guard.** `lattice-merge` cannot regress on redundant parsing because `tests/perf.rs` asserts against a counter; `lattice-core` has no such guard, which is how PERF-3 persisted. **Fixed:** `crates/lattice-core/src/metrics.rs` exposes process-global counters (decl parses, file materializations, event-log scans, symbol-table loads, tree flattens) and `tests/audit_perf.rs` asserts a budget on each. A regression in any of PERF-1/3/4/5/7 is now a red build.
- [x] **No DoS/limit tests for the daemon.** `crates/lat/tests/cli.rs:419` covers daemon *lifecycle* only — no oversized-input, no connection-flood, no idle-connection test. SEC-4 and SEC-5 would both have been caught by one. **Fixed:** `crates/lat/tests/audit_security.rs` adds all three — oversized pre-auth input is rejected and the daemon stays responsive, a connection flood does not wedge it, and idle connections are timed out rather than pinning a thread.
- [x] **Add the new attacks to `SECURITY-REDTEAM.md` as A10+ with standing tests.** SEC-1 (tree-entry traversal through the federation boundary) and SEC-3 (cap_secret readable → A4 bypass) are exactly the shape the catalog exists to hold, and the playbook's own rule is that a new attack lands with its test in the same change. **Fixed:** catalogued as **A10** (tree-entry traversal / zip-slip), **A11** (object-id injection), **A12** (secret theft via file permissions), **A13** (pre-auth daemon exhaustion) and **A14** (capability MAC timing oracle), each with its standing test named.

- [x] **SEC-15. Concurrent `land()` silently discards a peer's landed change (lost update)** — **High**, and it is a *data-loss* bug, not a theoretical one. Found during final verification, **not** by the original audit. `repo.rs::land` did `let new_files = self.snapshot_cached()?;` **outside** the repository lock and only took the lock further down in `land_impl`. That makes the whole land a non-atomic read-modify-write: agent A snapshots the tree before agent B's file exists, blocks on the lock, and then commits its stale `FileMap` on top of B's already-landed change — so B's file is *absent* from the new tree and is therefore recorded as a deletion. The change graph stays internally consistent (no duplicate log entries, HEAD is the last logged change), which is exactly why the existing structural assertions passed and the loss went unnoticed; only the `head_paths` membership assertion catches it. **Fix:** take the lock in `land()` *before* snapshotting, making snapshot→diff→commit one critical section. `RepoLock` is already documented as re-entrant per thread precisely so an outer entry point can do this, so `land_impl`'s own `self.lock()` degrades to a refcount bump and cannot deadlock. `status()` also snapshots outside the lock and was deliberately left alone — it is read-only, so a torn read costs an out-of-date report, never lost history. **Measured, matched control, 40 runs each of `hardening::concurrent_lands_never_lose_a_change`:** snapshot-outside-lock **2/40 failed**; lock-before-snapshot **0/40**, then **0/120** on a longer run. **Correction to the record:** an earlier pass attributed this same test's failure to the stat cache's batched `recorded_ms` (see PERF-10) and declared it "correct on the argument" without a reproduction. That was wrong. The `recorded_ms` change is still right on its own merits, but it was never the cause of this failure, and the honest lesson is that a flake with no reproduction should not have been closed.

### Checked and found clean (do not re-audit without a reason)

- **No `unsafe` anywhere in `lattice-core`** (zero hits crate-wide).
- **`lockfile.rs` semantics are sound**; the HEAD-moved guard is correctly re-checked *inside* the lock (`proposal.rs:191-199`).
- **`serve.rs` static assets are not traversable** — `serve_asset` (`serve.rs:435-449`) matches an exact allowlist and serves compile-time `include_bytes!`, so `/{name}` cannot escape.
- **`authtoken::matches` (`authtoken.rs:60`) is genuinely constant-time**, and tokens are 244 bits of CSPRNG (two v4 UUIDs).
- **The capability MAC construction is sound** — BLAKE3 is not length-extendable, so `blake3(secret || payload)` is not a length-extension risk.
- **`store.rs`/`object.rs`** — `put` is idempotent with an `exists()` short-circuit (`store.rs:37`); no redundant writes.
- **`lattice-merge` has no complexity findings** — every `.contains()` is against a small static array of node kinds, and `order.contains`/`position()` in `structural_merge.rs` operate on per-file decl lists of tens of entries. Already guarded by `tests/perf.rs`.
- **`merge_stack.rs`, `workspace.rs`, `knowledge.rs`, `policy.rs`** — the linear scans there are all over small bounded collections (generator configs, ambiguous-path lists, per-change evidence).
- **Whole-state JSON rewrites** — 10 sites do it; only `readset.rs:38` (PERF-9) and `symbols.rs:57` are on a per-operation hot path. `search.rs:82` rewrites the full embedding index per update: tolerable now, the one to watch as vectors dominate its size.
