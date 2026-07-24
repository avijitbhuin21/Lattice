//! Phase 2 integration tests: workspaces, the three-layer merge stack,
//! divergence + resolution, retraction, derived files, command capture, and
//! transactional sessions.

use lattice_core::change::{Confidence, Intent};
use lattice_core::hash::Hash;
use lattice_core::merge_stack::{
    self, land_workspace, retract, LandOutcome,
};
use lattice_core::repo::Repo;
use lattice_core::session;
use lattice_core::structural_merge::{merge_file, MergeStatus};
use lattice_core::workspace::{gc, Workspace};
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

#[test]
fn structural_merge_disjoint_decl_edits_compose() {
    let base = "fn alpha() { one(); }\n\nfn beta() { two(); }\n";
    let left = "fn alpha() { one_changed(); }\n\nfn beta() { two(); }\n";
    let right = "fn alpha() { one(); }\n\nfn beta() { two_changed(); }\n";
    let outcome = merge_file(Some("rust"), base, left, right).unwrap();
    assert_eq!(outcome.status, MergeStatus::Clean, "{:?}", outcome.strategies);
    assert!(outcome.text.contains("one_changed"));
    assert!(outcome.text.contains("two_changed"));
}

#[test]
fn structural_merge_both_add_functions_commutative_insert() {
    let base = "fn keep() {}\n";
    let left = "fn keep() {}\n\nfn from_left() { l(); }\n";
    let right = "fn keep() {}\n\nfn from_right() { r(); }\n";
    let outcome = merge_file(Some("rust"), base, left, right).unwrap();
    assert_eq!(outcome.status, MergeStatus::Clean, "{:?}", outcome.strategies);
    assert!(outcome.text.contains("from_left") && outcome.text.contains("from_right"));
}

#[test]
fn structural_merge_same_line_edit_conflicts() {
    let base = "fn f() { let x = 1; }\n";
    let left = "fn f() { let x = 2; }\n";
    let right = "fn f() { let x = 3; }\n";
    let outcome = merge_file(Some("rust"), base, left, right).unwrap();
    assert_eq!(outcome.status, MergeStatus::Conflict);
    assert!(outcome.text.contains("<<<<<<<"));
}

#[test]
fn workspace_o1_create_lazy_materialize_and_stat_cache() {
    let (_dir, repo) = init_repo(&[
        ("src/a.rs", "fn alpha() { a(); }\n"),
        ("src/b.rs", "fn beta() { b(); }\n"),
    ]);
    let mut ws = Workspace::create(&repo, "feature").unwrap();
    assert!(ws.manifest.stat_cache.is_empty(), "creation copies nothing");

    let n = ws.materialize(&repo, Some(&["src/a.rs".to_string()])).unwrap();
    assert_eq!(n, 1, "lazy: only requested path materialized");
    assert!(ws.tree_dir().join("src/a.rs").is_file());
    assert!(!ws.tree_dir().join("src/b.rs").exists());

    let overlay = ws.reconcile(&repo).unwrap();
    assert!(overlay.is_empty(), "untouched workspace is clean");

    write(&ws.tree_dir(), "src/a.rs", "fn alpha() { a_changed(); }\n");
    let overlay = ws.reconcile(&repo).unwrap();
    assert_eq!(overlay.len(), 1);
    assert!(overlay.get("src/a.rs").unwrap().is_some());

    fs::remove_file(ws.tree_dir().join("src/a.rs")).unwrap();
    let overlay = ws.reconcile(&repo).unwrap();
    assert_eq!(overlay.get("src/a.rs"), Some(&None), "materialized-then-deleted = deletion");
}

#[test]
fn workspace_fast_forward_land() {
    let (_dir, repo) = init_repo(&[("src/lib.rs", "fn alpha() { a(); }\n")]);
    let mut ws = Workspace::create(&repo, "ff").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/lib.rs", "fn alpha() { improved(); }\n");
    let outcome = land_workspace(&repo, "ff", Intent { goal: "Improve alpha".into(), ..Default::default() }).unwrap();
    let LandOutcome::Landed(id) = outcome else { panic!("expected land") };
    let change = repo.get_change(&id).unwrap();
    assert!(change.human_render.unified_diff.contains("improved"));
}

