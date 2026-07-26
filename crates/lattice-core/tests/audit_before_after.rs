//! Phase 8 before/after evidence, runnable on demand.
//!
//! `audit_security.rs` proves the fixes hold *today*. This file proves they
//! changed something: each check keeps the **original pre-fix implementation**
//! verbatim as a `before_*` function and runs it on the same input as the
//! shipped code, printing both verdicts. A fix that never mattered shows up
//! here as "before: refused / after: refused" and fails the assertion.
//!
//! Run it as a report:
//!   cargo test -p lattice-core --test audit_before_after -- --nocapture --test-threads=1
//!
//! Covers SEC-1, SEC-2, SEC-9, SEC-12 and PERF-8. SEC-15 and the O(repo)→
//! O(changed) findings are timing/concurrency claims that need their own
//! harnesses (`hardening.rs`, `audit_perf.rs`); their numbers are in
//! CHECKLIST.md Phase 8.

use lattice_core::change::Intent;
use lattice_core::hash::Hash;
use lattice_core::object::{EntryKind, Object, TreeEntry};
use lattice_core::repo::Repo;
use lattice_core::store::Store;
use std::fs;
use std::path::{Component, Path};
use tempfile::TempDir;

fn init(dir: &std::path::Path) -> Repo {
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.rs"), "pub fn ok() -> u32 { 1 }\n").unwrap();
    let repo = Repo::init(dir).unwrap();
    repo.land(Intent { goal: "seed".into(), ..Default::default() }, "test").unwrap();
    repo
}

/// True when joining `rel` onto `base` lands outside `base`, judged lexically.
fn escapes(base: &Path, rel: &str) -> bool {
    let joined = base.join(rel);
    let tail = joined.strip_prefix(base).unwrap_or(&joined).to_path_buf();
    let mut depth = 0i32;
    for component in tail.components() {
        match component {
            Component::ParentDir => depth -= 1,
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return true,
        }
        if depth < 0 {
            return true;
        }
    }
    false
}

// ---- SEC-1 --------------------------------------------------------------

/// Pre-fix `flatten_tree` path building: entry names were concatenated with no
/// validation at all, so every name below was accepted into the `FileMap`.
fn before_accepts_entry_name(_name: &str) -> bool {
    true
}

#[test]
fn sec1_traversal_before_after() {
    println!("\n=== SEC-1  tree entry name containment ===");
    let base = Path::new(if cfg!(windows) { r"C:\repo" } else { "/repo" });
    let hostile = [
        "..",
        "../../../../evil.txt",
        "sub/../../evil",
        "/etc/cron.d/evil",
        r"C:\Windows\System32\evil",
        r"\\server\share\evil",
        r"a\b",
        "file.txt:hidden",
        "trailing.",
        "CON",
    ];
    println!(
        "  {:<32} {:>16} {:>10}  escapes base?",
        "entry name", "BEFORE", "AFTER"
    );
    for name in hostile {
        let before = before_accepts_entry_name(name);
        let after = lattice_core::relpath::check_relpath(name).is_ok();
        println!(
            "  {:<32} {:>16} {:>10}  {}",
            format!("{name:?}"),
            if before { "ACCEPTED" } else { "refused" },
            if after { "ACCEPTED" } else { "refused" },
            escapes(base, name)
        );
        assert!(before, "the pre-fix code had no validation, so it accepted {name:?}");
        assert!(!after, "{name:?} must be refused after the fix");
    }

    // Same claim at the real API, not just the validator.
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let blob = repo
        .store
        .put(&Object::TextBlob { lines: vec!["pwned".into()], trailing_newline: true })
        .unwrap();
    let root = repo
        .store
        .put(&Object::Tree {
            entries: vec![TreeEntry {
                name: "../../../../evil.txt".into(),
                kind: EntryKind::Text,
                hash: blob,
            }],
        })
        .unwrap();
    let flattened = lattice_core::snapshot::flatten_tree(&repo.store, &root);
    println!("  flatten_tree(hostile tree) -> {}", describe(&flattened));
    assert!(flattened.is_err(), "flatten_tree must fail closed");
    println!("  ordinary paths still work: {}", lattice_core::relpath::check_relpath("a/b/c.rs").is_ok());
    assert!(lattice_core::relpath::check_relpath("a/b/c.rs").is_ok());
}

fn describe<T: std::fmt::Debug>(result: &anyhow::Result<T>) -> String {
    match result {
        Ok(_) => "Ok (accepted)".to_string(),
        Err(err) => format!("Err: {err}"),
    }
}

// ---- SEC-2 --------------------------------------------------------------

