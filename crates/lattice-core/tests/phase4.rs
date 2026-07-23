//! Phase 4 tests: platform gate (structured output, cache, flakiness,
//! quarantine), trust, policy, proposals with auto-land, batch bisect,
//! tournaments, capabilities + guarded traces, sync with loser
//! re-verification, and anomaly signals.

use lattice_core::capability;
use lattice_core::change::Intent;
use lattice_core::events;
use lattice_core::gate::{self, run_gate, run_gate_with};
use lattice_core::hash::Hash;
use lattice_core::policy::POLICY_FILE;
use lattice_core::proposal::{self, ProposalOutcome};
use lattice_core::repo::Repo;
use lattice_core::snapshot::snapshot_dir;
use lattice_core::sync;
use lattice_core::trust;
use lattice_core::workspace::Workspace;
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

fn set_config(dir: &std::path::Path, config: serde_json::Value) {
    fs::write(dir.join(".lat/config.json"), serde_json::to_vec_pretty(&config).unwrap()).unwrap();
}

fn fail_if_exists(marker: &str) -> String {
    if cfg!(windows) {
        format!("if exist \"{marker}\" (exit 1) else (exit 0)")
    } else {
        format!("test ! -f \"{marker}\"")
    }
}

#[test]
fn gate_structured_output_cache_and_incremental() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    let json_cmd = if cfg!(windows) {
        r#"echo {"passed": false, "failures": ["test_alpha", "test_beta"]}"#
    } else {
        r#"echo '{"passed": false, "failures": ["test_alpha", "test_beta"]}'"#
    };
    set_config(
        dir.path(),
        serde_json::json!({"verifiers": [{
            "name": "structured",
            "cmd": json_cmd,
            "json_output": true,
            "inputs": ["src/**"]
        }]}),
    );
    let files = snapshot_dir(&repo.store, dir.path()).unwrap();
    let (_, evidence, green) = run_gate(&repo, &files, &[]).unwrap();
    assert!(!green, "structured failure must block");
    assert_eq!(evidence[0].failures, vec!["test_alpha", "test_beta"], "§4.7 structured failures");
    assert!(!evidence[0].cached);
    assert!(!evidence[0].runner.is_empty(), "runner identity injected");

    // Same input set: evidence cache hit, no re-run (§3.4.1).
    let (_, evidence, _) = run_gate(&repo, &files, &[]).unwrap();
    assert!(evidence[0].cached, "identical input set must be a cache hit");

    // Touch a file OUTSIDE the verifier's input set: still a cache hit.
    write(dir.path(), "README.md", "docs\n");
    let files2 = snapshot_dir(&repo.store, dir.path()).unwrap();
    let (_, evidence, _) = run_gate(&repo, &files2, &[]).unwrap();
    assert!(evidence[0].cached, "non-intersecting change must not re-run (incremental)");

    // Touch a file INSIDE the input set: fresh run.
    write(dir.path(), "src/lib.rs", "fn a() { changed(); }\n");
    let files3 = snapshot_dir(&repo.store, dir.path()).unwrap();
    let (_, evidence, _) = run_gate(&repo, &files3, &[]).unwrap();
    assert!(!evidence[0].cached, "intersecting change must re-run");
}

#[test]
fn gate_flakiness_quarantine_makes_advisory() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    let marker = dir.path().join("flip-marker").to_string_lossy().replace('\\', "/");
    // Flips: fails iff the marker exists; we toggle it between runs.
    set_config(
        dir.path(),
        serde_json::json!({"verifiers": [{"name": "flaky", "cmd": fail_if_exists(&marker)}]}),
    );
    let files = snapshot_dir(&repo.store, dir.path()).unwrap();
    for i in 0..6 {
        if i % 2 == 0 {
            fs::write(dir.path().join("flip-marker"), "x").ok();
        } else {
            fs::remove_file(dir.path().join("flip-marker")).ok();
        }
        run_gate_with(&repo, &files, &[], true).unwrap();
    }
    let stats = gate::load_stats(&repo);
    let flaky = &stats["flaky"];
    assert!(flaky.flips >= 2, "flips recorded: {flaky:?}");
    assert!(flaky.quarantined, "flaky verifier auto-quarantined: {flaky:?}");

    // Quarantined = advisory: its failure no longer blocks the gate.
    fs::write(dir.path().join("flip-marker"), "x").unwrap();
    let (_, evidence, green) = run_gate_with(&repo, &files, &[], true).unwrap();
    assert!(green, "advisory failure must not block");
    assert!(evidence[0].advisory);
}

