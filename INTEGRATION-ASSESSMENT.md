# Lattice v0.2.0 — integration re-review for Rustic

Second pass, against `4c6566c` (tag `v0.2.0`), after the P0–P3 work. Reviews the
updated `HOW-TO-USE.md` and answers one question: **can Rustic use Lattice to make
concurrent agentic edits safer, faster and more reliable, and how realistic is it?**

Everything below marked *measured* was re-run on this machine today. Everything
marked *read* was confirmed in the working tree.

---

## Verdict

The answer splits cleanly, and the split is the whole point:

- **`lattice-merge` — yes, and it's close to ready.** It is now a genuinely separable,
  permissively-licensed, dependency-light crate whose *checks* are exactly the
  capability Rustic lacks. One real defect blocks the hot path (§4), and it's a
  2–3 day fix. Recommended: **adopt the check functions, not the whole crate** (§6).
- **`lat` the VCS — still no, for the same reason as last time.** The per-node object
  store is unchanged. `init` 92 s and `land` 10 s on a *37-file* repo, 997 objects
  per source file, 17.3× size amplification (§3). Embedding it would also give each
  Rustic project a third object store alongside git and `file_history`.

The good news is that the second answer no longer matters much. The v0.2.0 crate
split means Rustic can take the valuable part without the store.

---

## 1. What v0.2.0 actually fixed

Confirmed by reading the tree, not by trusting the doc:

| Item | Status | Evidence |
|---|---|---|
| P0.1 single-writer lock | **done** | `lockfile.rs`, `fs4::FileExt`, one exclusive lock on `.lat/lock`, re-entrant per thread |
| P0.2 on-disk format version | **done** | `format.rs` `FORMAT_VERSION = 1`, migration registry, `repo.rs:68` writes it, `hardening.rs` tests newer-version refusal |
| P0.3 exit codes | **done** | `0/2/3/4/1` documented and distinct |
| P0.4 `.gitignore` respected | **done** | `snapshot.rs:25 ingest_walker` uses `ignore::WalkBuilder`; test covers nested ignores, negation (`!dist/keep.me`) and oversize skip |
| P0.6 workdir drift persisted | **done** | surfaced in `status` as `workdir_drift[]` |
| P1.2 warm `status` | **done** (undocumented) | **measured 16.3 s → 0.03 s** |
| P1.3 incremental gate tree | **done** | persistent `.lat/gate/tree`, only changed paths rewritten |
| P2.1 `--json` contract | **done** | versioned envelope, `schema`/`command`/`ok`/`outcome`, per-command field table |
| P2.5 `lattice-merge` split | **done** | own crate, no store dependency |
| P2.6 tree-sitter 0.26 | **done** | now matches Rustic's pin exactly — one runtime, no duplicate grammars (verified by building) |
| P3.2 `.tsx` grammar | **done** | own registry entry |
| P3.3 hidden-conflict extraction | **done, and extended** | pure, plus new `duplicates` and `arity` checks |
| P3.4 / P4.3 / P4.4 doc honesty | **done** | `ws open` cost, the `Differ` risk, and the 10.7% solve rate are all stated plainly now |
| **P1.1 object store** | **not done** | `cst.rs:99/117/125` still `store.put(&Object::Node(..))` per node |
| P2.2 identity as parameters | not done | still `LAT_AUTHOR`/`LAT_SESSION` env vars |
| P2.3 daemon push | not done | still polling |
| P2.4 local-surface auth | not done | no token |

This is a lot of real work, and the P0 tier — the part that risked user data — is
genuinely closed. Credit where due: the doc is also markedly more honest than v0.1,
and §2's "a clean merge is not evidence of correctness" is the right thing to lead with.

---

## 2. `HOW-TO-USE.md` — corrections needed

Six things the updated doc still gets wrong or omits. The first is the important one.

1. **`lattice-merge` is not pure, and the doc's central claim about it is false.**
   §1 says it offers "three-way structural merge and hidden-conflict detection as
   functions over `&str`, no `.lat/` directory and no on-disk format involved."
   In fact `linemerge.rs:23` **spawns `git merge-file --diff3` as a subprocess** and
   writes three temp files under `%TEMP%` on *every* merge. So the crate requires
   `git` on PATH and a writable temp dir. §1's Requirements says `git` is "used by
   the mirror and history import" — it is used by every single merge. Fix the code
   (§4) or, at minimum, the claim.

