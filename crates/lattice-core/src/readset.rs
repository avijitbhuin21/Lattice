//! Read-set tracking (§4.11): a read is a belief with a validity horizon.
//! Query-API reads are recorded per session; lands intersect the landed
//! change with open read-sets, notify affected sessions, and refuse to land
//! a session's own change while its premises are stale (mandatory
//! re-verification).

use crate::hash::Hash;
use crate::repo::Repo;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One recorded read: what was read and as of which change.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReadEntry {
    /// Query key, e.g. "def:parse_config" or "outline:src/lib.rs".
    pub key: String,
    /// The change the read was served from.
    pub as_of: Hash,
    pub when_unix: u64,
}

type ReadSets = BTreeMap<String, Vec<ReadEntry>>;

fn path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("readsets.json")
}

fn load(repo: &Repo) -> Result<ReadSets> {
    let p = path(repo);
    if !p.exists() {
        return Ok(ReadSets::new());
    }
    Ok(serde_json::from_slice(&std::fs::read(p)?)?)
}

fn save(repo: &Repo, sets: &ReadSets) -> Result<()> {
    // Atomic so a crash mid-write cannot leave a truncated read-set that
    // silently drops every premise a session holds (PERF-9 / durability).
    crate::fsutil::write_atomic(&path(repo), &serde_json::to_vec(sets)?)
}

fn session() -> String {
    crate::identity::current().session_label()
}

/// Record a read for the current session (replaces an older read of the
/// same key — re-reading refreshes the belief).
pub fn record(repo: &Repo, key: &str, as_of: &Hash) -> Result<()> {
    let mut sets = load(repo)?;
    let entries = sets.entry(session()).or_default();
    entries.retain(|e| e.key != key);
    entries.push(ReadEntry {
        key: key.to_string(),
        as_of: as_of.clone(),
        when_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
    });
    save(repo, &sets)
}

/// Record materialized-file reads (§4.11 tier-1 extension): when a workspace
/// materializes files for external tools, each file becomes a `file:{path}`
/// read premise as of the workspace base — the same invalidation machinery
/// then covers reads that bypassed the query API.
pub fn record_file_reads(repo: &Repo, paths: &[String], as_of: &Hash) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let mut sets = load(repo)?;
    let entries = sets.entry(session()).or_default();
    for path in paths {
        let key = format!("file:{path}");
        entries.retain(|e| e.key != key);
        entries.push(ReadEntry { key, as_of: as_of.clone(), when_unix: now });
    }
    save(repo, &sets)
}

/// A stale read: the premise changed since it was read.
#[derive(Clone, Debug, Serialize)]
pub struct StaleRead {
    pub key: String,
    pub read_as_of: Hash,
    pub invalidated_by: Hash,
}

/// Loads shared across every touch test in one invalidation sweep. The symbol
/// table, the land log and each flattened tree were previously re-read for
/// every (read, change) pair, which is quadratic in the log (PERF-5/6).
struct TouchCtx {
    symbols: Option<crate::symbols::SymbolTable>,
    log: Vec<Hash>,
    trees: BTreeMap<String, crate::snapshot::FileMap>,
}

impl TouchCtx {
    /// Load the per-sweep caches once.
    fn new(repo: &Repo) -> Result<Self> {
        Ok(Self { symbols: repo.symbols().ok(), log: repo.log_ids()?, trees: BTreeMap::new() })
    }

    /// Flattened file map for a change, memoized within the sweep.
    fn tree(&mut self, repo: &Repo, id: &Hash) -> Result<&crate::snapshot::FileMap> {
        if !self.trees.contains_key(&id.0) {
            let change = repo.get_change(id)?;
            let files = crate::snapshot::flatten_tree(&repo.store, &change.tree)?;
            self.trees.insert(id.0.clone(), files);
        }
        Ok(self.trees.get(&id.0).expect("just inserted"))
    }
}

fn key_touched(
    ctx: &mut TouchCtx,
    repo: &Repo,
    key: &str,
    change_id: &Hash,
    change: &crate::change::Change,
) -> bool {
    // Materialized-file reads: did this change alter the file's content?
    if let Some(path) = key.strip_prefix("file:") {
        return file_touched(ctx, repo, path, change_id, change).unwrap_or(false);
    }
    let subject = key.split_once(':').map(|(_, s)| s).unwrap_or(key);
    if change.operations.iter().any(|op| {
        crate::repo::describe_op(op).contains(subject)
    }) {
        return true;
    }
    if let Some(table) = &ctx.symbols {
        let ids: Vec<&str> = table
            .symbols
            .iter()
            .filter(|s| s.name == subject || s.path == subject)
            .map(|s| s.id.as_str())
            .collect();
        return change
            .operations
            .iter()
            .any(|op| op.target_id().is_some_and(|t| ids.contains(&t)));
    }
    false
}

