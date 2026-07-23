//! Phase 3 tests: query engine (+ as_of time travel), history/regression
//! queries, structured edit API, events, read-set tracking, and the
//! token-spend benchmark vs whole-file reads.

use lattice_core::change::Intent;
use lattice_core::edit_api::{self, EditOp};
use lattice_core::events;
use lattice_core::hash::Hash;
use lattice_core::query::{self, HistoryQuery};
use lattice_core::readset;
use lattice_core::repo::Repo;
use std::fs;
use tempfile::TempDir;

fn write(dir: &std::path::Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn init_repo(files: &[(&str, &str)]) -> (TempDir, Repo) {
    let dir = TempDir::new().unwrap();
    for (rel, content) in files {
        write(dir.path(), rel, content);
    }
    let repo = Repo::init(dir.path()).unwrap();
    repo.land(Intent { goal: "Initial snapshot".into(), ..Default::default() }, "test")
        .unwrap();
    (dir, repo)
}

fn land(repo: &Repo, goal: &str) -> Hash {
    repo.land(Intent { goal: goal.into(), ..Default::default() }, "test").unwrap()
}

const LIB: &str = "/// Parses the config.\nfn parse_config(input: &str) -> u32 {\n    input.len() as u32\n}\n\nfn helper() {\n    parse_config(\"x\");\n}\n\nstruct Options {\n    verbose: bool,\n}\n";

#[test]
fn outline_returns_signatures_only() {
    let (_dir, repo) = init_repo(&[("src/lib.rs", LIB)]);
    let entries = query::outline(&repo, "src/lib.rs", None).unwrap();
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["parse_config", "helper", "Options"]);
    let sig = &entries[0].signature;
    assert!(sig.contains("fn parse_config(input: &str) -> u32"), "sig: {sig}");
    assert!(!sig.contains("input.len()"), "outline must not include bodies");
}

#[test]
fn definition_read_and_as_of_time_travel() {
    let (dir, repo) = init_repo(&[("src/lib.rs", LIB)]);
    let first = repo.head().unwrap().unwrap();
    write(dir.path(), "src/lib.rs", &LIB.replace("input.len() as u32", "42"));
    land(&repo, "Change parse_config body");

    let now = query::definition(&repo, "parse_config", None).unwrap();
    assert!(now[0].text.contains("42"));
    // §4.10: historical state is a read, not a checkout.
    let then = query::definition(&repo, "parse_config", Some(&first)).unwrap();
    assert!(then[0].text.contains("input.len()"), "as_of read returns the old body");
    assert!(fs::read_to_string(dir.path().join("src/lib.rs")).unwrap().contains("42"),
        "time travel must not mutate the working tree");
}

#[test]
fn references_are_locations_with_excerpts() {
    let (_dir, repo) = init_repo(&[("src/lib.rs", LIB)]);
    let refs = query::references(&repo, "parse_config", None).unwrap();
    assert_eq!(refs.len(), 1, "one call site, def excluded: {refs:?}");
    assert_eq!(refs[0].path, "src/lib.rs");
    assert!(refs[0].excerpt.contains("parse_config(\"x\")"));
}

#[test]
fn delta_is_symbol_granular() {
    let (dir, repo) = init_repo(&[("src/lib.rs", LIB)]);
    let first = repo.head().unwrap().unwrap();
    write(dir.path(), "src/lib.rs", &LIB.replace("fn helper()", "fn helper_renamed()"));
    let second = land(&repo, "Rename helper");
    let summary = query::delta(&repo, &first, &second).unwrap();
    assert!(
        summary.iter().any(|s| s.contains("renamed") && s.contains("helper_renamed")),
        "delta: {summary:?}"
    );
}