#[test]
fn evidence_diff_reports_newly_failing() {
    use lattice_core::change::VerificationResult;
    let result = |verifier: &str, failures: Vec<&str>| VerificationResult {
        verifier: verifier.into(),
        passed: failures.is_empty(),
        detail: String::new(),
        when_unix: 0,
        runner: String::new(),
        advisory: false,
        metrics: Default::default(),
        cached: false,
        input_hash: String::new(),
        failures: failures.into_iter().map(String::from).collect(),
    };
    let old = vec![result("unit", vec!["test_a"])];
    let new = vec![result("unit", vec!["test_b"])];
    let (newly_failing, newly_passing) = gate::evidence_diff(&old, &new);
    assert_eq!(newly_failing, vec!["unit::test_b"]);
    assert_eq!(newly_passing, vec!["unit::test_a"]);
}

#[test]
fn trust_penalizes_retracted_changes() {
    let (dir, repo) = init_repo(&[("a.rs", "fn a() {}\n")]);
    write(dir.path(), "a.rs", "fn a() {}\nfn bad() {}\n");
    let bad = land(&repo, "Bad change");
    lattice_core::merge_stack::retract(&repo, &bad, "broken").unwrap();
    let records = trust::track_records(&repo).unwrap();
    let me = records.values().next().unwrap();
    assert_eq!(me.retracted, 1, "{me:?}");
    assert!(me.trust < 0.5, "retraction must push trust below neutral: {me:?}");
}

#[test]
fn policy_sensitive_paths_and_required_verifiers() {
    let (dir, repo) = init_repo(&[("src/auth.rs", "fn login() {}\n"), ("src/ui.rs", "fn ui() {}\n")]);
    // Versioned policy: auth is sensitive; src/** requires green "unit".
    write(
        dir.path(),
        POLICY_FILE,
        &serde_json::json!({
            "auto_land_min_trust": 0.0,
            "path_rules": [
                {"pattern": "src/auth.rs", "require_review": true},
                {"pattern": "src/**", "required_verifiers": ["unit"]}
            ]
        })
        .to_string(),
    );
    land(&repo, "Install policy");

    // Proposal touching auth -> review required despite green gate.
    let mut ws = Workspace::create(&repo, "auth-change").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/auth.rs", "fn login() { fixed(); }\n");
    let id = proposal::propose_workspace(
        &repo,
        "auth-change",
        Intent { goal: "Touch auth".into(), ..Default::default() },
    )
    .unwrap();
    let outcome = proposal::land_proposal(&repo, &id, false).unwrap();
    let ProposalOutcome::NeedsReview(reasons) = outcome else {
        panic!("sensitive path must require review, got {outcome:?}");
    };
    assert!(reasons.iter().any(|r| r.contains("sensitive path")), "{reasons:?}");
    assert!(
        reasons.iter().any(|r| r.contains("requires green `unit`")),
        "required verifier missing from evidence: {reasons:?}"
    );

    // Human approval overrides.
    let outcome = proposal::land_proposal(&repo, &id, true).unwrap();
    assert!(matches!(outcome, ProposalOutcome::Landed(_)), "{outcome:?}");
}

#[test]
fn policy_change_gated_by_old_policy() {
    let (dir, repo) = init_repo(&[("a.rs", "fn a() {}\n")]);
    write(dir.path(), POLICY_FILE, &serde_json::json!({"auto_land_min_trust": 0.0}).to_string());
    land(&repo, "Install permissive policy");

    let mut ws = Workspace::create(&repo, "policy-change").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), POLICY_FILE, &serde_json::json!({"auto_land_min_trust": 0.99}).to_string());
    let id = proposal::propose_workspace(
        &repo,
        "policy-change",
        Intent { goal: "Tighten policy".into(), ..Default::default() },
    )
    .unwrap();
    let outcome = proposal::land_proposal(&repo, &id, false).unwrap();
    let ProposalOutcome::NeedsReview(reasons) = outcome else {
        panic!("policy change must be gated by the old policy, got {outcome:?}");
    };
    assert!(reasons.iter().any(|r| r.contains("policy change")), "{reasons:?}");
}

