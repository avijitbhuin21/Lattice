//! Workspaces (§3.6): O(1) copy-on-write creation (pointer + private
//! overlay), lazy materialization with a tier-2 CoW-clone backend, and
//! manifest-based stat-cache reconciliation as the sole source of truth.

use crate::cst::{ingest_file, materialize_file};
use crate::hash::Hash;
use crate::object::EntryKind;
use crate::repo::Repo;
use crate::snapshot::{flatten_tree, FileMap};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Stat-cache entry: the cached hash is trusted only when size+mtime match AND
/// the entry is not racily-clean (see `recorded_ms`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StatEntry {
    pub size: u64,
    pub mtime_ms: u64,
    pub kind: EntryKind,
    pub hash: Hash,
    /// Wall-clock ms when this entry was recorded. If a file's mtime is not
    /// strictly older than this, the entry is "racily clean" (git's term): the
    /// file may have been rewritten within the same clock tick as caching, so
    /// its hash cannot be trusted on stat alone and must be re-read.
    #[serde(default)]
    pub recorded_ms: u64,
}

/// The workspace manifest — the sole source of truth for workspace state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub name: String,
    /// The change this workspace was forked from (the pointer).
    pub base: Hash,
    pub created_unix: u64,
    pub last_active_unix: u64,
    /// Paths that have been materialized into `tree/` (lazy floor).
    #[serde(default)]
    pub materialized: BTreeSet<String>,
    /// stat cache: path -> (size, mtime, hash).
    #[serde(default)]
    pub stat_cache: BTreeMap<String, StatEntry>,
    /// Dirty-path hints from an optional watcher; a hint forces a rehash but
    /// the manifest walk remains authoritative.
    #[serde(default)]
    pub hints: BTreeSet<String>,
}

/// An open workspace.
pub struct Workspace {
    pub dir: PathBuf,
    pub manifest: Manifest,
}

/// The overlay: path -> Some(entry) for added/modified, None for deleted.
pub type Overlay = BTreeMap<String, Option<(EntryKind, Hash)>>;

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

fn ws_root(repo: &Repo) -> PathBuf {
    repo.lat_dir().join("workspaces")
}

