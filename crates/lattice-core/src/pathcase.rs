//! Path case policy. Stored paths are byte-exact and case-sensitive, like
//! git's index — `Foo.rs` and `foo.rs` are two files in the object store. Most
//! Windows and macOS filesystems fold case, so writing both to one directory
//! silently keeps whichever was written last.
//!
//! The decision is to keep the store case-sensitive and refuse the write:
//! folding keys would corrupt case-sensitive repositories, and a silent
//! last-writer-wins is worse than a clear error. Detection is in-memory and
//! only probes the filesystem when a collision actually exists.

use anyhow::{bail, Result};
use std::collections::BTreeMap;
use std::path::Path;

/// Groups of paths that differ only by case, each group sorted and with two or
/// more members. Empty for any case-distinct path set.
pub fn case_collisions<'a, I: IntoIterator<Item = &'a String>>(paths: I) -> Vec<Vec<String>> {
    let mut folded: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in paths {
        folded.entry(path.to_lowercase()).or_default().push(path.clone());
    }
    folded.into_values().filter(|group| group.len() > 1).collect()
}

/// True when `dir`'s filesystem folds filename case. Probes by writing a
/// lowercase name and looking for its uppercase form; falls back to the
/// platform default when the probe cannot be written.
pub fn folds_case(dir: &Path) -> bool {
    let name = format!(".lat-case-probe-{}", uuid::Uuid::new_v4());
    let probe = dir.join(&name);
    if std::fs::create_dir_all(dir).is_err() || std::fs::write(&probe, b"").is_err() {
        return cfg!(windows) || cfg!(target_os = "macos");
    }
    let folded = dir.join(name.to_uppercase()).exists();
    std::fs::remove_file(&probe).ok();
    folded
}

/// Refuse to materialize a path set that `dir`'s filesystem cannot keep apart.
pub fn ensure_writable<'a, I: IntoIterator<Item = &'a String>>(paths: I, dir: &Path) -> Result<()> {
    let collisions = case_collisions(paths);
    if collisions.is_empty() || !folds_case(dir) {
        return Ok(());
    }
    let detail = collisions
        .iter()
        .map(|group| group.join(" vs "))
        .collect::<Vec<_>>()
        .join("; ");
    bail!(
        "these paths differ only by case and this filesystem folds case, so writing them to {} \
         would lose content: {detail}. Rename one side, or use a case-sensitive volume.",
        dir.display()
    );
}