2. **The single-file check silently misses the cross-file case.**
   `hidden_conflicts_with` intersects only the file set it is handed, so
   `merge_file_checked` detects **intra-file** dangling references only. The headline
   agent scenario — agent A deletes a symbol in `a.rs`, agent B adds a call in `b.rs` —
   is *not* caught by the single-file call. The doc introduces `merge_file_checked`
   first and mentions `merge_files_checked` as a convenience ("pools the checks");
   that ordering is backwards. Say plainly that the set-wise variant is the correct
   default and the single-file one is a narrow special case.

3. **`SymbolExtractor` only overrides one of the three checks.**
   `merge_file_checked_with` passes the extractor to `hidden_conflicts_with`, but
   calls `new_duplicate_definitions(lang, ..)` and `new_arity_mismatches(lang, ..)`,
   which take no extractor and use Lattice's own grammars. So a host that supplies an
   extractor for a language Lattice has no grammar for gets `duplicates` and `arity`
   **silently empty**, while `is_clean()` still returns true. That is a false-negative
   safety signal. Either thread the extractor through both checks, or document the
   limitation and have the checks return `Option` so callers can tell "no defects"
   from "not analysed".

4. **No performance numbers, still.** IMPROVEMENTS P4.4 asked for these and §9 is the
   right home. `init` 92 s, `land` ~10 s on 37 files, ~1000 objects and 17× size
   amplification per source file are decision-changing facts for an integrator.
   Omitting them is the one place the doc is still selling rather than describing.

5. **§10's "162 tests, all green" is unverified here.** I did not run the suite, so I'm
   not disputing it — but the previous doc's test count was wrong twice, so it's worth
   pinning to `cargo test --workspace` output rather than a hand count.

6. **`ws open` guidance is honest but incomplete.** §2 correctly says it's a real copy
   on NTFS, then §4 tells the integrator to call it per agent anyway. Given 37 files
   cost 7.9 s, the loop as written doesn't scale. Either document a
   materialize-only-what-you-need call, or say the loop is illustrative.

---

## 3. Measured, today

Release build, 37 Rust files, 733.7 KB, Windows/NTFS:

| Operation | v0.1 (295 KB corpus) | v0.2.0 (734 KB corpus) | P1.1 target | |
|---|---|---|---|---|
| `lat init` | 85–97 s | **92 s** | < 10 s @ 1500 files | ✗ |
| `lat status` cold | 13.4 s | **0.04 s** | — | ✓ |
| `lat status` warm | 16.3 s | **0.03 s** | < 1 s | ✓✓ |
| `lat land` (one line) | 26.4 s | **9.99 s** | < 2 s | ✗ |
| Objects | 20,654 | **36,878** | O(files) | ✗ |
| Store size | 6.8 MB (23×) | **12.36 MB (17.3×)** | < 2× | ✗ |
| Objects per source file | ~558 | **997** | — | ✗ |

`status` is a genuine and large win — that was the fix I most expected to be
impossible without touching the store, and it landed. But `init` is unchanged, `land`
is still ~10 s for a one-line edit on a toy repo, and object count is still O(nodes).
Note the corpus here is 2.5× the old one, so `init` did improve per byte; in absolute
terms it is still two orders of magnitude off what an IDE can call.

**The acceptance criteria in IMPROVEMENTS P1.1 are still the right gate, and three of
the five are still failing.**

---

## 4. The one blocking defect in `lattice-merge`

*Measured:* **41 ms per `merge_file_checked` call** on a 10-line file, against
**0.05 ms per tree-sitter parse** of the same text. Parsing is 0.1% of the cost.

The cause is `linemerge.rs:23-43`: every merge creates a temp directory, writes
`base`/`left`/`right`, spawns `git merge-file`, reads stdout, and deletes the directory.
It happens on the **fast path** — before any language handling — so even a trivially
clean merge pays full process-spawn cost.

Why this blocks Rustic specifically:

- Rustic would call this at the file-write choke point, on every agent write. At 41 ms
  a 300-file changeset is ~12 s of pure overhead, and N concurrent agents multiply it.
- Process spawn and temp-file I/O are the two most expensive things on Windows, and
  Defender scans the temp writes.
- It makes a *library* depend on an external binary's presence and version.

**Fix:** do the 3-way line merge in-process. `diffy` and `gix-merge` are both
`MIT OR Apache-2.0` and both expose base/left/right → merged-with-markers. Expect
41 ms → well under 1 ms, and `uuid` drops out of the dependency list. **~2–3 days**,
and it is the single highest-leverage change left in the project.

