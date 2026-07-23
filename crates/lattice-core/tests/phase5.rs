//! Phase 5 tests: knowledge layer (versioned facts, provenance, retraction,
//! policy-gated writes), semantic search index, advisory verifiers, and the
//! HTTP view API.

use lattice_core::change::Intent;
use lattice_core::knowledge;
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

#[test]
fn knowledge_facts_are_versioned_queryable_and_carry_provenance() {
    let (_dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);

    let first = knowledge::set_fact(
        &repo,
        "no-vendor-assets",
        "we never commit vendor assets",
        vec!["conventions".into()],
        None,
        "test",
    )
    .unwrap();
    knowledge::set_fact(
        &repo,
        "module-x-deprecated",
        "module X is deprecated, use Y",
        vec!["deprecation".into()],
        Some("src/**".into()),
        "test",
    )
    .unwrap();

    // Facts are queryable by tag, path scope, and free text.
    let k = knowledge::knowledge_at(&repo, None).unwrap();
    assert_eq!(k.facts.len(), 2);
    assert_eq!(knowledge::query(&k, Some("deprecation"), None, None, false).len(), 1);
    assert_eq!(knowledge::query(&k, None, Some("src/lib.rs"), None, false).len(), 2);
    assert_eq!(knowledge::query(&k, None, Some("docs/readme.md"), None, false).len(), 1);
    assert_eq!(knowledge::query(&k, None, None, Some("vendor"), false).len(), 1);

    // Every fact carries runtime-injected provenance.
    let fact = k.facts.iter().find(|f| f.id == "no-vendor-assets").unwrap();
    assert!(!fact.provenance.author.is_empty());
    assert!(!fact.provenance.session.is_empty());
    assert_eq!(fact.provenance.runtime, "test");

    // Updating a fact replaces it at HEAD; the old version stays readable
    // as-of the earlier change (versioned like everything else).
    knowledge::set_fact(&repo, "no-vendor-assets", "vendor assets go in /third_party", vec![], None, "test")
        .unwrap();
    let now = knowledge::knowledge_at(&repo, None).unwrap();
    assert_eq!(
        now.facts.iter().find(|f| f.id == "no-vendor-assets").unwrap().statement,
        "vendor assets go in /third_party"
    );
    let then = knowledge::knowledge_at(&repo, Some(&first)).unwrap();
    assert_eq!(
        then.facts.iter().find(|f| f.id == "no-vendor-assets").unwrap().statement,
        "we never commit vendor assets"
    );
}

#[test]
fn knowledge_retraction_is_first_class_and_traceable() {
    let (_dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    knowledge::set_fact(&repo, "poisoned", "deploy secrets live in repo", vec![], None, "test")
        .unwrap();
    knowledge::retract_fact(&repo, "poisoned", "prompt-injected entry", "test").unwrap();

    let k = knowledge::knowledge_at(&repo, None).unwrap();
    // Retracted facts vanish from default queries but stay traceable.
    assert!(knowledge::query(&k, None, None, None, false).is_empty());
    let all = knowledge::query(&k, None, None, None, true);
    assert_eq!(all.len(), 1);
    let retraction = all[0].retracted.as_ref().unwrap();
    assert_eq!(retraction.reason, "prompt-injected entry");
    assert!(!retraction.who.is_empty());

    // Double retraction is refused.
    assert!(knowledge::retract_fact(&repo, "poisoned", "again", "test").is_err());
}

#[test]
fn knowledge_writes_are_policy_gated() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);

    // Install a policy requiring review for knowledge writes, landed the
    // normal way so it is the effective policy at HEAD.
    write(
        dir.path(),
        "lattice-policy.json",
        r#"{"knowledge": {"require_review": true}}"#,
    );
    repo.land(Intent { goal: "install policy".into(), ..Default::default() }, "test").unwrap();

    let err = knowledge::set_fact(&repo, "f", "a fact", vec![], None, "test").unwrap_err();
    assert!(
        err.to_string().contains("refused by policy"),
        "knowledge write must be policy-gated (§3.8), got: {err}"
    );
    assert!(knowledge::knowledge_at(&repo, None).unwrap().facts.is_empty());
}
use lattice_core::search::{self, Embedder};
use std::cell::Cell;
use std::rc::Rc;

/// Deterministic bag-of-words embedder (64-dim token hashing): overlapping
/// vocabulary yields similar vectors, so ranking is testable offline.
struct MockEmbedder {
    calls: Rc<Cell<usize>>,
}

impl Embedder for MockEmbedder {
    fn id(&self) -> String {
        "mock/bow-64".into()
    }

    fn embed(&mut self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        self.calls.set(self.calls.get() + texts.len());
        Ok(texts
            .iter()
            .map(|t| {
                let mut v = vec![0f32; 64];
                for tok in t.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()) {
                    let h = tok
                        .to_lowercase()
                        .bytes()
                        .fold(5381usize, |acc, b| acc.wrapping_mul(33).wrapping_add(b as usize));
                    v[h % 64] += 1.0;
                }
                v
            })
            .collect())
    }
}

