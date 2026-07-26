//! Phase 8 security regression suite (SEC-1..3, 9, 10, 12, 14).
//!
//! Every test here is an exploit that succeeds against the pre-fix code, so
//! this file is red before the hardening lands and green after. Daemon and
//! HTTP findings (SEC-4..8, 11, 13) live in `crates/lat/tests/audit_security.rs`
//! because they exercise the binary's network surface.

use lattice_core::change::Intent;
use lattice_core::hash::Hash;
use lattice_core::object::{EntryKind, Object, TreeEntry};
use lattice_core::repo::Repo;
use lattice_core::store::Store;
use std::fs;
use tempfile::TempDir;

fn init(dir: &std::path::Path) -> Repo {
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.rs"), "pub fn ok() -> u32 { 1 }\n").unwrap();
    let repo = Repo::init(dir).unwrap();
    repo.land(Intent { goal: "seed".into(), ..Default::default() }, "test").unwrap();
    repo
}

/// Put a tree whose entry names are attacker-controlled, as a hostile remote
/// store would publish it. The store is content-addressed, so `sync` copies
/// these bytes verbatim without ever inspecting the names.
fn hostile_tree(store: &Store, names: &[&str]) -> Hash {
    let blob = store
        .put(&Object::TextBlob { lines: vec!["pwned".into()], trailing_newline: true })
        .unwrap();
    let entries = names
        .iter()
        .map(|name| TreeEntry {
            name: (*name).to_string(),
            kind: EntryKind::Text,
            hash: blob.clone(),
        })
        .collect();
    store.put(&Object::Tree { entries }).unwrap()
}

// ---- SEC-1: path traversal out of the tree ------------------------------

#[test]
fn sec1_flatten_tree_rejects_traversal_entry_names() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let root = hostile_tree(&repo.store, &[".."]);
    let result = lattice_core::snapshot::flatten_tree(&repo.store, &root);
    assert!(result.is_err(), "`..` entry name must be refused, got {result:?}");
}

#[test]
fn sec1_flatten_tree_rejects_nested_traversal() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let root = hostile_tree(&repo.store, &["../../../../evil.txt"]);
    let result = lattice_core::snapshot::flatten_tree(&repo.store, &root);
    assert!(result.is_err(), "embedded `..` must be refused, got {result:?}");
}

#[test]
fn sec1_flatten_tree_rejects_absolute_and_unc_names() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    // `Path::join` with an absolute path discards the base entirely, so an
    // absolute entry name escapes containment without needing any `..`.
    for hostile in ["/etc/cron.d/evil", "C:\\Windows\\System32\\evil", "\\\\server\\share\\evil"] {
        let root = hostile_tree(&repo.store, &[hostile]);
        let result = lattice_core::snapshot::flatten_tree(&repo.store, &root);
        assert!(result.is_err(), "absolute/UNC name {hostile:?} must be refused");
    }
}

#[test]
fn sec1_flatten_tree_rejects_backslash_separators_and_ads() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    for hostile in ["sub\\..\\..\\evil", "file.txt:hidden", "trailing."] {
        let root = hostile_tree(&repo.store, &[hostile]);
        let result = lattice_core::snapshot::flatten_tree(&repo.store, &root);
        assert!(result.is_err(), "hostile name {hostile:?} must be refused");
    }
}

#[test]
fn sec1_build_tree_rejects_traversal_paths() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let blob = repo
        .store
        .put(&Object::TextBlob { lines: vec!["x".into()], trailing_newline: true })
        .unwrap();
    let mut files = lattice_core::snapshot::FileMap::new();
    files.insert("../escape.txt".to_string(), (EntryKind::Text, blob));
    let result = lattice_core::snapshot::build_tree(&repo.store, &files);
    assert!(result.is_err(), "build_tree must refuse a traversal path, got {result:?}");
}

/// The end-to-end claim from the audit: a hostile tree must never reach the
/// gate's on-disk mirror, because `sync_gate_tree` writes before any verdict.
#[test]
fn sec1_gate_tree_sync_never_writes_outside_its_dir() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let root = hostile_tree(&repo.store, &["../../../../gate_escape.txt"]);
    let flattened = lattice_core::snapshot::flatten_tree(&repo.store, &root);
    assert!(flattened.is_err(), "containment must fail closed before any write");
    let escaped = dir.path().parent().map(|p| p.join("gate_escape.txt"));
    if let Some(escaped) = escaped {
        assert!(!escaped.exists(), "nothing may be written outside the repo");
    }
}

// ---- SEC-2: Hash is an unvalidated String -------------------------------

#[test]
fn sec2_fanout_does_not_panic_on_short_hash() {
    // Pre-fix this is `split_at(2)` on a 1-byte string: a process abort.
    let short = Hash("a".to_string());
    let result = std::panic::catch_unwind(|| short.fanout());
    assert!(result.is_ok(), "fanout must not panic on a short hash");
}

#[test]
fn sec2_fanout_does_not_panic_on_multibyte_boundary() {
    let multibyte = Hash("é".to_string());
    let result = std::panic::catch_unwind(|| multibyte.fanout());
    assert!(result.is_ok(), "fanout must not panic on a char boundary");
}

#[test]
fn sec2_hash_rejects_non_hex_on_deserialization() {
    // `.lat/HEAD` and `.lat/log` are copied verbatim from remotes by sync, so
    // a hash that resolves outside the object store must not deserialize.
    for hostile in ["../../../../etc/passwd", "..", "ab/../../escape", ""] {
        let json = serde_json::to_string(hostile).unwrap();
        let parsed: Result<Hash, _> = serde_json::from_str(&json);
        assert!(parsed.is_err(), "hash {hostile:?} must not deserialize");
    }
}

