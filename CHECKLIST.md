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

## Phase 2 — Workspaces + merge stack
- [ ] O(1) copy-on-write workspaces (pointer + private overlay)
- [ ] Lazy materialization (tier 3 sparse copy floor)
- [ ] Manifest-based reconciliation (stat-cache algorithm, sole source of truth)
- [ ] Tier 2 CoW-clone backend (clonefile/reflink/Dev Drive)
- [ ] Optional change-journal watcher (hint layer only)
- [ ] Workspace garbage collection for abandoned overlays
- [ ] Merge layer 1: patch commutation over tree operations
- [ ] Merge layer 2: structural CST merge + reference tracking (hidden-conflict detection)
- [ ] Merge layer 3: verification gate against post-merge state
- [ ] Line-merge fast path with CST machinery only on residual conflicts
- [ ] Divergence as first-class, storable, syncable state
- [ ] Divergence resolution flow carrying both sides' intent records
- [ ] Resolutions-as-changes (same conflict never resolved twice)
- [ ] Retraction: first-class inverse of a landed change with structured reason (§3.4.2)
- [ ] Derived-file handling: never merge, re-run generator against merged sources (§3.4.3)
- [ ] Out-of-band shell command capture (every command is a transaction — §3.3.2)
- [ ] Lower-confidence tier for command-originated changes
- [ ] Transactional multi-file edit sessions (open → ops → verify → commit-or-rollback — §4.8)

## Phase 3 — Agent API
- [ ] Query engine: file/module outlines (signatures only)
- [ ] Query engine: single-symbol definition reads with context
- [ ] Query engine: callers/references as locations + excerpts
- [ ] Query engine: symbol-granular "what changed between states" summaries
- [ ] History query language over changes, symbols, intents, agents, tasks, evidence (§3.5)
- [ ] Regression query ("which change broke verifier X") as index lookup
- [ ] `why`: symbol-level intent-chain queries (blame successor)
- [ ] `as_of` time-travel reads on every query (§4.10)
- [ ] Structured edit API (typed operations in, no text diffing)
- [ ] Text→ops structural inference for human editor saves
- [ ] Event streams (filtered subscriptions, no polling/webhooks)
- [ ] Live presence signals (§4.9)
- [ ] Read-set tracking with mid-flight invalidation notifications (§4.11)
- [ ] Mandatory re-verification of claims depending on invalidated reads
- [ ] Human editor bridge: LSP/VS Code extension emitting typed ops (rename/move/extract)
- [ ] Benchmark: token spend + task success vs Git on identical agent tasks

## Phase 4 — Platform
- [ ] Hosted store + sync protocol (order-independent patch exchange)
- [ ] Linearizable land log with loser re-verification (§3.10)
- [ ] Capability-scoped, short-lived, downward-delegatable auth (§4.6)
- [ ] Proposals: change + machine-checkable claims, auto-land on green
- [ ] Verifiers as registered check functions with structured output schemas (§4.7)
- [ ] Evidence objects diffable across runs ("what's newly failing")
- [ ] Trust/track-record model per agent identity (§4.5)
- [ ] Trust-consuming land policies (auto-land above T, second verifier below, human review on sensitive paths)
- [ ] Tournament merges: fork N, verify all, land best by declared criteria (§4.4)
- [ ] Owner-defined required verifiers per path (CODEOWNERS successor — §3.8)
- [ ] Policy changes gated by the old policy
- [ ] Self-dealing detection (author-provided-evidence-only flag)
- [ ] Verifier sandboxing (container/WASM, no ambient credentials, scoped reads)
- [ ] Flakiness measurement + auto-quarantine to advisory status (§3.7)
- [ ] Incremental verification (input-set intersection — §3.4.1)
- [ ] Batched speculative verification with bisect-on-red
- [ ] Evidence cache keyed on (verifier, input-set hash)
- [ ] Capability-guarded session traces with retention policies (§3.3.3)
- [ ] Rate/anomaly signals on the event stream (compromised-agent detection)

## Phase 5 — Human view + knowledge layer
- [ ] Web UI: changes rendered as commits with prose + unified diffs
- [ ] Web UI: proposals as PR-like pages
- [ ] Web UI: divergence review, override + governance controls
- [ ] Client-side structural diff rendering (Rust merge engine via WASM)
- [ ] Repo knowledge layer: versioned, queryable project facts (§4.3)
- [ ] Policy-gated knowledge-layer writes with per-fact provenance (§3.8)
- [ ] Built-in semantic search index, incrementally updated per change (§4.2)
- [ ] Advisory verifiers: non-blocking drift metrics feeding trust + review routing (§4.13)

## Phase 6 — Scale & ecosystem
- [ ] Language coverage expansion (reference tracking beyond Rust/TS)
- [ ] Tier 1 virtual FS backends (ProjFS/FUSE/NFS-loopback) as opt-in
- [ ] Read-set capture through materialized files (tier 1 extension of §4.11)
- [ ] Federation between stores with explicit trust boundaries
- [ ] Large-monorepo performance work
- [ ] IDE integrations for humans
- [ ] Cross-store atomic changes: multi-store proposals, two-phase land (§4.12)

## Non-code / standing
- [ ] Trademark review + secure name: crates.io, GitHub org, domain
- [ ] Claim taxonomy design ("green" must mean something — risk #4)
- [ ] Intent record schema (tight enough to be useful, loose enough to be honest — risk #5)
- [ ] Standing red-team practice against the gate (risk #9)
