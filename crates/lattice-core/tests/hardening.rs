//! Hardening tests for the durability items: on-disk format versioning,
//! the single-writer lock, ignore-aware ingestion, per-divergence files and
//! persistent working-directory drift.

use lattice_core::change::Intent;
use lattice_core::format::{self, Migration, FORMAT_VERSION};
use lattice_core::merge_stack::{land_workspace, list_divergences, LandOutcome};
use lattice_core::repo::Repo;
use lattice_core::snapshot::flatten_tree;
use lattice_core::workspace::Workspace;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn write(dir: &Path, rel: &str, content: &str) {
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
    repo.land(Intent { goal: "Initial snapshot of the corpus".into(), ..Default::default() }, "test")
        .unwrap();
    (dir, repo)
}

fn head_paths(repo: &Repo) -> Vec<String> {
    let head = repo.head().unwrap().unwrap();
    let change = repo.get_change(&head).unwrap();
    flatten_tree(&repo.store, &change.tree).unwrap().keys().cloned().collect()
}

fn head_files(repo: &Repo) -> lattice_core::snapshot::FileMap {
    let head = repo.head().unwrap().unwrap();
    let change = repo.get_change(&head).unwrap();
    flatten_tree(&repo.store, &change.tree).unwrap()
}

#[test]
fn paths_differing_only_by_case_are_refused_instead_of_silently_collapsing() {
    use lattice_core::pathcase;

    let (dir, repo) = init_repo(&[("src/lib.rs", "pub fn a() {}\n")]);
    let mut files = head_files(&repo);
    let entry = files.get("src/lib.rs").cloned().unwrap();
    files.insert("src/LIB.rs".to_string(), entry);

    let collisions = pathcase::case_collisions(files.keys());
    assert_eq!(
        collisions,
        vec![vec!["src/LIB.rs".to_string(), "src/lib.rs".to_string()]],
        "case collisions are detected on every platform"
    );

    let target = dir.path().join("materialize-probe");
    fs::create_dir_all(&target).unwrap();
    let result = pathcase::ensure_writable(files.keys(), &target);
    if pathcase::folds_case(&target) {
        let message = format!("{}", result.expect_err("a folding filesystem must refuse"));
        assert!(message.contains("differ only by case"), "message: {message}");
        match lattice_core::gate::sync_gate_tree(&repo, &files) {
            Ok(_) => panic!("the gate must not materialize a case-colliding tree"),
            Err(e) => assert!(format!("{e}").contains("differ only by case")),
        }
    } else {
        result.expect("a case-sensitive filesystem keeps both paths");
        let (tree, _) = lattice_core::gate::sync_gate_tree(&repo, &files).unwrap();
        assert!(tree.join("src/lib.rs").is_file() && tree.join("src/LIB.rs").is_file());
    }
}

