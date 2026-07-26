//! Phase 6 tests: language coverage expansion (Python/JavaScript reference
//! tracking), materialized-file read-set capture, monorepo stat-cache
//! performance, federation with trust boundaries, cross-store atomic
//! two-phase land, and the tier-1 VFS capability ladder.

use lattice_core::change::Intent;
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

fn land(repo: &Repo, goal: &str) -> lattice_core::hash::Hash {
    repo.land(Intent { goal: goal.into(), ..Default::default() }, "test").unwrap()
}

#[test]
fn python_and_javascript_hidden_conflicts_reach_the_live_merge() {
    use lattice_core::merge_stack::{self, land_workspace, LandOutcome};
    use lattice_core::workspace::Workspace;

    // Python: main deletes a def, the workspace concurrently adds a new call
    // to it. Line-wise the two files never touch, so only reference tracking
    // can catch it.
    let (dir, repo) = init_repo(&[
        ("src/util.py", "def helper():\n    pass\n"),
        ("src/app.py", "def caller():\n    existing()\n"),
    ]);
    let mut ws = Workspace::create(&repo, "py-side").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/app.py", "def caller():\n    existing()\n    helper()\n");
    write(dir.path(), "src/util.py", "");
    land(&repo, "Main drops the python helper");

    let outcome =
        land_workspace(&repo, "py-side", Intent { goal: "WS calls helper".into(), ..Default::default() })
            .unwrap();
    let LandOutcome::Diverged(div_id) = outcome else {
        panic!("python hidden conflict must diverge, not merge silently: {outcome:?}")
    };
    let div = merge_stack::get_divergence(&repo, &div_id).unwrap();
    assert!(div.hidden.contains(&"helper".to_string()), "python hidden: {:?}", div.hidden);

    // JavaScript: same shape, different grammar.
    let (dir, repo) = init_repo(&[
        ("src/util.js", "function util() {}\n"),
        ("src/app.js", "function main() { existing(); }\n"),
    ]);
    let mut ws = Workspace::create(&repo, "js-side").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/app.js", "function main() { existing(); util(); }\n");
    write(dir.path(), "src/util.js", "");
    land(&repo, "Main drops the js util");

    let outcome =
        land_workspace(&repo, "js-side", Intent { goal: "WS calls util".into(), ..Default::default() })
            .unwrap();
    let LandOutcome::Diverged(div_id) = outcome else {
        panic!("javascript hidden conflict must diverge, not merge silently: {outcome:?}")
    };
    let div = merge_stack::get_divergence(&repo, &div_id).unwrap();
    assert!(div.hidden.contains(&"util".to_string()), "javascript hidden: {:?}", div.hidden);
}

#[test]
fn materialized_files_enter_the_read_set() {
    use lattice_core::{readset, workspace::Workspace};
    let (dir, repo) = init_repo(&[
        ("src/premise.rs", "pub fn charge() -> u32 { 42 }\n"),
        ("src/other.rs", "pub fn unrelated() {}\n"),
    ]);

    // Session A materializes a file into its workspace: that's a read that
    // bypassed the query API (an external tool will consume the bytes).
    std::env::set_var("LAT_SESSION", "mat-agent-a");
    let mut ws = Workspace::create(&repo, "reader").unwrap();
    ws.materialize(&repo, Some(&["src/premise.rs".to_string()])).unwrap();
    let reads = readset::list_reads(&repo).unwrap();
    assert!(
        reads.iter().any(|r| r.key == "file:src/premise.rs"),
        "materialization recorded as a read: {reads:?}"
    );

    // Session B lands a change to the materialized file.
    std::env::set_var("LAT_SESSION", "mat-agent-b");
    write(dir.path(), "src/premise.rs", "pub fn charge() -> u32 { 0 }\n");
    let landed = land(&repo, "change charge semantics");
    assert!(readset::notify_invalidation(&repo, &landed).unwrap() >= 1, "session A notified");

    // Session A's premise is stale; its own land is refused until re-read.
    std::env::set_var("LAT_SESSION", "mat-agent-a");
    let stale = readset::stale_reads(&repo, "mat-agent-a").unwrap();
    assert!(
        stale.iter().any(|s| s.key == "file:src/premise.rs"),
        "materialized read invalidated: {stale:?}"
    );
    assert!(readset::enforce_fresh_reads(&repo).is_err(), "stale materialized read blocks land");

    // A land touching only OTHER files does not invalidate the premise.
    readset::clear_reads(&repo).unwrap();
    let mut ws2 = Workspace::create(&repo, "reader2").unwrap();
    ws2.materialize(&repo, Some(&["src/other.rs".to_string()])).unwrap();
    std::env::set_var("LAT_SESSION", "mat-agent-b");
    write(dir.path(), "src/premise.rs", "pub fn charge() -> u32 { 7 }\n");
    land(&repo, "another premise change");
    assert!(
        readset::stale_reads(&repo, "mat-agent-a").unwrap().is_empty(),
        "unrelated materialization stays fresh"
    );
    std::env::remove_var("LAT_SESSION");
}

