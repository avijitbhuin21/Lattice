//! Crash-safe filesystem primitives shared by the repository layer.

use anyhow::{Context, Result};
use std::fs;
use std::io::Write;
use std::path::Path;

/// Write bytes to `path` through a temporary file and a rename, so a
/// concurrent reader never observes a partially written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("path has no parent directory")?;
    fs::create_dir_all(parent)?;
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("lat");
    let tmp = parent.join(format!(".{name}.tmp-{}", uuid::Uuid::new_v4()));
    fs::write(&tmp, bytes).with_context(|| format!("writing {}", tmp.display()))?;
    if let Err(err) = fs::rename(&tmp, path) {
        fs::remove_file(path).ok();
        if let Err(retry) = fs::rename(&tmp, path) {
            fs::remove_file(&tmp).ok();
            return Err(retry)
                .with_context(|| format!("replacing {} (first attempt: {err})", path.display()));
        }
    }
    Ok(())
}

/// Publish immutable content at `path` through a temporary file and a rename.
/// Losing a race against another writer is success: the bytes are identical
/// because the name is derived from them, and the winner's file is never
/// unlinked, so concurrent readers always see a complete object.
pub fn write_new_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("path has no parent directory")?;
    fs::create_dir_all(parent)?;
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("lat");
    let tmp = parent.join(format!(".{name}.tmp-{}", uuid::Uuid::new_v4()));
    fs::write(&tmp, bytes).with_context(|| format!("writing {}", tmp.display()))?;
    if fs::rename(&tmp, path).is_err() {
        fs::remove_file(&tmp).ok();
        if !path.exists() {
            anyhow::bail!("could not publish {}", path.display());
        }
    }
    Ok(())
}

/// Append one line to `path` in a single `O_APPEND` write.
pub fn append_line(path: &Path, line: &str) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("opening {} for append", path.display()))?;
    file.write_all(format!("{line}\n").as_bytes())?;
    file.flush()?;
    Ok(())
}

/// Restrict `path` to its owner (SEC-3, SEC-8).
///
/// On Unix this is `chmod 0600`. On Windows the previous implementation was a
/// silent no-op, so `.lat/token` inherited directory ACLs and was readable by
/// every local user — on the project's primary platform. Here inheritance is
/// broken and a single full-control grant for the current user is written, so
/// "readable only by the repository owner" is true on both platforms.
pub fn restrict_to_owner(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .with_context(|| format!("restricting {}", path.display()))?;
        Ok(())
    }
    #[cfg(windows)]
    {
        let user = std::env::var("USERNAME").context("USERNAME is not set")?;
        let principal = match std::env::var("USERDOMAIN") {
            Ok(domain) if !domain.is_empty() => format!("{domain}\\{user}"),
            _ => user,
        };
        let output = std::process::Command::new("icacls")
            .arg(path)
            .arg("/inheritance:r")
            .arg("/grant:r")
            .arg(format!("{principal}:(F)"))
            .output()
            .with_context(|| format!("running icacls on {}", path.display()))?;
        if !output.status.success() {
            anyhow::bail!(
                "could not restrict {} to {principal}: {}",
                path.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(())
    }
    #[cfg(not(any(unix, windows)))]
    {
        anyhow::bail!("cannot restrict {} on this platform", path.display())
    }
}

/// Create a secret file that does not yet exist, owner-only from birth.
///
/// `create_new` closes the TOCTOU window in the old `if !path.exists()` shape,
/// where two processes could both take the create branch and the loser's write
/// would silently invalidate every credential the winner had issued (SEC-3).
/// Returns `false` when another process won the race; the caller should then
/// read the existing file rather than overwrite it.
pub fn create_secret_new(path: &Path, bytes: &[u8]) -> Result<bool> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = match fs::OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(err) => {
            return Err(err).with_context(|| format!("creating {}", path.display()));
        }
    };
    // Restrict before the bytes land, so the secret is never briefly readable.
    restrict_to_owner(path)?;
    file.write_all(bytes)?;
    file.flush()?;
    Ok(true)
}