#[test]
fn workspace_merge_disjoint_files_layer1() {
    let (dir, repo) = init_repo(&[
        ("src/a.rs", "fn alpha() { a(); }\n"),
        ("src/b.rs", "fn beta() { b(); }\n"),
    ]);
    let mut ws = Workspace::create(&repo, "side").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/b.rs", "fn beta() { b_from_ws(); }\n");
    // Meanwhile main advances on a different file.
    write(dir.path(), "src/a.rs", "fn alpha() { a_from_main(); }\n");
    land(&repo, "Main edits a.rs");

    let outcome = land_workspace(&repo, "side", Intent { goal: "WS edits b.rs".into(), ..Default::default() }).unwrap();
    let LandOutcome::Landed(id) = outcome else { panic!("expected clean layer-1 merge") };
    let change = repo.get_change(&id).unwrap();
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &change.tree).unwrap();
    let texts = lattice_core::snapshot::text_contents(&repo.store, &files).unwrap();
    assert!(texts["src/a.rs"].contains("a_from_main"), "kept main's edit");
    assert!(texts["src/b.rs"].contains("b_from_ws"), "took workspace's edit");
}

#[test]
fn workspace_merge_same_file_structural_layer2() {
    let (dir, repo) = init_repo(&[(
        "src/lib.rs",
        "fn alpha() { a(); }\n\nfn beta() { b(); }\n",
    )]);
    let mut ws = Workspace::create(&repo, "side").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/lib.rs", "fn alpha() { a(); }\n\nfn beta() { b_ws(); }\n");
    write(dir.path(), "src/lib.rs", "fn alpha() { a_main(); }\n\nfn beta() { b(); }\n");
    land(&repo, "Main edits alpha");

    let outcome = land_workspace(&repo, "side", Intent { goal: "WS edits beta".into(), ..Default::default() }).unwrap();
    let LandOutcome::Landed(id) = outcome else { panic!("expected structural merge") };
    let change = repo.get_change(&id).unwrap();
    assert!(change.human_render.unified_diff.contains("b_ws"));
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &change.tree).unwrap();
    let texts = lattice_core::snapshot::text_contents(&repo.store, &files).unwrap();
    assert!(texts["src/lib.rs"].contains("a_main") && texts["src/lib.rs"].contains("b_ws"));
}

#[test]
fn rename_versus_body_edit_composes_via_typed_ops() {
    // Engine B: workspace renames a fn (body untouched); main edits the same
    // fn's body. Name-based merge would conflict; identity-aware compose lands.
    let (dir, repo) = init_repo(&[("src/lib.rs", "pub fn work() -> u32 { 1 }\n")]);
    let mut ws = Workspace::create(&repo, "side").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/lib.rs", "pub fn run() -> u32 { 1 }\n");
    write(dir.path(), "src/lib.rs", "pub fn work() -> u32 { 42 }\n");
    land(&repo, "Main edits work body");

    let outcome =
        land_workspace(&repo, "side", Intent { goal: "Rename work to run".into(), ..Default::default() })
            .unwrap();
    let LandOutcome::Landed(id) = outcome else { panic!("rename+body should compose, not diverge") };
    let change = repo.get_change(&id).unwrap();
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &change.tree).unwrap();
    let texts = lattice_core::snapshot::text_contents(&repo.store, &files).unwrap();
    let lib = &texts["src/lib.rs"];
    assert!(lib.contains("fn run"), "kept the rename: {lib}");
    assert!(lib.contains("42"), "kept the body edit: {lib}");
    assert!(!lib.contains("fn work"), "old name gone: {lib}");
}

#[test]
fn cross_file_move_versus_body_edit_composes() {
    // Engine B multi-path: workspace moves a fn to another file (body
    // untouched); main edits the same fn's body in place. The compose lands
    // the declaration at its new location with the edited body.
    let (dir, repo) = init_repo(&[
        ("src/a.rs", "pub fn helper() -> u32 { 1 }\n\npub fn stay() -> u32 { 0 }\n"),
        ("src/b.rs", "pub fn other() -> u32 { 9 }\n"),
    ]);
    let mut ws = Workspace::create(&repo, "mover").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/a.rs", "pub fn stay() -> u32 { 0 }\n");
    write(
        &ws.tree_dir(),
        "src/b.rs",
        "pub fn other() -> u32 { 9 }\n\npub fn helper() -> u32 { 1 }\n",
    );
    write(
        dir.path(),
        "src/a.rs",
        "pub fn helper() -> u32 { 42 }\n\npub fn stay() -> u32 { 0 }\n",
    );
    land(&repo, "Main edits helper body");

    let outcome = land_workspace(
        &repo,
        "mover",
        Intent { goal: "Move helper into b.rs".into(), ..Default::default() },
    )
    .unwrap();
    let LandOutcome::Landed(id) = outcome else {
        panic!("move+body-edit should compose, not diverge")
    };
    let change = repo.get_change(&id).unwrap();
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &change.tree).unwrap();
    let texts = lattice_core::snapshot::text_contents(&repo.store, &files).unwrap();
    assert!(!texts["src/a.rs"].contains("fn helper"), "helper left a.rs: {}", texts["src/a.rs"]);
    assert!(texts["src/b.rs"].contains("fn helper"), "helper arrived in b.rs: {}", texts["src/b.rs"]);
    assert!(texts["src/b.rs"].contains("42"), "body edit survived the move: {}", texts["src/b.rs"]);
}