#[test]
fn gate_tree_sync_costs_the_changed_file_count_not_the_tree_size() {
    let mut corpus: Vec<(String, String)> = Vec::new();
    for i in 0..60 {
        corpus.push((format!("src/mod_{i}.rs"), format!("pub fn f_{i}() -> u32 {{ {i} }}\n")));
    }
    let refs: Vec<(&str, &str)> =
        corpus.iter().map(|(p, c)| (p.as_str(), c.as_str())).collect();
    let (dir, repo) = init_repo(&refs);

    let (tree, first) = lattice_core::gate::sync_gate_tree(&repo, &head_files(&repo)).unwrap();
    assert_eq!(first.written, 60, "cold sync materializes the whole tree");
    assert_eq!(first.unchanged, 0);
    assert!(tree.join("src/mod_7.rs").is_file());

    let (_, second) = lattice_core::gate::sync_gate_tree(&repo, &head_files(&repo)).unwrap();
    assert_eq!(second, lattice_core::gate::GateSync { written: 0, removed: 0, unchanged: 60 });

    write(dir.path(), "src/mod_7.rs", "pub fn f_7() -> u32 { 777 }\n");
    repo.land(Intent { goal: "Change one file".into(), ..Default::default() }, "test").unwrap();
    let (tree, third) = lattice_core::gate::sync_gate_tree(&repo, &head_files(&repo)).unwrap();
    assert_eq!(
        third,
        lattice_core::gate::GateSync { written: 1, removed: 0, unchanged: 59 },
        "a one-file land must write one file"
    );
    assert_eq!(fs::read_to_string(tree.join("src/mod_7.rs")).unwrap(), "pub fn f_7() -> u32 { 777 }\n");

    fs::remove_file(dir.path().join("src/mod_3.rs")).unwrap();
    repo.land(Intent { goal: "Delete one file".into(), ..Default::default() }, "test").unwrap();
    let (tree, fourth) = lattice_core::gate::sync_gate_tree(&repo, &head_files(&repo)).unwrap();
    assert_eq!(fourth.removed, 1, "deleted paths leave the gate tree");
    assert_eq!(fourth.written, 0);
    assert!(!tree.join("src/mod_3.rs").exists());

    fs::write(tree.join("src/mod_9.rs"), "pub fn tampered() {}\n").unwrap();
    let (tree, fifth) = lattice_core::gate::sync_gate_tree(&repo, &head_files(&repo)).unwrap();
    assert_eq!(fifth.written, 1, "a verifier that mutates the tree is corrected");
    assert_eq!(fs::read_to_string(tree.join("src/mod_9.rs")).unwrap(), "pub fn f_9() -> u32 { 9 }\n");
}

