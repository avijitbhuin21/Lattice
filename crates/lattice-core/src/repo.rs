//! Repository orchestration: `.lat` layout, land pipeline, history, status,
//! symbol queries, and runtime-injected provenance.

use crate::change::{render_prose, render_unified_diff, Change, HumanRender, Intent, Provenance};
use crate::hash::Hash;
use crate::object::Object;
use crate::snapshot::{build_tree, diff_to_ops, flatten_tree, snapshot_dir, text_contents, FileMap};
use crate::store::Store;
use crate::symbols::SymbolTable;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// An opened Lattice repository.
pub struct Repo {
    pub root: PathBuf,
    pub store: Store,
}

/// One `lat status` entry.
#[derive(Debug)]
pub struct StatusReport {
    pub added: Vec<String>,
    pub modified: Vec<String>,
    pub deleted: Vec<String>,
    pub inferred_ops: Vec<crate::algebra::Op>,
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// Provenance stamped by this runtime from the environment — the caller
/// (model/agent) cannot supply author or session (§3.3.1).
pub fn inject_provenance(runtime: &str, parents: Vec<Hash>) -> Provenance {
    let author = std::env::var("LAT_AUTHOR")
        .or_else(|_| std::env::var("USERNAME"))
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "unknown".into());
    let session = std::env::var("LAT_SESSION")
        .unwrap_or_else(|_| format!("session-{}", uuid::Uuid::new_v4()));
    Provenance {
        author,
        session,
        parent_changes: parents,
        when_unix: now_unix(),
        runtime: runtime.to_string(),
    }
}

impl Repo {
    /// Initialize a new repository at `root`; fails if one already exists.
    pub fn init(root: &Path) -> Result<Repo> {
        let lat = root.join(".lat");
        if lat.exists() {
            bail!("already a Lattice repository: {}", lat.display());
        }
        fs::create_dir_all(lat.join("objects"))?;
        fs::write(lat.join("log"), "")?;
        let repo = Repo { root: root.to_path_buf(), store: Store::open(lat.join("objects"))? };
        Ok(repo)
    }

    /// Open an existing repository at or above `start`.
    pub fn open(start: &Path) -> Result<Repo> {
        let mut cur = Some(start);
        while let Some(dir) = cur {
            let lat = dir.join(".lat");
            if lat.is_dir() {
                return Ok(Repo {
                    root: dir.to_path_buf(),
                    store: Store::open(lat.join("objects"))?,
                });
            }
            cur = dir.parent();
        }
        bail!("not a Lattice repository (no .lat found above {})", start.display())
    }

    pub fn lat_dir(&self) -> PathBuf {
        self.root.join(".lat")
    }

    /// The latest landed change id, if any.
    pub fn head(&self) -> Result<Option<Hash>> {
        let path = self.lat_dir().join("HEAD");
        if !path.exists() {
            return Ok(None);
        }
        let text = fs::read_to_string(path)?;
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        Ok(Some(Hash(trimmed.to_string())))
    }

