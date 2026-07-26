//! PERF-10: the parallel cold-ingest path must produce byte-identical results
//! to ingesting the same files one at a time.
//!
//! Its own test binary on purpose. `audit_perf.rs` asserts on process-global
//! counters, and this test both bumps those counters and saturates every core;
//! running them in one binary would let cargo's parallel test runner corrupt
//! the other harness's measurements.

use lattice_core::snapshot::{build_tree, snapshot_dir_cached, FileMap};
use lattice_core::store::Store;
use std::fs;
use std::time::Instant;
use tempfile::TempDir;

const MODULES: usize = 20;
const FILES_PER_MODULE: usize = 20;

fn write(dir: &std::path::Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn phase8_parallel_cold_snapshot_matches_sequential() {
    let dir = TempDir::new().unwrap();
    let mut rels = Vec::new();
    for m in 0..MODULES {
        for f in 0..FILES_PER_MODULE {
            let rel = format!("crates/mod{m}/src/file{f}.rs");
            write(
                dir.path(),
                &rel,
                &format!(
                    "pub fn f{m}_{f}() -> u32 {{ {m} }}\n\
                     pub struct S{m}_{f} {{ pub a: u32 }}\n"
                ),
            );
            rels.push(rel);
        }
    }

    let parallel_dir = TempDir::new().unwrap();
    let parallel_store = Store::open(parallel_dir.path().join("objects")).unwrap();
    let cache = parallel_dir.path().join("statcache.json");
    let t0 = Instant::now();
    let (files, stats) = snapshot_dir_cached(&parallel_store, dir.path(), &cache).unwrap();
    let parallel_ms = t0.elapsed().as_millis();

    let sequential_dir = TempDir::new().unwrap();
    let sequential_store = Store::open(sequential_dir.path().join("objects")).unwrap();
    let t0 = Instant::now();
    let mut expected = Vec::new();
    for rel in &rels {
        let bytes = fs::read(dir.path().join(rel)).unwrap();
        let name = rel.rsplit('/').next().unwrap();
        let entry = lattice_core::cst::ingest_file(&sequential_store, name, &bytes).unwrap();
        expected.push((rel.clone(), entry));
    }
    let sequential_ms = t0.elapsed().as_millis();

    println!(
        "\n=== PERF-10 cold ingest, {} files: sequential {sequential_ms}ms -> parallel {parallel_ms}ms ===",
        rels.len()
    );

    assert_eq!(stats.rehashed, rels.len(), "every file was a cold miss");
    for (rel, (kind, hash)) in &expected {
        let got = files
            .get(rel)
            .unwrap_or_else(|| panic!("{rel} missing from the parallel snapshot"));
        assert_eq!(&got.0, kind, "{rel}: entry kind differs from sequential ingest");
        assert_eq!(&got.1, hash, "{rel}: content hash differs from sequential ingest");
    }

    // The tree hash is what actually gets committed, so prove that matches too:
    // it is the strongest statement that scheduling cannot affect the result.
    let mut sequential_map = FileMap::new();
    for (rel, entry) in expected {
        sequential_map.insert(rel, entry);
    }
    let parallel_tree = build_tree(&parallel_store, &files).unwrap();
    let sequential_tree = build_tree(&sequential_store, &sequential_map).unwrap();
    assert_eq!(
        parallel_tree, sequential_tree,
        "parallel ingest must yield the same tree hash as sequential ingest"
    );
}
