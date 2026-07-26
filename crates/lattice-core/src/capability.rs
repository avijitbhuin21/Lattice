//! Capability-scoped auth (§4.6): short-lived, downward-delegatable tokens,
//! and the capability-guarded session traces of §3.3.3. Local realization:
//! tokens are blake3-MAC'd against a per-store secret; the hosted platform
//! swaps the MAC for real signatures without changing the shape.

use crate::hash::Hash;
use crate::repo::Repo;
use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde::{Deserialize, Serialize};
use std::fs;

/// A capability token: scopes + expiry + optional parent (delegation chain).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Capability {
    pub id: String,
    pub scopes: Vec<String>,
    pub expires_unix: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub sig: String,
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Read the capability-signing secret, minting one on first use.
///
/// The secret is owner-only and created with `create_new`: a bare `fs::write`
/// left it world-readable (any local user could mint a `*`-scoped capability,
/// bypassing the A4 escalation defense entirely), and the old
/// `if !path.exists()` shape let two processes both mint, with the loser's
/// write silently invalidating every capability the winner had issued (SEC-3).
fn secret(repo: &Repo) -> Result<Vec<u8>> {
    let path = repo.lat_dir().join("cap_secret");
    let fresh = uuid::Uuid::new_v4().to_string() + &uuid::Uuid::new_v4().to_string();
    if crate::fsutil::create_secret_new(&path, fresh.as_bytes())? {
        return Ok(fresh.into_bytes());
    }
    fs::read(&path).with_context(|| format!("reading {}", path.display()))
}

fn sign(repo: &Repo, cap: &Capability) -> Result<String> {
    let mut unsigned = cap.clone();
    unsigned.sig = String::new();
    let mut payload = secret(repo)?;
    payload.extend(serde_json::to_vec(&unsigned)?);
    Ok(Hash::of_bytes(&payload).0)
}

/// Mint a root capability with the given scopes and TTL.
pub fn mint(repo: &Repo, scopes: &[String], ttl_secs: u64) -> Result<String> {
    let mut cap = Capability {
        id: uuid::Uuid::new_v4().to_string(),
        scopes: scopes.to_vec(),
        expires_unix: now_unix() + ttl_secs,
        parent: None,
        sig: String::new(),
    };
    cap.sig = sign(repo, &cap)?;
    Ok(encode(&cap))
}

/// Delegate downward: child scopes must be a subset, expiry can only shrink.
pub fn delegate(repo: &Repo, parent_token: &str, scopes: &[String], ttl_secs: u64) -> Result<String> {
    let parent = verify(repo, parent_token)?;
    for scope in scopes {
        let covered = parent.scopes.iter().any(|p| p == "*" || p == scope);
        if !covered {
            bail!("cannot delegate scope `{scope}`: parent does not hold it");
        }
    }
    let expires = (now_unix() + ttl_secs).min(parent.expires_unix);
    let mut cap = Capability {
        id: uuid::Uuid::new_v4().to_string(),
        scopes: scopes.to_vec(),
        expires_unix: expires,
        parent: Some(parent.id),
        sig: String::new(),
    };
    cap.sig = sign(repo, &cap)?;
    Ok(encode(&cap))
}

fn encode(cap: &Capability) -> String {
    B64.encode(serde_json::to_vec(cap).expect("capability serializes"))
}

/// Verify a token: signature and expiry. Returns the capability.
pub fn verify(repo: &Repo, token: &str) -> Result<Capability> {
    let bytes = B64.decode(token.trim()).context("malformed token")?;
    let cap: Capability = serde_json::from_slice(&bytes).context("malformed token payload")?;
    if !crate::authtoken::matches(&sign(repo, &cap)?, &cap.sig) {
        bail!("invalid capability signature");
    }
    if cap.expires_unix < now_unix() {
        bail!("capability expired");
    }
    Ok(cap)
}

/// Check a token grants a scope.
pub fn check(repo: &Repo, token: &str, scope: &str) -> Result<Capability> {
    let cap = verify(repo, token)?;
    if !cap.scopes.iter().any(|s| s == "*" || s == scope) {
        bail!("capability lacks scope `{scope}` (has {:?})", cap.scopes);
    }
    Ok(cap)
}

// ---- Session traces (§3.3.3) -------------------------------------------

fn traces_dir(repo: &Repo) -> std::path::PathBuf {
    repo.lat_dir().join("traces")
}

/// Turn a session label into a filename that is safe on every platform.
///
/// The old `replace(['/', '\\', ':'], "_")` stopped traversal and ADS but left
/// `CON`/`NUL`/`LPT1` intact, and Win32 resolves reserved names regardless of
/// extension — so `CON.jsonl` opened a device instead of a file (SEC-12).
/// `LAT_SESSION` is documented as locally spoofable, so this is reachable.
fn trace_file_name(session: &str) -> String {
    let mut safe: String = session
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' })
        .collect();
    safe = safe.trim_end_matches(['.', ' ']).to_string();
    if safe.is_empty() {
        safe = "unnamed".to_string();
    }
    if crate::relpath::is_reserved_device_name(&safe) {
        safe.insert_str(0, "session_");
    }
    format!("{safe}.jsonl")
}

/// Append a trace record for the current session. Traces live beside the
/// change graph, not in it — the change carries only the session link.
pub fn record_trace(repo: &Repo, entry: serde_json::Value) -> Result<()> {
    let session = crate::identity::current().session_label();
    let dir = traces_dir(repo);
    fs::create_dir_all(&dir)?;
    let path = dir.join(trace_file_name(&session));
    let mut line = serde_json::to_string(&serde_json::json!({
        "when_unix": now_unix(),
        "session": session,
        "entry": entry,
    }))?;
    line.push('\n');
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())?;
    Ok(())
}

use std::io::Write;

/// Dereference a session trace — requires a `trace:read` capability.
pub fn read_trace(repo: &Repo, session: &str, token: &str) -> Result<Vec<serde_json::Value>> {
    check(repo, token, "trace:read")?;
    let path = traces_dir(repo).join(trace_file_name(session));
    if !path.exists() {
        bail!("no trace for session {session}");
    }
    Ok(fs::read_to_string(path)?
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect())
}

/// Apply the policy's trace retention: delete traces older than the limit.
pub fn gc_traces(repo: &Repo) -> Result<usize> {
    let retention_days = crate::policy::effective_policy(repo)?.trace_retention_days;
    if retention_days == 0 {
        return Ok(0);
    }
    let cutoff = now_unix().saturating_sub(retention_days * 86_400);
    let dir = traces_dir(repo);
    if !dir.exists() {
        return Ok(0);
    }
    let mut removed = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let modified = entry
            .metadata()?
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs();
        if modified < cutoff {
            fs::remove_file(entry.path())?;
            removed += 1;
        }
    }
    Ok(removed)
}
