//! Cross-store atomic changes (§4.12): a multi-store proposal groups
//! proposals across stores, verifies them all (each store's own gate +
//! policy), and lands all-or-nothing via two-phase land. Phase 1 prepares
//! every store (merge + gate + policy, no log writes); only when EVERY store
//! is ready does phase 2 commit. A journal in each participating store makes
//! a mid-commit crash detectable.

use crate::hash::Hash;
use crate::proposal::{self, PrepareOutcome};
use crate::repo::Repo;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Journal entry written to each store between prepare and commit.
#[derive(Serialize, Deserialize)]
struct AtomicJournal {
    txn: String,
    proposal: String,
    stores: Vec<String>,
}

fn journal_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("atomic_journal.json")
}

/// Outcome of an all-or-nothing multi-store land.
#[derive(Debug)]
pub enum AtomicOutcome {
    /// Every store landed; (store root, landed change) per participant.
    Landed(Vec<(String, Hash)>),
    /// A store failed phase 1 — NOTHING landed anywhere.
    Aborted { store: String, reason: String },
}

/// Two-phase land across stores: prepare everywhere, then commit everywhere.
pub fn atomic_land(
    parts: &[(&Repo, Hash)],
    override_review: bool,
) -> Result<AtomicOutcome> {
    anyhow::ensure!(!parts.is_empty(), "atomic land needs at least one store");
    let txn = uuid::Uuid::new_v4().to_string();
    let store_names: Vec<String> =
        parts.iter().map(|(r, _)| r.root.to_string_lossy().into_owned()).collect();

    // Phase 1: prepare every store; abort the whole transaction on the first
    // failure — no log has been touched yet.
    let mut prepared = Vec::new();
    for (repo, id) in parts {
        let outcome = proposal::prepare_land(repo, id, override_review)?;
        let ready = match outcome {
            PrepareOutcome::Ready(p) => p,
            PrepareOutcome::Diverged(d) => {
                return Ok(AtomicOutcome::Aborted {
                    store: repo.root.to_string_lossy().into_owned(),
                    reason: format!("diverged: {d}"),
                })
            }
            PrepareOutcome::GateRed(reds) => {
                return Ok(AtomicOutcome::Aborted {
                    store: repo.root.to_string_lossy().into_owned(),
                    reason: format!("gate red: {reds:?}"),
                })
            }
            PrepareOutcome::NeedsReview(reasons) => {
                return Ok(AtomicOutcome::Aborted {
                    store: repo.root.to_string_lossy().into_owned(),
                    reason: format!("needs review: {reasons:?}"),
                })
            }
        };
        prepared.push((repo, id, ready));
    }

    // Phase 2: commit everywhere, journaled per store.
    for (repo, id, _) in &prepared {
        std::fs::write(
            journal_path(repo),
            serde_json::to_vec_pretty(&AtomicJournal {
                txn: txn.clone(),
                proposal: id.0.clone(),
                stores: store_names.clone(),
            })?,
        )?;
    }
    let mut landed = Vec::new();
    for (repo, id, ready) in prepared {
        let change = proposal::commit_prepared(repo, id, *ready)?;
        crate::events::emit(
            repo,
            "atomic_land",
            serde_json::json!({"txn": txn, "change": change.0, "stores": store_names}),
        )?;
        std::fs::remove_file(journal_path(repo)).ok();
        landed.push((repo.root.to_string_lossy().into_owned(), change));
    }
    Ok(AtomicOutcome::Landed(landed))
}

/// A store's pending atomic journal, if a commit was interrupted.
pub fn pending_journal(repo: &Repo) -> Option<(String, String)> {
    let bytes = std::fs::read(journal_path(repo)).ok()?;
    let j: AtomicJournal = serde_json::from_slice(&bytes).ok()?;
    Some((j.txn, j.proposal))
}
