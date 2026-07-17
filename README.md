# Lattice

An agent-first version control & collaboration platform.

> **Thesis:** Git stores *what* changed. Agents need a system that stores *what changed, why, by whom, with what evidence* — and makes all of it queryable.

See [`RESEARCH.md`](RESEARCH.md) for the full whitepaper and [`CHECKLIST.md`](CHECKLIST.md) for the roadmap.

## Status

- **Phase 0 (algebra + benchmarks):** complete — verdict GO. See [`phase0/RESULTS.md`](phase0/RESULTS.md).
- **Phase 1 (Rust core):** complete. Content-addressed store, CST Merkle DAG, symbol table, change objects, git import/export, and a CLI + daemon.
- **Phase 2 (workspaces + 3-layer merge stack):** in progress.

## Layout

| Path | Contents |
|---|---|
| `crates/lattice-core` | Core library: store, CST, algebra, changes, git interop |
| `crates/lat` | CLI (`init`/`status`/`land`/`log`/`why`/`redact`/`import`/`mirror`) + TCP daemon |
| `phase0/` | Python prototype: merge algebra, structural merge, benchmarks |

## Build & test

Requires the pinned Rust toolchain (`rust-toolchain.toml`, currently 1.91.0).

```sh
cargo build --workspace
cargo test --workspace
```