#[test]
fn python_and_javascript_parse_as_cst_with_reference_tracking() {
    // Reference tracking (§ hidden conflicts) beyond Rust/TS.
    let py_base = "def helper():\n    pass\n\ndef caller():\n    helper()\n";
    let py_merged = "def caller():\n    helper()\n";
    let hidden = lattice_core::hidden::hidden_conflicts("python", &[py_base], &[py_merged]);
    assert!(hidden.contains("helper"), "python hidden conflict detected: {hidden:?}");

    let js_base = "function util() {}\nfunction main() { util(); }\n";
    let js_merged = "function main() { util(); }\n";
    let hidden = lattice_core::hidden::hidden_conflicts("javascript", &[js_base], &[js_merged]);
    assert!(hidden.contains("util"), "javascript hidden conflict detected: {hidden:?}");

    // Both languages ingest as CSTs with byte-identical round-trips and are
    // served by the query engine (outline/def).
    let (_dir, repo) = init_repo(&[
        ("app/main.py", "def greet(name):\n    return f\"hi {name}\"\n\nclass Greeter:\n    pass\n"),
        ("web/index.js", "function render() { return 1; }\nclass View {}\n"),
    ]);
    let head = repo.head().unwrap().unwrap();
    let files = lattice_core::snapshot::flatten_tree(
        &repo.store,
        &repo.get_change(&head).unwrap().tree,
    )
    .unwrap();
    assert_eq!(files["app/main.py"].0, lattice_core::object::EntryKind::Cst, "python is CST");
    assert_eq!(files["web/index.js"].0, lattice_core::object::EntryKind::Cst, "js is CST");

    let outline = lattice_core::query::outline(&repo, "app/main.py", None).unwrap();
    let names: Vec<&str> = outline.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"greet") && names.contains(&"Greeter"), "python outline: {names:?}");

    let outline = lattice_core::query::outline(&repo, "web/index.js", None).unwrap();
    let names: Vec<&str> = outline.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"render") && names.contains(&"View"), "js outline: {names:?}");

    let defs = lattice_core::query::definition(&repo, "greet", None).unwrap();
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].path, "app/main.py");
}
#[test]
fn monorepo_stat_cache_makes_warm_snapshots_stat_only() {
    use lattice_core::snapshot::snapshot_dir_cached;
    use std::time::Instant;

    // A wide synthetic tree: 60 modules x 25 files = 1500 files.
    let dir = TempDir::new().unwrap();
    for module in 0..60 {
        for file in 0..25 {
            write(
                dir.path(),
                &format!("crates/mod{module}/src/file{file}.rs"),
                &format!("pub fn f{module}_{file}() -> u32 {{ {module} + {file} }}\n"),
            );
        }
    }
    let repo = Repo::init(dir.path()).unwrap();
    let cache = dir.path().join(".lat/statcache.json");

    // Cold: every file is read + hashed.
    let t0 = Instant::now();
    let (cold_files, cold) = snapshot_dir_cached(&repo.store, dir.path(), &cache).unwrap();
    let cold_ms = t0.elapsed().as_millis();
    assert_eq!(cold.files, 1500);
    assert_eq!(cold.rehashed, 1500, "cold run hashes everything");

    // Warm: stat-only, zero re-reads, identical result.
    let t1 = Instant::now();
    let (warm_files, warm) = snapshot_dir_cached(&repo.store, dir.path(), &cache).unwrap();
    let warm_ms = t1.elapsed().as_millis();
    assert_eq!(warm.files, 1500);
    assert_eq!(warm.rehashed, 0, "warm run must not re-hash anything");
    assert_eq!(cold_files, warm_files, "cache reuse must be byte-equivalent");
    println!("monorepo snapshot: cold {cold_ms}ms, warm {warm_ms}ms over 1500 files");

    // Touch 3 files: exactly 3 re-hashes.
    std::thread::sleep(std::time::Duration::from_millis(30));
    for file in 0..3 {
        write(
            dir.path(),
            &format!("crates/mod0/src/file{file}.rs"),
            &format!("pub fn f0_{file}() -> u32 {{ 999 }}\n"),
        );
    }
    let (_, incr) = snapshot_dir_cached(&repo.store, dir.path(), &cache).unwrap();
    assert_eq!(incr.rehashed, 3, "incremental run re-hashes only touched files");

    // The land pipeline rides the same cache end to end.
    let landed = repo.land(Intent { goal: "monorepo land".into(), ..Default::default() }, "test");
    assert!(landed.is_ok(), "land over 1500 files: {landed:?}");

    // O(1) workspace creation is preserved at this size.
    let t2 = Instant::now();
    lattice_core::workspace::Workspace::create(&repo, "spec").unwrap();
    let ws_ms = t2.elapsed().as_millis();
    println!("workspace create at 1500 files: {ws_ms}ms");
    assert!(ws_ms < 1000, "workspace creation must stay O(1)-ish, took {ws_ms}ms");
}
fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    for entry in walkdir::WalkDir::new(from) {
        let entry = entry.unwrap();
        let rel = entry.path().strip_prefix(from).unwrap();
        let target = to.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target).unwrap();
        } else {
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

#[test]
fn federation_enforces_explicit_trust_boundaries() {
    use lattice_core::federation::{self, BoundaryPolicy, FederationOutcome};
    use lattice_core::sync::SyncOutcome;

    let (dir_a, repo_a) = init_repo(&[("src/lib.rs", "fn shared() {}\n")]);
    let dir_b = TempDir::new().unwrap();
    copy_dir(dir_a.path(), dir_b.path());
    let repo_b = Repo::open(dir_b.path()).unwrap();

    // trusted: plain history exchange.
    write(dir_b.path(), "src/from_b.rs", "pub fn b1() {}\n");
    let repo_b2 = Repo::open(dir_b.path()).unwrap();
    repo_b2.land(Intent { goal: "B change 1".into(), ..Default::default() }, "test").unwrap();
    federation::add_remote(
        &repo_a,
        "b",
        &dir_b.path().to_string_lossy(),
        BoundaryPolicy::Trusted,
    )
    .unwrap();
    let out = federation::pull(&repo_a, "b").unwrap();
    assert!(
        matches!(out, FederationOutcome::Synced(SyncOutcome::FastForwarded(1))),
        "trusted pull fast-forwards: {out:?}"
    );
    assert_eq!(repo_a.head().unwrap(), repo_b.head().unwrap());

    // gated: their green is not our green — the LOCAL gate must pass first.
    write(dir_b.path(), "src/from_b2.rs", "pub fn b2() {}\n");
    Repo::open(dir_b.path())
        .unwrap()
        .land(Intent { goal: "B change 2".into(), ..Default::default() }, "test")
        .unwrap();
    federation::add_remote(&repo_a, "b", &dir_b.path().to_string_lossy(), BoundaryPolicy::Gated)
        .unwrap();
    fs::write(
        dir_a.path().join(".lat/config.json"),
        serde_json::json!({"verifiers": [{"name": "always-red", "cmd": "exit 1"}]}).to_string(),
    )
    .unwrap();
    let head_before = repo_a.head().unwrap();
    let out = federation::pull(&repo_a, "b").unwrap();
    assert!(matches!(out, FederationOutcome::GateRed(_)), "gated boundary blocks: {out:?}");
    assert_eq!(repo_a.head().unwrap(), head_before, "nothing entered through a red gate");
    fs::write(dir_a.path().join(".lat/config.json"), "{}").unwrap();
    let out = federation::pull(&repo_a, "b").unwrap();
    assert!(
        matches!(out, FederationOutcome::Synced(SyncOutcome::FastForwarded(1))),
        "green gate admits the same history: {out:?}"
    );

    // review: nothing auto-lands — the incoming head parks as a proposal.
    write(dir_b.path(), "src/from_b3.rs", "pub fn b3() {}\n");
    Repo::open(dir_b.path())
        .unwrap()
        .land(Intent { goal: "B change 3".into(), ..Default::default() }, "test")
        .unwrap();
    federation::add_remote(&repo_a, "b", &dir_b.path().to_string_lossy(), BoundaryPolicy::Review)
        .unwrap();
    let log_before = repo_a.log_ids().unwrap().len();
    let out = federation::pull(&repo_a, "b").unwrap();
    let FederationOutcome::Proposed(pid) = out else {
        panic!("review boundary must park a proposal, got {out:?}");
    };
    assert_eq!(repo_a.log_ids().unwrap().len(), log_before, "review boundary never auto-lands");

    // A human lands the parked proposal through the normal machinery.
    let outcome = lattice_core::proposal::land_proposal(&repo_a, &pid, true).unwrap();
    assert!(
        matches!(outcome, lattice_core::proposal::ProposalOutcome::Landed(_)),
        "parked federation proposal lands on approval: {outcome:?}"
    );
    let files = lattice_core::snapshot::flatten_tree(
        &repo_a.store,
        &repo_a.get_change(&repo_a.head().unwrap().unwrap()).unwrap().tree,
    )
    .unwrap();
    assert!(files.contains_key("src/from_b3.rs"), "reviewed content arrived");
}

#[test]
fn cross_store_atomic_land_is_all_or_nothing() {
    use lattice_core::atomic::{atomic_land, AtomicOutcome};
    use lattice_core::proposal;
    use lattice_core::workspace::Workspace;

    let mk_store = |marker: &str| {
        let (dir, repo) = init_repo(&[("src/api.rs", &*format!("pub fn {marker}() {{}}\n"))]);
        (dir, repo)
    };
    let propose = |repo: &Repo, ws_name: &str, path: &str, content: &str, goal: &str| {
        let mut ws = Workspace::create(repo, ws_name).unwrap();
        ws.materialize(repo, None).unwrap();
        write(&ws.tree_dir(), path, content);
        proposal::propose_workspace(repo, ws_name, Intent { goal: goal.into(), ..Default::default() })
            .unwrap()
    };

    // "change the API in service A and its callers in service B, atomically"
    let (dir_a, repo_a) = mk_store("service_a");
    let (dir_b, repo_b) = mk_store("service_b");
    let pa = propose(&repo_a, "api", "src/api.rs", "pub fn service_a_v2() {}\n", "API v2");
    let pb = propose(&repo_b, "callers", "src/api.rs", "pub fn service_b_v2() {}\n", "callers v2");
    let out = atomic_land(&[(&repo_a, pa), (&repo_b, pb)], true).unwrap();
    let AtomicOutcome::Landed(landed) = out else {
        panic!("both stores green must land everywhere: {out:?}");
    };
    assert_eq!(landed.len(), 2);
    assert_eq!(repo_a.log_ids().unwrap().len(), 2, "A landed");
    assert_eq!(repo_b.log_ids().unwrap().len(), 2, "B landed");
    assert!(lattice_core::atomic::pending_journal(&repo_a).is_none(), "journal cleared");

    // One red store aborts the WHOLE transaction — nothing lands anywhere.
    let pa2 = propose(&repo_a, "api2", "src/api.rs", "pub fn service_a_v3() {}\n", "API v3");
    let pb2 = propose(&repo_b, "callers2", "src/api.rs", "pub fn service_b_v3() {}\n", "callers v3");
    fs::write(
        dir_b.path().join(".lat/config.json"),
        serde_json::json!({"verifiers": [{"name": "always-red", "cmd": "exit 1"}]}).to_string(),
    )
    .unwrap();
    let logs_before = (repo_a.log_ids().unwrap().len(), repo_b.log_ids().unwrap().len());
    let out = atomic_land(&[(&repo_a, pa2.clone()), (&repo_b, pb2)], true).unwrap();
    let AtomicOutcome::Aborted { reason, .. } = out else {
        panic!("red store must abort the transaction: {out:?}");
    };
    assert!(reason.contains("gate red"), "abort reason names the gate: {reason}");
    assert_eq!(
        (repo_a.log_ids().unwrap().len(), repo_b.log_ids().unwrap().len()),
        logs_before,
        "all-or-nothing: the green store must not land either"
    );

    // Phase-2 guard: HEAD moving between prepare and commit is refused.
    let proposal::PrepareOutcome::Ready(prepared) =
        proposal::prepare_land(&repo_a, &pa2, true).unwrap()
    else {
        panic!("A's proposal prepares green");
    };
    write(dir_a.path(), "src/other.rs", "pub fn racer() {}\n");
    Repo::open(dir_a.path())
        .unwrap()
        .land(Intent { goal: "concurrent land".into(), ..Default::default() }, "test")
        .unwrap();
    let err = proposal::commit_prepared(&repo_a, &pa2, *prepared).unwrap_err();
    assert!(err.to_string().contains("HEAD moved"), "stale prepare refused: {err}");
}

#[test]
fn tier1_vfs_ladder_probes_and_falls_back() {
    use lattice_core::workspace::{probe_tiers, Tier, Tier1Status};

    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);

    // Default: tier 1 is opt-in, so it is never selected silently.
    let report = probe_tiers(&repo).unwrap();
    assert!(report.tier3_sparse_copy, "tier 3 is the universal floor");
    assert!(report.tier2_cow_clone);
    assert_ne!(report.tier1, Tier1Status::Available, "tier 1 requires explicit opt-in");
    assert_eq!(report.selected, Tier::CowClone, "portable tiers carry the default");

    // Opt in: tier 1 becomes available exactly when the OS supports it, and
    // selection falls back to the portable ladder otherwise.
    fs::write(dir.path().join(".lat/config.json"), r#"{"vfs_opt_in": true}"#).unwrap();
    let report = probe_tiers(&repo).unwrap();
    match report.tier1 {
        Tier1Status::Available => assert_eq!(report.selected, Tier::VirtualFs),
        Tier1Status::Unsupported => assert_eq!(report.selected, Tier::CowClone),
        Tier1Status::OptedOut => panic!("opt-in was written"),
    }
    println!("tier ladder on this host: {report:?}");
}