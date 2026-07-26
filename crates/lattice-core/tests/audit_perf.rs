//! Phase 8 performance harness (PERF-1..9).
//!
//! Counts *work done* rather than wall-clock time: redundant parses, redundant
//! file materializations and whole-log rescans are what the audit findings are
//! about, and counters are stable across machines and CI load. Wall-clock is
//! printed alongside for context but never asserted on.
//!
//! Every check encodes the post-fix target and all of them are collected
//! before the test fails, so one run prints the whole before/after table
//! instead of stopping at the first regression.
//!
//! One test function only: the counters are process-global, so parallel tests
//! in this binary would race each other.

use lattice_core::change::Intent;
use lattice_core::metrics;
use lattice_core::repo::Repo;
use std::fs;
use std::time::Instant;
use tempfile::TempDir;

const MODULES: usize = 20;
const FILES_PER_MODULE: usize = 20;
const TOTAL_FILES: usize = MODULES * FILES_PER_MODULE;

fn write(dir: &std::path::Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn body(module: usize, file: usize, salt: u32) -> String {
    format!(
        "pub fn f{module}_{file}() -> u32 {{ {salt} }}\n\
         pub struct S{module}_{file} {{ pub a: u32 }}\n"
    )
}

#[derive(Default)]
struct Budget {
    failures: Vec<String>,
}

impl Budget {
    fn check(&mut self, finding: &str, metric: &str, actual: u64, limit: u64) {
        let verdict = if actual <= limit { "ok" } else { "OVER" };
        println!("    [{verdict:>4}] {finding} {metric}: {actual} (budget {limit})");
        if actual > limit {
            self.failures.push(format!("{finding} {metric}: {actual} > {limit}"));
        }
    }
}

#[test]
fn phase8_perf_harness() {
    let mut budget = Budget::default();
    let dir = TempDir::new().unwrap();
    for m in 0..MODULES {
        for f in 0..FILES_PER_MODULE {
            write(dir.path(), &format!("crates/mod{m}/src/file{f}.rs"), &body(m, f, 1));
        }
    }
    // Referenced from a file other than the one defining it, so PERF-8's
    // narrowing is forced to consider more than the defining file.
    write(dir.path(), "crates/caller.rs", "pub fn call() -> u32 { f0_0() }\n");
    let repo = Repo::init(dir.path()).unwrap();
    repo.land(Intent { goal: "initial".into(), ..Default::default() }, "test").unwrap();

    println!("\n=== Phase 8 perf harness ({TOTAL_FILES} files, 1 file edited) ===");

    // ---- PERF-3/7: a one-file edit must not touch the whole repo ----
    std::thread::sleep(std::time::Duration::from_millis(30));
    write(dir.path(), "crates/mod0/src/file0.rs", &body(0, 0, 999));

    let before = metrics::snapshot();
    let t0 = Instant::now();
    let status = repo.status().unwrap();
    let status_ms = t0.elapsed().as_millis();
    let status_cost = metrics::snapshot().since(&before);
    println!("\n  status()   {status_cost} [{status_ms}ms]");
    assert_eq!(status.modified.len(), 1, "exactly one file changed");
    budget.check("PERF-3", "parses", status_cost.decl_parses, 4);
    budget.check("PERF-7", "materializes", status_cost.file_materializes, 8);

    // ---- PERF-2/3/7: the same must hold on the land path ----
    let before = metrics::snapshot();
    let t0 = Instant::now();
    repo.land(Intent { goal: "one file".into(), ..Default::default() }, "test").unwrap();
    let land_ms = t0.elapsed().as_millis();
    let land_cost = metrics::snapshot().since(&before);
    println!("\n  land()     {land_cost} [{land_ms}ms]");
    budget.check("PERF-3", "parses", land_cost.decl_parses, 4);
    budget.check("PERF-7", "materializes", land_cost.file_materializes, 8);

    // ---- PERF-4: emit must not rescan the whole event log ----
    let before = metrics::snapshot();
    for i in 0..20 {
        lattice_core::events::emit(&repo, "bench", serde_json::json!({ "i": i })).unwrap();
    }
    let emit_cost = metrics::snapshot().since(&before);
    println!("\n  20x emit() {emit_cost}");
    budget.check("PERF-4", "log_scans", emit_cost.event_log_scans, 0);

    let events = lattice_core::events::read_events(&repo, None).unwrap();
    let seqs: Vec<u64> = events.iter().map(|e| e.seq).collect();
    let mut sorted = seqs.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(seqs, sorted, "sequence numbers stay unique and monotonic: {seqs:?}");

    // ---- PERF-1: indexing must not re-materialize the repo per file ----
    std::thread::sleep(std::time::Duration::from_millis(30));
    for f in 0..5 {
        write(dir.path(), &format!("crates/mod1/src/file{f}.rs"), &body(1, f, 7));
    }
    repo.land(Intent { goal: "five files".into(), ..Default::default() }, "test").unwrap();
    let mut embedder = NullEmbedder;
    let before = metrics::snapshot();
    let t0 = Instant::now();
    lattice_core::search::update_index(&repo, &mut embedder).unwrap();
    let index_ms = t0.elapsed().as_millis();
    let index_cost = metrics::snapshot().since(&before);
    println!("\n  index()    {index_cost} [{index_ms}ms]");
    budget.check("PERF-1", "materializes", index_cost.file_materializes, (TOTAL_FILES * 2) as u64);

    // ---- PERF-5: stale-read checking must hoist its loads ----
    let head = repo.head().unwrap().unwrap();
    let session = lattice_core::identity::current().session_label();
    lattice_core::readset::record(&repo, "symbol:f0_0", &head).unwrap();
    lattice_core::readset::record(&repo, "file:crates/mod0/src/file0.rs", &head).unwrap();
    let before = metrics::snapshot();
    let stale = lattice_core::readset::stale_reads(&repo, &session).unwrap();
    let stale_cost = metrics::snapshot().since(&before);
    println!("\n  stale()    {stale_cost} (stale={})", stale.len());
    budget.check("PERF-5", "symbol_loads", stale_cost.symbol_table_loads, 1);

    // ---- PERF-8: def/refs must not parse files that cannot match ----
    //
    // The "before" number here is measured, not assumed: the pre-fix code
    // parsed every candidate file unconditionally, and searching for a symbol
    // that occurs in *every* file reproduces exactly that work in-process.
    // Field `a` is declared in all 400 generated structs.
    let parses_before = lattice_core::parsers::parse_count();
    let t0 = Instant::now();
    let wide = lattice_core::query::references(&repo, "a", None).unwrap();
    let wide_ms = t0.elapsed().as_millis();
    let wide_parses = lattice_core::parsers::parse_count() - parses_before;

    let parses_before = lattice_core::parsers::parse_count();
    let t0 = Instant::now();
    let narrow = lattice_core::query::references(&repo, "f0_0", None).unwrap();
    let narrow_ms = t0.elapsed().as_millis();
    let narrow_parses = lattice_core::parsers::parse_count() - parses_before;

    println!("\n  refs(\"a\")     parses={wide_parses} hits={} [{wide_ms}ms]  <- pre-fix behaviour", wide.len());
    println!("  refs(\"f0_0\")  parses={narrow_parses} hits={} [{narrow_ms}ms]  <- narrowed", narrow.len());
    budget.check("PERF-8", "refs parses", narrow_parses, 4);

    let parses_before = lattice_core::parsers::parse_count();
    let defs = lattice_core::query::definition(&repo, "f0_0", None).unwrap();
    let def_parses = lattice_core::parsers::parse_count() - parses_before;
    println!("  def(\"f0_0\")   parses={def_parses} hits={}", defs.len());
    budget.check("PERF-8", "def parses", def_parses, 4);

    // Correctness fixture: narrowing must not lose hits. `caller.rs` references
    // f0_0 from a different file than the one defining it, so a narrowing bug
    // that only kept the defining file would drop this hit.
    assert_eq!(defs.len(), 1, "exactly one definition of f0_0: {defs:?}");
    assert_eq!(defs[0].path, "crates/mod0/src/file0.rs", "definition path");
    let ref_paths: Vec<&str> = narrow.iter().map(|h| h.path.as_str()).collect();
    assert!(
        ref_paths.contains(&"crates/caller.rs"),
        "cross-file reference to f0_0 must survive narrowing, got {ref_paths:?}"
    );
    assert!(
        lattice_core::query::definition(&repo, "no_such_symbol_anywhere", None).is_err(),
        "a symbol that exists nowhere must still report no definition"
    );

    println!("\n=== end perf harness ===\n");
    assert!(
        budget.failures.is_empty(),
        "performance budgets exceeded:\n  - {}",
        budget.failures.join("\n  - ")
    );
}

/// Zero-cost embedder: this harness measures repo I/O, not embedding quality.
struct NullEmbedder;

impl lattice_core::search::Embedder for NullEmbedder {
    fn id(&self) -> String {
        "null/perf-harness".into()
    }

    fn embed(&mut self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|_| vec![0f32; 8]).collect())
    }
}
