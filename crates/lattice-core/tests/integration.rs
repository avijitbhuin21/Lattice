//! Integration tests: store + redaction, CST round-trip, chunked binaries,
//! symbol identity across rename/move, snapshot diff, and git interop.

use lattice_core::change::Intent;
use lattice_core::cst::{ingest_file, materialize_file, CHUNK_THRESHOLD};
use lattice_core::gitio;
use lattice_core::object::{EntryKind, Object};
use lattice_core::repo::Repo;
use lattice_core::snapshot::{diff_to_ops, snapshot_dir, text_contents};
use lattice_core::store::{Fetched, Store};
use lattice_core::symbols::{extract_decls, RawDecl, SymbolTable};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;
use tempfile::TempDir;

fn temp_store() -> (TempDir, Store) {
    let dir = TempDir::new().unwrap();
    let store = Store::open(dir.path().join("objects")).unwrap();
    (dir, store)
}

#[test]
fn store_roundtrip_and_dedup() {
    let (_dir, store) = temp_store();
    let obj = Object::TextBlob { lines: vec!["hello".into()], trailing_newline: true };
    let h1 = store.put(&obj).unwrap();
    let h2 = store.put(&obj).unwrap();
    assert_eq!(h1, h2, "identical content must dedupe to one hash");
    assert_eq!(store.get(&h1).unwrap(), obj);
}

#[test]
fn redaction_tombstone_preserves_address() {
    let (_dir, store) = temp_store();
    let obj = Object::TextBlob { lines: vec!["AKIA-SECRET-KEY".into()], trailing_newline: false };
    let hash = store.put(&obj).unwrap();
    store.redact(&hash, "security-bot", "leaked credential").unwrap();
    assert!(store.has(&hash), "tombstone keeps the original address");
    assert!(store.get(&hash).is_err(), "live read of redacted object must fail");
    match store.fetch(&hash).unwrap() {
        Fetched::Redacted { who, why, .. } => {
            assert_eq!(who, "security-bot");
            assert_eq!(why, "leaked credential");
        }
        other => panic!("expected tombstone, got {other:?}"),
    }
    assert_eq!(store.tombstones().unwrap(), vec![hash.clone()]);
    assert!(store.redact(&hash, "x", "y").is_err(), "double redaction rejected");
}

#[test]
fn rust_cst_roundtrip_byte_identical() {
    let (_dir, store) = temp_store();
    let src = "/// Doc comment.\nfn main() {\n    let x = 42; // note\n    println!(\"{x}\");\n}\n\nstruct Point { x: i32, y: i32 }\n";
    let (kind, hash) = ingest_file(&store, "main.rs", src.as_bytes()).unwrap();
    assert_eq!(kind, EntryKind::Cst, "valid rust must parse to CST");
    let bytes = materialize_file(&store, kind, &hash).unwrap();
    assert_eq!(bytes, src.as_bytes(), "CST render must be byte-identical");
}

#[test]
fn typescript_cst_roundtrip_byte_identical() {
    let (_dir, store) = temp_store();
    let src = "export function greet(name: string): string {\n  return `hi ${name}`;\n}\n\ninterface User { id: number }\n";
    let (kind, hash) = ingest_file(&store, "app.ts", src.as_bytes()).unwrap();
    assert_eq!(kind, EntryKind::Cst);
    let bytes = materialize_file(&store, kind, &hash).unwrap();
    assert_eq!(bytes, src.as_bytes());
}

#[test]
fn broken_source_falls_back_to_text() {
    let (_dir, store) = temp_store();
    let src = "fn broken( {{{ this is not rust\n";
    let (kind, hash) = ingest_file(&store, "broken.rs", src.as_bytes()).unwrap();
    assert_eq!(kind, EntryKind::Text, "unparseable file degrades to text blob");
    let bytes = materialize_file(&store, kind, &hash).unwrap();
    assert_eq!(bytes, src.as_bytes());
}

#[test]
fn binary_and_chunked_roundtrip() {
    let (_dir, store) = temp_store();
    let small: Vec<u8> = vec![0u8, 159, 146, 150, 255, 1, 2];
    let (kind, hash) = ingest_file(&store, "blob.bin", &small).unwrap();
    assert_eq!(kind, EntryKind::Binary);
    assert_eq!(materialize_file(&store, kind, &hash).unwrap(), small);

    let mut big = Vec::with_capacity(CHUNK_THRESHOLD * 3);
    let mut seed = 0x12345678u32;
    while big.len() < CHUNK_THRESHOLD * 3 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        big.extend_from_slice(&seed.to_le_bytes());
    }
    let (kind, hash) = ingest_file(&store, "big.bin", &big).unwrap();
    assert_eq!(kind, EntryKind::ChunkedBinary, "large binary must chunk");
    match store.get(&hash).unwrap() {
        Object::ChunkedBlob { chunks, total_len } => {
            assert!(chunks.len() > 1, "expected multiple FastCDC chunks");
            assert_eq!(total_len, big.len() as u64);
        }
        other => panic!("expected chunked blob, got {other:?}"),
    }
    assert_eq!(materialize_file(&store, kind, &hash).unwrap(), big);
}

fn extract_map(files: &[(&str, &str)]) -> BTreeMap<String, Vec<RawDecl>> {
    files
        .iter()
        .map(|(path, text)| {
            let name = path.rsplit('/').next().unwrap();
            (path.to_string(), extract_decls(name, text))
        })
        .collect()
}