fn mtime_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Current wall-clock time in ms, on the same clock as file mtimes.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl Workspace {
    /// Create a workspace: O(1) — a pointer to the base change plus an empty
    /// overlay. No file copies happen here.
    pub fn create(repo: &Repo, name: &str) -> Result<Workspace> {
        if name.is_empty() || name.contains(['/', '\\', '.']) {
            bail!("invalid workspace name: {name}");
        }
        let dir = ws_root(repo).join(name);
        if dir.exists() {
            bail!("workspace {name} already exists");
        }
        let Some(base) = repo.head()? else {
            bail!("cannot create a workspace before the first land");
        };
        fs::create_dir_all(dir.join("tree"))?;
        let manifest = Manifest {
            name: name.to_string(),
            base,
            created_unix: now_unix(),
            last_active_unix: now_unix(),
            materialized: BTreeSet::new(),
            stat_cache: BTreeMap::new(),
            hints: BTreeSet::new(),
        };
        let ws = Workspace { dir, manifest };
        ws.save()?;
        Ok(ws)
    }

    /// Open an existing workspace.
    pub fn open(repo: &Repo, name: &str) -> Result<Workspace> {
        let dir = ws_root(repo).join(name);
        let manifest_path = dir.join("workspace.json");
        if !manifest_path.exists() {
            bail!("no such workspace: {name}");
        }
        let manifest: Manifest = serde_json::from_slice(&fs::read(manifest_path)?)?;
        Ok(Workspace { dir, manifest })
    }

    /// List all workspace names.
    pub fn list(repo: &Repo) -> Result<Vec<String>> {
        let root = ws_root(repo);
        if !root.exists() {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            if entry.path().join("workspace.json").exists() {
                names.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        names.sort();
        Ok(names)
    }

    /// Persist the manifest.
    pub fn save(&self) -> Result<()> {
        fs::write(
            self.dir.join("workspace.json"),
            serde_json::to_vec_pretty(&self.manifest)?,
        )?;
        Ok(())
    }

    /// The workspace's on-disk working directory.
    pub fn tree_dir(&self) -> PathBuf {
        self.dir.join("tree")
    }

    /// Base file map (the pointer dereferenced).
    pub fn base_files(&self, repo: &Repo) -> Result<FileMap> {
        let change = repo.get_change(&self.manifest.base)?;
        flatten_tree(&repo.store, &change.tree)
    }

    /// Materialize paths lazily into `tree/` (all base paths when `paths` is
    /// None — the tier-3 sparse-copy floor). Uses the tier-2 CoW-clone
    /// backend from the repo working directory when the bytes match.
    pub fn materialize(&mut self, repo: &Repo, paths: Option<&[String]>) -> Result<usize> {
        let base = self.base_files(repo)?;
        let wanted: Vec<&String> = match paths {
            Some(ps) => ps.iter().collect(),
            None => base.keys().collect(),
        };
        let mut count = 0usize;
        let mut newly: Vec<String> = Vec::new();
        crate::pathcase::ensure_writable(wanted.iter().copied(), &self.tree_dir())?;
        for path in wanted {
            let Some((kind, hash)) = base.get(path) else {
                bail!("path not in workspace base: {path}");
            };
            if self.manifest.materialized.contains(path) {
                continue;
            }
            let target = self.tree_dir().join(path);
            fs::create_dir_all(target.parent().context("file has parent")?)?;
            let expected = materialize_file(&repo.store, *kind, hash)?;
            if !cow_clone_if_identical(&repo.root.join(path), &target, &expected)? {
                fs::write(&target, &expected)?;
            }
            let meta = fs::metadata(&target)?;
            self.manifest.stat_cache.insert(
                path.clone(),
                StatEntry {
                    size: meta.len(),
                    mtime_ms: mtime_ms(&meta),
                    kind: *kind,
                    hash: hash.clone(),
                    recorded_ms: now_ms(),
                },
            );
            self.manifest.materialized.insert(path.clone());
            newly.push(path.clone());
            count += 1;
        }
        // §4.11 tier-1 extension: a materialized file is a read premise as of
        // the workspace base — external tools reading it bypass the query
        // API, so capture the read here.
        crate::readset::record_file_reads(repo, &newly, &self.manifest.base)?;
        self.manifest.last_active_unix = now_unix();
        self.save()?;
        Ok(count)
    }

    /// Record a watcher hint: the path will be rehashed on next reconcile
    /// even if its stat looks unchanged. Hints are an optimization input
    /// only; the manifest walk stays authoritative.
    pub fn hint(&mut self, path: &str) -> Result<()> {
        self.manifest.hints.insert(path.to_string());
        self.save()
    }

    /// Reconcile the workspace tree against the manifest stat cache: rehash
    /// only stat-dirty (or hinted) files, and return the overlay vs base.
    pub fn reconcile(&mut self, repo: &Repo) -> Result<Overlay> {
        let base = self.base_files(repo)?;
        let tree_dir = self.tree_dir();
        let mut overlay: Overlay = BTreeMap::new();
        let mut on_disk: BTreeSet<String> = BTreeSet::new();
        let hints = std::mem::take(&mut self.manifest.hints);
        for entry in walkdir::WalkDir::new(&tree_dir) {
            let entry = entry?;
            if !entry.file_type().is_file() {
                continue;
            }
            let rel = entry
                .path()
                .strip_prefix(&tree_dir)?
                .to_string_lossy()
                .replace('\\', "/");
            on_disk.insert(rel.clone());
            let meta = entry.metadata()?;
            let cached = self.manifest.stat_cache.get(&rel);
            let stat_clean = cached.is_some_and(|c| {
                c.size == meta.len()
                    && c.mtime_ms == mtime_ms(&meta)
                    && c.mtime_ms < c.recorded_ms
            });
            let (kind, hash) = if stat_clean && !hints.contains(&rel) {
                let c = cached.unwrap();
                (c.kind, c.hash.clone())
            } else {
                let bytes = fs::read(entry.path())?;
                let name = entry.file_name().to_string_lossy();
                let (kind, hash) = ingest_file(&repo.store, &name, &bytes)?;
                self.manifest.stat_cache.insert(
                    rel.clone(),
                    StatEntry {
                        size: meta.len(),
                        mtime_ms: mtime_ms(&meta),
                        kind,
                        hash: hash.clone(),
                        recorded_ms: now_ms(),
                    },
                );
                (kind, hash)
            };
            match base.get(&rel) {
                Some((bk, bh)) if *bk == kind && *bh == hash => {}
                _ => {
                    overlay.insert(rel, Some((kind, hash)));
                }
            }
        }
        for path in self.manifest.materialized.clone() {
            if !on_disk.contains(&path) && base.contains_key(&path) {
                overlay.insert(path.clone(), None);
                self.manifest.stat_cache.remove(&path);
            }
        }
        self.manifest.last_active_unix = now_unix();
        self.save()?;
        Ok(overlay)
    }

    /// The workspace's effective file map: base with the overlay applied.
    pub fn effective_files(&mut self, repo: &Repo) -> Result<FileMap> {
        let mut files = self.base_files(repo)?;
        let overlay = self.reconcile(repo)?;
        for (path, entry) in overlay {
            match entry {
                Some(e) => {
                    files.insert(path, e);
                }
                None => {
                    files.remove(&path);
                }
            }
        }
        Ok(files)
    }

    /// Delete this workspace entirely.
    pub fn remove(self, repo: &Repo) -> Result<()> {
        fs::remove_dir_all(ws_root(repo).join(&self.manifest.name))?;
        Ok(())
    }
}

/// Tier-2 CoW backend: clone `source` to `target` (reflink / clonefile /
/// ReFS block clone, plain copy fallback) and keep it only if the bytes
/// match `expected`. Returns false when the clone couldn't be used.
fn cow_clone_if_identical(
    source: &std::path::Path,
    target: &std::path::Path,
    expected: &[u8],
) -> Result<bool> {
    if !source.is_file() {
        return Ok(false);
    }
    let Ok(meta) = fs::metadata(source) else {
        return Ok(false);
    };
    if meta.len() != expected.len() as u64 {
        return Ok(false);
    }
    if reflink_copy::reflink_or_copy(source, target).is_err() {
        return Ok(false);
    }
    if fs::read(target)? == expected {
        Ok(true)
    } else {
        fs::remove_file(target).ok();
        Ok(false)
    }
}

/// Garbage-collect abandoned workspaces: clean overlays (nothing un-landed)
/// idle longer than `max_idle_secs`, or every clean one when 0.
pub fn gc(repo: &Repo, max_idle_secs: u64) -> Result<Vec<String>> {
    let mut removed = Vec::new();
    for name in Workspace::list(repo)? {
        let mut ws = Workspace::open(repo, &name)?;
        let idle = now_unix().saturating_sub(ws.manifest.last_active_unix);
        let overlay = ws.reconcile(repo)?;
        if overlay.is_empty() && idle >= max_idle_secs {
            ws.remove(repo)?;
            removed.push(name);
        }
    }
    Ok(removed)
}
/// ── Materialization capability ladder (§3.6.1) ─────────────────────────
///
/// Tier 1 is the opt-in virtual-FS layer: ProjFS (Windows), FUSE (Linux),
/// NFS-loopback (macOS). The trait below is the full contract an OS adapter
/// must implement; everything above the storage layer speaks manifests, so
/// no caller knows (or cares) which tier is live. Native driver adapters are
/// deployment artifacts (per §3.6.1 they are 10–30k lines of kernel-adjacent
/// code); this crate ships the probe, the selection plumbing, and the
/// portable tiers they fall back to.
pub trait VfsBackend {
    /// Present the base tree as virtual entries under the workspace dir.
    fn project(&mut self, base: &crate::snapshot::FileMap) -> anyhow::Result<()>;
    /// Hydrate one placeholder on first access; returns the exact read-set
    /// entry the access implies (tier 1's "exact read-sets" superpower).
    fn hydrate(&mut self, path: &str) -> anyhow::Result<Vec<u8>>;
    /// Tear the projection down, leaving materialized-on-write files behind.
    fn unmount(&mut self) -> anyhow::Result<()>;
}

/// One materialization tier, best-first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    VirtualFs,
    CowClone,
    SparseCopy,
}

/// Why tier 1 is (or isn't) usable right now.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier1Status {
    /// OS support detected AND the store opted in — an adapter can mount.
    Available,
    /// OS support detected but the store has not opted in (`vfs_opt_in`).
    OptedOut,
    /// No OS-level virtual FS support found on this machine.
    Unsupported,
}

