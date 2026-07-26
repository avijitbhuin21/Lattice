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
        crate::fsutil::write_atomic(
            &journal_path(repo),
            &serde_json::to_vec_pretty(&AtomicJournal {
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
    read_journal(repo).map(|j| (j.txn, j.proposal))
}

fn read_journal(repo: &Repo) -> Option<AtomicJournal> {
    serde_json::from_slice(&std::fs::read(journal_path(repo)).ok()?).ok()
}

/// What a two-phase land that died mid-commit left behind in this store.
#[derive(Debug)]
pub enum RecoveryState {
    /// No journal: this store is not mid-transaction.
    Clean,
    /// The commit did run here — only the journal removal was lost. Clearing
    /// it is always safe, so `recover` does it unconditionally.
    Committed { txn: String, change: String },
    /// The commit never ran here. Peers listed in `stores` may have landed,
    /// so resolving this needs a human comparing the two sides.
    Interrupted { txn: String, proposal: String, stores: Vec<String> },
}

/// Inspect and resolve an interrupted cross-store land (SEC-14). A journal
/// whose commit demonstrably completed is cleared; one whose commit never ran
/// is only cleared when `discard` is set, because dropping it silently would
/// hide a store that is out of step with its peers.
pub fn recover(repo: &Repo, discard: bool) -> Result<RecoveryState> {
    let Some(journal) = read_journal(repo) else {
        // A journal that exists but does not parse is itself a crash artefact.
        if journal_path(repo).exists() {
            anyhow::bail!(
                "unreadable atomic journal at {} — inspect it by hand",
                journal_path(repo).display()
            );
        }
        return Ok(RecoveryState::Clean);
    };
    let committed = crate::events::read_events(repo, None)?.into_iter().find(|e| {
        e.kind == "atomic_land" && e.payload.get("txn").and_then(|v| v.as_str()) == Some(&journal.txn)
    });
    if let Some(event) = committed {
        let change = event
            .payload
            .get("change")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        std::fs::remove_file(journal_path(repo)).ok();
        return Ok(RecoveryState::Committed { txn: journal.txn, change });
    }
    if discard {
        std::fs::remove_file(journal_path(repo)).ok();
    }
    Ok(RecoveryState::Interrupted {
        txn: journal.txn,
        proposal: journal.proposal,
        stores: journal.stores,
    })
}