#[test]
fn cross_file_move_with_conflicting_body_edits_diverges() {
    // Mover also changed the body -> not a pure move; must still diverge.
    let (dir, repo) = init_repo(&[
        ("src/a.rs", "pub fn helper() -> u32 { 1 }\n\npub fn stay() -> u32 { 0 }\n"),
        ("src/b.rs", "pub fn other() -> u32 { 9 }\n"),
    ]);
    let mut ws = Workspace::create(&repo, "mover").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/a.rs", "pub fn stay() -> u32 { 0 }\n");
    write(
        &ws.tree_dir(),
        "src/b.rs",
        "pub fn other() -> u32 { 9 }\n\npub fn helper() -> u32 { 7 }\n",
    );
    write(
        dir.path(),
        "src/a.rs",
        "pub fn helper() -> u32 { 42 }\n\npub fn stay() -> u32 { 0 }\n",
    );
    land(&repo, "Main edits helper body");

    let outcome = land_workspace(
        &repo,
        "mover",
        Intent { goal: "Move helper with a changed body".into(), ..Default::default() },
    )
    .unwrap();
    assert!(
        matches!(outcome, LandOutcome::Diverged(_)),
        "move with conflicting body edit must diverge, got {outcome:?}"
    );
}

#[test]
fn rename_rewrites_stale_callers_from_other_side() {
    // Workspace renames a fn and updates its own callers; main concurrently
    // adds a NEW call to the old name in a different fn. The merged file
    // would reference a deleted name (hidden conflict) — the rename-aware
    // repair rewrites the stale caller instead of diverging.
    let base = "pub fn work() -> u32 { 1 }\n\npub fn driver() -> u32 { work() }\n\npub fn free() -> u32 { 0 }\n";
    let (dir, repo) = init_repo(&[("src/lib.rs", base)]);
    let mut ws = Workspace::create(&repo, "renamer").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(
        &ws.tree_dir(),
        "src/lib.rs",
        "pub fn run() -> u32 { 1 }\n\npub fn driver() -> u32 { run() }\n\npub fn free() -> u32 { 0 }\n",
    );
    write(
        dir.path(),
        "src/lib.rs",
        "pub fn work() -> u32 { 1 }\n\npub fn driver() -> u32 { work() }\n\npub fn free() -> u32 { work() + 1 }\n",
    );
    land(&repo, "Main makes free call work");

    let outcome = land_workspace(
        &repo,
        "renamer",
        Intent { goal: "Rename work to run".into(), ..Default::default() },
    )
    .unwrap();
    let LandOutcome::Landed(id) = outcome else {
        panic!("rename + stale caller should repair, not diverge")
    };
    let change = repo.get_change(&id).unwrap();
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &change.tree).unwrap();
    let texts = lattice_core::snapshot::text_contents(&repo.store, &files).unwrap();
    let lib = &texts["src/lib.rs"];
    assert!(lib.contains("fn run"), "rename kept: {lib}");
    assert!(!lib.contains("work"), "no stale references to the old name: {lib}");
    assert!(lib.contains("run() + 1"), "stale caller rewritten to new name: {lib}");
}

#[test]
fn rename_with_conflicting_body_edits_diverges() {
    // One side renames AND changes the body; the other changes the body
    // differently. Not a pure rename+body compose -> must still diverge.
    let (dir, repo) = init_repo(&[("src/lib.rs", "pub fn work() -> u32 { 1 }\n")]);
    let mut ws = Workspace::create(&repo, "side").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/lib.rs", "pub fn run() -> u32 { 2 }\n");
    write(dir.path(), "src/lib.rs", "pub fn work() -> u32 { 3 }\n");
    land(&repo, "Main sets body to 3");

    let outcome =
        land_workspace(&repo, "side", Intent { goal: "Rename and set body to 2".into(), ..Default::default() })
            .unwrap();
    assert!(
        matches!(outcome, LandOutcome::Diverged(_)),
        "conflicting body edits must diverge, got {outcome:?}"
    );
}