#[test]
fn symbol_identity_survives_rename_and_move() {
    let mut table = SymbolTable::default();
    let v1 = extract_map(&[("src/a.rs", "fn alpha() { body(); }\n")]);
    table.reconcile(&v1);
    let id = table.symbols[0].id.clone();

    let v2 = extract_map(&[("src/a.rs", "fn omega() { body(); }\n")]);
    let events = table.reconcile(&v2);
    assert_eq!(events.len(), 1, "rename must be one event, got {events:?}");
    assert_eq!(table.symbols[0].id, id, "identity survives rename");
    assert_eq!(table.symbols[0].name, "omega");

    let v3 = extract_map(&[("src/a.rs", ""), ("src/b.rs", "fn omega() { body(); }\n")]);
    let events = table.reconcile(&v3);
    assert_eq!(events.len(), 1, "move must be one event, got {events:?}");
    assert_eq!(table.symbols[0].id, id, "identity survives move");
    assert_eq!(table.symbols[0].path, "src/b.rs");
}

#[test]
fn diff_infers_typed_ops() {
    let mut table = SymbolTable::default();
    let old: BTreeMap<String, String> = BTreeMap::from([(
        "lib.rs".to_string(),
        "fn keep() { a(); }\nfn drop_me() { old_stuff(); }\n".to_string(),
    )]);
    table.reconcile(&extract_map(&[(
        "lib.rs",
        "fn keep() { a(); }\nfn drop_me() { old_stuff(); }\n",
    )]));
    let new: BTreeMap<String, String> = BTreeMap::from([(
        "lib.rs".to_string(),
        "fn keep() { b(); }\nfn fresh() { new_stuff(); }\n".to_string(),
    )]);
    let ops = diff_to_ops(&old, &new, &mut table);
    let described: Vec<String> = ops.iter().map(|o| format!("{o:?}")).collect();
    assert!(
        ops.iter().any(|o| matches!(o, lattice_core::algebra::Op::ModifyBody { .. })),
        "expected ModifyBody in {described:?}"
    );
    assert!(ops.iter().any(|o| matches!(o, lattice_core::algebra::Op::AddDecl { name, .. } if name == "fresh")));
    assert!(ops.iter().any(|o| matches!(o, lattice_core::algebra::Op::DeleteDecl { .. })));
}

fn write(dir: &std::path::Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn end_to_end_repo_flow() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(root, "src/lib.rs", "fn alpha() { one(); }\n");
    write(root, "README.md", "# demo\n");

    let repo = Repo::init(root).unwrap();
    let first = repo
        .land(Intent { goal: "Initial snapshot".into(), ..Default::default() }, "test")
        .unwrap();

    write(root, "src/lib.rs", "fn omega() { one(); }\n");
    let second = repo
        .land(Intent { goal: "Rename alpha to omega".into(), ..Default::default() }, "test")
        .unwrap();
    assert_ne!(first, second);

    let change = repo.get_change(&second).unwrap();
    assert!(
        change.operations.iter().any(|o| matches!(o, lattice_core::algebra::Op::Rename { .. })),
        "land must infer a Rename op, got {:?}",
        change.operations
    );
    assert!(change.human_render.unified_diff.contains("-fn alpha"));
    assert!(!change.provenance.author.is_empty());
    assert!(!change.provenance.session.is_empty());

    let hits = repo.why("omega").unwrap();
    assert_eq!(hits.len(), 2, "why follows the symbol: initial add + rename");
    assert!(hits[1].2.iter().any(|t| t.contains("renamed")), "rename hit: {:?}", hits[1].2);

    let report = repo.status().unwrap();
    assert!(report.added.is_empty() && report.modified.is_empty() && report.deleted.is_empty());

    let exported = gitio::export_mirror(&repo).unwrap();
    assert_eq!(exported, 2, "both changes render as mirror commits");
    let mismatches = gitio::verify_mirror(&repo).unwrap();
    assert!(mismatches.is_empty(), "mirror must be byte-identical: {mismatches:?}");

    let mirror = root.join(".lat").join("mirror");
    let log = Command::new("git")
        .args(["-C", mirror.to_str().unwrap(), "log", "--format=%s"])
        .output()
        .unwrap();
    let log_text = String::from_utf8_lossy(&log.stdout);
    assert!(log_text.contains("Rename alpha to omega"), "mirror log: {log_text}");
}

#[test]
fn git_import_ingests_history() {
    let src_dir = TempDir::new().unwrap();
    let src = src_dir.path();
    let run = |args: &[&str]| {
        let out = Command::new("git").arg("-C").arg(src).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    run(&["init", "--quiet"]);
    run(&["config", "user.name", "importer-test"]);
    run(&["config", "user.email", "t@example.com"]);
    write(src, "main.rs", "fn main() {}\n");
    run(&["add", "-A"]);
    run(&["commit", "--quiet", "-m", "first commit"]);
    write(src, "main.rs", "fn main() { println!(\"hi\"); }\n");
    run(&["add", "-A"]);
    run(&["commit", "--quiet", "-m", "second commit"]);

    let dst_dir = TempDir::new().unwrap();
    let repo = Repo::init(dst_dir.path()).unwrap();
    let imported = gitio::import_git(&repo, src).unwrap();
    assert_eq!(imported, 2);
    let ids = repo.log_ids().unwrap();
    assert_eq!(ids.len(), 2);
    let last = repo.get_change(ids.last().unwrap()).unwrap();
    assert_eq!(last.provenance.runtime, "git-import");
    assert_eq!(last.provenance.author, "importer-test");
    assert!(last.intent.goal.contains("second commit"));

    let files = snapshot_dir(&repo.store, dst_dir.path()).unwrap();
    let texts = text_contents(&repo.store, &files).unwrap();
    assert!(texts.is_empty(), "import must not touch the working tree");
}
