//! Relative-path containment for untrusted tree entries (SEC-1).
//!
//! Tree entry names arrive from remote stores verbatim — the object store is
//! content-addressed, so `sync` never inspects them. Every path that reaches a
//! disk-write sink (`gate::sync_gate_tree`, `workspace::materialize`,
//! `gitio::export`, `repo::sync_workdir`) must therefore be proven to stay
//! under its base directory *before* the write, and before any gate verdict
//! exists.
//!
//! This is deliberately stricter than "does it escape on this OS": a name that
//! is harmless on Linux and lethal on Windows (`C:\evil`, `foo:ads`, `CON`)
//! is rejected everywhere, so a repository cannot be made portable-hostile.
//! `pathcase` is the sibling guard for case-folding collisions; it is not a
//! containment check.

use anyhow::{bail, Result};

/// Maximum tree nesting depth. Deeper trees are refused rather than recursed
/// into, because a stack overflow is an unrecoverable abort (SEC-9).
pub const MAX_TREE_DEPTH: usize = 256;

/// Maximum length of a single path component.
pub const MAX_COMPONENT_BYTES: usize = 255;

/// Maximum length of a whole relative path.
pub const MAX_PATH_BYTES: usize = 4096;

const RESERVED_STEMS: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// True when a name resolves to a Win32 character device regardless of the
/// extension it carries (`CON`, `NUL.txt`, `lpt1.jsonl` all open the device).
pub fn is_reserved_device_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    let stem = stem.trim_end_matches([' ', '.']);
    RESERVED_STEMS.iter().any(|r| r.eq_ignore_ascii_case(stem))
}

/// Validate one tree entry name: a single path component, nothing else.
pub fn check_component(name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("tree entry has an empty name");
    }
    if name.len() > MAX_COMPONENT_BYTES {
        bail!("tree entry name is {} bytes, over the {MAX_COMPONENT_BYTES} limit", name.len());
    }
    if name == "." || name == ".." {
        bail!("tree entry name `{name}` traverses out of the tree");
    }
    if name.contains('/') || name.contains('\\') {
        bail!("tree entry name `{name}` contains a path separator");
    }
    if name.contains(':') {
        bail!("tree entry name `{name}` contains a drive or alternate-data-stream marker");
    }
    if let Some(bad) = name.chars().find(|c| c.is_control()) {
        bail!("tree entry name `{name}` contains control character {:?}", bad);
    }
    if name.ends_with('.') || name.ends_with(' ') {
        bail!("tree entry name `{name}` ends with a dot or space, which Windows silently strips");
    }
    if is_reserved_device_name(name) {
        bail!("tree entry name `{name}` resolves to a reserved device");
    }
    Ok(())
}

/// Validate a whole `a/b/c` relative path built from tree entry names.
pub fn check_relpath(path: &str) -> Result<()> {
    if path.is_empty() {
        bail!("empty relative path");
    }
    if path.len() > MAX_PATH_BYTES {
        bail!("relative path is {} bytes, over the {MAX_PATH_BYTES} limit", path.len());
    }
    if path.starts_with('/') || path.starts_with('\\') {
        bail!("`{path}` is absolute; Path::join would discard the base directory");
    }
    // `C:foo` is drive-relative and `C:\foo` is absolute; both escape the base.
    if path.as_bytes().get(1) == Some(&b':') {
        bail!("`{path}` is drive-qualified; Path::join would discard the base directory");
    }
    let components: Vec<&str> = path.split('/').collect();
    if components.len() > MAX_TREE_DEPTH {
        bail!("`{path}` is {} components deep, over the {MAX_TREE_DEPTH} limit", components.len());
    }
    for component in components {
        check_component(component)?;
    }
    Ok(())
}

/// Join a validated relative path under a base directory and prove the result
/// stays inside it. Used at every sink that turns a `FileMap` key into a real
/// filesystem write.
pub fn contained_join(base: &std::path::Path, rel: &str) -> Result<std::path::PathBuf> {
    check_relpath(rel)?;
    let joined = base.join(rel);
    // Lexical re-check: `check_relpath` already forbids `..`, so this only
    // catches a base that is itself relative and a platform that resolves the
    // join differently than expected.
    let mut depth = 0i32;
    for component in joined.strip_prefix(base).unwrap_or(&joined).components() {
        match component {
            std::path::Component::ParentDir => depth -= 1,
            std::path::Component::CurDir => {}
            std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                bail!("`{rel}` escaped its base directory")
            }
            std::path::Component::Normal(_) => depth += 1,
        }
        if depth < 0 {
            bail!("`{rel}` escaped its base directory");
        }
    }
    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_ordinary_paths() {
        for good in ["a", "a/b/c.rs", "crates/lattice-core/src/lib.rs", "a.b.c", "_x-1"] {
            check_relpath(good).unwrap_or_else(|e| panic!("{good} should be accepted: {e}"));
        }
    }

    #[test]
    fn rejects_traversal_and_absolutes() {
        for bad in [
            "..",
            "../x",
            "a/../../b",
            "/etc/passwd",
            "\\windows\\evil",
            "C:\\evil",
            "C:evil",
            "\\\\server\\share",
            "a\\b",
            "a:b",
            "CON",
            "nul.txt",
            "LPT1.jsonl",
            "trailing.",
            "trailing ",
            "",
        ] {
            assert!(check_relpath(bad).is_err(), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn rejects_paths_deeper_than_the_limit() {
        let deep = vec!["d"; MAX_TREE_DEPTH + 1].join("/");
        assert!(check_relpath(&deep).is_err());
    }
}
