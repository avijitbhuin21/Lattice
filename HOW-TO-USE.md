# Lattice — Integration Guide (HOW TO USE)

This document is written for a developer or coding agent integrating **Lattice** into
another application (e.g. an IDE with multi-agent workflows). It covers installation,
the core concepts, the exact command sequences to implement, the HTTP/JSON APIs, and
the git publishing path.

Lattice is an **agent-first version control system**. Multiple agents edit
concurrently in isolated workspaces; Lattice merges their work structurally
(line merge, per-hunk strategies, and name-matched declaration composition over
the syntax tree — informed by typed operations, not a semantic proof), refuses
to land merges that break references, stores true conflicts as first-class
"divergences"
with both sides' intents, and gates every land behind verifiers. Every landed
change is continuously exported to an ordinary **git mirror**, so downstream
tooling (GitHub, CI) keeps working unchanged.

---

## 1. Installation

### Requirements
- Rust toolchain (the repo pins the version via `rust-toolchain.toml` — `rustup` picks it up automatically)
- `git` on PATH (used by the mirror and history import only — `lattice-merge`
  merges in-process and needs neither `git` nor a writable temp dir)
- Windows, macOS, or Linux

### Releases and versioning

Releases are cut as annotated git tags and published as GitHub Releases:
<https://github.com/avijitbhuin21/Lattice/releases>. The current release is
**v0.2.0**. Every crate in the workspace shares one version number.

**Always pin to a tag.** `master` moves, and the `--json` payloads are only
stable within a `schema` version.

### Build from source
```powershell
git clone --branch v0.2.0 --depth 1 https://github.com/avijitbhuin21/Lattice.git
cd Lattice
cargo build --release -p lat
```
The binary lands at `target/release/lat` (`lat.exe` on Windows).
Put it on PATH, or have your app invoke it by absolute path.

To move an existing clone onto the release:
```powershell
git fetch --tags; git checkout v0.2.0
```

### Embedding options (pick one)
| Option | How | Best for |
|---|---|---|
| **CLI binary** | ship `lat`, shell out to it | any host language (Electron/TS, Python, …) |
| **HTTP API** | run `lat serve --port 7420`, call JSON endpoints | IDE UI panels |
| **Rust library** | `lattice-core = { git = "https://github.com/avijitbhuin21/Lattice.git", tag = "v0.2.0" }` | Rust hosts; full programmatic API |
| **Merge only** | `lattice-merge = { git = "https://github.com/avijitbhuin21/Lattice.git", tag = "v0.2.0" }` | hosts that want the merge + hidden-conflict engine without the store |

Cargo resolves the package by name from the workspace at that tag, so no
`package = ` key is needed. A worked example:

```toml
[dependencies]
lattice-core = { git = "https://github.com/avijitbhuin21/Lattice.git", tag = "v0.2.0" }
```

`lattice-merge` is the pure layer: three-way structural merge and
hidden-conflict detection as functions over `&str`, no `.lat/` directory and no
on-disk format involved.

```rust
use lattice_merge::merge_file_checked;

// lang is Option<&str> — `None` skips the structural checks and line-merges only.
let r = merge_file_checked(Some("rust"), base, left, right)?;

r.is_clean();      // safe to accept unattended
r.outcome.text;    // the merged text
r.defects();       // flat labels: dangling:… / duplicate:… / arity:… / unchecked:…
```

`CheckedMerge` reports three separate defect sets that the merge *introduces*:
`hidden` (names still referenced but no longer defined), `duplicates` (a name
defined twice in one scope) and `arity` (call sites left at an argument count no
signature accepts). Checks run only on a textually clean merge — a conflicted one
already needs resolution.

It also reports `coverage: CheckCoverage { hidden, duplicates, arity }`, which
records whether each check actually *ran*. For a language outside the five
bundled grammars the parse never happens, so the sets come back empty — empty
because nothing looked, not because nothing is wrong. `is_clean()` is therefore
true only when the merge is textually clean, all three defect sets are empty,
**and** `coverage.is_complete()`. A check that could not run appears in
`defects()` as `unchecked:<name>`.

```rust
r.is_conflicted();            // textual conflict — defects() is meaningless here
r.coverage.is_complete();     // every check actually ran
```

Two traps worth stating explicitly:

- **`defects()` being empty does not mean clean.** Checks are skipped on a
  conflicted merge, so a conflict reports zero defects. Branch on `is_clean()`,
  or pair `defects()` with `is_conflicted()`.
- **`lang: None` is not a safe default.** It line-merges with no structural
  analysis at all. Prefer passing the real language and letting coverage tell you
  what could not be checked.

Also available: `merge_files_checked` (pools the checks across a whole file set,
so a signature change in one file is compared against calls in another),
`merge_file_checked_multibase` (criss-cross safety — accepts a clean result only
if every candidate base agrees), and `merge_file_checked_with` for hosts that
have their own symbol index and implement `SymbolExtractor`.

#### Bringing your own languages

`SymbolExtractor` has two required methods for hidden-conflict detection
(`defined` / `referenced`) and three optional ones that back the other two
checks. Each optional method returns `Option`, where `None` means *no opinion*
and falls back to the bundled grammar for that language. So implementing only the
two required methods still gets you full duplicate and arity coverage on the five
bundled languages; coverage is reported missing only when your extractor and the
bundled grammars both decline.

Return `None`, not `Some(vec![])`, for a language you cannot analyse — an empty
vector means *I looked and found nothing* and will be trusted. That distinction
is what keeps `coverage` honest.

```rust
use lattice_merge::{CallSite, Definition, Signature, SymbolExtractor};

impl SymbolExtractor for MyIndex {
    fn defined(&self, lang: &str, text: &str) -> BTreeSet<String> { … }
    fn referenced(&self, lang: &str, text: &str) -> BTreeSet<String> { … }

    fn definitions(&self, lang: &str, text: &str) -> Option<Vec<Definition>> { … }
    fn signatures(&self, lang: &str, text: &str)  -> Option<Vec<Signature>>  { … }
    fn call_sites(&self, lang: &str, text: &str)  -> Option<Vec<CallSite>>   { … }
}
```

You supply facts; the crate keeps the policy. The reducers that turn those facts
into defects — `duplicates_in` and `arity_mismatches_in` — are public if you want
to run them yourself.

For a whole tree at once there is `engine_b::merge_texts`, which takes base,
ours and theirs as `BTreeMap<String, String>` path→text maps:

```rust
use lattice_merge::engine_b::merge_texts;

let result = merge_texts(&base, &ours, &theirs);
result.is_clean();      // clean, structurally verified, no hidden breakage
result.merged;          // path -> merged text
result.conflicts;       // path -> marked-up text
result.structural;      // paths that got grammar-level analysis
result.unverified();    // merged paths that did NOT — line-merged only
```

`merge_texts` uses the bundled grammars only (`engine_b::LANGS`: rust,
typescript, tsx, python, javascript); it takes no extractor. Files outside that
set are line-merged and appear in `unverified()`, and `is_clean()` requires
`unverified()` to be empty. A host wanting "auto-accept what was structurally
verified, escalate the rest" reads `structural` / `unverified()` directly rather
than re-deriving the language of every path. Note that `strategies` is *not* the
mechanism for this — it reports which merge tactics fired, which correlates with
structural treatment but does not imply it.

Unlike the per-file calls, this one derives stable symbol identities from the
base itself, so it can compose a rename on one side with a body edit on the
other, and a cross-file move with an in-place edit — cases a single-file merge
has no way to see. Identities are content-derived (blake3 over path, kind, name
and body hash), so repeated calls on identical input are byte-identical. Still no
repository and no on-disk state.


### Identity
Every command records provenance. Set these per agent (defaults exist, but set them):
```powershell
$env:LAT_AUTHOR  = "agent-frontend-1"   # who
$env:LAT_SESSION = "task-1234"          # session/task grouping
```

---

## 2. Core concepts (60 seconds)

- **Change** — the commit equivalent. Carries a structured *intent* (goal,
  constraints, machine-checkable claims), typed operations, verification
  evidence, and provenance. Landed via the merge stack + gate.
- **Workspace** — a working tree per agent (`.lat/workspaces/<name>/tree`).
  `ws new` is O(1) and copies nothing (~0.05 s). `ws open` is **not** O(1): it
  materializes files, and on filesystems without working reflinks (NTFS
  included) that is a real copy — measured ~7.9 s for 37 files. Materialize only
  the paths an agent needs, or let them fault in lazily, if that cost matters.