/// The probed capability ladder.
#[derive(Clone, Debug, serde::Serialize)]
pub struct TierReport {
    pub tier1: Tier1Status,
    /// Tier 2 (CoW clone) is attempted per-file with byte-verified fallback.
    pub tier2_cow_clone: bool,
    /// Tier 3 (sparse copy) is the universal floor — always true.
    pub tier3_sparse_copy: bool,
    /// The tier workspaces will actually use.
    pub selected: Tier,
}

/// OS-level tier-1 support: ProjFS library on Windows, /dev/fuse on Linux,
/// NFS loopback on macOS (always present).
fn tier1_os_support() -> bool {
    if cfg!(target_os = "windows") {
        std::path::Path::new(r"C:\Windows\System32\ProjectedFSLib.dll").exists()
    } else if cfg!(target_os = "macos") {
        true
    } else {
        std::path::Path::new("/dev/fuse").exists()
    }
}

/// Probe the ladder and pick the best usable tier. Tier 1 requires BOTH
/// OS support and the store's explicit opt-in; with no adapter mounted the
/// selection falls through to the portable tiers, and the manifest remains
/// the sole source of truth either way.
pub fn probe_tiers(repo: &Repo) -> Result<TierReport> {
    let opted_in = repo.config()?.vfs_opt_in;
    let os_ok = tier1_os_support();
    let tier1 = match (os_ok, opted_in) {
        (true, true) => Tier1Status::Available,
        (true, false) => Tier1Status::OptedOut,
        (false, _) => Tier1Status::Unsupported,
    };
    let selected = if tier1 == Tier1Status::Available {
        Tier::VirtualFs
    } else {
        // Tier 2 falls back per-file to tier 3 inside cow_clone_if_identical;
        // the ladder's floor is always selectable.
        Tier::CowClone
    };
    Ok(TierReport {
        tier1,
        tier2_cow_clone: true,
        tier3_sparse_copy: true,
        selected,
    })
}