    /// All landed change ids, oldest first.
    pub fn log_ids(&self) -> Result<Vec<Hash>> {
        let path = self.lat_dir().join("log");
        if !path.exists() {
            return Ok(Vec::new());
        }
        Ok(fs::read_to_string(path)?
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| Hash(l.trim().to_string()))
            .collect())
    }

    /// Fetch a change object by id.
    pub fn get_change(&self, id: &Hash) -> Result<Change> {
        match self.store.get(id)? {
            Object::Change(change) => Ok(*change),
            other => bail!("{id} is not a change ({other:?})"),
        }
    }

    fn symbols_path(&self) -> PathBuf {
        self.lat_dir().join("symbols.json")
    }

    /// Load the persistent symbol table.
    pub fn symbols(&self) -> Result<SymbolTable> {
        SymbolTable::load(&self.symbols_path())
    }

    fn head_texts(&self) -> Result<(Option<Hash>, BTreeMap<String, String>, FileMap)> {
        match self.head()? {
            None => Ok((None, BTreeMap::new(), FileMap::new())),
            Some(head) => {
                let change = self.get_change(&head)?;
                let files = flatten_tree(&self.store, &change.tree)?;
                let texts = text_contents(&self.store, &files)?;
                Ok((Some(head), texts, files))
            }
        }
    }

    /// Compare the working directory against HEAD without landing anything.
    pub fn status(&self) -> Result<StatusReport> {
        let (_, old_texts, old_files) = self.head_texts()?;
        let new_files = snapshot_dir(&self.store, &self.root)?;
        let new_texts = text_contents(&self.store, &new_files)?;
        let mut added = Vec::new();
        let mut modified = Vec::new();
        let mut deleted = Vec::new();
        for (path, entry) in &new_files {
            match old_files.get(path) {
                None => added.push(path.clone()),
                Some(old) if old != entry => modified.push(path.clone()),
                _ => {}
            }
        }
        for path in old_files.keys() {
            if !new_files.contains_key(path) {
                deleted.push(path.clone());
            }
        }
        let mut scratch_table = self.symbols()?;
        let inferred_ops = diff_to_ops(&old_texts, &new_texts, &mut scratch_table);
        Ok(StatusReport { added, modified, deleted, inferred_ops })
    }

    /// Land the working directory as a new change: snapshot, infer typed ops,
    /// reconcile symbol identities, render, persist, advance HEAD.
    pub fn land(&self, intent: Intent, runtime: &str) -> Result<Hash> {
        let new_files = snapshot_dir(&self.store, &self.root)?;
        self.land_files(new_files, intent, runtime)
    }

    /// Land an already-ingested file map (used by land and git import).
    pub fn land_files(&self, new_files: FileMap, intent: Intent, runtime: &str) -> Result<Hash> {
        self.land_files_with(new_files, intent, inject_provenance(runtime, Vec::new()))
    }

    /// Land with explicit provenance (git import stamps the git author).
    pub fn land_files_with(
        &self,
        new_files: FileMap,
        intent: Intent,
        mut provenance: Provenance,
    ) -> Result<Hash> {
        let (head, old_texts, old_files) = self.head_texts()?;
        if let Some(head) = head {
            provenance.parent_changes.push(head);
        }
        if old_files == new_files {
            bail!("nothing to land: working tree matches HEAD");
        }
        let new_texts = text_contents(&self.store, &new_files)?;
        let mut table = self.symbols()?;
        let ops = diff_to_ops(&old_texts, &new_texts, &mut table);
        let tree = build_tree(&self.store, &new_files)?;
        let human_render = HumanRender {
            prose: render_prose(&intent.goal, &ops),
            unified_diff: render_unified_diff(&old_texts, &new_texts),
        };
        let change = Change {
            operations: ops,
            intent,
            provenance,
            evidence: Vec::new(),
            human_render,
            tree,
        };
        let id = self.store.put(&Object::Change(Box::new(change)))?;
        table.save(&self.symbols_path())?;
        let mut log = fs::read_to_string(self.lat_dir().join("log")).unwrap_or_default();
        log.push_str(&format!("{id}\n"));
        fs::write(self.lat_dir().join("log"), log)?;
        fs::write(self.lat_dir().join("HEAD"), format!("{id}\n"))?;
        Ok(id)
    }

    /// Symbol-level history: every change whose ops touch the symbol, with
    /// identity followed across renames and moves.
    pub fn why(&self, symbol_name: &str) -> Result<Vec<(Hash, Change, Vec<String>)>> {
        let table = self.symbols()?;
        let mut ids: Vec<String> = table
            .find_by_name(symbol_name)
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        if ids.is_empty() {
            ids = table
                .symbols
                .iter()
                .filter(|s| s.name == symbol_name)
                .map(|s| s.id.clone())
                .collect();
        }
        if ids.is_empty() {
            bail!("unknown symbol: {symbol_name}");
        }
        let mut out = Vec::new();
        for change_id in self.log_ids()? {
            let change = self.get_change(&change_id)?;
            let touching: Vec<String> = change
                .operations
                .iter()
                .filter(|op| op.target_id().is_some_and(|t| ids.iter().any(|i| i == t)))
                .map(describe_op)
                .collect();
            if !touching.is_empty() {
                out.push((change_id, change, touching));
            }
        }
        Ok(out)
    }

    /// Redact an object with runtime-stamped identity.
    pub fn redact(&self, hash: &Hash, why: &str) -> Result<()> {
        let provenance = inject_provenance("cli", Vec::new());
        self.store.redact(hash, &provenance.author, why)
    }

    /// Materialize the full HEAD tree into a directory (mirror export).
    pub fn materialize_head(&self, dest: &Path) -> Result<FileMap> {
        let Some(head) = self.head()? else {
            bail!("no HEAD to materialize");
        };
        let change = self.get_change(&head)?;
        let files = flatten_tree(&self.store, &change.tree)?;
        for (path, (kind, hash)) in &files {
            let bytes = crate::cst::materialize_file(&self.store, *kind, hash)?;
            let target = dest.join(path);
            fs::create_dir_all(target.parent().context("file has parent")?)?;
            fs::write(target, bytes)?;
        }
        Ok(files)
    }
}

/// One-line human description of an op.
pub fn describe_op(op: &crate::algebra::Op) -> String {
    use crate::algebra::Op;
    match op {
        Op::AddDecl { name, scope, .. } => format!("added `{name}` in {scope}"),
        Op::DeleteDecl { id } => format!("deleted {id}"),
        Op::ModifyBody { id, .. } => format!("modified body of {id}"),
        Op::Rename { id, new_name } => format!("renamed {id} to `{new_name}`"),
        Op::Move { id, new_scope } => format!("moved {id} into {new_scope}"),
        Op::EditText { file, .. } => format!("text edit in {file}"),
    }
}