#[test]
fn divergence_and_resolution_flow_with_replay() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn f() { let x = 1; }\n")]);
    let mut ws = Workspace::create(&repo, "side").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/lib.rs", "fn f() { let x = 3; }\n");
    write(dir.path(), "src/lib.rs", "fn f() { let x = 2; }\n");
    land(&repo, "Main sets x=2");

    let outcome = land_workspace(&repo, "side", Intent { goal: "WS sets x=3".into(), ..Default::default() }).unwrap();
    let LandOutcome::Diverged(div_id) = outcome else { panic!("expected divergence") };

    // First-class: stored, listed, carries both intents.
    let div = merge_stack::get_divergence(&repo, &div_id).unwrap();
    assert_eq!(div.theirs_goal, "WS sets x=3");
    assert_eq!(div.ours_goals, vec!["Main sets x=2".to_string()]);
    assert_eq!(div.conflicts.len(), 1);
    assert_eq!(merge_stack::list_divergences(&repo).unwrap()[0].status, "open");

    // Resolve: materialize, edit, land as a change linked to the divergence.
    let res_dir = merge_stack::open_resolution(&repo, &div_id).unwrap();
    let intents = fs::read_to_string(res_dir.join("INTENTS.txt")).unwrap();
    assert!(intents.contains("Main sets x=2") && intents.contains("WS sets x=3"));
    write(&res_dir, "src/lib.rs", "fn f() { let x = 5; }\n");
    let outcome = merge_stack::finish_resolution(&repo, &div_id, "Take x=5".into()).unwrap();
    let LandOutcome::Landed(res_change) = outcome else { panic!("resolution should land") };
    let change = repo.get_change(&res_change).unwrap();
    assert_eq!(change.intent.resolves, Some(div_id.clone()));
    assert_eq!(merge_stack::list_divergences(&repo).unwrap()[0].status, "resolved");

    // Resolutions-as-changes: the identical conflict replays without a human.
    let resolutions = merge_stack::load_resolutions(&repo).unwrap();
    assert_eq!(resolutions.len(), 1, "conflict resolution remembered");
}

#[test]
fn hidden_conflict_delete_vs_new_reference_diverges() {
    let (dir, repo) = init_repo(&[
        ("src/a.rs", "fn helper() { h(); }\n"),
        ("src/b.rs", "fn caller() { existing(); }\n"),
    ]);
    let mut ws = Workspace::create(&repo, "side").unwrap();
    ws.materialize(&repo, None).unwrap();
    // Workspace adds a NEW call to helper() in b.rs.
    write(&ws.tree_dir(), "src/b.rs", "fn caller() { existing(); helper(); }\n");
    // Main deletes helper() from a.rs.
    write(dir.path(), "src/a.rs", "");
    land(&repo, "Main deletes helper");

    let outcome = land_workspace(&repo, "side", Intent { goal: "WS calls helper".into(), ..Default::default() }).unwrap();
    let LandOutcome::Diverged(div_id) = outcome else {
        panic!("hidden conflict must surface as divergence, not merge silently")
    };
    let div = merge_stack::get_divergence(&repo, &div_id).unwrap();
    assert!(div.hidden.contains(&"helper".to_string()), "hidden: {:?}", div.hidden);
}

#[test]
fn verification_gate_blocks_red_lands() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn ok() {}\n")]);
    let fail_cmd = if cfg!(windows) { "exit /b 1" } else { "exit 1" };
    fs::write(
        dir.path().join(".lat/config.json"),
        format!(r#"{{"verifiers": [{{"name": "always-red", "cmd": "{fail_cmd}"}}]}}"#),
    )
    .unwrap();
    let mut ws = Workspace::create(&repo, "gated").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/lib.rs", "fn ok() { changed(); }\n");
    let head_before = repo.head().unwrap();
    let outcome = land_workspace(&repo, "gated", Intent { goal: "Should not land".into(), ..Default::default() }).unwrap();
    let LandOutcome::GateFailed(evidence) = outcome else { panic!("gate must be red") };
    assert!(!evidence[0].passed);
    assert_eq!(repo.head().unwrap(), head_before, "nothing landed through a red gate");
}

