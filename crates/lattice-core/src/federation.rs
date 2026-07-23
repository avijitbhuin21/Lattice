//! Federation between stores with explicit trust boundaries (Phase 6).
//! Remotes are named, and every remote carries a declared boundary policy —
//! there is no ambient symmetric push (§3.10). The transport here is a
//! filesystem path (like `sync.rs`); hosted federation speaks the same shape
//! over the network.
//!
//! Boundary policies:
//! - `trusted` — histories exchange like local sync (fast-forward allowed).
//! - `gated` — nothing enters without passing the local gate, even
//!   fast-forwards; divergences stay first-class.
//! - `review` — nothing auto-lands: incoming heads become proposals for a
//!   human (or policy) to land.

use crate::hash::Hash;
use crate::repo::Repo;
use crate::sync::{open_remote, sync_into, SyncOutcome};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundaryPolicy {
    Trusted,
    Gated,
    Review,
}

impl std::str::FromStr for BoundaryPolicy {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "trusted" => Ok(BoundaryPolicy::Trusted),
            "gated" => Ok(BoundaryPolicy::Gated),
            "review" => Ok(BoundaryPolicy::Review),
            other => bail!("unknown boundary policy `{other}` (trusted|gated|review)"),
        }
    }
}

/// One federated remote: a named store behind an explicit trust boundary.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Remote {
    pub name: String,
    pub path: String,
    pub boundary: BoundaryPolicy,
}

fn config_path(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("federation.json")
}

/// List configured remotes.
pub fn remotes(repo: &Repo) -> Result<Vec<Remote>> {
    let p = config_path(repo);
    if !p.exists() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_slice(&std::fs::read(p)?)?)
}

fn save(repo: &Repo, list: &[Remote]) -> Result<()> {
    std::fs::write(config_path(repo), serde_json::to_vec_pretty(list)?)?;
    Ok(())
}

/// Add or update a remote with an explicit boundary policy.
pub fn add_remote(repo: &Repo, name: &str, path: &str, boundary: BoundaryPolicy) -> Result<()> {
    open_remote(std::path::Path::new(path))?;
    let mut list = remotes(repo)?;
    list.retain(|r| r.name != name);
    list.push(Remote { name: name.into(), path: path.into(), boundary });
    save(repo, &list)
}

/// Remove a remote.
pub fn remove_remote(repo: &Repo, name: &str) -> Result<()> {
    let mut list = remotes(repo)?;
    let before = list.len();
    list.retain(|r| r.name != name);
    if list.len() == before {
        bail!("no remote named `{name}`");
    }
    save(repo, &list)
}

fn remote(repo: &Repo, name: &str) -> Result<Remote> {
    remotes(repo)?
        .into_iter()
        .find(|r| r.name == name)
        .with_context(|| format!("no remote named `{name}` — `lat fed add` first"))
}

/// Outcome of a boundary-enforced pull.
#[derive(Debug)]
pub enum FederationOutcome {
    /// Boundary allowed the sync; carries the inner sync outcome.
    Synced(SyncOutcome),
    /// `review` boundary: incoming head parked as a proposal, nothing landed.
    Proposed(Hash),
    /// `gated` boundary: local gate rejected the incoming state.
    GateRed(Vec<String>),
}

/// Pull a remote's history into this store, enforcing the remote's declared
/// trust boundary.
pub fn pull(repo: &Repo, name: &str) -> Result<FederationOutcome> {
    let remote = remote(repo, name)?;
    let source = open_remote(std::path::Path::new(&remote.path))?;
    match remote.boundary {
        BoundaryPolicy::Trusted => Ok(FederationOutcome::Synced(sync_into(&source, repo)?)),
        BoundaryPolicy::Gated => {
            // Even a fast-forward must survive the local gate first: the
            // boundary means "their green is not our green".
            let src_head = source.log_ids()?.last().cloned().context("remote has no history")?;
            crate::sync::copy_objects_into(&source, repo)?;
            let files = crate::snapshot::flatten_tree(
                &repo.store,
                &source.get_change(&src_head)?.tree,
            )?;
            let (_, evidence, green) = crate::gate::run_gate(repo, &files, &[])?;
            if !green {
                let reds = evidence
                    .iter()
                    .filter(|e| !e.passed && !e.advisory)
                    .map(|e| e.verifier.clone())
                    .collect();
                crate::events::emit(
                    repo,
                    "federation_gate_red",
                    serde_json::json!({"remote": name, "head": src_head.0}),
                )?;
                return Ok(FederationOutcome::GateRed(reds));
            }
            Ok(FederationOutcome::Synced(sync_into(&source, repo)?))
        }
        BoundaryPolicy::Review => {
            let src_head = source.log_ids()?.last().cloned().context("remote has no history")?;
            let dst_log = repo.log_ids()?;
            if dst_log.contains(&src_head) {
                return Ok(FederationOutcome::Synced(SyncOutcome::UpToDate));
            }
            crate::sync::copy_objects_into(&source, repo)?;
            let base = dst_log
                .iter()
                .rev()
                .find(|id| source.log_ids().is_ok_and(|l| l.contains(id)))
                .cloned()
                .or_else(|| dst_log.last().cloned())
                .context("local store has no history to base a proposal on")?;
            let src_change = source.get_change(&src_head)?;
            let intent = crate::change::Intent {
                goal: format!("federation({name}): {}", src_change.intent.goal),
                ..Default::default()
            };
            let id = crate::proposal::propose_tree(repo, base, src_change.tree.clone(), intent)?;
            crate::events::emit(
                repo,
                "federation_proposed",
                serde_json::json!({"remote": name, "proposal": id.0}),
            )?;
            Ok(FederationOutcome::Proposed(id))
        }
    }
}

/// Push this store's history into a remote, enforcing the boundary the
/// REMOTE declares for us (unknown callers default to `gated` — explicit
/// trust boundaries mean no ambient push).
pub fn push(repo: &Repo, name: &str) -> Result<FederationOutcome> {
    let remote = remote(repo, name)?;
    let destination = open_remote(std::path::Path::new(&remote.path))?;
    let my_path = repo.root.to_string_lossy().replace('\\', "/");
    let their_view = remotes(&destination)?
        .into_iter()
        .find(|r| {
            let p = r.path.replace('\\', "/");
            p == my_path || std::path::Path::new(&r.path) == repo.root
        })
        .map(|r| r.boundary)
        .unwrap_or(BoundaryPolicy::Gated);
    let back_name = format!("push-from-{}", repo.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "peer".into()));
    // Enforce by delegating to pull-with-boundary from the destination side.
    let tmp = Remote { name: back_name.clone(), path: my_path, boundary: their_view };
    let mut list = remotes(&destination)?;
    list.retain(|r| r.name != back_name);
    list.push(tmp);
    save(&destination, &list)?;
    let out = pull(&destination, &back_name);
    let mut list = remotes(&destination)?;
    list.retain(|r| r.name != back_name);
    save(&destination, &list)?;
    out
}
