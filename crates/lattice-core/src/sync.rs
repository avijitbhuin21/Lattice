//! Store-to-store sync (§3.10): centralized-first with local stores. Object
//! exchange is order-independent (content-addressed copy); lands serialize
//! through the destination's gate — a linearizable land log where the loser
//! re-verifies against the winner's state. The "remote" here is another
//! Lattice store on disk; the hosted platform speaks the same shape over a
//! network transport.

use crate::change::Confidence;
use crate::gate::run_gate;
use crate::hash::Hash;
use crate::merge_stack::{merge_trees, MergeResult};
use crate::object::Object;
use crate::repo::Repo;
use crate::snapshot::flatten_tree;
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;

/// Copy every object the destination is missing (order-independent — the
/// store is content-addressed, so copies commute).
fn copy_missing_objects(from: &Repo, to: &Repo) -> Result<usize> {
    let src = from.lat_dir().join("objects");
    let dst = to.lat_dir().join("objects");
    let mut copied = 0usize;
    for entry in walkdir::WalkDir::new(&src).min_depth(2).max_depth(2) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry.path().strip_prefix(&src)?;
        let target = dst.join(rel);
        if !target.exists() {
            fs::create_dir_all(target.parent().context("fanout dir")?)?;
            fs::copy(entry.path(), &target)?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Public wrapper: copy every object `to` is missing from `from` (federation
/// boundaries gate the LOG, never the content-addressed object exchange).
pub fn copy_objects_into(from: &Repo, to: &Repo) -> Result<usize> {
    copy_missing_objects(from, to)
}

fn last_common_change(a: &Repo, b: &Repo) -> Result<Option<Hash>> {
    let log_a = a.log_ids()?;
    let log_b = b.log_ids()?;
    Ok(log_a.iter().rev().find(|id| log_b.contains(id)).cloned())
}

/// Outcome of a sync in one direction.
#[derive(Debug)]
pub enum SyncOutcome {
    /// Destination already contains everything.
    UpToDate,
    /// Destination fast-forwarded: source changes appended verbatim.
    FastForwarded(usize),
    /// Histories had both advanced: merged through the destination's gate
    /// (the "loser re-verifies" path). Carries the landed merge change.
    Merged(Hash),
    /// The merge diverged; a divergence was stored at the destination.
    Diverged(Hash),
    /// The destination's gate rejected the merged state — nothing landed.
    GateRed,
}

/// Sync `source` INTO `destination`: copy missing objects, then reconcile
/// the land logs through the destination's linearizable gate.
pub fn sync_into(source: &Repo, destination: &Repo) -> Result<SyncOutcome> {
    copy_missing_objects(source, destination)?;
    let src_log = source.log_ids()?;
    let dst_log = destination.log_ids()?;
    let src_head = src_log.last().cloned().context("source has no history")?;
    if dst_log.contains(&src_head) {
        return Ok(SyncOutcome::UpToDate);
    }
    let common = last_common_change(source, destination)?;

    // Fast-forward: destination is a strict prefix of source.
    let dst_head = dst_log.last().cloned();
    if dst_head == common {
        let start = common
            .as_ref()
            .and_then(|c| src_log.iter().position(|h| h == c).map(|i| i + 1))
            .unwrap_or(0);
        let mut appended = 0usize;
        let log_path = destination.lat_dir().join("log");
        let mut log = fs::read_to_string(&log_path).unwrap_or_default();
        for id in &src_log[start..] {
            log.push_str(&format!("{id}\n"));
            appended += 1;
        }
        fs::write(&log_path, log)?;
        fs::write(destination.lat_dir().join("HEAD"), format!("{src_head}\n"))?;
        // Keep the destination's symbol table coherent with its new HEAD.
        rebuild_symbols(destination)?;
        crate::events::emit(
            destination,
            "sync",
            serde_json::json!({"fast_forwarded": appended, "head": src_head.0}),
        )?;
        return Ok(SyncOutcome::FastForwarded(appended));
    }

    // Both sides advanced: merge through the destination's gate. This is the
    // linearizable land log — the incoming (loser) side re-verifies against
    // the destination's current state before landing (§3.10).
    let common = common.context("no common history between stores")?;
    let base_files = flatten_tree(&destination.store, &destination.get_change(&common)?.tree)?;
    let dst_head = dst_head.context("destination has no history")?;
    let ours = flatten_tree(&destination.store, &destination.get_change(&dst_head)?.tree)?;
    let theirs = flatten_tree(&destination.store, &source.get_change(&src_head)?.tree)?;
    let src_goals: Vec<String> = {
        let start = src_log.iter().position(|h| *h == common).map(|i| i + 1).unwrap_or(0);
        src_log[start..]
            .iter()
            .map(|id| source.get_change(id).map(|c| c.intent.goal))
            .collect::<Result<_>>()?
    };
    let result = merge_trees(
        destination,
        &base_files,
        &ours,
        &theirs,
        vec![],
        format!("Sync: {}", src_goals.join(" + ")),
        &common,
        &dst_head,
    )?;
    match result {
        MergeResult::Diverged(div) => {
            let id = destination.store.put(&Object::Divergence(div))?;
            Ok(SyncOutcome::Diverged(id))
        }
        MergeResult::Merged { files, derived, .. } => {
            let (files, evidence, green) = run_gate(destination, &files, &derived)?;
            if !green {
                return Ok(SyncOutcome::GateRed);
            }
            let intent = crate::change::Intent {
                goal: format!("Sync merge: {}", src_goals.join(" + ")),
                ..Default::default()
            };
            let id = destination.land_files_full(
                files,
                intent,
                crate::repo::inject_provenance("sync", Vec::new()),
                evidence,
                Confidence::Normal,
            )?;
            Ok(SyncOutcome::Merged(id))
        }
    }
}

/// Rebuild a store's symbol table from its HEAD state (after fast-forward).
fn rebuild_symbols(repo: &Repo) -> Result<()> {
    let Some(head) = repo.head()? else { return Ok(()) };
    let files = flatten_tree(&repo.store, &repo.get_change(&head)?.tree)?;
    let texts = crate::snapshot::text_contents(&repo.store, &files)?;
    let mut table = repo.symbols()?;
    let extracted: std::collections::BTreeMap<String, Vec<crate::symbols::RawDecl>> = texts
        .iter()
        .map(|(p, t)| {
            let name = p.rsplit('/').next().unwrap_or(p);
            (p.clone(), crate::symbols::extract_decls(name, t))
        })
        .collect();
    table.reconcile(&extracted);
    crate::symbol_store::save(&table, &repo.lat_dir().join("symbols.json"))?;
    Ok(())
}

/// Open a "remote" store at a filesystem path.
pub fn open_remote(path: &Path) -> Result<Repo> {
    if !path.join(".lat").is_dir() {
        bail!("{} is not a Lattice repository", path.display());
    }
    Repo::open(path)
}