#[test]
fn history_query_filters_and_regression_lookup() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    write(dir.path(), "src/lib.rs", "fn a() { a1(); }\n");
    let good = land(&repo, "Improve error handling in a");
    write(dir.path(), "src/lib.rs", "fn a() { a1(); }\nfn broken() {}\n");
    let bad = land(&repo, "Add broken feature");

    // History query: goal substring + author.
    let hits = query::history(
        &repo,
        &HistoryQuery { goal_contains: Some("error handling".into()), ..Default::default() },
    )
    .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, good);

    // Symbol filter follows ops.
    let hits = query::history(
        &repo,
        &HistoryQuery { symbol: Some("broken".into()), ..Default::default() },
    )
    .unwrap();
    assert_eq!(hits.len(), 1, "symbol query: {hits:?}");
    assert_eq!(hits[0].id, bad);

    // Post-land verification + regression query as index lookup.
    let green = lattice_core::change::VerificationResult {
        verifier: "unit".into(),
        passed: true,
        detail: String::new(),
        when_unix: 0,
        runner: String::new(),
        advisory: false,
        metrics: Default::default(),
        cached: false,
        input_hash: String::new(),
        failures: Vec::new(),
    };
    let red = lattice_core::change::VerificationResult { passed: false, ..green.clone() };
    events::attach_evidence(&repo, &good, vec![green]).unwrap();
    events::attach_evidence(&repo, &bad, vec![red]).unwrap();
    let culprit = query::which_broke(&repo, "unit").unwrap();
    assert_eq!(culprit, Some(bad.clone()), "regression query finds the green->red change");

    // Evidence is visible through the history query too.
    let hits = query::history(
        &repo,
        &HistoryQuery { verifier: Some("unit".into()), verifier_red: true, ..Default::default() },
    )
    .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, bad);
}

#[test]
fn structured_edit_api_captures_ops_at_write_time() {
    let (dir, repo) = init_repo(&[("src/lib.rs", LIB)]);
    let id = edit_api::edit_and_land(
        &repo,
        &[EditOp::Rename {
            path: "src/lib.rs".into(),
            name: "parse_config".into(),
            new_name: "load_config".into(),
            rename_refs: true,
        }],
        Intent { goal: "Rename via edit API".into(), ..Default::default() },
    )
    .unwrap();
    let change = repo.get_change(&id).unwrap();
    assert_eq!(change.operations.len(), 1, "exactly the typed op, not inferred: {:?}", change.operations);
    assert!(matches!(&change.operations[0], lattice_core::algebra::Op::Rename { new_name, .. } if new_name == "load_config"));
    let text = fs::read_to_string(dir.path().join("src/lib.rs")).unwrap();
    assert!(text.contains("fn load_config"), "decl renamed");
    assert!(text.contains("load_config(\"x\")"), "reference rewritten");
    assert!(!text.contains("parse_config"), "no stale names");
}

#[test]
fn structured_edit_replace_body_add_delete_move() {
    let (dir, repo) = init_repo(&[("src/a.rs", "fn stay() { s(); }\n\nfn mover() { m(); }\n")]);
    edit_api::edit_and_land(
        &repo,
        &[
            EditOp::ReplaceBody {
                path: "src/a.rs".into(),
                name: "stay".into(),
                new_body: "{ improved(); }".into(),
            },
            EditOp::MoveDecl { from: "src/a.rs".into(), to: "src/b.rs".into(), name: "mover".into() },
            EditOp::AddDecl { path: "src/a.rs".into(), text: "fn fresh() {}".into() },
        ],
        Intent { goal: "Batch typed edits".into(), ..Default::default() },
    )
    .unwrap();
    let a = fs::read_to_string(dir.path().join("src/a.rs")).unwrap();
    let b = fs::read_to_string(dir.path().join("src/b.rs")).unwrap();
    assert!(a.contains("improved()"), "body replaced: {a}");
    assert!(!a.contains("mover"), "moved out: {a}");
    assert!(b.contains("fn mover() { m(); }"), "moved in: {b}");
    assert!(a.contains("fn fresh()"), "added: {a}");
}

