# Lattice Editor Bridge (VS Code)

A thin bridge that lets human editors emit **typed Lattice operations** for
the big-win refactors instead of anonymous text diffs (Phase 3, §"human
editor bridge"):

- `Lattice: Rename Symbol (typed op)` — calls `lat edit rename <file> <old> <new> --refs`,
  landing a change whose recorded operation is a real `Rename` (identity
  preserved, references rewritten repo-wide).
- `Lattice: Move Declaration to File (typed op)` — calls `lat edit move`.

Phase 6 adds the human-facing read side (IDE integration for humans):

- `Lattice: Outline Current File` — `lat outline` (signatures only).
- `Lattice: Definition / References of Symbol at Cursor` — `lat def` / `lat refs`.
- `Lattice: Semantic Search` — `lat search` over the store-maintained index (§4.2).
- `Lattice: Project Knowledge` — `lat know list` (§4.3 onboarding-as-a-query).
- `Lattice: Open Human View` — starts `lat serve` in a terminal and opens the
  web UI (changes / proposals / divergences / dashboards).

Ordinary saves still work: they are structurally diffed into ops best-effort
at land time (Phase 1 inference). The bridge exists so the highest-value
intents are captured losslessly at write time.

## Install (development)

```
code --install-extension editor-bridge/vscode-lattice  # or symlink into ~/.vscode/extensions
```

Requires the `lat` binary on PATH and an initialized Lattice repository.

> Status: functional scaffold — exercised manually, not covered by CI (the
> `lat edit` machinery underneath it is fully tested in
> `crates/lattice-core/tests/phase3.rs`).