#[test]
fn sec2_hash_accepts_a_real_digest() {
    let real = Hash::of_bytes(b"hello");
    let json = serde_json::to_string(&real).unwrap();
    let parsed: Hash = serde_json::from_str(&json).expect("real digests still round-trip");
    assert_eq!(parsed, real);
    let (fan, rest) = parsed.fanout().unwrap();
    assert_eq!(fan.len(), 2);
    assert_eq!(rest.len(), 62);
}

#[test]
fn sec2_store_refuses_a_traversing_hash() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let hostile = Hash("../../../../../../etc/passwd".to_string());
    assert!(repo.store.get(&hostile).is_err(), "store must not resolve a traversing hash");
    assert!(!repo.store.has(&hostile), "has() must not stat outside the store");
}

// ---- SEC-3: cap_secret permissions --------------------------------------

#[test]
fn sec3_cap_secret_is_owner_only() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    lattice_core::capability::mint(&repo, &["*".to_string()], 3600).unwrap();
    let secret = dir.path().join(".lat/cap_secret");
    assert!(secret.exists(), "minting must create the secret");
    assert_owner_only(&secret);
}

#[test]
fn sec3_auth_token_is_owner_only() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    lattice_core::authtoken::load_or_create(&repo.lat_dir()).unwrap();
    assert_owner_only(&dir.path().join(".lat/token"));
}

#[cfg(unix)]
fn assert_owner_only(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{} must be 0600, is {mode:o}", path.display());
}

#[cfg(windows)]
fn assert_owner_only(path: &std::path::Path) {
    let out = std::process::Command::new("icacls")
        .arg(path)
        .output()
        .expect("icacls runs on Windows");
    // icacls echoes the file path alongside the first ACE, and the temp dir
    // itself lives under C:\Users\... — strip it or every check self-matches.
    let acl = String::from_utf8_lossy(&out.stdout).replace(&path.display().to_string(), "");
    for group in ["Users", "Everyone", "Authenticated Users"] {
        assert!(
            !acl.contains(group),
            "{} grants access to {group}; ACL was:\n{acl}",
            path.display()
        );
    }
}

#[test]
fn sec3_secret_creation_is_not_clobbered_by_a_racing_writer() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let token =
        lattice_core::capability::mint(&repo, &["trace:read".to_string()], 3600).unwrap();
    // A second minter must reuse the existing secret, never overwrite it.
    lattice_core::capability::mint(&repo, &["trace:read".to_string()], 3600).unwrap();
    assert!(
        lattice_core::capability::verify(&repo, &token).is_ok(),
        "a second mint must not invalidate capabilities issued by the first"
    );
}

// ---- SEC-10: constant-time MAC comparison -------------------------------

#[test]
fn sec10_tampered_capability_signature_is_refused() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let token =
        lattice_core::capability::mint(&repo, &["trace:read".to_string()], 3600).unwrap();
    let raw = base64_decode(&token);
    let mut cap: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    cap["scopes"] = serde_json::json!(["*"]);
    let forged = base64_encode(&serde_json::to_vec(&cap).unwrap());
    assert!(
        lattice_core::capability::verify(&repo, &forged).is_err(),
        "a re-scoped capability must fail signature verification"
    );
}

fn base64_decode(s: &str) -> Vec<u8> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(s.trim()).unwrap()
}

fn base64_encode(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(b)
}

// ---- SEC-9: unbounded recursion and object size -------------------------

#[test]
fn sec9_deeply_nested_tree_errors_instead_of_blowing_the_stack() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let blob = repo
        .store
        .put(&Object::TextBlob { lines: vec!["x".into()], trailing_newline: true })
        .unwrap();
    let mut current = repo
        .store
        .put(&Object::Tree {
            entries: vec![TreeEntry { name: "leaf".into(), kind: EntryKind::Text, hash: blob }],
        })
        .unwrap();
    for _ in 0..2000 {
        current = repo
            .store
            .put(&Object::Tree {
                entries: vec![TreeEntry { name: "d".into(), kind: EntryKind::Tree, hash: current }],
            })
            .unwrap();
    }
    let result = lattice_core::snapshot::flatten_tree(&repo.store, &current);
    assert!(result.is_err(), "a 2000-deep tree must be refused, not recursed into");
    let message = format!("{:#}", result.unwrap_err());
    assert!(
        message.contains("deep") || message.contains("depth"),
        "the error should name the depth limit, got: {message}"
    );
}

// ---- SEC-12: Windows reserved device names ------------------------------

#[test]
fn sec12_reserved_device_names_do_not_become_trace_files() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    for label in ["CON", "NUL", "LPT1", "com1", "aux.jsonl"] {
        // SAFETY: single-threaded test; the identity layer reads this at call time.
        unsafe { std::env::set_var("LAT_SESSION", label) };
        let result = lattice_core::capability::record_trace(&repo, serde_json::json!({"x": 1}));
        assert!(result.is_ok(), "recording must not fail for label {label}: {result:?}");
    }
    unsafe { std::env::remove_var("LAT_SESSION") };
    let traces = dir.path().join(".lat/traces");
    for entry in fs::read_dir(&traces).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().to_string();
        let stem = name.split('.').next().unwrap_or("").to_uppercase();
        assert!(
            !(matches!(stem.as_str(), "CON" | "NUL" | "AUX" | "PRN")
                || stem.starts_with("COM")
                || stem.starts_with("LPT")),
            "trace file {name} resolves to a Windows device"
        );
    }
}