#[test]
fn proposal_auto_lands_when_green_and_allowed() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    let mut ws = Workspace::create(&repo, "feat").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/lib.rs", "fn a() { improved(); }\n");
    let id = proposal::propose_workspace(
        &repo,
        "feat",
        Intent { goal: "Improve a".into(), claims: vec!["no api change".into()], ..Default::default() },
    )
    .unwrap();
    // Main advances on another file meanwhile — merge still auto-lands.
    write(dir.path(), "README.md", "docs\n");
    land(&repo, "Docs");
    let results = proposal::auto_land(&repo).unwrap();
    assert_eq!(results.len(), 1);
    let entries = proposal::list(&repo).unwrap();
    assert_eq!(entries[0].status, "landed", "{entries:?}");
    let landed = repo.get_change(entries[0].landed_as.as_ref().unwrap()).unwrap();
    assert_eq!(landed.intent.claims, vec!["no api change"]);
    let _ = id;
}

#[test]
fn batch_bisect_isolates_offender() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    set_config(
        dir.path(),
        serde_json::json!({"verifiers": [{"name": "no-bug-file", "cmd": fail_if_exists("BUG.txt")}]}),
    );
    let mk = |name: &str, path: &str, content: &str, goal: &str| -> Hash {
        let mut ws = Workspace::create(&repo, name).unwrap();
        ws.materialize(&repo, None).unwrap();
        write(&ws.tree_dir(), path, content);
        proposal::propose_workspace(&repo, name, Intent { goal: goal.into(), ..Default::default() })
            .unwrap()
    };
    let good1 = mk("good1", "one.txt", "one\n", "Add one");
    let poisoned = mk("poison", "BUG.txt", "boom\n", "Poisoned");
    let good2 = mk("good2", "two.txt", "two\n", "Add two");

    let (landed, offenders) = proposal::batch_land(&repo, &[good1, poisoned.clone(), good2]).unwrap();
    assert_eq!(offenders, vec![poisoned], "bisect must isolate exactly the poisoned proposal");
    let batch_change = landed.expect("green subset lands");
    let change = repo.get_change(&batch_change).unwrap();
    assert!(change.intent.goal.contains("Add one") && change.intent.goal.contains("Add two"));
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &change.tree).unwrap();
    assert!(files.contains_key("one.txt") && files.contains_key("two.txt"));
    assert!(!files.contains_key("BUG.txt"), "offender excluded from the landed state");
}

#[test]
fn tournament_lands_best_candidate() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    set_config(
        dir.path(),
        serde_json::json!({"verifiers": [{"name": "no-bug-file", "cmd": fail_if_exists("BUG.txt")}]}),
    );
    let mk = |name: &str, path: &str, content: &str| -> Hash {
        let mut ws = Workspace::create(&repo, name).unwrap();
        ws.materialize(&repo, None).unwrap();
        write(&ws.tree_dir(), path, content);
        proposal::propose_workspace(&repo, name, Intent { goal: name.into(), ..Default::default() })
            .unwrap()
    };
    let red = mk("cand-red", "BUG.txt", "boom\n");
    let green = mk("cand-green", "win.txt", "win\n");
    let (winner_change, scores) = proposal::tournament(&repo, &[red.clone(), green.clone()]).unwrap();
    let change = repo.get_change(&winner_change).unwrap();
    assert_eq!(change.intent.goal, "cand-green");
    let red_score = scores.iter().find(|(id, _, _)| *id == red).unwrap();
    assert!(!red_score.2, "red candidate not viable");
}