- **Land** — integrate work into HEAD. Runs the three-layer merge
  (tree commutation → structural/CST merge with typed-op composition → verification gate).
- **Divergence** — a true conflict, stored as a first-class object with both
  sides' intents. Not a broken working tree. Resolved once, remembered forever
  (identical conflicts replay automatically).
- **Gate** — registered verifiers (build/test/lint) run against the *post-merge*
  state. Red = nothing lands. **This is the only acceptance signal** — see the
  caveat at the end of this section.
- **Mirror** — a real git repo at `.lat/mirror`, auto-exported on every land.
  One change = one commit. One-way: Lattice is the source of truth.

What merges cleanly that would conflict or silently break in git:
- rename of a function vs. edit of the same function's body
- moving a declaration to another file vs. editing its body in place
- adjacent/same-file declaration edits
- a rename on one side automatically rewrites stale callers introduced on the other side
- git's silent semantic breaks (deleted-but-still-referenced symbols) are caught, not landed

### A clean merge is not evidence of correctness

Measured on the phase-0 corpus: **18 of Lattice's clean merges differ from what
the human actually committed** (Mergiraf: 53). No CST-based merger can prove
semantic correctness — it composes edits, it does not understand them. The
hidden-conflict check catches deleted-or-renamed-but-still-referenced symbols
(9/10 on constructed cases where git is 0/10), and that is a *reference* check,
not a semantics check.

Practical consequence for unattended agent workflows: **register at least one
real verifier and treat a green gate as the only acceptance signal.** Lattice
does not silently pretend otherwise — any land with no blocking verifier behind
it carries advisory evidence named `gate:no-verifier`, visible in `lat why` and
the change graph. To refuse such lands outright, put this in `lattice-policy.json`
at the repo root (the policy is versioned in the tree, so changing it is itself
gated by the old policy):

```json
{ "require_verifier": true }
```

Which paths actually run the gate:

| Path | Gate |
|---|---|
| `lat ws land`, `lat resolve`, `lat retract` | yes — verifiers run on the post-merge state |
| `lat propose` / proposal land | yes |
| `lat run -- <cmd>`, `lat sync`, federation pull | yes |
| `lat land` (primary working dir) | **no** — a direct snapshot land is not gated; it is recorded as `gate:no-verifier`. Use `lat verify` afterwards, or work through a workspace. |
| `lat import` (git) | no — imported history is taken as given |

Layer 2 (the structural merge) resolves ~10.7% of cases a line merge cannot —
useful, but it is not the thing keeping you safe; the gate is.

---

## 3. Repository lifecycle

```powershell
cd your-project
lat init                     # creates .lat/, lands the initial snapshot
lat status                   # working tree vs HEAD, with inferred typed ops
lat land -m "goal here"      # land the primary working dir as a change
lat log                      # history (use --full for prose + diff)
```

Register verifiers (the gate) once per project:
```powershell
# .lat/config.json — verifiers run against the post-merge state; inputs are
# globs used for evidence caching (unchanged inputs = cache hit, no re-run).
{
  "verifiers": [
    { "name": "build", "cmd": "cargo check", "inputs": ["src/**"] },
    { "name": "tests", "cmd": "cargo test --quiet", "inputs": ["src/**", "tests/**"] }
  ]
}
```

Verifiers execute in `.lat/gate/tree` — a persistent materialization of the
post-merge state, synced incrementally (only changed paths are rewritten), so
land cost tracks the changed-file count and not the size of the repo. Build
artefacts left there (`target/`, `node_modules/`) survive between lands and make
verifiers incremental too. Anything the gate itself modifies is restored on the
next land, so do not treat it as a scratch directory.

---

## 4. The multi-agent workflow (implement this loop)

This is the canonical loop your IDE should drive for each agent:

```powershell
# 1. one workspace per agent — `ws new` is O(1), no copying
lat --json ws new agent-a
lat --json ws open agent-a           # materializes files (a real copy on NTFS — see §2)

# 2. the agent edits files inside its tree dir (normal file I/O)
#    .lat/workspaces/agent-a/tree/src/...

# 3. inspect what the agent changed
lat --json ws status agent-a

# 4. land through the merge stack + gate
lat --json ws land agent-a -m "Add retry logic to the uploader"
```

### `--json` is the integration contract

Pass the global `--json` flag to any command below and it prints exactly one
JSON object on stdout instead of prose. Every object carries the envelope:

```json
{"schema": 1, "command": "ws land", "ok": true, "outcome": "landed", "change_id": "…"}
```

`schema` is the payload version — fields are only ever *added* within a
version, never renamed or removed. `command` is the subcommand path as
invoked. Parse these fields; **prose output is not a stability contract, and
neither is stdout when `--json` is absent.**

| Command | Key fields |
|---|---|
| `init` | `root`, `change_id`, `mirror_commits` |
| `status` | `clean`, `added[]`, `modified[]`, `deleted[]`, `ops[]`, `workdir_drift[]` |
| `land`, `ws land`, `resolve --done`, `retract`, `run` | `outcome`, `change_id` \| `divergence_id`, `gate[]`, `mirror_commits`, `workdir_updated[]`, `workdir_deleted[]`, `workdir_skipped[]` |
| `log` | `changes[]` of `change_id`, `goal`, `author`, `when_unix`, `runtime` (`--full` adds `prose`, `unified_diff`) |
| `why <symbol>` | `symbol`, `changes[]` of `change_id`, `goal`, `touches[]` |
| `ws new`, `ws list`, `ws open`, `ws status` | `workspace`, `base`, `materialized`, `tree_dir`, `clean`, `changed[]`, `deleted[]` |
| `propose`, `prop list`, `prop land` | `proposal_id`, `status`, `landed_as`, `outcome`, `reasons[]`, `red_verifiers[]` |
| `div list`, `div show`, `resolve` | `divergence_id`, `status`, `conflicts[]`, `hidden[]`, `resolution_dir` |

`outcome` is one of `landed`, `diverged`, `gate_failed`, `needs_review`,
`no_changes`. `gate[]` entries are `{"name": …, "status": "green"|"red",
"advisory": bool}`. On an operational error the object is
`{"schema": 1, "command": …, "ok": false, "error": "<message>"}` and the exit
code is `1`.

### Exit codes

| Exit code | `outcome` | Meaning | Next step |
|---|---|---|---|
| `0` | `landed` | merged + gate green. Mirror auto-exported. **Primary working dir auto-syncs** to the new HEAD (locally-edited files are listed in `workdir_skipped` and persisted — `lat status` keeps showing them in `workdir_drift` until reconciled). | nothing |
| `2` | `diverged` | true conflict, stored first-class as `divergence_id` | run the resolve flow (§5) |
| `3` | `gate_failed` | a verifier failed on the post-merge state (see `gate[]`) | fix, land again |
| `4` | `needs_review` | policy holds the proposal for review (see `reasons[]`) | review, then `lat prop land` |
| `1` | — (`ok: false`) | operational error (nothing to land, bad args, corrupt state) | fix the invocation |

The same codes apply to `lat land`, `lat prop land`, `lat resolve --done`,
`lat run` and `lat tx commit`.

Concurrency is safe by construction: every mutating command takes an exclusive
advisory lock on `.lat/lock` for the whole transaction (merge, gate, HEAD write,
log append, mirror export), so N agents landing at once serialize instead of
interleaving.

Run any number of agents concurrently — each in its own workspace. Lands are
serialized by the store; concurrent edits compose semantically wherever the
typed-op algebra proves they commute.

Cleanup: `lat ws rm agent-a` or `lat ws gc` for idle workspaces.

---

## 5. Divergence resolution flow

When a land diverges (this is the "two agents edited the same context" case):

```powershell
lat div list                          # all divergences + status
lat div show <id>                     # both sides' goals, conflicted paths

lat resolve <id>                      # materializes conflicts into .lat/resolve/<id>/
#   -> each conflicted file contains diff3 markers (<<<<<<< / >>>>>>>)
#   -> INTENTS.txt states BOTH sides' goals — give this to the resolving agent

# the agent edits the files to their merged form (all markers removed), then:
lat resolve <id> --done -m "resolve: combine retry logic with new size limits"
```

The resolution lands as a normal change (through the gate), the divergence is
marked `resolved`, the primary working dir syncs, and every individual conflict
resolution is remembered — the same conflict never has to be resolved twice.

---

## 6. Publishing to git

Every land already exports to the mirror. To publish:

