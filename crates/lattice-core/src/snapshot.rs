//! Snapshot engine: working directory -> content-addressed trees, and
//! structural diff between snapshots -> typed operations.

use crate::algebra::Op;
use crate::cst::{ingest_file, materialize_file};
use crate::hash::Hash;
use crate::object::{EntryKind, Object, TreeEntry};
use crate::store::Store;
use crate::symbols::{extract_decls, RawDecl, SymbolEvent, SymbolTable};
use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const SKIP_DIRS: &[&str] = &[
    ".lat", ".git", "target", "node_modules", ".rustic", "venv", ".venv",
    ".hypothesis", ".pytest_cache", "__pycache__",
];

/// Files at or above this size are never ingested.
pub const MAX_FILE_BYTES: u64 = 50 << 20;

/// Build the ingestion walker: `.gitignore`, nested ignore files, negations
/// and global excludes are honoured, with `SKIP_DIRS` as an always-deny layer
/// on top and `.lat/ignore` as a Lattice-specific extra ignore file.
fn ingest_walker(dir: &Path) -> ignore::Walk {
    let mut builder = ignore::WalkBuilder::new(dir);
    builder
        .hidden(false)
        .parents(true)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .require_git(false)
        .follow_links(false)
        .sort_by_file_path(|a, b| a.cmp(b))
        .filter_entry(|e| {
            !(e.file_type().is_some_and(|t| t.is_dir())
                && e.file_name()
                    .to_str()
                    .is_some_and(|n| SKIP_DIRS.contains(&n)))
        });
    let extra = dir.join(".lat").join("ignore");
    if extra.is_file() {
        builder.add_ignore(extra);
    }
    builder.build()
}

/// True when a walked entry is a file small enough to ingest.
fn ingestable(entry: &ignore::DirEntry) -> Result<bool> {
    if !entry.file_type().is_some_and(|t| t.is_file()) {
        return Ok(false);
    }
    Ok(entry.metadata()?.len() <= MAX_FILE_BYTES)
}

/// A flattened snapshot: repo-relative path -> (kind, file object hash).
pub type FileMap = BTreeMap<String, (EntryKind, Hash)>;

/// Ingest a working directory into the store; returns the flattened map.
pub fn snapshot_dir(store: &Store, dir: &Path) -> Result<FileMap> {
    let mut files = FileMap::new();
    for entry in ingest_walker(dir) {
        let entry = entry?;
        if !ingestable(&entry)? {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(dir)?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = std::fs::read(entry.path())?;
        let name = entry.file_name().to_string_lossy();
        let (kind, hash) = ingest_file(store, &name, &bytes)?;
        files.insert(rel, (kind, hash));
    }
    Ok(files)
}

/// Stat-cache entry for the repo-level snapshot cache (monorepo fast path).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SnapStatEntry {
    pub size: u64,
    pub mtime_ms: u128,
    pub kind: EntryKind,
    pub hash: Hash,
    /// Wall-clock ms when recorded; a file whose mtime is not strictly older is
    /// racily-clean and must be re-read (see workspace::StatEntry).
    #[serde(default)]
    pub recorded_ms: u128,
}

/// What a cached snapshot actually did — the monorepo perf instrument.
#[derive(Clone, Copy, Debug, Default)]
pub struct SnapshotStats {
    pub files: usize,
    /// Files re-read + re-hashed (stat mismatch or cache miss).
    pub rehashed: usize,
}

