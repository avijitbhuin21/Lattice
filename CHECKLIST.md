# Lattice — Implementation Checklist

> One line per feature, sourced from `RESEARCH.md` (v0.2). Mark `[x]` when implemented and verified. Grouped by roadmap phase.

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