#[test]
fn derived_files_regenerate_instead_of_merging() {
    let (dir, repo) = init_repo(&[
        ("input.txt", "v1\n"),
        ("out.lock", "lock-of-v1\n"),
    ]);
    let gen_cmd = "echo regenerated> out.lock";
    fs::write(
        dir.path().join(".lat/config.json"),
        format!(r#"{{"generators": [{{"pattern": "*.lock", "cmd": "{gen_cmd}"}}]}}"#),
    )
    .unwrap();
    let mut ws = Workspace::create(&repo, "side").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "out.lock", "lock-from-ws\n");
    write(&ws.tree_dir(), "input.txt", "v2-ws\n");
    write(dir.path(), "out.lock", "lock-from-main\n");
    land(&repo, "Main touches lockfile");

    let outcome = land_workspace(&repo, "side", Intent { goal: "WS touches lockfile too".into(), ..Default::default() }).unwrap();
    let LandOutcome::Landed(id) = outcome else { panic!("derived file must not conflict") };
    let change = repo.get_change(&id).unwrap();
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &change.tree).unwrap();
    let texts = lattice_core::snapshot::text_contents(&repo.store, &files).unwrap();
    assert!(
        texts["out.lock"].contains("regenerated"),
        "generator output must replace both claims, got: {}",
        texts["out.lock"]
    );
}

#[test]
fn retraction_lands_inverse_with_reason() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn stable() {}\n")]);
    write(dir.path(), "src/lib.rs", "fn stable() {}\nfn broken() { bad(); }\n");
    let bad_change = land(&repo, "Add broken fn");
    // Unrelated later change on another file.
    write(dir.path(), "README.md", "docs\n");
    land(&repo, "Add docs");

    let outcome = retract(&repo, &bad_change, "breaks prod").unwrap();
    let LandOutcome::Landed(id) = outcome else { panic!("retraction should land") };
    let change = repo.get_change(&id).unwrap();
    assert_eq!(change.intent.retracts, Some(bad_change));
    assert!(change.intent.goal.contains("breaks prod"));
    let files = lattice_core::snapshot::flatten_tree(&repo.store, &change.tree).unwrap();
    let texts = lattice_core::snapshot::text_contents(&repo.store, &files).unwrap();
    assert!(!texts["src/lib.rs"].contains("broken"), "inverse applied");
    assert!(texts.contains_key("README.md"), "later change survives the retraction");
}

#[test]
fn command_capture_lands_lower_confidence_change() {
    let (_dir, repo) = init_repo(&[("data.txt", "before\n")]);
    let cmd = "echo after > data.txt";
    let outcome = session::capture_command(&repo, cmd).unwrap();
    let session::CaptureOutcome::Landed(id) = outcome else { panic!("expected capture") };
    let change = repo.get_change(&id).unwrap();
    assert_eq!(change.confidence, Confidence::CommandOriginated);
    assert!(change.intent.goal.starts_with("$ "), "intent is the command line: {}", change.intent.goal);
    assert_eq!(change.provenance.runtime, "command");

    let outcome = session::capture_command(&repo, if cfg!(windows) { "ver" } else { "true" }).unwrap();
    assert!(matches!(outcome, session::CaptureOutcome::NoChanges));
}

#[test]
fn tx_commit_and_abort_are_atomic() {
    let (dir, repo) = init_repo(&[("a.txt", "original\n")]);
    session::tx_begin(&repo).unwrap();
    assert!(session::tx_begin(&repo).is_err(), "no nested transactions");
    write(dir.path(), "a.txt", "edited\n");
    write(dir.path(), "new.txt", "created\n");
    let n = session::tx_abort(&repo).unwrap();
    assert!(n >= 2);
    assert_eq!(fs::read_to_string(dir.path().join("a.txt")).unwrap(), "original\n");
    assert!(!dir.path().join("new.txt").exists(), "created file rolled back");

    session::tx_begin(&repo).unwrap();
    write(dir.path(), "a.txt", "committed\n");
    let outcome = session::tx_commit(&repo, Intent { goal: "Tx edit".into(), ..Default::default() }).unwrap();
    let session::CaptureOutcome::Landed(id) = outcome else { panic!("expected land") };
    assert_eq!(repo.get_change(&id).unwrap().provenance.runtime, "tx");
    assert!(session::tx_abort(&repo).is_err(), "tx closed after commit");
}

#[test]
fn workspace_gc_collects_only_clean_idle() {
    let (_dir, repo) = init_repo(&[("a.rs", "fn a() {}\n")]);
    let mut clean = Workspace::create(&repo, "clean").unwrap();
    clean.materialize(&repo, None).unwrap();
    let mut dirty = Workspace::create(&repo, "dirty").unwrap();
    dirty.materialize(&repo, None).unwrap();
    write(&dirty.tree_dir(), "a.rs", "fn a() { changed(); }\n");

    let removed = gc(&repo, 0).unwrap();
    assert_eq!(removed, vec!["clean".to_string()], "dirty workspace must survive GC");
    assert_eq!(Workspace::list(&repo).unwrap(), vec!["dirty".to_string()]);
}