/// True when `path`'s tree entry differs between this change and its
/// predecessor in the land log.
fn file_touched(
    ctx: &mut TouchCtx,
    repo: &Repo,
    path: &str,
    change_id: &Hash,
    change: &crate::change::Change,
) -> Result<bool> {
    let now = crate::snapshot::flatten_tree(&repo.store, &change.tree)?;
    let pos = ctx.log.iter().position(|h| h == change_id);
    let entry_now = now.get(path).cloned();
    let entry_before = match pos {
        Some(p) if p > 0 => {
            let previous = ctx.log[p - 1].clone();
            ctx.tree(repo, &previous)?.get(path).cloned()
        }
        _ => None,
    };
    Ok(entry_now != entry_before)
}

/// Stale reads for one session: every recorded read whose subject was
/// touched by a change landed after the read's `as_of`.
pub fn stale_reads(repo: &Repo, session_id: &str) -> Result<Vec<StaleRead>> {
    let sets = load(repo)?;
    let Some(entries) = sets.get(session_id) else {
        return Ok(Vec::new());
    };
    let log = repo.log_ids()?;
    let mut ctx = TouchCtx::new(repo)?;
    let mut out = Vec::new();
    for entry in entries {
        let Some(pos) = log.iter().position(|h| *h == entry.as_of) else { continue };
        for later in &log[pos + 1..] {
            let change = repo.get_change(later)?;
            // A session cannot stale itself: premises changed by your own
            // lands are, by construction, known to you (§4.11 targets
            // changes made by OTHER agents mid-flight).
            if change.provenance.session == session_id {
                continue;
            }
            if key_touched(&mut ctx, repo, &entry.key, later, &change) {
                out.push(StaleRead {
                    key: entry.key.clone(),
                    read_as_of: entry.as_of.clone(),
                    invalidated_by: later.clone(),
                });
                break;
            }
        }
    }
    Ok(out)
}

/// Enforce mandatory re-verification (§4.11): landing is refused while the
/// session holds stale reads — the agent must re-read (refreshing the
/// belief) and re-verify its claims first.
pub fn enforce_fresh_reads(repo: &Repo) -> Result<()> {
    let stale = stale_reads(repo, &session())?;
    if stale.is_empty() {
        return Ok(());
    }
    let list: Vec<String> = stale
        .iter()
        .map(|s| format!("{} (read at {}, changed by {})", s.key, s.read_as_of.short(), s.invalidated_by.short()))
        .collect();
    anyhow::bail!(
        "stale reads — premises changed since you read them:\n  {}\nre-read via the query API (lat def/outline/refs) or `lat reads clear`, re-verify, then land",
        list.join("\n  ")
    )
}

/// After a land, notify every OTHER session whose read-set intersects the
/// landed change (mid-flight invalidation, not a land-time surprise).
pub fn notify_invalidation(repo: &Repo, landed: &Hash) -> Result<usize> {
    let sets = load(repo)?;
    let me = session();
    let change = repo.get_change(landed)?;
    let mut ctx = TouchCtx::new(repo)?;
    let mut notified = 0usize;
    for (sess, entries) in &sets {
        if *sess == me {
            continue;
        }
        for entry in entries {
            if key_touched(&mut ctx, repo, &entry.key, landed, &change) {
                crate::events::emit(
                    repo,
                    "read_invalidated",
                    serde_json::json!({
                        "session": sess,
                        "key": entry.key,
                        "read_as_of": entry.as_of.0,
                        "invalidated_by": landed.0,
                    }),
                )?;
                notified += 1;
            }
        }
    }
    Ok(notified)
}

/// List the current session's reads.
pub fn list_reads(repo: &Repo) -> Result<Vec<ReadEntry>> {
    Ok(load(repo)?.remove(&session()).unwrap_or_default())
}

/// Clear the current session's read-set (fresh start).
pub fn clear_reads(repo: &Repo) -> Result<()> {
    let mut sets = load(repo)?;
    sets.remove(&session());
    save(repo, &sets)
}