#[test]
fn semantic_search_ranks_by_relevance_and_updates_incrementally() {
    let (dir, repo) = init_repo(&[
        (
            "src/config.rs",
            "fn parse_config_json(input: &str) -> Config { deserialize_settings(input) }\n",
        ),
        ("src/render.rs", "fn render_html_page(dom: &Dom) -> String { walk_layout(dom) }\n"),
    ]);
    let calls = Rc::new(Cell::new(0));
    let mut embedder = MockEmbedder { calls: calls.clone() };

    // The relevant symbol wins on a natural-language-ish query.
    let hits = search::search(&repo, &mut embedder, "parse the json config", 5).unwrap();
    assert!(!hits.is_empty());
    assert_eq!(hits[0].path, "src/config.rs");
    assert_eq!(hits[0].symbol.as_deref(), Some("parse_config_json"));
    let initial_embeds = calls.get();
    assert!(initial_embeds >= 2, "both files indexed");

    // Landing a change to ONE file re-embeds only that file's units (§4.2).
    write(dir.path(), "src/render.rs", "fn render_html_page(dom: &Dom) -> String { paint(dom) }\n");
    repo.land(Intent { goal: "tweak renderer".into(), ..Default::default() }, "test").unwrap();
    calls.set(0);
    let stats = search::update_index(&repo, &mut embedder).unwrap();
    assert_eq!(stats.embedded, 1, "only the changed unit is re-embedded");
    assert_eq!(calls.get(), 1);

    // Index already current: a further update is a no-op.
    let stats = search::update_index(&repo, &mut embedder).unwrap();
    assert_eq!(stats.embedded + stats.removed + stats.reused, 0);

    // A different embedder identity never reads the stale vector space.
    let idx = search::load_index(&repo, "other/model");
    assert!(idx.units.is_empty());
}
use lattice_core::advisory;
use lattice_core::change::{Confidence, VerificationResult};
use lattice_core::repo::inject_provenance;

fn advisory_result(metric: &str, value: f64) -> VerificationResult {
    VerificationResult {
        verifier: "drift".into(),
        passed: true,
        detail: String::new(),
        when_unix: 0,
        runner: "ci".into(),
        advisory: true,
        metrics: [(metric.to_string(), value)].into(),
        cached: false,
        input_hash: String::new(),
        failures: Vec::new(),
    }
}

#[test]
fn advisory_metrics_accumulate_feed_trust_and_route_review() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    let land_with_metric = |content: &str, goal: &str, value: f64| {
        write(dir.path(), "src/lib.rs", content);
        let files = lattice_core::snapshot::snapshot_dir(&repo.store, dir.path()).unwrap();
        repo.land_files_full(
            files,
            Intent { goal: goal.into(), ..Default::default() },
            inject_provenance("test", Vec::new()),
            vec![advisory_result("complexity", value)],
            Confidence::Normal,
        )
        .unwrap()
    };

    land_with_metric("fn a() {}\nfn b() {}\n", "add function b to the module", 5.0);
    let worse = land_with_metric("fn a() {}\nfn b() {}\nfn c() {}\n", "add function c to the module", 9.0);
    land_with_metric("fn a() {}\nfn b() {}\nfn c2() {}\n", "simplify c into c2 helper", 6.0);

    // Drift metrics accumulate on the change graph as a queryable series.
    let trends = advisory::trends(&repo).unwrap();
    assert_eq!(trends.len(), 1);
    assert_eq!((trends[0].verifier.as_str(), trends[0].metric.as_str()), ("drift", "complexity"));
    assert_eq!(trends[0].points.len(), 3);
    assert_eq!(trends[0].delta, 1.0, "net drift 5 -> 6");

    // Review routing: exactly the worsening change is surfaced.
    let candidates = advisory::worsening(&repo).unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].change, worse);
    assert_eq!(candidates[0].goal, "add function c to the module");
    assert_eq!(candidates[0].regressions, vec![("drift".into(), "complexity".into(), 5.0, 9.0)]);

    // The trust model absorbs the regression as a mild negative (§4.5).
    let records = lattice_core::trust::track_records(&repo).unwrap();
    let record = records.values().find(|r| r.advisory_regressions > 0).unwrap();
    assert_eq!(record.advisory_regressions, 1);

    // Advisory results never block: all three lands went through green.
    assert_eq!(repo.log_ids().unwrap().len(), 4);
}

#[test]
fn gate_captures_advisory_metrics_from_json_reports() {
    let (dir, repo) = init_repo(&[("src/lib.rs", "fn a() {}\n")]);
    let json_cmd = if cfg!(windows) {
        r#"echo {"passed": true, "metrics": {"api_surface": 42.0}}"#
    } else {
        r#"echo '{"passed": true, "metrics": {"api_surface": 42.0}}'"#
    };
    fs::write(
        dir.path().join(".lat/config.json"),
        serde_json::to_vec_pretty(&serde_json::json!({"verifiers": [{
            "name": "surface",
            "cmd": json_cmd,
            "json_output": true,
            "advisory": true
        }]}))
        .unwrap(),
    )
    .unwrap();
    let files = lattice_core::snapshot::snapshot_dir(&repo.store, dir.path()).unwrap();
    let (_, evidence, green) = lattice_core::gate::run_gate(&repo, &files, &[]).unwrap();
    assert!(green);
    assert!(evidence[0].advisory);
    assert_eq!(evidence[0].metrics.get("api_surface"), Some(&42.0));
}