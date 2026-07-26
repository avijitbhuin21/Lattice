//! Single-writer repository lock.
//!
//! One exclusive advisory lock on `.lat/lock` covers a whole land
//! transaction — merge, gate, HEAD write, log append, mirror export — so
//! concurrent agents in separate processes or threads cannot interleave and
//! lose history. The guard is re-entrant within a thread, which lets the
//! outermost entry point take the lock without the inner land path
//! deadlocking against it.

use anyhow::{Context, Result};
use fs4::FileExt;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

thread_local! {
    static DEPTH: RefCell<HashMap<PathBuf, usize>> = RefCell::new(HashMap::new());
}

/// An exclusive lock over one repository's mutable state.
pub struct RepoLock {
    key: PathBuf,
    file: Option<File>,
}

fn lock_path(lat_dir: &Path) -> PathBuf {
    lat_dir.join("lock")
}

fn key_for(lat_dir: &Path) -> PathBuf {
    let path = lock_path(lat_dir);
    std::fs::canonicalize(&path).unwrap_or(path)
}

fn open_lock_file(lat_dir: &Path) -> Result<File> {
    let path = lock_path(lat_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    OpenOptions::new()
        .create(true)
        .read(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .with_context(|| format!("opening repository lock {}", path.display()))
}

fn depth_of(key: &Path) -> usize {
    DEPTH.with(|d| d.borrow().get(key).copied().unwrap_or(0))
}

fn push_depth(key: &Path) {
    DEPTH.with(|d| *d.borrow_mut().entry(key.to_path_buf()).or_insert(0) += 1);
}

fn pop_depth(key: &Path) {
    DEPTH.with(|d| {
        let mut map = d.borrow_mut();
        if let Some(n) = map.get_mut(key) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                map.remove(key);
            }
        }
    });
}

impl RepoLock {
    /// Take the repository lock, blocking until it is available.
    pub fn acquire(lat_dir: &Path) -> Result<RepoLock> {
        let file = open_lock_file(lat_dir)?;
        let key = key_for(lat_dir);
        if depth_of(&key) > 0 {
            push_depth(&key);
            return Ok(RepoLock { key, file: None });
        }
        FileExt::lock(&file).context("waiting for the repository lock")?;
        push_depth(&key);
        Ok(RepoLock { key, file: Some(file) })
    }

    /// Take the repository lock if it is free, without blocking.
    pub fn try_acquire(lat_dir: &Path) -> Result<Option<RepoLock>> {
        let file = open_lock_file(lat_dir)?;
        let key = key_for(lat_dir);
        if depth_of(&key) > 0 {
            push_depth(&key);
            return Ok(Some(RepoLock { key, file: None }));
        }
        if FileExt::try_lock(&file).is_ok() {
            push_depth(&key);
            return Ok(Some(RepoLock { key, file: Some(file) }));
        }
        Ok(None)
    }
}

impl Drop for RepoLock {
    fn drop(&mut self) {
        pop_depth(&self.key);
        if let Some(file) = self.file.take() {
            let _ = FileExt::unlock(&file);
        }
    }
}
