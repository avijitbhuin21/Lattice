//! On-disk content-addressed store with first-class redaction (§3.2.1).

use crate::hash::Hash;
use crate::object::Object;
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Objects larger than this are refused before deserialization. Untrusted
/// objects arrive through `sync::copy_missing_objects` before any gate or
/// policy check, so an unbounded `from_slice` is a pre-auth memory sink
/// (SEC-9). The ceiling is above `snapshot::MAX_FILE_BYTES` because a text
/// blob JSON-encodes larger than the file it came from.
pub const MAX_OBJECT_BYTES: u64 = 256 << 20;

/// Result of a read: live content or a redaction tombstone.
#[derive(Debug)]
pub enum Fetched {
    Live(Box<Object>),
    Redacted { who: String, when_unix: u64, why: String },
}

/// A content-addressed object store rooted at `<repo>/.lat/objects`.
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// Open (or create) a store under the given objects directory.
    pub fn open(objects_dir: impl Into<PathBuf>) -> Result<Self> {
        let root = objects_dir.into();
        fs::create_dir_all(&root)?;
        Ok(Store { root })
    }

    fn path_for(&self, hash: &Hash) -> Result<PathBuf> {
        let (fan, rest) = hash.fanout()?;
        Ok(self.root.join(fan).join(rest))
    }

    /// Write an object; returns its content hash. Idempotent.
    pub fn put(&self, obj: &Object) -> Result<Hash> {
        let hash = obj.hash();
        let path = self.path_for(&hash)?;
        if !path.exists() {
            fs::create_dir_all(path.parent().unwrap())?;
            crate::fsutil::write_new_atomic(&path, &obj.canonical_bytes())
                .with_context(|| format!("writing object {hash}"))?;
        }
        Ok(hash)
    }

    /// Read an object, distinguishing live content from tombstones.
    pub fn fetch(&self, hash: &Hash) -> Result<Fetched> {
        let path = self.path_for(hash)?;
        let bytes = fs::read(&path).with_context(|| format!("object {hash} not found"))?;
        if bytes.len() as u64 > MAX_OBJECT_BYTES {
            bail!(
                "object {hash} is {} bytes, over the {MAX_OBJECT_BYTES}-byte limit",
                bytes.len()
            );
        }
        let obj: Object = serde_json::from_slice(&bytes)
            .with_context(|| format!("corrupt object {hash}"))?;
        if let Object::Tombstone { who, when_unix, why, .. } = obj {
            return Ok(Fetched::Redacted { who, when_unix, why });
        }
        Ok(Fetched::Live(Box::new(obj)))
    }

    /// Read a live object, failing on tombstones.
    pub fn get(&self, hash: &Hash) -> Result<Object> {
        match self.fetch(hash)? {
            Fetched::Live(obj) => Ok(*obj),
            Fetched::Redacted { who, why, .. } => {
                bail!("object {hash} is redacted (by {who}: {why})")
            }
        }
    }

    /// True if the store holds this hash (live or tombstoned). A malformed id
    /// resolves to nothing rather than stat-ing outside the store.
    pub fn has(&self, hash: &Hash) -> bool {
        self.path_for(hash).is_ok_and(|p| p.exists())
    }

    /// Redact an object in place: its content is replaced by a tombstone that
    /// keeps the original hash as the address, so parent hashes stay valid.
    pub fn redact(&self, hash: &Hash, who: &str, why: &str) -> Result<()> {
        let path = self.path_for(hash)?;
        if !path.exists() {
            bail!("cannot redact {hash}: object not found");
        }
        if matches!(self.fetch(hash)?, Fetched::Redacted { .. }) {
            bail!("object {hash} is already redacted");
        }
        let tomb = Object::Tombstone {
            original: hash.clone(),
            who: who.to_string(),
            when_unix: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
            why: why.to_string(),
        };
        fs::write(&path, tomb.canonical_bytes())?;
        Ok(())
    }

    /// List every tombstoned hash in the store ("no tombstoned content
    /// reachable" verifier support).
    pub fn tombstones(&self) -> Result<Vec<Hash>> {
        let mut out = Vec::new();
        for entry in walkdir::WalkDir::new(&self.root).min_depth(2).max_depth(2) {
            let entry = entry?;
            if !entry.file_type().is_file() {
                continue;
            }
            let fan = entry
                .path()
                .parent()
                .and_then(Path::file_name)
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            let rest = entry.file_name().to_str().unwrap_or_default();
            if rest.starts_with('.') {
                continue;
            }
            let hash = Hash(format!("{fan}{rest}"));
            if matches!(self.fetch(&hash)?, Fetched::Redacted { .. }) {
                out.push(hash);
            }
        }
        Ok(out)
    }
}
