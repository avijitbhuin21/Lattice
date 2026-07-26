//! Loopback authentication token.
//!
//! Binding to `127.0.0.1` keeps remote hosts out but not other local users,
//! and not a browser page that any site can make a request to. Both local
//! surfaces therefore require a shared secret that lives in `.lat/token`,
//! readable only by the repository owner: possession of the file — not
//! reachability of the port — is what authorizes a caller.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

fn token_path(lat_dir: &Path) -> PathBuf {
    lat_dir.join("token")
}

fn mint() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

#[cfg(unix)]
fn restrict(path: &Path) -> Result<()> {
    crate::fsutil::restrict_to_owner(path)
}

#[cfg(not(unix))]
fn restrict(path: &Path) -> Result<()> {
    crate::fsutil::restrict_to_owner(path)
}

/// Read the repository's token, creating one on first use.
pub fn load_or_create(lat_dir: &Path) -> Result<String> {
    let path = token_path(lat_dir);
    if let Ok(text) = std::fs::read_to_string(&path) {
        let existing = text.trim().to_string();
        if !existing.is_empty() {
            return Ok(existing);
        }
    }
    let token = mint();
    if crate::fsutil::create_secret_new(&path, format!("{token}\n").as_bytes())? {
        return Ok(token);
    }
    // Another process created it between our read and our write; theirs wins.
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?;
    restrict(&path)?;
    Ok(text.trim().to_string())
}

/// Read the repository's token; fails when no server has minted one.
pub fn load(lat_dir: &Path) -> Result<String> {
    let path = token_path(lat_dir);
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {} (is a lat server running?)", path.display()))?;
    Ok(text.trim().to_string())
}

/// Compare a presented token against the expected one without leaking the
/// match position through timing.
pub fn matches(expected: &str, presented: &str) -> bool {
    if expected.is_empty() || expected.len() != presented.len() {
        return false;
    }
    expected
        .bytes()
        .zip(presented.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}
