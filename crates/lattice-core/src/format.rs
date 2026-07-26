//! On-disk format version and the migration registry.
//!
//! Every repository records the format version that wrote it. Opening a
//! repository written by a newer build fails loudly instead of misparsing;
//! an older one is stepped forward through the registered migrations.

use crate::fsutil::write_atomic;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

/// The on-disk format version this build reads and writes.
pub const FORMAT_VERSION: u32 = 1;

/// A migration stepping a repository from `from` to `from + 1`.
pub struct Migration {
    pub from: u32,
    pub apply: fn(&Path) -> Result<()>,
}

/// The registered migrations, ordered by source version.
pub fn migrations() -> &'static [Migration] {
    &[]
}

fn marker_path(lat_dir: &Path) -> PathBuf {
    lat_dir.join("format")
}

/// Record a repository's on-disk format version.
pub fn write_version(lat_dir: &Path, version: u32) -> Result<()> {
    write_atomic(&marker_path(lat_dir), format!("{version}\n").as_bytes())
}

/// Read the recorded format version. Repositories created before versioning
/// existed carry no marker and are reported as version 1.
pub fn read_version(lat_dir: &Path) -> Result<u32> {
    let path = marker_path(lat_dir);
    if !path.exists() {
        return Ok(1);
    }
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?;
    text.trim()
        .parse::<u32>()
        .with_context(|| format!("corrupt format marker {}: {:?}", path.display(), text.trim()))
}

/// Step a repository up to `target` using `registry`, recording each version
/// as it is reached so an interrupted upgrade resumes rather than repeats.
pub fn upgrade_with(lat_dir: &Path, target: u32, registry: &[Migration]) -> Result<u32> {
    let found = read_version(lat_dir)?;
    if found > target {
        bail!(
            "this repository was created by a newer Lattice (on-disk format v{found}, \
             this build supports v{target}) — upgrade lat to open it"
        );
    }
    if found == target {
        if !marker_path(lat_dir).exists() {
            write_version(lat_dir, target)?;
        }
        return Ok(found);
    }
    let mut current = found;
    while current < target {
        let step = registry
            .iter()
            .find(|m| m.from == current)
            .with_context(|| format!("no migration from on-disk format v{current}"))?;
        (step.apply)(lat_dir)?;
        current += 1;
        write_version(lat_dir, current)?;
    }
    Ok(current)
}

/// Verify a repository is readable by this build, running pending migrations.
pub fn ensure_compatible(lat_dir: &Path) -> Result<u32> {
    upgrade_with(lat_dir, FORMAT_VERSION, migrations())
}