```powershell
# first time — pass the remote URL (stored as `origin` in the mirror):
lat mirror --push https://github.com/you/your-project.git

# after that:
lat mirror --push            # defaults to origin

# CI fidelity check — mirror checkout is byte-identical to Lattice HEAD:
lat mirror --verify
```

Rules:
- **One-way.** Never commit directly into `.lat/mirror`. Lattice is the source of truth.
- Don't `git init` the working directory itself — the mirror **is** your git repo.
- To seed Lattice from an existing git project: `lat import <path-to-git-repo>` (one-time).

---

## 7. HTTP API (for IDE panels)

```powershell
lat serve --port 7420        # web UI + JSON API on 127.0.0.1
```

| Endpoint | Returns |
|---|---|
| `GET /api/changes` | history list (goal, author, evidence badges, retracts/resolves links) |
| `GET /api/change/:id` | full change: intent, provenance, evidence, typed ops, prose + unified diff |
| `GET /api/proposals` · `GET /api/proposal/:id` | PR-like pages; detail includes `ops` (typed-op summary) and `files` (per-file base/new text for side-by-side rendering) |
| `POST /api/proposal/:id/land` `{ "override_review": bool }` | land through gate + policy |
| `POST /api/proposal/:id/reject` `{ "reason": "..." }` | reject |
| `GET /api/divergences` · `GET /api/divergence/:id` | conflicts with both intents + marked files |
| `POST /api/divergence/:id/resolve` `{ "goal": "...", "files": { "path": "resolved content" } }` | land a resolution |
| `GET /api/search?q=...&k=15` | semantic code search over the store's own index |
| `GET /api/knowledge` | durable project facts (see §8) |
| `GET /api/trust` | per-author track records |
| `GET /api/advisory` | metric trends / worsening changes |

Id parameters accept unique prefixes. The bundled web UI at `/` renders all of
this (changes, proposals with side-by-side diffs, divergence resolution forms).

There is also a local daemon (`lat daemon start`) exposing a line-delimited
JSON protocol over TCP for event subscriptions and agent presence — useful for
live IDE updates (`lat events` reads the same stream one-shot).

---

## 8. Useful extras for agents

```powershell
lat outline src/lib.rs               # declaration signatures only (cheap context)
lat def <symbol>   /  lat refs <symbol>
lat why <symbol>                     # which changes touched this symbol and why
lat search "where is retry logic" -k 10
lat know set uploader-limit "Max upload is 50MB, enforced in uploader.rs" --tag infra
lat know list --find upload
lat run -- cargo fmt                 # capture a command's file delta as one atomic change
lat retract <change-id> -m "broke prod"   # first-class undo: lands the inverse
lat query --author agent-a --limit 20
```

Proposals (optional review flow): `lat propose <workspace> -m "goal" --claim "verifier:tests"`
creates a reviewable proposal instead of landing directly; green claims can
auto-land (`lat proposal` subcommands, or the HTTP API above).

---

## 9. Known limitations (current build)

- `lat sync` works between **local** stores only; no network transport yet. Single-machine use is fully supported — publish via the git mirror.
- Capability tokens are not cryptographically signed yet — single-user/trusted-machine assumption.
- Verifiers run un-sandboxed (trusted-repo assumption).
- File-rename vs. content-edit diverges conservatively (safe, but manual) — git's rename detection is better at this one case.
- Paths are stored **case-sensitively** (`Foo.rs` and `foo.rs` are two entries). On a case-folding filesystem (NTFS, default APFS/HFS+) they cannot both exist on disk, so materialization *refuses* rather than silently collapsing them — the canonical form stays as-authored, the guard is at the write boundary.
- A clean structural merge is not a correctness proof — see §2. Run a gate.
- Not on crates.io yet; consume via the git dependency above or the built binary. `lattice-merge` is publish-ready (`cargo package -p lattice-merge` succeeds standalone). `lattice-core` **cannot** publish under that name — it is already taken on crates.io by an unrelated lattice/graph library — so it would need renaming first.

## 10. Verifying your integration

```powershell
cargo test --workspace                                             # full suite (162 tests, all green)
cargo run -p agent-bench --bin lat-bench -- run crates/agent-bench/scenarios
```
The benchmark replays scripted multi-agent scenarios through both Lattice and
git and prints auto-integration / safety scores side by side. A useful smoke
test for your integration is scenario-08-style: two agents editing the same
function body → one lands, one diverges → resolve via §5 → both intents in HEAD.
