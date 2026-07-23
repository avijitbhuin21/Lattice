# Lattice — An Agent-First Version Control & Collaboration Platform
### Research Document / Whitepaper

> **Thesis:** Git stores *what* changed. Agents need a system that stores *what changed, why, by whom,
> with what evidence* — and makes all of it queryable. This document analyzes where Git/GitHub fail
> AI agents, proposes a replacement designed agent-first (with a human-readable view), and lays out
> a roadmap to build it.

---

## Table of Contents

1. [Part I — What Git/GitHub Do Today](#part-i--what-gitgithub-do-today)
2. [Part II — Where They Fail Agents](#part-ii--where-they-fail-agents)
3. [Part III — The Lattice Design](#part-iii--the-lattice-design)
4. [Part IV — The Agent Wishlist (Opinionated Additions)](#part-iv--the-agent-wishlist)
5. [Part V — Implementation Language](#part-v--implementation-language)
6. [Part VI — Roadmap](#part-vi--roadmap)
7. [Part VII — Prior Art](#part-vii--prior-art)
8. [Part VIII — Open Questions & Risks](#part-viii--open-questions--risks)

---

# Part I — What Git/GitHub Do Today

A quick inventory of the incumbent stack, because every one of these concepts either gets a
successor in Lattice or gets deliberately deleted.

## 1.1 Git (the VCS core)

| Concept | What it is | Design assumption baked in |
|---|---|---|
| **Blob / tree / commit** | Content-addressed snapshots of the whole project | Code is opaque bytes; a file is a list of lines |
| **Commit** | Snapshot + parent pointer(s) + author + free-text message | The "why" fits in a prose message written after the fact |
| **Branch** | A mutable named pointer to a commit | Parallelism is rare, long-lived, and human-scale (a handful of branches) |
| **Working directory** | One mutable checkout per clone | One human works on one thing at a time |
| **Staging area (index)** | A scratch space to compose the next commit | Humans need to hand-pick lines into a coherent commit |
| **Diff** | Computed line-by-line comparison between two snapshots | Intent can be *reconstructed* from text after it was thrown away |
| **Merge (3-way)** | Textual combination of two snapshots against a common ancestor | Overlapping lines = conflict; non-overlapping lines = safe |
| **Rebase / cherry-pick** | Replaying textual diffs onto new bases | History is a story humans curate by hand |
| **`git log` / `git blame` / `git bisect`** | History archaeology tools | Answering "why is this line here?" is a manual investigation |

## 1.2 GitHub (the platform layer)

| Concept | What it is | Design assumption baked in |
|---|---|---|
| **Repository hosting** | Central remote + access control | Collaboration happens through one blessed remote |
| **Pull Request** | A proposed diff + human conversation thread | Review = human eyeballs on a rendered diff, hours-to-days latency |
| **Code review** | Approval by humans reading text | Trust is established socially |
| **Issues / Projects** | Prose task tracking, loosely linked to code | The link between "task" and "change" is a `#123` string in a message |
| **Actions (CI/CD)** | Run checks on push/PR, emit logs + a red/green bit | The consumer of test output is a human scrolling logs |
| **Webhooks / REST / GraphQL API** | Machine access bolted onto human workflows | The API mirrors the human UI; agents scrape and poll |
| **Auth** | PATs, SSH keys, OAuth apps, fine-grained tokens | Sessions are long-lived and human-shaped; rate limits assume human request rates |

Both layers are excellent at what they were designed for: **coordinating sparse, slow, high-judgment
changes made by humans**. Every failure below is a direct consequence of that design center, not an
implementation bug.

---

# Part II — Where They Fail Agents

Written from the perspective of the actual end user of this system: a coding agent. Each failure is
tagged with the design decision that causes it and the Lattice answer that resolves it (detailed in
Part III).

## F1. Line-based diffs discard intent
**Symptom:** I perform a semantic operation — "rename `getUser` to `fetchUser` and update 12 call
sites" — and Git records 13 unrelated line-edits. The merge machinery, the review UI, and the
history all operate on that lossy projection.
**Root cause:** diffs are *reconstructed* from snapshots instead of *captured* at edit time.
**Consequence:** spurious merge conflicts, unreviewable diffs, unanswerable history questions.
**Lattice answer:** typed operations captured at write time (§3.3), CST-level storage (§3.2).

## F2. Merge conflicts are mostly false positives — and the real ones are invisible
**Symptom (false positives):** two agents add different functions to adjacent regions of a file →
textual conflict, though the changes are semantically independent.
**Symptom (false negatives — worse):** agent A renames a function; agent B adds a call to the old
name in a *different file*. Git merges cleanly. The build is broken. Nothing flagged it.
**Root cause:** "conflict" is defined as *overlapping lines*, which correlates only weakly with
*incompatible intent*.
**Consequence:** at agent velocity (hundreds of concurrent changes), both failure modes explode.
**Lattice answer:** three-layer merge stack — patch commutation, structural merge, verification gate
(§3.4).

## F3. History is write-only
**Symptom:** the questions I actually need answered are semantic: *"when did the retry behavior of
this endpoint change?"*, *"which change introduced this regression?"*, *"why does this guard clause
exist?"*. Git makes me answer them by binary-searching commits, grepping logs, and reading raw
diffs — burning enormous context on archaeology.
**Root cause:** history is an append-only chain of snapshots with no query model.
**Lattice answer:** history as a queryable database with symbol-level identity (§3.5).

## F4. Provenance is destroyed at commit time
**Symptom:** every change I make originates from a task, a conversation, a reasoning chain, and a
verification run ("tests passed after this edit"). Git compresses all of it into a 50-character
prose message. For agent-generated code, *the evidence that it works* and *the intent behind it*
matter more than the diff — and there is nowhere to put them.
**Root cause:** the commit object predates the existence of machine-generated changes.
**Lattice answer:** rich change objects with structured intent + verification evidence (§3.3).

## F5. One mutable working directory
**Symptom:** to explore 3 candidate approaches I juggle branches, stashes, and worktrees — all
heavyweight, all stateful, all easy to corrupt. Meanwhile 5 sibling agents need their own isolated
views of the same repo on the same machine.
**Root cause:** clone = full materialized checkout; one per directory.
**Lattice answer:** O(1) copy-on-write ephemeral workspaces with lazy materialization (§3.6).

## F6. The platform speaks human, not agent
**Symptom:** PR review latency is measured in hours-to-days; CI feedback arrives as 10,000 lines of
raw log; APIs mirror web pages; webhooks require me to run a server; rate limits assume human
request rates; auth is long-lived token ceremony.
**Root cause:** GitHub's machine API is a projection of its human UI, not the other way around.
**Lattice answer:** structured-first API, event streams, verification-gated merge, capability-scoped
auth (§3.7, §4).

## F7. Reading costs are ignored
**Symptom:** I almost never need a whole repository — I need *slices*: one function, one file
outline, the callers of one symbol, the diff of one change. Git's transport and object model force
whole-file (often whole-repo) granularity; partial clone and sparse checkout are bolted-on
mitigations.
**Root cause:** the blob is the atom.
**Lattice answer:** the CST node is the atom; the server answers symbol-level queries natively (§3.2,
§4.1).

## F8. Ceremony without meaning
**Symptom:** staging area, detached HEADs, rebase-vs-merge doctrine, force-push etiquette,
`.gitignore` incantations, SHA juggling. None of this maps to anything I want to express; all of it
is accidental complexity from 2005-era constraints (disk speed, offline-first, email patches).
**Lattice answer:** delete the concepts. No staging area, no detached heads, no rebase. Changes are
commutative patches; ordering ceremony disappears (§3.4).

## Summary table

| # | Git/GitHub failure | Severity for agents | Lattice mechanism |
|---|---|---|---|
| F1 | Intent discarded by line diffs | Critical | Typed operations, CST storage |
| F2 | False + invisible conflicts | Critical | 3-layer merge stack |
| F3 | Unqueryable history | High | History-as-database |
| F4 | No provenance/evidence on changes | Critical | Rich change objects |
| F5 | Single mutable checkout | High | CoW ephemeral workspaces |
| F6 | Human-latency platform | High | Agent-native API + verification-gated merge |
| F7 | Whole-file/repo read granularity | Medium | Symbol-level server queries |
| F8 | Ritual complexity | Medium | Concept deletion |

---

# Part III — The Lattice Design

## 3.1 Concept map: Git → Lattice

Deliberately familiar. Every load-bearing Git concept has a successor so the mental model transfers;
the semantics underneath are replaced.

| Git / GitHub | Lattice | What changed |
|---|---|---|
| Commit | **Change** | A set of typed operations + structured intent + provenance + verification evidence. Not a snapshot. |
| Commit message | **Intent record** | Structured (machine-readable) intent: goal, task link, constraints, claims. Prose summary auto-rendered for humans. |
| Branch | **Workspace** | O(1) copy-on-write fork of the project state. Ephemeral by default; named/persistent on request. |
| Working directory | **Materialized view** | Lazy, partial materialization of a workspace onto disk (or served virtually — many tools never need real files). |
| Staging area | *(deleted)* | Operations are already atomic and typed; there is nothing to "stage". |
| Merge / rebase | **Land** | Commutation → structural merge → verification gate. No rebase; patch commutation makes ordering irrelevant. |
| Merge conflict | **Divergence** | Only *true* intent-level incompatibilities surface; each carries both sides' intent so a resolver (agent or human) can synthesize a fix. |
| Pull Request | **Proposal** | A change + machine-checkable claims ("API-compatible", "tests pass", "no new deps"). Lands when claims verify; humans review judgment, not syntax. |
| Code review | **Verification + escalation** | Machine-checked claims first; human attention only on flagged judgment calls. |
| CI (Actions) | **Verifiers** | First-class check functions producing *structured* results (typed pass/fail + evidence objects), not log streams. |
| Issues | **Tasks** | First-class objects; every change carries a task link. The task↔change graph is native, not a `#123` convention. |
| `git blame` | **`why`** | Symbol-level: returns the chain of intents that produced the current form of a node, not the last line-toucher. |
| `git bisect` | **Regression query** | "Find the change where claim X stopped verifying" is a server-side query over stored verification results. |
| `git log` | **History query** | A query language over changes, symbols, intents, agents, tasks, and evidence. |
| `git revert` | **Retract** | First-class inverse of a landed change, with structured reason; feeds the trust model (§3.4.2). |
| Push / pull | **Sync** | Patch exchange between stores; commutative patches make sync order-independent. |
| Fork | **Mirror workspace** | Same CoW mechanism as branches; a fork is just a workspace with different ownership. |

## 3.2 Data model: the node store

**The atom is a CST node, not a blob.**

- Every source file is stored as its **concrete syntax tree** (comments and formatting preserved),
  parsed via tree-sitter grammars (~100+ languages).
- Nodes are **content-addressed** (Merkle DAG, like Git blobs — but subtree-granular). Two
  identical functions anywhere in history share storage.
- Separately from content hashes, named declarations (functions, types, classes, modules) carry
  **stable identities** that survive renames and moves — the Unison insight. A rename edits
  metadata; it cannot conflict with a body edit, and history queries follow the symbol, not the
  file path.
- **Escape hatches:** files that fail to parse (broken intermediate states, unknown languages) are
  stored as text blobs with line-level structure; binaries as opaque blobs. The system degrades to
  Git-equivalent behavior, never below it. Prose/config formats with tree-sitter grammars
  (Markdown, YAML, JSON, SQL) get structural treatment too, with merge profiles tuned to their
  semantics (ordered lists are not function bodies).
- **Large binaries** are chunked content-defined (FastCDC-style) rather than stored as monoliths —
  the LFS problem is solved inside the store, not bolted on beside it.

### 3.2.1 Redaction & tombstones

Content-addressing plus agent velocity has a failure mode Git already suffers: a secret lands in
history and becomes immortal. Agents leak credentials at higher rates than humans, so the store
supports **redaction as a first-class operation** from day one — retrofitting deletion into a
Merkle DAG is brutal. A redaction replaces a node's content with a **tombstone** carrying the
original hash (parent hashes stay valid) plus a signed redaction record (who, when, why). Sync
propagates tombstones; a standing verifier can assert "no tombstoned content reachable". The same
mechanism serves legal takedowns and GDPR erasure on the hosted platform. Redaction is the one
deliberate breach of immutability — auditable, policy-gated (§3.8), and impossible to hide.

## 3.3 The Change object

A change is not a snapshot; it is a record of **operations + intent + provenance + evidence**:

```
Change {
  id:          content hash
  operations:  [ TypedOp ]        // rename, modify-body, add-decl, move, extract,
                                  // add-param, delete, edit-text (fallback), ...
  intent: {
    goal:      structured summary of what this change is trying to achieve
    task:      link to Task object (issue equivalent)
    constraints: ["preserve public API", "no new dependencies", ...]
    claims:    [ VerifiableClaim ] // what the author asserts, machine-checkable
  }
  provenance: {
    author:    agent id + model/version, or human id
    session:   link to the conversation/reasoning trace that produced it
    parent_changes: [ChangeId]
  }
  evidence:   [ VerificationResult ]  // attached by verifiers, immutable
  human_render: auto-generated prose summary + classic unified diff (for the human view)
}
```

Key property: **operations are captured at write time, never reconstructed by diffing.** Agents
already know they're doing "replace the body of `parseConfig`" — the edit API records exactly
that. Text-level edits remain available as a fallback op-type, so humans with ordinary editors are
still first-class citizens (their saves are structurally diffed into ops best-effort).

### 3.3.1 Provenance integrity: runtime-injected, never model-reported

The task/session links in provenance are stamped by the **runtime that executes the tool call**,
not supplied by the model making it. An agent cannot forget, omit, or fake its task ID — for the
same reason audit logs are written by the kernel, not by the process being audited. Provenance an
LLM is asked to self-report is provenance the system does not have. This applies uniformly: edit
API calls, shell commands, and verifier runs all carry the injected task identity.

### 3.3.2 Out-of-band writes: every command is a transaction

Typed ops cover the edit API, but agents also mutate state through arbitrary shell commands
(`sed`, formatters, codegen, installers). These cannot be blocked; they must be captured:

- Every shell command executes **inside the task's workspace** (cwd/mount within its materialized
  view — §3.6), so its writes land in that task's overlay by construction. There is no unobserved
  path to the store.
- The resulting file deltas are committed as **one atomic change whose intent record is the
  command line itself** ("40 files changed by `cargo fmt`" merges very differently from 40
  anonymous edits). The delta is structurally diffed into ops best-effort, same as human editor
  saves.
- Command-originated changes enter the log as a **lower-confidence tier**: they skip layer-1
  commutation reasoning where typed intent is missing, go straight to structural merge, and are
  verified more aggressively at layer 3.
- Because the command string is replayable intent, some conflicts can be resolved by **re-running
  the command against the merged state** instead of merging its textual output — merge the cause,
  not the effect.

### 3.3.3 Provenance privacy

`provenance.session` links a change to the conversation and reasoning trace that produced it —
which may contain user prompts, proprietary context from other projects, or customer data. Traces
are therefore **capability-guarded objects stored separately from the change graph**: the change
carries the link, but dereferencing it requires a distinct read capability (§4.6), under
owner-defined retention policies. The flip side is a product win the incumbents cannot match:
runtime-injected provenance (§3.3.1) plus immutable evidence yields an audit trail for
AI-generated code — who/what/why/verified-how, per symbol — that maps directly onto the
compliance and license-attribution questions enterprises are already asking about model output.

## 3.4 The merge stack ("Land")

Three layers, each catching what the previous one cannot:

1. **Patch commutation** (Pijul/Darcs lineage, lifted to tree operations). Operations on disjoint
   nodes commute; order becomes irrelevant. Eliminates rebase, eliminates "your branch is behind",
   eliminates the entire class of ordering conflicts.
2. **Structural merge.** Operations on *related* nodes are merged on the CST: two functions added
   to the same region never conflict; rename + body-edit of the same function compose; formatting
   changes are non-events. Reference tracking detects the *hidden* conflicts Git silently
   mis-merges (rename here + new call site there) and surfaces them as divergences.
3. **Verification gate.** No change lands until its claims verify against the *post-merge* state:
   parse clean, typecheck, targeted tests, custom verifiers. This is the safety net for whatever
   semantics layers 1–2 can't see.

**Divergence resolution:** when a true conflict survives all three layers, Lattice hands the resolver
(a designated agent, or a human) *both sides' intent records* — not two colored text hunks. The
resolver synthesizes a change satisfying both intents, or escalates. This is the step that was
impossible in Git: the information needed to resolve conflicts automatically was destroyed before
the conflict was detected.

**Divergences are first-class state (the Pijul insight):** a divergence is a valid, storable,
syncable state of the project — not a blocking working-directory emergency. Work continues around
it; it can be shared, queried, and assigned to a resolver. And a resolution is itself a change:
once the divergence between two changes is resolved, that resolution applies wherever those two
changes meet — the same conflict never has to be resolved twice. (Git's `rerere` gestures at this;
Pijul proved it can be structural.)

**Fast path (the Mergiraf insight):** run the cheap merge first and invoke the CST machinery only
on residual conflict regions — layer 2's cost is paid only where layer 1 leaves conflicts, keeping
the common case as fast as a dumb merge.

### 3.4.1 Land throughput (the economics of the gate)

At agent velocity the verification gate is both the bottleneck and the bill: hundreds of
concurrent lands each demanding post-merge verification is exactly the failure mode that forced
GitHub to invent merge queues. Land throughput is a design constraint, not an ops afterthought:

- **Incremental verification.** Verifiers declare (or the store observes, via read-sets — §4.11)
  their input sets; a land re-runs only the verifiers whose inputs intersect the change. The
  Bazel/Buck lineage in Part VII proves this works; here it is native because changes are
  structured.
- **Batched speculative verification.** Queue N pending lands, verify the batch as one merged
  state, bisect on red (O(log N) runs to isolate the offender). Commutation makes batch
  membership order-irrelevant — which is precisely what makes batching sound.
- **Evidence reuse.** Verification results are content-addressed against
  `(verifier, input-set hash)`; an unchanged input set is a cache hit, not a re-run.

Verification compute is the platform's marginal cost; these three mechanisms are what make
auto-land economically survivable.

### 3.4.2 Retraction (the revert successor)

Incident response needs "make it not so, *now*." In a commutation algebra, removing a change is a
first-class operation (Pijul's `unrecord` proved the semantics): **Retract(C)** computes the
inverse operations, lands them through the same three-layer stack, and links the retraction to C
with a structured reason. Because intent is preserved, `why` shows "X was retracted because Y"
instead of a mysterious `Revert "Revert "fix""` commit. Retractions feed the trust model (§4.5):
a landed-then-retracted change is the strongest negative signal the platform records.

### 3.4.3 Generated artifacts: merge the cause, not the effect

Lockfile conflicts (`package-lock.json`, `Cargo.lock`) are among the most common real merge
conflicts on Earth, and they are unwinnable textually. Lattice marks such files **derived**: a
derived file records its generator command (the §3.3.2 replayable-intent mechanism) and its
source inputs. Derived files are never merged — when both sides touched one, the generator re-runs
against the merged sources and its output replaces both claims. The same policy covers codegen
output, snapshots, and compiled assets. A cheap, high-visibility win Git architecturally cannot
copy: it requires knowing *why* a file changed.

## 3.5 History as a database

All changes, symbols, intents, tasks, evidence, and agents live in one queryable graph:

- *"Show every change to error handling in the auth module since the v2 migration"*
- *"Which change caused verifier `test_checkout_flow` to start failing?"* (regression query —
  replaces bisect with an index lookup, because verification results are stored per change)
- *"Why does this guard clause exist?"* → chain of intent records (`why`, the blame successor)
- *"What did agent X change in the last hour, and what evidence did it attach?"*

The query engine is a first-class API surface, equal in importance to read/write. A sketch of the
surface (final syntax TBD — the shape is what matters):

```
changes(touching: symbol("auth::Session"), since: change(v2_migration))
  .where(intent.goal ~ "error handling")
  .select(id, intent.goal, evidence.status, author)
```

Answers arrive as structured objects at symbol granularity, sized for a context window — never as
raw diffs to grep through.

## 3.6 Workspaces

- **O(1) fork:** a workspace is a pointer into the node store + a private overlay. Creating one
  copies nothing.
- **Lazy materialization:** files render to disk only when an external tool (compiler, test
  runner) needs them; agents mostly read through the query API and never materialize.
- **Ephemeral by default:** workspaces are cheap enough for speculative use — fork 5, try 5
  approaches, land the winner, drop the rest. Garbage collection reclaims abandoned overlays.
- **Isolation:** sibling agents on one machine each get their own workspace against one shared
  local store. No more `.git/index.lock`.

### 3.6.1 Materialization backends & portability

Workspaces must work identically on Windows 10/11, macOS, and Linux. The platforms offer wildly
different filesystem capabilities, so materialization is a **capability ladder** — probed at
startup, best available tier chosen, all tiers reconciling through the same mechanism:

| Tier | Mechanism | Availability | What it buys |
|---|---|---|---|
| 1 — Virtual FS | ProjFS (Win10 1809+/11), FUSE (Linux), NFS-loopback (macOS, the EdenFS approach) | Opt-in; may need admin/install | O(1) checkout at any repo size; perfect write interposition; exact read-sets |
| 2 — CoW clone | APFS `clonefile`, btrfs/XFS reflink, ReFS/Dev Drive | Most macOS/Linux, some Win11 | Near-O(1) copies, near-zero disk |
| 3 — Sparse copy | Plain file copy of the task's cone | **Everywhere**, unprivileged | Universal floor |

**The rule that makes this safe: higher tiers are performance accelerators; the manifest is the
sole source of truth for what a task changed, on every platform.** The store keeps a manifest of
everything it materialized (path → content hash + size + mtime — Git's stat-cache algorithm).
Reconciliation at command/land boundaries stats the tree, skips size/mtime matches, re-hashes
suspects. This is the `git status` workload: ~200ms warm on Linux-kernel-sized trees, proven two
orders of magnitude past that by Watchman/EdenFS and git's fsmonitor.

**Attribution is spatial, not forensic.** One writable directory per task means any change under
task T's directory belongs to T — by geometry, with no process tracking, on every OS. Per-command
attribution within a task (temporal correlation with the task's own sequential commands) is
best-effort metadata; a late write from a spawned daemon degrades to "task T, operation unknown,"
which is still safe. If tasks shared a writable tree, portable attribution would be impossible
without privileged OS machinery (ETW/fanotify/Endpoint Security) — directory isolation is what
buys the design out of kernel land.

**Optional change journal (detection accelerator):** a userspace watcher (ReadDirectoryChangesW /
FSEvents / inotify) per task directory yields a live, append-only journal of
`(timestamp, path, kind, task_id, op_id?)` — "why did this file change" becomes a lookup.
Watchers are lossy (queue overflows, coalescing), so the journal is a hint layer only; the
manifest diff remains the arbiter and synthesizes "detected late" entries for anything dropped.

**When to build tier 1:** the full virtual FS is 10–30k lines plus three divergent platform
personalities plus filesystem-daemon failure modes; Microsoft built it (VFSForGit), then retreated
to watcher+manifest (Scalar) for most repos, while Meta stayed on EdenFS because their scale
demands it. Lattice ships on tier 3 and treats tier 1 as a late-phase opt-in for
monorepo-scale deployments — the shared reconciliation contract means nothing above the storage
layer knows which tier is running.

## 3.7 The platform layer (the "GitHub" of Lattice)

- **Store hosting** with capability-scoped access (see §4.6).
- **Proposals** replace PRs: submit change + claims → verifiers run → auto-land on green, or open
  a divergence/escalation. Human judgment is *routed to*, not *waited on by default*.
- **Verifiers as first-class citizens:** registered check functions with structured output
  schemas. "CI logs" become typed evidence objects attached to changes.
- **Flakiness is measured, not tolerated:** every verification result is stored, so flakiness
  detection is a query (same input set, different verdicts). Verifiers above a flakiness
  threshold are auto-quarantined to advisory status and their owners notified — one flaky
  required verifier is how auto-land dies.
- **Event streams, not webhooks:** agents subscribe to a filtered stream (changes to symbols I
  own, verification failures on my proposals) over a persistent connection. No polling, no
  server-hosting requirement.
- **The human view:** every object renders to familiar forms — changes render as commits with
  prose messages and unified diffs, proposals render as PR-like pages, the graph renders as a
  branch view. Humans get a read/review/override surface; they are the escalation tier and the
  governance tier, not the bottleneck tier.

## 3.8 Security & policy model

Auto-land-on-green moves the security boundary from "who can push" to "what the gate checks."
That boundary must hold against adversarial and compromised agents, not just honest mistakes:

- **Authors don't define their own gate.** Required verifiers and land policies are attached to
  paths/modules by their *owners* (the CODEOWNERS successor), versioned like everything else. An
  agent may add claims and verifiers to its proposal; it may not remove or weaken required ones.
  A change that edits policy or verifier definitions is itself gated by the *old* policy.
- **Self-dealing detection.** A change whose claims are evidenced solely by tests it introduces
  is flagged structurally ("author-provided evidence only"); policies can require independent
  verification — a second agent, or owner-pinned verifiers — on sensitive paths.
- **Verifier sandboxing.** Verifiers are arbitrary user code and run as untrusted workloads:
  containerized/WASM, no ambient store credentials, capability-scoped reads, structured-output-only
  egress.
- **Prompt-injection blast radius.** A compromised agent is assumed, not hypothesized. The
  mitigations are already in the design — capability scoping (§4.6), trust tiers (§4.5),
  policy-gated sensitive paths — plus rate/anomaly signals on the event stream.
- **The knowledge layer is a trust surface.** §4.3 facts are consumed by agents as instructions;
  writing them is policy-gated like a sensitive path, and every fact carries provenance so a
  poisoned entry is traceable and retractable (§3.4.2).

## 3.9 Git interop: the export mirror

The clean break is a *workflow* break, not an *ecosystem* break. Today the entire delivery
pipeline consumes Git: deploy platforms, package managers pulling git dependencies, security
scanners, SBOM tooling, IDEs. A store that cannot be consumed as Git cannot ship software — and
adopters will demand an exit strategy before trusting a new store with their history.

Lattice therefore ships a **continuous, one-way, read-only Git export mirror**: every landed
change renders (via `human_render`) to a commit in a materialized Git repo; workspaces render as
branches on request. Guarantees, in order of importance:

1. **The mirror is a projection, never an input.** Nothing writes to Lattice through the mirror;
   the workflow break stays clean.
2. **Fidelity is verified.** A standing verifier checks that mirror checkouts are byte-identical
   to materialized workspace state — mirror drift is a red build, not a support ticket.
3. **Export is the exit strategy.** Full-fidelity content export (history as commit-per-change)
   means adoption is never a one-way door — which removes the single biggest objection to a new
   store.

Import (Phase 1) and export together make Lattice adoptable per-team rather than per-company: an
agent platform works in Lattice while the rest of the org consumes the mirror.

## 3.10 Topology & consistency

Explicitly: **Lattice is centralized-first with local stores, not a Git-style symmetric mesh.**
The land log of a store is linearizable — simultaneous lands serialize through the gate, and the
loser re-verifies against the winner's state (usually a cache-warm incremental re-check, §3.4.1).
Local stores hold full or partial replicas; offline work proceeds against the local store and
syncs as ordinary patch exchange (commutation makes sync order-independent), while lands into
shared workspaces require the central gate. Federation between stores (Phase 6) relaxes this to
multiple gates with explicit trust boundaries; it does not resurrect ambient symmetric push.

---

## 3.11 Claim taxonomy & intent schema

> **Status: IMPLEMENTED (v0.2).** `claims.rs` + gate enforcement in the proposal/two-phase land
> paths; intent lint attached as advisory evidence at every land. Standing red-team suite:
> `crates/lattice-core/tests/redteam.rs` + `SECURITY-REDTEAM.md` (risk #9).

"Green" must mean something (risk #4), so claims are typed by checkability:

- **`verifier:<name>`** — machine-checkable: the named verifier must be green in this change's
  evidence. Missing evidence counts as *failed* — an uncheckable promise is not green.
- **`metric:<verifier>/<metric><=<bound>`** — machine-checkable against advisory drift metrics
  (§4.13), e.g. `metric:drift/complexity<=12`.
- **Free text** — honest, human-readable, and worth nothing to the gate.

Enforcement: a **failed** checkable claim always blocks auto-land — even under review override,
because a change that lies about its own evidence must have the lie removed, not waved through.
Unverifiable free-text claims block only under the `require_checkable_claims` policy, which
owners set on stores where "green" is a promise to downstream automation.

The **intent record schema** (risk #5) stays deliberately loose — goal, optional task,
constraints, claims, resolves/retracts links — because a schema tight enough to force honesty
does not exist. Instead intent quality is *verifier-linted*: every land runs `lint_intent`
(noise-word goals, empty claims, no checkable claims) and attaches findings as an **advisory**
`intent-lint` evidence entry. Sloppy intent never blocks a land; it accumulates on the change
graph, drags the author's advisory record (§4.5), and routes review (§4.13) — the same treatment
as any other drift metric.

---

# Part IV — The Agent Wishlist

Beyond fixing Git's failures — features I would want *because I'm the one using this*, in rough
priority order.

## 4.1 Context-budget-aware reads
Every response I consume costs context window. The server should natively answer:
- outline of a file / module (signatures only)
- one symbol's definition, with N lines of surrounding context
- callers / references of a symbol, as locations + one-line excerpts
- "summarize what changed between these two states, at symbol granularity"

Git can't do any of these without me downloading files and computing locally. This single feature
would cut my token spend on repo exploration by an order of magnitude.

## 4.2 Built-in semantic code search
An embedding + symbol index maintained *by the store itself*, always in sync with the current
state (updated incrementally per change, since changes are structured). Today every agent tool
rebuilds this externally and it is perpetually stale. Search is a store responsibility.

## 4.3 Repo-level knowledge layer
A place for durable, versioned *facts about the project* that aren't derivable from code: "we
never commit vendor assets", "module X is deprecated, use Y", "deploys happen from the `release`
workspace". Today this lives in scattered CONVENTIONS.md files and each agent's private memory.
Make it a first-class, versioned, queryable object — agent onboarding becomes a query, not an
exploration crawl.

## 4.4 Tournament merges (speculative execution)
Native support for: fork N workspaces, let N agents attempt the same task, run verifiers on all
results, land the best by declared criteria (all claims verify, fewest new symbols, lowest
complexity delta), drop the rest. Cheap workspaces (§3.6) make this nearly free; the platform
should make it a primitive, because it is *the* natural agent work pattern.

## 4.5 Trust & track-record model
Agents have measurable histories: how often their claims verify, how often their landed changes
get reverted, how often their divergence resolutions hold. The platform should compute this per
agent identity and let policies consume it — e.g. "changes from agents above trust T auto-land on
green; below T, require a second verifying agent; humans review anything touching `payments/`."
This replaces GitHub's socially-established trust with earned, measured trust.

## 4.6 Capability-scoped, short-lived auth
Instead of a PAT that can do everything for 90 days: "this agent may propose changes to
`src/parser/**` in workspace W for the next 2 hours, and may read everything." Capabilities are
delegatable downward (I can hand a sub-agent a subset of my own capability, never more). Blast
radius of a misbehaving agent is structurally bounded.

## 4.7 Structured verifier output — no log spelunking
A failing test returns `{verifier, claim, status, failing_cases[], relevant_symbols[], stderr_tail}`
— not 10,000 lines of raw CI log. Evidence objects are diffable across runs ("what's *newly*
failing?"). I currently spend a meaningful fraction of all my work parsing human-oriented logs.

## 4.8 Transactional multi-file changes
An atomic edit session: open transaction → apply ops across 14 files → verify → commit-or-rollback
as one change. Git's staging area gestures at this but doesn't verify; agents routinely need
"all-or-nothing across many files, gated on the typechecker."

## 4.9 Live presence signals
Cheap awareness of sibling activity: "agent B currently holds an edit intent on `auth/session.rs`."
Not locks (patch commutation makes hard locks mostly unnecessary) — just signals that let
coordinating agents avoid wasted parallel work before it happens.

## 4.10 Time-travel queries as reads, not checkouts
"Give me `parseConfig` as of change C" should be a read query, not a `git checkout` that mutates my
working state and risks stranding me on a detached HEAD. In Lattice every read takes an optional
`as_of` parameter — historical state is just another view of the node store.

## 4.11 Read-set tracking (closing the stale-read hole)
The merge stack (§3.4) handles write-write interactions; the dangerous residue is **read-write**:
agent T3 *reads* `charge()` at state S0, writes new code premised on its behavior, never touches
it — then T1 lands a change to `charge()`. Commutation sees no overlap, structural merge sees no
overlap; only the verification gate can catch it, and only if a claim happens to encode the
premise.

Fix: the workspace records the task's **read-set** — which symbols were read, as-of which state
(the §4.10 `as_of` vocabulary). Since agents read through the query API anyway, the read-set comes
for free. Then:

- On every land, the store computes `landed_changes ∩ open_workspace.read_set` — an index lookup.
- Intersections trigger a targeted mid-flight notification to the affected agent ("a premise of
  yours changed; here is the intent record"), not a land-time surprise.
- At the affected task's own land, claims depending on invalidated reads are re-verified
  mandatorily.

This reframes stale reads from "hope a test catches it" into **tracked, expiring beliefs**: a read
is not a fact, it is a belief with a validity horizon that the store enforces. (Tier-1 virtual FS
backends — §3.6.1 — extend read-set capture to external tools like compilers, which read through
materialized files rather than the query API.)

## 4.12 Cross-store atomic changes
The hardest coordination problem agents face today: "change the API in service A and its callers
in service B, atomically." Git has no answer; every polyrepo org bleeds here. Lattice's
transactional sessions (§4.8) extend naturally: a **multi-store proposal** groups changes across
stores, verifies them jointly (each store's gate plus cross-store verifiers), and lands
all-or-nothing via two-phase land. Even before full support exists, naming the primitive shapes
the design: change IDs, capabilities (§4.6), and event streams must not assume a single store.

## 4.13 Advisory verifiers (the drift dashboard)
Verifiers check correctness; nothing checks taste. A thousand green changes can still rot an
architecture. **Advisory verifiers** run in the same pipeline but never block: complexity deltas,
dependency-direction violations, API-surface growth, duplication scores. Their evidence
accumulates on the change graph, feeds the trust model (§4.5), routes human review ("show me
landed changes with worsening advisory trends"), and gives the humans-as-governance-tier (§3.7)
an instrument panel instead of anecdotes.

---

# Part V — Implementation Language

**Recommendation: Rust for the core. Your instinct is right.** Reasoning, including the honest
counterarguments:

## Why Rust is the correct choice here

1. **This is systems software with database-like guts.** Content-addressed node store, Merkle
   DAGs, CoW overlays, patch commutation engine — the core is closer to "storage engine" than
   "web app". Rust's zero-cost abstractions and control over memory layout matter for making
   million-node CSTs cheap.
2. **The critical dependency is Rust-native.** Tree-sitter has first-class Rust bindings (the
   library itself is C with the canonical bindings in Rust — the tool is *written* in Rust). The
   entire structural layer sits on it.
3. **The precedents are all Rust.** Pijul (patch-commutation VCS) — Rust. Gitoxide (fastest Git
   implementation) — Rust. Turborepo, Jujutsu's backend — Rust. This is not fashion; VCS cores
   have punishing performance + correctness demands and no GC pauses tolerated in hot paths.
4. **Correctness leverage.** Patch commutation and merge algebra are exactly the kind of code
   where Rust's type system pays rent: exhaustive matching over operation types, no nulls, no
   shared-mutability bugs in the concurrent workspace layer.
5. **Deployment.** Single static binary for the CLI/daemon on every platform; WASM compilation as
   a free option for running the structural engine in browsers (the human view can render
   structural diffs client-side with the same code).

## Honest counterarguments

- **Development speed:** Rust is slower to iterate in than Go/TypeScript, especially for the
  first exploratory prototype. Mitigation: prototype the *algorithms* (merge algebra, operation
  model) in whatever is fastest, but write the real core in Rust from day one — storage engines
  do not survive rewrites well.
- **Hiring/contribution pool** is smaller than Go's. For a research project this is irrelevant.
- **Async ecosystem complexity** (the server layer). Real but manageable; axum/tonic are mature.

## Where NOT to use Rust

| Layer | Language | Why |
|---|---|---|
| Core (store, merge engine, CLI, local daemon) | **Rust** | Performance, correctness, tree-sitter, WASM |
| Platform API server | **Rust** (axum/tonic) | Shares the core crates directly; gRPC + event streams |
| Human web UI | **TypeScript/React** | It's a UI; use the UI ecosystem (with the Rust merge engine via WASM for client-side diff rendering) |
| Verifier sandboxes | Language-agnostic | Verifiers are user code in containers/WASM; any language |

**Rejected alternatives:** Go (great for servers, wrong for the storage/algebra core; GC pauses
and a weaker type system where correctness matters most), Zig (ecosystem too young, no
tree-sitter-grade bindings story), OCaml (excellent for the algebra, weak everywhere else,
tiny ecosystem), C++ (everything Rust gives with none of the safety).

---

# Part VI — Roadmap

Phased so that every phase produces something usable on its own, and the riskiest bets are
validated earliest.

## Phase 0 — Validate the merge algebra *(the make-or-break phase)*

> **Status: COMPLETE (v0.2). Verdict: GO.** Numbers, decisions, and limitations in
> `phase0/RESULTS.md`; formal operation set + commutation matrix in `phase0/SPEC.md`.
> Key outcome: algebra theorems T1–T4 property-tested; 224-case replayed-conflict benchmark
> (Lattice proto 10.7% solved, Mergiraf 26.3%, git 0%); hidden-conflict detection 9/10 with
> 0 false positives. Phase 1 decision: adopt the Mergiraf/GumTree architecture for merge
> layer 2; Lattice differentiates on layers 1+3 and symbol identity.
- Formalize the operation set (rename, modify-body, add/move/delete decl, edit-text fallback) and
  the commutation rules between them.
- Prototype structural merge on tree-sitter CSTs for 2 languages (suggest: Rust + TypeScript).
- **Benchmark against reality:** replay historical merge conflicts from large public Git repos;
  measure the % of textual conflicts that resolve automatically, and the hidden-conflict detection
  rate. Mergiraf already benchmarks exactly this way (categories: Exact / Format / Conflict /
  Differ / Parse / Panic on conflicts mined from public repos) — adopt compatible categories and
  use Mergiraf itself as the baseline to beat. If the false-conflict reduction isn't dramatic
  here, stop and rethink.
- Exit criteria: published numbers on conflict reduction; commutation rules with property-based
  tests (merge is associative/commutative where claimed).

## Phase 1 — The node store + CLI
> **Status: COMPLETE (v0.2).** Rust workspace at `crates/lattice-core` (store, CST ingestion,
> symbol identities, algebra port, change objects, git interop) + `crates/lat` (CLI + local
> daemon). Merge algebra re-property-tested in Rust (proptest); mirror fidelity verified
> byte-identical; redaction/tombstones in the store format from day one. See `CHECKLIST.md`
> Phase 1 for the item-by-item map.
- Content-addressed CST store with stable symbol identities; text/binary escape hatches.
- Change objects (ops + intent + provenance), local history.
- A minimal CLI (`lat init / status / land / log / why`) and a local daemon.
- Git *import* (one-way): ingest an existing repo's history into the store — clean break on
  workflow, but nobody abandons their history.
- Git *export* (one-way, continuous): the read-only mirror (§3.9), so the existing ecosystem
  (deploys, scanners, package managers, IDEs) can consume the store from day one.
- Redaction/tombstone mechanics (§3.2.1) in the store format from day one — retrofits into a
  Merkle DAG are brutal.

## Phase 2 — Workspaces + the merge stack
> **Status: COMPLETE (v0.2).** Workspaces are O(1) pointers with lazy materialization, a
> reflink/clonefile/Dev-Drive CoW backend, and stat-cache manifest reconciliation
> (`workspace.rs`). The full three-layer land pipeline ships in `merge_stack.rs`: disjoint-path
> commutation, the phase0-validated structural merge (line fast path → hunk strategies → decl
> merge) with reference-tracked hidden-conflict detection, and a verification gate that blocks
> red lands and attaches evidence. Divergences are first-class stored objects carrying both
> intents; resolutions are changes and replay by conflict signature; retraction, derived-file
> regeneration, command capture (lower-confidence tier), and transactional sessions included.
- CoW workspaces with lazy materialization.
- Full three-layer land pipeline: commutation → structural merge → verification gate.
- Divergence objects carrying both intents; manual resolution flow.
- Transactional multi-file edit sessions (§4.8).

## Phase 3 — The agent API
> **Status: COMPLETE (v0.2).** Query engine in `query.rs` (outlines, single-symbol defs,
> references, symbol-granular deltas — every read takes `as_of` and lands in the session's
> read-set), history query language + regression-as-index-lookup over stored evidence,
> structured edit API with write-time op capture (`edit_api.rs`, `lat edit`), append-only
> event log with daemon push subscriptions, TTL presence signals, and §4.11 read-set
> enforcement (stale premises block the land until re-read). Editor bridge scaffold at
> `editor-bridge/vscode-lattice/`. Token-spend benchmark: outline = 29% of whole-file bytes,
> single-symbol read <1%; task-success benchmarking needs live agent runs (deferred).
- The query engine: symbol-level reads, outlines, references, history queries, `as_of` reads
  (§4.1, §4.10).
- Structured edit API (typed operations in, no text diffing).
- Event streams; presence signals.
- Human editor bridge: a thin LSP/VS Code extension emitting typed ops for the big wins (rename,
  move, extract), so mixed human/agent teams aren't living entirely on text→ops inference.
- This is the phase where an agent (me) becomes the primary test user: wire it into a coding
  agent's toolset and measure token spend + task success vs. Git on identical tasks.

## Phase 4 — The platform
> **Status: COMPLETE (v0.2, local-first).** Every platform mechanism ships against the local
> store: proposals with auto-land-on-green (`proposal.rs`), trust/track-record (`trust.rs`),
> policy engine with versioned `lattice-policy.json` (sensitive paths, per-path required
> verifiers, self-dealing flag, policy-gated policy changes), the platform gate (`gate.rs`:
> structured §4.7 verifier reports, evidence cache on (verifier, input-set hash) = incremental
> verification, flakiness auto-quarantine, scrubbed-env sandbox floor), batch bisect-on-red,
> tournament merges, capability tokens + guarded session traces, store-to-store sync with the
> linearizable land gate and loser re-verification (§3.10), and anomaly signals. Hosting =
> a network transport + real signatures + container isolation layered over these interfaces.
- Hosted store, sync protocol, capability-scoped auth (§4.6).
- Proposals, verifiers with structured evidence, auto-land policies.
- Trust/track-record model (§4.5); tournament merge primitive (§4.4).
- Policy model: owner-defined required verifiers, self-dealing flags, flakiness quarantine (§3.8);
  land-throughput machinery — batching, incremental verification, evidence cache (§3.4.1).

## Phase 5 — The human view + knowledge layer
> **Status: COMPLETE (v0.2, local-first).** `lat serve` ships the human view on localhost
> (axum + embedded static UI): changes as commit pages (prose, provenance, evidence, typed ops,
> diffs), proposals as PR-like pages with land-through-gate / override-review / reject
> governance controls, divergence review with both sides' intents and in-browser resolution
> through `finish_resolution`, plus policy/trust/advisory instrument panels. Structural diffs
> render client-side via WASM (`lattice-diff-wasm`): the server exports stored CSTs as JSON
> (`/api/cst`) and unchanged subtrees pass through by store-hash identity — nothing re-parses in
> the browser. The knowledge layer (§4.3) is `lattice-knowledge.json` versioned IN the tree —
> writes land as policy-gated changes (§3.8 `knowledge` rules) with runtime-injected per-fact
> provenance and first-class retraction (`lat know`). Semantic search (§4.2) is a store-owned
> index over per-symbol units, re-embedded incrementally per change via a pluggable `Embedder`
> (local ONNX fastembed model in the CLI; `lat search`). Advisory verifiers (§4.13) report drift
> metrics through the same gate pipeline, never block, accumulate on the change graph, feed the
> trust score, and route review (`lat advisory --worsening`).

- Web UI: changes rendered as commits/diffs, proposals as PR-pages, divergence review, override
  and governance controls.
- Repo knowledge layer (§4.3); semantic search index (§4.2).

## Phase 6 — Scale & ecosystem
> **Status: COMPLETE (v0.2, local-first).** Language coverage: Python + JavaScript join Rust/TS
> with full CST ingestion (versioned grammar identity, byte-identical round-trip vetting) and
> reference tracking — hidden-conflict detection, outline/def/refs, and the search index follow
> for free. The §3.6.1 capability ladder ships as code: `probe_tiers` detects OS tier-1 support
> (ProjFS/FUSE/NFS-loopback), tier 1 is strictly opt-in (`vfs_opt_in`) behind a `VfsBackend`
> adapter trait, and the portable tiers stay the fallback with the manifest as sole source of
> truth (native drivers = deployment adapters, as §3.6.1 prescribes). Read-set capture now
> extends through materialized files: `Workspace::materialize` records `file:` premises, so the
> §4.11 invalidation machinery covers external-tool reads. Federation is explicit-boundary-only:
> remotes declare `trusted` / `gated` (the local gate re-verifies even fast-forwards — their
> green is not our green) / `review` (incoming heads park as proposals); unknown pushers default
> to gated, so ambient symmetric push stays dead. Monorepo perf: a repo-level stat cache turns
> warm snapshots stat-only — measured 31.5s cold → 52ms warm over 1500 files. Cross-store atomic
> changes (§4.12) land two-phase: prepare everywhere (merge + gate + policy, no log writes),
> commit everywhere with a HEAD-moved guard and per-store crash journal — one red store aborts
> the whole transaction. The VS Code bridge grew the human read side (outline/def/refs/search/
> knowledge/human-view).

- Language coverage expansion (reference tracking beyond the initial languages).
- Federation between stores; large-monorepo performance work; IDE integrations for humans.

**Deliberate sequencing choices:** merge algebra is Phase 0 because it is the thesis — if semantic
merge doesn't beat line merge decisively on replayed real-world conflicts, the rest is decoration.
The human UI is late because agents are the design center and humans can read auto-rendered diffs
via the CLI in the meantime. Git *import* and the read-only *export mirror* are Phase 1, but
bidirectional Git *sync* is deliberately absent: the workflow break stays clean (§3.9) while the
ecosystem stays reachable.

---

# Part VII — Prior Art

Nobody has built this combination; every piece has been proven somewhere.

| System | What it proved | What we take | What it lacks for agents |
|---|---|---|---|
| **Git** | Content-addressing + Merkle DAGs scale; distributed VCS works | The storage substrate ideas, the concept vocabulary | Everything in Part II |
| **Pijul / Darcs** | Patch commutation is sound and eliminates ordering conflicts; conflicts can be first-class states whose resolutions are changes that never reoccur | Merge layer 1; divergence-as-state design | Line-based patches; no semantics, no intent, no platform |
| **Jujutsu (jj)** | Git's UX ceremony can be deleted while keeping the store (no staging, first-class conflicts, auto-rebase) | Working-copy-as-commit, conflict-as-object design | Still line-based, still snapshots, human-first |
| **Unison** | Content-addressing *code by AST* works; renames become metadata; identical code dedupes | Stable symbol identity, node-level addressing | Single bespoke language; no multi-language story, no platform |
| **SemanticMerge / Plastic SCM** | Commercial proof that structural merge kills spurious conflicts | Merge layer 2 validation | Discontinued; a merge *tool*, not a data model — still diffed text after the fact |
| **Difftastic / GumTree / diffsitter** | Tree-sitter CST diffing is practical across many languages | The parsing/diff substrate | Read-only visualization; no merge, no storage |
| **Mergiraf / Spork** | Structural CST merge works as one generic algorithm + tiny per-language profiles (30+ languages); validated on replayed real-world Git conflicts | Merge layer 2 architecture (GumTree matching, commutative-parent profiles, line-merge fast path); the Phase 0 benchmark methodology | A merge driver bolted onto Git after the fact — no store, no symbol identity, no intent |
| **Freestyle** | Market demand exists: agents want a structured API, not a CLI, for repo operations | The API-first platform posture | Git underneath — inherits every failure in Part II |
| **CRDTs (Automerge, Yjs)** | Conflict-free concurrent editing at scale | Real-time co-editing layer (future, for live workspace sharing) | No history semantics, no intent, wrong granularity for landed changes |
| **Google Piper + CitC / EdenFS / VFSForGit** | Virtual, lazily-materialized checkouts work at monorepo scale | Workspace materialization design | Proprietary/Git-bound; human-first |
| **Bazel / Buck remote execution** | Structured, cached, content-addressed verification results | Verifier evidence model | Build-only scope |
| **Ver. databases (Dolt, TerminusDB)** | "History as queryable database" is buildable | Query engine ambitions | Row/document granularity, not code CSTs |

The gap in the market: **intent capture at write time + verification-gated landing + agent-native
API**, combined with the proven pieces above. That combination only became necessary — and only
became possible — when the primary author of code changes stopped being human.

---

# Part VIII — Open Questions & Risks

Ordered by how much they threaten the thesis.

1. **Does structural merge win big enough on real workloads?** Phase 0 exists to answer this with
   replayed-conflict benchmarks before further investment. Risk: the win is dominated by a few
   conflict categories that simpler tools (better line-merge heuristics) could also capture.
2. **Operation capture vs. tool reality.** Agents can emit typed ops, but the world's editors,
   formatters, and codegen tools emit text. The text→ops inference fallback must be excellent, or
   mixed human/agent repos degrade to Git-with-extra-steps. This is a hard, permanent engineering
   tax.
3. **Grammar drift and language evolution.** CST storage couples the store to tree-sitter grammar
   versions. Re-parsing history under a new grammar must never change node identities. Needs a
   versioned-grammar strategy from day one. Related: many tree-sitter grammars are tuned for
   syntax highlighting (best-effort error recovery), not byte-exact round-tripping — each grammar
   must be vetted before it is trusted for merging, with fallback to text merge otherwise.
4. **Verification-gated merge assumes verifiable claims.** Many real changes have weak test
   coverage; a gate with nothing to check is theater. The trust model (§4.5) and claim taxonomy
   need care so "green" means something.
5. **Intent quality.** If agents write sloppy intent records, `why` queries and divergence
   resolution degrade. Intent needs a schema tight enough to be useful and loose enough to be
   honest — and probably verifier-linted itself.
6. **Scale of the graph.** Symbol-level history for a 10-year monorepo is orders of magnitude more
   objects than Git stores. Content-addressing dedupes aggressively, but the query engine's
   indexes are a serious database-engineering problem.
7. **Adoption chicken-and-egg.** A clean break means no network effects from Git hosting. The
   Phase 1 one-way importer and the Phase 3 "measurably better for agents" data are the wedge:
   adoption comes from agent platforms choosing it as their working store, not from humans
   migrating repos.
8. **Naming.** Decided: **Lattice**. In order theory, a lattice is precisely a structure where
   any two elements have a join — i.e., any two changes have a merge; the name states the
   project's core guarantee. Pending: proper trademark review — Lattice (HR software) and Lattice
   Semiconductor are large neighbors in adjacent categories; verify crates.io / GitHub org /
   domain before anything public. (Prior working titles "Lattice" and "Weft" were dropped for
   collisions: the classic "weave merge" algorithm term, an existing tree-sitter merge driver,
   and an AI dev-workflow CLI.) The concept vocabulary (Change, Workspace, Land, Proposal,
   Divergence, `why`) is chosen so a Git user can map every term in one sentence.
9. **Adversarial pressure on the gate.** Auto-land makes verifier definitions and land policies
   the security boundary; §3.8 is the design answer, but it needs standing red-team practice,
   not just a section in a whitepaper. The gate being gamed quietly is worse than the gate being
   down.
10. **Mirror fidelity.** The Git export mirror (§3.9) doubles the surface where rendering bugs
    become user-visible corruption. Its fidelity verifier must be merciless — trust in the mirror
    *is* trust in the exit strategy, and the exit strategy is what unlocks adoption.

---

*Document status: v0.2 — adds interop (Git export mirror), land-throughput economics, security &*
*policy model, redaction, retraction, provenance privacy, generated-artifact handling, topology,*
*and wishlist items §4.12–4.13. Next step per roadmap: Phase 0 merge-algebra prototype and*
*replayed-conflict benchmark design.*