#[test]
fn capabilities_delegate_downward_and_guard_traces() {
    let _guard = ENV_LOCK.lock().unwrap();
    let (_dir, repo) = init_repo(&[("a.txt", "x\n")]);
    let root = capability::mint(&repo, &["*".to_string()], 3600).unwrap();
    let child = capability::delegate(&repo, &root, &["trace:read".to_string()], 3600).unwrap();
    assert!(capability::check(&repo, &child, "trace:read").is_ok());
    assert!(capability::check(&repo, &child, "land").is_err(), "child must not exceed its scopes");
    assert!(
        capability::delegate(&repo, &child, &["land".to_string()], 60).is_err(),
        "delegation is downward-only"
    );
    let expired = capability::mint(&repo, &["trace:read".to_string()], 0).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(capability::check(&repo, &expired, "trace:read").is_err(), "short-lived: expires");

    std::env::set_var("LAT_SESSION", "traced-session");
    capability::record_trace(&repo, serde_json::json!({"goal": "secret work"})).unwrap();
    std::env::remove_var("LAT_SESSION");
    assert!(
        capability::read_trace(&repo, "traced-session", "garbage").is_err(),
        "trace read without valid capability must fail"
    );
    let entries = capability::read_trace(&repo, "traced-session", &child).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(entries[0]["entry"]["goal"].as_str().unwrap().contains("secret"));
}

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn sync_fast_forward_and_loser_reverification() {
    // Two stores from a common origin.
    let (dir_a, repo_a) = init_repo(&[("src/lib.rs", "fn shared() {}\n")]);
    let dir_b = TempDir::new().unwrap();
    fs::create_dir_all(dir_b.path().join("src")).unwrap();
    write(dir_b.path(), "src/lib.rs", "fn shared() { unrelated_store(); }\n");
    let repo_b = Repo::init(dir_b.path()).unwrap();
    repo_b
        .land(Intent { goal: "Unrelated root".into(), ..Default::default() }, "test")
        .unwrap();
    // No common history: sync must refuse rather than fabricate a merge.
    assert!(sync::sync_into(&repo_a, &repo_b).is_err(), "unrelated stores cannot sync");

    // Proper clone: copy A's store wholesale.
    let dir_c = TempDir::new().unwrap();
    copy_dir(dir_a.path(), dir_c.path());
    let repo_c = Repo::open(dir_c.path()).unwrap();
    assert_eq!(repo_a.head().unwrap(), repo_c.head().unwrap(), "clone shares history");

    // A advances; C pulls -> fast-forward.
    write(dir_a.path(), "src/lib.rs", "fn shared() { from_a(); }\n");
    land(&repo_a, "A's change");
    let outcome = sync::sync_into(&repo_a, &repo_c).unwrap();
    assert!(matches!(outcome, sync::SyncOutcome::FastForwarded(1)), "{outcome:?}");
    assert_eq!(repo_a.head().unwrap(), repo_c.head().unwrap());

    // Both advance on different files; C pushes into A -> merged through
    // A's gate (loser re-verification), linearized in A's log.
    write(dir_a.path(), "a-only.txt", "a\n");
    land(&repo_a, "A adds a-only");
    write(dir_c.path(), "c-only.txt", "c\n");
    let repo_c = Repo::open(dir_c.path()).unwrap();
    repo_c
        .land(Intent { goal: "C adds c-only".into(), ..Default::default() }, "test")
        .unwrap();
    let outcome = sync::sync_into(&repo_c, &repo_a).unwrap();
    let sync::SyncOutcome::Merged(merged) = outcome else {
        panic!("divergent histories must merge through the gate, got {outcome:?}");
    };
    let files =
        lattice_core::snapshot::flatten_tree(&repo_a.store, &repo_a.get_change(&merged).unwrap().tree)
            .unwrap();
    assert!(files.contains_key("a-only.txt") && files.contains_key("c-only.txt"));
    let _ = repo_b;
}

#[test]
fn anomaly_detection_flags_land_bursts() {
    let _guard = ENV_LOCK.lock().unwrap();
    let (dir, repo) = init_repo(&[("a.txt", "0\n")]);
    std::env::set_var("LAT_SESSION", "burst-session");
    for i in 1..=6 {
        write(dir.path(), "a.txt", &format!("{i}\n"));
        land(&repo, &format!("Change {i}"));
    }
    std::env::remove_var("LAT_SESSION");
    let anomalies = events::detect_anomalies(&repo, 3600, 5).unwrap();
    assert!(
        anomalies.iter().any(|a| a.kind == "land-rate" && a.session == "burst-session"),
        "{anomalies:?}"
    );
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