/// File mtime in ms since the epoch, on the same clock as `now_millis`.
pub fn mtime_millis(meta: &std::fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Current wall-clock time in ms, on the same clock as file mtimes.
pub fn now_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Below this many cache misses the thread setup costs more than it saves.
const PARALLEL_INGEST_THRESHOLD: usize = 32;

/// A file the stat cache could not vouch for, so it must be read and hashed.
struct PendingIngest {
    rel: String,
    path: std::path::PathBuf,
    size: u64,
    mtime_ms: u128,
}

/// Read and ingest one pending file, returning the wall-clock reading taken
/// *before* the read. That timestamp is the entry's `recorded_ms`, and taking
/// it before rather than after the read is what keeps the stat cache's
/// racy-clean guard sound: any write landing during or after the read carries
/// an mtime >= this value, so the guard refuses to vouch for the entry and the
/// file is re-read. Sampling it after the batch (as the first parallel draft
/// did) widens that window from microseconds to the whole batch and silently
/// drops concurrent edits.
fn ingest_pending(store: &Store, pending: &PendingIngest) -> Result<(EntryKind, Hash, u128)> {
    let recorded_ms = now_millis();
    let bytes = std::fs::read(&pending.path)?;
    let name = pending
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (kind, hash) = ingest_file(store, &name, &bytes)?;
    Ok((kind, hash, recorded_ms))
}

/// Ingest every pending file, fanning out across cores when there are enough
/// of them to pay for it (PERF-10).
///
/// `ingest_file` is CPU-bound (tree-sitter parse plus a `store.put` per node)
/// and touches only `&'static` grammar state and the content-addressed store,
/// whose writes are already race-safe: object names are derived from their
/// bytes and `write_new_atomic` treats losing the rename as success. Results
/// are collected in chunk order, so the resulting `FileMap` — and therefore
/// the tree hash — does not depend on how the work was scheduled.
fn ingest_all(store: &Store, pending: &[PendingIngest]) -> Result<Vec<(EntryKind, Hash, u128)>> {
    let workers = if pending.len() < PARALLEL_INGEST_THRESHOLD {
        1
    } else {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(pending.len())
    };
    if workers <= 1 {
        return pending.iter().map(|p| ingest_pending(store, p)).collect();
    }
    let chunk = pending.len().div_ceil(workers);
    let mut out = Vec::with_capacity(pending.len());
    std::thread::scope(|scope| -> Result<()> {
        let handles: Vec<_> = pending
            .chunks(chunk)
            .map(|slice| {
                scope.spawn(move || {
                    slice
                        .iter()
                        .map(|p| ingest_pending(store, p))
                        .collect::<Result<Vec<_>>>()
                })
            })
            .collect();
        for handle in handles {
            let chunk_result = handle
                .join()
                .map_err(|_| anyhow::anyhow!("snapshot ingest worker panicked"))?;
            out.extend(chunk_result?);
        }
        Ok(())
    })?;
    Ok(out)
}

/// Snapshot with a persistent stat cache (Git's stat-cache algorithm at repo
/// scope): size+mtime matches reuse the stored hash without reading the file,
/// so warm `status`/`land` cost stats — not reads — on monorepo-sized trees.
pub fn snapshot_dir_cached(
    store: &Store,
    dir: &Path,
    cache_path: &Path,
) -> Result<(FileMap, SnapshotStats)> {
    let mut cache: BTreeMap<String, SnapStatEntry> = std::fs::read(cache_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut files = FileMap::new();
    let mut fresh: BTreeMap<String, SnapStatEntry> = BTreeMap::new();
    let mut stats = SnapshotStats::default();
    let mut pending: Vec<PendingIngest> = Vec::new();
    let walker = ingest_walker(dir);
    for entry in walker {
        let entry = entry?;
        if !ingestable(&entry)? {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(dir)?
            .to_string_lossy()
            .replace('\\', "/");
        let meta = entry.metadata()?;
        stats.files += 1;
        let mtime_ms = mtime_millis(&meta);
        if let Some(hit) = cache.remove(&rel) {
            if hit.size == meta.len() && hit.mtime_ms == mtime_ms && hit.mtime_ms < hit.recorded_ms {
                files.insert(rel.clone(), (hit.kind, hit.hash.clone()));
                fresh.insert(rel, hit);
                continue;
            }
        }
        pending.push(PendingIngest {
            rel,
            path: entry.path().to_path_buf(),
            size: meta.len(),
            mtime_ms,
        });
    }
    let ingested = ingest_all(store, &pending)?;
    for (slot, (kind, hash, recorded_ms)) in pending.into_iter().zip(ingested) {
        stats.rehashed += 1;
        files.insert(slot.rel.clone(), (kind, hash.clone()));
        fresh.insert(
            slot.rel,
            SnapStatEntry {
                size: slot.size,
                mtime_ms: slot.mtime_ms,
                kind,
                hash,
                recorded_ms,
            },
        );
    }
    crate::fsutil::write_atomic(cache_path, &serde_json::to_vec(&fresh)?)?;
    Ok((files, stats))
}

/// Build nested Tree objects from a flat file map; returns the root hash.
///
/// Every path is containment-checked here so an unvalidated path can never be
/// persisted into a tree in the first place (SEC-1).
pub fn build_tree(store: &Store, files: &FileMap) -> Result<Hash> {
    for path in files.keys() {
        crate::relpath::check_relpath(path)
            .with_context(|| format!("refusing to build a tree containing `{path}`"))?;
    }
    fn build(store: &Store, entries: &BTreeMap<String, (EntryKind, Hash)>) -> Result<Hash> {
        let mut direct: Vec<TreeEntry> = Vec::new();
        let mut subdirs: BTreeMap<String, BTreeMap<String, (EntryKind, Hash)>> = BTreeMap::new();
        for (path, (kind, hash)) in entries {
            match path.split_once('/') {
                None => direct.push(TreeEntry {
                    name: path.clone(),
                    kind: *kind,
                    hash: hash.clone(),
                }),
                Some((dir, rest)) => {
                    subdirs
                        .entry(dir.to_string())
                        .or_default()
                        .insert(rest.to_string(), (*kind, hash.clone()));
                }
            }
        }
        for (dir, sub) in subdirs {
            let hash = build(store, &sub)?;
            direct.push(TreeEntry { name: dir, kind: EntryKind::Tree, hash });
        }
        direct.sort_by(|a, b| a.name.cmp(&b.name));
        store.put(&Object::Tree { entries: direct })
    }
    build(store, files)
}

/// Flatten a stored tree back into a path -> (kind, hash) map.
///
/// Entry names are attacker-controlled on any tree that arrived through sync
/// or federation, so each one is validated before it becomes a path (SEC-1)
/// and nesting is depth-capped rather than recursed into blindly (SEC-9).
pub fn flatten_tree(store: &Store, root: &Hash) -> Result<FileMap> {
    fn walk(
        store: &Store,
        hash: &Hash,
        prefix: &str,
        depth: usize,
        out: &mut FileMap,
    ) -> Result<()> {
        if depth > crate::relpath::MAX_TREE_DEPTH {
            bail!(
                "tree nesting exceeds the maximum depth of {}; refusing to recurse further",
                crate::relpath::MAX_TREE_DEPTH
            );
        }
        let Object::Tree { entries } = store.get(hash)? else {
            bail!("expected tree at {hash}");
        };
        for entry in entries {
            crate::relpath::check_component(&entry.name).with_context(|| {
                format!("refusing hostile tree entry under `{prefix}` in tree {hash}")
            })?;
            let path = if prefix.is_empty() {
                entry.name.clone()
            } else {
                format!("{prefix}/{}", entry.name)
            };
            if entry.kind == EntryKind::Tree {
                walk(store, &entry.hash, &path, depth + 1, out)?;
            } else {
                out.insert(path, (entry.kind, entry.hash));
            }
        }
        Ok(())
    }
    let mut out = FileMap::new();
    crate::metrics::bump_tree_flatten();
    walk(store, root, "", 0, &mut out)?;
    Ok(out)
}

/// Materialize the text content of every text-representable file in a map.
pub fn text_contents(store: &Store, files: &FileMap) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for (path, (kind, hash)) in files {
        if matches!(kind, EntryKind::Cst | EntryKind::Text) {
            let bytes = materialize_file(store, *kind, hash)?;
            out.insert(path.clone(), String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    Ok(out)
}

/// Paths whose entry differs between two file maps, including additions and
/// deletions. Entries are content-addressed, so equality here means the file
/// is byte-identical and needs no materialization.
pub fn changed_paths(old: &FileMap, new: &FileMap) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (path, entry) in new {
        if old.get(path) != Some(entry) {
            out.insert(path.clone());
        }
    }
    for path in old.keys() {
        if !new.contains_key(path) {
            out.insert(path.clone());
        }
    }
    out
}

/// Materialize only the listed paths of a file map. Callers that diff two
/// snapshots want this: rendering every unchanged file costs one store read
/// and one CST walk per file, all of which is thrown away (PERF-7).
pub fn text_contents_only(
    store: &Store,
    files: &FileMap,
    only: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for path in only {
        let Some((kind, hash)) = files.get(path) else { continue };
        if matches!(kind, EntryKind::Cst | EntryKind::Text) {
            let bytes = materialize_file(store, *kind, hash)?;
            out.insert(path.clone(), String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    Ok(out)
}

/// True when `name` is a plain identifier, i.e. something that can appear as
/// a whole token in source text.
fn is_identifier(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// Split source text into identifier-shaped tokens.
fn identifier_tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|t| !t.is_empty())
}

/// Structurally diff two snapshots into typed ops, reconciling the symbol
/// table (identities survive rename/move). Files without decl-level events
/// fall back to content-anchored EditText ops.
pub fn diff_to_ops(
    old_texts: &BTreeMap<String, String>,
    new_texts: &BTreeMap<String, String>,
    table: &mut SymbolTable,
) -> Vec<Op> {
    let changed: BTreeSet<&String> = old_texts
        .keys()
        .chain(new_texts.keys())
        .filter(|p| old_texts.get(*p) != new_texts.get(*p))
        .collect();

    let mut extracted: BTreeMap<String, Vec<RawDecl>> = BTreeMap::new();
    // Only changed files are parsed. `reconcile` treats a path absent from
    // this map as "not looked at", so unchanged files keep their symbols
    // untouched instead of costing a tree-sitter parse each (PERF-3).
    for path in &changed {
        if let Some(text) = new_texts.get(*path) {
            let name = path.rsplit('/').next().unwrap_or(path);
            extracted.insert((*path).clone(), extract_decls(name, text));
        } else {
            extracted.insert((*path).clone(), Vec::new());
        }
    }

    let live_names: BTreeSet<String> = table
        .symbols
        .iter()
        .filter(|s| s.live)
        .map(|s| s.name.clone())
        .collect();

    let events = table.reconcile(&extracted);
    let mut ops = Vec::new();
    let mut files_with_events: BTreeSet<String> = BTreeSet::new();
    for event in events {
        match event {
            SymbolEvent::Added { id, path, name, .. } => {
                files_with_events.insert(path.clone());
                ops.push(Op::AddDecl {
                    id,
                    scope: path,
                    name,
                    body: String::new(),
                    refs: BTreeSet::new(),
                });
            }
            SymbolEvent::Deleted { id, path, .. } => {
                files_with_events.insert(path);
                ops.push(Op::DeleteDecl { id });
            }
            SymbolEvent::BodyModified { id, path, .. } => {
                files_with_events.insert(path.clone());
                let body = table.get(&id).map(|s| s.body_hash.0.clone()).unwrap_or_default();
                ops.push(Op::ModifyBody { id, new_body: body, new_refs: BTreeSet::new() });
            }
            SymbolEvent::Renamed { id, path, new_name, .. } => {
                files_with_events.insert(path);
                ops.push(Op::Rename { id, new_name });
            }
            SymbolEvent::Moved { id, old_path, new_path, .. } => {
                files_with_events.insert(old_path);
                files_with_events.insert(new_path.clone());
                ops.push(Op::Move { id, new_scope: new_path });
            }
        }
    }

    for path in changed {
        if files_with_events.contains(path.as_str()) {
            continue;
        }
        let empty = String::new();
        let old = old_texts.get(path).unwrap_or(&empty);
        let new = new_texts.get(path).unwrap_or(&empty);
        let old_block: Vec<String> = old.lines().map(str::to_string).collect();
        let new_block: Vec<String> = new.lines().map(str::to_string).collect();
        // Each side is tokenized once and intersected, instead of scanning
        // the whole file body once per live symbol name (PERF-6). Names that
        // are not plain identifiers cannot appear as a token, so they keep
        // the substring test.
        let tokens: std::collections::HashSet<&str> =
            identifier_tokens(old).chain(identifier_tokens(new)).collect();
        let mentioned: BTreeSet<String> = live_names
            .iter()
            .filter(|n| {
                if is_identifier(n) {
                    tokens.contains(n.as_str())
                } else {
                    old.contains(n.as_str()) || new.contains(n.as_str())
                }
            })
            .cloned()
            .collect();
        ops.push(Op::EditText {
            file: path.clone(),
            old_block,
            new_block,
            names_mentioned: mentioned,
        });
    }
    ops
}