/// Pre-fix `Hash::fanout`: a bare `split_at(2)`, which aborts on a short id or
/// a non-UTF-8 char boundary.
fn before_fanout(hash: &str) -> (&str, &str) {
    hash.split_at(2)
}

#[test]
fn sec2_hash_validation_before_after() {
    println!("\n=== SEC-2  object id validation ===");
    println!("  {:<28} {:>22} {:>12}", "id", "BEFORE", "AFTER");
    for bad in ["a", "日本語", "../../../../etc/passwd", "", &"A".repeat(64)] {
        let before = std::panic::catch_unwind(|| before_fanout(bad));
        let before_label = match &before {
            Ok((fan, rest)) => format!("split -> {fan:?}+{}b", rest.len()),
            Err(_) => "PANIC (process abort)".to_string(),
        };
        let hash = Hash(bad.to_string());
        let after = hash.fanout();
        println!(
            "  {:<28} {:>22} {:>12}",
            format!("{bad:?}"),
            before_label,
            if after.is_ok() { "ACCEPTED" } else { "refused" }
        );
        assert!(after.is_err(), "{bad:?} must not resolve after the fix");
    }

    // Deserialization was `#[serde(transparent)]` over String: anything parsed.
    println!("\n  deserialization (`.lat/HEAD` and `.lat/log` come from remotes):");
    for bad in ["../../../../etc/passwd", "..", "ab/../../escape"] {
        let json = serde_json::to_string(bad).unwrap();
        let before: Result<String, _> = serde_json::from_str(&json);
        let after: Result<Hash, _> = serde_json::from_str(&json);
        println!(
            "    {:<28} BEFORE {:<10} AFTER {}",
            format!("{bad:?}"),
            if before.is_ok() { "ACCEPTED" } else { "refused" },
            if after.is_ok() { "ACCEPTED" } else { "refused" }
        );
        assert!(before.is_ok(), "the pre-fix transparent String accepted {bad:?}");
        assert!(after.is_err(), "{bad:?} must not deserialize after the fix");
    }

    let real = Hash::of_bytes(b"hello");
    let round: Hash = serde_json::from_str(&serde_json::to_string(&real).unwrap()).unwrap();
    println!("  real digest still round-trips: {}", round == real);
    assert_eq!(round, real);
}

// ---- SEC-9 --------------------------------------------------------------

/// Pre-fix `flatten_tree` recursion: no depth accounting, so the only bound
/// was the stack.
fn before_walk(store: &Store, hash: &Hash, prefix: &str, out: &mut Vec<String>) {
    if let Ok(Object::Tree { entries }) = store.get(hash) {
        for entry in entries {
            let path = if prefix.is_empty() {
                entry.name.clone()
            } else {
                format!("{prefix}/{}", entry.name)
            };
            if matches!(entry.kind, EntryKind::Tree) {
                before_walk(store, &entry.hash, &path, out);
            } else {
                out.push(path);
            }
        }
    }
}

const DEEP: usize = 3000;

fn deep_tree(repo: &Repo) -> Hash {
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
    for _ in 0..DEEP {
        current = repo
            .store
            .put(&Object::Tree {
                entries: vec![TreeEntry { name: "d".into(), kind: EntryKind::Tree, hash: current }],
            })
            .unwrap();
    }
    current
}

/// The unbounded walk, run in a child process because a stack overflow cannot
/// be caught — it takes the whole process down. Skipped unless the parent asks.
#[test]
fn sec9_unbounded_child() {
    if std::env::var("LAT_SEC9_CHILD").is_err() {
        return;
    }
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let root = deep_tree(&repo);
    // 256 KB makes the overflow deterministic at this depth. The point is not
    // the exact number: without a cap the safe depth is whatever the stack
    // happens to allow, which is not a safety property.
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let mut out = Vec::new();
            before_walk(&repo.store, &root, "", &mut out);
            out.len()
        })
        .unwrap();
    println!("child survived with {:?} entries", handle.join());
}

#[test]
fn sec9_recursion_depth_before_after() {
    println!("\n=== SEC-9  tree recursion depth ===");
    let exe = std::env::current_exe().unwrap();
    let child = std::process::Command::new(exe)
        .args(["--exact", "sec9_unbounded_child", "--nocapture"])
        .env("LAT_SEC9_CHILD", "1")
        .output()
        .expect("re-running this test binary as a child");
    println!(
        "  BEFORE (no depth cap, {DEEP}-deep tree): child exited with {:?}, success={}",
        child.status.code(),
        child.status.success()
    );
    assert!(
        !child.status.success(),
        "the pre-fix unbounded walk was expected to die; child said: {}",
        String::from_utf8_lossy(&child.stdout)
    );

    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    let root = deep_tree(&repo);
    let after = lattice_core::snapshot::flatten_tree(&repo.store, &root);
    println!("  AFTER  (depth cap): {}", describe(&after));
    assert!(after.is_err(), "a {DEEP}-deep tree must be refused, not recursed into");
    let message = format!("{:#}", after.unwrap_err());
    assert!(message.contains("deep") || message.contains("depth"), "error should name depth");
}

