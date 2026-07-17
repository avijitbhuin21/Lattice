//! Snapshot engine: working directory -> content-addressed trees, and
//! structural diff between snapshots -> typed operations.

use crate::algebra::Op;
use crate::cst::{ingest_file, materialize_file};
use crate::hash::Hash;
use crate::object::{EntryKind, Object, TreeEntry};
use crate::store::Store;
use crate::symbols::{extract_decls, RawDecl, SymbolEvent, SymbolTable};
use anyhow::{bail, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const SKIP_DIRS: &[&str] = &[
    ".lat", ".git", "target", "node_modules", ".rustic", "venv", ".venv",
    ".hypothesis", ".pytest_cache", "__pycache__",
];

/// A flattened snapshot: repo-relative path -> (kind, file object hash).
pub type FileMap = BTreeMap<String, (EntryKind, Hash)>;

/// Ingest a working directory into the store; returns the flattened map.
pub fn snapshot_dir(store: &Store, dir: &Path) -> Result<FileMap> {
    let mut files = FileMap::new();
    let walker = walkdir::WalkDir::new(dir).into_iter().filter_entry(|e| {
        !(e.file_type().is_dir()
            && e.file_name()
                .to_str()
                .is_some_and(|n| SKIP_DIRS.contains(&n)))
    });
    for entry in walker {
        let entry = entry?;
        if !entry.file_type().is_file() {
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

/// Build nested Tree objects from a flat file map; returns the root hash.
pub fn build_tree(store: &Store, files: &FileMap) -> Result<Hash> {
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
pub fn flatten_tree(store: &Store, root: &Hash) -> Result<FileMap> {
    fn walk(store: &Store, hash: &Hash, prefix: &str, out: &mut FileMap) -> Result<()> {
        let Object::Tree { entries } = store.get(hash)? else {
            bail!("expected tree at {hash}");
        };
        for entry in entries {
            let path = if prefix.is_empty() {
                entry.name.clone()
            } else {
                format!("{prefix}/{}", entry.name)
            };
            if entry.kind == EntryKind::Tree {
                walk(store, &entry.hash, &path, out)?;
            } else {
                out.insert(path, (entry.kind, entry.hash));
            }
        }
        Ok(())
    }
    let mut out = FileMap::new();
    walk(store, root, "", &mut out)?;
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
    for (path, text) in new_texts {
        let name = path.rsplit('/').next().unwrap_or(path);
        extracted.insert(path.clone(), extract_decls(name, text));
    }
    for path in old_texts.keys() {
        extracted.entry(path.clone()).or_default();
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
        let mentioned: BTreeSet<String> = live_names
            .iter()
            .filter(|n| old.contains(n.as_str()) || new.contains(n.as_str()))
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
