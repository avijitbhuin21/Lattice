# Phase 0 — Merge Algebra Specification

> Deliverable for CHECKLIST Phase 0, items 1–2: the typed operation set and the commutation
> rules between operation types. This is the formal object the prototype implements and the
> property-based tests validate. Scope note: Phase 0 models declarations at symbol granularity
> (the algebra layer); full CST-node granularity arrives with the real store in Phase 1.

## 1. State model

A **state** `S` is a forest of declarations:

```
Decl {
  id:    stable identity (opaque, never reused — survives rename & move)
  scope: id of parent scope (file ids are roots)
  name:  visible name (unique per scope — well-formedness invariant)
  body:  opaque content
  refs:  set of Decl ids the body references (reference edges by IDENTITY, not name)
}
```

Well-formedness invariants (checked after every operation):
- **W1** no two declarations in one scope share a `name`
- **W2** every `scope` and every element of `refs` is a live id (no dangling edges)
- **W3** scope graph is acyclic

The prototype also carries **text files** (for the fallback op): `TextFile { file_id, lines }`.

## 2. The operation set

| Op | Signature | Preconditions | Effect |
|---|---|---|---|
| `AddDecl` | `(id, scope, name, body, refs)` | `id` fresh; `scope` live; `name` free in scope; `refs` live | new declaration |
| `DeleteDecl` | `(id)` | `id` live; no live decl references `id`; scope has no children | remove declaration |
| `ModifyBody` | `(id, new_body, new_refs)` | `id` live; `new_refs` live | replace body + reference edges |
| `Rename` | `(id, new_name)` | `id` live; `new_name` free in its scope | metadata edit only — refs are by id, so nothing else changes |
| `Move` | `(id, new_scope)` | `id` live; `new_scope` live; name free in target; no cycle | reparent |
| `EditText` | `(file, region, new_lines, names_mentioned)` | file exists; region valid | fallback op: opaque line edit; carries the set of declaration *names* the new text mentions |

Composite refactorings (`extract`, `inline`, `add-param`) are sequences of the above; they get
first-class op types in Phase 1 when capture-at-write-time exists. `EditText` is the
lower-confidence tier of §3.3.2: it interacts with typed ops by *name*, not identity.

## 3. Commutation

`commute(a, b)` is true iff both orders `a;b` and `b;a` are applicable and yield identical
states. The prototype's predicate is deliberately **conservative**: it may return false for a
pair that happens to commute (safe — creates an unnecessary divergence), but must never return
true for a pair that doesn't (unsound — silent mis-merge). Property tests enforce the sound
direction exhaustively.

### 3.1 The commutation matrix

Notation: `x`, `y` are distinct ids; `s` a scope. Ops on the **same id** commute only for the
aspect-disjoint pairs `{Rename, ModifyBody}` (name vs content — the flagship) and
`{ModifyBody, Move}` (content vs location); all other same-id pairs diverge unless byte-identical
(identical ops are the same op — deduplicated, applied once). ✓ = commute, ✗ = divergence,
cond = conditional.

| ↓a \ b→ | AddDecl(y) | DeleteDecl(y) | ModifyBody(y) | Rename(y) | Move(y) | EditText(g) |
|---|---|---|---|---|---|---|
| **AddDecl(x)** | cond A1 | cond A2 | cond A3 | cond A4 | cond A5 | cond E1 |
| **DeleteDecl(x)** | — | ✓ | cond D1 | ✓ | cond D2 | cond E2 |
| **ModifyBody(x)** | — | — | ✓ | ✓ | ✓ | cond E3 |
| **Rename(x)** | — | — | — | cond R1 | cond R2 | cond E4 |
| **Move(x)** | — | — | — | — | cond M1 | cond E3 |
| **EditText(f)** | — | — | — | — | — | cond E5 |

(Matrix is symmetric; lower triangle mirrors upper.)

**Conditions:**
- **A1** — commute unless same `(scope, name)` (collision) or one adds the scope the other targets.
- **A2** — commute unless `x.refs ∋ y` (**the hidden-conflict rule**: adding a reference to a
  declaration the other side deletes) or `y` is `x`'s scope.
- **A3** — commute unless `ModifyBody(y).new_refs ∋ x`... (no: refs to a *new* id impossible) —
  actually: always ✓ except when `x.scope == y` weirdness is excluded by W3; kept conditional
  only for name capture via `EditText` interplay; typed-vs-typed here is ✓.
- **A4** — commute unless `Rename(y).new_name == x.name` in the same scope (collision).
- **A5** — commute unless `Move(y)` lands in `x.scope` with `y.name == x.name` (collision).
- **D1** — ✗ always: delete vs modify of the same id is the classic delete/edit divergence;
  for distinct ids ✓ unless `ModifyBody(y).new_refs ∋ x` (hidden conflict).