// ---- SEC-12 -------------------------------------------------------------

/// Pre-fix `trace_file_name`: stopped traversal and ADS but left Win32 device
/// names intact, and a device resolves regardless of extension.
fn before_trace_file_name(session: &str) -> String {
    format!("{}.jsonl", session.replace(['/', '\\', ':'], "_"))
}

#[test]
fn sec12_device_names_before_after() {
    println!("\n=== SEC-12  session label -> trace filename ===");
    println!("  {:<12} {:>18} {:>10}  {:>22} {:>10}", "label", "BEFORE", "device?", "AFTER", "device?");
    for label in ["CON", "NUL", "LPT1", "com1", "aux.jsonl"] {
        let dir = TempDir::new().unwrap();
        let repo = init(dir.path());
        // SAFETY: single-threaded test run (--test-threads=1).
        unsafe { std::env::set_var("LAT_SESSION", label) };
        lattice_core::capability::record_trace(&repo, serde_json::json!({"x": 1})).unwrap();
        unsafe { std::env::remove_var("LAT_SESSION") };

        let produced = fs::read_dir(dir.path().join(".lat/traces"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .file_name()
            .to_string_lossy()
            .to_string();
        let before = before_trace_file_name(label);
        let before_dev = lattice_core::relpath::is_reserved_device_name(&before);
        let after_dev = lattice_core::relpath::is_reserved_device_name(&produced);
        println!(
            "  {label:<12} {before:>18} {:>10}  {produced:>22} {:>10}",
            before_dev, after_dev
        );
        assert!(before_dev, "the pre-fix name {before} resolved to a device");
        assert!(!after_dev, "the produced name {produced} must not resolve to a device");
    }
}

// ---- PERF-8 -------------------------------------------------------------

#[test]
fn perf8_reference_narrowing_before_after() {
    println!("\n=== PERF-8  def/refs parse narrowing ===");
    let dir = TempDir::new().unwrap();
    const FILES: usize = 60;
    for f in 0..FILES {
        let path = dir.path().join(format!("src/file{f}.rs"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("pub fn f{f}() -> u32 {{ {f} }}\npub struct S{f} {{ pub a: u32 }}\n"))
            .unwrap();
    }
    fs::write(dir.path().join("src/caller.rs"), "pub fn call() -> u32 { f0() }\n").unwrap();
    let repo = Repo::init(dir.path()).unwrap();
    repo.land(Intent { goal: "seed".into(), ..Default::default() }, "test").unwrap();

    // The pre-fix loop parsed every candidate text file, so the candidate
    // count *is* the pre-fix parse count.
    let head = repo.head().unwrap().unwrap();
    let candidates = lattice_core::snapshot::flatten_tree(&repo.store, &repo.get_change(&head).unwrap().tree)
        .map(|files| files.len())
        .unwrap_or(FILES + 1) as u64;

    let before_count = lattice_core::parsers::parse_count();
    let refs = lattice_core::query::references(&repo, "f0", None).unwrap();
    let after_parses = lattice_core::parsers::parse_count() - before_count;

    let before_count = lattice_core::parsers::parse_count();
    let defs = lattice_core::query::definition(&repo, "f0", None).unwrap();
    let def_parses = lattice_core::parsers::parse_count() - before_count;

    println!("  candidate files in tree:        {candidates}");
    println!("  refs(\"f0\") parses   BEFORE {candidates:>4}   AFTER {after_parses:>4}   hits={}", refs.len());
    println!("  def(\"f0\")  parses   BEFORE {candidates:>4}   AFTER {def_parses:>4}   hits={}", defs.len());
    assert!(after_parses < candidates / 4, "narrowing must cut parses substantially");
    assert!(def_parses < candidates / 4, "narrowing must cut parses substantially");

    // A narrowing bug would look like an even better number, so pin correctness.
    let paths: Vec<&str> = refs.iter().map(|h| h.path.as_str()).collect();
    println!("  cross-file reference preserved: {}", paths.contains(&"src/caller.rs"));
    assert!(paths.contains(&"src/caller.rs"), "cross-file hit must survive narrowing: {paths:?}");
    assert_eq!(defs.len(), 1, "exactly one definition of f0");
    assert_eq!(defs[0].path, "src/file0.rs");
    println!("=== end before/after evidence ===\n");
}