---

## 5. What works, verified end to end

A probe crate depending on `lattice-merge` by path, built standalone (31 s, tree-sitter
0.26.11, no duplicate grammar crates):

```
base : fn helper(..); fn alpha() { helper(1) }; fn beta(); fn gamma()
left : agent A deletes `helper` AND its only caller  (self-consistent)
right: agent B edits `gamma` to call `helper(3)`     (self-consistent)
```

Result:

```
status    : Clean            <- git accepts this merge
is_clean  : false
defects   : ["dangling:helper"]
merged    : fn gamma() -> i32 { helper(3) }   with `helper` gone
```

This is the failure mode that matters for Rustic: two individually-correct agent edits
compose into code that does not compile, and every line-based VCS merges it clean and
green. Lattice catches it, in 41 ms, through a public API, with no `.lat/` anywhere.
That is a real capability and it is worth having.

---

## 6. Recommended integration for Rustic

**Take the checks, not the merge.** The check functions are pure, fast and public:
`hidden_conflicts_with`, `duplicate_definitions` / `new_duplicate_definitions`,
`arity_mismatches` / `new_arity_mismatches`. None of them touch `line_merge`, so none
of them spawn a process. Rustic does its own line merge with `gix-merge` or `diffy`
(in-process, sub-millisecond) and then asks `lattice-merge` whether the *result* is
structurally sound.

This sidesteps §4 entirely, needs no upstream change, and keeps Rustic's dependency
surface at one small permissive crate.

| Step | Work | Effort |
|---|---|---|
| 1 | Add `gix-merge` (or `diffy`); 3-way line merge at the `file_ops.rs` write choke point, inside the existing `file_lock`, base = the task's opening `file_history` snapshot | ~1 wk |
| 2 | Add `lattice-merge`; run the three checks over the merged file **set** per task | ~3 d |
| 3 | Implement `SymbolExtractor` over `crates/rustic-agent/src/index/` so the check spans the whole project and all Rustic's languages, not Lattice's five | ~4 d |
| 4 | Surface defects to the agent as a tool error it can act on (`dangling:helper` → re-read and fix), not a silent log line | ~2 d |
| 5 | Verifier gate on task completion, reusing the existing terminal/command infrastructure | ~1 wk |

**~3.5 weeks**, no `.lat/`, no second VCS, no store migration, nothing irreversible.
Steps 1 and 5 are worth doing regardless of Lattice — they're the parts that actually
make concurrent agent edits safe. Steps 2–4 are where Lattice earns its place, and
they're the cheap ones.

Note step 3 is doing real work, not glue: it lifts the check from Lattice's 5 grammars
to Rustic's full language coverage, and from single-file to project-wide. Per §2 item 3,
only the `hidden` check will honour the injected extractor until upstream threads it
through the other two.

---

## 7. Upstream asks, in priority order

1. **In-process line merge** (§4) — 2–3 d. Unblocks embedding in a hot path and makes
   the "pure crate" claim true.
2. **Thread `SymbolExtractor` through the `duplicates` and `arity` checks** (§2.3) — 1–2 d.
   Currently a silent false-negative for any host-supplied language.
3. **Doc corrections** (§2) — 1 d. Especially the `git` runtime dependency and the
   single-file vs set-wise distinction.
4. **P1.1, the object store** — unchanged from IMPROVEMENTS, and now the *only* thing
   standing between `lat` and being a usable VCS. Everything else on that list is done
   or minor. If `lat`-as-a-product matters, this is the whole remaining project; if
   `lattice-merge`-as-a-library matters, it's irrelevant.
5. Publish `lattice-merge` to crates.io. It's ready (`cargo package` succeeds) and the
   `lattice-core` name collision doesn't block it.

---

## 8. Honest summary

The project did the work asked of it everywhere except the one place that was called
the blocker, and in exchange produced something more useful than the original plan:
a small pure crate that detects a class of concurrent-edit bug that neither git nor
Mergiraf catches. For Rustic, that crate is worth adopting and the VCS is not.

`lat`'s remaining gap is not a tuning problem and won't close incrementally — 997
objects per source file is an architecture, and it needs the P1.1 redesign or nothing.
Whether that's worth doing depends on whether `lat` is meant to be a product or a
vehicle for `lattice-merge`. The v0.2.0 split quietly made the second option viable,
which may be the most valuable thing in this release.