- **D2** — ✓ for distinct ids unless `Move(y)` targets scope `x` (moving into a deleted scope).
- **R1** — distinct ids: commute unless both target the same scope with the same `new_name`
  (rename/rename collision). Same id: ✗ unless identical target.
- **R2** — commute unless `Move(y)` brings `y` into `x`'s scope where `x`'s new name == `y.name`.
- **M1** — distinct ids: commute unless both land in one scope with colliding names. Same id:
  ✗ unless identical target.
- **E1–E4** — `EditText` vs typed op: commute iff different files, OR same file and the region
  doesn't overlap the typed op's declaration span AND the op is not a `Rename`/`Delete` whose
  old name ∈ `names_mentioned` (name-space interaction of the lower-confidence tier: text that
  mentions a name the other side renamed or deleted is a **hidden conflict**, surfaced).
- **E5** — two `EditText`s commute iff different files; within one file the prototype decides by
  **two-order simulation** (both orders applicable and confluent) — content-anchored blocks make
  this decidable, and junction effects (a replacement recreating the other op's anchor at a seam)
  make purely syntactic disjointness rules unsound. Phase 1 replaces this with Pijul-style
  position anchors.

**Contexts:** cross-pair commutation is evaluated with each op's attributes read from its own
change's prefix state (the light form of patch contexts): a `Move` after a `Rename` in the same
change claims the *renamed* name. Property testing (T2) falsified the base-state-only variant.

### 3.2 Flagship consequences (what Git gets wrong, by rule)

1. `Rename(x) ⇄ ModifyBody(x)` **commutes** — rename is metadata, body edits ride along.
   Git: guaranteed textual conflict on the signature line.
2. `AddDecl` + `AddDecl` in one scope **commutes** (distinct names) — two functions added to
   adjacent regions. Git: textual conflict.
3. `DeleteDecl(y) ⇄ ModifyBody(x, refs∋y)` is a **divergence** even across files — the caller
   added a call to a function the other side deleted/renamed. Git: clean merge, broken build.

### 3.3 Changes and merge

A **change** is an ordered op list `A = [a₁…aₙ]` from base state `S`.

```
merge(S, A, B):
  divergences = { (a,b) | a∈A, b∈B, ¬commute(a,b) }
  if divergences = ∅ :  result = apply(apply(S, A), B)     # theorem: = apply(apply(S,B),A)
  else               :  Divergence objects carrying both ops (both intents), remainder applies
```

### 3.4 Theorems under property test

- **T1 Soundness:** `commute(a,b)` ⟹ `apply(apply(S,a),b) = apply(apply(S,b),a)` for every
  reachable `S` where both orders are applicable.
- **T2 Merge commutativity:** `merge(S,A,B) = merge(S,B,A)` (state and divergence set).
- **T3 Merge associativity:** for pairwise-commuting `A,B,C`: any application order yields one state.
- **T4 Hidden-conflict detection:** every delete/rename ⇄ reference-introduction pair is
  reported as a divergence, never silently merged (including via `EditText` name mentions).

## 4. Structural merge layer (CST level, real files)

For real Rust/TypeScript files the prototype implements the §3.4 stack's layers 1–2 as:

1. **Fast path:** classic 3-way line merge (`git merge-file` semantics). Clean ⇒ done.
2. **Per conflict hunk**, parse base/left/right with tree-sitter and attempt, in order:
   - **identical-change** — both sides made the same edit ⇒ take it;
   - **formatting-only** — one side is CST-equal to base (whitespace/layout only) ⇒ take the other;
   - **commutative-context insertion** — both sides inserted distinct siblings into a
     commutative parent (language profile below) ⇒ union, base order then left then right;
   - **disjoint-declaration edits** — the sides' edits touch different named declarations ⇒ compose;
   - otherwise ⇒ **true conflict** (report, with both hunks).
3. Any parse failure of base/left/right ⇒ fall back to line merge verbatim (never worse than Git).

**Language profiles (commutative parents):**
- Rust: `source_file`, `declaration_list` (mod/impl/trait bodies), `enum_variant_list`,
  `field_declaration_list`, contiguous `use_declaration` runs.
- TypeScript: `program`, `class_body`, `interface_body`, `enum_body`, contiguous `import_statement` runs,
  `object` members when keys differ.

**Benchmark categories (Mergiraf-compatible):** `Exact` (byte-equal to the human-committed
merge), `Format` (CST-equal, layout differs), `Differ` (clean merge, structurally different from
what humans committed), `Conflict` (we still conflict), `Parse` (grammar failure ⇒ line fallback),
`Panic` (crash). Success metric: `Exact + Format` over files Git conflicts on; risk metric: `Differ`.