#[test]
fn events_are_emitted_and_filterable() {
    let (dir, repo) = init_repo(&[("a.txt", "1\n")]);
    write(dir.path(), "a.txt", "2\n");
    land(&repo, "Second");
    let all = events::read_events(&repo, None).unwrap();
    assert!(all.len() >= 2, "land events recorded: {all:?}");
    assert!(all.windows(2).all(|w| w[0].seq < w[1].seq), "monotonic seq");
    let filter = events::EventFilter {
        kind: Some("land".into()),
        path_contains: Some("Second".into()),
        since_seq: None,
    };
    let hits = events::read_events(&repo, Some(&filter)).unwrap();
    assert_eq!(hits.len(), 1, "filtered: {hits:?}");
}

#[test]
fn read_set_invalidation_blocks_stale_land() {
    let (dir, repo) = init_repo(&[("src/lib.rs", LIB)]);

    // Session A reads parse_config (recorded in its read-set).
    std::env::set_var("LAT_SESSION", "agent-a");
    query::definition(&repo, "parse_config", None).unwrap();
    assert_eq!(readset::list_reads(&repo).unwrap().len(), 1);
    assert!(readset::stale_reads(&repo, "agent-a").unwrap().is_empty());

    // Session B lands a change to parse_config.
    std::env::set_var("LAT_SESSION", "agent-b");
    write(dir.path(), "src/lib.rs", &LIB.replace("input.len() as u32", "0"));
    let landed = land(&repo, "Rewrite parse_config");
    let notified = readset::notify_invalidation(&repo, &landed).unwrap();
    assert_eq!(notified, 1, "agent-a gets a mid-flight invalidation");
    let invalidations = events::read_events(
        &repo,
        Some(&events::EventFilter { kind: Some("read_invalidated".into()), ..Default::default() }),
    )
    .unwrap();
    assert_eq!(invalidations.len(), 1);

    // Session A's premise is now stale; its land is refused (mandatory
    // re-verification) until it re-reads.
    std::env::set_var("LAT_SESSION", "agent-a");
    let stale = readset::stale_reads(&repo, "agent-a").unwrap();
    assert_eq!(stale.len(), 1, "stale: {stale:?}");
    assert!(readset::enforce_fresh_reads(&repo).is_err(), "stale land must be blocked");

    // Re-reading refreshes the belief; land is allowed again.
    query::definition(&repo, "parse_config", None).unwrap();
    assert!(readset::enforce_fresh_reads(&repo).is_ok(), "fresh after re-read");
    std::env::remove_var("LAT_SESSION");
}

#[test]
fn token_spend_benchmark_outline_vs_whole_file() {
    // Benchmark half of the Phase 3 exit criterion: context cost of query
    // reads vs the Git workflow (read the whole file). Task-success needs
    // live agent runs and is out of local scope.
    let mut big = String::new();
    for i in 0..120 {
        big.push_str(&format!(
            "/// Docs for f{i}.\nfn f{i}(x: u32) -> u32 {{\n    let mut acc = x;\n    for j in 0..{i} {{\n        acc = acc.wrapping_add(j);\n    }}\n    acc\n}}\n\n"
        ));
    }
    let (_dir, repo) = init_repo(&[("src/big.rs", big.as_str())]);

    let whole_file_bytes = big.len();
    let outline: usize = query::outline(&repo, "src/big.rs", None)
        .unwrap()
        .iter()
        .map(|e| e.signature.len() + e.name.len() + 16)
        .sum();
    let def: usize = query::definition(&repo, "f60", None)
        .unwrap()
        .iter()
        .map(|d| d.text.len() + d.path.len() + 16)
        .sum();

    let outline_pct = outline * 100 / whole_file_bytes;
    let def_pct = def * 100 / whole_file_bytes;
    println!("token-spend benchmark (bytes ~ tokens):");
    println!("  whole file (git workflow): {whole_file_bytes}");
    println!("  lat outline:               {outline} ({outline_pct}%)");
    println!("  lat def f60:               {def} ({def_pct}%)");
    assert!(outline_pct <= 40, "outline must be a fraction of the file, got {outline_pct}%");
    assert!(def_pct <= 10, "single-symbol read must be tiny, got {def_pct}%");
}
