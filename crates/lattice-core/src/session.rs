//! Out-of-band command capture (§3.3.2) and transactional multi-file edit
//! sessions (§4.8).

use crate::change::{Confidence, Intent};
use crate::cst::materialize_file;
use crate::hash::Hash;
use crate::merge_stack::run_gate;
use crate::repo::{inject_provenance, Repo};
use crate::snapshot::{snapshot_dir, FileMap};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::process::Command;

/// Outcome of a captured command.
pub enum CaptureOutcome {
    /// The command changed files; the delta landed as one atomic change.
    Landed(Hash),
    /// The command left the tree untouched.
    NoChanges,
    /// The verification gate rejected the post-command state.
    GateFailed(Vec<crate::change::VerificationResult>),
}

/// Run a shell command inside the repo and capture its file delta as one
/// atomic, lower-confidence change whose intent record is the command line
/// itself (§3.3.2). There is no unobserved path to the store.
pub fn capture_command(repo: &Repo, cmdline: &str) -> Result<CaptureOutcome> {
    let _lock = repo.lock()?;
    let before = snapshot_dir(&repo.store, &repo.root)?;
    let output = if cfg!(windows) {
        Command::new("cmd").args(["/C", cmdline]).current_dir(&repo.root).output()?
    } else {
        Command::new("sh").args(["-c", cmdline]).current_dir(&repo.root).output()?
    };
    let after = snapshot_dir(&repo.store, &repo.root)?;
    if before == after {
        return Ok(CaptureOutcome::NoChanges);
    }
    let (files, evidence, green) = run_gate(repo, &after, &[])?;
    if !green {
        return Ok(CaptureOutcome::GateFailed(evidence));
    }
    let exit = output.status.code().unwrap_or(-1);
    let intent = Intent {
        goal: format!("$ {cmdline}"),
        claims: vec![format!("command exit code: {exit}")],
        ..Default::default()
    };
    let id = repo.land_files_full(
        files,
        intent,
        inject_provenance("command", Vec::new()),
        evidence,
        Confidence::CommandOriginated,
    )?;
    Ok(CaptureOutcome::Landed(id))
}

/// A transactional edit session (§4.8): open → edits → verify →
/// commit-or-rollback. The pre-state snapshot makes rollback exact.
#[derive(Serialize, Deserialize)]
pub struct TxState {
    pub files: FileMap,
    pub started_unix: u64,
}

fn tx_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("tx.json")
}

/// Open a transaction: snapshot the working tree as the rollback point.
pub fn tx_begin(repo: &Repo) -> Result<()> {
    if tx_path(repo).exists() {
        bail!("a transaction is already open (commit or abort it first)");
    }
    let files = snapshot_dir(&repo.store, &repo.root)?;
    let state = TxState {
        files,
        started_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
    };
    fs::write(tx_path(repo), serde_json::to_vec_pretty(&state)?)?;
    Ok(())
}

fn tx_load(repo: &Repo) -> Result<TxState> {
    let path = tx_path(repo);
    if !path.exists() {
        bail!("no open transaction");
    }
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

/// Commit the transaction: verify the post-edit state through the gate, then
/// land it atomically. On a red gate nothing lands and the tx stays open.
pub fn tx_commit(repo: &Repo, intent: Intent) -> Result<CaptureOutcome> {
    let _ = tx_load(repo)?;
    let after = snapshot_dir(&repo.store, &repo.root)?;
    let (files, evidence, green) = run_gate(repo, &after, &[])?;
    if !green {
        return Ok(CaptureOutcome::GateFailed(evidence));
    }
    let id = repo.land_files_full(
        files,
        intent,
        inject_provenance("tx", Vec::new()),
        evidence,
        Confidence::Normal,
    )?;
    fs::remove_file(tx_path(repo))?;
    Ok(CaptureOutcome::Landed(id))
}

/// Abort the transaction: restore the working tree to the rollback snapshot
/// exactly (modified files rewritten, created files deleted).
pub fn tx_abort(repo: &Repo) -> Result<usize> {
    let state = tx_load(repo)?;
    let current = snapshot_dir(&repo.store, &repo.root)?;
    let mut restored = 0usize;
    for (path, entry) in &state.files {
        if current.get(path) != Some(entry) {
            let bytes = materialize_file(&repo.store, entry.0, &entry.1)?;
            let target = repo.root.join(path);
            fs::create_dir_all(target.parent().context("file has parent")?)?;
            fs::write(target, bytes)?;
            restored += 1;
        }
    }
    for path in current.keys() {
        if !state.files.contains_key(path) {
            fs::remove_file(repo.root.join(path)).ok();
            restored += 1;
        }
    }
    fs::remove_file(tx_path(repo))?;
    Ok(restored)
}