#[test]
fn format_marker_written_at_init_and_newer_repo_refused() {
    let (dir, _repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    let marker = dir.path().join(".lat/format");
    assert_eq!(
        fs::read_to_string(&marker).unwrap().trim(),
        FORMAT_VERSION.to_string(),
        "init records the on-disk format version"
    );

    fs::write(&marker, format!("{}\n", FORMAT_VERSION + 1)).unwrap();
    let err = match Repo::open(dir.path()) {
        Ok(_) => panic!("opening a repo written by a newer Lattice must fail"),
        Err(err) => err,
    };
    assert!(
        format!("{err:#}").contains("newer Lattice"),
        "opening a newer repo must refuse loudly: {err:#}"
    );
}

#[test]
fn migrations_run_once_and_are_idempotent() {
    let (dir, _repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    let lat = dir.path().join(".lat");
    fs::write(lat.join("format"), "1\n").unwrap();

    fn bump(lat_dir: &Path) -> anyhow::Result<()> {
        let path = lat_dir.join("migration-runs");
        let runs: u32 =
            fs::read_to_string(&path).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        fs::write(path, format!("{}\n", runs + 1))?;
        Ok(())
    }
    let registry = [Migration { from: 1, apply: bump }];

    assert_eq!(format::upgrade_with(&lat, 2, &registry).unwrap(), 2);
    assert_eq!(format::upgrade_with(&lat, 2, &registry).unwrap(), 2, "second call is a no-op");
    assert_eq!(fs::read_to_string(lat.join("migration-runs")).unwrap().trim(), "1");
    assert_eq!(format::read_version(&lat).unwrap(), 2);
}

#[test]
fn gitignored_and_oversized_files_are_never_ingested() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    write(dir.path(), ".gitignore", ".env\ndist/*\n!dist/keep.me\n");
    write(dir.path(), "src/.gitignore", "secret.txt\n");
    write(dir.path(), ".env", "AWS_SECRET_ACCESS_KEY=hunter2\n");
    write(dir.path(), "src/secret.txt", "token\n");
    write(dir.path(), "dist/bundle.js", "// generated\n");
    write(dir.path(), "dist/keep.me", "tracked anyway\n");
    write(dir.path(), "src/lib.rs", "fn a() { b(); }\n");
    repo.land(Intent { goal: "Add build outputs and ignore rules".into(), ..Default::default() }, "test")
        .unwrap();

    let paths = head_paths(&repo);
    assert!(!paths.contains(&".env".to_string()), "secret was ingested: {paths:?}");
    assert!(!paths.contains(&"src/secret.txt".to_string()), "nested ignore ignored: {paths:?}");
    assert!(!paths.contains(&"dist/bundle.js".to_string()), "dist/ ingested: {paths:?}");
    assert!(paths.contains(&"dist/keep.me".to_string()), "negation not honoured: {paths:?}");
    assert!(paths.contains(&".gitignore".to_string()), "the ignore file itself is tracked");

    let big = vec![b'x'; (lattice_core::snapshot::MAX_FILE_BYTES + 1) as usize];
    fs::write(dir.path().join("huge.bin"), &big).unwrap();
    write(dir.path(), "src/lib.rs", "fn a() { c(); }\n");
    repo.land(Intent { goal: "Add a very large binary asset".into(), ..Default::default() }, "test")
        .unwrap();
    assert!(
        !head_paths(&repo).contains(&"huge.bin".to_string()),
        "file above the size cap was ingested"
    );
}

#[test]
fn each_divergence_is_its_own_file_and_the_index_is_derivable() {
    let (dir, repo) = init_repo(&[
        ("src/a.rs", "fn f() { let x = 1; }\n"),
        ("src/b.rs", "fn g() { let y = 1; }\n"),
    ]);

    for (name, file, decl) in [("one", "src/a.rs", "f"), ("two", "src/b.rs", "g")] {
        let mut ws = Workspace::create(&repo, name).unwrap();
        ws.materialize(&repo, None).unwrap();
        let var = if file.ends_with("a.rs") { "x" } else { "y" };
        write(&ws.tree_dir(), file, &format!("fn {decl}() {{ let {var} = 2; }}\n"));
        write(dir.path(), file, &format!("fn {decl}() {{ let {var} = 3; }}\n"));
        repo.land(
            Intent { goal: format!("Main sets {var} to three in {file}"), ..Default::default() },
            "test",
        )
        .unwrap();
        let outcome = land_workspace(
            &repo,
            name,
            Intent { goal: format!("Workspace sets {var} to two"), ..Default::default() },
        )
        .unwrap();
        assert!(matches!(outcome, LandOutcome::Diverged(_)), "expected a divergence: {outcome:?}");
    }

    let div_dir = dir.path().join(".lat/divergences");
    let files: Vec<_> = fs::read_dir(&div_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(files.len(), 2, "one file per divergence: {files:?}");
    assert_eq!(list_divergences(&repo).unwrap().len(), 2, "index derived from the directory");

    let victim = div_dir.join(&files[0]);
    fs::write(&victim, b"{ truncated").unwrap();
    let survivors = list_divergences(&repo).unwrap();
    assert_eq!(survivors.len(), 1, "a corrupt divergence must not take the others down");
    fs::remove_file(&victim).unwrap();
    assert_eq!(list_divergences(&repo).unwrap().len(), 1);
}

#[test]
fn workdir_drift_is_persisted_and_cleared_when_reconciled() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn alpha() { a(); }\n\nfn beta() { b(); }\n")]);
    let mut ws = Workspace::create(&repo, "side").unwrap();
    ws.materialize(&repo, None).unwrap();
    write(&ws.tree_dir(), "src/lib.rs", "fn alpha() { a(); }\n\nfn beta() { b_ws(); }\n");

    // A local, unlanded edit: the workdir sync must refuse to overwrite it.
    write(dir.path(), "src/lib.rs", "fn alpha() { a_local(); }\n\nfn beta() { b(); }\n");
    let prev = repo.head().unwrap().unwrap();
    let outcome =
        land_workspace(&repo, "side", Intent { goal: "Workspace edits beta body".into(), ..Default::default() })
            .unwrap();
    assert!(matches!(outcome, LandOutcome::Landed(_)), "expected a clean land: {outcome:?}");
    let sync = repo.sync_workdir(&prev).unwrap();
    assert_eq!(sync.skipped, vec!["src/lib.rs".to_string()]);

    assert!(dir.path().join(".lat/workdir-drift").exists(), "drift is persisted");
    let report = repo.status().unwrap();
    assert_eq!(report.workdir_drift, vec!["src/lib.rs".to_string()], "status surfaces drift");

    // Reconcile by taking HEAD's content: the drift record clears itself.
    let head = repo.head().unwrap().unwrap();
    let files = flatten_tree(&repo.store, &repo.get_change(&head).unwrap().tree).unwrap();
    let (kind, hash) = files["src/lib.rs"].clone();
    let bytes = lattice_core::cst::materialize_file(&repo.store, kind, &hash).unwrap();
    fs::write(dir.path().join("src/lib.rs"), bytes).unwrap();

    assert!(repo.workdir_drift().unwrap().is_empty(), "reconciled path is dropped");
    assert!(!dir.path().join(".lat/workdir-drift").exists(), "empty drift file is removed");
}

#[test]
fn distinct_identities_land_in_one_process_without_touching_the_environment() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn base() {}\n")]);
    let alice = lattice_core::identity::Identity::new("alice", "sess-alice");
    let bob = lattice_core::identity::Identity::new("bob", "sess-bob");

    write(dir.path(), "src/alice.rs", "pub fn alice() {}\n");
    let first = repo
        .land_as(&alice, Intent { goal: "Alice adds her module".into(), ..Default::default() }, "test")
        .unwrap();
    write(dir.path(), "src/bob.rs", "pub fn bob() {}\n");
    let second = repo
        .land_as(&bob, Intent { goal: "Bob adds his module".into(), ..Default::default() }, "test")
        .unwrap();

    let one = repo.get_change(&first).unwrap();
    let two = repo.get_change(&second).unwrap();
    assert_eq!((one.provenance.author.as_str(), one.provenance.session.as_str()), ("alice", "sess-alice"));
    assert_eq!((two.provenance.author.as_str(), two.provenance.session.as_str()), ("bob", "sess-bob"));

    // The scope is unwound: a land outside it is attributed to neither.
    write(dir.path(), "src/carol.rs", "pub fn carol() {}\n");
    let third = repo
        .land(Intent { goal: "An unattributed land follows".into(), ..Default::default() }, "test")
        .unwrap();
    let three = repo.get_change(&third).unwrap();
    assert!(
        three.provenance.author != "alice" && three.provenance.author != "bob",
        "identity leaked out of its scope: {}",
        three.provenance.author
    );

    lattice_core::identity::scope(alice.clone(), || {
        lattice_core::events::emit(&repo, "test", serde_json::json!({})).unwrap()
    });
    let events = lattice_core::events::read_events(&repo, None).unwrap();
    assert_eq!(
        events.last().map(|e| e.session.as_str()),
        Some("sess-alice"),
        "events carry the acting session"
    );
}

#[test]
fn concurrent_lands_never_lose_a_change() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn base() {}\n")]);
    let root = dir.path().to_path_buf();
    const AGENTS: usize = 8;

    std::thread::scope(|scope| {
        for i in 0..AGENTS {
            let root = root.clone();
            scope.spawn(move || {
                let rel = format!("src/agent{i}.rs");
                write(&root, &rel, &format!("pub fn agent{i}() -> u32 {{ {i} }}\n"));
                let repo = Repo::open(&root).unwrap();
                let outcome = repo.land(
                    Intent { goal: format!("Agent {i} adds its own module"), ..Default::default() },
                    "test",
                );
                if let Err(err) = outcome {
                    assert!(
                        err.to_string().contains("nothing to land"),
                        "land failed for a reason other than a peer having already \
                         snapshotted this file: {err}"
                    );
                }
            });
        }
    });

    let log = repo.log_ids().unwrap();
    let mut unique = log.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), log.len(), "log has duplicate entries: {log:?}");
    for id in &log {
        repo.get_change(id).expect("every logged change is readable");
    }
    assert_eq!(repo.head().unwrap().as_ref(), log.last(), "HEAD is the last logged change");

    let paths = head_paths(&repo);
    for i in 0..AGENTS {
        assert!(paths.contains(&format!("src/agent{i}.rs")), "lost agent {i}: {paths:?}");
    }
}
